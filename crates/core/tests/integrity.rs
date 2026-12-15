//! Sıfır dosya kaybı testleri: her türden dosya iki tarafa birebir aynı geçmeli,
//! kopan bağlantı ve aynı anda yapılan değişiklikler hiçbir içeriği yutmamalı.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use tokio::sync::mpsc::Receiver;

struct E {
    data: tempfile::TempDir,
    engine: Engine,
    rx: Receiver<EngineEvent>,
}

async fn engine() -> E {
    let data = tempfile::tempdir().unwrap();
    let (engine, rx) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    E { data, engine, rx }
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

async fn pair(a: &mut E, b: &mut E) {
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::InviteAccepted { .. })).await;
}

fn folder_dir() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("proje");
    std::fs::create_dir_all(&p).unwrap();
    (t, p)
}

fn random_bytes(n: usize, seed: u8) -> Vec<u8> {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ ((seed as u64) << 32 | seed as u64);
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// Klasördeki her dosyanın (göreli yol → içerik özeti) listesi. `.rustsync*` gibi iç dosyalar hariç.
fn snapshot(root: &Path) -> BTreeMap<String, (u64, blake3::Hash)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let e = e.unwrap();
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(".rustsync") || name == ".git" {
                continue;
            }
            if e.file_type().unwrap().is_dir() {
                stack.push(p);
            } else if let Ok(data) = std::fs::read(&p) {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, (data.len() as u64, blake3::hash(&data)));
            }
        }
    }
    out
}

/// A'dan paylaşılan klasöre B katılır; iki tarafın klasörü ve klasör kimliği döner.
async fn shared(a: &mut E, b: &mut E, prepare: impl FnOnce(&Path)) -> (uuid::Uuid, tempfile::TempDir, PathBuf, tempfile::TempDir, PathBuf) {
    pair(a, b).await;
    let (ta, da) = folder_dir();
    prepare(&da);
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    (id, ta, da, tb, db)
}

/// Uzun bir iç içe klasör yolu (Windows'un eski 260 karakter sınırını aşar).
fn long_rel() -> PathBuf {
    let mut p = PathBuf::new();
    for i in 0..6 {
        p.push(format!("cok-uzun-bir-klasor-adi-{i}-{}", "x".repeat(40)));
    }
    p.join("derinde-duran-dosya.txt")
}

/// Her formattan dosya iki tarafa da bit bit aynı geçmeli: ikili, boş, büyük, Unicode adlı, uzun yollu.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_kind_of_file_arrives_bit_for_bit() {
    let mut a = engine().await;
    let mut b = engine().await;
    let big = random_bytes(12 << 20, 7);
    let big2 = big.clone();
    let (id, _ta, da, _tb, db) = shared(&mut a, &mut b, move |d| {
        std::fs::write(d.join("bos.txt"), b"").unwrap();
        std::fs::write(d.join("ikili.bin"), random_bytes(300_000, 1)).unwrap();
        let mut nul = vec![0u8; 4096];
        nul[100] = 0xFF;
        std::fs::write(d.join("sifirlar.dat"), nul).unwrap();
        std::fs::write(d.join("satir-sonu.txt"), b"bir\r\niki\r\n\xef\xbb\xbfuc \n").unwrap();
        std::fs::write(d.join("büyük video.mp4"), &big2).unwrap();
        std::fs::write(d.join("Çiğdem ğüşıöç ÜĞİŞÖÇ.docx"), random_bytes(50_000, 2)).unwrap();
        std::fs::write(d.join("日本語 ファイル.txt"), "こんにちは".as_bytes()).unwrap();
        std::fs::write(d.join("emoji 😀 dosya.png"), random_bytes(20_000, 3)).unwrap();
        std::fs::write(d.join("noktalı.ad.tar.gz"), random_bytes(10_000, 4)).unwrap();
        std::fs::write(d.join("boşluklu  ad .txt"), "a").unwrap();
        let long = d.join(long_rel());
        std::fs::create_dir_all(long.parent().unwrap()).unwrap();
        std::fs::write(&long, "uzun yolun sonunda").unwrap();
        std::fs::create_dir_all(d.join("alt/klasör/iç")).unwrap();
        std::fs::write(d.join("alt/klasör/iç/not.md"), "# başlık\n").unwrap();
    })
    .await;
    assert!(da.join(long_rel()).as_os_str().len() > 260, "test yolu yeterince uzun değil");
    let want = snapshot(&da);
    assert_eq!(want.len(), 12);
    until(120, "bütün dosyalar B'ye birebir", || snapshot(&db) == want).await;
    assert_eq!(std::fs::read(db.join("büyük video.mp4")).unwrap(), big);

    // B'de değişen ikili dosya ve silinen dosya A'ya aynen yansır; geri kalan hiçbir şey kaybolmaz.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let edited = random_bytes(300_123, 9);
    std::fs::write(db.join("ikili.bin"), &edited).unwrap();
    std::fs::remove_file(db.join("noktalı.ad.tar.gz")).unwrap();
    until(60, "B'nin değişikliği A'ya", || std::fs::read(da.join("ikili.bin")).ok().as_deref() == Some(&edited[..]) && !da.join("noktalı.ad.tar.gz").exists()).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let sa = snapshot(&da);
    assert_eq!(sa, snapshot(&db), "iki taraf aynı olmalı");
    assert_eq!(sa.len(), 11);
    // Silinen dosya da geçmişte duruyor, geri getirilebilir.
    let versions = a.engine.file_history(id, Path::new("noktalı.ad.tar.gz"), 10).await.unwrap();
    assert!(versions.iter().any(|v| v.available && v.size == Some(10_000)), "silinen dosyanın içeriği geçmişte olmalı: {versions:?}");
}

