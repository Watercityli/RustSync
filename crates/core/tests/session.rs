mod common;
use common::*;
use otonomsync_core::merge::{HunkChoice, Resolution};
use otonomsync_core::protocol::{recv, send, Msg};
use otonomsync_core::session::{run_session, SessionOutcome, Side};
use otonomsync_core::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};

const NA: [u8; 32] = [1; 32];
const NB: [u8; 32] = [2; 32];

async fn sync(a: &mut Fx, a_wants: bool, b: &mut Fx, b_wants: bool) -> (SessionOutcome, SessionOutcome) {
    let (sa, sb) = tokio::io::duplex(1 << 20);
    let swa = SelfWrites::default();
    let swb = SelfWrites::default();
    let fa = run_session(
        Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: a_wants, author: "A".into(), self_writes: &swa, paused_for_conflict: false, manual_paused: false },
        sa,
    );
    let fb = run_session(
        Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: b_wants, author: "B".into(), self_writes: &swb, paused_for_conflict: false, manual_paused: false },
        sb,
    );
    let (ra, rb) = tokio::join!(fa, fb);
    (ra.unwrap(), rb.unwrap())
}

/// A'da bir taban oluşturup B'ye senkronlar.
async fn based() -> (Fx, Fx) {
    let mut a = Fx::new();
    let mut b = Fx::new();
    a.write("f.txt", "a\nb\nc\nd\ne\n");
    a.commit(&["f.txt"]).unwrap();
    sync(&mut a, true, &mut b, false).await;
    assert_eq!(a.store.head(), b.store.head());
    (a, b)
}

fn merges(fx: &Fx) -> usize {
    let mut w = fx.store.repo().revwalk().unwrap();
    w.push(fx.store.head().unwrap()).unwrap();
    w.filter(|id| fx.store.repo().find_commit(*id.as_ref().unwrap()).unwrap().parent_count() > 1).count()
}

#[tokio::test]
async fn one_side_changes_ff() {
    let (mut a, mut b) = based().await;
    b.write("new.txt", "x");
    b.commit(&["new.txt"]).unwrap();
    let (ra, rb) = sync(&mut a, false, &mut b, true).await;
    assert!(matches!(ra, SessionOutcome::Synced { .. }), "{ra:?}");
    assert!(matches!(rb, SessionOutcome::Synced { .. }), "{rb:?}");
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(a.read("new.txt").unwrap(), "x");
}

#[tokio::test]
async fn initial_sync_into_empty_peer() {
    let (_a, b) = based().await;
    assert_eq!(b.read("f.txt").unwrap(), "a\nb\nc\nd\ne\n");
}

#[tokio::test]
async fn both_change_different_lines_merge() {
    let (mut a, mut b) = based().await;
    a.write("f.txt", "A\nb\nc\nd\ne\n");
    a.commit(&["f.txt"]).unwrap();
    b.write("f.txt", "a\nb\nc\nd\nE\n");
    b.commit(&["f.txt"]).unwrap();
    sync(&mut a, false, &mut b, true).await;
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(a.read("f.txt").unwrap(), "A\nb\nc\nd\nE\n");
    assert_eq!(b.read("f.txt").unwrap(), "A\nb\nc\nd\nE\n");
    assert_eq!(merges(&a), 1);
}

#[tokio::test]
async fn simultaneous_requests_converge_to_one_head() {
    let (mut a, mut b) = based().await;
    a.write("a.txt", "a");
    a.commit(&["a.txt"]).unwrap();
    b.write("b.txt", "b");
    b.commit(&["b.txt"]).unwrap();
    sync(&mut a, true, &mut b, true).await;
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(merges(&a), 1);
    let (ra, rb) = sync(&mut a, true, &mut b, true).await;
    assert!(matches!(ra, SessionOutcome::NothingToDo), "{ra:?}");
    assert!(matches!(rb, SessionOutcome::NothingToDo), "{rb:?}");
}

