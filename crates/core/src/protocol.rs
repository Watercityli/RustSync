use git2::Oid;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

use crate::store::Store;
use crate::Result;
use anyhow::Context;

// OtonomSync döneminden kalma ad: sürümler arası uyum için değiştirilmez.
pub const ALPN: &[u8] = b"otonomsync/1";
/// Tek mesaj üst sınırı. Büyük veriler `PackChunk` parçalarıyla gider.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;
/// Pack parça boyutu.
pub const PACK_CHUNK: usize = 1024 * 1024;
/// İki parça arasında en fazla bu kadar beklenir.
const CHUNK_STALL: std::time::Duration = std::time::Duration::from_secs(180);
/// İlk parça için bekleme (karşı taraf büyük dosyaları sıkıştırıyor olabilir).
const FIRST_CHUNK_WAIT: std::time::Duration = std::time::Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Msg {
    Hello { folder: Uuid, head: Option<[u8; 20]>, wants_sync: bool, node: [u8; 32] },
    LockGranted,
    LockDenied,
    Have { commits: Vec<[u8; 20]> },
    PackChunk { data: Vec<u8>, last: bool },
    NewHead { head: [u8; 20] },
    /// Üye durumu: adı, katıldığı klasörler ve üzerinde çalıştığı (henüz gönderilmemiş) dosyalar.
    Presence { name: String, folders: Vec<Uuid>, working: Vec<(Uuid, Vec<String>)>, addrs: Vec<Vec<u8>>, voice: bool },
    Done,
    Error(String),
    /// Devam edebilen aktarım: göndereceğim pack'in kimliği, boyu ve her 1 MB'lık parçasının blake3 özeti.
    /// Sadece iki taraf da destekliyorsa (Hello'nun arkasındaki yetenek baytı) kullanılır; eski sürümler görmez.
    PackOffer { id: [u8; 32], len: u64, chunks: Vec<[u8; 32]> },
    /// "Bu kadar parçan bende zaten doğrulanmış duruyor, gerisini gönder."
    PackResume { from: u32 },
    /// "Senin HEAD'indeki şu içerikler bende yok, gönder." Sadece iki taraf da CAP_WANT biliyorsa.
    Want { blobs: Vec<[u8; 20]> },
}

pub fn oid_bytes(o: Oid) -> [u8; 20] {
    o.as_bytes().try_into().expect("SHA-1 oid")
}

pub fn to_oid(b: &[u8; 20]) -> Oid {
    Oid::from_bytes(b).expect("20 bayt")
}

pub async fn send<W: AsyncWrite + Unpin>(w: &mut W, m: &Msg) -> Result<()> {
    let body = postcard::to_allocvec(m)?;
    if body.len() > MAX_FRAME {
        anyhow::bail!("mesaj çok büyük: {} bayt", body.len());
    }
    w.write_all(&(body.len() as u32).to_be_bytes()).await?;
    w.write_all(&body).await?;
    w.flush().await?;
    Ok(())
}

pub async fn recv<R: AsyncRead + Unpin>(r: &mut R) -> Result<Msg> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        anyhow::bail!("çerçeve sınırı aşıldı: {len} bayt");
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).await?;
    Ok(postcard::from_bytes(&body)?)
}

/// Hello çerçevesinin arkasına eklenen yetenek imi. Eski sürümler (postcard fazla baytları yok sayar)
/// bunu hiç görmez, yeniler görürse karşının neyi desteklediğini anlar. Böylece eski-yeni karışık
/// ekipler bozulmadan çalışır.
const CAPS_MAGIC: &[u8; 4] = b"RSC1";
/// Kaldığı yerden devam eden, parça özetli aktarım.
pub const CAP_RESUME: u8 = 1;
/// Pack alışverişinden sonra iki taraf, karşının HEAD'inde olup kendisinde olmayan içerikleri ister.
/// (Eski sürüm temizliği yüzünden bir commit elde olup içeriği olmayabilir; birleştirme ya da açma
/// onsuz takılır.)
pub const CAP_WANT: u8 = 2;
/// Bu sürümün desteklediği her şey.
pub const MY_CAPS: u8 = CAP_RESUME | CAP_WANT;
/// Tek istekte en fazla bu kadar nesne (çerçeve sınırının çok altında).
const MAX_WANT: usize = 200_000;

