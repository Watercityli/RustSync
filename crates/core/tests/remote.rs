//! Telefon (klasörü indirmeyen üye) ekip klasörüne bakar: liste, doğrulanmış indirme, güvenlik.

use std::time::Duration;

use rand::{RngCore, SeedableRng};
use rustsync_core::engine::{Engine, EngineEvent};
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

async fn until<F: FnMut() -> bool>(secs: u64, what: &str, mut f: F) {
    let start = std::time::Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(secs), "zaman aşımı: {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn pair(a: &mut E, b: &E) {
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(e) = a.rx.recv().await {
            if matches!(e, EngineEvent::InviteAccepted { .. }) {
                return;
            }
        }
    })
    .await
    .unwrap();
}

fn rnd(n: usize, seed: u64) -> Vec<u8> {
    let mut v = vec![0u8; n];
    rand::rngs::StdRng::seed_from_u64(seed).fill_bytes(&mut v);
    v
}

#[tokio::test(flavor = "multi_thread")]
async fn phone_lists_and_fetches_verified_files() {
    let mut pc = engine().await;
    let phone = engine().await;
    pair(&mut pc, &phone).await;
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("proje");
    std::fs::create_dir_all(root.join("alt klasör")).unwrap();
    let big = rnd(9 * 1024 * 1024 + 7, 1);
    std::fs::write(root.join("video.mp4"), &big).unwrap();
    std::fs::write(root.join("not.txt"), "merhaba telefon").unwrap();
    std::fs::write(root.join("alt klasör").join("boş.txt"), "").unwrap();
    let id = pc.engine.add_folder(root.clone(), true, None).await.unwrap();
    let ph = phone.engine.clone();
    until(30, "telefon klasörü ve tutanı görür", || {
        ph.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id) && t.members.iter().any(|m| !m.me && m.folders.contains(&id)))
    })
    .await;

    let top = phone.engine.remote_list(id, "").await.unwrap();
    let names: Vec<&str> = top.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["alt klasör", "not.txt", "video.mp4"], "önce klasörler, sonra adla");
    assert_eq!(top[2].size, big.len() as u64);
    let sub = phone.engine.remote_list(id, "alt klasör").await.unwrap();
    assert_eq!(sub.len(), 1);
    assert_eq!(sub[0].path, "alt klasör/boş.txt");

    let cache = tempfile::tempdir().unwrap();
    let dest = cache.path().join("video.mp4");
    phone.engine.remote_fetch(id, "video.mp4", &dest, |_, _| {}).await.unwrap();
    assert!(std::fs::read(&dest).unwrap() == big);
    let d2 = cache.path().join("boş.txt");
    phone.engine.remote_fetch(id, "alt klasör/boş.txt", &d2, |_, _| {}).await.unwrap();
    assert_eq!(std::fs::read(&d2).unwrap().len(), 0);

    // Yarım kalmış indirme kaldığı yerden sürer.
    let d3 = cache.path().join("v2.mp4");
    std::fs::write(cache.path().join(".v2.mp4.rustsync-part"), &big[..3_000_000]).unwrap();
    let first = std::sync::Mutex::new(None);
    phone.engine.remote_fetch(id, "video.mp4", &d3, |g, _| {
        first.lock().unwrap().get_or_insert(g);
    })
    .await
    .unwrap();
    assert_eq!(*first.lock().unwrap(), Some(3_000_000));
    assert!(std::fs::read(&d3).unwrap() == big);

    // Klasörün dışına çıkmak ve olmayan dosya.
    for bad in ["../dışarı.txt", "/etc/passwd", "alt klasör/../../x", ""] {
        assert!(phone.engine.remote_fetch(id, bad, &cache.path().join("x"), |_, _| {}).await.is_err(), "{bad}");
    }
    assert!(phone.engine.remote_list(id, "../").await.is_err());
    assert!(phone.engine.remote_fetch(id, "yok.txt", &cache.path().join("y"), |_, _| {}).await.is_err());
    // Telefon hiçbir şey yazmadı: masaüstü klasörü aynı.
    assert_eq!(std::fs::read_to_string(root.join("not.txt")).unwrap(), "merhaba telefon");
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_holding_the_folder_gives_clear_error() {
    let mut pc = engine().await;
    let phone = engine().await;
    pair(&mut pc, &phone).await;
    let ph = phone.engine.clone();
    until(30, "üye görünür", || ph.team().is_some_and(|t| t.members.len() == 2)).await;
    let e = phone.engine.remote_list(uuid::Uuid::new_v4(), "").await.unwrap_err().to_string();
    assert!(e.contains("kimsenin"), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_cannot_browse() {
    let pc = engine().await;
    let stranger = rustsync_core::net::Net::start([77; 32], NetMode::LocalOnly).await.unwrap();
    let conn = stranger.connect_addr(pc.engine.net_ref().addr(), rustsync_core::net::REMOTE_ALPN).await;
    // Bağlantı kurulsa bile hemen kapatılır; istek cevapsız kalır.
    if let Ok(c) = conn {
        let r = tokio::time::timeout(Duration::from_secs(10), async {
            let (mut s, mut r) = c.open_bi().await?;
            s.write_all(&[0, 0, 0, 1, 0]).await?;
            let mut b = [0u8; 4];
            r.read_exact(&mut b).await?;
            anyhow::Ok(())
        })
        .await;
        assert!(!matches!(r, Ok(Ok(()))), "yabancı cevap almamalı");
    }
}
