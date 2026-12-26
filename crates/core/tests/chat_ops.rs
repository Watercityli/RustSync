// Sohbette düzenleme, silme, yanıt ve emoji tepkisi: kurallar her cihazda aynı sonucu vermeli,
// kimse başkası adına düzenleme/silme yapamamalı ve eski sürümün okuyabileceği biçim bozulmamalı.
use std::time::Duration;

use rustsync_core::engine::{Engine, EngineEvent};
use rustsync_core::net::NetMode;
use rustsync_core::team::{self, ChatMessage, ChatOpKind};
use tokio::sync::mpsc::Receiver;

const A: [u8; 32] = [1; 32];
const B: [u8; 32] = [2; 32];
const C: [u8; 32] = [3; 32];

fn root() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn find(msgs: &[ChatMessage], id: &str) -> ChatMessage {
    msgs.iter().find(|m| m.id == id).unwrap().clone()
}

#[test]
fn edit_only_by_author_and_latest_wins() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "ilk hali", 100).unwrap();
    team::append_chat_op(r.path(), A, &m.id, ChatOpKind::Edit { text: "ikinci".into() }, 110).unwrap();
    team::append_chat_op(r.path(), A, &m.id, ChatOpKind::Edit { text: "son hali".into() }, 120).unwrap();
    // B kendi dosyasına A'nın mesajını düzenleyen bir kayıt yazsa bile geçmez.
    team::append_chat_op(r.path(), B, &m.id, ChatOpKind::Edit { text: "sahte".into() }, 130).unwrap();
    let got = find(&team::read_chat(r.path(), 10), &m.id);
    assert_eq!(got.text, "son hali");
    assert_eq!(got.edited_at, Some(120));
    assert!(!got.deleted);
}

#[test]
fn delete_by_author_hides_text_attachment_and_reactions() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "gizli bilgi", 100).unwrap();
    team::append_chat_op(r.path(), B, &m.id, ChatOpKind::React { emoji: "👍".into(), on: true }, 105).unwrap();
    // Başkası (yönetici değil) silemez.
    team::append_chat_op(r.path(), B, &m.id, ChatOpKind::Delete, 106).unwrap();
    assert!(!find(&team::read_chat(r.path(), 10), &m.id).deleted);
    team::append_chat_op(r.path(), A, &m.id, ChatOpKind::Delete, 110).unwrap();
    // Silindikten sonra gelen düzenleme ve tepki geri getirmez.
    team::append_chat_op(r.path(), A, &m.id, ChatOpKind::Edit { text: "geri geldim".into() }, 120).unwrap();
    team::append_chat_op(r.path(), C, &m.id, ChatOpKind::React { emoji: "🎉".into(), on: true }, 121).unwrap();
    let got = find(&team::read_chat(r.path(), 10), &m.id);
    assert!(got.deleted);
    assert!(got.text.is_empty());
    assert!(got.attachment.is_none());
    assert!(got.reactions.is_empty());
    // Silinen mesaj aramada çıkmaz.
    assert!(team::search_chat(r.path(), "gizli", 10).is_empty());
}

#[test]
fn admin_can_delete_others_via_rule() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "spam", 100).unwrap();
    let mut msgs = team::read_chat_raw(r.path());
    team::append_chat_op(r.path(), C, &m.id, ChatOpKind::Delete, 110).unwrap();
    let ops = team::read_chat_ops(r.path());
    team::apply_chat_ops(&mut msgs, &ops, |n| *n == C);
    assert!(msgs[0].deleted);
}

#[test]
fn reactions_toggle_per_person_and_keep_order() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "toplantı 3'te", 100).unwrap();
    let react = |who, e: &str, on, at| {
        team::append_chat_op(r.path(), who, &m.id, ChatOpKind::React { emoji: e.into(), on }, at).unwrap();
    };
    react(B, "👍", true, 101);
    react(C, "👍", true, 102);
    react(A, "❤️", true, 103);
    react(B, "👍", true, 104); // tekrar basmak sayıyı artırmaz
    react(C, "👍", false, 105); // C geri aldı
    react(B, "😂", true, 106);
    react(B, "😂", false, 107); // tek kişi geri alınca emoji kaybolur
    let got = find(&team::read_chat(r.path(), 10), &m.id);
    assert_eq!(got.reactions.len(), 2, "{:?}", got.reactions);
    assert_eq!(got.reactions[0], ("👍".to_string(), vec![B]));
    assert_eq!(got.reactions[1], ("❤️".to_string(), vec![A]));
}

