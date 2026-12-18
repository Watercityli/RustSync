//! Birden fazla ekip: seçili ekibin motorunu tutan yuva, ekip değiştirme ve ekip listesi komutları.
//! Aynı anda yalnızca bir motor çalışır; geçişte eski motor kapanır, yenisi seçilen profille açılır.

use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

use rustsync_core::engine::{Engine, EngineEvent, FolderState};
use rustsync_core::net::NetMode;
use rustsync_core::profiles::{self, Device};
use serde::Serialize;
use tauri::ipc::{CommandArg, CommandItem, InvokeError};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use uuid::Uuid;

pub struct EngineSlot {
    pub root: PathBuf,
    cur: RwLock<Option<Engine>>,
    device: Mutex<Device>,
    /// Yeni ekip eklenirken açılan boş profil ve vazgeçilirse dönülecek profil.
    pending: Mutex<Option<(Uuid, Uuid)>>,
    switching: tokio::sync::Mutex<()>,
    forwarder: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
}

impl EngineSlot {
    pub fn engine(&self) -> Option<Engine> {
        self.cur.read().unwrap().clone()
    }
    pub fn active(&self) -> Option<Uuid> {
        self.device.lock().unwrap().active
    }
}

/// Komutlarda `tauri::State<Engine>` yerine: o an seçili ekibin motoru.
pub struct CurEngine(pub(crate) Engine);

impl Deref for CurEngine {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.0
    }
}

impl<'de, R: Runtime> CommandArg<'de, R> for CurEngine {
    fn from_command(command: CommandItem<'de, R>) -> Result<Self, InvokeError> {
        let slot = command.message.webview_ref().state::<EngineSlot>();
        slot.engine().map(CurEngine).ok_or_else(|| InvokeError::from("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene."))
    }
}

/// Uygulama açılışında: kayıt defterini yükler (gerekirse eski düzeni taşır) ve seçili ekibin motorunu açar.
pub fn start(app: &AppHandle, root: PathBuf) -> anyhow::Result<()> {
    let mut device = profiles::load_or_migrate(&root)?;
    // Yeni ekip eklerken yarıda kalmış boş profil seçili kaldıysa, ekipli bir profile dön.
    // Tamamen boşsa (ekip de klasör de yok) silinir; klasörü olan profile dokunulmaz.
    if let Some(active) = device.active {
        if device.profiles.len() > 1 && has_team(&root, active) == Some(false) {
            if let Some(other) = device.profiles.iter().find(|p| p.id != active && has_team(&root, p.id) == Some(true)).map(|p| p.id) {
                profiles::set_active(&root, &mut device, other)?;
                if is_empty(&root, active) {
                    profiles::remove_profile(&root, &mut device, active)?;
                }
            }
        }
    }
    let active = device.active.or_else(|| device.profiles.first().map(|p| p.id)).ok_or_else(|| anyhow::anyhow!("profil yok"))?;
    let slot = EngineSlot {
        root: root.clone(),
        cur: RwLock::new(None),
        device: Mutex::new(device),
        pending: Mutex::new(None),
        switching: tokio::sync::Mutex::new(()),
        forwarder: Mutex::new(None),
    };
    app.manage(slot);
    tauri::async_runtime::block_on(open(app, active))?;
    Ok(())
}

