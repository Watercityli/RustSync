use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use git2::Oid;
use serde::Serialize;
use tokio::sync::{mpsc, Mutex as AsyncMutex, Notify};
use uuid::Uuid;

use crate::config::{FolderConfig, PeerInfo, Settings};
use crate::debounce::Debouncer;
use crate::ignore::{IgnoreMatcher, IGNORE_FILE};
use crate::merge::{Conflict, Resolution};
use crate::net::{new_pairing_code, Net, NetMode, NetStream};
use crate::session::{checkout, run_session, SessionOutcome, Side};
use crate::store::{CommitInfo, Store};
use crate::watcher::{watch, FolderWatcher};
use crate::writer::{ApplyResult, SelfWrites};
use crate::Result;

/// Bu boyutun üstündeki dosyalar için uyarı.
pub const LARGE_FILE_BYTES: u64 = 50 * 1024 * 1024;
/// Karşı tarafı kontrol etme / bekleyen senkronu yeniden deneme aralığı.
/// Bekleyen yerel değişiklik varken yeniden deneme aralığı.
const PERIODIC: Duration = Duration::from_secs(30);
/// Karşı tarafın varlık kontrolü (tüm klasörler için tek, hafif bağlantı).
const PRESENCE_EVERY: Duration = Duration::from_secs(60);
const PAIRING_TTL: Duration = Duration::from_secs(600);
const ABORT_RETRY: Duration = Duration::from_secs(2);
const PENDING_RETRY: Duration = Duration::from_secs(30);
const SESSION_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const MAX_BACKOFF: Duration = Duration::from_secs(300);
const NOISY_WINDOW: Duration = Duration::from_secs(120);
const NOISY_COUNT: u32 = 30;
const MAINTENANCE_IDLE: Duration = Duration::from_secs(600);
const MAINTENANCE_EVERY: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum FolderState {
    Idle,
    Waiting { remaining_secs: u64 },
    Syncing,
    Synced { at: i64 },
    Conflict { conflicts: Vec<Conflict> },
    PeerOffline,
    PeerConflict,
    Pending { paths: Vec<PathBuf> },
    Error { message: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum EngineEvent {
    State { folder: Uuid, state: FolderState },
    LargeFile { folder: Uuid, path: PathBuf },
    NoisyFile { folder: Uuid, path: PathBuf },
    PeerOnline { online: bool },
    Paired(PeerInfo),
    /// Karşı taraf bu bilgisayarda olmayan bir klasörü paylaşmak istiyor.
    FolderOffered { folder: Uuid, name: String },
    Error { message: String },
}

struct FState {
    cfg: FolderConfig,
    debounce: Debouncer,
    pending: HashSet<PathBuf>,
    counts: HashMap<PathBuf, (u32, Instant)>,
    noisy_reported: HashSet<PathBuf>,
    conflict: Option<(Oid, Vec<Conflict>)>,
    dirty: bool,
    manual: bool,
    retry_at: Option<Instant>,
    last_attempt: Option<Instant>,
    last_activity: Instant,
    last_maintenance: Instant,
    /// Hata sonrası bekleme; her ardışık hatada ikiye katlanır, başarıda sıfırlanır.
    backoff: Duration,
    aborts_in_row: u32,
    rescan: bool,
}

struct Folder {
    id: Uuid,
    root: PathBuf,
    name: String,
    store: AsyncMutex<Store>,
    ign: Mutex<IgnoreMatcher>,
    sw: SelfWrites,
    st: Mutex<FState>,
    wake: Notify,
    alive: AtomicBool,
    _watcher: Mutex<Option<FolderWatcher>>,
}

struct Inner {
    data_dir: PathBuf,
    settings: Mutex<Settings>,
    net: Net,
    events: mpsc::Sender<EngineEvent>,
    folders: Mutex<HashMap<Uuid, Arc<Folder>>>,
    pairing: Mutex<Option<tokio::task::JoinHandle<()>>>,
    peer_online: Mutex<Option<bool>>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn dir_is_empty(p: &Path) -> bool {
    std::fs::read_dir(p).map(|mut r| r.next().is_none()).unwrap_or(true)
}

impl Inner {
    fn emit(&self, e: EngineEvent) {
        let _ = self.events.try_send(e);
    }

    fn set_state(&self, f: &Folder, state: FolderState) {
        self.emit(EngineEvent::State { folder: f.id, state });
    }

    fn author(&self) -> String {
        self.settings.lock().unwrap().device_name.clone()
    }

    fn save_settings(&self) -> Result<()> {
        self.settings.lock().unwrap().save(&self.data_dir)
    }

    fn folder(&self, id: Uuid) -> Result<Arc<Folder>> {
        self.folders.lock().unwrap().get(&id).cloned().ok_or_else(|| anyhow::anyhow!("klasör bulunamadı"))
    }
}

impl Engine {
    pub async fn start(data_dir: PathBuf, mode: NetMode) -> Result<(Engine, mpsc::Receiver<EngineEvent>)> {
        std::fs::create_dir_all(&data_dir)?;
        let settings = Settings::load_or_create(&data_dir)?;
        let net = Net::start(settings.secret_key, mode).await?;
        net.set_peer(settings.peer.clone());
        let (tx, rx) = mpsc::channel(1024);
        let folders_cfg = settings.folders.clone();
        let inner = Arc::new(Inner {
            data_dir,
            settings: Mutex::new(settings),
            net,
            events: tx,
            folders: Mutex::new(HashMap::new()),
            pairing: Mutex::new(None),
            peer_online: Mutex::new(None),
        });
        let engine = Engine { inner: inner.clone() };
        for cfg in folders_cfg {
            if let Err(e) = engine.open_folder(cfg.clone(), true).await {
                inner.emit(EngineEvent::Error { message: format!("{} açılamadı: {e}", cfg.path.display()) });
            }
        }
        tokio::spawn(accept_loop(inner.clone()));
        tokio::spawn(presence_loop(inner));
        Ok((engine, rx))
    }

    pub fn node_id(&self) -> [u8; 32] {
        self.inner.net.node_id()
    }

    pub fn settings(&self) -> Settings {
        self.inner.settings.lock().unwrap().clone()
    }

    async fn open_folder(&self, cfg: FolderConfig, dirty: bool) -> Result<Uuid> {
        let id = cfg.id;
        let git_dir = self.inner.data_dir.join("repos").join(format!("{id}.git"));
        let mut store = Store::open_or_init(&git_dir, &cfg.path)?;
        let ign = IgnoreMatcher::new(&cfg.path)?;
        // Kapalıyken olan değişiklikleri yakala.
        let committed = store.commit_full_scan(&ign, &self.inner.author())?.is_some();
        let name = cfg.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "klasör".into());
        let folder = Arc::new(Folder {
            id,
            root: cfg.path.clone(),
            name,
            store: AsyncMutex::new(store),
            ign: Mutex::new(ign),
            sw: SelfWrites::default(),
            st: Mutex::new(FState {
                debounce: Debouncer::new(
                    Duration::from_secs(cfg.debounce_secs),
                    Duration::from_secs(cfg.max_wait_secs),
                ),
                cfg: cfg.clone(),
                pending: HashSet::new(),
                counts: HashMap::new(),
                noisy_reported: HashSet::new(),
                conflict: None,
                dirty: dirty || committed,
                manual: false,
                retry_at: None,
                last_attempt: None,
                last_activity: Instant::now(),
                last_maintenance: Instant::now(),
                backoff: ABORT_RETRY,
                aborts_in_row: 0,
                rescan: false,
            }),
            wake: Notify::new(),
            alive: AtomicBool::new(true),
            _watcher: Mutex::new(None),
        });
        let (wtx, wrx) = mpsc::unbounded_channel();
        *folder._watcher.lock().unwrap() = Some(watch(&cfg.path, wtx)?);
        self.inner.folders.lock().unwrap().insert(id, folder.clone());
        tokio::spawn(watch_loop(self.inner.clone(), folder.clone(), wrx));
        tokio::spawn(folder_loop(self.inner.clone(), folder.clone()));
        self.inner.set_state(&folder, FolderState::Idle);
        Ok(id)
    }

    /// `as_source`: bu bilgisayar klasörün kaynağı. Değilse klasör boş olmalı ve `id` karşıdan gelen kimliktir.
    pub async fn add_folder(&self, path: PathBuf, as_source: bool, id: Option<Uuid>) -> Result<Uuid> {
        std::fs::create_dir_all(&path)?;
        if !as_source && !dir_is_empty(&path) {
            anyhow::bail!("klasör boş değil");
        }
        let mut cfg = FolderConfig::new(path.clone());
        if let Some(id) = id {
            cfg.id = id;
        }
        {
            let s = self.inner.settings.lock().unwrap();
            if s.folders.iter().any(|f| f.id == cfg.id || f.path == path) {
                anyhow::bail!("bu klasör zaten ekli");
            }
        }
        if !as_source {
            // Aynı kimlikle eski bir depo kaldıysa yeniden kullanma: boş klasöre karşı "hepsini sil" üretir.
            self.retire_repo(cfg.id)?;
        }
        self.inner.settings.lock().unwrap().folders.push(cfg.clone());
        self.inner.save_settings()?;
        let id = self.open_folder(cfg, true).await?;
        self.sync_now(id).await;
        Ok(id)
    }

    fn retire_repo(&self, id: Uuid) -> Result<()> {
        let repos = self.inner.data_dir.join("repos");
        let dir = repos.join(format!("{id}.git"));
        if dir.exists() {
            // Silmek yerine kenara al: geçmiş kaybolmaz.
            std::fs::rename(&dir, repos.join(format!("kaldirildi-{id}-{}.git", now_secs())))?;
        }
        Ok(())
    }

    pub async fn remove_folder(&self, id: Uuid) -> Result<()> {
        let f = self.inner.folders.lock().unwrap().remove(&id);
        if let Some(f) = f {
            f.alive.store(false, Ordering::SeqCst);
            f._watcher.lock().unwrap().take();
            f.wake.notify_one();
            // Sürmekte olan bir senkron varsa bitmesini bekle, sonra depoyu kenara al.
            let _store = f.store.lock().await;
            self.retire_repo(id)?;
        }
        self.inner.settings.lock().unwrap().folders.retain(|f| f.id != id);
        self.inner.save_settings()
    }

    pub async fn sync_now(&self, id: Uuid) {
        if let Ok(f) = self.inner.folder(id) {
            f.st.lock().unwrap().manual = true;
            f.wake.notify_one();
        }
    }

    pub async fn set_debounce(&self, id: Uuid, quiet_secs: u64, max_wait_secs: u64) -> Result<()> {
        let f = self.inner.folder(id)?;
        {
            let mut st = f.st.lock().unwrap();
            st.cfg.debounce_secs = quiet_secs;
            st.cfg.max_wait_secs = max_wait_secs;
            st.debounce = Debouncer::new(Duration::from_secs(quiet_secs), Duration::from_secs(max_wait_secs));
        }
        let mut s = self.inner.settings.lock().unwrap();
        if let Some(c) = s.folders.iter_mut().find(|c| c.id == id) {
            c.debounce_secs = quiet_secs;
            c.max_wait_secs = max_wait_secs;
        }
        s.save(&self.inner.data_dir)
    }

    pub async fn history(&self, id: Uuid, limit: usize) -> Result<Vec<CommitInfo>> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        store.history(limit)
    }

    pub async fn file_at(&self, id: Uuid, commit: Oid, path: &Path) -> Result<Option<Vec<u8>>> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        store.file_at(commit, path)
    }

    /// Bir commit'teki dosyanın önceki (ilk ebeveyn) ve sonraki içeriği.
    pub async fn file_diff(&self, id: Uuid, commit: Oid, path: &Path) -> Result<(Option<Vec<u8>>, Option<Vec<u8>>)> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        let c = store.repo().find_commit(commit)?;
        let before = match c.parent_ids().next() {
            Some(p) => store.file_at(p, path)?,
            None => None,
        };
        Ok((before, store.file_at(commit, path)?))
    }

    pub fn folder_root(&self, id: Uuid) -> Result<PathBuf> {
        Ok(self.inner.folder(id)?.root.clone())
    }

    pub async fn repo_size(&self, id: Uuid) -> Result<u64> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        Ok(store.repo_size_bytes())
    }

    pub fn conflicts(&self, id: Uuid) -> Result<Vec<Conflict>> {
        let f = self.inner.folder(id)?;
        let st = f.st.lock().unwrap();
        Ok(st.conflict.as_ref().map(|(_, c)| c.clone()).unwrap_or_default())
    }

    pub async fn resolve(&self, id: Uuid, res: Vec<(PathBuf, Resolution)>) -> Result<()> {
        let f = self.inner.folder(id)?;
        commit_pending(&self.inner, &f).await;
        let (theirs, shown) =
            f.st.lock().unwrap().conflict.clone().ok_or_else(|| anyhow::anyhow!("çakışma yok"))?;
        let store = f.store.lock().await;
        let merged = match store.resolve_expecting(theirs, &shown, &res, &self.inner.author()) {
            Ok(m) => m,
            Err(e) => {
                // Güncel çakışmaları arayüze gönder.
                if let Ok(crate::merge::MergeOutcome::Conflicted(now)) = store.merge_with(theirs, &self.inner.author()) {
                    f.st.lock().unwrap().conflict = Some((theirs, now.clone()));
                    self.inner.set_state(&f, FolderState::Conflict { conflicts: now });
                }
                return Err(e);
            }
        };
        match checkout(&store, merged, &f.sw)? {
            ApplyResult::Done => {}
            ApplyResult::Aborted { changed } => {
                anyhow::bail!("{} az önce değişti, tekrar dene", changed.display())
            }
            ApplyResult::Pending(p) => anyhow::bail!("kilitli dosyalar: {p:?}"),
        }
        drop(store);
        {
            let mut st = f.st.lock().unwrap();
            st.conflict = None;
            st.dirty = true;
            st.manual = true;
        }
        f.wake.notify_one();
        Ok(())
    }

    pub async fn restore(&self, id: Uuid, commit: Oid, path: Option<PathBuf>) -> Result<()> {
        let f = self.inner.folder(id)?;
        commit_pending(&self.inner, &f).await;
        let author = self.inner.author();
        {
            let mut store = f.store.lock().await;
            match path {
                Some(p) => {
                    // Seçilen sürümde dosya yoksa (silindiği commit), silinmeden önceki hâli geri gelir.
                    let src = match store.file_at(commit, &p)? {
                        Some(_) => commit,
                        None => store.repo().find_commit(commit)?.parent_id(0).unwrap_or(commit),
                    };
                    store.restore_file(src, &p, &author, &f.sw)?
                }
                None => store.restore_all(commit, &author, &f.sw)?,
            };
        }
        {
            let mut st = f.st.lock().unwrap();
            st.dirty = true;
            st.manual = true;
        }
        f.wake.notify_one();
        Ok(())
    }

    /// Diğer bilgisayara verilecek bileti üretir ve arka planda eşleşmeyi bekler.
    pub async fn pairing_ticket(&self) -> Result<String> {
        let code = new_pairing_code();
        let ticket = self.inner.net.pairing_ticket(&code);
        let inner = self.inner.clone();
        // Aynı anda tek eşleşme penceresi: yeni kod eskisini geçersiz kılar.
        if let Some(old) = self.inner.pairing.lock().unwrap().take() {
            old.abort();
        }
        let handle = tokio::spawn(async move {
            let name = inner.author();
            match tokio::time::timeout(PAIRING_TTL, inner.net.pair_accept(&code, &name)).await {
                Ok(Ok(peer)) => set_peer(&inner, peer),
                Ok(Err(e)) => inner.emit(EngineEvent::Error { message: format!("eşleşme başarısız: {e}") }),
                Err(_) => inner.emit(EngineEvent::Error { message: "eşleşme kodunun süresi doldu; yeni kod oluştur".into() }),
            }
        });
        *self.inner.pairing.lock().unwrap() = Some(handle);
        Ok(ticket)
    }

    pub async fn pair_join(&self, ticket: &str) -> Result<()> {
        let peer = self.inner.net.pair_join(ticket, &self.inner.author()).await?;
        set_peer(&self.inner, peer);
        Ok(())
    }
}

