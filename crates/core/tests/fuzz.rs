//! Rastgele senaryolarla veri kaybı ve yakınsama testi.
//!
//! N cihaz rastgele dosya ekler/değiştirir/siler, bazen değişikliği commit'lemeden bekletir,
//! rastgele eşler hâlinde senkronlanır ve çakışmaları hemen çözer. Değişmezler:
//! - Diskteki her dosya, ya HEAD'deki hâliyle ya da kullanıcının commit'lenmemiş son kaydıyla aynıdır.
//! - Sonunda bütün cihazlar aynı HEAD'de ve aynı disk içeriğinde buluşur.
//! - Herhangi bir cihazda commit'lenen her dosya içeriği son geçmişte hâlâ bulunur (hiçbir sürüm kaybolmaz).

mod common;
use common::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use rustsync_core::merge::{ConflictKind, HunkChoice, Resolution};
use rustsync_core::session::{checkout, run_session, SessionOutcome, Side};
use rustsync_core::writer::{ApplyResult, SelfWrites};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

const FILES: &[&str] = &["a.txt", "b.txt", "c.rs", "d/e.txt", "d/f/g.md", "h.bin"];

struct Node {
    fx: Fx,
    sw: SelfWrites,
    node: [u8; 32],
    /// Kullanıcının kaydedip henüz commit'lenmemiş dosyaları.
    dirty: HashSet<String>,
    conflict: Option<git2::Oid>,
}

fn read_all(n: &Node) -> BTreeMap<String, Vec<u8>> {
    let mut m = BTreeMap::new();
    for f in FILES {
        if let Ok(d) = std::fs::read(n.fx.work.join(f)) {
            m.insert(f.to_string(), d);
        }
    }
    m
}

fn tree_all(n: &Node) -> BTreeMap<String, Vec<u8>> {
    let mut m = BTreeMap::new();
    if let Some(h) = n.fx.store.head() {
        for f in FILES {
            if let Some(d) = n.fx.store.file_at(h, p(f)).unwrap() {
                m.insert(f.to_string(), d);
            }
        }
    }
    m
}

fn new_content(rng: &mut Rng, old: Option<&[u8]>, name: &str, who: usize, step: usize) -> Vec<u8> {
    if name.ends_with(".bin") {
        let mut v = b"\x00BIN".to_vec();
        v.extend(format!("{who}-{step}-{}", rng.next()).bytes());
        return v;
    }
    let mut lines: Vec<String> = old
        .map(|o| String::from_utf8_lossy(o).lines().map(str::to_string).collect())
        .unwrap_or_else(|| (0..6).map(|i| format!("satir {i}")).collect());
    let edits = 1 + rng.below(3);
    for _ in 0..edits {
        match rng.below(3) {
            0 if !lines.is_empty() => {
                let i = rng.below(lines.len() as u64) as usize;
                lines[i] = format!("n{who} s{step} {}", rng.below(1000));
            }
            1 => {
                let i = rng.below(lines.len() as u64 + 1) as usize;
                lines.insert(i, format!("ek n{who} s{step}"));
            }
            _ if lines.len() > 1 => {
                let i = rng.below(lines.len() as u64) as usize;
                lines.remove(i);
            }
            _ => lines.push(format!("son n{who}")),
        }
    }
    let mut s = lines.join("\n");
    // Bazı dosyalar satır sonu olmadan biter (son satır çakışmalarını da sına).
    if rng.chance(70) {
        s.push('\n');
    }
    s.into_bytes()
}

/// Commit'lenen tüm blob'ları kaydederek commit atar (debounce'un bitmesini taklit eder).
fn commit_dirty(n: &mut Node, seen: &mut HashSet<git2::Oid>) {
    if n.dirty.is_empty() {
        return;
    }
    let paths: Vec<PathBuf> = n.dirty.drain().map(PathBuf::from).collect();
    if let Some(id) = n.fx.store.commit_paths(&paths, &n.fx.ign, "fuzz").unwrap() {
        let tree = n.fx.store.repo().find_commit(id).unwrap().tree().unwrap();
        for p in &paths {
            if let Ok(e) = tree.get_path(p) {
                seen.insert(e.id());
            }
        }
    }
}

/// Çakışmayı veri kaybetmeyen bir politikayla çözer: metinde "ikisi de", diğerlerinde ikisini/değişeni sakla.
fn resolve(n: &mut Node, theirs: git2::Oid, conflicts: &[rustsync_core::merge::Conflict]) -> bool {
    let res: Vec<(PathBuf, Resolution)> = conflicts
        .iter()
        .map(|c| {
            let r = match &c.kind {
                ConflictKind::Text => Resolution::Text(c.hunks.iter().map(|h| (h.id, HunkChoice::Both)).collect()),
                ConflictKind::Binary => Resolution::KeepBoth,
                ConflictKind::DeleteModify { deleted_by_us } => {
                    if *deleted_by_us { Resolution::KeepTheirs } else { Resolution::KeepOurs }
                }
            };
            (c.path.clone(), r)
        })
        .collect();
    let merged = n.fx.store.resolve(theirs, &res, "fuzz").unwrap();
    match checkout(&n.fx.store, merged, &n.sw).unwrap() {
        ApplyResult::Done => {
            n.conflict = None;
            true
        }
        _ => false,
    }
}

