#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cokme;
mod deneme;
mod commands;
mod explorer;
mod profile;
mod rename;
mod share;
#[cfg(not(target_os = "macos"))]
mod native;

use std::collections::HashMap;
use std::sync::Mutex;

use rustsync_core::engine::{EngineEvent, FolderState};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

const TRAY_SYNCED: &[u8] = include_bytes!("../icons/tray-synced.png");
const TRAY_BUSY: &[u8] = include_bytes!("../icons/tray-busy.png");
const TRAY_CONFLICT: &[u8] = include_bytes!("../icons/tray-conflict.png");
const TRAY_OFFLINE: &[u8] = include_bytes!("../icons/tray-offline.png");

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TrayLevel {
    Synced,
    Paused,
    Offline,
    Busy,
    Conflict,
}

struct TrayState {
    icon: TrayIcon,
    per_folder: Mutex<HashMap<String, TrayLevel>>,
    // En son gösterdiğimiz seviye; aynıysa simgeyi baştan çözüp basmayalım
    shown: Mutex<Option<TrayLevel>>,
}


/// Görev çubuğu simgesi. Kurulumdaki .exe simgesi bazı Windows'larda (simge önbelleği, yeniden
/// oluşturulan pencere) görev çubuğuna yansımıyor; pencereye açıkça veriyoruz.
const WINDOW_ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");

fn apply_icon(w: &tauri::WebviewWindow) {
    if let Ok(img) = Image::from_bytes(WINDOW_ICON) {
        let _ = w.set_icon(img);
    }
}

/// WebView2'ye ne kadar bellek kullanabileceğini söyler. Pencere arka plandayken "düşük" hedefle
/// önbelleklerini bırakır; öne gelince normale döner. Pencerenin işleyişi değişmez.
fn set_low_memory(w: &tauri::Window, low: bool) {
    #[cfg(windows)]
    {
        use tauri::Manager;
        if let Some(wv) = w.app_handle().get_webview_window(w.label()) {
            let _ = wv.with_webview(move |pw| unsafe {
                use webview2_com::Microsoft::Web::WebView2::Win32::{
                    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
                };
                use windows_core::Interface;
                if let Ok(core) = pw.controller().CoreWebView2() {
                    if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                        let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                        let _ = c19.SetMemoryUsageTargetLevel(level);
                    }
                }
            });
        }
    }
    #[cfg(not(windows))]
    let _ = (w, low);
}

/// Mikrofon ve kamera izni WebView2'nin kendi gri penceresiyle sorulmasın: bu pencerede sadece
/// RustSync'in kendi sayfası açılıyor, izni biz veriyoruz. Kamerayı/mikrofonu açan düğme zaten bizim
/// arayüzümüzde; Windows'un kendi gizlilik ayarı kapalıysa yine çalışmaz, o kararı kullanıcı veriyor.
fn allow_media(w: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        let _ = w.with_webview(|pw| unsafe {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            };
            use webview2_com::PermissionRequestedEventHandler;
            if let Ok(core) = pw.controller().CoreWebView2() {
                let mut token = Default::default();
                // Pencerenin içindeki tarayıcı süreci çökerse (yayın çözerken ekran kartı sürücüsü vb.) pencere
                // boş kalıyordu; kullanıcı uygulamayı kapatıp açmak zorundaydı. Şimdi sayfayı yeniden yüklüyoruz
                // ve ne olduğunu Hatalar ekranına yazıyoruz. Ekran kartı süreci çökmesini WebView2 kendisi toparlıyor.
                {
                    use webview2_com::Microsoft::Web::WebView2::Win32::{
                        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
                    };
                    use webview2_com::ProcessFailedEventHandler;
                    let mut t = Default::default();
                    let _ = core.add_ProcessFailed(
                        &ProcessFailedEventHandler::create(Box::new(|wv, args| {
                            let (Some(wv), Some(args)) = (wv, args) else { return Ok(()) };
                            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                            args.ProcessFailedKind(&mut kind)?;
                            let ne = if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                                "kapandı"
                            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                                "cevap vermiyor"
                            } else {
                                native::hatalar::ekle("uygulama", &format!("Pencerenin tarayıcı bileşeninde sorun (tür {}), kendisi toparlıyor", kind.0));
                                return Ok(());
                            };
                            native::hatalar::ekle("uygulama", &format!("Pencerenin içi {ne}, yeniden yüklendi"));
                            let _ = wv.Reload();
                            Ok(())
                        })),
                        &mut t,
                    );
                }
                let _ = core.add_PermissionRequested(
                    &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                        args.PermissionKind(&mut kind)?;
                        if kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA || kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                            args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                        }
                        Ok(())
                    })),
                    &mut token,
                );
            }
        });
    }
    #[cfg(not(windows))]
    let _ = w;
}

/// "Az bellek modu" açık mı. Süreç başında bir kere okunur: WebView2 aynı süreçte farklı ayarla
/// ikinci kez kurulmaya kalkınca hata veriyor, o yüzden değişiklik yeniden başlatınca geçerli.
static LOW_MEM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

fn low_mem_flag() -> std::path::PathBuf {
    rename::data_dir().join("az-bellek")
}

