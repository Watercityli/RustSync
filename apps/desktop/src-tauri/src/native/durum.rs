//! Arayüzün durumu: motor olaylarından ve komutlardan gelen her şey burada. Web tarafındaki
//! state.svelte.ts'in native karşılığı. Sadece arayüz iş parçacığında yaşıyor, kilit yok.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rustsync_core::engine::{FolderSize, TeamDto};
use rustsync_core::protocol::Transfer;
use rustsync_core::store::{CommitInfo, Skipped};
use rustsync_core::engine::{EngineEvent, FolderState};
use slint::{ComponentHandle, VecModel};
use uuid::Uuid;

use super::ceviri::{t, tv};
use super::{bicim, eylem, guncelleme, AnaPencere};
use crate::profile::ProfileDto;

/// Aynı anda en fazla bu kadar bildirim görünür.
const EN_COK_BILDIRIM: usize = 4;

pub struct KlasorBilgi {
    pub id: Uuid,
    pub ad: String,
    pub yol: String,
    pub bekleme: u64,
    pub otomatik: bool,
}

#[derive(Clone)]
pub enum Eylem {
    Sohbet,
    Hatalar,
    HaricTut { klasor: Uuid, kural: String },
    HaricSec(Uuid),
}

pub struct Not {
    pub id: i32,
    pub anahtar: Option<String>,
    pub yazi: String,
    /// 0 bilgi, 1 uyarı, 2 hata, 3 başarı, 4 senkron
    pub ton: i32,
    pub eylem: Option<(String, Eylem)>,
    pub bitis: Instant,
}

/// Slint modelleri pencereden bağımsız tutuluyor; pencere yeniden kurulunca aynıları bağlanıyor.
#[derive(Default)]
pub struct Modeller {
    pub klasorler: Rc<VecModel<super::KlasorOge>>,
    pub profiller: Rc<VecModel<super::ProfilOge>>,
    pub paylasilanlar: Rc<VecModel<super::PaylasilanOge>>,
    pub uyeler: Rc<VecModel<super::UyeOge>>,
    pub sestekiler: Rc<VecModel<super::SesteOge>>,
    pub bildirimler: Rc<VecModel<super::Bildirim>>,
    pub atlananlar: Rc<VecModel<super::AtlananOge>>,
    pub akranlar: Rc<VecModel<super::AkranOge>>,
    pub son: Rc<VecModel<super::DegisiklikOge>>,
    pub kilitler: Rc<VecModel<super::KilitOge>>,
}

pub struct Durum {
    pub pencere: Option<AnaPencere>,
    pub m: Modeller,
    pub hazir: bool,
    pub klasorler: Vec<KlasorBilgi>,
    pub ekip: Option<TeamDto>,
    pub durumlar: HashMap<Uuid, FolderState>,
    pub aktarimlar: HashMap<Uuid, Transfer>,
    pub atlananlar: HashMap<Uuid, Vec<Skipped>>,
    /// Gönderime kalan sürenin bittiği an ve toplam bekleme (kadran için).
    pub bitisler: HashMap<Uuid, (Instant, u64)>,
    pub duraklat: Option<Option<i64>>,
    pub teklifler: Vec<(Uuid, String)>,
    pub notlar: Vec<Not>,
    sira: i32,
    pub okunmamis: i32,
    pub anilma: bool,
    sohbet_sayac: HashMap<String, usize>,
    pub profiller: Vec<ProfileDto>,
    pub secili: Option<Uuid>,
    pub gorunum: i32,
    pub gecis: Option<String>,
    pub guncelleme: guncelleme::Durum,
    /// Seçili klasörün son değişiklikleri ve boyutu (Pano).
    pub son: Vec<CommitInfo>,
    pub boyut: Option<FolderSize>,
    son_anahtar: Option<(Uuid, String)>,
    gurultu: HashMap<Uuid, BTreeSet<String>>,
    gurultu_gosterilen: HashSet<String>,
    gurultu_bekliyor: bool,
    pub uyeler_acik: bool,
    pub paylasilan_goster: bool,
    pub yeni_hata: i32,
    cizim_bekliyor: bool,
    /// Seçili klasörün boyutu en son ne zaman ölçüldü (sık ölçüp diski gezmeyelim).
    boyut_olculdu: Option<Instant>,
    /// Atlanan ölçüm için sonraya kurulmuş sayaç var mı.
    boyut_sonra: bool,
    /// Pencere gizliyken gelen değişiklik: gösterirken bir kere çizilecek.
    kirli: bool,
    ekip_bekliyor: bool,
    saat: Option<slint::Timer>,
    /// Canlı pencere öne gelince yerel gizlenip bekliyor; her gizlenişte artıyor (bkz. `sakla`).
    sakla_nesil: u64,
    tik: u32,
}

