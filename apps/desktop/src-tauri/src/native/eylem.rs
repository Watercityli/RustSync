//! Arayüzden gelen tıklamalar: Slint geri çağrıları burada motora ya da canlı pencereye bağlanıyor.

use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;

use rustsync_core::engine::Engine;
use slint::{ComponentHandle, ModelRc};
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use super::ceviri::{t, tv};
use super::durum::{Durum, Modeller};
use super::{app, durumla, AnaPencere, Dil, Kabuk, Klasor};

/// Motor henüz kurulmadıysa (açılışın ilk anları) çökmek yerine `None`; çağıran "bekle" der.
pub fn motor() -> Option<Engine> {
    app().try_state::<crate::profile::EngineSlot>()?.engine()
}

/// Arka planda (Tauri'nin tokio havuzunda) çalıştırır, sonucu arayüz iş parçacığında `sonra`ya verir.
pub fn arka<F, T>(is: F, sonra: impl FnOnce(&mut Durum, T) + Send + 'static)
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn(async move {
        let v = is.await;
        let _ = slint::invoke_from_event_loop(move || durumla(move |d| sonra(d, v)));
    });
}

/// Hata olursa bildirim gösteren kısa yol.
fn dene<F>(is: F)
where
    F: Future<Output = Result<(), String>> + Send + 'static,
{
    arka(is, |d, r| {
        if let Err(e) = r {
            d.bildir(e, 2, None, None);
        }
    });
}

fn uuid(s: &str) -> Option<Uuid> {
    Uuid::parse_str(s).ok()
}

pub fn canli_ac(rota: &str) {
    crate::canli_ac(app(), rota);
}

