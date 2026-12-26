//! Arayüz dili. Metinler Türkçe yazılıyor ve anahtar olarak kullanılıyor; İngilizce karşılıklar web
//! arayüzünün sözlüklerinden derleme sırasında alınıyor (build.rs), yani iki taraf aynı çeviriyi görüyor.
//! Sözlükte olmayan metin Türkçe kalır, eksik çeviri arayüzü bozmaz.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/sozluk.rs"));

static INGILIZCE: AtomicBool = AtomicBool::new(false);
static HARITA: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

fn harita() -> &'static HashMap<&'static str, &'static str> {
    HARITA.get_or_init(|| SOZLUK.iter().copied().collect())
}

fn dil_dosyasi() -> std::path::PathBuf {
    crate::rename::data_dir().join("dil")
}

/// Açılışta bir kere: kayıtlı dil, yoksa sistem dili (Türkçe değilse İngilizce).
pub fn yukle() {
    let kayitli = std::fs::read_to_string(dil_dosyasi()).ok().map(|s| s.trim().to_string());
    let en = match kayitli.as_deref() {
        Some("en") => true,
        Some("tr") => false,
        _ => !sistem_turkce(),
    };
    INGILIZCE.store(en, Ordering::Relaxed);
}

fn sistem_turkce() -> bool {
    #[cfg(windows)]
    {
        // GetUserDefaultLocaleName yerine ortam değişkeni yetmiyor; Windows'ta dil kimliğine bakıyoruz.
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // 0x1f: Türkçe birincil dil kimliği
        (unsafe { GetUserDefaultUILanguage() } & 0x3ff) == 0x1f
    }
    #[cfg(not(windows))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).map(|v| v.to_lowercase().starts_with("tr")).unwrap_or(true)
    }
}

pub fn ingilizce() -> bool {
    INGILIZCE.load(Ordering::Relaxed)
}

pub fn kod() -> &'static str {
    if ingilizce() {
        "en"
    } else {
        "tr"
    }
}

pub fn degistir(en: bool) {
    INGILIZCE.store(en, Ordering::Relaxed);
    let _ = std::fs::create_dir_all(crate::rename::data_dir());
    let _ = std::fs::write(dil_dosyasi(), kod());
}

/// Metni seçili dile çevirir.
pub fn t(s: &str) -> String {
    if ingilizce() {
        harita().get(s).map(|x| x.to_string()).unwrap_or_else(|| s.to_string())
    } else {
        s.to_string()
    }
}

/// Sözlükte "{n} new error|{n} new errors" gibi iki biçim varsa sayıya göre birini seç (1 ise soldaki).
fn tekil_cogul(out: String, n: Option<&str>) -> String {
    match out.split_once('|') {
        Some((bir, cok)) => if n.map(str::trim) == Some("1") { bir.to_string() } else { cok.to_string() },
        None => out,
    }
}

/// `{ad}` yer tutucularını doldurarak çevirir: tv("{n} üye", &[("n", "4")])
pub fn tv(s: &str, vars: &[(&str, &str)]) -> String {
    let n = vars.iter().find(|(k, _)| *k == "n").map(|(_, v)| *v);
    let mut out = tekil_cogul(t(s), n);
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Tek yer tutuculu metin: adı ne olursa olsun ilk `{...}` doldurulur (Slint'teki Dil.t1 için).
pub fn tek(s: &str, v: &str) -> String {
    let out = tekil_cogul(t(s), Some(v));
    match (out.find('{'), out.find('}')) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &out[..a], v, &out[b + 1..]),
        _ => out,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sozluk_dolu_ve_yer_tutucular_dolar() {
        assert!(super::SOZLUK.len() > 500, "sözlük okunamadı: {}", super::SOZLUK.len());
        assert!(super::harita().contains_key("Senkron başlatıldı."));
        super::INGILIZCE.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(super::tv("{n} çakışma", &[("n", "3")]), "3 conflicts");
        assert_eq!(super::tv("{n} çakışma", &[("n", "1")]), "1 conflict");
        assert_eq!(super::tek("{n} yeni hata", "1"), "1 new error");
        assert_eq!(super::tek("{n} yeni hata", "4"), "4 new errors");
        assert_eq!(super::t("böyle bir metin yok"), "böyle bir metin yok");
        super::INGILIZCE.store(false, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(super::tv("{n} çakışma", &[("n", "3")]), "3 çakışma");
    }
}
