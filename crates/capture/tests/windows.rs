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

/// Seçicinin kasmaması için: önizlemeler hızlı olmalı, kendi penceremiz hiç çizdirilmemeli
/// (çizdirmek bizim arayüz iş parçacığımızı kilitliyordu). Süreleri CI günlüğüne yazıyoruz.
#[test]
fn thumbnails_are_quick_and_skip_our_own_window() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, TranslateMessage, MSG, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    // Başka bir uygulamanın büyük penceresi: düz renkli bir PowerShell formu.
    let mut child = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='Deneme formu'; \
             $f.Width=1920; $f.Height=1080; $f.BackColor='SteelBlue'; [Windows.Forms.Application]::Run($f)",
        ])
        .spawn()
        .ok();
    // Kendi sürecimizin penceresi (uygulamadaki RustSync penceresinin yerine).
    std::thread::spawn(|| unsafe {
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("RustSync kendi pencere testi"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            40,
            40,
            1600,
            900,
            None,
            None,
            None,
            None,
        );
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    });

    let t = Instant::now();
    let mut list = sources();
    while t.elapsed() < Duration::from_secs(15) && !(list.iter().any(|s| s.title == "Deneme formu") && list.iter().any(|s| s.own)) {
        std::thread::sleep(Duration::from_millis(250));
        list = sources();
    }
    for _ in 0..2 {
        let t = Instant::now();
        let n = sources().len();
        println!("liste: {n} kaynak, {:?}", t.elapsed());
    }
    for s in &list {
        for round in 0..2 {
            let t = Instant::now();
            let th = thumbnail(&s.id, 600, 338);
            let took = t.elapsed();
            let (w, h, blank, icon) = th.as_ref().map(|t| (t.width, t.height, t.blank, t.icon.is_some())).unwrap_or_default();
            println!("  {} {:?} tur {round}: {w}x{h} boş={blank} simge={icon} {took:?}", s.kind, s.title);
            if s.own {
                let th = th.as_ref().expect("kendi penceremizin simgeli boş kartı gelmeli");
                assert!(th.blank && th.rgba.is_empty(), "kendi penceremiz çizdirilmemeli");
                assert!(took < Duration::from_millis(200), "kendi penceremiz için önizleme yavaş: {took:?}");
            }
            if s.title == "Deneme formu" {
                let th = th.as_ref().expect("formun önizlemesi gelmeli");
                assert!(!th.blank, "düz mavi form boş görünmemeli");
                assert!(took < Duration::from_secs(1), "önizleme çok yavaş: {took:?}");
            }
        }
    }
    if let Some(c) = child.as_mut() {
        let _ = c.kill();
    }
}

/// Yayın sesi gerçek Windows'ta açılıp kapanabiliyor mu (Eren yayın açınca çökme yaşadı; ses de o an açılıyor).
/// Ses aygıtı olmayan makinede açılmayabilir, o zaman sadece yazıyoruz; asıl derdimiz çökmemesi.
#[test]
fn yayin_sesi_acilip_kapaniyor() {
    use rustsync_capture::sound::SystemAudio;
    for tur in 0..3 {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        match SystemAudio::start(move |pcm| {
            n2.fetch_add(pcm.len(), Ordering::Relaxed);
        }) {
            Ok(a) => {
                std::thread::sleep(Duration::from_millis(700));
                let t = Instant::now();
                drop(a);
                println!("yayın sesi {tur}: {} örnek, kapatma {:?}", n.load(Ordering::Relaxed), t.elapsed());
                assert!(t.elapsed() < Duration::from_secs(2), "yayın sesini kapatmak takıldı");
            }
            Err(e) => println!("yayın sesi açılamadı: {e}"),
        }
    }
}
