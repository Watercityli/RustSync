//! Ses kanalındaki görüntü: ekran paylaşımı, kamera ve ekran paylaşımında uzaktan kontrol.
//!
//! Her ileti tek yönlü bir QUIC akışıdır: `[tür][içerik]`. Paylaşan, izleyen başına küçük bir kuyruk
//! tutar; ağ yetişemezse kareleri bekletmek yerine atar ve bir sonraki anahtar kareye kadar susar.
//!
//! Denetim iletileri (izleme, kontrol isteği, fare/klavye) üye başına tek bir sıralı kuyruktan gider.
//! Eskiden her ileti ayrı bir görevden gidiyordu, sıra karışabiliyordu; tuş bas/bırak yer değiştirirse
//! karşıda tuş basılı kalır, o yüzden sıra artık şart.
//!
//! 0.8 sürümleri bilmedikleri türleri sessizce atlıyor, yani kamera ve kontrol eski üyeleri bozmaz.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bytes::Bytes;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::net::Connection;

const STATE: u8 = 1;
const WATCH: u8 = 2;
const KEY: u8 = 3;
const FRAME: u8 = 4;
const CAM_STATE: u8 = 5;
const CAM_WATCH: u8 = 6;
const CAM_KEY: u8 = 7;
const CAM_FRAME: u8 = 8;
/// İzleyen → paylaşan: `[1]` kontrol istiyorum, `[0]` vazgeçtim / bıraktım.
const CTRL: u8 = 9;
/// Paylaşan → izleyen: `[1]` izin verdim, `[0]` reddettim ya da geri aldım.
const CTRL_ANS: u8 = 10;
/// İzleyen → paylaşan: fare ve klavye olayları (JSON dizisi).
const INPUT: u8 = 11;
/// Paylaşan → izleyen: yayın sesi `[sıra 2][opus]` (0.9.51). Eski sürümler bilmedikleri türü atlıyor.
/// Görüntü kuyruğuna değil sıralı denetim kuyruğuna gidiyor: büyük bir anahtar karenin arkasında
/// beklemesin, görüntü kuyruğu dolunca da atılmasın.
const AUDIO: u8 = 12;
/// Tek bir iletinin üst sınırı (1080p anahtar kare rahatça sığar).
const MAX_MSG: usize = 8 * 1024 * 1024;
/// Tek bir girdi iletisinin üst sınırı ve içindeki olay sayısı.
const MAX_INPUT_MSG: usize = 64 * 1024;
const MAX_INPUT_EVENTS: usize = 256;
/// İzleyen başına bekleyen kare sayısı; dolarsa kareler atılır. 0.9.50'de 4'ten 8'e çıktı: pencere
/// değiştirince ekranın hepsi değişiyor, o anki büyük kareler 4'lük kuyruğu hemen doldurup donmaya yol
/// açıyordu. 8 kare 30 fps'de ~270 ms, kısa bir sıçramayı eritiyor; daha uzun sürerse bit hızı düşüyor.
const QUEUE: usize = 8;
/// Üye başına sıralı denetim kuyruğu. Girdi olayları da buradan gider, kolay kolay dolmaz.
const CTL_QUEUE: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenInfo {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// WebCodecs kod çözücü dizgesi (ör. `avc1.42E01F`, kamerada `vp8`).
    pub codec: String,
    /// Paylaşan uzaktan kontrol kabul ediyor mu. Telefon kabul etmiyor; izleyende "Kontrol iste" çıkmasın.
    /// Eski sürümler alanı göndermiyor, onlar bilgisayar: varsayılan evet.
    #[serde(default = "evet")]
    pub control: bool,
}

fn evet() -> bool {
    true
}

/// Uzaktan kontrolde izleyenden gelen tek bir olay. Konumlar paylaşılan yüzeye göre 0…1 arası,
/// tuşlar `KeyboardEvent.code` adlarıyla (fiziksel tuş, klavye düzeninden bağımsız).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum InputEvent {
    #[serde(rename = "move")]
    Move { x: f32, y: f32 },
    /// 0 sol, 1 sağ, 2 orta, 3 geri, 4 ileri.
    #[serde(rename = "btn")]
    Button { b: u8, down: bool },
    /// Tekerlek, 120 = bir çentik.
    #[serde(rename = "wheel")]
    Wheel { dx: i32, dy: i32 },
    #[serde(rename = "key")]
    Key { code: String, down: bool },
    /// Yazılan metin (telefon klavyesi). Karşı tarafın klavye düzeninden bağımsız basılsın diye tuş değil
    /// harf olarak gidiyor; ç, ş, ğ, emoji de olduğu gibi çıkıyor. 0.9.46'dan eski sürümler bunu tanımaz.
    #[serde(rename = "text")]
    Text { s: String },
}

/// Tek olayda gidebilecek en uzun metin (karakter).
pub const MAX_TEXT: usize = 256;

