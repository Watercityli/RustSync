//! Cihazın gizli anahtarını diskte Windows'un kendi şifrelemesiyle (DPAPI) saklıyoruz.
//!
//! Eskiden `settings.json` ve `device.json` içinde anahtar düz sayı dizisi olarak duruyordu; dosyayı
//! kopyalayan herkes bu bilgisayar gibi davranabilirdi. Artık `"dpapi:<base64>"` olarak yazılıyor ve
//! sadece bu Windows kullanıcısı bu bilgisayarda çözebiliyor.
//!
//! Okurken iki biçimi de kabul ediyoruz, yani eski sürümden güncelleyen biri hiçbir şey kaybetmez:
//! düz anahtar okunur, dosya bir sonraki kayıtta (ya da açılışta hemen) şifreli hale gelir.
//! Windows dışında (testler, ileride başka sistemler) eskisi gibi düz kalır.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

const PREFIX: &str = "dpapi:";

/// Bu sistemde anahtar şifreli mi yazılıyor.
pub const ENABLED: bool = cfg!(windows);

/// Diskteki JSON'da anahtar hâlâ düz mü duruyor (taşıma gerekiyor mu).
pub fn needs_migration(json: &serde_json::Value) -> bool {
    ENABLED && json.get("secret_key").is_some_and(|k| k.is_array())
}

pub fn serialize<S: Serializer>(key: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
    if ENABLED {
        // Yazmadan önce geri çözülebildiğinden emin ol; çözülemeyecek bir şeyi asla diske koyma.
        // Windows bir sebeple şifreleyemezse eskisi gibi düz yazıyoruz (ayar kaydı bozulmasın),
        // bir sonraki açılışta yine denenir.
        if let Ok(sealed) = protect(key) {
            if unprotect(&sealed).ok().as_deref() == Some(&key[..]) {
                return format!("{PREFIX}{}", data_encoding::BASE64.encode(&sealed)).serialize(s);
            }
        }
    }
    key.serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Plain([u8; 32]),
        Sealed(String),
    }
    match Stored::deserialize(d)? {
        Stored::Plain(k) => Ok(k),
        Stored::Sealed(s) => {
            let b64 = s.strip_prefix(PREFIX).ok_or_else(|| serde::de::Error::custom("bilinmeyen anahtar biçimi"))?;
            let sealed = data_encoding::BASE64.decode(b64.as_bytes()).map_err(serde::de::Error::custom)?;
            let plain = unprotect(&sealed).map_err(|e| {
                serde::de::Error::custom(format!(
                    "cihaz anahtarı çözülemedi (başka bir Windows kullanıcısı ya da bilgisayardan mı kopyalandı?): {e}"
                ))
            })?;
            plain.try_into().map_err(|_| serde::de::Error::custom("anahtar uzunluğu yanlış"))
        }
    }
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            desc: *const u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *mut c_void,
            flags: u32,
            out: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            desc: *mut *mut u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *mut c_void,
            flags: u32,
            out: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(mem: *mut c_void) -> *mut c_void;
    }

    // Hiçbir pencere açmasın (arka planda çalışıyoruz).
    const UI_FORBIDDEN: u32 = 0x1;
    // Başka bir uygulama aynı kullanıcıyla çözmeye kalkarsa bunu da bilmesi gerekir.
    const ENTROPY: &[u8] = b"RustSync cihaz anahtari v1";

    fn run(input: &[u8], seal: bool) -> std::io::Result<Vec<u8>> {
        let inp = Blob { len: input.len() as u32, data: input.as_ptr() as *mut u8 };
        let ent = Blob { len: ENTROPY.len() as u32, data: ENTROPY.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        let ok = unsafe {
            if seal {
                CryptProtectData(&inp, std::ptr::null(), &ent, std::ptr::null_mut(), std::ptr::null_mut(), UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&inp, std::ptr::null_mut(), &ent, std::ptr::null_mut(), std::ptr::null_mut(), UI_FORBIDDEN, &mut out)
            }
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let v = unsafe { std::slice::from_raw_parts(out.data, out.len as usize).to_vec() };
        unsafe {
            // Çözülmüş anahtarı Windows'un tamponunda bırakmayalım.
            if !seal {
                std::ptr::write_bytes(out.data, 0, out.len as usize);
            }
            LocalFree(out.data as *mut c_void);
        }
        Ok(v)
    }

    pub fn protect(data: &[u8]) -> std::io::Result<Vec<u8>> {
        run(data, true)
    }
    pub fn unprotect(data: &[u8]) -> std::io::Result<Vec<u8>> {
        run(data, false)
    }
}

#[cfg(windows)]
use dpapi::{protect, unprotect};

#[cfg(not(windows))]
fn protect(_: &[u8]) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other("DPAPI sadece Windows'ta var"))
}
#[cfg(not(windows))]
fn unprotect(_: &[u8]) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other("DPAPI sadece Windows'ta var"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct S {
        #[serde(with = "super")]
        secret_key: [u8; 32],
    }

    #[test]
    fn eski_duz_anahtar_okunur() {
        let k: Vec<u8> = (0..32).collect();
        let json = serde_json::json!({ "secret_key": k });
        assert_eq!(needs_migration(&json), ENABLED);
        let s: S = serde_json::from_value(json).unwrap();
        assert_eq!(s.secret_key.to_vec(), k);
    }

    #[test]
    fn yazilan_geri_okunur_ve_tasima_gerekmez() {
        let s = S { secret_key: [7u8; 32] };
        let v = serde_json::to_value(&s).unwrap();
        assert!(!needs_migration(&v));
        if ENABLED {
            // Windows'ta dosyada düz anahtar olmamalı.
            assert!(v["secret_key"].as_str().unwrap().starts_with(PREFIX));
        }
        assert_eq!(serde_json::from_value::<S>(v).unwrap(), s);
    }

    #[test]
    fn bozuk_sifreli_anahtar_hata_verir_sessizce_yenisini_uretmez() {
        let json = serde_json::json!({ "secret_key": "dpapi:AAAA" });
        assert!(serde_json::from_value::<S>(json).is_err());
    }
}