async fn sync_pair(nodes: &mut [Node], i: usize, j: usize, wi: bool, wj: bool) -> (SessionOutcome, SessionOutcome) {
    let (a, b) = if i < j {
        let (l, r) = nodes.split_at_mut(j);
        (&mut l[i], &mut r[0])
    } else {
        let (l, r) = nodes.split_at_mut(i);
        (&mut r[0], &mut l[j])
    };
    let (sa, sb) = tokio::io::duplex(1 << 16);
    let fa = run_session(
        Side { store: &mut a.fx.store, folder: uuid::Uuid::nil(), node: a.node, wants_sync: wi, author: "a".into(), self_writes: &a.sw, paused_for_conflict: a.conflict.is_some(), manual_paused: false, readonly_peers: Default::default(), me_readonly: false },
        sa,
    );
    let fb = run_session(
        Side { store: &mut b.fx.store, folder: uuid::Uuid::nil(), node: b.node, wants_sync: wj, author: "b".into(), self_writes: &b.sw, paused_for_conflict: b.conflict.is_some(), manual_paused: false, readonly_peers: Default::default(), me_readonly: false },
        sb,
    );
    let (ra, rb) = tokio::join!(fa, fb);
    match (ra, rb) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => panic!("oturum hatası: a={:?} b={:?}", a.as_ref().err().map(|e| format!("{e:#}")), b.as_ref().err().map(|e| format!("{e:#}"))),
    }
}

static CONFLICTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static SYNCED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static ABORTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn handle(n: &mut Node, out: SessionOutcome, seen: &mut HashSet<git2::Oid>) {
    use std::sync::atomic::Ordering::Relaxed;
    match &out {
        SessionOutcome::Conflicted { .. } => { CONFLICTS.fetch_add(1, Relaxed); }
        SessionOutcome::Synced { .. } => { SYNCED.fetch_add(1, Relaxed); }
        SessionOutcome::Aborted { .. } => { ABORTED.fetch_add(1, Relaxed); }
        _ => {}
    }
    match out {
        SessionOutcome::Conflicted { theirs, conflicts } => {
            n.conflict = Some(theirs);
            // Kullanıcı commit'lenmemiş değişikliği varsa önce o kaydedilir (motor da böyle yapar).
            commit_dirty(n, seen);
            let fresh = match n.fx.store.merge_with(theirs, "fuzz").unwrap() {
                rustsync_core::merge::MergeOutcome::Conflicted(c) => c,
                _ => conflicts,
            };
            if !resolve(n, theirs, &fresh) {
                n.conflict = None;
            }
        }
        SessionOutcome::Aborted { .. } => commit_dirty(n, seen),
        _ => {}
    }
}

fn check_disk(n: &Node, ctx: &str) {
    let disk = read_all(n);
    let tree = tree_all(n);
    for f in FILES {
        if n.dirty.contains(*f) {
            continue;
        }
        assert_eq!(disk.get(*f), tree.get(*f), "{ctx}: {f} diskte HEAD'den farklı ama kullanıcı değiştirmedi");
    }
}

async fn run(seed: u64, n_nodes: usize, steps: usize) {
    run_with(seed, n_nodes, steps, false).await
}

