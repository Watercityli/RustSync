use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use git2::{
    DiffFindOptions, DiffOptions, IndexEntry, ObjectType, Oid, Repository, RepositoryInitOptions,
    Signature, Sort, TreeWalkMode, TreeWalkResult,
};

use crate::ignore::IgnoreMatcher;
use crate::Result;

pub const BRANCH: &str = "refs/heads/main";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed { from: PathBuf },
}

#[derive(Debug, Clone)]
pub struct FileChange {
    pub path: PathBuf,
    pub kind: ChangeKind,
    /// Eklenen/silinen satır sayısı (ikili dosyada `None`).
    pub additions: Option<usize>,
    pub deletions: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub id: Oid,
    pub author: String,
    pub time: i64,
    /// İki taraflı birleştirme. `changed` sadece birleştirmede elle çözülen (iki ebeveynden de farklı) dosyaları içerir.
    pub merge: bool,
    pub changed: Vec<FileChange>,
}

/// Silinmiş bir dosya (silinenler listesi için).
#[derive(Debug, Clone, serde::Serialize)]
pub struct DeletedFile {
    /// Kökten göreli, `/` ile.
    pub path: String,
    /// Silindiği commit; geri getirmek için `restore` bununla çağrılır (silinmeden önceki hâl gelir).
    #[serde(serialize_with = "ser_oid")]
    pub commit: Oid,
    pub by: String,
    pub at: i64,
    pub size: Option<u64>,
    /// İçerik hâlâ depoda mı (saklama sınırıyla budanmışsa geri getirilemez).
    pub available: bool,
}

/// Adla aramada bulunan dosya ya da klasör.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FoundFile {
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
}

/// Tek bir dosyanın bir sürümü (sürüm geçmişi ekranı için).
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileVersion {
    /// Bu sürümün oluştuğu commit.
    #[serde(serialize_with = "ser_oid")]
    pub id: Oid,
    pub author: String,
    pub time: i64,
    /// "added" | "modified" | "deleted"
    pub kind: &'static str,
    /// Bayt; silindiyse ya da içerik budanmışsa yok.
    pub size: Option<u64>,
    /// İçerik hâlâ depoda mı (saklama sınırıyla budanmamış mı). Değilse geri dönülemez.
    pub available: bool,
    pub merge: bool,
}

fn ser_oid<S: serde::Serializer>(o: &Oid, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&o.to_string())
}

/// Okunamadığı için bu turda atlanan dosya (önceki sürümü geçmişte korunur, karşıda silinmez).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: String,
}

/// Kullanıcının klasörünü çalışma ağacı olarak kullanan, git-dir'i başka yerde duran sürüm deposu.
/// Senkronlanan (hariç tutulmayan) dosyaların sayısı ve toplam boyutu. Depo kilidi gerekmez;
/// okunamayan alt klasörler atlanır (bu yalnızca bilgi amaçlı bir sayım).
pub fn content_size(root: &Path, ign: &IgnoreMatcher) -> (u64, u64) {
    let (mut n, mut bytes) = (0u64, 0u64);
    let mut stack = vec![PathBuf::new()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(root.join(&dir)) else { continue };
        for ent in rd.flatten() {
            let rel = dir.join(ent.file_name());
            let Ok(m) = ent.metadata() else { continue };
            if m.is_dir() {
                if !ign.is_ignored(&rel, true) {
                    stack.push(rel);
                }
            } else if m.is_file() && !ign.is_ignored(&rel, false) {
                n += 1;
                bytes += m.len();
            }
        }
    }
    (n, bytes)
}

pub struct Store {
    pub(crate) repo: Repository,
    root: PathBuf,
    skipped: std::cell::RefCell<Vec<Skipped>>,
    /// Seçici senkron: bu bilgisayara yazılmayacak (ve buradan silinmeyecek) yollar.
    local_exclude: std::cell::RefCell<Vec<String>>,
    /// Dosyaları biz yazdık ve kapattık (sohbet eki gibi): "hâlâ yazılıyor olabilir" beklemesi gereksiz.
    written_by_us: std::cell::Cell<bool>,
    /// Bir tarama boyunca index'in yazılma zamanı. Eskiden her dosya için index dosyasına ayrıca bakılıyordu;
    /// yüz binlerce dosyalı klasörde Windows'ta taramaya saniyeler ekliyordu. Tarama içinde index yazılmıyor.
    cutoff: std::cell::Cell<Option<i64>>,
    /// Bu taramada saati yeni olduğu için yeniden okunan dosya oldu mu. Ağaç değişmese de index'i yazıyoruz
    /// ki bir sonraki taramada aynı dosyalar (ör. az önce kaydedilmiş büyük bir video) yine baştan okunmasın.
    restaged: std::cell::Cell<bool>,
}

/// Tek bir dosyanın okunamamasının nedeni; `None` ise hata dosyaya özgü değildir (commit durmalı).
fn unreadable_reason(e: &anyhow::Error) -> Option<String> {
    if let Some(io) = e.downcast_ref::<std::io::Error>() {
        return Some(io_reason(io.raw_os_error(), io.kind(), &io.to_string()));
    }
    if let Some(g) = e.downcast_ref::<git2::Error>() {
        if g.class() == git2::ErrorClass::Os {
            return Some(io_reason(None, std::io::ErrorKind::Other, g.message()));
        }
    }
    None
}

fn io_reason(code: Option<i32>, kind: std::io::ErrorKind, msg: &str) -> String {
    let low = msg.to_lowercase();
    let cloud = matches!(code, Some(358..=404) | Some(426)) || low.contains("bulut") || low.contains("cloud");
    if cloud {
        return "OneDrive (bulut) dosyası bu bilgisayara indirilmemiş ve şu an okunamıyor".into();
    }
    match code {
        Some(32) | Some(33) => return "Başka bir program dosyayı kullanıyor".into(),
        Some(5) => return "Dosyaya erişim izni yok".into(),
        _ => {}
    }
    match kind {
        std::io::ErrorKind::PermissionDenied => "Dosyaya erişim izni yok".into(),
        std::io::ErrorKind::NotFound => "Dosya okunurken taşındı ya da silindi".into(),
        _ => format!("Dosya okunamadı: {msg}"),
    }
}

/// Git yollarını her zaman `/` ile yazar.
pub const DB_IN_USE_REASON: &str = "Veritabanı şu an açık (bir program kullanıyor); program kapanınca gönderilecek";

