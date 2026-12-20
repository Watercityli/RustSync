//! Tek seferlik dosya bağlantısı, telefondan. Masaüstündekinin aynısı (bkz. rustsync_core::link):
//! telefona inmiş bir klasördeki dosya için RSL1- bağlantısı oluşturursun, ya da birinin gönderdiği
//! bağlantıyı yapıştırıp dosyayı telefona indirirsin.

use crate::{err, uuid, App, CmdResult};
use rustsync_core::link::{LinkInfo, LinkPeek};
use std::path::PathBuf;
use tauri::State;

/// Bağlantıyla inen dosyalar buraya düşüyor. Senkron klasörlerinin yanında ama onların içinde değil,
/// yoksa ekibe gider. FileProvider da burayı açabiliyor (bkz. android-prepare.py).
pub fn alinanlar(app: &tauri::AppHandle) -> PathBuf {
    crate::klasor::sync_root(app).with_file_name("Alinanlar")
}

/// Telefona inmiş bir klasördeki dosya için bağlantı (süre saniye).
#[tauri::command]
pub async fn link_create(app: State<'_, App>, folder_id: String, path: String, ttl: u64) -> CmdResult<LinkInfo> {
    app.engine.link_create(uuid(&folder_id)?, &path, ttl).await.map_err(err)
}

#[tauri::command(async)]
pub fn link_list(app: State<'_, App>) -> Vec<LinkInfo> {
    app.engine.link_list()
}

#[tauri::command]
pub fn link_revoke(app: State<'_, App>, id: String) -> CmdResult<()> {
    app.engine.link_revoke(&id).map_err(err)
}

#[tauri::command]
pub fn link_forget(app: State<'_, App>, id: String) -> CmdResult<()> {
    app.engine.link_forget(&id).map_err(err)
}

#[tauri::command]
pub fn link_looks(text: String) -> bool {
    rustsync_core::link::looks_like_link(&text)
}

#[tauri::command]
pub async fn link_peek(app: State<'_, App>, ticket: String) -> CmdResult<LinkPeek> {
    app.engine.link_peek(&ticket).await.map_err(err)
}

/// Bağlantıdaki dosyayı telefona indirir, yolunu verir (açmak ya da paylaşmak için).
#[tauri::command]
pub async fn link_receive(
    handle: tauri::AppHandle,
    app: State<'_, App>,
    ticket: String,
    on_progress: tauri::ipc::Channel<(u64, u64)>,
) -> CmdResult<String> {
    let dir = alinanlar(&handle);
    tokio::fs::create_dir_all(&dir).await.map_err(err)?;
    // Kanala saniyede birkaç kez yaz yeter, her parçada değil.
    let last = std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
    let p = app
        .engine
        .link_receive(&ticket, &dir, |d, t| {
            let mut l = last.lock().unwrap();
            if d == t || l.elapsed() >= std::time::Duration::from_millis(150) {
                *l = std::time::Instant::now();
                let _ = on_progress.send((d, t));
            }
        })
        .await
        .map_err(err)?;
    Ok(p.to_string_lossy().into_owned())
}
