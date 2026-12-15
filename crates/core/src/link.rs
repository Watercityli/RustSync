//! Tek seferlik bağlantıyla dosya gönderme.
//!
//! Dosya gönderenin bilgisayarından doğrudan, iroh'un şifreli QUIC bağlantısıyla gelir; arada sunucu yok.
//! Bağlantı metni ("RSL1-…") gönderenin cihaz kimliğini, bağlantı numarasını ve 256 bitlik gizli anahtarı taşır.
//! Cihaz kimliği bağlantıda TLS ile doğrulandığı için araya kimse giremez.
//!
//! Kurallar:
//! - Süresi dolan bağlantı hiç cevap vermez (başlamış indirme bitebilir, yeniden başlatma olmaz).
//! - Alan taraf dosyanın blake3 özetini doğrulayıp "tamam" deyince bağlantı kullanılmış sayılır; yarım kalan indirme kaldığı yerden sürer.
//! - 5 yanlış anahtar denemesinde bağlantı kapanır.
//! - Dosya bağlantı oluşturulduktan sonra değiştiyse gönderilmez (boyut + değişme zamanı + özet tutulur).
//! - Alan tarafta önce ".part" dosyasına yazılır, özet tutarsa yeni adla taşınır; var olan dosyanın üstüne asla yazılmaz.

use crate::net::{Net, LINK_ALPN};
use anyhow::{bail, Context, Result};
use iroh::endpoint::{RecvStream, SendStream};
use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

pub const PREFIX: &str = "RSL1-";
const FILE: &str = "links.json";
const MAX_FAILS: u32 = 5;
const CHUNK: usize = 256 * 1024;
const IDLE: Duration = Duration::from_secs(30);
const MAX_FRAME: usize = 64 * 1024;
/// Bağlantı en az 1 dakika, en çok 30 gün geçerli olabilir.
pub const MIN_TTL: u64 = 60;
pub const MAX_TTL: u64 = 30 * 24 * 3600;

#[derive(Serialize, Deserialize)]
struct Ticket {
    addr: EndpointAddr,
    id: [u8; 16],
    key: [u8; 32],
}

#[derive(Serialize, Deserialize, Debug)]
enum Req {
    /// Sadece adı ve boyutu sor (indirmeden önce göstermek için).
    Peek { id: [u8; 16], key: [u8; 32] },
    /// `offset`'ten sonrasını gönder.
    Get { id: [u8; 16], key: [u8; 32], offset: u64 },
}

#[derive(Serialize, Deserialize, Debug)]
enum Resp {
    Meta { name: String, size: u64, hash: [u8; 32] },
    No(String),
}

/// Alan taraf indirmeyi doğrulayınca bunu yollar.
const DONE: &[u8] = b"tamam";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    Waiting,
    Used,
    Revoked,
    /// Çok fazla yanlış anahtar denendi.
    Locked,
}

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    id: [u8; 16],
    key: [u8; 32],
    path: PathBuf,
    name: String,
    size: u64,
    mtime: u64,
    hash: [u8; 32],
    created: u64,
    expires: u64,
    state: LinkState,
    fails: u32,
    #[serde(default)]
    sent: u64,
}

/// Arayüze giden bağlantı özeti.
#[derive(Serialize, Clone, Debug)]
pub struct LinkInfo {
    pub id: String,
    pub ticket: String,
    pub name: String,
    pub size: u64,
    pub created: u64,
    pub expires: u64,
    /// waiting | sending | used | revoked | locked | expired
    pub state: String,
    /// Şu anki indirmede gönderilen bayt.
    pub sent: u64,
}

/// Bağlantı açılınca alan tarafa görünen bilgi.
#[derive(Serialize, Clone, Debug)]
pub struct LinkPeek {
    pub name: String,
    pub size: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn mtime(p: &Path) -> Result<(u64, u64)> {
    let m = std::fs::metadata(p)?;
    anyhow::ensure!(m.is_file(), "bu bir dosya değil");
    let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0);
    Ok((m.len(), t))
}

