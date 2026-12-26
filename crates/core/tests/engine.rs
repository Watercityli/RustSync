use std::path::PathBuf;
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent, FolderState};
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

fn folder_dir() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("proje");
    std::fs::create_dir_all(&p).unwrap();
    (t, p)
}

#[tokio::test]
async fn change_triggers_commit_after_debounce() {
    let mut e = engine().await;
    let (_t, dir) = folder_dir();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    wait_for(&mut e.rx, 10, |ev| matches!(ev, EngineEvent::State { state: FolderState::Waiting { .. }, .. })).await;
    let start = std::time::Instant::now();
    loop {
        if e.engine.history(id, 10).await.unwrap().len() == 1 {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "commit oluşmadı");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(start.elapsed() >= Duration::from_millis(500), "debounce beklenmedi");
}

#[tokio::test]
async fn ignored_change_no_commit() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::create_dir_all(dir.join("node_modules")).unwrap();
    std::fs::write(dir.join("node_modules/x.js"), "1").unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(e.engine.history(id, 10).await.unwrap().len(), 0);
}

#[tokio::test]
async fn non_empty_target_folder_rejected() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("var.txt"), "x").unwrap();
    let err = e.engine.add_folder(dir.clone(), false, Some(uuid::Uuid::new_v4())).await.unwrap_err();
    assert!(err.to_string().contains("boş değil"), "{err}");
}

#[tokio::test]
async fn startup_full_scan_commits_existing_files() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("var.txt"), "x").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    assert_eq!(e.engine.history(id, 10).await.unwrap().len(), 1);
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
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

#[tokio::test]
async fn two_engines_sync_through_team() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("ilk.txt"), "merhaba").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    // B, takım listesinde klasörü görür ve boş bir klasörle katılır.
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id && f.name == "proje"))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    until(20, "ilk dosya B'ye", || std::fs::read_to_string(db.join("ilk.txt")).ok().as_deref() == Some("merhaba")).await;

    // B'de değişiklik → debounce → A'ya gider; B'nin kendi yazdığı dosya A'da yeniden tetiklemez
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(db.join("ikinci.txt"), "selam").unwrap();
    until(20, "ikinci dosya A'ya", || std::fs::read_to_string(da.join("ikinci.txt")).ok().as_deref() == Some("selam")).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let ha = a.engine.history(id, 50).await.unwrap();
    let hb = b.engine.history(id, 50).await.unwrap();
    assert_eq!(ha[0].id, hb[0].id, "iki taraf aynı HEAD'de olmalı");
    assert_eq!(ha.len(), 2, "self-write yeni commit üretmemeli: {:?}", ha.iter().map(|c| &c.author).collect::<Vec<_>>());
    // Üye listesi iki tarafta da iki kişi.
    assert_eq!(a.engine.team().unwrap().members.len(), 2);
    let bb = b.engine.clone();
    until(10, "B'de üye listesi", || bb.team().is_some_and(|t| t.members.len() == 2)).await;
}

#[tokio::test]
async fn three_member_team_chat_and_sync() {
    let mut a = engine().await;
    let mut b = engine().await;
    let mut c = engine().await;
    pair(&mut a, &mut b).await;
    pair(&mut a, &mut c).await;
    // C, B'yi A üzerinden öğrenir (takım listesi senkronu).
    let cc = c.engine.clone();
    until(25, "C üç üyeyi görür", || cc.team().is_some_and(|t| t.members.len() == 3)).await;
    let bb = b.engine.clone();
    until(25, "B üç üyeyi görür", || bb.team().is_some_and(|t| t.members.len() == 3)).await;

    // Sohbet: B yazar, A ve C alır (çevrim dışı teslim dahil takım alanı üzerinden).
    b.engine.send_chat("herkese selam").await.unwrap();
    let aa = a.engine.clone();
    until(25, "A sohbeti alır", || aa.chat(10).iter().any(|m| m.text == "herkese selam" && !m.mine)).await;
    until(25, "C sohbeti alır", || cc.chat(10).iter().any(|m| m.text == "herkese selam")).await;

    // Klasör: C paylaşır, B katılır (A katılmaz) — dosya B'ye gelir.
    let (_tc, dc) = folder_dir();
    std::fs::write(dc.join("c.txt"), "c'den").unwrap();
    let id = c.engine.add_folder(dc.clone(), true, None).await.unwrap();
    until(25, "B klasörü görür", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    until(30, "dosya B'ye", || std::fs::read_to_string(db.join("c.txt")).ok().as_deref() == Some("c'den")).await;

    // Üye çıkarma: A, C'yi çıkarır; B'nin listesinde C kalmaz.
    let c_id = c.engine.team().unwrap().members.iter().find(|m| m.me).unwrap().id.clone();
    a.engine.remove_member(&c_id).await.unwrap();
    until(25, "B'de C çıkarıldı", || bb.team().is_some_and(|t| t.members.iter().all(|m| m.id != c_id))).await;
    let _ = (&mut a.rx, &mut c.rx);
}

#[tokio::test]
async fn invite_closes_after_use_and_new_invite_replaces_old() {
    let mut a = engine().await;
    let b = engine().await;
    let first = a.engine.create_invite().await.unwrap();
    let second = a.engine.create_invite().await.unwrap();
    assert_ne!(first.ticket, second.ticket);
    wait_for(&mut a.rx, 5, |ev| matches!(ev, EngineEvent::InviteClosed { reason } if reason == "cancelled") || true).await;
    assert!(b.engine.join(&first.ticket).await.is_err(), "eski kod geçersiz olmalı");
    b.engine.join(&second.ticket).await.unwrap();
    wait_for(&mut a.rx, 10, |ev| matches!(ev, EngineEvent::InviteClosed { reason } if reason == "used")).await;
}

#[tokio::test]
async fn manual_mode_neither_sends_nor_receives_until_sync() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("x.txt"), "1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takımda", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    until(20, "ilk senkron", || db.join("x.txt").exists()).await;
    // B otomatik senkronu kapatır; A'nın değişikliği B'ye kendiliğinden gelmez.
    b.engine.set_auto_sync(id, false).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(da.join("x.txt"), "2").unwrap();
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(std::fs::read_to_string(db.join("x.txt")).unwrap(), "1", "elle modda değişiklik kendiliğinden gelmemeli");
    // B "Senkronla"ya basınca gelir.
    b.engine.sync_now(id).await;
    until(20, "elle senkron", || std::fs::read_to_string(db.join("x.txt")).ok().as_deref() == Some("2")).await;
}

