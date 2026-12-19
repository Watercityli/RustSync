// 0.9.43: izleyici rolü (motor uygular, arayüz değil) ve telefondaki Wi-Fi beklemesi + "şu kadar inecek".
use std::path::PathBuf;
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent, FolderState};
use rustsync_core::team::Role;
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
async fn viewer_sees_changes_but_cannot_change_anything() {
    let (a, mut b, id, (_ta, da), (_tb, db)) = shared().await;
    let b_id = b.engine.team().unwrap().members.iter().find(|m| m.me).unwrap().id.clone();
    a.engine.set_role(&b_id, Role::Viewer).await.unwrap();
    let bb = b.engine.clone();
    until(20, "B izleyici oldu", || bb.team().is_some_and(|t| t.my_role == Role::Viewer && !t.my_perms.edit)).await;

    // Sahibin değişikliği izleyiciye gelir.
    std::fs::write(da.join("x.txt"), "2").unwrap();
    until(30, "değişiklik izleyicide", || read(&db.join("x.txt")).as_deref() == Some("2")).await;
    // İzleyicide dosyalar salt okunur.
    until(10, "salt okunur", || std::fs::metadata(db.join("x.txt")).map(|m| m.permissions().readonly()).unwrap_or(false)).await;

    // İzleyici yine de değiştirirse (öznitelik kaldırılıp): geri alınır, kendi yazdığı kopya olarak kalır.
    let mut p = std::fs::metadata(db.join("x.txt")).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    p.set_readonly(false);
    std::fs::set_permissions(db.join("x.txt"), p).unwrap();
    std::fs::write(db.join("x.txt"), "izleyici yazdı").unwrap();
    let ev = wait_for(&mut b.rx, 20, |e| matches!(e, EngineEvent::ReadOnlyReverted { .. })).await;
    let EngineEvent::ReadOnlyReverted { copies, .. } = ev else { unreachable!() };
    assert_eq!(read(&db.join("x.txt")).as_deref(), Some("2"));
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(read(&db.join(&copies[0])).as_deref(), Some("izleyici yazdı"));

    // Sahibe hiçbir şey gitmez.
    std::fs::write(db.join("yeni.txt"), "izleyiciden").unwrap();
    b.engine.sync_now(id).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(read(&da.join("x.txt")).as_deref(), Some("2"));
    assert!(read(&da.join("yeni.txt")).is_none());
    assert!(std::fs::read_dir(&da).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("senin değişikliğin")));

    // İzleyici sohbet edebilir (varsayılan), davet edemez.
    b.engine.send_chat("merhaba").await.unwrap();
    assert!(b.engine.create_invite().await.is_err());

    // Sahip izleyiciyi tekrar üye yapınca dosyalar yazılabilir olur.
    a.engine.set_role(&b_id, Role::Member).await.unwrap();
    until(20, "tekrar üye", || bb.team().is_some_and(|t| t.my_perms.edit)).await;
    until(10, "yazılabilir", || std::fs::metadata(db.join("x.txt")).map(|m| !m.permissions().readonly()).unwrap_or(false)).await;
}

#[tokio::test]
async fn member_perms_off_blocks_edits_in_engine() {
    let (a, b, _id, (_ta, da), (_tb, db)) = shared().await;
    let mut p = a.engine.team().unwrap().perms;
    p.member.edit = false;
    p.member.chat = false;
    a.engine.set_role_perms(p).await.unwrap();
    let bb = b.engine.clone();
    until(20, "izin B'ye geldi", || bb.team().is_some_and(|t| !t.my_perms.edit)).await;
    assert!(b.engine.send_chat("yazamam").await.is_err());
    // Üye değil sahip değiştirir: geçer.
    std::fs::write(da.join("x.txt"), "3").unwrap();
    until(30, "değişiklik üyede", || read(&db.join("x.txt")).as_deref() == Some("3")).await;
}

#[tokio::test]
async fn wifi_hold_waits_then_tells_size_and_manual_sync_works() {
    let (a, mut b, id, (_ta, da), (_tb, db)) = shared().await;
    let _ = a;
    b.engine.set_net_hold(true);
    wait_for(&mut b.rx, 10, |e| matches!(e, EngineEvent::State { state: FolderState::WaitingWifi { .. }, .. })).await;
    std::fs::write(da.join("buyuk.bin"), vec![7u8; 300_000]).unwrap();
    std::fs::write(da.join("x.txt"), "beklesin").unwrap();
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert!(read(&db.join("buyuk.bin")).is_none(), "Wi-Fi beklenirken inmemeli");
    let bb = b.engine.clone();
    let mut got = (0, 0);
    for _ in 0..40 {
        if let Ok(x) = bb.pending_download(id).await {
            if x.1 >= 2 {
                got = x;
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    assert_eq!(got.1, 2, "{got:?}");
    assert!(got.0 >= 300_000, "{got:?}");
    // Elle "Senkronla" bekleme sırasında da çalışır.
    b.engine.sync_now(id).await;
    until(30, "elle senkron", || read(&db.join("x.txt")).as_deref() == Some("beklesin")).await;
    assert_eq!(b.engine.pending_download(id).await.unwrap(), (0, 0));
    // Bekleme kalkınca otomatik senkron geri gelir.
    b.engine.set_net_hold(false);
    std::fs::write(da.join("x.txt"), "wifi geldi").unwrap();
    until(30, "otomatik", || read(&db.join("x.txt")).as_deref() == Some("wifi geldi")).await;
}
