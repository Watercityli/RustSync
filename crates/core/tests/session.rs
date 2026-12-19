mod common;
use common::*;
use rustsync_core::merge::{HunkChoice, Resolution};
use rustsync_core::protocol::{recv, send, Msg};
use rustsync_core::session::{run_session, SessionOutcome, Side};
use rustsync_core::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};

const NA: [u8; 32] = [1; 32];
const NB: [u8; 32] = [2; 32];

async fn sync(a: &mut Fx, a_wants: bool, b: &mut Fx, b_wants: bool) -> (SessionOutcome, SessionOutcome) {
    let (sa, sb) = tokio::io::duplex(1 << 20);
    let swa = SelfWrites::default();
    let swb = SelfWrites::default();
    let fa = run_session(
        Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: a_wants, author: "A".into(), self_writes: &swa, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false },
        sa,
    );
    let fb = run_session(
        Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: b_wants, author: "B".into(), self_writes: &swb, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false },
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
    let fa = run_session(Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: false, author: "A".into(), self_writes: &sw, paused_for_conflict: true, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, sa);
    let fb = run_session(Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: true, author: "B".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, sb);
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
        send(&mut sb, &Msg::Hello { folder: uuid::Uuid::nil(), head: Some(rustsync_core::protocol::oid_bytes(b_head)), wants_sync: false, node: NB }).await.unwrap();
        let _ = recv(&mut sb).await.unwrap(); // A'nın Have'i
        send(&mut sb, &Msg::Have { commits: have.iter().map(|o| rustsync_core::protocol::oid_bytes(*o)).collect() }).await.unwrap();
        let _ = recv(&mut sb).await.unwrap(); // A'nın Pack'i (tek parça)
        send(&mut sb, &pack_msg).await.unwrap();
        drop(sb);
    };
    let fa = run_session(Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: true, author: "A".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, sa);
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
    a.write(".rustsyncignore", "*.log\n");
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
    let fa = run_session(Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: true, author: "A".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }, sa);
    let fb = run_session(Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: false, author: "B".into(), self_writes: &sw, paused_for_conflict: false, manual_paused: true, readonly_peers: Default::default(), me_readonly: false }, sb);
    let (ra, rb) = tokio::join!(fa, fb);
    assert!(matches!(ra.unwrap(), SessionOutcome::PeerManual));
    assert!(matches!(rb.unwrap(), SessionOutcome::Paused));
    assert!(b.read("n.txt").is_none(), "elle modda gelen değişiklik uygulanmamalı");
}

// ---------------- Saklama sınırı (budama) ----------------

const FAR: i64 = 4_000_000_000; // budamada tüm commit'ler "eski" sayılsın

fn version_ids(fx: &Fx, path: &str) -> Vec<git2::Oid> {
    let repo = fx.store.repo();
    let mut w = repo.revwalk().unwrap();
    w.set_sorting(git2::Sort::TOPOLOGICAL).unwrap();
    w.push(fx.store.head().unwrap()).unwrap();
    let mut v = vec![];
    for id in w {
        let t = repo.find_commit(id.unwrap()).unwrap().tree().unwrap();
        if let Ok(e) = t.get_path(std::path::Path::new(path)) {
            if !v.contains(&e.id()) {
                v.push(e.id());
            }
        }
    }
    v
}

#[tokio::test]
async fn prune_keeps_last_versions_and_sync_still_works() {
    let (mut a, mut b) = based().await;
    for i in 0..8 {
        a.write("f.txt", &format!("surum {i}\n"));
        a.write("kalici.txt", "hic degismedi\n");
        a.commit(&["f.txt", "kalici.txt"]).unwrap();
    }
    a.write("silinen.txt", "son hal\n");
    a.commit(&["silinen.txt"]).unwrap();
    std::fs::remove_file(a.work.join("silinen.txt")).unwrap();
    a.commit(&["silinen.txt"]).unwrap();
    sync(&mut a, true, &mut b, false).await;
    let before = a.store.repo_size_bytes();
    let ids = version_ids(&a, "f.txt");
    assert_eq!(ids.len(), 9);
    let r = a.store.prune(3, FAR).unwrap();
    assert!(r.removed >= 5 && r.freed_bytes > 0, "{r:?}");
    let _ = before;
    {
        let odb = a.store.repo().odb().unwrap();
        let st: Vec<bool> = ids.iter().map(|id| odb.exists(*id)).collect();
        assert_eq!(st, (0..9).map(|i| i < 3).collect::<Vec<_>>());
    }
    // Geçmiş hâlâ tam; eski içerik açıkça "saklanmıyor" der; silinen dosyanın son hâli geri getirilebilir.
    let hist = a.store.history(100).unwrap();
    assert!(hist.len() >= 10);
    let oldest = hist.iter().rev().find(|c| c.changed.iter().any(|f| f.path.to_string_lossy() == "f.txt")).unwrap();
    let err = a.store.file_at(oldest.id, std::path::Path::new("f.txt")).unwrap_err();
    assert!(err.to_string().contains("saklama"), "{err}");
    let del = hist.iter().find(|c| c.changed.iter().any(|f| f.path.to_string_lossy() == "silinen.txt" && f.kind == rustsync_core::store::ChangeKind::Added)).unwrap();
    assert_eq!(a.store.file_at(del.id, std::path::Path::new("silinen.txt")).unwrap().unwrap(), b"son hal\n");

    // Budanmış depoyla iki yönlü senkron ve birleştirme çalışır.
    a.write("f.txt", "A degistirdi\n");
    a.commit(&["f.txt"]).unwrap();
    b.write("b.txt", "B ekledi\n");
    b.commit(&["b.txt"]).unwrap();
    sync(&mut a, true, &mut b, true).await;
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(b.read("f.txt").unwrap(), "A degistirdi\n");
    assert_eq!(a.read("b.txt").unwrap(), "B ekledi\n");

    // B de budar; sonra ikisi de aynı dosyayı değiştirir: ata içeriği yoksa bile çakışma güvenle sorulur.
    b.store.prune(3, FAR).unwrap();
    a.write("kalici.txt", "A\n");
    a.commit(&["kalici.txt"]).unwrap();
    b.write("kalici.txt", "B\n");
    b.commit(&["kalici.txt"]).unwrap();
    let (ra, rb) = sync(&mut a, true, &mut b, true).await;
    let paused = matches!(ra, SessionOutcome::Conflicted { .. }) || matches!(rb, SessionOutcome::Conflicted { .. });
    assert!(paused || a.store.head() == b.store.head(), "{ra:?} {rb:?}");
}

