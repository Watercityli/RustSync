// İki cihaz aynı dosyayı aynı anda değiştirince ya da biri silip öbürü değiştirince hiçbir içerik kaybolmamalı.
// Uçtan uca: iki gerçek motor, aynı ekip, aynı klasör.

use std::path::PathBuf;
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::merge::Resolution;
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

fn folder_dir() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("proje");
    std::fs::create_dir_all(&p).unwrap();
    (t, p)
}

async fn until<F: FnMut() -> bool>(secs: u64, what: &str, mut f: F) {
    let start = std::time::Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(secs), "zaman aşımı: {what}");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

/// İki motor, ortak klasör, ilk dosyalar iki tarafta. Dönen: (a, b, klasör, a'nın yolu, b'nin yolu).
async fn kur(ilk: &[(&str, &str)]) -> (E, E, uuid::Uuid, tempfile::TempDir, PathBuf, tempfile::TempDir, PathBuf) {
    let mut a = engine().await;
    let b = engine().await;
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(e) = a.rx.recv().await {
            if matches!(e, EngineEvent::InviteAccepted { .. }) {
                break;
            }
        }
    })
    .await
    .unwrap();
    let (ta, da) = folder_dir();
    for (p, c) in ilk {
        let y = da.join(p);
        std::fs::create_dir_all(y.parent().unwrap()).unwrap();
        std::fs::write(y, c).unwrap();
    }
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör listede", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    for (p, c) in ilk {
        let yol = db.join(p);
        let c = c.to_string();
        until(20, "ilk dosyalar B'de", || std::fs::read_to_string(&yol).ok().as_deref() == Some(c.as_str())).await;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    (a, b, id, ta, da, tb, db)
}

/// Klasördeki her dosyanın içeriği (alt klasörler dahil, .rustsync gibi gizliler hariç).
fn icerikler(d: &std::path::Path) -> Vec<String> {
    let mut v = Vec::new();
    for e in walk(d) {
        if let Ok(s) = std::fs::read_to_string(&e) {
            v.push(s);
        }
    }
    v
}

fn walk(d: &std::path::Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(d) else { return v };
    for e in rd.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if p.is_dir() {
            v.extend(walk(&p));
        } else {
            v.push(p);
        }
    }
    v
}

/// Bir taraf çakışma gösteriyorsa "ikisini de tut" ile çözer.
async fn cakismayi_coz(e: &Engine, id: uuid::Uuid) {
    if let Ok(c) = e.conflicts(id) {
        if !c.is_empty() {
            let res = c.iter().map(|c| (c.path.clone(), Resolution::KeepBoth)).collect();
            e.resolve(id, res).await.unwrap();
        }
    }
}

#[tokio::test]
async fn ayni_satiri_iki_taraf_degistirince_ikisi_de_kalir() {
    let (a, b, id, _ta, da, _tb, db) = kur(&[("not.txt", "satır bir\nortak\nson\n")]).await;
    // Aynı anda (ikisi de daha göndermeden) aynı satırı farklı değiştir.
    std::fs::write(da.join("not.txt"), "satır bir\nA YAZDI\nson\n").unwrap();
    std::fs::write(db.join("not.txt"), "satır bir\nB YAZDI\nson\n").unwrap();

    // Birkaç tur ver: arada çakışma ekranı açılırsa orada da iki yazı birden görünmeli.
    let iki = |s: &str| s.contains("A YAZDI") && s.contains("B YAZDI");
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let ta = a.engine.conflicts(id).unwrap_or_default();
        let tb = b.engine.conflicts(id).unwrap_or_default();
        for c in ta.iter().chain(tb.iter()) {
            let o = String::from_utf8_lossy(c.ours.as_deref().unwrap_or_default()).into_owned();
            let t = String::from_utf8_lossy(c.theirs.as_deref().unwrap_or_default()).into_owned();
            assert!(iki(&format!("{o}{t}")), "çakışmada iki tarafın yazısı da görünmeli: {o:?} / {t:?}");
        }
    }
    // Çakışma kaldıysa kullanıcı gibi "ikisini de tut" de, sonra iki taraf eşitlenmeli.
    cakismayi_coz(&a.engine, id).await;
    cakismayi_coz(&b.engine, id).await;
    until(60, "çözümden sonra iki tarafta iki yazı da var", || {
        let ca = icerikler(&da).join("\n");
        let cb = icerikler(&db).join("\n");
        ca.contains("A YAZDI") && ca.contains("B YAZDI") && cb.contains("A YAZDI") && cb.contains("B YAZDI")
    })
    .await;
    drop((a.rx, b.rx));
}

