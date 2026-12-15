//! Telefondan ekip klasörüne yükleme (0.9.7): dosya bilgisayara doğrulanarak iner, senkronla diğer
//! bilgisayara da gider; var olan dosyanın üstüne yazılmaz; klasör dışına çıkılamaz.

use std::path::Path;
use std::time::Duration;

use rand::{RngCore, SeedableRng};
use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use rustsync_core::remote::clean_name;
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
        tokio::time::sleep(Duration::from_millis(150)).await;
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

/// Klasörde senkronun görmediği geçici dosya kalmış mı.
fn leftovers(root: &Path) -> Vec<String> {
    let mut out = vec![];
    for e in walk(root) {
        let n = e.file_name().unwrap().to_string_lossy().into_owned();
        if n.starts_with(".rustsync-tmp") {
            out.push(n);
        }
    }
    out
}

fn walk(p: &Path) -> Vec<std::path::PathBuf> {
    let mut v = vec![];
    for e in std::fs::read_dir(p).unwrap().flatten() {
        let path = e.path();
        if path.file_name().is_some_and(|n| n == ".git" || n == ".rustsync") {
            continue;
        }
        if path.is_dir() {
            v.extend(walk(&path));
        } else {
            v.push(path);
        }
    }
    v
}

#[test]
fn names_are_cleaned() {
    assert_eq!(clean_name("foto.jpg"), "foto.jpg");
    assert_eq!(clean_name("a:b?.txt"), "a_b_.txt");
    assert_eq!(clean_name("x/../y"), "x_.._y");
    assert_eq!(clean_name("not. "), "not");
    assert_eq!(clean_name("CON.txt"), "_CON.txt");
    assert_eq!(clean_name("com1"), "_com1");
    assert_eq!(clean_name("console.txt"), "console.txt");
    assert_eq!(clean_name(".rustsyncignore"), "_.rustsyncignore");
    assert_eq!(clean_name(".rustsync-tmp-1"), "_.rustsync-tmp-1");
    assert_eq!(clean_name(".git"), "_.git");
    assert_eq!(clean_name(""), "dosya");
    assert_eq!(clean_name(".."), "dosya");
    assert_eq!(clean_name("şarkı ğüçö.mp3"), "şarkı ğüçö.mp3");
    let long = format!("{}.jpeg", "ç".repeat(300));
    let c = clean_name(&long);
    assert!(c.len() <= 200 && c.ends_with(".jpeg"), "{c}");
    // Temizlenmiş ad ikinci kez değişmez (sunucu bunu bekliyor).
    for n in ["a:b?.txt", "CON.txt", "not. ", ".git", &long] {
        assert_eq!(clean_name(&clean_name(n)), clean_name(n));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn phone_uploads_reach_both_computers_intact() {
    let mut a = engine().await;
    let b = engine().await;
    let phone = engine().await;
    pair(&mut a, &b).await;
    pair(&mut a, &phone).await;
    let ta = tempfile::tempdir().unwrap();
    let da = ta.path().join("proje");
    std::fs::create_dir_all(da.join("Fotoğraflar")).unwrap();
    std::fs::write(da.join("ilk.txt"), "merhaba").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(25, "B klasörü görür", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let tb = tempfile::tempdir().unwrap();
    let db = tb.path().join("proje");
    std::fs::create_dir_all(&db).unwrap();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    until(25, "ilk dosya B'ye", || db.join("Fotoğraflar").is_dir() || std::fs::read_to_string(db.join("ilk.txt")).is_ok()).await;
    let ph = phone.engine.clone();
    until(30, "telefon klasörü tutanları görür", || {
        ph.team().is_some_and(|t| t.members.iter().filter(|m| !m.me && m.folders.contains(&id)).count() == 2)
    })
    .await;

    // Telefondaki dosyalar.
    let tp = tempfile::tempdir().unwrap();
    let foto = rnd(6 * 1024 * 1024 + 13, 7);
    let src = tp.path().join("IMG_0001.jpg");
    std::fs::write(&src, &foto).unwrap();
    let empty = tp.path().join("boş.txt");
    std::fs::write(&empty, "").unwrap();

    let last = std::sync::Mutex::new((0, 0));
    let saved = phone.engine.remote_put(id, "Fotoğraflar", &src, "IMG_0001.jpg", |g, t| *last.lock().unwrap() = (g, t)).await.unwrap();
    assert_eq!(saved, "Fotoğraflar/IMG_0001.jpg");
    assert_eq!(*last.lock().unwrap(), (foto.len() as u64, foto.len() as u64));
    // Aynı ad: üstüne yazılmaz, yeni ad alır.
    let again = phone.engine.remote_put(id, "Fotoğraflar", &src, "IMG_0001.jpg", |_, _| {}).await.unwrap();
    assert_eq!(again, "Fotoğraflar/IMG_0001 (2).jpg");
    // Boş dosya, kök klasöre, kötü adla.
    let e = phone.engine.remote_put(id, "", &empty, "a:b?.txt", |_, _| {}).await.unwrap();
    assert_eq!(e, "a_b_.txt");

    // İki bilgisayarda da aynen var (biri telefondan aldı, öbürü senkronla).
    for (who, d) in [("A", &da), ("B", &db)] {
        until(40, &format!("{who} yüklenenleri görür"), || {
            std::fs::read(d.join("Fotoğraflar/IMG_0001.jpg")).is_ok_and(|b| b == foto)
                && std::fs::read(d.join("Fotoğraflar/IMG_0001 (2).jpg")).is_ok_and(|b| b == foto)
                && std::fs::metadata(d.join("a_b_.txt")).is_ok_and(|m| m.len() == 0)
        })
        .await;
        assert!(leftovers(d).is_empty(), "{who}: geçici dosya kaldı: {:?}", leftovers(d));
    }
    // Eski dosyaya dokunulmadı.
    assert_eq!(std::fs::read_to_string(da.join("ilk.txt")).unwrap(), "merhaba");
    // Telefon listede görür ve geri indirdiğinde aynısı gelir.
    let list = phone.engine.remote_list(id, "Fotoğraflar").await.unwrap();
    assert!(list.iter().any(|x| x.name == "IMG_0001 (2).jpg" && x.size == foto.len() as u64));
    let back = tp.path().join("geri.jpg");
    phone.engine.remote_fetch(id, "Fotoğraflar/IMG_0001 (2).jpg", &back, |_, _| {}).await.unwrap();
    assert!(std::fs::read(&back).unwrap() == foto);
}

#[tokio::test(flavor = "multi_thread")]
async fn upload_cannot_leave_the_folder() {
    let mut pc = engine().await;
    let phone = engine().await;
    pair(&mut pc, &phone).await;
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("proje");
    std::fs::create_dir_all(root.join("alt")).unwrap();
    let id = pc.engine.add_folder(root.clone(), true, None).await.unwrap();
    let ph = phone.engine.clone();
    until(30, "telefon tutanı görür", || ph.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.folders.contains(&id)))).await;
    let tp = tempfile::tempdir().unwrap();
    let src = tp.path().join("x.txt");
    std::fs::write(&src, "kötü").unwrap();
    for bad in ["../", "..", "/tmp", "alt/../..", "yok"] {
        assert!(phone.engine.remote_put(id, bad, &src, "x.txt", |_, _| {}).await.is_err(), "{bad}");
    }
    // Ad içinde yol: temizlenir, klasörün içinde kalır.
    let p = phone.engine.remote_put(id, "alt", &src, "../../kaç.txt", |_, _| {}).await.unwrap();
    assert_eq!(p, "alt/.._.._kaç.txt");
    assert!(root.join("alt/.._.._kaç.txt").is_file());
    assert!(!t.path().join("kaç.txt").exists());
    assert!(leftovers(&root).is_empty());
    // Olmayan klasör kimliği.
    let e = phone.engine.remote_put(uuid::Uuid::new_v4(), "", &src, "x.txt", |_, _| {}).await.unwrap_err().to_string();
    assert!(e.contains("kimsenin"), "{e}");
}
