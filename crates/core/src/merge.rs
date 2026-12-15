use std::collections::HashMap;
use std::path::{Path, PathBuf};

use git2::{Index, IndexEntry, Oid};
use serde::{Deserialize, Serialize};

use crate::store::{git_path, Store};
use crate::Result;

#[derive(Debug, Clone)]
pub enum MergeOutcome {
    UpToDate,
    /// Bizde yeni bir şey yok; HEAD bu commit'e ilerletilebilir.
    FastForward(Oid),
    /// Birleştirme commit'i oluşturuldu (HEAD ilerletilmedi).
    Clean(Oid),
    Conflicted(Vec<Conflict>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ConflictKind {
    Text,
    Binary,
    DeleteModify { deleted_by_us: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunk {
    pub id: usize,
    pub ours: Vec<String>,
    pub theirs: Vec<String>,
    pub base: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conflict {
    pub path: PathBuf,
    pub kind: ConflictKind,
    pub ours: Option<Vec<u8>>,
    pub theirs: Option<Vec<u8>>,
    pub base: Option<Vec<u8>>,
    pub hunks: Vec<Hunk>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "text")]
pub enum HunkChoice {
    Ours,
    Theirs,
    Both,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "choices")]
pub enum Resolution {
    Text(Vec<(usize, HunkChoice)>),
    KeepOurs,
    KeepTheirs,
    /// Bizimki yerinde kalır, onlarınki `ad (arkadaş).uzantı` olarak eklenir.
    KeepBoth,
}

/// Çakışan bir metin dosyasının parçaları: ortak metin ya da çakışan hunk.
#[derive(Debug, Clone)]
enum Segment {
    Text(String),
    Hunk(Hunk),
}

/// Bundan büyük dosyalarda satır satır birleştirme yapılmaz; dosya bütün olarak seçilir.
pub const MAX_TEXT_MERGE: usize = 4 * 1024 * 1024;
/// Arayüze gönderilen içerik önizlemesi (büyük dosyalar arayüzü dondurmasın).
pub const PREVIEW_BYTES: usize = 4096;

impl Conflict {
    /// İçerikleri önizleme boyutuna kısaltır (var/yok bilgisi korunur). Çözüm sırasında içerik yeniden okunur.
    pub fn preview(mut self) -> Conflict {
        for b in [&mut self.ours, &mut self.theirs, &mut self.base].into_iter().flatten() {
            b.truncate(PREVIEW_BYTES);
        }
        self
    }
}

pub(crate) fn is_binary(b: &[u8]) -> bool {
    b[..b.len().min(8000)].contains(&0) || std::str::from_utf8(b).is_err()
}

/// Satır sonlarını koruyarak satırlara böler.
fn lines(s: &str) -> Vec<String> {
    s.split_inclusive('\n').map(str::to_string).collect()
}

fn with_eol(s: &str) -> String {
    if s.is_empty() || s.ends_with('\n') { s.to_string() } else { format!("{s}\n") }
}

/// diffy ile 3 yollu metin birleştirme; çakışma işaretlerini segmentlere ayrıştırır.
/// Girdiler satır sonuyla bitmezse diffy işaretleri içeriğe yapıştırır; bu yüzden önce normalize edilir.
fn text_segments(base: &str, ours: &str, theirs: &str) -> Vec<Segment> {
    let (base, ours, theirs) = (with_eol(base), with_eol(ours), with_eol(theirs));
    let (base, ours, theirs) = (base.as_str(), ours.as_str(), theirs.as_str());
    let mut opts = diffy::MergeOptions::new();
    opts.set_conflict_style(diffy::ConflictStyle::Diff3);
    let merged = match opts.merge(base, ours, theirs) {
        Ok(clean) => return vec![Segment::Text(clean)],
        Err(with_markers) => with_markers,
    };
    let mut segs = Vec::new();
    let mut text = String::new();
    let (mut o, mut b, mut t) = (Vec::new(), Vec::new(), Vec::new());
    #[derive(PartialEq)]
    enum St {
        Out,
        Ours,
        Base,
        Theirs,
    }
    let mut st = St::Out;
    let mut next_id = 0;
    for line in lines(&merged) {
        let bare = line.trim_end_matches(['\n', '\r']);
        match st {
            St::Out if bare.starts_with("<<<<<<< ") => {
                if !text.is_empty() {
                    segs.push(Segment::Text(std::mem::take(&mut text)));
                }
                st = St::Ours;
            }
            St::Out => text.push_str(&line),
            St::Ours if bare.starts_with("||||||| ") => st = St::Base,
            St::Ours | St::Base if bare == "=======" => st = St::Theirs,
            St::Ours => o.push(line),
            St::Base => b.push(line),
            St::Theirs if bare.starts_with(">>>>>>> ") => {
                segs.push(Segment::Hunk(Hunk {
                    id: next_id,
                    ours: std::mem::take(&mut o),
                    theirs: std::mem::take(&mut t),
                    base: std::mem::take(&mut b),
                }));
                next_id += 1;
                st = St::Out;
            }
            St::Theirs => t.push(line),
        }
    }
    if !text.is_empty() {
        segs.push(Segment::Text(text));
    }
    segs
}

fn render(segs: &[Segment], choices: &[(usize, HunkChoice)]) -> Result<String> {
    let map: HashMap<usize, &HunkChoice> = choices.iter().map(|(i, c)| (*i, c)).collect();
    let mut out = String::new();
    for s in segs {
        match s {
            Segment::Text(t) => out.push_str(t),
            Segment::Hunk(h) => match map.get(&h.id) {
                Some(HunkChoice::Ours) => out.extend(h.ours.iter().cloned()),
                Some(HunkChoice::Theirs) => out.extend(h.theirs.iter().cloned()),
                Some(HunkChoice::Both) => {
                    out.extend(h.ours.iter().cloned());
                    out.extend(h.theirs.iter().cloned());
                }
                Some(HunkChoice::Custom(c)) => out.push_str(c),
                None => anyhow::bail!("çakışma #{} için seçim yapılmadı", h.id),
            },
        }
    }
    Ok(out)
}

/// Nesne deposunda olmayan (budanmış) bir içerik yüzünden mi hata verdi.
fn is_missing(e: &git2::Error) -> bool {
    e.code() == git2::ErrorCode::NotFound || e.class() == git2::ErrorClass::Odb
}

fn both_name(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = match path.extension() {
        Some(ext) => format!("{stem} (arkadaş).{}", ext.to_string_lossy()),
        None => format!("{stem} (arkadaş)"),
    };
    path.with_file_name(name)
}

/// `logo (arkadaş).png` → `logo (arkadaş) 2.png`
fn numbered(path: &Path, n: usize) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = match path.extension() {
        Some(ext) => format!("{stem} {n}.{}", ext.to_string_lossy()),
        None => format!("{stem} {n}"),
    };
    path.with_file_name(name)
}

struct RawConflict {
    path: PathBuf,
    base: Option<IndexEntry>,
    ours: Option<IndexEntry>,
    theirs: Option<IndexEntry>,
}

/// Ağaç yazarken "nesne deposunda var mı" kontrolünü geçici kapatır; düşerken geri açar.
struct LaxObjects;

/// Aynı anda birden fazla birleştirme olabilir: kontrol, sonuncusu bitince açılır.
static LAX_USERS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);

impl LaxObjects {
    fn new() -> Self {
        let mut n = LAX_USERS.lock().unwrap_or_else(|e| e.into_inner());
        if *n == 0 {
            git2::opts::strict_object_creation(false);
        }
        *n += 1;
        LaxObjects
    }
}

impl Drop for LaxObjects {
    fn drop(&mut self) {
        let mut n = LAX_USERS.lock().unwrap_or_else(|e| e.into_inner());
        *n = n.saturating_sub(1);
        if *n == 0 {
            git2::opts::strict_object_creation(true);
        }
    }
}

impl Store {
    fn blob(&self, e: &Option<IndexEntry>) -> Result<Option<Vec<u8>>> {
        Ok(match e {
            Some(e) => Some(self.repo.find_blob(e.id)?.content().to_vec()),
            None => None,
        })
    }