#[test]
fn emoji_is_cleaned_and_limited() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "x", 100).unwrap();
    assert!(team::append_chat_op(r.path(), B, &m.id, ChatOpKind::React { emoji: "  \n ".into(), on: true }, 101).is_err());
    let (_, op) = team::append_chat_op(r.path(), B, &m.id, ChatOpKind::React { emoji: "🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥".into(), on: true }, 102).unwrap();
    match op.kind {
        ChatOpKind::React { emoji, .. } => assert_eq!(emoji.chars().count(), team::MAX_EMOJI_CHARS),
        _ => unreachable!(),
    }
    for i in 0..30 {
        team::append_chat_op(r.path(), B, &m.id, ChatOpKind::React { emoji: format!("e{i}"), on: true }, 200 + i).unwrap();
    }
    let got = find(&team::read_chat(r.path(), 10), &m.id);
    assert_eq!(got.reactions.len(), team::MAX_REACTION_KINDS);
}

#[test]
fn reply_is_stored_and_old_readers_still_parse() {
    let r = root();
    let (_, q) = team::append_chat(r.path(), A, "soru?", 100).unwrap();
    let (_, ans) = team::append_chat_reply(r.path(), B, "cevap", None, Some(&q.id), 110).unwrap();
    assert_eq!(ans.reply_to.as_deref(), Some(q.id.as_str()));
    let got = find(&team::read_chat(r.path(), 10), &ans.id);
    assert_eq!(got.reply_to.as_deref(), Some(q.id.as_str()));
    // Dosyada sadece eski alanlar + reply_to var; hesaplanan alanlar yazılmıyor.
    let raw = std::fs::read_to_string(r.path().join(format!("chat/{}.jsonl", team::hex(&B)))).unwrap();
    assert!(raw.contains("\"reply_to\""));
    for f in ["edited_at", "deleted", "reactions"] {
        assert!(!raw.contains(f), "{f} dosyaya yazılmamalı: {raw}");
    }
    // Eski sürümün okuduğu biçim: id, at, text (+ attachment). Fazla alan sorun değil.
    #[derive(serde::Deserialize)]
    #[allow(dead_code)]
    struct Old {
        id: String,
        at: i64,
        text: String,
    }
    for line in raw.lines() {
        serde_json::from_str::<Old>(line).unwrap();
    }
    // İşlemler ayrı klasörde; eski sürüm sohbet dosyasında boş mesaj görmez.
    team::append_chat_op(r.path(), A, &q.id, ChatOpKind::Edit { text: "düzeltilmiş soru?".into() }, 120).unwrap();
    let chat_a = std::fs::read_to_string(r.path().join(format!("chat/{}.jsonl", team::hex(&A)))).unwrap();
    assert_eq!(chat_a.lines().count(), 1);
}