pub fn canli_gorunur() -> bool {
    app().get_webview_window("canli").is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

pub fn sohbet_ac(d: &mut Durum) {
    d.sohbet_okundu();
    canli_ac("sohbet");
}

pub fn hatalari_ac(d: &mut Durum) {
    d.yeni_hata = 0;
    canli_ac("hatalar");
    d.ciz_iste();
}

/// Görev çubuğunda yanıp sönsün (biri benden bahsetti).
pub fn dikkat(d: &Durum) {
    if let Some(p) = &d.pencere {
        use slint::winit_030::WinitWindowAccessor;
        p.window().with_winit_window(|w| w.request_user_attention(Some(slint::winit_030::winit::window::UserAttentionType::Informational)));
    }
}

pub fn one_getir(p: &AnaPencere) {
    use slint::winit_030::WinitWindowAccessor;
    p.window().with_winit_window(|w| {
        w.set_minimized(false);
        w.focus_window();
    });
}

/// Hariç tutma kuralları ekler (zaten varsa eklemez).
pub fn haric_tut(klasor: Uuid, kurallar: Vec<String>) {
    dene(async move {
        let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
        let dosya = rustsync_core::ignore::ignore_file_for(&e.folder_root(klasor).map_err(|e| e.to_string())?);
        let mut satirlar: Vec<String> = std::fs::read_to_string(&dosya).unwrap_or_default().lines().map(|s| s.to_string()).collect();
        for k in kurallar {
            let ters = format!("!{k}");
            satirlar.retain(|s| s.trim() != ters);
            if !satirlar.iter().any(|s| s.trim() == k) {
                satirlar.push(k);
            }
        }
        std::fs::write(&dosya, satirlar.join("\n") + "\n").map_err(|e| e.to_string())?;
        Ok(())
    });
}

/// Klasör seçtirip ekiple paylaşır.
fn paylas() {
    app().dialog().file().set_title(t("Paylaşılacak klasörü seç")).pick_folder(|secilen| {
        let Some(yol) = secilen.and_then(|p| p.into_path().ok()) else { return };
        paylas_yol(yol);
    });
}

pub fn paylas_yol(yol: PathBuf) {
    arka(
        async move {
            let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
            let slot = app().try_state::<crate::profile::EngineSlot>().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
            crate::profile::check_folder_free(&slot, &yol)?;
            let id = e.add_folder(yol.clone(), true, None).await.map_err(|e| e.to_string())?;
            Ok::<_, String>((id, yol))
        },
        |d, r| match r {
            Ok((id, yol)) => {
                let ad = yol.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                d.bildir(tv("\"{name}\" ekiple paylaşıldı.", &[("name", &ad)]), 3, None, None);
                d.secili = Some(id);
                d.gorunum = 0;
                d.yeniden_yukle();
            }
            Err(e) => {
                let e = if e.contains("klasör değil") || e.contains("Not a directory") { t("Sadece klasör sürükleyebilirsin.") } else { e };
                d.bildir(e, 2, None, None);
            }
        },
    );
}

/// Ekipte paylaşılan bir klasöre katılır: nereye indirileceğini sorar.
fn katil(id: Uuid) {
    app().dialog().file().set_title(t("Klasörün kurulacağı yeri seç")).pick_folder(move |secilen| {
        let Some(ust) = secilen.and_then(|p| p.into_path().ok()) else { return };
        arka(
            async move {
                let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
                e.join_shared(id, ust).await.map_err(|e| e.to_string())
            },
            move |d, r| match r {
                Ok(yer) => {
                    d.teklifler.retain(|(f, _)| *f != id);
                    let ad = yer.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    d.bildir(tv("\"{name}\" klasörüne katıldın; dosyalar iniyor.", &[("name", &ad)]), 3, None, None);
                    d.secili = Some(id);
                    d.yeniden_yukle();
                }
                Err(e) => d.bildir(e, 2, None, None),
            },
        );
    });
}

/// Kilitlenecek dosyayı seçtirir: seçili klasörün içinden olmalı.
fn kilitle(d: &Durum) {
    let Some(k) = d.secili.and_then(|s| d.klasorler.iter().find(|k| k.id == s)) else { return };
    let (id, kok) = (k.id, k.yol.clone());
    app().dialog().file().set_title(t("Kilitlenecek dosyayı seç")).set_directory(&kok).pick_file(move |secilen| {
        let Some(tam) = secilen.and_then(|p| p.into_path().ok()) else { return };
        let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_string();
        let kok = norm(&kok) + "/";
        let tam = norm(&tam.to_string_lossy());
        if !tam.to_lowercase().starts_with(&kok.to_lowercase()) {
            let _ = slint::invoke_from_event_loop(|| durumla(move |d| d.bildir(t("Sadece bu klasörün içindeki dosyalar kilitlenebilir."), 2, None, None)));
            return;
        }
        let rel = tam[kok.len()..].to_string();
        arka(
            async move {
                let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
                e.lock_file(id, &rel).await.map_err(|e| e.to_string())
            },
            |d, r| {
                if let Err(e) = r {
                    d.bildir(e, 2, None, None);
                }
                d.yeniden_yukle();
            },
        );
    });
}

fn kilidi_ac(klasor: Uuid, yol: String) {
    arka(
        async move {
            let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
            e.unlock_file(klasor, &yol).await.map_err(|e| e.to_string())
        },
        |d, r| {
            if let Err(e) = r {
                d.bildir(e, 2, None, None);
            }
            d.yeniden_yukle();
        },
    );
}

fn senkronla(id: Uuid) {
    tauri::async_runtime::spawn(async move {
        if let Some(e) = motor() {
            e.sync_now(id).await;
        }
    });
}

fn otomatik_degistir(d: &Durum, id: Uuid) {
    let Some(k) = d.klasorler.iter().find(|k| k.id == id) else { return };
    let ac = !k.otomatik;
    arka(
        async move {
            let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
            e.set_auto_sync(id, ac).await.map_err(|e| e.to_string())
        },
        |d, r| {
            if let Err(e) = r {
                d.bildir(e, 2, None, None);
            }
            d.yeniden_yukle();
        },
    );
}

fn klasoru_ac(id: Uuid) {
    dene(async move { crate::commands::open_folder(crate::profile::CurEngine(motor().ok_or("Ekip değiştiriliyor")?), id.to_string()) });
}

/// Klasör sekmesinin canlı penceredeki rota adı (0 Genel yerelde, rotası yok).
fn sekme_adi(i: i32) -> Option<&'static str> {
    Some(match i {
        1 => "dosyalar",
        2 => "gecmis",
        3 => "cakisma",
        4 => "secici",
        5 => "haric",
        6 => "silinenler",
        _ => return None,
    })
}