    /// Saklama sınırıyla eski içerikler budanmışken birleştirme. Sırayla:
    /// 1) yeniden adlandırma aramadan (eski içerikleri okumaz),
    /// 2) içeriği olmayan ata kayıtlarını atarak (o dosyalar iki yönlü çakışma olur),
    /// 3) son çare atasız. Hiçbirinde içerik kaybolmaz: emin olunamayan her şey çakışma olarak sorulur.
    fn merge_pruned(&self, oc: &git2::Commit<'_>, tc: &git2::Commit<'_>) -> Result<Index> {
        let mut opts = git2::MergeOptions::new();
        opts.find_renames(false);
        let ours = oc.tree()?;
        let theirs = tc.tree()?;
        let base_tree = match self.repo.merge_base(oc.id(), tc.id()) {
            Ok(b) => Some(self.repo.find_commit(b)?.tree()?),
            Err(_) => None,
        };
        if let Some(base) = &base_tree {
            match self.repo.merge_trees(base, &ours, &theirs, Some(&opts)) {
                Ok(i) => return Ok(i),
                Err(e) if is_missing(&e) => {}
                Err(e) => return Err(e.into()),
            }
            let odb = self.repo.odb()?;
            let mut idx = Index::new()?;
            idx.read_tree(base)?;
            // Sadece iki tarafın da değiştirdiği (içeriğe gerçekten ihtiyaç duyulan) budanmış ata kayıtları atılır;
            // tek taraflı değişiklikte ata kalmalı, yoksa değişmeyen tarafın (budanmış) içeriği gerekir.
            let id_at = |t: &git2::Tree<'_>, p: &str| t.get_path(Path::new(p)).ok().map(|e| e.id());
            let missing: Vec<PathBuf> = idx
                .iter()
                .filter(|e| !odb.exists(e.id))
                .filter_map(|e| {
                    let p = String::from_utf8_lossy(&e.path).into_owned();
                    let both = id_at(&ours, &p) != Some(e.id) && id_at(&theirs, &p) != Some(e.id);
                    both.then(|| PathBuf::from(p))
                })
                .collect();
            for p in &missing {
                idx.remove_path(p)?;
            }
            // Tek taraflı değişen dosyanın ata kaydı budanmış olabilir (değişmeyen taraf onu hâlâ gösterir).
            // İçeriği birleştirmede okunmaz (sonuç değişen tarafın hâli), ama libgit2 ağaç yazarken nesne var mı
            // diye bakar; bu ağaç için o kontrolü kısa süre kapatıyoruz.
            let trimmed_id = {
                let _g = LaxObjects::new();
                idx.write_tree_to(&self.repo)
            }?;
            let trimmed = self.repo.find_tree(trimmed_id)?;
            match self.repo.merge_trees(&trimmed, &ours, &theirs, Some(&opts)) {
                Ok(i) => return Ok(i),
                Err(e) if is_missing(&e) => {}
                Err(e) => return Err(e.into()),
            }
        }
        let empty = self.repo.find_tree(self.repo.treebuilder(None)?.write()?)?;
        Ok(self.repo.merge_trees(&empty, &ours, &theirs, Some(&opts)).map_err(|e| anyhow::anyhow!("atasız birleştirme: {e}"))?)
    }

