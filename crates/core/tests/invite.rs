//! Kısa davet kodu (RSxxx-xxxxx-xxxxx-xxxxx-xxxxx): biçim, tek kullanım, yanlış kod sınırı, süre.

use std::time::Duration;

use rustsync_core::net::{format_short_code, new_short_code, normalize_short_code, Net, NetMode, SHORT_ALPHABET, SHORT_LEN, MAX_PAIR_FAILURES};

async fn net(seed: u8) -> Net {
    Net::start([seed; 32], NetMode::LocalOnly).await.unwrap()
}

#[test]
fn code_format_is_five_boxes_starting_with_rs() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..2000 {
        let c = new_short_code();
        assert_eq!(c.len(), SHORT_LEN);
        assert!(c.starts_with("RS"));
        assert!(c.bytes().all(|b| SHORT_ALPHABET.contains(&b)), "{c}");
        let f = format_short_code(&c);
        let boxes: Vec<&str> = f.split('-').collect();
        assert_eq!(boxes.len(), 5, "{f}");
        assert!(boxes.iter().all(|b| b.len() == 5));
        assert!(seen.insert(c), "kod tekrar etti");
    }
    // Karışan harfler ve boşluk/küçük harf düzeltilir.
    let c = new_short_code();
    let messy = format_short_code(&c).to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
    assert_eq!(normalize_short_code(&messy).as_deref(), Some(c.as_str()));
    // Yanlış uzunluk ya da önek kısa kod sayılmaz.
    assert!(normalize_short_code("RS123").is_none());
    assert!(normalize_short_code(&c.replacen("RS", "XS", 1)).is_none());
    assert!(normalize_short_code("OS1-AAAAA-BBBBB").is_none());
}

#[tokio::test]
async fn short_code_pairs_once_and_gives_real_address() {
    let (a, b, c) = (net(41).await, net(42).await, net(43).await);
    let code = new_short_code();
    let gate = a.open_short_gate(&code).await.unwrap();
    let shown = format_short_code(&code);
    let (pa, pb) = tokio::join!(a.pair_accept_short(gate, &code, "A-pc", None), b.pair_join_team(&shown, "B-pc"));
    let (pa, (pb, _)) = (pa.unwrap(), pb.unwrap());
    // İki taraf da birbirinin ASIL kimliğini öğrenir (geçici kapınınkini değil).
    assert_eq!(pa.node_id, b.node_id());
    assert_eq!(pb.node_id, a.node_id());
    assert_eq!(pb.name, "A-pc");
    // Kod bir kez kullanıldı: kapı kapandı, ikinci kişi aynı kodla giremez.
    let r = tokio::time::timeout(Duration::from_secs(60), c.pair_join_team(&shown, "C-pc")).await;
    assert!(matches!(r, Ok(Err(_))), "kullanılmış kodla katılınmamalı");
}

#[tokio::test]
async fn wrong_secret_is_rejected_and_gate_closes_after_limit() {
    let a = net(51).await;
    let code = new_short_code();
    let gate = a.open_short_gate(&code).await.unwrap();
    let acc = tokio::spawn({
        let a = a.clone();
        let code = code.clone();
        async move { a.pair_accept_short(gate, &code, "A", None).await }
    });
    // Kapının kimliği koddan türüyor ama sır başka türetiliyor: kimliği bilen ama kodu bilmeyen
    // biri, kodun bir harfi farklı başka bir kodla deniyor gibi davranamaz; burada sırrı yanlış
    // bir kodla gönderen saldırganı taklit ediyoruz.
    let mut tries = 0;
    for i in 0..MAX_PAIR_FAILURES {
        let atk = net(60 + i as u8).await;
        let r = atk.join_short_with_wrong_secret_for_test(&code, "kotu").await;
        assert!(r.is_err(), "yanlış sırla katılınmamalı");
        tries += 1;
    }
    let res = tokio::time::timeout(Duration::from_secs(30), acc).await.unwrap().unwrap();
    assert!(res.is_err(), "{tries} hatalı denemeden sonra kapı kapanmalı");
    // Kapı kapandıktan sonra doğru kodla bile girilemez.
    let late = net(70).await;
    assert!(late.pair_join_team(&code, "geç").await.is_err());
}

#[tokio::test]
async fn invite_expires_on_the_inviter_side() {
    let a = net(81).await;
    let b = net(82).await;
    let code = new_short_code();
    let gate = a.open_short_gate(&code).await.unwrap();
    // Süre dolunca (burada kısa tutuldu) kapı düşer.
    let r = tokio::time::timeout(Duration::from_millis(300), a.pair_accept_short(gate, &code, "A", None)).await;
    assert!(r.is_err());
    assert!(b.pair_join_team(&code, "B").await.is_err(), "süresi geçen kodla katılınmamalı");
}

#[tokio::test]
async fn old_long_tickets_still_work() {
    let (a, b) = (net(91).await, net(92).await);
    let code = rustsync_core::net::new_pairing_code();
    let ticket = a.pairing_ticket(&code);
    assert!(ticket.starts_with("OS1-"));
    let (pa, pb) = tokio::join!(a.pair_accept(&code, "A"), b.pair_join(&ticket, "B"));
    assert_eq!(pa.unwrap().node_id, b.node_id());
    assert_eq!(pb.unwrap().node_id, a.node_id());
}