#[tokio::test]
async fn biri_silip_obur_degistirince_degisiklik_kaybolmaz() {
    let (a, b, id, _ta, da, _tb, db) = kur(&[("rapor.txt", "ilk hali\n"), ("diger.txt", "x\n")]).await;
    std::fs::remove_file(da.join("rapor.txt")).unwrap();
    std::fs::write(db.join("rapor.txt"), "B'nin önemli eklemesi\n").unwrap();
    tokio::time::sleep(Duration::from_secs(8)).await;
    cakismayi_coz(&a.engine, id).await;
    cakismayi_coz(&b.engine, id).await;
    until(60, "B'nin değişikliği iki tarafta da duruyor", || {
        icerikler(&da).iter().any(|s| s.contains("önemli eklemesi")) && icerikler(&db).iter().any(|s| s.contains("önemli eklemesi"))
    })
    .await;
    drop((a.rx, b.rx));
}

#[tokio::test]
async fn klasoru_tasirken_icindeki_degisiklik_kaybolmaz() {
    let (a, b, id, _ta, da, _tb, db) = kur(&[("bolum/a.txt", "a\n"), ("bolum/b.txt", "b\n")]).await;
    // A alt klasörün adını değiştirirken B içindeki bir dosyayı değiştiriyor.
    std::fs::rename(da.join("bolum"), da.join("yeni-bolum")).unwrap();
    std::fs::write(db.join("bolum/a.txt"), "a ve B'nin eki\n").unwrap();
    tokio::time::sleep(Duration::from_secs(8)).await;
    cakismayi_coz(&a.engine, id).await;
    cakismayi_coz(&b.engine, id).await;
    until(60, "B'nin eki iki tarafta da", || {
        icerikler(&da).iter().any(|s| s.contains("B'nin eki")) && icerikler(&db).iter().any(|s| s.contains("B'nin eki"))
    })
    .await;
    // b.txt de bir yerde durmalı (taşınan ya da eski yerinde).
    until(30, "b.txt kaybolmadı", || icerikler(&da).iter().any(|s| s == "b\n") && icerikler(&db).iter().any(|s| s == "b\n")).await;
    drop((a.rx, b.rx));
}

#[tokio::test]
async fn farkli_satirlar_kendiliginden_birlesir() {
    let (a, b, id, _ta, da, _tb, db) = kur(&[("liste.txt", "1\n2\n3\n4\n5\n6\n7\n8\n")]).await;
    std::fs::write(da.join("liste.txt"), "1 A\n2\n3\n4\n5\n6\n7\n8\n").unwrap();
    std::fs::write(db.join("liste.txt"), "1\n2\n3\n4\n5\n6\n7\n8 B\n").unwrap();
    until(60, "iki değişiklik birleşti", || {
        let ok = |d: &std::path::Path| std::fs::read_to_string(d.join("liste.txt")).ok().is_some_and(|s| s.contains("1 A") && s.contains("8 B"));
        ok(&da) && ok(&db)
    })
    .await;
    assert!(a.engine.conflicts(id).unwrap_or_default().is_empty() && b.engine.conflicts(id).unwrap_or_default().is_empty(), "farklı satırlar çakışma sayılmamalı");
    drop((a.rx, b.rx));
}

#[tokio::test]
async fn duraklatilmisken_iki_taraf_degistirince_hicbiri_kaybolmaz() {
    let (a, b, id, _ta, da, _tb, db) = kur(&[("plan.txt", "baslik\n"), ("sil.txt", "silinecek\n")]).await;
    // B uzun süre "çevrimdışı" gibi: senkron duraklatıldı. Bu arada iki taraf da çalışıyor.
    b.engine.pause_sync(0).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    std::fs::write(da.join("plan.txt"), "baslik\nA'nın satırı\n").unwrap();
    std::fs::remove_file(da.join("sil.txt")).unwrap();
    std::fs::write(da.join("yeni-a.txt"), "A yeni\n").unwrap();
    std::fs::write(db.join("plan.txt"), "B'nin başlığı\n").unwrap();
    std::fs::write(db.join("sil.txt"), "silinecek ama B düzeltti\n").unwrap();
    std::fs::write(db.join("yeni-b.txt"), "B yeni\n").unwrap();
    tokio::time::sleep(Duration::from_secs(6)).await;
    // Geri gelince her şey buluşmalı.
    b.engine.resume_sync().unwrap();
    for _ in 0..6 {
        tokio::time::sleep(Duration::from_secs(3)).await;
        cakismayi_coz(&a.engine, id).await;
        cakismayi_coz(&b.engine, id).await;
    }
    let gerek = ["A'nın satırı", "B'nin başlığı", "B düzeltti", "A yeni", "B yeni"];
    until(60, "iki tarafın bütün yazıları iki tarafta da", || {
        let ca = icerikler(&da).join("\n");
        let cb = icerikler(&db).join("\n");
        gerek.iter().all(|g| ca.contains(g) && cb.contains(g))
    })
    .await;
    drop((a.rx, b.rx));
}