    fn merge_index(&self, ours: Oid, theirs: Oid) -> Result<(Index, Vec<RawConflict>)> {
        let oc = self.repo.find_commit(ours)?;
        let tc = self.repo.find_commit(theirs)?;
        let index = match self.repo.merge_commits(&oc, &tc, None) {
            Ok(i) => i,
            Err(e) if is_missing(&e) => self.merge_pruned(&oc, &tc)?,
            Err(e) => return Err(e.into()),
        };
        let mut raw = Vec::new();
        if index.has_conflicts() {
            for c in index.conflicts()? {
                let c = c?;
                let any = c.our.as_ref().or(c.their.as_ref()).or(c.ancestor.as_ref()).unwrap();
                let path = PathBuf::from(String::from_utf8_lossy(&any.path).into_owned());
                raw.push(RawConflict { path, base: c.ancestor, ours: c.our, theirs: c.their });
            }
        }
        Ok((index, raw))
    }

    fn describe(&self, r: &RawConflict) -> Result<(Conflict, Vec<Segment>)> {
        let ours = self.blob(&r.ours)?;
        let theirs = self.blob(&r.theirs)?;
        // Ata içeriği budanmış olabilir: atasız devam et.
        let base = self.blob(&r.base).ok().flatten();
        let mut segs = Vec::new();
        let kind = match (&ours, &theirs) {
            (None, Some(_)) => ConflictKind::DeleteModify { deleted_by_us: true },
            (Some(_), None) => ConflictKind::DeleteModify { deleted_by_us: false },
            (Some(o), Some(t))
                if o.len() > MAX_TEXT_MERGE
                    || t.len() > MAX_TEXT_MERGE
                    || is_binary(o)
                    || is_binary(t)
                    || base.as_deref().is_some_and(is_binary) =>
            {
                ConflictKind::Binary
            }
            (Some(o), Some(t)) => {
                let b = base.as_deref().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
                segs = text_segments(&b, &String::from_utf8_lossy(o), &String::from_utf8_lossy(t));
                if segs.iter().any(|s| matches!(s, Segment::Hunk(_))) {
                    ConflictKind::Text
                } else {
                    // Parça bulunamadıysa satır seçimi sunulmaz; dosya bütün olarak seçilir (ikisini sakla dahil).
                    segs.clear();
                    ConflictKind::Binary
                }
            }
            (None, None) => ConflictKind::DeleteModify { deleted_by_us: true },
        };
        let hunks = segs
            .iter()
            .filter_map(|s| match s {
                Segment::Hunk(h) => Some(h.clone()),
                _ => None,
            })
            .collect();
        Ok((Conflict { path: r.path.clone(), kind, ours, theirs, base, hunks }, segs))
    }