/// `send` gibi, ama çerçevenin sonuna yetenek baytını da ekler (sadece Hello için).
pub async fn send_with_caps<W: AsyncWrite + Unpin>(w: &mut W, m: &Msg, caps: u8) -> Result<()> {
    let mut body = postcard::to_allocvec(m)?;
    body.extend_from_slice(CAPS_MAGIC);
    body.push(caps);
    if body.len() > MAX_FRAME {
        anyhow::bail!("mesaj çok büyük: {} bayt", body.len());
    }
    w.write_all(&(body.len() as u32).to_be_bytes()).await?;
    w.write_all(&body).await?;
    w.flush().await?;
    Ok(())
}

/// `recv` gibi, ama karşının yetenek baytını da döner (eski sürümse 0).
pub async fn recv_with_caps<R: AsyncRead + Unpin>(r: &mut R) -> Result<(Msg, u8)> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        anyhow::bail!("çerçeve sınırı aşıldı: {len} bayt");
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).await?;
    let (m, rest) = postcard::take_from_bytes::<Msg>(&body)?;
    let caps = match rest {
        [a, b, c, d, caps, ..] if [*a, *b, *c, *d] == *CAPS_MAGIC => *caps,
        _ => 0,
    };
    Ok((m, caps))
}

/// Aktarım ilerlemesi (bayt).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Transfer {
    pub sent: u64,
    /// Gönderilecek toplam (0: gönderilecek bir şey yok).
    pub to_send: u64,
    pub received: u64,
    /// Alınacak toplam (0: bilinmiyor ya da alınacak bir şey yok). Eski sürümlerden alırken bilinmez.
    pub to_receive: u64,
}

pub type ProgressFn = std::sync::Arc<dyn Fn(Transfer) + Send + Sync>;

#[derive(Default)]
pub(crate) struct Counters {
    pub(crate) sent: std::sync::atomic::AtomicU64,
    pub(crate) to_send: std::sync::atomic::AtomicU64,
    pub(crate) received: std::sync::atomic::AtomicU64,
    pub(crate) to_receive: std::sync::atomic::AtomicU64,
}

impl Counters {
    pub(crate) fn report(&self, p: &Option<ProgressFn>) {
        use std::sync::atomic::Ordering::Relaxed;
        if let Some(p) = p {
            p(Transfer {
                sent: self.sent.load(Relaxed),
                to_send: self.to_send.load(Relaxed),
                received: self.received.load(Relaxed),
                to_receive: self.to_receive.load(Relaxed),
            });
        }
    }
}

/// Gönderilmeye hazır pack (geçici klasörde). Düşürülünce silinir.
pub struct OutPack {
    dir: Option<std::path::PathBuf>,
    file: Option<std::path::PathBuf>,
}