fn write_flag(dir: &std::path::Path, f: &std::path::Path, on: bool) -> std::io::Result<()> {
    if on {
        std::fs::create_dir_all(dir)?;
        std::fs::write(f, b"")
    } else {
        match std::fs::remove_file(f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

pub(crate) fn low_mem_mode() -> bool {
    *LOW_MEM.get_or_init(|| low_mem_flag().exists())
}

/// Ayarlardan açılıp kapanır; dosyanın varlığı yeter, içi boş
fn set_low_mem_mode(on: bool) -> std::io::Result<()> {
    write_flag(&rename::data_dir(), &low_mem_flag(), on)
}

#[cfg(test)]
mod low_mem_tests {
    #[test]
    fn flag_turns_on_and_off() {
        let dir = std::env::temp_dir().join(format!("rs-azbellek-{}", std::process::id()));
        let f = dir.join("az-bellek");
        super::write_flag(&dir, &f, true).unwrap();
        assert!(f.exists());
        super::write_flag(&dir, &f, false).unwrap();
        assert!(!f.exists());
        // zaten kapalıyken bir daha kapatmak hata vermesin
        super::write_flag(&dir, &f, false).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// (kayıtlı ayar, bu süreçte geçerli olan): ikisi farklıysa arayüz "yeniden başlat" diyor
#[tauri::command]
fn low_memory_get() -> (bool, bool) {
    (low_mem_flag().exists(), low_mem_mode())
}

#[tauri::command]
fn low_memory_set(on: bool) -> Result<(), String> {
    set_low_mem_mode(on).map_err(|e| e.to_string())
}

/// Ana pencereyi kurar. Az bellek modunda WebView2'ye düşük cihaz modunu ve daha küçük JS yığınını da
/// söylüyoruz: önbellekleri küçülür, bunun bedeli ara ara biraz daha yavaş çizim.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn build_main(app: &AppHandle) {
    build_webview(app, "main", None);
}

/// tauri.conf.json'daki "main" ayarlarıyla bir WebView penceresi kurar. `canli` verilirse o pencere
/// yerel ana pencerenin yanında açılan "canlı" penceredir: web arayüzü o rotayla, kenar çubuğu olmadan açılır.
fn build_webview(app: &AppHandle, label: &str, canli: Option<&str>) {
    let conf = app.config().app.windows.iter().find(|w| w.label == "main").cloned().map(|mut c| {
        c.label = label.to_string();
        c
    });
    let built = match conf {
        Some(conf) => WebviewWindowBuilder::from_config(app, &conf).and_then(|b| {
            let b = if low_mem_mode() {
                let base = conf.additional_browser_args.clone().unwrap_or_default();
                b.additional_browser_args(&format!(
                    "{} --enable-low-end-device-mode",
                    base.replace("--max-old-space-size=128", "--max-old-space-size=64")
                ))
            } else {
                b
            };
            let b = match canli {
                // Gizli kuruluyor; web arayüzü ilk ekranı çizince (canli_hazir) gösterilip yerel gizlenecek.
                Some(rota) => b.initialization_script(&canli_betigi(rota)).visible(false),
                None => b,
            };
            // İlk karede beyaz parlama olmasın: arka plan uygulamanın koyu zemini (--ink).
            let b = b.background_color(tauri::window::Color(10, 13, 20, 255));
            b.build()
        }),
        None => WebviewWindowBuilder::new(app, label, WebviewUrl::default()).build(),
    };
    match built {
        Ok(w) => {
            apply_icon(&w);
            allow_media(&w);
            #[cfg(windows)]
            if let Ok(h) = w.hwnd() {
                native::gecis_animasyonu_kapat(h.0 as isize);
            }
        }
        #[cfg(not(target_os = "macos"))]
        Err(e) => native::hatalar::ekle("uygulama", &format!("Pencere açılamadı: {e}")),
        #[cfg(target_os = "macos")]
        Err(_) => {}
    }
}

/// Canlı pencereye açılışta verilen küçük betik: hangi ekranla açılacağı ve yerel tarafta seçili dil.
fn canli_betigi(rota: &str) -> String {
    let rota = serde_json::to_string(rota).unwrap_or_else(|_| "\"\"".into());
    #[cfg(not(target_os = "macos"))]
    let dil = native::ceviri::kod();
    #[cfg(target_os = "macos")]
    let dil = "tr";
    format!("window.__CANLI__ = {rota}; try {{ localStorage.setItem(\"rustsync.lang\", \"{dil}\"); }} catch (e) {{}}")
}

/// Canlı pencere kuruldu ama daha gösterilmedi (web arayüzü ilk ekranı çizince gösterilecek).
#[cfg(not(target_os = "macos"))]
static CANLI_BEKLIYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Canlı pencereyi yerelin yerine oturttuğumuzdaki yerel geometri, bir de canlı o andan beri taşındıysa
/// son konumu (Moved olayından). Bazı sistemler (pencere yöneticisi olmayan X11 mesela) canlının
/// konumunu sorunca yanlış söylüyor; kullanıcı hiç oynatmadıysa yerel tam eski yerine dönsün diye.
#[cfg(not(target_os = "macos"))]
static CANLI_TABAN: std::sync::Mutex<(Option<native::Geo>, Option<(i32, i32)>)> = std::sync::Mutex::new((None, None));

/// Canlı pencerenin şu anki yeri, yerele aktarılmak üzere.
#[cfg(not(target_os = "macos"))]
fn canli_geo(w: &tauri::WebviewWindow) -> Option<native::Geo> {
    if w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(false) {
        return None;
    }
    let b = w.inner_size().ok()?;
    let (taban, tasindi) = *CANLI_TABAN.lock().unwrap();
    let (x, y) = match (tasindi, taban) {
        (Some(k), _) => k,
        (None, Some(g)) => (g.x, g.y),
        (None, None) => w.outer_position().ok().map(|p| (p.x, p.y))?,
    };
    Some(native::Geo { x, y, w: b.width, h: b.height, buyuk: w.is_maximized().unwrap_or(false) })
}

#[cfg(not(target_os = "macos"))]
fn yerlestir(w: &tauri::WebviewWindow, g: native::Geo) {
    if g.buyuk {
        let _ = w.maximize();
    } else {
        let _ = w.unmaximize();
        let _ = w.set_position(tauri::PhysicalPosition::new(g.x, g.y));
        let _ = w.set_size(tauri::PhysicalSize::new(g.w, g.h));
    }
}

/// Sohbet, ses, ayarlar ve klasörün ayrıntılı sekmeleri gibi ekranları "canlı" WebView penceresinde
/// açar. Kullanıcı ikinci bir pencere görmesin diye canlı pencere yerelin tam yerine oturuyor ve yerel
/// gizleniyor; Genel sekmesine dönünce tersi oluyor (native_don). Pencere zaten varsa o ekrana geçer.
pub(crate) fn canli_ac(app: &AppHandle, rota: &str) {
    // yerel kapalıysa (tepside) da en son nerede durduysa orada açılsın, rastgele yerde değil;
    // ama canlı zaten öndeyse kullanıcının koyduğu yerde kalsın
    #[cfg(not(target_os = "macos"))]
    let geo = {
        let canli_onde = app.get_webview_window("canli").is_some_and(|w| w.is_visible().unwrap_or(false));
        if native::acik() || !canli_onde { native::geometri() } else { None }
    };
    #[cfg(not(target_os = "macos"))]
    if geo.is_some() {
        // Canlı zaten öndeyse (tepsiden ayarlar mesela) eski taban ve taşıma bilgisi kalsın.
        *CANLI_TABAN.lock().unwrap() = (geo, None);
    }
    if let Some(w) = app.get_webview_window("canli") {
        // Gizli bekleyen pencere varsa yenisini kurmuyoruz; anında geliyor. Önce ekranı değiştirsin,
        // sonra öne gelsin ki bir an eski ekran görünmesin.
        CANLI_NESIL.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let _ = w.emit("canli-git", rota);
        #[cfg(not(target_os = "macos"))]
        if let Some(g) = geo {
            yerlestir(&w, g);
        }
        let gorunur = w.is_visible().unwrap_or(false);
        #[cfg(not(target_os = "macos"))]
        if !CANLI_YUKLENDI.load(std::sync::atomic::Ordering::SeqCst) {
            // Isıtılan pencere daha yükleniyor: rota yükleme bitince verilir, sonra öne gelir.
            if CANLI_ISITILAN.lock().unwrap().as_deref() != Some(rota) {
                *CANLI_SONRAKI.lock().unwrap() = Some(rota.to_string());
            }
            CANLI_BEKLIYOR.store(true, std::sync::atomic::Ordering::SeqCst);
            canli_yedek(app.clone(), 3);
            return;
        }
        #[cfg(not(target_os = "macos"))]
        if !gorunur {
            // Web arayüzü yeni ekranı kurunca canli_hazir diyecek, o zaman öne gelir; demezse kısa süre sonra.
            CANLI_BEKLIYOR.store(true, std::sync::atomic::Ordering::SeqCst);
            let h = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(400));
                canli_goster(&h);
            });
            return;
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        #[cfg(not(target_os = "macos"))]
        native::gizle();
        return;
    }
    #[cfg(not(target_os = "macos"))]
    {
        CANLI_YUKLENDI.store(false, std::sync::atomic::Ordering::SeqCst);
        *CANLI_ISITILAN.lock().unwrap() = Some(rota.to_string());
    }
    build_webview(app, "canli", Some(rota));
    #[cfg(not(target_os = "macos"))]
    {
        if let (Some(w), Some(g)) = (app.get_webview_window("canli"), geo) {
            yerlestir(&w, g);
        }
        CANLI_BEKLIYOR.store(true, std::sync::atomic::Ordering::SeqCst);
        // Web arayüzü bir sebeple haber vermezse kullanıcı boşlukta kalmasın.
        canli_yedek(app.clone(), 3);
    }
    #[cfg(target_os = "macos")]
    if let Some(w) = app.get_webview_window("canli") {
        let _ = w.show();
    }
}

/// Canlı pencerenin her gizlenişinde artan sayı. Gizli canlı 10 dakika kullanılmazsa kapatılıyor (bellek
/// dönsün); arada yeniden açıldıysa sayı değiştiği için o eski zamanlayıcı dokunmuyor.
static CANLI_NESIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Canlı pencerenin web arayüzü ilk kez yüklendi mi (canli_hazir geldi mi). Önceden ısıtılan pencere
/// daha yüklenirken tıklanırsa yeni rotayı yükleme bitince veriyoruz (olay dinleyicisi o zaman kurulu).
#[cfg(not(target_os = "macos"))]
static CANLI_YUKLENDI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(not(target_os = "macos"))]
static CANLI_SONRAKI: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Isıtılan pencerenin hangi ekranla kurulduğu; tıklanan ekran aynıysa bir daha geçiş yapmaya gerek yok.
#[cfg(not(target_os = "macos"))]
static CANLI_ISITILAN: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Fare sohbet/etkinlik/ayarlar satırına geldi: canlı pencere yoksa gizli olarak şimdiden kurulsun.
/// Tıklama genelde 200-400 ms sonra geliyor; pencere o arada hazır olduğu için beklemeden açılıyor.
/// Tıklanmazsa 10 dakika sonra kapanır. Düşük bellek modunda hiç ısıtmıyoruz.
pub(crate) fn canli_isit(app: &AppHandle, rota: &str) {
    #[cfg(not(target_os = "macos"))]
    {
        if low_mem_mode() || app.get_webview_window("canli").is_some() {
            return;
        }
        CANLI_YUKLENDI.store(false, std::sync::atomic::Ordering::SeqCst);
        *CANLI_ISITILAN.lock().unwrap() = Some(rota.to_string());
        build_webview(app, "canli", Some(rota));
        let nesil = CANLI_NESIL.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(600));
            if let Some(w) = h.get_webview_window("canli") {
                if CANLI_NESIL.load(std::sync::atomic::Ordering::SeqCst) == nesil && !w.is_visible().unwrap_or(true) {
                    let _ = w.destroy();
                }
            }
        });
    }
    #[cfg(target_os = "macos")]
    let _ = (app, rota);
}