#[tokio::test]
async fn file_diff_returns_before_and_after() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), "eski").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("a.txt"), "yeni").unwrap();
    let start = std::time::Instant::now();
    while e.engine.history(id, 10).await.unwrap().len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let h = e.engine.history(id, 10).await.unwrap();
    let (before, after) = e.engine.file_diff(id, h[0].id, std::path::Path::new("a.txt")).await.unwrap();
    assert_eq!(before.as_deref(), Some(&b"eski"[..]));
    assert_eq!(after.as_deref(), Some(&b"yeni"[..]));
    assert_eq!(e.engine.folder_root(id).unwrap(), dir);
}

#[tokio::test]
async fn restore_deleted_file_from_deleting_commit() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), "icerik").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::remove_file(dir.join("a.txt")).unwrap();
    let start = std::time::Instant::now();
    while e.engine.history(id, 10).await.unwrap().len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let del = e.engine.history(id, 10).await.unwrap()[0].id;
    // Silme commit'i seçildiğinde dosya, silinmeden önceki hâliyle geri gelmeli.
    e.engine.restore(id, del, Some("a.txt".into())).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "icerik");
}

#[tokio::test]
async fn readd_removed_folder_starts_fresh() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.remove_folder(id).await.unwrap();
    let (_t2, empty) = folder_dir();
    e.engine.add_folder(empty.clone(), false, Some(id)).await.unwrap();
    // Eski depo yeniden kullanılsaydı "her şeyi sil" commit'i oluşurdu.
    assert_eq!(e.engine.history(id, 10).await.unwrap().len(), 0);
}

#[tokio::test]
async fn voice_channel_carries_frames_between_members() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let mut rx_b = b.engine.voice_join().await.unwrap();
    let _rx_a = a.engine.voice_join().await.unwrap();
    // İki taraf da birbirini kanalda görür.
    let (aa, bb) = (a.engine.clone(), b.engine.clone());
    until(20, "A, B'yi kanalda görür", || aa.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.in_voice))).await;
    until(20, "B, A'yı kanalda görür", || bb.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.in_voice))).await;
    // A'nın gönderdiği ses paketleri B'ye ulaşır.
    let a_id = a.engine.team().unwrap().members.iter().find(|m| m.me).unwrap().id.clone();
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            a.engine.voice_send(b"opus-paketi");
            if let Ok(Some(f)) = tokio::time::timeout(Duration::from_millis(100), rx_b.recv()).await {
                return f;
            }
        }
    })
    .await
    .expect("ses paketi gelmedi");
    assert_eq!(got.data, b"opus-paketi");
    assert_eq!(got.peer, a_id);
    // Teşhis sayaçları: A gönderdi, B aldı.
    let sa = a.engine.voice_stats();
    assert!(sa.iter().any(|s| s.connected && s.sent > 0 && s.max_datagram.is_some()), "{sa:?}");
    assert!(b.engine.voice_stats().iter().any(|s| s.received > 0));
    // İki taraf da ses bağlantısının kurulduğunu görür (arayüzde "bağlanıyor" yazmasın).
    until(20, "A'da ses bağlantısı", || aa.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.voice_connected))).await;
    until(20, "B'de ses bağlantısı", || bb.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.voice_connected))).await;
    // A kanaldan çıkınca B bunu görür.
    a.engine.voice_leave().await;
    until(20, "B, A'nın çıktığını görür", || bb.team().is_some_and(|t| t.members.iter().all(|m| m.me || !m.in_voice))).await;
    until(20, "B'de ses bağlantısı kapanır", || bb.team().is_some_and(|t| t.members.iter().all(|m| !m.voice_connected))).await;
}

fn random_bytes(n: usize, seed: u8) -> Vec<u8> {
    // Sıkıştırılamayan, tekrar üretilebilir veri.
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ seed as u64;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// İki tarafta aynı anda büyük dosya varken senkron kilitlenmemeli ve iki dosya da iki tarafa geçmeli.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn large_files_on_both_sides_sync() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("ilk.txt"), "x").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    until(20, "ilk dosya B'ye", || db.join("ilk.txt").exists()).await;
    a.engine.set_auto_sync(id, false).await.unwrap();
    b.engine.set_auto_sync(id, false).await.unwrap();
    let big_a = random_bytes(40 << 20, 1);
    let big_b = random_bytes(40 << 20, 2);
    std::fs::write(da.join("video_a.bin"), &big_a).unwrap();
    std::fs::write(db.join("video_b.bin"), &big_b).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    while a.rx.try_recv().is_ok() {}
    b.engine.sync_now(id).await;
    a.engine.sync_now(id).await;
    let same = |p: PathBuf, want: &[u8]| std::fs::metadata(&p).map(|m| m.len() as usize == want.len()).unwrap_or(false) && std::fs::read(&p).map(|d| d == want).unwrap_or(false);
    until(120, "B'nin büyük dosyası A'ya", || same(da.join("video_b.bin"), &big_b)).await;
    until(120, "A'nın büyük dosyası B'ye", || same(db.join("video_a.bin"), &big_a)).await;
    // Aktarım sırasında ilerleme bildirildi.
    let mut progress = false;
    while let Ok(ev) = a.rx.try_recv() {
        if let EngineEvent::Progress { transfer, .. } = ev {
            progress |= transfer.to_send > 0 || transfer.received > 0;
        }
    }
    assert!(progress, "ilerleme olayı gelmedi");
}