impl Drop for OutPack {
    fn drop(&mut self) {
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

/// Gelen pack'in geçici dosyası. Düşürülünce silinir.
struct InFile(std::path::PathBuf);

impl InFile {
    fn new() -> Self {
        InFile(std::env::temp_dir().join(format!("rustsync-in-{:016x}.pack", rand::random::<u64>())))
    }
}

impl Drop for InFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `want`'a kadar olan ve karşıda olmayan nesneleri geçici dosyaya pack'ler.
/// Ağır iş (sıkıştırma) ayrı iş parçacığında yapılır; ağ ve arayüz beklemez.
pub async fn prepare_pack(git_dir: std::path::PathBuf, have: &[Oid], want: Option<Oid>) -> Result<OutPack> {
    let Some(want) = want else { return Ok(OutPack { dir: None, file: None }) };
    let dir = std::env::temp_dir().join(format!("rustsync-pack-{:016x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir)?;
    let mut out = OutPack { dir: Some(dir.clone()), file: None };
    let have = have.to_vec();
    let file = tokio::task::spawn_blocking(move || write_pack_at(&git_dir, &have, want, &dir))
        .await
        .map_err(|e| anyhow::anyhow!("pack hazırlama durdu: {e}"))??;
    out.file = Some(file);
    Ok(out)
}

/// Hazır pack'i parça parça gönderir. Gönderilen parça sayısını döner.
pub async fn stream_pack<W: AsyncWrite + Unpin>(w: &mut W, pack: &OutPack) -> Result<usize> {
    stream_pack_counted(w, pack, &Counters::default(), &None).await
}

async fn stream_pack_counted<W: AsyncWrite + Unpin>(
    w: &mut W,
    pack: &OutPack,
    c: &Counters,
    progress: &Option<ProgressFn>,
) -> Result<usize> {
    let Some(path) = &pack.file else {
        send(w, &Msg::PackChunk { data: vec![], last: true }).await?;
        return Ok(0);
    };
    let mut f = tokio::fs::File::open(path).await?;
    let len = f.metadata().await?.len() as usize;
    c.to_send.store(len as u64, std::sync::atomic::Ordering::Relaxed);
    let mut sent = 0usize;
    let mut chunks = 0usize;
    loop {
        let n = (len - sent).min(PACK_CHUNK);
        let mut buf = vec![0u8; n];
        f.read_exact(&mut buf).await?;
        sent += n;
        chunks += 1;
        let last = sent >= len;
        send(w, &Msg::PackChunk { data: buf, last }).await?;
        c.sent.store(sent as u64, std::sync::atomic::Ordering::Relaxed);
        c.report(progress);
        if last {
            return Ok(chunks);
        }
    }
}

/// `want`'a kadar olan ve karşıda olmayan nesneleri parça parça gönderir.
pub async fn send_pack<W: AsyncWrite + Unpin>(w: &mut W, store: &mut Store, have: &[Oid], want: Option<Oid>) -> Result<usize> {
    let pack = prepare_pack(store.repo.path().to_path_buf(), have, want).await?;
    stream_pack(w, &pack).await
}

pub async fn recv_pack<R: AsyncRead + Unpin>(r: &mut R, store: &mut Store) -> Result<()> {
    let first = recv(r).await?;
    recv_pack_from(r, store, first).await
}

/// İlk parçası zaten okunmuş bir pack akışını alır ve depoya yazar.
pub async fn recv_pack_from<R: AsyncRead + Unpin>(r: &mut R, store: &mut Store, first: Msg) -> Result<()> {
    // Parçalar önce geçici dosyaya; sonra tek seferde depoya (bellek sınırlı, git nesneleri await'te tutulmaz).
    let tmp = InFile::new();
    if chunks_to_file(r, &tmp.0, first).await? > 0 {
        ingest_file(store.repo.path().to_path_buf(), &tmp).await?;
    }
    Ok(())
}

pub(crate) async fn ingest_path(git_dir: std::path::PathBuf, path: std::path::PathBuf) -> Result<()> {
    tokio::task::spawn_blocking(move || ingest_pack_at(&git2::Repository::open(&git_dir)?, &path))
        .await
        .map_err(|e| anyhow::anyhow!("pack kaydetme durdu: {e}"))?
}

async fn ingest_file(git_dir: std::path::PathBuf, tmp: &InFile) -> Result<()> {
    let path = tmp.0.clone();
    tokio::task::spawn_blocking(move || ingest_pack_at(&git2::Repository::open(&git_dir)?, &path))
        .await
        .map_err(|e| anyhow::anyhow!("pack kaydetme durdu: {e}"))?
}

/// Karşının HEAD'inde olup bu depoda bulunmayan içerikler. Karşının HEAD commit'i elde yoksa bilinemez (boş).
pub(crate) fn missing_for(repo: &git2::Repository, mine: Option<Oid>, theirs: Option<Oid>) -> Result<Vec<Oid>> {
    let Some(theirs) = theirs else { return Ok(vec![]) };
    let Ok(tc) = repo.find_commit(theirs) else { return Ok(vec![]) };
    let theirs_tree = tc.tree()?;
    let mine_tree = match mine.map(|m| repo.find_commit(m).and_then(|c| c.tree())) {
        Some(Ok(t)) => Some(t),
        _ => None,
    };
    let odb = repo.odb()?;
    let diff = repo.diff_tree_to_tree(mine_tree.as_ref(), Some(&theirs_tree), None)?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for d in diff.deltas() {
        let nf = d.new_file();
        let id = nf.id();
        if id.is_zero() || nf.mode() == git2::FileMode::Commit || !seen.insert(id) {
            continue;
        }
        if !odb.exists(id) {
            out.push(id);
            if out.len() >= MAX_WANT {
                break;
            }
        }
    }
    Ok(out)
}

/// İstenen nesnelerin (elde olanların) pack'i.
async fn prepare_blobs_pack(git_dir: std::path::PathBuf, ids: Vec<Oid>) -> Result<OutPack> {
    if ids.is_empty() {
        return Ok(OutPack { dir: None, file: None });
    }
    let dir = std::env::temp_dir().join(format!("rustsync-want-{:016x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir)?;
    let mut out = OutPack { dir: Some(dir.clone()), file: None };
    let file = tokio::task::spawn_blocking(move || -> Result<Option<std::path::PathBuf>> {
        let repo = git2::Repository::open(&git_dir)?;
        let odb = repo.odb()?;
        let mut pb = repo.packbuilder()?;
        pb.set_threads(0);
        let mut any = false;
        for id in ids {
            if odb.read_header(id).is_ok_and(|(_, k)| k == git2::ObjectType::Blob) {
                pb.insert_object(id, None)?;
                any = true;
            }
        }
        if !any {
            return Ok(None);
        }
        pb.write(&dir, 0o644)?;
        Ok(std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "pack")))
    })
    .await
    .map_err(|e| anyhow::anyhow!("istenen içerik hazırlama durdu: {e}"))??;
    out.file = file;
    Ok(out)
}

/// Pack'lerden sonra: iki taraf da karşının HEAD'inde olup kendisinde olmayan içerikleri ister ve
/// karşının istediklerini gönderir. Böylece birleştirme ve açma, budanmış eski içerik yüzünden takılmaz.
pub async fn exchange_wanted<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    store: &mut Store,
    mine: Option<Oid>,
    theirs: Option<Oid>,
) -> Result<usize> {
    let git_dir = store.repo.path().to_path_buf();
    let want = {
        let g = git_dir.clone();
        tokio::task::spawn_blocking(move || missing_for(&git2::Repository::open(&g)?, mine, theirs))
            .await
            .map_err(|e| anyhow::anyhow!("eksik içerik arama durdu: {e}"))??
    };
    let asked = want.len();
    // İstekler aynı anda gider ve gelir (iki taraf da büyük liste yazarken kilitlenmesin).
    let peer_wants: Vec<Oid> = {
        let (mut rd, mut wr) = tokio::io::split(&mut *stream);
        let msg = Msg::Want { blobs: want.iter().copied().map(oid_bytes).collect() };
        let (_, got) = tokio::try_join!(send(&mut wr, &msg), recv(&mut rd))?;
        match got {
            Msg::Want { blobs } => blobs.iter().take(MAX_WANT).map(to_oid).collect(),
            m => anyhow::bail!("beklenmeyen mesaj: {m:?}"),
        }
    };
    let out = prepare_blobs_pack(git_dir.clone(), peer_wants).await.context("istenen içerik hazırlama")?;
    let tmp = InFile::new();
    let got = {
        let (mut rd, mut wr) = tokio::io::split(&mut *stream);
        let (_, got) = tokio::try_join!(
            async { stream_pack(&mut wr, &out).await.context("istenen içerik gönderme") },
            async {
                let first = tokio::time::timeout(FIRST_CHUNK_WAIT, recv(&mut rd))
                    .await
                    .map_err(|_| anyhow::anyhow!("karşı taraf yanıt vermiyor"))??;
                chunks_to_file(&mut rd, &tmp.0, first).await.context("istenen içerik alma")
            },
        )?;
        got
    };
    drop(out);
    if got > 0 {
        ingest_file(git_dir, &tmp).await.context("istenen içerik kaydetme")?;
    }
    Ok(asked)
}

/// İki taraf aynı anda gönderip alır. Sırayla yapılırsa (önce gönder, sonra al) iki taraf da büyük
/// pack gönderirken akış pencereleri dolar ve ikisi de karşının okumasını bekleyip kilitlenir.
pub async fn exchange_packs<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    store: &mut Store,
    have: &[Oid],
    want: Option<Oid>,
    progress: Option<ProgressFn>,
) -> Result<()> {
    let counters = Counters::default();
    let git_dir = store.repo.path().to_path_buf();
    let out = prepare_pack(git_dir.clone(), have, want).await.context("pack hazırlama")?;
    let tmp = InFile::new();
    let got = {
        let (mut rd, mut wr) = tokio::io::split(&mut *stream);
        let (_, got) = tokio::try_join!(
            async { stream_pack_counted(&mut wr, &out, &counters, &progress).await.context("pack gönderme") },
            async {
                // Karşı taraf büyük bir pack'i hazırlıyor olabilir: ilk parça için daha uzun beklenir.
                let first = tokio::time::timeout(FIRST_CHUNK_WAIT, recv(&mut rd))
                    .await
                    .map_err(|_| anyhow::anyhow!("karşı taraf yanıt vermiyor"))??;
                chunks_to_file_counted(&mut rd, &tmp.0, first, &counters, &progress).await.context("pack alma")
            },
        )?;
        got
    };
    drop(out);
    if got > 0 {
        ingest_file(git_dir, &tmp).await.context("pack kaydetme")?;
    }
    Ok(())
}

async fn chunks_to_file<R: AsyncRead + Unpin>(r: &mut R, path: &std::path::Path, first: Msg) -> Result<usize> {
    chunks_to_file_counted(r, path, first, &Counters::default(), &None).await
}

async fn chunks_to_file_counted<R: AsyncRead + Unpin>(
    r: &mut R,
    path: &std::path::Path,
    first: Msg,
    c: &Counters,
    progress: &Option<ProgressFn>,
) -> Result<usize> {
    let mut f = tokio::fs::File::create(path).await?;
    let mut total = 0usize;
    let mut msg = first;
    loop {
        let Msg::PackChunk { data, last } = msg else { anyhow::bail!("beklenmeyen mesaj: {msg:?}") };
        total += data.len();
        tokio::io::AsyncWriteExt::write_all(&mut f, &data).await?;
        c.received.store(total as u64, std::sync::atomic::Ordering::Relaxed);
        if !data.is_empty() {
            c.report(progress);
        }
        if last {
            break;
        }
        // Parçalar arasında uzun sessizlik: bağlantı fiilen kopmuş, oturumu bitir (sonra yeniden denenir).
        msg = tokio::time::timeout(CHUNK_STALL, recv(r))
            .await
            .map_err(|_| anyhow::anyhow!("aktarım durdu: {} sn'dir veri gelmiyor", CHUNK_STALL.as_secs()))??;
    }
    tokio::io::AsyncWriteExt::flush(&mut f).await?;
    Ok(total)
}

pub(crate) fn write_pack_at(git_dir: &std::path::Path, have: &[Oid], want: Oid, dir: &std::path::Path) -> Result<std::path::PathBuf> {
    let repo = git2::Repository::open(git_dir)?;
    let mut walk = repo.revwalk()?;
    walk.push(want)?;
    for h in have {
        if repo.find_commit(*h).is_ok() {
            walk.hide(*h)?;
        }
    }
    let mut pb = repo.packbuilder()?;
    pb.set_threads(0);
    insert_available(&repo, &mut pb, walk, have, want).context("pack yürüyüşü")?;
    pb.write(dir, 0o644).context("pack dosyası yazma")?;
    std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "pack"))
        .ok_or_else(|| anyhow::anyhow!("pack dosyası oluşmadı"))
}

