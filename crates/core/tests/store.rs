mod common;
use common::*;
use rustsync_core::store::{ChangeKind, Store};

#[test]
fn no_dotgit_in_worktree() {
    let fx = Fx::new();
    assert!(!fx.work.join(".git").exists());
    let cfg = git2::Repository::open(&fx.gitdir).unwrap().config().unwrap();
    assert_eq!(cfg.get_bool("core.autocrlf").unwrap(), false);
    assert_eq!(cfg.get_bool("core.ignorecase").unwrap(), true);
    assert_eq!(cfg.get_bool("core.longpaths").unwrap(), true);
}

#[test]
fn reopen_existing_store() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    let id = fx.commit(&["a.txt"]).unwrap();
    let s2 = Store::open_or_init(&fx.gitdir, &fx.work).unwrap();
    assert_eq!(s2.head(), Some(id));
}

#[test]
fn existing_user_dotgit_untouched() {
    let mut fx = Fx::new();
    fx.write(".git/HEAD", "ref: refs/heads/main\n");
    fx.write("src/main.rs", "fn main(){}");
    let id = fx.store.commit_full_scan(&fx.ign, "test").unwrap().unwrap();
    assert_eq!(fx.store.file_at(id, p(".git/HEAD")).unwrap(), None);
    assert!(fx.store.file_at(id, p("src/main.rs")).unwrap().is_some());
    assert_eq!(fx.read(".git/HEAD").unwrap(), "ref: refs/heads/main\n");
}

#[test]
fn no_empty_commit() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    assert!(fx.commit(&["a.txt"]).is_some());
    assert!(fx.commit(&["a.txt"]).is_none());
    assert!(fx.store.commit_full_scan(&fx.ign, "t").unwrap().is_none());
}

#[test]
fn crlf_preserved() {
    let mut fx = Fx::new();
    fx.write("w.txt", "a\r\nb\r\n");
    let id = fx.commit(&["w.txt"]).unwrap();
    assert_eq!(fx.store.file_at(id, p("w.txt")).unwrap().unwrap(), b"a\r\nb\r\n");
}

#[test]
fn history_lists_changes() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    fx.commit(&["a.txt"]);
    fx.write("a.txt", "2");
    fx.commit(&["a.txt"]);
    fx.rm("a.txt");
    fx.commit(&["a.txt"]);
    let h = fx.store.history(10).unwrap();
    let kinds: Vec<_> = h.iter().map(|c| c.changed[0].kind.clone()).collect();
    assert_eq!(kinds, vec![ChangeKind::Deleted, ChangeKind::Modified, ChangeKind::Added]);
    assert_eq!(h[0].author, "test");
}

#[test]
fn history_since_skips_older_commits() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    fx.commit(&["a.txt"]);
    fx.write("a.txt", "2");
    fx.commit(&["a.txt"]);
    let all = fx.store.history(10).unwrap();
    assert_eq!(fx.store.history_since(10, Some(0)).unwrap().len(), all.len());
    // gelecekten bir an: hepsi eski sayılır, hiçbirinin farkı hesaplanmaz
    assert!(fx.store.history_since(10, Some(i64::MAX)).unwrap().is_empty());
    let newest = all[0].time;
    assert!(fx.store.history_since(10, Some(newest)).unwrap().iter().all(|c| c.time >= newest));
}

#[test]
fn ignored_paths_skipped() {
    let mut fx = Fx::new();
    fx.write("node_modules/x.js", "x");
    fx.write("ok.txt", "x");
    let id = fx.commit(&["node_modules/x.js", "ok.txt"]).unwrap();
    assert_eq!(fx.store.file_at(id, p("node_modules/x.js")).unwrap(), None);
}

#[test]
fn directory_paths_and_deleted_dirs() {
    let mut fx = Fx::new();
    fx.write("d/a.txt", "1");
    fx.write("d/e/b.txt", "2");
    let id = fx.commit(&["d"]).unwrap();
    assert!(fx.store.file_at(id, p("d/e/b.txt")).unwrap().is_some());
    std::fs::remove_dir_all(fx.work.join("d")).unwrap();
    let id2 = fx.commit(&["d"]).unwrap();
    assert_eq!(fx.store.file_at(id2, p("d/a.txt")).unwrap(), None);
}