pub fn encode_ticket(addr: EndpointAddr, id: [u8; 16], key: [u8; 32]) -> String {
    let b = postcard::to_allocvec(&Ticket { addr, id, key }).expect("bağlantı kodlanamadı");
    format!("{PREFIX}{}", data_encoding::BASE32_NOPAD.encode(&b))
}

fn decode_ticket(s: &str) -> Result<Ticket> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let rest = s.strip_prefix(PREFIX).or_else(|| s.strip_prefix(&PREFIX.to_lowercase())).context("bu bir RustSync dosya bağlantısı değil")?;
    let b = data_encoding::BASE32_NOPAD.decode(rest.to_uppercase().as_bytes()).map_err(|_| anyhow::anyhow!("bağlantı bozuk ya da eksik kopyalanmış"))?;
    postcard::from_bytes(&b).map_err(|_| anyhow::anyhow!("bağlantı bozuk ya da eksik kopyalanmış"))
}

/// Metin bir dosya bağlantısına benziyor mu.
pub fn looks_like_link(s: &str) -> bool {
    decode_ticket(s).is_ok()
}

/// Gönderen tarafı: bağlantıları saklar ve yabancı bağlantılara cevap verir.
pub struct Links {
    net: Net,
    file: PathBuf,
    st: Mutex<HashMap<[u8; 16], Stored>>,
    /// Şu an indirilen bağlantılar (aynı anda tek indirme).
    busy: Mutex<HashMap<[u8; 16], u64>>,
}

impl Links {
    pub fn new(net: Net, data_dir: &Path) -> Arc<Self> {
        let file = data_dir.join(FILE);
        let list: Vec<Stored> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // Bir haftadan eski bitmiş bağlantıları unut.
        let cut = now().saturating_sub(7 * 24 * 3600);
        let st = list.into_iter().filter(|s| s.expires > cut).map(|s| (s.id, s)).collect();
        Arc::new(Links { net, file, st: Mutex::new(st), busy: Mutex::new(HashMap::new()) })
    }

