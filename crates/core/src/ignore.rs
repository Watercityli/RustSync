use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::Result;

pub const IGNORE_FILE: &str = ".rustsyncignore";
/// RustSync dönemindeki ad; varsa kuralları hâlâ geçerli.
pub const LEGACY_IGNORE_FILE: &str = ".otonomsyncignore";

/// Klasör kökündeki kural dosyası mı (yeni ya da eski ad).
pub fn is_ignore_file(rel: &Path) -> bool {
    rel.parent().is_none_or(|p| p.as_os_str().is_empty())
        && rel.file_name().map(|n| n == IGNORE_FILE || n == LEGACY_IGNORE_FILE).unwrap_or(false)
}

/// Kuralların yazılacağı dosya: yalnızca eski ad varsa o, yoksa yeni ad.
pub fn ignore_file_for(root: &Path) -> PathBuf {
    let new = root.join(IGNORE_FILE);
    let old = root.join(LEGACY_IGNORE_FILE);
    if !new.exists() && old.exists() { old } else { new }
}
pub const DEFAULT_IGNORES: &[&str] = &[
    "node_modules/", "target/", "build/", "dist/", ".git/", "*.tmp", ".vs/", ".idea/",
    "desktop.ini", "Thumbs.db", "~$*", ".rustsync-tmp-*", ".otonomsync-tmp-*",
    // Sürekli yeniden üretilen önbellekler (her çalıştırmada değişir, senkronu boşuna meşgul eder).
    // Açık SQLite veritabanlarının geçici günlükleri (kopyalanırsa karşıda veritabanını bozar).
    "*.db-wal", "*.db-shm", "*.db-journal", "*.sqlite-wal", "*.sqlite-shm", "*.sqlite-journal",
    "*.sqlite3-wal", "*.sqlite3-shm", "*.sqlite3-journal", "*.db3-wal", "*.db3-shm", "*.db3-journal",
    "__pycache__/", "*.pyc", ".pytest_cache/", ".mypy_cache/", ".ruff_cache/", ".venv/", "venv/", ".next/", ".turbo/",
];

/// Takım alanı için: sadece bizim geçici dosyalarımız. Orada her dosyayı uygulama yazıyor; varsayılan liste
/// (`*.tmp`, `*.pyc`, `*.db-wal`...) sohbete gönderilen eki sessizce yutuyordu, ek karşıya hiç gitmiyordu.
pub const INTERNAL_IGNORES: &[&str] = &[".git/", ".rustsync-tmp-*", ".otonomsync-tmp-*"];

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
    /// Seçici senkron: sadece bu bilgisayarda dışarıda bırakılan yollar (`dir/` ya da `dosya`).
    local: Vec<String>,
    defaults: &'static [&'static str],
}

/// `rel` yerel olarak dışarıda bırakılan bir yol mu (kendisi ya da üst klasörlerinden biri)?
pub fn locally_excluded(local: &[String], rel: &Path) -> bool {
    if local.is_empty() {
        return false;
    }
    let r = rel.to_string_lossy().replace('\\', "/");
    let r = r.trim_matches('/');
    local.iter().any(|e| {
        let e = e.trim_matches('/');
        !e.is_empty() && (r == e || r.starts_with(&format!("{e}/")))
    })
}

impl IgnoreMatcher {
    pub fn new(root: &Path) -> Result<Self> {
        let mut m = Self { root: root.to_path_buf(), gi: Gitignore::empty(), local: Vec::new(), defaults: DEFAULT_IGNORES };
        m.reload()?;
        Ok(m)
    }

    /// Takım alanının eşleştiricisi: kullanıcı kuralı yok, sadece kendi geçici dosyalarımız.
    pub fn internal(root: &Path) -> Self {
        let mut b = GitignoreBuilder::new(root);
        for pat in INTERNAL_IGNORES {
            let _ = b.add_line(None, pat);
        }
        Self { root: root.to_path_buf(), gi: b.build().unwrap_or_else(|_| Gitignore::empty()), local: Vec::new(), defaults: INTERNAL_IGNORES }
    }