/// Aktarım yarıda kopar (B kapanır), B yeniden açılınca dosya bozulmadan tamamlanır.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn transfer_survives_disconnect_and_restart() {
    let mut a = engine().await;
    let mut b = engine().await;
    let (id, _ta, da, _tb, db) = shared(&mut a, &mut b, |d| std::fs::write(d.join("ilk.txt"), "x").unwrap()).await;
    until(30, "ilk dosya B'ye", || db.join("ilk.txt").exists()).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    while b.rx.try_recv().is_ok() {}

    let big = random_bytes(48 << 20, 5);
    std::fs::write(da.join("arsiv.bin"), &big).unwrap();
    // B bir şeyler almaya başlayınca kapat. Hızlı makinede aktarım bu arada bitmiş olabilir;
    // yarıdan devam etme kısmını adım adım tests/resume.rs sınıyor, burada uygulama kapanıp
    // açılınca hiçbir şeyin bozulmadığına ve eksik kalmadığına bakıyoruz.
    // Hızlı derlemede (release) aktarım ilk ilerleme bildirimi gelmeden bitebiliyor: dosya tam geldiyse de geç.
    let arrived = || std::fs::read(db.join("arsiv.bin")).map(|d| d == big).unwrap_or(false);
    let start = std::time::Instant::now();
    loop {
        match b.rx.try_recv() {
            Ok(EngineEvent::Progress { transfer, .. }) if transfer.received > 0 => break,
            Ok(_) => continue,
            Err(_) => {}
        }
        if arrived() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(120), "aktarım hiç başlamadı");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    b.engine.shutdown().await;
    let E { data, engine: old, rx: _old_rx } = b;
    drop(old);
    let yarida = !std::fs::read(db.join("arsiv.bin")).map(|d| d == big).unwrap_or(false);
    eprintln!("aktarım kapanırken {}", if yarida { "yarıdaydı" } else { "çoktan bitmişti" });

    // Aynı veri klasörüyle yeniden aç: takım, klasör ve yarım aktarım yerinde.
    let (e2, _rx2) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    assert!(e2.settings().folders.iter().any(|f| f.id == id));
    // Bu testte ağ adres bulmayı kapattık; gerçekte ağın yaptığını (A'nın adresini bulmayı) biz yapıyoruz.
    e2.learn_addrs(&a.engine.known_addrs());
    e2.sync_now(id).await;
    let same = || std::fs::read(db.join("arsiv.bin")).map(|d| d == big).unwrap_or(false);
    until(240, "kopan aktarım tamamlandı", same).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(snapshot(&da), snapshot(&db));
    e2.shutdown().await;
}

/// İki taraf aynı anda farklı dosyaları ve aynı dosyanın farklı satırlarını değiştirir: hepsi iki tarafta birleşir.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_edits_lose_nothing() {
    let mut a = engine().await;
    let mut b = engine().await;
    let base: String = (1..=20).map(|i| format!("satır {i}\n")).collect();
    let base2 = base.clone();
    let (_id, _ta, da, _tb, db) = shared(&mut a, &mut b, move |d| std::fs::write(d.join("ortak.txt"), &base2).unwrap()).await;
    until(30, "ilk dosya B'ye", || db.join("ortak.txt").exists()).await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    // İki taraf neredeyse aynı anda yazar; otomatik senkron ikisini de 1 sn sonra gönderir.
    std::fs::write(da.join("ortak.txt"), base.replace("satır 2\n", "satır 2 (A düzeltti)\n")).unwrap();
    std::fs::write(db.join("ortak.txt"), base.replace("satır 19\n", "satır 19 (B düzeltti)\n")).unwrap();
    let a_bin = random_bytes(200_000, 11);
    let b_bin = random_bytes(200_000, 12);
    std::fs::write(da.join("a-resim.jpg"), &a_bin).unwrap();
    std::fs::write(db.join("b-resim.jpg"), &b_bin).unwrap();

    let merged = |d: &Path| std::fs::read_to_string(d.join("ortak.txt")).map(|s| s.contains("satır 2 (A düzeltti)") && s.contains("satır 19 (B düzeltti)")).unwrap_or(false);
    let both_bins = |d: &Path| std::fs::read(d.join("a-resim.jpg")).ok().as_deref() == Some(&a_bin[..]) && std::fs::read(d.join("b-resim.jpg")).ok().as_deref() == Some(&b_bin[..]);
    until(90, "düzeltmeler ve yeni dosyalar iki tarafta", || merged(&da) && merged(&db) && both_bins(&da) && both_bins(&db)).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(snapshot(&da), snapshot(&db));
}