#[tokio::test]
async fn same_line_conflict_pauses_leader_only() {
    let (mut a, mut b) = based().await;
    a.write("f.txt", "a\nb\nX\nd\ne\n");
    a.commit(&["f.txt"]).unwrap();
    b.write("f.txt", "a\nb\nY\nd\ne\n");
    b.commit(&["f.txt"]).unwrap();
    let b_head = b.store.head();
    let (ra, rb) = sync(&mut a, true, &mut b, false).await;
    let (theirs, conflicts) = match ra {
        SessionOutcome::Conflicted { theirs, conflicts } => (theirs, conflicts),
        o => panic!("{o:?}"),
    };
    // Takipçi "senkron" değil, karşıda çakışma olduğunu bilmeli.
    assert!(matches!(rb, SessionOutcome::PeerPaused), "{rb:?}");
    assert_eq!(b.store.head(), b_head);
    assert_eq!(b.read("f.txt").unwrap(), "a\nb\nY\nd\ne\n");
    assert_eq!(a.read("f.txt").unwrap(), "a\nb\nX\nd\ne\n");

    // A çözer, diske uygular, sonra tekrar senkron
    let id = conflicts[0].hunks[0].id;
    let m = a.store.resolve(theirs, &[("f.txt".into(), Resolution::Text(vec![(id, HunkChoice::Theirs)]))], "A").unwrap();
    let head = a.store.head();
    let snap = snapshot(&a.work, &["f.txt".into()]).unwrap();
    assert_eq!(apply_tree(&a.store, head, m, &snap, &SelfWrites::default()).unwrap(), ApplyResult::Done);
    a.store.set_head(m).unwrap();
    let (ra, rb) = sync(&mut a, true, &mut b, false).await;
    assert!(matches!(ra, SessionOutcome::Synced { .. }), "{ra:?}");
    assert!(matches!(rb, SessionOutcome::Synced { .. }), "{rb:?}");
    assert_eq!(b.read("f.txt").unwrap(), "a\nb\nY\nd\ne\n");
    assert_eq!(a.store.head(), b.store.head());
}

#[tokio::test]
async fn uncommitted_local_edit_is_never_overwritten() {
    let (mut a, mut b) = based().await;
    b.write("f.txt", "karsi\n");
    b.commit(&["f.txt"]).unwrap();
    // A'da kaydedilmiş ama henüz commit'lenmemiş değişiklik (debounce bekliyor)
    std::thread::sleep(std::time::Duration::from_millis(20));
    a.write("f.txt", "benim kaydetmedigim\n");
    let (ra, _rb) = sync(&mut a, false, &mut b, true).await;
    assert!(matches!(ra, SessionOutcome::Aborted { .. }), "{ra:?}");
    assert_eq!(a.read("f.txt").unwrap(), "benim kaydetmedigim\n");
}

#[tokio::test]
async fn paused_peer_skips_sync() {
    let (mut a, mut b) = based().await;
    b.write("n.txt", "x");
    b.commit(&["n.txt"]).unwrap();
    let (sa, sb) = tokio::io::duplex(1 << 20);
    let sw = SelfWrites::default();
    let fa = run_session(Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: false, author: "A".into(), self_writes: &sw, paused_for_conflict: true, manual_paused: false }, sa);
    let fb = run_session(Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: true, author: "B".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: false }, sb);
    let (ra, rb) = tokio::join!(fa, fb);
    assert!(matches!(ra.unwrap(), SessionOutcome::Paused));
    assert!(matches!(rb.unwrap(), SessionOutcome::PeerPaused));
    assert!(a.read("n.txt").is_none());
}

