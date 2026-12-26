use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

pub use iroh::endpoint::Connection;
use iroh::endpoint::{presets, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey};
use rand::Rng;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use uuid::Uuid;

use crate::config::PeerInfo;
use crate::protocol::ALPN;
use crate::throttle::{Limiter, Limits};
use crate::Result;

// Ağ kimlikleri OtonomSync döneminden kalma; değişirse eski sürümdeki üyelerle bağlantı kopar.
pub const PAIR_ALPN: &[u8] = b"otonomsync/pair/1";
/// Ses kanalı: düşük gecikmeli QUIC datagram'ları.
pub const VOICE_ALPN: &[u8] = b"otonomsync/voice/1";
/// Birlikte düzenleme (canlı imleçli ortak dosya); sadece ekip üyeleri.
pub const COEDIT_ALPN: &[u8] = b"rustsync/coedit/1";
/// Telefondan dosyalara bakma; sadece ekip üyeleri.
pub const REMOTE_ALPN: &[u8] = b"rustsync/remote/1";
/// Tek seferlik dosya bağlantısı: ekipte olmayan biri de bağlanabilir, kapıyı bağlantıdaki gizli anahtar tutuyor.
pub const LINK_ALPN: &[u8] = b"rustsync/link/1";
/// Bağlantı (link) üzerinden aynı anda en fazla bu kadar yabancı bağlantı; fazlası hemen kapanır.
const MAX_LINK_CONNS: usize = 8;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetMode {
    /// n0 relay'leri + DNS ile adres bulma (gerçek kullanım).
    Internet,
    /// Relay ve adres bulma yok; sadece doğrudan adresler (testler).
    LocalOnly,
}

/// Bir senkron oturumu için çift yönlü akış.
/// Okuma ve yazma, ayarlardaki hız sınırına (varsa) takılır; bkz. `throttle`.
pub struct NetStream {
    conn: Connection,
    io: tokio::io::Join<RecvStream, SendStream>,
    limits: Arc<Limits>,
    rd_wait: Option<Pin<Box<tokio::time::Sleep>>>,
    wr_wait: Option<Pin<Box<tokio::time::Sleep>>>,
}

/// Kova boşsa bekleme saatini kurar ve `Pending` döner; doluysa kaç bayt geçebileceğini verir.
fn gate(lim: &Limiter, slot: &mut Option<Pin<Box<tokio::time::Sleep>>>, want: usize, cx: &mut Context<'_>) -> Poll<usize> {
    loop {
        if let Some(sl) = slot.as_mut() {
            if sl.as_mut().poll(cx).is_pending() {
                return Poll::Pending;
            }
            *slot = None;
        }
        match lim.allowance(want) {
            Ok(n) => return Poll::Ready(n),
            // Bekleme saatini kurup bir kez yokluyoruz ki uyandırıcı kaydolsun.
            Err(wait) => *slot = Some(Box::pin(tokio::time::sleep(wait))),
        }
    }
}

impl tokio::io::AsyncRead for NetStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = &mut *self;
        if this.limits.down.rate() == 0 {
            return Pin::new(&mut this.io).poll_read(cx, buf);
        }
        let want = buf.remaining();
        let n = std::task::ready!(gate(&this.limits.down, &mut this.rd_wait, want, cx));
        // Sadece izin verilen kadarlık bir pencereye okuyoruz, sonra asıl tampona işliyoruz.
        let mut part = buf.take(n);
        std::task::ready!(Pin::new(&mut this.io).poll_read(cx, &mut part))?;
        let got = part.filled().len();
        // SAFETY: `take` asıl tamponun boş kısmını verdi; ilk `got` baytı az önce dolduruldu.
        unsafe { buf.assume_init(got) };
        buf.advance(got);
        this.limits.down.spend(got);
        Poll::Ready(Ok(()))
    }
}

impl tokio::io::AsyncWrite for NetStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = &mut *self;
        if this.limits.up.rate() == 0 {
            return Pin::new(&mut this.io).poll_write(cx, buf);
        }
        let n = std::task::ready!(gate(&this.limits.up, &mut this.wr_wait, buf.len(), cx));
        let wrote = std::task::ready!(Pin::new(&mut this.io).poll_write(cx, &buf[..n]))?;
        this.limits.up.spend(wrote);
        Poll::Ready(Ok(wrote))
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

impl NetStream {
    /// Gönderimi bitirir, karşı tarafın da bitirmesini bekler ve bağlantıyı kapatır
    /// (yolda kalan son mesajlar kaybolmasın diye).
    pub async fn close(mut self) {
        let _ = self.io.shutdown().await;
        let mut sink = Vec::new();
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, self.io.read_to_end(&mut sink)).await;
        self.conn.close(0u32.into(), b"bitti");
    }
}

