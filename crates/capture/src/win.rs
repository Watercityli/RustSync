//! Windows tarafı: pencere/ekran listesi, GDI ile küçük önizleme, Windows Graphics Capture ile yakalama.
//!
//! Önizlemeler yalnızca seçici açıkken, istendikçe alınıyor; burada hiçbir şey saklanmıyor. Yani seçici
//! kapanınca bellekte önizlemeden eser kalmıyor.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Texture2D, D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetMonitorInfoW, PatBlt, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLACKNESS, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO,
    MONITORINFOEXW, SRCCOPY, WHITENESS,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, EnumWindows, GetClassLongPtrW, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, SendMessageTimeoutW,
    DI_NORMAL, GCLP_HICON, GCLP_HICONSM, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HICON, ICON_BIG, ICON_SMALL, ICON_SMALL2, SMTO_ABORTIFHUNG,
    SMTO_BLOCK, WINDOWPLACEMENT, WM_GETICON, WS_CHILD, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl};
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings, MinimumUpdateIntervalSettings, SecondaryWindowSettings,
    Settings,
};
use windows_capture::window::Window;

use crate::convert::Shrink;
use crate::share::{EndReason, Feeder, Options};
use crate::{Source, Thumb, ICON};

/// Görünür ama paylaşmaya değmeyen sistem pencereleri (masaüstü, görev çubuğu, gizli UWP kabukları).
const SKIP_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
    "ForegroundStaging",
    "MultitaskingViewFrame",
    "TopLevelWindowForOverflowXamlIsland",
];

fn hwnd_of(id: &str) -> Option<HWND> {
    let v: usize = id.strip_prefix("w:")?.parse().ok()?;
    Some(HWND(v as *mut c_void))
}

fn hmon_of(id: &str) -> Option<HMONITOR> {
    let v: usize = id.strip_prefix("m:")?.parse().ok()?;
    Some(HMONITOR(v as *mut c_void))
}

fn wide_to_string(v: &[u16]) -> String {
    let n = v.iter().position(|&c| c == 0).unwrap_or(v.len());
    String::from_utf16_lossy(&v[..n])
}

// ---------------------------------------------------------------- liste

pub fn sources() -> Vec<Source> {
    let mut out = monitors();
    out.extend(windows_list());
    out
}

fn monitors() -> Vec<Source> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<HMONITOR>);
        v.push(h);
        BOOL(1)
    }
    let mut hs: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let mut out = Vec::new();
    for h in hs {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO) }.as_bool() {
            continue;
        }
        let r = mi.monitorInfo.rcMonitor;
        // Ekranın kendi adı (ör. "DELL U2720Q"); bulunamazsa arayüz "Ekran 1" yazıyor.
        let name = Monitor::from_raw_hmonitor(h.0).name().unwrap_or_default();
        out.push(Source {
            id: format!("m:{}", h.0 as usize),
            kind: "screen",
            title: name,
            app: String::new(),
            width: (r.right - r.left).max(0) as u32,
            height: (r.bottom - r.top).max(0) as u32,
            primary: mi.monitorInfo.dwFlags & 1 != 0, // MONITORINFOF_PRIMARY
            minimized: false,
            own: false,
        });
    }
    // Ana ekran hep başta.
    out.sort_by_key(|s| !s.primary);
    out
}

#[derive(Clone)]
struct AppInfo {
    name: String,
    path: Option<Vec<u16>>,
}

/// Seçici açıkken liste ve önizlemeler birkaç saniyede bir yenileniyor. Her seferinde .exe'nin sürüm
/// bilgisini okumak ve simgeyi yeniden çizmek boşa iş; kısa süre aklımızda tutuyoruz.
const CACHE_FOR: Duration = Duration::from_secs(30);