fn read_settings(root: &std::path::Path, id: Uuid) -> Option<rustsync_core::config::Settings> {
    std::fs::read(profiles::profile_dir(root, id).join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Ayar okunamazsa `None`: bilinmeyen durumda hiçbir profil taşınmaz ya da silinmez.
fn has_team(root: &std::path::Path, id: Uuid) -> Option<bool> {
    read_settings(root, id).map(|s| s.team.is_some())
}

/// Yalnızca ayarı okunabilen ve içinde ne ekip ne klasör olan profil "boş" sayılır.
fn is_empty(root: &std::path::Path, id: Uuid) -> bool {
    read_settings(root, id).map(|s| s.team.is_none() && s.folders.is_empty()).unwrap_or(false)
}

/// Klasörlerin son bildirilen durumu (ne zaman geldiğiyle). Sonradan açılan canlı pencere bunları
/// bilmeden başlıyordu; kenar çubuğundaki noktalar bir sonraki olaya kadar gri kalıyordu.
static SON_DURUM: Mutex<Vec<(Uuid, std::time::Instant, FolderState)>> = Mutex::new(Vec::new());

/// Canlı pencere açılınca: klasörlerin son durumları, olay biçiminde. Bekleme süreleri geçen
/// zamana göre düşülür.
#[tauri::command]
pub fn folder_states() -> Vec<EngineEvent> {
    SON_DURUM
        .lock()
        .unwrap()
        .iter()
        .map(|(folder, ne_zaman, state)| {
            let state = match state {
                FolderState::Waiting { remaining_secs } => {
                    FolderState::Waiting { remaining_secs: remaining_secs.saturating_sub(ne_zaman.elapsed().as_secs()) }
                }
                s => s.clone(),
            };
            EngineEvent::State { folder: *folder, state }
        })
        .collect()
}

/// Profilin motorunu açar ve olaylarını arayüze ve tepsiye aktarmaya başlar.
async fn open(app: &AppHandle, id: Uuid) -> anyhow::Result<()> {
    let slot = app.state::<EngineSlot>();
    let dir = profiles::profile_dir(&slot.root, id);
    let (engine, mut rx) = Engine::start(dir, NetMode::Internet).await?;
    *slot.cur.write().unwrap() = Some(engine.clone());
    remember_team_name(&slot, id, &engine);
    // Yerel pencere yeni motoru baştan okusun (yeni ekip kurulunca da buradan geçiyor).
    #[cfg(not(target_os = "macos"))]
    crate::native::ekip_degisti();
    let handle = app.clone();
    SON_DURUM.lock().unwrap().clear();
    let task = tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            if let EngineEvent::State { folder, state } = &ev {
                let mut d = SON_DURUM.lock().unwrap();
                d.retain(|(f, _, _)| f != folder);
                d.push((*folder, std::time::Instant::now(), state.clone()));
            }
            if matches!(ev, EngineEvent::TeamChanged) {
                let slot = handle.state::<EngineSlot>();
                remember_team_name(&slot, id, &engine);
            }
            crate::update_tray(&handle, &ev);
            let _ = handle.emit("engine-event", &ev);
            #[cfg(not(target_os = "macos"))]
            crate::native::olay(&ev);
        }
    });
    if let Some(old) = slot.forwarder.lock().unwrap().replace(task) {
        old.abort();
    }
    Ok(())
}

/// Ekip adını kayıt defterinde tutar (profil kapalıyken listede göstermek için).
fn remember_team_name(slot: &EngineSlot, id: Uuid, engine: &Engine) {
    let name = engine.team().map(|t| t.name);
    let mut d = slot.device.lock().unwrap();
    // Ekipten ayrılınca eski ad kalır: profil listede görünmeye devam etsin, klasörlerine ulaşılabilsin.
    if let Some(p) = d.profile_mut(id) {
        if p.team_name != name && name.is_some() {
            p.team_name = name;
            let _ = profiles::save(&slot.root, &d);
        }
    }
}