/// Davetle katılana gönderilen takım bilgisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamInfo {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
enum PairMsg {
    Join { code: String, name: String, addr: EndpointAddr },
    Ok { name: String, team: Option<TeamInfo> },
    Rejected,
    /// Kısa kodla eşleşme (RS-…): geçici kapıdan cevap verilir, asıl adres burada gelir.
    OkV2 { name: String, team: Option<TeamInfo>, addr: EndpointAddr },
}

/// Kısa davet kodu: "RS" + 23 karakter, 5'li 5 kutu (RSxxx-xxxxx-xxxxx-xxxxx-xxxxx).
/// Karakterler karıştırılmasın diye I, L, O, U yok (Crockford base32). 23 × 5 = 115 bit rastgelelik.
pub const SHORT_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const SHORT_LEN: usize = 25;

/// Yeni kısa davet kodu üretir.
pub fn new_short_code() -> String {
    let mut rng = rand::thread_rng();
    let mut s = String::from("RS");
    while s.len() < SHORT_LEN {
        s.push(SHORT_ALPHABET[rng.gen_range(0..SHORT_ALPHABET.len())] as char);
    }
    s
}

/// Kodu tek biçime getirir: boşluk/tire yok, büyük harf, karışabilen harfler düzeltilmiş.
/// Kısa kod değilse `None`.
pub fn normalize_short_code(code: &str) -> Option<String> {
    let s: String = code
        .chars()
        // Türkçe klavyedeki "İ" ve "ı" da 1 sayılsın; eskiden atılıyordu, kod eksik kalıyordu.
        .map(|c| if matches!(c, 'İ' | 'ı') { 'I' } else { c })
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    (s.len() == SHORT_LEN && s.starts_with("RS") && s.bytes().all(|b| SHORT_ALPHABET.contains(&b))).then_some(s)
}

#[cfg(test)]
mod turkce_kod {
    #[test]
    fn turkce_i_harfleri_bir_sayilir() {
        let a = super::normalize_short_code("RS1AB-CDEFG-HJKMN-PQRST-VWXYZ");
        let b = super::normalize_short_code("rsİab-cdefg-hjkmn-pqrst-vwxyz");
        let c = super::normalize_short_code("rsıab cdefg hjkmn pqrst vwxyz");
        assert!(a.is_some());
        assert_eq!(a, b);
        assert_eq!(a, c);
    }
}

/// Kısa kodu 5'li gruplara böler (gösterim için).
pub fn format_short_code(code: &str) -> String {
    code.as_bytes().chunks(5).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-")
}

/// Koddan iki ayrı şey türetilir: geçici kapının anahtarı (kimliği herkese açık adres kaydında görünür)
/// ve eşleşme sırrı (sadece kodu bilen bilir). Kimlikten koda ya da sırra geri gidilemez.
fn short_key(code: &str) -> SecretKey {
    SecretKey::from_bytes(&blake3::derive_key("rustsync kisa davet v2 kapi anahtari", code.as_bytes()))
}
fn short_secret(code: &str) -> String {
    data_encoding::BASE32_NOPAD.encode(&blake3::derive_key("rustsync kisa davet v2 esleme sirri", code.as_bytes())[..16])
}

/// Testlerde (yerel mod) geçici kapıların adresini bulmak için süreç içi adres defteri.
fn local_lookup() -> iroh::address_lookup::MemoryLookup {
    static L: std::sync::OnceLock<iroh::address_lookup::MemoryLookup> = std::sync::OnceLock::new();
    L.get_or_init(iroh::address_lookup::MemoryLookup::new).clone()
}

/// Kısa kodla açılan geçici eşleşme kapısı. Düşünce kapanır.
pub struct ShortGate {
    ep: Endpoint,
}

impl Drop for ShortGate {
    fn drop(&mut self) {
        local_lookup().remove_endpoint_info(self.ep.id());
        let ep = self.ep.clone();
        if let Ok(h) = tokio::runtime::Handle::try_current() {
            h.spawn(async move { ep.close().await });
        }
    }
}

/// Yanlış kodla en fazla bu kadar deneme; sonra eşleşme kapanır.
pub const MAX_PAIR_FAILURES: u32 = 5;

/// 128 bit rastgele eşleşme sırrı (tahmin edilemez; bilet kopyala-yapıştır ile paylaşıldığı için uzunluk sorun değil).
pub fn new_pairing_code() -> String {
    let mut b = [0u8; 16];
    rand::thread_rng().fill(&mut b);
    data_encoding::BASE32_NOPAD.encode(&b)
}

const TICKET_PREFIX: &str = "OS1";

