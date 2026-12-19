use rustsync_core::team::{self, Member, SharedFolder};

fn root() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let r = t.path().join("team");
    std::fs::create_dir_all(&r).unwrap();
    (t, r)
}

#[test]
fn roster_roundtrip_and_removal() {
    let (_t, r) = root();
    team::write_name(&r, "Otonom Ekip").unwrap();
    team::write_member(&r, &Member { node: [1; 32], name: "Eren".into(), invited_by: None, joined_at: 10 }).unwrap();
    team::write_member(&r, &Member { node: [2; 32], name: "Toprak".into(), invited_by: Some([1; 32]), joined_at: 20 }).unwrap();
    team::write_member(&r, &Member { node: [3; 32], name: "Can".into(), invited_by: Some([1; 32]), joined_at: 30 }).unwrap();
    team::write_removed(&r, [3; 32], [1; 32]).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.name, "Otonom Ekip");
    let names: Vec<_> = v.members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["Eren", "Toprak"]);
    assert!(v.is_member(&[2; 32]));
    assert!(!v.is_member(&[3; 32]));
}

#[test]
fn shared_folders_listed() {
    let (_t, r) = root();
    let id = uuid::Uuid::new_v4();
    team::write_folder(&r, &SharedFolder { id, name: "robot-projesi".into(), shared_by: [1; 32], at: 5 }).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.folders.len(), 1);
    assert_eq!(v.folders[0].id, id);
    assert_eq!(v.folders[0].name, "robot-projesi");
}

#[test]
fn reader_tolerates_merged_files() {
    // Birleştirmede "ikisi de" seçilmiş dosyalar: ilk geçerli kayıt kullanılır.
    let (_t, r) = root();
    std::fs::write(r.join("name.txt"), "\nBirinci\nIkinci\n").unwrap();
    std::fs::create_dir_all(r.join("members")).unwrap();
    let m = serde_json::json!({"name":"Eren","invited_by":null,"joined_at":1});
    let hex = team::hex(&[1; 32]);
    std::fs::write(r.join(format!("members/{hex}.json")), format!("{m}\n{m}\n")).unwrap();
    std::fs::write(r.join("members/bozuk.json"), "{{{").unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.name, "Birinci");
    assert_eq!(v.members.len(), 1);
    assert_eq!(v.members[0].name, "Eren");
}

#[test]
fn chat_is_per_author_and_sorted() {
    let (_t, r) = root();
    team::append_chat(&r, [1; 32], "selam", 100).unwrap();
    team::append_chat(&r, [2; 32], "merhaba", 50).unwrap();
    team::append_chat(&r, [1; 32], "nasılsın", 200).unwrap();
    std::fs::write(r.join(format!("chat/{}.jsonl", team::hex(&[2; 32]))), {
        let mut s = std::fs::read_to_string(r.join(format!("chat/{}.jsonl", team::hex(&[2; 32])))).unwrap();
        s.push_str("bozuk satır\n");
        s
    })
    .unwrap();
    let msgs = team::read_chat(&r, 10);
    let texts: Vec<_> = msgs.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, vec!["merhaba", "selam", "nasılsın"]);
    assert_eq!(msgs[0].from, [2; 32]);
    assert_eq!(team::read_chat(&r, 2).len(), 2);
}

#[test]
fn chat_text_is_limited() {
    let (_t, r) = root();
    let (_, m) = team::append_chat(&r, [1; 32], &"x".repeat(10_000), 1).unwrap();
    assert!(m.text.chars().count() <= team::MAX_CHAT_CHARS);
    assert!(team::append_chat(&r, [1; 32], "   ", 1).is_err());
}

fn three(r: &std::path::Path) {
    team::write_member(r, &Member { node: [1; 32], name: "Eren".into(), invited_by: None, joined_at: 10 }).unwrap();
    team::write_member(r, &Member { node: [2; 32], name: "Toprak".into(), invited_by: Some([1; 32]), joined_at: 20 }).unwrap();
    team::write_member(r, &Member { node: [3; 32], name: "Can".into(), invited_by: Some([2; 32]), joined_at: 30 }).unwrap();
}

