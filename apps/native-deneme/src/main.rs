//! Ana pencerenin WebView'siz hali, deneme. Klasörler, dosya listesi ve geçmiş burada
//! tamamen Rust + Slint ile çiziliyo; tarayıcı motoru hiç yüklenmiyo.
//! Sohbet, arama ve ortak düzenleme bu denemede yok, onlar açılınca WebView gelecek (rapora bak).
//!
//! Kullanım:
//!   rustsync-native-deneme            -> geçici klasörde örnek veriyle açılır
//!   rustsync-native-deneme --veri DIR -> var olan veri klasörünü kullanır (asıl uygulama kapalıyken!)

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use rustsync_core::engine::{Engine, EngineEvent, FolderState};
use rustsync_core::net::NetMode;
use slint::{ModelRc, SharedString, VecModel};
use uuid::Uuid;

slint::slint! {
    #[edition = "1.19"]
    import { ListView, Button } from "std-widgets.slint";

    export struct Klasor { ad: string, durum: string, renk: color }
    export struct Dosya { ad: string, boyut: string, klasor_mu: bool }
    export struct Kayit { yazan: string, zaman: string, ozet: string }

    component Sekme inherits Rectangle {
        in property <string> yazi;
        in property <bool> secili;
        callback tik();
        height: 30px;
        border-radius: 6px;
        background: secili ? #2b3240 : transparent;
        Text { text: yazi; color: secili ? #ffffff : #9aa3b2; font-size: 13px; horizontal-alignment: center; vertical-alignment: center; }
        TouchArea { clicked => { tik(); } }
    }

    export component AnaPencere inherits Window {
        title: "RustSync (native deneme)";
        preferred-width: 980px;
        preferred-height: 640px;
        background: #14171c;

        in property <[Klasor]> klasorler;
        in property <[Dosya]> dosyalar;
        in property <[Kayit]> gecmis;
        in property <string> yol: "";
        in-out property <int> secili: 0;
        in-out property <int> sekme: 0;
        callback klasor_sec(int);
        callback ac(string);
        callback yukari();
        callback senkronla();

        HorizontalLayout {
            // Sol taraf: klasörler
            Rectangle {
                width: 260px;
                background: #1a1e25;
                VerticalLayout {
                    padding: 12px;
                    spacing: 8px;
                    Text { text: "Klasörler"; color: #e6e9ef; font-size: 15px; font-weight: 700; }
                    ListView {
                        for k[i] in klasorler: Rectangle {
                            height: 52px;
                            border-radius: 8px;
                            background: i == secili ? #2b3240 : (ta.has-hover ? #222731 : transparent);
                            HorizontalLayout {
                                padding: 8px;
                                spacing: 10px;
                                Rectangle { width: 8px; height: 8px; y: (parent.height - 8px) / 2; border-radius: 4px; background: k.renk; }
                                VerticalLayout {
                                    alignment: center;
                                    Text { text: k.ad; color: #e6e9ef; font-size: 13px; overflow: elide; }
                                    Text { text: k.durum; color: #8d96a6; font-size: 11px; overflow: elide; }
                                }
                            }
                            ta := TouchArea { clicked => { secili = i; klasor_sec(i); } }
                        }
                    }
                    Button { text: "Şimdi senkronla"; clicked => { senkronla(); } }
                }
            }
            // Sağ taraf: dosyalar / geçmiş
            VerticalLayout {
                padding: 14px;
                spacing: 10px;
                HorizontalLayout {
                    spacing: 6px;
                    alignment: start;
                    Sekme { width: 90px; yazi: "Dosyalar"; secili: sekme == 0; tik => { sekme = 0; } }
                    Sekme { width: 90px; yazi: "Geçmiş"; secili: sekme == 1; tik => { sekme = 1; } }
                }
                if sekme == 0: VerticalLayout {
                    spacing: 6px;
                    HorizontalLayout {
                        spacing: 8px;
                        Button { text: "↑"; width: 36px; enabled: yol != ""; clicked => { yukari(); } }
                        Text { text: yol == "" ? "/" : "/" + yol; color: #8d96a6; vertical-alignment: center; overflow: elide; }
                    }
                    ListView {
                        for d in dosyalar: Rectangle {
                            height: 34px;
                            background: dt.has-hover ? #1d222a : transparent;
                            HorizontalLayout {
                                padding-left: 8px; padding-right: 8px; spacing: 10px;
                                // Emoji fontu her sistemde yok, simgeyi kendimiz çiziyoz: sarı dolu kutu klasör, gri çerçeve dosya.
                                Rectangle {
                                    width: 16px;
                                    Rectangle {
                                        width: 14px; height: d.klasor-mu ? 11px : 15px; border-radius: 2px;
                                        background: d.klasor-mu ? #e0a93a : transparent;
                                        border-width: d.klasor-mu ? 0px : 1.5px; border-color: #8d96a6;
                                    }
                                }
                                Text { text: d.ad; color: #e6e9ef; vertical-alignment: center; overflow: elide; }
                                Text { text: d.boyut; color: #8d96a6; vertical-alignment: center; horizontal-alignment: right; width: 90px; }
                            }
                            dt := TouchArea { clicked => { if d.klasor-mu { ac(d.ad); } } }
                        }
                    }
                }
                if sekme == 1: ListView {
                    for g in gecmis: Rectangle {
                        height: 54px;
                        VerticalLayout {
                            padding: 6px;
                            Text { text: g.ozet; color: #e6e9ef; overflow: elide; }
                            Text { text: g.yazan + " · " + g.zaman; color: #8d96a6; font-size: 11px; }
                        }
                    }
                }
            }
        }
    }
}

/// Motorla arayüz arasında taşınan küçük durum; arayüz iş parçacığında yaşıyo.
struct Durum {
    ids: Vec<Uuid>,
    yol: String,
}

fn durum_yazisi(s: &FolderState) -> (String, slint::Color) {
    let gri = slint::Color::from_rgb_u8(120, 128, 140);
    let yesil = slint::Color::from_rgb_u8(62, 201, 122);
    let sari = slint::Color::from_rgb_u8(240, 180, 60);
    let kirmizi = slint::Color::from_rgb_u8(235, 80, 80);
    match s {
        FolderState::Idle => ("Hazır".into(), gri),
        FolderState::Waiting { remaining_secs } => (format!("{remaining_secs} sn sonra senkron"), sari),
        FolderState::Syncing => ("Senkronlanıyor…".into(), sari),
        FolderState::Synced { .. } => ("Senkronda".into(), yesil),
        FolderState::Conflict { conflicts } => (format!("{} çakışma", conflicts.len()), kirmizi),
        FolderState::PeerOffline => ("Karşı taraf çevrimdışı".into(), gri),
        FolderState::PeerConflict => ("Karşı tarafta çakışma".into(), kirmizi),
        FolderState::Manual { pending } => (if *pending { "Elle senkron, bekleyen var" } else { "Elle senkron" }.into(), gri),
        FolderState::Paused { .. } => ("Duraklatıldı".into(), gri),
        FolderState::Pending { paths } => (format!("{} değişiklik bekliyo", paths.len()), sari),
        FolderState::DiskFull { .. } => ("Disk dolu".into(), kirmizi),
        FolderState::Error { message } => (message.clone(), kirmizi),
    }
}

fn boyut(b: Option<u64>) -> String {
    match b {
        None => String::new(),
        Some(b) if b < 1024 => format!("{b} B"),
        Some(b) if b < 1024 * 1024 => format!("{:.1} KB", b as f64 / 1024.0),
        Some(b) => format!("{:.1} MB", b as f64 / 1024.0 / 1024.0),
    }
}

/// Örnek veri: birkaç klasör, alt klasör ve dosya. Ekran görüntüsündeki gibi dolu dursun diye.
fn ornek_doldur(kok: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut out = vec![];
    for (ad, dosyalar) in [
        ("Proje", &["README.md", "src/main.rs", "src/lib.rs", "docs/plan.md", "logo.png"][..]),
        ("Ödevler", &["fizik/bolum4.pdf", "matris/notlar.txt", "c++/odev1.cpp"][..]),
        ("Fotoğraflar", &["2026/tatil1.jpg", "2026/tatil2.jpg"][..]),
    ] {
        let d = kok.join(ad);
        for f in dosyalar {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap())?;
            std::fs::write(&p, format!("{f} içeriği\n").repeat(200))?;
        }
        out.push(d);
    }
    Ok(out)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let veri_arg = args.iter().position(|a| a == "--veri").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let _gecici = tempfile::tempdir()?;
    let (veri, ornek) = match veri_arg {
        Some(v) => (v, false),
        None => (_gecici.path().join("veri"), true),
    };

    // Motor kendi tokio'sunda arka planda koşuyo; arayüz ana iş parçacığında.
    let rt = Arc::new(tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?);
    let (engine, mut olaylar) = rt.block_on(Engine::start(veri, NetMode::Internet))?;
    let engine = Arc::new(engine);
    if ornek {
        for d in ornek_doldur(&_gecici.path().join("klasorler"))? {
            rt.block_on(engine.add_folder(d, true, None))?;
        }
    }

    let ui = AnaPencere::new()?;
    let klasor_model = Rc::new(VecModel::<Klasor>::default());
    let dosya_model = Rc::new(VecModel::<Dosya>::default());
    let gecmis_model = Rc::new(VecModel::<Kayit>::default());
    ui.set_klasorler(ModelRc::from(klasor_model.clone()));
    ui.set_dosyalar(ModelRc::from(dosya_model.clone()));
    ui.set_gecmis(ModelRc::from(gecmis_model.clone()));

    let durum = Rc::new(std::cell::RefCell::new(Durum { ids: vec![], yol: String::new() }));
    for f in engine.settings().folders {
        let ad = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (yazi, renk) = durum_yazisi(&FolderState::Idle);
        klasor_model.push(Klasor { ad: ad.into(), durum: yazi.into(), renk });
        durum.borrow_mut().ids.push(f.id);
    }

    // Seçili klasörün dosyalarını ve geçmişini doldurur. Hepsi kısa iş, ama yine de motorun tokio'sunda.
    let yenile = {
        let (engine, rt, durum, ui_zayif) = (engine.clone(), rt.clone(), durum.clone(), ui.as_weak());
        let (dosya_model, gecmis_model) = (dosya_model.clone(), gecmis_model.clone());
        Rc::new(move || {
            let d = durum.borrow();
            let Some(&id) = d.ids.get(ui_zayif.unwrap().get_secili() as usize) else { return };
            let liste = engine.browse(id, Path::new(&d.yol)).unwrap_or_default();
            dosya_model.set_vec(
                liste
                    .into_iter()
                    .filter(|e| !e.ignored)
                    .map(|e| Dosya { ad: e.name.into(), boyut: boyut(e.size).into(), klasor_mu: e.is_dir })
                    .collect::<Vec<_>>(),
            );
            let gecmis = rt.block_on(engine.history(id, 200)).unwrap_or_default();
            gecmis_model.set_vec(
                gecmis
                    .into_iter()
                    .map(|c| {
                        let ozet = match c.changed.len() {
                            0 if c.merge => "Birleştirme".to_string(),
                            1 => c.changed[0].path.display().to_string(),
                            n => format!("{} ve {} dosya daha", c.changed[0].path.display(), n - 1),
                        };
                        Kayit { yazan: c.author.into(), zaman: zaman(c.time).into(), ozet: ozet.into() }
                    })
                    .collect::<Vec<_>>(),
            );
            ui_zayif.unwrap().set_yol(SharedString::from(d.yol.as_str()));
        })
    };

    {
        let (durum, yenile) = (durum.clone(), yenile.clone());
        ui.on_klasor_sec(move |_| {
            durum.borrow_mut().yol.clear();
            yenile();
        });
    }
    {
        let (durum, yenile) = (durum.clone(), yenile.clone());
        ui.on_ac(move |ad| {
            {
                let mut d = durum.borrow_mut();
                d.yol = if d.yol.is_empty() { ad.to_string() } else { format!("{}/{}", d.yol, ad) };
            }
            yenile();
        });
    }
    {
        let (durum, yenile) = (durum.clone(), yenile.clone());
        ui.on_yukari(move || {
            {
                let mut d = durum.borrow_mut();
                d.yol = d.yol.rsplit_once('/').map(|(a, _)| a.to_string()).unwrap_or_default();
            }
            yenile();
        });
    }
    {
        let (engine, rt, durum, ui_zayif) = (engine.clone(), rt.clone(), durum.clone(), ui.as_weak());
        ui.on_senkronla(move || {
            if let Some(&id) = durum.borrow().ids.get(ui_zayif.unwrap().get_secili() as usize) {
                let e = engine.clone();
                rt.spawn(async move { e.sync_now(id).await });
            }
        });
    }

    // Motor olaylarını arayüze taşı: durum değişince sol listedeki satırı güncelle.
    {
        let ui_zayif = ui.as_weak();
        let ids = durum.borrow().ids.clone();
        rt.spawn(async move {
            while let Some(olay) = olaylar.recv().await {
                if let EngineEvent::State { folder, state } = olay {
                    let Some(sira) = ids.iter().position(|i| *i == folder) else { continue };
                    let (yazi, renk) = durum_yazisi(&state);
                    let _ = ui_zayif.upgrade_in_event_loop(move |ui| {
                        use slint::Model;
                        let m = ui.get_klasorler();
                        if let Some(mut k) = m.row_data(sira) {
                            k.durum = yazi.into();
                            k.renk = renk;
                            m.set_row_data(sira, k);
                        }
                    });
                }
            }
        });
    }

    yenile();
    ui.run()?;
    Ok(())
}

fn zaman(t: i64) -> String {
    let simdi = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(t);
    match simdi - t {
        s if s < 60 => "az önce".into(),
        s if s < 3600 => format!("{} dk önce", s / 60),
        s if s < 86400 => format!("{} sa önce", s / 3600),
        s => format!("{} gün önce", s / 86400),
    }
}
