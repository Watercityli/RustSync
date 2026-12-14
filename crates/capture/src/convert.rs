//! BGRA kareyi kodlayıcının istediği I420'ye çeviriyoruz, gerekirse aynı geçişte küçültüyoruz.
//!
//! Renkler BT.709, sınırlı aralık (16-235). Kodlayıcıya da aynısını söylüyoruz ki izleyen tarafta
//! renkler soluk ya da patlak görünmesin.

/// Kodlayıcıya giden tek kare: Y tam boy, U ve V yarım boy.
#[derive(Debug, Clone)]
pub struct Yuv {
    pub width: usize,
    pub height: usize,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

impl Yuv {
    pub fn new(width: usize, height: usize) -> Self {
        let (cw, ch) = (width / 2, height / 2);
        Self { width, height, y: vec![0; width * height], u: vec![128; cw * ch], v: vec![128; cw * ch] }
    }

    /// Boyut tutuyorsa olduğu gibi kullanır, tutmuyorsa yeniden ayırır. Her karede bellek ayırmayalım diye.
    pub fn reshape(&mut self, width: usize, height: usize) {
        if self.width != width || self.height != height {
            *self = Self::new(width, height);
        }
    }
}

/// Kaynağı hedef yüksekliğe sığdırır, en fazla 16:9'luk genişliğe kadar (geniş ekranlar kocaman
/// gitmesin). Sonuç çift sayılar, çünkü I420 öyle istiyor. Kaynak küçükse büyütmüyoruz.
pub fn fit(sw: u32, sh: u32, max_h: u32) -> (u32, u32) {
    if sw == 0 || sh == 0 {
        return (2, 2);
    }
    let max_w = (max_h as f64 * 16.0 / 9.0).round();
    let scale = (max_h as f64 / sh as f64).min(max_w / sw as f64).min(1.0);
    let even = |v: f64| ((v / 2.0).round() as u32 * 2).max(2);
    (even(sw as f64 * scale), even(sh as f64 * scale))
}

#[inline(always)]
fn luma(r: i32, g: i32, b: i32) -> u8 {
    (16 + ((47 * r + 157 * g + 16 * b + 128) >> 8)).clamp(0, 255) as u8
}

#[inline(always)]
fn chroma(r: i32, g: i32, b: i32) -> (u8, u8) {
    let u = 128 + ((-26 * r - 87 * g + 113 * b + 128) >> 8);
    let v = 128 + ((112 * r - 102 * g - 10 * b + 128) >> 8);
    (u.clamp(0, 255) as u8, v.clamp(0, 255) as u8)
}

/// Kaynak koordinat tablosu: her hedef pikselin denk geldiği iki kaynak pikseli. Küçültürken ikisinin
/// ortalamasını alıyoruz, yazılar tırtıklı olmasın; boyut aynıysa ikisi de aynı piksel.
fn taps(src: usize, dst: usize) -> Vec<(usize, usize)> {
    // Hedef piksel kaynakta [i*src/dst, (i+1)*src/dst) aralığını kaplıyor; uçlarını alıyoruz.
    // 4K'dan 1080p'ye inerken bu tam 2x2'lik kutu oluyor.
    (0..dst)
        .map(|i| {
            let lo = (i * src / dst).min(src - 1);
            let hi = (((i + 1) * src / dst).saturating_sub(1)).clamp(lo, src - 1);
            (lo, hi)
        })
        .collect()
}

/// `src`: BGRA satırları, satır arası `stride` bayt. `dst` hedef boyuta önceden ayarlanmış olmalı.
pub fn bgra_to_i420(src: &[u8], sw: usize, sh: usize, stride: usize, dst: &mut Yuv) {
    let (dw, dh) = (dst.width, dst.height);
    assert!(dw % 2 == 0 && dh % 2 == 0 && dw > 0 && dh > 0, "hedef boyut çift olmalı");
    assert!(sw > 0 && sh > 0 && stride >= sw * 4 && src.len() >= stride * (sh - 1) + sw * 4, "kaynak tampon kısa");

    let xs = taps(sw, dw);
    let ys = taps(sh, dh);
    let same = sw == dw && sh == dh;
    // İki satırlık RGB tamponu: U/V için 2x2'lik bloğun ortalaması lazım.
    let mut rgb = vec![[0i32; 3]; dw * 2];

    let px = |x: usize, y: usize| -> [i32; 3] {
        let o = y * stride + x * 4;
        [src[o + 2] as i32, src[o + 1] as i32, src[o] as i32]
    };

    for by in 0..dh / 2 {
        for row in 0..2 {
            let y = by * 2 + row;
            let (y0, y1) = ys[y];
            let yrow = &mut dst.y[y * dw..(y + 1) * dw];
            for x in 0..dw {
                let c = if same {
                    px(x, y)
                } else {
                    let (x0, x1) = xs[x];
                    let (a, b, c2, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
                    [(a[0] + b[0] + c2[0] + d[0] + 2) >> 2, (a[1] + b[1] + c2[1] + d[1] + 2) >> 2, (a[2] + b[2] + c2[2] + d[2] + 2) >> 2]
                };
                yrow[x] = luma(c[0], c[1], c[2]);
                rgb[row * dw + x] = c;
            }
        }
        let cw = dw / 2;
        for bx in 0..cw {
            let (a, b, c, d) = (rgb[bx * 2], rgb[bx * 2 + 1], rgb[dw + bx * 2], rgb[dw + bx * 2 + 1]);
            let r = (a[0] + b[0] + c[0] + d[0] + 2) >> 2;
            let g = (a[1] + b[1] + c[1] + d[1] + 2) >> 2;
            let bl = (a[2] + b[2] + c[2] + d[2] + 2) >> 2;
            let (u, v) = chroma(r, g, bl);
            dst.u[by * cw + bx] = u;
            dst.v[by * cw + bx] = v;
        }
    }
}

/// Önizleme için: BGRA'yı RGBA'ya çevirir (arayüz `ImageData` ile doğrudan çiziyor).
pub fn bgra_to_rgba_in_place(buf: &mut [u8]) {
    for p in buf.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
}

/// Neredeyse tamamen siyah mı? Küçültülmüş ya da çizilemeyen pencereler böyle gelir; arayüz o zaman
/// kapkara kutu yerine uygulama simgesini gösteriyor.
pub fn is_blank(bgra: &[u8]) -> bool {
    let n = bgra.len() / 4;
    if n == 0 {
        return true;
    }
    let lit = bgra.chunks_exact(4).step_by(7).filter(|p| p[0] > 12 || p[1] > 12 || p[2] > 12).count();
    lit * 7 * 100 < n // %1'den azı aydınlık
}

/// Önizleme küçültücü: büyük bir BGRA görüntüyü (istersek şerit şerit) alıp küçük bir RGBA'ya
/// ortalama alarak indiriyor. GDI'ın HALFTONE küçültmesi büyük pencerede onlarca milisaniye
/// sürüyordu; bu hem hızlı hem de tam boy ara kopya istemiyor (ekranlar şerit şerit okunuyor).
pub struct Shrink {
    sw: usize,
    sh: usize,
    tw: usize,
    th: usize,
    /// Kaynakta kaç pikselde bir örnek alalım (çok küçültürken hepsini toplamaya gerek yok).
    step: usize,
    /// Kaynak sütun → hedef sütun.
    xmap: Vec<u32>,
    sums: Vec<u32>,
    counts: Vec<u32>,
}

impl Shrink {
    pub fn new(sw: usize, sh: usize, tw: usize, th: usize) -> Self {
        let (sw, sh, tw, th) = (sw.max(1), sh.max(1), tw.clamp(1, sw.max(1)), th.clamp(1, sh.max(1)));
        // 4 kattan fazla küçültüyorsak her iki pikselden birini almak gözle fark edilmiyor, iş dörtte bire iniyor.
        let step = if sw / tw >= 4 && sh / th >= 4 { 2 } else { 1 };
        let xmap = (0..sw).map(|x| (x * tw / sw) as u32).collect();
        Shrink { sw, sh, tw, th, step, xmap, sums: vec![0; tw * th * 3], counts: vec![0; tw * th] }
    }

    /// Kaynağın `y0`'dan başlayan satırlarını ekler. `rows` BGRA, satır aralığı `stride` bayt;
    /// her satırda `x0`'dan itibaren `sw` piksel okunur (pencerenin görünmez kenarını atlamak için).
    pub fn feed(&mut self, rows: &[u8], stride: usize, x0: usize, y0: usize, n: usize) {
        let step = self.step;
        for r in 0..n {
            let y = y0 + r;
            if y >= self.sh {
                break;
            }
            if y % step != 0 {
                continue;
            }
            let ty = y * self.th / self.sh;
            let line = r * stride + x0 * 4;
            let Some(src) = rows.get(line..line + self.sw * 4) else { break };
            let base = ty * self.tw;
            let sums = &mut self.sums[base * 3..(base + self.tw) * 3];
            let counts = &mut self.counts[base..base + self.tw];
            for (p, &tx) in src.chunks_exact(4).zip(self.xmap.iter()).step_by(step) {
                let tx = tx as usize;
                let s = &mut sums[tx * 3..tx * 3 + 3];
                s[0] += p[0] as u32;
                s[1] += p[1] as u32;
                s[2] += p[2] as u32;
                counts[tx] += 1;
            }
        }
    }

    /// Bitti: RGBA (alfa hep 255) ve "neredeyse tamamen siyah mı" bilgisi.
    pub fn finish(self) -> (usize, usize, Vec<u8>, bool) {
        let mut out = vec![255u8; self.tw * self.th * 4];
        let mut lit = 0usize;
        for i in 0..self.tw * self.th {
            let c = self.counts[i].max(1);
            let (b, g, r) = (self.sums[i * 3] / c, self.sums[i * 3 + 1] / c, self.sums[i * 3 + 2] / c);
            out[i * 4] = r as u8;
            out[i * 4 + 1] = g as u8;
            out[i * 4 + 2] = b as u8;
            if r > 12 || g > 12 || b > 12 {
                lit += 1;
            }
        }
        let n = self.tw * self.th;
        (self.tw, self.th, out, lit * 100 < n)
    }
}
