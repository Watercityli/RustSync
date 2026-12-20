//! RustSync telefon uygulaması. Masaüstündeki motorun aynısı çalışır; telefon ekibe normal üye olarak katılır
//! ama klasörleri indirmez: dosyalara, klasörü tutan bir bilgisayardan bakar (bkz. `rustsync_core::remote`).
//! Sohbet ve ses masaüstüyle aynı yoldan gider.

mod ag;
mod baglanti;
mod ekran;
mod goruntu;
mod klasor;
mod ortak;

use rustsync_core::engine::{ChatDto, Engine, EngineEvent, TeamDto};
use rustsync_core::net::NetMode;
use std::path::PathBuf;
use tauri::ipc::{Channel, InvokeBody, InvokeResponseBody, Request, Response};
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub(crate) fn uuid(s: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(s).map_err(err)
}

pub(crate) struct App {
    engine: Engine,
    cache: PathBuf,
    /// Senkron klasörlerinin kökü (bkz. klasor.rs).
    root: PathBuf,
    /// Klasörlerin son durumu.
    states: klasor::States,
    /// Önizleme kapatılınca süren indirme bırakılır (yarım parça kalır, sonra kaldığı yerden devam eder).
    fetch_gen: std::sync::atomic::AtomicU64,
    /// Yükleme: arayüz seçilen dosyayı parça parça buraya yazar, sonra bilgisayara gönderilir. Aynı anda bir tane.
    upload: std::sync::Mutex<Option<Upload>>,
    up_gen: std::sync::atomic::AtomicU64,
}

struct Upload {
    path: PathBuf,
    file: std::fs::File,
    size: u64,
    written: u64,
}

/// Telefona indirilip açılabilecek en büyük dosya.
const MAX_PREVIEW: u64 = 2 * 1024 * 1024 * 1024;
/// İçeriği arayüze bellekte gönderilen en büyük dosya (metin ve yedek önizleme).
pub(crate) const MAX_INLINE: u64 = 64 * 1024 * 1024;

#[derive(serde::Serialize)]
struct Status {
    name: String,
    me: String,
    team: Option<TeamDto>,
}

#[tauri::command]
fn m_status(app: State<'_, App>) -> Status {
    Status {
        name: app.engine.settings().device_name,
        me: rustsync_core::team::hex(&app.engine.node_id()),
        team: app.engine.team(),
    }
}

#[tauri::command]
fn m_set_name(app: State<'_, App>, name: String) -> CmdResult<()> {
    app.engine.set_device_name(&name).map_err(err)
}

#[tauri::command]
async fn m_join(app: State<'_, App>, code: String) -> CmdResult<()> {
    app.engine.join(code.trim()).await.map_err(err)
}

#[tauri::command]
async fn m_leave(app: State<'_, App>) -> CmdResult<()> {
    app.engine.leave_team().await.map_err(err)
}

#[tauri::command]
fn get_chat(app: State<'_, App>, limit: usize) -> Vec<ChatDto> {
    app.engine.chat(limit)
}

#[tauri::command]
async fn send_chat(app: State<'_, App>, text: String, reply_to: Option<String>) -> CmdResult<ChatDto> {
    app.engine.send_chat_reply(&text, reply_to.as_deref()).await.map_err(err)
}

#[tauri::command]
async fn edit_chat(app: State<'_, App>, id: String, text: String) -> CmdResult<ChatDto> {
    app.engine.edit_chat(&id, &text).await.map_err(err)
}

#[tauri::command]
async fn delete_chat(app: State<'_, App>, id: String) -> CmdResult<ChatDto> {
    app.engine.delete_chat(&id).await.map_err(err)
}

#[tauri::command]
async fn react_chat(app: State<'_, App>, id: String, emoji: String, on: bool) -> CmdResult<ChatDto> {
    app.engine.react_chat(&id, &emoji, on).await.map_err(err)
}

// --- Ekip işleri: telefon da ekip kurar, davet eder, yönetir (bilgisayardakiyle aynı motor çağrıları). ---

