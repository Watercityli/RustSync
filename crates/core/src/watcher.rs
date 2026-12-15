use std::path::{Path, PathBuf};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc::UnboundedSender;

use crate::Result;

/// Klasörü özyinelemeli izler ve değişen yolları (kökten göreli) kanala gönderir.
/// Filtreleme (hariç tutma, kendi yazdıklarımız) motorda yapılır.
pub struct FolderWatcher {
    _w: RecommendedWatcher,
}

pub fn watch(root: &Path, tx: UnboundedSender<PathBuf>) -> Result<FolderWatcher> {
    let base = root.to_path_buf();
    // macOS'ta /var gibi yollar aslında /private/var'a bağlantı; FSEvents olayları gerçek yolla gelir.
    // İki halini de tanıyalım ki değişiklik gözden kaçmasın.
    let real = std::fs::canonicalize(root).ok().filter(|r| r != &base);
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        if ev.need_rescan() || ev.paths.is_empty() {
            // Boş yol = "tam tarama gerekli" işareti.
            let _ = tx.send(PathBuf::new());
            return;
        }
        for p in ev.paths {
            let rel = p.strip_prefix(&base).ok().or_else(|| real.as_ref().and_then(|r| p.strip_prefix(r).ok()));
            if let Some(rel) = rel {
                if !rel.as_os_str().is_empty() {
                    let _ = tx.send(rel.to_path_buf());
                }
            }
        }
    })?;
    w.watch(root, RecursiveMode::Recursive)?;
    Ok(FolderWatcher { _w: w })
}
