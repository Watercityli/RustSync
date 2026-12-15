//! Birlikte düzenleme: iki/üç kişi aynı dosyayı aynı anda yazıyor. Kimsenin yazdığı kaybolmamalı,
//! herkes aynı metni görmeli, diskteki dosya da sonunda o metin olmalı.

use std::path::PathBuf;
use std::time::Duration;

use rustsync_core::coedit::{CoEvent, TEXT};
use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use tokio::sync::mpsc::Receiver;
use uuid::Uuid;
use yrs::updates::decoder::Decode;
use yrs::{Doc, GetString, OffsetKind, Options, Text, Transact, Update};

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

async fn wait_for<F: Fn(&EngineEvent) -> bool>(rx: &mut Receiver<EngineEvent>, secs: u64, f: F) {
    tokio::time::timeout(Duration::from_secs(secs), async {
        loop {
            let e = rx.recv().await.expect("olay kanalı kapandı");
            if f(&e) {
                return;
            }
        }
    })
    .await
    .expect("beklenen olay gelmedi")
}

async fn pair(a: &mut E, b: &mut E) {
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::InviteAccepted { .. })).await;
}

async fn until<F: FnMut() -> bool>(secs: u64, what: &str, mut f: F) {
    let start = std::time::Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(secs), "zaman aşımı: {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Arayüzü taklit eden istemci: kendi Yjs belgesi, motordan gelen değişiklikleri uygular.
struct Client {
    doc: Doc,
    rx: tokio::sync::mpsc::UnboundedReceiver<CoEvent>,
    eng: Engine,
    folder: Uuid,
    path: String,
    saved: usize,
}

impl Client {
    async fn open(eng: &Engine, folder: Uuid, path: &str) -> Client {
        let (state, rx) = eng.coedit_open(folder, path).await.unwrap();
        let doc = Doc::with_options(Options { offset_kind: OffsetKind::Utf16, ..Default::default() });
        let c = Client { doc, rx, eng: eng.clone(), folder, path: path.into(), saved: 0 };
        c.apply(&state);
        c
    }

    fn apply(&self, u: &[u8]) {
        let u = Update::decode_v1(u).unwrap();
        self.doc.transact_mut().apply_update(u).unwrap();
    }

    fn pump(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                CoEvent::Update(u) => self.apply(&u),
                CoEvent::Saved => self.saved += 1,
                CoEvent::Error(e) => panic!("diske yazılamadı: {e}"),
                _ => {}
            }
        }
    }

    fn text(&mut self) -> String {
        self.pump();
        let t = self.doc.get_or_insert_text(TEXT);
        let tx = self.doc.transact();
        t.get_string(&tx)
    }

    /// `pos` konumuna (karakter, ASCII) yazar ve motora yollar.
    /// Konum, son okunan metne göre: araya gelen güncelleme konumu kaydırmasın diye burada uygulanmaz.
    fn insert(&mut self, pos: u32, s: &str) {
        let t = self.doc.get_or_insert_text(TEXT);
        let u = {
            let mut tx = self.doc.transact_mut();
            let pos = pos.min(t.len(&tx));
            t.insert(&mut tx, pos, s);
            tx.encode_update_v1()
        };
        self.eng.coedit_update(self.folder, &self.path, &u).unwrap();
    }

    fn remove(&mut self, pos: u32, n: u32) {
        self.pump();
        let t = self.doc.get_or_insert_text(TEXT);
        let u = {
            let mut tx = self.doc.transact_mut();
            let len = t.len(&tx);
            let pos = pos.min(len);
            let n = n.min(len - pos);
            if n == 0 {
                return;
            }
            t.remove_range(&mut tx, pos, n);
            tx.encode_update_v1()
        };
        self.eng.coedit_update(self.folder, &self.path, &u).unwrap();
    }

    fn len(&mut self) -> u32 {
        self.pump();
        let t = self.doc.get_or_insert_text(TEXT);
        let tx = self.doc.transact();
        t.len(&tx)
    }
}

/// Ekip + iki/üç kişide de açık, aynı dosyayı içeren klasör.
async fn setup(n: usize, file: &str, content: &str) -> (Vec<E>, Vec<(tempfile::TempDir, PathBuf)>, Uuid) {
    let mut es = Vec::new();
    for _ in 0..n {
        es.push(engine().await);
    }
    for i in 1..n {
        let (a, b) = es.split_at_mut(i);
        pair(&mut a[0], &mut b[0]).await;
    }
    for e in &es {
        let ee = e.engine.clone();
        until(30, "herkes herkesi görür", || ee.team().is_some_and(|t| t.members.len() == n)).await;
    }
    let mut dirs = Vec::new();
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("proje");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join(file), content).unwrap();
    let id = es[0].engine.add_folder(p.clone(), true, None).await.unwrap();
    es[0].engine.set_debounce(id, 1, 3).await.unwrap();
    dirs.push((t, p));
    for e in es.iter().skip(1) {
        let ee = e.engine.clone();
        until(30, "klasör listede", || ee.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("proje");
        std::fs::create_dir_all(&p).unwrap();
        e.engine.add_folder(p.clone(), false, Some(id)).await.unwrap();
        e.engine.set_debounce(id, 1, 3).await.unwrap();
        let pp = p.join(file);
        until(30, "dosya geldi", || std::fs::read_to_string(&pp).ok().as_deref() == Some(content)).await;
        dirs.push((t, p));
    }
    (es, dirs, id)
}

