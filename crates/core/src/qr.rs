//! Davet kodunu QR olarak çizmek için. Telefon kamerayla okutup katılsın, 5 kutuya yazmakla uğraşmasın.
//!
//! Çıktı düz bir SVG metni: arayüz bunu olduğu gibi sayfaya koyuyor. Dışarıdan resim kütüphanesi yok,
//! kareleri kendimiz yazıyoruz; böylece hem masaüstü hem telefon aynı şeyi gösteriyor.

use qrcode::{Color, EcLevel, QrCode};

/// Metni QR'a çevirip SVG döner. Kenarda 4 kare boşluk bırakıyoruz (okuyucular bunu istiyor).
/// Kenar boşluğu dahil her şey `viewBox` içinde; boyutu sayfadaki CSS belirliyor.
pub fn svg(text: &str) -> crate::Result<String> {
    // M seviyesi: ekrana parlama falan gelse de okunsun, kod da kısa olduğu için QR küçük kalıyor.
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M)?;
    let w = code.width();
    let colors = code.to_colors();
    let q = 4;
    let size = w + q * 2;
    // Her satırdaki koyu kareleri yan yana birleştirip tek path'e yazıyoruz; yüzlerce rect'ten çok daha küçük.
    let mut d = String::new();
    for y in 0..w {
        let mut x = 0;
        while x < w {
            if colors[y * w + x] == Color::Dark {
                let start = x;
                while x < w && colors[y * w + x] == Color::Dark {
                    x += 1;
                }
                d.push_str(&format!("M{} {}h{}v1h-{}z", start + q, y + q, x - start, x - start));
            } else {
                x += 1;
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\"><rect width=\"{size}\" height=\"{size}\" fill=\"#fff\"/><path d=\"{d}\" fill=\"#000\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn invite_code_becomes_svg() {
        let s = super::svg("RS3K9-ABCDE-FGHJK-MNPQR-STVWX").unwrap();
        assert!(s.starts_with("<svg"));
        assert!(s.contains("viewBox=\"0 0 "));
        // Boş değil: en az bir koyu kare var.
        assert!(s.contains("h1v1") || s.contains("v1h-"));
    }
}
