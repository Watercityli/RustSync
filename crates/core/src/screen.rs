//! Ekran paylaşımı: ses kanalındaki bağlantılar üzerinden, sadece izleyenlere giden kareler.
//!
//! Her ileti tek yönlü bir QUIC akışıdır: `[tür][içerik]`. Paylaşan, izleyen başına küçük bir kuyruk
//! tutar; ağ yetişemezse kareleri bekletmek yerine atar ve bir sonraki anahtar kareye kadar susar.

use std::collections::HashMap;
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
/// Tek bir iletinin üst sınırı (1080p anahtar kare rahatça sığar).
const MAX_MSG: usize = 8 * 1024 * 1024;
/// İzleyen başına bekleyen kare sayısı; dolarsa kareler atılır.
const QUEUE: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenInfo {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// WebCodecs kod çözücü dizgesi (ör. `avc1.42E01F`).
    pub codec: String,
}

#[derive(Debug, Clone)]
pub enum ScreenEvent {
    /// İzlenen kişiden gelen kodlanmış kare.
    Frame { peer: String, key: bool, ts: u64, data: Vec<u8> },
    /// Paylaşırken: yeni izleyen geldi ya da kare kayboldu, bir anahtar kare üret.
    KeyRequest,
}

struct Watcher {
    q: mpsc::Sender<Bytes>,
    need_key: bool,
}

#[derive(Default)]
struct State {
    mine: Option<ScreenInfo>,
    watchers: HashMap<[u8; 32], Watcher>,
    watching: Option<[u8; 32]>,
    sharers: HashMap<[u8; 32], ScreenInfo>,
    tx: Option<mpsc::Sender<ScreenEvent>>,
    last_key_req: Option<Instant>,
    /// Üye başına güncel bağlantı: eski bağlantı kapanınca yenisinin bilgileri silinmesin.
    conn_ids: HashMap<[u8; 32], usize>,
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

fn state_msg(info: &Option<ScreenInfo>) -> Bytes {
    msg(STATE, &serde_json::to_vec(info).unwrap_or_default())
}

impl State {
    fn ask_key(&mut self) {
        let now = Instant::now();
        if self.last_key_req.is_some_and(|t| now.duration_since(t) < Duration::from_millis(500)) {
            return;
        }
        self.last_key_req = Some(now);
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(ScreenEvent::KeyRequest);
        }
    }
}

impl ScreenHub {
    /// Motor açılırken çağrılır: tokio dışındaki iş parçacıklarından da arka plan işi başlatabilelim.
    pub fn set_runtime(&self, h: tokio::runtime::Handle) {
        let _ = self.rt.set(h);
    }

    fn ctl(&self, c: &Connection, m: Bytes) {
        send_ctl(self.rt.get(), c, m);
    }

    pub fn subscribe(&self) -> mpsc::Receiver<ScreenEvent> {
        let (tx, rx) = mpsc::channel(64);
        self.st.lock().unwrap().tx = Some(tx);
        rx
    }

    /// Şu an yayınımızı izleyen var mı? Kimse yokken kodlayıcı hiç çalışmasın diye soruluyor.
    pub fn watched(&self) -> bool {
        let st = self.st.lock().unwrap();
        st.mine.is_some() && !st.watchers.is_empty()
    }

    pub fn mine(&self) -> Option<ScreenInfo> {
        self.st.lock().unwrap().mine.clone()
    }

    pub fn sharer(&self, peer: &[u8; 32]) -> Option<ScreenInfo> {
        self.st.lock().unwrap().sharers.get(peer).cloned()
    }

    pub fn start(&self, info: ScreenInfo, conns: &[([u8; 32], Connection)]) {
        let m = state_msg(&Some(info.clone()));
        self.st.lock().unwrap().mine = Some(info);
        for (_, c) in conns {
            self.ctl(c, m.clone());
        }
    }

    pub fn stop(&self, conns: &[([u8; 32], Connection)]) {
        {
            let mut st = self.st.lock().unwrap();
            if st.mine.take().is_none() {
                return;
            }
            st.watchers.clear();
        }
        let m = state_msg(&None);
        for (_, c) in conns {
            self.ctl(c, m.clone());
        }
    }

