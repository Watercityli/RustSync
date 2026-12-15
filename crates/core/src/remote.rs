//! Telefondan (ya da klasörü indirmemiş bir üyeden) ekip klasörlerine bakma.
//!
//! Sadece ekip üyeleri bağlanabilir (REMOTE_ALPN üye kapısı). Klasörü diskinde tutan bir üye listeyi ve
//! dosyayı doğrudan diskten okuyup gönderir. Hiçbir şey yazılmaz; sadece okuma.
//! Her dosya parçası blake3 özetiyle biter, alan taraf tutmazsa dosyayı atar.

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

#[derive(Serialize, Deserialize, Debug)]
enum Req {
    List { folder: [u8; 16], dir: String },
    Get { folder: [u8; 16], path: String, offset: u64 },
}

#[derive(Serialize, Deserialize, Debug)]
enum Resp {
    Entries(Vec<RemoteEntry>),
    File { size: u64 },
    No(String),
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
        while let Ok((_peer, conn)) = engine.net_ref().accept_remote().await {
            let engine = engine.clone();
            tokio::spawn(async move {
                // Bir bağlantıda art arda birçok istek gelebilir.
                loop {
                    let Ok(Ok((s, r))) = tokio::time::timeout(Duration::from_secs(120), conn.accept_bi()).await else { break };
                    let engine = engine.clone();
                    tokio::spawn(async move {
                        let _ = serve(&engine, s, r).await;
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

async fn serve(engine: &Engine, mut s: SendStream, mut r: RecvStream) -> Result<()> {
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
    for p in peers {
        let attempt = async {
            let conn = engine.net_ref().connect_member(&p, REMOTE_ALPN).await?;
            let (mut s, mut r) = conn.open_bi().await?;
            write_frame(&mut s, &postcard::to_allocvec(req)?).await?;
            let resp: Resp = postcard::from_bytes(&tokio::time::timeout(IDLE, read_frame(&mut r)).await??)?;
            anyhow::Ok((s, r, resp))
        };
        match tokio::time::timeout(Duration::from_secs(20), attempt).await {
            Ok(Ok((_, _, Resp::No(e)))) => last = anyhow::anyhow!(e),
            Ok(Ok(x)) => return Ok(x),
            Ok(Err(_)) | Err(_) => {}
        }
    }
    Err(last)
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