fn set_peer(inner: &Inner, peer: PeerInfo) {
    inner.net.set_peer(Some(peer.clone()));
    inner.settings.lock().unwrap().peer = Some(peer.clone());
    let _ = inner.save_settings();
    inner.emit(EngineEvent::Paired(peer));
    for f in inner.folders.lock().unwrap().values() {
        f.st.lock().unwrap().manual = true;
        f.wake.notify_one();
    }
}

/// İzleyici olaylarını süzer: hariç tutulanlar ve uygulamanın kendi yazdıkları atılır.
async fn watch_loop(inner: Arc<Inner>, f: Arc<Folder>, mut rx: mpsc::UnboundedReceiver<PathBuf>) {
    while let Some(rel) = rx.recv().await {
        if !f.alive.load(Ordering::SeqCst) {
            break;
        }
        if rel.as_os_str().is_empty() {
            // İzleyici olay kaçırdı (taşma/yeniden tarama): bir sonraki turda tam tarama.
            let mut st = f.st.lock().unwrap();
            st.rescan = true;
            st.debounce.on_change(Instant::now());
            drop(st);
            f.wake.notify_one();
            continue;
        }
        let abs = f.root.join(&rel);
        let is_dir = abs.is_dir();
        if rel.file_name().map(|n| n == IGNORE_FILE).unwrap_or(false) {
            let _ = f.ign.lock().unwrap().reload();
        }
        if f.ign.lock().unwrap().is_ignored(&rel, is_dir) {
            continue;
        }
        if f.sw.contains(&rel) {
            let abs2 = abs.clone();
            let hash = tokio::task::spawn_blocking(move || std::fs::read(&abs2).ok().map(|d| <[u8; 32]>::from(blake3::hash(&d))))
                .await
                .ok()
                .flatten();
            let mine = match hash {
                Some(h) => f.sw.is_self(&rel, &h),
                None => f.sw.is_self_delete(&rel),
            };
            if mine {
                continue;
            }
        }
        let now = Instant::now();
        let noisy = {
            let mut st = f.st.lock().unwrap();
            st.pending.insert(rel.clone());
            st.debounce.on_change(now);
            st.last_activity = now;
            let e = st.counts.entry(rel.clone()).or_insert((0, now));
            if now.duration_since(e.1) > NOISY_WINDOW {
                *e = (0, now);
            }
            e.0 += 1;
            e.0 >= NOISY_COUNT && st.noisy_reported.insert(rel.clone())
        };
        if noisy {
            inner.emit(EngineEvent::NoisyFile { folder: f.id, path: rel });
        }
        f.wake.notify_one();
    }
}

