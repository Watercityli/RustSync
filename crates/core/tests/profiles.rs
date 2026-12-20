use rustsync_core::config::{FolderConfig, Settings, TeamConfig};
use rustsync_core::profiles::{self, Device};
use std::path::Path;
use uuid::Uuid;

fn legacy(root: &Path, key: [u8; 32], folder: &Path) {
    let s = Settings {
        device_name: "EREN-PC".into(),
        secret_key: key,
        peer: None,
        folders: vec![FolderConfig { id: Uuid::new_v4(), path: folder.to_path_buf(), debounce_secs: 20, max_wait_secs: 120, auto_sync: true, local_exclude: vec![] }],
        team: Some(TeamConfig { id: Uuid::new_v4() }),
        paused_until: None,
        up_limit_kbps: 0,
        down_limit_kbps: 0,
        control_trusted: vec![],
    };
    s.save(root).unwrap();
    std::fs::create_dir_all(root.join("repos/x.git/objects")).unwrap();
    std::fs::write(root.join("repos/x.git/HEAD"), b"ref").unwrap();
    std::fs::create_dir_all(root.join("team/abc/chat")).unwrap();
}

fn only_profile(d: &Device) -> Uuid {
    assert_eq!(d.profiles.len(), 1, "{d:?}");
    assert_eq!(d.active, Some(d.profiles[0].id));
    d.profiles[0].id
}

#[test]
fn migrates_legacy_layout_by_rename() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    legacy(root, [7; 32], &root.join("w"));
    let d = profiles::load_or_migrate(root).unwrap();
    let id = only_profile(&d);
    let p = profiles::profile_dir(root, id);
    assert_eq!(std::fs::read(p.join("repos/x.git/HEAD")).unwrap(), b"ref");
    assert!(p.join("team/abc/chat").is_dir());
    assert!(!root.join("repos").exists() && !root.join("settings.json").exists());
    assert_eq!(d.secret_key, [7; 32]);
    assert_eq!(d.device_name, "EREN-PC");
    assert_eq!(Settings::load_or_create(&p).unwrap().secret_key, [7; 32]);
    // İkinci açılış aynı sonucu verir.
    let d2 = profiles::load_or_migrate(root).unwrap();
    assert_eq!(d2.profiles, d.profiles);
}

#[test]
fn resumes_half_done_migration() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    legacy(root, [3; 32], &root.join("w"));
    // Taşıma yarıda kalmış gibi: settings ve repos taşınmış, team kökte kalmış, device.json yok.
    let half = root.join("profiles").join(Uuid::new_v4().to_string());
    std::fs::create_dir_all(&half).unwrap();
    std::fs::rename(root.join("settings.json"), half.join("settings.json")).unwrap();
    std::fs::rename(root.join("repos"), half.join("repos")).unwrap();
    let d = profiles::load_or_migrate(root).unwrap();
    let id = only_profile(&d);
    assert_eq!(profiles::profile_dir(root, id), half);
    assert!(half.join("team/abc/chat").is_dir());
    assert!(!root.join("team").exists());
    assert_eq!(d.secret_key, [3; 32]);
}

#[test]
fn fresh_install_creates_one_empty_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let d = profiles::load_or_migrate(tmp.path()).unwrap();
    let id = only_profile(&d);
    let s = Settings::load_or_create(&profiles::profile_dir(tmp.path(), id)).unwrap();
    assert_eq!(s.secret_key, d.secret_key);
    assert!(s.team.is_none());
}

#[test]
fn new_profile_shares_secret_key() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut d = profiles::load_or_migrate(root).unwrap();
    let id = profiles::create_profile(root, &mut d).unwrap();
    assert_eq!(d.profiles.len(), 2);
    let s = Settings::load_or_create(&profiles::profile_dir(root, id)).unwrap();
    assert_eq!(s.secret_key, d.secret_key);
    assert_eq!(s.device_name, d.device_name);
    // Kayıt diske yazıldı.
    assert_eq!(profiles::load_or_migrate(root).unwrap().profiles.len(), 2);
    profiles::remove_profile(root, &mut d, id).unwrap();
    assert_eq!(d.profiles.len(), 1);
    assert!(!profiles::profile_dir(root, id).exists());
}

#[test]
fn folder_owner_finds_other_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let shared = root.join("Projeler").join("robot");
    std::fs::create_dir_all(&shared).unwrap();
    legacy(root, [1; 32], &shared);
    let mut d = profiles::load_or_migrate(root).unwrap();
    let first = d.profiles[0].id;
    d.profiles[0].team_name = Some("Otonom Ekip".into());
    profiles::save(root, &d).unwrap();
    let second = profiles::create_profile(root, &mut d).unwrap();
    let owner = profiles::folder_owner(root, &d, &shared, second);
    assert_eq!(owner, Some((first, Some("Otonom Ekip".into()))));
    // Kendi profili sayılmaz, başka yol bulunmaz.
    assert_eq!(profiles::folder_owner(root, &d, &shared, first), None);
    assert_eq!(profiles::folder_owner(root, &d, &root.join("baska"), second), None);
}

#[cfg(unix)]
#[test]
fn settings_file_is_private_on_unix() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let s = rustsync_core::config::Settings::load_or_create(d.path()).unwrap();
    s.save(d.path()).unwrap();
    let mode = std::fs::metadata(d.path().join("settings.json")).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "cihaz anahtarı başkası tarafından okunmasın");
}
