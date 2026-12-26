use std::path::PathBuf;

use rustsync_core::engine::{ChatDto, Invite, TeamDto};
use crate::profile::CurEngine;
use rustsync_core::merge::{Conflict, Resolution};
use rustsync_core::store::ChangeKind;
use serde::Serialize;
use uuid::Uuid;

// Not: `async` yazılmayan komutlar pencerenin ana iş parçacığında çalışır; diske dokunan komut (ek okuma,
// klasör listeleme, sohbet geçmişi) orada uzun sürerse pencere donar. Bu yüzden onlar `command(async)`.
// Ses ve ekran paketleri gibi sırası önemli, çok sık gelen ve hemen biten komutlar ana iş parçacığında kalır.

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn uuid(s: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(s).map_err(err)
}

fn oid(s: &str) -> CmdResult<git2::Oid> {
    git2::Oid::from_str(s).map_err(err)
}

#[derive(Serialize)]
pub struct FolderDto {
    pub id: String,
    pub path: String,
    pub name: String,
    pub debounce_secs: u64,
    pub auto_sync: bool,
}

#[derive(Serialize)]
pub struct SettingsDto {
    pub device_name: String,
    pub peer_name: Option<String>,
    pub folders: Vec<FolderDto>,
}

#[derive(Serialize)]
pub struct ChangeDto {
    pub path: String,
    pub kind: &'static str,
    pub from: Option<String>,
    pub additions: Option<usize>,
    pub deletions: Option<usize>,
}

#[derive(Serialize)]
pub struct CommitDto {
    pub id: String,
    pub author: String,
    pub time: i64,
    pub merge: bool,
    pub changed: Vec<ChangeDto>,
}

#[derive(Serialize)]
pub struct DiffDto {
    pub before: Option<String>,
    pub after: Option<String>,
    pub binary: bool,
    pub too_large: bool,
}

/// Geçmişte farkı gösterilecek en büyük dosya.
const MAX_DIFF_BYTES: u64 = 2 * 1024 * 1024;

#[tauri::command]
pub fn get_settings(engine: CurEngine) -> SettingsDto {
    let s = engine.settings();
    SettingsDto {
        device_name: s.device_name,
        peer_name: s.peer.map(|p| p.name),
        folders: s
            .folders
            .into_iter()
            .map(|f| FolderDto {
                id: f.id.to_string(),
                name: f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                path: f.path.to_string_lossy().into_owned(),
                debounce_secs: f.debounce_secs,
                auto_sync: f.auto_sync,
            })
            .collect(),
    }
}

#[tauri::command]
pub async fn sync_now(engine: CurEngine, folder_id: String) -> CmdResult<()> {
    engine.sync_now(uuid(&folder_id)?).await;
    Ok(())
}

#[tauri::command]
pub async fn add_folder(
    engine: CurEngine,
    slot: tauri::State<'_, crate::profile::EngineSlot>,
    path: String,
    as_source: bool,
    id: Option<String>,
) -> CmdResult<String> {
    crate::profile::check_folder_free(&slot, std::path::Path::new(&path))?;
    let id = id.map(|s| uuid(&s)).transpose()?;
    engine.add_folder(PathBuf::from(path), as_source, id).await.map(|u| u.to_string()).map_err(err)
}

#[tauri::command]
pub async fn remove_folder(engine: CurEngine, folder_id: String) -> CmdResult<()> {
    engine.remove_folder(uuid(&folder_id)?).await.map_err(err)
}

#[tauri::command]
pub async fn get_history(engine: CurEngine, folder_id: String, limit: usize, since: Option<i64>) -> CmdResult<Vec<CommitDto>> {
    let id = uuid(&folder_id)?;
    let h = engine.history_since(id, limit, since).await.map_err(err)?;
    Ok(h.into_iter()
        .map(|c| CommitDto {
            id: c.id.to_string(),
            author: c.author,
            time: c.time,
            merge: c.merge,
            changed: c
                .changed
                .into_iter()
                .map(|ch| {
                    let (kind, from) = match ch.kind {
                        ChangeKind::Added => ("added", None),
                        ChangeKind::Modified => ("modified", None),
                        ChangeKind::Deleted => ("deleted", None),
                        ChangeKind::Renamed { from } => ("renamed", Some(from.to_string_lossy().into_owned())),
                    };
                    ChangeDto {
                        path: ch.path.to_string_lossy().replace('\\', "/"),
                        kind,
                        from,
                        additions: ch.additions,
                        deletions: ch.deletions,
                    }
                })
                .collect(),
        })
        .collect())
}

/// Tek dosyanın sürümleri (en yenisi başta).
#[tauri::command]
pub async fn get_file_history(
    engine: CurEngine,
    folder_id: String,
    path: String,
    limit: usize,
) -> CmdResult<Vec<rustsync_core::store::FileVersion>> {
    engine.file_history(uuid(&folder_id)?, &PathBuf::from(path), limit.min(1000)).await.map_err(err)
}

#[derive(Serialize)]
pub struct Located {
    folder: String,
    path: String,
}

/// Gezgin'den gelen tam yol hangi paylaşılan klasörde (yoksa null).
#[tauri::command(async)]
pub fn locate_path(engine: CurEngine, path: String) -> Option<Located> {
    engine.locate(std::path::Path::new(&path)).map(|(id, rel)| Located { folder: id.to_string(), path: rel })
}

