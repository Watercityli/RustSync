//! Telefonda ağ ve arka plan: Wi-Fi mi mobil veri mi, ona göre senkron.
//!
//! Kurallar (Eren'in istediği gibi, varsayılan "sadece Wi-Fi"):
//! - Wi-Fi'dayken (ya da ölçülmeyen bir ağdayken) her şey normal.
//! - Mobil verideyken klasör senkronu bekler (motorun "ağ beklemesi"). Sohbet ve üyeler etkilenmez, onlar küçük.
//!   - "Sadece Wi-Fi" seçiliyse orada kalır; kullanıcı isterse "Mobil veriyle senkronla"ya basar, önce
//!     "şu kadar inecek, indirilsin mi?" diye sorulur.
//!   - "Wi-Fi ve mobil veri" seçiliyse dakikada bir bakıyoruz: inecek olan eşikten küçükse kendimiz
//!     senkronluyoruz, büyükse telefona soruyoruz (boyutu söyleyerek). "Her zaman sor" seçiliyse hep soruyoruz.
//!
//! Ağın türünü Android söylüyor (Kotlin'deki `Ag` nesnesi, bkz. scripts/android-prepare.py): ağ değişince
//! aşağıdaki JNI fonksiyonunu çağırıyor. Bilmiyorsak Wi-Fi sayıyoruz (eski davranış bozulmasın).

use crate::{err, uuid, CmdResult};
use rustsync_core::engine::{Engine, FolderState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

const MB: u64 = 1024 * 1024;
const DOSYA: &str = "telefon-ag.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AgAyar {
    /// Mobil veride klasör senkronu hiç kendiliğinden olmasın (varsayılan).
    #[serde(default = "evet")]
    pub wifi_only: bool,
    /// Mobil veride bundan büyük inecekse sor (MB). 0: her zaman sor.
    #[serde(default = "on_mb")]
    pub ask_mb: u32,
    /// Uygulama kapalıyken de senkron (Android ön plan servisi). Servisi Kotlin açıp kapatıyor; burada
    /// sadece ayarı saklıyoruz ki ekran açılınca ne seçildiği bilinsin.
    #[serde(default = "evet")]
    pub background: bool,
}

fn evet() -> bool {
    true
}
fn on_mb() -> u32 {
    10
}

impl Default for AgAyar {
    fn default() -> Self {
        AgAyar { wifi_only: true, ask_mb: 10, background: true }
    }
}

/// Mobil veride indirmeden önce telefona sorulan klasör.
#[derive(Debug, Clone, Serialize)]
pub struct Onay {
    pub folder: Uuid,
    /// İnecek bayt; bilgisayar eski sürümse ya da cevap vermediyse yok.
    pub bytes: Option<u64>,
    pub files: Option<u64>,
}

struct Durum {
    dosya: PathBuf,
    ayar: AgAyar,
    /// Soru bekleyen klasörler.
    onaylar: HashMap<Uuid, Onay>,
    /// "Şimdi değil" denen boyutlar: aynı boyut için tekrar sormuyoruz, değişince soruyoruz.
    reddedilen: HashMap<Uuid, Option<u64>>,
}

static MOTOR: OnceLock<Engine> = OnceLock::new();

/// Kotlin'den gelen çağrılar (JNI) motora buradan ulaşıyor (bkz. ekran.rs).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn motor() -> Option<&'static Engine> {
    MOTOR.get()
}
static ARAYUZ: OnceLock<AppHandle> = OnceLock::new();
static DURUM: Mutex<Option<Durum>> = Mutex::new(None);
static KLASOR_DURUMLARI: OnceLock<crate::klasor::States> = OnceLock::new();
/// 0 bilinmiyor, 1 Wi-Fi (ölçülmeyen ağ), 2 mobil veri (ölçülen ağ).
static AG: AtomicU8 = AtomicU8::new(0);
static UYANDIR: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub fn mobil_veride() -> bool {
    AG.load(Ordering::SeqCst) == 2
}

fn ayar() -> AgAyar {
    DURUM.lock().unwrap().as_ref().map(|d| d.ayar).unwrap_or_default()
}

/// Uygulama açılınca bir kez: ayarı okur, ağ beklemesini uygular, mobil veri döngüsünü başlatır.
pub fn baslat(engine: Engine, data_dir: &Path, handle: AppHandle, states: crate::klasor::States) {
    let dosya = data_dir.join(DOSYA);
    let ayar: AgAyar = std::fs::read(&dosya).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // Etkinlik yeniden açılırsa (servis süreci ayakta tuttu) ikinci kez kurmayalım.
    if MOTOR.set(engine).is_err() {
        return;
    }
    let _ = ARAYUZ.set(handle);
    let _ = KLASOR_DURUMLARI.set(states);
    *DURUM.lock().unwrap() = Some(Durum { dosya, ayar, onaylar: HashMap::new(), reddedilen: HashMap::new() });
    uygula();
    tauri::async_runtime::spawn(dongu());
}

/// Ağa göre motorun beklemesini ayarlar ve arayüze haber verir.
fn uygula() {
    let Some(engine) = MOTOR.get() else { return };
    engine.set_net_hold(mobil_veride());
    if !mobil_veride() {
        // Wi-Fi geldi: sorular anlamını yitirdi.
        if let Some(d) = DURUM.lock().unwrap().as_mut() {
            d.onaylar.clear();
            d.reddedilen.clear();
        }
    }
    if let Some(h) = ARAYUZ.get() {
        let _ = h.emit("ag-degisti", mobil_veride());
    }
    UYANDIR.notify_one();
}