/// SQLite veritabanı şu an açık mı? Açıkken kopyalanırsa yarım/bozuk bir hâli gider; karşıda da açıkken
/// üzerine yazılırsa oradaki `-wal` günlüğü yeni dosyaya uygulanıp onu bozar.
/// İz: yanında boş olmayan `-wal` ya da bir `-journal` dosyası durur (program kapanınca silinir/boşalır).
pub fn db_in_use(abs: &Path) -> bool {
    let is_db = abs
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "db" | "sqlite" | "sqlite3" | "db3"));
    if !is_db {
        return false;
    }
    let side = |suffix: &str| {
        let mut s = abs.as_os_str().to_owned();
        s.push(suffix);
        std::fs::metadata(PathBuf::from(s)).ok()
    };
    side("-wal").is_some_and(|m| m.len() > 0) || side("-journal").is_some()
}

pub const PRUNED_MESSAGE: &str = "Bu sürümün içeriği saklama sınırı nedeniyle artık tutulmuyor";

/// Budama sonucu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct PruneReport {
    pub removed: usize,
    pub freed_bytes: u64,
}

/// Budamada bu kadar yeni sürümler sınırdan bağımsız korunur (uzun süre çevrimdışı kalmayan
/// üyelerin birleştirmesi ortak atanın içeriğine ihtiyaç duyar).
pub const PRUNE_PROTECT_SECS: i64 = 48 * 3600;

/// Büyük bir dosya en son bu kadar önce değiştiyse hâlâ yazılıyor sayılır.
const STILL_WRITING: std::time::Duration = std::time::Duration::from_secs(3);
pub const WRITING_REASON: &str = "Dosya hâlâ kopyalanıyor ya da yazılıyor; bitince gönderilecek";

/// Geçmişte satır sayısı (+/−) bu boyuta kadar hesaplanır.
const MAX_STATS_BYTES: u64 = 4 * 1024 * 1024;