#[tauri::command]
pub async fn get_file_diff(
    engine: CurEngine,
    folder_id: String,
    commit_id: String,
    path: String,
) -> CmdResult<DiffDto> {
    let (fid, cid, path) = (uuid(&folder_id)?, oid(&commit_id)?, PathBuf::from(path));
    // Büyük dosyaların içeriği arayüze gönderilmez (donmasın).
    let (sb, sa) = engine.file_sizes(fid, cid, &path).await.map_err(err)?;
    if sb.unwrap_or(0).max(sa.unwrap_or(0)) > MAX_DIFF_BYTES {
        return Ok(DiffDto { before: None, after: None, binary: true, too_large: true });
    }
    let (b, a) = engine.file_diff(fid, cid, &path).await.map_err(err)?;
    let binary = [&b, &a].iter().any(|x| x.as_ref().is_some_and(|v| v.contains(&0) || std::str::from_utf8(v).is_err()));
    let txt = |v: Option<Vec<u8>>| if binary { None } else { v.map(|v| String::from_utf8_lossy(&v).into_owned()) };
    Ok(DiffDto { before: txt(b), after: txt(a), binary, too_large: false })
}

#[tauri::command(async)]
pub fn get_conflicts(engine: CurEngine, folder_id: String) -> CmdResult<Vec<Conflict>> {
    engine.conflicts(uuid(&folder_id)?).map_err(err)
}

#[tauri::command]
pub async fn resolve_conflicts(
    engine: CurEngine,
    folder_id: String,
    resolutions: Vec<(String, Resolution)>,
) -> CmdResult<()> {
    let res = resolutions.into_iter().map(|(p, r)| (PathBuf::from(p), r)).collect();
    engine.resolve(uuid(&folder_id)?, res).await.map_err(err)
}

/// Klasörde silinmiş ve şu an olmayan dosyalar (silinenler listesi).
#[tauri::command]
pub async fn get_deleted(engine: CurEngine, folder_id: String) -> CmdResult<Vec<rustsync_core::store::DeletedFile>> {
    engine.deleted_files(uuid(&folder_id)?).await.map_err(err)
}

/// Bütün klasörlerde adla dosya arama.
#[tauri::command]
pub async fn search_files(engine: CurEngine, query: String, limit: usize) -> Vec<rustsync_core::engine::FileHit> {
    engine.search_files(&query, limit.min(300)).await
}

/// Bir sürümdeki dosyanın içeriği (`after`: bu sürüm, değilse bir öncekisi); resim farkı için. En fazla 40 MB.
#[tauri::command]
pub async fn get_file_bytes(engine: CurEngine, folder_id: String, commit_id: String, path: String, after: bool) -> CmdResult<tauri::ipc::Response> {
    let (fid, cid, path) = (uuid(&folder_id)?, oid(&commit_id)?, PathBuf::from(path));
    let (sb, sa) = engine.file_sizes(fid, cid, &path).await.map_err(err)?;
    if (if after { sa } else { sb }).unwrap_or(0) > 40 * 1024 * 1024 {
        return Err("Resim çok büyük.".into());
    }
    let (b, a) = engine.file_diff(fid, cid, &path).await.map_err(err)?;
    Ok(tauri::ipc::Response::new((if after { a } else { b }).unwrap_or_default()))
}

#[tauri::command]
pub async fn restore(
    engine: CurEngine,
    folder_id: String,
    commit_id: String,
    path: Option<String>,
) -> CmdResult<()> {
    engine.restore(uuid(&folder_id)?, oid(&commit_id)?, path.map(PathBuf::from)).await.map_err(err)
}

#[tauri::command]
pub async fn get_pairing_code(engine: CurEngine) -> CmdResult<String> {
    engine.pairing_ticket().await.map_err(err)
}

#[tauri::command]
pub async fn pair_join(engine: CurEngine, code: String) -> CmdResult<()> {
    engine.pair_join(&code).await.map_err(err)
}

#[tauri::command]
pub async fn set_debounce(engine: CurEngine, folder_id: String, secs: u64) -> CmdResult<()> {
    let secs = secs.clamp(3, 600);
    engine.set_debounce(uuid(&folder_id)?, secs, secs.max(120)).await.map_err(err)
}

#[tauri::command(async)]
pub fn get_ignore(engine: CurEngine, folder_id: String) -> CmdResult<String> {
    let root = engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    Ok(std::fs::read_to_string(rustsync_core::ignore::ignore_file_for(&root)).unwrap_or_default())
}

#[tauri::command(async)]
pub fn set_ignore(engine: CurEngine, folder_id: String, text: String) -> CmdResult<()> {
    let root = engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    let bozuk = rustsync_core::ignore::IgnoreMatcher::hatali_satirlar(&text);
    if !bozuk.is_empty() {
        return Err(format!("Şu kurallar geçersiz, düzeltip tekrar kaydet: {}", bozuk.join(", ")));
    }
    std::fs::write(rustsync_core::ignore::ignore_file_for(&root), text).map_err(err)
}

#[tauri::command]
pub async fn lock_file(engine: CurEngine, folder_id: String, path: String) -> CmdResult<()> {
    engine.lock_file(uuid(&folder_id)?, &path).await.map_err(err)
}

#[tauri::command]
pub async fn unlock_file(engine: CurEngine, folder_id: String, path: String) -> CmdResult<()> {
    engine.unlock_file(uuid(&folder_id)?, &path).await.map_err(err)
}

