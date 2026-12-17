use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use git2::Oid;
use rand::Rng;

use crate::store::{git_path, Store};
use crate::Result;

/// Kilitli dosya için bekleme dizisi (ms).
pub const LOCK_BACKOFF_MS: [u64; 5] = [100, 200, 400, 800, 1600];
const SELF_WRITE_TTL: Duration = Duration::from_secs(5);

type Stat = Option<(u64, i128)>;

/// Senkron başında dokunulacak dosyaların durum fotoğrafı (yoksa `None`).
#[derive(Debug, Clone, Default)]
pub struct Snapshot(pub HashMap<PathBuf, Stat>);

fn stat(path: &Path) -> Stat {
    let m = std::fs::symlink_metadata(path).ok()?;
    if !m.is_file() {
        return None;
    }
    let mt = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    Some((m.len(), mt))
}

pub fn snapshot(root: &Path, paths: &[PathBuf]) -> Result<Snapshot> {
    Ok(Snapshot(paths.iter().map(|p| (p.clone(), stat(&root.join(p)))).collect()))
}

impl Snapshot {
    fn unchanged(&self, root: &Path, rel: &Path) -> bool {
        match self.0.get(rel) {
            Some(s) => *s == stat(&root.join(rel)),
            // Snapshot'ta olmayan yol: sadece hâlâ yoksa güvenli.
            None => stat(&root.join(rel)).is_none(),
        }
    }
}

/// Uygulamanın kendi yazdığı dosyalar; izleyici bunların olaylarını yok sayar.
#[derive(Debug, Default)]
pub struct SelfWrites(Mutex<SwInner>);

#[derive(Debug, Default)]
pub struct SwInner {
    map: HashMap<PathBuf, ([u8; 32], Instant)>,
    /// Bu boyuta ulaşınca süresi dolanlar temizlenir; temizlikten sonra iki katına çıkar (amortize O(1)).
    prune_at: usize,
}

/// Yolu ayırıcıdan bağımsız tek biçime getirir (Windows izleyicisi `\`, git `/` kullanır).
fn key(path: &Path) -> PathBuf {
    PathBuf::from(git_path(path))
}

impl SelfWrites {
    pub fn record(&self, path: &Path, hash: [u8; 32]) {
        let path = &key(path);
        let mut g = self.0.lock().unwrap();
        let now = Instant::now();
        if g.map.len() >= g.prune_at.max(64) {
            g.map.retain(|_, (_, t)| now.duration_since(*t) < SELF_WRITE_TTL);
            g.prune_at = (g.map.len() * 2).max(64);
        }
        g.map.insert(path.to_path_buf(), (hash, now));
    }

    pub fn record_delete(&self, path: &Path) {
        self.record(path, [0u8; 32]);
    }

    /// Bu yol için yakın zamanda kayıt var mı (hash hesaplamadan önce ucuz kontrol).
    pub fn contains(&self, path: &Path) -> bool {
        matches!(self.0.lock().unwrap().map.get(&key(path)), Some((_, t)) if t.elapsed() < SELF_WRITE_TTL)
    }

    pub fn is_self(&self, path: &Path, current_hash: &[u8; 32]) -> bool {
        let m = self.0.lock().unwrap();
        matches!(m.map.get(&key(path)), Some((h, t)) if h == current_hash && t.elapsed() < SELF_WRITE_TTL)
    }

    /// Dosya artık yoksa ve silme bizdense.
    pub fn is_self_delete(&self, path: &Path) -> bool {
        self.is_self(path, &[0u8; 32])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyResult {
    Done,
    /// Kullanıcı senkron sırasında bu dosyayı değiştirdi; hiçbir şey ezilmedi.
    Aborted { changed: PathBuf },
    /// Kilitli olduğu için yazılamayan dosyalar.
    Pending(Vec<PathBuf>),
}

fn is_lock_error(e: &std::io::Error) -> bool {
    // ERROR_SHARING_VIOLATION = 32, ERROR_LOCK_VIOLATION = 33, ERROR_ACCESS_DENIED = 5 (açık dosyayı değiştirirken)
    cfg!(windows) && matches!(e.raw_os_error(), Some(32) | Some(33) | Some(5))
}

fn with_lock_retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<Option<T>> {
    for (i, ms) in std::iter::once(0).chain(LOCK_BACKOFF_MS).enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(ms));
        }
        match f() {
            Ok(v) => return Ok(Some(v)),
            Err(e) if is_lock_error(&e) => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// Git'te çalıştırılabilir dosyanın modu (normal dosya 0o100644).
pub const EXEC_MODE: u32 = 0o100755;

/// Linux/macOS'ta dosyanın çalıştırılabilir iznini açar ya da kapatır. Betikler senkrondan sonra da
/// `./kur.sh` diye çalışsın diye. Windows'ta böyle bir izin yok, orada hiçbir şey yapmıyoruz.
pub(crate) fn set_exec(path: &Path, exec: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::metadata(path) {
            let mode = m.permissions().mode();
            // Okuyabilen çalıştırabilsin; git de böyle yapıyor (644 ↔ 755).
            let new = if exec { mode | ((mode & 0o444) >> 2) } else { mode & !0o111 };
            if new != mode {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(new));
            }
        }
    }
    #[cfg(not(unix))]
    let _ = (path, exec);
}

