//! Tek dosyanın sürüm geçmişi ve geri dönüşün hiçbir şeyi kaybettirmemesi.
mod common;
use common::*;
use rustsync_core::writer::SelfWrites;

#[test]
fn dosyanin_surumleri_yeniden_eskiye() {
    let mut a = Fx::new();
    a.write("not.txt", "1");
    a.write("baska.txt", "x");
    let c1 = a.commit(&["not.txt", "baska.txt"]).unwrap();
    a.write("baska.txt", "y");
    a.commit(&["baska.txt"]).unwrap(); // not.txt değişmedi: sürüm sayılmaz
    a.write("not.txt", "22");
    let c3 = a.commit(&["not.txt"]).unwrap();
    a.rm("not.txt");
    let c4 = a.commit(&["not.txt"]).unwrap();

    let v = a.store.file_history(p("not.txt"), 50, 1000).unwrap();
    let ids: Vec<_> = v.iter().map(|x| x.id).collect();
    assert_eq!(ids, vec![c4, c3, c1]);
    assert_eq!(v.iter().map(|x| x.kind).collect::<Vec<_>>(), vec!["deleted", "modified", "added"]);
    assert_eq!(v[1].size, Some(2));
    assert!(v.iter().all(|x| x.available));
    assert_eq!(a.store.file_history(p("not.txt"), 1, 1000).unwrap().len(), 1);
}

#[test]
fn geri_donus_mevcut_hali_de_saklar() {
    let mut a = Fx::new();
    a.write("not.txt", "eski");
    let c1 = a.commit(&["not.txt"]).unwrap();
    a.write("not.txt", "yeni");
    a.commit(&["not.txt"]).unwrap();
    let sw = SelfWrites::default();
    a.store.restore_file(c1, p("not.txt"), "Eren", &sw).unwrap();
    assert_eq!(a.read("not.txt").as_deref(), Some("eski"));
    let v = a.store.file_history(p("not.txt"), 50, 1000).unwrap();
    // Geri dönüş yeni bir sürüm; "yeni" içerik hâlâ geçmişte duruyor.
    assert_eq!(v.len(), 3);
    assert_eq!(a.store.file_at(v[1].id, p("not.txt")).unwrap().as_deref(), Some(&b"yeni"[..]));
}

/// Büyük dosyanın satırları sayılmıyor (sayılırsa tamamı belleğe okunuyordu: 400 MB'lık dosyada Etkinlik
/// açılınca bellek 1 GB'a çıkıyordu). Küçük dosyanınki sayılmaya devam ediyor.
#[test]
fn buyuk_dosyada_satir_sayilmaz() {
    let mut a = Fx::new();
    let buyuk = "satır\n".repeat(1_000_000); // ~7 MB, sınırın üstünde
    a.write("buyuk.txt", &buyuk);
    a.write("kucuk.txt", "a\nb\n");
    a.commit(&["buyuk.txt", "kucuk.txt"]).unwrap();
    let h = a.store.history(10).unwrap();
    let ch = &h[0].changed;
    let b = ch.iter().find(|c| c.path == p("buyuk.txt")).unwrap();
    let k = ch.iter().find(|c| c.path == p("kucuk.txt")).unwrap();
    assert_eq!(b.additions, None);
    assert_eq!(k.additions, Some(2));
}
