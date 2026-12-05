mod common;
use common::*;
use otonomsync_core::merge::{ConflictKind, HunkChoice, MergeOutcome, Resolution};
use std::path::PathBuf;

const BASE: &str = "a\nb\nc\nd\ne\n";

fn setup() -> (Fx, git2::Oid) {
    let mut fx = Fx::new();
    fx.write("f.txt", BASE);
    let base = fx.commit(&["f.txt"]).unwrap();
    (fx, base)
}

fn tree_file(fx: &Fx, id: git2::Oid, path: &str) -> Option<String> {
    fx.store.file_at(id, p(path)).unwrap().map(|b| String::from_utf8(b).unwrap())
}

#[test]
fn different_lines_merge_clean() {
    let (mut fx, base) = setup();
    let theirs = fake_commit(&fx.store, Some(base), &[("f.txt", Some(b"a\nb\nc\nd\nE\n"))]);
    fx.write("f.txt", "A\nb\nc\nd\ne\n");
    let ours = fx.commit(&["f.txt"]).unwrap();
    match fx.store.merge_with(theirs, "test").unwrap() {
        MergeOutcome::Clean(m) => {
            assert_eq!(tree_file(&fx, m, "f.txt").unwrap(), "A\nb\nc\nd\nE\n");
            let c = fx.store.repo().find_commit(m).unwrap();
            assert_eq!(c.parent_ids().collect::<Vec<_>>(), vec![ours, theirs]);
            // merge_with HEAD'i ilerletmez
            assert_eq!(fx.store.head(), Some(ours));
        }
        o => panic!("Clean bekleniyordu: {o:?}"),
    }
}

fn same_line_conflict() -> (Fx, git2::Oid, Vec<otonomsync_core::merge::Conflict>) {
    let (mut fx, base) = setup();
    let theirs = fake_commit(&fx.store, Some(base), &[("f.txt", Some(b"a\nb\ny\nd\ne\n"))]);
    fx.write("f.txt", "a\nb\nx\nd\ne\n");
    fx.commit(&["f.txt"]).unwrap();
    match fx.store.merge_with(theirs, "test").unwrap() {
        MergeOutcome::Conflicted(c) => (fx, theirs, c),
        o => panic!("Conflicted bekleniyordu: {o:?}"),
    }
}

#[test]
fn same_line_conflicts_with_hunk() {
    let (_fx, _t, c) = same_line_conflict();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].path, PathBuf::from("f.txt"));
    assert_eq!(c[0].kind, ConflictKind::Text);
    assert_eq!(c[0].hunks.len(), 1);
    let h = &c[0].hunks[0];
    assert_eq!(h.ours, vec!["x\n"]);
    assert_eq!(h.theirs, vec!["y\n"]);
    assert_eq!(h.base, vec!["c\n"]);
}

#[test]
fn resolve_text_choices() {
    let (fx, theirs, c) = same_line_conflict();
    let id = c[0].hunks[0].id;
    let m = fx
        .store
        .resolve(theirs, &[("f.txt".into(), Resolution::Text(vec![(id, HunkChoice::Both)]))], "test")
        .unwrap();
    assert_eq!(tree_file(&fx, m, "f.txt").unwrap(), "a\nb\nx\ny\nd\ne\n");
    assert_eq!(fx.store.repo().find_commit(m).unwrap().parent_count(), 2);
}

#[test]
fn resolve_custom_text() {
    let (fx, theirs, c) = same_line_conflict();
    let id = c[0].hunks[0].id;
    let m = fx
        .store
        .resolve(theirs, &[("f.txt".into(), Resolution::Text(vec![(id, HunkChoice::Custom("z\n".into()))]))], "t")
        .unwrap();
    assert_eq!(tree_file(&fx, m, "f.txt").unwrap(), "a\nb\nz\nd\ne\n");
}

#[test]
fn resolve_requires_all_hunks() {
    let (fx, theirs, _c) = same_line_conflict();
    assert!(fx.store.resolve(theirs, &[("f.txt".into(), Resolution::Text(vec![]))], "t").is_err());
    assert!(fx.store.resolve(theirs, &[], "t").is_err());
}

