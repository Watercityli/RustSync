//! Yerel (WebView'siz) ana pencere. Slint kendi iş parçacığında koşuyor; Tauri süreci (motor, tepsi,
//! güncelleyici, komutlar) aynen duruyor. Sohbet, ses, ekran paylaşımı ve ortak düzenleme gibi ağır,
//! tarayıcıya dayanan şeyler "canlı" pencerede (eski web arayüzü) açılıyor; o pencere kapanınca yok
//! ediliyor, yani WebView sadece gerçekten lazım olduğunda bellekte.
#![allow(dead_code)]

pub mod bicim;
pub mod ceviri;
mod cizim;
mod durum;
mod eylem;
pub mod guncelleme;
pub mod hatalar;
#[cfg(target_os = "linux")]
mod x11hata;

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use rustsync_core::engine::EngineEvent;
use tauri::AppHandle;

slint::include_modules!();

use durum::Durum;

thread_local! {
    /// Arayüz iş parçacığının bütün durumu. Sadece Slint iş parçacığında dokunulur.
    static DURUM: RefCell<Option<Durum>> = const { RefCell::new(None) };
}

/// Slint döngüsü kuruldu mu. Kurulmadan gelen olaylar `BEKLEYEN`de birikir.
static HAZIR: AtomicBool = AtomicBool::new(false);
static BEKLEYEN: Mutex<Vec<Is>> = Mutex::new(Vec::new());
static UYGULAMA: OnceLock<AppHandle> = OnceLock::new();

/// Dışarıdan (motor, tepsi, Tauri) arayüze giden işler.
enum Is {
    Olay(EngineEvent),
    Goster,
    EkipDegisti,
    Yenile,
    Guncelleme(guncelleme::Durum),
    Gizle,
    Don(Option<Geo>, Option<uuid::Uuid>, Option<bool>),
    Bildir(String, Option<String>),
    SesDurum(bool, bool),
}

/// Pencerenin ekrandaki yeri (fiziksel piksel). Canlı pencere yerelin tam yerine bunu kullanarak oturuyor.
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub buyuk: bool,
}

/// Yerel pencere şu an ekranda mı, en son nerdeydi. Arayüz iş parçacığı her saniye ve kapanırken yazıyor.
static ACIK: AtomicBool = AtomicBool::new(false);
static GEO: Mutex<Option<Geo>> = Mutex::new(None);

pub fn geo_yaz(acik: bool, geo: Option<Geo>) {
    ACIK.store(acik, Ordering::SeqCst);
    if geo.is_some() {
        *GEO.lock().unwrap() = geo;
    }
}

/// Üye paneli açık mı. Geçişte canlı pencere de aynı hâlde açılsın diye (yoksa biri açık biri kapalı oluyordu).
static UYELER: AtomicBool = AtomicBool::new(true);

pub fn uyeler() -> bool {
    UYELER.load(Ordering::SeqCst)
}

/// Yerel pencere görünüyor mu.
pub fn acik() -> bool {
    ACIK.load(Ordering::SeqCst)
}

/// Yerel pencerenin yeri. Arayüz iş parçacığından çağrılırsa (tıklama) taze okunur, yoksa son kayıt.
pub fn geometri() -> Option<Geo> {
    if std::thread::current().name() == Some("arayuz") {
        let taze = DURUM.with(|d| d.try_borrow().ok().and_then(|d| d.as_ref().and_then(|d| d.geo())));
        if taze.is_some() {
            return taze;
        }
    }
    *GEO.lock().unwrap()
}

pub(crate) fn app() -> &'static AppHandle {
    UYGULAMA.get().expect("native::baslat çağrılmadı")
}

/// Arayüz iş parçacığında `f`'i durumla çalıştırır (durum yoksa hiçbir şey yapmaz). Durum zaten
/// elimizdeyse (bir geri çağrı başka bir geri çağrıyı tetiklediyse) iş bir sonraki tura kalır;
/// yoksa RefCell iki kere ödünç alınıp patlardı.
pub(crate) fn durumla(f: impl FnOnce(&mut Durum) + 'static) {
    DURUM.with(|d| match d.try_borrow_mut() {
        Ok(mut d) => {
            if let Some(d) = d.as_mut() {
                f(d);
            }
        }
        Err(_) => slint::Timer::single_shot(std::time::Duration::ZERO, move || durumla(f)),
    });
}

/// Başka bir iş parçacığından arayüze iş yollar. Döngü daha kurulmadıysa sıraya koyar.
fn gonder(is: Is) {
    let mut sira = BEKLEYEN.lock().unwrap();
    if !HAZIR.load(Ordering::SeqCst) {
        sira.push(is);
        return;
    }
    drop(sira);
    let _ = slint::invoke_from_event_loop(move || isle(is));
}

fn isle(is: Is) {
    match is {
        Is::Olay(ev) => durumla(|d| d.olay(ev)),
        Is::Goster => durumla(|d| d.goster()),
        Is::EkipDegisti => durumla(|d| d.ekip_degisti()),
        Is::Yenile => durumla(|d| d.yeniden_yukle()),
        Is::Guncelleme(g) => durumla(|d| d.guncelleme(g)),
        Is::Gizle => durumla(|d| d.sakla()),
        Is::Don(geo, klasor, uyeler) => durumla(move |d| d.don(geo, klasor, uyeler)),
        Is::Bildir(yazi, anahtar) => durumla(move |d| d.bildir(yazi, 0, None, anahtar)),
        Is::SesDurum(m, s) => {
            MIK_KAPALI.store(m, Ordering::SeqCst);
            SAGIR.store(s, Ordering::SeqCst);
            durumla(|d| d.ciz_iste());
        }
    }
}