#[test]
fn full_scan_detects_deletions() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    fx.write("b.txt", "1");
    fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    fx.rm("a.txt");
    let id = fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    assert_eq!(fx.store.file_at(id, p("a.txt")).unwrap(), None);
}

#[test]
fn large_files_flagged() {
    let fx = Fx::new();
    fx.write("small.txt", "x");
    std::fs::write(fx.work.join("big.bin"), vec![0u8; 2048]).unwrap();
    let r = fx.store.large_files(&["small.txt".into(), "big.bin".into()], 1024);
    assert_eq!(r, vec![std::path::PathBuf::from("big.bin")]);
}

#[test]
fn maintenance_packs_loose_objects() {
    let mut fx = Fx::new();
    for i in 0..5 {
        fx.write("a.txt", &i.to_string());
        fx.commit(&["a.txt"]);
    }
    assert!(fx.store.loose_object_count() > 0);
    fx.store.maintenance().unwrap();
    assert_eq!(fx.store.loose_object_count(), 0);
    assert_eq!(fx.store.history(10).unwrap().len(), 5);
    assert!(fx.store.repo_size_bytes() > 0);
}

#[test]
fn restore_file_creates_new_commit() {
    use rustsync_core::writer::SelfWrites;
    let mut fx = Fx::new();
    fx.write("a.txt", "v1");
    let v1 = fx.commit(&["a.txt"]).unwrap();
    fx.write("a.txt", "v2");
    fx.commit(&["a.txt"]).unwrap();
    let id = fx.store.restore_file(v1, p("a.txt"), "test", &SelfWrites::default()).unwrap();
    assert_eq!(fx.read("a.txt").unwrap(), "v1");
    assert_eq!(fx.store.head(), Some(id));
    assert_eq!(fx.store.history(10).unwrap().len(), 3);
}

#[test]
fn restore_all_brings_back_deleted() {
    use rustsync_core::writer::SelfWrites;
    let mut fx = Fx::new();
    fx.write("a.txt", "a");
    fx.write("b.txt", "b");
    let v1 = fx.commit(&["a.txt", "b.txt"]).unwrap();
    fx.rm("a.txt");
    fx.write("c.txt", "c");
    fx.commit(&["a.txt", "c.txt"]).unwrap();
    fx.store.restore_all(v1, "test", &SelfWrites::default()).unwrap();
    assert_eq!(fx.read("a.txt").unwrap(), "a");
    assert!(fx.read("c.txt").is_none());
    assert_eq!(fx.store.history(10).unwrap().len(), 3);
}

#[test]
fn restore_refuses_uncommitted_changes() {
    use rustsync_core::writer::SelfWrites;
    let mut fx = Fx::new();
    fx.write("a.txt", "v1");
    let v1 = fx.commit(&["a.txt"]).unwrap();
    fx.write("a.txt", "v2");
    fx.commit(&["a.txt"]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    fx.write("a.txt", "kaydedilmemis");
    assert!(fx.store.restore_file(v1, p("a.txt"), "test", &SelfWrites::default()).is_err());
    assert_eq!(fx.read("a.txt").unwrap(), "kaydedilmemis");
}

#[test]
fn full_scan_fails_when_root_missing() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1");
    fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    let head = fx.store.head();
    std::fs::rename(&fx.work, fx.work.with_file_name("tasindi")).unwrap();
    assert!(fx.store.commit_full_scan(&fx.ign, "t").is_err());
    assert_eq!(fx.store.head(), head, "eksik klasör 'her şeyi sil' commit'i üretmemeli");
}

#[test]
fn ignoring_tracked_file_keeps_it_tracked() {
    let mut fx = Fx::new();
    fx.write("x.log", "log");
    fx.write("a.txt", "1");
    fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    fx.write(".rustsyncignore", "*.log\n");
    fx.ign.reload().unwrap();
    let id = fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    // Takipteki dosya, sonradan hariç tutulsa bile geçmişte silme olarak görünmemeli.
    assert!(fx.store.file_at(id, p("x.log")).unwrap().is_some());
}

