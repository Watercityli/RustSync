// Çalıştırılabilir dosyalar (0.9.30): Linux/macOS'ta `chmod +x` yapılmış betik karşıya da çalıştırılabilir gitsin.
// Windows'ta böyle bir izin yok, o yüzden bu testler sadece Linux/macOS'ta koşuyor.
#![cfg(unix)]
mod common;
use common::*;
use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use rustsync_core::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc::Receiver;

const EXEC: i32 = 0o100755;
const PLAIN: i32 = 0o100644;

fn chmod(p: &Path, mode: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn is_exec(p: &Path) -> bool {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o100 != 0
}

fn mode_in(fx: &Fx, commit: git2::Oid, rel: &str) -> i32 {
    fx.store.repo().find_commit(commit).unwrap().tree().unwrap().get_path(p(rel)).unwrap().filemode()
}

/// `parent` üzerine `rel` dosyasını verilen modla koyan "karşı taraf" commit'i.
fn commit_with_mode(fx: &Fx, parent: git2::Oid, rel: &str, data: &[u8], mode: i32) -> git2::Oid {
    let repo = fx.store.repo();
    let base = repo.find_commit(parent).unwrap().tree().unwrap();
    let mut tb = repo.treebuilder(Some(&base)).unwrap();
    tb.insert(rel, repo.blob(data).unwrap(), mode).unwrap();
    let tree = repo.find_tree(tb.write().unwrap()).unwrap();
    let sig = git2::Signature::now("arkadas", "a@rustsync").unwrap();
    repo.commit(None, &sig, &sig, "theirs", &tree, &[&repo.find_commit(parent).unwrap()]).unwrap()
}

#[test]
fn exec_bit_is_recorded_and_chmod_alone_is_a_change() {
    let mut fx = Fx::new();
    fx.write("kur.sh", "#!/bin/sh\necho selam\n");
    fx.write("not.txt", "düz");
    chmod(&fx.work.join("kur.sh"), 0o755);
    let c1 = fx.commit(&["kur.sh", "not.txt"]).unwrap();
    assert_eq!(mode_in(&fx, c1, "kur.sh"), EXEC);
    assert_eq!(mode_in(&fx, c1, "not.txt"), PLAIN);

    // İçerik ve saat aynı, sadece izin değişti: yine de yeni sürüm olmalı.
    chmod(&fx.work.join("kur.sh"), 0o644);
    let c2 = fx.commit(&["kur.sh"]).expect("sadece izin değişikliği kaçmamalı");
    assert_eq!(mode_in(&fx, c2, "kur.sh"), PLAIN);

    // Değişiklik yoksa boş commit yok.
    assert_eq!(fx.commit(&["kur.sh", "not.txt"]), None);
}

#[test]
fn receiver_gets_exec_bit_and_loses_it_again() {
    let mut fx = Fx::new();
    fx.write("kur.sh", "#!/bin/sh\n");
    let c1 = fx.commit(&["kur.sh"]).unwrap();
    assert!(!is_exec(&fx.work.join("kur.sh")));

    // Karşı taraf betiği çalıştırılabilir yaptı (içerik aynı).
    let c2 = commit_with_mode(&fx, c1, "kur.sh", b"#!/bin/sh\n", EXEC);
    let snap = snapshot(&fx.work, &[PathBuf::from("kur.sh")]).unwrap();
    let r = apply_tree(&fx.store, Some(c1), c2, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(r, ApplyResult::Done), "{r:?}");
    assert!(is_exec(&fx.work.join("kur.sh")));
    assert_eq!(fx.read("kur.sh").unwrap(), "#!/bin/sh\n");

    // Yeni gelen çalıştırılabilir dosya da öyle yazılır.
    let c3 = commit_with_mode(&fx, c2, "yeni.sh", b"echo 1\n", EXEC);
    let snap = snapshot(&fx.work, &[PathBuf::from("yeni.sh")]).unwrap();
    assert!(matches!(apply_tree(&fx.store, Some(c2), c3, &snap, &SelfWrites::default()).unwrap(), ApplyResult::Done));
    assert!(is_exec(&fx.work.join("yeni.sh")));

    // Geri alındıysa burada da kalkar.
    let c4 = commit_with_mode(&fx, c3, "kur.sh", b"#!/bin/sh\n", PLAIN);
    let snap = snapshot(&fx.work, &[PathBuf::from("kur.sh")]).unwrap();
    assert!(matches!(apply_tree(&fx.store, Some(c3), c4, &snap, &SelfWrites::default()).unwrap(), ApplyResult::Done));
    assert!(!is_exec(&fx.work.join("kur.sh")));
}

struct E {
    _data: tempfile::TempDir,
    engine: Engine,
    rx: Receiver<EngineEvent>,
}

async fn engine() -> E {
    let data = tempfile::tempdir().unwrap();
    let (engine, rx) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    E { _data: data, engine, rx }
}

async fn wait_for<F: Fn(&EngineEvent) -> bool>(rx: &mut Receiver<EngineEvent>, secs: u64, f: F) -> EngineEvent {
    tokio::time::timeout(Duration::from_secs(secs), async {
        loop {
            let e = rx.recv().await.expect("olay kanalı kapandı");
            if f(&e) {
                return e;
            }
        }
    })
    .await
    .expect("beklenen olay gelmedi")
}

async fn until<F: FnMut() -> bool>(secs: u64, what: &str, mut f: F) {
    let start = std::time::Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(secs), "zaman aşımı: {what}");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn script_stays_runnable_across_devices() {
    let mut a = engine().await;
    let b = engine().await;
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::InviteAccepted { .. })).await;

    let ta = tempfile::tempdir().unwrap();
    let da = ta.path().join("proje");
    std::fs::create_dir_all(&da).unwrap();
    std::fs::write(da.join("kur.sh"), "#!/bin/sh\necho selam\n").unwrap();
    chmod(&da.join("kur.sh"), 0o755);
    std::fs::write(da.join("oku.txt"), "beni").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;

    let tb = tempfile::tempdir().unwrap();
    let db = tb.path().join("proje");
    std::fs::create_dir_all(&db).unwrap();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    until(30, "dosyalar B'ye", || db.join("kur.sh").exists() && db.join("oku.txt").exists()).await;
    assert!(is_exec(&db.join("kur.sh")), "betik B'de de çalıştırılabilir olmalı");
    assert!(!is_exec(&db.join("oku.txt")));
}