impl InputEvent {
    /// Ağdan gelen olay mantıklı mı? Bozuk ya da kötü niyetli değerler düşer.
    pub fn sanitized(self) -> Option<InputEvent> {
        match self {
            InputEvent::Move { x, y } if x.is_finite() && y.is_finite() => Some(InputEvent::Move { x: x.clamp(0.0, 1.0), y: y.clamp(0.0, 1.0) }),
            InputEvent::Move { .. } => None,
            InputEvent::Button { b, down } if b <= 4 => Some(InputEvent::Button { b, down }),
            InputEvent::Button { .. } => None,
            InputEvent::Wheel { dx, dy } => Some(InputEvent::Wheel { dx: dx.clamp(-2400, 2400), dy: dy.clamp(-2400, 2400) }),
            InputEvent::Key { code, down } if !code.is_empty() && code.len() <= 32 && code.chars().all(|c| c.is_ascii_alphanumeric()) => {
                Some(InputEvent::Key { code, down })
            }
            InputEvent::Key { .. } => None,
            // Kontrol karakterleri (satır sonu, sekme, kaçış…) tuş olarak gider; metinde sadece yazılabilenler kalır.
            InputEvent::Text { s } => {
                let s: String = s.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect();
                (!s.is_empty()).then_some(InputEvent::Text { s })
            }
        }
    }
}

/// Uzaktan kontrolün o anki durumu (üye kimlikleri onaltılık).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ControlState {
    /// Paylaşırken: kontrol isteyen izleyenler (cevap bekliyor).
    pub requests: Vec<String>,
    /// Paylaşırken: ekranımı şu an kontrol eden kişi.
    pub controller: Option<String>,
    /// İzlerken: kontrol istediğim ve cevap beklediğim kişi.
    pub requested: Option<String>,
    /// İzlerken: ekranını şu an kontrol ettiğim kişi.
    pub controlling: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ScreenEvent {
    /// İzlenen kişiden gelen kodlanmış kare (`cam`: kamera görüntüsü).
    Frame { peer: String, cam: bool, key: bool, ts: u64, data: Vec<u8> },
    /// Paylaşırken: yeni izleyen geldi ya da kare kayboldu, bir anahtar kare üret.
    KeyRequest,
    /// Kamera açıkken: yeni izleyen geldi ya da kare kayboldu, bir anahtar kare üret.
    CamKeyRequest,
    /// Uzaktan kontrol durumu değişti (istek geldi, izin verildi, geri alındı…).
    Control(ControlState),
    /// Ekranımı kontrol eden kişiden gelen fare/klavye olayları (çekirdek izni zaten denetledi).
    Input(Vec<InputEvent>),
    /// İzlediğim yayının sesi (Opus paketi, sıra numarasıyla).
    Audio { peer: String, seq: u16, data: Vec<u8> },
}

struct Watcher {
    q: mpsc::Sender<Bytes>,
    need_key: bool,
}

#[derive(Default)]
struct Stream {
    /// Benim yayınım (yoksa paylaşmıyorum).
    mine: Option<ScreenInfo>,
    watchers: HashMap<[u8; 32], Watcher>,
    /// Diğerlerinin yayınları.
    sharers: HashMap<[u8; 32], ScreenInfo>,
    last_key_req: Option<Instant>,
    /// Ağ yetişemediği için atılan kare sayısı (hiç azalmaz). Kodlayıcı buna bakıp bit hızını düşürüyor.
    drops: u64,
}

impl Stream {
    /// Anahtar kare isteği yarım saniyede bir defadan sık gitmesin.
    fn key_due(&mut self) -> bool {
        let now = Instant::now();
        if self.last_key_req.is_some_and(|t| now.duration_since(t) < Duration::from_millis(500)) {
            return false;
        }
        self.last_key_req = Some(now);
        true
    }
}

#[derive(Default)]
struct State {
    /// Yayın sesi paketlerinin sıra numarası.
    audio_seq: u16,
    screen: Stream,
    cam: Stream,
    /// Ekranını izlediğim kişi (tek).
    watching: Option<[u8; 32]>,
    /// Kamerasını izlediğim kişiler (birden çok).
    cam_watching: HashSet<[u8; 32]>,
    /// Arayüze iletemediğim bir kare oldu (arayüz yetişemedi): o kişinin sonraki ara kareleri eksik
    /// referansla çözülüp görüntüyü bozardı. Temiz bir anahtar kare gelene kadar ara kareleri atıyorum.
    gap: HashSet<(bool, [u8; 32])>,
    tx: Option<mpsc::Sender<ScreenEvent>>,
    /// Üye başına güncel bağlantı: eski bağlantı kapanınca yenisinin bilgileri silinmesin.
    conn_ids: HashMap<[u8; 32], usize>,
    /// Üye başına sıralı denetim kuyruğu (bağlantı kimliğiyle).
    ctl_q: HashMap<[u8; 32], (usize, mpsc::Sender<Bytes>)>,
    requests: HashSet<[u8; 32]>,
    /// Sormadan kontrol verdiğim kişiler (ayarlardan).
    trusted: HashSet<[u8; 32]>,
    controller: Option<[u8; 32]>,
    requested: Option<[u8; 32]>,
    controlling: Option<[u8; 32]>,
}