/// Davet kodu: `OS1` + base32( gizli kod(16) | maskeli adres | sağlama(4) ).
/// Adres, gizli koddan türetilen anahtar akışıyla maskelenir: her yeni davette kodun TAMAMI değişir ve
/// kodu görmeyen biri içinden bilgisayarın adresini okuyamaz. Sağlama, yanlış yapıştırmayı hemen yakalar.
pub fn encode_ticket(addr: &EndpointAddr, code: &str) -> String {
    // Kod normalde base32 (16 bayt); değilse olduğu gibi taşınır (üst bit işaret).
    let (secret, raw) = match data_encoding::BASE32_NOPAD.decode(code.as_bytes()) {
        Ok(b) => (b, 0u8),
        Err(_) => (code.as_bytes().to_vec(), 0x80u8),
    };
    let mut plain = postcard::to_allocvec(addr).expect("adres serileştirilebilir");
    mask(&secret, &mut plain);
    let mut body = Vec::with_capacity(secret.len() + plain.len() + 5);
    body.push(secret.len() as u8 | raw);
    body.extend_from_slice(&secret);
    body.extend_from_slice(&plain);
    let sum = blake3::hash(&body);
    body.extend_from_slice(&sum.as_bytes()[..4]);
    let enc = data_encoding::BASE32_NOPAD.encode(&body);
    // Okunaklı olsun diye 5'li gruplar.
    let groups: Vec<&str> = enc.as_bytes().chunks(5).map(|c| std::str::from_utf8(c).unwrap()).collect();
    format!("{TICKET_PREFIX}-{}", groups.join("-"))
}

/// Davet kodunu çözer. Boşluk, tire ve küçük harf fark etmez; eski biçimi de kabul eder.
pub fn decode_ticket(ticket: &str) -> Result<(EndpointAddr, String)> {
    let t = ticket.trim();
    let bad = || anyhow::anyhow!("davet kodu hatalı ya da eksik kopyalanmış");
    if let Some(rest) = t.strip_prefix(TICKET_PREFIX).or_else(|| t.strip_prefix(&TICKET_PREFIX.to_lowercase())) {
        let clean: String = rest.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
        let body = data_encoding::BASE32_NOPAD.decode(clean.as_bytes()).map_err(|_| bad())?;
        if body.len() < 6 {
            return Err(bad());
        }
        let (data, sum) = body.split_at(body.len() - 4);
        if &blake3::hash(data).as_bytes()[..4] != sum {
            return Err(bad());
        }
        let raw = data[0] & 0x80 != 0;
        let n = (data[0] & 0x7f) as usize;
        if data.len() < 1 + n {
            return Err(bad());
        }
        let secret = &data[1..1 + n];
        let mut plain = data[1 + n..].to_vec();
        mask(secret, &mut plain);
        let addr: EndpointAddr = postcard::from_bytes(&plain).map_err(|_| bad())?;
        let code = if raw { String::from_utf8_lossy(secret).into_owned() } else { data_encoding::BASE32_NOPAD.encode(secret) };
        return Ok((addr, code));
    }
    // 0.4 ve öncesi: "<base32 adres>-<kod>"
    let (enc, code) = t.rsplit_once('-').ok_or_else(bad)?;
    let addr: EndpointAddr = postcard::from_bytes(&data_encoding::BASE32_NOPAD.decode(enc.as_bytes()).map_err(|_| bad())?).map_err(|_| bad())?;
    Ok((addr, code.to_string()))
}

fn mask(secret: &[u8], data: &mut [u8]) {
    let mut h = blake3::Hasher::new_derive_key("otonomsync davet maskesi v1");
    h.update(secret);
    let mut x = h.finalize_xof();
    let mut ks = vec![0u8; data.len()];
    x.fill(&mut ks);
    for (d, k) in data.iter_mut().zip(ks) {
        *d ^= k;
    }
}

/// Karşıdan gelen cihaz adını güvenli hâle getirir: kontrol karakteri yok, en fazla 64 karakter.
pub fn sanitize_name(n: &str) -> String {
    let s: String = n.chars().filter(|c| !c.is_control()).take(64).collect::<String>().trim().to_string();
    if s.is_empty() { "Bilinmeyen cihaz".into() } else { s }
}

/// Eşleşme penceresini, hangi yoldan çıkılırsa çıkılsın (başarı, hata, iptal, zaman aşımı) kapatır.
struct PairingWindow(Arc<AtomicBool>);
impl Drop for PairingWindow {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Clone)]
pub struct Net {
    ep: Endpoint,
    mode: NetMode,
    /// Bağlanmasına izin verilen cihazlar (takım üyeleri).
    peers: Arc<Mutex<HashMap<[u8; 32], PeerInfo>>>,
    pairing_open: Arc<AtomicBool>,
    hints: Arc<Mutex<HashMap<EndpointId, EndpointAddr>>>,
    pair_rx: Arc<AsyncMutex<mpsc::Receiver<Connection>>>,
    sync_rx: Arc<AsyncMutex<mpsc::Receiver<([u8; 32], Uuid, String, NetStreamParts)>>>,
    voice_rx: Arc<AsyncMutex<mpsc::Receiver<([u8; 32], Connection)>>>,
    coedit_rx: Arc<AsyncMutex<mpsc::Receiver<([u8; 32], Connection)>>>,
    remote_rx: Arc<AsyncMutex<mpsc::Receiver<([u8; 32], Connection)>>>,
    link_rx: Arc<AsyncMutex<mpsc::Receiver<Connection>>>,
    link_conns: Arc<std::sync::atomic::AtomicUsize>,
    /// Senkron akışlarının yükleme/indirme hız sınırı (bütün akışlar paylaşır).
    limits: Arc<Limits>,
}