#[test]
fn binary_conflict_keep_both() {
    let mut fx = Fx::new();
    std::fs::write(fx.work.join("logo.png"), b"\x89PNG\0base").unwrap();
    let base = fx.commit(&["logo.png"]).unwrap();
    let theirs = fake_commit(&fx.store, Some(base), &[("logo.png", Some(b"\x89PNG\0theirs"))]);
    std::fs::write(fx.work.join("logo.png"), b"\x89PNG\0ours").unwrap();
    fx.commit(&["logo.png"]).unwrap();
    let c = match fx.store.merge_with(theirs, "t").unwrap() {
        MergeOutcome::Conflicted(c) => c,
        o => panic!("{o:?}"),
    };
    assert_eq!(c[0].kind, ConflictKind::Binary);
    let m = fx.store.resolve(theirs, &[("logo.png".into(), Resolution::KeepBoth)], "t").unwrap();
    assert_eq!(fx.store.file_at(m, p("logo.png")).unwrap().unwrap(), b"\x89PNG\0ours");
    assert_eq!(fx.store.file_at(m, p("logo (arkadaş).png")).unwrap().unwrap(), b"\x89PNG\0theirs");
}

#[test]
fn delete_vs_modify_is_conflict() {
    let (mut fx, base) = setup();
    let theirs = fake_commit(&fx.store, Some(base), &[("f.txt", Some(b"changed\n"))]);
    fx.rm("f.txt");
    fx.commit(&["f.txt"]).unwrap();
    let c = match fx.store.merge_with(theirs, "t").unwrap() {
        MergeOutcome::Conflicted(c) => c,
        o => panic!("{o:?}"),
    };
    assert_eq!(c[0].kind, ConflictKind::DeleteModify { deleted_by_us: true });
    let m = fx.store.resolve(theirs, &[("f.txt".into(), Resolution::KeepTheirs)], "t").unwrap();
    assert_eq!(tree_file(&fx, m, "f.txt").unwrap(), "changed\n");
}

#[test]
fn add_add_conflict_has_hunks() {
    let mut fx = Fx::new();
    fx.write("x.txt", "1");
    let base = fx.commit(&["x.txt"]).unwrap();
    let theirs = fake_commit(&fx.store, Some(base), &[("n.txt", Some(b"theirs\n"))]);
    fx.write("n.txt", "ours\n");
    fx.commit(&["n.txt"]).unwrap();
    let c = match fx.store.merge_with(theirs, "t").unwrap() {
        MergeOutcome::Conflicted(c) => c,
        o => panic!("{o:?}"),
    };
    assert_eq!(c[0].kind, ConflictKind::Text);
    assert_eq!(c[0].hunks[0].ours, vec!["ours\n"]);
    assert_eq!(c[0].hunks[0].theirs, vec!["theirs\n"]);
}

#[test]
fn fast_forward_when_behind() {
    let (fx, base) = setup();
    let theirs = fake_commit(&fx.store, Some(base), &[("g.txt", Some(b"g"))]);
    assert!(matches!(fx.store.merge_with(theirs, "t").unwrap(), MergeOutcome::FastForward(t) if t == theirs));
}

#[test]
fn up_to_date_when_ahead_or_equal() {
    let (mut fx, base) = setup();
    assert!(matches!(fx.store.merge_with(base, "t").unwrap(), MergeOutcome::UpToDate));
    fx.write("g.txt", "g");
    fx.commit(&["g.txt"]).unwrap();
    assert!(matches!(fx.store.merge_with(base, "t").unwrap(), MergeOutcome::UpToDate));
}

#[test]
fn fast_forward_into_empty_store() {
    let fx = Fx::new();
    let theirs = fake_commit(&fx.store, None, &[("g.txt", Some(b"g"))]);
    assert!(matches!(fx.store.merge_with(theirs, "t").unwrap(), MergeOutcome::FastForward(_)));
}