impl State {
    fn emit(&self, ev: ScreenEvent) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.try_send(ev).is_ok())
    }

    fn control(&self) -> ControlState {
        let mut requests: Vec<String> = self.requests.iter().map(crate::team::hex).collect();
        requests.sort();
        ControlState {
            requests,
            controller: self.controller.as_ref().map(crate::team::hex),
            requested: self.requested.as_ref().map(crate::team::hex),
            controlling: self.controlling.as_ref().map(crate::team::hex),
        }
    }

    fn control_changed(&self) {
        let _ = self.emit(ScreenEvent::Control(self.control()));
    }

    fn ask_key(&mut self, cam: bool) {
        let s = if cam { &mut self.cam } else { &mut self.screen };
        if s.key_due() {
            let _ = self.emit(if cam { ScreenEvent::CamKeyRequest } else { ScreenEvent::KeyRequest });
        }
    }

    /// Bir izleyen gitti (izlemeyi bıraktı ya da bağlantısı koptu): kontrolle ilgili ne varsa temizlenir.
    fn drop_viewer_control(&mut self, peer: &[u8; 32]) -> bool {
        let mut changed = self.requests.remove(peer);
        if self.controller == Some(*peer) {
            self.controller = None;
            changed = true;
        }
        changed
    }

    /// İzlediğim kişiyle ilgili kontrol durumu silinir (yayını bitti, izlemeyi bıraktım…).
    fn drop_own_control(&mut self, peer: &[u8; 32]) -> bool {
        let mut changed = false;
        if self.requested == Some(*peer) {
            self.requested = None;
            changed = true;
        }
        if self.controlling == Some(*peer) {
            self.controlling = None;
            changed = true;
        }
        changed
    }
}

#[derive(Default)]
pub(crate) struct ScreenHub {
    st: Mutex<State>,
    /// Motorun tokio çalışma zamanı. Tauri'nin eşzamanlı komutları ana iş parçacığında koşuyor ve orada
    /// tokio yok; `tokio::spawn` orada panikliyordu, sürümde `panic = "abort"` olduğu için de uygulama
    /// direkt kapanıyordu (ekranı açınca çökme buydu). Artık hep bu tutamaçla başlatıyoruz.
    rt: std::sync::OnceLock<tokio::runtime::Handle>,
}

fn msg(kind: u8, body: &[u8]) -> Bytes {
    let mut v = Vec::with_capacity(1 + body.len());
    v.push(kind);
    v.extend_from_slice(body);
    Bytes::from(v)
}

/// Denetim iletisini arka planda gönderir. Hangi iş parçacığından çağrılırsa çağrılsın paniklemez.
fn send_ctl(rt: Option<&tokio::runtime::Handle>, c: &Connection, m: Bytes) {
    let c = c.clone();
    let fut = async move {
        if let Ok(mut s) = c.open_uni().await {
            if s.write_all(&m).await.is_ok() {
                let _ = s.finish();
            }
        }
    };
    spawn_safe(rt, fut);
}

/// `tokio::spawn` gibi ama tokio dışındaki bir iş parçacığında da paniklemez. Başlatıldıysa `true`.
pub(crate) fn spawn_safe<F>(rt: Option<&tokio::runtime::Handle>, fut: F) -> bool
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    match tokio::runtime::Handle::try_current() {
        Ok(h) => {
            h.spawn(fut);
            true
        }
        Err(_) => match rt {
            Some(h) => {
                h.spawn(fut);
                true
            }
            // Çalışma zamanı hiç yoksa ileti gitmez ama uygulama da çökmez; bağlantı tazelenince durum yeniden gider.
            None => false,
        },
    }
}

fn state_msg(kind: u8, info: &Option<ScreenInfo>) -> Bytes {
    msg(kind, &serde_json::to_vec(info).unwrap_or_default())
}

/// Kare iletisi: `[tür][anahtar][zaman 8][veri]`.
fn frame_msg(kind: u8, key: bool, ts: u64, data: &[u8]) -> Bytes {
    let mut body = Vec::with_capacity(10 + data.len());
    body.push(kind);
    body.push(key as u8);
    body.extend_from_slice(&ts.to_be_bytes());
    body.extend_from_slice(data);
    Bytes::from(body)
}

/// Bağlantıya iletileri sırayla götüren görev ve kuyruğu.
fn spawn_queue(rt: Option<&tokio::runtime::Handle>, conn: &Connection, cap: usize) -> mpsc::Sender<Bytes> {
    let (q, mut rx) = mpsc::channel::<Bytes>(cap);
    let conn = conn.clone();
    spawn_safe(rt, async move {
        while let Some(m) = rx.recv().await {
            let Ok(mut s) = conn.open_uni().await else { break };
            if s.write_all(&m).await.is_err() {
                break;
            }
            let _ = s.finish();
        }
    });
    q
}

/// Kareyi izleyenlere dağıtır. Kuyruğu dolan izleyen için anahtar kare gerekir; `true`: kare kayboldu.
fn fan_out(s: &mut Stream, key: bool, m: &Bytes) -> bool {
    let mut lost = false;
    for w in s.watchers.values_mut() {
        if w.need_key && !key {
            continue;
        }
        match w.q.try_send(m.clone()) {
            Ok(()) => w.need_key = false,
            Err(_) => {
                w.need_key = true;
                lost = true;
            }
        }
    }
    lost
}

