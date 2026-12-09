mod common;
use common::*;
use otonomsync_core::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};
use std::path::PathBuf;

fn paths(v: &[&str]) -> Vec<PathBuf> {
    v.iter().map(PathBuf::from).collect()
}

#[test]
fn applies_add_modify_delete() {
    let mut fx = Fx::new();
    fx.write("keep.txt", "1");
    fx.write("del.txt", "x");
    let from = fx.commit(&["keep.txt", "del.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("keep.txt", Some(b"2")), ("del.txt", None), ("new.txt", Some(b"n"))]);
    let snap = snapshot(&fx.work, &paths(&["keep.txt", "del.txt", "new.txt"])).unwrap();
    let sw = SelfWrites::default();
    let r = apply_tree(&fx.store, Some(from), to, &snap, &sw).unwrap();
    assert!(matches!(r, ApplyResult::Done), "{r:?}");
    assert_eq!(fx.read("keep.txt").unwrap(), "2");
    assert_eq!(fx.read("new.txt").unwrap(), "n");
    assert!(fx.read("del.txt").is_none());
}

#[test]
fn applies_nested_paths_and_removes_empty_dirs() {
    let mut fx = Fx::new();
    fx.write("d/e/a.txt", "1");
    let from = fx.commit(&["d"]).unwrap();
    // karşı taraf: d/ silinmiş, x/y/b.txt eklenmiş
    let repo = fx.store.repo();
    let mut idx = git2::Index::new().unwrap();
    let b = repo.blob(b"b").unwrap();
    let mut e = repo.find_commit(from).unwrap().tree().unwrap().get_path(p("d/e/a.txt")).unwrap();
    let _ = &mut e;
    idx.add(&git2::IndexEntry {
        ctime: git2::IndexTime::new(0, 0), mtime: git2::IndexTime::new(0, 0), dev: 0, ino: 0, mode: 0o100644,
        uid: 0, gid: 0, file_size: 1, id: b, flags: 0, flags_extended: 0, path: b"x/y/b.txt".to_vec(),
    }).unwrap();
    let tree = repo.find_tree(idx.write_tree_to(repo).unwrap()).unwrap();
    let sig = git2::Signature::now("a", "a@a").unwrap();
    let to = repo.commit(None, &sig, &sig, "t", &tree, &[&repo.find_commit(from).unwrap()]).unwrap();
    let snap = snapshot(&fx.work, &paths(&["d/e/a.txt", "x/y/b.txt"])).unwrap();
    assert!(matches!(apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap(), ApplyResult::Done));
    assert_eq!(fx.read("x/y/b.txt").unwrap(), "b");
    assert!(!fx.work.join("d").exists());
}

#[test]
fn aborts_when_file_changed_since_snapshot() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    fx.write("b.txt", "1");
    let from = fx.commit(&["a.txt", "b.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("a.txt", Some(b"theirs")), ("b.txt", Some(b"theirs-b"))]);
    let snap = snapshot(&fx.work, &paths(&["a.txt", "b.txt"])).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    fx.write("b.txt", "kullanici-yeni");
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(r, ApplyResult::Aborted { ref changed } if changed == &PathBuf::from("b.txt")), "{r:?}");
    assert_eq!(fx.read("b.txt").unwrap(), "kullanici-yeni");
    assert_eq!(fx.read("a.txt").unwrap(), "1");
}

#[test]
fn aborts_when_new_file_appeared_at_target() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    let from = fx.commit(&["a.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("n.txt", Some(b"theirs"))]);
    let snap = snapshot(&fx.work, &paths(&["n.txt"])).unwrap();
    fx.write("n.txt", "benim");
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(r, ApplyResult::Aborted { .. }));
    assert_eq!(fx.read("n.txt").unwrap(), "benim");
}

#[test]
fn no_partial_files_left() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    let from = fx.commit(&["a.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("a.txt", Some(b"2")), ("b.txt", Some(b"3"))]);
    let snap = snapshot(&fx.work, &paths(&["a.txt", "b.txt"])).unwrap();
    apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    let leftovers: Vec<_> = std::fs::read_dir(&fx.work).unwrap().flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".otonomsync-tmp-")).collect();
    assert!(leftovers.is_empty());
}

#[test]
fn self_writes_recorded() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    let from = fx.commit(&["a.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("a.txt", Some(b"2"))]);
    let snap = snapshot(&fx.work, &paths(&["a.txt"])).unwrap();
    let sw = SelfWrites::default();
    apply_tree(&fx.store, Some(from), to, &snap, &sw).unwrap();
    assert!(sw.is_self(p("a.txt"), &blake3::hash(b"2").into()));
    assert!(!sw.is_self(p("a.txt"), &blake3::hash(b"kullanici").into()));
}

#[test]
fn case_only_rename_applies_cleanly() {
    let mut fx = Fx::new();
    fx.write("Main.rs", "fn main(){}");
    let from = fx.commit(&["Main.rs"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("Main.rs", None), ("main.rs", Some(b"fn main(){}"))]);
    let snap = snapshot(&fx.work, &paths(&["Main.rs", "main.rs"])).unwrap();
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(r, ApplyResult::Done), "{r:?}");
    let names: Vec<String> = std::fs::read_dir(&fx.work).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, vec!["main.rs".to_string()]);
}