#[tauri::command]
pub async fn get_folder_size(engine: CurEngine, folder_id: String) -> CmdResult<rustsync_core::engine::FolderSize> {
    engine.folder_size(uuid(&folder_id)?).await.map_err(err)
}

#[tauri::command]
pub async fn selective_tree(engine: CurEngine, folder_id: String, dir: String) -> CmdResult<Vec<rustsync_core::engine::SelectEntry>> {
    engine.selective_tree(uuid(&folder_id)?, &dir).await.map_err(err)
}

#[tauri::command]
pub async fn get_local_exclude(engine: CurEngine, folder_id: String) -> CmdResult<Vec<String>> {
    engine.local_exclude(uuid(&folder_id)?).map_err(err)
}

#[tauri::command]
pub async fn set_local_exclude(engine: CurEngine, folder_id: String, paths: Vec<String>) -> CmdResult<()> {
    engine.set_local_exclude(uuid(&folder_id)?, paths).await.map_err(err)
}

#[tauri::command]
pub async fn get_repo_size(engine: CurEngine, folder_id: String) -> CmdResult<u64> {
    engine.repo_size(uuid(&folder_id)?).await.map_err(err)
}

#[tauri::command]
pub fn get_team(engine: CurEngine) -> Option<TeamDto> {
    engine.team()
}

#[tauri::command]
pub async fn create_team(engine: CurEngine, name: String) -> CmdResult<()> {
    engine.create_team(&name).await.map(|_| ()).map_err(err)
}

#[tauri::command]
pub async fn rename_team(engine: CurEngine, name: String) -> CmdResult<()> {
    engine.rename_team(&name).await.map_err(err)
}

#[tauri::command]
pub async fn create_invite(engine: CurEngine) -> CmdResult<Invite> {
    engine.create_invite().await.map_err(err)
}

#[tauri::command]
pub fn cancel_invite(engine: CurEngine) {
    engine.cancel_invite();
}

#[tauri::command]
pub async fn join_team(engine: CurEngine, code: String) -> CmdResult<()> {
    engine.join(code.trim()).await.map_err(err)
}

#[tauri::command]
pub async fn remove_member(engine: CurEngine, member_id: String) -> CmdResult<()> {
    engine.remove_member(&member_id).await.map_err(err)
}

#[tauri::command]
pub async fn leave_team(engine: CurEngine) -> CmdResult<()> {
    engine.leave_team().await.map_err(err)
}

#[tauri::command]
pub async fn send_chat(engine: CurEngine, text: String, reply_to: Option<String>) -> CmdResult<ChatDto> {
    engine.send_chat_reply(&text, reply_to.as_deref()).await.map_err(err)
}

#[tauri::command]
pub async fn edit_chat(engine: CurEngine, id: String, text: String) -> CmdResult<ChatDto> {
    engine.edit_chat(&id, &text).await.map_err(err)
}

#[tauri::command]
pub async fn delete_chat(engine: CurEngine, id: String) -> CmdResult<ChatDto> {
    engine.delete_chat(&id).await.map_err(err)
}

#[tauri::command]
pub async fn react_chat(engine: CurEngine, id: String, emoji: String, on: bool) -> CmdResult<ChatDto> {
    engine.react_chat(&id, &emoji, on).await.map_err(err)
}

/// Sohbete ek gönderir. Gövde ham baytlardır; bilgiler `x-meta` başlığında URL kodlu JSON olarak gelir.
#[derive(serde::Deserialize)]
struct AttachMeta {
    #[serde(default)]
    text: String,
    name: String,
    #[serde(default)]
    mime: String,
    kind: String,
    #[serde(default)]
    duration_ms: Option<u64>,
}

#[tauri::command]
pub async fn send_chat_attachment(engine: CurEngine, request: tauri::ipc::Request<'_>) -> CmdResult<ChatDto> {
    // Gövde: [4 bayt bilgi uzunluğu (LE)] [bilgi JSON] [dosya baytları].
    // Hızlı yol ham bayt verir; WebView yedek yola düşerse aynı baytlar JSON dizi/nesne olarak gelir.
    let owned;
    let body: &[u8] = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        tauri::ipc::InvokeBody::Json(v) => {
            owned = rustsync_core::ipc::json_bytes(v).ok_or_else(|| "ek verisi alınamadı".to_string())?;
            &owned
        }
    };
    if body.len() < 4 {
        return Err("ek verisi alınamadı".into());
    }
    let n = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    if body.len() < 4 + n {
        return Err("ek verisi eksik geldi".into());
    }
    let m: AttachMeta = serde_json::from_slice(&body[4..4 + n]).map_err(|e| e.to_string())?;
    engine.send_chat_attachment(&m.text, &m.name, &m.mime, &m.kind, m.duration_ms, &body[4 + n..]).await.map_err(err)
}

/// Sürükle-bırakılan bir dosyayı doğrudan diskten okuyup ek olarak gönderir.
#[tauri::command]
pub async fn send_chat_file(engine: CurEngine, path: PathBuf, text: Option<String>) -> CmdResult<ChatDto> {
    // Dosya olduğu gibi, klasör .zip olarak gider; tür uzantıdan tahmin edilir, bilinmeyen tür de gönderilir.
    engine.send_chat_path(text.as_deref().unwrap_or(""), &path, None).await.map_err(err)
}

/// Ekin baytlarını döndürür (önizleme ve oynatma için).
#[tauri::command(async)]
pub fn read_attachment(engine: CurEngine, path: String) -> CmdResult<tauri::ipc::Response> {
    engine.read_attachment(&path).map(tauri::ipc::Response::new).map_err(err)
}