    fn commit_merge(&self, index: &mut Index, ours: Oid, theirs: Oid, author: &str) -> Result<Oid> {
        let tree = self.repo.find_tree(index.write_tree_to(&self.repo)?)?;
        let sig = Store::signature(author)?;
        let p1 = self.repo.find_commit(ours)?;
        let p2 = self.repo.find_commit(theirs)?;
        Ok(self.repo.commit(None, &sig, &sig, &format!("{author} birleştirme"), &tree, &[&p1, &p2])?)
    }

    /// HEAD ile `theirs`'i birleştirir. HEAD'i hiçbir durumda ilerletmez: çağıran, diske yazdıktan sonra `set_head` yapar.
    pub fn merge_with(&self, theirs: Oid, author: &str) -> Result<MergeOutcome> {
        let Some(ours) = self.head() else { return Ok(MergeOutcome::FastForward(theirs)) };
        if ours == theirs || self.repo.graph_descendant_of(ours, theirs)? {
            return Ok(MergeOutcome::UpToDate);
        }
        if self.repo.graph_descendant_of(theirs, ours)? {
            return Ok(MergeOutcome::FastForward(theirs));
        }
        let (mut index, raw) = self.merge_index(ours, theirs)?;
        if raw.is_empty() {
            return Ok(MergeOutcome::Clean(self.commit_merge(&mut index, ours, theirs, author)?));
        }
        let mut out = Vec::new();
        for r in &raw {
            out.push(self.describe(r).map_err(|e| anyhow::anyhow!("{}: {e:#}", r.path.display()))?.0.preview());
        }
        Ok(MergeOutcome::Conflicted(out))
    }

    /// `resolve` gibi, ama kullanıcıya gösterilen çakışmalar hâlâ aynı değilse reddeder
    /// (kararlar hunk numarasına bağlı; değişmiş bir çakışmaya uygulanamaz).
    pub fn resolve_expecting(
        &self,
        theirs: Oid,
        expected: &[Conflict],
        resolutions: &[(PathBuf, Resolution)],
        author: &str,
    ) -> Result<Oid> {
        let now = match self.merge_with(theirs, author)? {
            MergeOutcome::Conflicted(c) => c,
            _ => vec![],
        };
        let key = |c: &Conflict| (c.path.clone(), c.kind.clone(), c.hunks.clone());
        if now.iter().map(key).collect::<Vec<_>>() != expected.iter().map(key).collect::<Vec<_>>() {
            anyhow::bail!("çakışma sen bakarken değişti; ekranı yenileyip tekrar seç");
        }
        self.resolve(theirs, resolutions, author)
    }

