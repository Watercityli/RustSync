//! Yakalanan kareden ağa giden pakete kadar olan yol. Platformdan bağımsız, o yüzden Linux'ta da
//! test edilebiliyor; Windows'ta yakalayıcı buraya BGRA kare itiyor, gerisi hep aynı.
//!
//! İki iş parçacığı var: yakalayıcı kareyi I420'ye çevirip "son kare" kutusuna koyuyor, kodlayıcı
//! iş parçacığı oradan alıp kodluyor. Kodlayıcı yetişemezse eski kare ezilir, kuyruk birikmez,
//! bellek de büyümez. Kimse izlemiyorsa kodlama hiç yapılmıyor (işlemci boşa dönmesin).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use openh264::encoder::{
    BitRate, Complexity, Encoder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod, Profile, RateControlMode, UsageType, VuiConfig,
};
use openh264::formats::YUVSource;
use openh264::OpenH264API;

use crate::convert::{bgra_to_i420, fit, Yuv};

/// Yayının izleyenlere duyurulan bilgisi; `rustsync_core::engine::ScreenInfo` ile aynı alanlar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfo {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// WebCodecs kod çözücü dizgesi; izleyen taraf bununla çözüyor.
    pub codec: String,
}

/// Kodlanmış tek kare (Annex B, anahtar karede SPS/PPS de içinde).
#[derive(Debug, Clone)]
pub struct Chunk {
    pub key: bool,
    /// Mikrosaniye, yayının başından beri.
    pub ts: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// Paylaşılan pencere kapandı.
    Closed,
    /// Yakalama bir hatayla durdu.
    Failed,
}

/// Paketlerin gittiği yer. Masaüstü uygulamasında bu, motora ve (açıksa) kendi yayınını izleme ekranına gidiyor.
pub trait Sink: Send + Sync + 'static {
    /// Boyut ilk kez belli olunca ve her değiştiğinde (paylaşılan pencere büyüyüp küçülünce).
    fn info(&self, info: &StreamInfo);
    fn chunk(&self, chunk: &Chunk);
    /// Kodlamaya değer mi: en az bir izleyen ya da kendi yayınını izleme açık.
    fn wanted(&self) -> bool;
    /// Ağ yetişemediği için atılan kare sayısı (sadece artar). Artınca kodlayıcı bit hızını kısar,
    /// bir süre sorun çıkmazsa yavaş yavaş geri açar. Bilmeyen sink 0 döner, bit hızı sabit kalır.
    fn drops(&self) -> u64 {
        0
    }
    /// Yakalama kendiliğinden bitti (kullanıcı durdurduğunda çağrılmaz).
    fn ended(&self, reason: EndReason);
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Hedef yükseklik (720 ya da 1080).
    pub res: u32,
    pub fps: u32,
}

/// Anahtar kare aralığı: yeni izleyen en geç bu kadar bekler (zaten istek gelince hemen üretiyoruz).
const KEY_EVERY_SECS: u32 = 4;

pub fn codec_for(h: u32, fps: u32) -> String {
    // Constrained Baseline; seviye 3.1 ya da 4.2 (tarayıcının çözücüsü eskiyle aynı dizgeyi görsün).
    let level = if h > 720 || fps > 30 { "2A" } else { "1F" };
    format!("avc1.42E0{level}")
}

/// Görüntü kalitesine göre bit hızı (bit/sn). Eskiden tarayıcıdaki kodlayıcıya verdiğimizin aynısı.
pub fn bitrate(h: u32, fps: u32) -> u32 {
    // 0.9.48: biraz yükseltildi; kodlayıcı artık kare atlamadığı için hareketli sahnede bitler buraya gidiyor.
    let base = if h > 720 { 5_500_000.0 } else { 2_800_000.0 };
    (base * (fps as f64 / 30.0).clamp(0.5, 1.6)).round() as u32
}

impl YUVSource for Yuv {
    fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    fn strides(&self) -> (usize, usize, usize) {
        (self.width, self.width / 2, self.width / 2)
    }
    fn y(&self) -> &[u8] {
        &self.y
    }
    fn u(&self) -> &[u8] {
        &self.u
    }
    fn v(&self) -> &[u8] {
        &self.v
    }
}

