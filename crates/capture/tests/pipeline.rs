// Yakalayıcı yerine sentetik kareler itip kodlayıcının çıktısını gerçekten çözüyoruz.
// Windows olmadan da yolun büyük kısmı burada denenmiş oluyor.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use openh264::decoder::Decoder;
use openh264::formats::YUVSource;
use rustsync_capture::convert::{bgra_to_i420, fit, is_blank, Yuv};
use rustsync_capture::{Chunk, EndReason, Options, Pipeline, Sink, StreamInfo};

#[derive(Default)]
struct Rec {
    infos: Mutex<Vec<StreamInfo>>,
    chunks: Mutex<Vec<Chunk>>,
    ended: Mutex<Option<EndReason>>,
    wanted: AtomicBool,
    drops: AtomicU64,
}

impl Sink for Rec {
    fn info(&self, i: &StreamInfo) {
        self.infos.lock().unwrap().push(i.clone());
    }
    fn chunk(&self, c: &Chunk) {
        self.chunks.lock().unwrap().push(c.clone());
    }
    fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }
    fn ended(&self, r: EndReason) {
        *self.ended.lock().unwrap() = Some(r);
    }
    fn drops(&self) -> u64 {
        self.drops.load(Ordering::Relaxed)
    }
}

fn frame(w: usize, h: usize, shift: usize) -> Vec<u8> {
    let mut v = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            v[o] = ((x + shift) % 256) as u8; // B
            v[o + 1] = (y % 256) as u8; // G
            v[o + 2] = (((x + y) / 3 + shift) % 256) as u8; // R
            v[o + 3] = 255;
        }
    }
    v
}