/// Canlı pencere haber vermezse yedek: 4 saniyede bir bakıyoruz. Sayfa daha yüklenmediyse (bilgisayar
/// yeni açılmış, WebView ilk kez kalkıyor) bekliyoruz, yerel pencere ekranda kalıyor. Eskiden 4. saniyede
/// boş pencereyi öne alıp yereli gizliyorduk: kullanıcı birkaç saniye simsiyah bir pencereye bakıyordu.
/// En çok `kalan` kez daha bekleyip yine de gösteriyoruz (hiç yüklenmezse boşlukta kalmasın).
#[cfg(not(target_os = "macos"))]
fn canli_yedek(h: AppHandle, kalan: u32) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        if kalan > 0 && !CANLI_YUKLENDI.load(std::sync::atomic::Ordering::SeqCst) && CANLI_BEKLIYOR.load(std::sync::atomic::Ordering::SeqCst) {
            canli_yedek(h, kalan - 1);
        } else {
            canli_goster(&h);
        }
    });
}

/// Bekleyen canlı pencereyi gösterir ve yereli gizler (bir kere).
#[cfg(not(target_os = "macos"))]
fn canli_goster(app: &AppHandle) {
    if !CANLI_BEKLIYOR.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if let Some(w) = app.get_webview_window("canli") {
        let _ = w.show();
        let _ = w.set_focus();
        // Yereli canlı pencere gerçekten çizilince gizliyoruz (web tarafı iki kare sonra canli_boyandi diyor).
        // Eskiden sabit 60 ms bekliyorduk; pencere ilk kez açılırken WebView o sürede çizemiyordu, arada
        // 300 ms kadar ekranda hiç pencere kalmıyordu (Linux'ta kaydedip gördüm). Haber gelmezse 600 ms sonra.
        let n = GIZLE_SIRA.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let _ = w.emit("canli-gosterildi", n);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(600));
            yereli_gizle(n);
        });
    }
}