impl Durum {
    pub fn new() -> Self {
        Durum {
            pencere: None,
            m: Modeller::default(),
            hazir: false,
            klasorler: vec![],
            ekip: None,
            durumlar: HashMap::new(),
            aktarimlar: HashMap::new(),
            atlananlar: HashMap::new(),
            bitisler: HashMap::new(),
            duraklat: None,
            teklifler: vec![],
            notlar: vec![],
            sira: 0,
            okunmamis: 0,
            anilma: false,
            sohbet_sayac: HashMap::new(),
            profiller: vec![],
            secili: None,
            gorunum: 0,
            gecis: None,
            guncelleme: guncelleme::son(),
            son: vec![],
            boyut: None,
            son_anahtar: None,
            gurultu: HashMap::new(),
            gurultu_gosterilen: HashSet::new(),
            gurultu_bekliyor: false,
            uyeler_acik: true,
            paylasilan_goster: false,
            yeni_hata: super::hatalar::sayi() as i32,
            cizim_bekliyor: false,
            boyut_olculdu: None,
            boyut_sonra: false,
            kirli: false,
            ekip_bekliyor: false,
            saat: None,
            sakla_nesil: 0,
            tik: 0,
        }
        .yuklendi()
    }

    fn yuklendi(mut self) -> Self {
        self.yeniden_yukle();
        self
    }

    // ---- pencere ----