#[test]
fn keep_both_picks_unique_name() {
    let mut fx = Fx::new();
    std::fs::write(fx.work.join("logo.png"), b"\x89PNG\0base").unwrap();
    std::fs::write(fx.work.join("logo (arkadaş).png"), b"\x89PNG\0eski-kopya").unwrap();
    let base = fx.commit(&["logo.png", "logo (arkadaş).png"]).unwrap();
    let theirs = fake_commit(&fx.store, Some(base), &[("logo.png", Some(b"\x89PNG\0theirs"))]);
    std::fs::write(fx.work.join("logo.png"), b"\x89PNG\0ours").unwrap();
    fx.commit(&["logo.png"]).unwrap();
    let m = fx.store.resolve(theirs, &[("logo.png".into(), Resolution::KeepBoth)], "t").unwrap();
    assert_eq!(fx.store.file_at(m, p("logo (arkadaş).png")).unwrap().unwrap(), b"\x89PNG\0eski-kopya");
    assert_eq!(fx.store.file_at(m, p("logo (arkadaş) 2.png")).unwrap().unwrap(), b"\x89PNG\0theirs");
}

#[test]
fn resolve_rejects_changed_conflicts() {
    let (mut fx, theirs, c) = same_line_conflict();
    // Kullanıcı çakışma ekranı açıkken dosyayı değiştirdi.
    fx.write("f.txt", "a\nb\nx2\nd\ne\n");
    fx.commit(&["f.txt"]).unwrap();
    let id = c[0].hunks[0].id;
    let r = fx.store.resolve_expecting(theirs, &c, &[("f.txt".into(), Resolution::Text(vec![(id, HunkChoice::Theirs)]))], "t");
    assert!(r.is_err());
}

#[test]
fn conflict_on_last_line_without_newline_keeps_everything() {
    let mut fx = Fx::new();
    fx.write("f.txt", "l1\nq");
    let base = fx.commit(&["f.txt"]).unwrap();
    let theirs = fake_commit(&fx.store, Some(base), &[("f.txt", Some(b"l1\ny"))]);
    fx.write("f.txt", "l1\nx");
    fx.commit(&["f.txt"]).unwrap();
    let c = match fx.store.merge_with(theirs, "t").unwrap() {
        MergeOutcome::Conflicted(c) => c,
        o => panic!("{o:?}"),
    };
    assert_eq!(c[0].hunks.len(), 1, "son satırdaki çakışma bir hunk olmalı: {:?}", c[0]);
    let id = c[0].hunks[0].id;
    let m = fx.store.resolve(theirs, &[("f.txt".into(), Resolution::Text(vec![(id, HunkChoice::Both)]))], "t").unwrap();
    assert_eq!(tree_file(&fx, m, "f.txt").unwrap(), "l1\nx\ny");
}

#[test]
fn add_add_without_newline_keeps_both() {
    let mut fx = Fx::new();
    fx.write("z.txt", "1");
    let base = fx.commit(&["z.txt"]).unwrap();
    let theirs = fake_commit(&fx.store, Some(base), &[("n.json", Some(b"{\"a\":2}"))]);
    fx.write("n.json", "{\"a\":1}");
    fx.commit(&["n.json"]).unwrap();
    let c = match fx.store.merge_with(theirs, "t").unwrap() {
        MergeOutcome::Conflicted(c) => c,
        o => panic!("{o:?}"),
    };
    assert!(!c[0].hunks.is_empty() || c[0].kind == ConflictKind::Binary, "çözülebilir olmalı: {:?}", c[0]);
    let res = if c[0].hunks.is_empty() {
        Resolution::KeepBoth
    } else {
        Resolution::Text(c[0].hunks.iter().map(|h| (h.id, HunkChoice::Both)).collect())
    };
    let m = fx.store.resolve(theirs, &[("n.json".into(), res)], "t").unwrap();
    let all: String = ["n.json", "n (arkadaş).json"].iter().filter_map(|f| tree_file(&fx, m, f)).collect();
    assert!(all.contains("\"a\":1") && all.contains("\"a\":2"), "iki içerik de korunmalı: {all:?}");
}