/// Eki kullanıcının seçtiği yere kaydeder.
#[tauri::command(async)]
pub fn save_attachment(engine: CurEngine, path: String, dest: PathBuf) -> CmdResult<()> {
    let data = engine.read_attachment(&path).map_err(err)?;
    std::fs::write(&dest, data).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_role(engine: CurEngine, member_id: String, role: rustsync_core::team::Role) -> CmdResult<()> {
    engine.set_role(&member_id, role).await.map_err(err)
}

#[tauri::command]
pub async fn set_team_settings(engine: CurEngine, settings: rustsync_core::team::TeamSettings) -> CmdResult<()> {
    engine.set_team_settings(settings).await.map_err(err)
}

/// Rollerin izinleri (sadece sahip). Motor da uygular: izni olmayanın değişikliğini hiçbir cihaz almaz.
#[tauri::command]
pub async fn set_role_perms(engine: CurEngine, perms: rustsync_core::team::RolePerms) -> CmdResult<()> {
    engine.set_role_perms(perms).await.map_err(err)
}

/// Davet kodunun QR'ı (SVG). Telefon kamerayla okutup katılıyor.
#[tauri::command]
pub fn invite_qr(code: String) -> CmdResult<String> {
    rustsync_core::qr::svg(&code).map_err(err)
}

#[tauri::command(async)]
pub fn get_chat(engine: CurEngine, limit: usize) -> Vec<ChatDto> {
    engine.chat(limit)
}

/// Bütün sohbet geçmişinde arar; diskten okuduğu için ana iş parçacığında çalışmasın.
#[tauri::command(async)]
pub fn search_chat(engine: CurEngine, query: String, limit: usize) -> Vec<ChatDto> {
    engine.search_chat(&query, limit.min(500))
}

#[derive(Serialize)]
pub struct PauseDto {
    pub paused: bool,
    /// Bitiş (Unix saniye); süresiz duraklatmada yok.
    pub until: Option<i64>,
}

/// Bütün klasörlerin senkronunu duraklatır (`secs` = 0: sürdürülene kadar).
#[tauri::command]
pub fn pause_sync(engine: CurEngine, secs: u64) -> CmdResult<PauseDto> {
    let until = engine.pause_sync(secs).map_err(err)?;
    Ok(PauseDto { paused: true, until })
}

#[tauri::command]
pub fn resume_sync(engine: CurEngine) -> CmdResult<()> {
    engine.resume_sync().map_err(err)
}

#[tauri::command]
pub fn get_pause(engine: CurEngine) -> PauseDto {
    match engine.pause_state() {
        Some(until) => PauseDto { paused: true, until },
        None => PauseDto { paused: false, until: None },
    }
}

#[derive(Serialize)]
pub struct SpeedLimitsDto {
    /// KB/sn; 0 = sınırsız.
    pub up_kbps: u32,
    pub down_kbps: u32,
}

#[tauri::command]
pub fn get_speed_limits(engine: CurEngine) -> SpeedLimitsDto {
    let (up_kbps, down_kbps) = engine.speed_limits();
    SpeedLimitsDto { up_kbps, down_kbps }
}

/// Yükleme/indirme hız sınırı (KB/sn, 0 = sınırsız); bütün klasörlerin toplamına uygulanır.
#[tauri::command]
pub fn set_speed_limits(engine: CurEngine, up_kbps: u32, down_kbps: u32) -> CmdResult<SpeedLimitsDto> {
    engine.set_speed_limits(up_kbps, down_kbps).map_err(err)?;
    Ok(get_speed_limits(engine))
}

#[tauri::command]
pub async fn set_auto_sync(engine: CurEngine, folder_id: String, on: bool) -> CmdResult<()> {
    engine.set_auto_sync(uuid(&folder_id)?, on).await.map_err(err)
}

/// Ses kanalındayken pencere kapatılırsa gizlenir (ses arayüzde işlendiği için WebView yaşamalı).
pub struct VoiceActive(pub std::sync::atomic::AtomicBool);

/// Ses kanalına katılır. Gelen her paket kanala ham olarak gider: [64 bayt üye kimliği (hex)][2 bayt sıra][opus].
#[tauri::command]
pub async fn voice_join(
    engine: CurEngine,
    active: tauri::State<'_, VoiceActive>,
    on_frame: tauri::ipc::Channel<tauri::ipc::InvokeResponseBody>,
) -> CmdResult<()> {
    let mut rx = engine.voice_join().await.map_err(err)?;
    active.0.store(true, std::sync::atomic::Ordering::SeqCst);
    tauri::async_runtime::spawn(async move {
        while let Some(f) = rx.recv().await {
            let mut b = Vec::with_capacity(66 + f.data.len());
            b.extend_from_slice(f.peer.as_bytes());
            b.extend_from_slice(&f.seq.to_be_bytes());
            b.extend_from_slice(&f.data);
            if on_frame.send(tauri::ipc::InvokeResponseBody::Raw(b)).is_err() {
                break;
            }
        }
    });
    Ok(())
}

/// Ekran paylaşımı, kamera ve uzaktan kontrol olayları arayüze ham baytlarla gidiyor:
/// `[0][üye 64][anahtar][zaman 8][kare]` ekran karesi, `[1]` ekran için anahtar kare iste,
/// `[2][üye 64][anahtar][zaman 8][kare]` kamera karesi, `[3][json]` kontrol durumu, `[4]` kamera için anahtar kare iste,
/// `[5][üye 64][sıra 2][opus]` izlenen yayının sesi.
#[tauri::command]
pub async fn screen_subscribe(
    engine: CurEngine,
    app: tauri::AppHandle,
    on_event: tauri::ipc::Channel<tauri::ipc::InvokeResponseBody>,
) -> CmdResult<()> {
    use rustsync_core::engine::ScreenEvent;
    use tauri::Manager;
    let mut rx = engine.screen_events();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            let share = app.state::<crate::share::NativeShare>();
            let b = match ev {
                // Anahtar kare isteği doğrudan Rust'taki kodlayıcıya; arayüze gidip gelmesin.
                ScreenEvent::KeyRequest => {
                    share.request_key();
                    vec![1]
                }
                ScreenEvent::Frame { peer, cam, key, ts, data } => {
                    let mut b = Vec::with_capacity(74 + data.len());
                    b.push(if cam { 2 } else { 0 });
                    b.extend_from_slice(peer.as_bytes());
                    b.push(key as u8);
                    b.extend_from_slice(&ts.to_be_bytes());
                    b.extend_from_slice(&data);
                    b
                }
                ScreenEvent::CamKeyRequest => vec![4],
                ScreenEvent::Control(c) => {
                    // Kimse kontrol etmiyorsa basılı kalan bir şey olmasın.
                    if c.controller.is_none() {
                        share.release_input();
                    }
                    let mut b = vec![3];
                    b.extend_from_slice(&serde_json::to_vec(&c).unwrap_or_default());
                    b
                }
                // Girdi arayüze uğramadan doğrudan paylaşılan pencereye.
                ScreenEvent::Input(v) => {
                    share.inject(&v);
                    continue;
                }
                // İzlediğim yayının sesi: `[5][üye 64][sıra 2][opus]`.
                ScreenEvent::Audio { peer, seq, data } => {
                    let mut b = Vec::with_capacity(67 + data.len());
                    b.push(5);
                    b.extend_from_slice(peer.as_bytes());
                    b.extend_from_slice(&seq.to_be_bytes());
                    b.extend_from_slice(&data);
                    b
                }
            };
            if on_event.send(tauri::ipc::InvokeResponseBody::Raw(b)).is_err() {
                break;
            }
        }
    });
    Ok(())
}

