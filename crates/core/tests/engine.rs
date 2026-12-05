use std::path::PathBuf;
use std::time::Duration;

use otonomsync_core::engine::{Engine, EngineEvent, FolderState};
use otonomsync_core::net::NetMode;
use tokio::sync::mpsc::Receiver;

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

fn folder_dir() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("proje");
    std::fs::create_dir_all(&p).unwrap();
    (t, p)
}

#[tokio::test]
async fn change_triggers_commit_after_debounce() {
    let mut e = engine().await;
    let (_t, dir) = folder_dir();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    wait_for(&mut e.rx, 10, |ev| matches!(ev, EngineEvent::State { state: FolderState::Waiting { .. }, .. })).await;
    let start = std::time::Instant::now();
    loop {
        if e.engine.history(id, 10).await.unwrap().len() == 1 {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "commit oluşmadı");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(start.elapsed() >= Duration::from_millis(500), "debounce beklenmedi");
}

#[tokio::test]
async fn ignored_change_no_commit() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::create_dir_all(dir.join("node_modules")).unwrap();
    std::fs::write(dir.join("node_modules/x.js"), "1").unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(e.engine.history(id, 10).await.unwrap().len(), 0);
}

#[tokio::test]
async fn non_empty_target_folder_rejected() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("var.txt"), "x").unwrap();
    let err = e.engine.add_folder(dir.clone(), false, Some(uuid::Uuid::new_v4())).await.unwrap_err();
    assert!(err.to_string().contains("boş değil"), "{err}");
}

#[tokio::test]
async fn startup_full_scan_commits_existing_files() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("var.txt"), "x").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    assert_eq!(e.engine.history(id, 10).await.unwrap().len(), 1);
}

async fn pair(a: &mut E, b: &mut E) {
    let ticket = a.engine.pairing_ticket().await.unwrap();
    b.engine.pair_join(&ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::Paired(_))).await;
}

#[tokio::test]
async fn two_engines_sync_and_offer_folder() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("ilk.txt"), "merhaba").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    a.engine.sync_now(id).await;
    let ev = wait_for(&mut b.rx, 20, |ev| matches!(ev, EngineEvent::FolderOffered { .. })).await;
    let EngineEvent::FolderOffered { folder, name } = ev else { unreachable!() };
    assert_eq!(folder, id);
    assert_eq!(name, "proje");
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(folder)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    a.engine.sync_now(id).await;
    wait_for(&mut b.rx, 20, |ev| matches!(ev, EngineEvent::State { state: FolderState::Synced { .. }, .. })).await;
    assert_eq!(std::fs::read_to_string(db.join("ilk.txt")).unwrap(), "merhaba");

    // B'de değişiklik → debounce → A'ya gider; B'nin kendi yazdığı dosya A'da yeniden tetiklemez
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(db.join("ikinci.txt"), "selam").unwrap();
    let start = std::time::Instant::now();
    while std::fs::read_to_string(da.join("ikinci.txt")).ok().as_deref() != Some("selam") {
        assert!(start.elapsed() < Duration::from_secs(20), "A'ya ulaşmadı");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    let ha = a.engine.history(id, 50).await.unwrap();
    let hb = b.engine.history(id, 50).await.unwrap();
    assert_eq!(ha[0].id, hb[0].id, "iki taraf aynı HEAD'de olmalı");
    assert_eq!(ha.len(), 2, "self-write yeni commit üretmemeli: {:?}", ha.iter().map(|c| &c.author).collect::<Vec<_>>());
}

#[tokio::test]
async fn file_diff_returns_before_and_after() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), "eski").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("a.txt"), "yeni").unwrap();
    let start = std::time::Instant::now();
    while e.engine.history(id, 10).await.unwrap().len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let h = e.engine.history(id, 10).await.unwrap();
    let (before, after) = e.engine.file_diff(id, h[0].id, std::path::Path::new("a.txt")).await.unwrap();
    assert_eq!(before.as_deref(), Some(&b"eski"[..]));
    assert_eq!(after.as_deref(), Some(&b"yeni"[..]));
    assert_eq!(e.engine.folder_root(id).unwrap(), dir);
}

#[tokio::test]
async fn restore_deleted_file_from_deleting_commit() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), "icerik").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::remove_file(dir.join("a.txt")).unwrap();
    let start = std::time::Instant::now();
    while e.engine.history(id, 10).await.unwrap().len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let del = e.engine.history(id, 10).await.unwrap()[0].id;
    // Silme commit'i seçildiğinde dosya, silinmeden önceki hâliyle geri gelmeli.
    e.engine.restore(id, del, Some("a.txt".into())).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "icerik");
}

#[tokio::test]
async fn readd_removed_folder_starts_fresh() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.remove_folder(id).await.unwrap();
    let (_t2, empty) = folder_dir();
    e.engine.add_folder(empty.clone(), false, Some(id)).await.unwrap();
    // Eski depo yeniden kullanılsaydı "her şeyi sil" commit'i oluşurdu.
    assert_eq!(e.engine.history(id, 10).await.unwrap().len(), 0);
}
