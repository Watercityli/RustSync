//! Ekran paylaşımının uygulama tarafı: kendi seçicimizin komutları ve Rust'taki yakalamayı motora bağlama.
//!
//! Eskiden `getDisplayMedia` kullanıyorduk; WebView2 kendi gri seçicisini açıyordu, paylaşım boyunca da
//! ekranın altında "tauri.localhost paylaşıyor" diye ayrı bir pencere duruyordu. Artık yakalamayı ve
//! kodlamayı burada yapıyoruz, WebView'a sadece liste ve önizleme gidiyor. O alt pencere hiç açılmıyor.

use std::sync::{Arc, Mutex};

use rustsync_capture::{Capture, Chunk, EndReason, Options, Sink, Source, StreamInfo, ICON};
use rustsync_core::engine::{Engine, ScreenInfo};
use tauri::ipc::{Channel, InvokeResponseBody, Response};
use tauri::{AppHandle, Emitter};

use crate::profile::CurEngine;

type CmdResult<T> = Result<T, String>;

/// Kendi yayınını izleme açıksa kodlanmış kareler buraya da gidiyor: `[anahtar][zaman 8][kare]`.
type SelfView = Arc<Mutex<Option<Channel<InvokeResponseBody>>>>;

#[derive(Default)]
pub struct NativeShare {
    cap: Mutex<Option<Capture>>,
    self_view: SelfView,
    /// Şu an paylaşılan kaynak (`w:…`/`m:…`); uzaktan kontrolde girdiyi buraya basıyoruz.
    source: Mutex<Option<String>>,
    injector: Mutex<Option<rustsync_capture::input::Injector>>,
    /// Yayın sesi (bilgisayarın çaldığı ses). Sadece Windows'ta var.
    #[cfg(windows)]
    audio: Mutex<Option<rustsync_capture::sound::SystemAudio>>,
}

impl NativeShare {
    /// Yeni izleyen geldi ya da kare kayboldu.
    pub fn request_key(&self) {
        if let Some(c) = self.cap.lock().unwrap().as_ref() {
            c.request_key();
        }
    }

    /// Uzaktan kontrol eden kişinin olayları. Paylaşım yoksa hiçbir şey yapmaz.
    pub fn inject(&self, events: &[rustsync_core::engine::InputEvent]) {
        use rustsync_capture::input::{Injector, Input};
        use rustsync_core::engine::InputEvent;
        let Some(src) = self.source.lock().unwrap().clone() else { return };
        let ev: Vec<Input> = events
            .iter()
            .map(|e| match e {
                InputEvent::Move { x, y } => Input::Move { x: *x, y: *y },
                InputEvent::Button { b, down } => Input::Button { b: *b, down: *down },
                InputEvent::Wheel { dx, dy } => Input::Wheel { dx: *dx, dy: *dy },
                InputEvent::Key { code, down } => Input::Key { code: code.clone(), down: *down },
                InputEvent::Text { s } => Input::Text(s.clone()),
            })
            .collect();
        let mut j = self.injector.lock().unwrap();
        if j.as_ref().is_some_and(|j| j.source() != src) {
            // Başka pencereye geçilmiş: eskide basılı kalanları bırak.
            *j = None;
        }
        j.get_or_insert_with(|| Injector::new(&src)).apply(&ev);
    }

    /// Kontrol bitti: basılı tuş ve düğmeleri bırak.
    pub fn release_input(&self) {
        // Düşünce `Drop` her şeyi bırakıyor.
        self.injector.lock().unwrap().take();
    }

    /// Paylaşımı durdurur. Yakalama iş parçacığı kapanırken bekleyeceği için ana iş parçacığında çağırma.
    pub fn stop(&self) {
        self.release_input();
        *self.source.lock().unwrap() = None;
        let cap = self.cap.lock().unwrap().take();
        *self.self_view.lock().unwrap() = None;
        if let Some(c) = cap {
            c.stop();
        }
        // Görüntü bitince ses de biter (düşünce yakalama iş parçacığı kapanıyor).
        #[cfg(windows)]
        drop(self.audio.lock().unwrap().take());
    }
}