/// Paylaşan klasörü bu bilgisayarda bırakıp herkes için paylaşımı kapatabilir; liste iki tarafta da temizlenir.
#[tokio::test]
async fn sharer_can_unshare_folder_for_everyone() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("x.txt"), "1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    let bb = b.engine.clone();
    until(20, "B klasörü görür", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let t = a.engine.team().unwrap();
    let f = t.folders.iter().find(|f| f.id == id).unwrap();
    assert!(f.mine && f.joined);
    // B paylaşımı kapatamaz.
    assert!(b.engine.unshare_folder(id).await.is_err());
    a.engine.remove_folder(id).await.unwrap();
    // Senkronu durdurunca listede "katılabilirsin" olarak kalır (başkası katılmış olabilir).
    assert!(a.engine.team().unwrap().folders.iter().any(|f| f.id == id && !f.joined));
    a.engine.unshare_folder(id).await.unwrap();
    assert!(a.engine.team().unwrap().folders.iter().all(|f| f.id != id));
    until(20, "B'de de kalkar", || bb.team().is_some_and(|t| t.folders.iter().all(|f| f.id != id))).await;
    assert_eq!(std::fs::read_to_string(da.join("x.txt")).unwrap(), "1", "dosyalar yerinde kalır");
}

/// Dolu bir klasör seçilince içine klasör adıyla yeni bir alt klasör açılıp oraya katılınır.
#[tokio::test]
async fn join_into_non_empty_parent_creates_subfolder() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("x.txt"), "1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    let bb = b.engine.clone();
    until(20, "B klasörü görür", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let parent = tempfile::tempdir().unwrap();
    std::fs::write(parent.path().join("baska.txt"), "dokunma").unwrap();
    let got = b.engine.join_shared(id, parent.path().to_path_buf()).await.unwrap();
    assert_eq!(got, parent.path().join("proje"));
    until(20, "dosya gelir", || got.join("x.txt").exists()).await;
    assert_eq!(std::fs::read_to_string(parent.path().join("baska.txt")).unwrap(), "dokunma");
    // Boş klasör seçilirse doğrudan oraya.
    let empty = tempfile::tempdir().unwrap();
    let (_tc, dc) = folder_dir();
    std::fs::write(dc.join("y.txt"), "1").unwrap();
    let id2 = a.engine.add_folder(dc.clone(), true, None).await.unwrap();
    until(20, "ikinci klasör", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id2))).await;
    assert_eq!(b.engine.join_shared(id2, empty.path().to_path_buf()).await.unwrap(), empty.path());
}

/// Hariç tutmadan çıkarılan dosya (kural silinince) kendiliğinden kaydedilir; browse nedenini gösterir.
#[tokio::test]
async fn unignoring_a_file_commits_it() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join(".rustsyncignore"), "*.log\n").unwrap();
    std::fs::write(dir.join("a.log"), "x").unwrap();
    std::fs::write(dir.join("b.txt"), "y").unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    let list = e.engine.browse(id, std::path::Path::new("")).unwrap();
    let log = list.iter().find(|x| x.name == "a.log").unwrap();
    assert!(log.ignored && log.rule.as_deref() == Some("*.log") && !log.default_rule);
    assert!(!list.iter().find(|x| x.name == "b.txt").unwrap().ignored);
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join(".rustsyncignore"), "").unwrap();
    let start = std::time::Instant::now();
    loop {
        let h = e.engine.history(id, 10).await.unwrap();
        if h.iter().any(|c| c.changed.iter().any(|f| f.path == std::path::Path::new("a.log"))) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "a.log kaydedilmedi");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Roller, ekip ayarları ve sohbet eki iki motor arasında.
#[tokio::test]
async fn roles_settings_and_attachments() {
    use rustsync_core::team::{Role, TeamSettings};
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let ta = a.engine.team().unwrap();
    assert_eq!(ta.my_role, Role::Owner);
    assert!(ta.can_manage);
    let tb = b.engine.team().unwrap();
    assert_eq!(tb.my_role, Role::Member);
    let b_id = tb.members.iter().find(|m| m.me).unwrap().id.clone();
    let a_id = ta.members.iter().find(|m| m.me).unwrap().id.clone();
    // Üye ayar değiştiremez, sahibi çıkaramaz.
    assert!(b.engine.set_team_settings(TeamSettings { keep_versions: Some(5), members_can_invite: true }).await.is_err());
    assert!(b.engine.remove_member(&a_id).await.is_err());
    assert!(a.engine.set_team_settings(TeamSettings { keep_versions: Some(1), members_can_invite: true }).await.is_err(), "en az 3");
    a.engine.set_team_settings(TeamSettings { keep_versions: Some(10), members_can_invite: false }).await.unwrap();
    let bb = b.engine.clone();
    until(20, "B ayarı görür", || bb.team().is_some_and(|t| t.settings.keep_versions == Some(10) && !t.can_invite)).await;
    assert!(b.engine.create_invite().await.is_err(), "üyeler davet edemez");
    a.engine.set_role(&b_id, Role::Admin).await.unwrap();
    until(20, "B yönetici olur", || bb.team().is_some_and(|t| t.my_role == Role::Admin && t.can_invite)).await;
    // Ek: B gönderir, A okur.
    let sent = b.engine.send_chat_attachment("bak", "not.txt", "text/plain", "file", None, b"merhaba").await.unwrap();
    let path = sent.attachment.as_ref().unwrap().path.clone();
    let aa = a.engine.clone();
    until(20, "A eki görür", || aa.read_attachment(&path).is_ok_and(|d| d == b"merhaba")).await;
    assert!(a.engine.chat(50).iter().any(|m| m.attachment.as_ref().is_some_and(|x| x.name == "not.txt")));
    assert!(a.engine.read_attachment("../settings.json").is_err());
}

fn commit_count(data: &std::path::Path, id: uuid::Uuid) -> usize {
    let repo = git2::Repository::open_bare(data.join("repos").join(format!("{id}.git"))).unwrap();
    let Ok(head) = repo.head() else { return 0 };
    let mut w = repo.revwalk().unwrap();
    w.push(head.target().unwrap()).unwrap();
    w.count()
}

#[tokio::test]
async fn shutdown_stops_tasks_and_frees_dir() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.set_debounce(id, 1, 3).await.unwrap();
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    e.engine.sync_now(id).await;
    let start = std::time::Instant::now();
    while e.engine.history(id, 10).await.unwrap().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10), "ilk commit oluşmadı");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let before = commit_count(e._data.path(), id);

    e.engine.shutdown().await;
    // Kapandıktan sonra ne izleyici ne elle tetikleme yeni sürüm yazmalı.
    std::fs::write(dir.join("b.txt"), "2").unwrap();
    e.engine.sync_now(id).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(commit_count(e._data.path(), id), before, "kapanan motor yazmaya devam etti");

    // Aynı veri klasörü yeni bir motorla açılabilir ve klasör yerinde.
    let (e2, _rx2) = Engine::start(e._data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    assert!(e2.settings().folders.iter().any(|f| f.id == id));
    e2.shutdown().await;
}