#[derive(Default)]
struct Slot {
    /// Henüz kodlanmamış en yeni kare.
    fresh: Option<Yuv>,
    /// Yakalayıcının tekrar kullanacağı boş tampon (her karede bellek ayırmayalım).
    spare: Option<Yuv>,
    key: bool,
    stop: bool,
    ended: Option<EndReason>,
}

struct Shared {
    slot: Mutex<Slot>,
    cv: Condvar,
    stopped: AtomicBool,
}

/// Çalışan paylaşım. Düşürünce (drop) ya da `stop` ile kodlayıcı iş parçacığı kapanır.
pub struct Pipeline {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

/// Yakalayıcının elindeki uç: kareleri buradan itiyor.
#[derive(Clone)]
pub struct Feeder {
    shared: Arc<Shared>,
    opts: Options,
    gap: Duration,
    last: Option<Instant>,
}

impl Pipeline {
    pub fn start(opts: Options, sink: Arc<dyn Sink>) -> (Pipeline, Feeder) {
        let opts = Options { res: opts.res.clamp(240, 2160), fps: opts.fps.clamp(1, 60) };
        let shared = Arc::new(Shared { slot: Mutex::new(Slot { key: true, ..Default::default() }), cv: Condvar::new(), stopped: AtomicBool::new(false) });
        let s2 = shared.clone();
        let worker = std::thread::Builder::new()
            .name("ekran-kodlayici".into())
            .spawn(move || encode_loop(s2, opts, sink))
            .expect("kodlayıcı iş parçacığı açılamadı");
        // Kareler arası en az bu kadar; biraz pay bıraktık ki 30 isteyip 29 almayalım.
        let gap = Duration::from_micros((1_000_000 / opts.fps as u64).saturating_sub(2_000));
        (Pipeline { shared: shared.clone(), worker: Some(worker) }, Feeder { shared, opts, gap, last: None })
    }

    /// Yeni izleyen geldi ya da paket kayboldu: bir sonraki kare anahtar kare olsun.
    /// Ekran duruyorsa yeni kare gelmeyebilir, o zaman son kareyi tekrar kodluyoruz.
    pub fn request_key(&self) {
        self.shared.slot.lock().unwrap().key = true;
        self.shared.cv.notify_one();
    }

    pub fn is_running(&self) -> bool {
        !self.shared.stopped.load(Ordering::Relaxed)
    }

    pub fn stop(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
        self.shared.slot.lock().unwrap().stop = true;
        self.shared.cv.notify_one();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Feeder {
    /// Paylaşım durdurulduysa yakalayıcı da kapanmalı.
    pub fn stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::Relaxed)
    }

    /// Bu kareyi almaya değer mi (fps sınırı)? `push_bgra`'dan önce sorulursa boşuna kopyalama yapılmaz.
    pub fn due(&self) -> bool {
        self.last.is_none_or(|t| t.elapsed() >= self.gap)
    }

    /// BGRA kareyi çevirip kodlayıcıya bırakır. fps sınırını da burada uyguluyoruz.
    pub fn push_bgra(&mut self, src: &[u8], w: usize, h: usize, stride: usize) {
        if w < 2 || h < 2 || self.stopped() || !self.due() {
            return;
        }
        self.last = Some(Instant::now());
        let (dw, dh) = fit(w as u32, h as u32, self.opts.res);
        let mut buf = self.shared.slot.lock().unwrap().spare.take().unwrap_or_else(|| Yuv::new(dw as usize, dh as usize));
        buf.reshape(dw as usize, dh as usize);
        // Çevirme kilidin dışında: kodlayıcı bu sırada önceki kareyle meşgul olabilir.
        bgra_to_i420(src, w, h, stride, &mut buf);
        let mut slot = self.shared.slot.lock().unwrap();
        if let Some(old) = slot.fresh.replace(buf) {
            // Kodlayıcı yetişemedi: eski kareyi at, tamponunu geri kazan.
            slot.spare = Some(old);
        }
        drop(slot);
        self.shared.cv.notify_one();
    }