// Bunlar async: ana (pencere) iş parçacığında değil, tokio'da koşsunlar. Ana iş parçacığında tokio yok,
// ekran paylaşımını başlatınca uygulamanın kapanması buradan geliyordu.
#[tauri::command]
pub async fn screen_start(engine: CurEngine, info: rustsync_core::engine::ScreenInfo) -> CmdResult<()> {
    engine.screen_start(info).map_err(err)
}

#[tauri::command]
pub async fn screen_stop(engine: CurEngine, app: tauri::AppHandle) {
    use tauri::Manager;
    // Yakalama iş parçacığının kapanmasını beklerken tokio'yu tıkamayalım.
    let _ = tauri::async_runtime::spawn_blocking(move || app.state::<crate::share::NativeShare>().stop()).await;
    engine.screen_stop();
}

#[tauri::command]
pub async fn screen_watch(engine: CurEngine, peer: Option<String>) -> CmdResult<()> {
    engine.screen_watch(peer).map_err(err)
}

#[tauri::command]
pub async fn screen_request_key(engine: CurEngine) {
    engine.screen_request_key();
}

/// Ham gövde: `[anahtar][zaman 8][kare]`.
#[tauri::command]
pub fn screen_send(engine: CurEngine, request: tauri::ipc::Request<'_>) {
    let owned;
    let b: &[u8] = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        tauri::ipc::InvokeBody::Json(v) => match rustsync_core::ipc::json_bytes(v) {
            Some(x) => {
                owned = x;
                &owned
            }
            None => return,
        },
    };
    if b.len() < 10 {
        return;
    }
    let ts = u64::from_be_bytes(b[1..9].try_into().unwrap());
    engine.screen_send(b[0] == 1, ts, &b[9..]);
}

// ---------------- Kamera ----------------

#[tauri::command]
pub async fn camera_start(engine: CurEngine, info: rustsync_core::engine::ScreenInfo) -> CmdResult<()> {
    engine.camera_start(info).map_err(err)
}

#[tauri::command]
pub async fn camera_stop(engine: CurEngine) {
    engine.camera_stop();
}

#[tauri::command]
pub fn camera_watched(engine: CurEngine) -> bool {
    engine.camera_watched()
}

#[tauri::command]
pub async fn camera_watch(engine: CurEngine, peers: Vec<String>) -> CmdResult<()> {
    engine.camera_watch(peers).map_err(err)
}

#[tauri::command]
pub async fn camera_request_key(engine: CurEngine, peer: String) {
    engine.camera_request_key(&peer);
}

/// Ham gövde: `[anahtar][zaman 8][kare]`.
#[tauri::command]
pub fn camera_send(engine: CurEngine, request: tauri::ipc::Request<'_>) {
    let owned;
    let b: &[u8] = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        tauri::ipc::InvokeBody::Json(v) => match rustsync_core::ipc::json_bytes(v) {
            Some(x) => {
                owned = x;
                &owned
            }
            None => return,
        },
    };
    if b.len() < 10 {
        return;
    }
    let ts = u64::from_be_bytes(b[1..9].try_into().unwrap());
    engine.camera_send(b[0] == 1, ts, &b[9..]);
}