fn klasor_islem(d: &mut Durum, id: Uuid, islem: &str) {
    match islem {
        "senkron" => {
            senkronla(id);
            d.bildir(t("Senkron başlatıldı."), 0, None, Some("kisayol-sync".into()));
        }
        "ac" => klasoru_ac(id),
        "otomatik" => otomatik_degistir(d, id),
        "gecmis" => canli_ac(&format!("klasor/{id}/gecmis")),
        "haric" => canli_ac(&format!("klasor/{id}/haric")),
        "ayarlar" => canli_ac(&format!("ayarlar/klasor/{id}")),
        "kaldir" | "kaldir-paylasim" => {
            let paylasimi_kapat = islem == "kaldir-paylasim";
            arka(
                async move {
                    if paylasimi_kapat {
                        if let Some(e) = motor() {
                            let _ = e.unshare_folder(id).await;
                        }
                    }
                    crate::profile::forget_folder(app().clone(), id.to_string()).await
                },
                move |d, r| {
                    match r {
                        Ok(()) => {
                            if d.secili == Some(id) {
                                d.secili = None;
                            }
                            d.bildir(t("Klasör RustSync'ten kaldırıldı. Dosyalar bilgisayarında duruyor."), 0, None, None);
                        }
                        Err(e) => d.bildir(e, 2, None, None),
                    }
                    d.yeniden_yukle();
                },
            );
        }
        _ => {}
    }
}

/// Sürüklenen ya da yapıştırılan yollar: klasörse paylaş.
pub fn birakildi(yol: PathBuf) {
    if yol.is_dir() {
        paylas_yol(yol);
    } else {
        durumla(move |d| d.bildir(t("Sadece klasör sürükleyebilirsin."), 2, None, None));
    }
}

fn pencere_ile(f: impl FnOnce(&slint::Window) + 'static) {
    durumla(move |d| {
        if let Some(p) = &d.pencere {
            f(p.window());
        }
    });
}

