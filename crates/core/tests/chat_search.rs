// Sohbette arama ve @anma: Türkçe harfler fark etmeden arar, "@Ad" ve "@herkes" anılan kişide işaretlenir.
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use rustsync_core::team::{fold, mentions};
use tokio::sync::mpsc::Receiver;

#[test]
fn fold_ignores_case_and_turkish_letters() {
    assert_eq!(fold("İLK Şart"), fold("ilk sart"));
    assert_eq!(fold("IŞIK"), "isik");
    assert_eq!(fold("Çöğüş"), "cogus");
    // "İ" bazen i + üst nokta olarak gelir.
    assert_eq!(fold("i\u{307}lk"), "ilk");
}

#[test]
fn mention_rules() {
    assert!(mentions("@Eren bakar mısın", "Eren"));
    assert!(mentions("selam @eren!", "Eren"));
    assert!(mentions("@Ayşe Yılmaz toplantı 3'te", "Ayşe Yılmaz"));
    assert!(mentions("@ayse yilmaz", "Ayşe Yılmaz"), "Türkçe harfsiz yazılan ad da sayılır");
    assert!(mentions("@herkes yarın izinliyim", "Eren"));
    assert!(mentions("@everyone", ""));
    assert!(!mentions("@Erencan bakar mısın", "Eren"), "başka adın başı anma değil");
    assert!(!mentions("eren@ornek.com yaz", "Eren"), "e-posta anma değil");
    assert!(!mentions("Eren bakar mısın", "Eren"), "@ olmadan anma yok");
    assert!(!mentions("@ bir şey", ""), "boş ad hiçbir şeyi anmaz");
}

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

#[tokio::test]
async fn search_and_mentions_across_team() {
    let mut a = engine().await;
    let b = engine().await;
    a.engine.set_device_name("Ayşe").unwrap();
    b.engine.set_device_name("Bora").unwrap();
    let inv = a.engine.create_invite().await.unwrap();
    b.engine.join(&inv.ticket).await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if matches!(a.rx.recv().await, Some(EngineEvent::InviteAccepted { .. })) {
                break;
            }
        }
    })
    .await
    .expect("davet kabul edilmedi");
    let aa = a.engine.clone();
    until(15, "A, Bora'yı tanır", || aa.team().is_some_and(|t| t.members.iter().any(|m| m.name == "Bora"))).await;

    b.engine.send_chat("@Ayşe sunum dosyası hazır mı?").await.unwrap();
    b.engine.send_chat("Toplantı ŞUBAT ayında").await.unwrap();
    b.engine.send_chat("@herkes cuma izinliyim").await.unwrap();
    b.engine.send_chat_attachment("", "Bütçe.xlsx", "application/octet-stream", "file", None, b"x").await.unwrap();
    until(25, "A dört mesajı alır", || aa.chat(20).len() >= 4).await;

    let chat = a.engine.chat(20);
    let by = |t: &str| chat.iter().find(|m| m.text == t).unwrap().mentions_me;
    assert!(by("@Ayşe sunum dosyası hazır mı?"));
    assert!(by("@herkes cuma izinliyim"));
    assert!(!by("Toplantı ŞUBAT ayında"));
    // Gönderen kendi mesajında kendini anmış sayılmaz.
    assert!(b.engine.chat(20).iter().all(|m| !m.mentions_me));

    // Arama: büyük/küçük ve Türkçe harf farkı yok, ek adında da arar, en yeni önce.
    let hits = a.engine.search_chat("subat", 50);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].text, "Toplantı ŞUBAT ayında");
    let hits = a.engine.search_chat("bütçe", 50);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].attachment.as_ref().is_some_and(|x| x.name == "Bütçe.xlsx"));
    let hits = a.engine.search_chat("i", 50);
    assert!(hits.len() >= 3);
    assert!(hits.windows(2).all(|w| w[0].at >= w[1].at), "en yeni önce");
    assert_eq!(a.engine.search_chat("i", 2).len(), 2, "sınır");
    assert!(a.engine.search_chat("   ", 50).is_empty());
    assert!(a.engine.search_chat("yok böyle bir şey", 50).is_empty());
}