/// Seçili motoru kapatıp `id` profilini açar. Geçişler sıraya girer; aynı anda iki motor açılmaz.
async fn switch_to(app: &AppHandle, id: Uuid) -> Result<(), String> {
    let slot = app.state::<EngineSlot>();
    let _guard = slot.switching.lock().await;
    if slot.active() == Some(id) && slot.engine().is_some() {
        return Ok(());
    }
    // Hedef yoksa hiçbir şeyi kapatmadan reddet.
    if !slot.device.lock().unwrap().profiles.iter().any(|p| p.id == id) {
        return Err("Bu ekip artık listede yok.".into());
    }
    let previous = slot.active();
    let old = slot.cur.write().unwrap().take();
    if let Some(old) = old {
        old.shutdown().await;
    }
    if let Some(t) = slot.forwarder.lock().unwrap().take() {
        t.abort();
    }
    crate::reset_tray(app);
    let opened = match open(app, id).await {
        Ok(()) => Ok(()),
        Err(e) => {
            // Yeni ekip açılamadı: önceki ekibi geri aç ki uygulama motorsuz kalmasın.
            if let Some(prev) = previous.filter(|p| *p != id) {
                let _ = open(app, prev).await;
            }
            Err(format!("Ekip açılamadı: {e}"))
        }
    };
    if opened.is_ok() {
        let mut d = slot.device.lock().unwrap();
        let _ = profiles::set_active(&slot.root, &mut d, id);
    }
    // Arayüz her iki durumda da güncel motoru yeniden yüklesin.
    let _ = app.emit("profile-switched", slot.active().map(|u| u.to_string()).unwrap_or_default());
    #[cfg(not(target_os = "macos"))]
    crate::native::ekip_degisti();
    opened
}

#[derive(Serialize)]
pub struct ProfileDto {
    pub id: String,
    pub team_name: Option<String>,
    pub last_opened: i64,
    pub active: bool,
}

#[derive(Serialize)]
pub struct ProfilesDto {
    pub profiles: Vec<ProfileDto>,
    /// Yeni ekip ekleniyorsa vazgeçince dönülecek ekibin adı.
    pub returning_to: Option<String>,
}

#[tauri::command]
pub fn list_profiles(slot: tauri::State<'_, EngineSlot>) -> ProfilesDto {
    let d = slot.device.lock().unwrap();
    let pending = *slot.pending.lock().unwrap();
    let returning_to = pending.filter(|(p, _)| d.active == Some(*p)).and_then(|(_, back)| d.profiles.iter().find(|p| p.id == back)).and_then(|p| p.team_name.clone());
    ProfilesDto {
        profiles: d
            .profiles
            .iter()
            // Yeni ekip için açılmış boş profil listede görünmez.
            .filter(|p| p.team_name.is_some() || d.active == Some(p.id))
            .map(|p| ProfileDto { id: p.id.to_string(), team_name: p.team_name.clone(), last_opened: p.last_opened, active: d.active == Some(p.id) })
            .collect(),
        returning_to,
    }
}

