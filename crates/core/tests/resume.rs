//! Kaldığı yerden devam eden aktarım: bağlantı yarıda kopunca alınan kısım tekrar gönderilmemeli.
mod common;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use common::*;
use rustsync_core::protocol::{ProgressFn, Transfer, PACK_CHUNK};
use rustsync_core::session::{run_session_with, SessionOutcome, Side};
use rustsync_core::writer::SelfWrites;
use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};

const NA: [u8; 32] = [1; 32];
const NB: [u8; 32] = [2; 32];

/// `left` bayt okuduktan sonra bağlantı kopmuş gibi davranan akış.
struct Cut {
    inner: DuplexStream,
    left: usize,
}

impl AsyncRead for Cut {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        if self.left == 0 {
            return Poll::Ready(Err(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "koptu")));
        }
        let n = self.left.min(buf.remaining());
        let mut tmp = vec![0u8; n];
        let mut rb = ReadBuf::new(&mut tmp);
        match Pin::new(&mut self.inner).poll_read(cx, &mut rb) {
            Poll::Ready(Ok(())) => {
                let got = rb.filled().len();
                buf.put_slice(rb.filled());
                self.left -= got;
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

impl AsyncWrite for Cut {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, b: &[u8]) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, b)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

fn noise(n: usize) -> Vec<u8> {
    // Sıkıştırılamayan veri: pack küçülmesin, birkaç parçaya bölünsün.
    let mut x: u64 = 0x9E3779B97F4A7C15;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

fn side<'a>(fx: &'a mut Fx, node: [u8; 32], wants: bool, sw: &'a SelfWrites) -> Side<'a> {
    Side { store: &mut fx.store, folder: uuid::Uuid::nil(), node, wants_sync: wants, author: "x".into(), self_writes: sw, paused_for_conflict: false, manual_paused: false, readonly_peers: Default::default(), me_readonly: false }
}

fn partials(fx: &Fx) -> Vec<u64> {
    let dir = fx.gitdir.join("rustsync-aktarim").join("gelen");
    std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.metadata().unwrap().len()).collect()).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
async fn kopan_aktarim_kaldigi_yerden_devam_eder() {
    let mut a = Fx::new();
    let mut b = Fx::new();
    let data = noise(5 * PACK_CHUNK + 1234);
    std::fs::write(a.work.join("video.bin"), &data).unwrap();
    a.commit(&["video.bin"]).unwrap();

    // 1) B'nin okuma ucu ~2,5 MB sonra kopuyor.
    {
        let (sa, sb) = tokio::io::duplex(1 << 16);
        let sb = Cut { inner: sb, left: 2 * PACK_CHUNK + PACK_CHUNK / 2 };
        let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
        let (ra, rb) = tokio::join!(
            run_session_with(side(&mut a, NA, true, &swa), sa, None),
            run_session_with(side(&mut b, NB, false, &swb), sb, None)
        );
        assert!(rb.is_err(), "B'nin oturumu kopmalıydı");
        let _ = ra;
    }
    let part = partials(&b);
    assert_eq!(part.len(), 1, "yarım dosya saklanmalı");
    assert!(part[0] >= PACK_CHUNK as u64, "en az bir parça doğrulanmış olmalı: {part:?}");
    assert_eq!(b.store.head(), None, "yarım pack depoya girmemeli");

    // 2) Yeniden bağlanınca B ilk ilerlemeyi sıfırdan değil, elindekinden başlatmalı.
    let first: Arc<Mutex<Option<Transfer>>> = Arc::default();
    let f2 = first.clone();
    let progress: ProgressFn = Arc::new(move |t| {
        let mut g = f2.lock().unwrap();
        if g.is_none() {
            *g = Some(t);
        }
    });
    let (sa, sb) = tokio::io::duplex(1 << 16);
    let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
    let (ra, rb) = tokio::join!(
        run_session_with(side(&mut a, NA, true, &swa), sa, None),
        run_session_with(side(&mut b, NB, false, &swb), sb, Some(progress))
    );
    assert!(matches!(ra.unwrap(), SessionOutcome::Synced { .. }));
    assert!(matches!(rb.unwrap(), SessionOutcome::Synced { .. }));
    let t = first.lock().unwrap().expect("ilerleme bildirilmeli");
    assert!(t.to_receive > 5 * PACK_CHUNK as u64, "toplam bilinmeli: {t:?}");
    assert!(t.received >= PACK_CHUNK as u64, "kaldığı yerden başlamalı: {t:?}");
    assert_eq!(std::fs::read(b.work.join("video.bin")).unwrap(), data);
    assert!(partials(&b).is_empty(), "biten aktarımın yarım dosyası silinmeli");
}

#[tokio::test(flavor = "multi_thread")]
async fn bozuk_yarim_dosya_kullanilmaz() {
    let mut a = Fx::new();
    let mut b = Fx::new();
    let data = noise(3 * PACK_CHUNK);
    std::fs::write(a.work.join("x.bin"), &data).unwrap();
    a.commit(&["x.bin"]).unwrap();
    {
        let (sa, sb) = tokio::io::duplex(1 << 16);
        let sb = Cut { inner: sb, left: 2 * PACK_CHUNK + 100 };
        let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
        let _ = tokio::join!(
            run_session_with(side(&mut a, NA, true, &swa), sa, None),
            run_session_with(side(&mut b, NB, false, &swb), sb, None)
        );
    }
    // Yarım dosyanın ortasını boz: doğrulama bunu yakalayıp o kısmı yeniden istemeli.
    let dir = b.gitdir.join("rustsync-aktarim").join("gelen");
    let path = std::fs::read_dir(&dir).unwrap().flatten().next().unwrap().path();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[10] ^= 0xff;
    std::fs::write(&path, &bytes).unwrap();

    let (sa, sb) = tokio::io::duplex(1 << 16);
    let (swa, swb) = (SelfWrites::default(), SelfWrites::default());
    let (ra, rb) = tokio::join!(
        run_session_with(side(&mut a, NA, true, &swa), sa, None),
        run_session_with(side(&mut b, NB, false, &swb), sb, None)
    );
    ra.unwrap();
    assert!(matches!(rb.unwrap(), SessionOutcome::Synced { .. }));
    assert_eq!(std::fs::read(b.work.join("x.bin")).unwrap(), data);
}
