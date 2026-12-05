use std::collections::HashMap;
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

pub fn new_pairing_code() -> String {
    format!("{:06}", rand::thread_rng().gen_range(0..1_000_000))
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Clone)]
pub struct Net {
    ep: Endpoint,
    peer: Arc<Mutex<Option<PeerInfo>>>,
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
            hints: Arc::new(Mutex::new(HashMap::new())),
            pair_rx: Arc::new(AsyncMutex::new(pair_rx)),
            sync_rx: Arc::new(AsyncMutex::new(sync_rx)),
        };
        let peer = net.peer.clone();
        tokio::spawn(async move {
            while let Some(incoming) = ep.accept().await {
                let pair_tx = pair_tx.clone();
                let sync_tx = sync_tx.clone();
                let peer = peer.clone();
                tokio::spawn(async move {
                    let Ok(conn) = incoming.await else { return };
                    if conn.alpn() == PAIR_ALPN {
                        let _ = pair_tx.send(conn).await;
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
    pub async fn pair_accept(&self, expected_code: &str, my_name: &str) -> Result<PeerInfo> {
        let conn = self.pair_rx.lock().await.recv().await.ok_or_else(|| anyhow::anyhow!("ağ kapandı"))?;
        let (mut s, mut r) = conn.accept_bi().await?;
        let msg: PairMsg = postcard::from_bytes(&read_frame(&mut r).await?)?;
        let PairMsg::Join { code, name, addr } = msg else { anyhow::bail!("geçersiz eşleşme mesajı") };
        if !ct_eq(&code, expected_code) {
            write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Rejected)?).await?;
            let _ = s.finish();
            let _ = tokio::time::timeout(CLOSE_TIMEOUT, conn.closed()).await;
            anyhow::bail!("eşleşme kodu yanlış");
        }
        write_frame(&mut s, &postcard::to_allocvec(&PairMsg::Ok { name: my_name.into() })?).await?;
        let _ = s.finish();
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, conn.closed()).await;
        self.add_addr_hint(addr);
        Ok(PeerInfo { node_id: *conn.remote_id().as_bytes(), name })
    }

    pub async fn pair_join(&self, ticket: &str, my_name: &str) -> Result<PeerInfo> {
        let (enc, code) = ticket.trim().rsplit_once('-').ok_or_else(|| anyhow::anyhow!("bilet biçimi hatalı"))?;
        let addr: EndpointAddr = postcard::from_bytes(
            &data_encoding::BASE32_NOPAD.decode(enc.as_bytes()).map_err(|_| anyhow::anyhow!("bilet biçimi hatalı"))?,
        )?;
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr.clone(), PAIR_ALPN)).await??;
        let (mut s, mut r) = conn.open_bi().await?;
        let join = PairMsg::Join { code: code.into(), name: my_name.into(), addr: self.ep.addr() };
        write_frame(&mut s, &postcard::to_allocvec(&join)?).await?;
        let reply: PairMsg = postcard::from_bytes(&read_frame(&mut r).await?)?;
        conn.close(0u32.into(), b"bitti");
        match reply {
            PairMsg::Ok { name } => {
                self.add_addr_hint(addr.clone());
                Ok(PeerInfo { node_id: *addr.id.as_bytes(), name })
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