    /// Yakalama kendiliğinden bitti (pencere kapandı vb.).
    pub fn end(&self, reason: EndReason) {
        let mut slot = self.shared.slot.lock().unwrap();
        if slot.ended.is_none() {
            slot.ended = Some(reason);
        }
        drop(slot);
        self.shared.cv.notify_one();
    }
}

fn new_encoder(info: &StreamInfo) -> Option<Encoder> {
    // Daha çok iş parçacığı: hareketli sahnede (video, oyun, kaydırma) kare süresi kısalıyor, akış takılmıyor.
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    let threads = if info.height > 720 { cpus.clamp(2, 4) } else { cpus.clamp(1, 2) } as u16;
    // Ekran içeriği kipi (ScreenContentRealTime) yazı kayarken, video ya da oyun oynarken her kareyi tam
    // kare (I) olarak kodluyordu: 1080p kayan yazıda bit hızı hedefin 10 katından fazlasına (~66 Mbit/s)
    // çıkıyor, ağ yetişemeyince yayın donuyordu. Kamera kipinde aynı içerik ara karelerle (P) gidiyor,
    // hedef hızda kalıyor (~4 Mbit/s) ve daha net (45 dB'e karşı 18 dB); durağan yazıda da daha net.
    // Ölçüm: tests/pipeline.rs'teki hareketli içerik testi.
    let cfg = EncoderConfig::new()
        .usage_type(UsageType::CameraVideoRealTime)
        .rate_control_mode(RateControlMode::Bitrate)
        .bitrate(BitRate::from_bps(bitrate(info.height, info.fps)))
        .max_frame_rate(FrameRate::from_hz(info.fps as f32))
        .profile(Profile::Baseline)
        .complexity(Complexity::Low)
        .intra_frame_period(IntraFramePeriod::from_num_frames(info.fps * KEY_EVERY_SECS))
        .adaptive_quantization(false)
        .background_detection(false)
        // Kare atlamak bit hızını tutturuyordu ama hareketli sahnede görüntü takılıyordu (Eren "daha akıcı" dedi).
        .skip_frames(false)
        .scene_change_detect(false)
        .num_threads(threads)
        .vui(VuiConfig::bt709());
    Encoder::with_api_config(OpenH264API::from_source(), cfg).ok()
}

/// Uyarlanan bit hızı. Ağ kare atınca hemen %60'a iner (en az tabanın dörtte biri), 3 saniye sorunsuz
/// geçerse %15 artar, tabanı geçmez. Pencere değiştirince ya da zayıf Wi-Fi'de donmak yerine kısa bir
/// süre biraz bulanık görünüyor, sonra kendini topluyor.
struct Rate {
    base: u32,
    cur: u32,
    drops: u64,
    calm_since: Instant,
}

impl Rate {
    fn new(base: u32, drops: u64) -> Self {
        Rate { base, cur: base, drops, calm_since: Instant::now() }
    }