    /// Kodlanmış bir kareyi izleyenlere gönderir.
    pub fn send(&self, key: bool, ts: u64, data: &[u8]) {
        let mut st = self.st.lock().unwrap();
        if st.mine.is_none() || st.watchers.is_empty() {
            return;
        }
        let mut body = Vec::with_capacity(10 + data.len());
        body.push(FRAME);
        body.push(key as u8);
        body.extend_from_slice(&ts.to_be_bytes());
        body.extend_from_slice(data);
        let m = Bytes::from(body);
        let mut lost = false;
        for w in st.watchers.values_mut() {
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
        if lost {
            st.ask_key();
        }
    }

    /// İzlenecek kişiyi değiştirir (`None`: kimseyi izleme).
    pub fn watch(&self, peer: Option<[u8; 32]>, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let old = {
            let mut st = self.st.lock().unwrap();
            std::mem::replace(&mut st.watching, peer)
        };
        if old == peer {
            return;
        }
        if let Some(c) = old.and_then(|p| conn(&p)) {
            self.ctl(&c, msg(WATCH, &[0]));
        }
        if let Some(c) = peer.and_then(|p| conn(&p)) {
            self.ctl(&c, msg(WATCH, &[1]));
        }
    }

    /// İzlerken görüntü bozulduysa paylaşandan anahtar kare ister.
    pub fn request_key(&self, conn: impl Fn(&[u8; 32]) -> Option<Connection>) {
        let w = self.st.lock().unwrap().watching;
        if let Some(c) = w.and_then(|p| conn(&p)) {
            self.ctl(&c, msg(KEY, &[]));
        }
    }

    /// Yeni ses bağlantısı: paylaşıyorsam ya da bu kişiyi izliyorsam haber ver, gelen iletileri dinle.
    /// `changed`, paylaşan listesi değişince çağrılır.
    pub fn on_connect(self: &std::sync::Arc<Self>, peer: [u8; 32], c: Connection, changed: impl Fn() + Send + 'static) {
        let cid = c.stable_id();
        {
            let mut st = self.st.lock().unwrap();
            st.conn_ids.insert(peer, cid);
            if st.mine.is_some() {
                self.ctl(&c, state_msg(&st.mine));
            }
            if st.watching == Some(peer) {
                self.ctl(&c, msg(WATCH, &[1]));
            }
        }
        let hub = self.clone();
        tokio::spawn(async move {
            let id = crate::team::hex(&peer);
            // Akışlar sırayla okunur: kareler gönderildiği sırada işlenir.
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
            STATE => {
                let info: Option<ScreenInfo> = serde_json::from_slice(body).unwrap_or(None);
                match info {
                    Some(i) => st.sharers.insert(peer, i.clone()) != Some(i),
                    None => st.sharers.remove(&peer).is_some(),
                }
            }
            WATCH => {
                if body.first() == Some(&1) && st.mine.is_some() {
                    let (q, mut rx) = mpsc::channel::<Bytes>(QUEUE);
                    let conn = c.clone();
                    tokio::spawn(async move {
                        while let Some(m) = rx.recv().await {
                            let Ok(mut s) = conn.open_uni().await else { break };
                            if s.write_all(&m).await.is_err() {
                                break;
                            }
                            let _ = s.finish();
                        }
                    });
                    st.watchers.insert(peer, Watcher { q, need_key: true });
                    st.last_key_req = None;
                    st.ask_key();
                } else {
                    st.watchers.remove(&peer);
                }
                false
            }
            KEY => {
                if let Some(w) = st.watchers.get_mut(&peer) {
                    w.need_key = true;
                    st.ask_key();
                }
                false
            }
            FRAME if body.len() >= 9 && st.watching == Some(peer) => {
                let key = body[0] == 1;
                let ts = u64::from_be_bytes(body[1..9].try_into().unwrap());
                let ev = ScreenEvent::Frame { peer: id.to_string(), key, ts, data: body[9..].to_vec() };
                let full = st.tx.as_ref().is_some_and(|tx| tx.try_send(ev).is_err());
                if full {
                    // Arayüz yetişemedi: kare kayboldu, temiz bir anahtar kare iste.
                    self.ctl(c, msg(KEY, &[]));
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
        st.watchers.remove(peer);
        st.sharers.remove(peer).is_some()
    }

    /// Ses kanalından çıkınca her şey sıfırlanır.
    pub fn reset(&self) {
        let mut st = self.st.lock().unwrap();
        st.mine = None;
        st.watchers.clear();
        st.watching = None;
        st.sharers.clear();
        st.conn_ids.clear();
    }
}

#[cfg(test)]
mod tests {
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
        let info = ScreenInfo { width: 1280, height: 720, fps: 30, codec: "vp8".into() };
        std::thread::spawn(move || {
            hub.start(info, &[]);
            hub.send(true, 0, &[1, 2, 3]);
            hub.watch(None, |_| None);
            hub.request_key(|_| None);
            hub.stop(&[]);
        })
        .join()
        .expect("panik olmamalı");
    }
}
