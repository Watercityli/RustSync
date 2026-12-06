use std::path::PathBuf;

use otonomsync_core::engine::{ChatDto, Engine, Invite, TeamDto};
use otonomsync_core::merge::{Conflict, Resolution};
use otonomsync_core::store::ChangeKind;
use serde::Serialize;
use uuid::Uuid;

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
    id: String,
    path: String,
    name: String,
    debounce_secs: u64,
    auto_sync: bool,
}

#[derive(Serialize)]
pub struct SettingsDto {
    device_name: String,
    peer_name: Option<String>,
    folders: Vec<FolderDto>,
}

#[derive(Serialize)]
pub struct ChangeDto {
    path: String,
    kind: &'static str,
    from: Option<String>,
    additions: Option<usize>,
    deletions: Option<usize>,
}

#[derive(Serialize)]
pub struct CommitDto {
    id: String,
    author: String,
    time: i64,
    merge: bool,
    changed: Vec<ChangeDto>,
}

#[derive(Serialize)]
pub struct DiffDto {
    before: Option<String>,
    after: Option<String>,
    binary: bool,
}

#[tauri::command]
pub fn get_settings(engine: tauri::State<'_, Engine>) -> SettingsDto {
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
pub async fn sync_now(engine: tauri::State<'_, Engine>, folder_id: String) -> CmdResult<()> {
    engine.sync_now(uuid(&folder_id)?).await;
    Ok(())
}

#[tauri::command]
pub async fn add_folder(
    engine: tauri::State<'_, Engine>,
    path: String,
    as_source: bool,
    id: Option<String>,
) -> CmdResult<String> {
    let id = id.map(|s| uuid(&s)).transpose()?;
    engine.add_folder(PathBuf::from(path), as_source, id).await.map(|u| u.to_string()).map_err(err)
}

#[tauri::command]
pub async fn remove_folder(engine: tauri::State<'_, Engine>, folder_id: String) -> CmdResult<()> {
    engine.remove_folder(uuid(&folder_id)?).await.map_err(err)
}

#[tauri::command]
pub async fn get_history(engine: tauri::State<'_, Engine>, folder_id: String, limit: usize) -> CmdResult<Vec<CommitDto>> {
    let id = uuid(&folder_id)?;
    let h = engine.history(id, limit).await.map_err(err)?;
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

#[tauri::command]
pub async fn get_file_diff(
    engine: tauri::State<'_, Engine>,
    folder_id: String,
    commit_id: String,
    path: String,
) -> CmdResult<DiffDto> {
    let (b, a) = engine.file_diff(uuid(&folder_id)?, oid(&commit_id)?, &PathBuf::from(path)).await.map_err(err)?;
    let binary = [&b, &a].iter().any(|x| x.as_ref().is_some_and(|v| v.contains(&0) || std::str::from_utf8(v).is_err()));
    let txt = |v: Option<Vec<u8>>| if binary { None } else { v.map(|v| String::from_utf8_lossy(&v).into_owned()) };
    Ok(DiffDto { before: txt(b), after: txt(a), binary })
}

#[tauri::command]
pub fn get_conflicts(engine: tauri::State<'_, Engine>, folder_id: String) -> CmdResult<Vec<Conflict>> {
    engine.conflicts(uuid(&folder_id)?).map_err(err)
}

#[tauri::command]
pub async fn resolve_conflicts(
    engine: tauri::State<'_, Engine>,
    folder_id: String,
    resolutions: Vec<(String, Resolution)>,
) -> CmdResult<()> {
    let res = resolutions.into_iter().map(|(p, r)| (PathBuf::from(p), r)).collect();
    engine.resolve(uuid(&folder_id)?, res).await.map_err(err)
}

#[tauri::command]
pub async fn restore(
    engine: tauri::State<'_, Engine>,
    folder_id: String,
    commit_id: String,
    path: Option<String>,
) -> CmdResult<()> {
    engine.restore(uuid(&folder_id)?, oid(&commit_id)?, path.map(PathBuf::from)).await.map_err(err)
}

#[tauri::command]
pub async fn get_pairing_code(engine: tauri::State<'_, Engine>) -> CmdResult<String> {
    engine.pairing_ticket().await.map_err(err)
}

#[tauri::command]
pub async fn pair_join(engine: tauri::State<'_, Engine>, code: String) -> CmdResult<()> {
    engine.pair_join(&code).await.map_err(err)
}

#[tauri::command]
pub async fn set_debounce(engine: tauri::State<'_, Engine>, folder_id: String, secs: u64) -> CmdResult<()> {
    let secs = secs.clamp(3, 600);
    engine.set_debounce(uuid(&folder_id)?, secs, secs.max(120)).await.map_err(err)
}

#[tauri::command]
pub fn get_ignore(engine: tauri::State<'_, Engine>, folder_id: String) -> CmdResult<String> {
    let root = engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    Ok(std::fs::read_to_string(root.join(".otonomsyncignore")).unwrap_or_default())
}

#[tauri::command]
pub fn set_ignore(engine: tauri::State<'_, Engine>, folder_id: String, text: String) -> CmdResult<()> {
    let root = engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    std::fs::write(root.join(".otonomsyncignore"), text).map_err(err)
}

#[tauri::command]
pub async fn get_repo_size(engine: tauri::State<'_, Engine>, folder_id: String) -> CmdResult<u64> {
    engine.repo_size(uuid(&folder_id)?).await.map_err(err)
}

#[tauri::command]
pub fn get_team(engine: tauri::State<'_, Engine>) -> Option<TeamDto> {
    engine.team()
}

#[tauri::command]
pub async fn create_team(engine: tauri::State<'_, Engine>, name: String) -> CmdResult<()> {
    engine.create_team(&name).await.map(|_| ()).map_err(err)
}

#[tauri::command]
pub async fn rename_team(engine: tauri::State<'_, Engine>, name: String) -> CmdResult<()> {
    engine.rename_team(&name).await.map_err(err)
}

#[tauri::command]
pub async fn create_invite(engine: tauri::State<'_, Engine>) -> CmdResult<Invite> {
    engine.create_invite().await.map_err(err)
}

#[tauri::command]
pub fn cancel_invite(engine: tauri::State<'_, Engine>) {
    engine.cancel_invite();
}

#[tauri::command]
pub async fn join_team(engine: tauri::State<'_, Engine>, code: String) -> CmdResult<()> {
    engine.join(code.trim()).await.map_err(err)
}

#[tauri::command]
pub async fn remove_member(engine: tauri::State<'_, Engine>, member_id: String) -> CmdResult<()> {
    engine.remove_member(&member_id).await.map_err(err)
}

#[tauri::command]
pub async fn leave_team(engine: tauri::State<'_, Engine>) -> CmdResult<()> {
    engine.leave_team().await.map_err(err)
}

#[tauri::command]
pub async fn send_chat(engine: tauri::State<'_, Engine>, text: String) -> CmdResult<ChatDto> {
    engine.send_chat(&text).await.map_err(err)
}

#[tauri::command]
pub fn get_chat(engine: tauri::State<'_, Engine>, limit: usize) -> Vec<ChatDto> {
    engine.chat(limit)
}

#[tauri::command]
pub async fn set_auto_sync(engine: tauri::State<'_, Engine>, folder_id: String, on: bool) -> CmdResult<()> {
    engine.set_auto_sync(uuid(&folder_id)?, on).await.map_err(err)
}

/// Ses kanalındayken pencere kapatılırsa gizlenir (ses arayüzde işlendiği için WebView yaşamalı).
pub struct VoiceActive(pub std::sync::atomic::AtomicBool);

/// Ses kanalına katılır. Gelen her paket kanala ham olarak gider: [64 bayt üye kimliği (hex)][2 bayt sıra][opus].
#[tauri::command]
pub async fn voice_join(
    engine: tauri::State<'_, Engine>,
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

#[tauri::command]
pub async fn voice_leave(engine: tauri::State<'_, Engine>, active: tauri::State<'_, VoiceActive>) -> CmdResult<()> {
    active.0.store(false, std::sync::atomic::Ordering::SeqCst);
    engine.voice_leave().await;
    Ok(())
}

/// Ham gövde: tek bir Opus çerçevesi.
#[tauri::command]
pub fn voice_send(engine: tauri::State<'_, Engine>, request: tauri::ipc::Request<'_>) {
    if let tauri::ipc::InvokeBody::Raw(b) = request.body() {
        engine.voice_send(b);
    }
}