async fn commit_pending(inner: &Inner, f: &Folder) {
    let (paths, rescan): (Vec<PathBuf>, bool) = {
        let mut st = f.st.lock().unwrap();
        (st.pending.drain().collect(), std::mem::take(&mut st.rescan))
    };
    if paths.is_empty() && !rescan {
        return;
    }
    let mut store = f.store.lock().await;
    let res = {
        let ign = f.ign.lock().unwrap();
        if rescan {
            store.commit_full_scan(&ign, &inner.author())
        } else {
            store.commit_paths(&paths, &ign, &inner.author())
        }
    };
    match res {
        Ok(Some(_)) => {
            f.st.lock().unwrap().dirty = true;
            for p in store.large_files(&paths, LARGE_FILE_BYTES) {
                inner.emit(EngineEvent::LargeFile { folder: f.id, path: p });
            }
        }
        Ok(None) => {}
        Err(e) => {
            // Yolları kaybetme; bir sonraki turda tekrar denenir.
            let mut st = f.st.lock().unwrap();
            st.pending.extend(paths);
            st.rescan |= rescan;
            drop(st);
            inner.set_state(f, FolderState::Error { message: format!("kayıt hatası: {e}") });
        }
    }
}

async fn folder_loop(inner: Arc<Inner>, f: Arc<Folder>) {
    loop {
        if !f.alive.load(Ordering::SeqCst) {
            return;
        }
        let now = Instant::now();
        // Boştayken (bekleyen değişiklik yok) hiçbir zamanlayıcı kurulmaz: sadece olay ya da uyandırma beklenir.
        let wake_at = {
            let st = f.st.lock().unwrap();
            let periodic = st.dirty.then(|| st.last_attempt.map(|t| t + PERIODIC).unwrap_or(now));
            [st.debounce.deadline(), st.retry_at, periodic].into_iter().flatten().min()
        };
        match wake_at {
            Some(at) => tokio::select! {
                _ = f.wake.notified() => {}
                _ = tokio::time::sleep_until(at.into()) => {}
            },
            None => f.wake.notified().await,
        }
        let now = Instant::now();
        let (fire, manual, periodic_due, retry_due, remaining) = {
            let mut st = f.st.lock().unwrap();
            let fire = st.debounce.poll(now);
            let manual = std::mem::take(&mut st.manual);
            let periodic_due = st.dirty && st.last_attempt.map(|t| now >= t + PERIODIC).unwrap_or(true);
            let retry_due = st.retry_at.map(|t| now >= t).unwrap_or(false);
            if retry_due {
                st.retry_at = None;
            }
            (fire, manual, periodic_due, retry_due, st.debounce.remaining(now))
        };
        if !f.alive.load(Ordering::SeqCst) {
            return;
        }
        if fire || manual {
            commit_pending(&inner, &f).await;
        }
        let dirty = f.st.lock().unwrap().dirty;
        if manual || periodic_due || (dirty && (fire || retry_due)) {
            sync_out(&inner, &f, dirty || manual).await;
        } else if let Some(r) = remaining {
            inner.set_state(&f, FolderState::Waiting { remaining_secs: r.as_secs() });
        }
        maybe_maintain(&f).await;
    }
}

