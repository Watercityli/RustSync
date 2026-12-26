//! Sadece CI için: `RUSTSYNC_DENEME=yayin` ile açılınca uygulama, kendi içinde bir yayın denemesi yapar
//! (ekran yakalama + kodlama + bilgisayar sesi, iki kez aç-kapa) ve bir iş parçacığında bilerek panik
//! çıkarır. Böylece GitHub'ın Windows makinesinde gerçek uygulama sürecinde (WebView2 ve yerel pencere
//! açıkken) yayının çökmediği ve çökme kaydının çalıştığı görülüyor. Normal kullanımda hiç çalışmaz.

#[cfg(windows)]
pub fn baslat() {
    if std::env::var("RUSTSYNC_DENEME").as_deref() != Ok("yayin") {
        return;
    }
    std::thread::spawn(|| {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        use std::time::Duration;

        #[derive(Default)]
        struct Sayac(AtomicUsize);
        impl rustsync_capture::Sink for Sayac {
            fn info(&self, _: &rustsync_capture::StreamInfo) {}
            fn chunk(&self, _: &rustsync_capture::Chunk) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
            fn wanted(&self) -> bool {
                true
            }
            fn ended(&self, _: rustsync_capture::EndReason) {}
        }

        std::thread::sleep(Duration::from_secs(6));
        let Some(ekran) = rustsync_capture::sources().into_iter().find(|s| s.kind == "screen") else {
            eprintln!("yayin denemesi: ekran yok");
            return;
        };
        let ses = Arc::new(AtomicUsize::new(0));
        for tur in 0..2 {
            let say = Arc::new(Sayac::default());
            let s2 = ses.clone();
            let a = rustsync_capture::sound::SystemAudio::start(move |p: &[f32]| {
                s2.fetch_add(p.len(), Ordering::Relaxed);
            });
            let c = rustsync_capture::start(&ekran.id, rustsync_capture::Options { res: 720, fps: 15 }, say.clone());
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(100));
                if let Ok(c) = &c {
                    c.request_key();
                }
            }
            drop(c);
            drop(a);
            eprintln!("yayin denemesi tur {tur}: {} paket, {} ses örneği", say.0.load(Ordering::Relaxed), ses.load(Ordering::Relaxed));
        }
        // Panik kancası Windows'ta da çalışıyor mu, uygulama ayakta kalıyor mu.
        let _ = std::thread::Builder::new()
            .name("deneme-panik".into())
            .spawn(|| panic!("CI deneme paniği (bilerek)"))
            .map(|t| t.join());
        eprintln!("yayin denemesi bitti");
    });
}

#[cfg(not(windows))]
pub fn baslat() {}