    pub fn reload(&mut self) -> Result<()> {
        let mut b = GitignoreBuilder::new(&self.root);
        for pat in self.defaults {
            b.add_line(None, pat)?;
        }
        if std::ptr::eq(self.defaults, INTERNAL_IGNORES) {
            // Takım alanında kullanıcı kural dosyası okunmaz.
            self.gi = b.build()?;
            return Ok(());
        }
        for name in [LEGACY_IGNORE_FILE, IGNORE_FILE] {
            let user = self.root.join(name);
            let Ok(text) = std::fs::read_to_string(&user) else { continue };
            // Satır satır ekliyoruz: eskiden tek bir bozuk kural ("a[" gibi) bütün dosyayı geçersiz
            // sayıyordu, klasör açılışta hiç yüklenmiyordu ya da yeni kurallar sessizce uygulanmıyordu.
            // Bozuk satırı atlayıp gerisini uyguluyoruz.
            for line in text.lines() {
                // Bozuk satır sessizce atlanıyor; kaydederken arayüz zaten uyarıyor (hatali_satirlar).
                let _ = b.add_line(Some(user.clone()), line);
            }
        }
        self.gi = b.build()?;
        Ok(())
    }

    /// Kural metnindeki geçersiz satırlar (kaydetmeden önce kullanıcıya söylemek için).
    pub fn hatali_satirlar(text: &str) -> Vec<String> {
        text.lines()
            .filter(|l| {
                let mut b = GitignoreBuilder::new("/");
                b.add_line(None, l).is_err() || b.build().is_err()
            })
            .map(|l| l.trim().to_string())
            .collect()
    }

    /// Seçici senkron listesini ayarlar (kural dosyası yeniden yüklenince korunur).
    pub fn set_local(&mut self, local: Vec<String>) {
        self.local = local;
    }

    /// `rel` kökten göreli yol.
    pub fn is_ignored(&self, rel: &Path, is_dir: bool) -> bool {
        locally_excluded(&self.local, rel) || self.gi.matched_path_or_any_parents(rel, is_dir).is_ignore()
    }

    /// Hariç tutuluyorsa hangi kural yüzünden.
    pub fn why(&self, rel: &Path, is_dir: bool) -> Option<IgnoreReason> {
        if locally_excluded(&self.local, rel) {
            return Some(IgnoreReason { rule: "bu bilgisayarda indirilmiyor".into(), default: false });
        }
        match self.gi.matched_path_or_any_parents(rel, is_dir) {
            ignore::Match::Ignore(g) => Some(IgnoreReason { rule: g.original().to_string(), default: g.from().is_none() }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_legacy_ignore_files_both_apply() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".rustsyncignore"), "*.log\n").unwrap();
        std::fs::write(dir.path().join(".otonomsyncignore"), "out/\n").unwrap();
        let m = IgnoreMatcher::new(dir.path()).unwrap();
        assert!(m.is_ignored(Path::new("a.log"), false));
        assert!(m.is_ignored(Path::new("out"), true));
        assert!(m.is_ignored(Path::new(".rustsync-tmp-1"), false));
        assert!(m.is_ignored(Path::new(".otonomsync-tmp-1"), false));
        assert!(is_ignore_file(Path::new(".rustsyncignore")) && is_ignore_file(Path::new(".otonomsyncignore")));
        assert!(!is_ignore_file(Path::new("sub/.rustsyncignore")));
        assert_eq!(ignore_file_for(dir.path()), dir.path().join(".rustsyncignore"));
    }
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
    fn team_area_keeps_every_attachment() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = IgnoreMatcher::internal(dir.path());
        for p in ["attachments/ab/0001-rapor.tmp", "attachments/ab/0002-x.pyc", "attachments/ab/0003-veri.db-wal", "attachments/ab/0004-desktop.ini"] {
            assert!(!m.is_ignored(Path::new(p), false), "{p} takım alanında atlanmamalı");
        }
        assert!(m.is_ignored(Path::new(".rustsync-tmp-1"), false), "kendi geçici dosyamız yine atlanır");
        m.reload().unwrap();
        assert!(!m.is_ignored(Path::new("a.tmp"), false), "yeniden yüklemede varsayılanlar geri gelmez");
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

#[cfg(test)]
mod hatali_kural {
    use super::*;
    #[test]
    fn bozuk_satir_digerlerini_bozmaz() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(IGNORE_FILE), "*.log\na[\n**/{x\nout/\n").unwrap();
        let m = IgnoreMatcher::new(dir.path());
        assert!(m.is_ok(), "bozuk tek satır yüzünden klasör açılamıyor: {:?}", m.err());
        let m = m.unwrap();
        assert!(m.is_ignored(Path::new("a.log"), false));
        assert!(m.is_ignored(Path::new("out"), true));
        assert_eq!(IgnoreMatcher::hatali_satirlar("*.log\na[\n**/{x\nout/"), vec!["**/{x".to_string()]);
    }
}