fn cached<K: std::hash::Hash + Eq + Copy, V: Clone>(
    map: &'static OnceLock<Mutex<HashMap<K, (Instant, V)>>>,
    key: K,
    make: impl FnOnce() -> V,
) -> V {
    let m = map.get_or_init(Default::default);
    if let Some((at, v)) = m.lock().unwrap().get(&key) {
        if at.elapsed() < CACHE_FOR {
            return v.clone();
        }
    }
    let v = make();
    let mut g = m.lock().unwrap();
    // Eskiyenleri ara ara süpür; seçici kapalıyken zaten kimse buraya gelmiyor.
    if g.len() > 128 {
        g.retain(|_, (at, _)| at.elapsed() < CACHE_FOR);
    }
    g.insert(key, (Instant::now(), v.clone()));
    v
}

static APPS: OnceLock<Mutex<HashMap<u32, (Instant, AppInfo)>>> = OnceLock::new();
static ICONS: OnceLock<Mutex<HashMap<usize, (Instant, Option<Vec<u8>>)>>> = OnceLock::new();

fn app_of(pid: u32) -> AppInfo {
    cached(&APPS, pid, || app_info(pid))
}

fn windows_list() -> Vec<Source> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<HWND>);
        v.push(h);
        BOOL(1)
    }
    let mut hs: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let me = unsafe { GetCurrentProcessId() };
    let mut apps: HashMap<u32, AppInfo> = HashMap::new();
    let mut out = Vec::new();
    let mut own = Vec::new();
    // EnumWindows üstten alta sıralı veriyor: en son kullanılan pencere listede de başta.
    for h in hs {
        let Some((w, hgt, minimized)) = (unsafe { shareable(h) }) else { continue };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        let app = apps.entry(pid).or_insert_with(|| app_of(pid));
        let title = unsafe {
            let n = GetWindowTextLengthW(h);
            let mut buf = vec![0u16; n as usize + 1];
            let got = GetWindowTextW(h, &mut buf);
            String::from_utf16_lossy(&buf[..got as usize])
        };
        let s = Source {
            id: format!("w:{}", h.0 as usize),
            kind: "window",
            title,
            app: app.name.clone(),
            width: w,
            height: hgt,
            primary: false,
            minimized,
            own: pid == me,
        };
        if s.own {
            own.push(s);
        } else {
            out.push(s);
        }
    }
    // Kendi penceremizi en sona koyuyoruz; kendini paylaşmak nadir istenir ama mümkün kalsın.
    out.extend(own);
    out
}

/// Paylaşılabilir bir üst pencere mi? Öyleyse görünen boyutu ve simge durumunda olup olmadığı.
/// Araç pencereleri, gizli (cloaked) pencereler, sahipli açılır pencereler ve başlıksızlar elenir.
/// WebView2'nin seçicisinde görünen "dev.egun.otonomsync..." kapkara kutu da böyle gizli bir araç penceresiydi.
unsafe fn shareable(h: HWND) -> Option<(u32, u32, bool)> {
    if !IsWindowVisible(h).as_bool() {
        return None;
    }
    let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    if style & WS_CHILD.0 != 0 {
        return None;
    }
    let app_window = ex & WS_EX_APPWINDOW.0 != 0;
    if !app_window && (ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0) {
        return None;
    }
    if !app_window && GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
        return None;
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut c_void, 4).is_ok() && cloaked != 0 {
        return None;
    }
    if GetWindowTextLengthW(h) == 0 {
        return None;
    }
    let mut class = [0u16; 128];
    let n = GetClassNameW(h, &mut class);
    let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
    if SKIP_CLASSES.contains(&class.as_str()) {
        return None;
    }
    let minimized = IsIconic(h).as_bool();
    let r = if minimized {
        let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(h, &mut wp).ok()?;
        wp.rcNormalPosition
    } else {
        visible_rect(h)?
    };
    let (w, hgt) = ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32);
    if w < 48 || hgt < 32 {
        return None;
    }
    Some((w, hgt, minimized))
}

/// Pencerenin gözle görülen sınırı (Windows 10/11'deki görünmez boyutlandırma kenarı hariç).
unsafe fn visible_rect(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut c_void, std::mem::size_of::<RECT>() as u32).is_ok()
        && r.right > r.left
    {
        return Some(r);
    }
    GetWindowRect(h, &mut r).ok()?;
    Some(r)
}