/// Git yollarını her zaman `/` ile yazar.
pub fn git_path(rel: &Path) -> String {
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

impl Store {
    pub fn open_or_init(git_dir: &Path, work_tree: &Path) -> Result<Store> {
        // Bare olarak açılır ve çalışma ağacı sadece bellekte ayarlanır: kullanıcı klasörüne
        // `.git` dizini ya da gitlink dosyası yazılmaz.
        if !git_dir.join("HEAD").exists() {
            std::fs::create_dir_all(git_dir)?;
            let mut o = RepositoryInitOptions::new();
            o.bare(true).initial_head("main").external_template(false);
            Repository::init_opts(git_dir, &o)?;
        }
        let repo = Repository::open_bare(git_dir)?;
        repo.set_workdir(work_tree, false)?;
        {
            let mut cfg = repo.config()?;
            cfg.set_bool("core.autocrlf", false)?;
            cfg.set_bool("core.ignorecase", true)?;
            cfg.set_bool("core.longpaths", true)?;
            // Büyük dosyalarda fark (delta) aranmaz: pack hazırlamak dakikalar sürmesin.
            // libgit2 bu eşiği (hatayla) `pack.deltaCacheSize` anahtarından okuyor; ikisi de yazılır.
            cfg.set_i64("core.bigFileThreshold", 16 * 1024 * 1024)?;
            cfg.set_i64("pack.deltaCacheSize", 16 * 1024 * 1024)?;
            // Fark arama penceresi en fazla bu kadar bellek yesin; 256 MB'ta orta boy dosyalarla tepe fırlıyordu
            cfg.set_i64("pack.windowMemory", 64 * 1024 * 1024)?;
        }
        Ok(Store { repo, root: work_tree.to_path_buf(), skipped: Default::default(), local_exclude: Default::default(), written_by_us: Default::default(), cutoff: Default::default(), restaged: Default::default() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn repo(&self) -> &Repository {
        &self.repo
    }

    pub fn head(&self) -> Option<Oid> {
        self.repo.refname_to_id(BRANCH).ok()
    }

    /// HEAD'i ilerletir ve index'i yeni ağaçla eşitler (index her zaman HEAD'i yansıtır).
    pub fn set_head(&self, id: Oid) -> Result<()> {
        let tree = self.repo.find_commit(id)?.tree()?;
        let mut index = self.repo.index()?;
        index.read_tree(&tree)?;
        index.write()?;
        self.repo.reference(BRANCH, id, true, "rustsync")?;
        Ok(())
    }

    pub fn signature(author: &str) -> Result<Signature<'static>> {
        let email: String = author.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        Ok(Signature::now(author, &format!("{}@rustsync", if email.is_empty() { "x".into() } else { email }))?)
    }

    /// Stat önbelleğiyle bir dosyayı index'e alır: boyut+mtime aynıysa yeniden hash'lemez.
    fn stage_file(&self, index: &mut git2::Index, rel: &Path, meta: &std::fs::Metadata) -> Result<()> {
        let gp = git_path(rel);
        if let Some(e) = index.get_path(Path::new(&gp), 0) {
            let cut = self.cutoff.get().unwrap_or_else(|| self.racy_cutoff());
            if same_stat(&e, meta, cut) {
                return Ok(());
            }
            self.restaged.set(true);
        }
        self.add_or_skip(index, rel, meta)
    }

    /// Bu turda okunamadığı için atlanan dosyalar.
    pub fn skipped(&self) -> Vec<Skipped> {
        self.skipped.borrow().clone()
    }

    /// Dosyayı ekler; dosyaya özgü bir okuma hatasında (OneDrive'da indirilmemiş, başka programda açık,
    /// izin yok) tüm senkronu durdurmak yerine dosyayı atlar. Index'teki önceki hâli kalır: silinmiş sayılmaz.
    fn add_or_skip(&self, index: &mut git2::Index, rel: &Path, meta: &std::fs::Metadata) -> Result<()> {
        // Büyük dosya şu an kopyalanıyor/yazılıyor olabilir: yarım hâlini kaydetme, biraz sonra yeniden dene.
        let fresh = meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < STILL_WRITING);
        if meta.len() > 16 * 1024 * 1024 && fresh && !self.written_by_us.get() {
            self.skipped.borrow_mut().push(Skipped { path: rel.to_path_buf(), reason: WRITING_REASON.into() });
            return Ok(());
        }
        if db_in_use(&self.root.join(rel)) {
            self.skipped.borrow_mut().push(Skipped { path: rel.to_path_buf(), reason: DB_IN_USE_REASON.into() });
            return Ok(());
        }
        match self.add_raw(index, rel, meta) {
            Ok(()) => Ok(()),
            Err(e) => match unreadable_reason(&e) {
                Some(reason) => {
                    self.skipped.borrow_mut().push(Skipped { path: rel.to_path_buf(), reason });
                    Ok(())
                }
                None => Err(e),
            },
        }
    }

    /// Dosyayı bayt bayt (eol/ident/filtre dönüşümü olmadan) index'e ekler.
    /// `index.add_path` kullanıcının `.gitattributes`'ını uygulayıp içeriği değiştirebilirdi.
    fn add_raw(&self, index: &mut git2::Index, rel: &Path, meta: &std::fs::Metadata) -> Result<()> {
        // Filtresiz (bayt bayt) kayıt. Küçük dosyalar bellekte; büyükler akıtılarak, ama önce zaten
        // kayıtlı mı diye bakılır (Windows'ta var olan nesnenin üzerine akıtarak yazmak hata verir).
        let abs = self.root.join(rel);
        let id = if meta.len() <= 16 * 1024 * 1024 {
            self.repo.blob(&std::fs::read(&abs)?)?
        } else {
            let id = Oid::hash_file(git2::ObjectType::Blob, &abs)?;
            if self.repo.odb()?.exists(id) {
                id
            } else {
                let mut f = std::fs::File::open(&abs)?;
                let mut w = self.repo.blob_writer(None)?;
                std::io::copy(&mut f, &mut w)?;
                // Özetle yazma arasında dosya değişebilir (hâlâ kopyalanıyorsa). Eskiden index'e ilk özet
                // giriyordu; depoda olmayan bir nesneyi gösteren commit karşıya gönderilemiyor ve aktarım
                // patlıyordu. Gerçekten yazılanın kimliğini kullanıyoruz.
                w.commit()?
            }
        };
        let size = meta.len();
        let (secs, nanos) = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| (d.as_secs() as i32, d.subsec_nanos()))
            .unwrap_or((0, 0));
        let t = git2::IndexTime::new(secs, nanos);
        index.add(&IndexEntry {
            ctime: t,
            mtime: t,
            dev: 0,
            ino: 0,
            mode: file_mode(index, rel, meta),
            uid: 0,
            gid: 0,
            file_size: index_size(size),
            id,
            flags: 0,
            flags_extended: 0,
            path: git_path(rel).into_bytes(),
        })?;
        Ok(())
    }

    fn stage_rel(&self, index: &mut git2::Index, rel: &Path, ign: &IgnoreMatcher) -> Result<()> {
        let abs = self.root.join(rel);
        match std::fs::symlink_metadata(&abs) {
            Ok(m) if m.is_dir() => {
                if ign.is_ignored(rel, true) {
                    return Ok(());
                }
                // Dizin: altındaki dosyaları topla, artık olmayanları çıkar.
                let mut present = HashSet::new();
                self.walk(rel, ign, &mut |r, m| {
                    present.insert(git_path(r));
                    self.stage_file(index, r, m)
                })?;
                let prefix = format!("{}/", git_path(rel));
                let stale: Vec<String> = index
                    .iter()
                    .map(|e| String::from_utf8_lossy(&e.path).into_owned())
                    .filter(|p| p.starts_with(&prefix) && !present.contains(p) && !ign.is_ignored(Path::new(p), false))
                    .collect();
                for p in stale {
                    index.remove_path(Path::new(&p))?;
                }
            }
            Ok(m) if m.is_file() => {
                if ign.is_ignored(rel, false) {
                    return Ok(());
                }
                // Açıkça değiştiği bildirilen dosya: stat önbelleğine güvenme (aynı saniyede aynı boyutlu düzenleme).
                self.add_or_skip(index, rel, &m)?;
            }
            _ => {
                // Silinmiş (dosya ya da dizin). Hariç tutulan ama takipte olan yollar dokunulmadan kalır:
                // hariç tutmak hiçbir zaman karşı tarafta silmeye dönüşmez.
                if ign.is_ignored(rel, false) {
                    return Ok(());
                }
                let gp = git_path(rel);
                let _ = index.remove_path(Path::new(&gp));
                let _ = index.remove_dir(Path::new(&gp), 0);
            }
        }
        Ok(())
    }

    pub fn set_local_exclude(&self, v: Vec<String>) {
        *self.local_exclude.borrow_mut() = v;
    }

    pub fn is_local_excluded(&self, rel: &Path) -> bool {
        crate::ignore::locally_excluded(&self.local_exclude.borrow(), rel)
    }

    /// `start` (kökten göreli) altında hariç tutulmayan dosyaları dolaşır.
    fn walk(
        &self,
        start: &Path,
        ign: &IgnoreMatcher,
        f: &mut dyn FnMut(&Path, &std::fs::Metadata) -> Result<()>,
    ) -> Result<()> {
        // Okunamayan bir dizin "boş" sayılmaz: hata döner, böylece silme commit'i oluşmaz.
        let mut stack = vec![start.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let rd = std::fs::read_dir(self.root.join(&dir))
                .map_err(|e| anyhow::anyhow!("{} okunamadı: {e}", self.root.join(&dir).display()))?;
            for ent in rd {
                let ent = ent?;
                let rel = dir.join(ent.file_name());
                let m = match ent.metadata() {
                    Ok(m) => m,
                    // Tarama sırasında silinmiş: zararsız.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => anyhow::bail!("{} okunamadı: {e}", rel.display()),
                };
                if m.is_dir() {
                    if !ign.is_ignored(&rel, true) {
                        stack.push(rel);
                    }
                } else if m.is_file() && !ign.is_ignored(&rel, false) {
                    f(&rel, &m)?;
                }
            }
        }
        Ok(())
    }

    fn commit_index(&mut self, index: &mut git2::Index, author: &str) -> Result<Option<Oid>> {
        let tree_id = index.write_tree()?;
        let parent = self.head().map(|h| self.repo.find_commit(h)).transpose()?;
        if let Some(p) = &parent {
            if p.tree_id() == tree_id {
                // İçerik aynı ama yeniden okunan dosyaların saat bilgisi tazelendi: index'e yazalım.
                if self.restaged.replace(false) {
                    let _ = index.write();
                }
                return Ok(None);
            }
        } else if self.repo.find_tree(tree_id)?.is_empty() {
            return Ok(None);
        }
        index.write()?;
        self.restaged.set(false);
        let tree = self.repo.find_tree(tree_id)?;
        let sig = Self::signature(author)?;
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        let id = self.repo.commit(Some(BRANCH), &sig, &sig, &format!("{author} senkron"), &tree, &parents)?;
        Ok(Some(id))
    }

    /// Sadece verilen göreli yolları index'e işler. Ağaç değişmediyse commit atmaz.
    /// `commit_paths` gibi, ama dosyaları kendimiz yazıp kapattık: yeni ve büyük olsalar da hemen kaydedilir.
    /// Atlanan olursa (okunamadı) hata döner; yoksa sohbet mesajı gider ama eki hiç gitmezdi.
    pub fn commit_written(&mut self, paths: &[PathBuf], ign: &IgnoreMatcher, author: &str) -> Result<Option<Oid>> {
        self.written_by_us.set(true);
        let r = self.commit_paths(paths, ign, author);
        self.written_by_us.set(false);
        let r = r?;
        if let Some(s) = self.skipped.borrow().first() {
            anyhow::bail!("{} kaydedilemedi: {}", s.path.display(), s.reason);
        }
        Ok(r)
    }

    pub fn commit_paths(&mut self, paths: &[PathBuf], ign: &IgnoreMatcher, author: &str) -> Result<Option<Oid>> {
        self.skipped.borrow_mut().clear();
        let mut index = self.repo.index()?;
        self.cutoff.set(Some(self.racy_cutoff()));
        let staged = paths.iter().try_for_each(|rel| self.stage_rel(&mut index, rel, ign));
        self.cutoff.set(None);
        staged?;
        self.commit_index(&mut index, author)
    }

    /// Tüm klasörü tarar (açılışta). Diskte olmayan ya da artık hariç tutulan girdileri çıkarır.
    pub fn commit_full_scan(&mut self, ign: &IgnoreMatcher, author: &str) -> Result<Option<Oid>> {
        if !self.root.is_dir() {
            anyhow::bail!("klasör bulunamadı: {}", self.root.display());
        }
        self.skipped.borrow_mut().clear();
        let mut index = self.repo.index()?;
        let mut present = HashSet::new();
        self.cutoff.set(Some(self.racy_cutoff()));
        let walked = self.walk(Path::new(""), ign, &mut |r, m| {
            present.insert(git_path(r));
            self.stage_file(&mut index, r, m)
        });
        self.cutoff.set(None);
        walked?;
        let stale: Vec<String> = index
            .iter()
            .map(|e| String::from_utf8_lossy(&e.path).into_owned())
            .filter(|p| !present.contains(p) && !ign.is_ignored(Path::new(p), false))
            .collect();
        for p in stale {
            index.remove_path(Path::new(&p))?;
        }
        self.commit_index(&mut index, author)
    }

    pub fn history(&self, limit: usize) -> Result<Vec<CommitInfo>> {
        self.history_since(limit, None)
    }

    /// `since` verilirse ondan eski commit'ler atlanır ve değişiklikleri hiç hesaplanmaz. Etkinlik ekranı
    /// son 7 güne bakıyor ama 400 commit'in hepsinin farkını (satır sayılarıyla) çıkarıyordu.
    pub fn history_since(&self, limit: usize, since: Option<i64>) -> Result<Vec<CommitInfo>> {
        let mut out = Vec::new();
        let Some(head) = self.head() else { return Ok(out) };
        let mut walk = self.repo.revwalk()?;
        walk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL)?;
        walk.push(head)?;
        for id in walk.take(limit) {
            let c = self.repo.find_commit(id?)?;
            if since.is_some_and(|s| c.time().seconds() < s) {
                continue;
            }
            let merge = c.parent_count() > 1;
            let changed = if merge { self.merge_resolutions(&c)? } else { self.changes_of(&c)? };
            out.push(CommitInfo {
                id: c.id(),
                author: c.author().name().unwrap_or("").to_string(),
                time: c.time().seconds(),
                merge,
                changed,
            });
        }
        Ok(out)
    }

    /// Tek dosyanın sürümleri, en yenisi başta. Her commit'te dosyanın içeriği bir öncekinden (ilk ebeveyn)
    /// farklıysa bir sürüm sayılır. Ağaçtaki yol karşılaştırması ucuz, içerik okunmaz.
    /// Çok uzun geçmişte ekran donmasın diye en fazla `scan` commit'e bakılır.
    pub fn file_history(&self, path: &Path, limit: usize, scan: usize) -> Result<Vec<FileVersion>> {
        let mut out = Vec::new();
        let Some(head) = self.head() else { return Ok(out) };
        let gp = git_path(path);
        let gp = Path::new(&gp);
        let odb = self.repo.odb()?;
        let blob_at = |c: &git2::Commit| -> Option<Oid> {
            c.tree().ok()?.get_path(gp).ok().filter(|e| e.kind() == Some(ObjectType::Blob)).map(|e| e.id())
        };
        let mut walk = self.repo.revwalk()?;
        walk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL)?;
        walk.push(head)?;
        for id in walk.take(scan) {
            let c = self.repo.find_commit(id?)?;
            let now = blob_at(&c);
            let before = if c.parent_count() > 0 { c.parent(0).ok().and_then(|p| blob_at(&p)) } else { None };
            if now == before {
                continue;
            }
            let kind = match (before, now) {
                (None, Some(_)) => "added",
                (Some(_), None) => "deleted",
                _ => "modified",
            };
            let (size, available) = match now {
                Some(b) => match odb.read_header(b) {
                    Ok((n, _)) => (Some(n as u64), true),
                    Err(_) => (None, false),
                },
                // Silinmiş sürüme "dön" = silinmeden önceki hâli geri getir; o içerik duruyor mu?
                None => (None, before.is_some_and(|b| odb.exists(b))),
            };
            out.push(FileVersion {
                id: c.id(),
                author: c.author().name().unwrap_or("").to_string(),
                time: c.time().seconds(),
                kind,
                size,
                available,
                merge: c.parent_count() > 1,
            });
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    pub fn changes_between(&self, old: Option<&git2::Tree>, new: &git2::Tree) -> Result<Vec<FileChange>> {
        self.changes_between_opt(old, new, false)
    }

    fn changes_between_opt(&self, old: Option<&git2::Tree>, new: &git2::Tree, stats: bool) -> Result<Vec<FileChange>> {
        let mut o = DiffOptions::new();
        let mut diff = self.repo.diff_tree_to_tree(old, Some(new), Some(&mut o))?;
        let mut f = DiffFindOptions::new();
        f.renames(true);
        if diff.find_similar(Some(&mut f)).is_err() {
            // Saklama sınırıyla eski içerik budanmışsa benzerlik aranamaz: yeniden adlandırmasız göster.
            diff = self.repo.diff_tree_to_tree(old, Some(new), Some(&mut DiffOptions::new()))?;
        }
        let mut v = Vec::new();
        // Ağaçtan ağaca farkta libgit2 dosya boyunu bilmiyor (0 diyor); "büyük mü" sorusu hep hayır çıkıyor,
        // 400 MB'lık bir dosyanın satırları sayılmak için tamamı belleğe alınıyordu (Etkinlik açılınca bellek
        // 1 GB'a çıktı, Linux'ta ölçtüm). Boyu nesnenin başlığından okuyoruz; içerik okunmuyor.
        let odb = if stats { Some(self.repo.odb()?) } else { None };
        let boy = |f: git2::DiffFile| -> u64 {
            if f.id().is_zero() {
                return 0;
            }
            if f.size() > 0 {
                return f.size();
            }
            odb.as_ref().and_then(|o| o.read_header(f.id()).ok()).map(|(n, _)| n as u64).unwrap_or(u64::MAX)
        };
        for (i, d) in diff.deltas().enumerate() {
            let newp = d.new_file().path().map(Path::to_path_buf);
            let oldp = d.old_file().path().map(Path::to_path_buf);
            let (path, kind) = match d.status() {
                git2::Delta::Added => (newp.unwrap(), ChangeKind::Added),
                git2::Delta::Deleted => (oldp.unwrap(), ChangeKind::Deleted),
                git2::Delta::Renamed => (newp.unwrap(), ChangeKind::Renamed { from: oldp.unwrap() }),
                _ => (newp.unwrap(), ChangeKind::Modified),
            };
            let (additions, deletions) = if stats {
                // Çok büyük dosyalarda satır sayımı geçmiş ekranını yavaşlatır.
                let big = boy(d.old_file()) > MAX_STATS_BYTES || boy(d.new_file()) > MAX_STATS_BYTES;
                match if big { None } else { git2::Patch::from_diff(&diff, i).ok().flatten() } {
                    Some(p) if !d.flags().is_binary() => {
                        let (_, a, del) = p.line_stats()?;
                        (Some(a), Some(del))
                    }
                    _ => (None, None),
                }
            } else {
                (None, None)
            };
            v.push(FileChange { path, kind, additions, deletions });
        }
        Ok(v)
    }

    fn changes_of(&self, c: &git2::Commit) -> Result<Vec<FileChange>> {
        let parent_tree = if c.parent_count() > 0 { Some(c.parent(0)?.tree()?) } else { None };
        let mut v = self.changes_between_opt(parent_tree.as_ref(), &c.tree()?, true)?;
        // geçmişte ve etkinlikte dosyalar Gezgin'deki gibi sıralı görünsün (not2, not10'dan önce)
        v.sort_by(|a, b| crate::sira::dogal(&a.path.to_string_lossy(), &b.path.to_string_lossy()));
        Ok(v)
    }

    /// Birleştirmede iki ebeveynden de farklı olan dosyalar (elle çözülen çakışmalar), ilk ebeveyne göre.
    fn merge_resolutions(&self, c: &git2::Commit) -> Result<Vec<FileChange>> {
        let tree = c.tree()?;
        let p1 = c.parent(1)?.tree()?;
        let vs_theirs: std::collections::HashSet<PathBuf> =
            self.changes_between(Some(&p1), &tree)?.into_iter().map(|ch| ch.path).collect();
        let p0 = c.parent(0)?.tree()?;
        Ok(self
            .changes_between_opt(Some(&p0), &tree, true)?
            .into_iter()
            .filter(|ch| vs_theirs.contains(&ch.path))
            .collect())
    }

    /// Silinmiş ve şu an klasörde olmayan dosyalar, en yeni silineni başta. Her dosya bir kez (son silinişi).
    /// Taşınan (aynı içerikle başka yola giden) dosyalar silinmiş sayılmaz. En fazla `scan` commit'e bakılır;
    /// içerik okunmaz, sadece ağaçlar karşılaştırılır.
    pub fn deleted_files(&self, scan: usize) -> Result<Vec<DeletedFile>> {
        let mut out: Vec<DeletedFile> = Vec::new();
        let Some(head) = self.head() else { return Ok(out) };
        let head_tree = self.repo.find_commit(head)?.tree()?;
        let mut seen = HashSet::new();
        let mut walk = self.repo.revwalk()?;
        walk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL)?;
        walk.push(head)?;
        let odb = self.repo.odb()?;
        for id in walk.take(scan) {
            let c = self.repo.find_commit(id?)?;
            // Birleştirmede silinen dosya, silindiği asıl commit'te zaten görünüyor.
            if c.parent_count() != 1 {
                continue;
            }
            let parent = c.parent(0)?.tree()?;
            let tree = c.tree()?;
            let mut diff = self.repo.diff_tree_to_tree(Some(&parent), Some(&tree), None)?;
            let mut fo = git2::DiffFindOptions::new();
            fo.renames(true).exact_match_only(true);
            diff.find_similar(Some(&mut fo))?;
            for d in diff.deltas() {
                if d.status() != git2::Delta::Deleted {
                    continue;
                }
                let Some(p) = d.old_file().path() else { continue };
                let key = p.to_string_lossy().replace('\\', "/");
                if !seen.insert(key.clone()) {
                    continue;
                }
                // Sonradan geri gelmiş ya da aynı adla yeniden oluşturulmuşsa silinmiş değil.
                if head_tree.get_path(p).is_ok() {
                    continue;
                }
                let blob = d.old_file().id();
                let (size, available) = match odb.read_header(blob) {
                    Ok((n, _)) => (Some(n as u64), true),
                    Err(_) => (None, false),
                };
                out.push(DeletedFile {
                    path: key,
                    commit: c.id(),
                    by: c.author().name().unwrap_or("").to_string(),
                    at: c.time().seconds(),
                    size,
                    available,
                });
            }
        }
        Ok(out)
    }

    /// Klasörün son hâlinde adı `q` içeren dosya ve klasörler (büyük/küçük harf fark etmez).
    pub fn find_by_name(&self, q: &str, limit: usize) -> Result<Vec<FoundFile>> {
        let mut out = Vec::new();
        let Some(head) = self.head() else { return Ok(out) };
        let q = q.to_lowercase();
        let tree = self.repo.find_commit(head)?.tree()?;
        let odb = self.repo.odb()?;
        let walked = tree.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
            if out.len() >= limit {
                return git2::TreeWalkResult::Abort;
            }
            let Some(name) = e.name() else { return git2::TreeWalkResult::Ok };
            if name.to_lowercase().contains(&q) {
                let is_dir = e.kind() == Some(ObjectType::Tree);
                let size = if is_dir { None } else { odb.read_header(e.id()).ok().map(|(n, _)| n as u64) };
                out.push(FoundFile { path: format!("{dir}{name}"), is_dir, size });
            }
            git2::TreeWalkResult::Ok
        });
        // Sınıra varınca yürüyüşü bilerek kesiyoruz; git2 bunu hata olarak döndürüyor.
        if out.len() < limit {
            walked?;
        }
        Ok(out)
    }

    /// Dosyanın bir commit'teki boyutu (içeriği okumadan).
    pub fn file_size_at(&self, commit: Oid, path: &Path) -> Result<Option<u64>> {
        let tree = self.repo.find_commit(commit)?.tree()?;
        let Ok(e) = tree.get_path(Path::new(&git_path(path))) else { return Ok(None) };
        let (size, _) = self.repo.odb()?.read_header(e.id())?;
        Ok(Some(size as u64))
    }

    pub fn file_at(&self, commit: Oid, path: &Path) -> Result<Option<Vec<u8>>> {
        let tree = self.repo.find_commit(commit)?.tree()?;
        match tree.get_path(Path::new(&git_path(path))) {
            Ok(e) if e.kind() == Some(ObjectType::Blob) => match self.repo.find_blob(e.id()) {
                Ok(b) => Ok(Some(b.content().to_vec())),
                Err(err) if err.code() == git2::ErrorCode::NotFound => Err(anyhow::anyhow!(PRUNED_MESSAGE)),
                Err(err) => Err(err.into()),
            },
            _ => Ok(None),
        }
    }

    pub fn large_files(&self, paths: &[PathBuf], threshold: u64) -> Vec<PathBuf> {
        paths
            .iter()
            .filter(|p| std::fs::metadata(self.root.join(p)).map(|m| m.is_file() && m.len() > threshold).unwrap_or(false))
            .cloned()
            .collect()
    }

    pub fn repo_size_bytes(&self) -> u64 {
        dir_size(self.repo.path())
    }

    /// Geçmişin (.git) klasörü. Boyutu kilit dışında ölçmek için.
    pub fn repo_dir(&self) -> PathBuf {
        self.repo.path().to_path_buf()
    }

    fn loose_objects(&self) -> Vec<(Oid, PathBuf)> {
        let objdir = self.repo.path().join("objects");
        let mut v = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&objdir) {
            for d in rd.flatten() {
                let name = d.file_name().to_string_lossy().into_owned();
                if name.len() != 2 {
                    continue;
                }
                if let Ok(rd2) = std::fs::read_dir(d.path()) {
                    for f in rd2.flatten() {
                        let rest = f.file_name().to_string_lossy().into_owned();
                        if let Ok(id) = Oid::from_str(&format!("{name}{rest}")) {
                            v.push((id, f.path()));
                        }
                    }
                }
            }
        }
        v
    }

    pub fn loose_object_count(&self) -> usize {
        self.loose_objects().len()
    }

    /// HEAD'den erişilebilen gevşek nesneleri tek bir pack'e toplar ve gevşek kopyaları siler.
    pub fn maintenance(&self) -> Result<()> {
        let Some(head) = self.head() else { return Ok(()) };
        let loose = self.loose_objects();
        if loose.is_empty() {
            return Ok(());
        }
        let reachable = self.reachable(head)?;
        let targets: Vec<&(Oid, PathBuf)> = loose.iter().filter(|(id, _)| reachable.contains(id)).collect();
        if targets.is_empty() {
            return Ok(());
        }
        let mut pb = self.repo.packbuilder()?;
        for (id, _) in &targets {
            pb.insert_object(*id, None)?;
        }
        let packdir = self.repo.path().join("objects/pack");
        std::fs::create_dir_all(&packdir)?;
        pb.write(&packdir, 0o644)?;
        // Yeni pack'i görmesi için odb'yi yenile, sonra her nesnenin hâlâ okunabildiğini doğrulayarak sil.
        let odb = self.repo.odb()?;
        odb.refresh()?;
        for (id, path) in targets {
            std::fs::remove_file(path)?;
            if odb.read_header(*id).is_err() {
                anyhow::bail!("bakım sonrası nesne okunamadı: {id}");
            }
        }
        Ok(())
    }

    /// Her dosyanın en yeni `keep` sürümü (ve son 48 saatte oluşanlar, HEAD'deki hâl) dışındaki eski
    /// içeriklerini siler. Commit'ler ve klasör yapıları kalır: geçmiş görünür, eski sürümün içeriği yoktur.
    /// Kimlikler değişmez, bu yüzden diğer üyelerle senkron bozulmaz.
    pub fn prune(&mut self, keep: u32, now: i64) -> Result<PruneReport> {
        let keep = keep.max(1) as usize;
        let Some(head) = self.head() else { return Ok(PruneReport::default()) };
        let mut walk = self.repo.revwalk()?;
        // Çocuklar her zaman ebeveynlerinden önce (aynı saniyedeki commit'ler de doğru sıralansın).
        walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
        walk.push(head)?;
        // Yol → en yeniden eskiye farklı içerikler.
        let mut versions: HashMap<String, Vec<Oid>> = HashMap::new();
        let mut keep_set: HashSet<Oid> = HashSet::new();
        {
            let head_tree = self.repo.find_commit(head)?.tree()?;
            head_tree.walk(TreeWalkMode::PreOrder, |_, e| {
                if e.kind() == Some(ObjectType::Blob) {
                    keep_set.insert(e.id());
                }
                TreeWalkResult::Ok
            })?;
        }
        let mut all_blobs: HashSet<Oid> = HashSet::new();
        for id in walk {
            let c = self.repo.find_commit(id?)?;
            let recent = now - c.time().seconds() < PRUNE_PROTECT_SECS;
            let tree = c.tree()?;
            let parent = if c.parent_count() > 0 { Some(c.parent(0)?.tree()?) } else { None };
            let diff = self.repo.diff_tree_to_tree(parent.as_ref(), Some(&tree), None)?;
            for d in diff.deltas() {
                let nf = d.new_file();
                if nf.id().is_zero() || d.status() == git2::Delta::Deleted {
                    continue;
                }
                let id = nf.id();
                all_blobs.insert(id);
                if recent {
                    keep_set.insert(id);
                }
                let path = nf.path().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                let v = versions.entry(path).or_default();
                if !v.contains(&id) {
                    v.push(id);
                }
            }
        }
        for v in versions.values() {
            keep_set.extend(v.iter().take(keep).copied());
        }
        let odb = self.repo.odb()?;
        let doomed: Vec<Oid> = all_blobs.into_iter().filter(|id| !keep_set.contains(id) && odb.exists(*id)).collect();
        if doomed.is_empty() {
            return Ok(PruneReport::default());
        }
        let mut freed = 0u64;
        for id in &doomed {
            if let Ok((size, _)) = odb.read_header(*id) {
                freed += size as u64;
            }
        }
        let drop_set: HashSet<Oid> = doomed.iter().copied().collect();
        // Kalan her nesneyi tek yeni pack'e yaz.
        let mut all: Vec<Oid> = Vec::new();
        odb.foreach(|id| {
            all.push(*id);
            true
        })?;
        all.sort();
        all.dedup();
        let packdir = self.repo.path().join("objects/pack");
        std::fs::create_dir_all(&packdir)?;
        let old_packs: Vec<PathBuf> = std::fs::read_dir(&packdir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "pack" || x == "idx" || x == "rev"))
            .collect();
        let loose: Vec<PathBuf> = self.loose_objects().into_iter().map(|(_, p)| p).collect();
        let tmpdir = self.repo.path().join("objects/pack-new");
        let _ = std::fs::remove_dir_all(&tmpdir);
        std::fs::create_dir_all(&tmpdir)?;
        {
            let mut pb = self.repo.packbuilder()?;
            for id in all.iter().filter(|id| !drop_set.contains(id)) {
                pb.insert_object(*id, None)?;
            }
            pb.write(&tmpdir, 0o644)?;
        }
        drop(odb);
        // Eski pack'leri kapatmak için depoyu yeniden aç (Windows açık dosyayı silmez).
        let git_dir = self.repo.path().to_path_buf();
        let root = self.root.clone();
        *self = Store::open_or_init(&git_dir, &root)?;
        let trash = self.repo.path().join("objects/pack-old");
        let _ = std::fs::remove_dir_all(&trash);
        std::fs::create_dir_all(&trash)?;
        for p in &old_packs {
            std::fs::rename(p, trash.join(p.file_name().unwrap()))?;
        }
        for e in std::fs::read_dir(&tmpdir)?.flatten() {
            std::fs::rename(e.path(), packdir.join(e.file_name()))?;
        }
        let _ = std::fs::remove_dir(&tmpdir);
        // Doğrula: kalan her nesne okunabiliyor mu? Değilse eskiye dön.
        let ok = {
            let odb = self.repo.odb()?;
            odb.refresh()?;
            all.iter().filter(|id| !drop_set.contains(id)).all(|id| odb.read_header(*id).is_ok())
        };
        if !ok {
            *self = Store::open_or_init(&git_dir, &root)?;
            for e in std::fs::read_dir(&trash)?.flatten() {
                let _ = std::fs::rename(e.path(), packdir.join(e.file_name()));
            }
            anyhow::bail!("budama doğrulanamadı; eski hâline döndürüldü");
        }
        for p in loose {
            let _ = std::fs::remove_file(p);
        }
        *self = Store::open_or_init(&git_dir, &root)?;
        let _ = std::fs::remove_dir_all(&trash);
        Ok(PruneReport { removed: doomed.len(), freed_bytes: freed })
    }

    pub(crate) fn reachable(&self, tip: Oid) -> Result<HashSet<Oid>> {
        let mut set = HashSet::new();
        let mut walk = self.repo.revwalk()?;
        walk.push(tip)?;
        for id in walk {
            let c = self.repo.find_commit(id?)?;
            set.insert(c.id());
            let tree = c.tree()?;
            if set.insert(tree.id()) {
                tree.walk(TreeWalkMode::PreOrder, |_, e| {
                    set.insert(e.id());
                    TreeWalkResult::Ok
                })?;
            }
        }
        Ok(set)
    }
}

