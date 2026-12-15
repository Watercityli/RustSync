// Senkronu süreli duraklatma: duraklatılınca ne gider ne gelir, dosyalar yine yerel sürüm olur,
// sohbet çalışmaya devam eder; süre dolunca ya da sürdürünce bekleyenler kendiliğinden geçer.
use std::path::PathBuf;
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent, FolderState};
use rustsync_core::net::NetMode;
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

async fn pair(a: &mut E, b: &mut E) {
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::InviteAccepted { .. })).await;
}

async fn until<F: FnMut() -> bool>(secs: u64, what: &str, mut f: F) {
    let start = std::time::Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(secs), "zaman aşımı: {what}");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

fn read(p: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

/// İki üye, ortak bir klasör: A paylaşır, B katılır ve ilk dosya B'ye gelir.
async fn shared() -> (E, E, uuid::Uuid, (tempfile::TempDir, PathBuf), (tempfile::TempDir, PathBuf)) {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (ta, da) = folder_dir();
    std::fs::write(da.join("x.txt"), "1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takımda", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    until(20, "ilk senkron", || read(&db.join("x.txt")).as_deref() == Some("1")).await;
    (a, b, id, (ta, da), (tb, db))
}

#[tokio::test]
async fn pause_stops_both_directions_keeps_versions_and_chat() {
    let (a, mut b, id, (_ta, da), (_tb, db)) = shared().await;
    let until_at = b.engine.pause_sync(3600).unwrap().expect("süreli duraklatmanın bitişi olmalı");
    assert!(until_at > 0);
    assert!(matches!(b.engine.pause_state(), Some(Some(_))));
    wait_for(&mut b.rx, 5, |e| matches!(e, EngineEvent::PauseChanged { paused: true, .. })).await;

    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(da.join("x.txt"), "2").unwrap();
    std::fs::write(db.join("b.txt"), "B'den").unwrap();
    // B'de değişiklik yine yerel sürüm olur.
    let before = b.engine.history(id, 50).await.unwrap().len();
    let bb = b.engine.clone();
    let start = std::time::Instant::now();
    loop {
        if bb.history(id, 50).await.unwrap().len() > before {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "duraklatmada yerel sürüm oluşmadı");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(read(&db.join("x.txt")).as_deref(), Some("1"), "duraklatılmışken değişiklik gelmemeli");
    assert!(!da.join("b.txt").exists(), "duraklatılmışken değişiklik gitmemeli");

    // Ekip sohbeti duraklatmadan etkilenmez.
    a.engine.send_chat("duraklatmada da gelir").await.unwrap();
    until(25, "sohbet B'ye", || bb.chat(10).iter().any(|m| m.text == "duraklatmada da gelir")).await;

    // Sürdürünce iki yön de kendiliğinden geçer.
    b.engine.resume_sync().unwrap();
    assert!(b.engine.pause_state().is_none());
    until(25, "A'nın değişikliği B'ye", || read(&db.join("x.txt")).as_deref() == Some("2")).await;
    until(25, "B'nin dosyası A'ya", || read(&da.join("b.txt")).as_deref() == Some("B'den")).await;
}

#[tokio::test]
async fn paused_folder_still_syncs_on_explicit_sync_now() {
    let (_a, b, id, (_ta, da), (_tb, db)) = shared().await;
    b.engine.pause_sync(0).unwrap();
    assert_eq!(b.engine.pause_state(), Some(None), "süresiz duraklatma");
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(da.join("x.txt"), "elle").unwrap();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(read(&db.join("x.txt")).as_deref(), Some("1"));
    b.engine.sync_now(id).await;
    until(25, "Senkronla tek seferlik getirir", || read(&db.join("x.txt")).as_deref() == Some("elle")).await;
    assert!(b.engine.pause_state().is_some(), "tek seferlik senkron duraklatmayı bitirmemeli");
}

#[tokio::test]
async fn timed_pause_ends_by_itself() {
    let (_a, mut b, id, (_ta, da), (_tb, db)) = shared().await;
    b.engine.pause_sync(4).unwrap();
    let st = wait_for(&mut b.rx, 10, |e| matches!(e, EngineEvent::State { folder, state: FolderState::Paused { .. } } if *folder == id)).await;
    if let EngineEvent::State { state: FolderState::Paused { until, .. }, .. } = st {
        assert!(until.is_some());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(da.join("x.txt"), "süre doldu").unwrap();
    wait_for(&mut b.rx, 15, |e| matches!(e, EngineEvent::PauseChanged { paused: false, .. })).await;
    until(25, "süre dolunca gelir", || read(&db.join("x.txt")).as_deref() == Some("süre doldu")).await;
    assert!(b.engine.pause_state().is_none());
}

#[tokio::test]
async fn pause_survives_restart_and_expired_pause_is_cleared() {
    let data = tempfile::tempdir().unwrap();
    let (e, _rx) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    let at = e.engine_pause(3600);
    e.shutdown().await;
    drop(e);
    let (e2, _rx2) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    assert_eq!(e2.pause_state(), Some(Some(at)), "yeniden açılınca duraklatma sürmeli");
    e2.resume_sync().unwrap();
    assert!(e2.settings().paused_until.is_none());
    e2.shutdown().await;
    drop(e2);

    // Süresi dolmuş duraklatma açılışta temizlenir.
    let (e3, _rx3) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    e3.pause_sync(1).unwrap();
    e3.shutdown().await;
    drop(e3);
    tokio::time::sleep(Duration::from_millis(2100)).await;
    let (e4, _rx4) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    assert!(e4.pause_state().is_none(), "süresi dolan duraklatma açılışta bitmeli");
    assert!(e4.settings().paused_until.is_none());
    e4.shutdown().await;
}

trait PauseExt {
    fn engine_pause(&self, secs: u64) -> i64;
}
impl PauseExt for Engine {
    fn engine_pause(&self, secs: u64) -> i64 {
        self.pause_sync(secs).unwrap().unwrap()
    }
}
