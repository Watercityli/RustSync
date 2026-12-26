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

/// Basit, tekrar edilebilir rastgele sayı (dış paket gerekmesin diye).
struct Zar(u64);
impl Zar {
    fn sayi(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// Bir klasörde rastgele işler: dosyaya satır ekle, yeni dosya, sil, yeniden adlandır.
/// Dönen: bu turda yazılan ve aynı taraf sonradan silmediği satırlar (bunlar kaybolmamalı).
fn rastgele_isler(z: &mut Zar, d: &std::path::Path, kim: &str, tur: usize) -> Vec<String> {
    let mut yazilan: Vec<(PathBuf, String)> = Vec::new();
    let kac = std::env::var("RS_IS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    for i in 0..kac {
        let dosyalar = walk(d);
        match z.sayi(10) {
            0..=4 if !dosyalar.is_empty() => {
                let f = &dosyalar[z.sayi(dosyalar.len() as u64) as usize];
                let s = format!("{kim}-{tur}-{i}");
                let mut eski = std::fs::read_to_string(f).unwrap_or_default();
                eski.push_str(&s);
                eski.push('\n');
                std::fs::write(f, eski).unwrap();
                yazilan.push((f.clone(), s));
            }
            5 if !dosyalar.is_empty() => {
                let f = dosyalar[z.sayi(dosyalar.len() as u64) as usize].clone();
                std::fs::remove_file(&f).unwrap();
                yazilan.retain(|(p, _)| p != &f);
            }
            6 if !dosyalar.is_empty() => {
                let f = dosyalar[z.sayi(dosyalar.len() as u64) as usize].clone();
                let yeni = d.join(format!("ad-{kim}-{tur}-{i}.txt"));
                std::fs::rename(&f, &yeni).unwrap();
                for (p, _) in yazilan.iter_mut() {
                    if *p == f {
                        *p = yeni.clone();
                    }
                }
            }
            _ => {
                let alt = if z.sayi(2) == 0 { d.to_path_buf() } else { d.join("alt") };
                std::fs::create_dir_all(&alt).unwrap();
                let f = alt.join(format!("yeni-{kim}-{tur}-{i}.txt"));
                let s = format!("{kim}-{tur}-{i}");
                std::fs::write(&f, format!("{s}\n")).unwrap();
                yazilan.push((f, s));
            }
        }
    }
    yazilan.into_iter().map(|(_, s)| s).collect()
}

fn esit(da: &std::path::Path, db: &std::path::Path) -> bool {
    let liste = |d: &std::path::Path| {
        let mut v: Vec<(String, String)> = walk(d)
            .into_iter()
            .map(|p| (p.strip_prefix(d).unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap_or_default()))
            .collect();
        v.sort();
        v
    };
    liste(da) == liste(db)
}

#[tokio::test]
async fn rastgele_turlarda_iki_taraf_bulusur_ve_yazi_kaybolmaz() {
    let ilk: Vec<(String, String)> = (0..5).map(|i| (format!("d{i}.txt"), format!("ilk {i}\n"))).collect();
    let ilk_ref: Vec<(&str, &str)> = ilk.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let (a, b, id, _ta, da, _tb, db) = kur(&ilk_ref).await;
    let tohum = std::env::var("RS_TOHUM").ok().and_then(|s| s.parse().ok()).unwrap_or(7u64);
    let mut z = Zar(tohum);
    let turlar = std::env::var("RS_TUR").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
    for tur in 0..turlar {
        // İki taraf aynı anda, birbirini görmeden çalışıyor.
        let mut gerek = rastgele_isler(&mut z, &da, "A", tur);
        gerek.extend(rastgele_isler(&mut z, &db, "B", tur));
        let mut tamam = false;
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let n = a.engine.conflicts(id).map(|c| c.len()).unwrap_or(0) + b.engine.conflicts(id).map(|c| c.len()).unwrap_or(0);
            if n > 0 {
                eprintln!("tur {tur}: {n} çakışma çözülüyor");
            }
            cakismayi_coz(&a.engine, id).await;
            cakismayi_coz(&b.engine, id).await;
            if esit(&da, &db) {
                let hepsi = icerikler(&da).join("\n");
                if gerek.iter().all(|g| hepsi.contains(g.as_str())) {
                    tamam = true;
                    break;
                }
            }
        }
        let hepsi = icerikler(&da).join("\n");
        let eksik: Vec<_> = gerek.iter().filter(|g| !hepsi.contains(g.as_str())).collect();
        assert!(tamam, "tohum {tohum} tur {tur}: eşit={} eksik={eksik:?}", esit(&da, &db));
    }
    drop((a.rx, b.rx));
}

#[tokio::test]
async fn turkce_adlar_bos_ve_ikili_dosyalar_bozulmadan_gider() {
    let (a, b, _id, _ta, da, _tb, db) = kur(&[("başla.txt", "x\n")]).await;
    let ikili: Vec<u8> = (0..300_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    std::fs::create_dir_all(da.join("Ödevler/Şubat Ayı")).unwrap();
    std::fs::write(da.join("Ödevler/Şubat Ayı/çalışma notları.txt"), "ığüşöç İĞÜŞÖÇ\r\nwindows satırı\r\n").unwrap();
    std::fs::write(da.join("boş.txt"), "").unwrap();
    std::fs::write(da.join("resim (1).bin"), &ikili).unwrap();
    std::fs::write(da.join("emoji 🎉.md"), "# 🎉\n").unwrap();
    until(60, "hepsi B'de aynı", || {
        std::fs::read(db.join("resim (1).bin")).ok().as_deref() == Some(ikili.as_slice())
            && std::fs::read(db.join("Ödevler/Şubat Ayı/çalışma notları.txt")).ok().as_deref() == Some("ığüşöç İĞÜŞÖÇ\r\nwindows satırı\r\n".as_bytes())
            && std::fs::read(db.join("boş.txt")).ok().is_some_and(|v| v.is_empty())
            && std::fs::read_to_string(db.join("emoji 🎉.md")).ok().as_deref() == Some("# 🎉\n")
    })
    .await;
    // B'den ikili dosyayı değiştir, A'ya aynen dönmeli.
    let mut v2 = ikili.clone();
    v2[12345] ^= 0xff;
    v2.extend_from_slice(&[0, 0, 0]);
    std::fs::write(db.join("resim (1).bin"), &v2).unwrap();
    until(60, "ikili değişiklik A'da", || std::fs::read(da.join("resim (1).bin")).ok().as_deref() == Some(v2.as_slice())).await;
    drop((a.rx, b.rx));
}