    fn save(&self, st: &HashMap<[u8; 16], Stored>) {
        let list: Vec<&Stored> = st.values().collect();
        if let Ok(b) = serde_json::to_vec_pretty(&list) {
            let tmp = self.file.with_extension("json.tmp");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, &self.file);
            }
        }
    }

    fn info(&self, s: &Stored) -> LinkInfo {
        let busy = self.busy.lock().unwrap().get(&s.id).copied();
        let state = match (&s.state, busy) {
            (LinkState::Waiting, Some(_)) => "sending",
            (LinkState::Waiting, None) if now() >= s.expires => "expired",
            (LinkState::Waiting, None) => "waiting",
            (LinkState::Used, _) => "used",
            (LinkState::Revoked, _) => "revoked",
            (LinkState::Locked, _) => "locked",
        };
        LinkInfo {
            id: data_encoding::HEXLOWER.encode(&s.id),
            ticket: encode_ticket(self.net.addr(), s.id, s.key),
            name: s.name.clone(),
            size: s.size,
            created: s.created,
            expires: s.expires,
            state: state.into(),
            sent: busy.unwrap_or(s.sent),
        }
    }

    /// Dosya için yeni tek seferlik bağlantı. Özet burada hesaplanır (büyük dosyada biraz sürer).
    pub async fn create(&self, path: PathBuf, ttl: u64) -> Result<LinkInfo> {
        let ttl = ttl.clamp(MIN_TTL, MAX_TTL);
        let name = path.file_name().and_then(|n| n.to_str()).context("dosya adı okunamadı")?.to_string();
        let (size, mt) = mtime(&path)?;
        let p = path.clone();
        let hash = tokio::task::spawn_blocking(move || -> Result<[u8; 32]> {
            let mut h = blake3::Hasher::new();
            h.update_reader(std::fs::File::open(&p)?)?;
            Ok(*h.finalize().as_bytes())
        })
        .await??;
        // Özet hesaplanırken dosya değiştiyse baştan iste.
        anyhow::ensure!(mtime(&path)? == (size, mt), "dosya o sırada değişti, tekrar dene");
        let mut id = [0u8; 16];
        let mut key = [0u8; 32];
        rand::Rng::fill(&mut rand::thread_rng(), &mut id[..]);
        rand::Rng::fill(&mut rand::thread_rng(), &mut key[..]);
        let t = now();
        let s = Stored { id, key, path, name, size, mtime: mt, hash, created: t, expires: t + ttl, state: LinkState::Waiting, fails: 0, sent: 0 };
        let info = self.info(&s);
        let mut st = self.st.lock().unwrap();
        st.insert(id, s);
        self.save(&st);
        Ok(info)
    }

    pub fn list(&self) -> Vec<LinkInfo> {
        let st = self.st.lock().unwrap();
        let mut v: Vec<LinkInfo> = st.values().map(|s| self.info(s)).collect();
        v.sort_by(|a, b| b.created.cmp(&a.created));
        v
    }

    pub fn revoke(&self, id: &str) -> Result<()> {
        let raw = data_encoding::HEXLOWER.decode(id.as_bytes()).ok().and_then(|b| <[u8; 16]>::try_from(b).ok()).context("bağlantı bulunamadı")?;
        let mut st = self.st.lock().unwrap();
        let s = st.get_mut(&raw).context("bağlantı bulunamadı")?;
        if s.state == LinkState::Waiting {
            s.state = LinkState::Revoked;
        }
        self.save(&st);
        Ok(())
    }

    /// Listeden kaldırır (bekleyen bağlantı da iptal olur).
    pub fn forget(&self, id: &str) -> Result<()> {
        let raw = data_encoding::HEXLOWER.decode(id.as_bytes()).ok().and_then(|b| <[u8; 16]>::try_from(b).ok()).context("bağlantı bulunamadı")?;
        let mut st = self.st.lock().unwrap();
        st.remove(&raw);
        self.save(&st);
        Ok(())
    }

    #[doc(hidden)]
    pub fn expire_for_test(&self, id: &str) {
        let raw: [u8; 16] = data_encoding::HEXLOWER.decode(id.as_bytes()).unwrap().try_into().unwrap();
        let mut st = self.st.lock().unwrap();
        if let Some(s) = st.get_mut(&raw) {
            s.expires = now().saturating_sub(1);
        }
    }

    pub fn spawn_accept(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            while let Ok((conn, slot)) = me.net.accept_link().await {
                let me = me.clone();
                tokio::spawn(async move {
                    let _slot = slot;
                    let Ok(Ok((s, r))) = tokio::time::timeout(IDLE, conn.accept_bi()).await else {
                        conn.close(0u32.into(), b"");
                        return;
                    };
                    let _ = me.serve(s, r).await;
                    // Karşı taraf okuyabilsin diye kısa bekle, sonra kapat.
                    let _ = tokio::time::timeout(Duration::from_secs(5), conn.closed()).await;
                });
            }
        });
    }

    /// Anahtarı kontrol eder; yanlışsa sayar (ikinci değer: kaçıncı yanlış). Doğruysa kaydın bir kopyasını verir.
    fn check(&self, id: &[u8; 16], key: &[u8; 32]) -> (std::result::Result<Stored, String>, u32) {
        let mut st = self.st.lock().unwrap();
        let Some(s) = st.get_mut(id) else { return (Err("Bu bağlantı yok ya da silinmiş.".into()), 1) };
        // Sabit zamanlı karşılaştırma.
        if blake3::Hash::from(s.key) != blake3::Hash::from(*key) {
            s.fails += 1;
            if s.fails >= MAX_FAILS && s.state == LinkState::Waiting {
                s.state = LinkState::Locked;
            }
            let fails = s.fails;
            self.save(&st);
            return (Err("Bağlantı geçersiz.".into()), fails);
        }
        let r = match s.state {
            LinkState::Waiting if now() < s.expires => Ok(s.clone()),
            LinkState::Waiting => Err("Bağlantının süresi dolmuş. Gönderenden yenisini iste.".into()),
            LinkState::Used => Err("Bu bağlantı zaten kullanıldı. Tek seferlik.".into()),
            LinkState::Revoked => Err("Gönderen bu bağlantıyı iptal etti.".into()),
            LinkState::Locked => Err("Çok fazla yanlış deneme yüzünden bağlantı kapandı.".into()),
        };
        (r, 0)
    }

    async fn serve(&self, mut s: SendStream, mut r: RecvStream) -> Result<()> {
        let req: Req = postcard::from_bytes(&tokio::time::timeout(IDLE, read_frame(&mut r)).await??)?;
        let (id, key, offset) = match req {
            Req::Peek { id, key } => (id, key, None),
            Req::Get { id, key, offset } => (id, key, Some(offset)),
        };
        let (checked, fails) = self.check(&id, &key);
        if fails > 0 {
            // Tahmin denemelerini yavaşlat.
            tokio::time::sleep(Duration::from_millis(200 * fails.min(10) as u64)).await;
        }
        let rec = match checked {
            Ok(r) => r,
            Err(e) => {
                write_frame(&mut s, &postcard::to_allocvec(&Resp::No(e))?).await?;
                s.finish()?;
                return Ok(());
            }
        };
        // Dosya değiştiyse başka içerik göndermeyelim.
        if mtime(&rec.path).ok() != Some((rec.size, rec.mtime)) {
            write_frame(&mut s, &postcard::to_allocvec(&Resp::No("Dosya bağlantı oluşturulduktan sonra değişmiş ya da silinmiş. Gönderenden yeni bağlantı iste.".into()))?).await?;
            s.finish()?;
            return Ok(());
        }
        let Some(offset) = offset else {
            write_frame(&mut s, &postcard::to_allocvec(&Resp::Meta { name: rec.name, size: rec.size, hash: rec.hash })?).await?;
            s.finish()?;
            return Ok(());
        };
        // Az önce kopan bir indirme burada hâlâ "sürüyor" görünebilir (karşı tarafın kopuşu bize birkaç an sonra
        // ulaşır). Hemen tekrar deneyen alıcı reddedilmesin: biraz bekle, eskisi bitince bu başlasın.
        let mut taken = false;
        for _ in 0..150 {
            {
                let mut b = self.busy.lock().unwrap();
                if let std::collections::hash_map::Entry::Vacant(e) = b.entry(id) {
                    e.insert(offset.min(rec.size));
                    taken = true;
                }
            }
            if taken {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if !taken {
            write_frame(&mut s, &postcard::to_allocvec(&Resp::No("Bu dosya şu an zaten indiriliyor.".into()))?).await?;
            s.finish()?;
            return Ok(());
        }
        let res = self.send_file(&rec, offset, &mut s, &mut r).await;
        let sent = self.busy.lock().unwrap().remove(&id).unwrap_or(0);
        let mut st = self.st.lock().unwrap();
        if let Some(x) = st.get_mut(&id) {
            x.sent = sent;
            if res.is_ok() && x.state == LinkState::Waiting {
                x.state = LinkState::Used;
            }
        }
        self.save(&st);
        res
    }

    async fn send_file(&self, rec: &Stored, offset: u64, s: &mut SendStream, r: &mut RecvStream) -> Result<()> {
        anyhow::ensure!(offset <= rec.size, "geçersiz başlangıç");
        write_frame(s, &postcard::to_allocvec(&Resp::Meta { name: rec.name.clone(), size: rec.size, hash: rec.hash })?).await?;
        let mut f = tokio::fs::File::open(&rec.path).await?;
        f.seek(std::io::SeekFrom::Start(offset)).await?;
        let mut left = rec.size - offset;
        let mut buf = vec![0u8; CHUNK];
        let mut done = offset;
        while left > 0 {
            let want = (left as usize).min(CHUNK);
            let n = f.read(&mut buf[..want]).await?;
            if n == 0 {
                bail!("dosya beklenenden kısa çıktı");
            }
            tokio::time::timeout(IDLE, s.write_all(&buf[..n])).await??;
            left -= n as u64;
            done += n as u64;
            if let Some(b) = self.busy.lock().unwrap().get_mut(&rec.id) {
                *b = done;
            }
        }
        s.finish()?;
        // Alan taraf özeti doğrulayıp "tamam" demeden kullanılmış sayma.
        let ack = tokio::time::timeout(Duration::from_secs(120), read_frame(r)).await??;
        anyhow::ensure!(ack == DONE, "alan taraf doğrulayamadı");
        Ok(())
    }
}

/// Bağlantının gösterdiği dosyanın adını ve boyutunu sorar (indirmez, bağlantıyı tüketmez).
pub async fn peek(net: &Net, ticket: &str) -> Result<LinkPeek> {
    let t = decode_ticket(ticket)?;
    let conn = net.connect_addr(t.addr, LINK_ALPN).await.map_err(|_| anyhow::anyhow!("Gönderenin bilgisayarına ulaşılamadı. Açık ve internete bağlı olmalı."))?;
    let (mut s, mut r) = conn.open_bi().await?;
    write_frame(&mut s, &postcard::to_allocvec(&Req::Peek { id: t.id, key: t.key })?).await?;
    s.finish()?;
    let resp: Resp = postcard::from_bytes(&tokio::time::timeout(IDLE, read_frame(&mut r)).await??)?;
    conn.close(0u32.into(), b"");
    match resp {
        Resp::Meta { name, size, .. } => Ok(LinkPeek { name: safe_name(&name), size }),
        Resp::No(e) => bail!(e),
    }
}

/// Dosya adını tek parça ve güvenli yapar (yol, gizli karakter, Windows'un yasak adları yok).
pub fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let mut out: String = base.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    out = out.trim().trim_end_matches(['.', ' ']).trim_start_matches('.').to_string();
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4);
    if out.is_empty() || reserved {
        out = format!("dosya{}", if out.is_empty() { String::new() } else { format!("_{out}") });
    }
    if out.len() > 200 {
        let mut cut = 200;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
    }
    out
}

