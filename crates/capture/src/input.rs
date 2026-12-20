//! Uzaktan kontrol: izleyenin fare ve klavye olaylarını paylaşan bilgisayarda gerçek girdiye çeviriyoruz.
//!
//! Konumlar paylaşılan pencereye ya da ekrana göre 0…1 arası geliyor; burada o pencerenin o anki yerine
//! oturtuyoruz. Tuşlar `KeyboardEvent.code` adıyla (fiziksel tuş) geliyor, tarama koduna (scancode)
//! çeviriyoruz. Böylece harfi klavye düzeni değil paylaşanın kendi düzeni belirliyor; Türkçe Q'da
//! "ğ" tuşu "ğ" yazıyor. Windows dışında her şey sessizce boşa düşüyor.

use std::collections::HashSet;

/// İzleyenden gelen, ayıklanmış bir olay.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// Paylaşılan yüzeyde 0…1 arası konum.
    Move { x: f32, y: f32 },
    /// 0 sol, 1 sağ, 2 orta, 3 geri, 4 ileri.
    Button { b: u8, down: bool },
    /// 120 = bir tekerlek çentiği; `dy` pozitifse yukarı, `dx` pozitifse sağa.
    Wheel { dx: i32, dy: i32 },
    Key { code: String, down: bool },
    /// Telefon klavyesinden yazılan metin; harf harf Unicode olarak basılır (klavye düzeninden bağımsız).
    Text(String),
}

/// `KeyboardEvent.code` → (tarama kodu, genişletilmiş mi). Windows tuşu bilerek yok: karşı taraf
/// başlat menüsünü açıp ekranı kilitlemesin. Ctrl+Alt+Del zaten taklit edilemiyor.
pub fn scancode(code: &str) -> Option<(u16, bool)> {
    let n = |c: u16| Some((c, false));
    let e = |c: u16| Some((c, true));
    if let Some(l) = code.strip_prefix("Key") {
        let b = l.as_bytes();
        if b.len() != 1 || !b[0].is_ascii_uppercase() {
            return None;
        }
        // QWERTY sırasına göre tarama kodları.
        const T: [u16; 26] = [
            0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16,
            0x2F, 0x11, 0x2D, 0x15, 0x2C,
        ];
        return n(T[(b[0] - b'A') as usize]);
    }
    if let Some(d) = code.strip_prefix("Digit") {
        let v: u16 = d.parse().ok().filter(|v| *v <= 9)?;
        return n(if v == 0 { 0x0B } else { 0x01 + v });
    }
    if let Some(f) = code.strip_prefix('F') {
        if let Ok(v) = f.parse::<u16>() {
            return match v {
                1..=10 => n(0x3A + v),
                11 => n(0x57),
                12 => n(0x58),
                _ => None,
            };
        }
    }
    if let Some(d) = code.strip_prefix("Numpad") {
        if let Ok(v) = d.parse::<u16>() {
            const P: [u16; 10] = [0x52, 0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0x48, 0x49];
            return P.get(v as usize).and_then(|c| n(*c));
        }
    }
    match code {
        "Escape" => n(0x01),
        "Minus" => n(0x0C),
        "Equal" => n(0x0D),
        "Backspace" => n(0x0E),
        "Tab" => n(0x0F),
        "BracketLeft" => n(0x1A),
        "BracketRight" => n(0x1B),
        "Enter" => n(0x1C),
        "ControlLeft" => n(0x1D),
        "Semicolon" => n(0x27),
        "Quote" => n(0x28),
        "Backquote" => n(0x29),
        "ShiftLeft" => n(0x2A),
        "Backslash" => n(0x2B),
        "Comma" => n(0x33),
        "Period" => n(0x34),
        "Slash" => n(0x35),
        "ShiftRight" => n(0x36),
        "NumpadMultiply" => n(0x37),
        "AltLeft" => n(0x38),
        "Space" => n(0x39),
        "CapsLock" => n(0x3A),
        "ScrollLock" => n(0x46),
        "NumpadSubtract" => n(0x4A),
        "NumpadAdd" => n(0x4E),
        "NumpadDecimal" => n(0x53),
        "IntlBackslash" => n(0x56),
        "IntlRo" => n(0x73),
        "IntlYen" => n(0x7D),
        "NumpadEnter" => e(0x1C),
        "ControlRight" => e(0x1D),
        "NumpadDivide" => e(0x35),
        "AltRight" => e(0x38),
        "Home" => e(0x47),
        "ArrowUp" => e(0x48),
        "PageUp" => e(0x49),
        "ArrowLeft" => e(0x4B),
        "ArrowRight" => e(0x4D),
        "End" => e(0x4F),
        "ArrowDown" => e(0x50),
        "PageDown" => e(0x51),
        "Insert" => e(0x52),
        "Delete" => e(0x53),
        "ContextMenu" => e(0x5D),
        _ => None,
    }
}

