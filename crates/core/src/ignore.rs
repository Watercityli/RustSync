use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::Result;

pub const IGNORE_FILE: &str = ".otonomsyncignore";
pub const DEFAULT_IGNORES: &[&str] = &[
    "node_modules/", "target/", "build/", "dist/", ".git/", "*.tmp", ".vs/", ".idea/",
    "desktop.ini", "Thumbs.db", "~$*", ".otonomsync-tmp-*",
];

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