#[tokio::test]
async fn interrupted_session_recovers_on_next_sync() {
    let (mut a, mut b) = based().await;
    b.write("n.txt", "x");
    b.commit(&["n.txt"]).unwrap();
    a.write("m.txt", "y");
    a.commit(&["m.txt"]).unwrap();
    // B el ile: Hello + Have + Pack gönderip bağlantıyı düşürür (A lider)
    let (sa, mut sb) = tokio::io::duplex(1 << 20);
    let sw = SelfWrites::default();
    let b_head = b.store.head().unwrap();
    let have = b.store.ancestry(b_head, 1000).unwrap();
    let pack = b.store.build_pack(&[], b_head).unwrap();
    let fake_b = async move {
        let pack_msg = Msg::PackChunk { data: pack, last: true };
        let _ = recv(&mut sb).await.unwrap();
        send(&mut sb, &Msg::Hello { folder: uuid::Uuid::nil(), head: Some(otonomsync_core::protocol::oid_bytes(b_head)), wants_sync: false, node: NB }).await.unwrap();
        let _ = recv(&mut sb).await.unwrap(); // A'nın Have'i
        send(&mut sb, &Msg::Have { commits: have.iter().map(|o| otonomsync_core::protocol::oid_bytes(*o)).collect() }).await.unwrap();
        let _ = recv(&mut sb).await.unwrap(); // A'nın Pack'i (tek parça)
        send(&mut sb, &pack_msg).await.unwrap();
        drop(sb);
    };
    let fa = run_session(Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: true, author: "A".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: false }, sa);
    let (_ra, ()) = tokio::join!(fa, fake_b);
    // İki taraf da kendi HEAD'iyle tutarlı
    for fx in [&a, &b] {
        let h = fx.store.head().unwrap();
        for f in ["f.txt", "n.txt", "m.txt"] {
            let in_tree = fx.store.file_at(h, p(f)).unwrap().map(|v| String::from_utf8(v).unwrap());
            assert_eq!(in_tree, fx.read(f), "{f}");
        }
    }
    let (ra, rb) = sync(&mut a, true, &mut b, false).await;
    assert!(!matches!(rb, SessionOutcome::Aborted { .. }), "{ra:?} {rb:?}");
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(b.read("m.txt").unwrap(), "y");
    assert_eq!(a.read("n.txt").unwrap(), "x");
}

#[tokio::test]
async fn follower_commit_after_sync_keeps_received_files() {
    let (_a, mut b) = based().await;
    b.write("n.txt", "x");
    let id = b.commit(&["n.txt"]).unwrap();
    assert!(b.store.file_at(id, p("f.txt")).unwrap().is_some());
}

#[tokio::test]
async fn partial_apply_converges_on_retry() {
    let (mut a, mut b) = based().await;
    b.write("f.txt", "yeni\n");
    b.write("g.txt", "g\n");
    b.commit(&["f.txt", "g.txt"]).unwrap();
    // A'da önceki yarım uygulama: g.txt zaten hedef içerikte, HEAD hâlâ eski.
    a.write("g.txt", "g\n");
    let (ra, _) = sync(&mut a, false, &mut b, true).await;
    assert!(matches!(ra, SessionOutcome::Synced { .. }), "{ra:?}");
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(a.read("f.txt").unwrap(), "yeni\n");
}

#[tokio::test]
async fn ignore_change_does_not_delete_on_peer() {
    let (mut a, mut b) = based().await;
    a.write("x.log", "a-log");
    a.commit(&["x.log"]).unwrap();
    sync(&mut a, true, &mut b, false).await;
    assert_eq!(b.read("x.log").unwrap(), "a-log");
    a.write(".otonomsyncignore", "*.log\n");
    a.ign.reload().unwrap();
    a.store.commit_full_scan(&a.ign, "A").unwrap().unwrap();
    sync(&mut a, true, &mut b, false).await;
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(b.read("x.log").unwrap(), "a-log", "hariç tutmak karşıdaki dosyayı silmemeli");
}

#[tokio::test]
async fn manual_peer_rejects_incoming() {
    let (mut a, mut b) = based().await;
    a.write("n.txt", "x");
    a.commit(&["n.txt"]).unwrap();
    let (sa, sb) = tokio::io::duplex(1 << 20);
    let sw = SelfWrites::default();
    let fa = run_session(Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: true, author: "A".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: false }, sa);
    let fb = run_session(Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: false, author: "B".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: true }, sb);
    let (ra, rb) = tokio::join!(fa, fb);
    assert!(matches!(ra.unwrap(), SessionOutcome::PeerManual));
    assert!(matches!(rb.unwrap(), SessionOutcome::Paused));
    assert!(b.read("n.txt").is_none(), "elle modda gelen değişiklik uygulanmamalı");
}
