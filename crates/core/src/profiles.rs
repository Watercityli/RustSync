//! Birden fazla ekip: her ekip kendi profil klasöründe (`profiles/<id>/`) bugünkü veri düzeniyle durur.
//! Kökteki `device.json` bilgisayarın kimliğini, profil listesini ve seçili profili tutar.
//! Aynı anda yalnızca seçili profilin motoru çalışır.

use crate::config::Settings;
use anyhow::{Context, Result};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const DEVICE_FILE: &str = "device.json";
const PROFILES_DIR: &str = "profiles";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: Uuid,
    /// Ekip adının önbelleği (profil kapalıyken listede göstermek için).
    #[serde(default)]
    pub team_name: Option<String>,
    /// En son seçildiği zaman (unix saniye).
    #[serde(default)]
    pub last_opened: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Windows'ta diskte şifreli durur (bkz. keyguard).
    #[serde(with = "crate::keyguard")]
    pub secret_key: [u8; 32],
    pub device_name: String,
    pub profiles: Vec<Profile>,
    pub active: Option<Uuid>,
}

impl Device {
    pub fn profile_mut(&mut self, id: Uuid) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn profile_dir(root: &Path, id: Uuid) -> PathBuf {
    root.join(PROFILES_DIR).join(id.to_string())
}

pub fn save(root: &Path, d: &Device) -> Result<()> {
    std::fs::create_dir_all(root)?;
    let tmp = root.join("device.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(d)?)?;
    std::fs::rename(&tmp, root.join(DEVICE_FILE))?;
    Ok(())
}

fn default_name() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "bilgisayar".into())
}

fn write_profile_settings(dir: &Path, d: &Device) -> Result<()> {
    if dir.join("settings.json").exists() {
        return Ok(());
    }
    let s = Settings { device_name: d.device_name.clone(), secret_key: d.secret_key, peer: None, folders: vec![], team: None, paused_until: None, up_limit_kbps: 0, down_limit_kbps: 0, control_trusted: vec![] };
    s.save(dir)
}

/// `device.json`'u yükler; yoksa eski (tek ekipli) düzeni bir profile taşır ya da ilk profili açar.
/// Taşıma yeniden adlandırmayla yapılır ve yarıda kesilirse bir sonraki çağrıda tamamlanır.
pub fn load_or_migrate(root: &Path) -> Result<Device> {
    std::fs::create_dir_all(root)?;
    let file = root.join(DEVICE_FILE);
    if file.exists() {
        let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?).context("device.json okunamadı")?;
        let migrate = crate::keyguard::needs_migration(&raw);
        let d: Device = serde_json::from_value(raw).context("device.json okunamadı")?;
        // Taşıma başarısız olsa bile uygulama açılır; anahtar zaten okundu.
        if migrate && save(root, &d).is_ok() {
            // Profillerin ayarlarında da aynı anahtarın düz kopyası duruyor; onları da şifreli yaz.
            for p in &d.profiles {
                let dir = profile_dir(root, p.id);
                if dir.join("settings.json").exists() {
                    let _ = Settings::load_or_create(&dir);
                }
            }
        }
        return Ok(d);
    }
    let pdir = root.join(PROFILES_DIR);
    // Yarıda kalmış bir taşıma varsa onun profil klasörüyle devam et.
    let existing: Vec<PathBuf> = std::fs::read_dir(&pdir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    let legacy: Vec<PathBuf> = std::fs::read_dir(root)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            n != DEVICE_FILE && n != PROFILES_DIR && n != "device.json.tmp"
        })
        .collect();
    anyhow::ensure!(existing.len() <= 1, "profiller klasörü beklenmedik durumda: {}", pdir.display());
    let (id, target) = match existing.as_slice() {
        [one] => {
            let id = one.file_name().and_then(|n| n.to_str()).and_then(|n| Uuid::parse_str(n).ok()).unwrap_or_else(Uuid::new_v4);
            (id, profile_dir(root, id))
        }
        _ => {
            let id = Uuid::new_v4();
            (id, profile_dir(root, id))
        }
    };
    std::fs::create_dir_all(&target)?;
    for item in legacy {
        let dest = target.join(item.file_name().unwrap());
        if dest.exists() {
            continue;
        }
        std::fs::rename(&item, &dest).with_context(|| format!("{} taşınamadı", item.display()))?;
    }
    // Kimlik eski ayarlardan gelir; hiç yoksa yeni kurulumdur.
    let (secret_key, device_name) = if target.join("settings.json").exists() {
        let s = Settings::load_or_create(&target)?;
        (s.secret_key, s.device_name)
    } else {
        let mut k = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut k);
        (k, default_name())
    };
    let d = Device { secret_key, device_name, profiles: vec![Profile { id, team_name: None, last_opened: now_secs() }], active: Some(id) };
    write_profile_settings(&target, &d)?;
    save(root, &d)?;
    Ok(d)
}

/// Boş bir profil açar (aynı kimlikle) ve listeye ekler. Seçili profili değiştirmez.
pub fn create_profile(root: &Path, d: &mut Device) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let dir = profile_dir(root, id);
    std::fs::create_dir_all(&dir)?;
    write_profile_settings(&dir, d)?;
    d.profiles.push(Profile { id, team_name: None, last_opened: now_secs() });
    save(root, d)?;
    Ok(id)
}

/// Profili listeden çıkarır ve klasörünü siler (geçmişler dahil). Senkronlanan klasörlere dokunmaz.
pub fn remove_profile(root: &Path, d: &mut Device, id: Uuid) -> Result<()> {
    d.profiles.retain(|p| p.id != id);
    if d.active == Some(id) {
        d.active = d.profiles.first().map(|p| p.id);
    }
    save(root, d)?;
    let dir = profile_dir(root, id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

/// Seçili profili değiştirir ve kaydeder.
pub fn set_active(root: &Path, d: &mut Device, id: Uuid) -> Result<()> {
    anyhow::ensure!(d.profiles.iter().any(|p| p.id == id), "böyle bir ekip yok");
    d.active = Some(id);
    if let Some(p) = d.profile_mut(id) {
        p.last_opened = now_secs();
    }
    save(root, d)
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

/// `path`'i `except` dışındaki bir profil senkronluyorsa o profili ve ekip adını döndürür.
pub fn folder_owner(root: &Path, d: &Device, path: &Path, except: Uuid) -> Option<(Uuid, Option<String>)> {
    for p in d.profiles.iter().filter(|p| p.id != except) {
        let file = profile_dir(root, p.id).join("settings.json");
        let Ok(bytes) = std::fs::read(&file) else { continue };
        let Ok(s) = serde_json::from_slice::<Settings>(&bytes) else { continue };
        if s.folders.iter().any(|f| same_path(&f.path, path)) {
            return Some((p.id, p.team_name.clone()));
        }
    }
    None
}
