// Hız sınırı testleri: gerçek iroh bağlantısı üstünden bayt bayt aynı mı geliyor ve sınır tutuyor mu?
mod common;
use common::*;
use rustsync_core::session::{run_session, SessionOutcome, Side};
use rustsync_core::writer::SelfWrites;
use std::time::{Duration, Instant};

use rand::RngCore;
use rustsync_core::net::{new_pairing_code, Net, NetMode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn paired() -> (Net, Net) {
    let a = Net::start([11; 32], NetMode::LocalOnly).await.unwrap();
    let b = Net::start([12; 32], NetMode::LocalOnly).await.unwrap();
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let (pa, pb) = tokio::join!(a.pair_accept(&code, "A"), b.pair_join(&ticket, "B"));
    a.set_peer(Some(pa.unwrap()));
    b.set_peer(Some(pb.unwrap()));
    (a, b)
}

/// `b`'den `a`'ya `data` gönderir; geçen süreyi ve gelen veriyi döner.
async fn send(a: &Net, b: &Net, data: &[u8]) -> (Duration, Vec<u8>) {
    let folder = uuid::Uuid::new_v4();
    let (conn, acc) = tokio::join!(b.connect(folder, "x"), a.accept());
    let (mut sb, (_, _, mut sa)) = (conn.unwrap(), acc.unwrap());
    let len = data.len();
    let t = Instant::now();
    let w = async {
        sb.write_all(data).await.unwrap();
        sb.flush().await.unwrap();
        sb
    };
    let r = async {
        let mut got = vec![0u8; len];
        sa.read_exact(&mut got).await.unwrap();
        got
    };
    let (sb, got) = tokio::join!(w, r);
    let took = t.elapsed();
    drop(sb);
    (took, got)
}

fn random(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut v);
    v
}

#[tokio::test]
async fn no_limit_is_fast_and_exact() {
    let (a, b) = paired().await;
    assert_eq!(b.speed_limits(), (0, 0));
    let data = random(2 * 1024 * 1024);
    let (took, got) = tokio::time::timeout(Duration::from_secs(30), send(&a, &b, &data)).await.unwrap();
    assert!(got == data, "veri bozuldu");
    assert!(took < Duration::from_secs(3), "sınırsızken yavaş: {took:?}");
}

#[tokio::test]
async fn upload_limit_holds_and_data_is_exact() {
    let (a, b) = paired().await;
    // 128 KB/sn ile 384 KB: kovanın küçük başlangıç payıyla birlikte ~2.9 sn sürmeli.
    b.set_speed_limits(128, 0);
    let data = random(384 * 1024);
    let (took, got) = tokio::time::timeout(Duration::from_secs(30), send(&a, &b, &data)).await.unwrap();
    assert!(got == data, "veri bozuldu");
    assert!(took >= Duration::from_millis(2600), "sınır tutmadı: {took:?}");
    assert!(took <= Duration::from_secs(6), "sınırdan çok yavaş: {took:?}");
}

#[tokio::test]
async fn download_limit_holds_and_data_is_exact() {
    let (a, b) = paired().await;
    // Bu sefer alan taraf (a) sınırlı: 128 KB/sn indirme.
    a.set_speed_limits(0, 128);
    let data = random(384 * 1024);
    let (took, got) = tokio::time::timeout(Duration::from_secs(30), send(&a, &b, &data)).await.unwrap();
    assert!(got == data, "veri bozuldu");
    // QUIC alıcı penceresi bir miktar veriyi önden kabul edebilir; yine de en az ~2 sn sürmeli.
    assert!(took >= Duration::from_millis(2000), "indirme sınırı tutmadı: {took:?}");
    assert!(took <= Duration::from_secs(6), "sınırdan çok yavaş: {took:?}");
}

