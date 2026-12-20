//! Telefonun kendi ekranını paylaşması. Ekranı Android'in MediaProjection'ı yakalıyor, telefonun kendi
//! H.264 kodlayıcısı kodluyor (bkz. android-prepare.py içindeki EkranServisi.kt); kodlanmış kareler JNI ile
//! buraya geliyor, biz de masaüstündeki gibi motora veriyoruz. İzleyen tarafta hiçbir şey değişmiyor:
//! bilgisayar da telefon da aynı yayını aynı kod çözücüyle izliyor.

use rustsync_core::engine::ScreenInfo;
use std::sync::atomic::{AtomicBool, Ordering};

/// Yeni izleyen geldi ya da kare kayboldu: kodlayıcı bir sonraki karede anahtar kare üretsin.
static ANAHTAR: AtomicBool = AtomicBool::new(false);

pub fn anahtar_iste() {
    ANAHTAR.store(true, Ordering::SeqCst);
}

/// H.264 profil/uyum/seviye baytlarından WebCodecs'in istediği "avc1.42E01F" gibi ad.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn codec_adi(profil: u32) -> String {
    format!("avc1.{:06X}", profil & 0xFF_FFFF)
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn basla(w: u32, h: u32, fps: u32, profil: u32) -> bool {
    let Some(m) = crate::ag::motor() else { return false };
    ANAHTAR.store(false, Ordering::SeqCst);
    m.screen_start(ScreenInfo { width: w, height: h, fps, codec: codec_adi(profil), control: false }).is_ok()
}

#[cfg(target_os = "android")]
mod jni_ucu {
    use super::*;
    use jni::objects::{JByteArray, JClass};
    use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
    use jni::JNIEnv;

    fn b(v: bool) -> jboolean {
        if v {
            JNI_TRUE
        } else {
            JNI_FALSE
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_basladi(_env: JNIEnv, _c: JClass, w: jint, h: jint, fps: jint, profil: jint) -> jboolean {
        b(w > 0 && h > 0 && fps > 0 && basla(w as u32, h as u32, fps as u32, profil as u32))
    }

    /// Bir kare. Dönen değer: paylaşım sürüyor mu (ses kanalından çıkınca motor bitiriyor, kodlayıcı da durmalı).
    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_kare(env: JNIEnv, _c: JClass, key: jboolean, ts: jlong, veri: JByteArray) -> jboolean {
        let Some(m) = crate::ag::motor() else { return JNI_FALSE };
        if !m.screen_sharing() {
            return JNI_FALSE;
        }
        // İzleyen yoksa kopyalamaya bile gerek yok.
        if m.screen_watched() {
            if let Ok(v) = env.convert_byte_array(&veri) {
                m.screen_send(key != JNI_FALSE, ts.max(0) as u64, &v);
            }
        }
        JNI_TRUE
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_anahtarIstendi(_env: JNIEnv, _c: JClass) -> jboolean {
        b(ANAHTAR.swap(false, Ordering::SeqCst))
    }

    /// Ağ yetişemediği için atılan kare sayısı; kodlayıcı artınca bit hızını kısıyor.
    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_atilan(_env: JNIEnv, _c: JClass) -> jlong {
        crate::ag::motor().map_or(0, |m| m.screen_drops().min(i64::MAX as u64) as jlong)
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_bitti(_env: JNIEnv, _c: JClass) {
        if let Some(m) = crate::ag::motor() {
            if m.screen_sharing() {
                m.screen_stop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn codec_name_matches_webcodecs() {
        assert_eq!(super::codec_adi(0x42E01F), "avc1.42E01F");
        assert_eq!(super::codec_adi(0x64001F), "avc1.64001F");
    }
}