/// Dikdörtgen: sol, üst, sağ, alt (sağ/alt hariç), fiziksel piksel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Rect {
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
}

/// Paylaşılan yüzeydeki 0…1 konumu ekrandaki piksele çevirir.
pub fn to_pixel(x: f32, y: f32, target: Rect) -> (i32, i32) {
    let x = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.5 } as f64;
    let y = if y.is_finite() { y.clamp(0.0, 1.0) } else { 0.5 } as f64;
    let px = target.l as f64 + x * (target.w() - 1).max(0) as f64;
    let py = target.t as f64 + y * (target.h() - 1).max(0) as f64;
    (px.round() as i32, py.round() as i32)
}

/// Pikseli `SendInput`'un istediği 0…65535 sanal masaüstü koordinatına çevirir (çoklu ekranda da doğru).
pub fn to_absolute(px: i32, py: i32, desk: Rect) -> (i32, i32) {
    let f = |v: i32, lo: i32, len: i32| -> i32 {
        if len <= 1 {
            return 0;
        }
        let v = (v - lo).clamp(0, len - 1) as f64;
        ((v * 65535.0) / (len - 1) as f64).round() as i32
    };
    (f(px, desk.l, desk.w()), f(py, desk.t, desk.h()))
}

/// Paylaşılan kaynağa girdi basar; basılı kalan tuşları ve düğmeleri hatırlar ki kontrol bitince
/// hepsi bırakılsın (yoksa Shift basılı kalır, paylaşanın klavyesi garip davranır).
pub struct Injector {
    source: String,
    keys: HashSet<(u16, bool)>,
    buttons: [bool; 5],
}

impl Injector {
    pub fn new(source: &str) -> Injector {
        Injector { source: source.to_string(), keys: HashSet::new(), buttons: [false; 5] }
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// Olayları sırayla uygular.
    pub fn apply(&mut self, events: &[Input]) {
        for ev in events {
            match ev {
                Input::Move { x, y } => {
                    if let Some(t) = target_rect(&self.source) {
                        sys::move_to(to_pixel(*x, *y, t));
                    }
                }
                Input::Button { b, down } => {
                    let i = *b as usize;
                    if i < 5 && self.buttons[i] != *down {
                        self.buttons[i] = *down;
                        sys::button(*b, *down);
                    }
                }
                Input::Wheel { dx, dy } => sys::wheel(*dx, *dy),
                Input::Key { code, down } => {
                    let Some(sc) = scancode(code) else { continue };
                    if *down {
                        self.keys.insert(sc);
                    } else if !self.keys.remove(&sc) {
                        // Basmadığımız tuşu bırakmayalım; paylaşanın kendi bastığını bozmasın.
                        continue;
                    }
                    sys::key(sc, *down);
                }
                Input::Text(t) => sys::text(t),
            }
        }
    }

    /// Basılı ne varsa bırakır. Kontrol bitince mutlaka çağrılır.
    pub fn release_all(&mut self) {
        for sc in self.keys.drain() {
            sys::key(sc, false);
        }
        for (i, d) in self.buttons.iter_mut().enumerate() {
            if *d {
                *d = false;
                sys::button(i as u8, false);
            }
        }
    }

    /// Şu an basılı tuş/düğme sayısı (testler için).
    pub fn held(&self) -> usize {
        self.keys.len() + self.buttons.iter().filter(|b| **b).count()
    }
}

impl Drop for Injector {
    fn drop(&mut self) {
        self.release_all();
    }
}

/// Paylaşılan pencerenin ya da ekranın şu anki yeri. Pencere simge durumundaysa `None`.
pub fn target_rect(source: &str) -> Option<Rect> {
    sys::target_rect(source)
}

/// Kontrolü her durumda geri alma kısayolu: Ctrl+Alt+Esc. Paylaşılan pencere tam ekransa ve RustSync
/// görünmüyorsa bile çalışsın diye sistem genelinde kaydediyoruz. Kayıt olmazsa (başka uygulama almışsa)
/// `false` döner, uygulamadaki düğme yine çalışır.
pub fn revoke_hotkey(on_press: impl Fn() + Send + 'static) -> bool {
    sys::revoke_hotkey(Box::new(on_press))
}

#[cfg(windows)]
mod sys {
    use super::Rect;
    use std::ffi::c_void;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY, VK_ESCAPE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetMessageW, GetSystemMetrics, IsIconic, IsWindow, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        WM_HOTKEY,
    };

