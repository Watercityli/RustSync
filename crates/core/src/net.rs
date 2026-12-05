use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::endpoint::{presets, Connection, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey};
use rand::Rng;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use uuid::Uuid;

use crate::config::PeerInfo;
use crate::protocol::ALPN;
use crate::Result;

pub const PAIR_ALPN: &[u8] = b"otonomsync/pair/1";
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
pub struct NetStream {
    conn: Connection,
    io: tokio::io::Join<RecvStream, SendStream>,
}

impl tokio::io::AsyncRead for NetStream {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for NetStream {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.io).poll_write(cx, buf)
    }
    fn poll_flush(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_shutdown(cx)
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

#[derive(Serialize, Deserialize)]
enum PairMsg {
    Join { code: String, name: String, addr: EndpointAddr },
    Ok { name: String },
    Rejected,
}

/// Yanlış kodla en fazla bu kadar deneme; sonra eşleşme kapanır.
pub const MAX_PAIR_FAILURES: u32 = 5;

/// 128 bit rastgele eşleşme sırrı (tahmin edilemez; bilet kopyala-yapıştır ile paylaşıldığı için uzunluk sorun değil).
pub fn new_pairing_code() -> String {
    let mut b = [0u8; 16];
    rand::thread_rng().fill(&mut b);
    data_encoding::BASE32_NOPAD.encode(&b)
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
    peer: Arc<Mutex<Option<PeerInfo>>>,
    pairing_open: Arc<AtomicBool>,
    hints: Arc<Mutex<HashMap<EndpointId, EndpointAddr>>>,
    pair_rx: Arc<AsyncMutex<mpsc::Receiver<Connection>>>,
    sync_rx: Arc<AsyncMutex<mpsc::Receiver<(Uuid, String, NetStreamParts)>>>,
}

type NetStreamParts = (Connection, SendStream, RecvStream);

impl Net {
    pub async fn start(secret: [u8; 32], mode: NetMode) -> Result<Net> {
        let builder = match mode {
            NetMode::Internet => Endpoint::builder(presets::N0),
            NetMode::LocalOnly => Endpoint::builder(presets::Minimal)
                .relay_mode(iroh::RelayMode::Disabled)
                .clear_address_lookup(),
        };
        let ep = builder
            .secret_key(SecretKey::from_bytes(&secret))
            .alpns(vec![ALPN.to_vec(), PAIR_ALPN.to_vec()])
            .bind()
            .await?;
        let (pair_tx, pair_rx) = mpsc::channel(4);
        let (sync_tx, sync_rx) = mpsc::channel(16);
        let net = Net {
            ep: ep.clone(),
            peer: Arc::new(Mutex::new(None)),
            pairing_open: Arc::new(AtomicBool::new(false)),
            hints: Arc::new(Mutex::new(HashMap::new())),
            pair_rx: Arc::new(AsyncMutex::new(pair_rx)),
            sync_rx: Arc::new(AsyncMutex::new(sync_rx)),
        };
        let peer = net.peer.clone();
        let pairing_open = net.pairing_open.clone();
        tokio::spawn(async move {
            while let Some(incoming) = ep.accept().await {
                let pair_tx = pair_tx.clone();
                let sync_tx = sync_tx.clone();
                let peer = peer.clone();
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
                    // Sadece eşleşmiş cihaz.
                    let allowed = peer.lock().unwrap().as_ref().map(|p| p.node_id);
                    if allowed != Some(*conn.remote_id().as_bytes()) {
                        conn.close(1u32.into(), b"eslesmemis");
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
                    if id.is_nil() {
                        // Varlık kontrolü (ping): bağlantının kurulması yeterli.
                        conn.close(0u32.into(), b"pong");
                        return;
                    }
                    let name = String::from_utf8_lossy(&name).into_owned();
                    let _ = sync_tx.send((id, name, (conn, s, r))).await;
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

    pub fn add_addr_hint(&self, addr: EndpointAddr) {
        self.hints.lock().unwrap().insert(addr.id, addr);
    }

    pub fn set_peer(&self, p: Option<PeerInfo>) {
        *self.peer.lock().unwrap() = p;
    }

    pub fn peer(&self) -> Option<PeerInfo> {
        self.peer.lock().unwrap().clone()
    }

    /// Diğer bilgisayara verilecek tek kullanımlık eşleşme bileti: `<adres>-<6 haneli kod>`.
    pub fn pairing_ticket(&self, code: &str) -> String {
        let addr = postcard::to_allocvec(&self.ep.addr()).expect("adres serileştirilebilir");
        format!("{}-{code}", data_encoding::BASE32_NOPAD.encode(&addr))
    }

    /// Bir eşleşme isteği bekler; kod doğruysa karşı tarafın bilgisini döner.
    /// Yanlış kodlar meşru eşleşmeyi bozmaz, ama `MAX_PAIR_FAILURES` denemeden sonra pencere kapanır.
    pub async fn pair_accept(&self, expected_code: &str, my_name: &str) -> Result<PeerInfo> {
        let mut rx = self.pair_rx.lock().await;
        while let Ok(stale) = rx.try_recv() {
            stale.close(2u32.into(), b"eski");
        }
        self.pairing_open.store(true, Ordering::SeqCst);
        let _window = PairingWindow(self.pairing_open.clone());
        let mut failures = 0;
        loop {
            let conn = rx.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))?;
            match self.handle_pair(&conn, expected_code, my_name).await {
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

    async fn handle_pair(&self, conn: &Connection, expected_code: &str, my_name: &str) -> Result<PeerInfo> {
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
        write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Ok { name: sanitize_name(my_name) })?).await?;
        let _ = s.finish();
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, conn.closed()).await;
        self.add_addr_hint(addr);
        Ok(PeerInfo { node_id: *conn.remote_id().as_bytes(), name: sanitize_name(&name) })
    }

    pub async fn pair_join(&self, ticket: &str, my_name: &str) -> Result<PeerInfo> {
        let (enc, code) = ticket.trim().rsplit_once('-').ok_or_else(|| anyhow::anyhow!("bilet biçimi hatalı"))?;
        let addr: EndpointAddr = postcard::from_bytes(
            &data_encoding::BASE32_NOPAD.decode(enc.as_bytes()).map_err(|_| anyhow::anyhow!("bilet biçimi hatalı"))?,
        )?;
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr.clone(), PAIR_ALPN)).await??;
        let (mut s, mut r) = conn.open_bi().await?;
        let join = PairMsg::Join { code: code.into(), name: sanitize_name(my_name), addr: self.ep.addr() };
        write_frame(&mut s, &postcard::to_allocvec(&join)?).await?;
        let reply = read_frame(&mut r).await.map_err(|_| anyhow::anyhow!("diğer bilgisayarda eşleşme açık değil"))?;
        let reply: PairMsg = postcard::from_bytes(&reply)?;
        conn.close(0u32.into(), b"bitti");
        match reply {
            PairMsg::Ok { name } => {
                self.add_addr_hint(addr.clone());
                Ok(PeerInfo { node_id: *addr.id.as_bytes(), name: sanitize_name(&name) })
            }
            _ => anyhow::bail!("eşleşme kodu reddedildi"),
        }
    }

    /// Eşleşmiş cihaza bir klasör için senkron akışı açar. `name` karşı tarafta klasör tanımıyorsa gösterilir.
    pub async fn connect(&self, folder: Uuid, name: &str) -> Result<NetStream> {
        let peer = self.peer().ok_or_else(|| anyhow::anyhow!("eşleşmiş cihaz yok"))?;
        let id = EndpointId::from_bytes(&peer.node_id)?;
        let addr = self.hints.lock().unwrap().get(&id).cloned().unwrap_or_else(|| EndpointAddr::new(id));
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr, ALPN)).await??;
        let (mut s, r) = conn.open_bi().await?;
        // Akış karşıya ilk yazmayla açılır; başlık hemen gönderilir.
        let name: String = name.chars().take(60).collect();
        let mut head = folder.as_bytes().to_vec();
        head.push(name.len() as u8);
        head.extend_from_slice(name.as_bytes());
        s.write_all(&head).await?;
        Ok(NetStream { conn, io: tokio::io::join(r, s) })
    }

    /// Eşleşmiş cihazdan gelen bir sonraki senkron akışı.
    pub async fn accept(&self) -> Result<(Uuid, String, NetStream)> {
        let (folder, name, (conn, s, r)) =
            self.sync_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))?;
        Ok((folder, name, NetStream { conn, io: tokio::io::join(r, s) }))
    }

    /// Eşleşmiş cihaz şu an ulaşılabilir mi (hafif bağlantı denemesi).
    pub async fn ping(&self, timeout: Duration) -> bool {
        tokio::time::timeout(timeout, async {
            let s = self.connect(Uuid::nil(), "").await?;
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

