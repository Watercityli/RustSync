//! Sayı, boyut, zaman ve renk biçimleri. Web arayüzündeki api.ts yardımcılarıyla aynı sonucu verir,
//! iki pencere yan yana açıkken farklı şey yazmasınlar.

use chrono::{Datelike, Local, TimeZone};

use super::ceviri::{t, tv};

pub fn simdi() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

const AYLAR_TR: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const AYLAR_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn ay(m: u32) -> &'static str {
    let i = (m.clamp(1, 12) - 1) as usize;
    if super::ceviri::ingilizce() {
        AYLAR_EN[i]
    } else {
        AYLAR_TR[i]
    }
}

/// "az önce", "5 dk önce", "dün", "15 Aralık"
pub fn once(unix: i64) -> String {
    let s = (simdi() - unix).max(0);
    if s < 10 {
        return t("az önce");
    }
    if s < 60 {
        return tv("{n} sn önce", &[("n", &s.to_string())]);
    }
    if s < 3600 {
        return tv("{n} dk önce", &[("n", &(s / 60).to_string())]);
    }
    if s < 86400 {
        return tv("{n} saat önce", &[("n", &(s / 3600).to_string())]);
    }
    let Some(d) = Local.timestamp_opt(unix, 0).single() else { return String::new() };
    let bugun = Local::now();
    let dun = bugun - chrono::Duration::days(1);
    if d.date_naive() == dun.date_naive() {
        return t("dün");
    }
    tarih(unix, d.year() != bugun.year())
}

/// "15 Aralık" ya da "15 Aralık 2025"
pub fn tarih(unix: i64, yil: bool) -> String {
    let Some(d) = Local.timestamp_opt(unix, 0).single() else { return String::new() };
    if yil {
        format!("{} {} {}", d.day(), ay(d.month()), d.year())
    } else {
        format!("{} {}", d.day(), ay(d.month()))
    }
}

/// "14:05"
pub fn saat(unix: i64) -> String {
    Local.timestamp_opt(unix, 0).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default()
}

/// Gün başlığı: "Bugün", "Dün", "15 Aralık"
pub fn gun(unix: i64) -> String {
    let Some(d) = Local.timestamp_opt(unix, 0).single() else { return String::new() };
    let bugun = Local::now();
    if d.date_naive() == bugun.date_naive() {
        return t("Bugün");
    }
    if d.date_naive() == (bugun - chrono::Duration::days(1)).date_naive() {
        return t("Dün");
    }
    tarih(unix, d.year() != bugun.year())
}

/// Yarın sabah 08:00'e kaç saniye var (en az bir dakika).
pub fn yarin_sabaha() -> u64 {
    let simdi = Local::now();
    let yarin = (simdi + chrono::Duration::days(1)).date_naive().and_hms_opt(8, 0, 0);
    let hedef = yarin.and_then(|d| Local.from_local_datetime(&d).earliest());
    hedef.map(|h| (h - simdi).num_seconds().max(60) as u64).unwrap_or(16 * 3600)
}

pub fn ayni_gun(a: i64, b: i64) -> bool {
    match (Local.timestamp_opt(a, 0).single(), Local.timestamp_opt(b, 0).single()) {
        (Some(x), Some(y)) => x.date_naive() == y.date_naive(),
        _ => false,
    }
}

/// 1536 → "1.5 KB"; tam çıkanda ".0" yazmaz
pub fn boyut(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let u = ["KB", "MB", "GB", "TB"];
    let mut x = n as f64;
    let mut i = 0usize;
    loop {
        x /= 1024.0;
        if x < 1023.5 || i == u.len() - 1 {
            break;
        }
        i += 1;
    }
    let ondalik = x < 10.0 && (x * 10.0).round() as i64 % 10 != 0;
    if ondalik {
        format!("{:.1} {}", x, u[i])
    } else {
        format!("{:.0} {}", x, u[i])
    }
}

/// 12345 → "12.345" (Türkçe) / "12,345" (İngilizce)
pub fn sayi(n: u64) -> String {
    let s = n.to_string();
    let ayrac = if super::ceviri::ingilizce() { ',' } else { '.' };
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(ayrac);
        }
        out.push(c);
    }
    out
}

/// Ada göre sabit renk (api.ts hueDeg ile aynı hesap; JS'teki gibi UTF-16 birimleri üzerinden)
pub fn renk_acisi(id: &str) -> u32 {
    let mut h: u32 = 0;
    for c in id.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as u32);
    }
    let d = h % 360;
    if (40..80).contains(&d) {
        d + 120
    } else {
        d
    }
}

/// hsl(açı 65% 62%) → rgb
pub fn renk(id: &str) -> (u8, u8, u8) {
    hsl(renk_acisi(id) as f32, 0.65, 0.62)
}

fn hsl(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (f(r), f(g), f(b))
}

/// "Eren Gün" → "EG"
pub fn bas_harfler(ad: &str) -> String {
    let parts: Vec<&str> = ad.split(|c: char| c.is_whitespace() || c == '-' || c == '_' || c == '.').filter(|p| !p.is_empty()).collect();
    let mut out = String::new();
    if let Some(c) = parts.first().and_then(|p| p.chars().next()) {
        out.extend(c.to_uppercase());
    } else {
        out.push('?');
    }
    if let Some(c) = parts.get(1).and_then(|p| p.chars().next()) {
        out.extend(c.to_uppercase());
    }
    out
}

/// Yolun son parçası
pub fn son_parca(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boyutlar() {
        assert_eq!(boyut(512), "512 B");
        assert_eq!(boyut(2048), "2 KB");
        assert_eq!(boyut(1536), "1.5 KB");
        assert_eq!(boyut(1024 * 1024 - 100), "1 MB");
        assert_eq!(boyut(5 * 1024 * 1024 * 1024), "5 GB");
    }
    #[test]
    fn harfler_ve_sayi() {
        assert_eq!(bas_harfler("eren gün"), "EG");
        assert_eq!(bas_harfler("toprak"), "T");
        assert_eq!(bas_harfler(""), "?");
        assert_eq!(son_parca("a/b/c.txt"), "c.txt");
        assert_eq!(son_parca("C:\\x\\y"), "y");
        // JS: hueDeg("ab") = (97*31+98)%360 = 3105%360 = 225
        assert_eq!(renk_acisi("ab"), 225);
    }
}
