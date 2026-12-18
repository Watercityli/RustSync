//! Linux'ta (X11) aynı süreçte iki pencere kütüphanesi var: canlı pencere için GTK, yerel pencere için
//! winit. Xlib'in hata yakalayıcısı süreç başına bir tane; winit kendi yakalayıcısını kurunca GTK'nın
//! hataları da (kapanan WebView penceresinin "BadWindow"u gibi) winit'e düşüyor, winit bunu kendi
//! hatası sanıp çöküyordu. Burada araya giriyoruz: hata hangi bağlantıdansa onun yakalayıcısına gitsin.

use std::os::raw::{c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

type Yakalayici = Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int>;

#[link(name = "X11")]
extern "C" {
    fn XSetErrorHandler(h: Yakalayici) -> Yakalayici;
}

static GTK: AtomicUsize = AtomicUsize::new(0);
static WINIT: AtomicUsize = AtomicUsize::new(0);
static WINIT_BAGLANTI: AtomicUsize = AtomicUsize::new(0);

/// Yönlendiricinin kendi adresi (kendine yönlendirip sonsuz döngüye girmesin diye).
fn kendi() -> usize {
    yonlendir as unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int as usize
}

fn adres(h: Yakalayici) -> usize {
    h.map(|f| f as usize).unwrap_or(0)
}

unsafe extern "C" fn yonlendir(baglanti: *mut c_void, olay: *mut c_void) -> c_int {
    let w = WINIT_BAGLANTI.load(Ordering::SeqCst);
    let hedef = if w != 0 && baglanti as usize == w { WINIT.load(Ordering::SeqCst) } else { GTK.load(Ordering::SeqCst) };
    if hedef == 0 || hedef == kendi() {
        return 0;
    }
    // SAFETY: hedef, XSetErrorHandler'ın bize geri verdiği gerçek yakalayıcının adresi.
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int = std::mem::transmute(hedef);
    f(baglanti, olay)
}

/// Açılışta, winit daha kurulmadan: o anki yakalayıcı GTK'nınki, onu sakla, yönlendiriciyi kur.
pub fn gtk_yakala() {
    // SAFETY: Xlib çağrısı; süreçte libX11 zaten yüklü (GTK).
    let onceki = unsafe { XSetErrorHandler(Some(yonlendir)) };
    let a = adres(onceki);
    if a != kendi() {
        GTK.store(a, Ordering::SeqCst);
    }
}

/// Yerel pencere ilk kez açılınca: winit kendi yakalayıcısını kurmuş olur, onu sakla ve araya yeniden gir.
/// `baglanti` winit'in Xlib Display işaretçisi. Birden fazla çağrılırsa sadece ilki iş yapar.
pub fn winit_yakala(baglanti: *mut c_void) {
    if baglanti.is_null() || WINIT_BAGLANTI.load(Ordering::SeqCst) != 0 {
        return;
    }
    // SAFETY: yukarıdaki gibi.
    let onceki = unsafe { XSetErrorHandler(Some(yonlendir)) };
    let a = adres(onceki);
    if a != kendi() {
        WINIT.store(a, Ordering::SeqCst);
    }
    WINIT_BAGLANTI.store(baglanti as usize, Ordering::SeqCst);
}

/// winit bağlantısı tanıtıldı mı.
pub fn hazir() -> bool {
    WINIT_BAGLANTI.load(Ordering::SeqCst) != 0
}

/// Slint penceresinin Xlib bağlantısını bulup yönlendiriciye tanıtır (Wayland'de bir şey yapmaz).
pub fn pencere_icin(p: &slint::Window) {
    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    use slint::winit_030::WinitWindowAccessor;
    p.with_winit_window(|w| {
        if let Ok(h) = w.display_handle() {
            if let RawDisplayHandle::Xlib(x) = h.as_raw() {
                if let Some(d) = x.display {
                    winit_yakala(d.as_ptr());
                }
            }
        }
    });
}
