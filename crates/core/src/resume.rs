//! Kaldığı yerden devam eden aktarım.
//!
//! Eski yolda bağlantı koparsa pack baştan gönderiliyordu; 3 GB'lık bir videonun %90'ında internet
//! gidince her şey çöpe. Burada:
//!  - Gönderen pack'i bir kez hazırlar ve git klasörünün yanında saklar. Aynı istek tekrar gelirse
//!    (aynı hedef, karşıda aynı commit'ler) aynı dosyayı, yani bayt bayt aynı içeriği yeniden kullanır.
//!  - Pack 1 MB'lık parçalara bölünür, her parçanın blake3 özeti önceden karşıya söylenir (`PackOffer`).
//!  - Alan taraf gelen her parçayı özetle karşılaştırıp yarım dosyaya ekler. Bağlantı koparsa yarım
//!    dosya silinmez. Sonraki oturumda elindekileri yeniden doğrular, "şu kadarı bende" der
//!    (`PackResume`), gönderen sadece eksik kalan kısmı yollar.
//!  - Bozuk ya da uymayan parça asla depoya girmez: özet tutmazsa o noktadan sonrası kesilir, yeniden istenir.
//!
//! Bellek: aynı anda tek parça (1 MB) bellekte durur, özet listesi GB başına 32 KB.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};

use anyhow::Context;
use git2::Oid;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt};

use crate::protocol::{ingest_path, recv, send, write_pack_at, Counters, Msg, ProgressFn, PACK_CHUNK};
use crate::Result;

/// Teklif (özet listesi) gelene kadar beklenir: karşı büyük dosyaları sıkıştırıyor olabilir.
const OFFER_WAIT: Duration = Duration::from_secs(30 * 60);
/// İki parça arasında en fazla bu kadar beklenir.
const CHUNK_STALL: Duration = Duration::from_secs(180);
/// Bu kadar eski yarım/hazır dosyalar temizlenir (bir haftadır kimse istememiş, artık işe yaramaz).
const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

/// Hazırlanmış (ya da önbellekten gelen) giden pack.
pub struct Offer {
    pub id: [u8; 32],
    pub len: u64,
    pub chunks: Vec<[u8; 32]>,
    file: Option<PathBuf>,
}

/// Aynı anda iki oturum aynı dosyayı kullanabilir (iki taraf birbirine aynı anda bağlanınca olur).
/// Hazır pack'i son kullanan silsin, yarım dosyaya da aynı anda tek oturum yazsın diye sayıyoruz.
static IN_USE: std::sync::Mutex<Option<std::collections::HashMap<PathBuf, usize>>> = std::sync::Mutex::new(None);

struct Use(PathBuf);
impl Use {
    /// Yolu kullanmaya başlar; daha önce kaç oturumun kullandığını da döner.
    fn take(p: &Path) -> (Use, usize) {
        let mut g = IN_USE.lock().unwrap();
        let n = g.get_or_insert_with(Default::default).entry(p.to_path_buf()).or_insert(0);
        let before = *n;
        *n += 1;
        (Use(p.to_path_buf()), before)
    }
    /// Bırakır; başka kullanan kalmadıysa true.
    fn last(self) -> bool {
        let p = self.0.clone();
        drop(self);
        !IN_USE.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(&p))
    }
}
impl Drop for Use {
    fn drop(&mut self) {
        let mut g = IN_USE.lock().unwrap();
        if let Some(m) = g.as_mut() {
            if let Some(n) = m.get_mut(&self.0) {
                *n -= 1;
                if *n == 0 {
                    m.remove(&self.0);
                }
            }
        }
    }
}

fn transfer_dir(git_dir: &Path, kind: &str) -> PathBuf {
    git_dir.join("rustsync-aktarim").join(kind)
}

fn hex(b: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(b)
}

/// Eski artıkları temizler; hata olursa önemsenmez (sadece disk yeri).
fn sweep(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > STALE_AFTER);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Dosyayı 1 MB'lık parçalar halinde özetler.
fn chunk_hashes(path: &Path) -> Result<(u64, Vec<[u8; 32]>)> {
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; PACK_CHUNK];
    let mut out = Vec::new();
    let mut len = 0u64;
    loop {
        let n = read_full(&mut f, &mut buf)?;
        if n == 0 {
            break;
        }
        len += n as u64;
        out.push(*blake3::hash(&buf[..n]).as_bytes());
        if n < PACK_CHUNK {
            break;
        }
    }
    Ok((len, out))
}

