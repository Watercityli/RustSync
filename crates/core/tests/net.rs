mod common;
use common::*;
use rustsync_core::net::{new_pairing_code, Net, NetMode};
use rustsync_core::session::{run_session, SessionOutcome, Side};
use rustsync_core::writer::SelfWrites;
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
    rustsync_core::protocol::send(&mut sb, &rustsync_core::protocol::Msg::Done).await.unwrap();
    assert_eq!(rustsync_core::protocol::recv(&mut sa).await.unwrap(), rustsync_core::protocol::Msg::Done);
}

#[tokio::test]
async fn wrong_code_rejected() {
    let (a, b) = two().await;
    let ticket = a.pairing_ticket("123456");
    let bad = rustsync_core::net::encode_ticket(&rustsync_core::net::decode_ticket(&ticket).unwrap().0, "654321");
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
    c.set_peer(Some(rustsync_core::config::PeerInfo { node_id: a.node_id(), name: "A".into() }));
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
            let r = run_session(Side { store: &mut fa.store, folder, node: a.node_id(), wants_sync: false, author: "A".into(), self_writes: &swa, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, &mut sa).await;
            sa.close().await;
            r
        },
        async {
            let r = run_session(Side { store: &mut fb.store, folder, node: b.node_id(), wants_sync: true, author: "B".into(), self_writes: &swb, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, &mut sb).await;
            sb.close().await;
            r
        }
    );
    assert!(matches!(ra.unwrap(), SessionOutcome::Synced { .. }));
    assert!(matches!(rb.unwrap(), SessionOutcome::Synced { .. }));
    assert_eq!(fa.read("x.txt").unwrap(), "iroh");
}

#[tokio::test]
async fn pair_join_rejected_when_no_pairing_open() {
    let (a, b) = two().await;
    let ticket = a.pairing_ticket("123456");
    let r = tokio::time::timeout(Duration::from_secs(8), b.pair_join(&ticket, "B")).await;
    assert!(matches!(r, Ok(Err(_))), "açık eşleşme yokken bağlantı hemen reddedilmeli");
}

#[tokio::test]
async fn ping_reports_presence() {
    let (a, b) = paired().await;
    assert!(b.ping(Duration::from_secs(5)).await);
    a.shutdown().await;
    assert!(!b.ping(Duration::from_secs(3)).await);
}

#[test]
fn pairing_secret_is_unguessable() {
    let c = new_pairing_code();
    assert!(c.len() >= 26, "en az 128 bit olmalı: {c}");
    assert!(!c.contains('-'));
    assert_ne!(c, new_pairing_code());
}

