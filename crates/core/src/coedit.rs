//! Birlikte düzenleme: aynı dosyayı aynı anda birden çok kişi düzenliyor, herkes ötekilerin imlecini
//! görüyor. Metin bir CRDT'de (Yjs'nin Rust hali yrs) tutuluyor; böylece iki kişi aynı anda yazsa da
//! kimsenin harfi kaybolmuyor, sıralama da herkeste aynı çıkıyor.
//!
//! Diske yazma kuralı (dosya kaybı olmasın diye en önemli kısım):
//! - Oturumda düğüm kimliği en küçük olan "yazıcı". Diske sadece o yazar, başka kimse dokunmaz.
//!   Yazılan dosya normal senkronla (git) herkese gider; aynı içerik olduğu için çakışma çıkmaz.
//! - Yazma atomik: önce geçici dosya, sonra yeniden adlandırma. Yarım dosya hiç oluşmaz.
//! - Yazıcı yazmadan önce diske bakar: biri dosyayı dışarıdan (Not Defteri vs.) değiştirdiyse o fark da
//!   belgeye işlenir, üzerine yazılıp kaybolmaz.
//! - Yazıcı ayrılırsa ya da bağlantısı koparsa sıradaki kişi yazıcı olur; belgesi zaten güncel.
//!
//! Ağda bir ileti kaybolsa bile metin kaybolmasın diye herkes 2 saniyede bir "bende bu kadarı var"
//! (durum vektörü) yolluyor; karşı taraf eksik kalan ne varsa tekrar gönderiyor.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use iroh::endpoint::Connection;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use uuid::Uuid;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, GetString, OffsetKind, Options, ReadTxn, StateVector, Text, Transact, Update};

use crate::net::{Net, COEDIT_ALPN};

/// Birlikte düzenlenebilecek en büyük dosya.
pub const MAX_FILE: usize = 1024 * 1024;
/// Ağdan gelen tek iletinin sınırı (bütün belge durumu da buna sığmalı).
const MAX_MSG: usize = 8 * 1024 * 1024;
/// İmleç/ad bilgisi sınırı.
const MAX_AWARE: usize = 4096;
/// Diske yazmadan önce ne kadar beklenir (yazarken her harfte diske gitmesin).
const WRITE_DELAY: Duration = Duration::from_millis(300);
/// Açarken başkası bu dosyayı zaten düzenliyor mu diye bu kadar bekliyoruz.
const JOIN_WAIT: Duration = Duration::from_millis(1500);
/// Eşitleme yoklaması aralığı ve bir katılımcıdan bu kadar ses çıkmazsa gitmiş sayılır.
const SYNC_EVERY: Duration = Duration::from_secs(2);
const PEER_GONE: Duration = Duration::from_secs(9);
/// Hatırlanan yazılmış sürüm sayısı.
const WRITTEN_KEEP: usize = 256;
/// Belgedeki metnin adı; arayüzdeki Yjs belgesi de bu adı kullanır.
pub const TEXT: &str = "metin";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
enum Msg {
    /// "Bu dosyayı açtım." Açık olanlar `Here` ile cevap verir.
    Hello { folder: Uuid, path: String },
    /// "Ben de buradayım, belgenin hali bu."
    Here { folder: Uuid, path: String, state: Vec<u8>, written: Vec<[u8; 32]> },
    Update { folder: Uuid, path: String, data: Vec<u8> },
    Aware { folder: Uuid, path: String, data: String },
    Bye { folder: Uuid, path: String },
    /// Yazıcı dosyayı bu içerikle yazdı (özeti). Bu sürüm senkronla geri gelirse "dışarıdan
    /// değişiklik" sayılmasın diye herkes hatırlıyor.
    Written { folder: Uuid, path: String, hash: [u8; 32] },
    /// "Bende bu kadarı var" (durum vektörü). Karşı taraf eksik olanı `Update` ile yollar.
    Sync { folder: Uuid, path: String, sv: Vec<u8> },
}