// ---------------- Uzaktan kontrol ----------------

#[tauri::command]
pub fn control_state(engine: CurEngine) -> rustsync_core::engine::ControlState {
    engine.control_state()
}

#[tauri::command]
pub async fn control_request(engine: CurEngine, peer: String) -> CmdResult<()> {
    engine.control_request(&peer).map_err(err)
}

#[tauri::command]
pub async fn control_release(engine: CurEngine) {
    engine.control_release();
}

#[tauri::command]
pub async fn control_answer(engine: CurEngine, peer: String, allow: bool) -> CmdResult<()> {
    engine.control_answer(&peer, allow).map_err(err)
}

/// Ekranımı sormadan kontrol edebilecek üyeler.
#[tauri::command]
pub fn control_trusted(engine: CurEngine) -> Vec<String> {
    engine.control_trusted()
}

#[tauri::command]
pub fn set_control_trusted(engine: CurEngine, peer: String, on: bool) -> CmdResult<()> {
    engine.set_control_trusted(&peer, on).map_err(err)
}

#[tauri::command]
pub async fn control_revoke(engine: CurEngine, share: tauri::State<'_, crate::share::NativeShare>) -> CmdResult<()> {
    share.release_input();
    engine.control_revoke();
    Ok(())
}

/// Kontrol ettiğimiz ekrana fare/klavye olayları. Kontrol bizde değilse `false`.
#[tauri::command]
pub fn control_input(engine: CurEngine, events: Vec<rustsync_core::engine::InputEvent>) -> bool {
    engine.control_input(&events)
}

#[tauri::command]
pub async fn voice_leave(app: tauri::AppHandle, engine: CurEngine, active: tauri::State<'_, VoiceActive>) -> CmdResult<()> {
    active.0.store(false, std::sync::atomic::Ordering::SeqCst);
    engine.voice_leave().await;
    // Yereldeki "ayrıl" düğmesiyle çıkıldıysa canlı pencere gizli kalıyordu (~80 MB boşa); sesten
    // başka işi yok, kapatalım. Komutun cevabı dönsün diye biraz sonra.
    #[cfg(not(target_os = "macos"))]
    if let Some(w) = tauri::Manager::get_webview_window(&app, "canli").filter(|w| !w.is_visible().unwrap_or(true)) {
        if crate::native::acik() {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if !w.is_visible().unwrap_or(true) {
                    let _ = w.destroy();
                }
            });
        }
    }
    #[cfg(target_os = "macos")]
    let _ = app;
    Ok(())
}

/// Ham gövde: tek bir Opus çerçevesi.
#[tauri::command]
pub fn voice_send(engine: CurEngine, request: tauri::ipc::Request<'_>) {
    // Tauri'nin hızlı (ham bayt) yolu bir kez başarısız olursa oturum boyunca yedek yola geçer;
    // o zaman aynı baytlar JSON dizisi olarak gelir. İkisini de kabul et.
    use std::sync::atomic::Ordering::Relaxed;
    match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => {
            VOICE_IPC.raw.fetch_add(1, Relaxed);
            engine.voice_send(b);
        }
        tauri::ipc::InvokeBody::Json(v) => match rustsync_core::ipc::json_bytes(v) {
            Some(b) => {
                VOICE_IPC.json.fetch_add(1, Relaxed);
                engine.voice_send(&b);
            }
            None => {
                VOICE_IPC.dropped.fetch_add(1, Relaxed);
            }
        },
    }
}

pub struct VoiceIpc {
    raw: std::sync::atomic::AtomicU64,
    json: std::sync::atomic::AtomicU64,
    dropped: std::sync::atomic::AtomicU64,
}
static VOICE_IPC: VoiceIpc = VoiceIpc {
    raw: std::sync::atomic::AtomicU64::new(0),
    json: std::sync::atomic::AtomicU64::new(0),
    dropped: std::sync::atomic::AtomicU64::new(0),
};

/// Teşhis: arayüzden gelen ses paketlerinin hangi yoldan geldiği.
#[tauri::command]
pub fn voice_ipc_stats() -> serde_json::Value {
    use std::sync::atomic::Ordering::Relaxed;
    serde_json::json!({ "ham": VOICE_IPC.raw.load(Relaxed), "yedekYol": VOICE_IPC.json.load(Relaxed), "atilan": VOICE_IPC.dropped.load(Relaxed) })
}

/// Klasörü Dosya Gezgini'nde açar.
#[tauri::command(async)]
pub fn open_folder(engine: CurEngine, folder_id: String) -> CmdResult<()> {
    let root = engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    open_in_explorer(&root, false)
}

/// Dosyayı Dosya Gezgini'nde seçili gösterir (silinmişse bulunduğu klasörü açar).
#[tauri::command(async)]
pub fn reveal_file(engine: CurEngine, folder_id: String, path: String) -> CmdResult<()> {
    let rel = PathBuf::from(&path);
    if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return Err("geçersiz yol".into());
    }
    let root = engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    let abs = root.join(&rel);
    if abs.exists() {
        return open_in_explorer(&abs, true);
    }
    // Dosya artık yoksa, var olan en yakın üst klasörü aç.
    let mut dir = abs.parent().map(PathBuf::from).unwrap_or(root.clone());
    while !dir.exists() && dir.starts_with(&root) && dir != root {
        dir = dir.parent().map(PathBuf::from).unwrap_or(root.clone());
    }
    open_in_explorer(&dir, false)
}