fn app_info(pid: u32) -> AppInfo {
    let path = unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().and_then(|p| {
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(p);
            ok.then(|| {
                buf.truncate(len as usize);
                buf.push(0);
                buf
            })
        })
    };
    let name = path
        .as_ref()
        .and_then(|p| file_description(p))
        .or_else(|| {
            let s = wide_to_string(path.as_ref()?);
            let stem = std::path::Path::new(&s).file_stem()?.to_string_lossy().into_owned();
            Some(stem)
        })
        .unwrap_or_default();
    AppInfo { name, path }
}

/// .exe'nin "Dosya açıklaması" (ör. chrome.exe → "Google Chrome").
fn file_description(path: &[u16]) -> Option<String> {
    unsafe {
        let p = PCWSTR(path.as_ptr());
        let size = GetFileVersionInfoSizeW(p, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(p, None, size, data.as_mut_ptr() as *mut c_void).ok()?;
        let mut tr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(data.as_ptr() as *const c_void, &HSTRING::from("\\VarFileInfo\\Translation"), &mut tr, &mut len).as_bool() || len < 4 {
            return None;
        }
        let lang = *(tr as *const u16);
        let cp = *(tr as *const u16).add(1);
        let key = HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\FileDescription"));
        let mut s: *mut c_void = std::ptr::null_mut();
        if !VerQueryValueW(data.as_ptr() as *const c_void, &key, &mut s, &mut len).as_bool() || len == 0 {
            return None;
        }
        let text = wide_to_string(std::slice::from_raw_parts(s as *const u16, len as usize));
        let text = text.trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

// ---------------------------------------------------------------- önizleme

/// Üstten alta 32 bit DIB: piksellere doğrudan erişebildiğimiz küçük tuval.
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Dib {
    unsafe fn new(screen: HDC, w: i32, h: i32) -> Option<Dib> {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // eksi: üstten alta
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(screen), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let dc = CreateCompatibleDC(Some(screen));
        let old = SelectObject(dc, bmp.into());
        Some(Dib { dc, bmp, old, bits: bits as *mut u8, w, h })
    }

    unsafe fn bytes(&self) -> &[u8] {
        std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize)
    }

    unsafe fn pixels(&self) -> Vec<u8> {
        self.bytes().to_vec()
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

struct ScreenDc(HDC);
impl ScreenDc {
    fn get() -> Option<Self> {
        let dc = unsafe { GetDC(None) };
        (!dc.is_invalid()).then_some(Self(dc))
    }
}
impl Drop for ScreenDc {
    fn drop(&mut self) {
        unsafe { ReleaseDC(None, self.0) };
    }
}

fn thumb_size(w: i32, h: i32, max_w: u32, max_h: u32) -> (i32, i32) {
    let s = (max_w as f64 / w.max(1) as f64).min(max_h as f64 / h.max(1) as f64).min(1.0);
    (((w as f64 * s).round() as i32).max(1), ((h as f64 * s).round() as i32).max(1))
}

pub fn thumbnail(id: &str, max_w: u32, max_h: u32) -> Option<Thumb> {
    let max_w = max_w.clamp(16, 640);
    let max_h = max_h.clamp(16, 400);
    if let Some(m) = hmon_of(id) {
        return unsafe { monitor_thumb(m, max_w, max_h) };
    }
    let h = hwnd_of(id)?;
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let icon = cached(&ICONS, h.0 as usize, || window_icon(h, app_of(pid).path.as_deref()));
        let none = Thumb { width: 0, height: 0, rgba: Vec::new(), blank: true, icon: None };
        // Kendi penceremizi çizdirmiyoruz: PrintWindow bizim arayüz iş parçacığımızı bütün pencereyi
        // baştan çizmeye zorluyordu, seçici de tam o pencerenin içinde olduğu için her seferinde takılıyordu.
        let mut t = if pid == GetCurrentProcessId() { none } else { window_thumb(h, max_w, max_h).unwrap_or(none) };
        t.icon = icon;
        Some(t)
    }
}

unsafe fn monitor_thumb(m: HMONITOR, max_w: u32, max_h: u32) -> Option<Thumb> {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(m, &mut mi).as_bool() {
        return None;
    }
    let r = mi.rcMonitor;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    let (tw, th) = thumb_size(w, h, max_w, max_h);
    let screen = ScreenDc::get()?;
    // Ekranı şerit şerit kopyalayıp küçültüyoruz: 4K ekranda bile tam boy kopya (33 MB) tutulmuyor,
    // tek seferde en fazla birkaç MB'lık şerit var.
    const BAND: i32 = 240;
    let band = Dib::new(screen.0, w, BAND.min(h))?;
    let mut sh = Shrink::new(w as usize, h as usize, tw as usize, th as usize);
    let mut y = 0;
    while y < h {
        let n = BAND.min(h - y);
        BitBlt(band.dc, 0, 0, w, n, Some(screen.0), r.left, r.top + y, SRCCOPY).ok()?;
        sh.feed(band.bytes(), w as usize * 4, 0, y as usize, n as usize);
        y += n;
    }
    let (tw, th, rgba, blank) = sh.finish();
    Some(Thumb { width: tw as u32, height: th as u32, rgba, blank, icon: None })
}

unsafe fn window_thumb(h: HWND, max_w: u32, max_h: u32) -> Option<Thumb> {
    // Simge durumundaki ya da donmuş pencereyi çizdirmeye çalışmıyoruz (donmuşsa bizi de bekletir).
    if IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() {
        return None;
    }
    let mut wr = RECT::default();
    GetWindowRect(h, &mut wr).ok()?;
    let vr = visible_rect(h).unwrap_or(wr);
    let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
    if ww <= 0 || wh <= 0 || ww > 16384 || wh > 16384 {
        return None;
    }
    let screen = ScreenDc::get()?;
    // Pencereyi kendi boyunda, piksellerine doğrudan eriştiğimiz bir tuvale çizdir. PW_RENDERFULLCONTENT (2)
    // olmazsa Chrome, Edge, oyunlar gibi GPU ile çizenler kapkara gelir.
    let full = Dib::new(screen.0, ww, wh)?;
    if !PrintWindow(h, full.dc, PRINT_WINDOW_FLAGS(2)).as_bool() {
        return None;
    }
    // Görünmez kenarı kırp, sonra kendi küçültücümüzle indir (GDI'ın HALFTONE'u çok yavaştı).
    let (ox, oy) = ((vr.left - wr.left).clamp(0, ww - 1), (vr.top - wr.top).clamp(0, wh - 1));
    let (vw, vh) = ((vr.right - vr.left).clamp(1, ww - ox), (vr.bottom - vr.top).clamp(1, wh - oy));
    let (tw, th) = thumb_size(vw, vh, max_w, max_h);
    let mut sh = Shrink::new(vw as usize, vh as usize, tw as usize, th as usize);
    let stride = ww as usize * 4;
    sh.feed(&full.bytes()[oy as usize * stride..], stride, ox as usize, 0, vh as usize);
    let (tw, th, rgba, blank) = sh.finish();
    Some(Thumb { width: tw as u32, height: th as u32, rgba, blank, icon: None })
}

/// Pencerenin simgesi, 32x32 RGBA. Saydamlığı doğru çıkarmak için simgeyi bir siyah bir beyaz
/// zemine çizip farkından alfa hesaplıyoruz; böylece eski tip (alfasız) simgeler de düzgün görünüyor.
unsafe fn window_icon(h: HWND, exe: Option<&[u16]>) -> Option<Vec<u8>> {
    let mut found: Option<HICON> = None;
    for which in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
        let mut res = 0usize;
        let ok = SendMessageTimeoutW(h, WM_GETICON, WPARAM(which as usize), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, Some(&mut res));
        if ok.0 != 0 && res != 0 {
            found = Some(HICON(res as *mut c_void));
            break;
        }
    }
    if found.is_none() {
        for idx in [GCLP_HICON, GCLP_HICONSM] {
            let v = GetClassLongPtrW(h, idx);
            if v != 0 {
                found = Some(HICON(v as *mut c_void));
                break;
            }
        }
    }
    let mut owned = None;
    if found.is_none() {
        if let Some(p) = exe {
            let mut large = HICON::default();
            if ExtractIconExW(PCWSTR(p.as_ptr()), 0, Some(&mut large), None, 1) > 0 && !large.is_invalid() {
                owned = Some(large);
                found = Some(large);
            }
        }
    }
    let icon = found?;
    let out = render_icon(icon);
    if let Some(o) = owned {
        let _ = DestroyIcon(o);
    }
    out
}

unsafe fn render_icon(icon: HICON) -> Option<Vec<u8>> {
    let s = ICON as i32;
    let screen = ScreenDc::get()?;
    let black = Dib::new(screen.0, s, s)?;
    let white = Dib::new(screen.0, s, s)?;
    let _ = PatBlt(black.dc, 0, 0, s, s, BLACKNESS);
    let _ = PatBlt(white.dc, 0, 0, s, s, WHITENESS);
    DrawIconEx(black.dc, 0, 0, icon, s, s, 0, None, DI_NORMAL).ok()?;
    DrawIconEx(white.dc, 0, 0, icon, s, s, 0, None, DI_NORMAL).ok()?;
    let (b, w) = (black.pixels(), white.pixels());
    let mut out = vec![0u8; b.len()];
    for i in (0..b.len()).step_by(4) {
        // Beyaz ile siyah zemin arasındaki fark ne kadar azsa piksel o kadar opak.
        let diff = (w[i + 1] as i32 - b[i + 1] as i32).clamp(0, 255);
        let a = 255 - diff;
        if a == 0 {
            continue;
        }
        let un = |c: u8| ((c as i32 * 255 + a / 2) / a).min(255) as u8;
        out[i] = un(b[i + 2]);
        out[i + 1] = un(b[i + 1]);
        out[i + 2] = un(b[i]);
        out[i + 3] = a as u8;
    }
    out.iter().skip(3).step_by(4).any(|&a| a > 0).then_some(out)
}

// ---------------------------------------------------------------- yakalama

/// Kopyalama için CPU'nun okuyabildiği ara doku. Yakalama iş parçacığında kalıyor, karede bir
/// yeniden oluşturulmuyor (boyut değişirse yenileniyor).
struct Staging {
    tex: ID3D11Texture2D,
    w: u32,
    h: u32,
}
// Sadece yakalama iş parçacığında kullanılıyor.
unsafe impl Send for Staging {}

struct Handler {
    feeder: Feeder,
    staging: Option<Staging>,
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = Feeder;
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self { feeder: ctx.flags, staging: None })
    }

    fn on_frame_arrived(&mut self, frame: &mut Frame, control: InternalCaptureControl) -> Result<(), Self::Error> {
        if self.feeder.stopped() {
            control.stop();
            return Ok(());
        }
        // fps sınırının dışındaki kareleri hiç kopyalamıyoruz.
        if !self.feeder.due() {
            return Ok(());
        }
        let (w, h) = (frame.width(), frame.height());
        let src_desc = *frame.desc();
        let (cw, ch) = (w.min(src_desc.Width), h.min(src_desc.Height));
        if cw < 2 || ch < 2 {
            return Ok(());
        }
        unsafe {
            if self.staging.as_ref().is_none_or(|s| s.w != cw || s.h != ch) {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: cw,
                    Height: ch,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: src_desc.Format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                };
                let mut tex = None;
                frame.device().CreateTexture2D(&desc, None, Some(&mut tex))?;
                self.staging = tex.map(|tex| Staging { tex, w: cw, h: ch });
            }
            let Some(st) = self.staging.as_ref() else { return Ok(()) };
            let ctx = frame.device_context();
            let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: cw, bottom: ch, back: 1 };
            ctx.CopySubresourceRegion(&st.tex, 0, 0, 0, 0, frame.as_raw_texture(), 0, Some(&bx));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(&st.tex, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let pitch = m.RowPitch as usize;
            let len = pitch * (ch as usize - 1) + cw as usize * 4;
            let data = std::slice::from_raw_parts(m.pData as *const u8, len);
            self.feeder.push_bgra(data, cw as usize, ch as usize, pitch);
            ctx.Unmap(&st.tex, 0);
        }
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        self.feeder.end(EndReason::Closed);
        Ok(())
    }
}