#[test]
fn founder_is_owner_and_only_owner_grants_roles() {
    use team::Role;
    let (_t, r) = root();
    three(&r);
    let v = team::read_view(&r);
    assert_eq!(v.role(&[1; 32]), Role::Owner);
    assert_eq!(v.role(&[2; 32]), Role::Member);
    // Sahip olmayanın atamaları sayılmaz.
    team::write_role(&r, [2; 32], [3; 32], Role::Admin, 5).unwrap();
    assert_eq!(team::read_view(&r).role(&[3; 32]), Role::Member);
    // Sahibin ataması geçerli; aynı hedefe daha yeni atama kazanır.
    team::write_role(&r, [1; 32], [2; 32], Role::Admin, 10).unwrap();
    assert_eq!(team::read_view(&r).role(&[2; 32]), Role::Admin);
    team::write_role(&r, [1; 32], [2; 32], Role::Member, 20).unwrap();
    assert_eq!(team::read_view(&r).role(&[2; 32]), Role::Member);
    // Sahiplik atamayla verilemez.
    team::write_role(&r, [1; 32], [3; 32], Role::Owner, 30).unwrap();
    assert_eq!(team::read_view(&r).role(&[3; 32]), Role::Admin);
}

#[test]
fn removal_needs_authority() {
    use team::Role;
    let (_t, r) = root();
    three(&r);
    // Sıradan üye başkasını çıkaramaz, kendini çıkarabilir; kimse sahibi çıkaramaz.
    team::write_removed(&r, [3; 32], [2; 32]).unwrap();
    team::write_removed(&r, [1; 32], [2; 32]).unwrap();
    let v = team::read_view(&r);
    assert!(v.is_member(&[3; 32]) && v.is_member(&[1; 32]));
    team::write_role(&r, [1; 32], [2; 32], Role::Admin, 1).unwrap();
    let v = team::read_view(&r);
    assert!(!v.is_member(&[3; 32]), "yönetici çıkarabilir");
    assert!(v.is_member(&[1; 32]), "sahip çıkarılamaz");
}

#[test]
fn settings_from_managers_latest_wins() {
    use team::{Role, TeamSettings};
    let (_t, r) = root();
    three(&r);
    assert_eq!(team::read_view(&r).settings, TeamSettings::default());
    team::write_settings(&r, [2; 32], &TeamSettings { keep_versions: Some(5), members_can_invite: false }, 10).unwrap();
    assert_eq!(team::read_view(&r).settings.keep_versions, None, "üyenin ayarı sayılmaz");
    team::write_role(&r, [1; 32], [2; 32], Role::Admin, 1).unwrap();
    assert_eq!(team::read_view(&r).settings.keep_versions, Some(5));
    team::write_settings(&r, [1; 32], &TeamSettings { keep_versions: Some(20), members_can_invite: true }, 20).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.settings.keep_versions, Some(20));
    assert!(v.can_invite(&[3; 32]));
}

#[test]
fn chat_attachment_roundtrip() {
    let (_t, r) = root();
    let rel = team::write_attachment(&r, [1; 32], "ekran görüntüsü.png", b"\x89PNG..").unwrap();
    let a = team::Attachment { name: "ekran görüntüsü.png".into(), path: rel.to_string_lossy().replace('\\', "/"), size: 6, mime: "image/png".into(), kind: "image".into(), duration_ms: None };
    team::append_chat_with(&r, [1; 32], "", Some(a.clone()), 5).unwrap();
    let msgs = team::read_chat(&r, 10);
    assert_eq!(msgs[0].attachment.as_ref(), Some(&a));
    assert_eq!(std::fs::read(r.join(&a.path)).unwrap(), b"\x89PNG..");
    assert!(team::write_attachment(&r, [1; 32], "buyuk.bin", &vec![0u8; (team::MAX_ATTACHMENT_BYTES + 1) as usize]).is_err());
    assert!(team::append_chat_with(&r, [1; 32], "  ", None, 6).is_err());
}

#[test]
fn file_locks_first_wins_and_only_managers_break() {
    use team::Role;
    let (_t, r) = root();
    three(&r);
    let folder = uuid::Uuid::from_u128(7);
    // 2 ve 3 aynı dosyayı kilitler: önce kilitleyen (2) kazanır.
    team::write_lock(&r, [3; 32], folder, "src/motor.rs", true, 20).unwrap();
    team::write_lock(&r, [2; 32], folder, "src/motor.rs", true, 10).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.lock_of(folder, "src/motor.rs").map(|l| l.owner), Some([2; 32]));
    assert_eq!(v.locks.len(), 1, "aynı dosyada tek kilit");
    // Sıradan üye (3) kilidi zorla açamaz.
    team::write_lock_break(&r, [3; 32], folder, "src/motor.rs", 30).unwrap();
    assert_eq!(team::read_view(&r).lock_of(folder, "src/motor.rs").map(|l| l.owner), Some([2; 32]));
    // Sahip (1) açabilir; açılınca sıradaki bekleyen kilit (3) devreye girmez, kendisi yeniden kilitlemeli.
    team::write_lock_break(&r, [1; 32], folder, "src/motor.rs", 40).unwrap();
    assert!(team::read_view(&r).lock_of(folder, "src/motor.rs").is_none());
    // Kırıldıktan sonra yeniden kilitlemek geçerli.
    team::write_lock(&r, [3; 32], folder, "src/motor.rs", true, 50).unwrap();
    assert_eq!(team::read_view(&r).lock_of(folder, "src/motor.rs").map(|l| l.owner), Some([3; 32]));
    // Sahibi kilidi kendisi bırakır.
    team::write_lock(&r, [3; 32], folder, "src/motor.rs", false, 60).unwrap();
    assert!(team::read_view(&r).lock_of(folder, "src/motor.rs").is_none());
    // Yönetici de zorla açabilir.
    team::write_role(&r, [1; 32], [2; 32], Role::Admin, 1).unwrap();
    team::write_lock(&r, [3; 32], folder, "a.txt", true, 70).unwrap();
    team::write_lock_break(&r, [2; 32], folder, "a.txt", 80).unwrap();
    assert!(team::read_view(&r).lock_of(folder, "a.txt").is_none());
}