    fn send(inputs: &[INPUT]) {
        unsafe {
            SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }
    }

    fn desk() -> Rect {
        unsafe {
            let l = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let t = GetSystemMetrics(SM_YVIRTUALSCREEN);
            Rect { l, t, r: l + GetSystemMetrics(SM_CXVIRTUALSCREEN), b: t + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
        }
    }

    pub fn move_to(p: (i32, i32)) {
        let (x, y) = super::to_absolute(p.0, p.1, desk());
        send(&[mouse(x, y, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)]);
    }

    pub fn button(b: u8, down: bool) {
        let (flags, data) = match (b, down) {
            (0, true) => (MOUSEEVENTF_LEFTDOWN, 0),
            (0, false) => (MOUSEEVENTF_LEFTUP, 0),
            (1, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
            (1, false) => (MOUSEEVENTF_RIGHTUP, 0),
            (2, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
            (2, false) => (MOUSEEVENTF_MIDDLEUP, 0),
            (3, true) => (MOUSEEVENTF_XDOWN, 1),
            (3, false) => (MOUSEEVENTF_XUP, 1),
            (4, true) => (MOUSEEVENTF_XDOWN, 2),
            (4, false) => (MOUSEEVENTF_XUP, 2),
            _ => return,
        };
        send(&[mouse(0, 0, data, flags)]);
    }

    pub fn wheel(dx: i32, dy: i32) {
        if dy != 0 {
            send(&[mouse(0, 0, dy, MOUSEEVENTF_WHEEL)]);
        }
        if dx != 0 {
            send(&[mouse(0, 0, dx, MOUSEEVENTF_HWHEEL)]);
        }
    }

    /// Metni Unicode olarak basar: her UTF-16 birimi için bir bas-bırak. Emoji gibi iki birimlik
    /// harfler de böyle doğru çıkıyor.
    pub fn text(t: &str) {
        let mut v = Vec::new();
        for u in t.encode_utf16() {
            for up in [false, true] {
                let mut flags: KEYBD_EVENT_FLAGS = KEYEVENTF_UNICODE;
                if up {
                    flags |= KEYEVENTF_KEYUP;
                }
                v.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: u, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
                });
            }
        }
        if !v.is_empty() {
            send(&v);
        }
    }

    pub fn key(sc: (u16, bool), down: bool) {
        let mut flags: KEYBD_EVENT_FLAGS = KEYEVENTF_SCANCODE;
        if sc.1 {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        let i = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: sc.0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        send(&[i]);
    }

    pub fn target_rect(source: &str) -> Option<Rect> {
        let (kind, v) = source.split_once(':')?;
        let v: isize = v.parse().ok()?;
        unsafe {
            match kind {
                "w" => {
                    let h = HWND(v as *mut c_void);
                    if !IsWindow(Some(h)).as_bool() || IsIconic(h).as_bool() {
                        return None;
                    }
                    // Gölgesiz gerçek çerçeve; yakalanan görüntü de bu.
                    let mut r = RECT::default();
                    DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut c_void, std::mem::size_of::<RECT>() as u32).ok()?;
                    let r = Rect { l: r.left, t: r.top, r: r.right, b: r.bottom };
                    (r.w() > 0 && r.h() > 0).then_some(r)
                }
                "m" => {
                    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                    if !GetMonitorInfoW(HMONITOR(v as *mut c_void), &mut mi).as_bool() {
                        return None;
                    }
                    let r = mi.rcMonitor;
                    Some(Rect { l: r.left, t: r.top, r: r.right, b: r.bottom })
                }
                _ => None,
            }
        }
    }

    pub fn revoke_hotkey(cb: Box<dyn Fn() + Send>) -> bool {
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new().name("kontrol-kisayol".into()).spawn(move || unsafe {
            let ok = RegisterHotKey(None, 0x5253, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_ESCAPE.0 as u32).is_ok();
            let _ = tx.send(ok);
            if !ok {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_HOTKEY {
                    cb();
                }
            }
        });
        spawned.is_ok() && rx.recv().unwrap_or(false)
    }
}

#[cfg(not(windows))]
mod sys {
    use super::Rect;
    pub fn move_to(_: (i32, i32)) {}
    pub fn button(_: u8, _: bool) {}
    pub fn wheel(_: i32, _: i32) {}
    pub fn key(_: (u16, bool), _: bool) {}
    pub fn text(_: &str) {}
    pub fn target_rect(_: &str) -> Option<Rect> {
        None
    }
    pub fn revoke_hotkey(_: Box<dyn Fn() + Send>) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_specials_map_to_scancodes() {
        assert_eq!(scancode("KeyQ"), Some((0x10, false)));
        assert_eq!(scancode("KeyA"), Some((0x1E, false)));
        assert_eq!(scancode("KeyZ"), Some((0x2C, false)));
        assert_eq!(scancode("KeyM"), Some((0x32, false)));
        assert_eq!(scancode("Digit1"), Some((0x02, false)));
        assert_eq!(scancode("Digit9"), Some((0x0A, false)));
        assert_eq!(scancode("Digit0"), Some((0x0B, false)));
        assert_eq!(scancode("F1"), Some((0x3B, false)));
        assert_eq!(scancode("F10"), Some((0x44, false)));
        assert_eq!(scancode("F12"), Some((0x58, false)));
        assert_eq!(scancode("Numpad7"), Some((0x47, false)));
        assert_eq!(scancode("Numpad0"), Some((0x52, false)));
        assert_eq!(scancode("ArrowLeft"), Some((0x4B, true)));
        assert_eq!(scancode("Delete"), Some((0x53, true)));
        assert_eq!(scancode("AltRight"), Some((0x38, true)));
        // Türkçe Q'daki ğ, ü, ş, i, ö, ç tuşlarının fiziksel yerleri.
        for c in ["BracketLeft", "BracketRight", "Semicolon", "Quote", "Comma", "Period", "Backslash", "IntlBackslash"] {
            assert!(scancode(c).is_some(), "{c}");
        }
    }