/// Mobil veride ve "Wi-Fi ve mobil veri" seçiliyken: dakikada bir (ya da ağ/ayar değişince) bakar.
async fn dongu() {
    loop {
        let _ = tokio::time::timeout(Duration::from_secs(60), UYANDIR.notified()).await;
        let a = ayar();
        if !mobil_veride() || a.wifi_only {
            continue;
        }
        let Some(engine) = MOTOR.get().cloned() else { continue };
        let ids: Vec<(Uuid, bool)> = KLASOR_DURUMLARI
            .get()
            .map(|s| {
                s.lock()
                    .unwrap()
                    .iter()
                    .map(|(id, st)| (*id, matches!(st, FolderState::WaitingWifi { pending: true })))
                    .collect()
            })
            .unwrap_or_default();
        for (id, giden) in ids {
            let boyut = tokio::time::timeout(Duration::from_secs(30), engine.pending_download(id)).await.ok().and_then(|r| r.ok());
            let esik = a.ask_mb as u64 * MB;
            match boyut {
                Some((0, _)) => {
                    // İnecek yok; telefondan gidecek varsa gönderelim (yükleme kullanıcının kendi değişikliği).
                    if giden {
                        engine.sync_now(id).await;
                    }
                }
                Some((b, _)) if a.ask_mb > 0 && b <= esik => engine.sync_now(id).await,
                other => sor(id, other),
            }
        }
    }
}

/// Telefona "şu kadar inecek" sorusunu koyar (aynı boyut reddedildiyse tekrar sormaz).
fn sor(folder: Uuid, boyut: Option<(u64, u64)>) {
    let bytes = boyut.map(|b| b.0);
    let mut g = DURUM.lock().unwrap();
    let Some(d) = g.as_mut() else { return };
    if d.reddedilen.get(&folder) == Some(&bytes) || d.onaylar.get(&folder).is_some_and(|o| o.bytes == bytes) {
        return;
    }
    let o = Onay { folder, bytes, files: boyut.map(|b| b.1) };
    d.onaylar.insert(folder, o.clone());
    drop(g);
    if let Some(h) = ARAYUZ.get() {
        let _ = h.emit("onay-gerek", &o);
    }
}

/// Android: ağ değişti. Kotlin'deki `Ag.degisti(olculen)` buraya düşer.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_dev_egun_rustsync_Ag_degisti(_env: *mut std::ffi::c_void, _cls: *mut std::ffi::c_void, olculen: u8) {
    ag_degisti(olculen != 0);
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn ag_degisti(olculen: bool) {
    let yeni = if olculen { 2 } else { 1 };
    if AG.swap(yeni, Ordering::SeqCst) != yeni {
        uygula();
    }
}

#[derive(Serialize)]
pub struct AgDto {
    #[serde(flatten)]
    ayar: AgAyar,
    /// Şu an mobil veride mi (bilinmiyorsa false).
    metered: bool,
}

#[tauri::command]
pub fn m_net_settings() -> AgDto {
    AgDto { ayar: ayar(), metered: mobil_veride() }
}

#[tauri::command]
pub fn m_set_net_settings(wifi_only: bool, ask_mb: u32, background: bool) -> CmdResult<()> {
    let mut g = DURUM.lock().unwrap();
    let d = g.as_mut().ok_or("hazır değil")?;
    d.ayar = AgAyar { wifi_only, ask_mb: ask_mb.min(100_000), background };
    d.reddedilen.clear();
    let b = serde_json::to_vec_pretty(&d.ayar).map_err(err)?;
    std::fs::write(&d.dosya, b).map_err(err)?;
    drop(g);
    UYANDIR.notify_one();
    Ok(())
}

/// Bu klasörde inecek olan (bayt, dosya). Bilgisayar açık değilse ya da eski sürümse hata.
#[tauri::command]
pub async fn m_pending_download(folder: String) -> CmdResult<(u64, u64)> {
    let engine = MOTOR.get().cloned().ok_or("hazır değil")?;
    tokio::time::timeout(Duration::from_secs(30), engine.pending_download(uuid(&folder)?))
        .await
        .map_err(|_| "Bilgisayar cevap vermedi.".to_string())?
        .map_err(err)
}

/// Cevap bekleyen "şu kadar inecek" soruları.
#[tauri::command]
pub fn m_approvals() -> Vec<Onay> {
    DURUM.lock().unwrap().as_ref().map(|d| d.onaylar.values().cloned().collect()).unwrap_or_default()
}

/// Soruya cevap: `yes` ise o klasör bir kez senkronlanır (mobil veride de).
#[tauri::command]
pub async fn m_answer_approval(folder: String, yes: bool) -> CmdResult<()> {
    let id = uuid(&folder)?;
    let o = DURUM.lock().unwrap().as_mut().and_then(|d| d.onaylar.remove(&id));
    if yes {
        if let Some(engine) = MOTOR.get() {
            engine.sync_now(id).await;
        }
    } else if let Some(o) = o {
        if let Some(d) = DURUM.lock().unwrap().as_mut() {
            d.reddedilen.insert(id, o.bytes);
        }
    }
    Ok(())
}