#[tokio::test]
async fn limit_change_applies_to_running_transfer() {
    let (a, b) = paired().await;
    // Çok düşük sınırla başla, sonra kaldır: aktarım hemen hızlanıp bitmeli.
    b.set_speed_limits(16, 0);
    let data = random(1024 * 1024);
    let b2 = b.clone();
    let lift = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        b2.set_speed_limits(0, 0);
    });
    // 16 KB/sn ile 1 MB ~64 sn sürerdi; sınır kalkınca birkaç saniyede bitmeli.
    let (took, got) = tokio::time::timeout(Duration::from_secs(20), send(&a, &b, &data)).await.unwrap();
    lift.await.unwrap();
    assert!(got == data, "veri bozuldu");
    assert!(took < Duration::from_secs(10), "{took:?}");
}

#[tokio::test]
async fn engine_saves_limits_across_restart() {
    use rustsync_core::engine::Engine;
    let data = tempfile::tempdir().unwrap();
    {
        let (engine, _rx) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
        assert_eq!(engine.speed_limits(), (0, 0));
        engine.set_speed_limits(256, 2048).unwrap();
        assert_eq!(engine.speed_limits(), (256, 2048));
        assert_eq!(engine.settings().up_limit_kbps, 256);
        engine.shutdown().await;
    }
    let (engine, _rx) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    assert_eq!(engine.speed_limits(), (256, 2048));
    // Sıfır = sınırsız; ayar dosyasından da düşer.
    engine.set_speed_limits(0, 0).unwrap();
    assert_eq!(engine.speed_limits(), (0, 0));
    let raw = std::fs::read_to_string(data.path().join("settings.json")).unwrap();
    assert!(!raw.contains("limit_kbps"), "{raw}");
    engine.shutdown().await;
}

#[tokio::test]
async fn full_sync_session_under_both_limits_keeps_files_intact() {
    // Gerçek senkron oturumu: iki taraf da sınırlı, birkaç dosya (biri ikili ve büyükçe) bozulmadan gitmeli.
    let (a, b) = paired().await;
    a.set_speed_limits(256, 256);
    b.set_speed_limits(256, 256);
    let mut fa = Fx::new();
    let mut fb = Fx::new();
    let big = random(300 * 1024);
    std::fs::write(fb.work.join("foto.bin"), &big).unwrap();
    fb.write("notlar/a.txt", "merhaba");
    fb.write("b.txt", &"satır\n".repeat(5000));
    fb.commit(&["foto.bin", "notlar/a.txt", "b.txt"]).unwrap();
    let folder = uuid::Uuid::new_v4();
    let (conn, acc) = tokio::join!(b.connect(folder, "proje"), a.accept());
    let (mut sb, (_f, _n, mut sa)) = (conn.unwrap(), acc.unwrap());
    let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
    let t = Instant::now();
    let (ra, rb) = tokio::time::timeout(Duration::from_secs(60), async {
        tokio::join!(
            async {
                let r = run_session(Side { store: &mut fa.store, folder, node: a.node_id(), wants_sync: false, author: "A".into(), self_writes: &swa, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, &mut sa).await;
                sa.close().await;
                r
            },
            async {
                let r = run_session(Side { store: &mut fb.store, folder, node: b.node_id(), wants_sync: true, author: "B".into(), self_writes: &swb, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, &mut sb).await;
                sb.close().await;
                r
            }
        )
    })
    .await
    .unwrap();
    assert!(matches!(ra.unwrap(), SessionOutcome::Synced { .. }));
    assert!(matches!(rb.unwrap(), SessionOutcome::Synced { .. }));
    assert!(std::fs::read(fa.work.join("foto.bin")).unwrap() == big, "ikili dosya bozuldu");
    assert_eq!(fa.read("notlar/a.txt").unwrap(), "merhaba");
    assert_eq!(fa.read("b.txt").unwrap(), "satır\n".repeat(5000));
    // 300 KB rastgele veri sıkışmaz; 256 KB/sn ile en az ~1 sn sürmeli.
    assert!(t.elapsed() >= Duration::from_millis(900), "{:?}", t.elapsed());
}
