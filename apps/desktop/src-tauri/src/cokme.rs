//! Çökme kaydı. Eskiden uygulama bir yerde patlayınca hiçbir iz kalmadan kapanıyordu; Eren "yayın açınca
//! çöküyo" dediğinde neyin patladığını bilemedik. Artık her panik ve Windows'ta yakalanmayan her hata
//! Hatalar ekranına düşüyor (uygulama kapansa bile dosyaya yazılıyor, bir sonraki açılışta görünüyor).

use std::io::Write;

/// Hatalar listesine ulaşamazsak (kilit o an tutuluyorsa ya da Mac'teysek) buraya yazıp sonra alıyoruz.
fn yedek() -> std::path::PathBuf {
    crate::rename::data_dir().join("cokme.log")
}

fn yaz(mesaj: &str) {
    #[cfg(not(target_os = "macos"))]
    if crate::native::hatalar::ekle_dene("uygulama", mesaj) {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(yedek()) {
        let _ = writeln!(f, "{}", mesaj.replace('\n', " "));
    }
}

/// Açılışta bir kere: panik kancası ve (Windows'ta) yakalanmayan hata süzgeci.
pub fn kur() {
    // Önceki açılışta yedeğe düşenler Hatalar ekranına geçsin.
    #[cfg(not(target_os = "macos"))]
    if let Ok(s) = std::fs::read_to_string(yedek()) {
        for l in s.lines().filter(|l| !l.trim().is_empty()).take(20) {
            crate::native::hatalar::ekle("uygulama", l);
        }
        let _ = std::fs::remove_file(yedek());
    }

    let onceki = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |bilgi| {
        let p = bilgi.payload();
        let mesaj = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "bilinmeyen hata".into());
        let yer = bilgi.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let is = std::thread::current().name().unwrap_or("adsız").to_string();
        yaz(&format!("Beklenmedik hata ({} sürümü, {is} iş parçacığı): {mesaj} [{yer}]", env!("CARGO_PKG_VERSION")));
        onceki(bilgi);
    }));

    #[cfg(windows)]
    yerel::kur();
}

#[cfg(windows)]
mod yerel {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };

    pub fn kur() {
        // SAFETY: süreç genelinde tek süzgeç; öncekini bilerek eziyoruz (Tauri/WebView2 kendi süzgecini kurmuyor).
        unsafe {
            SetUnhandledExceptionFilter(Some(suzgec));
        }
    }

    /// Erişim ihlali gibi yerel bir çökme: kodu ve hangi DLL'in içinde olduğunu yazıyoruz. Süreci
    /// kurtarmaya çalışmıyoruz, Windows yine kapatır (0 = EXCEPTION_CONTINUE_SEARCH).
    unsafe extern "system" fn suzgec(p: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows geçerli bir işaretçi veriyor; yine de boşsa dokunmuyoruz.
        let Some(k) = (unsafe { p.as_ref() }).and_then(|e| unsafe { e.ExceptionRecord.as_ref() }) else { return 0 };
        let kod = k.ExceptionCode.0 as u32;
        let adres = k.ExceptionAddress as usize;
        let mut m = HMODULE::default();
        let mut yer = format!("{adres:#x}");
        // SAFETY: adres bir kod adresi; bayraklarla sadece hangi modüle ait olduğunu soruyoruz, sayaç artmıyor.
        let tamam = unsafe {
            GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(adres as *const u16), &mut m)
        };
        if tamam.is_ok() {
            let mut ad = [0u16; 260];
            // SAFETY: tampon bizim, uzunluğu dilimden geliyor.
            let n = unsafe { GetModuleFileNameW(Some(m), &mut ad) } as usize;
            let yol = String::from_utf16_lossy(&ad[..n.min(ad.len())]);
            let dosya = yol.rsplit(['\\', '/']).next().unwrap_or(&yol).to_string();
            yer = format!("{dosya}+{:#x}", adres.wrapping_sub(m.0 as usize));
        }
        super::yaz(&format!("Uygulama çöktü ({} sürümü): Windows hata kodu {kod:#010X}, {yer}", env!("CARGO_PKG_VERSION")));
        0
    }
}
