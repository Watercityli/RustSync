use std::time::{Duration, Instant};

/// 20 sn sessizlik / 2 dk tavan zamanlayıcısı. Saf mantık: zamanı dışarıdan alır.
#[derive(Debug, Clone)]
pub struct Debouncer {
    quiet: Duration,
    max_wait: Duration,
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Debouncer {
    pub fn new(quiet: Duration, max_wait: Duration) -> Self {
        Self { quiet, max_wait, first: None, last: None }
    }

    pub fn set_quiet(&mut self, quiet: Duration) {
        self.quiet = quiet;
    }

    pub fn on_change(&mut self, now: Instant) {
        if self.first.is_none() {
            self.first = Some(now);
        }
        self.last = Some(now);
    }

    pub fn deadline(&self) -> Option<Instant> {
        Some((self.last? + self.quiet).min(self.first? + self.max_wait))
    }

    pub fn poll(&mut self, now: Instant) -> bool {
        match self.deadline() {
            Some(dl) if now >= dl => {
                self.first = None;
                self.last = None;
                true
            }
            _ => false,
        }
    }

    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.deadline().map(|dl| dl.saturating_duration_since(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn d() -> Debouncer {
        Debouncer::new(Duration::from_secs(20), Duration::from_secs(120))
    }
    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn fires_after_quiet() {
        let t0 = Instant::now();
        let mut db = d();
        db.on_change(t0);
        assert!(!db.poll(t0 + s(19)));
        assert!(db.poll(t0 + s(20)));
        assert_eq!(db.deadline(), None);
    }

    #[test]
    fn resets_on_new_change() {
        let t0 = Instant::now();
        let mut db = d();
        db.on_change(t0);
        db.on_change(t0 + s(15));
        assert!(!db.poll(t0 + s(34)));
        assert!(db.poll(t0 + s(35)));
    }

    #[test]
    fn max_wait_caps() {
        let t0 = Instant::now();
        let mut db = d();
        let mut fired = None;
        for k in 0..=13u64 {
            let now = t0 + s(k * 10);
            if db.poll(now) && fired.is_none() {
                fired = Some(k * 10);
            }
            db.on_change(now);
        }
        assert_eq!(fired, Some(120));
    }

    #[test]
    fn idle_never_fires() {
        let t0 = Instant::now();
        let mut db = d();
        assert!(!db.poll(t0 + s(1000)));
        assert_eq!(db.remaining(t0), None);
    }

    #[test]
    fn remaining_counts_down() {
        let t0 = Instant::now();
        let mut db = d();
        db.on_change(t0);
        assert_eq!(db.remaining(t0 + s(5)), Some(s(15)));
    }
}