fn read_full(f: &mut std::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    use std::io::Read;
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// Hazır pack'in yeri: aynı hedef ve karşının aynı commit'leri için hep aynı dosya.
fn offer_path(git_dir: &Path, have: &[Oid], want: Oid) -> PathBuf {
    let mut h = blake3::Hasher::new();
    h.update(b"rustsync-pack-1");
    h.update(want.as_bytes());
    for o in have {
        h.update(o.as_bytes());
    }
    transfer_dir(git_dir, "giden").join(format!("{}.pack", hex(&h.finalize().as_bytes()[..16])))
}

/// Gönderilecek pack'i hazırlar. Aynı (hedef, karşının commit'leri) için daha önce hazırlanmışsa onu kullanır:
/// yarıda kalan aktarım ancak böyle aynı baytlarla devam edebilir.
pub async fn prepare_offer(git_dir: PathBuf, have: &[Oid], want: Option<Oid>) -> Result<Offer> {
    let Some(want) = want else { return Ok(Offer { id: [0; 32], len: 0, chunks: vec![], file: None }) };
    let have = have.to_vec();
    tokio::task::spawn_blocking(move || -> Result<Offer> {
        let file = offer_path(&git_dir, &have, want);
        let dir = file.parent().unwrap().to_path_buf();
        let key = file.file_stem().unwrap().to_string_lossy().into_owned();
        std::fs::create_dir_all(&dir)?;
        sweep(&dir);
        if !file.exists() {
            // Geçici klasörde yaz, bitince yerine taşı: yarım yazılmış bir dosya önbellek sanılmasın.
            let tmp = dir.join(format!("{key}.yapiliyor-{:08x}", rand::random::<u32>()));
            std::fs::create_dir_all(&tmp)?;
            let made = write_pack_at(&git_dir, &have, want, &tmp);
            let moved = made.and_then(|p| std::fs::rename(&p, &file).map_err(Into::into));
            let _ = std::fs::remove_dir_all(&tmp);
            moved?;
        } else {
            // Kullanıldıkça tazelensin, temizlikte silinmesin.
            let _ = std::fs::File::options().append(true).open(&file).and_then(|f| f.set_modified(SystemTime::now()));
        }
        let (len, chunks) = chunk_hashes(&file)?;
        let id = *blake3::hash(&chunks.concat()).as_bytes();
        Ok(Offer { id, len, chunks, file: Some(file) })
    })
    .await
    .map_err(|e| anyhow::anyhow!("pack hazırlama durdu: {e}"))?
}

/// Alan taraf: yarım dosyayı bulur, içindeki parçaları teklifin özetleriyle karşılaştırır, sadece baştan
/// art arda doğru olanları tutar (gerisini keser). Kaç parçanın sağlam olduğunu döner.
fn open_partial(git_dir: &Path, offer_id: &[u8; 32], hashes: &[[u8; 32]]) -> Result<(PathBuf, u32, Use)> {
    let dir = transfer_dir(git_dir, "gelen");
    std::fs::create_dir_all(&dir)?;
    sweep(&dir);
    let path = dir.join(format!("{}.part", hex(&offer_id[..16])));
    let (u, others) = Use::take(&path);
    if others > 0 {
        // Aynı pack'i şu an başka bir oturum alıyor; ona karışmayalım, ayrı bir dosyaya baştan alalım.
        drop(u);
        let alt = dir.join(format!("{}-{:08x}.part", hex(&offer_id[..16]), rand::random::<u32>()));
        let (u, _) = Use::take(&alt);
        return Ok((alt, 0, u));
    }
    if !path.exists() {
        return Ok((path, 0, u));
    }
    let mut f = std::fs::File::options().read(true).write(true).open(&path)?;
    let mut buf = vec![0u8; PACK_CHUNK];
    let mut good = 0u32;
    for want in hashes {
        let n = read_full(&mut f, &mut buf)?;
        if n == 0 || blake3::hash(&buf[..n]).as_bytes() != want {
            break;
        }
        good += 1;
        if n < PACK_CHUNK {
            break;
        }
    }
    let keep = (good as u64 * PACK_CHUNK as u64).min(f.metadata()?.len());
    f.set_len(keep)?;
    let _ = f.set_modified(SystemTime::now());
    Ok((path, good, u))
}

/// İki taraf aynı anda teklif eder, aynı anda "şu kadarı bende" der, sonra aynı anda gönderip alır.
/// (Sırayla yapılırsa büyük özet listelerinde iki taraf da birbirinin okumasını bekleyip kilitlenebilir.)
pub async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    git_dir: PathBuf,
    have: &[Oid],
    want: Option<Oid>,
    progress: Option<ProgressFn>,
) -> Result<()> {
    let c = Counters::default();
    // Hazır pack'i biz kullanırken başka oturum silmesin (hazırlamadan önce sahiplen).
    let out_use = want.map(|w| Use::take(&offer_path(&git_dir, have, w)).0);
    let out = prepare_offer(git_dir.clone(), have, want).await.context("pack hazırlama")?;
    let (mut rd, mut wr) = tokio::io::split(&mut *stream);

    // 1) Teklifler
    let mine = Msg::PackOffer { id: out.id, len: out.len, chunks: out.chunks.clone() };
    let (_, theirs) = tokio::try_join!(send(&mut wr, &mine), async {
        tokio::time::timeout(OFFER_WAIT, recv(&mut rd)).await.map_err(|_| anyhow::anyhow!("karşı taraf yanıt vermiyor"))?
    })?;
    let Msg::PackOffer { id, len, chunks } = theirs else { anyhow::bail!("beklenmeyen mesaj: {theirs:?}") };
    let expected_chunks = len.div_ceil(PACK_CHUNK as u64);
    if chunks.len() as u64 != expected_chunks {
        anyhow::bail!("bozuk teklif: {} parça bekleniyordu, {} geldi", expected_chunks, chunks.len());
    }

    // 2) Kim nereden devam edecek
    let (part, have_chunks, part_use) = if len > 0 {
        let gd = git_dir.clone();
        let hs = chunks.clone();
        let (p, n, u) = tokio::task::spawn_blocking(move || open_partial(&gd, &id, &hs))
            .await
            .map_err(|e| anyhow::anyhow!("yarım dosya okunamadı: {e}"))??;
        (Some(p), n, Some(u))
    } else {
        (None, 0, None)
    };
    let resume = Msg::PackResume { from: have_chunks };
    let (_, their) = tokio::try_join!(send(&mut wr, &resume), recv(&mut rd))?;
    let Msg::PackResume { from } = their else { anyhow::bail!("beklenmeyen mesaj: {their:?}") };
    if from as usize > out.chunks.len() {
        anyhow::bail!("karşı taraf olmayan bir parçadan devam etmek istedi");
    }

    // 3) Aynı anda gönder ve al
    let resumed_at = (have_chunks as u64 * PACK_CHUNK as u64).min(len);
    c.to_send.store(out.len, Relaxed);
    c.sent.store((from as u64 * PACK_CHUNK as u64).min(out.len), Relaxed);
    c.to_receive.store(len, Relaxed);
    c.received.store(resumed_at, Relaxed);
    c.report(&progress);
    tokio::try_join!(
        async { send_from(&mut wr, &out, from, &c, &progress).await.context("pack gönderme") },
        async {
            match &part {
                Some(p) => recv_into(&mut rd, p, &chunks, have_chunks, len, &c, &progress).await.context("pack alma"),
                None => Ok(()),
            }
        },
    )?;

    // 4) Tamamlanan pack depoya; artıklar silinir.
    if let Some(p) = part {
        ingest_path(git_dir, p.clone()).await.context("pack kaydetme")?;
        let _ = tokio::fs::remove_file(&p).await;
    }
    drop(part_use);
    // İki taraf da işini bitirdi: hazır pack'e artık gerek yok, diskte yer kaplamasın.
    // Aynı pack'i başka bir oturum hâlâ gönderiyorsa silmeyi o yapar.
    if let (Some(f), Some(u)) = (&out.file, out_use) {
        if u.last() {
            let _ = tokio::fs::remove_file(f).await;
        }
    }
    Ok(())
}