/// Destek sayfası. Adres sabit; arayüzden adres gelmez, yani başka bir siteyi açtırmak mümkün değil.
pub const SUPPORT_URL: &str = "https://www.patreon.com/cw/ErenGun/membership";

/// Destek sayfasını varsayılan tarayıcıda açar (uygulamanın içinde değil).
#[tauri::command(async)]
pub fn open_support() -> CmdResult<()> {
    #[cfg(windows)]
    let res = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", SUPPORT_URL]).creation_flags(0x0800_0000).spawn()
    };
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("open").arg(SUPPORT_URL).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(SUPPORT_URL).spawn();
    res.map(|_| ()).map_err(|e| format!("Tarayıcı açılamadı: {e}"))
}

fn open_in_explorer(p: &std::path::Path, select: bool) -> CmdResult<()> {
    #[cfg(windows)]
    let res = {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("explorer");
        if select {
            // "/select," ile yol arasında boşluk olmamalı; tırnaklı ham argüman.
            c.raw_arg(format!("/select,\"{}\"", p.display()));
        } else {
            c.arg(p);
        }
        c.spawn()
    };
    #[cfg(target_os = "macos")]
    let res = if select { std::process::Command::new("open").arg("-R").arg(p).spawn() } else { std::process::Command::new("open").arg(p).spawn() };
    #[cfg(all(unix, not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(if select { p.parent().unwrap_or(p) } else { p }).spawn();
    res.map(|_| ()).map_err(|e| format!("Dosya Gezgini açılamadı: {e}"))
}

/// Paylaşımı herkes için kapatır (sadece paylaşan).
#[tauri::command]
pub async fn unshare_folder(engine: CurEngine, folder_id: String) -> CmdResult<()> {
    engine.unshare_folder(uuid(&folder_id)?).await.map_err(err)
}

/// Ekipteki bir klasöre katılır; seçilen klasör doluysa içinde alt klasör açar. Katılınan yolu döner.
#[tauri::command]
pub async fn join_shared(engine: CurEngine, slot: tauri::State<'_, crate::profile::EngineSlot>, folder_id: String, path: String) -> CmdResult<String> {
    crate::profile::check_folder_free(&slot, std::path::Path::new(&path))?;
    engine.join_shared(uuid(&folder_id)?, PathBuf::from(path)).await.map(|p| p.display().to_string()).map_err(err)
}

/// Klasördeki bir dizinin içeriği (hariç tutma bilgisiyle).
#[tauri::command(async)]
pub fn browse(engine: CurEngine, folder_id: String, path: String) -> CmdResult<Vec<rustsync_core::engine::BrowseEntry>> {
    engine.browse(uuid(&folder_id)?, &PathBuf::from(path)).map_err(err)
}

/// Ses bağlantısı teşhisi.
#[tauri::command]
pub fn voice_stats(engine: CurEngine) -> Vec<rustsync_core::engine::VoicePeerStats> {
    engine.voice_stats()
}

// ---- Bas-konuş (push-to-talk) ----
// Pencere öndeyken tuşu arayüz zaten yakalıyor. Oyun ya da başka bir pencere öndeyken de çalışsın diye
// Windows'ta tuşun durumuna 15 ms'de bir bakıyoruz (GetAsyncKeyState). Tuşu yutmuyoruz, kanca da kurmuyoruz;
// sadece "basılı mı" diye soruyoruz, diğer uygulamalar tuşu normal görmeye devam ediyor.

#[derive(Default)]
pub struct PushToTalk(std::sync::Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>);

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
}