#[tokio::test]
async fn closed_engine_refuses_new_folders() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    e.engine.shutdown().await;
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    assert!(e.engine.add_folder(dir.clone(), true, None).await.is_err(), "kapanmış motor klasör açmamalı");
    assert!(!e._data.path().join("repos").exists() || std::fs::read_dir(e._data.path().join("repos")).unwrap().next().is_none());
}

/// Windows'ta açık depo taşınamaz; kaldırma yine de klasörü listeden çıkarmalı,
/// depo bir sonraki açılışta kenara alınmalı.
#[tokio::test]
async fn remove_folder_survives_unmovable_repo() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    let repos = e._data.path().join("repos");
    // Kenara alma hedefini önceden doldurarak taşımayı başarısız kıl.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    for t in now.saturating_sub(1)..now + 10 {
        let d = repos.join(format!("kaldirildi-{id}-{t}.git"));
        std::fs::create_dir_all(d.join("dolu")).unwrap();
    }
    e.engine.remove_folder(id).await.unwrap();
    assert!(!e.engine.settings().folders.iter().any(|f| f.id == id), "klasör listede kaldı");
    e.engine.shutdown().await;
    for t in now.saturating_sub(1)..now + 10 {
        std::fs::remove_dir_all(repos.join(format!("kaldirildi-{id}-{t}.git"))).unwrap();
    }
    // Yeniden açılışta artık depo kenara alınır ve klasör geri gelmez.
    let (e2, _rx) = Engine::start(e._data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    assert!(!e2.settings().folders.iter().any(|f| f.id == id));
    assert!(!repos.join(format!("{id}.git")).exists(), "artık depo kenara alınmadı");
    e2.shutdown().await;
}

#[tokio::test]
async fn folder_size_counts_synced_files_and_history() {
    let e = engine().await;
    let (_t, dir) = folder_dir();
    std::fs::write(dir.join("a.txt"), vec![b'a'; 1000]).unwrap();
    std::fs::create_dir_all(dir.join("alt")).unwrap();
    std::fs::write(dir.join("alt/b.txt"), vec![b'b'; 500]).unwrap();
    std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
    std::fs::write(dir.join("node_modules/x/c.js"), vec![b'c'; 9000]).unwrap();
    let id = e.engine.add_folder(dir.clone(), true, None).await.unwrap();
    e.engine.sync_now(id).await;
    let start = std::time::Instant::now();
    while e.engine.history(id, 10).await.unwrap().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let s = e.engine.folder_size(id).await.unwrap();
    assert_eq!(s.files, 2, "hariç tutulan node_modules sayılmamalı");
    assert_eq!(s.files_bytes, 1500);
    assert!(s.history_bytes > 0);
    e.engine.shutdown().await;
}

fn readonly(p: &std::path::Path) -> bool {
    std::fs::metadata(p).map(|m| m.permissions().readonly()).unwrap_or(false)
}

#[tokio::test]
async fn file_lock_makes_others_readonly_and_still_syncs() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("kod.txt"), "v1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    until(20, "dosya B'ye", || std::fs::read_to_string(db.join("kod.txt")).ok().as_deref() == Some("v1")).await;

    a.engine.lock_file(id, "kod.txt").await.unwrap();
    until(20, "B'de salt okunur", || readonly(&db.join("kod.txt"))).await;
    assert!(!readonly(&da.join("kod.txt")), "kilitleyende yazılabilir kalmalı");
    assert!(b.engine.lock_file(id, "kod.txt").await.is_err(), "başkasının kilidi alınamaz");
    assert!(b.engine.unlock_file(id, "kod.txt").await.is_err(), "sıradan üye zorla açamaz");

    // Kilitleyenin değişikliği salt okunur dosyaya yine yazılır ve dosya salt okunur kalır.
    std::fs::write(da.join("kod.txt"), "v2").unwrap();
    until(20, "v2 B'ye", || std::fs::read_to_string(db.join("kod.txt")).ok().as_deref() == Some("v2")).await;
    until(10, "B'de hâlâ salt okunur", || readonly(&db.join("kod.txt"))).await;

    a.engine.unlock_file(id, "kod.txt").await.unwrap();
    until(20, "B'de yazılabilir", || !readonly(&db.join("kod.txt"))).await;
    a.engine.shutdown().await;
    b.engine.shutdown().await;
}

#[tokio::test]
async fn selective_sync_skips_excluded_and_never_deletes_for_others() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::create_dir_all(da.join("buyuk")).unwrap();
    std::fs::write(da.join("buyuk/x.bin"), "x1").unwrap();
    std::fs::write(da.join("notlar.txt"), "n1").unwrap();
    std::fs::write(da.join("tek.txt"), "t1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    until(20, "ilk senkron B'ye", || db.join("buyuk/x.bin").exists() && db.join("tek.txt").exists()).await;

    // B, "buyuk/" klasörünü ve "tek.txt" dosyasını bu bilgisayar için dışarıda bırakır.
    b.engine.set_local_exclude(id, vec!["buyuk/".into(), "tek.txt".into()]).await.unwrap();
    // Yerel kopyalar yerinde kalır; B silse bile ekipte silinmiş sayılmaz.
    std::fs::remove_file(db.join("tek.txt")).unwrap();
    std::fs::write(da.join("buyuk/yeni.bin"), "y1").unwrap();
    std::fs::write(da.join("buyuk/x.bin"), "x2").unwrap();
    std::fs::write(db.join("notlar.txt"), "n2").unwrap();
    until(20, "B'nin notu A'ya", || std::fs::read_to_string(da.join("notlar.txt")).ok().as_deref() == Some("n2")).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!db.join("buyuk/yeni.bin").exists(), "dışarıda bırakılan klasöre yeni dosya inmemeli");
    assert_eq!(std::fs::read_to_string(db.join("buyuk/x.bin")).unwrap(), "x1", "dışarıda bırakılan dosya güncellenmemeli");
    assert!(da.join("tek.txt").exists(), "B'de silinen hariç dosya A'da silinmemeli");
    assert!(da.join("buyuk/yeni.bin").exists() && da.join("buyuk/x.bin").exists());
    // Seçim ağacı ekipteki her şeyi gösterir: inmemiş dosyalar da listelenir.
    let top = b.engine.selective_tree(id, "").await.unwrap();
    let dir = top.iter().find(|e| e.name == "buyuk").expect("buyuk listede");
    assert!(dir.is_dir && dir.excluded && !dir.inherited);
    assert!(top.iter().any(|e| e.name == "tek.txt" && e.excluded));
    assert!(top.iter().any(|e| e.name == "notlar.txt" && !e.excluded));
    let inner = b.engine.selective_tree(id, "buyuk").await.unwrap();
    let yeni = inner.iter().find(|e| e.name == "yeni.bin").expect("inmemiş dosya da listede");
    assert!(yeni.excluded && yeni.inherited && !yeni.on_disk && yeni.size == Some(2));

    // İşaret geri konunca ekibin son hâli iner (değiştirilmemiş yerel kopyalar güncellenir).
    b.engine.set_local_exclude(id, vec![]).await.unwrap();
    until(20, "yeni.bin B'ye", || std::fs::read_to_string(db.join("buyuk/yeni.bin")).ok().as_deref() == Some("y1")).await;
    until(20, "x.bin güncellendi", || std::fs::read_to_string(db.join("buyuk/x.bin")).ok().as_deref() == Some("x2")).await;
    until(20, "tek.txt geri geldi", || std::fs::read_to_string(db.join("tek.txt")).ok().as_deref() == Some("t1")).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(std::fs::read_to_string(da.join("buyuk/x.bin")).unwrap(), "x2", "eski yerel kopya ekibe geri gitmemeli");
    a.engine.shutdown().await;
    b.engine.shutdown().await;
}