async fn send_from<W: AsyncWrite + Unpin>(w: &mut W, out: &Offer, from: u32, c: &Counters, progress: &Option<ProgressFn>) -> Result<()> {
    let Some(path) = &out.file else { return Ok(()) };
    if from as usize >= out.chunks.len() {
        return Ok(());
    }
    let mut f = tokio::fs::File::open(path).await?;
    let mut pos = from as u64 * PACK_CHUNK as u64;
    f.seek(std::io::SeekFrom::Start(pos)).await?;
    for i in from as usize..out.chunks.len() {
        let n = (out.len - pos).min(PACK_CHUNK as u64) as usize;
        let mut buf = vec![0u8; n];
        f.read_exact(&mut buf).await?;
        // Dosya diskte bozulduysa (ya da biri dokunduysa) yanlış veri göndermeyelim.
        if blake3::hash(&buf).as_bytes() != &out.chunks[i] {
            let _ = tokio::fs::remove_file(path).await;
            anyhow::bail!("hazır pack diskte değişmiş, yeniden hazırlanacak");
        }
        pos += n as u64;
        send(w, &Msg::PackChunk { data: buf, last: i + 1 == out.chunks.len() }).await?;
        c.sent.store(pos, Relaxed);
        c.report(progress);
    }
    Ok(())
}