/// Yeni ekip kurar; telefon ekibin sahibi olur.
#[tauri::command]
async fn m_create_team(app: State<'_, App>, name: String) -> CmdResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Ekibe bir ad ver.".into());
    }
    app.engine.create_team(name).await.map(|_| ()).map_err(err)
}

#[tauri::command]
async fn m_rename_team(app: State<'_, App>, name: String) -> CmdResult<()> {
    app.engine.rename_team(name.trim()).await.map_err(err)
}

/// RS ile başlayan 5 kutuluk kod; 2 dakika geçerli, tek kullanımlık.
#[tauri::command]
async fn m_create_invite(app: State<'_, App>) -> CmdResult<rustsync_core::engine::Invite> {
    app.engine.create_invite().await.map_err(err)
}

#[tauri::command]
fn m_cancel_invite(app: State<'_, App>) {
    app.engine.cancel_invite();
}

#[tauri::command]
async fn m_remove_member(app: State<'_, App>, member_id: String) -> CmdResult<()> {
    app.engine.remove_member(&member_id).await.map_err(err)
}

#[tauri::command]
async fn m_set_role(app: State<'_, App>, member_id: String, role: rustsync_core::team::Role) -> CmdResult<()> {
    app.engine.set_role(&member_id, role).await.map_err(err)
}

#[tauri::command]
async fn m_set_team_settings(app: State<'_, App>, settings: rustsync_core::team::TeamSettings) -> CmdResult<()> {
    app.engine.set_team_settings(settings).await.map_err(err)
}

/// Rollerin izinleri (sadece sahip).
#[tauri::command]
async fn m_set_role_perms(app: State<'_, App>, perms: rustsync_core::team::RolePerms) -> CmdResult<()> {
    app.engine.set_role_perms(perms).await.map_err(err)
}

/// Davet kodunun QR'ı (SVG). Başka bir telefon bunu okutup katılabilir.
#[tauri::command]
fn m_invite_qr(code: String) -> CmdResult<String> {
    rustsync_core::qr::svg(&code).map_err(err)
}

/// Bütün sohbet geçmişinde arar (diskten okur, ana iş parçacığını tutmasın).
#[tauri::command(async)]
fn search_chat(app: State<'_, App>, query: String, limit: usize) -> Vec<ChatDto> {
    app.engine.search_chat(&query, limit.min(500))
}

#[tauri::command]
fn read_attachment(app: State<'_, App>, path: String) -> CmdResult<Response> {
    app.engine.read_attachment(&path).map(Response::new).map_err(err)
}

#[tauri::command]
async fn remote_list(app: State<'_, App>, folder_id: String, dir: String) -> CmdResult<Vec<rustsync_core::remote::RemoteEntry>> {
    app.engine.remote_list(uuid(&folder_id)?, &dir).await.map_err(err)
}

/// Önbellek bu boyutu aşınca en eski açılan dosyalar silinir (telefonun yeri dolmasın).
const CACHE_LIMIT: u64 = 1024 * 1024 * 1024;