#[test]
fn merged_duplicate_and_broken_op_lines_are_tolerated() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "x", 100).unwrap();
    team::append_chat_op(r.path(), A, &m.id, ChatOpKind::Edit { text: "y".into() }, 110).unwrap();
    // Birleştirmede aynı satır iki kez ve bozuk bir satır gelmiş olsun.
    let p = r.path().join(format!("chatops/{}.jsonl", team::hex(&A)));
    let line = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{line}{line}{{bozuk\n")).unwrap();
    assert_eq!(team::read_chat_ops(r.path()).len(), 1);
    assert_eq!(find(&team::read_chat(r.path(), 10), &m.id).text, "y");
}

#[test]
fn ops_in_same_second_keep_their_order() {
    let r = root();
    let (_, m) = team::append_chat(r.path(), A, "x", 100).unwrap();
    // Aynı saniyede koy, kaldır, koy, kaldır: son söz geçer (rastgele kimliğe göre değil).
    for i in 0..20 {
        team::append_chat_op(r.path(), A, &m.id, ChatOpKind::React { emoji: "❤️".into(), on: i % 2 == 0 }, 110).unwrap();
    }
    assert!(find(&team::read_chat(r.path(), 10), &m.id).reactions.is_empty());
    for i in 0..9 {
        team::append_chat_op(r.path(), A, &m.id, ChatOpKind::Edit { text: format!("v{i}") }, 120).unwrap();
    }
    assert_eq!(find(&team::read_chat(r.path(), 10), &m.id).text, "v8");
}

// ---------------- İki motorla uçtan uca ----------------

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
async fn edit_delete_reply_react_across_team() {
    let mut a = engine().await;
    let mut b = engine().await;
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
    let (aa, bb) = (a.engine.clone(), b.engine.clone());
    until(15, "A, Bora'yı tanır", || aa.team().is_some_and(|t| t.members.iter().any(|m| m.name == "Bora"))).await;

    let q = b.engine.send_chat("yarın kaçta?").await.unwrap();
    until(25, "A soruyu alır", || aa.chat(20).iter().any(|m| m.id == q.id)).await;

    // A yanıtlar; B'de yanıt, alıntıyla görünür.
    let ans = a.engine.send_chat_reply("10'da", Some(&q.id)).await.unwrap();
    let reply = ans.reply.as_ref().unwrap();
    assert_eq!((reply.name.as_str(), reply.text.as_str(), reply.missing), ("Bora", "yarın kaçta?", false));
    until(25, "B yanıtı alır", || bb.chat(20).iter().any(|m| m.id == ans.id)).await;
    let on_b = bb.chat(20).into_iter().find(|m| m.id == ans.id).unwrap();
    assert_eq!(on_b.reply.unwrap().text, "yarın kaçta?");

    // A, B'nin mesajını düzenleyemez ve silemez (A ekip sahibi: silebilir, düzenleyemez).
    assert!(a.engine.edit_chat(&q.id, "değiştirdim").await.is_err());
    assert!(b.engine.delete_chat(&ans.id).await.is_err(), "üye, sahibin mesajını silemez");

    // B kendi mesajını düzenler; A'ya düzenlenmiş hali ve "değişti" olayı gelir.
    while a.rx.try_recv().is_ok() {}
    let ed = b.engine.edit_chat(&q.id, "yarın kaçta buluşuyoruz?").await.unwrap();
    assert_eq!(ed.text, "yarın kaçta buluşuyoruz?");
    assert!(ed.edited_at.is_some());
    until(25, "A düzenlemeyi görür", || aa.chat(20).iter().any(|m| m.id == q.id && m.text == "yarın kaçta buluşuyoruz?")).await;
    // Olay, diske yazılan düzenlemeden birkaç an sonra gelebilir: biraz bekle.
    let changed = tokio::time::timeout(Duration::from_secs(15), async {
        while let Some(ev) = a.rx.recv().await {
            if matches!(ev, EngineEvent::ChatChanged) {
                return true;
            }
        }
        false
    })
    .await
    .unwrap_or(false);
    assert!(changed, "A'ya ChatChanged gelmedi");
    // Alıntı da yeni yazıyı gösterir.
    assert_eq!(aa.chat(20).into_iter().find(|m| m.id == ans.id).unwrap().reply.unwrap().text, "yarın kaçta buluşuyoruz?");

    // Tepkiler: ikisi de 👍, A ayrıca ❤️.
    a.engine.react_chat(&q.id, "👍", true).await.unwrap();
    a.engine.react_chat(&q.id, "❤️", true).await.unwrap();
    let mine = b.engine.react_chat(&q.id, "👍", true).await.unwrap();
    let up = mine.reactions.iter().find(|r| r.emoji == "👍").unwrap();
    assert!(up.mine);
    until(25, "B, A'nın tepkilerini görür", || {
        bb.chat(20).iter().any(|m| m.id == q.id && m.reactions.iter().any(|r| r.emoji == "👍" && r.count == 2) && m.reactions.iter().any(|r| r.emoji == "❤️"))
    })
    .await;
    let r = bb.chat(20).into_iter().find(|m| m.id == q.id).unwrap().reactions;
    let up = r.iter().find(|x| x.emoji == "👍").unwrap();
    assert!(up.names.contains(&"Ayşe".to_string()) && up.names.contains(&"Bora".to_string()));
    a.engine.react_chat(&q.id, "❤️", false).await.unwrap();
    until(25, "B, kalpten vazgeçildiğini görür", || bb.chat(20).iter().any(|m| m.id == q.id && !m.reactions.iter().any(|r| r.emoji == "❤️"))).await;

    // B soruyu siler: iki tarafta da silindi görünür, yanıttaki alıntı "bulunamadı" olur.
    b.engine.delete_chat(&q.id).await.unwrap();
    until(25, "A silmeyi görür", || aa.chat(20).iter().any(|m| m.id == q.id && m.deleted && m.text.is_empty())).await;
    assert!(aa.chat(20).into_iter().find(|m| m.id == ans.id).unwrap().reply.unwrap().missing);
    assert!(a.engine.react_chat(&q.id, "👍", true).await.is_err(), "silinen mesaja tepki yok");
    assert!(b.engine.edit_chat(&q.id, "geri").await.is_err());

    // Sahip (A), üyenin mesajını silebilir.
    let spam = b.engine.send_chat("reklam").await.unwrap();
    until(25, "A reklamı alır", || aa.chat(20).iter().any(|m| m.id == spam.id)).await;
    a.engine.delete_chat(&spam.id).await.unwrap();
    until(25, "B, sahibin sildiğini görür", || bb.chat(20).iter().any(|m| m.id == spam.id && m.deleted)).await;
    let _ = b.rx.try_recv();
}

#[tokio::test]
async fn iki_taraf_ayni_anda_yazinca_hicbir_mesaj_kaybolmaz_sira_ayni() {
    let mut a = engine().await;
    let b = engine().await;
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
    let (aa, bb) = (a.engine.clone(), b.engine.clone());
    until(15, "iki üye", || aa.team().is_some_and(|t| t.members.len() == 2)).await;
    // İki taraf da birbirini beklemeden art arda 25'er mesaj atıyor, arada tepki de bırakıyor.
    let ya = tokio::spawn({
        let e = aa.clone();
        async move {
            for i in 0..25 {
                let m = e.send_chat(&format!("A{i}")).await.unwrap();
                if i % 5 == 0 {
                    e.react_chat(&m.id, "👍", true).await.unwrap();
                }
            }
        }
    });
    let yb = tokio::spawn({
        let e = bb.clone();
        async move {
            for i in 0..25 {
                e.send_chat(&format!("B{i}")).await.unwrap();
            }
        }
    });
    ya.await.unwrap();
    yb.await.unwrap();
    let metinler = |e: &Engine| e.chat(200).into_iter().map(|m| m.text).filter(|t| t.starts_with('A') || t.starts_with('B')).collect::<Vec<_>>();
    until(60, "iki tarafta 50 mesaj", || metinler(&aa).len() == 50 && metinler(&bb).len() == 50).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (ma, mb) = (metinler(&aa), metinler(&bb));
    assert_eq!(ma, mb, "iki tarafta sıra farklı");
    // Kendi mesajları kendi içinde sırayla.
    let a_sira: Vec<_> = ma.iter().filter(|t| t.starts_with('A')).cloned().collect();
    assert_eq!(a_sira, (0..25).map(|i| format!("A{i}")).collect::<Vec<_>>());
    let b_sira: Vec<_> = ma.iter().filter(|t| t.starts_with('B')).cloned().collect();
    assert_eq!(b_sira, (0..25).map(|i| format!("B{i}")).collect::<Vec<_>>());
    let tepki = bb.chat(200).into_iter().filter(|m| !m.reactions.is_empty()).count();
    assert_eq!(tepki, 5, "tepkiler B'ye ulaşmadı");
}
