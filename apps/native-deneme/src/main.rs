//! Ana pencerenin WebView'siz hali, deneme. Görünüş ui/ana.slint'te, şimdiki Pano ekranının aynısı;
//! veriler gerçek motordan geliyo (klasörler, durum, dosyalar, geçmiş, boyutlar, üyeler).
//! Sohbet, arama ve ortak düzenleme bu denemede yok, onlar açılınca WebView gelecek.
//!
//! Kullanım:
//!   rustsync-native-deneme            -> geçici klasörde örnek veriyle açılır
//!   rustsync-native-deneme --veri DIR -> var olan veri klasörünü kullanır (asıl uygulama kapalıyken!)

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use rustsync_core::engine::{Engine, EngineEvent, FolderState};
use rustsync_core::net::NetMode;
use rustsync_core::store::{ChangeKind, CommitInfo};
use slint::{Color, ModelRc, SharedString, VecModel};
use uuid::Uuid;

slint::include_modules!();

/// Arayüz iş parçacığında yaşayan küçük durum.
struct Durum {
    ids: Vec<Uuid>,
    durumlar: HashMap<Uuid, FolderState>,
    yol: String,
}

/// Sol listedeki alt yazı ve nokta rengi: 0 soluk, 1 yeşil, 2 mavi, 3 kırmızı, 4 içi boş
fn kisa_durum(s: &FolderState) -> (String, i32) {
    match s {
        FolderState::Idle => ("Hazır".into(), 0),
        FolderState::Waiting { remaining_secs } => (format!("{remaining_secs} sn sonra gönderilecek"), 2),
        FolderState::Syncing => ("Senkronlanıyor…".into(), 2),
        FolderState::Synced { .. } => ("Senkronda".into(), 1),
        FolderState::Conflict { conflicts } => (format!("{} çakışma", conflicts.len()), 3),
        FolderState::PeerOffline => ("Diğer cihazlar çevrim dışı".into(), 0),
        FolderState::PeerConflict => ("Karşı tarafta çakışma".into(), 3),
        FolderState::Manual { pending } => (if *pending { "Gönderilmeyi bekliyor" } else { "Elle senkron" }.into(), 4),
        FolderState::Paused { .. } => ("Duraklatıldı".into(), 4),
        FolderState::Pending { paths } => (format!("{} değişiklik bekliyor", paths.len()), 2),
        FolderState::DiskFull { .. } => ("Disk dolu".into(), 3),
        FolderState::Error { message } => (message.clone(), 3),
    }
}

/// Durum kartındaki büyük başlık ve altındaki açıklama
fn uzun_durum(s: &FolderState) -> (String, String) {
    match s {
        FolderState::Waiting { remaining_secs } => {
            (format!("{remaining_secs} sn sonra gönderilecek"), "Kaydetmeye devam ettikçe sayaç baştan başlar.".into())
        }
        FolderState::Synced { at } => ("Her şey senkronda".into(), format!("Son senkron {}.", zaman(*at))),
        FolderState::Syncing => ("Senkronlanıyor".into(), "Değişiklikler ekibe gidiyor.".into()),
        FolderState::Idle => ("Hazır".into(), "Bir dosyayı kaydettiğinde kendiliğinden gönderilir.".into()),
        diger => {
            let (k, _) = kisa_durum(diger);
            (k, "Ayrıntılar asıl uygulamadaki gibi burada görünecek.".into())
        }
    }
}

fn boyut(b: u64) -> String {
    match b {
        b if b < 1024 => format!("{b} B"),
        b if b < 1024 * 1024 => format!("{:.0} KB", b as f64 / 1024.0),
        b if b < 1024 * 1024 * 1024 => format!("{:.0} MB", b as f64 / 1024.0 / 1024.0),
        b => format!("{:.1} GB", b as f64 / 1024.0 / 1024.0 / 1024.0),
    }
}