/// Arayüze giden olaylar.
#[derive(Debug, Clone)]
pub enum CoEvent {
    /// Başkasından gelen değişiklik (Yjs güncellemesi).
    Update(Vec<u8>),
    /// Birinin imleç/ad bilgisi; boş metin: ayrıldı.
    Aware { peer: String, data: String },
    /// Oturumdakiler (onaltılık kimlik) ve diske yazan kişi.
    Peers { peers: Vec<String>, writer: String },
    /// Dosya diske yazıldı (yazıcı bizsek).
    Saved,
    /// Diske yazılamadı.
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Key(Uuid, u64);

fn key_of(folder: Uuid, path: &str) -> Key {
    Key(folder, u64::from_le_bytes(blake3::hash(path.as_bytes()).as_bytes()[..8].try_into().unwrap()))
}

struct Session {
    folder: Uuid,
    path: String,
    abs: PathBuf,
    doc: Doc,
    /// Katılımcılar ve onlardan en son ne zaman haber geldi.
    peers: HashMap<[u8; 32], Instant>,
    ui: Option<mpsc::UnboundedSender<CoEvent>>,
    aware: HashMap<[u8; 32], String>,
    /// Diske en son yazdığımız (ya da açarken okuduğumuz) metin ve o anki belge durumu. `None`:
    /// yazıcılığı yeni devraldık, diskteki eski olabilir; dışarıdan değişmiş saymadan belgeyi yaz.
    last_written: Option<String>,
    base: Option<Vec<u8>>,
    writing: bool,
    /// Bu oturumda yazılmış (ya da başlangıçtaki) metinlerin özetleri. Bunlardan biri diske geri
    /// gelirse (senkron eski sürümü getirdiyse) dışarıdan değişiklik değildir; içeriği zaten belgede.
    written: VecDeque<[u8; 32]>,
    /// Aynı anda iki yazma olmasın (biri ötekinin yazdığını "dışarıdan değişiklik" sanmasın).
    flush_lock: Arc<tokio::sync::Mutex<()>>,
    /// Açılış bitti (belge diskten ya da başkasından dolduruldu). Bitmeden diske yazılmaz,
    /// yoksa yarı boş belge dosyanın üzerine yazılabilirdi.
    ready: bool,
}

#[derive(Default)]
struct State {
    sessions: HashMap<Key, Session>,
    /// Üye başına giden kuyruk (gönderim görevi bağlantıyı kendi kurar ve korur).
    links: HashMap<[u8; 32], mpsc::UnboundedSender<Vec<u8>>>,
}

/// Birlikte düzenleme merkezi; motor bir tane tutar.
pub struct CoEdit {
    net: Net,
    me: [u8; 32],
    st: Mutex<State>,
    readonly: Mutex<HashSet<[u8; 32]>>,
}

/// Aynı içerikten herkes aynı başlangıcı üretsin diye: içerikten türeyen istemci kimliği.
/// İki kişi aynı dosyayı aynı anda açıp ikisi de diskten başlatırsa metin iki kez eklenmez.
fn seed_client(text: &str) -> u64 {
    let h = blake3::hash(text.as_bytes());
    (u64::from_le_bytes(h.as_bytes()[..8].try_into().unwrap()) & 0x3FFF_FFFF) | 1
}

fn doc_with_id(id: u64) -> Doc {
    Doc::with_options(Options { client_id: yrs::block::ClientID::new(id), offset_kind: OffsetKind::Utf16, ..Default::default() })
}

fn new_doc() -> Doc {
    // Yerel kimlik rastgele; tohum kimliklerinden (üst bit 0) ayrı kalsın diye üst biti 1.
    doc_with_id((rand::random::<u64>() & 0x3FFF_FFFF) | 0x4000_0000)
}

/// Diskteki metinden başlangıç güncellemesi (herkeste aynı).
pub fn seed_update(text: &str) -> Vec<u8> {
    let d = doc_with_id(seed_client(text));
    let t = d.get_or_insert_text(TEXT);
    let mut tx = d.transact_mut();
    if !text.is_empty() {
        t.insert(&mut tx, 0, text);
    }
    tx.encode_update_v1()
}

fn text_of(doc: &Doc) -> String {
    let t = doc.get_or_insert_text(TEXT);
    let tx = doc.transact();
    t.get_string(&tx)
}

fn full_state(doc: &Doc) -> Vec<u8> {
    doc.transact().encode_state_as_update_v1(&StateVector::default())
}

fn apply(doc: &Doc, data: &[u8]) -> bool {
    let Ok(u) = Update::decode_v1(data) else { return false };
    doc.transact_mut().apply_update(u).is_ok()
}

/// `from` → `to` farkını belgeye işler; dönen güncelleme ötekilere gider. Belgenin metni `from`
/// olmalı (dışarıdan değişikliği işlerken bunu `base` kopyasında yapıyoruz).
fn apply_diff(doc: &Doc, from: &str, to: &str) -> Option<Vec<u8>> {
    if from == to {
        return None;
    }
    // UTF-16 birimleriyle ortak baş ve son; arası silinip yenisi yazılıyor. Kısa ve güvenli.
    let a: Vec<u16> = from.encode_utf16().collect();
    let b: Vec<u16> = to.encode_utf16().collect();
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    // Vekil çiftini ortadan bölmeyelim.
    while pre > 0 && (0xDC00..0xE000).contains(&a.get(pre).copied().unwrap_or(0)) {
        pre -= 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    while suf > 0 && (0xD800..0xDC00).contains(&a.get(a.len() - suf - 1).copied().unwrap_or(0)) {
        suf -= 1;
    }
    let del = a.len() - pre - suf;
    let ins = String::from_utf16_lossy(&b[pre..b.len() - suf]);
    let t = doc.get_or_insert_text(TEXT);
    let mut tx = doc.transact_mut();
    let len = t.len(&tx);
    let pos = (pre as u32).min(len);
    let del = (del as u32).min(len - pos);
    if del > 0 {
        t.remove_range(&mut tx, pos, del);
    }
    if !ins.is_empty() {
        t.insert(&mut tx, pos, &ins);
    }
    Some(tx.encode_update_v1())
}

/// Dışarıdan yapılan değişikliği (son yazdığımız `last` → diskteki `disk`) belgeye taşır. Farkı son
/// yazdığımız andaki belge kopyasında üretiyoruz; o yüzden arada başkalarının yazdıkları kaymıyor,
/// CRDT ikisini de birleştiriyor.
fn external_update(base: &[u8], last: &str, disk: &str) -> Option<Vec<u8>> {
    let tmp = new_doc();
    if !apply(&tmp, base) || text_of(&tmp) != last {
        return None;
    }
    apply_diff(&tmp, last, disk)
}

fn hash_text(t: &str) -> [u8; 32] {
    *blake3::hash(t.as_bytes()).as_bytes()
}

fn remember(s: &mut Session, h: [u8; 32]) {
    if !s.written.contains(&h) {
        if s.written.len() >= WRITTEN_KEEP {
            s.written.pop_front();
        }
        s.written.push_back(h);
    }
}

fn read_text(abs: &std::path::Path) -> Result<String> {
    let m = std::fs::metadata(abs)?;
    anyhow::ensure!(m.is_file(), "dosya değil");
    anyhow::ensure!(m.len() as usize <= MAX_FILE, "birlikte düzenleme en fazla 1 MB'lık metin dosyalarında açılıyor");
    let b = std::fs::read(abs)?;
    String::from_utf8(b).map_err(|_| anyhow::anyhow!("bu dosya düz metin değil, birlikte düzenlenemez"))
}

/// Atomik yazma: yarım dosya kalmaz, eski içerik ancak yenisi tam yazılınca değişir.
fn write_atomic(abs: &std::path::Path, text: &str) -> Result<()> {
    // Adı ".rustsync-tmp-" ile başlıyor: senkron bunu görmezden gelir, yarım hali kimseye gitmez.
    let tmp = abs.with_file_name(format!(".rustsync-tmp-ortak-{:016x}", rand::random::<u64>()));
    {
        use std::io::Write;
        // Yazarken hata olursa (disk dolu gibi) yarım geçici dosya klasörde kalmasın.
        let res = (|| -> std::io::Result<()> {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()
        })();
        if let Err(e) = res {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
    }
    if let Err(e) = std::fs::rename(&tmp, abs) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

impl CoEdit {
    pub fn new(net: Net) -> Arc<CoEdit> {
        let me = net.node_id();
        Arc::new(CoEdit { net, me, st: Mutex::new(State::default()), readonly: Mutex::new(HashSet::new()) })
    }

    /// Dosya değiştirme izni olmayan üyeler (motor ekip listesi değişince söyler). Onlardan gelen düzenleme
    /// belgeye girmez, diske de onlar yazmaz.
    pub fn set_readonly(&self, ro: HashSet<[u8; 32]>) {
        *self.readonly.lock().unwrap() = ro;
    }

    fn is_ro(&self, n: &[u8; 32]) -> bool {
        self.readonly.lock().unwrap().contains(n)
    }

    /// Gelen bağlantıları dinler (motor başlarken bir kez).
    pub fn spawn_accept(self: &Arc<Self>) {
        let this = Arc::downgrade(self);
        let net = self.net.clone();
        tokio::spawn(async move {
            while let Ok((peer, c)) = net.accept_coedit().await {
                let Some(this) = this.upgrade() else { return };
                this.read_conn(peer, c);
            }
        });
    }

    /// Diske yazan: değiştirebilenlerden en küçük kimlikli. İzleyici yazıcı olursa yazdığı hiçbir yere
    /// gitmezdi (onun değişikliği ekipçe alınmıyor). Hepsi izleyiciyse kimse yazmasın diye kendimiz değil,
    /// en küçük kimlik döner (yazma zaten izleyicide geri alınır).
    fn writer_of(&self, s: &Session) -> [u8; 32] {
        let ro = self.readonly.lock().unwrap();
        let all = || s.peers.keys().copied().chain(std::iter::once(self.me));
        all().filter(|n| !ro.contains(n)).min().unwrap_or_else(|| all().min().unwrap())
    }

    fn peers_event(&self, s: &Session) -> CoEvent {
        let mut peers: Vec<String> = s.peers.keys().map(crate::team::hex).collect();
        peers.sort();
        CoEvent::Peers { peers, writer: crate::team::hex(&self.writer_of(s)) }
    }

    fn ui(s: &Session, ev: CoEvent) {
        if let Some(u) = &s.ui {
            let _ = u.send(ev);
        }
    }

    /// Gelen bağlantıdaki iletileri sırayla işler.
    fn read_conn(self: &Arc<Self>, peer: [u8; 32], c: Connection) {
        let this = Arc::downgrade(self);
        tokio::spawn(async move {
            while let Ok(mut r) = c.accept_uni().await {
                let Ok(d) = r.read_to_end(MAX_MSG).await else { continue };
                let Some(this) = this.upgrade() else { return };
                if let Ok(m) = postcard::from_bytes::<Msg>(&d) {
                    this.handle(peer, m);
                }
            }
        });
    }

    /// Üyeye ileti gönderir. Her üyenin kendi sıralı kuyruğu var; bağlantıyı gönderim görevi kurar.
    fn send(self: &Arc<Self>, peer: [u8; 32], m: &Msg) {
        let Ok(b) = postcard::to_allocvec(m) else { return };
        let mut st = self.st.lock().unwrap();
        if let Some(tx) = st.links.get(&peer) {
            if tx.send(b.clone()).is_ok() {
                return;
            }
        }
        let (tx, rx) = mpsc::unbounded_channel();
        let _ = tx.send(b);
        st.links.insert(peer, tx.clone());
        drop(st);
        self.spawn_link(peer, tx, rx);
    }

    fn spawn_link(self: &Arc<Self>, peer: [u8; 32], me_tx: mpsc::UnboundedSender<Vec<u8>>, mut rx: mpsc::UnboundedReceiver<Vec<u8>>) {
        let this = Arc::downgrade(self);
        let net = self.net.clone();
        tokio::spawn(async move {
            let mut conn: Option<Connection> = None;
            'msgs: while let Some(m) = rx.recv().await {
                // Gönderemezsek bir kez yeniden bağlanıp deniyoruz; yine olmazsa bu kuyruk biter.
                // Kaybolan iletiyi 2 saniyelik eşitleme yoklaması geri getirir.
                for _ in 0..2 {
                    if conn.is_none() {
                        conn = net.connect_member(&peer, COEDIT_ALPN).await.ok();
                    }
                    let Some(c) = &conn else { break };
                    let ok = async {
                        let mut s = c.open_uni().await?;
                        s.write_all(&m).await?;
                        s.finish()?;
                        anyhow::Ok(())
                    }
                    .await
                    .is_ok();
                    if ok {
                        continue 'msgs;
                    }
                    conn = None;
                }
                break;
            }
            // Kuyruk bitti: bu üyeye ulaşamıyoruz. Kayıt bizim kuyruğumuzsa sil, sonraki ileti yenisini kurar.
            if let Some(this) = this.upgrade() {
                let mut st = this.st.lock().unwrap();
                if st.links.get(&peer).is_some_and(|t| t.same_channel(&me_tx)) {
                    st.links.remove(&peer);
                }
            }
        });
    }

    /// Katılımcı ayrıldı ya da sesi kesildi.
    fn drop_peer(self: &Arc<Self>, st: &mut State, k: Key, peer: [u8; 32]) {
        let Some(s) = st.sessions.get_mut(&k) else { return };
        let was_writer = self.writer_of(s) == peer;
        if s.peers.remove(&peer).is_none() {
            return;
        }
        s.aware.remove(&peer);
        Self::ui(s, CoEvent::Aware { peer: crate::team::hex(&peer), data: String::new() });
        Self::ui(s, self.peers_event(s));
        if was_writer && self.writer_of(s) == self.me {
            // Yazıcılığı devraldık: belgedeki her şeyi diske yaz (disk eski olabilir).
            s.last_written = None;
            s.base = None;
            self.schedule_write(s, k);
        }
    }

    /// Katılımcıyı ekler ya da "hâlâ burada" diye işaretler.
    fn touch_peer(&self, s: &mut Session, peer: [u8; 32]) {
        if s.peers.insert(peer, Instant::now()).is_none() {
            Self::ui(s, self.peers_event(s));
        }
    }

    fn handle(self: &Arc<Self>, peer: [u8; 32], m: Msg) {
        match m {
            Msg::Hello { folder, path } => {
                let k = key_of(folder, &path);
                let (state, aw, written) = {
                    let mut st = self.st.lock().unwrap();
                    let Some(s) = st.sessions.get_mut(&k) else { return };
                    if s.path != path {
                        return;
                    }
                    self.touch_peer(s, peer);
                    (full_state(&s.doc), s.aware.get(&self.me).cloned(), s.written.iter().copied().collect::<Vec<_>>())
                };
                self.send(peer, &Msg::Here { folder, path: path.clone(), state, written });
                // İmlecimizi de yollayalım.
                if let Some(data) = aw {
                    self.send(peer, &Msg::Aware { folder, path, data });
                }
            }
            Msg::Here { folder, path, state, written } => {
                let k = key_of(folder, &path);
                let mut st = self.st.lock().unwrap();
                let Some(s) = st.sessions.get_mut(&k) else { return };
                if s.path != path {
                    return;
                }
                if !self.is_ro(&peer) {
                    let _ = apply(&s.doc, &state);
                }
                for h in written.into_iter().take(WRITTEN_KEEP) {
                    remember(s, h);
                }
                self.touch_peer(s, peer);
                // Onun belgesinde olup bizde olmayan neyse arayüze de geçsin (izleyicininki hariç).
                if !self.is_ro(&peer) {
                    Self::ui(s, CoEvent::Update(state));
                }
                if self.writer_of(s) == self.me {
                    self.schedule_write(s, k);
                }
            }
            Msg::Update { folder, path, data } => {
                let k = key_of(folder, &path);
                let mut st = self.st.lock().unwrap();
                let Some(s) = st.sessions.get_mut(&k) else { return };
                if s.path != path || !s.peers.contains_key(&peer) || self.is_ro(&peer) {
                    return;
                }
                if apply(&s.doc, &data) {
                    s.peers.insert(peer, Instant::now());
                    Self::ui(s, CoEvent::Update(data));
                    if self.writer_of(s) == self.me {
                        self.schedule_write(s, k);
                    }
                }
            }
            Msg::Aware { folder, path, data } => {
                if data.len() > MAX_AWARE {
                    return;
                }
                let k = key_of(folder, &path);
                let mut st = self.st.lock().unwrap();
                let Some(s) = st.sessions.get_mut(&k) else { return };
                if s.path != path || !s.peers.contains_key(&peer) {
                    return;
                }
                s.aware.insert(peer, data.clone());
                Self::ui(s, CoEvent::Aware { peer: crate::team::hex(&peer), data });
            }
            Msg::Written { folder, path, hash } => {
                let k = key_of(folder, &path);
                let mut st = self.st.lock().unwrap();
                let Some(s) = st.sessions.get_mut(&k) else { return };
                if s.path == path && s.peers.contains_key(&peer) {
                    remember(s, hash);
                }
            }
            Msg::Bye { folder, path } => {
                let k = key_of(folder, &path);
                let mut st = self.st.lock().unwrap();
                if st.sessions.get(&k).is_some_and(|s| s.path == path) {
                    self.drop_peer(&mut st, k, peer);
                }
            }
            Msg::Sync { folder, path, sv } => {
                let k = key_of(folder, &path);
                let diff = {
                    let mut st = self.st.lock().unwrap();
                    let Some(s) = st.sessions.get_mut(&k) else { return };
                    if s.path != path || !s.ready {
                        return;
                    }
                    let Ok(sv) = StateVector::decode_v1(&sv) else { return };
                    // Bağlantısı kopup geri gelen ya da "merhaba"sı kaybolan katılımcı da böyle geri gelir.
                    self.touch_peer(s, peer);
                    if self.writer_of(s) == self.me {
                        // Yazıcı değiştiyse (daha küçük kimlikli biri çıktı) bir şey kaçmasın.
                        self.schedule_write(s, k);
                    }
                    let d = s.doc.transact().encode_diff_v1(&sv);
                    let empty = Update::decode_v1(&d).map(|u| u.is_empty()).unwrap_or(true);
                    (!empty).then_some(d)
                };
                if let Some(data) = diff {
                    self.send(peer, &Msg::Update { folder, path, data });
                }
            }
        }
    }

    /// Dosyayı birlikte düzenlemeye açar. Başkası açıksa onun belgesine katılır, değilse diskten başlar.
    /// Dönen: belgenin tam hali (arayüz kendi Yjs belgesine uygular) ve olay kanalı.
    pub async fn open(self: &Arc<Self>, folder: Uuid, path: &str, abs: PathBuf) -> Result<(Vec<u8>, mpsc::UnboundedReceiver<CoEvent>)> {
        let k = key_of(folder, path);
        let (tx, rx) = mpsc::unbounded_channel();
        {
            let mut st = self.st.lock().unwrap();
            if let Some(s) = st.sessions.get_mut(&k) {
                if s.path == path {
                    // Aynı dosya tekrar açıldı (pencere yenilendi): kaldığı yerden.
                    s.ui = Some(tx);
                    let state = full_state(&s.doc);
                    Self::ui(s, self.peers_event(s));
                    return Ok((state, rx));
                }
            }
        }
        let disk = {
            let abs = abs.clone();
            tokio::task::spawn_blocking(move || read_text(&abs)).await??
        };
        {
            let mut st = self.st.lock().unwrap();
            st.sessions.insert(
                k,
                Session {
                    folder,
                    path: path.to_string(),
                    abs,
                    doc: new_doc(),
                    peers: HashMap::new(),
                    ui: Some(tx),
                    aware: HashMap::new(),
                    last_written: Some(disk.clone()),
                    base: None,
                    written: VecDeque::new(),
                    writing: false,
                    flush_lock: Arc::new(tokio::sync::Mutex::new(())),
                    ready: false,
                },
            );
        }
        // Ekiptekilere "açtım" de; açık olan varsa belgesini yollar.
        for p in self.net.peers() {
            self.send(p.node_id, &Msg::Hello { folder, path: path.to_string() });
        }
        let start = tokio::time::Instant::now();
        while start.elapsed() < JOIN_WAIT {
            if self.st.lock().unwrap().sessions.get(&k).is_some_and(|s| !s.peers.is_empty() && !text_of(&s.doc).is_empty()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let (state, seed_to) = {
            let mut st = self.st.lock().unwrap();
            let s = st.sessions.get_mut(&k).ok_or_else(|| anyhow::anyhow!("oturum kapandı"))?;
            let writer = self.writer_of(s) == self.me;
            // Belgeyi diskten doldurma kuralı: oturumda kimse yoksa biz doldururuz. Aynı anda açıldıysa
            // (herkesin belgesi boş) sadece yazıcı doldurur, ötekiler ondan alır; böylece metin iki kez
            // eklenmez. Tohum içerikten türediği için aynı dosyadan iki tohum yine tek metin verir.
            let mut seed_to = Vec::new();
            if text_of(&s.doc).is_empty() && (s.peers.is_empty() || writer) {
                let seed = seed_update(&disk);
                apply(&s.doc, &seed);
                seed_to = s.peers.keys().map(|p| (*p, seed.clone())).collect();
            }
            // Belge diskle aynıysa bu an "son yazılan" sayılır; değilse yazıcı olduğumuzda belgeyi yazarız.
            // Başlangıç metni de "bilinen sürüm": senkron onu geri getirirse yazılanlar silinmesin.
            remember(s, hash_text(&disk));
            if text_of(&s.doc) == disk {
                s.base = Some(full_state(&s.doc));
            } else {
                s.last_written = None;
            }
            s.ready = true;
            Self::ui(s, self.peers_event(s));
            if writer {
                self.schedule_write(s, k);
            }
            (full_state(&s.doc), seed_to)
        };
        for (p, data) in seed_to {
            self.send(p, &Msg::Update { folder, path: path.to_string(), data });
        }
        Ok((state, rx))
    }

    /// Arayüzde yapılan değişiklik: belgeye işle, ötekilere yolla, yazıcıysak diske yaz.
    pub fn local_update(self: &Arc<Self>, folder: Uuid, path: &str, data: &[u8]) -> Result<()> {
        let k = key_of(folder, path);
        let peers: Vec<[u8; 32]> = {
            let mut st = self.st.lock().unwrap();
            let s = st.sessions.get_mut(&k).filter(|s| s.path == path).ok_or_else(|| anyhow::anyhow!("dosya birlikte düzenlemede açık değil"))?;
            anyhow::ensure!(apply(&s.doc, data), "bozuk değişiklik");
            if self.writer_of(s) == self.me {
                self.schedule_write(s, k);
            }
            s.peers.keys().copied().collect()
        };
        let m = Msg::Update { folder, path: path.to_string(), data: data.to_vec() };
        for p in peers {
            self.send(p, &m);
        }
        Ok(())
    }

    /// İmleç/seçim bilgisi (arayüzün JSON'u, olduğu gibi gider).
    pub fn local_aware(self: &Arc<Self>, folder: Uuid, path: &str, data: String) -> Result<()> {
        anyhow::ensure!(data.len() <= MAX_AWARE, "imleç bilgisi çok uzun");
        let k = key_of(folder, path);
        let peers: Vec<[u8; 32]> = {
            let mut st = self.st.lock().unwrap();
            let s = st.sessions.get_mut(&k).filter(|s| s.path == path).ok_or_else(|| anyhow::anyhow!("dosya birlikte düzenlemede açık değil"))?;
            s.aware.insert(self.me, data.clone());
            s.peers.keys().copied().collect()
        };
        let m = Msg::Aware { folder, path: path.to_string(), data };
        for p in peers {
            self.send(p, &m);
        }
        Ok(())
    }

    /// Düzenlemeyi kapatır. Yazıcıysak son hali hemen diske yazılır.
    pub async fn close(self: &Arc<Self>, folder: Uuid, path: &str) -> Result<()> {
        let k = key_of(folder, path);
        let (writer, peers) = {
            let st = self.st.lock().unwrap();
            let Some(s) = st.sessions.get(&k).filter(|s| s.path == path) else { return Ok(()) };
            (self.writer_of(s) == self.me, s.peers.keys().copied().collect::<Vec<_>>())
        };
        let res = if writer { self.flush(k).await } else { Ok(()) };
        self.st.lock().unwrap().sessions.remove(&k);
        let m = Msg::Bye { folder, path: path.to_string() };
        for p in peers {
            self.send(p, &m);
        }
        res
    }

    /// Açık oturumların hepsini kapatır (motor kapanırken); yazıcı olduklarımız diske yazılır.
    pub async fn close_all(self: &Arc<Self>) {
        let keys: Vec<(Uuid, String)> = self.st.lock().unwrap().sessions.values().map(|s| (s.folder, s.path.clone())).collect();
        for (f, p) in keys {
            let _ = self.close(f, &p).await;
        }
    }

    /// Şu an belgedeki metin (testler ve teşhis için).
    pub fn text(&self, folder: Uuid, path: &str) -> Option<String> {
        self.st.lock().unwrap().sessions.get(&key_of(folder, path)).map(|s| text_of(&s.doc))
    }

    /// Bu oturumda diske yazan biz miyiz.
    pub fn is_writer(&self, folder: Uuid, path: &str) -> bool {
        self.st.lock().unwrap().sessions.get(&key_of(folder, path)).is_some_and(|s| self.writer_of(s) == self.me)
    }

    pub fn participants(&self, folder: Uuid, path: &str) -> usize {
        self.st.lock().unwrap().sessions.get(&key_of(folder, path)).map(|s| s.peers.len() + 1).unwrap_or(0)
    }

    /// Kısa bir bekleyişten sonra diske yazmayı planlar. Kilit tutulurken çağrılır (oturum elde).
    fn schedule_write(self: &Arc<Self>, s: &mut Session, k: Key) {
        if s.writing || !s.ready {
            return;
        }
        s.writing = true;
        let this = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(WRITE_DELAY).await;
            let _ = this.flush(k).await;
        });
    }

    /// Yazıcıysak belgeyi diske yazar. Dışarıdan yapılmış değişiklik varsa önce belgeye işler.
    async fn flush(self: &Arc<Self>, k: Key) -> Result<()> {
        let lock = {
            let st = self.st.lock().unwrap();
            let Some(s) = st.sessions.get(&k) else { return Ok(()) };
            s.flush_lock.clone()
        };
        let _g = lock.lock().await;
        let (abs, last, base, known) = {
            let mut st = self.st.lock().unwrap();
            let Some(s) = st.sessions.get_mut(&k) else { return Ok(()) };
            s.writing = false;
            if !s.ready || self.writer_of(s) != self.me {
                return Ok(());
            }
            (s.abs.clone(), s.last_written.clone(), s.base.clone(), s.written.clone())
        };
        let disk = {
            let abs = abs.clone();
            tokio::task::spawn_blocking(move || read_text(&abs).ok()).await.ok().flatten()
        };
        // Biz açıkken dosya dışarıdan değişmiş mi? Öyleyse farkı belgeye işle, kaybolmasın.
        let ext = match (&last, &base, &disk) {
            // Diskteki, bu oturumda zaten yazılmış eski bir sürümse dışarıdan değişiklik değil
            // (senkron eskiyi getirdi); içeriği belgede, üstüne güncel hali yazılır.
            (Some(last), Some(base), Some(disk)) if disk != last && !known.contains(&hash_text(disk)) => external_update(base, last, disk),
            _ => None,
        };
        let (text, state, folder, path, peers, ui) = {
            let mut st = self.st.lock().unwrap();
            let Some(s) = st.sessions.get_mut(&k) else { return Ok(()) };
            if let Some(u) = &ext {
                apply(&s.doc, u);
            }
            (text_of(&s.doc), full_state(&s.doc), s.folder, s.path.clone(), s.peers.keys().copied().collect::<Vec<_>>(), s.ui.clone())
        };
        if let Some(u) = ext {
            if let Some(ui) = &ui {
                let _ = ui.send(CoEvent::Update(u.clone()));
            }
            let m = Msg::Update { folder, path, data: u };
            for p in peers {
                self.send(p, &m);
            }
        }
        let res = if disk.as_deref() == Some(text.as_str()) {
            Ok(())
        } else {
            let (a2, t2) = (abs.clone(), text.clone());
            tokio::task::spawn_blocking(move || write_atomic(&a2, &t2)).await?
        };
        let mut tell = None;
        {
            let mut st = self.st.lock().unwrap();
            let Some(s) = st.sessions.get_mut(&k) else { return res };
            match &res {
                Ok(()) => {
                    let changed = disk.as_deref() != Some(text.as_str());
                    let h = hash_text(&text);
                    remember(s, h);
                    s.last_written = Some(text);
                    s.base = Some(state);
                    if changed {
                        Self::ui(s, CoEvent::Saved);
                        tell = Some((s.folder, s.path.clone(), h, s.peers.keys().copied().collect::<Vec<_>>()));
                    }
                }
                Err(e) => {
                    // Yazamadık: belge duruyor, bir sonraki değişiklikte ya da yoklamada yine denenir.
                    Self::ui(s, CoEvent::Error(e.to_string()));
                }
            }
        }
        if let Some((folder, path, hash, peers)) = tell {
            let m = Msg::Written { folder, path, hash };
            for p in peers {
                self.send(p, &m);
            }
        }
        res
    }

    /// Senkron çakışması bu oturumun dosyalarındaysa ve iki taraf da bu oturumda yazılmış (içeriği
    /// zaten belgede olan) sürümlerse, kullanıcıya sormadan "bizimki" ile çözülebilir: yazıcı zaten
    /// belgenin son halini yazacak. Biri bilinmeyen bir sürümse (biri başka programla değiştirmiş)
    /// `false`; o zaman normal çakışma ekranı çıkar, hiçbir şey sessizce atılmaz.
    pub fn covers(&self, folder: Uuid, conflicts: &[crate::merge::Conflict]) -> bool {
        if conflicts.is_empty() {
            return false;
        }
        let st = self.st.lock().unwrap();
        conflicts.iter().all(|c| {
            if c.kind != crate::merge::ConflictKind::Text {
                return false;
            }
            let path = c.path.to_string_lossy().replace('\\', "/");
            let Some(s) = st.sessions.get(&key_of(folder, &path)).filter(|s| s.path == path && s.ready) else { return false };
            let now = hash_text(&text_of(&s.doc));
            let known = |b: &Option<Vec<u8>>| match b.as_deref().map(std::str::from_utf8) {
                Some(Ok(t)) => {
                    let h = hash_text(t);
                    h == now || s.written.contains(&h)
                }
                _ => false,
            };
            known(&c.ours) && known(&c.theirs)
        })
    }

    /// Arka plan: 2 saniyede bir eşitleme yoklaması, sesi kesilen katılımcıyı çıkarma ve yazıcıysak
    /// diske bakma (dışarıdan değişiklik ya da yazılamamış değişiklik kalmasın).
    pub fn spawn_watch(self: &Arc<Self>) {
        let this = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(SYNC_EVERY).await;
                let Some(this) = this.upgrade() else { return };
                let mut out = Vec::new();
                let mut flush = Vec::new();
                {
                    let mut st = this.st.lock().unwrap();
                    let keys: Vec<Key> = st.sessions.keys().copied().collect();
                    for k in keys {
                        let gone: Vec<[u8; 32]> = st.sessions[&k].peers.iter().filter(|(_, t)| t.elapsed() > PEER_GONE).map(|(p, _)| *p).collect();
                        for p in gone {
                            this.drop_peer(&mut st, k, p);
                        }
                        let s = &st.sessions[&k];
                        if !s.ready {
                            continue;
                        }
                        let sv = s.doc.transact().state_vector().encode_v1();
                        for p in this.net.peers() {
                            // Herkese yollanıyor: oturumda görünmeyen ama dosyayı açmış biri de böyle bulunur.
                            out.push((p.node_id, Msg::Sync { folder: s.folder, path: s.path.clone(), sv: sv.clone() }));
                        }
                        if !s.writing && this.writer_of(s) == this.me {
                            flush.push(k);
                        }
                    }
                }
                for (p, m) in out {
                    this.send(p, &m);
                }
                for k in flush {
                    let _ = this.flush(k).await;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with(update: &[u8]) -> Doc {
        let d = new_doc();
        assert!(apply(&d, update));
        d
    }

    #[test]
    fn same_seed_twice_does_not_duplicate() {
        let s1 = seed_update("merhaba dünya\n");
        let s2 = seed_update("merhaba dünya\n");
        let d = doc_with(&s1);
        assert!(apply(&d, &s2));
        assert_eq!(text_of(&d), "merhaba dünya\n");
    }

    #[test]
    fn concurrent_edits_converge_without_loss() {
        let seed = seed_update("abc");
        let a = doc_with(&seed);
        let b = doc_with(&seed);
        let ua = apply_diff(&a, "abc", "aXbc").unwrap();
        let ub = apply_diff(&b, "abc", "abcY").unwrap();
        assert!(apply(&a, &ub));
        assert!(apply(&b, &ua));
        assert_eq!(text_of(&a), "aXbcY");
        assert_eq!(text_of(&a), text_of(&b));
    }

    #[test]
    fn diff_handles_unicode_and_emoji() {
        let seed = seed_update("çğü 😀 son");
        let d = doc_with(&seed);
        apply_diff(&d, "çğü 😀 son", "çğü 😀😀 şon").unwrap();
        assert_eq!(text_of(&d), "çğü 😀😀 şon");
        apply_diff(&d, "çğü 😀😀 şon", "").unwrap();
        assert_eq!(text_of(&d), "");
        assert!(apply_diff(&d, "", "").is_none());
    }

    #[test]
    fn atomic_write_replaces_whole_file() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.txt");
        std::fs::write(&p, "eski").unwrap();
        write_atomic(&p, "yeni içerik").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "yeni içerik");
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1, "geçici dosya kalmamalı");
    }

    #[test]
    fn non_text_and_big_files_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("b.bin");
        std::fs::write(&p, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert!(read_text(&p).is_err());
        std::fs::write(&p, vec![b'a'; MAX_FILE + 1]).unwrap();
        assert!(read_text(&p).is_err());
    }
}