    /// Yeni bit hızı gerekiyorsa döner.
    fn step(&mut self, drops: u64) -> Option<u32> {
        let now = Instant::now();
        if drops > self.drops {
            self.drops = drops;
            self.calm_since = now;
            let next = ((self.cur as f64 * 0.6) as u32).max(self.base / 4);
            return (next != self.cur).then(|| {
                self.cur = next;
                next
            });
        }
        if self.cur < self.base && now.duration_since(self.calm_since) >= Duration::from_secs(3) {
            self.calm_since = now;
            self.cur = ((self.cur as f64 * 1.15) as u32).min(self.base);
            return Some(self.cur);
        }
        None
    }
}

fn set_bitrate(e: &mut Encoder, bps: u32) {
    let mut info = openh264_sys2::SBitrateInfo { iLayer: openh264_sys2::SPATIAL_LAYER_ALL, iBitrate: bps as i32 };
    // SAFETY: kodlayıcı kurulu; bit hızı çalışırken değiştirilebilen bir ayar (openh264'ün kendi örneği de böyle).
    unsafe {
        e.raw_api().set_option(openh264_sys2::ENCODER_OPTION_BITRATE, &mut info as *mut _ as *mut std::ffi::c_void);
    }
}

fn encode_loop(shared: Arc<Shared>, opts: Options, sink: Arc<dyn Sink>) {
    let start = Instant::now();
    let mut rate: Option<Rate> = None;
    let mut enc: Option<Encoder> = None;
    let mut info: Option<StreamInfo> = None;
    // Son kodlanan kare: ekran durağansa anahtar kare isteğinde bunu tekrar kodluyoruz.
    let mut last: Option<Yuv> = None;
    let mut was_wanted = false;

    loop {
        let (frame, mut key) = {
            let mut slot = shared.slot.lock().unwrap();
            loop {
                if slot.stop {
                    return;
                }
                if let Some(r) = slot.ended.take() {
                    drop(slot);
                    shared.stopped.store(true, Ordering::Relaxed);
                    sink.ended(r);
                    return;
                }
                if slot.fresh.is_some() || (slot.key && last.is_some()) {
                    break;
                }
                slot = shared.cv.wait_timeout(slot, Duration::from_millis(500)).unwrap().0;
                // İzleyen yeni gelmiş olabilir; ekran durağansa kare gelmez, son kareyi göndermek lazım.
                if !was_wanted && sink.wanted() && last.is_some() {
                    slot.key = true;
                }
            }
            let key = std::mem::take(&mut slot.key);
            let fresh = slot.fresh.take();
            if fresh.is_some() {
                if let Some(old) = last.take() {
                    slot.spare = Some(old);
                }
            }
            (fresh, key)
        };
        if let Some(f) = frame {
            last = Some(f);
        }
        let Some(cur) = last.as_ref() else { continue };

        // Boyut belli oldu ya da değişti: izleyenlere duyur, kodlayıcıyı baştan kur.
        let (w, h) = (cur.width as u32, cur.height as u32);
        if info.as_ref().is_none_or(|i| i.width != w || i.height != h) {
            let i = StreamInfo { width: w, height: h, fps: opts.fps, codec: codec_for(h, opts.fps) };
            sink.info(&i);
            enc = None;
            info = Some(i);
        }

        let wanted = sink.wanted();
        if !wanted {
            // Kimse bakmıyor: kodlama yok. Biri gelince ilk kare anahtar kare olacak.
            was_wanted = false;
            continue;
        }
        if !was_wanted {
            key = true;
            was_wanted = true;
        }

        if enc.is_none() {
            enc = new_encoder(info.as_ref().unwrap());
            let i = info.as_ref().unwrap();
            rate = Some(Rate::new(bitrate(i.height, i.fps), sink.drops()));
            key = true;
            if enc.is_none() {
                shared.stopped.store(true, Ordering::Relaxed);
                sink.ended(EndReason::Failed);
                return;
            }
        }
        let e = enc.as_mut().unwrap();
        if let Some(bps) = rate.as_mut().and_then(|r| r.step(sink.drops())) {
            set_bitrate(e, bps);
        }
        if key {
            e.force_intra_frame();
        }
        let ts = start.elapsed().as_micros() as u64;
        let Ok(bs) = e.encode(cur) else { continue };
        let ft = bs.frame_type();
        if matches!(ft, FrameType::Skip | FrameType::Invalid) {
            continue;
        }
        let data = bs.to_vec();
        if data.is_empty() {
            continue;
        }
        let is_key = matches!(ft, FrameType::IDR | FrameType::I);
        sink.chunk(&Chunk { key: is_key, ts, data });
    }
}

#[cfg(test)]
mod rate_tests {
    use super::*;

    #[test]
    fn bit_hizi_kare_atilinca_iner_ama_dibe_vurmaz() {
        let mut r = Rate::new(4_000_000, 0);
        // Sorun yokken dokunma.
        assert_eq!(r.step(0), None);
        // Ağ kare attı: %60'a in.
        assert_eq!(r.step(1), Some(2_400_000));
        // Aynı sayı tekrar gelirse yeni düşüş yok.
        assert_eq!(r.step(1), None);
        // Üst üste atınca tabanın dörtte birinin altına inmez.
        for d in 2..20 {
            r.step(d);
        }
        assert_eq!(r.cur, 1_000_000);
    }

    #[test]
    fn sakin_gecince_yavas_yavas_geri_acilir() {
        let mut r = Rate::new(4_000_000, 0);
        r.step(1);
        r.calm_since = Instant::now() - Duration::from_secs(4);
        assert_eq!(r.step(1), Some(2_760_000));
        r.cur = 3_900_000;
        r.calm_since = Instant::now() - Duration::from_secs(4);
        assert_eq!(r.step(1), Some(4_000_000));
        r.calm_since = Instant::now() - Duration::from_secs(4);
        assert_eq!(r.step(1), None);
    }
}