/// Telefon "sadece seçtiklerimi indir" ile katılır: dışarıda bırakılan klasör ilk senkronda bile inmez,
/// ekipte de silinmiş sayılmaz; sonradan işaretlenince iner.
#[tokio::test]
async fn join_with_exclude_never_downloads_excluded() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::create_dir_all(da.join("videolar")).unwrap();
    std::fs::write(da.join("videolar/v.bin"), "v1").unwrap();
    std::fs::write(da.join("notlar.txt"), "n1").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    let target = b.engine.join_shared_except(id, db.join("Ortak"), vec!["videolar/".into()]).await.unwrap();
    b.engine.set_debounce(id, 1, 3).await.unwrap();
    until(20, "notlar B'ye", || target.join("notlar.txt").exists()).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!target.join("videolar").exists(), "dışarıda bırakılan klasör hiç inmemeli");
    assert_eq!(b.engine.local_exclude(id).unwrap(), vec!["videolar/".to_string()]);
    assert_eq!(std::fs::read_to_string(da.join("videolar/v.bin")).unwrap(), "v1", "A'daki dosyaya dokunulmamalı");
    // B'de yeni bir not yazılınca A'ya gider, videolar A'da kalır.
    std::fs::write(target.join("telefon.txt"), "t1").unwrap();
    until(20, "telefon notu A'ya", || da.join("telefon.txt").exists()).await;
    assert!(da.join("videolar/v.bin").exists(), "B'nin indirmemesi A'da silme sayılmamalı");
    b.engine.set_local_exclude(id, vec![]).await.unwrap();
    until(20, "videolar sonradan iner", || std::fs::read_to_string(target.join("videolar/v.bin")).ok().as_deref() == Some("v1")).await;
    a.engine.shutdown().await;
    b.engine.shutdown().await;
}

#[tokio::test]
async fn screen_share_reaches_only_watchers_and_asks_for_keyframe() {
    use rustsync_core::engine::{ScreenEvent, ScreenInfo};
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let _va = a.engine.voice_join().await.unwrap();
    let _vb = b.engine.voice_join().await.unwrap();
    let (aa, bb) = (a.engine.clone(), b.engine.clone());
    until(20, "ses bağlantısı", || bb.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.voice_connected))).await;
    let a_id = aa.team().unwrap().members.iter().find(|m| m.me).unwrap().id.clone();
    let mut ev_a = a.engine.screen_events();
    let mut ev_b = b.engine.screen_events();

    let info = ScreenInfo { width: 1280, height: 720, fps: 30, codec: "avc1.42E01F".into(), control: true };
    a.engine.screen_start(info.clone()).unwrap();
    until(20, "B, A'nın paylaştığını görür", || {
        bb.team().is_some_and(|t| t.members.iter().any(|m| m.id == a_id && m.screen.as_ref().is_some_and(|s| s.height == 720 && s.fps == 30)))
    })
    .await;
    // Kimse izlemezken kare gönderilmez (kodlayıcı da çalışmaz).
    assert!(!a.engine.screen_watched());
    a.engine.screen_send(true, 1, b"kare-0");
    assert!(tokio::time::timeout(Duration::from_millis(800), ev_b.recv()).await.is_err(), "izlemeyen kare almamalı");

    // B izlemeye başlayınca A'dan anahtar kare istenir.
    b.engine.screen_watch(Some(a_id.clone())).unwrap();
    let req = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(ScreenEvent::KeyRequest) = ev_a.recv().await {
                return;
            }
        }
    })
    .await;
    assert!(req.is_ok(), "anahtar kare istenmedi");
    assert!(a.engine.screen_watched(), "izleyen varken kodlayıcı çalışmalı");
    let big = random_bytes(300_000, 7);
    a.engine.screen_send(true, 42, &big);
    a.engine.screen_send(false, 43, b"delta");
    let mut got = Vec::new();
    while got.len() < 2 {
        match tokio::time::timeout(Duration::from_secs(20), ev_b.recv()).await.expect("kare gelmedi") {
            Some(ScreenEvent::Frame { peer, cam, key, ts, data }) => {
                assert_eq!(peer, a_id);
                assert!(!cam, "ekran karesi kamera diye gelmemeli");
                got.push((key, ts, data));
            }
            Some(_) => {}
            None => panic!("kanal kapandı"),
        }
    }
    assert_eq!(got[0], (true, 42, big));
    assert_eq!(got[1], (false, 43, b"delta".to_vec()));

    // Yayın sesi de sadece izleyene, sırasıyla gelir.
    a.engine.screen_audio_send(b"opus-0");
    a.engine.screen_audio_send(b"opus-1");
    let mut sesler = Vec::new();
    while sesler.len() < 2 {
        match tokio::time::timeout(Duration::from_secs(20), ev_b.recv()).await.expect("yayın sesi gelmedi") {
            Some(ScreenEvent::Audio { peer, seq, data }) => {
                assert_eq!(peer, a_id);
                sesler.push((seq, data));
            }
            Some(_) => {}
            None => panic!("kanal kapandı"),
        }
    }
    assert_eq!(sesler, vec![(0, b"opus-0".to_vec()), (1, b"opus-1".to_vec())]);

    // İzlemeyi bırakınca kare gelmez; paylaşım bitince B de görür.
    b.engine.screen_watch(None).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    a.engine.screen_send(true, 44, b"kare-2");
    assert!(tokio::time::timeout(Duration::from_millis(800), ev_b.recv()).await.is_err(), "bıraktıktan sonra kare gelmemeli");
    until(20, "izleyen kalmadı", || !aa.screen_watched()).await;
    a.engine.screen_stop();
    until(20, "paylaşım bitti", || bb.team().is_some_and(|t| t.members.iter().all(|m| m.screen.is_none()))).await;
}