fn parse(id: &str) -> Result<Uuid, String> {
    Uuid::parse_str(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn switch_profile(app: AppHandle, id: String) -> Result<(), String> {
    let id = parse(&id)?;
    // Yarım kalan "yeni ekip" profilinden başka bir ekibe geçiliyorsa boş profili temizle.
    let pending = app.state::<EngineSlot>().pending.lock().unwrap().take();
    switch_to(&app, id).await?;
    if let Some((empty, _)) = pending {
        let slot = app.state::<EngineSlot>();
        if empty != id && is_empty(&slot.root, empty) {
            let mut d = slot.device.lock().unwrap();
            let _ = profiles::remove_profile(&slot.root, &mut d, empty);
        }
    }
    Ok(())
}

/// Yeni ekip kurmak ya da katılmak için boş bir profil açıp ona geçer.
#[tauri::command]
pub async fn new_profile(app: AppHandle) -> Result<String, String> {
    let slot = app.state::<EngineSlot>();
    let back = slot.active().ok_or("seçili ekip yok")?;
    let id = {
        let mut d = slot.device.lock().unwrap();
        profiles::create_profile(&slot.root, &mut d).map_err(|e| e.to_string())?
    };
    *slot.pending.lock().unwrap() = Some((id, back));
    switch_to(&app, id).await?;
    Ok(id.to_string())
}

/// Yeni ekip eklemekten vazgeç: boş profili sil, önceki ekibe dön.
#[tauri::command]
pub async fn cancel_new_profile(app: AppHandle) -> Result<(), String> {
    let slot = app.state::<EngineSlot>();
    let Some((empty, back)) = *slot.pending.lock().unwrap() else {
        let _ = app.emit("profile-switched", slot.active().map(|u| u.to_string()).unwrap_or_default());
        #[cfg(not(target_os = "macos"))]
        crate::native::ekip_degisti();
        return Ok(());
    };
    switch_to(&app, back).await?;
    *slot.pending.lock().unwrap() = None;
    if !is_empty(&slot.root, empty) {
        return Ok(());
    }
    let mut d = slot.device.lock().unwrap();
    profiles::remove_profile(&slot.root, &mut d, empty).map_err(|e| e.to_string())
}

/// Ekip kuruldu ya da katılındı: profil artık kalıcı.
#[tauri::command]
pub fn confirm_new_profile(app: AppHandle) {
    let slot = app.state::<EngineSlot>();
    *slot.pending.lock().unwrap() = None;
    if let (Some(id), Some(e)) = (slot.active(), slot.engine()) {
        remember_team_name(&slot, id, &e);
    }
}

/// Ayrıldığın bir ekibi listeden kaldırır. Klasörlere ve geçmişlerine dokunulmaz (profil klasörü diskte kalır).
#[tauri::command]
pub fn forget_profile(slot: tauri::State<'_, EngineSlot>, id: String) -> Result<(), String> {
    let id = parse(&id)?;
    if slot.active() == Some(id) {
        return Err("Seçili ekip kaldırılamaz; önce başka bir ekibe geç.".into());
    }
    let mut d = slot.device.lock().unwrap();
    d.profiles.retain(|p| p.id != id);
    profiles::save(&slot.root, &d).map_err(|e| e.to_string())
}

/// Klasör başka bir ekipte senkronlanıyorsa açıklayıcı hata.
pub fn check_folder_free(slot: &EngineSlot, path: &std::path::Path) -> Result<(), String> {
    let d = slot.device.lock().unwrap();
    let Some(active) = d.active else { return Ok(()) };
    match profiles::folder_owner(&slot.root, &d, path, active) {
        Some((_, Some(name))) => Err(format!("Bu klasör {name} ekibinde senkronlanıyor. Bir klasör aynı anda tek bir ekipte olabilir.")),
        Some((_, None)) => Err("Bu klasör başka bir ekipte senkronlanıyor. Bir klasör aynı anda tek bir ekipte olabilir.".into()),
        None => Ok(()),
    }
}

/// Klasörü RustSync'ten tamamen kaldırır: seçili ekipten ve aynı yolu senkronlayan diğer tüm ekiplerden.
/// Bilgisayardaki dosyalara ve geçmişe dokunulmaz.
#[tauri::command]
pub async fn forget_folder(app: AppHandle, folder_id: String) -> Result<(), String> {
    let id = parse(&folder_id)?;
    let slot = app.state::<EngineSlot>();
    let engine = slot.engine().ok_or("Ekip değiştiriliyor, birkaç saniye sonra tekrar dene.")?;
    let path = engine.settings().folders.iter().find(|f| f.id == id).map(|f| f.path.clone());
    engine.remove_folder(id).await.map_err(|e| e.to_string())?;
    // Diğer ekiplerin motorları kapalı: ayar dosyalarından doğrudan çıkar.
    let (root, others) = {
        let d = slot.device.lock().unwrap();
        (slot.root.clone(), d.profiles.iter().filter(|p| Some(p.id) != d.active).map(|p| p.id).collect::<Vec<_>>())
    };
    for pid in others {
        let dir = profiles::profile_dir(&root, pid);
        let Some(mut s) = read_settings(&root, pid) else { continue };
        let before = s.folders.len();
        s.folders.retain(|f| f.id != id && path.as_ref().is_none_or(|p| !profiles::same_path(&f.path, p)));
        if s.folders.len() != before {
            s.save(&dir).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