/// Açılışta bir kere: arayüz iş parçacığını kurar. `goster` false ise pencere açılmaz (tepside başlar).
pub fn baslat(app: &AppHandle, goster_: bool) {
    let _ = UYGULAMA.set(app.clone());
    // Linux: GTK'nın X hata yakalayıcısını winit'ten önce sakla (bkz. x11hata.rs).
    #[cfg(target_os = "linux")]
    x11hata::gtk_yakala();
    if goster_ {
        BEKLEYEN.lock().unwrap().push(Is::Goster);
    }
    std::thread::Builder::new()
        .name("arayuz".into())
        .spawn(|| {
            ceviri::yukle();
            if let Err(e) = slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select() {
                hatalar::ekle("uygulama", &format!("Pencere sistemi kurulamadı: {e}"));
                return;
            }
            DURUM.with(|d| *d.borrow_mut() = Some(Durum::new()));
            // Sıradakileri döngü başlar başlamaz işle; HAZIR'ı kilit altında açıyoruz ki arada olay kaçmasın.
            let _ = slint::invoke_from_event_loop(|| {
                let birikmis = {
                    let mut sira = BEKLEYEN.lock().unwrap();
                    HAZIR.store(true, Ordering::SeqCst);
                    std::mem::take(&mut *sira)
                };
                for is in birikmis {
                    isle(is);
                }
            });
            if let Err(e) = slint::run_event_loop_until_quit() {
                hatalar::ekle("uygulama", &format!("Pencere döngüsü durdu: {e}"));
            }
        })
        .expect("arayüz iş parçacığı açılamadı");
    guncelleme::baslat(app);
}

/// Motor olayı (profile.rs'teki yönlendiriciden).
pub fn olay(ev: &EngineEvent) {
    gonder(Is::Olay(ev.clone()));
}

/// Pencereyi gösterir; kapatılmışsa yeniden kurar.
pub fn goster() {
    gonder(Is::Goster);
}

/// Ekip değişti (motor yeni profille açıldı): durumu sıfırla, yeniden yükle.
/// Windows'un pencere açılış/kapanış animasyonunu bu pencerede kapatır: canlı ve yerel pencere yer
/// değiştirirken iki ayrı pencere açılıp kapanıyormuş gibi kayıp gelme animasyonu görünmesin.
#[cfg(windows)]
pub fn gecis_animasyonu_kapat(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    let on: i32 = 1;
    // SAFETY: geçerli pencere tutamacı, 4 baytlık BOOL; hata olursa (eski Windows) animasyon kalır, o kadar.
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(hwnd as *mut _), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const i32 as *const _, 4);
    }
}

/// Aynısı yerel (Slint) pencere için; winit penceresi daha kurulmadıysa bir şey yapmaz.
#[cfg(windows)]
pub fn gecis_kapat_slint(w: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    w.with_winit_window(|w| {
        if let Ok(h) = w.window_handle() {
            if let RawWindowHandle::Win32(h) = h.as_raw() {
                gecis_animasyonu_kapat(h.hwnd.get());
            }
        }
    });
}

/// Canlı pencere öne geçti: yereli gizle (bileşen bir süre bekler, sonra bellek döner).
pub fn gizle() {
    gonder(Is::Gizle);
}

/// Canlı pencereden yerelde de olan bir ekrana dönüldü: yereli o pencerenin yerinde aç.
pub fn don(geo: Option<Geo>, klasor: Option<uuid::Uuid>, uyeler: Option<bool>) {
    gonder(Is::Don(geo, klasor, uyeler));
}

/// Canlı pencere (gizliyken bile) yerelde kısa bir bildirim göstersin, mesela mikrofon kapandı.
pub fn bildir(yazi: String, anahtar: Option<String>) {
    gonder(Is::Bildir(yazi, anahtar));
}

/// Canlıdaki mikrofon/kulaklık hâli; yereldeki ses düğmeleri bunu gösteriyor.
pub static MIK_KAPALI: AtomicBool = AtomicBool::new(false);
pub static SAGIR: AtomicBool = AtomicBool::new(false);

pub fn ses_durum(mikrofon_kapali: bool, sagir: bool) {
    gonder(Is::SesDurum(mikrofon_kapali, sagir));
}

pub fn ekip_degisti() {
    gonder(Is::EkipDegisti);
}

/// Ayarlar ya da ekip canlı pencerede değişti; yeniden oku.
pub fn yenile() {
    gonder(Is::Yenile);
}

pub(crate) fn guncelleme_durumu(g: guncelleme::Durum) {
    gonder(Is::Guncelleme(g));
}

/// Canlı penceredeki dil seçimi native tarafa da geçsin.
pub fn native_dil(dil: String) {
    ceviri::degistir(dil == "en");
    let _ = slint::invoke_from_event_loop(|| durumla(|d| d.dil_degisti()));
}

/// Canlı pencere bir şey değiştirdi (klasör eklendi, ayar değişti...): native taraf yeniden okusun.
pub fn native_yenile() {
    yenile();
}
