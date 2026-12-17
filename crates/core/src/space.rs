//! Disk dolu koruması.
//!
//! Karşıdan gelen değişikliği klasöre yazmadan önce diskte yer var mı diye bakıyoruz. Yoksa hiçbir dosyaya
//! dokunmadan duruyoruz: yarım yazılmış dosya, geride kalan geçici dosya ya da "bir kısmı geldi bir kısmı
//! gelmedi" hâli olmasın. Klasör "Diskte yer yok" durumuna geçer, biraz yer açılınca kendiliğinden devam eder.
//!
//! Yazarken disk yine de dolarsa (başka bir program o arada yer kaptıysa) işletim sisteminin "disk dolu"
//! hatasını da aynı duruma çeviriyoruz, kullanıcı anlamsız bir hata yerine ne olduğunu görsün.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Yazdıktan sonra diskte en az bu kadar boş yer kalsın; sistem ve öbür programlar nefes alsın.
pub const RESERVE: u64 = 64 * 1024 * 1024;

/// Diskte yer yok. `need` bu senkronun yazacağı bayt (bilinmiyorsa 0), `free` o anki boş yer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskFull {
    pub need: u64,
    pub free: u64,
}

impl std::fmt::Display for DiskFull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.need == 0 {
            write!(f, "Diskte yer kalmadı. Biraz yer açınca senkron kendiliğinden devam eder.")
        } else {
            write!(
                f,
                "Diskte yer kalmadı: bu senkron için {} gerekiyor, {} boş. Biraz yer açınca kendiliğinden devam eder.",
                human(self.need + RESERVE),
                human(self.free)
            )
        }
    }
}

impl std::error::Error for DiskFull {}

/// Testler için: belli bir klasörün altında boş yeri elle ayarlamak (gerçekten diski doldurmayalım diye).
/// Yol önekine göre çalışıyor ki aynı testteki öbür bilgisayarın klasörü etkilenmesin.
static OVERRIDE: Mutex<Option<HashMap<PathBuf, u64>>> = Mutex::new(None);

#[doc(hidden)]
pub fn set_free_space_for_tests(under: &Path, free: Option<u64>) {
    let mut o = OVERRIDE.lock().unwrap();
    let map = o.get_or_insert_with(HashMap::new);
    match free {
        Some(n) => map.insert(under.to_path_buf(), n),
        None => map.remove(under),
    };
}

/// Bu yolun bulunduğu diskte ne kadar boş yer var? Öğrenemezsek `None` (o zaman engellemiyoruz).
pub fn free_space(path: &Path) -> Option<u64> {
    if let Some(map) = OVERRIDE.lock().unwrap().as_ref() {
        if let Some((_, n)) = map.iter().filter(|(p, _)| path.starts_with(p)).max_by_key(|(p, _)| p.as_os_str().len()) {
            return Some(*n);
        }
    }
    // Yol henüz yoksa (yeni alt klasör) var olan ilk üst klasöre bak.
    let mut p = Some(path);
    while let Some(cur) = p {
        if cur.exists() {
            return fs4::available_space(cur).ok();
        }
        p = cur.parent();
    }
    None
}

/// `need` bayt yazmaya yer var mı? Yoksa `DiskFull`. Hiç yazılmayacaksa (sadece silme) her zaman geçer.
pub fn ensure(path: &Path, need: u64) -> Result<(), DiskFull> {
    if need == 0 {
        return Ok(());
    }
    match free_space(path) {
        Some(free) if free < need.saturating_add(RESERVE) => Err(DiskFull { need, free }),
        _ => Ok(()),
    }
}

/// İşletim sistemi "disk dolu" mu dedi? (Linux/macOS ENOSPC, Windows ERROR_DISK_FULL ve benzerleri.)
pub fn is_full_error(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::StorageFull || e.kind() == std::io::ErrorKind::QuotaExceeded
}

/// Bir hatanın içinde disk dolu durumu var mı? Varsa ayrıntısıyla döner.
pub fn disk_full(e: &anyhow::Error) -> Option<DiskFull> {
    if let Some(d) = e.downcast_ref::<DiskFull>() {
        return Some(*d);
    }
    e.chain().find_map(|c| {
        if let Some(d) = c.downcast_ref::<DiskFull>() {
            return Some(*d);
        }
        c.downcast_ref::<std::io::Error>().filter(|io| is_full_error(io)).map(|_| DiskFull { need: 0, free: 0 })
    })
}

/// "1,5 GB" gibi okunur boyut (Türkçe ondalık virgülüyle).
pub fn human(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i]).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_sizes() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1,5 KB");
        assert_eq!(human(64 * 1024 * 1024), "64,0 MB");
        assert_eq!(human(300 * 1024 * 1024), "300 MB");
    }

    #[test]
    fn only_writes_need_space_and_errors_are_recognized() {
        let d = tempfile::tempdir().unwrap();
        set_free_space_for_tests(d.path(), Some(10 * 1024 * 1024));
        // Sadece silme: yer gerekmez, disk dolu olsa bile geçer (silmek zaten yer açar).
        assert!(ensure(d.path(), 0).is_ok());
        let err = ensure(&d.path().join("yeni/alt"), 1).unwrap_err();
        assert_eq!(err.free, 10 * 1024 * 1024);
        // Bağlamla sarılmış hata da tanınır; işletim sisteminin "disk dolu" hatası da.
        let wrapped = anyhow::Error::new(err).context("diske uygulama");
        assert_eq!(disk_full(&wrapped), Some(err));
        let io = anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::StorageFull)).context("yazma");
        assert_eq!(disk_full(&io), Some(DiskFull { need: 0, free: 0 }));
        assert_eq!(disk_full(&anyhow::anyhow!("başka bir şey")), None);
        set_free_space_for_tests(d.path(), None);
        // Gerçek disk: geçici klasörde 1 bayta yer vardır.
        assert!(ensure(d.path(), 1).is_ok());
    }
}
