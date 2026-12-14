// Sadece Windows'ta (CI'daki Windows makinesinde) koşar: gerçek pencere listesi, önizleme ve
// birkaç saniyelik gerçek yakalama. Masaüstü olmayan bir oturumda yakalama açılamazsa test bunu
// söyleyip geçiyor; çökme ya da kilitlenme olursa yine yakalanır.
#![cfg(windows)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustsync_capture::{sources, start, thumbnail, Chunk, EndReason, Options, Sink, StreamInfo, ICON};

#[derive(Default)]
struct Rec {
    info: Mutex<Option<StreamInfo>>,
    chunks: AtomicUsize,
}

impl Sink for Rec {
    fn info(&self, i: &StreamInfo) {
        *self.info.lock().unwrap() = Some(i.clone());
    }
    fn chunk(&self, _: &Chunk) {
        self.chunks.fetch_add(1, Ordering::Relaxed);
    }
    fn wanted(&self) -> bool {
        true
    }
    fn ended(&self, _: EndReason) {}
}

#[test]
fn list_thumbnails_and_capture() {
    let list = sources();
    println!("{} kaynak bulundu", list.len());
    for s in &list {
        println!("  {} {:?} [{}] {}x{} min={} own={}", s.kind, s.title, s.app, s.width, s.height, s.minimized, s.own);
        assert!(s.id.starts_with("w:") || s.id.starts_with("m:"));
        // Gizli araç pencereleri (ör. tek örnek kilidinin penceresi) listeye girmemeli.
        assert!(!s.title.ends_with("-siw"), "gizli pencere listeye girmiş: {}", s.title);
    }
    for s in list.iter().take(8) {
        let t = Instant::now();
        if let Some(th) = thumbnail(&s.id, 320, 180) {
            assert!(th.width <= 320 && th.height <= 180);
            assert_eq!(th.rgba.len(), (th.width * th.height * 4) as usize);
            if let Some(i) = &th.icon {
                assert_eq!(i.len(), (ICON * ICON * 4) as usize);
            }
            println!("  önizleme {} {}x{} boş={} simge={} ({:?})", s.id, th.width, th.height, th.blank, th.icon.is_some(), t.elapsed());
        }
    }

    let Some(screen) = list.iter().find(|s| s.kind == "screen") else {
        println!("ekran yok (masaüstü olmayan oturum), yakalama denenmedi");
        return;
    };
    let rec = Arc::new(Rec::default());
    let cap = match start(&screen.id, Options { res: 720, fps: 15 }, rec.clone()) {
        Ok(c) => c,
        Err(e) => {
            println!("yakalama açılamadı: {e}");
            return;
        }
    };
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(100));
        cap.request_key(); // ekran duruyorsa da kare üretsin
    }
    let n = rec.chunks.load(Ordering::Relaxed);
    println!("3 saniyede {n} paket, bilgi: {:?}", rec.info.lock().unwrap());
    let t = Instant::now();
    cap.stop();
    assert!(t.elapsed() < Duration::from_secs(3), "durdurmak takıldı");
}
