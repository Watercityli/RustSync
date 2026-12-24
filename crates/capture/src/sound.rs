//! Yayın sesi: ekranı paylaşırken bilgisayarın çaldığı sesi de yakalıyoruz (oyun, video, müzik...).
//!
//! Düz "loopback" her şeyi yakalar, ses kanalında konuşanların sesi de dahil; o zaman karşıdakiler
//! kendi seslerini yankı olarak duyar. Windows 10 2004'ten beri bir sürecin (ve alt süreçlerinin) sesini
//! hariç tutarak yakalanabiliyor; biz de kendi sürecimizi hariç tutuyoruz. WebView2'nin çaldığı her şey
//! (ses kanalı, bildirim sesleri) bizim alt sürecimiz olduğu için o da dışarıda kalıyor.
//!
//! Çıkış: 48 kHz, 2 kanal, araya girmeli (L R L R ...) f32 örnekler. Ses yokken Windows paket
//! göndermiyor, biz de bir şey göndermiyoruz.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::core::{implement, Interface, Ref, HRESULT};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, BLOB, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;

pub const RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;

/// Çalışan yakalama. Düşürülünce (drop) durur.
pub struct SystemAudio {
    stop: Arc<AtomicBool>,
    th: Option<JoinHandle<()>>,
}

impl SystemAudio {
    /// Yakalamayı başlatır. `on_pcm` yakalama iş parçacığında çağrılır; uzun iş yapmamalı.
    /// Açılamazsa (eski Windows, ses aygıtı yok...) okunur bir hata döner.
    pub fn start(mut on_pcm: impl FnMut(&[f32]) + Send + 'static) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        let st = stop.clone();
        let th = std::thread::Builder::new()
            .name("yayin-sesi".into())
            .spawn(move || {
                // SAFETY: bu iş parçacığına ait COM kurulumu; çıkarken kapatıyoruz.
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                // SAFETY: Windows ses arayüzleri belgelendiği sırayla çağrılıyor (bkz. run).
                if let Err(e) = unsafe { run(&st, &tx, &mut on_pcm) } {
                    let _ = tx.send(Err(e));
                }
                if com {
                    unsafe { CoUninitialize() };
                }
            })
            .map_err(|e| e.to_string())?;
        let mut me = SystemAudio { stop, th: Some(th) };
        match rx.recv_timeout(Duration::from_secs(6)) {
            Ok(Ok(())) => Ok(me),
            Ok(Err(e)) => {
                me.halt();
                Err(e)
            }
            Err(_) => {
                me.halt();
                Err("bilgisayar sesi açılamadı (zaman aşımı)".into())
            }
        }
    }

    fn halt(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

impl Drop for SystemAudio {
    // Beklemeden bırakıyoruz: Windows ses istemcisini kapatırken bazen 4 saniye kadar oyalanıyor (CI'daki
    // Windows'ta ölçtük). Beklersek paylaşımı durdurmak ya da kaynak değiştirmek o kadar takılıyordu. İş
    // parçacığı her şeyi kendisi tutuyor, durma işaretini görünce 200 ms içinde döngüden çıkıp kendi kapanıyor.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.th.take();
    }
}

/// Windows ses aygıtını arka planda açıyor, bitince bu nesneye haber veriyor; biz de bir olayla bekliyoruz.
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Done(HANDLE);

impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _op: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        // SAFETY: olay tutamacı yakalama bitene kadar açık kalıyor.
        unsafe {
            let _ = SetEvent(self.0);
        }
        Ok(())
    }
}

