// Disk dolu koruması (0.9.29): yer yoksa hiçbir dosyaya dokunulmasın, yer açılınca senkron kendiliğinden sürsün.
mod common;
use common::*;
use rustsync_core::engine::{Engine, EngineEvent, FolderState};
use rustsync_core::net::NetMode;
use rustsync_core::space::{self, DiskFull};
use rustsync_core::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::mpsc::Receiver;

fn paths(v: &[&str]) -> Vec<PathBuf> {
    v.iter().map(PathBuf::from).collect()
}

fn leftovers(dir: &std::path::Path) -> Vec<String> {
    walk(dir).into_iter().filter(|n| n.contains("rustsync-tmp")).collect()
}

fn walk(dir: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            if e.file_name() != ".git" {
                out.extend(walk(&p));
            }
        } else {
            out.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    out
}

#[test]
fn full_disk_touches_nothing_then_applies_when_space_returns() {
    let mut fx = Fx::new();
    fx.write("a.txt", "eski");
    fx.write("sil.txt", "x");
    let from = fx.commit(&["a.txt", "sil.txt"]).unwrap();
    let big = vec![7u8; 300_000];
    let to = fake_commit(&fx.store, Some(from), &[("a.txt", Some(b"yeni")), ("sil.txt", None), ("buyuk.bin", Some(&big))]);
    let snap = snapshot(&fx.work, &paths(&["a.txt", "sil.txt", "buyuk.bin"])).unwrap();

    // Diskte 1 MB var: 64 MB'lık payın altında, yazma yapılmamalı.
    space::set_free_space_for_tests(&fx.work, Some(1024 * 1024));
    let err = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap_err();
    let d = space::disk_full(&err).expect("disk dolu hatası tanınmalı");
    assert_eq!(d, DiskFull { need: 300_000 + 4, free: 1024 * 1024 });
    // Hiçbir şeye dokunulmadı: ne silme ne yazma, geride geçici dosya yok.
    assert_eq!(fx.read("a.txt").as_deref(), Some("eski"));
    assert_eq!(fx.read("sil.txt").as_deref(), Some("x"));
    assert!(!fx.work.join("buyuk.bin").exists());
    assert!(leftovers(&fx.work).is_empty());

    // Yer açıldı: aynı değişiklik baştan sona uygulanır.
    space::set_free_space_for_tests(&fx.work, None);
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    assert!(matches!(r, ApplyResult::Done), "{r:?}");
    assert_eq!(fx.read("a.txt").as_deref(), Some("yeni"));
    assert!(fx.read("sil.txt").is_none());
    assert_eq!(std::fs::read(fx.work.join("buyuk.bin")).unwrap(), big);
    assert!(leftovers(&fx.work).is_empty());
}

#[test]
fn deleting_works_even_when_disk_is_full() {
    let mut fx = Fx::new();
    fx.write("sil.txt", "x");
    let from = fx.commit(&["sil.txt"]).unwrap();
    let to = fake_commit(&fx.store, Some(from), &[("sil.txt", None)]);
    let snap = snapshot(&fx.work, &paths(&["sil.txt"])).unwrap();
    space::set_free_space_for_tests(&fx.work, Some(0));
    let r = apply_tree(&fx.store, Some(from), to, &snap, &SelfWrites::default()).unwrap();
    space::set_free_space_for_tests(&fx.work, None);
    assert!(matches!(r, ApplyResult::Done), "silmek yer açar, engellenmemeli: {r:?}");
    assert!(fx.read("sil.txt").is_none());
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

#[tokio::test(flavor = "multi_thread")]
async fn receiver_with_full_disk_waits_and_resumes() {
    let mut a = engine().await;
    let mut b = engine().await;
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::InviteAccepted { .. })).await;

    let ta = tempfile::tempdir().unwrap();
    let da = ta.path().join("proje");
    std::fs::create_dir_all(&da).unwrap();
    std::fs::write(da.join("ilk.txt"), "merhaba").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;

    // B'nin klasörünün olduğu "disk" dolu.
    let tb = tempfile::tempdir().unwrap();
    let db = tb.path().join("proje");
    std::fs::create_dir_all(&db).unwrap();
    space::set_free_space_for_tests(tb.path(), Some(10 * 1024 * 1024));
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    let st = wait_for(&mut b.rx, 30, |e| matches!(e, EngineEvent::State { folder, state: FolderState::DiskFull { .. } } if *folder == id)).await;
    if let EngineEvent::State { state: FolderState::DiskFull { need, free }, .. } = st {
        assert_eq!(need, 7);
        assert_eq!(free, 10 * 1024 * 1024);
    }
    assert!(!db.join("ilk.txt").exists(), "yer yokken dosya yazılmamalı");
    assert!(leftovers(&db).is_empty());

    // Yer açılınca bir sonraki denemede (ya da elle senkronda) gelir.
    space::set_free_space_for_tests(tb.path(), None);
    b.engine.sync_now(id).await;
    until(30, "dosya yer açılınca B'ye", || std::fs::read_to_string(db.join("ilk.txt")).ok().as_deref() == Some("merhaba")).await;
}