struct EngineSink {
    engine: Engine,
    app: AppHandle,
    self_view: SelfView,
}

impl Sink for EngineSink {
    fn info(&self, i: &StreamInfo) {
        // İlk karede yayın duyurulur; pencere boyutu değişince de güncellenir.
        let info = ScreenInfo { width: i.width, height: i.height, fps: i.fps, codec: i.codec.clone(), control: true };
        if let Err(e) = self.engine.screen_start(info) {
            let _ = self.app.emit("screen-share-ended", e.to_string());
        }
    }

    fn chunk(&self, c: &Chunk) {
        self.engine.screen_send(c.key, c.ts, &c.data);
        let mut sv = self.self_view.lock().unwrap();
        if let Some(ch) = sv.as_ref() {
            let mut b = Vec::with_capacity(9 + c.data.len());
            b.push(c.key as u8);
            b.extend_from_slice(&c.ts.to_be_bytes());
            b.extend_from_slice(&c.data);
            if ch.send(InvokeResponseBody::Raw(b)).is_err() {
                // Pencere kapandı (WebView gitti): kendini izleme de biter, boşuna kodlamayalım.
                *sv = None;
            }
        }
    }

    fn wanted(&self) -> bool {
        self.engine.screen_watched() || self.self_view.lock().unwrap().is_some()
    }

    fn drops(&self) -> u64 {
        self.engine.screen_drops()
    }

    fn ended(&self, reason: EndReason) {
        self.engine.screen_stop();
        let why = match reason {
            EndReason::Closed => "closed",
            EndReason::Failed => "failed",
        };
        let _ = self.app.emit("screen-share-ended", why);
    }
}

/// Seçicideki liste: ekranlar başta, sonra pencereler (en son kullanılan önce).
#[tauri::command]
pub async fn screen_sources() -> CmdResult<Vec<Source>> {
    tauri::async_runtime::spawn_blocking(rustsync_capture::sources).await.map_err(|e| e.to_string())
}

/// Tek bir kaynağın önizlemesi, ham bayt olarak (JSON'a çevirip şişirmeyelim):
/// `[genişlik u16][yükseklik u16][boş u8][simge var u8][RGBA önizleme][32x32 RGBA simge]`.
/// Kaynak artık yoksa boş gövde döner.
#[tauri::command]
pub async fn screen_thumb(id: String, max_w: u32, max_h: u32) -> CmdResult<Response> {
    let t = tauri::async_runtime::spawn_blocking(move || rustsync_capture::thumbnail(&id, max_w, max_h)).await.map_err(|e| e.to_string())?;
    let Some(t) = t else { return Ok(Response::new(Vec::new())) };
    let icon_len = (ICON * ICON * 4) as usize;
    let mut b = Vec::with_capacity(6 + t.rgba.len() + icon_len);
    b.extend_from_slice(&(t.width as u16).to_le_bytes());
    b.extend_from_slice(&(t.height as u16).to_le_bytes());
    b.push(t.blank as u8);
    let icon = t.icon.filter(|i| i.len() == icon_len);
    b.push(icon.is_some() as u8);
    b.extend_from_slice(&t.rgba);
    if let Some(i) = icon {
        b.extend_from_slice(&i);
    }
    Ok(Response::new(b))
}