/// Kapanınca tutamacı da kapatan küçük sarmal; hata yollarında sızıntı olmasın.
struct Ev(HANDLE);
impl Drop for Ev {
    fn drop(&mut self) {
        // SAFETY: CreateEventW'den gelen, bir kez kapatılan tutamaç.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn err(e: windows::core::Error) -> String {
    format!("bilgisayar sesi açılamadı: {}", e.message())
}

unsafe fn run(stop: &AtomicBool, tx: &mpsc::Sender<Result<(), String>>, on_pcm: &mut dyn FnMut(&[f32])) -> Result<(), String> {
    unsafe {
        // Kendi sürecimiz (ve WebView2 dahil alt süreçleri) hariç, bilgisayarın çaldığı her şey.
        // Dikkat: PROPVARIANT düşerken PropVariantClear çağrılıyor, o da VT_BLOB'un işaretçisini
        // CoTaskMemFree ile serbest bırakmaya çalışıyor. Blob bizim (yığındaydı), Windows'un değil: her yayın
        // sesi kapanışında yığın bozuluyordu ve uygulama STATUS_HEAP_CORRUPTION ile çöküyordu (Eren'in "yayın
        // açınca çöküyo"su; CI'daki Windows testinde de yakaladık). Artık değişken hiç düşürülmüyor, blob
        // da kutuda duruyor.
        let params = Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: std::process::id(),
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
                },
            },
        });
        let mut pv = std::mem::ManuallyDrop::new(PROPVARIANT::default());
        {
            let inner = &mut *pv.Anonymous.Anonymous;
            inner.vt = VT_BLOB;
            inner.Anonymous.blob = BLOB {
                cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                pBlobData: &*params as *const AUDIOCLIENT_ACTIVATION_PARAMS as *mut u8,
            };
        }

        let ready = Ev(CreateEventW(None, false, false, None).map_err(err)?);
        let handler: IActivateAudioInterfaceCompletionHandler = Done(ready.0).into();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*pv), &handler).map_err(|e| {
            // Windows 10 2004'ten eskiyse bu çağrı yok ya da desteklenmiyor.
            format!("Bu Windows sürümü yayın sesini desteklemiyor ({})", e.message())
        })?;
        if WaitForSingleObject(ready.0, 5000) != WAIT_OBJECT_0 {
            // Windows sonradan cevap verirse bunlara dokunacak: bırakmıyoruz (küçük bir sızıntı, çökmeden iyi).
            std::mem::forget(params);
            std::mem::forget(ready);
            return Err("bilgisayar sesi açılamadı (Windows cevap vermedi)".into());
        }
        let mut hr = HRESULT(0);
        let mut unk = None;
        op.GetActivateResult(&mut hr, &mut unk).map_err(err)?;
        hr.ok().map_err(err)?;
        let client: IAudioClient = unk.ok_or("bilgisayar sesi açılamadı")?.cast().map_err(err)?;

        // Süreç yakalamasında aygıtın kendi biçimi sorulamıyor; biz istiyoruz, Windows çeviriyor.
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * CHANNELS as u32 * 2,
            nBlockAlign: CHANNELS * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                // 20 ms (100 ns birimiyle)
                200_000,
                0,
                &fmt,
                None,
            )
            .map_err(err)?;
        let data = Ev(CreateEventW(None, false, false, None).map_err(err)?);
        client.SetEventHandle(data.0).map_err(err)?;
        let cap: IAudioCaptureClient = client.GetService().map_err(err)?;
        client.Start().map_err(err)?;
        let _ = tx.send(Ok(()));

        let mut buf: Vec<f32> = Vec::with_capacity(4096);
        let silent = AUDCLNT_BUFFERFLAGS_SILENT.0 as u32;
        let mut fail = None;
        'dis: while !stop.load(Ordering::SeqCst) {
            if WaitForSingleObject(data.0, 200) != WAIT_OBJECT_0 {
                continue;
            }
            loop {
                let n = match cap.GetNextPacketSize() {
                    Ok(n) => n,
                    Err(e) => {
                        fail = Some(err(e));
                        break 'dis;
                    }
                };
                if n == 0 {
                    break;
                }
                let mut p: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                if let Err(e) = cap.GetBuffer(&mut p, &mut frames, &mut flags, None, None) {
                    fail = Some(err(e));
                    break 'dis;
                }
                let count = frames as usize * CHANNELS as usize;
                buf.clear();
                if flags & silent != 0 || p.is_null() {
                    buf.resize(count, 0.0);
                } else {
                    let s = std::slice::from_raw_parts(p as *const i16, count);
                    buf.extend(s.iter().map(|&v| v as f32 / 32768.0));
                }
                let _ = cap.ReleaseBuffer(frames);
                if !buf.is_empty() {
                    on_pcm(&buf);
                }
            }
        }
        let _ = client.Stop();
        // Başlatıldıktan sonraki hata (aygıt çıkarıldı vb.): yayın sesi sessizce biter, görüntü sürer.
        let _ = fail;
        Ok(())
    }
}