/// "ad.ext" varsa "ad (2).ext", "ad (3).ext"… Var olan dosyaya dokunulmaz.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 2.. {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    unreachable!()
}

/// Dosyayı indirir, özetini doğrular ve `dir` içine yeni adla koyar. Yarım kalırsa aynı bağlantıyla kaldığı yerden sürer.
/// `progress(alınan, toplam)` arada çağrılır. Dönen yol kaydedilen dosyadır.
pub async fn receive(net: &Net, ticket: &str, dir: &Path, progress: impl Fn(u64, u64)) -> Result<PathBuf> {
    let t = decode_ticket(ticket)?;
    tokio::fs::create_dir_all(dir).await?;
    let part = dir.join(format!(".{}.rustsync-part", data_encoding::HEXLOWER.encode(&t.id)));
    // Yarım parça varsa önce onu özetle (kaldığı yerden devam için).
    let mut hasher = blake3::Hasher::new();
    let mut have = 0u64;
    if let Ok(m) = tokio::fs::metadata(&part).await {
        have = m.len();
        let p = part.clone();
        hasher = tokio::task::spawn_blocking(move || -> Result<blake3::Hasher> {
            let mut h = blake3::Hasher::new();
            h.update_reader(std::fs::File::open(&p)?)?;
            Ok(h)
        })
        .await??;
    }
    let conn = net.connect_addr(t.addr, LINK_ALPN).await.map_err(|_| anyhow::anyhow!("Gönderenin bilgisayarına ulaşılamadı. Açık ve internete bağlı olmalı."))?;
    let (mut s, mut r) = conn.open_bi().await?;
    write_frame(&mut s, &postcard::to_allocvec(&Req::Get { id: t.id, key: t.key, offset: have })?).await?;
    let resp: Resp = postcard::from_bytes(&tokio::time::timeout(IDLE, read_frame(&mut r)).await??)?;
    let (name, size, hash) = match resp {
        Resp::Meta { name, size, hash } => (safe_name(&name), size, hash),
        Resp::No(e) => {
            conn.close(0u32.into(), b"");
            bail!(e)
        }
    };
    if have > size {
        // Eski parça başka bir dosyaya aitmiş; sil, baştan dene.
        let _ = tokio::fs::remove_file(&part).await;
        conn.close(0u32.into(), b"");
        bail!("Yarım kalan parça bu dosyaya uymuyor, silindi. Bağlantıyı tekrar aç.");
    }
    let mut f = tokio::fs::OpenOptions::new().create(true).append(true).open(&part).await?;
    let mut got = have;
    let mut buf = vec![0u8; CHUNK];
    progress(got, size);
    while got < size {
        let n = match tokio::time::timeout(IDLE, r.read(&mut buf)).await {
            Ok(Ok(Some(n))) => n,
            Ok(Ok(None)) => bail!("bağlantı erken bitti; tekrar açınca kaldığı yerden sürer"),
            Ok(Err(e)) => bail!("aktarım kesildi ({e}); tekrar açınca kaldığı yerden sürer"),
            Err(_) => bail!("gönderen cevap vermiyor; tekrar açınca kaldığı yerden sürer"),
        };
        let n = n.min((size - got) as usize);
        f.write_all(&buf[..n]).await?;
        hasher.update(&buf[..n]);
        got += n as u64;
        progress(got, size);
    }
    f.flush().await?;
    f.sync_all().await?;
    drop(f);
    if *hasher.finalize().as_bytes() != hash {
        let _ = tokio::fs::remove_file(&part).await;
        conn.close(0u32.into(), b"");
        bail!("Gelen dosya doğrulanamadı (özet tutmuyor), silindi. Bağlantı hâlâ geçerli; tekrar dene.");
    }
    // Doğrulandı: yerine koy, sonra gönderene "tamam" de.
    let fin = tokio::task::spawn_blocking({
        let dir = dir.to_path_buf();
        let part = part.clone();
        move || -> Result<PathBuf> {
            for _ in 0..50 {
                let fin = free_name(&dir, &name);
                // hard_link var olan dosyanın üstüne asla yazmaz; olmazsa (FAT vb.) kontrol edip taşı.
                match std::fs::hard_link(&part, &fin) {
                    Ok(()) => {
                        let _ = std::fs::remove_file(&part);
                        return Ok(fin);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(_) => {
                        if !fin.exists() {
                            std::fs::rename(&part, &fin)?;
                            return Ok(fin);
                        }
                    }
                }
            }
            bail!("dosya için boş bir ad bulunamadı")
        }
    })
    .await??;
    let _ = write_frame(&mut s, DONE).await;
    let _ = s.finish();
    let _ = tokio::time::timeout(Duration::from_secs(5), s.stopped()).await;
    conn.close(0u32.into(), b"");
    Ok(fin)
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
    anyhow::ensure!(len <= MAX_FRAME, "mesaj çok büyük");
    let mut b = vec![0u8; len];
    r.read_exact(&mut b).await?;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\x\\rapor.pdf"), "rapor.pdf");
        assert_eq!(safe_name("CON.txt"), "dosya_CON.txt");
        assert_eq!(safe_name(".gizli"), "gizli");
        assert_eq!(safe_name("a<b>.txt"), "a_b_.txt");
        assert_eq!(safe_name(""), "dosya");
    }

    #[test]
    fn free_name_never_reuses() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.txt"), b"1").unwrap();
        std::fs::write(d.path().join("a (2).txt"), b"2").unwrap();
        assert_eq!(free_name(d.path(), "a.txt"), d.path().join("a (3).txt"));
        assert_eq!(free_name(d.path(), "b"), d.path().join("b"));
    }
}
