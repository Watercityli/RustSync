mod common;
use common::*;
use otonomsync_core::net::{new_pairing_code, Net, NetMode};
use otonomsync_core::session::{run_session, SessionOutcome, Side};
use otonomsync_core::writer::SelfWrites;
use std::time::Duration;

async fn two() -> (Net, Net) {
    let a = Net::start([1; 32], NetMode::LocalOnly).await.unwrap();
    let b = Net::start([2; 32], NetMode::LocalOnly).await.unwrap();
    (a, b)
}

async fn paired() -> (Net, Net) {
    let (a, b) = two().await;
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let (pa, pb) = tokio::join!(a.pair_accept(&code, "A-pc"), b.pair_join(&ticket, "B-pc"));
    let (pa, pb) = (pa.unwrap(), pb.unwrap());
    assert_eq!(pa.node_id, b.node_id());
    assert_eq!(pa.name, "B-pc");
    assert_eq!(pb.node_id, a.node_id());
    assert_eq!(pb.name, "A-pc");
    a.set_peer(Some(pa));
    b.set_peer(Some(pb));
    (a, b)
}

#[tokio::test]
async fn pair_then_connect() {
    let (a, b) = paired().await;
    let folder = uuid::Uuid::new_v4();
    let (conn, acc) = tokio::join!(b.connect(folder, "proje"), a.accept());
    let (mut sb, (f, n, mut sa)) = (conn.unwrap(), acc.unwrap());
    assert_eq!(f, folder);
    assert_eq!(n, "proje");
    otonomsync_core::protocol::send(&mut sb, &otonomsync_core::protocol::Msg::Done).await.unwrap();
    assert_eq!(otonomsync_core::protocol::recv(&mut sa).await.unwrap(), otonomsync_core::protocol::Msg::Done);
}

#[tokio::test]
async fn wrong_code_rejected() {
    let (a, b) = two().await;
    let ticket = a.pairing_ticket("123456");
    let bad = format!("{}-654321", ticket.rsplit_once('-').unwrap().0);
    let (pa, pb) = tokio::join!(
        tokio::time::timeout(Duration::from_secs(10), a.pair_accept("123456", "A")),
        b.pair_join(&bad, "B")
    );
    assert!(pb.is_err());
    assert!(pa.map(|r| r.is_err()).unwrap_or(true));
}

#[tokio::test]
async fn rejects_unpaired_node() {
    let (a, b) = paired().await;
    let c = Net::start([3; 32], NetMode::LocalOnly).await.unwrap();
    // c, a'nın adresini bilir ama eşleşmemiştir
    c.add_addr_hint(a.addr());
    c.set_peer(Some(otonomsync_core::config::PeerInfo { node_id: a.node_id(), name: "A".into() }));
    let folder = uuid::Uuid::new_v4();
    let accepted = tokio::spawn(async move {
        let r = tokio::time::timeout(Duration::from_secs(3), a.accept()).await;
        (r.is_ok(), a)
    });
    let _ = c.connect(folder, "x").await;
    let (got, _a) = accepted.await.unwrap();
    assert!(!got, "eşleşmemiş cihaz kabul edilmemeli");
    drop(b);
}

#[tokio::test]
async fn session_over_iroh() {
    let (a, b) = paired().await;
    let mut fa = Fx::new();
    let mut fb = Fx::new();
    fb.write("x.txt", "iroh");
    fb.commit(&["x.txt"]).unwrap();
    let folder = uuid::Uuid::new_v4();
    let (conn, acc) = tokio::join!(b.connect(folder, "proje"), a.accept());
    let (mut sb, (_f, _n, mut sa)) = (conn.unwrap(), acc.unwrap());
    let swa = SelfWrites::default();
    let swb = SelfWrites::default();
    let (ra, rb) = tokio::join!(
        async {
            let r = run_session(Side { store: &mut fa.store, folder, node: a.node_id(), wants_sync: false, author: "A".into(), self_writes: &swa, paused_for_conflict: false }, &mut sa).await;
            sa.close().await;
            r
        },
        async {
            let r = run_session(Side { store: &mut fb.store, folder, node: b.node_id(), wants_sync: true, author: "B".into(), self_writes: &swb, paused_for_conflict: false }, &mut sb).await;
            sb.close().await;
            r
        }
    );
    assert!(matches!(ra.unwrap(), SessionOutcome::Synced { .. }));
    assert!(matches!(rb.unwrap(), SessionOutcome::Synced { .. }));
    assert_eq!(fa.read("x.txt").unwrap(), "iroh");
}
