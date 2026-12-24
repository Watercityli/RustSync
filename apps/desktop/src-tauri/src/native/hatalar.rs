//! Native tarafta olan hatalar. Hata listesinin asıl yeri web arayüzü (localStorage); canlı pencere
//! açılınca burada biriken hataları alıp kendi listesine ekliyor. Arada uygulama kapanırsa kaybolmasın
//! diye dosyaya da yazıyoruz.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Hata {
    pub at: i64,
    pub source: String,
    pub message: String,
}

const EN_COK: usize = 200;
static LISTE: Mutex<Option<Vec<Hata>>> = Mutex::new(None);

fn dosya() -> std::path::PathBuf {
    crate::rename::data_dir().join("native-hatalar.json")
}

fn ile<R>(f: impl FnOnce(&mut Vec<Hata>) -> R) -> R {
    let mut g = LISTE.lock().unwrap();
    let l = g.get_or_insert_with(|| std::fs::read(dosya()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    f(l)
}

fn yaz(l: &[Hata]) {
    if let Ok(b) = serde_json::to_vec(l) {
        let _ = std::fs::write(dosya(), b);
    }
}

/// Hata ekler. `source`: "uygulama" ya da "senkron" (web tarafındaki türlerle aynı).
pub fn ekle(source: &str, message: &str) {
    ekle_zamanla(source, message, chrono::Utc::now().timestamp_millis());
}

/// Zamanı belli bir hata (ör. önceki açılışta olan çökme: listeye bu açılışta giriyor ama zamanı o anki).
pub fn ekle_zamanla(source: &str, message: &str, at: i64) {
    ile(|l| {
        l.push(Hata { at, source: source.into(), message: message.into() });
        let fazla = l.len().saturating_sub(EN_COK);
        l.drain(..fazla);
        yaz(l);
    });
}

/// Çökme anında: liste o an tutuluyorsa beklemiyoruz (aynı iş parçacığı tutuyorsa kilitlenirdi), `false` dönüyoruz.
pub fn ekle_dene(source: &str, message: &str) -> bool {
    let Ok(mut g) = LISTE.try_lock() else { return false };
    let l = g.get_or_insert_with(|| std::fs::read(dosya()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    l.push(Hata { at: chrono::Utc::now().timestamp_millis(), source: source.into(), message: message.into() });
    let fazla = l.len().saturating_sub(EN_COK);
    l.drain(..fazla);
    yaz(l);
    true
}

pub fn sayi() -> usize {
    ile(|l| l.len())
}

/// Canlı pencere biriken hataları alır; native taraftaki liste boşalır.
pub fn hepsi() -> Vec<Hata> {
    ile(|l| {
        let al = std::mem::take(l);
        let _ = std::fs::remove_file(dosya());
        al
    })
}
