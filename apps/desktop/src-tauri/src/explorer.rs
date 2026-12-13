//! Dosya Gezgini entegrasyonu: bir dosyaya sağ tıklayınca "RustSync: Sürüm geçmişi".
//!
//! Kayıt defterinde sadece kendi kullanıcımızın altına (HKCU) yazıyoruz, yönetici izni gerekmez.
//! Gezgin tıklayınca `RustSync.exe --gecmis "<dosya>"` çalıştırır; uygulama zaten açıksa tek örnek
//! eklentisi bu argümanları açık olana iletir, o da pencereyi öne getirip sürüm geçmişini açar.
//! Kaldırınca kurulum betiği (windows/hooks.nsh) anahtarı siler.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

pub const ARG: &str = "--gecmis";
pub const EVENT: &str = "gecmis-ac";

/// Uygulama Gezgin'den açıldıysa arayüz hazır olana kadar bekleyen yol.
#[derive(Default)]
pub struct PendingHistory(pub Mutex<Option<String>>);

/// Argümanlarda `--gecmis <yol>` varsa yolu döner.
pub fn history_arg(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == ARG)?;
    args.get(i + 1).filter(|p| !p.is_empty()).cloned()
}

/// Açık uygulamaya Gezgin'den yeni bir istek geldi: sakla ve arayüze haber ver.
pub fn open_from_args(app: &AppHandle, args: &[String]) -> bool {
    let Some(path) = history_arg(args) else { return false };
    if let Some(p) = app.try_state::<PendingHistory>() {
        *p.0.lock().unwrap() = Some(path.clone());
    }
    let _ = app.emit(EVENT, path);
    true
}

/// Arayüz açılınca bir kez sorar: "Gezgin'den bir dosya için mi açıldım?"
#[tauri::command]
pub fn take_pending_history(state: tauri::State<'_, PendingHistory>) -> Option<String> {
    state.0.lock().unwrap().take()
}

/// Sağ tık menüsünü kaydeder (her açılışta; .exe yeri güncellemeyle değişebilir). Sessizce çalışır.
pub fn register_context_menu() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Ok(exe) = std::env::current_exe() else { return };
        let exe = exe.to_string_lossy().into_owned();
        let key = r"HKCU\Software\Classes\*\shell\RustSync.Gecmis";
        let cmd = format!("\"{exe}\" {ARG} \"%1\"");
        let icon = format!("\"{exe}\",0");
        let entries: [(&str, Option<&str>, &str); 3] = [
            (key, Some("MUIVerb"), "RustSync: Sürüm geçmişi"),
            (key, Some("Icon"), &icon),
            (&format!(r"{key}\command"), None, &cmd),
        ];
        for (k, name, val) in entries {
            let mut c = std::process::Command::new("reg");
            c.args(["add", k]);
            match name {
                Some(n) => c.args(["/v", n]),
                None => c.arg("/ve"),
            };
            c.args(["/t", "REG_SZ", "/d", val, "/f"]).creation_flags(CREATE_NO_WINDOW);
            let _ = c.output();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_path_after_flag() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(history_arg(&a(&["rs.exe", "--gecmis", r"C:\a b\c.txt"])).as_deref(), Some(r"C:\a b\c.txt"));
        assert_eq!(history_arg(&a(&["rs.exe", "--hidden"])), None);
        assert_eq!(history_arg(&a(&["rs.exe", "--gecmis"])), None);
    }
}