#[test]
fn gitattributes_do_not_alter_content() {
    // Kullanıcının projesindeki .gitattributes (eol dönüşümü, filtreler) içeriği değiştirmemeli.
    let mut fx = Fx::new();
    fx.write(".gitattributes", "* text=auto eol=lf\n*.txt ident\n");
    fx.write("w.txt", "a\r\nb $Id$\r\n");
    let id = fx.commit(&[".gitattributes", "w.txt"]).unwrap();
    assert_eq!(fx.store.file_at(id, p("w.txt")).unwrap().unwrap(), b"a\r\nb $Id$\r\n");
    let id2 = fx.store.commit_full_scan(&fx.ign, "t").unwrap();
    assert!(id2.is_none(), "tam tarama içerik farkı görmemeli");
}

#[test]
fn history_has_line_stats_and_merge_attribution() {
    let mut fx = Fx::new();
    fx.write("a.txt", "1\n2\n3\n");
    fx.write("b.txt", "x\n");
    let base = fx.commit(&["a.txt", "b.txt"]).unwrap();
    fx.write("a.txt", "1\nIKI\n3\n4\n5\n");
    fx.commit(&["a.txt"]).unwrap();
    let h = fx.store.history(10).unwrap();
    let ch = &h[0].changed[0];
    assert_eq!((ch.additions, ch.deletions), (Some(3), Some(1)));
    assert!(!h[0].merge);
    // Karşı taraf b.txt'yi değiştirdi; birleştirme commit'i bu değişikliği birleştirene yazmamalı.
    let theirs = fake_commit(&fx.store, Some(base), &[("b.txt", Some(b"y\n"))]);
    let m = match fx.store.merge_with(theirs, "t").unwrap() {
        rustsync_core::merge::MergeOutcome::Clean(m) => m,
        o => panic!("{o:?}"),
    };
    fx.store.set_head(m).unwrap();
    let h = fx.store.history(10).unwrap();
    assert!(h[0].merge);
    assert!(h[0].changed.is_empty(), "temiz birleştirmede elle değişen dosya yok: {:?}", h[0].changed);
    let theirs_entry = h.iter().find(|c| c.id == theirs).unwrap();
    assert_eq!(theirs_entry.author, "arkadas");
    assert_eq!(theirs_entry.changed[0].path, std::path::PathBuf::from("b.txt"));
}

#[test]
fn full_scan_sees_same_size_edit_in_same_second() {
    let mut fx = Fx::new();
    fx.write("a.txt", "aaaa");
    fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    // Aynı boyut, aynı mtime (kaba zaman damgalı dosya sistemlerini taklit eder).
    let mt = std::fs::metadata(fx.work.join("a.txt")).unwrap().modified().unwrap();
    fx.write("a.txt", "bbbb");
    let f = std::fs::File::options().write(true).open(fx.work.join("a.txt")).unwrap();
    f.set_modified(mt).unwrap();
    drop(f);
    let id = fx.store.commit_full_scan(&fx.ign, "t").unwrap();
    assert!(id.is_some(), "aynı saniyedeki düzenleme kaçmamalı");
}

#[test]
fn fresh_files_are_not_reread_forever() {
    // Az önce kaydedilen dosyanın saati index'e çok yakın: bir sonraki taramada güvenmeyip yeniden okuyoruz.
    // Okuduktan sonra index'i yazmazsak her taramada (büyük dosyada pahalı) yeniden okunurdu.
    let mut fx = Fx::new();
    fx.write("a.txt", "aaaa");
    fx.store.commit_full_scan(&fx.ign, "t").unwrap().unwrap();
    let idx = fx.gitdir.join("index");
    let m1 = std::fs::metadata(&idx).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(fx.store.commit_full_scan(&fx.ign, "t").unwrap().is_none());
    let m2 = std::fs::metadata(&idx).unwrap().modified().unwrap();
    assert!(m2 > m1, "yeniden okunan dosyanın saati index'e yazılmalı");
    std::thread::sleep(std::time::Duration::from_millis(3100));
    assert!(fx.store.commit_full_scan(&fx.ign, "t").unwrap().is_none());
    // Artık güvenilir: bu taramada okunmadı, index de yazılmadı.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(fx.store.commit_full_scan(&fx.ign, "t").unwrap().is_none());
    let m3 = std::fs::metadata(&idx).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(fx.store.commit_full_scan(&fx.ign, "t").unwrap().is_none());
    assert_eq!(std::fs::metadata(&idx).unwrap().modified().unwrap(), m3, "değişmeyen dosya tekrar tekrar okunmamalı");
}

