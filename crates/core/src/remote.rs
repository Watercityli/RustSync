//! Telefondan (ya da klasörü indirmemiş bir üyeden) ekip klasörlerine bakma.
//!
//! Sadece ekip üyeleri bağlanabilir (REMOTE_ALPN üye kapısı). Klasörü diskinde tutan bir üye listeyi ve
//! dosyayı doğrudan diskten okuyup gönderir. Her dosya parçası blake3 özetiyle biter, alan taraf tutmazsa dosyayı atar.
//!
//! 0.9.7'den beri telefon klasöre dosya da yükleyebilir (`Req::Put`). Yazan tek şey bu: gelen dosya önce klasörde
//! `.rustsync-tmp-` adlı (senkronun görmediği) bir dosyaya iner, özet tutarsa yeni bir ada taşınır. Var olan hiçbir
//! dosyanın üstüne yazılmaz, aynı ad varsa "ad (2).uzantı" olur. Sonra normal senkron herkese dağıtır.

use crate::engine::Engine;
use crate::net::REMOTE_ALPN;
use anyhow::{bail, Context, Result};
use iroh::endpoint::{RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use uuid::Uuid;

const CHUNK: usize = 256 * 1024;
const IDLE: Duration = Duration::from_secs(30);
const MAX_FRAME: usize = 4 * 1024 * 1024;
/// Bir klasör listesinde en çok bu kadar kayıt (telefon ekranı için fazlası anlamsız).
const MAX_ENTRIES: usize = 5000;
/// Telefondan yüklenebilecek en büyük dosya.
pub const MAX_UPLOAD: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize, Debug)]
enum Req {
    List { folder: [u8; 16], dir: String },
    Get { folder: [u8; 16], path: String, offset: u64 },
    // Yeni türler hep sona eklenir (eski sürümle sıra bozulmasın).
    Put { folder: [u8; 16], dir: String, name: String, size: u64 },
    /// 0.9.43: telefonda "şu kadar inecek" demek için. `haves`: telefondaki son commit'ler (yeniden eskiye).
    Pending { folder: [u8; 16], haves: Vec<[u8; 20]> },
}