fn tmp_name(dir: &Path) -> PathBuf {
    let n: u64 = rand::thread_rng().gen();
    dir.join(format!(".rustsync-tmp-{n:016x}"))
}

/// İçeriği klasörde senkronun görmediği geçici bir dosyaya yazar ve yolunu döner.
/// Yazarken bir şey ters giderse (ör. disk doldu) yarım geçici dosyayı siler; eskiden orada kalıyordu.
/// Disk dolu hatası `DiskFull` olarak döner ki arayüz ne olduğunu düzgün söylesin.
pub(crate) fn write_temp(dir: &Path, data: &[u8]) -> Result<PathBuf> {
    let tmp = tmp_name(dir);
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()
    })();
    match res {
        Ok(()) => Ok(tmp),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            if crate::space::is_full_error(&e) {
                let free = crate::space::free_space(dir).unwrap_or(0);
                return Err(crate::space::DiskFull { need: data.len() as u64, free }.into());
            }
            Err(e.into())
        }
    }
}

fn remove_empty_parents(root: &Path, rel: &Path) {
    let mut cur = rel.parent();
    while let Some(d) = cur {
        if d.as_os_str().is_empty() || std::fs::remove_dir(root.join(d)).is_err() {
            break;
        }
        cur = d.parent();
    }
}

const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
    "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Karşıdan gelen ağaç yolları seçili klasörün dışına ya da kullanıcının `.git`'ine yazamaz.
pub fn validate_path(p: &Path) -> Result<()> {
    let s = p.to_string_lossy();
    let bad = |why: &str| -> Result<()> { anyhow::bail!("güvensiz yol reddedildi ({why}): {s}") };
    if s.contains('\\') || s.contains(':') {
        return bad("ayırıcı/sürücü karakteri");
    }
    for c in p.components() {
        match c {
            std::path::Component::Normal(n) => {
                let n = n.to_string_lossy().to_ascii_lowercase();
                let stem = n.split('.').next().unwrap_or("");
                if n == ".git" || RESERVED.contains(&stem) || n.ends_with('.') || n.ends_with(' ') {
                    return bad("ayrılmış ad");
                }
            }
            _ => return bad("göreli olmayan bileşen"),
        }
    }
    Ok(())
}

/// `from` → `to` farkını çalışma ağacına uygular.
/// Önce silmeler, sonra yazmalar (Windows'ta sadece harf değişen yeniden adlandırma için gerekli).
/// Her dosyadan önce snapshot kontrol edilir; kullanıcının değişikliği asla ezilmez.
/// Kilit yüzünden salt okunur yapılmış bir dosyanın üzerine yazmadan ya da silmeden önce yazılabilir yapar.
/// (Windows salt okunur dosyanın yerine geçmeye ve silmeye izin vermez.) Kilit sonra yeniden uygulanır.
fn make_writable(abs: &Path) {
    if let Ok(m) = std::fs::metadata(abs) {
        let mut p = m.permissions();
        if p.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            p.set_readonly(false);
            let _ = std::fs::set_permissions(abs, p);
        }
    }
}

