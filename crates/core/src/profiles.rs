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
    crate::config::yaz_yedekli(&root.join(DEVICE_FILE), &serde_json::to_vec_pretty(d)?)
}

/// device.json da yedeği de okunamıyorsa (elektrik kesintisi gibi) kimliği profillerden geri kur:
/// her profilin settings.json'unda aynı anahtar ve cihaz adı duruyor. Böylece ekipten düşmeden açılır.
fn profillerden_kur(root: &Path) -> Option<Device> {
    let mut dirs: Vec<(PathBuf, std::time::SystemTime)> = std::fs::read_dir(root.join(PROFILES_DIR))
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let t = e.path().join("settings.json").metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            (e.path(), t)
        })
        .collect();
    // En son kullanılan profil seçili olsun.
    dirs.sort_by(|a, b| b.1.cmp(&a.1));
    let mut kimlik: Option<([u8; 32], String)> = None;
    let mut profiles = Vec::new();
    for (dir, t) in &dirs {
        let Some(id) = dir.file_name().and_then(|n| n.to_str()).and_then(|n| Uuid::parse_str(n).ok()) else { continue };
        let Ok(v) = crate::config::oku_yedekli(&dir.join("settings.json")) else { continue };
        let Ok(s) = serde_json::from_value::<Settings>(v) else { continue };
        if kimlik.is_none() {
            kimlik = Some((s.secret_key, s.device_name.clone()));
        }
        let last_opened = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        // Ekip adı önbelleği profil açılınca yeniden dolar.
        profiles.push(Profile { id, team_name: None, last_opened });
    }
    let (secret_key, device_name) = kimlik?;
    let active = profiles.first().map(|p| p.id);
    Some(Device { secret_key, device_name, profiles, active })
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
    // device.json yoksa ama yedeği varsa (adı değiştirilirken kesildi) yedekten devam; taşıma sanmayalım.
    if file.exists() || root.join("device.json.bak").exists() {
        let raw = match crate::config::oku_yedekli(&file) {
            Ok(v) => v,
            Err(e) => {
                let Some(d) = profillerden_kur(root) else { return Err(e.context("device.json okunamadı")) };
                let _ = std::fs::rename(&file, root.join("device.json.bozuk"));
                save(root, &d)?;
                return Ok(d);
            }
        };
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
            n != PROFILES_DIR && !n.starts_with(DEVICE_FILE)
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

#[cfg(test)]
mod bozuk_dosya_testleri {
    use super::*;

    #[test]
    fn yarim_kalan_device_json_yedekten_doner() {
        let dir = tempfile::tempdir().unwrap();
        let d = load_or_migrate(dir.path()).unwrap();
        let mut d2 = d.clone();
        create_profile(dir.path(), &mut d2).unwrap();
        // Elektrik kesildi: dosya yarım kaldı.
        let f = dir.path().join(DEVICE_FILE);
        let b = std::fs::read(&f).unwrap();
        std::fs::write(&f, &b[..b.len() / 3]).unwrap();
        let geri = load_or_migrate(dir.path()).unwrap();
        assert_eq!(geri.secret_key, d.secret_key);
        assert!(dir.path().join("device.json.bozuk").exists());
    }

    #[test]
    fn yedek_de_yoksa_kimlik_profillerden_kurulur() {
        let dir = tempfile::tempdir().unwrap();
        let d = load_or_migrate(dir.path()).unwrap();
        std::fs::write(dir.path().join(DEVICE_FILE), b"").unwrap();
        let _ = std::fs::remove_file(dir.path().join("device.json.bak"));
        let geri = load_or_migrate(dir.path()).unwrap();
        assert_eq!(geri.secret_key, d.secret_key, "anahtar değişirse ekipten düşer");
        assert_eq!(geri.device_name, d.device_name);
        assert_eq!(geri.profiles.iter().map(|p| p.id).collect::<Vec<_>>(), d.profiles.iter().map(|p| p.id).collect::<Vec<_>>());
        assert_eq!(geri.active, d.active);
    }

    #[test]
    fn bozuk_settings_json_yedekten_doner() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load_or_create(dir.path()).unwrap();
        let mut s2 = s.clone();
        s2.up_limit_kbps = 77;
        s2.save(dir.path()).unwrap();
        s2.down_limit_kbps = 55;
        s2.save(dir.path()).unwrap();
        std::fs::write(dir.path().join("settings.json"), b"{\"device_na").unwrap();
        let geri = Settings::load_or_create(dir.path()).unwrap();
        assert_eq!(geri.secret_key, s.secret_key);
        assert_eq!(geri.up_limit_kbps, 77);
        // Yerine sağlam hali kondu, bir dahaki açılışta da okunur.
        assert_eq!(Settings::load_or_create(dir.path()).unwrap().up_limit_kbps, 77);
    }
}
