use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::Result;

pub const IGNORE_FILE: &str = ".otonomsyncignore";
pub const DEFAULT_IGNORES: &[&str] = &[
    "node_modules/", "target/", "build/", "dist/", ".git/", "*.tmp", ".vs/", ".idea/",
    "desktop.ini", "Thumbs.db", "~$*", ".otonomsync-tmp-*",
    // Sürekli yeniden üretilen önbellekler (her çalıştırmada değişir, senkronu boşuna meşgul eder).
    // Açık SQLite veritabanlarının geçici günlükleri (kopyalanırsa karşıda veritabanını bozar).
    "*.db-wal", "*.db-shm", "*.db-journal", "*.sqlite-wal", "*.sqlite-shm", "*.sqlite-journal",
    "*.sqlite3-wal", "*.sqlite3-shm", "*.sqlite3-journal", "*.db3-wal", "*.db3-shm", "*.db3-journal",
    "__pycache__/", "*.pyc", ".pytest_cache/", ".mypy_cache/", ".ruff_cache/", ".venv/", "venv/", ".next/", ".turbo/",
];

/// Bir yolun neden hariç tutulduğu.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct IgnoreReason {
    /// Eşleşen kural (ör. `node_modules/`).
    pub rule: String,
    /// Varsayılan kural mı (kullanıcı dosyasında değil).
    pub default: bool,
}

pub struct IgnoreMatcher {
    root: PathBuf,
    gi: Gitignore,
}

impl IgnoreMatcher {
    pub fn new(root: &Path) -> Result<Self> {
        let mut m = Self { root: root.to_path_buf(), gi: Gitignore::empty() };
        m.reload()?;
        Ok(m)
    }

    pub fn reload(&mut self) -> Result<()> {
        let mut b = GitignoreBuilder::new(&self.root);
        for pat in DEFAULT_IGNORES {
            b.add_line(None, pat)?;
        }
        let user = self.root.join(IGNORE_FILE);
        if user.exists() {
            if let Some(e) = b.add(&user) {
                return Err(e.into());
            }
        }
        self.gi = b.build()?;
        Ok(())
    }

    /// `rel` kökten göreli yol.
    pub fn is_ignored(&self, rel: &Path, is_dir: bool) -> bool {
        self.gi.matched_path_or_any_parents(rel, is_dir).is_ignore()
    }

    /// Hariç tutuluyorsa hangi kural yüzünden.
    pub fn why(&self, rel: &Path, is_dir: bool) -> Option<IgnoreReason> {
        match self.gi.matched_path_or_any_parents(rel, is_dir) {
            ignore::Match::Ignore(g) => Some(IgnoreReason { rule: g.original().to_string(), default: g.from().is_none() }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn ignores_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let m = IgnoreMatcher::new(dir.path()).unwrap();
        for p in ["node_modules/a.js", "target/x", ".git/HEAD", "desktop.ini", "~$doc.docx", "a.tmp", "sub/Thumbs.db"] {
            assert!(m.is_ignored(Path::new(p), false), "{p} ignored olmalı");
        }
        assert!(m.is_ignored(Path::new("node_modules"), true));
        assert!(!m.is_ignored(Path::new("src/main.rs"), false));
    }

    #[test]
    fn explains_why_a_path_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".otonomsyncignore"), "*.log\n!keep.log\n").unwrap();
        let m = IgnoreMatcher::new(dir.path()).unwrap();
        assert_eq!(m.why(Path::new("a/out.log"), false), Some(IgnoreReason { rule: "*.log".into(), default: false }));
        assert_eq!(m.why(Path::new("keep.log"), false), None, "ters kural yeniden dahil eder");
        assert_eq!(m.why(Path::new("x/__pycache__/m.pyc"), false).map(|r| r.default), Some(true));
        assert_eq!(m.why(Path::new("src/main.rs"), false), None);
    }

    #[test]
    fn ignores_user_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".otonomsyncignore"), "*.log\n").unwrap();
        let mut m = IgnoreMatcher::new(dir.path()).unwrap();
        assert!(m.is_ignored(Path::new("out.log"), false));
        std::fs::write(dir.path().join(".otonomsyncignore"), "").unwrap();
        m.reload().unwrap();
        assert!(!m.is_ignored(Path::new("out.log"), false));
    }
}