/// Dosyayı telefona (önbelleğe) indirir ve yolunu verir. İlerleme `[alınan, toplam]`.
async fn fetch_cached(app: &App, folder_id: &str, path: &str, size: u64, on_progress: &Channel<(u64, u64)>) -> CmdResult<PathBuf> {
    if size > MAX_PREVIEW {
        return Err("Bu dosya telefonda açmak için çok büyük (2 GB üstü).".into());
    }
    let folder = uuid(folder_id)?;
    // Önbellekte klasör + yol karması ile tutulur; aynı dosya ikinci açılışta tekrar inmez. Uzantı korunur
    // ki oynatıcı türü tanısın.
    let key = blake3::hash(format!("{folder}/{path}").as_bytes()).to_hex();
    let ext: String = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .unwrap_or_default();
    let dir = app.cache.join("dosyalar");
    let dest = dir.join(format!("{}{ext}", &key[..32]));
    let cached = std::fs::metadata(&dest).map(|m| m.len() == size).unwrap_or(false);
    if cached {
        // Son kullanılan en sona silinsin.
        let _ = std::fs::File::options().append(true).open(&dest).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    } else {
        // Önce yer aç: yeni dosya sığsın.
        trim_cache(&dir, CACHE_LIMIT.saturating_sub(size), None).await;
        let last = std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
        let gen = app.fetch_gen.load(std::sync::atomic::Ordering::SeqCst);
        let fetch = app.engine.remote_fetch(folder, path, &dest, |d, t| {
            let mut l = last.lock().unwrap();
            if d == t || l.elapsed() >= std::time::Duration::from_millis(150) {
                *l = std::time::Instant::now();
                let _ = on_progress.send((d, t));
            }
        });
        let cancelled = async {
            while app.fetch_gen.load(std::sync::atomic::Ordering::SeqCst) == gen {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        };
        tokio::select! {
            r = fetch => r.map_err(err)?,
            _ = cancelled => return Err("İptal edildi.".into()),
        }
    }
    trim_cache(&dir, CACHE_LIMIT, Some(&dest)).await;
    Ok(dest)
}

/// Önbelleği `limit` altına indirir; en eski dokunulan dosyadan başlar, `keep` silinmez.
async fn trim_cache(dir: &std::path::Path, limit: u64, keep: Option<&std::path::Path>) {
    let mut files = vec![];
    if let Ok(mut rd) = tokio::fs::read_dir(dir).await {
        while let Ok(Some(e)) = rd.next_entry().await {
            if let Ok(m) = e.metadata().await {
                if m.is_file() {
                    files.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()));
                }
            }
        }
    }
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, p) in files {
        if total <= limit {
            break;
        }
        if Some(p.as_path()) == keep {
            continue;
        }
        if tokio::fs::remove_file(&p).await.is_ok() {
            total -= len;
        }
    }
}

/// Metin önizlemesi için küçük dosyanın içeriği.
#[tauri::command]
async fn remote_open(app: State<'_, App>, folder_id: String, path: String, size: u64, on_progress: Channel<(u64, u64)>) -> CmdResult<Response> {
    if size > MAX_INLINE {
        return Err("Dosya önizleme için çok büyük.".into());
    }
    let dest = fetch_cached(&app, &folder_id, &path, size, &on_progress).await?;
    let b = tokio::fs::read(&dest).await.map_err(err)?;
    Ok(Response::new(b))
}

/// Resim, video ve ses için önbellekteki yol: arayüz dosyayı belleğe kopyalamadan doğrudan oynatır
/// (büyük videoda telefonun belleği dolup uygulama kapanmasın).
#[tauri::command]
async fn remote_path(app: State<'_, App>, folder_id: String, path: String, size: u64, on_progress: Channel<(u64, u64)>) -> CmdResult<String> {
    let dest = fetch_cached(&app, &folder_id, &path, size, &on_progress).await?;
    Ok(dest.to_string_lossy().into_owned())
}

/// Açık önizleme kapatıldı: süren indirmeyi bırak.
#[tauri::command]
fn remote_cancel(app: State<'_, App>) {
    app.fetch_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

// --- Telefondan klasöre yükleme ---
//
// Telefonda seçilen dosya (galeri, dosyalar...) arayüzde `File` olarak gelir; content:// yolunu Rust doğrudan
// açamadığı için arayüz onu 1 MB'lık parçalarla önbellekteki geçici dosyaya yazar, sonra motor bilgisayara yollar.

fn up_dir(app: &App) -> PathBuf {
    app.cache.join("yukle")
}

/// Yeni yükleme başlar (öncekinin yarım kalanı silinir).
#[tauri::command]
fn up_begin(app: State<'_, App>, size: u64) -> CmdResult<()> {
    if size > rustsync_core::remote::MAX_UPLOAD {
        return Err("Dosya çok büyük (4 GB üstü).".into());
    }
    let mut cur = app.upload.lock().unwrap();
    if let Some(old) = cur.take() {
        let _ = std::fs::remove_file(&old.path);
    }
    let dir = up_dir(&app);
    std::fs::create_dir_all(&dir).map_err(err)?;
    let path = dir.join(format!("{:016x}.part", rand_u64()));
    let file = std::fs::File::create(&path).map_err(|_| "Telefonda geçici dosya açılamadı (yer dolmuş olabilir).".to_string())?;
    *cur = Some(Upload { path, file, size, written: 0 });
    Ok(())
}

pub(crate) fn rand_u64() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    u64::from(t.subsec_nanos()) ^ t.as_secs().rotate_left(32) ^ u64::from(std::process::id())
}

