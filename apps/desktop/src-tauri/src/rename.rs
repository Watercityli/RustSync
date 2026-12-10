//! OtonomSync'ten RustSync'e geçiş: veri klasörü, eski kurulum ve Windows açılışında başlatma.

use std::path::PathBuf;

/// Uygulamanın veri klasörü. Eski `%APPDATA%\OtonomSync` varsa ilk açılışta `RustSync` adıyla taşınır
/// (aynı diskte yeniden adlandırma; geçmişler kopyalanmaz). Taşınamazsa (ör. eski sürüm hâlâ açık)
/// eski klasörle devam edilir ve bir sonraki açılışta yeniden denenir.
pub fn data_dir() -> PathBuf {
    for var in ["RUSTSYNC_DATA_DIR", "OTONOMSYNC_DATA_DIR"] {
        if let Ok(d) = std::env::var(var) {
            return PathBuf::from(d);
        }
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let new = base.join("RustSync");
    let old = base.join("OtonomSync");
    if !new.exists() && old.exists() && std::fs::rename(&old, &new).is_err() {
        return old;
    }
    new
}

/// Güncellemeyle RustSync ayrı bir uygulama olarak kurulduğu için eski OtonomSync kurulumunu kaldırır
/// ve "Windows açılınca başlat" ayarını yeni uygulamaya aktarır. Veriler zaten taşınmışsa çalışır.
#[cfg(windows)]
pub fn cleanup_old_install(app: &tauri::AppHandle) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use tauri_plugin_autostart::ManagerExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    if std::env::var("RUSTSYNC_DATA_DIR").is_ok() || std::env::var("OTONOMSYNC_DATA_DIR").is_ok() {
        return;
    }
    // Veri hâlâ eski klasördeyse (taşınamadı) eski uygulamaya dokunma.
    if dirs::data_dir().map(|d| d.join("OtonomSync").exists()).unwrap_or(true) {
        return;
    }
    let had_autostart = Command::new("reg")
        .args(["query", RUN, "/v", "OtonomSync"])
        .creation_flags(NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if had_autostart {
        let _ = Command::new("reg").args(["delete", RUN, "/v", "OtonomSync", "/f"]).creation_flags(NO_WINDOW).output();
        let _ = app.autolaunch().enable();
    }
    let Some(local) = dirs::data_local_dir() else { return };
    let old_dir = local.join("OtonomSync");
    let uninstaller = old_dir.join("uninstall.exe");
    let running_from_old = std::env::current_exe().map(|p| p.starts_with(&old_dir)).unwrap_or(true);
    if uninstaller.exists() && !running_from_old {
        // Sessiz kaldırma: kısayolları ve "Uygulamalar" kaydını siler; veriye dokunmaz.
        let _ = Command::new(&uninstaller).arg("/S").creation_flags(NO_WINDOW).spawn();
    }
}

#[cfg(not(windows))]
pub fn cleanup_old_install(_app: &tauri::AppHandle) {}
