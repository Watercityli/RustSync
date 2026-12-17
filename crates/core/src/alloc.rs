//! Linux'ta (glibc) bellek ayırıcının huyu: büyük bir parça serbest kalınca "demek ki bu boyda
//! iş yapılıyor" deyip eşiği yükseltiyor, sonraki 20 MB'lık parçaları işletim sistemine geri
//! vermeden kendinde tutuyor. Tek bir video senkronundan sonra süreç 60 MB şişik kalıyordu.
//! Eşiği sabitleyince büyük parçalar her seferinde doğrudan sisteme dönüyor.
//! Windows, macOS ve Android'in ayırıcıları zaten böyle yapıyor; orada bir şey yapmıyoruz.

/// Süreç başına bir kere çağırmak yeter, birden fazla çağrılırsa da zararı yok.
pub fn tune() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            extern "C" {
                fn mallopt(param: i32, value: i32) -> i32;
            }
            const M_MMAP_THRESHOLD: i32 = -3;
            // 128 KB glibc'nin kendi varsayılanı; farkı, artık kendi kendine büyümemesi
            unsafe { mallopt(M_MMAP_THRESHOLD, 128 * 1024) };
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tune_twice_is_fine() {
        super::tune();
        super::tune();
    }
}
