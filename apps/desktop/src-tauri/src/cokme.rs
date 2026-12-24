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
    if let Ok(b) = std::fs::read(yedek()) {
        // Çökme anında yazılan satır yarım kalmış olabilir; bozuk harf yüzünden hepsini kaybetmeyelim.
        let s = String::from_utf8_lossy(&b);
        for l in s.lines().map(|l| l.trim_end_matches('\u{FFFD}')).filter(|l| !l.trim().is_empty()).take(20) {
            // Satır "@<ms> mesaj" diye başlıyorsa o an çöktü; yoksa (eski kayıt) şimdiki zaman.
            let (at, m) = l
                .strip_prefix('@')
                .and_then(|r| r.split_once(' '))
                .and_then(|(z, m)| z.parse::<i64>().ok().map(|z| (z, m)))
                .unwrap_or((chrono::Utc::now().timestamp_millis(), l));
            crate::native::hatalar::ekle_zamanla("uygulama", m, at);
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
    use std::fmt::Write as _;
    use std::sync::OnceLock;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HMODULE};
    use windows::Win32::Storage::FileSystem::{CreateFileW, WriteFile, FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, OPEN_ALWAYS};
    use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };

    /// cokme.log'un yolu, baştan hazır (UTF-16, sonu 0). Çökme anında bellek ayırmıyoruz: yığın bozulmuşsa
    /// ayırma kilitlenip uygulamayı kapanmak yerine askıda bırakabilirdi.
    static YOL: OnceLock<Vec<u16>> = OnceLock::new();

    pub fn kur() {
        let y = super::yedek();
        let _ = YOL.set(y.as_os_str().encode_wide_z());
        // SAFETY: süreç genelinde tek süzgeç; öncekini bilerek eziyoruz (Tauri/WebView2 kendi süzgecini kurmuyor).
        unsafe {
            SetUnhandledExceptionFilter(Some(suzgec));
        }
    }

    trait Genis {
        fn encode_wide_z(&self) -> Vec<u16>;
    }
    impl Genis for std::ffi::OsStr {
        fn encode_wide_z(&self) -> Vec<u16> {
            use std::os::windows::ffi::OsStrExt;
            self.encode_wide().chain(std::iter::once(0)).collect()
        }
    }

    /// Yığında duran küçük metin tamponu (fmt::Write); sığmayanı kesiyor.
    struct Tampon {
        b: [u8; 600],
        n: usize,
    }
    impl std::fmt::Write for Tampon {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let k = s.len().min(self.b.len() - self.n);
            self.b[self.n..self.n + k].copy_from_slice(&s.as_bytes()[..k]);
            self.n += k;
            Ok(())
        }
    }

    /// Erişim ihlali gibi yerel bir çökme: kodu ve hangi DLL'in içinde olduğunu cokme.log'a yazıyoruz, bir
    /// sonraki açılışta Hatalar ekranına geçiyor. Süreci kurtarmaya çalışmıyoruz, Windows yine kapatır
    /// (0 = EXCEPTION_CONTINUE_SEARCH).
    unsafe extern "system" fn suzgec(p: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows geçerli bir işaretçi veriyor; yine de boşsa dokunmuyoruz.
        let Some(k) = (unsafe { p.as_ref() }).and_then(|e| unsafe { e.ExceptionRecord.as_ref() }) else { return 0 };
        let Some(yol) = YOL.get() else { return 0 };
        let kod = k.ExceptionCode.0 as u32;
        let adres = k.ExceptionAddress as usize;
        let mut t = Tampon { b: [0; 600], n: 0 };
        // Çökme anı (1601'den beri 100 ns → 1970'ten beri ms); bellek ayırmayan bir çağrı.
        // SAFETY: sadece saat okuyor.
        let ft = unsafe { GetSystemTimeAsFileTime() };
        let ms = (((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64) / 10_000).saturating_sub(11_644_473_600_000);
        let _ = write!(t, "@{ms} Uygulama çöktü ({} sürümü): Windows hata kodu {kod:#010X}, ", env!("CARGO_PKG_VERSION"));
        let mut m = HMODULE::default();
        // SAFETY: adres bir kod adresi; bayraklarla sadece hangi modüle ait olduğunu soruyoruz, sayaç artmıyor.
        let tamam = unsafe {
            GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(adres as *const u16), &mut m)
        };
        let mut ad = [0u16; 260];
        // SAFETY: tampon bizim, uzunluğu dilimden geliyor.
        let n = if tamam.is_ok() { (unsafe { GetModuleFileNameW(Some(m), &mut ad) }) as usize } else { 0 };
        if n > 0 {
            let ad = &ad[..n.min(260)];
            let bas = ad.iter().rposition(|&c| c == b'\\' as u16 || c == b'/' as u16).map_or(0, |i| i + 1);
            for c in char::decode_utf16(ad[bas..].iter().copied()) {
                let _ = t.write_char(c.unwrap_or('?'));
            }
            let _ = write!(t, "+{:#x}\r\n", adres.wrapping_sub(m.0 as usize));
        } else {
            let _ = write!(t, "{adres:#x}\r\n");
        }
        // SAFETY: yol 0 ile bitiyor; dosya tutamacı sadece burada kullanılıp kapanıyor.
        unsafe {
            if let Ok(h) = CreateFileW(PCWSTR(yol.as_ptr()), FILE_APPEND_DATA.0, FILE_SHARE_READ, None, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, None) {
                let _ = WriteFile(h, Some(&t.b[..t.n]), None, None);
                let _ = CloseHandle(h);
            }
        }
        0
    }
}
