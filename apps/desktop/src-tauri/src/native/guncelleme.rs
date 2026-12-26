//! Güncelleme denetimi ve kurulumu (eskiden web arayüzündeydi, update.ts). Native pencere WebView'siz
//! çalıştığı için bu iş Rust'a geçti: açılıştan biraz sonra ve sonra 6 saatte bir sessizce bakıyoruz.

use std::sync::Mutex;
use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Clone, Debug, PartialEq)]
pub enum Durum {
    Yok,
    Bakiyor,
    Hazir { surum: String },
    Indiriyor { surum: String, oran: f32 },
    Kuruyor { surum: String },
    Hata { mesaj: String },
}

static BEKLEYEN: Mutex<Option<Update>> = Mutex::new(None);
static SON: Mutex<Option<Durum>> = Mutex::new(None);

fn bildir(d: Durum) {
    *SON.lock().unwrap() = Some(d.clone());
    super::guncelleme_durumu(d);
}

pub fn son() -> Durum {
    SON.lock().unwrap().clone().unwrap_or(Durum::Yok)
}

pub fn baslat(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        loop {
            denetle(&app, true).await;
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

/// Son sürüme bakar. `sessiz` ise hata gösterilmez (açılıştaki ve arka plandaki denetim).
pub async fn denetle(app: &AppHandle, sessiz: bool) {
    if matches!(son(), Durum::Indiriyor { .. } | Durum::Kuruyor { .. }) {
        return;
    }
    if !sessiz {
        bildir(Durum::Bakiyor);
    }
    let sonuc = match app.updater_builder().timeout(Duration::from_secs(15)).build() {
        Ok(u) => u.check().await,
        Err(e) => Err(e),
    };
    match sonuc {
        Ok(Some(u)) => {
            let surum = u.version.clone();
            *BEKLEYEN.lock().unwrap() = Some(u);
            bildir(Durum::Hazir { surum });
        }
        Ok(None) => bildir(Durum::Yok),
        Err(e) if sessiz => {
            // Ağ yoksa ya da GitHub'a ulaşılamadıysa sessizce geç; hata listesine yine de düşsün.
            // Yeni sürüm yayınlanırken önce Windows dosyaları çıkıyor; o arada Linux'ta "bu platform için
            // dosya yok" diyor. Bu hata değil, dosya birkaç dakikada geliyor: listeye yazmayalım.
            let m = e.to_string();
            if !m.contains("`platforms`") {
                super::hatalar::ekle("uygulama", &format!("Güncelleme denetlenemedi: {e}"));
            }
            if !matches!(son(), Durum::Hazir { .. }) {
                bildir(Durum::Yok);
            }
        }
        Err(e) => bildir(Durum::Hata { mesaj: e.to_string() }),
    }
}

/// İndirir, imzayı doğrular, kurar ve uygulamayı yeniden başlatır.
pub fn kur(app: &AppHandle) {
    if matches!(son(), Durum::Indiriyor { .. } | Durum::Kuruyor { .. }) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let u = BEKLEYEN.lock().unwrap().take();
        let u = match u {
            Some(u) => u,
            None => {
                denetle(&app, false).await;
                match BEKLEYEN.lock().unwrap().take() {
                    Some(u) => u,
                    None => return,
                }
            }
        };
        let surum = u.version.clone();
        bildir(Durum::Indiriyor { surum: surum.clone(), oran: 0.0 });
        let mut alinan = 0u64;
        let mut son_oran = -1.0f32;
        let s1 = surum.clone();
        let s2 = surum.clone();
        let r = u
            .download_and_install(
                move |parca, toplam| {
                    alinan += parca as u64;
                    let oran = toplam.filter(|t| *t > 0).map(|t| (alinan as f32 / t as f32).min(1.0)).unwrap_or(0.0);
                    // Her parçada değil, yüzde değiştikçe haber ver.
                    if (oran - son_oran).abs() >= 0.01 {
                        son_oran = oran;
                        bildir(Durum::Indiriyor { surum: s1.clone(), oran });
                    }
                },
                move || bildir(Durum::Kuruyor { surum: s2 }),
            )
            .await;
        match r {
            Ok(()) => app.restart(),
            Err(e) => {
                super::hatalar::ekle("uygulama", &format!("Güncelleme kurulamadı: {e}"));
                bildir(Durum::Hata { mesaj: e.to_string() });
            }
        }
    });
}