/// Ses kanalında iki kişi; A'nın kimliğiyle beraber döner.
async fn voice_pair() -> (E, E, String, String) {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    std::mem::forget(a.engine.voice_join().await.unwrap());
    std::mem::forget(b.engine.voice_join().await.unwrap());
    let (aa, bb) = (a.engine.clone(), b.engine.clone());
    until(20, "ses bağlantısı", || bb.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.voice_connected))).await;
    until(20, "ses bağlantısı A", || aa.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.voice_connected))).await;
    let a_id = aa.team().unwrap().members.iter().find(|m| m.me).unwrap().id.clone();
    let b_id = bb.team().unwrap().members.iter().find(|m| m.me).unwrap().id.clone();
    (a, b, a_id, b_id)
}

async fn next_control(rx: &mut tokio::sync::mpsc::Receiver<rustsync_core::engine::ScreenEvent>, f: impl Fn(&rustsync_core::engine::ControlState) -> bool) {
    use rustsync_core::engine::ScreenEvent;
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match rx.recv().await {
                Some(ScreenEvent::Control(c)) if f(&c) => return,
                Some(_) => {}
                None => panic!("kanal kapandı"),
            }
        }
    })
    .await
    .expect("beklenen kontrol durumu gelmedi");
}

async fn next_input(rx: &mut tokio::sync::mpsc::Receiver<rustsync_core::engine::ScreenEvent>, ms: u64) -> Option<Vec<rustsync_core::engine::InputEvent>> {
    use rustsync_core::engine::ScreenEvent;
    tokio::time::timeout(Duration::from_millis(ms), async {
        loop {
            match rx.recv().await {
                Some(ScreenEvent::Input(v)) => return v,
                Some(_) => {}
                None => std::future::pending::<()>().await,
            }
        }
    })
    .await
    .ok()
}

#[tokio::test]
async fn remote_control_needs_permission_and_can_be_taken_back() {
    use rustsync_core::engine::{InputEvent, ScreenInfo};
    let (a, b, a_id, b_id) = voice_pair().await;
    let mut ev_a = a.engine.screen_events();
    let mut ev_b = b.engine.screen_events();
    let bb = b.engine.clone();

    // Paylaşım yokken kontrol istenemez.
    assert!(b.engine.control_request(&a_id).is_err());
    a.engine.screen_start(ScreenInfo { width: 1280, height: 720, fps: 30, codec: "avc1.42E01F".into(), control: true }).unwrap();
    until(20, "B paylaşımı görür", || bb.team().is_some_and(|t| t.members.iter().any(|m| m.id == a_id && m.screen.is_some()))).await;
    // İzlemeden de istenemez.
    assert!(b.engine.control_request(&a_id).is_err());
    b.engine.screen_watch(Some(a_id.clone())).unwrap();
    until(20, "B izliyor", || a.engine.screen_watched()).await;

    // İzin yokken girdi gitmez (B gönderemez, gönderse de A almaz).
    let mv = InputEvent::Move { x: 0.5, y: 0.5 };
    assert!(!b.engine.control_input(&[mv.clone()]));
    assert!(next_input(&mut ev_a, 600).await.is_none(), "izinsiz girdi gelmemeli");

    // İstek → A görür → A reddeder → B'nin isteği düşer.
    b.engine.control_request(&a_id).unwrap();
    next_control(&mut ev_a, |c| c.requests == vec![b_id.clone()]).await;
    a.engine.control_answer(&b_id, false).unwrap();
    next_control(&mut ev_b, |c| c.requested.is_none() && c.controlling.is_none()).await;
    assert!(a.engine.control_state().controller.is_none());
    // İstenmemiş birine izin verilemez.
    assert!(a.engine.control_answer(&b_id, true).is_err());

    // Tekrar iste → izin ver → girdiler sırayla gelir.
    b.engine.control_request(&a_id).unwrap();
    next_control(&mut ev_a, |c| c.requests == vec![b_id.clone()]).await;
    a.engine.control_answer(&b_id, true).unwrap();
    next_control(&mut ev_b, |c| c.controlling.as_deref() == Some(a_id.as_str())).await;
    assert_eq!(a.engine.control_state().controller.as_deref(), Some(b_id.as_str()));
    let mut sent = Vec::new();
    for i in 0..300u32 {
        let ev = match i % 4 {
            0 => InputEvent::Move { x: (i as f32) / 300.0, y: 0.25 },
            1 => InputEvent::Button { b: 0, down: true },
            2 => InputEvent::Button { b: 0, down: false },
            _ => InputEvent::Key { code: format!("Key{}", (b'A' + (i % 26) as u8) as char), down: true },
        };
        sent.push(ev.clone());
        assert!(b.engine.control_input(&[ev]));
    }
    let mut got = Vec::new();
    while got.len() < sent.len() {
        got.extend(next_input(&mut ev_a, 20_000).await.expect("girdi gelmedi"));
    }
    assert_eq!(got, sent, "girdiler eksiksiz ve sırayla gelmeli");

    // Geçersiz değerler ayıklanır.
    assert!(b.engine.control_input(&[InputEvent::Move { x: f32::NAN, y: 0.1 }, InputEvent::Key { code: "../x".into(), down: true }, InputEvent::Move { x: 9.0, y: -3.0 }]));
    let v = next_input(&mut ev_a, 20_000).await.expect("girdi gelmedi");
    assert_eq!(v, vec![InputEvent::Move { x: 1.0, y: 0.0 }]);

    // Telefon klavyesinden yazı: harfler olduğu gibi gelir, kontrol karakterleri ayıklanır, boş kalan düşer.
    assert!(b.engine.control_input(&[InputEvent::Text { s: "Merhaba ğüşİ 😀\n".into() }, InputEvent::Text { s: "\u{7}".into() }]));
    let v = next_input(&mut ev_a, 20_000).await.expect("yazı gelmedi");
    assert_eq!(v, vec![InputEvent::Text { s: "Merhaba ğüşİ 😀".into() }]);

    // A kontrolü geri alır: B artık gönderemez.
    a.engine.control_revoke();
    next_control(&mut ev_b, |c| c.controlling.is_none()).await;
    assert!(!b.engine.control_input(&[mv.clone()]));
    assert!(next_input(&mut ev_a, 600).await.is_none());

    // Yeniden izin → B bırakır.
    b.engine.control_request(&a_id).unwrap();
    next_control(&mut ev_a, |c| c.requests == vec![b_id.clone()]).await;
    a.engine.control_answer(&b_id, true).unwrap();
    next_control(&mut ev_b, |c| c.controlling.is_some()).await;
    b.engine.control_release();
    next_control(&mut ev_a, |c| c.controller.is_none()).await;

    // İzin → paylaşım biter → kontrol de biter.
    b.engine.control_request(&a_id).unwrap();
    next_control(&mut ev_a, |c| c.requests == vec![b_id.clone()]).await;
    a.engine.control_answer(&b_id, true).unwrap();
    next_control(&mut ev_b, |c| c.controlling.is_some()).await;
    a.engine.screen_stop();
    next_control(&mut ev_b, |c| c.controlling.is_none()).await;
    assert!(a.engine.control_state().controller.is_none());
}

