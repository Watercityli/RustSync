//! Telefonda görüntü: ekip arkadaşının ekranını ve kamerasını izleme, telefonun kamerasını açma ve izlenen
//! bilgisayarı (izin verirse) dokunarak kontrol etme. Masaüstündeki screen.svelte.ts ve camera.svelte.ts
//! aynen kullanılıyor; komut adları ve ikili biçimler masaüstüyle aynı (bkz. desktop commands.rs).
//! Telefon kendi ekranını paylaşmıyor (Android'de ayrı izin ve servis ister); bu yüzden ekran paylaşma ve
//! kontrol edilme komutları yok.

use crate::{err, App, CmdResult};
use rustsync_core::engine::{ControlState, InputEvent, ScreenEvent, ScreenInfo};
use tauri::ipc::{Channel, InvokeBody, InvokeResponseBody, Request};
use tauri::State;

/// Ekran ve kamera kareleri, kontrol durumu. Biçim: `[tür][...]` (0 ekran karesi, 2 kamera karesi,
/// 3 kontrol durumu JSON, 4 kamera için anahtar kare isteği).
#[tauri::command]
pub async fn screen_subscribe(app: State<'_, App>, on_event: Channel<InvokeResponseBody>) -> CmdResult<()> {
    let mut rx = app.engine.screen_events();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            let b = match ev {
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
                // Bilgisayarın yayın sesi: telefonda da izlerken duyulsun.
                ScreenEvent::Audio { peer, seq, data } => {
                    let mut b = Vec::with_capacity(67 + data.len());
                    b.push(5);
                    b.extend_from_slice(peer.as_bytes());
                    b.extend_from_slice(&seq.to_be_bytes());
                    b.extend_from_slice(&data);
                    b
                }
                ScreenEvent::Control(c) => {
                    let mut b = vec![3];
                    b.extend_from_slice(&serde_json::to_vec(&c).unwrap_or_default());
                    b
                }
                // Telefon ekranını paylaşıyorsa kodlayıcı (Kotlin) bir sonraki karede anahtar kare üretir.
                ScreenEvent::KeyRequest => {
                    crate::ekran::anahtar_iste();
                    continue;
                }
                // Telefonu kontrol eden kişinin dokunuşları: erişilebilirlik servisi telefonda uyguluyor
                // (izin kapalıysa ekran.rs hiç almıyor).
                ScreenEvent::Input(v) => {
                    crate::ekran::girdi(&v);
                    continue;
                }
            };
            if on_event.send(InvokeResponseBody::Raw(b)).is_err() {
                break;
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn screen_stop(app: State<'_, App>) -> CmdResult<()> {
    app.engine.screen_stop();
    Ok(())
}

#[tauri::command]
pub async fn screen_watch(app: State<'_, App>, peer: Option<String>) -> CmdResult<()> {
    app.engine.screen_watch(peer).map_err(err)
}

#[tauri::command]
pub async fn screen_request_key(app: State<'_, App>) -> CmdResult<()> {
    app.engine.screen_request_key();
    Ok(())
}

#[tauri::command]
pub async fn camera_start(app: State<'_, App>, info: ScreenInfo) -> CmdResult<()> {
    app.engine.camera_start(info).map_err(err)
}

#[tauri::command]
pub async fn camera_stop(app: State<'_, App>) -> CmdResult<()> {
    app.engine.camera_stop();
    Ok(())
}

#[tauri::command]
pub fn camera_watched(app: State<'_, App>) -> bool {
    app.engine.camera_watched()
}

#[tauri::command]
pub async fn camera_watch(app: State<'_, App>, peers: Vec<String>) -> CmdResult<()> {
    app.engine.camera_watch(peers).map_err(err)
}

#[tauri::command]
pub async fn camera_request_key(app: State<'_, App>, peer: String) -> CmdResult<()> {
    app.engine.camera_request_key(&peer);
    Ok(())
}

/// Ham gövde: `[anahtar][zaman 8][kare]`.
#[tauri::command]
pub fn camera_send(app: State<'_, App>, request: Request<'_>) {
    let owned;
    let b: &[u8] = match request.body() {
        InvokeBody::Raw(b) => b,
        InvokeBody::Json(v) => match rustsync_core::ipc::json_bytes(v) {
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
    app.engine.camera_send(b[0] == 1, ts, &b[9..]);
}

#[tauri::command]
pub fn control_state(app: State<'_, App>) -> ControlState {
    app.engine.control_state()
}

#[tauri::command]
pub async fn control_request(app: State<'_, App>, peer: String) -> CmdResult<()> {
    app.engine.control_request(&peer).map_err(err)
}

#[tauri::command]
pub async fn control_release(app: State<'_, App>) -> CmdResult<()> {
    app.engine.control_release();
    Ok(())
}

/// Kontrol ettiğimiz ekrana dokunma/klavye olayları. Kontrol bizde değilse `false`.
#[tauri::command]
pub fn control_input(app: State<'_, App>, events: Vec<InputEvent>) -> bool {
    app.engine.control_input(&events)
}

/// Paylaşan olarak (telefon): kontrol isteğine izin ver ya da reddet.
#[tauri::command]
pub async fn control_answer(app: State<'_, App>, peer: String, allow: bool) -> CmdResult<()> {
    app.engine.control_answer(&peer, allow).map_err(err)
}

/// Paylaşan olarak: kontrolü geri al.
#[tauri::command]
pub async fn control_revoke(app: State<'_, App>) -> CmdResult<()> {
    app.engine.control_revoke();
    Ok(())
}

#[tauri::command]
pub fn control_trusted(app: State<'_, App>) -> Vec<String> {
    app.engine.control_trusted()
}

#[tauri::command]
pub fn set_control_trusted(app: State<'_, App>, peer: String, on: bool) -> CmdResult<()> {
    app.engine.set_control_trusted(&peer, on).map_err(err)
}

/// Telefon ekranı paylaşılırken uzaktan kontrole izin var mı (erişilebilirlik servisi açıksa).
/// Kapatınca o an kontrol eden de bırakılır.
#[tauri::command]
pub fn phone_control(app: State<'_, App>, on: bool) {
    crate::ekran::kontrol_ayarla(on);
    if !on {
        app.engine.control_revoke();
    }
}
