//! Bellek ölçümü: iki motor aynı süreçte, biri klasör paylaşıyor, öbürü alıyor. Boşta, tarama sonrası,
//! senkron sırasında (tepe) ve senkron bittikten sonra RSS'i yazar. Linux'ta /proc'tan okur.
//!
//! cargo run --release -p rustsync-core --example bellek -- [küçük dosya sayısı] [büyük dosya sayısı]
use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

// Rust tarafının canlı tuttuğu bayt; C tarafı (libgit2 vs.) buna girmiyor, fark oradan anlaşılır
struct Sayac;
static CANLI: AtomicUsize = AtomicUsize::new(0);
unsafe impl std::alloc::GlobalAlloc for Sayac {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        CANLI.fetch_add(l.size(), Ordering::Relaxed);
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        CANLI.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { std::alloc::System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, n: usize) -> *mut u8 {
        CANLI.fetch_add(n, Ordering::Relaxed);
        CANLI.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { std::alloc::System.realloc(p, l, n) }
    }
}
#[global_allocator]
static A: Sayac = Sayac;

fn mem() -> (u64, u64) {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse().ok()).unwrap_or(0u64);
    (kb("VmRSS:") / 1024, kb("VmHWM:") / 1024)
}

fn cpu_ms() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s.rsplit(')').next().unwrap_or("").split_whitespace().collect();
    let t = f.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) + f.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    t * 10
}

fn line(what: &str) {
    let (rss, peak) = mem();
    let st = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |k: &str| st.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse().ok()).unwrap_or(0u64) / 1024;
    println!("{what:<34} RSS {rss:>5} MB (anon {:>4}, dosya {:>4}, rust {:>4})   tepe {peak:>5} MB   işlemci {:>6} ms", kb("RssAnon:"), kb("RssFile:"), CANLI.load(Ordering::Relaxed) >> 20, cpu_ms());
}

async fn wait_until(secs: u64, mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while !f() {
        if start.elapsed() > Duration::from_secs(secs) {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    true
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let small = *args.first().unwrap_or(&3000);
    let big = *args.get(1).unwrap_or(&4);
    line("başlangıç");

    let tmp = tempfile::tempdir().unwrap();
    let (a, mut arx) = Engine::start(tmp.path().join("a"), NetMode::LocalOnly).await.unwrap();
    let (b, _brx) = Engine::start(tmp.path().join("b"), NetMode::LocalOnly).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    line("iki motor boşta");

    let da = tmp.path().join("pa");
    std::fs::create_dir_all(&da).unwrap();
    for i in 0..small {
        let d = da.join(format!("klasor{}", i % 50));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("dosya{i}.txt")), format!("satır {i}\n").repeat(40)).unwrap();
    }
    for i in 0..big {
        let data: Vec<u8> = (0..20 * 1024 * 1024u32).map(|x| (x.wrapping_mul(2654435761) >> 13) as u8 ^ i as u8).collect();
        std::fs::write(da.join(format!("video{i}.bin")), data).unwrap();
    }

    let inv = a.create_invite().await.unwrap();
    b.join(&inv.ticket).await.unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(e) = arx.recv().await {
            if matches!(e, EngineEvent::InviteAccepted { .. }) {
                break;
            }
        }
    })
    .await;
    let t = Instant::now();
    let id = a.add_folder(da.clone(), true, None).await.unwrap();
    line(&format!("A taradı ({small} küçük + {big}×20 MB)"));
    let bb = b.clone();
    wait_until(30, || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;

    let db = tmp.path().join("pb");
    std::fs::create_dir_all(&db).unwrap();
    b.add_folder(db.clone(), false, Some(id)).await.unwrap();
    let last_big = db.join(format!("video{}.bin", big.saturating_sub(1)));
    let last_small = db.join(format!("klasor{}/dosya{}.txt", small.saturating_sub(1) % 50, small.saturating_sub(1)));
    let ok = wait_until(90, || (small == 0 || last_small.exists()) && (big == 0 || last_big.metadata().map(|m| m.len() == 20 * 1024 * 1024).unwrap_or(false))).await;
    line(&format!("B aldı ({:.1} sn, tamam: {ok})", t.elapsed().as_secs_f32()));
    if !ok {
        let n = walkdir_count(&db);
        println!("  B'de {n} dosya var");
        for (who, e) in [("A", &a), ("B", &b)] {
            for c in e.history(id, 5).await.unwrap_or_default() {
                println!("  {who} geçmiş: {:?}", c);
            }
        }
    }
    tokio::time::sleep(Duration::from_secs(10)).await;
    line("10 sn sonra boşta");
    let c0 = cpu_ms();
    tokio::time::sleep(Duration::from_secs(20)).await;
    println!("boşta 20 sn'de işlemci: {} ms", cpu_ms() - c0);
    // glibc boşalan belleği kendinde tutuyor mu, yoksa gerçekten biri tutuyor mu: trim edip bakalım
    #[cfg(target_os = "linux")]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        unsafe { malloc_trim(0) };
        line("malloc_trim sonrası");
    }
    // En çok yer kaplayan anonim bölgeler: kim tutuyor görelim
    let sm = std::fs::read_to_string("/proc/self/smaps").unwrap_or_default();
    let mut regs: Vec<(u64, String)> = Vec::new();
    let mut head = String::new();
    for l in sm.lines() {
        if l.chars().next().is_some_and(|c| c.is_ascii_hexdigit()) && l.contains('-') && !l.contains(':') || l.split_whitespace().count() >= 5 && l.split_whitespace().next().is_some_and(|w| w.contains('-')) {
            head = l.to_string();
        } else if let Some(v) = l.strip_prefix("Anonymous:") {
            let kb: u64 = v.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0);
            if kb > 1024 {
                regs.push((kb, head.clone()));
            }
        }
    }
    regs.sort_by(|a, b| b.0.cmp(&a.0));
    for (kb, h) in regs.iter().take(12) {
        println!("  {:>6} KB  {h}", kb);
    }
}

fn walkdir_count(d: &std::path::Path) -> usize {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            if e.path().is_dir() { n += walkdir_count(&e.path()) } else { n += 1 }
        }
    }
    n
}