#[tokio::test]
async fn camera_reaches_only_watchers() {
    use rustsync_core::engine::{ScreenEvent, ScreenInfo};
    let (a, b, a_id, _b_id) = voice_pair().await;
    let mut ev_a = a.engine.screen_events();
    let mut ev_b = b.engine.screen_events();
    let bb = b.engine.clone();
    // Saçma boyutlar reddedilir.
    assert!(a.engine.camera_start(ScreenInfo { width: 8000, height: 8000, fps: 30, codec: "vp8".into(), control: true }).is_err());
    a.engine.camera_start(ScreenInfo { width: 640, height: 360, fps: 24, codec: "vp8".into(), control: true }).unwrap();
    until(20, "B kamerayı görür", || bb.team().is_some_and(|t| t.members.iter().any(|m| m.id == a_id && m.camera.as_ref().is_some_and(|c| c.width == 640)))).await;
    assert!(!a.engine.camera_watched());
    a.engine.camera_send(true, 1, b"cam-0");
    assert!(tokio::time::timeout(Duration::from_millis(600), ev_b.recv()).await.is_err());

    b.engine.camera_watch(vec![a_id.clone()]).unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(ScreenEvent::CamKeyRequest) = ev_a.recv().await {
                return;
            }
        }
    })
    .await
    .expect("kamera anahtar karesi istenmedi");
    assert!(a.engine.camera_watched());
    // Ekran paylaşımı yokken kamera karesi ekran diye gitmesin.
    a.engine.screen_send(true, 5, b"ekran");
    a.engine.camera_send(true, 7, b"kamera-1");
    let f = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(ScreenEvent::Frame { peer, cam, key, ts, data }) = ev_b.recv().await {
                return (peer, cam, key, ts, data);
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(f, (a_id.clone(), true, true, 7, b"kamera-1".to_vec()));

    b.engine.camera_watch(vec![]).unwrap();
    until(20, "kamera izleyeni kalmadı", || !a.engine.camera_watched()).await;
    a.engine.camera_stop();
    until(20, "kamera kapandı", || bb.team().is_some_and(|t| t.members.iter().all(|m| m.camera.is_none()))).await;
}

/// Telefon uykudan dönünce çağrılan `resume`: bağlantılar tazelenir, senkron bozulmadan sürer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resume_keeps_sync_working() {
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let (_ta, da) = folder_dir();
    std::fs::write(da.join("ilk.txt"), "merhaba").unwrap();
    let id = a.engine.add_folder(da.clone(), true, None).await.unwrap();
    a.engine.set_debounce(id, 1, 3).await.unwrap();
    let bb = b.engine.clone();
    until(20, "klasör takım listesinde", || bb.team().is_some_and(|t| t.folders.iter().any(|f| f.id == id))).await;
    let (_tb, db) = folder_dir();
    b.engine.add_folder(db.clone(), false, Some(id)).await.unwrap();
    until(20, "ilk dosya B'ye", || db.join("ilk.txt").exists()).await;
    tokio::time::timeout(Duration::from_secs(10), a.engine.resume()).await.expect("resume takıldı");
    tokio::time::timeout(Duration::from_secs(10), b.engine.resume()).await.expect("resume takıldı");
    std::fs::write(da.join("sonra.txt"), "selam").unwrap();
    until(20, "resume sonrası dosya B'ye", || std::fs::read_to_string(db.join("sonra.txt")).ok().as_deref() == Some("selam")).await;
    let aa = a.engine.clone();
    until(20, "A'da üye çevrimiçi", || aa.team().is_some_and(|t| t.members.iter().any(|m| !m.me && m.online == Some(true)))).await;
}