/// Bekleyen "yereli gizle" isteğinin sırası; aynı gösterim için iki kere gizlemesin, eskisi yenisini bozmasın.
#[cfg(not(target_os = "macos"))]
static GIZLE_SIRA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(not(target_os = "macos"))]
static GIZLENEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(not(target_os = "macos"))]
fn yereli_gizle(n: u64) {
    use std::sync::atomic::Ordering::SeqCst;
    // sadece en son gösterimin isteği geçerli, o da bir kere
    if n != GIZLE_SIRA.load(SeqCst) || GIZLENEN.swap(n, SeqCst) == n {
        return;
    }
    native::gizle();
}

/// Canlı pencere öne geldikten sonra ilk karesini çizdi: yerel artık gizlenebilir.
#[tauri::command]
fn canli_boyandi(n: u64) {
    #[cfg(not(target_os = "macos"))]
    yereli_gizle(n);
    #[cfg(target_os = "macos")]
    let _ = n;
}

/// Canlı pencerenin web arayüzü ilk ekranını çizdi.
#[tauri::command]
fn canli_hazir(app: AppHandle) {
    #[cfg(not(target_os = "macos"))]
    {
        let ilk = !CANLI_YUKLENDI.swap(true, std::sync::atomic::Ordering::SeqCst);
        if ilk {
            if let Some(rota) = CANLI_SONRAKI.lock().unwrap().take() {
                // Isıtılmış pencere başka bir ekranla açılmıştı; asıl istenen ekrana geçsin, o hazır
                // olunca (yine canli_hazir) öne gelir.
                if let Some(w) = app.get_webview_window("canli") {
                    let _ = w.emit("canli-git", rota);
                    return;
                }
            }
        }
        canli_goster(&app);
    }
    #[cfg(target_os = "macos")]
    let _ = app;
}