// ── 0.9.43: izleyici rolü ve ayarlanabilir izinler ──

#[test]
fn viewer_role_reads_back_and_old_readers_see_member() {
    let (_t, r) = root();
    three(&r);
    team::write_role(&r, [1; 32], [2; 32], team::Role::Viewer, 100).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.role(&[2; 32]), team::Role::Viewer);
    assert!(!v.can_edit(&[2; 32]));
    assert!(v.can_edit(&[3; 32]));
    assert!(!v.can_invite(&[2; 32]), "izleyici davet edemez");
    assert!(v.readonly_members().contains(&[2; 32]));
    // Dosyada "viewer" yazmıyor: eski sürüm bu satırı okuyabilsin (üye sanar), yöneticiler bozulmasın.
    let raw = std::fs::read_to_string(r.join(format!("roles/{}.json", team::hex(&[1; 32])))).unwrap();
    assert!(!raw.contains("\"role\": \"viewer\""), "{raw}");
    assert!(raw.contains("\"role\": \"member\""), "{raw}");
    // Sonra yeniden üye yapılınca izleyicilik kalkar.
    team::write_role(&r, [1; 32], [2; 32], team::Role::Member, 200).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.role(&[2; 32]), team::Role::Member);
    assert!(v.can_edit(&[2; 32]));
}

#[test]
fn role_perms_default_and_only_owner_sets_them() {
    let (_t, r) = root();
    three(&r);
    let v = team::read_view(&r);
    assert_eq!(v.perms, team::RolePerms::default());
    assert!(v.perms_of(&[1; 32]).edit && v.perms_of(&[2; 32]).edit);
    // Sahip olmayanın yazdığı izin dosyası sayılmaz.
    let mut p = team::RolePerms::default();
    p.member.edit = false;
    team::write_perms(&r, [2; 32], &p, 50).unwrap();
    assert!(team::read_view(&r).can_edit(&[2; 32]));
    // Sahip üyeleri salt okunur yapar; sahip hep yazabilir.
    team::write_perms(&r, [1; 32], &p, 60).unwrap();
    let v = team::read_view(&r);
    assert!(!v.can_edit(&[2; 32]));
    assert!(!v.can_edit(&[3; 32]));
    assert!(v.can_edit(&[1; 32]));
    // Kilitleme izni kapanınca o rolün kilitleri düşer.
    let f = uuid::Uuid::new_v4();
    team::write_lock(&r, [2; 32], f, "a.txt", true, 70).unwrap();
    assert!(team::read_view(&r).lock_of(f, "a.txt").is_some());
    p.member.lock = false;
    team::write_perms(&r, [1; 32], &p, 80).unwrap();
    assert!(team::read_view(&r).lock_of(f, "a.txt").is_none());
}

#[test]
fn old_settings_writer_does_not_wipe_perms() {
    // Eski sürümdeki bir yönetici ayarları yazınca rol izinleri kaybolmamalı (ayrı dosyada duruyorlar).
    let (_t, r) = root();
    three(&r);
    team::write_role(&r, [1; 32], [2; 32], team::Role::Admin, 10).unwrap();
    let mut p = team::RolePerms::default();
    p.viewer.chat = false;
    team::write_perms(&r, [1; 32], &p, 20).unwrap();
    std::fs::create_dir_all(r.join("settings")).unwrap();
    std::fs::write(r.join(format!("settings/{}.json", team::hex(&[2; 32]))), "{\"members_can_invite\":false,\"at\":30}\n").unwrap();
    let v = team::read_view(&r);
    assert!(!v.settings.members_can_invite);
    assert!(!v.perms.viewer.chat);
}