/// Aynı satırı iki taraf farklı değiştirirse hiçbiri sessizce ezilmez: çakışma olarak sorulur ve iki hâl de elde.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn same_line_conflict_keeps_both_versions() {
    let mut a = engine().await;
    let mut b = engine().await;
    let (id, _ta, da, _tb, db) = shared(&mut a, &mut b, |d| std::fs::write(d.join("cakisma.txt"), "aynı satır\n").unwrap()).await;
    until(30, "ilk dosya B'ye", || db.join("cakisma.txt").exists()).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    std::fs::write(da.join("cakisma.txt"), "A'nın hâli\n").unwrap();
    std::fs::write(db.join("cakisma.txt"), "B'nin hâli\n").unwrap();

    let has = |c: &rustsync_core::merge::Conflict, s: &str| {
        [&c.ours, &c.theirs].iter().any(|v| v.as_ref().is_some_and(|d| String::from_utf8_lossy(d).contains(s)))
    };
    let (ea, eb) = (a.engine.clone(), b.engine.clone());
    until(60, "çakışma iki hâliyle bir tarafta görünür", || {
        [&ea, &eb].iter().any(|e| {
            e.conflicts(id).unwrap_or_default().iter().any(|c| c.path == Path::new("cakisma.txt") && has(c, "A'nın hâli") && has(c, "B'nin hâli"))
        })
    })
    .await;
    // Bu arada iki taraftaki dosya da kendi yazdığı hâlde duruyor: hiçbir şey ezilmedi.
    let ta = std::fs::read_to_string(da.join("cakisma.txt")).unwrap();
    let tb = std::fs::read_to_string(db.join("cakisma.txt")).unwrap();
    assert!(ta.contains("A'nın hâli") || ta.contains("B'nin hâli"));
    assert!(tb.contains("A'nın hâli") || tb.contains("B'nin hâli"));
}

/// Senkron sırasında arayüz dosya bazında "yükleniyor" ve "yüklendi / geldi" olaylarını alır.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_reports_uploading_and_delivered_files() {
    let mut a = engine().await;
    let mut b = engine().await;
    let (_id, _ta, da, _tb, db) = shared(&mut a, &mut b, |d| std::fs::write(d.join("ilk.txt"), "x").unwrap()).await;
    until(30, "ilk dosya B'ye", || db.join("ilk.txt").exists()).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    while a.rx.try_recv().is_ok() {}
    while b.rx.try_recv().is_ok() {}

    std::fs::write(da.join("rapor.pdf"), random_bytes(30_000, 3)).unwrap();
    let up = wait_for(&mut a.rx, 30, |ev| matches!(ev, EngineEvent::Uploading { .. })).await;
    let EngineEvent::Uploading { paths, .. } = up else { unreachable!() };
    assert_eq!(paths, vec!["rapor.pdf".to_string()]);
    let done = wait_for(&mut a.rx, 30, |ev| matches!(ev, EngineEvent::Delivered { sent, .. } if !sent.is_empty())).await;
    let EngineEvent::Delivered { sent, .. } = done else { unreachable!() };
    assert_eq!(sent, vec!["rapor.pdf".to_string()]);
    // Karşı taraf da dosyanın geldiğini söyler.
    let got = wait_for(&mut b.rx, 30, |ev| matches!(ev, EngineEvent::Delivered { received, .. } if !received.is_empty())).await;
    let EngineEvent::Delivered { received, .. } = got else { unreachable!() };
    assert_eq!(received, vec!["rapor.pdf".to_string()]);
}

/// Windows'ta başka bir program dosyayı kilitli tutarken gelen sürüm kaybolmaz; kilit kalkınca yazılır.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn locked_file_gets_update_after_unlock() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut a = engine().await;
    let mut b = engine().await;
    let (id, _ta, da, _tb, db) = shared(&mut a, &mut b, |d| std::fs::write(d.join("tablo.xlsx"), "eski").unwrap()).await;
    until(30, "ilk dosya B'ye", || db.join("tablo.xlsx").exists()).await;
    // B'de dosya Excel açmış gibi paylaşımsız kilitli.
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(db.join("tablo.xlsx")).unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    std::fs::write(da.join("tablo.xlsx"), "yeni").unwrap();
    a.engine.sync_now(id).await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    drop(lock);
    b.engine.sync_now(id).await;
    until(90, "kilit kalkınca yeni sürüm B'ye", || std::fs::read_to_string(db.join("tablo.xlsx")).ok().as_deref() == Some("yeni")).await;
    let _ = &a.data;
}