/// Canlı pencerede klasörün Genel sekmesine geçildi: yerel pencere bu pencerenin yerinde açılır, bu
/// pencere kapanır (ses kanalındaysan sadece gizlenir, ses kesilmesin).
#[tauri::command]
fn native_don(app: AppHandle, window: tauri::WebviewWindow, klasor: Option<String>, uyeler: Option<bool>) {
    #[cfg(not(target_os = "macos"))]
    {
        if window.label() != "canli" {
            return;
        }
        let geo = canli_geo(&window);
        // bekleyen "yereli gizle" varsa geçersiz olsun, yoksa geri dönen yereli az sonra gizlerdi
        GIZLE_SIRA.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        native::don(geo, klasor.and_then(|k| k.parse().ok()), uyeler);
        let _ = app;
        // Yerel önce ekrana gelsin, arkadan bu çekilsin; arada masaüstü görünmesin. Eskiden ses kanalında
        // değilsek bu pencere kapatılıyordu, bir sonraki sohbete girişte baştan kuruluyordu (bir pencere
        // kapanıp yenisi açılıyor gibiydi). Artık gizli bekliyor, 10 dakika kullanılmazsa kapanıyor.
        let nesil = CANLI_NESIL.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            let _ = window.hide();
            // Gizli beklerken WebView2 önbelleklerini bıraksın; öne gelip odaklanınca normale dönüyor.
            set_low_memory(&window.as_ref().window(), true);
            let bekle = if low_mem_mode() { 0 } else { 600 };
            std::thread::sleep(std::time::Duration::from_secs(bekle));
            let ses = window.app_handle().state::<commands::VoiceActive>().0.load(std::sync::atomic::Ordering::SeqCst);
            if !ses && CANLI_NESIL.load(std::sync::atomic::Ordering::SeqCst) == nesil && !window.is_visible().unwrap_or(true) {
                let _ = window.destroy();
            }
        });
    }
    #[cfg(target_os = "macos")]
    let _ = (app, window, klasor, uyeler);
}

/// Yereldeki üye paneli açık mı; canlı pencere açılırken aynı hâle getiriyor.
#[tauri::command]
fn native_uyeler() -> Option<bool> {
    #[cfg(not(target_os = "macos"))]
    {
        Some(native::uyeler())
    }
    #[cfg(target_os = "macos")]
    {
        None
    }
}

/// Pencereyi gösterir; kapatılmışsa yeniden oluşturur. Windows ve Linux'ta ana pencere yerel (Slint).
fn show_window(app: &AppHandle) {
    #[cfg(not(target_os = "macos"))]
    {
        // Şu an önde canlı pencere varsa (yerel gizli) onu getir; iki pencere açılmasın.
        if let Some(w) = app.get_webview_window("canli") {
            if w.is_visible().unwrap_or(false) {
                let _ = w.unminimize();
                let _ = w.set_focus();
                return;
            }
        }
        native::goster();
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        build_main(app);
    }
}

/// Canlı pencere arkadayken olan bir şeyi (mikrofon kapandı gibi) yerelde bildirim olarak göster.
#[tauri::command]
fn native_bildir(yazi: String, anahtar: Option<String>) {
    #[cfg(not(target_os = "macos"))]
    native::bildir(yazi, anahtar);
    #[cfg(target_os = "macos")]
    let _ = (yazi, anahtar);
}

/// Canlıdaki mikrofon ve kulaklık hâli değişti; yereldeki ses düğmeleri aynısını göstersin.
#[tauri::command]
fn native_ses_durum(muted: bool, deafened: bool) {
    #[cfg(not(target_os = "macos"))]
    native::ses_durum(muted, deafened);
    #[cfg(target_os = "macos")]
    let _ = (muted, deafened);
}

/// Canlı pencerede dil değişti: yerel pencere de aynı dile geçsin.
#[tauri::command]
fn native_dil(dil: String) {
    #[cfg(not(target_os = "macos"))]
    native::native_dil(dil);
    #[cfg(target_os = "macos")]
    let _ = dil;
}

/// Canlı pencerede klasör ya da ayar değişti: yerel pencere yeniden okusun.
#[tauri::command]
fn native_yenile() {
    #[cfg(not(target_os = "macos"))]
    native::yenile();
}

/// Yerel pencerenin hata kaydı (Hatalar ekranı web tarafındakilerle birleştirir).
#[tauri::command]
fn native_hatalar_al() -> serde_json::Value {
    #[cfg(not(target_os = "macos"))]
    return serde_json::to_value(native::hatalar::hepsi()).unwrap_or_default();
    #[cfg(target_os = "macos")]
    serde_json::Value::Array(vec![])
}