impl ScreenHub {
    /// Motor açılırken çağrılır: tokio dışındaki iş parçacıklarından da arka plan işi başlatabilelim.
    pub fn set_runtime(&self, h: tokio::runtime::Handle) {
        let _ = self.rt.set(h);
    }

    /// Denetim iletisini üyenin sıralı kuyruğuna koyar; kuyruk yoksa (bağlantı yeni) ayrı görevle gönderir.
    fn ctl(&self, st: &State, peer: &[u8; 32], c: &Connection, m: Bytes) {
        if let Some((cid, q)) = st.ctl_q.get(peer) {
            if *cid == c.stable_id() && q.try_send(m.clone()).is_ok() {
                return;
            }
        }
        send_ctl(self.rt.get(), c, m);
    }

    pub fn subscribe(&self) -> mpsc::Receiver<ScreenEvent> {
        // Girdi olayları da buradan geçiyor; tuş bırakmaları düşmesin diye geniş.
        let (tx, rx) = mpsc::channel(512);
        self.st.lock().unwrap().tx = Some(tx);
        rx
    }

    /// Şu an yayınımızı izleyen var mı? Kimse yokken kodlayıcı hiç çalışmasın diye soruluyor.
    pub fn watched(&self) -> bool {
        let st = self.st.lock().unwrap();
        st.screen.mine.is_some() && !st.screen.watchers.is_empty()
    }

    /// Yayınımızdan ağ yetişemediği için atılan kare sayısı. Sadece artar; kodlayıcı artışa bakar.
    pub fn drops(&self) -> u64 {
        self.st.lock().unwrap().screen.drops
    }

    /// Kameramızı izleyen var mı?
    pub fn cam_watched(&self) -> bool {
        let st = self.st.lock().unwrap();
        st.cam.mine.is_some() && !st.cam.watchers.is_empty()
    }

    pub fn mine(&self) -> Option<ScreenInfo> {
        self.st.lock().unwrap().screen.mine.clone()
    }

    pub fn my_cam(&self) -> Option<ScreenInfo> {
        self.st.lock().unwrap().cam.mine.clone()
    }

    pub fn sharer(&self, peer: &[u8; 32]) -> Option<ScreenInfo> {
        self.st.lock().unwrap().screen.sharers.get(peer).cloned()
    }

    pub fn cam_of(&self, peer: &[u8; 32]) -> Option<ScreenInfo> {
        self.st.lock().unwrap().cam.sharers.get(peer).cloned()
    }

    pub fn control_state(&self) -> ControlState {
        self.st.lock().unwrap().control()
    }

    fn announce(&self, cam: bool, info: Option<ScreenInfo>, conns: &[([u8; 32], Connection)]) {
        let kind = if cam { CAM_STATE } else { STATE };
        let m = state_msg(kind, &info);
        let st = self.st.lock().unwrap();
        for (p, c) in conns {
            self.ctl(&st, p, c, m.clone());
        }
    }

    pub fn start(&self, info: ScreenInfo, conns: &[([u8; 32], Connection)]) {
        self.st.lock().unwrap().screen.mine = Some(info.clone());
        self.announce(false, Some(info), conns);
    }

    pub fn stop(&self, conns: &[([u8; 32], Connection)]) {
        let controller = {
            let mut st = self.st.lock().unwrap();
            if st.screen.mine.take().is_none() {
                return;
            }
            st.screen.watchers.clear();
            // Yayın bitince kontrol de biter.
            st.requests.clear();
            let c = st.controller.take();
            st.control_changed();
            c
        };
        self.announce(false, None, conns);
        if let Some(p) = controller {
            if let Some((_, c)) = conns.iter().find(|(id, _)| *id == p) {
                let st = self.st.lock().unwrap();
                self.ctl(&st, &p, c, msg(CTRL_ANS, &[0]));
            }
        }
    }

    pub fn cam_start(&self, info: ScreenInfo, conns: &[([u8; 32], Connection)]) {
        self.st.lock().unwrap().cam.mine = Some(info.clone());
        self.announce(true, Some(info), conns);
    }

    pub fn cam_stop(&self, conns: &[([u8; 32], Connection)]) {
        {
            let mut st = self.st.lock().unwrap();
            if st.cam.mine.take().is_none() {
                return;
            }
            st.cam.watchers.clear();
        }
        self.announce(true, None, conns);
    }

    /// Kodlanmış bir kareyi izleyenlere gönderir.
    pub fn send(&self, key: bool, ts: u64, data: &[u8]) {
        let mut st = self.st.lock().unwrap();
        if st.screen.mine.is_none() || st.screen.watchers.is_empty() {
            return;
        }
        let m = frame_msg(FRAME, key, ts, data);
        if fan_out(&mut st.screen, key, &m) {
            st.screen.drops += 1;
            st.ask_key(false);
        }
    }

    /// Yayın sesinden bir Opus paketi: sadece ekranımı izleyenlere gider.
    pub fn audio_send(&self, data: &[u8]) {
        if data.is_empty() || data.len() > 4000 {
            return;
        }
        let mut st = self.st.lock().unwrap();
        if st.screen.mine.is_none() || st.screen.watchers.is_empty() {
            return;
        }
        let seq = st.audio_seq;
        st.audio_seq = seq.wrapping_add(1);
        let mut body = Vec::with_capacity(2 + data.len());
        body.extend_from_slice(&seq.to_be_bytes());
        body.extend_from_slice(data);
        let m = msg(AUDIO, &body);
        for peer in st.screen.watchers.keys() {
            if let Some((_, q)) = st.ctl_q.get(peer) {
                // Kuyruk doluysa bu paket gider; ses için beklemekten iyidir.
                let _ = q.try_send(m.clone());
            }
        }
    }