/// `vkey`: Windows sanal tuş kodu (ör. 0x56 = V). Durum değişince "ptt" olayıyla true/false gönderir.
#[tauri::command]
pub fn ptt_watch(app: tauri::AppHandle, state: tauri::State<'_, PushToTalk>, vkey: i32) -> CmdResult<()> {
    use std::sync::atomic::Ordering;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    if let Some(old) = state.0.lock().unwrap().replace(stop.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    #[cfg(windows)]
    {
        use tauri::Emitter;
        if !(1..=0xFE).contains(&vkey) {
            return Err("Geçersiz tuş".into());
        }
        std::thread::spawn(move || {
            let mut down = false;
            while !stop.load(Ordering::Relaxed) {
                // En üst bit = şu an basılı.
                let now = unsafe { GetAsyncKeyState(vkey) } < 0;
                if now != down {
                    down = now;
                    let _ = app.emit("ptt", down);
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            if down {
                let _ = app.emit("ptt", false);
            }
        });
    }
    #[cfg(not(windows))]
    let _ = (app, vkey);
    Ok(())
}

#[tauri::command]
pub fn ptt_stop(state: tauri::State<'_, PushToTalk>) {
    if let Some(s) = state.0.lock().unwrap().take() {
        s.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Dosyayı birlikte düzenlemeye açar. Dönen: belgenin tam hali (ham bayt). Olaylar kanaldan:
/// `[0]+güncelleme`, `[1]+json imleç`, `[2]+json katılımcılar`, `[3]` kaydedildi, `[4]+hata metni`.
#[tauri::command]
pub async fn coedit_open(
    engine: CurEngine,
    folder_id: String,
    path: String,
    on_event: tauri::ipc::Channel<tauri::ipc::InvokeResponseBody>,
) -> CmdResult<tauri::ipc::Response> {
    use rustsync_core::coedit::CoEvent;
    let (state, mut rx) = engine.coedit_open(uuid(&folder_id)?, &path).await.map_err(err)?;
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            let b = match ev {
                CoEvent::Update(u) => [&[0u8][..], &u].concat(),
                CoEvent::Aware { peer, data } => {
                    let mut b = vec![1];
                    b.extend_from_slice(&serde_json::to_vec(&serde_json::json!({ "peer": peer, "data": data })).unwrap_or_default());
                    b
                }
                CoEvent::Peers { peers, writer } => {
                    let mut b = vec![2];
                    b.extend_from_slice(&serde_json::to_vec(&serde_json::json!({ "peers": peers, "writer": writer })).unwrap_or_default());
                    b
                }
                CoEvent::Saved => vec![3],
                CoEvent::Error(e) => [&[4u8][..], e.as_bytes()].concat(),
            };
            if on_event.send(tauri::ipc::InvokeResponseBody::Raw(b)).is_err() {
                break;
            }
        }
    });
    Ok(tauri::ipc::Response::new(state))
}

/// Ham gövde: `[klasör 16][yol uzunluğu 2][yol][güncelleme]`.
#[tauri::command]
pub fn coedit_update(engine: CurEngine, request: tauri::ipc::Request<'_>) -> CmdResult<()> {
    let owned;
    let b: &[u8] = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        tauri::ipc::InvokeBody::Json(v) => {
            owned = rustsync_core::ipc::json_bytes(v).ok_or("bozuk gövde")?;
            &owned
        }
    };
    if b.len() < 18 {
        return Err("bozuk gövde".into());
    }
    let folder = Uuid::from_slice(&b[..16]).map_err(err)?;
    let n = u16::from_be_bytes([b[16], b[17]]) as usize;
    let path = b.get(18..18 + n).and_then(|p| std::str::from_utf8(p).ok()).ok_or("bozuk yol")?;
    engine.coedit_update(folder, path, &b[18 + n..]).map_err(err)
}

#[tauri::command]
pub fn coedit_aware(engine: CurEngine, folder_id: String, path: String, data: String) -> CmdResult<()> {
    engine.coedit_aware(uuid(&folder_id)?, &path, data).map_err(err)
}

#[tauri::command]
pub async fn coedit_close(engine: CurEngine, folder_id: String, path: String) -> CmdResult<()> {
    engine.coedit_close(uuid(&folder_id)?, &path).await.map_err(err)
}

/// Klasördeki bir dosya için tek seferlik bağlantı (süre saniye).
#[tauri::command]
pub async fn link_create(engine: CurEngine, folder_id: String, path: String, ttl: u64) -> CmdResult<rustsync_core::link::LinkInfo> {
    engine.link_create(uuid(&folder_id)?, &path, ttl).await.map_err(err)
}

#[tauri::command(async)]
pub fn link_list(engine: CurEngine) -> Vec<rustsync_core::link::LinkInfo> {
    engine.link_list()
}

#[tauri::command]
pub fn link_revoke(engine: CurEngine, id: String) -> CmdResult<()> {
    engine.link_revoke(&id).map_err(err)
}

#[tauri::command]
pub fn link_forget(engine: CurEngine, id: String) -> CmdResult<()> {
    engine.link_forget(&id).map_err(err)
}

/// Metin bir dosya bağlantısı mı (yapıştırınca hemen anlamak için).
#[tauri::command]
pub fn link_looks(text: String) -> bool {
    rustsync_core::link::looks_like_link(&text)
}

/// Bağlantıdaki dosyanın adı ve boyutu; indirmez.
#[tauri::command]
pub async fn link_peek(engine: CurEngine, ticket: String) -> CmdResult<rustsync_core::link::LinkPeek> {
    engine.link_peek(&ticket).await.map_err(err)
}

/// Bu oturumda bağlantıyla indirilen dosyalar; arayüz sadece bunları gösterebilir.
static RECEIVED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Bağlantıdaki dosyayı İndirilenler klasörüne indirir. İlerleme kanaldan `[alınan, toplam]` olarak gelir.
#[tauri::command]
pub async fn link_receive(
    app: tauri::AppHandle,
    engine: CurEngine,
    ticket: String,
    on_progress: tauri::ipc::Channel<(u64, u64)>,
) -> CmdResult<String> {
    use tauri::Manager;
    let dir = app.path().download_dir().map_err(|_| "İndirilenler klasörü bulunamadı".to_string())?;
    // Kanala saniyede birkaç kez yaz, her parçada değil.
    let last = std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
    let p = engine
        .link_receive(&ticket, &dir, |d, t| {
            let mut l = last.lock().unwrap();
            if d == t || l.elapsed() >= std::time::Duration::from_millis(150) {
                *l = std::time::Instant::now();
                let _ = on_progress.send((d, t));
            }
        })
        .await
        .map_err(err)?;
    RECEIVED.lock().unwrap().push(p.clone());
    Ok(p.to_string_lossy().into_owned())
}

/// Bağlantıyla indirilen dosyayı Dosya Gezgini'nde seçili gösterir.
#[tauri::command(async)]
pub fn link_reveal(path: String) -> CmdResult<()> {
    let p = PathBuf::from(path);
    if !RECEIVED.lock().unwrap().contains(&p) {
        return Err("bu dosya bağlantıyla indirilmedi".into());
    }
    open_in_explorer(&p, true)
}
