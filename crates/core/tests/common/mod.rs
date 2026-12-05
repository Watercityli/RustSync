#![allow(dead_code)]
use std::path::{Path, PathBuf};

use otonomsync_core::ignore::IgnoreMatcher;
use otonomsync_core::store::Store;
use tempfile::TempDir;

pub struct Fx {
    pub _tmp: TempDir,
    pub work: PathBuf,
    pub gitdir: PathBuf,
    pub store: Store,
    pub ign: IgnoreMatcher,
}

impl Fx {
    pub fn new() -> Fx {
        let tmp = tempfile::tempdir().unwrap();
        let work = tmp.path().join("work");
        let gitdir = tmp.path().join("data/repo.git");
        std::fs::create_dir_all(&work).unwrap();
        let store = Store::open_or_init(&gitdir, &work).unwrap();
        let ign = IgnoreMatcher::new(&work).unwrap();
        Fx { _tmp: tmp, work, gitdir, store, ign }
    }

    pub fn write(&self, rel: &str, content: &str) {
        let p = self.work.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }

    pub fn read(&self, rel: &str) -> Option<String> {
        std::fs::read_to_string(self.work.join(rel)).ok()
    }

    pub fn rm(&self, rel: &str) {
        std::fs::remove_file(self.work.join(rel)).unwrap();
    }

    pub fn commit(&mut self, rels: &[&str]) -> Option<git2::Oid> {
        let paths: Vec<PathBuf> = rels.iter().map(PathBuf::from).collect();
        self.store.commit_paths(&paths, &self.ign, "test").unwrap()
    }
}

pub fn p(s: &str) -> &Path {
    Path::new(s)
}

/// HEAD'i değiştirmeden, `parent` üzerine (üst düzey) dosya değişiklikleri içeren bir commit üretir.
/// "Karşı taraf" commit'lerini simüle etmek için.
pub fn fake_commit(store: &Store, parent: Option<git2::Oid>, files: &[(&str, Option<&[u8]>)]) -> git2::Oid {
    let repo = store.repo();
    let base_tree = parent.map(|p| repo.find_commit(p).unwrap().tree().unwrap());
    let mut tb = repo.treebuilder(base_tree.as_ref()).unwrap();
    for (name, content) in files {
        match content {
            Some(c) => {
                let b = repo.blob(c).unwrap();
                tb.insert(name, b, 0o100644).unwrap();
            }
            None => {
                tb.remove(name).unwrap();
            }
        }
    }
    let tree = repo.find_tree(tb.write().unwrap()).unwrap();
    let sig = git2::Signature::now("arkadas", "a@otonomsync").unwrap();
    let parents: Vec<git2::Commit> = parent.iter().map(|p| repo.find_commit(*p).unwrap()).collect();
    let pr: Vec<&git2::Commit> = parents.iter().collect();
    repo.commit(None, &sig, &sig, "theirs", &tree, &pr).unwrap()
}