/// Bir parça (ham bayt).
#[tauri::command]
fn up_part(app: State<'_, App>, request: Request<'_>) -> CmdResult<u64> {
    use std::io::Write;
    let owned;
    let b: &[u8] = match request.body() {
        InvokeBody::Raw(b) => b,
        InvokeBody::Json(v) => {
            owned = rustsync_core::ipc::json_bytes(v).ok_or("parça okunamadı")?;
            &owned
        }
    };
    let mut cur = app.upload.lock().unwrap();
    let up = cur.as_mut().ok_or("yükleme başlamamış")?;
    if up.written + b.len() as u64 > up.size {
        return Err("dosya beklenenden büyük geldi".into());
    }
    up.file.write_all(b).map_err(|_| "Telefonda yer kalmadı.".to_string())?;
    up.written += b.len() as u64;
    Ok(up.written)
}

/// Hazırlanan dosyayı bilgisayara gönderir; kaydedilen yolu verir. İlerleme `[gönderilen, toplam]`.
#[tauri::command]
async fn up_send(app: State<'_, App>, folder_id: String, dir: String, name: String, on_progress: Channel<(u64, u64)>) -> CmdResult<String> {
    let folder = uuid(&folder_id)?;
    let path = {
        let mut cur = app.upload.lock().unwrap();
        let up = cur.take().ok_or("yükleme başlamamış")?;
        if up.written != up.size {
            let _ = std::fs::remove_file(&up.path);
            return Err("dosya telefonda tam okunamadı".into());
        }
        up.file.sync_all().map_err(err)?;
        up.path
    };
    let last = std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
    let gen = app.up_gen.load(std::sync::atomic::Ordering::SeqCst);
    let send = app.engine.remote_put(folder, &dir, &path, &name, |d, t| {
        let mut l = last.lock().unwrap();
        if d == t || l.elapsed() >= std::time::Duration::from_millis(150) {
            *l = std::time::Instant::now();
            let _ = on_progress.send((d, t));
        }
    });
    let cancelled = async {
        while app.up_gen.load(std::sync::atomic::Ordering::SeqCst) == gen {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    };
    let res = tokio::select! {
        r = send => r.map_err(err),
        _ = cancelled => Err("İptal edildi.".into()),
    };
    let _ = tokio::fs::remove_file(&path).await;
    res
}

/// Hazırlanan dosyayı (tam yazıldıysa) alır; yolu döner. Yarım kalmışsa siler.
pub(crate) fn take_upload(app: &App) -> CmdResult<PathBuf> {
    let mut cur = app.upload.lock().unwrap();
    let up = cur.take().ok_or("yükleme başlamamış")?;
    if up.written != up.size {
        let _ = std::fs::remove_file(&up.path);
        return Err("dosya telefonda tam okunamadı".into());
    }
    up.file.sync_all().map_err(err)?;
    Ok(up.path)
}

/// Telefonda hazırlanan dosyayı sohbete ek olarak gönderir (her tür dosya; en fazla 100 MB).
#[tauri::command]
async fn up_chat(app: State<'_, App>, name: String, text: Option<String>) -> CmdResult<ChatDto> {
    let path = {
        let mut cur = app.upload.lock().unwrap();
        let up = cur.take().ok_or("yükleme başlamamış")?;
        if up.written != up.size {
            let _ = std::fs::remove_file(&up.path);
            return Err("dosya telefonda tam okunamadı".into());
        }
        up.path
    };
    let res = app.engine.send_chat_path(text.as_deref().unwrap_or(""), &path, Some(&name)).await.map_err(err);
    let _ = tokio::fs::remove_file(&path).await;
    res
}

/// Yüklemeyi bırak (hazırlanırken ya da gönderilirken).
#[tauri::command]
fn up_cancel(app: State<'_, App>) {
    app.up_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if let Some(old) = app.upload.lock().unwrap().take() {
        let _ = std::fs::remove_file(&old.path);
    }
}

/// Uygulama öne geldi ya da ağ değişti.
#[tauri::command]
async fn m_resume(app: State<'_, App>) -> CmdResult<()> {
    app.engine.resume().await;
    Ok(())
}

/// Önbelleği temizler (telefonda yer açmak için).
#[tauri::command]
async fn m_clear_cache(app: State<'_, App>) -> CmdResult<u64> {
    let dir = app.cache.join("dosyalar");
    let mut freed = 0;
    if let Ok(mut rd) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(e)) = rd.next_entry().await {
            if let Ok(m) = e.metadata().await {
                if m.is_file() && tokio::fs::remove_file(e.path()).await.is_ok() {
                    freed += m.len();
                }
            }
        }
    }
    Ok(freed)
}

