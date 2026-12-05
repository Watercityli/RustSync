use otonomsync_core::team::{self, Member, SharedFolder};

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
    team::write_folder(&r, &SharedFolder { id, name: "otonomkod".into(), shared_by: [1; 32], at: 5 }).unwrap();
    let v = team::read_view(&r);
    assert_eq!(v.folders.len(), 1);
    assert_eq!(v.folders[0].id, id);
    assert_eq!(v.folders[0].name, "otonomkod");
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