fn set_online(inner: &Inner, online: bool) -> bool {
    let mut g = inner.peer_online.lock().unwrap();
    let came_online = online && *g != Some(true);
    if *g != Some(online) {
        *g = Some(online);
        inner.emit(EngineEvent::PeerOnline { online });
    }
    came_online
}

/// Tüm klasörler için tek, hafif varlık kontrolü. Karşı taraf çevrim içi olunca klasörler bir kez senkronlanır.
async fn presence_loop(inner: Arc<Inner>) {
    loop {
        if inner.net.peer().is_some() {
            let online = inner.net.ping(Duration::from_secs(10)).await;
            if set_online(&inner, online) {
                let folders: Vec<Arc<Folder>> = inner.folders.lock().unwrap().values().cloned().collect();
                for f in folders {
                    f.st.lock().unwrap().manual = true;
                    f.wake.notify_one();
                }
            } else if !online {
                let folders: Vec<Arc<Folder>> = inner.folders.lock().unwrap().values().cloned().collect();
                for f in folders {
                    if f.st.lock().unwrap().conflict.is_none() {
                        inner.set_state(&f, FolderState::PeerOffline);
                    }
                }
            }
        }
        tokio::time::sleep(PRESENCE_EVERY).await;
    }
}

async fn maybe_maintain(f: &Folder) {
    let due = {
        let st = f.st.lock().unwrap();
        st.last_activity.elapsed() > MAINTENANCE_IDLE && st.last_maintenance.elapsed() > MAINTENANCE_EVERY
    };
    if due {
        if let Ok(store) = f.store.try_lock() {
            let _ = store.maintenance();
            f.st.lock().unwrap().last_maintenance = Instant::now();
        }
    }
}