// --- Ses: masaüstündeki voice.svelte.ts aynen kullanılıyor, komut adları aynı. ---

#[tauri::command]
async fn voice_join(app: State<'_, App>, on_frame: Channel<InvokeResponseBody>) -> CmdResult<()> {
    let mut rx = app.engine.voice_join().await.map_err(err)?;
    tauri::async_runtime::spawn(async move {
        while let Some(f) = rx.recv().await {
            let mut b = Vec::with_capacity(66 + f.data.len());
            b.extend_from_slice(f.peer.as_bytes());
            b.extend_from_slice(&f.seq.to_be_bytes());
            b.extend_from_slice(&f.data);
            if on_frame.send(InvokeResponseBody::Raw(b)).is_err() {
                break;
            }
        }
    });
    Ok(())
}

#[tauri::command]
async fn voice_leave(app: State<'_, App>) -> CmdResult<()> {
    app.engine.voice_leave().await;
    Ok(())
}

#[tauri::command]
fn voice_send(app: State<'_, App>, request: Request<'_>) {
    match request.body() {
        InvokeBody::Raw(b) => app.engine.voice_send(b),
        InvokeBody::Json(v) => {
            if let Some(b) = rustsync_core::ipc::json_bytes(v) {
                app.engine.voice_send(&b);
            }
        }
    }
}

#[tauri::command]
fn voice_ipc_stats() -> serde_json::Value {
    serde_json::Value::Null
}

/// Telefonda bas-konuş tuşu yok; ses kodu çağırırsa sessizce geçsin.
#[tauri::command]
fn ptt_watch(vkey: u32) {
    let _ = vkey;
}

