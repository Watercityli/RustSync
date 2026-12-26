use std::path::{Path, PathBuf};

use rand::RngCore;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderConfig {
    pub id: Uuid,
    pub path: PathBuf,
    pub debounce_secs: u64,
    pub max_wait_secs: u64,
    /// Kapalıyken hiçbir şey kendiliğinden gitmez ya da gelmez; sadece "Senkronla" ile.
    #[serde(default = "yes")]
    pub auto_sync: bool,
    /// Seçici senkron: yalnızca bu bilgisayarda dışarıda bırakılan yollar (klasörler `/` ile biter).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_exclude: Vec<LocalExclude>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalExclude {
    pub path: String,
    /// Dışarıda bırakıldığı an (unix sn): geri alınınca bu andan sonra değiştirilmemiş yerel kopyalar güncellenir.
    pub at: i64,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamConfig {
    pub id: Uuid,
}

impl FolderConfig {
    pub fn new(path: PathBuf) -> Self {
        Self { id: Uuid::new_v4(), path, debounce_secs: 20, max_wait_secs: 120, auto_sync: true, local_exclude: vec![] }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerInfo {
    pub node_id: [u8; 32],
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub device_name: String,
    /// Windows'ta diskte şifreli durur (bkz. keyguard).
    #[serde(with = "crate::keyguard")]
    pub secret_key: [u8; 32],
    /// Davet eden ya da (eski sürümde) eşleşilen cihaz; takım listesi gelene kadar güvenilir.
    pub peer: Option<PeerInfo>,
    pub folders: Vec<FolderConfig>,
    #[serde(default)]
    pub team: Option<TeamConfig>,
    /// Senkron şu ana kadar duraklatıldı (Unix saniye; `i64::MAX` = elle sürdürülene kadar).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_until: Option<i64>,
    /// Yükleme hız sınırı, KB/sn (0 = sınırsız).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub up_limit_kbps: u32,
    /// İndirme hız sınırı, KB/sn (0 = sınırsız).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub down_limit_kbps: u32,
    /// Ekranımı sormadan kontrol edebilecek üyeler (onaltılık kimlik). Bu cihaza özel; paylaşırken bu
    /// kişiler "Kontrol iste"ye basınca izin penceresi çıkmadan kontrol onlara geçer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub control_trusted: Vec<String>,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl Settings {
    pub fn load_or_create(dir: &Path) -> Result<Settings> {
        let file = dir.join("settings.json");
        if file.exists() {
            let raw = oku_yedekli(&file)?;
            let migrate = crate::keyguard::needs_migration(&raw);
            let s: Settings = serde_json::from_value(raw)?;
            // Eski sürümden kalan düz anahtarı hemen şifreli yaz; okunan değer aynı kalır, kimse ekipten düşmez.
            // Kaydedemezsek de sorun yok, okunan anahtarla devam eder; bir dahaki sefere tekrar dener.
            if migrate {
                let _ = s.save(dir);
            }
            return Ok(s);
        }
        let mut secret_key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut secret_key);
        let device_name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "bilgisayar".into());
        let s = Settings { device_name, secret_key, peer: None, folders: vec![], team: None, paused_until: None, up_limit_kbps: 0, down_limit_kbps: 0, control_trusted: vec![] };
        s.save(dir)?;
        Ok(s)
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        yaz_yedekli(&dir.join("settings.json"), &serde_json::to_vec_pretty(self)?)
    }
}

/// Ayar dosyasını güvenle yazar. Eskiden geçici dosyaya yazıp adını değiştiriyorduk ama diske
/// gerçekten yazılmasını beklemiyorduk: elektrik o an kesilirse dosya boş ya da yarım kalabiliyor ve
/// uygulama bir daha açılmıyordu. Şimdi önce diske iniyor, sağlam eski hali de `.bak` olarak duruyor.
/// İçinde cihaz anahtarı olduğu için Linux/macOS'ta sadece kullanıcı okuyabiliyor.
pub fn yaz_yedekli(file: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let ad = file.file_name().and_then(|n| n.to_str()).unwrap_or("dosya");
    let dir = file.parent().unwrap_or(Path::new("."));
    let tmp = dir.join(format!("{ad}.tmp"));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    // Şu anki dosya sağlamsa yedeğe kopyala; bozuksa eski (sağlam) yedeği ezmeyelim.
    if let Ok(eski) = std::fs::read(file) {
        if serde_json::from_slice::<serde_json::Value>(&eski).is_ok() {
            let bak = dir.join(format!("{ad}.bak"));
            if std::fs::write(&bak, &eski).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&bak, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
    }
    std::fs::rename(&tmp, file)?;
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Ayar dosyasını okur; bozuksa (boş, yarım) `.bak` yedeğine döner ve sağlam hali yerine koyar.
/// Bozuk dosya silinmez, `.bozuk` adıyla kenara alınır.
pub fn oku_yedekli(file: &Path) -> Result<serde_json::Value> {
    let ad = file.file_name().and_then(|n| n.to_str()).unwrap_or("dosya").to_string();
    let hata = match std::fs::read(file).map_err(anyhow::Error::from).and_then(|b| Ok(serde_json::from_slice::<serde_json::Value>(&b)?)) {
        Ok(v) => return Ok(v),
        Err(e) => e,
    };
    let bak = file.with_file_name(format!("{ad}.bak"));
    let yedek = std::fs::read(&bak).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok().map(|v| (b, v)));
    let Some((bayt, v)) = yedek else {
        return Err(anyhow::anyhow!("{ad} okunamadı: {hata}"));
    };
    let _ = std::fs::rename(file, file.with_file_name(format!("{ad}.bozuk")));
    std::fs::write(file, &bayt)?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load_or_create(dir.path()).unwrap();
        assert!(dir.path().join("settings.json").exists());
        assert_ne!(s.secret_key, [0u8; 32]);
        let mut s2 = s.clone();
        s2.folders.push(FolderConfig::new("C:/x".into()));
        s2.save(dir.path()).unwrap();
        let s3 = Settings::load_or_create(dir.path()).unwrap();
        assert_eq!(s2, s3);
    }

    #[test]
    fn folder_defaults() {
        let f = FolderConfig::new("C:/x".into());
        assert_eq!(f.debounce_secs, 20);
        assert_eq!(f.max_wait_secs, 120);
    }
}