async fn recv_into<R: AsyncRead + Unpin>(
    r: &mut R,
    path: &Path,
    hashes: &[[u8; 32]],
    from: u32,
    len: u64,
    c: &Counters,
    progress: &Option<ProgressFn>,
) -> Result<()> {
    let mut f = tokio::fs::File::options().create(true).append(true).open(path).await?;
    let mut got = (from as u64 * PACK_CHUNK as u64).min(len);
    for (i, want) in hashes.iter().enumerate().skip(from as usize) {
        let msg = tokio::time::timeout(CHUNK_STALL, recv(r))
            .await
            .map_err(|_| anyhow::anyhow!("aktarım durdu: {} sn'dir veri gelmiyor", CHUNK_STALL.as_secs()))??;
        let Msg::PackChunk { data, .. } = msg else { anyhow::bail!("beklenmeyen mesaj: {msg:?}") };
        let expect = (len - got).min(PACK_CHUNK as u64) as usize;
        if data.len() != expect || blake3::hash(&data).as_bytes() != want {
            anyhow::bail!("{}. parça doğrulanamadı, yeniden istenecek", i + 1);
        }
        f.write_all(&data).await?;
        // Her parça diske inmeden "bende var" sayılmasın: elektrik giderse de yarım dosya tutarlı kalır.
        f.flush().await?;
        got += data.len() as u64;
        c.received.store(got, Relaxed);
        c.report(progress);
    }
    f.sync_all().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_keeps_only_verified_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let a = vec![1u8; PACK_CHUNK];
        let b = vec![2u8; PACK_CHUNK];
        let hashes = [*blake3::hash(&a).as_bytes(), *blake3::hash(&b).as_bytes(), [9; 32]];
        let id = [5u8; 32];
        let (p, n, u) = open_partial(dir.path(), &id, &hashes).unwrap();
        assert_eq!(n, 0);
        drop(u);
        // İlk parça doğru, ikincinin yarısı bozuk gelmiş.
        let mut data = a.clone();
        data.extend_from_slice(&b[..1000]);
        data.extend_from_slice(&[7u8; 10]);
        std::fs::write(&p, &data).unwrap();
        let (_, n, u) = open_partial(dir.path(), &id, &hashes).unwrap();
        assert_eq!(n, 1);
        // Aynı anda ikinci bir alıcı eski yarım dosyaya dokunmaz, ayrı dosyaya baştan alır.
        let (p2, n2, _u2) = open_partial(dir.path(), &id, &hashes).unwrap();
        assert_ne!(p2, p);
        assert_eq!(n2, 0);
        drop(u);
        assert_eq!(std::fs::metadata(&p).unwrap().len(), PACK_CHUNK as u64);
    }
}