#[tauri::command]
fn ptt_stop() {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let cache = app.path().app_cache_dir().unwrap_or_else(|_| data.join("cache"));
            let (engine, mut rx) = tauri::async_runtime::block_on(Engine::start(data.join("motor"), NetMode::Internet))?;
            // İlk açılışta bilgisayar adı yerine "Telefon" görünsün.
            let n = engine.settings().device_name;
            if engine.team().is_none() && (n.trim().is_empty() || n == "bilgisayar" || n == "localhost") {
                let _ = engine.set_device_name("Telefon");
            }
            let handle = app.handle().clone();
            let states: klasor::States = Default::default();
            let st = states.clone();
            tauri::async_runtime::spawn(async move {
                while let Some(ev) = rx.recv().await {
                    // Klasör durumlarını sakla: Dosyalar ekranı açılınca son durumu buradan okur.
                    if let EngineEvent::State { folder, state } = &ev {
                        st.lock().unwrap().insert(*folder, state.clone());
                    }
                    let _ = handle.emit("engine-event", &ev);
                }
            });
            // Ağ türüne göre senkron (mobil veride bekle/sor) ve uygulama kapalıyken senkron ayarı.
            ag::baslat(engine.clone(), &data, app.handle().clone(), states.clone());
            let root = klasor::sync_root(app.handle());
            // Telefondaki klasörlerin dosyaları uygulamanın içinde de açılabilsin (resim, video).
            let _ = app.asset_protocol_scope().allow_directory(&root, true);
            // Önceki açılıştan yarım kalan yükleme parçaları gitsin.
            let _ = std::fs::remove_dir_all(cache.join("yukle"));
            app.manage(App { engine, cache, root, states, fetch_gen: Default::default(), upload: Default::default(), up_gen: Default::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            m_status,
            m_set_name,
            m_join,
            m_leave,
            m_create_team,
            m_rename_team,
            m_create_invite,
            m_cancel_invite,
            m_remove_member,
            m_set_role,
            m_set_team_settings,
            m_set_role_perms,
            m_invite_qr,
            ag::m_net_settings,
            ag::m_set_net_settings,
            ag::m_pending_download,
            ag::m_approvals,
            ag::m_answer_approval,
            search_chat,
            get_chat,
            send_chat,
            edit_chat,
            delete_chat,
            react_chat,
            read_attachment,
            remote_list,
            remote_open,
            remote_path,
            remote_cancel,
            up_begin,
            up_part,
            up_send,
            up_chat,
            up_cancel,
            m_resume,
            m_clear_cache,
            voice_join,
            voice_leave,
            voice_send,
            voice_ipc_stats,
            ptt_watch,
            ptt_stop,
            klasor::m_folders,
            klasor::m_join_folder,
            klasor::m_share_folder,
            klasor::m_leave_folder,
            klasor::m_browse,
            klasor::m_local_path,
            klasor::m_local_read,
            klasor::m_add_file,
            klasor::m_new_dir,
            klasor::m_delete,
            klasor::m_rename,
            klasor::m_lock,
            klasor::m_unlock,
            klasor::m_sync_now,
            klasor::m_set_auto_sync,
            klasor::m_pause,
            klasor::m_resume_sync,
            klasor::m_pause_state,
            klasor::m_history,
            klasor::m_file_history,
            klasor::m_restore,
            klasor::m_deleted,
            klasor::m_search_files,
            klasor::m_file_bytes,
            klasor::m_file_diff,
            klasor::m_conflicts,
            klasor::m_resolve,
            klasor::m_selective_tree,
            klasor::m_set_local_exclude,
            klasor::m_local_exclude,
            klasor::m_get_ignore,
            klasor::m_set_ignore,
            klasor::m_speed_limits,
            klasor::m_set_speed_limits,
            klasor::m_storage,
            baglanti::link_create,
            baglanti::link_list,
            baglanti::link_revoke,
            baglanti::link_forget,
            baglanti::link_looks,
            baglanti::link_peek,
            baglanti::link_receive,
            ortak::coedit_open,
            ortak::coedit_update,
            ortak::coedit_aware,
            ortak::coedit_close,
            goruntu::screen_subscribe,
            goruntu::screen_stop,
            goruntu::screen_watch,
            goruntu::screen_request_key,
            goruntu::camera_start,
            goruntu::camera_stop,
            goruntu::camera_watched,
            goruntu::camera_watch,
            goruntu::camera_request_key,
            goruntu::camera_send,
            goruntu::control_state,
            goruntu::control_request,
            goruntu::control_release,
            goruntu::control_input,
            goruntu::control_answer,
            goruntu::control_revoke,
            goruntu::control_trusted,
            goruntu::set_control_trusted,
            goruntu::phone_control
        ])
        .build(tauri::generate_context!())
        .expect("RustSync açılamadı")
        .run(|_app, _ev| {
            // Android: arka plan senkronu açıkken uygulama son kartlardan kaydırılıp kapatılsa da süreç ön plan
            // servisiyle ayakta kalıyor. O zaman Tauri "pencere kalmadı, çık" demesin; motor çalışmaya devam etsin.
            // Kullanıcı uygulamayı yeniden açınca yeni ekran için pencereyi biz kuruyoruz (yoksa boş kalır).
            #[cfg(target_os = "android")]
            match _ev {
                tauri::RunEvent::ExitRequested { api, .. } => api.prevent_exit(),
                tauri::RunEvent::ActivityRequested { activity_id, .. } => {
                    use std::sync::atomic::{AtomicU32, Ordering};
                    static N: AtomicU32 = AtomicU32::new(1);
                    let label = format!("main-{}", N.fetch_add(1, Ordering::SeqCst));
                    let _ = tauri::WebviewWindowBuilder::new(_app, label, tauri::WebviewUrl::App("index.html".into()))
                        .activity_id(activity_id)
                        .build();
                }
                _ => {}
            }
        });
}