    /// Kodlanmış bir kamera karesini izleyenlere gönderir.
    pub fn cam_send(&self, key: bool, ts: u64, data: &[u8]) {
        let mut st = self.st.lock().unwrap();
        if st.cam.mine.is_none() || st.cam.watchers.is_empty() {
            return;
        }
        let m = frame_msg(CAM_FRAME, key, ts, data);
        if fan_out(&mut st.cam, key, &m) {
            st.ask_key(true);
        }
    }

    /// İzlenecek kişiyi değiştirir (`None`: kimseyi izleme).
    pub fn watch(&self, peer: Option<[u8; 32]>, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let mut st = self.st.lock().unwrap();
        let old = std::mem::replace(&mut st.watching, peer);
        if old == peer {
            return;
        }
        // Yeni izleme zaten anahtar kareyle başlıyor; eski kişiden kalan "kare eksik" işareti silinsin.
        st.gap.retain(|(cam, _)| *cam);
        if let Some(o) = old {
            // Başka birine geçtim ya da bıraktım: o kişideki kontrol isteğim/kontrolüm de biter.
            let had = st.requested == Some(o) || st.controlling == Some(o);
            if st.drop_own_control(&o) {
                st.control_changed();
            }
            if let Some(c) = conn(&o) {
                if had {
                    self.ctl(&st, &o, &c, msg(CTRL, &[0]));
                }
                self.ctl(&st, &o, &c, msg(WATCH, &[0]));
            }
        }
        if let Some((p, c)) = peer.and_then(|p| conn(&p).map(|c| (p, c))) {
            self.ctl(&st, &p, &c, msg(WATCH, &[1]));
        }
    }

    /// Kamerasını izleyeceğim kişileri belirler (boş: hiçbir kamerayı izleme).
    pub fn cam_watch(&self, peers: HashSet<[u8; 32]>, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let mut st = self.st.lock().unwrap();
        let old = std::mem::replace(&mut st.cam_watching, peers.clone());
        st.gap.retain(|(cam, p)| !*cam || peers.contains(p));
        for p in old.difference(&peers) {
            if let Some(c) = conn(p) {
                self.ctl(&st, p, &c, msg(CAM_WATCH, &[0]));
            }
        }
        for p in peers.difference(&old) {
            if let Some(c) = conn(p) {
                self.ctl(&st, p, &c, msg(CAM_WATCH, &[1]));
            }
        }
    }

    /// İzlerken görüntü bozulduysa paylaşandan anahtar kare ister.
    pub fn request_key(&self, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let st = self.st.lock().unwrap();
        if let Some((p, c)) = st.watching.and_then(|p| conn(&p).map(|c| (p, c))) {
            self.ctl(&st, &p, &c, msg(KEY, &[]));
        }
    }

    /// Bir kamera görüntüsü bozuldu: o kişiden anahtar kare iste.
    pub fn cam_request_key(&self, peer: [u8; 32], conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let st = self.st.lock().unwrap();
        if st.cam_watching.contains(&peer) {
            if let Some(c) = conn(&peer) {
                self.ctl(&st, &peer, &c, msg(CAM_KEY, &[]));
            }
        }
    }

    // ---------------- Uzaktan kontrol ----------------

    /// İzlediğim kişiden ekranını kontrol etmek için izin ister.
    pub fn control_request(&self, peer: [u8; 32], conn: impl Fn(&[u8; 32]) -> Option<Connection>) -> crate::Result<()> {
        let mut st = self.st.lock().unwrap();
        anyhow::ensure!(st.watching == Some(peer), "önce bu kişinin ekranını izle");
        let info = st.screen.sharers.get(&peer).ok_or_else(|| anyhow::anyhow!("bu kişi şu an ekran paylaşmıyor"))?;
        anyhow::ensure!(info.control, "bu cihaz uzaktan kontrol kabul etmiyor");
        if st.controlling == Some(peer) || st.requested == Some(peer) {
            return Ok(());
        }
        let c = conn(&peer).ok_or_else(|| anyhow::anyhow!("bu kişiyle bağlantı yok"))?;
        st.requested = Some(peer);
        self.ctl(&st, &peer, &c, msg(CTRL, &[1]));
        st.control_changed();
        Ok(())
    }

    /// İzleyen olarak isteğimden vazgeçerim ya da kontrolü bırakırım.
    pub fn control_release(&self, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let mut st = self.st.lock().unwrap();
        let Some(p) = st.controlling.or(st.requested) else { return };
        st.drop_own_control(&p);
        if let Some(c) = conn(&p) {
            self.ctl(&st, &p, &c, msg(CTRL, &[0]));
        }
        st.control_changed();
    }

