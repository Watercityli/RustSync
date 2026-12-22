//! Dosya adlarını Windows Gezgini'ndeki gibi sıralamak: "not2" "not10"dan önce gelsin. Eskiden düz harf
//! sırasıydı (not1, not10, not11, …, not2), "Bölüm 1, Bölüm 10, Bölüm 2" diye garip duruyordu.

use std::cmp::Ordering;

/// Büyük/küçük harfe bakmadan, içindeki sayıları sayı olarak karşılaştırır.
pub fn dogal(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => break,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let s1: String = std::iter::from_fn(|| x.next_if(|c| c.is_ascii_digit())).collect();
                let s2: String = std::iter::from_fn(|| y.next_if(|c| c.is_ascii_digit())).collect();
                // baştaki sıfırları atıp önce uzunluğa, sonra rakamlara bak (taşma olmasın diye sayıya çevirmiyoruz)
                let (t1, t2) = (s1.trim_start_matches('0'), s2.trim_start_matches('0'));
                let o = t1.len().cmp(&t2.len()).then_with(|| t1.cmp(t2));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
    // "a" ile "A" ya da "01" ile "1" eşit sayıldı; sıra her seferinde aynı olsun diye son söz düz karşılaştırmada
    a.cmp(b)
}

#[cfg(test)]
mod tests {
    use super::dogal;

    #[test]
    fn sayilar_sayi_gibi_siralanir() {
        let mut v = vec!["not10.txt", "Not2.txt", "not1.txt", "a", "not02.txt", "Bölüm 3", "bölüm 12", "z"];
        v.sort_by(|a, b| dogal(a, b));
        assert_eq!(v, vec!["a", "Bölüm 3", "bölüm 12", "not1.txt", "Not2.txt", "not02.txt", "not10.txt", "z"]);
    }

    #[test]
    fn cok_uzun_sayi_tasmaz() {
        assert_eq!(dogal("x99999999999999999999999", "x100000000000000000000000"), std::cmp::Ordering::Less);
    }
}