/// Pencere oluşunca bir kez: bütün geri çağrıları bağlar, modelleri verir.
pub fn bagla(p: &AnaPencere, m: &Modeller) {
    let dil = p.global::<Dil>();
    dil.set_dil(if super::ceviri::ingilizce() { 1 } else { 0 });
    dil.on_cevir(|s, _| super::ceviri::t(&s).into());
    dil.on_cevir1(|s, v, _| super::ceviri::tek(&s, &v).into());

    let k = p.global::<Kabuk>();
    k.set_klasorler(ModelRc::from(m.klasorler.clone() as Rc<_>));
    k.set_profiller(ModelRc::from(m.profiller.clone() as Rc<_>));
    k.set_paylasilanlar(ModelRc::from(m.paylasilanlar.clone() as Rc<_>));
    k.set_uyeler(ModelRc::from(m.uyeler.clone() as Rc<_>));
    k.set_sestekiler(ModelRc::from(m.sestekiler.clone() as Rc<_>));
    k.set_bildirimler(ModelRc::from(m.bildirimler.clone() as Rc<_>));

    k.on_gorunum_sec(|i| {
        durumla(move |d| match i {
            0 => {
                d.gorunum = 0;
                d.ciz_iste();
            }
            1 => sohbet_ac(d),
            2 => canli_ac("etkinlik"),
            3 => canli_ac("ayarlar"),
            4 => canli_ac("hosgeldin/kur"),
            5 => canli_ac("hosgeldin/katil"),
            _ => {}
        })
    });
    k.on_sohbet_ac(|| durumla(sohbet_ac));
    k.on_isit(|rota| crate::canli_isit(app(), rota.as_str()));
    k.on_klasor_sec(|id| {
        if let Some(id) = uuid(&id) {
            durumla(move |d| d.sec(id));
        }
    });
    k.on_paylas(paylas);
    k.on_ekip_sec(|id| ekip_sec(id.to_string()));
    k.on_ekip_unut(|id| {
        let r = crate::profile::forget_profile(app().state(), id.to_string());
        durumla(move |d| {
            if let Err(e) = r {
                d.bildir(e, 2, None, None);
            }
            d.profilleri_yukle();
        });
    });
    k.on_ekip_ekle(|| canli_ac("ekip-ekle"));
    k.on_profiller_yenile(|| durumla(move |d| d.profilleri_yukle()));
    k.on_katil(|id| {
        if let Some(id) = uuid(&id) {
            katil(id);
        }
    });
    k.on_teklife_katil(|id| {
        if let Some(id) = uuid(&id) {
            katil(id);
        }
    });
    k.on_paylasim_kapat(|id| {
        let Some(id) = uuid(&id) else { return };
        arka(
            async move {
                let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
                e.unshare_folder(id).await.map_err(|e| e.to_string())
            },
            |d, r| {
                if let Err(e) = r {
                    d.bildir(e, 2, None, None);
                }
                d.yeniden_yukle();
            },
        );
    });
    k.on_davet_et(|| canli_ac("davet"));
    k.on_duraklat(|s| {
        // -1: yarın sabah 08:00'e kadar, 0: sürdürülene kadar, diğerleri saniye
        let saniye = if s < 0 { super::bicim::yarin_sabaha() } else { s as u64 };
        arka(
            async move {
                let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
                e.pause_sync(saniye).map_err(|e| e.to_string())
            },
            |d, r| match r {
                Ok(bitis) => {
                    d.duraklat = Some(bitis);
                    d.ciz_iste();
                }
                Err(e) => d.bildir(e, 2, None, None),
            },
        );
    });
    k.on_surdur(surdur);
    k.on_hatalar_ac(|| durumla(hatalari_ac));
    k.on_bildirim_eylem(|id| durumla(move |d| d.bildirim_eylemi(id)));
    k.on_bildirim_kapat(|id| durumla(move |d| d.bildirimi_kapat(id)));
    k.on_guncelleme_tik(|| {
        use super::guncelleme::{kur, son, Durum as G};
        match son() {
            G::Hazir { .. } => kur(app()),
            G::Hata { .. } | G::Yok => {
                let a = app().clone();
                tauri::async_runtime::spawn(async move { super::guncelleme::denetle(&a, false).await });
            }
            _ => {}
        }
    });
    k.on_kucult(|| {
        pencere_ile(|w| {
            use slint::winit_030::WinitWindowAccessor;
            w.with_winit_window(|w| w.set_minimized(true));
        })
    });
    k.on_buyut(|| pencere_ile(|w| w.set_maximized(!w.is_maximized())));
    k.on_kapat(|| durumla(move |d| d.kapat()));
    k.on_surukle(|| {
        pencere_ile(|w| {
            use slint::winit_030::WinitWindowAccessor;
            w.with_winit_window(|w| {
                let _ = w.drag_window();
            });
        })
    });
    k.on_boyutla(|yon| {
        use slint::winit_030::winit::window::ResizeDirection as R;
        let r = match yon {
            0 => R::North,
            1 => R::South,
            2 => R::West,
            3 => R::East,
            4 => R::NorthWest,
            5 => R::NorthEast,
            6 => R::SouthWest,
            _ => R::SouthEast,
        };
        pencere_ile(move |w| {
            use slint::winit_030::WinitWindowAccessor;
            w.with_winit_window(|w| {
                let _ = w.drag_resize_window(r);
            });
        })
    });
    k.on_ses_ac(|| canli_ac("ses"));
    k.on_palet_ac(|| canli_ac("palet"));
    // Ctrl+Shift+M: ses kanalı arkadaki canlı pencerede çalışıyor, mikrofonu orada aç/kapat
    k.on_sessiz(|| canliya_soyle("ses-sustur"));
    k.on_sagirlas(|| canliya_soyle("ses-sagir"));
    k.on_sesten_ayril(|| canliya_soyle("ses-ayril"));
    k.on_klasor_islem(|id, islem| {
        if let Some(id) = uuid(&id) {
            durumla(move |d| klasor_islem(d, id, &islem));
        }
    });

    let kl = p.global::<Klasor>();
    kl.set_atlananlar(ModelRc::from(m.atlananlar.clone() as Rc<_>));
    kl.set_akranlar(ModelRc::from(m.akranlar.clone() as Rc<_>));
    kl.set_son(ModelRc::from(m.son.clone() as Rc<_>));
    kl.set_kilitler(ModelRc::from(m.kilitler.clone() as Rc<_>));
    kl.on_sekme_sec(|i| {
        durumla(move |d| {
            let Some(id) = d.secili else { return };
            let Some(ad) = sekme_adi(i) else { return };
            canli_ac(&format!("klasor/{id}/{ad}"));
        })
    });
    kl.on_sekme_isit(|i| {
        durumla(move |d| {
            let Some(id) = d.secili else { return };
            let Some(ad) = sekme_adi(i) else { return };
            crate::canli_isit(app(), &format!("klasor/{id}/{ad}"));
        })
    });
    kl.on_otomatik_degistir(|| {
        durumla(move |d| {
            if let Some(id) = d.secili {
                otomatik_degistir(d, id);
            }
        })
    });
    kl.on_senkronla(|| {
        durumla(move |d| {
            if let Some(id) = d.secili {
                senkronla(id);
            }
        })
    });
    kl.on_klasoru_ac(|| {
        durumla(move |d| {
            if let Some(id) = d.secili {
                klasoru_ac(id);
            }
        })
    });
    kl.on_menu_ac(|| {
        durumla(move |d| {
            if let Some(id) = d.secili {
                canli_ac(&format!("ayarlar/klasor/{id}"));
            }
        })
    });
    kl.on_goster(|yol| {
        durumla(move |d| {
            let Some(id) = d.secili else { return };
            let yol = yol.to_string();
            dene(async move { crate::commands::reveal_file(crate::profile::CurEngine(motor().ok_or("Ekip değiştiriliyor")?), id.to_string(), yol) });
        })
    });
    kl.on_surdur(surdur);
    kl.on_kilitle(|| durumla(move |d| kilitle(d)));
    kl.on_kilit_ac(|yol| {
        durumla(move |d| {
            if let Some(id) = d.secili {
                kilidi_ac(id, yol.to_string());
            }
        })
    });
    kl.on_paylas(paylas);
}