fn level_of(s: &FolderState) -> Option<TrayLevel> {
    Some(match s {
        FolderState::Synced { .. } | FolderState::Idle => TrayLevel::Synced,
        FolderState::Waiting { .. } | FolderState::Syncing | FolderState::Pending { .. } => TrayLevel::Busy,
        FolderState::Conflict { .. } | FolderState::PeerConflict | FolderState::Error { .. } | FolderState::DiskFull { .. } => TrayLevel::Conflict,
        FolderState::Manual { .. } => TrayLevel::Synced,
        FolderState::Paused { .. } | FolderState::WaitingWifi { .. } => TrayLevel::Paused,
        FolderState::PeerOffline => TrayLevel::Offline,
    })
}

/// Ekip değişince klasör durumları sıfırlanır; tepsi yeni ekibin olaylarıyla yeniden dolar.
pub(crate) fn reset_tray(app: &AppHandle) {
    if let Some(tray) = app.try_state::<TrayState>() {
        tray.per_folder.lock().unwrap().clear();
        *tray.shown.lock().unwrap() = None;
        let _ = tray.icon.set_tooltip(Some("RustSync"));
    }
}

pub(crate) fn update_tray(app: &AppHandle, ev: &EngineEvent) {
    let Some(tray) = app.try_state::<TrayState>() else { return };
    let EngineEvent::State { folder, state } = ev else { return };
    let Some(l) = level_of(state) else { return };
    let worst = {
        let mut m = tray.per_folder.lock().unwrap();
        m.insert(folder.to_string(), l);
        m.values().copied().max().unwrap_or(TrayLevel::Synced)
    };
    // Durum olayı çok sık geliyor; seviye değişmediyse PNG çözüp tepsiye yazmaya gerek yok
    {
        let mut shown = tray.shown.lock().unwrap();
        if *shown == Some(worst) {
            return;
        }
        *shown = Some(worst);
    }
    let (bytes, tip) = match worst {
        TrayLevel::Synced => (TRAY_SYNCED, "RustSync — senkron"),
        TrayLevel::Paused => (TRAY_OFFLINE, "RustSync — senkron duraklatıldı"),
        TrayLevel::Busy => (TRAY_BUSY, "RustSync — senkronlanıyor"),
        TrayLevel::Conflict => (TRAY_CONFLICT, "RustSync — dikkat gerekiyor"),
        TrayLevel::Offline => (TRAY_OFFLINE, "RustSync — arkadaşın çevrim dışı"),
    };
    if let Ok(img) = Image::from_bytes(bytes) {
        let _ = tray.icon.set_icon(Some(img));
    }
    let _ = tray.icon.set_tooltip(Some(tip));
}

/// Açılış hatasını kullanıcıya göster. Kurulum kancası ana iş parçacığında çalışıyor; eklentinin
/// bekleyen diyaloğu orada kilitleniyordu, o yüzden Windows'ta doğrudan sistemin kutusunu açıyoruz.
fn acilis_hatasi_goster(yazi: &str) {
    eprintln!("{yazi}");
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (metin, baslik) = (w(yazi), w("RustSync"));
        // 0x10: hata simgesi
        unsafe { MessageBoxW(0, metin.as_ptr(), baslik.as_ptr(), 0x10) };
    }
}