/// `insert_walk` gibi, ama saklama sınırıyla budanmış (deposunda olmayan) içerikleri atlar.
/// Karşının zaten sahip olduğu commit'lerde AYNI YOLDA duran nesneler gönderilmez: değişmemiş dosya karşıda ya
/// vardır (karşı da değiştirmediyse, HEAD'inde durur) ya da gerekmez (karşı değiştirdiyse onun hâli kazanır).
/// Farklı yolda aynı içerik (kopya, eski hâle dönüş) her zaman gönderilir; karşı onu budamış olabilir.
fn insert_available(repo: &git2::Repository, pb: &mut git2::PackBuilder<'_>, walk: git2::Revwalk<'_>, have: &[Oid], want: Oid) -> Result<()> {
    use std::collections::HashSet;
    let odb = repo.odb()?;
    let commits: Vec<Oid> = walk.collect::<std::result::Result<_, _>>()?;
    let sending: HashSet<Oid> = commits.iter().copied().collect();
    let newest_common: Option<Oid> = have.iter().copied().find(|h| repo.find_commit(*h).is_ok());
    let mut boundary: Vec<Oid> = newest_common.into_iter().collect();
    for c in &commits {
        for p in repo.find_commit(*c)?.parent_ids() {
            if !sending.contains(&p) {
                boundary.push(p);
            }
        }
    }
    boundary.sort();
    boundary.dedup();
    // (yol, nesne) çiftleri; ağaçlar için yol klasör yolu.
    let mut known: HashSet<(String, Oid)> = HashSet::new();
    for b in boundary {
        let Ok(tree) = repo.find_commit(b).and_then(|c| c.tree()) else { continue };
        if !known.insert((String::new(), tree.id())) {
            continue;
        }
        tree_pairs(&tree, &mut known);
    }
    // Uç commit (karşının birleştireceği ya da açacağı hâl) daha sıkı: içeriği sadece karşının en yeni ortak
    // commit'inde AYNI YOLDA duruyorsa atlanır. Eski bir ortak commit'te durması yetmez; karşı o dosyayı
    // sonra değiştirip eski içeriği budamış olabilir, o zaman birleştirmede ya da açarken eksik kalır.
    let mut tip_known: HashSet<(String, Oid)> = HashSet::new();
    if let Some(Ok(tree)) = newest_common.map(|c| repo.find_commit(c).and_then(|c| c.tree())) {
        tip_known.insert((String::new(), tree.id()));
        tree_pairs(&tree, &mut tip_known);
    }
    let mut added: HashSet<Oid> = HashSet::new();
    let mut visited: HashSet<(String, Oid)> = HashSet::new();
    // Uç önce: onun nesneleri sıkı kuralla eklenir, sonra kalan commit'ler gevşek kuralla.
    let mut order = commits;
    if let Some(i) = order.iter().position(|c| *c == want) {
        let tip = order.remove(i);
        order.insert(0, tip);
    }
    for c in order {
        let known = if c == want { &tip_known } else { &known };
        pb.insert_object(c, None)?;
        let root = repo.find_commit(c)?.tree_id();
        let mut stack = vec![(String::new(), root)];
        while let Some((dir, t)) = stack.pop() {
            if known.contains(&(dir.clone(), t)) || !visited.insert((dir.clone(), t)) {
                continue;
            }
            if added.insert(t) {
                pb.insert_object(t, None)?;
            }
            let tree = repo.find_tree(t)?;
            for e in tree.iter() {
                let id = e.id();
                let path = format!("{dir}{}", e.name().unwrap_or(""));
                match e.kind() {
                    Some(git2::ObjectType::Tree) => stack.push((format!("{path}/"), id)),
                    Some(git2::ObjectType::Blob) => {
                        if !known.contains(&(path, id)) && added.insert(id) && odb.exists(id) {
                            pb.insert_object(id, None)?;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// Ağaçtaki her (yol, nesne) çifti; klasörler "ad/" biçiminde (gezinmedeki anahtarla aynı).
fn tree_pairs(tree: &git2::Tree<'_>, out: &mut std::collections::HashSet<(String, Oid)>) {
    let _ = tree.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
        let slash = if e.kind() == Some(git2::ObjectType::Tree) { "/" } else { "" };
        let path = format!("{dir}{}{slash}", e.name().unwrap_or(""));
        if out.insert((path, e.id())) { git2::TreeWalkResult::Ok } else { git2::TreeWalkResult::Skip }
    });
}

fn ingest_pack_at(repo: &git2::Repository, path: &std::path::Path) -> Result<()> {
    // Pack dosyasının adı içeriğinin özeti (son 20 bayt). Aynı pack zaten varsa yeniden yazma:
    // Windows'ta var olan dosyanın üzerine yeniden adlandırma başarısız olur.
    if pack_already_present(repo, path) {
        return Ok(());
    }
    let odb = repo.odb()?;
    let mut w = odb.packwriter().context("packwriter açma")?;
    let mut f = std::fs::File::open(path).context("gelen pack açma")?;
    std::io::copy(&mut f, &mut w).context("pack kopyalama")?;
    if let Err(e) = w.commit() {
        // Başka bir oturum aynı pack'i az önce yazmış olabilir.
        if pack_already_present(repo, path) {
            return Ok(());
        }
        return Err(anyhow::Error::from(e).context("pack kaydetme"));
    }
    Ok(())
}

fn pack_already_present(repo: &git2::Repository, pack: &std::path::Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(pack) else { return false };
    let mut trailer = [0u8; 20];
    if f.seek(SeekFrom::End(-20)).is_err() || f.read_exact(&mut trailer).is_err() {
        return false;
    }
    let name = format!("pack-{}", data_encoding::HEXLOWER.encode(&trailer));
    let dir = repo.path().join("objects").join("pack");
    dir.join(format!("{name}.pack")).exists() && dir.join(format!("{name}.idx")).exists()
}

impl Store {
    /// Pack'i `dir` içine yazar, `.pack` dosyasının yolunu döner.
    pub fn write_pack_file(&self, have: &[Oid], want: Oid, dir: &std::path::Path) -> Result<std::path::PathBuf> {
        write_pack_at(self.repo.path(), have, want, dir)
    }

    /// `want`'a kadar olan, `have`'de (ve atalarında) olmayan nesnelerin pack'i.
    pub fn build_pack(&self, have: &[Oid], want: Oid) -> Result<Vec<u8>> {
        let mut walk = self.repo.revwalk()?;
        walk.push(want)?;
        for h in have {
            if self.repo.find_commit(*h).is_ok() {
                walk.hide(*h)?;
            }
        }
        let mut pb = self.repo.packbuilder()?;
        pb.insert_walk(&mut walk)?;
        let mut buf = git2::Buf::new();
        pb.write_buf(&mut buf)?;
        Ok(buf.to_vec())
    }

    pub fn ingest_pack_file(&self, path: &std::path::Path) -> Result<()> {
        ingest_pack_at(&self.repo, path)
    }

    pub fn ingest_pack(&self, data: &[u8]) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let odb = self.repo.odb()?;
        let mut w = odb.packwriter()?;
        std::io::Write::write_all(&mut w, data)?;
        w.commit()?;
        Ok(())
    }

    /// `tip`'ten geriye en fazla `limit` commit.
    pub fn ancestry(&self, tip: Oid, limit: usize) -> Result<Vec<Oid>> {
        let mut walk = self.repo.revwalk()?;
        walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
        walk.push(tip)?;
        Ok(walk.take(limit).collect::<std::result::Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Msg> {
        vec![
            Msg::Hello { folder: uuid::Uuid::nil(), head: Some([1; 20]), wants_sync: true, node: [2; 32] },
            Msg::Hello { folder: uuid::Uuid::nil(), head: None, wants_sync: false, node: [0; 32] },
            Msg::LockGranted,
            Msg::LockDenied,
            Msg::Have { commits: vec![[3; 20], [4; 20]] },
            Msg::PackChunk { data: vec![9; 1000], last: false },
            Msg::NewHead { head: [5; 20] },
            Msg::Presence { name: "Toprak".into(), folders: vec![uuid::Uuid::nil()], working: vec![(uuid::Uuid::nil(), vec!["a.rs".into()])], addrs: vec![vec![1, 2]], voice: true },
            Msg::Done,
            Msg::Error("x".into()),
            Msg::PackOffer { id: [7; 32], len: 3 << 20, chunks: vec![[1; 32], [2; 32], [3; 32]] },
            Msg::PackResume { from: 2 },
            Msg::Want { blobs: vec![[7; 20], [8; 20]] },
        ]
    }

    #[tokio::test]
    async fn roundtrip_all_variants() {
        let (mut a, mut b) = tokio::io::duplex(1 << 16);
        let msgs = all();
        let sent = msgs.clone();
        let w = tokio::spawn(async move {
            for m in &sent {
                send(&mut a, m).await.unwrap();
            }
        });
        for m in msgs {
            assert_eq!(recv(&mut b).await.unwrap(), m);
        }
        w.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_oversized_frame() {
        use tokio::io::AsyncWriteExt;
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&(MAX_FRAME as u32 + 1).to_be_bytes()).await.unwrap();
        assert!(recv(&mut b).await.is_err());
    }
}
