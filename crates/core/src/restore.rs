use std::path::{Path, PathBuf};

use git2::{ObjectType, Oid};

use crate::store::{git_path, Store, BRANCH};
use crate::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};
use crate::Result;

impl Store {
    /// Diskteki dosya `tree`'deki sürümle aynı mı (ikisinde de yoksa da aynı sayılır).
    fn disk_matches(&self, tree: &git2::Tree, rel: &Path) -> Result<bool> {
        let in_tree = tree.get_path(Path::new(&git_path(rel))).ok().map(|e| e.id());
        let on_disk = match std::fs::read(self.root().join(rel)) {
            Ok(d) => Some(Oid::hash_object(ObjectType::Blob, &d)?),
            Err(_) => None,
        };
        Ok(in_tree == on_disk)
    }

    fn checkout_new_commit(&self, tree_id: Oid, msg: &str, author: &str, sw: &SelfWrites) -> Result<Oid> {
        let head = self.head().ok_or_else(|| anyhow::anyhow!("geçmiş yok"))?;
        let head_c = self.repo.find_commit(head)?;
        let head_tree = head_c.tree()?;
        let new_tree = self.repo.find_tree(tree_id)?;
        let changed: Vec<PathBuf> = self
            .changes_between(Some(&head_tree), &new_tree)?
            .into_iter()
            .flat_map(|c| match c.kind {
                crate::store::ChangeKind::Renamed { from } => vec![c.path, from],
                _ => vec![c.path],
            })
            .collect();
        for rel in &changed {
            if !self.disk_matches(&head_tree, rel)? {
                anyhow::bail!("{} dosyasında henüz senkronlanmamış değişiklik var", rel.display());
            }
        }
        let sig = Store::signature(author)?;
        let id = self.repo.commit(None, &sig, &sig, msg, &new_tree, &[&head_c])?;
        let snap = snapshot(self.root(), &changed)?;
        match apply_tree(self, Some(head), id, &snap, sw)? {
            ApplyResult::Done => {
                self.repo.reference(BRANCH, id, true, "restore")?;
                Ok(id)
            }
            ApplyResult::Aborted { changed } => anyhow::bail!("{} geri yükleme sırasında değişti", changed.display()),
            ApplyResult::Pending(p) => anyhow::bail!("kilitli dosyalar: {:?}", p),
        }
    }

    /// Tek dosyayı `from` sürümüne döndürür; geçmişi silmez, yeni commit atar.
    pub fn restore_file(&mut self, from: Oid, path: &Path, author: &str, sw: &SelfWrites) -> Result<Oid> {
        let head = self.head().ok_or_else(|| anyhow::anyhow!("geçmiş yok"))?;
        let mut idx = git2::Index::new()?;
        idx.read_tree(&self.repo.find_commit(head)?.tree()?)?;
        let gp = git_path(path);
        let old = self.repo.find_commit(from)?.tree()?;
        match old.get_path(Path::new(&gp)) {
            Ok(e) => {
                let entry = git2::IndexEntry {
                    ctime: git2::IndexTime::new(0, 0),
                    mtime: git2::IndexTime::new(0, 0),
                    dev: 0,
                    ino: 0,
                    mode: e.filemode() as u32,
                    uid: 0,
                    gid: 0,
                    file_size: 0,
                    id: e.id(),
                    flags: 0,
                    flags_extended: 0,
                    path: gp.as_bytes().to_vec(),
                };
                idx.add(&entry)?;
            }
            Err(_) => {
                let _ = idx.remove_path(Path::new(&gp));
            }
        }
        let tree = idx.write_tree_to(&self.repo)?;
        self.checkout_new_commit(tree, &format!("{author}: {gp} geri yüklendi"), author, sw)
    }

    /// Tüm klasörü `from` sürümüne döndürür; geçmişi silmez, yeni commit atar.
    pub fn restore_all(&mut self, from: Oid, author: &str, sw: &SelfWrites) -> Result<Oid> {
        let tree = self.repo.find_commit(from)?.tree_id();
        self.checkout_new_commit(tree, &format!("{author}: klasör geri yüklendi"), author, sw)
    }
}