#[test]
fn same_content_committed_twice_and_large_files() {
    let mut fx = Fx::new();
    fx.write("a.txt", "ayni");
    fx.commit(&["a.txt"]).unwrap();
    fx.write("b.txt", "ayni");
    assert!(fx.commit(&["b.txt"]).is_some());
    let big = vec![7u8; 17 * 1024 * 1024];
    std::fs::write(fx.work.join("big.bin"), &big).unwrap();
    // Az önce yazılan büyük dosya "hâlâ yazılıyor" sayılır: yarım hâli kaydedilmez, atlanır.
    assert!(fx.commit(&["big.bin"]).is_none());
    assert_eq!(fx.store.skipped().len(), 1);
    assert_eq!(fx.store.skipped()[0].reason, rustsync_core::store::WRITING_REASON);
    let work = fx.work.clone();
    let settle = |name: &str| {
        let f = std::fs::File::options().write(true).open(work.join(name)).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(10)).unwrap();
    };
    settle("big.bin");
    let id = fx.commit(&["big.bin"]).unwrap();
    assert!(fx.store.skipped().is_empty());
    std::fs::write(fx.work.join("big2.bin"), &big).unwrap();
    settle("big2.bin");
    let id2 = fx.commit(&["big2.bin"]).unwrap();
    assert_eq!(fx.store.file_at(id, p("big.bin")).unwrap().unwrap().len(), big.len());
    assert_eq!(fx.store.file_at(id2, p("big2.bin")).unwrap().unwrap(), big);
}

/// Silinenler listesi: silinen ve hâlâ olmayan dosyalar, son silinişleriyle; geri gelen, taşınan ya da
/// aynı adla yeniden oluşturulan dosya listede yok.
#[test]
fn deleted_files_lists_only_gone_files() {
    let mut fx = Fx::new();
    for f in ["a.txt", "b.txt", "c.txt", "d/e.txt", "tasinan.txt"] {
        fx.write(f, f);
    }
    fx.commit(&["a.txt", "b.txt", "c.txt", "d/e.txt", "tasinan.txt"]).unwrap();
    fx.rm("a.txt");
    fx.rm("d/e.txt");
    let del1 = fx.commit(&["a.txt", "d/e.txt"]).unwrap();
    // b silinip geri geliyor: listede olmamalı.
    fx.rm("b.txt");
    fx.commit(&["b.txt"]).unwrap();
    fx.write("b.txt", "b2");
    fx.commit(&["b.txt"]).unwrap();
    // Aynı içerikle taşınan dosya silinmiş sayılmaz.
    fx.rm("tasinan.txt");
    fx.write("yeni/tasinan.txt", "tasinan.txt");
    fx.commit(&["tasinan.txt", "yeni/tasinan.txt"]).unwrap();
    // a.txt yeniden oluşturulup tekrar siliniyor: son silinişi görünmeli.
    fx.write("a.txt", "a2");
    fx.commit(&["a.txt"]).unwrap();
    fx.rm("a.txt");
    let del2 = fx.commit(&["a.txt"]).unwrap();

    let d = fx.store.deleted_files(100).unwrap();
    let names: Vec<&str> = d.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(names, vec!["a.txt", "d/e.txt"], "sadece şu an olmayan dosyalar, en yeni başta");
    assert_eq!(d[0].commit, del2);
    assert_eq!(d[1].commit, del1);
    assert_eq!(d[0].size, Some(2));
    assert!(d.iter().all(|x| x.available));
}

#[test]
fn find_by_name_searches_head_tree() {
    let mut fx = Fx::new();
    fx.write("Tasarim/Logo-Son.png", "x");
    fx.write("src/logo.rs", "yy");
    fx.write("notlar.txt", "z");
    fx.commit(&["Tasarim/Logo-Son.png", "src/logo.rs", "notlar.txt"]).unwrap();
    let mut r: Vec<String> = fx.store.find_by_name("LOGO", 10).unwrap().into_iter().map(|h| h.path).collect();
    r.sort();
    assert_eq!(r, vec!["Tasarim/Logo-Son.png".to_string(), "src/logo.rs".to_string()]);
    let dirs = fx.store.find_by_name("tasar", 10).unwrap();
    assert!(dirs.len() == 1 && dirs[0].is_dir && dirs[0].path == "Tasarim");
    assert_eq!(fx.store.find_by_name("o", 1).unwrap().len(), 1, "sınır aşılmamalı");
}
