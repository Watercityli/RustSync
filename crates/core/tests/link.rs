//! Tek seferlik bağlantıyla dosya gönderme: bütünlük, tek kullanım, süre, yanlış anahtar, yarıda kalma, üstüne yazmama.

use std::path::Path;
use std::sync::Arc;

use rand::{Rng, RngCore, SeedableRng};
use rustsync_core::link::{self, Links};
use rustsync_core::net::{Net, NetMode};

async fn pair(seed: u8) -> (Net, Arc<Links>, Net, tempfile::TempDir) {
    let a = Net::start([seed; 32], NetMode::LocalOnly).await.unwrap();
    let b = Net::start([seed.wrapping_add(100); 32], NetMode::LocalOnly).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let links = Links::new(a.clone(), data.path());
    links.spawn_accept();
    (a, links, b, data)
}

fn random_file(p: &Path, size: usize, seed: u64) -> Vec<u8> {
    let mut v = vec![0u8; size];
    rand::rngs::StdRng::seed_from_u64(seed).fill_bytes(&mut v);
    std::fs::write(p, &v).unwrap();
    v
}

fn files_in(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[tokio::test(flavor = "multi_thread")]
async fn big_file_arrives_intact_and_only_once() {
    let (_a, links, b, _d) = pair(61).await;
    let src = tempfile::tempdir().unwrap();
    let p = src.path().join("büyük video.mp4");
    let data = random_file(&p, 24 * 1024 * 1024 + 123, 1);
    let l = links.create(p.clone(), 3600).await.unwrap();
    assert!(l.ticket.starts_with("RSL1-"));
    assert_eq!(l.state, "waiting");

    // Önce bakmak bağlantıyı tüketmez.
    let peek = link::peek(&b, &l.ticket).await.unwrap();
    assert_eq!((peek.name.as_str(), peek.size), ("büyük video.mp4", data.len() as u64));

    let dst = tempfile::tempdir().unwrap();
    let last = std::sync::atomic::AtomicU64::new(0);
    let got = link::receive(&b, &l.ticket, dst.path(), |d, t| {
        assert!(d <= t);
        assert!(d >= last.swap(d, std::sync::atomic::Ordering::SeqCst), "ilerleme geri gitmemeli");
    })
    .await
    .unwrap();
    assert_eq!(got, dst.path().join("büyük video.mp4"));
    assert!(std::fs::read(&got).unwrap() == data, "içerik birebir aynı olmalı");
    // Yarım parça kalmamalı.
    assert_eq!(files_in(dst.path()), vec!["büyük video.mp4".to_string()]);

    // Gönderen "tamam"ı alınca kullanıldı sayar.
    for _ in 0..50 {
        if links.list()[0].state == "used" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(links.list()[0].state, "used");
    let again = link::receive(&b, &l.ticket, dst.path(), |_, _| {}).await;
    assert!(again.unwrap_err().to_string().contains("zaten kullanıldı"));
    assert_eq!(files_in(dst.path()).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn many_sizes_stress_no_byte_lost() {
    let (_a, links, b, _d) = pair(62).await;
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let mut rng = rand::rngs::StdRng::seed_from_u64(7);
    // Sınır değerleri ve rastgele boyutlar: 0 bayt, parça sınırları, birkaç MB.
    let mut sizes = vec![0usize, 1, 262_143, 262_144, 262_145, 1_048_576];
    sizes.extend((0..34).map(|_| rng.gen_range(0..3_000_000)));
    let mut want = Vec::new();
    let mut tickets = Vec::new();
    for (i, s) in sizes.iter().enumerate() {
        let p = src.path().join(format!("f{i}.bin"));
        want.push(random_file(&p, *s, i as u64 + 100));
        tickets.push(links.create(p, 3600).await.unwrap().ticket);
    }
    // Üçer üçer aynı anda indir.
    for chunk in tickets.chunks(3).enumerate() {
        let (ci, ts) = chunk;
        let futs = ts.iter().map(|t| link::receive(&b, t, dst.path(), |_, _| {}));
        let res = futures_join(futs.collect()).await;
        for (j, r) in res.into_iter().enumerate() {
            let i = ci * 3 + j;
            let p = r.unwrap_or_else(|e| panic!("f{i}: {e}"));
            assert!(std::fs::read(&p).unwrap() == want[i], "f{i} içeriği bozuk");
        }
    }
    assert_eq!(files_in(dst.path()).len(), sizes.len(), "fazla/eksik dosya ya da artık parça var");
    println!("link stres: {} dosya, toplam {} bayt, hepsi birebir", sizes.len(), sizes.iter().sum::<usize>());
}

async fn futures_join<T>(v: Vec<impl std::future::Future<Output = T>>) -> Vec<T> {
    let hs: Vec<_> = v.into_iter().map(|f| Box::pin(f)).collect();
    let mut out = Vec::new();
    // Hepsi aynı anda ilerlesin.
    let mut hs: Vec<_> = hs.into_iter().map(Some).collect();
    let mut res: Vec<Option<T>> = (0..hs.len()).map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut pending = false;
        for (i, h) in hs.iter_mut().enumerate() {
            if let Some(f) = h {
                match f.as_mut().poll(cx) {
                    std::task::Poll::Ready(v) => {
                        res[i] = Some(v);
                        *h = None;
                    }
                    std::task::Poll::Pending => pending = true,
                }
            }
        }
        if pending { std::task::Poll::Pending } else { std::task::Poll::Ready(()) }
    })
    .await;
    for r in res {
        out.push(r.unwrap());
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_key_is_refused_and_link_locks_after_five() {
    let (_a, links, b, _d) = pair(63).await;
    let src = tempfile::tempdir().unwrap();
    let p = src.path().join("gizli.txt");
    random_file(&p, 1000, 3);
    let l = links.create(p, 3600).await.unwrap();
    // Anahtarın ortasından bir karakteri değiştirerek sahte bağlantı üret. (Son karakter olmaz: base32'nin
    // son karakterinde kullanılmayan bitler var, o zaman bağlantı hiç çözülmez ve gönderene ulaşmaz.)
    let mut chars: Vec<char> = l.ticket.chars().collect();
    let i = chars.len() - 8;
    chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
    let fake: String = chars.into_iter().collect();
    let mut refused = 0;
    for _ in 0..5 {
        if link::peek(&b, &fake).await.is_err() {
            refused += 1;
        }
    }
    assert_eq!(refused, 5);
    let e = link::peek(&b, &l.ticket).await.unwrap_err().to_string();
    assert!(e.contains("kapandı"), "{e}");
    assert_eq!(links.list()[0].state, "locked");
    // Bozuk metin bağlantı sayılmaz.
    assert!(link::peek(&b, "RSL1-").await.is_err());
    assert!(!link::looks_like_link("merhaba"));
    assert!(link::looks_like_link(&l.ticket));
}

#[tokio::test(flavor = "multi_thread")]
async fn expired_revoked_or_changed_files_are_not_sent() {
    let (_a, links, b, _d) = pair(64).await;
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let p1 = src.path().join("a.txt");
    let p2 = src.path().join("b.txt");
    let p3 = src.path().join("c.txt");
    for p in [&p1, &p2, &p3] {
        random_file(p, 5000, 9);
    }
    let l1 = links.create(p1, 3600).await.unwrap();
    let l2 = links.create(p2, 3600).await.unwrap();
    let l3 = links.create(p3.clone(), 3600).await.unwrap();
    links.expire_for_test(&l1.id);
    links.revoke(&l2.id).unwrap();
    // Dosya bağlantıdan sonra değişirse eski özetle uyuşmaz; gönderilmemeli.
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    std::fs::write(&p3, b"degisti").unwrap();
    let e1 = link::receive(&b, &l1.ticket, dst.path(), |_, _| {}).await.unwrap_err().to_string();
    let e2 = link::receive(&b, &l2.ticket, dst.path(), |_, _| {}).await.unwrap_err().to_string();
    let e3 = link::receive(&b, &l3.ticket, dst.path(), |_, _| {}).await.unwrap_err().to_string();
    assert!(e1.contains("süresi dolmuş"), "{e1}");
    assert!(e2.contains("iptal"), "{e2}");
    assert!(e3.contains("değişmiş"), "{e3}");
    assert!(files_in(dst.path()).iter().all(|n| !n.ends_with(".txt")), "hiçbir dosya gelmemeli");
}

#[tokio::test(flavor = "multi_thread")]
async fn interrupted_download_resumes_and_bad_part_is_thrown_away() {
    let (_a, links, b, _d) = pair(65).await;
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let p = src.path().join("yarim.bin");
    let data = random_file(&p, 3_000_000, 11);
    let l = links.create(p, 3600).await.unwrap();
    let part = dst.path().join(format!(".{}.rustsync-part", l.id));

    // 1) Yarıda kalmış gibi doğru ilk 1,2 MB'ı koy: kalanı gelir, sonuç birebir.
    std::fs::write(&part, &data[..1_200_000]).unwrap();
    let first = std::sync::Mutex::new(None);
    let got = link::receive(&b, &l.ticket, dst.path(), |d, _| {
        first.lock().unwrap().get_or_insert(d);
    })
    .await
    .unwrap();
    assert_eq!(*first.lock().unwrap(), Some(1_200_000), "kaldığı yerden başlamalı");
    assert!(std::fs::read(&got).unwrap() == data);
    assert!(!part.exists());

    // 2) Parça bozuksa: özet tutmaz, dosya bırakılmaz, bağlantı yanmaz; ikinci deneme temiz gelir.
    let p2 = src.path().join("bozuk.bin");
    let data2 = random_file(&p2, 2_000_000, 12);
    let l2 = links.create(p2, 3600).await.unwrap();
    let part2 = dst.path().join(format!(".{}.rustsync-part", l2.id));
    let mut junk = data2[..500_000].to_vec();
    junk[1234] ^= 0xff;
    std::fs::write(&part2, &junk).unwrap();
    let e = link::receive(&b, &l2.ticket, dst.path(), |_, _| {}).await.unwrap_err().to_string();
    assert!(e.contains("doğrulanamadı"), "{e}");
    assert!(!part2.exists());
    assert!(!dst.path().join("bozuk.bin").exists());
    let got2 = link::receive(&b, &l2.ticket, dst.path(), |_, _| {}).await.unwrap();
    assert!(std::fs::read(&got2).unwrap() == data2);
}

#[tokio::test(flavor = "multi_thread")]
async fn never_overwrites_an_existing_file() {
    let (_a, links, b, _d) = pair(66).await;
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let p = src.path().join("rapor.pdf");
    let data = random_file(&p, 70_000, 13);
    std::fs::write(dst.path().join("rapor.pdf"), b"benim eski raporum").unwrap();
    std::fs::write(dst.path().join("rapor (2).pdf"), b"bu da eski").unwrap();
    let l = links.create(p, 3600).await.unwrap();
    let got = link::receive(&b, &l.ticket, dst.path(), |_, _| {}).await.unwrap();
    assert_eq!(got, dst.path().join("rapor (3).pdf"));
    assert!(std::fs::read(&got).unwrap() == data);
    assert_eq!(std::fs::read(dst.path().join("rapor.pdf")).unwrap(), b"benim eski raporum");
    assert_eq!(std::fs::read(dst.path().join("rapor (2).pdf")).unwrap(), b"bu da eski");
}

#[tokio::test(flavor = "multi_thread")]
async fn links_survive_restart_of_the_sender() {
    let (a, links, b, d) = pair(67).await;
    let src = tempfile::tempdir().unwrap();
    let p = src.path().join("x.bin");
    let data = random_file(&p, 10_000, 14);
    let l = links.create(p, 3600).await.unwrap();
    drop(links);
    // Uygulama yeniden açıldı: bağlantılar diskten okunur, aynı bilet çalışır.
    let links2 = Links::new(a.clone(), d.path());
    assert_eq!(links2.list().len(), 1);
    let ok = tokio::spawn({
        let links2 = links2.clone();
        async move {
            // İlk kabul döngüsü hâlâ çalışıyor olabilir; ikincisi kayıtları diskten okuduğu için ikisi de aynı sonucu verir.
            links2.spawn_accept();
        }
    });
    ok.await.unwrap();
    let dst = tempfile::tempdir().unwrap();
    let got = link::receive(&b, &l.ticket, dst.path(), |_, _| {}).await.unwrap();
    assert!(std::fs::read(&got).unwrap() == data);
}