async fn run_with(seed: u64, n_nodes: usize, steps: usize, prune: bool) {
    let mut rng = Rng(seed | 1);
    let mut nodes: Vec<Node> = (0..n_nodes)
        .map(|k| Node { fx: Fx::new(), sw: SelfWrites::default(), node: [k as u8 + 1; 32], dirty: HashSet::new(), conflict: None })
        .collect();
    let mut seen: HashSet<git2::Oid> = HashSet::new();

    for step in 0..steps {
        let k = rng.below(n_nodes as u64) as usize;
        match rng.below(10) {
            0..=4 => {
                let f = FILES[rng.below(FILES.len() as u64) as usize];
                let path = nodes[k].fx.work.join(f);
                let old = std::fs::read(&path).ok();
                let c = new_content(&mut rng, old.as_deref(), f, k, step);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &c).unwrap();
                nodes[k].dirty.insert(f.to_string());
                if rng.chance(70) {
                    commit_dirty(&mut nodes[k], &mut seen);
                }
            }
            5 => {
                let f = FILES[rng.below(FILES.len() as u64) as usize];
                let path = nodes[k].fx.work.join(f);
                if path.exists() {
                    std::fs::remove_file(&path).unwrap();
                    nodes[k].dirty.insert(f.to_string());
                    if rng.chance(70) {
                        commit_dirty(&mut nodes[k], &mut seen);
                    }
                }
            }
            _ => {
                if prune && rng.chance(25) {
                    // Saklama sınırı: her cihaz kendi zamanında budar (tüm commit'ler "eski" sayılır).
                    nodes[k].fx.store.prune(3, 4_000_000_000).unwrap();
                }
                let mut j = rng.below(n_nodes as u64) as usize;
                if j == k {
                    j = (k + 1) % n_nodes;
                }
                let (wi, wj) = (rng.chance(60), rng.chance(60));
                let (ra, rb) = sync_pair(&mut nodes, k, j, wi, wj).await;
                handle(&mut nodes[k], ra, &mut seen);
                handle(&mut nodes[j], rb, &mut seen);
                check_disk(&nodes[k], &format!("seed {seed} step {step} node {k}"));
                check_disk(&nodes[j], &format!("seed {seed} step {step} node {j}"));
            }
        }
    }

    // Herkes kaydını bitirir, sonra tam dedikodu turları.
    for n in nodes.iter_mut() {
        commit_dirty(n, &mut seen);
    }
    for _round in 0..12 {
        for i in 0..n_nodes {
            for j in 0..n_nodes {
                if i != j {
                    let (ra, rb) = sync_pair(&mut nodes, i, j, true, false).await;
                    handle(&mut nodes[i], ra, &mut seen);
                    handle(&mut nodes[j], rb, &mut seen);
                }
            }
        }
        let heads: HashSet<_> = nodes.iter().map(|n| n.fx.store.head()).collect();
        if heads.len() == 1 {
            break;
        }
    }

    let heads: Vec<_> = nodes.iter().map(|n| n.fx.store.head()).collect();
    assert!(heads.windows(2).all(|w| w[0] == w[1]), "seed {seed}: cihazlar yakınsamadı: {heads:?}");
    let disk0 = read_all(&nodes[0]);
    for (k, n) in nodes.iter().enumerate() {
        check_disk(n, &format!("seed {seed} son node {k}"));
        assert_eq!(read_all(n), disk0, "seed {seed}: node {k} diski farklı");
    }
    // Hiçbir commit'lenmiş sürüm kaybolmadı.
    if let Some(h) = heads[0] {
        let mut reachable = HashSet::new();
        let repo = nodes[0].fx.store.repo();
        let mut walk = repo.revwalk().unwrap();
        walk.push(h).unwrap();
        for c in walk {
            let tree = repo.find_commit(c.unwrap()).unwrap().tree().unwrap();
            tree.walk(git2::TreeWalkMode::PreOrder, |_, e| {
                reachable.insert(e.id());
                git2::TreeWalkResult::Ok
            })
            .unwrap();
        }
        let lost: Vec<_> = seen.difference(&reachable).collect();
        assert!(lost.is_empty(), "seed {seed}: {} commit'lenmiş sürüm geçmişte yok", lost.len());
    }
    let _ = HashMap::<u8, u8>::new();
}

#[tokio::test]
async fn fuzz_two_devices() {
    // Daha çok tur için: FUZZ_SEEDS=200 cargo test --test fuzz
    let seeds: u64 = std::env::var("FUZZ_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(25);
    for seed in 1..=seeds {
        run(seed * 7919, 2, 60).await;
    }
}

#[tokio::test]
async fn fuzz_three_devices() {
    let seeds: u64 = std::env::var("FUZZ_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    for seed in 1..=seeds {
        run(seed * 104_729, 3, 70).await;
    }
    use std::sync::atomic::Ordering::Relaxed;
    eprintln!("istatistik: senkron={} çakışma={} iptal={}", SYNCED.load(Relaxed), CONFLICTS.load(Relaxed), ABORTED.load(Relaxed));
}

#[tokio::test]
async fn fuzz_with_pruning() {
    let seeds: u64 = std::env::var("FUZZ_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let from: u64 = std::env::var("FUZZ_FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    for seed in from..=seeds {
        if std::env::var("FUZZ_TRACE").is_ok() { eprintln!("tohum {seed}"); }
        run_with(seed * 15_485_863, 3, 70, true).await;
    }
}

/// 0.9.0 öncesi takılma: tek taraflı değişen dosyanın budanmış ata kaydı birleştirmeyi durduruyordu (tohum 132).
#[tokio::test]
async fn pruned_base_with_one_sided_change_merges() {
    run_with(132 * 15_485_863, 3, 70, true).await;
}

/// 0.9.0 öncesi takılma: karşının HEAD'indeki içerik budanmıştı ve gönderilmiyordu; birleştirme duruyordu
/// (tohum 249). Artık iki taraf eksik içeriği birbirinden istiyor.
#[tokio::test]
async fn missing_content_of_peer_head_is_fetched() {
    run_with(249 * 15_485_863, 3, 70, true).await;
}