    /// Paylaşan olarak bir isteğe cevap veririm. Aynı anda tek kişi kontrol edebilir; yeni izin eskisini düşürür.
    pub fn control_answer(&self, peer: [u8; 32], allow: bool, conn: impl Fn(&[u8; 32]) -> Option<Connection>) -> crate::Result<()> {
        let mut st = self.st.lock().unwrap();
        anyhow::ensure!(st.screen.mine.is_some(), "ekran paylaşmıyorsun");
        if !st.requests.remove(&peer) {
            st.control_changed();
            anyhow::bail!("bu kişinin bekleyen bir isteği yok");
        }
        if allow && !st.screen.watchers.contains_key(&peer) {
            st.control_changed();
            anyhow::bail!("bu kişi artık izlemiyor");
        }
        if allow {
            if let Some(old) = st.controller.take() {
                if old != peer {
                    if let Some(c) = conn(&old) {
                        self.ctl(&st, &old, &c, msg(CTRL_ANS, &[0]));
                    }
                }
            }
            st.controller = Some(peer);
        }
        if let Some(c) = conn(&peer) {
            self.ctl(&st, &peer, &c, msg(CTRL_ANS, &[allow as u8]));
        }
        st.control_changed();
        Ok(())
    }

    /// Sormadan kontrol verilecek kişiler. Listeden çıkan kişi o an kontrol ediyorsa kontrol ondan alınmaz;
    /// istersen "Kontrolü geri al" ile alırsın.
    pub fn set_trusted(&self, peers: HashSet<[u8; 32]>) {
        self.st.lock().unwrap().trusted = peers;
    }

    /// Paylaşan olarak kontrolü geri alırım (bekleyen istekler de reddedilir).
    pub fn control_revoke(&self, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let mut st = self.st.lock().unwrap();
        let mut to: Vec<[u8; 32]> = st.requests.drain().collect();
        if let Some(p) = st.controller.take() {
            to.push(p);
        }
        if to.is_empty() {
            return;
        }
        for p in to {
            if let Some(c) = conn(&p) {
                self.ctl(&st, &p, &c, msg(CTRL_ANS, &[0]));
            }
        }
        st.control_changed();
    }

    /// Kontrol ettiğim ekrana fare/klavye olayları gönderir. Kontrol bende değilse hiçbir şey gitmez.
    pub fn control_input(&self, events: &[InputEvent], conn: impl Fn(&[u8; 32]) -> Option<Connection>) -> bool {
        if events.is_empty() {
            return true;
        }
        let st = self.st.lock().unwrap();
        let Some(p) = st.controlling else { return false };
        let Some(c) = conn(&p) else { return false };
        // Bozuk değerler (NaN gibi) daha yola çıkmadan ayıklansın; JSON'da NaN olmuyor zaten.
        let clean: Vec<InputEvent> = events.iter().cloned().filter_map(InputEvent::sanitized).collect();
        for part in clean.chunks(MAX_INPUT_EVENTS) {
            let body = serde_json::to_vec(part).unwrap_or_default();
            self.ctl(&st, &p, &c, msg(INPUT, &body));
        }
        true
    }

    /// Yeni ses bağlantısı: paylaşıyorsam ya da bu kişiyi izliyorsam haber ver, gelen iletileri dinle.
    /// `changed`, paylaşan listesi değişince çağrılır.
    pub fn on_connect(self: &std::sync::Arc<Self>, peer: [u8; 32], c: Connection, changed: impl Fn() + Send + 'static) {
        let cid = c.stable_id();
        {
            let mut st = self.st.lock().unwrap();
            st.conn_ids.insert(peer, cid);
            let q = spawn_queue(self.rt.get(), &c, CTL_QUEUE);
            st.ctl_q.insert(peer, (cid, q));
            if st.screen.mine.is_some() {
                self.ctl(&st, &peer, &c, state_msg(STATE, &st.screen.mine));
            }
            if st.cam.mine.is_some() {
                self.ctl(&st, &peer, &c, state_msg(CAM_STATE, &st.cam.mine));
            }
            if st.watching == Some(peer) {
                self.ctl(&st, &peer, &c, msg(WATCH, &[1]));
            }
            if st.cam_watching.contains(&peer) {
                self.ctl(&st, &peer, &c, msg(CAM_WATCH, &[1]));
            }
        }
        let hub = self.clone();
        tokio::spawn(async move {
            let id = crate::team::hex(&peer);
            // Akışlar sırayla okunur: kareler ve girdiler gönderildiği sırada işlenir.
            while let Ok(mut r) = c.accept_uni().await {
                let Ok(d) = r.read_to_end(MAX_MSG).await else { continue };
                if hub.handle(peer, &id, &c, &d) {
                    changed();
                }
            }
            if hub.on_disconnect(&peer, cid) {
                changed();
            }
        });
    }