    #[test]
    fn unknown_and_blocked_keys_are_dropped() {
        for c in ["MetaLeft", "MetaRight", "", "Key", "KeyAA", "Keya", "Digit10", "F13", "F0", "Numpad10", "../x", "Power"] {
            assert_eq!(scancode(c), None, "{c}");
        }
    }

    #[test]
    fn all_letter_scancodes_are_unique() {
        let mut s = HashSet::new();
        for c in b'A'..=b'Z' {
            assert!(s.insert(scancode(&format!("Key{}", c as char)).unwrap()));
        }
    }

    #[test]
    fn position_maps_inside_window() {
        let w = Rect { l: 100, t: 50, r: 1380, b: 770 };
        assert_eq!(to_pixel(0.0, 0.0, w), (100, 50));
        assert_eq!(to_pixel(1.0, 1.0, w), (1379, 769));
        assert_eq!(to_pixel(0.5, 0.5, w), (740, 410));
        // Dışarı taşan ve bozuk değerler pencerede kalır.
        assert_eq!(to_pixel(-3.0, 7.0, w), (100, 769));
        assert_eq!(to_pixel(f32::NAN, f32::INFINITY, w), (740, 410));
    }

    #[test]
    fn absolute_covers_multi_monitor_desktop() {
        // Sol ekran -1920'den başlıyor, sağdaki 0'dan; toplam 3840x1080.
        let d = Rect { l: -1920, t: 0, r: 1920, b: 1080 };
        assert_eq!(to_absolute(-1920, 0, d), (0, 0));
        assert_eq!(to_absolute(1919, 1079, d), (65535, 65535));
        let (x, _) = to_absolute(0, 540, d);
        assert!((32700..=32800).contains(&x), "{x}");
        // Masaüstü dışı kenara yapışır.
        assert_eq!(to_absolute(-5000, -10, d), (0, 0));
        assert_eq!(to_absolute(1, 1, Rect { l: 0, t: 0, r: 1, b: 1 }), (0, 0));
    }

    #[test]
    fn injector_tracks_and_releases_held_input() {
        let mut j = Injector::new("w:0");
        j.apply(&[
            Input::Key { code: "ShiftLeft".into(), down: true },
            Input::Key { code: "KeyA".into(), down: true },
            Input::Button { b: 0, down: true },
            Input::Button { b: 9, down: true },
            Input::Key { code: "MetaLeft".into(), down: true },
        ]);
        assert_eq!(j.held(), 3);
        // Basmadığımız tuşu bırakmak bir şey değiştirmez.
        j.apply(&[Input::Key { code: "KeyB".into(), down: false }, Input::Key { code: "KeyA".into(), down: false }]);
        assert_eq!(j.held(), 2);
        j.release_all();
        assert_eq!(j.held(), 0);
    }
}