async fn sync_out(inner: &Arc<Inner>, f: &Arc<Folder>, wants: bool) {
    f.st.lock().unwrap().last_attempt = Some(Instant::now());
    if inner.net.peer().is_none() {
        inner.set_state(f, FolderState::PeerOffline);
        return;
    }
    let stream = match inner.net.connect(f.id, &f.name).await {
        Ok(s) => s,
        Err(_) => {
            set_online(inner, false);
            if f.st.lock().unwrap().conflict.is_none() {
                inner.set_state(f, FolderState::PeerOffline);
            }
            return;
        }
    };
    set_online(inner, true);
    let mut store = f.store.lock().await;
    run_and_handle(inner, f, &mut store, stream, wants).await;
}

async fn run_and_handle(inner: &Arc<Inner>, f: &Arc<Folder>, store: &mut Store, mut stream: NetStream, wants: bool) {
    let paused = f.st.lock().unwrap().conflict.is_some();
    if !paused {
        inner.set_state(f, FolderState::Syncing);
    }
    let side = Side {
        store,
        folder: f.id,
        node: inner.net.node_id(),
        wants_sync: wants,
        author: inner.author(),
        self_writes: &f.sw,
        paused_for_conflict: paused,
    };
    let res = tokio::time::timeout(SESSION_TIMEOUT, run_session(side, &mut stream)).await;
    stream.close().await;
    let out = match res {
        Ok(r) => r,
        Err(_) => Err(anyhow::anyhow!("senkron zaman aşımına uğradı")),
    };
    handle_outcome(inner, f, out);
}