pub fn apply_tree(
    store: &Store,
    from: Option<Oid>,
    to: Oid,
    snap: &Snapshot,
    self_writes: &SelfWrites,
) -> Result<ApplyResult> {
    let repo = store.repo();
    let root = store.root();
    let old_tree = from.map(|f| repo.find_commit(f).and_then(|c| c.tree())).transpose()?;
    let new_tree = repo.find_commit(to)?.tree()?;
    let diff = repo.diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), None)?;

    let mut deletes = Vec::new();
    let mut writes = Vec::new();
    for d in diff.deltas() {
        match d.status() {
            git2::Delta::Deleted => {
                let p = d.old_file().path().unwrap().to_path_buf();
                // Seçici senkron: bu bilgisayarda indirilmeyen yollara dokunma.
                if !store.is_local_excluded(&p) {
                    deletes.push(p);
                }
            }
            _ => {
                let p = d.new_file().path().unwrap().to_path_buf();
                if !store.is_local_excluded(&p) {
                    writes.push((p, d.new_file().id(), d.new_file().mode() == git2::FileMode::BlobExecutable));
                }
            }
        }
    }

    for p in deletes.iter().chain(writes.iter().map(|(p, ..)| p)) {
        validate_path(p)?;
    }
    // Windows'ta ve macOS'ta (dosya adında büyük/küçük harf farkı yok) sadece harf değişen yeniden adlandırmada
    // silme, yazılacak yolu da "yok" yapar; bu yolların durumu silmeden sonra kendi yaptığımız değişikliktir,
    // kullanıcı değişikliği sayılmaz.
    let deleted_lower: std::collections::HashSet<String> =
        deletes.iter().map(|p| p.to_string_lossy().to_lowercase()).collect();
    let case_twin = |p: &Path| cfg!(any(windows, target_os = "macos")) && deleted_lower.contains(&p.to_string_lossy().to_lowercase());

    // Ön kontrol: hiçbir şeye dokunmadan önce tüm yolları doğrula.
    for p in deletes.iter().chain(writes.iter().map(|(p, ..)| p)) {
        if !snap.unchanged(root, p) {
            return Ok(ApplyResult::Aborted { changed: p.clone() });
        }
    }

    // Disk dolu koruması: yazacaklarımız diske sığmıyorsa hiçbir şeye dokunmadan dur. Yarıda kalırsa klasörde
    // bir kısmı yeni bir kısmı eski dosyalar kalırdı. Boyutları git'ten başlıkla okuyoruz, içeriği açmadan.
    let need: u64 = {
        let odb = repo.odb()?;
        writes.iter().map(|(_, id, _)| odb.read_header(*id).map(|(n, _)| n as u64).unwrap_or(0)).sum()
    };
    crate::space::ensure(root, need)?;

    let mut pending = Vec::new();
    for rel in &deletes {
        if !snap.unchanged(root, rel) {
            return Ok(ApplyResult::Aborted { changed: rel.clone() });
        }
        let abs = root.join(rel);
        self_writes.record_delete(rel);
        let mut changed = false;
        let r = with_lock_retry(|| {
            // Her denemeden hemen önce tekrar kontrol: kilit beklerken kullanıcı kaydetmiş olabilir.
            if !snap.unchanged(root, rel) {
                changed = true;
                return Ok(());
            }
            make_writable(&abs);
            match std::fs::remove_file(&abs) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        })?;
        if changed {
            return Ok(ApplyResult::Aborted { changed: rel.clone() });
        }
        match r {
            Some(()) => remove_empty_parents(root, rel),
            None => pending.push(rel.clone()),
        }
    }

    for (rel, id, exec) in &writes {
        let twin = case_twin(rel);
        if !twin && !snap.unchanged(root, rel) {
            return Ok(ApplyResult::Aborted { changed: rel.clone() });
        }
        // Bu bilgisayarda açık bir veritabanının üzerine yazma: kapanınca yazılır.
        if crate::store::db_in_use(&root.join(Path::new(&git_path(rel)))) {
            pending.push(rel.clone());
            continue;
        }
        let blob = repo.find_blob(*id)?;
        let data = blob.content();
        let abs = root.join(Path::new(&git_path(rel)));
        let dir = abs.parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        let tmp = write_temp(&dir, data)?;
        if *exec {
            set_exec(&tmp, true);
        }
        self_writes.record(rel, blake3::hash(data).into());
        let mut changed = false;
        let r = with_lock_retry(|| {
            if !twin && !snap.unchanged(root, rel) {
                changed = true;
                return Ok(());
            }
            make_writable(&abs);
            std::fs::rename(&tmp, &abs)
        });
        if changed {
            let _ = std::fs::remove_file(&tmp);
            return Ok(ApplyResult::Aborted { changed: rel.clone() });
        }
        match r {
            Ok(Some(())) => {}
            Ok(None) => {
                let _ = std::fs::remove_file(&tmp);
                pending.push(rel.clone());
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.into());
            }
        }
    }

    Ok(if pending.is_empty() { ApplyResult::Done } else { ApplyResult::Pending(pending) })
}