/// Index dosyasının son yazılma zamanı (sn). Bu ana ya da sonrasına ait mtime'lar "belki değişti" sayılır
/// (kaba zaman damgalı dosya sistemlerinde aynı saniyede aynı boyutlu düzenleme kaçmasın).
impl Store {
    fn racy_cutoff(&self) -> i64 {
        std::fs::metadata(self.repo.path().join("index"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(i64::MAX)
    }
}

/// Dosyanın git'teki modu: çalıştırılabilir mi değil mi. Linux/macOS'ta dosyanın kendi izninden okunur.
/// Windows'ta böyle bir izin yok; orada önceki kaydı koruyoruz ki Windows'ta düzenlenen bir betik Mac'teki
/// arkadaşta çalıştırılamaz hâle gelmesin.
fn file_mode(index: &git2::Index, rel: &Path, meta: &std::fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = (index, rel);
        if meta.permissions().mode() & 0o100 != 0 {
            crate::writer::EXEC_MODE
        } else {
            0o100644
        }
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        match index.get_path(Path::new(&git_path(rel)), 0) {
            Some(e) if e.mode == crate::writer::EXEC_MODE => crate::writer::EXEC_MODE,
            _ => 0o100644,
        }
    }
}

/// Index'te boyut 32 bit tutuluyor. git de 4 GB'ı geçen dosyada boyutu böyle kırpıyor (alt 32 bit).
/// Eskiden 4 GB'ın üstünü tavana sabitliyorduk, karşılaştırırken de tam boyutla bakıyorduk; ikisi hiç tutmuyordu,
/// yani 4 GB'tan büyük her dosya her taramada baştan okunup hash'leniyordu. Kocaman bir video klasörü baya yorardı.
fn index_size(len: u64) -> u32 {
    len as u32
}

fn same_stat(e: &IndexEntry, m: &std::fs::Metadata, racy_cutoff: i64) -> bool {
    use std::time::UNIX_EPOCH;
    // Sadece izin değiştiyse (chmod +x) içerik de saat de aynı kalır; onu da yakalayalım.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let exec = m.permissions().mode() & 0o100 != 0;
        if exec != (e.mode == crate::writer::EXEC_MODE) {
            return false;
        }
    }
    let mtime = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    same_stat_parts(e, m.len(), mtime, racy_cutoff)
}