type NetStreamParts = (Connection, SendStream, RecvStream);

impl Net {
    pub async fn start(secret: [u8; 32], mode: NetMode) -> Result<Net> {
        let builder = match mode {
            NetMode::Internet => Endpoint::builder(presets::N0),
            NetMode::LocalOnly => Endpoint::builder(presets::Minimal)
                .relay_mode(iroh::RelayMode::Disabled)
                .clear_address_lookup()
                .address_lookup(local_lookup()),
        };
        let ep = builder
            .secret_key(SecretKey::from_bytes(&secret))
            .alpns(vec![ALPN.to_vec(), PAIR_ALPN.to_vec(), VOICE_ALPN.to_vec(), COEDIT_ALPN.to_vec(), REMOTE_ALPN.to_vec(), LINK_ALPN.to_vec()])
            .bind()
            .await?;
        let (pair_tx, pair_rx) = mpsc::channel(4);
        let (sync_tx, sync_rx) = mpsc::channel(16);
        let (voice_tx, voice_rx) = mpsc::channel(16);
        let (coedit_tx, coedit_rx) = mpsc::channel(16);
        let (remote_tx, remote_rx) = mpsc::channel(16);
        let (link_tx, link_rx) = mpsc::channel(MAX_LINK_CONNS);
        let link_conns = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let net = Net {
            ep: ep.clone(),
            mode,
            peers: Arc::new(Mutex::new(HashMap::new())),
            pairing_open: Arc::new(AtomicBool::new(false)),
            hints: Arc::new(Mutex::new(HashMap::new())),
            pair_rx: Arc::new(AsyncMutex::new(pair_rx)),
            sync_rx: Arc::new(AsyncMutex::new(sync_rx)),
            voice_rx: Arc::new(AsyncMutex::new(voice_rx)),
            coedit_rx: Arc::new(AsyncMutex::new(coedit_rx)),
            remote_rx: Arc::new(AsyncMutex::new(remote_rx)),
            link_rx: Arc::new(AsyncMutex::new(link_rx)),
            link_conns: link_conns.clone(),
            limits: Arc::new(Limits::default()),
        };
        let peers = net.peers.clone();
        let pairing_open = net.pairing_open.clone();
        tokio::spawn(async move {
            while let Some(incoming) = ep.accept().await {
                let pair_tx = pair_tx.clone();
                let sync_tx = sync_tx.clone();
                let voice_tx = voice_tx.clone();
                let coedit_tx = coedit_tx.clone();
                let remote_tx = remote_tx.clone();
                let link_tx = link_tx.clone();
                let link_conns = link_conns.clone();
                let peers = peers.clone();
                let pairing_open = pairing_open.clone();
                tokio::spawn(async move {
                    let Ok(conn) = incoming.await else { return };
                    if conn.alpn() == PAIR_ALPN {
                        // Sadece kullanıcı kod oluşturmuşken; aksi halde hemen reddet.
                        if pairing_open.load(Ordering::SeqCst) {
                            let _ = pair_tx.try_send(conn);
                        } else {
                            conn.close(2u32.into(), b"eslesme-kapali");
                        }
                        return;
                    }
                    if conn.alpn() == LINK_ALPN {
                        // Yabancıya açık tek kapı: sayıyı sınırlı tut, gerisini bağlantı anahtarı korusun.
                        if link_conns.load(Ordering::SeqCst) >= MAX_LINK_CONNS || link_tx.try_send(conn.clone()).is_err() {
                            conn.close(3u32.into(), b"mesgul");
                        }
                        return;
                    }
                    // Sadece takım üyeleri.
                    let remote = *conn.remote_id().as_bytes();
                    if !peers.lock().unwrap().contains_key(&remote) {
                        conn.close(1u32.into(), b"eslesmemis");
                        return;
                    }
                    if conn.alpn() == VOICE_ALPN {
                        let _ = voice_tx.send((remote, conn)).await;
                        return;
                    }
                    if conn.alpn() == COEDIT_ALPN {
                        let _ = coedit_tx.send((remote, conn)).await;
                        return;
                    }
                    if conn.alpn() == REMOTE_ALPN {
                        let _ = remote_tx.send((remote, conn)).await;
                        return;
                    }
                    let Ok((s, mut r)) = conn.accept_bi().await else { return };
                    let mut head = [0u8; 17];
                    if r.read_exact(&mut head).await.is_err() {
                        return;
                    }
                    let mut name = vec![0u8; head[16] as usize];
                    if r.read_exact(&mut name).await.is_err() {
                        return;
                    }
                    let id = Uuid::from_bytes(head[..16].try_into().unwrap());
                    let name = String::from_utf8_lossy(&name).into_owned();
                    // Boş (nil) klasör kimliği = varlık/durum alışverişi; motor ele alır.
                    let _ = sync_tx.send((remote, id, name, (conn, s, r))).await;
                });
            }
        });
        Ok(net)
    }

