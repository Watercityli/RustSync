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
    if !new.exists() && old.exists() {
        // Güncellemeden hemen sonra eski uygulama ya da virüs tarayıcı klasörü kısa süre tutabilir.
        let mut moved = false;
        for _ in 0..20 {
            if std::fs::rename(&old, &new).is_ok() {
                moved = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        if !moved {
            return old;
        }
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
    // Eski uygulamanın Windows açılışında başlaması her durumda durdurulur (veriyi paylaşmasınlar).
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
    if !uninstaller.exists() || running_from_old {
        return;
    }
    // Eski uygulama hâlâ açıksa kaldırma; bir sonraki açılışta tekrar denenir.
    let old_running = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq otonomsync.exe", "/NH"])
        .creation_flags(NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("otonomsync.exe"))
        .unwrap_or(true);
    if old_running {
        return;
    }
    // Güncelleme yalnızca var olan kısayolları yeniler; RustSync adıyla hiç kısayol yoktur.
    // Eski kısayollar kaldırılmadan önce yenilerini oluştur.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(programs) = dirs::data_dir().map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs")) {
            let lnk = programs.join("RustSync.lnk");
            if !lnk.exists() {
                make_shortcut(&lnk, &exe);
            }
        }
        if let Some(desk) = dirs::desktop_dir() {
            if desk.join("OtonomSync.lnk").exists() && !desk.join("RustSync.lnk").exists() {
                make_shortcut(&desk.join("RustSync.lnk"), &exe);
            }
        }
    }
    {
        // Sessiz kaldırma: kısayolları ve "Uygulamalar" kaydını siler; veriye dokunmaz.
        let _ = Command::new(&uninstaller).arg("/S").creation_flags(NO_WINDOW).spawn();
    }
}

#[cfg(windows)]
fn make_shortcut(lnk: &std::path::Path, target: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    let q = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        q(lnk),
        q(target),
        target.parent().map(q).unwrap_or_default()
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(0x0800_0000)
        .output();
}

#[cfg(not(windows))]
pub fn cleanup_old_install(_app: &tauri::AppHandle) {}