    /// Çakışmaları verilen kararlarla çözüp birleştirme commit'i oluşturur (HEAD'i ilerletmez).
    pub fn resolve(&self, theirs: Oid, resolutions: &[(PathBuf, Resolution)], author: &str) -> Result<Oid> {
        let ours = self.head().ok_or_else(|| anyhow::anyhow!("yerel geçmiş yok"))?;
        let (mut index, raw) = self.merge_index(ours, theirs)?;
        let map: HashMap<&Path, &Resolution> = resolutions.iter().map(|(p, r)| (p.as_path(), r)).collect();
        for r in &raw {
            let res = map
                .get(r.path.as_path())
                .ok_or_else(|| anyhow::anyhow!("çözülmemiş çakışma: {}", r.path.display()))?;
            let (c, segs) = self.describe(r).map_err(|e| anyhow::anyhow!("{}: {e:#}", r.path.display()))?;
            let gp = git_path(&r.path);
            let mode = r.ours.as_ref().or(r.theirs.as_ref()).map(|e| e.mode).unwrap_or(0o100644);
            index.conflict_remove(Path::new(&gp))?;
            let repo = &self.repo;
            let put = |index: &mut Index, path: &str, data: &[u8]| -> Result<()> {
                let entry = IndexEntry {
                    ctime: git2::IndexTime::new(0, 0),
                    mtime: git2::IndexTime::new(0, 0),
                    dev: 0,
                    ino: 0,
                    mode,
                    uid: 0,
                    gid: 0,
                    file_size: data.len() as u32,
                    id: repo.blob(data)?,
                    flags: 0,
                    flags_extended: 0,
                    path: path.as_bytes().to_vec(),
                };
                index.add(&entry)?;
                Ok(())
            };
            match res {
                Resolution::Text(choices) => {
                    if c.kind != ConflictKind::Text {
                        anyhow::bail!("{}: metin çözümü bu çakışma türüne uygulanamaz", r.path.display());
                    }
                    let mut content = render(&segs, choices)?;
                    let no_eol = |b: &Option<Vec<u8>>| b.as_ref().is_some_and(|v| !v.is_empty() && !v.ends_with(b"\n"));
                    if no_eol(&c.ours) && no_eol(&c.theirs) && content.ends_with('\n') {
                        content.pop();
                    }
                    put(&mut index, &gp, content.as_bytes())?;
                }
                Resolution::KeepOurs => {
                    if let Some(o) = &c.ours {
                        put(&mut index, &gp, o)?;
                    }
                }
                Resolution::KeepTheirs => {
                    if let Some(t) = &c.theirs {
                        put(&mut index, &gp, t)?;
                    }
                }
                Resolution::KeepBoth => match (&c.ours, &c.theirs) {
                    (Some(o), Some(t)) => {
                        put(&mut index, &gp, o)?;
                        let mut n = 1;
                        let mut name = both_name(&r.path);
                        while index.get_path(Path::new(&git_path(&name)), 0).is_some() {
                            n += 1;
                            name = numbered(&both_name(&r.path), n);
                        }
                        put(&mut index, &git_path(&name), t)?;
                    }
                    (Some(x), None) | (None, Some(x)) => put(&mut index, &gp, x)?,
                    (None, None) => {}
                },
            }
        }
        if index.has_conflicts() {
            anyhow::bail!("çözülmemiş çakışma kaldı");
        }
        self.commit_merge(&mut index, ours, theirs, author)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_name_keeps_extension() {
        assert_eq!(both_name(Path::new("a/logo.png")), PathBuf::from("a/logo (arkadaş).png"));
        assert_eq!(both_name(Path::new("Makefile")), PathBuf::from("Makefile (arkadaş)"));
    }
}