fn main() {
    cokme::kur();
    deneme::baslat();
    // Ana iş parçacığı da tokio'ya bağlı olsun. Senkron komutlar ve yerel pencerenin geri çağrıları burada
    // koşuyor; içlerinden biri tokio::spawn'a varınca "çalışma zamanı yok" paniğiyle bütün uygulama
    // kapanıyordu (ekran paylaşımındaki eski çökme de buydu). Bekçi uygulama boyunca yaşıyor.
    let rt = tauri::async_runtime::handle().inner().clone();
    let _tokio = rt.enter();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // Gezginden "sürüm geçmişi" ile gelindiyse doğrudan o ekranı aç; önce yereli gösterince
            // yerel bir an görünüp kayboluyordu.
            #[cfg(not(target_os = "macos"))]
            if explorer::open_from_args(app, &args) {
                canli_ac(app, "surum");
            } else {
                show_window(app);
            }
            #[cfg(target_os = "macos")]
            {
                show_window(app);
                explorer::open_from_args(app, &args);
            }
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            app.manage(commands::VoiceActive(std::sync::atomic::AtomicBool::new(false)));
            app.manage(commands::PushToTalk::default());
            app.manage(share::NativeShare::default());
            // Ctrl+Alt+Esc: paylaşılan pencere tam ekran olsa bile uzaktan kontrolü hemen geri alır.
            {
                let h = app.handle().clone();
                rustsync_capture::input::revoke_hotkey(move || {
                    h.state::<share::NativeShare>().release_input();
                    if let Some(e) = h.state::<profile::EngineSlot>().engine() {
                        if e.control_state().controller.is_some() {
                            e.control_revoke();
                        }
                    }
                });
            }
            // Gezgin'den "Sürüm geçmişi" ile açıldıysa arayüz hazır olunca o dosyayı göstersin.
            let args: Vec<String> = std::env::args().collect();
            app.manage(explorer::PendingHistory(Mutex::new(explorer::history_arg(&args))));
            std::thread::spawn(explorer::register_context_menu);

            let open = MenuItem::with_id(app, "open", "Aç", true, None::<&str>)?;
            let sync = MenuItem::with_id(app, "sync", "Şimdi senkronla", true, None::<&str>)?;
            let pause = Submenu::with_items(
                app,
                "Senkronu duraklat",
                true,
                &[
                    &MenuItem::with_id(app, "pause:1800", "30 dakika", true, None::<&str>)?,
                    &MenuItem::with_id(app, "pause:3600", "1 saat", true, None::<&str>)?,
                    &MenuItem::with_id(app, "pause:10800", "3 saat", true, None::<&str>)?,
                    &MenuItem::with_id(app, "pause:0", "Ben sürdürene kadar", true, None::<&str>)?,
                    &PredefinedMenuItem::separator(app)?,
                    &MenuItem::with_id(app, "resume", "Senkronu sürdür", true, None::<&str>)?,
                ],
            )?;
            let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &sync, &pause, &quit])?;
            let icon = TrayIconBuilder::with_id("tray")
                .icon(Image::from_bytes(TRAY_OFFLINE)?)
                .tooltip("RustSync")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, ev| match ev.id().as_ref() {
                    "open" => show_window(app),
                    "sync" => {
                        let Some(eng) = app.state::<profile::EngineSlot>().engine() else { return };
                        tauri::async_runtime::spawn(async move {
                            for f in eng.settings().folders {
                                eng.sync_now(f.id).await;
                            }
                        });
                    }
                    "resume" => {
                        if let Some(eng) = app.state::<profile::EngineSlot>().engine() {
                            let _ = eng.resume_sync();
                        }
                    }
                    id if id.starts_with("pause:") => {
                        let secs = id["pause:".len()..].parse::<u64>().unwrap_or(0);
                        if let Some(eng) = app.state::<profile::EngineSlot>().engine() {
                            let _ = eng.pause_sync(secs);
                        }
                    }
                    "quit" => {
                        // Çıkmadan önce motoru düzgün kapat (süren senkron yarım kalmasın).
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Some(e) = app.state::<profile::EngineSlot>().engine() {
                                let _ = tokio::time::timeout(std::time::Duration::from_secs(5), e.shutdown()).await;
                            }
                            app.exit(0);
                        });
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        show_window(tray.app_handle());
                    }
                })
                .build(app)?;
            app.manage(TrayState { icon, per_folder: Mutex::new(HashMap::new()), shown: Mutex::new(None) });

            // Pencereyi kendimiz kuruyoruz; --hidden ile (bilgisayar açılınca) başladıysa hiç kurmuyoruz,
            // eskiden kurup hemen yok ediyorduk, WebView boşuna bir kere ayağa kalkıyordu.
            let gizli = std::env::args().any(|a| a == "--hidden");
            // Seçili ekibin motoru (gerekirse eski tek ekipli veri ilk profile taşınır). Yerel pencereden
            // ÖNCE: arayüz iş parçacığı açılır açılmaz EngineSlot'a bakıyor, yoksa Windows'ta yarış kaybedip
            // "state() called before manage()" diye çöküyordu (0.9.32'de açılmama sebebi buydu).
            if let Err(e) = profile::start(app.handle(), rename::data_dir()) {
                // Eskiden burada hiç pencere çıkmadan kapanıyordu; kullanıcı neden açılmadığını bilmiyordu.
                // En azından ne olduğunu ve verinin nerede durduğunu söyleyelim, sonra kapanalım.
                let yer = rename::data_dir();
                // macOS'ta yerel pencere (ve dil ayarı) yok; orada dil dosyasına kendimiz bakıyoruz.
                #[cfg(not(target_os = "macos"))]
                let ing = {
                    native::ceviri::yukle();
                    native::ceviri::ingilizce()
                };
                #[cfg(target_os = "macos")]
                let ing = std::fs::read_to_string(yer.join("dil")).is_ok_and(|s| s.trim() == "en");
                let yazi = if ing {
                    format!("RustSync couldn't open its settings: {e:#}\n\nYour files and history weren't touched. The data folder is:\n{}", yer.display())
                } else {
                    format!("RustSync ayarlarını açamadı: {e:#}\n\nDosyalarına ve geçmişine dokunulmadı. Veri klasörü:\n{}", yer.display())
                };
                acilis_hatasi_goster(&yazi);
                return Err(e.to_string().into());
            }

            #[cfg(not(target_os = "macos"))]
            {
                // gezginden sürüm geçmişiyle açıldıysa yerel gizli başlasın, sadece o ekran gelsin
                let gecmis = app.state::<explorer::PendingHistory>().0.lock().unwrap().is_some();
                native::baslat(app.handle(), !gizli && !gecmis);
                if gecmis {
                    canli_ac(app.handle(), "surum");
                }
            }
            #[cfg(target_os = "macos")]
            if !gizli {
                build_main(app.handle());
            }
            let h = app.handle().clone();
            std::thread::spawn(move || rename::cleanup_old_install(&h));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            low_memory_get,
            low_memory_set,
            native_dil,
            native_bildir,
            native_ses_durum,
            native_yenile,
            native_hatalar_al,
            canli_hazir,
            canli_boyandi,
            native_don,
            native_uyeler,
            commands::get_settings,
            commands::sync_now,
            commands::add_folder,
            commands::remove_folder,
            commands::get_history,
            commands::get_file_history,
            commands::locate_path,
            explorer::take_pending_history,
            commands::ptt_watch,
            commands::ptt_stop,
            commands::get_file_diff,
            commands::get_conflicts,
            commands::resolve_conflicts,
            commands::restore,
            commands::get_deleted,
            commands::search_files,
            commands::get_file_bytes,
            commands::get_pairing_code,
            commands::pair_join,
            commands::set_debounce,
            commands::get_ignore,
            commands::set_ignore,
            commands::get_repo_size,
            commands::get_folder_size,
            commands::selective_tree,
            commands::screen_subscribe,
            commands::screen_start,
            commands::screen_stop,
            commands::screen_watch,
            commands::screen_request_key,
            commands::screen_send,
            commands::camera_start,
            commands::camera_stop,
            commands::camera_watched,
            commands::camera_watch,
            commands::camera_request_key,
            commands::camera_send,
            commands::coedit_open,
            commands::coedit_update,
            commands::coedit_aware,
            commands::coedit_close,
            commands::link_create,
            commands::link_list,
            commands::link_revoke,
            commands::link_forget,
            commands::link_looks,
            commands::link_peek,
            commands::link_receive,
            commands::link_reveal,
            commands::control_state,
            commands::control_request,
            commands::control_release,
            commands::control_answer,
            commands::control_trusted,
            commands::set_control_trusted,
            commands::control_revoke,
            commands::control_input,
            share::screen_sources,
            share::screen_thumb,
            share::screen_share_start,
            share::screen_audio_start,
            share::screen_audio_stop,
            share::screen_audio_send,
            share::screen_self_view,
            share::screen_self_view_off,
            share::screen_self_key,
            commands::get_local_exclude,
            commands::set_local_exclude,
            commands::lock_file,
            commands::unlock_file,
            commands::get_team,
            commands::create_team,
            commands::rename_team,
            commands::create_invite,
            commands::cancel_invite,
            commands::join_team,
            commands::remove_member,
            commands::leave_team,
            commands::send_chat,
            commands::edit_chat,
            commands::delete_chat,
            commands::react_chat,
            commands::get_chat,
            commands::search_chat,
            commands::send_chat_attachment,
            commands::send_chat_file,
            commands::read_attachment,
            commands::save_attachment,
            commands::set_role,
            commands::set_team_settings,
            commands::set_role_perms,
            commands::invite_qr,
            commands::set_auto_sync,
            commands::pause_sync,
            commands::get_speed_limits,
            commands::set_speed_limits,
            commands::resume_sync,
            commands::get_pause,
            commands::voice_join,
            commands::voice_leave,
            commands::voice_send,
            commands::open_folder,
            commands::open_support,
            commands::reveal_file,
            commands::unshare_folder,
            commands::join_shared,
            commands::browse,
            commands::voice_stats,
            commands::voice_ipc_stats,
            profile::list_profiles,
            profile::switch_profile,
            profile::new_profile,
            profile::cancel_new_profile,
            profile::confirm_new_profile,
            profile::forget_profile,
            profile::forget_folder,
            profile::folder_states,
        ])
        .on_window_event(|window, event| match event {
            // Ses kanalındayken pencereyi kapatmak sesi kesmesin: gizle (ve belleği bıraktır).
            tauri::WindowEvent::CloseRequested { api, .. } => {
                // Canlı kapanınca yeri unutulmasın; tepsiden açınca yerel aynı yerde gelsin.
                #[cfg(not(target_os = "macos"))]
                if let Some(w) = window.app_handle().get_webview_window(window.label()).filter(|w| w.label() == "canli") {
                    native::geo_yaz(false, canli_geo(&w));
                }
                let active = window.state::<commands::VoiceActive>().0.load(std::sync::atomic::Ordering::SeqCst);
                if active {
                    api.prevent_close();
                    let _ = window.hide();
                    set_low_memory(window, true);
                }
            }
            #[cfg(not(target_os = "macos"))]
            tauri::WindowEvent::Moved(k) if window.label() == "canli" => {
                CANLI_TABAN.lock().unwrap().1 = Some((k.x, k.y));
            }
            // Eskiden her odak kaybında belleği kıstırıyorduk; geri dönünce arayüz baştan ısınıyor,
            // takılma oluyordu. Artık sadece simge durumuna küçülünce kısıyoruz, öne gelince açıyoruz.
            tauri::WindowEvent::Focused(true) => set_low_memory(window, false),
            tauri::WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => set_low_memory(window, true),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("RustSync başlatılamadı");

    app.run(|_app, ev| {
        // Pencere kapanınca uygulama tepside yaşamaya devam eder; pencere (ve WebView) yok edilir.
        if let RunEvent::ExitRequested { api, code: None, .. } = ev {
            api.prevent_exit();
        }
    });
}