    pub fn node_id(&self) -> [u8; 32] {
        *self.ep.id().as_bytes()
    }

    pub fn addr(&self) -> EndpointAddr {
        self.ep.addr()
    }

    /// Bu cihazın ve bildiği üyelerin adresleri (durum mesajıyla paylaşılır).
    pub fn known_addrs(&self) -> Vec<Vec<u8>> {
        let mut v = vec![postcard::to_allocvec(&self.ep.addr()).unwrap_or_default()];
        let peers = self.peers.lock().unwrap();
        for (id, a) in self.hints.lock().unwrap().iter() {
            if peers.contains_key(id.as_bytes()) {
                v.push(postcard::to_allocvec(a).unwrap_or_default());
            }
        }
        v
    }

    /// Üyelerin adreslerini öğrenir (sadece izinli cihazlar için).
    pub fn learn_addrs(&self, addrs: &[Vec<u8>]) {
        let me = self.node_id();
        for b in addrs.iter().take(64) {
            if let Ok(a) = postcard::from_bytes::<EndpointAddr>(b) {
                let id = *a.id.as_bytes();
                if id != me && self.peers.lock().unwrap().contains_key(&id) {
                    self.hints.lock().unwrap().entry(a.id).or_insert(a);
                }
            }
        }
    }

    pub fn add_addr_hint(&self, addr: EndpointAddr) {
        self.hints.lock().unwrap().insert(addr.id, addr);
    }

    /// İzinli cihaz listesini değiştirir.
    pub fn set_peers(&self, list: Vec<PeerInfo>) {
        let me = self.node_id();
        *self.peers.lock().unwrap() = list.into_iter().filter(|p| p.node_id != me).map(|p| (p.node_id, p)).collect();
    }

    pub fn add_peer(&self, p: PeerInfo) {
        if p.node_id != self.node_id() {
            self.peers.lock().unwrap().insert(p.node_id, p);
        }
    }

    /// Tek eşli kullanım ve testler için.
    pub fn set_peer(&self, p: Option<PeerInfo>) {
        self.set_peers(p.into_iter().collect());
    }

    pub fn peers(&self) -> Vec<PeerInfo> {
        let mut v: Vec<_> = self.peers.lock().unwrap().values().cloned().collect();
        v.sort_by_key(|p| p.node_id);
        v
    }

    /// İlk izinli cihaz (tek eşli testler için).
    pub fn peer(&self) -> Option<PeerInfo> {
        self.peers().into_iter().next()
    }

    /// Diğer bilgisayara verilecek tek kullanımlık eşleşme bileti: `<adres>-<6 haneli kod>`.
    pub fn pairing_ticket(&self, code: &str) -> String {
        encode_ticket(&self.ep.addr(), code)
    }

    /// Bir eşleşme isteği bekler; kod doğruysa karşı tarafın bilgisini döner.
    /// Yanlış kodlar meşru eşleşmeyi bozmaz, ama `MAX_PAIR_FAILURES` denemeden sonra pencere kapanır.
    pub async fn pair_accept(&self, expected_code: &str, my_name: &str) -> Result<PeerInfo> {
        self.pair_accept_team(expected_code, my_name, None).await
    }

