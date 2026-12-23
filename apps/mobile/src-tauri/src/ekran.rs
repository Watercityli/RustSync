//! Telefonun kendi ekranını paylaşması. Ekranı Android'in MediaProjection'ı yakalıyor, telefonun kendi
//! H.264 kodlayıcısı kodluyor (bkz. android-prepare.py içindeki EkranServisi.kt); kodlanmış kareler JNI ile
//! buraya geliyor, biz de masaüstündeki gibi motora veriyoruz. İzleyen tarafta hiçbir şey değişmiyor:
//! bilgisayar da telefon da aynı yayını aynı kod çözücüyle izliyor.

use rustsync_core::engine::{InputEvent, ScreenInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::Duration;

/// Kullanıcı "uzaktan kontrole izin ver"i açtı mı (erişilebilirlik servisi açıkken). Kapalıyken yayın
/// "kontrol edilemez" diye duyuruluyor, çekirdek de kimsenin isteğini bize getirmiyor.
static KONTROL: AtomicBool = AtomicBool::new(false);
/// Son duyurduğumuz yayın; kontrol izni değişince aynı bilgiyle yeniden duyuruyoruz.
static SON: Mutex<Option<ScreenInfo>> = Mutex::new(None);
/// Kontrol edenin dokunuşları; erişilebilirlik servisi `girdiBekle` ile alıp uyguluyor.
static GIRDI: LazyLock<(Mutex<Vec<InputEvent>>, Condvar)> = LazyLock::new(|| (Mutex::new(Vec::new()), Condvar::new()));

pub fn kontrol_ayarla(on: bool) {
    KONTROL.store(on, Ordering::SeqCst);
    if !on {
        GIRDI.0.lock().unwrap().clear();
    }
    let Some(m) = crate::ag::motor() else { return };
    if !m.screen_sharing() {
        return;
    }
    if let Some(i) = SON.lock().unwrap().clone() {
        let _ = m.screen_start(ScreenInfo { control: on, ..i });
    }
}

/// Çekirdek izni zaten denetledi (sadece izin verdiğimiz kişinin olayları gelir).
pub fn girdi(ev: &[InputEvent]) {
    if !KONTROL.load(Ordering::SeqCst) || ev.is_empty() {
        return;
    }
    let (q, cv) = &*GIRDI;
    let mut q = q.lock().unwrap();
    // Servis kapalıysa birikmesin.
    if q.len() > 512 {
        q.clear();
    }
    q.extend_from_slice(ev);
    cv.notify_one();
}

/// Daha önce haber vermediğimiz ilk kontrol isteğinin sahibinin adı (bildirim için).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn yeni_istek() -> Option<String> {
    static GORULEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let m = crate::ag::motor()?;
    let istekler = m.control_state().requests;
    let mut g = GORULEN.lock().unwrap();
    // Cevaplananları unut; aynı kişi sonra yeniden isterse yine haber verelim.
    g.retain(|id| istekler.contains(id));
    let yeni = istekler.into_iter().find(|id| !g.contains(id))?;
    g.push(yeni.clone());
    let ad = m.team().and_then(|t| t.members.into_iter().find(|x| x.id == yeni).map(|x| x.name));
    Some(ad.unwrap_or_else(|| "Biri".into()))
}

/// En çok `bekle` kadar bekleyip biriken olayları verir.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn girdi_al(bekle: Duration) -> Vec<InputEvent> {
    let (q, cv) = &*GIRDI;
    let mut g = q.lock().unwrap();
    if g.is_empty() {
        g = cv.wait_timeout(g, bekle).unwrap().0;
    }
    std::mem::take(&mut *g)
}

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
    let info = ScreenInfo { width: w, height: h, fps, codec: codec_adi(profil), control: KONTROL.load(Ordering::SeqCst) };
    *SON.lock().unwrap() = Some(info.clone());
    m.screen_start(info).is_ok()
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

    /// Yayın sesinin bir Opus parçası (telefonda çalan ses). İzleyen yoksa motor zaten atıyor.
    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_ses(env: JNIEnv, _c: JClass, veri: JByteArray) {
        let Some(m) = crate::ag::motor() else { return };
        if m.screen_watched() {
            if let Ok(v) = env.convert_byte_array(&veri) {
                m.screen_audio_send(&v);
            }
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_anahtarIstendi(_env: JNIEnv, _c: JClass) -> jboolean {
        b(ANAHTAR.swap(false, Ordering::SeqCst))
    }

    /// Erişilebilirlik servisinin iş parçacığı burada bekliyor: kontrol edenin olayları JSON dizisi
    /// olarak döner, yarım saniyede bir şey gelmezse null.
    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_girdiBekle<'a>(env: JNIEnv<'a>, _c: JClass<'a>) -> jni::sys::jstring {
        let ev = girdi_al(std::time::Duration::from_millis(500));
        if ev.is_empty() {
            return std::ptr::null_mut();
        }
        let json = serde_json::to_string(&ev).unwrap_or_default();
        env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_egun_rustsync_Ekran_yeniIstek<'a>(env: JNIEnv<'a>, _c: JClass<'a>) -> jni::sys::jstring {
        match yeni_istek() {
            Some(ad) => env.new_string(ad).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
            None => std::ptr::null_mut(),
        }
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
