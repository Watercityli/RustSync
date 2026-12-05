use std::path::PathBuf;

use otonomsync_core::engine::Engine;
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
            merge: c.changed.is_empty(),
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
                    ChangeDto { path: ch.path.to_string_lossy().replace('\\', "/"), kind, from }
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