fn surdur() {
    arka(
        async move {
            let e = motor().ok_or_else(|| t("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))?;
            e.resume_sync().map_err(|e| e.to_string())
        },
        |d, r| match r {
            Ok(()) => {
                d.duraklat = None;
                d.ciz_iste();
            }
            Err(e) => d.bildir(e, 2, None, None),
        },
    );
}

/// Ses arkadaki canlı pencerede çalışıyor; yereldeki ses düğmeleri ona olay gönderiyor.
fn canliya_soyle(olay: &str) {
    use tauri::Emitter;
    if let Some(w) = app().get_webview_window("canli") {
        let _ = w.emit(olay, ());
    }
}

/// Ekibe geç (kenar çubuğundaki menüden ya da Ctrl+Shift+1..9 ile).
pub(super) fn ekip_sec(id: String) {
    let id2 = id.clone();
    durumla(move |d| {
        let id = id2;
        if d.profiller.iter().any(|p| p.id == id && p.active) {
            return;
        }
        d.gecis = d.profiller.iter().find(|p| p.id == id).and_then(|p| p.team_name.clone()).or(Some(String::new()));
        d.ciz_iste();
    });
    arka(crate::profile::switch_profile(app().clone(), id), |d, r| {
        if let Err(e) = r {
            d.gecis = None;
            d.bildir(e, 2, None, None);
        }
    });
}
