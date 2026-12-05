mod common;
use common::*;

#[test]
fn pack_transfers_only_missing() {
    let mut a = Fx::new();
    let b = Fx::new();
    let mut big = String::new();
    for i in 0..2000 {
        big.push_str(&format!("satir {i}\n"));
    }
    a.write("big.txt", &big);
    let base = a.commit(&["big.txt"]).unwrap();
    // B tabana sahip
    let full = a.store.build_pack(&[], base).unwrap();
    b.store.ingest_pack(&full).unwrap();
    assert!(b.store.repo().find_commit(base).is_ok());
    a.write("small.txt", "yeni");
    let tip = a.commit(&["small.txt"]).unwrap();
    let have = b.store.ancestry(base, 1000).unwrap();
    assert_eq!(have, vec![base]);
    let delta = a.store.build_pack(&have, tip).unwrap();
    assert!(delta.len() < full.len() / 2, "delta {} full {}", delta.len(), full.len());
    b.store.ingest_pack(&delta).unwrap();
    let c = b.store.repo().find_commit(tip).unwrap();
    assert_eq!(c.parent_id(0).unwrap(), base);
    assert!(b.store.file_at(tip, p("small.txt")).unwrap().is_some());
}

#[test]
fn build_pack_ignores_unknown_haves() {
    let mut a = Fx::new();
    a.write("x.txt", "1");
    let tip = a.commit(&["x.txt"]).unwrap();
    let unknown = git2::Oid::from_bytes(&[7; 20]).unwrap();
    let b = Fx::new();
    b.store.ingest_pack(&a.store.build_pack(&[unknown], tip).unwrap()).unwrap();
    assert!(b.store.repo().find_commit(tip).is_ok());
}

#[tokio::test]
async fn large_pack_streams_in_chunks() {
    use otonomsync_core::protocol::{recv_pack, send_pack, PACK_CHUNK};
    let mut a = Fx::new();
    let mut b = Fx::new();
    // Sıkıştırılamayan ~3 parça büyüklüğünde veri.
    let mut data = vec![0u8; PACK_CHUNK * 3];
    let mut x: u64 = 0x9e3779b97f4a7c15;
    for v in data.iter_mut() {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        *v = x as u8;
    }
    std::fs::write(a.work.join("buyuk.bin"), &data).unwrap();
    let tip = a.commit(&["buyuk.bin"]).unwrap();
    let (mut sa, mut sb) = tokio::io::duplex(1 << 16);
    let (sent, got) = tokio::join!(send_pack(&mut sa, &mut a.store, &[], Some(tip)), recv_pack(&mut sb, &mut b.store));
    assert!(sent.unwrap() >= 3, "parçalara bölünmeli");
    got.unwrap();
    assert_eq!(b.store.file_at(tip, p("buyuk.bin")).unwrap().unwrap(), data);
}

#[test]
fn same_pack_ingested_twice_is_fine() {
    let mut a = Fx::new();
    let b = Fx::new();
    a.write("x.txt", "1");
    let tip = a.commit(&["x.txt"]).unwrap();
    let pack = a.store.build_pack(&[], tip).unwrap();
    let tmp = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(tmp.path(), &pack).unwrap();
    b.store.ingest_pack_file(tmp.path()).unwrap();
    // libgit2 pack'i içerik özetiyle adlandırır; aynı ad zaten var olmalı.
    let packs: Vec<_> = std::fs::read_dir(b.store.repo().path().join("objects/pack")).unwrap().flatten().collect();
    let trailer = data_encoding::HEXLOWER.encode(&pack[pack.len() - 20..]);
    assert!(
        packs.iter().any(|e| e.file_name().to_string_lossy() == format!("pack-{trailer}.pack")),
        "pack adı içerik özetinden gelmeli: {:?}",
        packs.iter().map(|e| e.file_name()).collect::<Vec<_>>()
    );
    b.store.ingest_pack_file(tmp.path()).unwrap();
    assert!(b.store.repo().find_commit(tip).is_ok());
}