    pub fn goster(&mut self) {
        if self.pencere.is_none() {
            let p = match AnaPencere::new() {
                Ok(p) => p,
                Err(e) => {
                    super::hatalar::ekle("uygulama", &format!("Pencere açılamadı: {e}"));
                    return;
                }
            };
            eylem::bagla(&p, &self.m);
            p.window().on_close_requested(|| {
                super::durumla(|d| d.kapat());
                slint::CloseRequestResponse::HideWindow
            });
            // Klasörü pencereye sürükleyip bırakma: winit olaylarını Slint'ten önce yakalıyoruz.
            {
                use slint::winit_030::winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
                use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
                let zayif = p.as_weak();
                // Ctrl+Shift+1..9 ekip değiştirir (web'deki gibi). Slint olayı tuşun yazdığı harfi veriyor,
                // Shift'le "!" "'" gibi klavyeye göre değişiyor; o yüzden fiziksel tuşa winit'ten bakıyoruz.
                let mut tuslar = ModifiersState::empty();
                p.window().on_winit_window_event(move |_, olay| {
                    match olay {
                        WindowEvent::ModifiersChanged(m) => tuslar = m.state(),
                        WindowEvent::KeyboardInput { event, .. }
                            if event.state.is_pressed() && !event.repeat && tuslar.control_key() && tuslar.shift_key() && !tuslar.alt_key() =>
                        {
                            let PhysicalKey::Code(k) = event.physical_key else { return EventResult::Propagate };
                            let sira = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9]
                                .iter()
                                .position(|d| *d == k);
                            if let Some(i) = sira {
                                super::durumla(move |d| {
                                    if let Some(p) = d.profiller.get(i) {
                                        eylem::ekip_sec(p.id.clone());
                                    }
                                });
                                return EventResult::PreventDefault;
                            }
                            return EventResult::Propagate;
                        }
                        _ => {}
                    }
                    let perde = |acik: bool| {
                        if let Some(p) = zayif.upgrade() {
                            p.global::<super::Kabuk>().set_surukleniyor(acik);
                        }
                    };
                    match olay {
                        WindowEvent::HoveredFile(_) => perde(true),
                        WindowEvent::HoveredFileCancelled => perde(false),
                        WindowEvent::DroppedFile(yol) => {
                            perde(false);
                            // Ekip yokken paylaşacak yer yok; sessizce geç.
                            if zayif.upgrade().is_some_and(|p| p.global::<super::Kabuk>().get_ekipte()) {
                                eylem::birakildi(yol.clone());
                            }
                        }
                        _ => return EventResult::Propagate,
                    }
                    EventResult::PreventDefault
                });
            }
            // Daha önce açıktıysa (ya da canlı pencere başka yere taşındıysa) aynı yerde açılsın.
            if let Some(g) = *super::GEO.lock().unwrap() {
                let w = p.window();
                if g.buyuk {
                    w.set_maximized(true);
                } else {
                    w.set_position(slint::PhysicalPosition::new(g.x, g.y));
                    w.set_size(slint::PhysicalSize::new(g.w, g.h));
                }
            }
            self.pencere = Some(p);
            self.kirli = false;
            self.ciz();
        } else if std::mem::take(&mut self.kirli) {
            self.ciz();
        }
        let Some(p) = &self.pencere else { return };
        let _ = p.show();
        // Windows'un açılış/kapanış animasyonu kapalı: canlı pencereyle yer değiştirirken iki ayrı pencere
        // açılıp kapanıyor gibi görünmesin. winit penceresi ilk gösterişte bir tur sonra hazır oluyor.
        #[cfg(windows)]
        {
            super::gecis_kapat_slint(p.window());
            slint::Timer::single_shot(Duration::from_millis(50), || {
                super::durumla(|d| {
                    if let Some(p) = &d.pencere {
                        super::gecis_kapat_slint(p.window());
                    }
                })
            });
        }
        super::geo_yaz(true, self.geo());
        #[cfg(target_os = "linux")]
        super::x11hata::pencere_icin(p.window());
        eylem::one_getir(p);
        if self.saat.is_none() {
            let saat = slint::Timer::default();
            saat.start(slint::TimerMode::Repeated, Duration::from_secs(1), || super::durumla(|d| d.saniye()));
            self.saat = Some(saat);
        }
    }

    /// Canlı pencere öne geldi: yerel sadece gizlenir, bileşen 10 dakika bekler. Eskiden hemen bırakılıyordu;
    /// Genel'e dönünce pencere baştan kuruluyordu, "bir pencere kapanıp diğeri açılıyor" gibi görünüyordu.
    /// Düşük bellek modunda eskisi gibi hemen bırakılır.
    pub fn sakla(&mut self) {
        if crate::low_mem_mode() {
            return self.kapat();
        }
        let geo = self.geo();
        super::geo_yaz(false, geo);
        if let Some(p) = &self.pencere {
            let _ = p.hide();
        }
        self.saat = None;
        self.sakla_nesil = self.sakla_nesil.wrapping_add(1);
        let n = self.sakla_nesil;
        slint::Timer::single_shot(Duration::from_secs(600), move || {
            super::durumla(move |d| {
                if d.sakla_nesil == n && d.pencere.as_ref().is_some_and(|p| !p.window().is_visible()) {
                    d.pencere = None;
                }
            })
        });
    }

    /// Pencere kapandı: gizle, sonra bileşeni bırak (bellek geri dönsün). Durum korunur.
    pub fn kapat(&mut self) {
        let geo = self.geo();
        super::geo_yaz(false, geo);
        if let Some(p) = &self.pencere {
            let _ = p.hide();
        }
        self.saat = None;
        // Kapatma isteğinin içindeyken bileşeni düşürmeyelim; bir sonraki turda.
        slint::Timer::single_shot(Duration::from_millis(0), || {
            super::durumla(|d| {
                if d.pencere.as_ref().is_some_and(|p| !p.window().is_visible()) {
                    d.pencere = None;
                }
            })
        });
    }

    /// Pencerenin şu anki yeri; pencere yoksa ya da görünmüyorsa `None`.
    pub fn geo(&self) -> Option<super::Geo> {
        let p = self.pencere.as_ref()?;
        // her saniye ve geçiş anında burası okunuyor; üye paneli hâlini de buradan kaydedelim
        super::UYELER.store(p.global::<super::Kabuk>().get_uyeler_acik(), std::sync::atomic::Ordering::SeqCst);
        let w = p.window();
        if !w.is_visible() || w.is_minimized() {
            return None;
        }
        let (k, b) = (w.position(), w.size());
        Some(super::Geo { x: k.x, y: k.y, w: b.width, h: b.height, buyuk: w.is_maximized() })
    }

    /// Canlı pencereden dönüş: önce yeri ayarla, sonra göster (bir an başka yerde görünmesin).
    pub fn don(&mut self, geo: Option<super::Geo>, klasor: Option<Uuid>, uyeler: Option<bool>) {
        if let Some(k) = klasor {
            if self.klasorler.iter().any(|f| f.id == k) {
                self.sec(k);
            }
        }
        let yerlestir = |d: &Durum| {
            let (Some(g), Some(p)) = (geo, &d.pencere) else { return };
            let w = p.window();
            if g.buyuk {
                w.set_maximized(true);
            } else {
                w.set_maximized(false);
                w.set_position(slint::PhysicalPosition::new(g.x, g.y));
                w.set_size(slint::PhysicalSize::new(g.w, g.h));
            }
        };
        if self.pencere.is_none() {
            self.goster();
            yerlestir(self);
        } else {
            yerlestir(self);
            self.goster();
        }
        // canlı pencerede üye paneli nasıl bırakıldıysa öyle kalsın
        if let (Some(u), Some(p)) = (uyeler, &self.pencere) {
            p.global::<super::Kabuk>().set_uyeler_acik(u);
            super::UYELER.store(u, std::sync::atomic::Ordering::SeqCst);
        }
        // winit yeni pencerenin yerini ilk turda bazen kendi seçiyor; bir tur sonra bir kere daha.
        slint::Timer::single_shot(Duration::from_millis(30), move || {
            super::durumla(move |d| {
                let (Some(g), Some(p)) = (geo, &d.pencere) else { return };
                if !g.buyuk {
                    let w = p.window();
                    w.set_position(slint::PhysicalPosition::new(g.x, g.y));
                    w.set_size(slint::PhysicalSize::new(g.w, g.h));
                }
            })
        });
    }

    fn saniye(&mut self) {
        self.tik = self.tik.wrapping_add(1);
        if let Some(g) = self.geo() {
            super::geo_yaz(true, Some(g));
        }
        // winit penceresi show()'dan sonra döngüde kuruluyor; bağlantısını ilk fırsatta tanıt.
        #[cfg(target_os = "linux")]
        if !super::x11hata::hazir() {
            if let Some(p) = &self.pencere {
                super::x11hata::pencere_icin(p.window());
            }
        }
        let simdi = Instant::now();
        let once = self.notlar.len();
        self.notlar.retain(|n| n.bitis > simdi);
        // Geri sayım varken her saniye, yoksa "x dk önce" yazıları için yarım dakikada bir çiz.
        if once != self.notlar.len() || !self.bitisler.is_empty() || self.tik % 30 == 0 {
            self.ciz_iste();
        }
    }

    /// Çizimi biriktirir: art arda gelen olaylar tek çizime iner.
    pub fn ciz_iste(&mut self) {
        if self.cizim_bekliyor || self.pencere.is_none() {
            return;
        }
        // Tepsideyken (pencere gizli) uzun bir aktarımda her olay grubu görünmeyen pencereyi baştan
        // dolduruyordu; boşuna işlemci. Gizliyken sadece not alıyoruz, açılırken bir kere çiziyoruz.
        if self.pencere.as_ref().is_some_and(|p| !p.window().is_visible()) {
            self.kirli = true;
            return;
        }
        self.cizim_bekliyor = true;
        slint::Timer::single_shot(Duration::from_millis(40), || {
            super::durumla(|d| {
                d.cizim_bekliyor = false;
                d.ciz();
            })
        });
    }

    pub fn dil_degisti(&mut self) {
        if let Some(p) = &self.pencere {
            p.global::<super::Dil>().set_dil(if super::ceviri::ingilizce() { 1 } else { 0 });
        }
        self.ciz_iste();
    }

    // ---- yükleme ----

    /// Ayarları, ekibi, duraklatmayı ve ekip listesini motordan yeniden okur.
    pub fn yeniden_yukle(&mut self) {
        eylem::arka(
            async {
                let Some(e) = eylem::motor() else { return None };
                let ayar = e.settings();
                let klasorler = ayar
                    .folders
                    .into_iter()
                    .map(|f| KlasorBilgi {
                        id: f.id,
                        ad: f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                        yol: f.path.to_string_lossy().into_owned(),
                        bekleme: f.debounce_secs,
                        otomatik: f.auto_sync,
                    })
                    .collect::<Vec<_>>();
                Some((klasorler, e.team(), e.pause_state()))
            },
            |d, r| match r {
                Some((klasorler, ekip, duraklat)) => {
                    d.klasorler = klasorler;
                    d.ekip = ekip;
                    d.duraklat = duraklat;
                    d.hazir = true;
                    if !d.secili.is_some_and(|s| d.klasorler.iter().any(|k| k.id == s)) {
                        d.secili = d.klasorler.first().map(|k| k.id);
                    }
                    // Paylaşılan klasöre katıldıysak teklif listesinden düşsün.
                    let var: HashSet<Uuid> = d.klasorler.iter().map(|k| k.id).collect();
                    d.teklifler.retain(|(f, _)| !var.contains(f));
                    d.son_yenile(false);
                    d.ciz_iste();
                }
                // Motor henüz yok (açılış ya da ekip değişimi): biraz sonra tekrar.
                None => {
                    slint::Timer::single_shot(Duration::from_millis(400), || super::durumla(|d| d.yeniden_yukle()));
                }
            },
        );
        self.profilleri_yukle();
    }

    pub fn profilleri_yukle(&mut self) {
        use tauri::Manager;
        let p = crate::profile::list_profiles(super::app().state());
        self.profiller = p.profiles;
        self.ciz_iste();
    }

    /// Takım olayları sık gelebilir; en fazla saniyede birkaç kez oku.
    fn ekibi_yakinda_yenile(&mut self) {
        if self.ekip_bekliyor {
            return;
        }
        self.ekip_bekliyor = true;
        slint::Timer::single_shot(Duration::from_millis(250), || {
            super::durumla(|d| {
                d.ekip_bekliyor = false;
                d.yeniden_yukle();
            })
        });
    }

    /// Pano için seçili klasörün son değişiklikleri ve boyutu. Sadece durum türü değişince yenilenir.
    pub fn son_yenile(&mut self, zorla: bool) {
        let Some(id) = self.secili else {
            self.son.clear();
            self.boyut = None;
            return;
        };
        let anahtar = durum_anahtari(self.durumlar.get(&id));
        if !zorla && self.son_anahtar.as_ref() == Some(&(id, anahtar.clone())) {
            return;
        }
        let baska = self.son_anahtar.as_ref().map(|a| a.0) != Some(id);
        if baska {
            self.son.clear();
            self.boyut = None;
        }
        // Boyut ölçmek bütün klasörü ve geçmişi geziyor. Eskiden durum her değişince (yazarken birkaç
        // saniyede bir) ölçülüyordu; büyük klasörde disk boşuna dönüyordu. Artık başka klasöre geçince,
        // elle yenileyince ya da en az 30 saniye aradan sonra ölçüyoruz.
        let olc = zorla || baska || self.boyut_olculdu.is_none_or(|t| t.elapsed() >= Duration::from_secs(30));
        if olc {
            self.boyut_olculdu = Some(Instant::now());
        } else if !self.boyut_sonra {
            // Atladık ama son hâli de görünsün: süre dolunca bir kere daha ölç.
            self.boyut_sonra = true;
            let kalan = self.boyut_olculdu.map_or(Duration::ZERO, |t| Duration::from_secs(30).saturating_sub(t.elapsed()));
            slint::Timer::single_shot(kalan, move || {
                super::durumla(move |d| {
                    d.boyut_sonra = false;
                    if d.secili == Some(id) && d.pencere.is_some() {
                        d.son_yenile(true);
                    }
                })
            });
        }
        self.son_anahtar = Some((id, anahtar));
        eylem::arka(
            async move {
                let Some(e) = eylem::motor() else { return None };
                let h = e.history(id, 8).await.ok();
                let b = if olc { e.folder_size(id).await.ok() } else { None };
                Some((h, b))
            },
            move |d, r| {
                if d.secili != Some(id) {
                    return;
                }
                if let Some((h, b)) = r {
                    if let Some(h) = h {
                        d.son = h;
                    }
                    d.boyut = b.or(d.boyut.take());
                }
                d.ciz_iste();
            },
        );
    }

    pub fn sec(&mut self, id: Uuid) {
        if self.secili != Some(id) {
            self.secili = Some(id);
            self.son_yenile(true);
        }
        self.gorunum = 0;
        self.ciz_iste();
    }

    /// Motor yeni ekiple açıldı: önceki ekibin bütün durumunu bırak, yenisini yükle.
    pub fn ekip_degisti(&mut self) {
        self.durumlar.clear();
        self.bitisler.clear();
        self.aktarimlar.clear();
        self.atlananlar.clear();
        self.teklifler.clear();
        self.okunmamis = 0;
        self.anilma = false;
        self.sohbet_sayac.clear();
        self.secili = None;
        self.gorunum = 0;
        self.son.clear();
        self.boyut = None;
        self.son_anahtar = None;
        self.ekip = None;
        self.klasorler.clear();
        self.hazir = false;
        self.gecis = None;
        self.yeniden_yukle();
        self.ciz_iste();
    }

    pub fn guncelleme(&mut self, g: guncelleme::Durum) {
        self.guncelleme = g;
        self.ciz_iste();
    }

    // ---- bildirimler ----

    /// Bildirim gösterir. `anahtar` verilirse aynı anahtarlı eskisinin yerine geçer (yığılmaz).
    pub fn bildir(&mut self, yazi: String, ton: i32, eylem: Option<(String, Eylem)>, anahtar: Option<String>) {
        if ton == 2 {
            super::hatalar::ekle("uygulama", &yazi);
            self.yeni_hata += 1;
        }
        // Rust'tan gelen hata metinleri Türkçe; İngilizce seçiliyse ekranda çevrilmiş hali görünsün.
        let yazi = if ton == 2 { super::ceviri::hata(&yazi) } else { yazi };
        let sure = if eylem.is_some() { 12 } else if ton == 2 { 9 } else { 6 };
        let bitis = Instant::now() + Duration::from_secs(sure);
        if let Some(n) = anahtar.as_ref().and_then(|a| self.notlar.iter_mut().find(|n| n.anahtar.as_ref() == Some(a))) {
            n.yazi = yazi;
            n.ton = ton;
            n.eylem = eylem;
            n.bitis = bitis;
        } else {
            self.sira += 1;
            self.notlar.push(Not { id: self.sira, anahtar, yazi, ton, eylem, bitis });
            while self.notlar.len() > EN_COK_BILDIRIM {
                self.notlar.remove(0);
            }
        }
        self.ciz_iste();
    }

    pub fn bildirimi_kapat(&mut self, id: i32) {
        self.notlar.retain(|n| n.id != id);
        self.ciz_iste();
    }

    fn anahtarli_kapat(&mut self, anahtar: &str) {
        self.notlar.retain(|n| n.anahtar.as_deref() != Some(anahtar));
    }

    fn klasor_adi(&self, id: Uuid) -> Option<&str> {
        self.klasorler.iter().find(|k| k.id == id).map(|k| k.ad.as_str())
    }

    // ---- motor olayları ----

    pub fn olay(&mut self, ev: EngineEvent) {
        match ev {
            EngineEvent::State { folder, state } => {
                if !matches!(state, FolderState::Syncing) {
                    self.aktarimlar.remove(&folder);
                }
                if let FolderState::Waiting { remaining_secs } = state {
                    let bitis = Instant::now() + Duration::from_secs(remaining_secs);
                    let eski = self.bitisler.get(&folder).map(|x| x.0);
                    let fark = eski.map(|e| if e > bitis { e - bitis } else { bitis - e });
                    if fark.is_none_or(|f| f > Duration::from_millis(900)) {
                        let toplam = self.klasorler.iter().find(|k| k.id == folder).map(|k| k.bekleme).unwrap_or(20).max(remaining_secs);
                        self.bitisler.insert(folder, (bitis, toplam));
                    }
                } else {
                    self.bitisler.remove(&folder);
                }
                self.durumlar.insert(folder, state);
                if self.secili == Some(folder) {
                    self.son_yenile(false);
                }
            }
            EngineEvent::PeerOnline { .. } => {}
            EngineEvent::TeamChanged => self.ekibi_yakinda_yenile(),
            EngineEvent::Chat(m) => self.sohbet(m),
            EngineEvent::ChatChanged => {}
            EngineEvent::InviteAccepted { name } => {
                self.bildir(tv("{name} ekibe katıldı.", &[("name", &name)]), 3, None, None);
                self.ekibi_yakinda_yenile();
            }
            EngineEvent::InviteClosed { .. } => {}
            EngineEvent::NetHold { .. } => {}
            EngineEvent::ReadOnlyReverted { copies, .. } => {
                // İzleyiciyiz: değişiklik geri alındı, yazdığı kaybolmadı; söyleyelim.
                if let Some(c) = copies.first() {
                    self.bildir(tv("Bu klasörde dosya değiştirme iznin yok; değişikliğin geri alındı, yazdığın \"{copy}\" olarak duruyor.", &[("copy", c)]), 1, None, Some("salt-okunur".into()));
                }
            }
            EngineEvent::PauseChanged { paused, until } => {
                self.duraklat = paused.then_some(until);
                if !paused {
                    self.bildir(t("Senkron sürüyor; bekleyen değişiklikler gönderiliyor."), 4, None, Some("pause".into()));
                }
            }
            EngineEvent::FolderOffered { folder, name } => {
                if !self.teklifler.iter().any(|(f, _)| *f == folder) {
                    self.teklifler.push((folder, name));
                }
            }
            EngineEvent::Progress { folder, transfer } => {
                self.aktarimlar.insert(folder, transfer);
            }
            EngineEvent::Uploading { folder, paths, more } => {
                if !paths.is_empty() {
                    let dosyalar = dosyalari_anlat(&paths, more);
                    self.bildir(tv("{files} karşı tarafa yükleniyor…", &[("files", &dosyalar)]), 4, None, Some(format!("sync:{folder}")));
                }
            }
            EngineEvent::Delivered { folder, sent, sent_more, received, received_more } => {
                let mut parcalar = vec![];
                if !sent.is_empty() {
                    parcalar.push(tv("{files} karşıya yüklendi.", &[("files", &dosyalari_anlat(&sent, sent_more))]));
                }
                if !received.is_empty() {
                    parcalar.push(tv("{files} bu bilgisayara geldi.", &[("files", &dosyalari_anlat(&received, received_more))]));
                }
                let anahtar = format!("sync:{folder}");
                if parcalar.is_empty() {
                    self.anahtarli_kapat(&anahtar);
                } else {
                    let bitti = match self.klasor_adi(folder) {
                        Some(ad) => tv("{name}: senkron tamamlandı.", &[("name", ad)]),
                        None => t("Senkron tamamlandı."),
                    };
                    self.bildir(format!("{bitti} {}", parcalar.join(" ")), 3, None, Some(anahtar));
                }
            }
            EngineEvent::Skipped { folder, files } => {
                self.atlananlar.insert(folder, files);
            }
            EngineEvent::LargeFile { path, .. } => {
                let yol = path.to_string_lossy().replace('\\', "/");
                self.bildir(tv("{path} büyük bir dosya (50 MB üstü). Gönderilir ama her sürümü geçmişte yer kaplar.", &[("path", &yol)]), 1, None, None);
            }
            EngineEvent::NoisyFile { folder, path } => self.gurultulu(folder, path.to_string_lossy().replace('\\', "/")),
            EngineEvent::Pruned { removed, freed_bytes, .. } => {
                if removed > 0 {
                    let n = removed.to_string();
                    let b = bicim::boyut(freed_bytes);
                    self.bildir(tv("Eski sürümler temizlendi: {n} dosya sürümü, {size} yer açıldı.", &[("n", &n), ("size", &b)]), 0, None, None);
                }
            }
            EngineEvent::Error { message } => {
                super::hatalar::ekle("senkron", &message);
                self.yeni_hata += 1;
                // Hata listesine bir kere yazıldı; bildirim tekrar yazmasın.
                self.sira += 1;
                let bitis = Instant::now() + Duration::from_secs(9);
                self.notlar.push(Not { id: self.sira, anahtar: None, yazi: message, ton: 2, eylem: None, bitis });
                while self.notlar.len() > EN_COK_BILDIRIM {
                    self.notlar.remove(0);
                }
            }
        }
        self.ciz_iste();
    }

    fn sohbet(&mut self, m: rustsync_core::engine::ChatDto) {
        if m.mine {
            return;
        }
        // Canlı pencere açık ve görünürse mesajı orada okuyor; sayma.
        if eylem::canli_gorunur() {
            return;
        }
        self.okunmamis += 1;
        let yazi: String = if m.text.chars().count() > 90 { m.text.chars().take(90).collect::<String>() + "…" } else { m.text.clone() };
        if m.mentions_me {
            self.anilma = true;
            self.bildir(tv("{name} senden bahsetti: {text}", &[("name", &m.name), ("text", &yazi)]), 1, Some((t("Aç"), Eylem::Sohbet)), Some(format!("chat:mention:{}", m.id)));
            eylem::dikkat(self);
            return;
        }
        let anahtar = format!("chat:{}", m.from);
        let n = {
            let c = self.sohbet_sayac.entry(anahtar.clone()).or_insert(0);
            *c += 1;
            *c
        };
        let ek = if n > 1 { format!("  {}", tv("(+{n} mesaj)", &[("n", &(n - 1).to_string())])) } else { String::new() };
        self.bildir(format!("{}: {}{}", m.name, yazi, ek), 0, Some((t("Aç"), Eylem::Sohbet)), Some(anahtar));
    }

    /// Sohbet açıldı: okunmamışlar sıfırlanır.
    pub fn sohbet_okundu(&mut self) {
        self.okunmamis = 0;
        self.anilma = false;
        self.sohbet_sayac.clear();
        self.notlar.retain(|n| !n.anahtar.as_deref().is_some_and(|a| a.starts_with("chat:")));
        self.ciz_iste();
    }

    /// Sürekli değişen dosyaları birkaç saniye toplayıp tek, anlamlı bir öneriyle bildirir.
    fn gurultulu(&mut self, klasor: Uuid, yol: String) {
        self.gurultu.entry(klasor).or_default().insert(yol);
        if self.gurultu_bekliyor {
            return;
        }
        self.gurultu_bekliyor = true;
        slint::Timer::single_shot(Duration::from_millis(2500), || super::durumla(|d| d.gurultuyu_bildir()));
    }

    fn gurultuyu_bildir(&mut self) {
        self.gurultu_bekliyor = false;
        for (f, kume) in std::mem::take(&mut self.gurultu) {
            let yollar: Vec<String> = kume.into_iter().collect();
            let dir = ortak_klasor(&yollar);
            let anahtar = format!("noisy:{f}:{dir}:{}", if dir.is_empty() { yollar.join("|") } else { String::new() });
            if !self.gurultu_gosterilen.insert(anahtar) {
                continue;
            }
            let kural = if !dir.is_empty() {
                Some(format!("/{dir}/"))
            } else if yollar.len() == 1 {
                Some(format!("/{}", yollar[0]))
            } else {
                None
            };
            let n = yollar.len().to_string();
            let yazi = if !dir.is_empty() {
                tv("\"{dir}\" klasöründeki {n} dosya sürekli değişiyor (önbellek ya da geçici dosya olabilir). Senkrondan hariç tutmak ister misin?", &[("dir", &dir), ("n", &n)])
            } else if yollar.len() == 1 {
                tv("\"{path}\" sürekli değişiyor (önbellek ya da geçici dosya olabilir). Senkrondan hariç tutmak ister misin?", &[("path", &yollar[0])])
            } else {
                tv("{n} dosya sürekli değişiyor (önbellek ya da geçici dosya olabilir). Senkrondan hariç tutmak ister misin?", &[("n", &n)])
            };
            let eylem = match kural {
                Some(kural) => (t("Hariç tut"), Eylem::HaricTut { klasor: f, kural }),
                None => (t("Seç…"), Eylem::HaricSec(f)),
            };
            self.bildir(yazi, 1, Some(eylem), Some(format!("noisy:{f}")));
        }
    }

    /// Bildirimin düğmesine basıldı.
    pub fn bildirim_eylemi(&mut self, id: i32) {
        let Some(n) = self.notlar.iter().find(|n| n.id == id) else { return };
        let Some((_, e)) = n.eylem.clone() else { return };
        self.notlar.retain(|n| n.id != id);
        match e {
            Eylem::Sohbet => eylem::sohbet_ac(self),
            Eylem::Hatalar => eylem::hatalari_ac(self),
            Eylem::HaricTut { klasor, kural } => eylem::haric_tut(klasor, vec![kural]),
            Eylem::HaricSec(f) => eylem::canli_ac(&format!("klasor/{f}/haric")),
        }
        self.ciz_iste();
    }

    /// Kalan saniye (geri sayım).
    pub fn kalan(&self, id: Uuid) -> Option<u64> {
        self.bitisler.get(&id).map(|(b, _)| b.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64)
    }
}