#[tokio::test]
async fn new_peer_can_join_after_prune() {
    let (mut a, _b) = based().await;
    for i in 0..6 {
        a.write("f.txt", &format!("surum {i}\n"));
        a.commit(&["f.txt"]).unwrap();
    }
    a.store.prune(3, FAR).unwrap();
    let mut c = Fx::new();
    sync(&mut a, true, &mut c, false).await;
    assert_eq!(c.store.head(), a.store.head());
    assert_eq!(c.read("f.txt").unwrap(), "surum 5\n");
    assert_eq!(c.store.history(100).unwrap().len(), a.store.history(100).unwrap().len());
}

// ── 0.9.43: değiştirme izni olmayan üye (izleyici) ──

/// A yazabilir, B izleyici. İki taraf da ekip listesine bakıp aynı şeyi bilir.
async fn sync_ro(a: &mut Fx, b: &mut Fx, a_ro: bool, b_ro: bool) -> (SessionOutcome, SessionOutcome) {
    let (sa, sb) = tokio::io::duplex(1 << 20);
    let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
    let ro: std::collections::HashSet<[u8; 32]> = [(a_ro, NA), (b_ro, NB)].into_iter().filter(|(r, _)| *r).map(|(_, n)| n).collect();
    let fa = run_session(
        Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: true, author: "A".into(), self_writes: &swa, paused_for_conflict: false, manual_paused: false, readonly_peers: ro.clone(), me_readonly: a_ro },
        sa,
    );
    let fb = run_session(
        Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: true, author: "B".into(), self_writes: &swb, paused_for_conflict: false, manual_paused: false, readonly_peers: ro, me_readonly: b_ro },
        sb,
    );
    let (ra, rb) = tokio::join!(fa, fb);
    (ra.unwrap(), rb.unwrap())
}

#[tokio::test]
async fn viewer_gets_editors_changes() {
    let (mut a, mut b) = based().await;
    a.write("yeni.txt", "öğretmenden");
    a.commit(&["yeni.txt"]).unwrap();
    let (ra, rb) = sync_ro(&mut a, &mut b, false, true).await;
    assert!(matches!(ra, SessionOutcome::Synced { .. }), "{ra:?}");
    assert!(matches!(rb, SessionOutcome::Synced { .. }), "{rb:?}");
    assert_eq!(a.store.head(), b.store.head());
    assert_eq!(b.read("yeni.txt").unwrap(), "öğretmenden");
}

#[tokio::test]
async fn editor_never_takes_viewers_changes() {
    // A, B'yi izleyici biliyor; B ise eski/kurcalanmış bir uygulama gibi davranıyor.
    let (mut a, mut b) = based().await;
    let before = a.store.head();
    b.write("f.txt", "silindi gibi\n");
    b.write("kotu.txt", "x");
    b.commit(&["f.txt", "kotu.txt"]).unwrap();
    let (sa, sb) = tokio::io::duplex(1 << 20);
    let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
    let ro: std::collections::HashSet<[u8; 32]> = [NB].into_iter().collect();
    let fa = run_session(
        Side { store: &mut a.store, folder: uuid::Uuid::nil(), node: NA, wants_sync: false, author: "A".into(), self_writes: &swa, paused_for_conflict: false, manual_paused: false, readonly_peers: ro, me_readonly: false },
        sa,
    );
    // B eski/kurcalanmış: kendini yazabilir sanıyor ve senkron istiyor.
    let fb = run_session(
        Side { store: &mut b.store, folder: uuid::Uuid::nil(), node: NB, wants_sync: true, author: "B".into(), self_writes: &swb, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false },
        sb,
    );
    let (ra, rb) = tokio::join!(fa, fb);
    let ra = ra.unwrap();
    assert!(matches!(ra, SessionOutcome::NothingToDo), "{ra:?}");
    assert!(matches!(rb, Ok(SessionOutcome::ReadOnly)), "{rb:?}");
    assert_eq!(a.store.head(), before);
    assert_eq!(a.read("f.txt").unwrap(), "a\nb\nc\nd\ne\n");
    assert!(a.read("kotu.txt").is_none());
}

#[tokio::test]
async fn two_viewers_do_not_exchange() {
    let (mut a, mut b) = based().await;
    a.write("x.txt", "1");
    a.commit(&["x.txt"]).unwrap();
    let before = b.store.head();
    let (ra, rb) = sync_ro(&mut a, &mut b, true, true).await;
    assert!(matches!(ra, SessionOutcome::NothingToDo), "{ra:?}");
    assert!(matches!(rb, SessionOutcome::NothingToDo), "{rb:?}");
    assert_eq!(b.store.head(), before);
}