/// 1284 -> "1.284" (Türkçe binlik ayıracı)
fn sayi(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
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

fn bas_harfler(ad: &str) -> String {
    let parca: Vec<&str> = ad.split(|c: char| c == ' ' || c == '-').filter(|p| !p.is_empty()).collect();
    match parca.as_slice() {
        [] => "?".into(),
        [tek] => tek.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default(),
        [a, b, ..] => format!("{}{}", a.chars().next().unwrap_or('?'), b.chars().next().unwrap_or('?')).to_uppercase(),
    }
}

/// Avatar rengi isimden; Svelte'deki Avatar ile aynı fikir (sabit, ada göre).
fn avatar_rengi(ad: &str) -> Color {
    const PALET: [(u8, u8, u8); 4] = [(154, 140, 255), (94, 200, 222), (124, 92, 230), (80, 214, 196)];
    let h = ad.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = PALET[(h % 4) as usize];
    Color::from_rgb_u8(r, g, b)
}

/// Geçmişteki her değişen dosyayı ayrı satır yap (Pano'daki "Son değişiklikler" gibi)
fn satirlar(gecmis: &[CommitInfo], en_cok: usize) -> Vec<Degisiklik> {
    let mut out = vec![];
    for c in gecmis {
        for f in &c.changed {
            let yol = f.path.to_string_lossy().replace('\\', "/");
            let uzanti = f.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let tur = match uzanti.as_str() {
                "md" | "txt" | "pdf" | "doc" | "docx" => 1,
                "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => 2,
                _ => 0,
            };
            let fiil = match f.kind {
                ChangeKind::Added => "ekledi",
                ChangeKind::Modified => "değiştirdi",
                ChangeKind::Deleted => "sildi",
                ChangeKind::Renamed { .. } => "taşıdı",
            };
            out.push(Degisiklik {
                yol: yol.into(),
                uzanti: if uzanti.is_empty() { "—".into() } else { uzanti.chars().take(4).collect::<String>().into() },
                alt: format!("{} {}, {}", c.author, fiil, zaman(c.time)).into(),
                artan: f.additions.filter(|n| *n > 0).map(|n| format!("+{n}")).unwrap_or_default().into(),
                azalan: f.deletions.filter(|n| *n > 0).map(|n| format!("−{n}")).unwrap_or_default().into(),
                tur,
            });
            if out.len() >= en_cok {
                return out;
            }
        }
    }
    out
}

/// Örnek veri: README görüntüsündeki gibi bir proje klasörü, ikinci bir sürümle birlikte.
fn ornek_doldur(kok: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut out = vec![];
    for (ad, dosyalar) in [
        (
            "ornek-proje",
            &["src/motor/pid.rs", "src/motor/mod.rs", "src/planlayici.rs", "notlar/eski.md", "assets/logo.png", "README.md"][..],
        ),
        ("tasarimlar", &["kapak.png", "renkler.txt"][..]),
        ("portfolio", &["index.html", "stil.css"][..]),
    ] {
        let d = kok.join(ad);
        for f in dosyalar {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap())?;
            std::fs::write(&p, format!("// {f}\n").repeat(40))?;
        }
        out.push(d);
    }
    Ok(out)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let veri_arg = args.iter().position(|a| a == "--veri").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let gecici = tempfile::tempdir()?;
    let (veri, ornek) = match veri_arg {
        Some(v) => (v, false),
        None => (gecici.path().join("veri"), true),
    };

    // Motor kendi tokio'sunda arka planda koşuyo; arayüz ana iş parçacığında.
    let rt = Arc::new(tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?);
    let (engine, mut olaylar) = rt.block_on(Engine::start(veri, NetMode::Internet))?;
    let engine = Arc::new(engine);
    if ornek {
        let _ = engine.set_device_name("Masaüstü");
        let _ = rt.block_on(engine.create_team("Atölye Ekibi"));
        let klasorler = ornek_doldur(&gecici.path().join("klasorler"))?;
        for d in &klasorler {
            rt.block_on(engine.add_folder(d.clone(), true, None))?;
        }
        // İkinci sürüm: birkaç dosya değişsin ki geçmişte +/- görünsün
        let p = &klasorler[0];
        std::fs::write(p.join("src/motor/pid.rs"), "// pid ayarı\nfn kp() -> f32 { 1.2 }\n".repeat(60))?;
        std::fs::remove_file(p.join("notlar/eski.md"))?;
        std::fs::write(p.join("README.md"), "# ornek-proje\n\nKurulum ve kullanım.\n".repeat(20))?;
    }

    let ui = AnaPencere::new()?;
    let klasor_model = Rc::new(VecModel::<Klasor>::default());
    let dosya_model = Rc::new(VecModel::<Dosya>::default());
    let degisiklik_model = Rc::new(VecModel::<Degisiklik>::default());
    let gecmis_model = Rc::new(VecModel::<Degisiklik>::default());
    let uye_model = Rc::new(VecModel::<Uye>::default());
    ui.set_klasorler(ModelRc::from(klasor_model.clone()));
    ui.set_dosyalar(ModelRc::from(dosya_model.clone()));
    ui.set_degisiklikler(ModelRc::from(degisiklik_model.clone()));
    ui.set_gecmis(ModelRc::from(gecmis_model.clone()));
    ui.set_uyeler(ModelRc::from(uye_model.clone()));

    // Ekip ve üyeler
    let ayarlar = engine.settings();
    match engine.team() {
        Some(t) => {
            let acik = t.members.iter().filter(|m| m.me || m.online == Some(true)).count();
            ui.set_ekip_adi(t.name.clone().into());
            ui.set_ekip_alt(format!("{acik} / {} üye çevrim içi", t.members.len()).into());
            ui.set_cevrimici(acik as i32);
            for m in &t.members {
                let cevrimici = m.me || m.online == Some(true);
                uye_model.push(Uye {
                    ad: m.name.clone().into(),
                    bas: bas_harfler(&m.name).into(),
                    alt: if m.me { "Bu bilgisayar" } else if cevrimici { "Çevrim içi" } else { "Çevrim dışı" }.into(),
                    renk: avatar_rengi(&m.name),
                    cevrimici,
                    ben: m.me,
                });
            }
        }
        None => {
            ui.set_ekip_adi(ayarlar.device_name.clone().into());
            ui.set_ekip_alt("Ekip yok".into());
        }
    }

    let durum = Rc::new(RefCell::new(Durum { ids: vec![], durumlar: HashMap::new(), yol: String::new() }));
    for f in &ayarlar.folders {
        let ad = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (yazi, renk) = kisa_durum(&FolderState::Idle);
        klasor_model.push(Klasor { ad: ad.into(), alt: yazi.into(), durum: renk });
        durum.borrow_mut().ids.push(f.id);
    }

    // Durum kartını seçili klasöre göre yazar
    let durum_karti = {
        let (durum, ui_zayif) = (durum.clone(), ui.as_weak());
        Rc::new(move || {
            let ui = ui_zayif.unwrap();
            let d = durum.borrow();
            let Some(id) = d.ids.get(ui.get_secili() as usize) else { return };
            let s = d.durumlar.get(id).cloned().unwrap_or(FolderState::Idle);
            let (b, a) = uzun_durum(&s);
            ui.set_durum_baslik(b.into());
            ui.set_durum_alt(a.into());
        })
    };

    // Seçili klasörün başlığını, dosyalarını, geçmişini ve boyutunu doldurur
    let yenile = {
        let (engine, rt, durum, ui_zayif) = (engine.clone(), rt.clone(), durum.clone(), ui.as_weak());
        let (dosya_model, degisiklik_model, gecmis_model) = (dosya_model.clone(), degisiklik_model.clone(), gecmis_model.clone());
        let durum_karti = durum_karti.clone();
        Rc::new(move || {
            let ui = ui_zayif.unwrap();
            let (id, yol) = {
                let d = durum.borrow();
                let Some(&id) = d.ids.get(ui.get_secili() as usize) else { return };
                (id, d.yol.clone())
            };
            if let Ok(kok) = engine.folder_root(id) {
                ui.set_baslik(kok.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into());
                ui.set_klasor_yolu(kok.display().to_string().into());
            }
            let cfg = engine.settings().folders.into_iter().find(|f| f.id == id);
            ui.set_otomatik(cfg.map(|c| c.auto_sync).unwrap_or(true));
            let liste = engine.browse(id, Path::new(&yol)).unwrap_or_default();
            let (mut klasorler, mut dosyalar): (Vec<_>, Vec<_>) = liste.into_iter().filter(|e| !e.ignored).partition(|e| e.is_dir);
            klasorler.sort_by_key(|e| e.name.to_lowercase());
            dosyalar.sort_by_key(|e| e.name.to_lowercase());
            dosya_model.set_vec(
                klasorler
                    .into_iter()
                    .chain(dosyalar)
                    .map(|e| Dosya { ad: e.name.into(), boyut: e.size.map(boyut).unwrap_or_default().into(), klasor_mu: e.is_dir })
                    .collect::<Vec<_>>(),
            );
            ui.set_dosya_yolu(SharedString::from(yol.as_str()));
            let gecmis = rt.block_on(engine.history(id, 200)).unwrap_or_default();
            degisiklik_model.set_vec(satirlar(&gecmis, 6));
            gecmis_model.set_vec(satirlar(&gecmis, 500));
            if let Ok(b) = rt.block_on(engine.folder_size(id)) {
                ui.set_dosya_boyutu(boyut(b.files_bytes).into());
                ui.set_dosya_sayisi(sayi(b.files).into());
                ui.set_gecmis_boyutu(boyut(b.history_bytes).into());
                let toplam = b.files_bytes + b.history_bytes;
                ui.set_toplam_boyut(boyut(toplam).into());
                ui.set_dosya_orani(if toplam == 0 { 1.0 } else { b.files_bytes as f32 / toplam as f32 });
            }
            durum_karti();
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

    // Çerçevesiz pencere: düğmeler ve sürükleme winit'e gidiyo
    {
        let z = ui.as_weak();
        ui.on_kucult(move || z.unwrap().window().set_minimized(true));
        let z = ui.as_weak();
        ui.on_buyut(move || {
            let w = z.unwrap();
            let m = w.window().is_maximized();
            w.window().set_maximized(!m);
        });
        ui.on_kapat(|| {
            let _ = slint::quit_event_loop();
        });
        let z = ui.as_weak();
        ui.on_surukle(move || {
            use slint::winit_030::WinitWindowAccessor;
            z.unwrap().window().with_winit_window(|w| {
                let _ = w.drag_window();
            });
        });
    }

    // Motor olaylarını arayüze taşı; geçmiş değişince listeyi de tazele
    {
        let ui_zayif = ui.as_weak();
        let ids = durum.borrow().ids.clone();
        let durum = durum.clone();
        let (yenile, durum_karti) = (yenile.clone(), durum_karti.clone());
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Uuid, FolderState)>();
        rt.spawn(async move {
            while let Some(olay) = olaylar.recv().await {
                if let EngineEvent::State { folder, state } = olay {
                    let _ = tx.send((folder, state));
                }
            }
        });
        // Olayları 250 ms'de bir topluca işle; her olayda yeniden çizmesin
        let zamanlayici = slint::Timer::default();
        zamanlayici.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(250), move || {
            let mut tazele = false;
            while let Ok((folder, state)) = rx.try_recv() {
                let Some(sira) = ids.iter().position(|i| *i == folder) else { continue };
                let (yazi, renk) = kisa_durum(&state);
                if matches!(state, FolderState::Synced { .. } | FolderState::Idle) {
                    tazele = true;
                }
                durum.borrow_mut().durumlar.insert(folder, state);
                if let Some(ui) = ui_zayif.upgrade() {
                    use slint::Model;
                    let m = ui.get_klasorler();
                    if let Some(mut k) = m.row_data(sira) {
                        k.alt = yazi.into();
                        k.durum = renk;
                        m.set_row_data(sira, k);
                    }
                }
            }
            if tazele {
                yenile();
            } else {
                durum_karti();
            }
        });
        std::mem::forget(zamanlayici);
    }

    yenile();
    ui.run()?;
    drop(gecici);
    Ok(())
}