    fn handle(&self, peer: [u8; 32], id: &str, c: &Connection, d: &[u8]) -> bool {
        let Some((&kind, body)) = d.split_first() else { return false };
        let mut st = self.st.lock().unwrap();
        match kind {
            STATE | CAM_STATE => {
                let cam = kind == CAM_STATE;
                let info: Option<ScreenInfo> = serde_json::from_slice(body).unwrap_or(None);
                let s = if cam { &mut st.cam } else { &mut st.screen };
                let changed = match info {
                    Some(i) => s.sharers.insert(peer, i.clone()) != Some(i),
                    None => s.sharers.remove(&peer).is_some(),
                };
                // Yayın bitti: o ekranla ilgili kontrolüm de bitti.
                if !cam && !st.screen.sharers.contains_key(&peer) && st.drop_own_control(&peer) {
                    st.control_changed();
                }
                changed
            }
            WATCH | CAM_WATCH => {
                let cam = kind == CAM_WATCH;
                let on = body.first() == Some(&1);
                let rt = self.rt.get();
                let s = if cam { &mut st.cam } else { &mut st.screen };
                if on && s.mine.is_some() {
                    let q = spawn_queue(rt, c, QUEUE);
                    s.watchers.insert(peer, Watcher { q, need_key: true });
                    s.last_key_req = None;
                    st.ask_key(cam);
                } else {
                    s.watchers.remove(&peer);
                    if !cam && st.drop_viewer_control(&peer) {
                        st.control_changed();
                    }
                }
                false
            }
            KEY | CAM_KEY => {
                let cam = kind == CAM_KEY;
                let s = if cam { &mut st.cam } else { &mut st.screen };
                if let Some(w) = s.watchers.get_mut(&peer) {
                    w.need_key = true;
                    st.ask_key(cam);
                }
                false
            }
            FRAME | CAM_FRAME if body.len() >= 9 => {
                let cam = kind == CAM_FRAME;
                let wanted = if cam { st.cam_watching.contains(&peer) } else { st.watching == Some(peer) };
                if !wanted {
                    return false;
                }
                let key = body[0] == 1;
                if key {
                    st.gap.remove(&(cam, peer));
                } else if st.gap.contains(&(cam, peer)) {
                    return false;
                }
                let ts = u64::from_be_bytes(body[1..9].try_into().unwrap());
                let ev = ScreenEvent::Frame { peer: id.to_string(), cam, key, ts, data: body[9..].to_vec() };
                if !st.emit(ev) {
                    // Arayüz yetişemedi: kare kayboldu. Eskiden sonraki ara kareler yine gidiyordu, anahtar
                    // kare gelene kadar görüntü bozuk (lekeli, kaymış) görünüyordu. Şimdi onları da atıp
                    // temiz bir anahtar kare istiyoruz: kısa bir duraklama, bozukluk yok.
                    st.gap.insert((cam, peer));
                    self.ctl(&st, &peer, c, msg(if cam { CAM_KEY } else { KEY }, &[]));
                }
                false
            }
            CTRL => {
                let want = body.first() == Some(&1);
                if want {
                    // Sadece paylaşırken ve gerçekten izleyen biri isteyebilir.
                    // Kontrol kabul etmeyen yayında (telefon) istek hiç görünmesin.
                    if st.screen.mine.as_ref().is_some_and(|i| i.control) && st.screen.watchers.contains_key(&peer) && st.controller != Some(peer) {
                        if st.trusted.contains(&peer) && st.controller.is_none() {
                            // Bu kişiye sormadan kontrol izni verilmiş: pencere açmadan geçir. Başkası
                            // kontrol ediyorsa elinden almıyoruz, istek normal sorulur.
                            st.requests.remove(&peer);
                            st.controller = Some(peer);
                            self.ctl(&st, &peer, c, msg(CTRL_ANS, &[1]));
                            st.control_changed();
                        } else if st.requests.insert(peer) {
                            st.control_changed();
                        }
                    }
                } else if st.drop_viewer_control(&peer) {
                    st.control_changed();
                }
                false
            }
            CTRL_ANS => {
                let granted = body.first() == Some(&1);
                if granted {
                    if st.requested == Some(peer) && st.watching == Some(peer) {
                        st.requested = None;
                        st.controlling = Some(peer);
                        st.control_changed();
                    } else {
                        // İstemediğim ya da vazgeçtiğim bir izin: kabul etmiyorum, karşı taraf da bilsin.
                        self.ctl(&st, &peer, c, msg(CTRL, &[0]));
                    }
                } else if st.drop_own_control(&peer) {
                    st.control_changed();
                }
                false
            }
            INPUT => {
                // Asıl güvenlik kontrolü burası: izin verdiğim kişi dışında kimsenin girdisi geçmez.
                if st.screen.mine.is_none() || st.controller != Some(peer) || body.len() > MAX_INPUT_MSG {
                    return false;
                }
                // Tek tek çözüyoruz: bir bozuk olay yüzünden hepsi çöpe gitmesin.
                let Ok(raw) = serde_json::from_slice::<Vec<serde_json::Value>>(body) else { return false };
                let events: Vec<InputEvent> = raw
                    .into_iter()
                    .take(MAX_INPUT_EVENTS)
                    .filter_map(|v| serde_json::from_value::<InputEvent>(v).ok())
                    .filter_map(InputEvent::sanitized)
                    .collect();
                if !events.is_empty() {
                    let _ = st.emit(ScreenEvent::Input(events));
                }
                false
            }
            AUDIO if body.len() >= 3 => {
                if st.watching == Some(peer) {
                    let seq = u16::from_be_bytes([body[0], body[1]]);
                    let _ = st.emit(ScreenEvent::Audio { peer: id.to_string(), seq, data: body[2..].to_vec() });
                }
                false
            }
            _ => false,
        }
    }

