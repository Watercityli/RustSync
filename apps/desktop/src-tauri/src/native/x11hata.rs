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
    winit_kancasi();
    // SAFETY: Xlib çağrısı; süreçte libX11 zaten yüklü (GTK).
    let onceki = unsafe { XSetErrorHandler(Some(yonlendir)) };
    let a = adres(onceki);
    if a != kendi() {
        GTK.store(a, Ordering::SeqCst);
    }
}

/// Yerel pencere ilk kez açılınca: winit bağlantısını tanıt, yönlendiriciyi GTK'nın iş parçacığında yeniden kur.
/// `baglanti` winit'in Xlib Display işaretçisi. Birden fazla çağrılırsa sadece ilki iş yapar.
///
/// Eskiden burada, arayüz iş parçacığında kuruyorduk. Ama GDK her "hata tuzağında" o anki yakalayıcıyı
/// saklayıp sonra geri koyuyor; tuzak tam winit'in kurulumuyla bizimki arasına denk gelirse GDK winit'inkini
/// geri koyuyordu, yönlendirici devreden çıkıyordu. Sonra WebView'in GLX hatası winit'e düşüyor, winit de
/// pencereyi gizlerken bunu kendi hatası sanıp arayüz iş parçacığını çökertiyordu: yerel pencere bir daha
/// gelmiyordu, sohbete ikinci geçişte ekranda hiçbir şey kalmıyordu (Linux'ta yakaladım). GTK'nın kendi iş
/// parçacığında tuzak arada kalamıyor, orada kurunca o anki yakalayıcı ya winit'inki ya bizimki oluyor.
pub fn winit_yakala(baglanti: *mut c_void) {
    if baglanti.is_null() || WINIT_BAGLANTI.load(Ordering::SeqCst) != 0 {
        return;
    }
    WINIT_BAGLANTI.store(baglanti as usize, Ordering::SeqCst);
    let kur = || {
        // SAFETY: yukarıdaki gibi; GTK'nın iş parçacığındayız.
        let onceki = adres(unsafe { XSetErrorHandler(Some(yonlendir)) });
        if onceki != kendi() && onceki != GTK.load(Ordering::SeqCst) {
            WINIT.store(onceki, Ordering::SeqCst);
        }
    };
    if super::app().run_on_main_thread(kur).is_err() {
        kur();
    }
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

/// İkinci emniyet: yönlendirici bir şekilde devreden çıksa da (GDK ya da Mesa yakalayıcıyı başka iş
/// parçacığında saklayıp geri koyabiliyor) winit başka bağlantının hatasını kendi hatası saymasın. winit,
/// kancalardan biri "hallettim" derse hatayı kaydetmiyor; kaydetmezse pencereyi gizlerken çökmüyor.
/// 0.9.90'dan sonra Linux'ta bir kez daha yakaladım: aynı GLX hatası yine winit'e düşüp arayüzü düşürdü.
fn winit_kancasi() {
    use slint::winit_030::winit::platform::x11::register_xlib_error_hook;
    register_xlib_error_hook(Box::new(|baglanti, olay| {
        let w = WINIT_BAGLANTI.load(Ordering::SeqCst);
        if w != 0 {
            // winit'in bağlantısı biliniyor: başkasınınkini "hallettim" say
            return baglanti as usize != w;
        }
        // Daha bilinmiyor: eklenti isteklerinin (GLX gibi, istek kodu 128 ve üstü) hatasını yine de say.
        // winit bunu kaydederse sonraki ilk pencere işleminde çıkıyor ve çöküyor.
        // SAFETY: olay Xlib'in verdiği XErrorEvent; request_code 64 bitte 33. baytta.
        let istek = unsafe { *(olay as *const u8).add(33) };
        istek >= 128
    }));
}