/// Index yazılmadan bu kadar saniye öncesine kadarki kayıtlara da güvenmiyoruz. FAT32 gibi 2 saniyelik
/// zaman damgalı disklerde (USB bellekler) dosya ilk yazıldığında saat aşağı yuvarlanıyor, index bir sonraki
/// saniyede yazılabiliyor; aynı boyutlu ikinci düzenleme de aynı damgayı alınca kaçıyordu. Tek bedeli, az önce
/// değişen birkaç dosyanın bir sonraki taramada yeniden okunması.
const RACY_SLACK_SECS: i64 = 2;

fn same_stat_parts(e: &IndexEntry, len: u64, mtime: Option<std::time::Duration>, racy_cutoff: i64) -> bool {
    if e.mtime.seconds() as i64 >= racy_cutoff.saturating_sub(RACY_SLACK_SECS) {
        return false;
    }
    if e.file_size != index_size(len) {
        return false;
    }
    match mtime {
        Some(d) => e.mtime.seconds() as u64 == d.as_secs() && e.mtime.nanoseconds() == d.subsec_nanos(),
        None => false,
    }
}

#[cfg(test)]
mod skip_tests {
    use super::*;

    #[test]
    fn unreadable_file_is_skipped_and_keeps_old_version() {
        let t = tempfile::tempdir().unwrap();
        let work = t.path().join("w");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("a.bin"), b"eski").unwrap();
        let mut st = Store::open_or_init(&t.path().join("g"), &work).unwrap();
        let ign = IgnoreMatcher::new(&work).unwrap();
        let first = st.commit_full_scan(&ign, "x").unwrap().unwrap();
        // Dosyanın bilgisi alındıktan sonra okunamaz hâle gelir (ör. OneDrive yer tutucusu).
        std::fs::write(work.join("a.bin"), b"yeni-icerik").unwrap();
        let meta = std::fs::metadata(work.join("a.bin")).unwrap();
        std::fs::remove_file(work.join("a.bin")).unwrap();
        let mut index = st.repo.index().unwrap();
        st.skipped.borrow_mut().clear();
        st.add_or_skip(&mut index, Path::new("a.bin"), &meta).unwrap();
        assert_eq!(st.skipped().len(), 1);
        assert_eq!(st.skipped()[0].path, PathBuf::from("a.bin"));
        // Index'teki eski hâl duruyor: commit oluşmaz, dosya silinmiş sayılmaz.
        assert!(index.get_path(Path::new("a.bin"), 0).is_some());
        assert_eq!(st.commit_index(&mut index, "x").unwrap(), None);
        assert_eq!(st.head(), Some(first));
    }

    #[test]
    fn open_database_is_not_committed_until_closed() {
        let t = tempfile::tempdir().unwrap();
        let work = t.path().join("w");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("app.db"), b"v1").unwrap();
        let mut st = Store::open_or_init(&t.path().join("g"), &work).unwrap();
        let ign = IgnoreMatcher::new(&work).unwrap();
        let first = st.commit_full_scan(&ign, "x").unwrap().unwrap();
        // Program veritabanını açtı ve yazıyor: -wal dolu.
        std::fs::write(work.join("app.db"), b"v2-yarim").unwrap();
        std::fs::write(work.join("app.db-wal"), b"gunluk").unwrap();
        std::fs::write(work.join("app.db-shm"), b"bellek").unwrap();
        assert_eq!(st.commit_paths(&[PathBuf::from("app.db")], &ign, "x").unwrap(), None);
        assert_eq!(st.skipped()[0].reason, DB_IN_USE_REASON);
        // Günlük dosyaları hiçbir zaman senkronlanmaz.
        assert!(ign.is_ignored(Path::new("app.db-wal"), false) && ign.is_ignored(Path::new("app.db-shm"), false));
        assert_eq!(st.head(), Some(first));
        // Program kapandı: günlük silindi, son hâl gider.
        std::fs::remove_file(work.join("app.db-wal")).unwrap();
        std::fs::remove_file(work.join("app.db-shm")).unwrap();
        std::fs::write(work.join("app.db"), b"v2").unwrap();
        assert!(st.commit_paths(&[PathBuf::from("app.db")], &ign, "x").unwrap().is_some());
        assert!(st.skipped().is_empty());
    }

    #[test]
    fn cloud_and_locked_errors_have_clear_reasons() {
        assert!(io_reason(Some(362), std::io::ErrorKind::Other, "x").contains("OneDrive"));
        assert!(io_reason(None, std::io::ErrorKind::Other, "Bulut dosyası sağlayıcısı çalışmıyor.").contains("OneDrive"));
        assert!(io_reason(Some(32), std::io::ErrorKind::Other, "x").contains("Başka bir program"));
        let git_err = anyhow::Error::from(git2::Error::new(git2::ErrorCode::GenericError, git2::ErrorClass::Odb, "x"));
        assert_eq!(unreadable_reason(&git_err), None, "dosyaya özgü olmayan hata senkronu durdurmalı");
    }

    #[test]
    fn huge_files_hit_the_stat_cache() {
        // 5 GB'lık dosya: index'e yazdığımız boyutla diskteki boyut eşleşmeli ki her taramada yeniden okunmasın.
        let len: u64 = 5 * 1024 * 1024 * 1024 + 123;
        let d = std::time::Duration::new(1_700_000_000, 42);
        let t = git2::IndexTime::new(d.as_secs() as i32, d.subsec_nanos());
        let e = IndexEntry {
            ctime: t, mtime: t, dev: 0, ino: 0, mode: 0o100644, uid: 0, gid: 0,
            file_size: index_size(len), id: Oid::zero(), flags: 0, flags_extended: 0, path: b"film.mkv".to_vec(),
        };
        assert!(same_stat_parts(&e, len, Some(d), i64::MAX));
        assert!(!same_stat_parts(&e, len + 1, Some(d), i64::MAX), "boyut değişince yeniden okunmalı");
        assert!(!same_stat_parts(&e, len, Some(d + std::time::Duration::from_nanos(1)), i64::MAX));
        // Index dosyadan 1 sn sonra yazıldıysa (FAT32'de aynı damgalı ikinci düzenleme olabilir) güvenme;
        // birkaç saniye sonra yazıldıysa güven.
        let s = d.as_secs() as i64;
        assert!(!same_stat_parts(&e, len, Some(d), s + 1), "index'ten hemen önceki kayda güvenilmemeli");
        assert!(same_stat_parts(&e, len, Some(d), s + 3));
    }
}

/// Bir klasörün diskteki toplam boyutu (alt klasörlerle).
pub fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .map(|rd| {
            rd.flatten()
                .map(|e| match e.metadata() {
                    Ok(m) if m.is_dir() => dir_size(&e.path()),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}