/// Seçilen kaynağı paylaşmaya başlar.
#[tauri::command]
pub async fn screen_share_start(
    engine: CurEngine,
    app: AppHandle,
    state: tauri::State<'_, NativeShare>,
    source: String,
    res: u32,
    fps: u32,
) -> CmdResult<()> {
    if !engine.in_voice() {
        return Err("Ekran paylaşmak için önce ses kanalına katıl.".into());
    }
    let engine: Engine = (*engine).clone();
    let self_view = state.self_view.clone();
    // Önceki paylaşım varsa kapat (başka pencereye geçiş).
    let prev = state.cap.lock().unwrap().take();
    state.release_input();
    let src = source.clone();
    let sink = Arc::new(EngineSink { engine, app, self_view });
    let cap = tauri::async_runtime::spawn_blocking(move || {
        if let Some(p) = prev {
            p.stop();
        }
        rustsync_capture::start(&source, Options { res, fps }, sink)
    })
    .await
    .map_err(|e| e.to_string())??;
    *state.cap.lock().unwrap() = Some(cap);
    *state.source.lock().unwrap() = Some(src);
    Ok(())
}

/// Kendi yayınını izleme açılınca: kodlanmış kareler bu kanala da gider.
#[tauri::command]
pub fn screen_self_view(state: tauri::State<'_, NativeShare>, on_frame: Channel<InvokeResponseBody>) {
    *state.self_view.lock().unwrap() = Some(on_frame);
    // Çözücü anahtar kareyle başlamalı.
    state.request_key();
}

/// Kendi yayınını izlerken görüntü bozuldu: kendi kodlayıcımızdan anahtar kare iste. (`screen_request_key`
/// izlediğimiz kişiye gidiyordu; kendi yayınımızda bir işe yaramıyordu.)
#[tauri::command]
pub fn screen_self_key(state: tauri::State<'_, NativeShare>) {
    state.request_key();
}

/// Kendi yayınını izleme kapanınca: kimse izlemiyorsa kodlayıcı da dinlenir.
#[tauri::command]
pub fn screen_self_view_off(state: tauri::State<'_, NativeShare>) {
    *state.self_view.lock().unwrap() = None;
}

/// Yayın sesini başlatır: ham örnekler (48 kHz, stereo, f32 LE) bu kanala gelir, arayüz Opus'a çevirip
/// `screen_audio_send` ile geri yollar.
#[tauri::command]
pub async fn screen_audio_start(state: tauri::State<'_, NativeShare>, on_pcm: Channel<InvokeResponseBody>) -> CmdResult<()> {
    #[cfg(windows)]
    {
        let a = tauri::async_runtime::spawn_blocking(move || {
            rustsync_capture::sound::SystemAudio::start(move |pcm: &[f32]| {
                let mut b = Vec::with_capacity(pcm.len() * 4);
                for v in pcm {
                    b.extend_from_slice(&v.to_le_bytes());
                }
                let _ = on_pcm.send(InvokeResponseBody::Raw(b));
            })
        })
        .await
        .map_err(|e| e.to_string())??;
        // Eskisi varsa (kaynak değişti) yenisi gelince düşsün.
        let old = state.audio.lock().unwrap().replace(a);
        if let Some(o) = old {
            let _ = tauri::async_runtime::spawn_blocking(move || drop(o)).await;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (state, on_pcm);
        Err("Yayın sesi şimdilik sadece Windows'ta var.".into())
    }
}

#[tauri::command]
pub async fn screen_audio_stop(state: tauri::State<'_, NativeShare>) -> CmdResult<()> {
    #[cfg(windows)]
    {
        let a = state.audio.lock().unwrap().take();
        if let Some(a) = a {
            let _ = tauri::async_runtime::spawn_blocking(move || drop(a)).await;
        }
    }
    #[cfg(not(windows))]
    let _ = state;
    Ok(())
}

/// Arayüzün kodladığı bir yayın sesi paketi (Opus). Ham bayt ya da yedek yolda JSON dizisi gelebilir.
#[tauri::command]
pub fn screen_audio_send(engine: CurEngine, request: tauri::ipc::Request<'_>) {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => engine.screen_audio_send(b),
        tauri::ipc::InvokeBody::Json(v) => {
            if let Some(b) = rustsync_core::ipc::json_bytes(v) {
                engine.screen_audio_send(&b);
            }
        }
    }
}