/// Durumun türü (+ senkron anı): Pano bu değişince yenilenir.
pub fn durum_anahtari(s: Option<&FolderState>) -> String {
    match s {
        None => "yok".into(),
        Some(FolderState::Synced { at }) => format!("synced:{at}"),
        Some(s) => format!("{:?}", std::mem::discriminant(s)),
    }
}

/// Bir dosya listesini kısaca anlatır: tek dosyaysa adı, değilse "a.txt ve 3 dosya daha".
pub fn dosyalari_anlat(yollar: &[String], daha: usize) -> String {
    let ad = |p: &str| bicim::son_parca(p).to_string();
    let toplam = yollar.len() + daha;
    if toplam == 1 {
        return format!("\"{}\"", ad(&yollar[0]));
    }
    if toplam == 2 && yollar.len() == 2 {
        return tv("\"{a}\" ve \"{b}\"", &[("a", &ad(&yollar[0])), ("b", &ad(&yollar[1]))]);
    }
    tv("\"{a}\" ve {n} dosya daha", &[("a", &ad(&yollar[0])), ("n", &(toplam - 1).to_string())])
}

/// Yolların ortak üst klasörü ("a/b/c.txt", "a/b/d/e" → "a/b").
pub fn ortak_klasor(yollar: &[String]) -> String {
    let parcalar: Vec<Vec<&str>> = yollar
        .iter()
        .map(|p| {
            let v: Vec<&str> = p.split('/').collect();
            v[..v.len().saturating_sub(1)].to_vec()
        })
        .collect();
    let Some(ilk) = parcalar.first() else { return String::new() };
    let mut n = ilk.len();
    for p in &parcalar {
        let mut i = 0;
        while i < n && i < p.len() && p[i] == ilk[i] {
            i += 1;
        }
        n = i;
    }
    ilk[..n].join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ortak_klasor_bulur() {
        assert_eq!(ortak_klasor(&["a/b/c.txt".into(), "a/b/d/e".into()]), "a/b");
        assert_eq!(ortak_klasor(&["x.txt".into()]), "");
        assert_eq!(ortak_klasor(&["a/x".into(), "b/y".into()]), "");
        assert_eq!(ortak_klasor(&[]), "");
    }

    #[test]
    fn dosyalari_kisaca_anlatir() {
        assert_eq!(dosyalari_anlat(&["a/b.txt".into()], 0), "\"b.txt\"");
        assert_eq!(dosyalari_anlat(&["a.txt".into(), "c/d.md".into()], 0), "\"a.txt\" ve \"d.md\"");
        assert_eq!(dosyalari_anlat(&["a.txt".into()], 4), "\"a.txt\" ve 4 dosya daha");
    }
}