fn wait_for(mut f: impl FnMut() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn fit_keeps_aspect_and_even() {
    assert_eq!(fit(1920, 1080, 1080), (1920, 1080));
    assert_eq!(fit(3840, 2160, 1080), (1920, 1080));
    assert_eq!(fit(2560, 1440, 720), (1280, 720));
    // Geniş ekran 16:9 genişliğe sığar.
    assert_eq!(fit(3440, 1440, 1080), (1920, 804));
    // Küçük pencere büyütülmez, tek sayılar çifte yuvarlanır.
    assert_eq!(fit(801, 601, 1080), (802, 602));
    let (w, h) = fit(1, 1, 1080);
    assert!(w >= 2 && h >= 2);
}

#[test]
fn colors_are_bt709_limited() {
    // Beyaz, siyah ve saf kırmızı 2x2 bloklar.
    for (bgra, y, u, v) in [([255u8, 255, 255, 255], 235, 128, 128), ([0, 0, 0, 255], 16, 128, 128), ([0, 0, 255, 255], 63, 102, 240)] {
        let src: Vec<u8> = bgra.iter().copied().cycle().take(16).collect();
        let mut dst = Yuv::new(2, 2);
        bgra_to_i420(&src, 2, 2, 8, &mut dst);
        assert!(dst.y.iter().all(|&p| (p as i32 - y).abs() <= 1), "y {:?} beklenen {y}", dst.y);
        assert!((dst.u[0] as i32 - u).abs() <= 2, "u {} beklenen {u}", dst.u[0]);
        assert!((dst.v[0] as i32 - v).abs() <= 2, "v {} beklenen {v}", dst.v[0]);
    }
}

#[test]
fn downscale_averages_and_respects_stride() {
    // 4x2 kaynak, satır sonunda 8 bayt dolgu; 2x2'ye inince her hedef piksel 2 kaynağın ortalaması.
    let stride = 4 * 4 + 8;
    let mut src = vec![0u8; stride * 2];
    for y in 0..2 {
        for x in 0..4 {
            let g = if x % 2 == 0 { 0 } else { 200 };
            src[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&[g, g, g, 255]);
        }
        src[y * stride + 16..y * stride + 24].fill(255); // dolgu çevriye girmemeli
    }
    let mut dst = Yuv::new(2, 2);
    bgra_to_i420(&src, 4, 2, stride, &mut dst);
    let expect = 16 + ((47 + 157 + 16) * 100 + 128) / 256;
    assert!(dst.y.iter().all(|&p| (p as i32 - expect as i32).abs() <= 1), "{:?}", dst.y);
}

#[test]
fn blank_detection() {
    assert!(is_blank(&vec![0u8; 64 * 64 * 4]));
    assert!(!is_blank(&frame(64, 64, 3)));
}

#[test]
fn encodes_decodable_h264_and_reacts_to_key_requests() {
    let rec = Arc::new(Rec::default());
    rec.wanted.store(true, Ordering::Relaxed);
    let (mut pipe, mut feed) = Pipeline::start(Options { res: 720, fps: 30 }, rec.clone());

    // 1440p kaynak 720p'ye inmeli.
    for i in 0..6 {
        feed.push_bgra(&frame(2560, 1440, i * 5), 2560, 1440, 2560 * 4);
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(wait_for(|| rec.chunks.lock().unwrap().len() >= 3), "paket gelmedi");
    let info = rec.infos.lock().unwrap()[0].clone();
    assert_eq!((info.width, info.height, info.fps), (1280, 720, 30));
    assert_eq!(info.codec, "avc1.42E01F");

    let chunks = rec.chunks.lock().unwrap().clone();
    assert!(chunks[0].key, "ilk paket anahtar kare olmalı");
    assert!(chunks.windows(2).all(|w| w[0].ts <= w[1].ts), "zaman damgaları sıralı olmalı");

    // Gerçekten çözülüyor mu, boyutu doğru mu?
    let mut dec = Decoder::new().unwrap();
    let mut decoded = 0;
    for c in &chunks {
        if let Ok(Some(img)) = dec.decode(&c.data) {
            assert_eq!(img.dimensions(), (1280, 720));
            decoded += 1;
        }
    }
    assert!(decoded >= 2, "çözülen kare: {decoded}");

    // Ekran durağan (yeni kare yok) ama yeni izleyen anahtar kare istiyor: son kare tekrar kodlanmalı.
    // Önceki karelerin kodlaması yavaş makinede (CI) istekten sonra bitebiliyor; o yüzden "son kare" değil,
    // istekten sonra gelenler içinde anahtar kare var mı diye bakıyoruz.
    std::thread::sleep(Duration::from_millis(200));
    let before = rec.chunks.lock().unwrap().len();
    pipe.request_key();
    assert!(wait_for(|| rec.chunks.lock().unwrap()[before..].iter().any(|c| c.key)), "istek üzerine anahtar kare gelmedi");

    pipe.stop();
    assert!(!pipe.is_running());
    assert!(feed.stopped());
    assert_eq!(*rec.ended.lock().unwrap(), None, "kullanıcı durdurunca 'bitti' olayı gelmemeli");
}

#[test]
fn nobody_watching_means_no_encoding_but_info_is_announced() {
    let rec = Arc::new(Rec::default());
    let (mut pipe, mut feed) = Pipeline::start(Options { res: 1080, fps: 30 }, rec.clone());
    feed.push_bgra(&frame(1920, 1080, 0), 1920, 1080, 1920 * 4);
    assert!(wait_for(|| !rec.infos.lock().unwrap().is_empty()), "yayın bilgisi duyurulmalı");
    std::thread::sleep(Duration::from_millis(150));
    assert!(rec.chunks.lock().unwrap().is_empty(), "izleyen yokken kodlama yapılmamalı");

    // Biri izlemeye başlayınca, yeni kare gelmese de anahtar kare gitmeli.
    rec.wanted.store(true, Ordering::Relaxed);
    pipe.request_key();
    assert!(wait_for(|| !rec.chunks.lock().unwrap().is_empty()), "izleyen gelince kare gitmeli");
    assert!(rec.chunks.lock().unwrap()[0].key);
    pipe.stop();
}

#[test]
fn resize_reannounces_and_restarts_with_key() {
    let rec = Arc::new(Rec::default());
    rec.wanted.store(true, Ordering::Relaxed);
    let (mut pipe, mut feed) = Pipeline::start(Options { res: 1080, fps: 30 }, rec.clone());
    feed.push_bgra(&frame(800, 600, 0), 800, 600, 800 * 4);
    assert!(wait_for(|| rec.chunks.lock().unwrap().len() == 1));
    std::thread::sleep(Duration::from_millis(40));
    feed.push_bgra(&frame(1000, 500, 0), 1000, 500, 1000 * 4);
    assert!(wait_for(|| rec.infos.lock().unwrap().len() == 2 && rec.chunks.lock().unwrap().len() == 2));
    let infos = rec.infos.lock().unwrap().clone();
    assert_eq!((infos[1].width, infos[1].height), (1000, 500));
    assert!(rec.chunks.lock().unwrap()[1].key, "boyut değişince anahtar kare");
    pipe.stop();
}

#[test]
fn capture_end_is_reported_once() {
    let rec = Arc::new(Rec::default());
    let (pipe, feed) = Pipeline::start(Options { res: 720, fps: 15 }, rec.clone());
    feed.end(EndReason::Closed);
    assert!(wait_for(|| rec.ended.lock().unwrap().is_some()));
    assert_eq!(*rec.ended.lock().unwrap(), Some(EndReason::Closed));
    assert!(!pipe.is_running());
    assert!(feed.stopped());
}

#[test]
fn fps_limit_drops_extra_frames() {
    let rec = Arc::new(Rec::default());
    rec.wanted.store(true, Ordering::Relaxed);
    let (mut pipe, mut feed) = Pipeline::start(Options { res: 720, fps: 10 }, rec.clone());
    let f = frame(320, 240, 0);
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(500) {
        feed.push_bgra(&f, 320, 240, 320 * 4);
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(150));
    let n = rec.chunks.lock().unwrap().len();
    assert!((3..=7).contains(&n), "10 fps'de yarım saniyede ~5 kare beklenir, gelen {n}");
    pipe.stop();
}

/// Hız ölçümü: `cargo test --release -p rustsync-capture -- --ignored --nocapture`
#[test]
#[ignore]
fn bench_convert_and_encode() {
    use openh264::encoder::Encoder;
    for (sw, sh, res) in [(1920usize, 1080usize, 1080u32), (2560, 1440, 1080), (3840, 2160, 1080), (1920, 1080, 720)] {
        let src = frame(sw, sh, 1);
        let (dw, dh) = fit(sw as u32, sh as u32, res);
        let mut y = Yuv::new(dw as usize, dh as usize);
        let t = Instant::now();
        for _ in 0..20 {
            bgra_to_i420(&src, sw, sh, sw * 4, &mut y);
        }
        let conv = t.elapsed() / 20;
        let mut enc = Encoder::new().unwrap();
        let t = Instant::now();
        for i in 0..20 {
            bgra_to_i420(&frame(sw, sh, i), sw, sh, sw * 4, &mut y);
            let _ = enc.encode(&y).unwrap().to_vec();
        }
        println!("{sw}x{sh} -> {dw}x{dh}: çevirme {conv:?}, çevirme+kodlama+kare üretme {:?}/kare", t.elapsed() / 20);
    }
}

#[test]
fn shrink_averages_crops_and_accepts_bands() {
    use rustsync_capture::convert::Shrink;
    // 8x4 kaynak, solunda 2 piksellik çöp kenar; sol yarı kırmızı, sağ yarı mavi. Satır aralığı 12 piksel.
    let (sw, sh, stride) = (8usize, 4usize, 12 * 4);
    let mut img = vec![0u8; stride * sh];
    for y in 0..sh {
        for x in 0..10 {
            let p = &mut img[y * stride + x * 4..y * stride + x * 4 + 4];
            if x < 2 {
                p.copy_from_slice(&[0, 255, 0, 255]); // atlanacak yeşil kenar
            } else if x < 6 {
                p.copy_from_slice(&[0, 0, 200, 255]); // BGRA kırmızı
            } else {
                p.copy_from_slice(&[100, 0, 0, 255]); // BGRA mavi
            }
        }
    }
    // Bir seferde ve iki şerit halinde aynı sonucu vermeli.
    let mut a = Shrink::new(sw, sh, 2, 1);
    a.feed(&img, stride, 2, 0, sh);
    let mut b = Shrink::new(sw, sh, 2, 1);
    b.feed(&img[..stride * 2], stride, 2, 0, 2);
    b.feed(&img[stride * 2..], stride, 2, 2, 2);
    let (tw, th, ra, blank) = a.finish();
    let (_, _, rb, _) = b.finish();
    assert_eq!((tw, th), (2, 1));
    assert!(!blank);
    assert_eq!(ra, rb);
    assert_eq!(&ra[0..4], &[200, 0, 0, 255]); // RGBA kırmızı, yeşil kenar karışmamış
    assert_eq!(&ra[4..8], &[0, 0, 100, 255]);

    let mut dark = Shrink::new(64, 64, 8, 8);
    dark.feed(&vec![0u8; 64 * 64 * 4], 64 * 4, 0, 0, 64);
    assert!(dark.finish().3, "kapkara görüntü boş sayılmalı");
}

#[test]
fn shrink_is_fast_on_big_windows() {
    use rustsync_capture::convert::Shrink;
    let (w, h) = (2560usize, 1440usize);
    let img = frame(w, h, 3);
    let t = Instant::now();
    let mut s = Shrink::new(w, h, 600, 338);
    s.feed(&img, w * 4, 0, 0, h);
    let (tw, th, px, _) = s.finish();
    let took = t.elapsed();
    println!("2560x1440 → {tw}x{th}: {took:?}");
    assert_eq!(px.len(), tw * th * 4);
    assert!(took < Duration::from_millis(250), "küçültme çok yavaş: {took:?}");
}

#[test]
fn network_drops_lower_bitrate_without_breaking_the_stream() {
    // Ağ kare atınca kodlayıcının bit hızı çalışırken kısılıyor; akış kopmamalı, kareler çözülmeye devam etmeli.
    let rec = Arc::new(Rec::default());
    rec.wanted.store(true, Ordering::Relaxed);
    let (mut pipe, mut feed) = Pipeline::start(Options { res: 720, fps: 30 }, rec.clone());
    for i in 0..20 {
        if i % 4 == 3 {
            rec.drops.fetch_add(1, Ordering::Relaxed);
            pipe.request_key();
        }
        feed.push_bgra(&frame(1280, 720, i * 9), 1280, 720, 1280 * 4);
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(wait_for(|| rec.chunks.lock().unwrap().len() >= 10), "paket gelmedi");
    let chunks = rec.chunks.lock().unwrap().clone();
    let mut dec = Decoder::new().unwrap();
    let mut decoded = 0;
    for c in &chunks {
        if let Ok(Some(img)) = dec.decode(&c.data) {
            assert_eq!(img.dimensions(), (1280, 720));
            decoded += 1;
        }
    }
    assert!(decoded >= 8, "çözülen kare: {decoded}");
    pipe.stop();
}

/// Yazı ağırlıklı ekran; `off` kadar sola kaymış (sayfa kaydırma, video gibi hareket).
fn text_page(w: usize, h: usize, off: usize) -> Vec<u8> {
    let mut v = vec![245u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let gx = (x + off) % w;
            let (line, ch) = (y / 14, gx / 8);
            let r = (line * 131 + ch * 17 + 7) % 97;
            let ink = r > 30 && (y % 14) > 2 && (y % 14) < 12 && ((gx % 8) == 1 || (gx % 8) == 2 || (y % 14) == 6 + (r % 4));
            if ink {
                let o = (y * w + x) * 4;
                v[o..o + 3].copy_from_slice(&[20, 20, 20]);
            }
        }
    }
    v
}

// Eskiden ekran içeriği kipinde kayan yazının her karesi tam kare (I) gidiyordu: bit hızı hedefin on
// katını aşıyor, ağ yetişemeyince yayın donuyordu. Hareketli içerik ara karelerle gitmeli ve hedef
// bit hızının çok üstüne çıkmamalı.
#[test]
fn moving_content_uses_inter_frames_and_stays_near_bitrate() {
    let (w, h, fps) = (1280usize, 720usize, 30u32);
    let rec = Arc::new(Rec::default());
    rec.wanted.store(true, Ordering::Relaxed);
    let (mut p, mut f) = Pipeline::start(Options { res: 720, fps }, rec.clone());
    let frames: Vec<Vec<u8>> = (0..20).map(|k| text_page(w, h, k * 4)).collect();
    let t = Instant::now();
    let mut n = 0;
    while t.elapsed() < Duration::from_secs(3) {
        if f.due() {
            f.push_bgra(&frames[n % frames.len()], w, h, w * 4);
            n += 1;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    assert!(wait_for(|| rec.chunks.lock().unwrap().len() >= 10));
    p.stop();
    let chunks = rec.chunks.lock().unwrap();
    let keys = chunks.iter().filter(|c| c.key).count();
    let avg = chunks.iter().map(|c| c.data.len()).sum::<usize>() / chunks.len();
    let target = rustsync_capture::share::bitrate(h as u32, fps) as usize / 8 / fps as usize;
    assert!(keys <= 2, "{} karenin {keys} tanesi anahtar kare", chunks.len());
    assert!(avg < target * 3, "kare başına {avg} bayt, hedef {target}");
}