fn writer_index(es: &[E], id: Uuid, path: &str) -> usize {
    let w: Vec<usize> = (0..es.len()).filter(|i| es[*i].engine.coedit_is_writer(id, path)).collect();
    assert_eq!(w.len(), 1, "tam bir yazıcı olmalı: {w:?}");
    w[0]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_people_type_at_once_and_nothing_is_lost() {
    let start = "# Notlar\nilk satır\n";
    let (es, dirs, id) = setup(2, "not.md", start).await;
    let mut a = Client::open(&es[0].engine, id, "not.md").await;
    let mut b = Client::open(&es[1].engine, id, "not.md").await;
    assert_eq!(a.text(), start);
    until(10, "B, A'nın belgesine katıldı", || b.text() == start).await;
    until(10, "iki katılımcı", || es[0].engine.coedit_participants(id, "not.md") == 2 && es[1].engine.coedit_participants(id, "not.md") == 2).await;

    // İki kişi aynı anda, rastgele yerlere 300'er parça yazıyor, arada siliyor da.
    let mut tokens = Vec::new();
    let mut seed = 12345u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in 0..300 {
        for (who, c) in [("a", &mut a), ("b", &mut b)] {
            let tok = format!("<{who}{i}>");
            // Başka bir parçanın ortasına değil, parça sınırlarına yaz (yoksa test parçayı bulamaz).
            let txt = c.text();
            let mut bounds = vec![0u32];
            let mut pos = 0u32;
            for ch in txt.chars() {
                pos += ch.len_utf16() as u32;
                if ch == '>' || ch == '\n' {
                    bounds.push(pos);
                }
            }
            c.insert(bounds[(rnd() % bounds.len() as u64) as usize], &tok);
            tokens.push(tok);
        }
        if i % 25 == 0 {
            tokio::task::yield_now().await;
        }
    }
    until(20, "iki taraf aynı metni görür", || a.text() == b.text()).await;
    let fin = a.text();
    for t in &tokens {
        assert_eq!(fin.matches(t.as_str()).count(), 1, "{t} kayıp ya da iki kez var: {}", &fin[..fin.len().min(300)]);
    }
    assert!(fin.contains("# Notlar") && fin.contains("ilk satır"), "başlangıç metni kayboldu");
    assert_eq!(es[0].engine.coedit_text(id, "not.md").as_deref(), Some(fin.as_str()));
    assert_eq!(es[1].engine.coedit_text(id, "not.md").as_deref(), Some(fin.as_str()));

    // Yazıcının diskindeki dosya son metin; senkronla öteki diske de aynısı gelir.
    let w = writer_index(&es, id, "not.md");
    let wp = dirs[w].1.join("not.md");
    until(10, "yazıcı diske yazdı", || std::fs::read_to_string(&wp).ok().as_deref() == Some(fin.as_str())).await;
    let op = dirs[1 - w].1.join("not.md");
    until(30, "öteki diske senkronla geldi", || std::fs::read_to_string(&op).ok().as_deref() == Some(fin.as_str())).await;
    // Yarım/geçici dosya kalmasın.
    for (_, d) in &dirs {
        for e in std::fs::read_dir(d).unwrap() {
            let n = e.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!n.starts_with(".rustsync-tmp-ortak"), "geçici dosya kaldı: {n}");
        }
    }
    let _ = (&mut a.saved, &mut b.saved);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn opening_at_the_same_moment_does_not_duplicate_text() {
    let start = "aynı anda açıldı\nçift olmamalı\n";
    let (es, _dirs, id) = setup(2, "a.txt", start).await;
    let (ea, eb) = (es[0].engine.clone(), es[1].engine.clone());
    let (a, b) = tokio::join!(Client::open(&ea, id, "a.txt"), Client::open(&eb, id, "a.txt"));
    let (mut a, mut b) = (a, b);
    until(10, "iki tarafta da metin tek kez", || a.text() == start && b.text() == start).await;
    a.insert(0, "A:");
    let bl = b.len();
    b.insert(bl, "B.");
    until(10, "birleşti", || a.text() == b.text()).await;
    let fin = a.text();
    assert_eq!(fin.matches("aynı anda açıldı").count(), 1, "metin iki kez eklenmiş: {fin:?}");
    assert!(fin.starts_with("A:") && fin.ends_with("B."));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outside_edit_on_disk_is_merged_not_overwritten() {
    let start = "satır 1\nsatır 2\n";
    let (es, dirs, id) = setup(2, "b.txt", start).await;
    let mut a = Client::open(&es[0].engine, id, "b.txt").await;
    let mut b = Client::open(&es[1].engine, id, "b.txt").await;
    until(10, "katıldı", || b.text() == start && es[0].engine.coedit_participants(id, "b.txt") == 2).await;
    let w = writer_index(&es, id, "b.txt");
    // Yazıcının diskinde dosyayı başka bir program değiştiriyor.
    let wp = dirs[w].1.join("b.txt");
    std::fs::write(&wp, "satır 1\nsatır 2\nNot Defteri'nden eklendi\n").unwrap();
    until(10, "dış değişiklik belgeye geldi", || a.text().contains("Not Defteri'nden eklendi") && b.text().contains("Not Defteri'nden eklendi")).await;
    // Sonra biri yazıyor: dış değişiklik de kalmalı.
    a.insert(0, "başlık\n");
    until(10, "yazıcı diske yazdı", || {
        let d = std::fs::read_to_string(&wp).unwrap_or_default();
        d.starts_with("başlık\n") && d.contains("Not Defteri'nden eklendi")
    })
    .await;
    let _ = &mut b;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn writer_leaves_and_next_one_keeps_writing() {
    let start = "x\n";
    let (es, dirs, id) = setup(3, "c.txt", start).await;
    let mut cs = Vec::new();
    for e in &es {
        cs.push(Client::open(&e.engine, id, "c.txt").await);
    }
    until(15, "üç katılımcı", || es.iter().all(|e| e.engine.coedit_participants(id, "c.txt") == 3)).await;
    for (i, c) in cs.iter_mut().enumerate() {
        c.insert(0, &format!("[{i}]"));
    }
    until(10, "üçü de aynı", || {
        let t0 = cs[0].text();
        cs.iter_mut().all(|c| c.text() == t0)
    })
    .await;
    let w = writer_index(&es, id, "c.txt");
    let before = cs[w].text();
    // Yazıcı kapatırken son hali diske yazar.
    es[w].engine.coedit_close(id, "c.txt").await.unwrap();
    assert_eq!(std::fs::read_to_string(dirs[w].1.join("c.txt")).unwrap(), before, "kapatırken son hal yazılmadı");
    // Kalanlardan biri yeni yazıcı olur ve yazmaya devam eder.
    let rest: Vec<usize> = (0..3).filter(|i| *i != w).collect();
    until(10, "yeni yazıcı", || rest.iter().filter(|i| es[**i].engine.coedit_is_writer(id, "c.txt")).count() == 1).await;
    let nw = *rest.iter().find(|i| es[**i].engine.coedit_is_writer(id, "c.txt")).unwrap();
    let other = *rest.iter().find(|i| **i != nw).unwrap();
    cs[other].insert(0, "devam ");
    until(10, "iki kalan aynı", || cs[other].text() == cs[nw].text()).await;
    let fin = cs[nw].text();
    assert!(fin.starts_with("devam ") && fin.contains("[0]") && fin.contains("[1]") && fin.contains("[2]"));
    let np = dirs[nw].1.join("c.txt");
    until(10, "yeni yazıcı diske yazdı", || std::fs::read_to_string(&np).ok().as_deref() == Some(fin.as_str())).await;
    // Herkesin diskine senkronla aynısı gelir; hiçbir parça kaybolmaz.
    for (_, d) in &dirs {
        let p = d.join("c.txt");
        until(40, "herkesin diski aynı", || std::fs::read_to_string(&p).ok().as_deref() == Some(fin.as_str())).await;
    }
    for e in &es {
        assert!(e.engine.conflicts(id).unwrap().is_empty(), "yazıcı devri çakışma bırakmamalı");
    }
    cs[other].remove(0, 6);
    until(10, "silme de gitti", || cs[nw].text() == cs[other].text() && !cs[nw].text().starts_with("devam ")).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn refuses_unsafe_or_binary_files() {
    let (es, dirs, id) = setup(2, "ok.txt", "tamam").await;
    std::fs::write(dirs[0].1.join("resim.bin"), [0xffu8, 0x00, 0xfe, 0x80]).unwrap();
    assert!(es[0].engine.coedit_open(id, "resim.bin").await.is_err());
    assert!(es[0].engine.coedit_open(id, "../dışarı.txt").await.is_err());
    assert!(es[0].engine.coedit_open(id, ".git/config").await.is_err());
    assert!(es[0].engine.coedit_open(id, "yok.txt").await.is_err());
    // Tek başına açınca yazıcı biziz; değişiklik diske gider.
    let mut c = Client::open(&es[0].engine, id, "ok.txt").await;
    c.insert(5, " mı?");
    let p = dirs[0].1.join("ok.txt");
    until(5, "diske yazıldı", || std::fs::read_to_string(&p).ok().as_deref() == Some("tamam mı?")).await;
    until(5, "kaydedildi olayı", || {
        c.pump();
        c.saved > 0
    })
    .await;
}