#[derive(Serialize, Deserialize, Debug)]
enum Resp {
    Entries(Vec<RemoteEntry>),
    File { size: u64 },
    No(String),
    /// Yüklemeye hazırım, gönder.
    Ready,
    /// Yüklenen dosya bu yolla kaydedildi.
    Saved(String),
    /// İnecek toplam bayt ve dosya sayısı.
    Pending { bytes: u64, files: u64 },
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RemoteEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Masaüstü tarafı: üyelerden gelen bakma isteklerine cevap verir.
pub fn spawn_server(engine: Engine) {
    tokio::spawn(async move {
        while let Ok((peer, conn)) = engine.net_ref().accept_remote().await {
            let engine = engine.clone();
            tokio::spawn(async move {
                // Bir bağlantıda art arda birçok istek gelebilir.
                loop {
                    let Ok(Ok((s, r))) = tokio::time::timeout(Duration::from_secs(120), conn.accept_bi()).await else { break };
                    let engine = engine.clone();
                    tokio::spawn(async move {
                        let _ = serve(&engine, peer, s, r).await;
                    });
                }
                conn.close(0u32.into(), b"");
            });
        }
    });
}

fn rel_ok(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains('\\') && Path::new(p).components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Dosya adını her sistemde geçerli hale getirir: yasak karakterler `_` olur, sondaki nokta/boşluk gider,
/// Windows'un ayrılmış adları (CON, NUL...) başına `_` alır, uzunluk 200 baytı geçmez. Boş kalırsa "dosya".
pub fn clean_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_control() || matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
    let s2 = s.trim_start().to_string();
    s = s2;
    if s.len() > 200 {
        // Uzantıyı koruyarak kısalt.
        let ext = Path::new(&s).extension().and_then(|e| e.to_str()).filter(|e| e.len() <= 16).map(|e| format!(".{e}")).unwrap_or_default();
        let mut base: String = s[..s.len() - ext.len()].to_string();
        while base.len() + ext.len() > 200 {
            base.pop();
        }
        s = format!("{base}{ext}");
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        s = format!("_{s}");
    }
    // Senkronun kendi dosyaları ve kuralları telefondan gelmesin.
    let low = s.to_ascii_lowercase();
    if low.starts_with(".rustsync-tmp") || low.starts_with(".otonomsync-tmp") || low == ".git" || crate::ignore::is_ignore_file(Path::new(&s)) {
        s = format!("_{s}");
    }
    if s.is_empty() || s == "." || s == ".." {
        s = "dosya".into();
    }
    s
}

/// `dir` içinde boş bir ad bulur: "ad.uzantı", "ad (2).uzantı", ...
pub(crate) fn free_name(dir: &Path, name: &str) -> Result<PathBuf> {
    let p = Path::new(name);
    let (stem, ext) = match (p.file_stem().and_then(|x| x.to_str()), p.extension().and_then(|x| x.to_str())) {
        (Some(st), Some(e)) if !st.is_empty() => (st.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..10_000u32 {
        let n = if i == 1 { name.to_string() } else { format!("{stem} ({i}){ext}") };
        let c = dir.join(&n);
        if std::fs::symlink_metadata(&c).is_err() {
            return Ok(c);
        }
    }
    bail!("boş ad bulunamadı")
}

/// Gelen yüklemenin gideceği klasör (doğrulanmış, klasörün içinde).
fn put_dir(engine: &Engine, folder: Uuid, dir: &str, name: &str, size: u64) -> Result<(PathBuf, PathBuf)> {
    anyhow::ensure!(size <= MAX_UPLOAD, "Dosya çok büyük (4 GB üstü).");
    anyhow::ensure!(clean_name(name) == name, "Dosya adı geçersiz.");
    anyhow::ensure!(dir.is_empty() || rel_ok(dir), "Geçersiz klasör yolu.");
    let root = engine.folder_root(folder).and_then(|r| Ok(std::fs::canonicalize(r)?)).context("Bu klasör bu bilgisayarda yok.")?;
    let d = if dir.is_empty() { root.clone() } else { std::fs::canonicalize(root.join(dir)).context("Hedef klasör bilgisayarda bulunamadı.")? };
    anyhow::ensure!(d.starts_with(&root) && d.is_dir(), "Hedef klasör bilgisayarda bulunamadı.");
    Ok((root, d))
}

async fn serve_put(engine: &Engine, s: &mut SendStream, r: &mut RecvStream, folder: Uuid, dir: &str, name: &str, size: u64) -> Result<()> {
    let (root, d) = match put_dir(engine, folder, dir, name, size) {
        Ok(x) => x,
        Err(e) => {
            write_frame(s, &postcard::to_allocvec(&Resp::No(e.to_string()))?).await?;
            return Ok(());
        }
    };
    let tmp = d.join(format!(".rustsync-tmp-yukle-{:016x}", rand::random::<u64>()));
    let res = async {
        let mut f = tokio::fs::File::create(&tmp).await.context("Bilgisayarda dosya açılamadı.")?;
        write_frame(s, &postcard::to_allocvec(&Resp::Ready)?).await?;
        let mut h = blake3::Hasher::new();
        let mut got = 0u64;
        let mut buf = vec![0u8; CHUNK];
        while got < size {
            let want = ((size - got) as usize).min(CHUNK);
            let n = match tokio::time::timeout(IDLE, r.read(&mut buf[..want])).await {
                Ok(Ok(Some(n))) if n > 0 => n,
                _ => bail!("aktarım kesildi"),
            };
            f.write_all(&buf[..n]).await.context("Bilgisayarın diskine yazılamadı (yer dolmuş olabilir).")?;
            h.update(&buf[..n]);
            got += n as u64;
        }
        let mut trailer = [0u8; 32];
        tokio::time::timeout(IDLE, r.read_exact(&mut trailer)).await??;
        anyhow::ensure!(trailer == *h.finalize().as_bytes(), "Gelen dosya doğrulanamadı; tekrar dene.");
        f.flush().await?;
        f.sync_all().await?;
        drop(f);
        let dest = free_name(&d, name)?;
        tokio::fs::rename(&tmp, &dest).await?;
        let rel = dest.strip_prefix(&root)?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        anyhow::Ok(rel)
    }
    .await;
    let resp = match res {
        Ok(rel) => Resp::Saved(rel),
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Resp::No(e.to_string())
        }
    };
    let _ = write_frame(s, &postcard::to_allocvec(&resp)?).await;
    Ok(())
}

async fn serve(engine: &Engine, peer: [u8; 32], mut s: SendStream, mut r: RecvStream) -> Result<()> {
    let req: Req = postcard::from_bytes(&tokio::time::timeout(IDLE, read_frame(&mut r)).await??)?;
    match req {
        Req::List { folder, dir } => {
            let resp = match engine.selective_tree(Uuid::from_bytes(folder), &dir).await {
                Ok(v) => Resp::Entries(
                    v.into_iter()
                        .filter(|e| e.on_disk && !e.excluded)
                        .take(MAX_ENTRIES)
                        .map(|e| RemoteEntry { name: e.name, path: e.path, is_dir: e.is_dir, size: e.size.unwrap_or(0) })
                        .collect(),
                ),
                Err(_) => Resp::No("Bu klasör bu bilgisayarda yok.".into()),
            };
            write_frame(&mut s, &postcard::to_allocvec(&resp)?).await?;
            s.finish()?;
        }
        Req::Get { folder, path, offset } => {
            let file = (|| -> Result<(PathBuf, u64)> {
                anyhow::ensure!(rel_ok(&path), "geçersiz yol");
                let root = std::fs::canonicalize(engine.folder_root(Uuid::from_bytes(folder))?)?;
                let abs = std::fs::canonicalize(root.join(&path))?;
                anyhow::ensure!(abs.starts_with(&root), "klasörün dışı");
                let m = std::fs::metadata(&abs)?;
                anyhow::ensure!(m.is_file(), "dosya değil");
                Ok((abs, m.len()))
            })();
            let (abs, size) = match file {
                Ok(x) => x,
                Err(_) => {
                    write_frame(&mut s, &postcard::to_allocvec(&Resp::No("Dosya bu bilgisayarda bulunamadı.".into()))?).await?;
                    s.finish()?;
                    return Ok(());
                }
            };
            let offset = offset.min(size);
            write_frame(&mut s, &postcard::to_allocvec(&Resp::File { size })?).await?;
            let mut f = tokio::fs::File::open(&abs).await?;
            f.seek(std::io::SeekFrom::Start(offset)).await?;
            let mut h = blake3::Hasher::new();
            let mut left = size - offset;
            let mut buf = vec![0u8; CHUNK];
            while left > 0 {
                let n = f.read(&mut buf[..(left as usize).min(CHUNK)]).await?;
                if n == 0 {
                    // Dosya o sırada kısaldı: özeti bozarak gönder, alan taraf atar.
                    h.update(b"kisaldi");
                    break;
                }
                h.update(&buf[..n]);
                tokio::time::timeout(IDLE, s.write_all(&buf[..n])).await??;
                left -= n as u64;
            }
            // Gönderirken değiştiyse de özet tutmaz.
            if tokio::fs::metadata(&abs).await.map(|m| m.len()).unwrap_or(0) != size {
                h.update(b"degisti");
            }
            tokio::time::timeout(IDLE, s.write_all(h.finalize().as_bytes())).await??;
            s.finish()?;
            let _ = tokio::time::timeout(Duration::from_secs(10), s.stopped()).await;
        }
        Req::Put { .. } if !engine.can_edit(&peer) => {
            // İzleyici (ya da izni kapatılmış üye) telefondan dosya ekleyemez.
            write_frame(&mut s, &postcard::to_allocvec(&Resp::No("Bu ekipte dosya ekleme iznin yok.".into()))?).await?;
            s.finish()?;
        }
        Req::Pending { folder, haves } => {
            let haves: Vec<git2::Oid> = haves.iter().take(64).filter_map(|h| git2::Oid::from_bytes(h).ok()).collect();
            let resp = match engine.outgoing_size(Uuid::from_bytes(folder), &haves).await {
                Ok((bytes, files)) => Resp::Pending { bytes, files },
                Err(_) => Resp::No("Bu klasör bu bilgisayarda yok.".into()),
            };
            write_frame(&mut s, &postcard::to_allocvec(&resp)?).await?;
            s.finish()?;
        }
        Req::Put { folder, dir, name, size } => {
            serve_put(engine, &mut s, &mut r, Uuid::from_bytes(folder), &dir, &name, size).await?;
            s.finish()?;
            let _ = tokio::time::timeout(Duration::from_secs(10), s.stopped()).await;
        }
    }
    Ok(())
}

/// Bu klasörü diskinde tutan, çevrimiçi üyeler (kendimiz hariç).
fn holders(engine: &Engine, folder: Uuid) -> Result<Vec<[u8; 32]>> {
    let team = engine.team().context("bir ekipte değilsin")?;
    let mut v: Vec<(bool, [u8; 32])> = team
        .members
        .iter()
        .filter(|m| !m.me && m.folders.contains(&folder))
        .filter_map(|m| {
            let b = data_encoding::HEXLOWER.decode(m.id.as_bytes()).ok()?;
            Some((m.online == Some(true), <[u8; 32]>::try_from(b).ok()?))
        })
        .collect();
    // Önce çevrimiçi görünenler.
    v.sort_by_key(|(on, _)| !*on);
    Ok(v.into_iter().map(|(_, id)| id).collect())
}

async fn ask(engine: &Engine, folder: Uuid, req: &Req) -> Result<(SendStream, RecvStream, Resp)> {
    let peers = holders(engine, folder)?;
    if peers.is_empty() {
        bail!("Bu klasör ekipte kimsenin bilgisayarında yok.");
    }
    let mut last = anyhow::anyhow!("Klasörü tutan bilgisayarların hiçbiri şu an açık değil.");
    let mut no_answer = false;
    for p in peers {
        let reached = std::sync::atomic::AtomicBool::new(false);
        let attempt = async {
            let conn = engine.net_ref().connect_member(&p, REMOTE_ALPN).await?;
            let (mut s, mut r) = conn.open_bi().await?;
            reached.store(true, std::sync::atomic::Ordering::Relaxed);
            write_frame(&mut s, &postcard::to_allocvec(req)?).await?;
            let resp: Resp = postcard::from_bytes(&tokio::time::timeout(IDLE, read_frame(&mut r)).await??)?;
            anyhow::Ok((s, r, resp))
        };
        match tokio::time::timeout(Duration::from_secs(20), attempt).await {
            Ok(Ok((_, _, Resp::No(e)))) => last = anyhow::anyhow!(e),
            Ok(Ok(x)) => return Ok(x),
            Ok(Err(_)) | Err(_) => no_answer |= reached.load(std::sync::atomic::Ordering::Relaxed),
        }
    }
    // Bilgisayara ulaşıldı ama isteği anlamadıysa büyük ihtimalle eski sürüm (yükleme 0.9.7'de geldi).
    if no_answer && matches!(req, Req::Put { .. }) && last.to_string().contains("hiçbiri") {
        bail!("Klasörü tutan bilgisayar yüklemeyi kabul etmedi. Orada RustSync 0.9.7 ya da yenisi olmalı.");
    }
    Err(last)
}

/// Bu klasörde ekipteki bir bilgisayardan inecek olan: (bayt, dosya sayısı).
pub async fn pending(engine: &Engine, folder: Uuid) -> Result<(u64, u64)> {
    let haves: Vec<[u8; 20]> = engine
        .recent_commits(folder, 32)
        .await?
        .into_iter()
        .map(|o| <[u8; 20]>::try_from(o.as_bytes()).unwrap_or([0; 20]))
        .collect();
    let (_, _, resp) = ask(engine, folder, &Req::Pending { folder: *folder.as_bytes(), haves }).await?;
    match resp {
        Resp::Pending { bytes, files } => Ok((bytes, files)),
        _ => bail!("beklenmeyen cevap"),
    }
}

/// Ekip klasöründe bir dizinin içeriği (klasörü tutan bir üyeden).
pub async fn list(engine: &Engine, folder: Uuid, dir: &str) -> Result<Vec<RemoteEntry>> {
    let (_, _, resp) = ask(engine, folder, &Req::List { folder: *folder.as_bytes(), dir: dir.to_string() }).await?;
    match resp {
        Resp::Entries(mut v) => {
            v.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            Ok(v)
        }
        _ => bail!("beklenmeyen cevap"),
    }
}

/// Dosyayı `dest` yoluna indirir (önce `.part`, özet tutarsa yerine). `dest` uygulamanın kendi önbelleğidir;
/// oradaki eski kopya yenisiyle değişir. `progress(alınan, toplam)`.
pub async fn fetch(engine: &Engine, folder: Uuid, path: &str, dest: &Path, progress: impl Fn(u64, u64)) -> Result<()> {
    anyhow::ensure!(rel_ok(path), "geçersiz yol");
    let part = dest.with_file_name(format!(".{}.rustsync-part", dest.file_name().and_then(|n| n.to_str()).unwrap_or("dosya")));
    if let Some(d) = dest.parent() {
        tokio::fs::create_dir_all(d).await?;
    }
    // Yarım parça varsa kaldığı yerden; yoksa baştan.
    let have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    let (_s, mut r, resp) = ask(engine, folder, &Req::Get { folder: *folder.as_bytes(), path: path.to_string(), offset: have }).await?;
    let Resp::File { size } = resp else { bail!("beklenmeyen cevap") };
    if have > size {
        let _ = tokio::fs::remove_file(&part).await;
        bail!("dosya değişmiş; tekrar dene");
    }
    let mut f = tokio::fs::OpenOptions::new().create(true).append(true).open(&part).await?;
    let mut h = blake3::Hasher::new();
    let mut got = have;
    let mut buf = vec![0u8; CHUNK];
    progress(got, size);
    while got < size {
        let want = ((size - got) as usize).min(CHUNK);
        let n = match tokio::time::timeout(IDLE, r.read(&mut buf[..want])).await {
            Ok(Ok(Some(n))) => n,
            _ => bail!("aktarım kesildi; tekrar açınca kaldığı yerden sürer"),
        };
        f.write_all(&buf[..n]).await?;
        h.update(&buf[..n]);
        got += n as u64;
        progress(got, size);
    }
    let mut trailer = [0u8; 32];
    if tokio::time::timeout(IDLE, r.read_exact(&mut trailer)).await.map(|x| x.is_ok()) != Ok(true) || trailer != *h.finalize().as_bytes() {
        drop(f);
        let _ = tokio::fs::remove_file(&part).await;
        bail!("gelen dosya doğrulanamadı, silindi; tekrar dene");
    }
    f.flush().await?;
    f.sync_all().await?;
    drop(f);
    if tokio::fs::try_exists(dest).await.unwrap_or(false) {
        // Önbellekte eski bir kopya varsa yenisiyle değiştir (sadece uygulamanın kendi klasörü için çağrılır).
        tokio::fs::remove_file(dest).await?;
    }
    tokio::fs::rename(&part, dest).await?;
    Ok(())
}

/// Telefondaki `src` dosyasını ekip klasöründe `dir` içine `name` adıyla yükler (klasörü tutan bir üyeye).
/// Kaydedilen yolu verir; aynı ad varsa "ad (2).uzantı" olur. `progress(gönderilen, toplam)`.
pub async fn put(engine: &Engine, folder: Uuid, dir: &str, src: &Path, name: &str, progress: impl Fn(u64, u64)) -> Result<String> {
    anyhow::ensure!(dir.is_empty() || rel_ok(dir), "geçersiz yol");
    let name = clean_name(name);
    let mut f = tokio::fs::File::open(src).await?;
    let size = f.metadata().await?.len();
    anyhow::ensure!(size <= MAX_UPLOAD, "Dosya çok büyük (4 GB üstü).");
    let (mut s, mut r, resp) = ask(engine, folder, &Req::Put { folder: *folder.as_bytes(), dir: dir.to_string(), name, size }).await?;
    let Resp::Ready = resp else { bail!("beklenmeyen cevap") };
    let mut h = blake3::Hasher::new();
    let mut sent = 0u64;
    let mut buf = vec![0u8; CHUNK];
    progress(0, size);
    while sent < size {
        let want = ((size - sent) as usize).min(CHUNK);
        let n = f.read(&mut buf[..want]).await?;
        anyhow::ensure!(n > 0, "dosya okunurken kısaldı");
        h.update(&buf[..n]);
        if !matches!(tokio::time::timeout(IDLE, s.write_all(&buf[..n])).await, Ok(Ok(()))) {
            bail!("aktarım kesildi; tekrar dene");
        }
        sent += n as u64;
        progress(sent, size);
    }
    tokio::time::timeout(IDLE, s.write_all(h.finalize().as_bytes())).await??;
    s.finish()?;
    let resp: Resp = postcard::from_bytes(&tokio::time::timeout(Duration::from_secs(120), read_frame(&mut r)).await??)?;
    match resp {
        Resp::Saved(p) => Ok(p),
        Resp::No(e) => bail!(e),
        _ => bail!("beklenmeyen cevap"),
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
    anyhow::ensure!(len <= MAX_FRAME, "mesaj çok büyük");
    let mut b = vec![0u8; len];
    r.read_exact(&mut b).await?;
    Ok(b)
}