/// Sohbete klasör (zip olarak) ve 25 MB'tan büyük, türü bilinmeyen dosya gider; karşı taraf baytı baytına alır.
#[tokio::test]
async fn chat_takes_folders_and_big_files() {
    use std::io::Read;
    let mut a = engine().await;
    let mut b = engine().await;
    pair(&mut a, &mut b).await;
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("Tasarım");
    std::fs::create_dir_all(d.join("çizimler")).unwrap();
    std::fs::write(d.join("çizimler/logo.svg"), "<svg/>").unwrap();
    std::fs::write(d.join("oku.md"), "# selam").unwrap();
    let sent = b.engine.send_chat_path("klasör", &d, None).await.unwrap();
    let att = sent.attachment.clone().unwrap();
    assert_eq!((att.name.as_str(), att.kind.as_str()), ("Tasarım.zip", "file"));
    let aa = a.engine.clone();
    let p = att.path.clone();
    until(30, "A zip'i alır", || aa.read_attachment(&p).is_ok()).await;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(a.engine.read_attachment(&p).unwrap())).unwrap();
    let mut s = String::new();
    z.by_name("çizimler/logo.svg").unwrap().read_to_string(&mut s).unwrap();
    assert_eq!(s, "<svg/>");

    // 30 MB, sıkışmayan, uzantısı tuhaf bir dosya.
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let big: Vec<u8> = (0..30 * 1024 * 1024)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 32) as u8
        })
        .collect();
    let f = t.path().join("kayıt.qqq");
    std::fs::write(&f, &big).unwrap();
    let sent = b.engine.send_chat_path("", &f, None).await.unwrap();
    let p = sent.attachment.unwrap().path;
    until(90, "A büyük eki alır", || aa.read_attachment(&p).is_ok_and(|d| d.len() == big.len())).await;
    assert!(a.engine.read_attachment(&p).unwrap() == big, "büyük ek bozuk geldi");
}

/// Telefon ekranını kontrol kabul etmeden paylaşıyor: izleyen kontrol isteyemez, istek paylaşana da
/// ulaşmaz; ses kanalından çıkınca paylaşım biter (telefondaki kodlayıcı buna bakıp duruyor).
#[tokio::test]
async fn phone_screen_share_refuses_remote_control() {
    use rustsync_core::engine::ScreenInfo;
    let (a, b, a_id, _b_id) = voice_pair().await;
    let bb = b.engine.clone();
    assert!(!a.engine.screen_sharing());
    a.engine.screen_start(ScreenInfo { width: 720, height: 1280, fps: 30, codec: "avc1.42E01F".into(), control: false }).unwrap();
    assert!(a.engine.screen_sharing());
    until(20, "B paylaşımı görür", || {
        bb.team().is_some_and(|t| t.members.iter().any(|m| m.id == a_id && m.screen.as_ref().is_some_and(|s| !s.control)))
    })
    .await;
    b.engine.screen_watch(Some(a_id.clone())).unwrap();
    until(20, "B izliyor", || a.engine.screen_watched()).await;
    assert!(b.engine.control_request(&a_id).is_err(), "telefonun ekranı kontrol edilemez");
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    assert!(a.engine.control_state().requests.is_empty());
    a.engine.screen_stop();
    assert!(!a.engine.screen_sharing());
}

/// Sormadan kontrol: paylaşan bir kişiyi listeye eklerse o kişinin isteği soru çıkmadan kabul edilir;
/// listeden çıkınca yine sorulur. Liste ayarlarda saklanır.
#[tokio::test]
async fn trusted_member_gets_control_without_prompt() {
    use rustsync_core::engine::ScreenInfo;
    let (a, b, a_id, b_id) = voice_pair().await;
    let mut ev_a = a.engine.screen_events();
    let mut ev_b = b.engine.screen_events();
    let bb = b.engine.clone();
    assert!(a.engine.set_control_trusted(&a_id, true).is_err(), "kendine verilmez");
    a.engine.set_control_trusted(&b_id, true).unwrap();
    assert_eq!(a.engine.control_trusted(), vec![b_id.clone()]);
    assert_eq!(a.engine.settings().control_trusted, vec![b_id.clone()]);

    a.engine.screen_start(ScreenInfo { width: 1280, height: 720, fps: 30, codec: "avc1.42E01F".into(), control: true }).unwrap();
    until(20, "B paylaşımı görür", || bb.team().is_some_and(|t| t.members.iter().any(|m| m.id == a_id && m.screen.is_some()))).await;
    b.engine.screen_watch(Some(a_id.clone())).unwrap();
    until(20, "B izliyor", || a.engine.screen_watched()).await;

    b.engine.control_request(&a_id).unwrap();
    next_control(&mut ev_b, |c| c.controlling.as_deref() == Some(a_id.as_str())).await;
    assert_eq!(a.engine.control_state().controller.as_deref(), Some(b_id.as_str()));
    assert!(a.engine.control_state().requests.is_empty(), "soru çıkmamalı");

    // Listeden çıkar, kontrolü geri al: artık yine sorulur.
    a.engine.set_control_trusted(&b_id, false).unwrap();
    a.engine.control_revoke();
    next_control(&mut ev_b, |c| c.controlling.is_none()).await;
    b.engine.control_request(&a_id).unwrap();
    next_control(&mut ev_a, |c| c.requests == vec![b_id.clone()]).await;
    assert!(a.engine.control_state().controller.is_none());
}

#[tokio::test]
async fn ic_ice_klasor_eklenemez() {
    let data = tempfile::tempdir().unwrap();
    let (engine, _rx) = rustsync_core::engine::Engine::start(data.path().to_path_buf(), rustsync_core::net::NetMode::LocalOnly).await.unwrap();
    let t = tempfile::tempdir().unwrap();
    let ust = t.path().join("ust");
    let alt = ust.join("alt");
    std::fs::create_dir_all(&alt).unwrap();
    std::fs::write(alt.join("a.txt"), "x").unwrap();
    engine.add_folder(ust.clone(), true, None).await.unwrap();
    let e = engine.add_folder(alt.clone(), true, None).await.unwrap_err().to_string();
    assert!(e.contains("İç içe"), "{e}");
    // Tersi de: önce alt eklenmiş olsaydı üst eklenemez.
    let t2 = tempfile::tempdir().unwrap();
    let u2 = t2.path().join("u");
    std::fs::create_dir_all(u2.join("a")).unwrap();
    engine.add_folder(u2.join("a"), true, None).await.unwrap();
    assert!(engine.add_folder(u2.clone(), true, None).await.is_err());
    // Yan yana olanlar sorun değil (adı önekle başlasa da: "u" ve "u2" gibi).
    std::fs::create_dir_all(t2.path().join("ua")).unwrap();
    engine.add_folder(t2.path().join("ua"), true, None).await.unwrap();
}
