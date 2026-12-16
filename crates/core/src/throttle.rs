//! Hız sınırı: yükleme ve indirme için ayrı birer "jeton kovası".
//!
//! Mantık basit: her saniye kovaya sınır kadar bayt (jeton) dolar, gönderdiğimiz ya da
//! aldığımız her bayt bir jeton yer. Kova boşsa akış biraz bekler, dolunca devam eder.
//! Bütün senkron akışları aynı kovayı paylaşıyor; yani 3 klasör aynı anda gidiyorsa
//! toplamları sınırı geçmiyor, tek tek değil.
//!
//! Sınır 0 ise kova devre dışı, hiçbir şey beklemez (varsayılan bu).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Tek seferde kovaya birikebilecek en fazla jeton, saniyelik sınırın bu kadarı.
/// Küçük tuttuk ki kısa ölçümlerde bile hız sınıra yakın görünsün, ani patlama olmasın.
const BURST_DIV: u64 = 8;
/// Çok düşük sınırlarda bile bir paket rahat geçsin diye kovanın alt sınırı.
const MIN_BURST: f64 = 2048.0;

#[derive(Debug)]
pub struct Limiter {
    /// Bayt/sn; 0 = sınırsız.
    rate: AtomicU64,
    state: Mutex<Bucket>,
}

#[derive(Debug)]
struct Bucket {
    tokens: f64,
    last: Instant,
}

impl Default for Limiter {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Limiter {
    pub fn new(rate_bps: u64) -> Self {
        Limiter { rate: AtomicU64::new(rate_bps), state: Mutex::new(Bucket { tokens: 0.0, last: Instant::now() }) }
    }

    pub fn rate(&self) -> u64 {
        self.rate.load(Ordering::Relaxed)
    }

    /// Sınırı değiştirir; o an yolda olan aktarımlar da hemen yeni hıza geçer.
    pub fn set_rate(&self, rate_bps: u64) {
        let old = self.rate.swap(rate_bps, Ordering::Relaxed);
        if old != rate_bps {
            // Kovayı boşaltıyoruz ki eski (yüksek) hızdan kalan jetonlarla bir patlama olmasın.
            let mut b = self.state.lock().unwrap();
            b.tokens = 0.0;
            b.last = Instant::now();
        }
    }

    fn burst(rate: u64) -> f64 {
        ((rate / BURST_DIV) as f64).max(MIN_BURST)
    }

    /// Şu an en fazla kaç bayt geçebilir? Sınır yoksa `want` aynen döner.
    /// Kova boşsa ne kadar beklemek gerektiği döner. Jeton burada harcanmaz, `spend` ile harcanır.
    pub fn allowance(&self, want: usize) -> Result<usize, Duration> {
        let rate = self.rate();
        if rate == 0 || want == 0 {
            return Ok(want);
        }
        let mut b = self.state.lock().unwrap();
        let now = Instant::now();
        let dt = now.duration_since(b.last).as_secs_f64();
        b.last = now;
        b.tokens = (b.tokens + dt * rate as f64).min(Self::burst(rate));
        if b.tokens >= 1.0 {
            return Ok((b.tokens as usize).min(want).max(1));
        }
        // Borçtaysak (okumada fazla gelmiş olabilir) borç kapanana kadar bekle; en az 5 ms ki boşa dönmesin.
        let need = 1.0 - b.tokens;
        Err(Duration::from_secs_f64(need / rate as f64).max(Duration::from_millis(5)))
    }

    /// Geçen baytı kovadan düşer. Sınır yoksa bir şey yapmaz.
    pub fn spend(&self, n: usize) {
        if self.rate() == 0 || n == 0 {
            return;
        }
        let mut b = self.state.lock().unwrap();
        b.tokens -= n as f64;
    }
}

/// Yükleme ve indirme kovaları; `Net` ile bütün akışlar arasında paylaşılır.
#[derive(Debug, Default)]
pub struct Limits {
    pub up: Limiter,
    pub down: Limiter,
}

impl Limits {
    /// KB/sn cinsinden ayarlar (1 KB = 1024 bayt). 0 = sınırsız.
    pub fn set_kbps(&self, up_kbps: u32, down_kbps: u32) {
        self.up.set_rate(up_kbps as u64 * 1024);
        self.down.set_rate(down_kbps as u64 * 1024);
    }

    pub fn kbps(&self) -> (u32, u32) {
        ((self.up.rate() / 1024) as u32, (self.down.rate() / 1024) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlimited_never_waits() {
        let l = Limiter::new(0);
        for _ in 0..1000 {
            assert_eq!(l.allowance(1 << 20), Ok(1 << 20));
            l.spend(1 << 20);
        }
    }

    #[test]
    fn empty_bucket_waits_then_refills() {
        let l = Limiter::new(100 * 1024);
        // Başta kova boş: hemen 10 KB'lık bir patlama vermemeli. Burada "hata dönmeli" diye bakıyorduk ama
        // 100 KB/sn'de her 10 mikrosaniyede bir jeton doluyor; yüklü CI makinesinde new() ile bu satır
        // arasında biraz zaman geçince birkaç yüz bayt izin çıkıyor, test arada bir kırılıyordu.
        match l.allowance(10_000) {
            Err(_) => {}
            Ok(n) => assert!(n < 10_000, "boş kova hemen {n} bayt verdi"),
        }
        std::thread::sleep(Duration::from_millis(60));
        let got = l.allowance(1 << 20).unwrap();
        // 60 ms'de ~6 KB dolar ama kova en fazla 12.8 KB tutar.
        assert!(got > 3000 && got <= 100 * 1024 / 8, "{got}");
        // Bolca fazlasını harca (borç, ~640 ms'lik): makine bir an takılsa bile borç kapanmamış olsun.
        l.spend(got + 64 * 1024);
        assert!(l.allowance(1).is_err());
    }

    #[test]
    fn debt_must_be_paid_back() {
        let l = Limiter::new(10 * 1024);
        std::thread::sleep(Duration::from_millis(50));
        let _ = l.allowance(1);
        // Okumada kova izin verdiğinden fazla gelebilir; borç kapanmadan izin yok.
        l.spend(20 * 1024);
        let wait = l.allowance(1).unwrap_err();
        assert!(wait >= Duration::from_millis(1500), "{wait:?}");
    }

    #[test]
    fn changing_rate_takes_effect_and_zero_turns_it_off() {
        let l = Limits::default();
        l.set_kbps(64, 512);
        assert_eq!(l.kbps(), (64, 512));
        // Kova yeni hızla boş başlamalı. Tam "hata" beklemek yine zamanlamaya bağlıydı (64 KB/sn'de her
        // ~15 mikrosaniyede bir jeton geliyor), CI'da arada kırılıyordu; büyük bir isteğin hemen
        // tamamen verilmediğine bakmak yeterli.
        match l.up.allowance(10_000) {
            Err(_) => {}
            Ok(n) => assert!(n < 10_000, "yeni hızla boş kova hemen {n} bayt verdi"),
        }
        l.set_kbps(0, 0);
        assert_eq!(l.up.allowance(10), Ok(10));
        assert_eq!(l.down.allowance(10), Ok(10));
    }
}