    fn on_disconnect(&self, peer: &[u8; 32], cid: usize) -> bool {
        let mut st = self.st.lock().unwrap();
        if st.conn_ids.get(peer) != Some(&cid) {
            return false;
        }
        st.conn_ids.remove(peer);
        st.ctl_q.remove(peer);
        st.screen.watchers.remove(peer);
        st.cam.watchers.remove(peer);
        let ctl = st.drop_viewer_control(peer) | st.drop_own_control(peer);
        if ctl {
            st.control_changed();
        }
        let a = st.screen.sharers.remove(peer).is_some();
        let b = st.cam.sharers.remove(peer).is_some();
        a || b
    }

    /// Ses kanalından çıkınca her şey sıfırlanır.
    pub fn reset(&self) {
        let mut st = self.st.lock().unwrap();
        let had_ctl = st.controller.is_some() || st.controlling.is_some() || st.requested.is_some() || !st.requests.is_empty();
        st.screen = Stream::default();
        st.cam = Stream::default();
        st.watching = None;
        st.cam_watching.clear();
        st.conn_ids.clear();
        st.ctl_q.clear();
        st.requests.clear();
        st.controller = None;
        st.requested = None;
        st.controlling = None;
        if had_ctl {
            st.control_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn text_is_trimmed_and_capped() {
        let long = "a".repeat(MAX_TEXT + 50);
        assert_eq!(InputEvent::Text { s: long }.sanitized(), Some(InputEvent::Text { s: "a".repeat(MAX_TEXT) }));
        assert_eq!(InputEvent::Text { s: "\t\r\n".into() }.sanitized(), None);
        let ev: InputEvent = serde_json::from_str(r#"{"t":"text","s":"ç"}"#).unwrap();
        assert_eq!(ev, InputEvent::Text { s: "ç".into() });
    }

    use super::*;

    /// Tauri'nin eşzamanlı komutları ana iş parçacığında, tokio'nun dışında koşar. Eskiden burada panik
    /// olup uygulama kapanıyordu; şimdi saklanan tutamaçla iş yine başlamalı.
    #[test]
    fn spawn_from_plain_thread_does_not_panic() {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let h = rt.handle().clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let ok = std::thread::spawn(move || {
            spawn_safe(Some(&h), async move {
                tx.send(42).unwrap();
            })
        })
        .join()
        .expect("panik olmamalı");
        assert!(ok);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), 42);
        // Tutamaç da yoksa sessizce vazgeçer, yine panik yok.
        assert!(!std::thread::spawn(|| spawn_safe(None, async {})).join().unwrap());
    }

    #[test]
    fn hub_without_runtime_or_connections_is_safe() {
        let hub = ScreenHub::default();
        let info = ScreenInfo { width: 1280, height: 720, fps: 30, codec: "vp8".into(), control: true };
        std::thread::spawn(move || {
            hub.start(info.clone(), &[]);
            hub.cam_start(info, &[]);
            hub.send(true, 0, &[1, 2, 3]);
            hub.cam_send(true, 0, &[1, 2, 3]);
            hub.watch(None, |_| None);
            hub.cam_watch(HashSet::new(), |_| None);
            hub.request_key(|_| None);
            assert!(!hub.control_input(&[InputEvent::Move { x: 0.5, y: 0.5 }], |_| None));
            hub.control_release(|_| None);
            hub.control_revoke(|_| None);
            assert!(hub.control_answer([1; 32], true, |_| None).is_err(), "istek yokken izin verilemez");
            assert!(hub.control_request([1; 32], |_| None).is_err(), "izlemeden kontrol istenemez");
            hub.stop(&[]);
            hub.cam_stop(&[]);
        })
        .join()
        .expect("panik olmamalı");
    }

    #[test]
    fn input_events_are_sanitized() {
        let bad = [
            InputEvent::Move { x: f32::NAN, y: 0.1 },
            InputEvent::Button { b: 9, down: true },
            InputEvent::Key { code: "".into(), down: true },
            InputEvent::Key { code: "Key A".into(), down: true },
            InputEvent::Key { code: "x".repeat(40), down: true },
        ];
        for e in bad {
            assert!(e.clone().sanitized().is_none(), "{e:?} geçmemeli");
        }
        assert_eq!(InputEvent::Move { x: 2.0, y: -1.0 }.sanitized(), Some(InputEvent::Move { x: 1.0, y: 0.0 }));
        assert_eq!(InputEvent::Wheel { dx: 0, dy: 99999 }.sanitized(), Some(InputEvent::Wheel { dx: 0, dy: 2400 }));
        assert_eq!(InputEvent::Key { code: "KeyA".into(), down: false }.sanitized(), Some(InputEvent::Key { code: "KeyA".into(), down: false }));
        // Arayüzün gönderdiği biçim.
        let v: Vec<InputEvent> = serde_json::from_str(r#"[{"t":"move","x":0.25,"y":0.75},{"t":"btn","b":0,"down":true},{"t":"wheel","dx":0,"dy":-120},{"t":"key","code":"Enter","down":true}]"#).unwrap();
        assert_eq!(v.len(), 4);
    }
}