fn handle_outcome(inner: &Inner, f: &Folder, out: Result<SessionOutcome>) {
    let now = Instant::now();
    let mut st = f.st.lock().unwrap();
    let state = match out {
        Ok(SessionOutcome::Synced { .. }) | Ok(SessionOutcome::NothingToDo) => {
            st.dirty = false;
            st.backoff = ABORT_RETRY;
            st.aborts_in_row = 0;
            FolderState::Synced { at: now_secs() }
        }
        Ok(SessionOutcome::Conflicted { theirs, conflicts }) => {
            st.conflict = Some((theirs, conflicts.clone()));
            FolderState::Conflict { conflicts }
        }
        Ok(SessionOutcome::Paused) => FolderState::Conflict {
            conflicts: st.conflict.as_ref().map(|(_, c)| c.clone()).unwrap_or_default(),
        },
        Ok(SessionOutcome::PeerPaused) => FolderState::PeerConflict,
        Ok(SessionOutcome::Aborted { .. }) => {
            st.dirty = true;
            st.retry_at = Some(now + ABORT_RETRY);
            st.aborts_in_row += 1;
            if st.aborts_in_row >= 3 {
                // Olay kaçırılmış olabilir: diskteki gerçek durumu tam taramayla yakala.
                st.rescan = true;
                st.manual = true;
                st.aborts_in_row = 0;
            }
            match st.debounce.remaining(now) {
                Some(r) => FolderState::Waiting { remaining_secs: r.as_secs() },
                None => FolderState::Syncing,
            }
        }
        Ok(SessionOutcome::Pending(paths)) => {
            st.dirty = true;
            st.retry_at = Some(now + PENDING_RETRY);
            FolderState::Pending { paths }
        }
        Err(e) => {
            // Çakışan eşzamanlı bağlantılar burada biter; kısa ve rastgele bir gecikmeyle tekrar dene.
            let jitter = Duration::from_millis(rand::random::<u64>() % 1500);
            st.retry_at = Some(now + st.backoff + jitter);
            st.backoff = (st.backoff * 2).min(MAX_BACKOFF);
            st.dirty = true;
            FolderState::Error { message: e.to_string() }
        }
    };
    drop(st);
    inner.set_state(f, state);
}

async fn accept_loop(inner: Arc<Inner>) {
    loop {
        let Ok((folder, name, stream)) = inner.net.accept().await else { return };
        let f = inner.folders.lock().unwrap().get(&folder).cloned();
        let Some(f) = f else {
            inner.emit(EngineEvent::FolderOffered { folder, name });
            tokio::spawn(stream.close());
            continue;
        };
        let inner = inner.clone();
        tokio::spawn(async move {
            // Bu klasörde zaten bir senkron sürüyorsa bağlantıyı bırak; karşı taraf tekrar dener.
            let Ok(mut store) = f.store.try_lock() else {
                drop(stream);
                return;
            };
            set_online(&inner, true);
            run_and_handle(&inner, &f, &mut store, stream, false).await;
        });
    }
}