#[test]
fn apply_from_empty() {
    let fx = Fx::new();
    let to = fake_commit(&fx.store, None, &[("a.txt", Some(b"1"))]);
    let snap = snapshot(&fx.work, &paths(&["a.txt"])).unwrap();
    assert!(matches!(apply_tree(&fx.store, None, to, &snap, &SelfWrites::default()).unwrap(), ApplyResult::Done));
    assert_eq!(fx.read("a.txt").unwrap(), "1");
}

#[cfg(windows)]
#[test]
fn locked_file_pending() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    let from = fx.commit(&["a.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("a.txt", Some(b"2"))]);
    let snap = snapshot(&fx.work, &paths(&["a.txt"])).unwrap();
    let _lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(fx.work.join("a.txt")).unwrap();
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(r, ApplyResult::Pending(ref v) if v == &vec![PathBuf::from("a.txt")]), "{r:?}");
}

#[test]
fn rejects_unsafe_paths() {
    for bad in ["..\\kacis.txt", "c:evil", "CON", "aux.txt", "nokta."] {
        let fx = Fx::new();
        let to = fake_commit(&fx.store, None, &[(bad, Some(b"x"))]);
        let snap = snapshot(&fx.work, &[]).unwrap();
        assert!(apply_tree(&fx.store, None, to, &snap, &SelfWrites::default()).is_err(), "{bad} reddedilmeliydi");
        assert_eq!(std::fs::read_dir(&fx.work).unwrap().count(), 0, "{bad}: hiçbir şey yazılmamalı");
    }
}

#[test]
fn self_writes_scales_to_large_checkouts() {
    let sw = SelfWrites::default();
    let t = std::time::Instant::now();
    for i in 0..60_000 {
        sw.record(&PathBuf::from(format!("d/{i}.txt")), [1; 32]);
    }
    assert!(t.elapsed() < std::time::Duration::from_secs(2), "{:?}", t.elapsed());
    assert!(sw.is_self(p("d/59999.txt"), &[1; 32]));
}

#[test]
fn self_writes_match_any_separator() {
    let sw = SelfWrites::default();
    sw.record(p("d/e.txt"), [2; 32]);
    let native: PathBuf = ["d", "e.txt"].iter().collect();
    assert!(sw.contains(&native));
    assert!(sw.is_self(&native, &[2; 32]));
}

#[test]
fn open_database_on_receiver_is_not_overwritten() {
    let mut fx = Fx::new();
    fx.write("app.db", "eski");
    let from = fx.commit(&["app.db"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("app.db", Some(b"yeni")), ("not.txt", Some(b"n"))]);
    // Bu bilgisayarda bir program veritabanını açık tutuyor.
    fx.write("app.db-wal", "gunluk");
    let snap = snapshot(&fx.work, &paths(&["app.db", "not.txt"])).unwrap();
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(&r, ApplyResult::Pending(p) if p == &paths(&["app.db"])), "{r:?}");
    assert_eq!(fx.read("app.db").unwrap(), "eski");
    assert_eq!(fx.read("not.txt").unwrap(), "n");
}