pub struct Running {
    control: Option<CaptureControl<Handler, Box<dyn std::error::Error + Send + Sync>>>,
}

impl Running {
    pub fn stop(mut self) {
        if let Some(c) = self.control.take() {
            let _ = c.stop();
        }
    }
}

/// Windows 11'de sarı çerçeveyi kapatma izni. Paketlenmemiş masaüstü uygulamalarına sorulmadan verilir;
/// eski Windows'ta bu sınıf yok, hata sessizce geçilir.
fn ask_borderless() {
    use windows::Graphics::Capture::{GraphicsCaptureAccess, GraphicsCaptureAccessKind};
    if let Ok(op) = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless) {
        let _ = op.join();
    }
}

pub fn start(id: &str, opts: Options, feeder: Feeder) -> Result<Running, String> {
    let supported = |f: fn() -> Result<bool, windows_capture::graphics_capture_api::Error>| f().unwrap_or(false);
    if !supported(GraphicsCaptureApi::is_supported) {
        return Err("Bu Windows sürümü ekran yakalamayı desteklemiyor (Windows 10 1903 ya da üstü gerekli).".into());
    }
    let cursor = if supported(GraphicsCaptureApi::is_cursor_settings_supported) { CursorCaptureSettings::WithCursor } else { CursorCaptureSettings::Default };
    let secondary =
        if supported(GraphicsCaptureApi::is_secondary_windows_supported) { SecondaryWindowSettings::Include } else { SecondaryWindowSettings::Default };
    // Windows kareyi zaten istediğimiz hızda versin; fazlasını üretip atmak boşa iş.
    let interval = if supported(GraphicsCaptureApi::is_minimum_update_interval_supported) {
        MinimumUpdateIntervalSettings::Custom(Duration::from_micros(1_000_000 / opts.fps.max(1) as u64))
    } else {
        MinimumUpdateIntervalSettings::Default
    };
    let borderless = supported(GraphicsCaptureApi::is_border_settings_supported);
    if borderless {
        ask_borderless();
    }

    let attempt = |border: DrawBorderSettings, feeder: Feeder| -> Result<Running, String> {
        let r = if let Some(m) = hmon_of(id) {
            let s = Settings::new(Monitor::from_raw_hmonitor(m.0), cursor, border, secondary, interval, DirtyRegionSettings::Default, ColorFormat::Bgra8, feeder);
            Handler::start_free_threaded(s)
        } else if let Some(h) = hwnd_of(id) {
            if !unsafe { IsWindow(Some(h)) }.as_bool() {
                return Err("Bu pencere artık yok.".into());
            }
            let s = Settings::new(Window::from_raw_hwnd(h.0), cursor, border, secondary, interval, DirtyRegionSettings::Default, ColorFormat::Bgra8, feeder);
            Handler::start_free_threaded(s)
        } else {
            return Err("Geçersiz kaynak.".into());
        };
        r.map(|c| Running { control: Some(c) }).map_err(|e| format!("Yakalama başlatılamadı: {e}"))
    };

    if borderless {
        // Çerçevesiz olmazsa (izin verilmediyse) çerçeveyle tekrar dene; paylaşım yine de açılsın.
        match attempt(DrawBorderSettings::WithoutBorder, feeder.clone()) {
            Ok(r) => return Ok(r),
            Err(_) => return attempt(DrawBorderSettings::Default, feeder),
        }
    }
    attempt(DrawBorderSettings::Default, feeder)
}
