//! RustSync'in kendi ekran paylaşımı: WebView2'nin gri seçicisi ve alttaki "paylaşılıyor" çubuğu
//! yerine pencereleri/ekranları biz listeliyoruz, önizlemeyi biz alıyoruz, yakalayıp H.264'e biz
//! kodluyoruz. Arayüz sadece listeyi gösterip seçimi bize söylüyor.

pub mod convert;
pub mod input;
pub mod share;

#[cfg(windows)]
mod win;

/// Yayın sesi: bilgisayarın çaldığı ses (RustSync'in kendisi hariç). Sadece Windows'ta.
#[cfg(windows)]
pub mod sound;

use std::sync::Arc;

use serde::Serialize;

pub use share::{Chunk, EndReason, Options, Pipeline, Sink, StreamInfo};

/// Seçicide gösterilen bir kaynak: pencere ya da ekran.
#[derive(Debug, Clone, Serialize)]
pub struct Source {
    /// `w:<pencere>` ya da `m:<ekran>`; başlatırken aynen geri geliyor.
    pub id: String,
    /// "window" ya da "screen".
    pub kind: &'static str,
    pub title: String,
    /// Uygulamanın adı (ör. "Google Chrome"); ekranlarda boş.
    pub app: String,
    pub width: u32,
    pub height: u32,
    /// Ana ekran mı (ekranlarda), simge durumunda mı (pencerelerde).
    pub primary: bool,
    pub minimized: bool,
    /// RustSync'in kendi penceresi; listede en sona koyuyoruz.
    pub own: bool,
}

/// Küçük önizleme: RGBA, satır arası boşluk yok.
#[derive(Debug, Clone)]
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Görüntü alınamadı ya da kapkara geldi; arayüz simge gösterir.
    pub blank: bool,
    /// 32x32 RGBA uygulama simgesi (pencerelerde, bulunursa).
    pub icon: Option<Vec<u8>>,
}

pub const ICON: u32 = 32;

/// Paylaşılabilecek pencere ve ekranlar. Windows dışında boş.
pub fn sources() -> Vec<Source> {
    #[cfg(windows)]
    {
        win::sources()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Bir kaynağın küçük önizlemesi (en fazla `max_w` x `max_h`, oran korunur).
pub fn thumbnail(id: &str, max_w: u32, max_h: u32) -> Option<Thumb> {
    #[cfg(windows)]
    {
        win::thumbnail(id, max_w, max_h)
    }
    #[cfg(not(windows))]
    {
        let _ = (id, max_w, max_h);
        None
    }
}

/// Çalışan paylaşım: düşürülünce yakalama da kodlama da kapanır.
pub struct Capture {
    pipeline: Pipeline,
    #[cfg(windows)]
    inner: Option<win::Running>,
}

impl Capture {
    pub fn request_key(&self) {
        self.pipeline.request_key();
    }

    pub fn is_running(&self) -> bool {
        self.pipeline.is_running()
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        // Önce kodlayıcıyı durdur ki yakalayıcı bir sonraki karede kendini kapatsın.
        self.pipeline.stop();
        #[cfg(windows)]
        if let Some(r) = self.inner.take() {
            r.stop();
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Seçilen kaynağı yakalamaya başlar. Paketler ve olaylar `sink`'e gider.
pub fn start(id: &str, opts: Options, sink: Arc<dyn Sink>) -> Result<Capture, String> {
    #[cfg(windows)]
    {
        let (pipeline, feeder) = Pipeline::start(opts, sink);
        match win::start(id, opts, feeder) {
            Ok(r) => Ok(Capture { pipeline, inner: Some(r) }),
            Err(e) => {
                let mut p = pipeline;
                p.stop();
                Err(e)
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (id, opts, sink);
        Err("ekran paylaşımı şimdilik sadece Windows'ta var".into())
    }
}