#[tokio::test]
async fn wrong_guess_does_not_block_legit_pairing() {
    let (a, b) = two().await;
    let attacker = Net::start([9; 32], NetMode::LocalOnly).await.unwrap();
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let guess = rustsync_core::net::encode_ticket(&rustsync_core::net::decode_ticket(&ticket).unwrap().0, &new_pairing_code());
    let acc = tokio::spawn({
        let a = a.clone();
        let code = code.clone();
        async move { a.pair_accept(&code, "A").await }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(attacker.pair_join(&guess, "saldirgan").await.is_err());
    let pb = b.pair_join(&ticket, "B").await;
    assert!(pb.is_ok(), "{pb:?}");
    let pa = acc.await.unwrap().unwrap();
    assert_eq!(pa.node_id, b.node_id(), "saldırgan değil B eşleşmeli");
}

#[tokio::test]
async fn too_many_wrong_guesses_close_pairing() {
    let (a, _b) = two().await;
    let attacker = Net::start([9; 32], NetMode::LocalOnly).await.unwrap();
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let addr = rustsync_core::net::decode_ticket(&ticket).unwrap().0;
    let acc = tokio::spawn({
        let a = a.clone();
        async move { a.pair_accept(&code, "A").await }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    for _ in 0..5 {
        let _ = attacker.pair_join(&rustsync_core::net::encode_ticket(&addr, &new_pairing_code()), "x").await;
    }
    let r = tokio::time::timeout(Duration::from_secs(5), acc).await.expect("eşleşme kapanmalıydı").unwrap();
    assert!(r.is_err());
    // Doğru kodla bile artık kapalı.
    assert!(attacker.pair_join(&ticket, "x").await.is_err());
}

#[tokio::test]
async fn cancelled_or_finished_pairing_closes_window() {
    let (a, b) = two().await;
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let _ = tokio::time::timeout(Duration::from_millis(300), a.pair_accept(&code, "A")).await;
    let r = tokio::time::timeout(Duration::from_secs(8), b.pair_join(&ticket, "B")).await;
    assert!(matches!(r, Ok(Err(_))), "iptal edilen eşleşme kabul etmemeli");
}

#[tokio::test]
async fn ticket_is_single_use() {
    let (a, b) = paired().await;
    let _ = b;
    let c = Net::start([3; 32], NetMode::LocalOnly).await.unwrap();
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let d = Net::start([4; 32], NetMode::LocalOnly).await.unwrap();
    let (pa, pd) = tokio::join!(a.pair_accept(&code, "A"), d.pair_join(&ticket, "D"));
    pa.unwrap();
    pd.unwrap();
    let again = tokio::time::timeout(Duration::from_secs(8), c.pair_join(&ticket, "C")).await;
    assert!(matches!(again, Ok(Err(_))), "kullanılmış bilet tekrar çalışmamalı");
}

#[tokio::test]
async fn peer_name_is_sanitized() {
    let (a, b) = two().await;
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let evil = format!("A\u{0}\u{1b}[31m\n{}", "x".repeat(300));
    let (pa, _pb) = tokio::join!(a.pair_accept(&code, "A"), b.pair_join(&ticket, &evil));
    let name = pa.unwrap().name;
    assert!(name.chars().count() <= 64, "{}", name.len());
    assert!(!name.chars().any(|c| c.is_control()), "{name:?}");
}

#[tokio::test]
async fn invite_carries_team_and_multiple_members_connect() {
    use rustsync_core::net::TeamInfo;
    let (a, b) = two().await;
    let c = Net::start([3; 32], NetMode::LocalOnly).await.unwrap();
    let team = TeamInfo { id: uuid::Uuid::new_v4(), name: "Otonom".into() };
    let code = new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    let (pa, jb) = tokio::join!(a.pair_accept_team(&code, "A", Some(team.clone())), b.pair_join_team(&ticket, "B"));
    a.add_peer(pa.unwrap());
    let (pa_info, t) = jb.unwrap();
    assert_eq!(t, Some(team));
    b.add_peer(pa_info);
    // A'nın ikinci üyesi C
    let code2 = new_pairing_code();
    let ticket2 = a.pairing_ticket(&code2);
    let (pc, jc) = tokio::join!(a.pair_accept(&code2, "A"), c.pair_join(&ticket2, "C"));
    a.add_peer(pc.unwrap());
    c.add_peer(jc.unwrap());
    assert_eq!(a.peers().len(), 2);
    let folder = uuid::Uuid::new_v4();
    for (who, from) in [(&b, b.node_id()), (&c, c.node_id())] {
        let aid = a.node_id();
        let (conn, acc) = tokio::join!(who.connect_to(&aid, folder, "p"), a.accept_from());
        let (peer, f, _n, _s) = acc.unwrap();
        assert_eq!(peer, from);
        assert_eq!(f, folder);
        drop(conn);
    }
}

#[tokio::test]
async fn invite_code_changes_entirely_and_survives_messy_paste() {
    use rustsync_core::net::{decode_ticket, new_pairing_code};
    let a = Net::start([1; 32], NetMode::LocalOnly).await.unwrap();
    let c1 = new_pairing_code();
    let c2 = new_pairing_code();
    let t1 = a.pairing_ticket(&c1);
    let t2 = a.pairing_ticket(&c2);
    assert!(t1.starts_with("OS1-"));
    // Aynı bilgisayarın iki daveti: ilk gruptan sonra ortak uzun bir parça yok.
    let g1: Vec<&str> = t1.split('-').skip(2).collect();
    let g2: Vec<&str> = t2.split('-').skip(2).collect();
    let same = g1.iter().zip(&g2).filter(|(x, y)| x == y).count();
    assert!(same <= 2, "{t1}\n{t2}");
    // Küçük harf, boşluk, satır sonu sorun değil.
    let messy = format!("  {}\n", t1.to_lowercase().replace('-', " - "));
    let (addr, code) = decode_ticket(&messy).unwrap();
    assert_eq!(code, c1);
    assert_eq!(*addr.id.as_bytes(), a.node_id());
    // Tek harf yanlışsa sağlama yakalar.
    let mut chars: Vec<char> = t1.chars().collect();
    let i = chars.len() - 3;
    chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
    assert!(decode_ticket(&chars.into_iter().collect::<String>()).is_err());
}