    /// Takım bilgisini de ileterek davet kabul eder.
    pub async fn pair_accept_team(&self, expected_code: &str, my_name: &str, team: Option<TeamInfo>) -> Result<PeerInfo> {
        let mut rx = self.pair_rx.lock().await;
        while let Ok(stale) = rx.try_recv() {
            stale.close(2u32.into(), b"eski");
        }
        self.pairing_open.store(true, Ordering::SeqCst);
        let _window = PairingWindow(self.pairing_open.clone());
        let mut failures = 0;
        loop {
            let conn = rx.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))?;
            match self.handle_pair(&conn, expected_code, my_name, team.clone()).await {
                Ok(peer) => return Ok(peer),
                Err(e) => {
                    failures += 1;
                    if failures >= MAX_PAIR_FAILURES {
                        anyhow::bail!("çok fazla hatalı eşleşme denemesi; yeni kod oluştur ({e})");
                    }
                }
            }
        }
    }

    async fn handle_pair(&self, conn: &Connection, expected_code: &str, my_name: &str, team: Option<TeamInfo>) -> Result<PeerInfo> {
        let (mut s, mut r) = tokio::time::timeout(CONNECT_TIMEOUT, conn.accept_bi()).await??;
        let msg: PairMsg = postcard::from_bytes(&tokio::time::timeout(CONNECT_TIMEOUT, read_frame(&mut r)).await??)?;
        let PairMsg::Join { code, name, addr } = msg else { anyhow::bail!("geçersiz eşleşme mesajı") };
        // Adres bileti TLS ile doğrulanmış kimlikle eşleşmeli.
        if addr.id != conn.remote_id() {
            write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Rejected)?).await?;
            anyhow::bail!("kimlik uyuşmuyor");
        }
        if !ct_eq(&code, expected_code) {
            write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Rejected)?).await?;
            let _ = s.finish();
            let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await;
            anyhow::bail!("eşleşme kodu yanlış");
        }
        write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Ok { name: sanitize_name(my_name), team })?).await?;
        let _ = s.finish();
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, conn.closed()).await;
        self.add_addr_hint(addr);
        Ok(PeerInfo { node_id: *conn.remote_id().as_bytes(), name: sanitize_name(&name) })
    }

    /// Kısa kod için geçici kapıyı açar: kimliği koddan türeyen ayrı bir uç nokta, sadece eşleşme kabul eder.
    pub async fn open_short_gate(&self, code: &str) -> Result<ShortGate> {
        let builder = match self.mode {
            NetMode::Internet => Endpoint::builder(presets::N0),
            NetMode::LocalOnly => Endpoint::builder(presets::Minimal).relay_mode(iroh::RelayMode::Disabled).clear_address_lookup(),
        };
        let ep = builder.secret_key(short_key(code)).alpns(vec![PAIR_ALPN.to_vec()]).bind().await?;
        if self.mode == NetMode::LocalOnly {
            local_lookup().add_endpoint_info(ep.addr());
        }
        Ok(ShortGate { ep })
    }

    /// Geçici kapıdan gelen eşleşmeleri kabul eder. Doğru kodla gelen ilk kişi katılır ve kapı kapanır
    /// (tek kullanımlık). `MAX_PAIR_FAILURES` hatalı denemede kapı kapanır; her hatadan sonra kısa bekleme var.
    pub async fn pair_accept_short(&self, gate: ShortGate, code: &str, my_name: &str, team: Option<TeamInfo>) -> Result<PeerInfo> {
        let secret = short_secret(code);
        let mut failures = 0;
        loop {
            let incoming = gate.ep.accept().await.ok_or_else(|| anyhow::anyhow!("kapı kapandı"))?;
            let Ok(conn) = incoming.await else { continue };
            if conn.alpn() != PAIR_ALPN {
                conn.close(2u32.into(), b"yanlis");
                continue;
            }
            match self.handle_pair_v2(&conn, &secret, my_name, team.clone()).await {
                Ok(peer) => return Ok(peer),
                Err(e) => {
                    failures += 1;
                    if failures >= MAX_PAIR_FAILURES {
                        anyhow::bail!("çok fazla hatalı eşleşme denemesi; yeni kod oluştur ({e})");
                    }
                    tokio::time::sleep(Duration::from_millis(500 * failures as u64)).await;
                }
            }
        }
    }

    async fn handle_pair_v2(&self, conn: &Connection, secret: &str, my_name: &str, team: Option<TeamInfo>) -> Result<PeerInfo> {
        let (mut s, mut r) = tokio::time::timeout(CONNECT_TIMEOUT, conn.accept_bi()).await??;
        let msg: PairMsg = postcard::from_bytes(&tokio::time::timeout(CONNECT_TIMEOUT, read_frame(&mut r)).await??)?;
        let PairMsg::Join { code, name, addr } = msg else { anyhow::bail!("geçersiz eşleşme mesajı") };
        if addr.id != conn.remote_id() || !ct_eq(&code, secret) {
            write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Rejected)?).await?;
            let _ = s.finish();
            let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await;
            anyhow::bail!("eşleşme kodu yanlış");
        }
        let ok = PairMsg::OkV2 { name: sanitize_name(my_name), team, addr: self.ep.addr() };
        write_frame(&mut s, &postcard::to_allocvec(&ok)?).await?;
        let _ = s.finish();
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, conn.closed()).await;
        self.add_addr_hint(addr);
        Ok(PeerInfo { node_id: *conn.remote_id().as_bytes(), name: sanitize_name(&name) })
    }

    /// Kısa kodla katılır: koddan geçici kapının kimliğini bulur, sırrı gösterir, asıl adresi alır.
    async fn pair_join_short(&self, code: &str, my_name: &str) -> Result<(PeerInfo, Option<TeamInfo>)> {
        self.pair_join_gate(code, &short_secret(code), my_name).await
    }

    /// Sadece testler: kapıya yanlış sırla gelen saldırganı taklit eder.
    #[doc(hidden)]
    pub async fn join_short_with_wrong_secret_for_test(&self, code: &str, my_name: &str) -> Result<(PeerInfo, Option<TeamInfo>)> {
        self.pair_join_gate(code, &short_secret(&format!("{code}x")), my_name).await
    }

    async fn pair_join_gate(&self, code: &str, secret: &str, my_name: &str) -> Result<(PeerInfo, Option<TeamInfo>)> {
        let gate = short_key(code).public();
        // Kapının adresi yayılırken birkaç saniye geçebilir; kısa aralıklarla bir süre dene.
        let start = std::time::Instant::now();
        let conn = loop {
            match tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(EndpointAddr::new(gate), PAIR_ALPN)).await {
                Ok(Ok(c)) => break c,
                _ if start.elapsed() < Duration::from_secs(20) => tokio::time::sleep(Duration::from_secs(2)).await,
                _ => anyhow::bail!("bu kodla açık bir davet bulunamadı (süresi geçmiş ya da kullanılmış olabilir)"),
            }
        };
        let (mut s, mut r) = conn.open_bi().await?;
        let join = PairMsg::Join { code: secret.to_string(), name: sanitize_name(my_name), addr: self.ep.addr() };
        write_frame(&mut s, &postcard::to_allocvec(&join)?).await?;
        let reply = read_frame(&mut r).await.map_err(|_| anyhow::anyhow!("davet kapandı"))?;
        let reply: PairMsg = postcard::from_bytes(&reply)?;
        conn.close(0u32.into(), b"bitti");
        match reply {
            PairMsg::OkV2 { name, team, addr } => {
                self.add_addr_hint(addr.clone());
                let team = team.map(|t| TeamInfo { id: t.id, name: sanitize_name(&t.name) });
                Ok((PeerInfo { node_id: *addr.id.as_bytes(), name: sanitize_name(&name) }, team))
            }
            _ => anyhow::bail!("davet kodu reddedildi"),
        }
    }

    pub async fn pair_join(&self, ticket: &str, my_name: &str) -> Result<PeerInfo> {
        Ok(self.pair_join_team(ticket, my_name).await?.0)
    }

    /// Davet koduyla katılır; davet edenin bilgisini ve (varsa) takım bilgisini döner.
    pub async fn pair_join_team(&self, ticket: &str, my_name: &str) -> Result<(PeerInfo, Option<TeamInfo>)> {
        if let Some(code) = normalize_short_code(ticket) {
            return self.pair_join_short(&code, my_name).await;
        }
        let (addr, code) = decode_ticket(ticket)?;
        let code = code.as_str();
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr.clone(), PAIR_ALPN)).await??;
        let (mut s, mut r) = conn.open_bi().await?;
        let join = PairMsg::Join { code: code.into(), name: sanitize_name(my_name), addr: self.ep.addr() };
        write_frame(&mut s, &postcard::to_allocvec(&join)?).await?;
        let reply = read_frame(&mut r).await.map_err(|_| anyhow::anyhow!("diğer bilgisayarda eşleşme açık değil"))?;
        let reply: PairMsg = postcard::from_bytes(&reply)?;
        conn.close(0u32.into(), b"bitti");
        match reply {
            PairMsg::Ok { name, team } => {
                self.add_addr_hint(addr.clone());
                let team = team.map(|t| TeamInfo { id: t.id, name: sanitize_name(&t.name) });
                Ok((PeerInfo { node_id: *addr.id.as_bytes(), name: sanitize_name(&name) }, team))
            }
            _ => anyhow::bail!("eşleşme kodu reddedildi"),
        }
    }

    fn stream(&self, conn: Connection, r: RecvStream, s: SendStream) -> NetStream {
        NetStream { conn, io: tokio::io::join(r, s), limits: self.limits.clone(), rd_wait: None, wr_wait: None }
    }

    /// Hız sınırı (KB/sn, 0 = sınırsız). Açık akışlar da hemen yeni hıza geçer.
    pub fn set_speed_limits(&self, up_kbps: u32, down_kbps: u32) {
        self.limits.set_kbps(up_kbps, down_kbps);
    }

    /// (yükleme, indirme) KB/sn; 0 = sınırsız.
    pub fn speed_limits(&self) -> (u32, u32) {
        self.limits.kbps()
    }

    /// İlk izinli cihaza bağlanır (tek eşli kullanım ve testler).
    pub async fn connect(&self, folder: Uuid, name: &str) -> Result<NetStream> {
        let peer = self.peer().ok_or_else(|| anyhow::anyhow!("eşleşmiş cihaz yok"))?;
        self.connect_to(&peer.node_id, folder, name).await
    }

    /// Bir takım üyesine bir klasör için akış açar. `name` karşı tarafta klasör tanımıyorsa gösterilir.
    pub async fn connect_to(&self, peer: &[u8; 32], folder: Uuid, name: &str) -> Result<NetStream> {
        if !self.peers.lock().unwrap().contains_key(peer) {
            anyhow::bail!("takım üyesi değil");
        }
        let id = EndpointId::from_bytes(peer)?;
        let addr = self.hints.lock().unwrap().get(&id).cloned().unwrap_or_else(|| EndpointAddr::new(id));
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr, ALPN)).await??;
        let (mut s, r) = conn.open_bi().await?;
        // Akış karşıya ilk yazmayla açılır; başlık hemen gönderilir.
        let name: String = name.chars().take(60).collect();
        let mut head = folder.as_bytes().to_vec();
        head.push(name.len() as u8);
        head.extend_from_slice(name.as_bytes());
        s.write_all(&head).await?;
        Ok(self.stream(conn, r, s))
    }

    /// Bir takım üyesinden gelen bir sonraki akış (varlık alışverişleri dahil).
    pub async fn accept_from(&self) -> Result<([u8; 32], Uuid, String, NetStream)> {
        let (peer, folder, name, (conn, s, r)) =
            self.sync_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))?;
        Ok((peer, folder, name, self.stream(conn, r, s)))
    }

    /// Bir sonraki klasör senkron akışı (varlık alışverişleri atlanır; testler için).
    pub async fn accept(&self) -> Result<(Uuid, String, NetStream)> {
        loop {
            let (_, folder, name, s) = self.accept_from().await?;
            if !folder.is_nil() {
                return Ok((folder, name, s));
            }
        }
    }

    /// Bir üyeye ses bağlantısı açar.
    pub async fn connect_voice(&self, peer: &[u8; 32]) -> Result<Connection> {
        if !self.peers.lock().unwrap().contains_key(peer) {
            anyhow::bail!("takım üyesi değil");
        }
        let id = EndpointId::from_bytes(peer)?;
        let addr = self.hints.lock().unwrap().get(&id).cloned().unwrap_or_else(|| EndpointAddr::new(id));
        Ok(tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr, VOICE_ALPN)).await??)
    }

    /// Bir üyeden gelen bir sonraki ses bağlantısı.
    pub async fn accept_voice(&self) -> Result<([u8; 32], Connection)> {
        self.voice_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))
    }

    /// Bir üyeye verilen ALPN ile bağlantı açar (birlikte düzenleme, telefon).
    pub async fn connect_member(&self, peer: &[u8; 32], alpn: &[u8]) -> Result<Connection> {
        if !self.peers.lock().unwrap().contains_key(peer) {
            anyhow::bail!("takım üyesi değil");
        }
        let id = EndpointId::from_bytes(peer)?;
        let addr = self.hints.lock().unwrap().get(&id).cloned().unwrap_or_else(|| EndpointAddr::new(id));
        Ok(tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr, alpn)).await??)
    }

    /// Birlikte düzenleme için gelen bir sonraki bağlantı.
    pub async fn accept_coedit(&self) -> Result<([u8; 32], Connection)> {
        self.coedit_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))
    }

    /// Telefondan gelen bir sonraki dosya bağlantısı.
    pub async fn accept_remote(&self) -> Result<([u8; 32], Connection)> {
        self.remote_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))
    }

    /// Tek seferlik bağlantıyla gelen bir sonraki yabancı. Dönen sayaç düşünce yer açılır.
    pub async fn accept_link(&self) -> Result<(Connection, LinkSlot)> {
        let c = self.link_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))?;
        self.link_conns.fetch_add(1, Ordering::SeqCst);
        Ok((c, LinkSlot(self.link_conns.clone())))
    }

    /// Adresi bilinen herhangi bir cihaza bağlanır (bağlantıyla dosya alırken; ekip şartı yok).
    pub async fn connect_addr(&self, addr: EndpointAddr, alpn: &[u8]) -> Result<Connection> {
        Ok(tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr, alpn)).await??)
    }

    /// Ağ değişti (telefon uykudan döndü, Wi-Fi/mobil veri geçişi): yollar hemen yeniden aransın.
    pub async fn network_changed(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(5), self.ep.network_change()).await;
    }

    /// İlk izinli cihaz şu an ulaşılabilir mi (testler için).
    pub async fn ping(&self, timeout: Duration) -> bool {
        match self.peer() {
            Some(p) => self.ping_peer(&p.node_id, timeout).await,
            None => false,
        }
    }

    /// Cihaz şu an ulaşılabilir mi (hafif bağlantı denemesi).
    pub async fn ping_peer(&self, peer: &[u8; 32], timeout: Duration) -> bool {
        tokio::time::timeout(timeout, async {
            let s = self.connect_to(peer, Uuid::nil(), "").await?;
            let _ = tokio::time::timeout(Duration::from_secs(2), s.conn.closed()).await;
            anyhow::Ok(())
        })
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false)
    }

    pub async fn shutdown(&self) {
        self.ep.close().await;
    }
}

/// Açık bir yabancı bağlantının yeri; düşünce sayaç azalır.
pub struct LinkSlot(Arc<std::sync::atomic::AtomicUsize>);

impl Drop for LinkSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn write_frame(s: &mut SendStream, b: &[u8]) -> Result<()> {
    s.write_all(&(b.len() as u32).to_be_bytes()).await?;
    s.write_all(b).await?;
    Ok(())
}

async fn read_frame(r: &mut RecvStream) -> Result<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len > 64 * 1024 {
        anyhow::bail!("eşleşme mesajı çok büyük");
    }
    let mut b = vec![0u8; len];
    r.read_exact(&mut b).await?;
    Ok(b)
}

