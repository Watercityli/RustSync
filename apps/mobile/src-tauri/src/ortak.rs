//! Birlikte düzenleme, telefondan. Masaüstündeki komutların aynısı (bkz. desktop commands.rs ve
//! rustsync_core::coedit): telefona inmiş bir klasördeki metin dosyasını ekiptekilerle aynı anda yazarsın.
//! Arayüz de masaüstünün CoSession'ını kullanıyor, o yüzden kanal biçimi birebir aynı.

use crate::{err, uuid, App, CmdResult};
use tauri::ipc::{Channel, InvokeBody, InvokeResponseBody, Request, Response};
use tauri::State;
use uuid::Uuid;

/// Dosyayı açar, belgenin tam hâlini döner. Olaylar kanaldan:
/// `[0]+güncelleme`, `[1]+json imleç`, `[2]+json katılımcılar`, `[3]` kaydedildi, `[4]+hata metni`.
#[tauri::command]
pub async fn coedit_open(app: State<'_, App>, folder_id: String, path: String, on_event: Channel<InvokeResponseBody>) -> CmdResult<Response> {
    use rustsync_core::coedit::CoEvent;
    let (state, mut rx) = app.engine.coedit_open(uuid(&folder_id)?, &path).await.map_err(err)?;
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
            if on_event.send(InvokeResponseBody::Raw(b)).is_err() {
                break;
            }
        }
    });
    Ok(Response::new(state))
}

/// Ham gövde: `[klasör 16][yol uzunluğu 2][yol][güncelleme]`.
#[tauri::command]
pub fn coedit_update(app: State<'_, App>, request: Request<'_>) -> CmdResult<()> {
    let owned;
    let b: &[u8] = match request.body() {
        InvokeBody::Raw(b) => b,
        InvokeBody::Json(v) => {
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
    app.engine.coedit_update(folder, path, &b[18 + n..]).map_err(err)
}

#[tauri::command]
pub fn coedit_aware(app: State<'_, App>, folder_id: String, path: String, data: String) -> CmdResult<()> {
    app.engine.coedit_aware(uuid(&folder_id)?, &path, data).map_err(err)
}

#[tauri::command]
pub async fn coedit_close(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<()> {
    app.engine.coedit_close(uuid(&folder_id)?, &path).await.map_err(err)
}
