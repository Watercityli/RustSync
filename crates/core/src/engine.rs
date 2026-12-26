//! Motor: klasör döngüleri, takım alanı, üyeler, gelen bağlantılar ve durum alışverişi.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use git2::Oid;
use serde::Serialize;
use tokio::sync::{mpsc, Mutex as AsyncMutex, Notify};
use uuid::Uuid;

use crate::config::{FolderConfig, PeerInfo, Settings, TeamConfig};
use crate::debounce::Debouncer;
use crate::ignore::{is_ignore_file, IgnoreMatcher};
use crate::merge::{Conflict, ConflictKind, HunkChoice, MergeOutcome, Resolution};
use crate::net::{Connection, Net, NetMode, NetStream, TeamInfo};
use crate::protocol::{recv, send, Msg};
pub use crate::screen::{ControlState, InputEvent, ScreenEvent, ScreenInfo};
use crate::screen::ScreenHub;
use crate::session::{checkout, SessionOutcome, Side};
use crate::store::{CommitInfo, Store};
use crate::team::{self, ChatMessage, Member, SharedFolder};
use crate::watcher::{watch, FolderWatcher};
use crate::writer::{ApplyResult, SelfWrites};
use crate::Result;

/// Bu boyutun üstündeki dosyalar için uyarı.
pub const LARGE_FILE_BYTES: u64 = 50 * 1024 * 1024;
/// Bekleyen yerel değişiklik varken yeniden deneme aralığı.
const PERIODIC: Duration = Duration::from_secs(30);
/// Üyelerin varlık/durum kontrolü.
const PRESENCE_EVERY: Duration = Duration::from_secs(60);
/// Durum değişince en erken bu kadar sonra yayınlanır.
const PRESENCE_MIN_GAP: Duration = Duration::from_secs(5);
/// Davet kodu 2 dakika geçerli; süre davet edenin bilgisayarında tutulur (kapı kendiliğinden kapanır).
pub const INVITE_TTL: Duration = Duration::from_secs(120);
const ABORT_RETRY: Duration = Duration::from_secs(2);
const PENDING_RETRY: Duration = Duration::from_secs(30);
/// Disk doluyken ne sıklıkla yeniden denensin.
const DISK_FULL_RETRY: Duration = Duration::from_secs(60);
/// Elle modda Senkronla'dan sonra karşıdan gelen oturumların kabul edildiği süre.
const MANUAL_WINDOW: Duration = Duration::from_secs(120);
/// Bir oturumun üst sınırı. Takılmayı asıl yakalayan `protocol`'deki parça zaman aşımıdır;
/// bu sadece güvenlik ağı (yavaş bağlantıda birkaç GB'lık aktarım saatler sürebilir).
const SESSION_TIMEOUT: Duration = Duration::from_secs(6 * 3600);
/// Okunamayan dosyalar bu süre sonra yeniden denenir.
const SKIPPED_RETRY: Duration = Duration::from_secs(20);
const MAX_BACKOFF: Duration = Duration::from_secs(300);
const NOISY_WINDOW: Duration = Duration::from_secs(120);
const NOISY_COUNT: u32 = 30;
const MAINTENANCE_IDLE: Duration = Duration::from_secs(600);
/// Bakım + saklama sınırı budaması en fazla bu sıklıkta (boştayken).
const PRUNE_EVERY: Duration = Duration::from_secs(24 * 3600);
const WORKING_LIMIT: usize = 20;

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
    /// Otomatik senkron kapalı; bekleyen değişiklik var mı.
    Manual { pending: bool },
    /// Senkron süreli duraklatıldı (`until` Unix saniye, `None` = elle sürdürülene kadar).
    Paused { until: Option<i64>, pending: bool },
    /// Telefon mobil veride ve "sadece Wi-Fi" seçili: senkron Wi-Fi'yı bekliyor (elle başlatılabilir).
    WaitingWifi { pending: bool },
    Pending { paths: Vec<PathBuf> },
    /// Gelen değişiklik diske sığmıyor; hiçbir dosyaya dokunulmadı. Yer açılınca kendiliğinden devam eder.
    /// `need` yazılacak bayt (bilinmiyorsa 0), `free` o anki boş yer.
    DiskFull { need: u64, free: u64 },
    Error { message: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkingOn {
    pub folder: Uuid,
    pub paths: Vec<String>,
}

/// Ses kanalından gelen bir paket (Opus çerçevesi).
#[derive(Debug, Clone)]
pub struct VoiceFrame {
    pub peer: String,
    pub seq: u16,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FolderSize {
    pub files: u64,
    pub files_bytes: u64,
    pub history_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemberDto {
    pub id: String,
    pub name: String,
    pub me: bool,
    pub online: Option<bool>,
    pub in_voice: bool,
    /// Bu üyeyle ses bağlantısı kurulu (sadece ikimiz de kanaldayken).
    pub voice_connected: bool,
    /// Ekranını paylaşıyorsa görüntü bilgisi.
    pub screen: Option<ScreenInfo>,
    /// Kamerası açıksa görüntü bilgisi.
    pub camera: Option<ScreenInfo>,
    pub working: Vec<WorkingOn>,
    pub folders: Vec<Uuid>,
    pub role: team::Role,
    pub joined_at: i64,
}

/// Seçici senkron ağacındaki bir dosya ya da klasör.
#[derive(Debug, Clone, Serialize)]
pub struct SelectEntry {
    pub name: String,
    /// Kökten göreli, `/` ile.
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    /// Bu bilgisayarda indirilmiyor.
    pub excluded: bool,
    /// Kendisi değil, üst klasörü dışarıda bırakıldığı için.
    pub inherited: bool,
    pub on_disk: bool,
}

/// Hariç tutma ekranındaki bir dosya ya da klasör.
#[derive(Debug, Clone, Serialize)]
pub struct BrowseEntry {
    pub name: String,
    /// Kökten göreli, `/` ile.
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub ignored: bool,
    pub rule: Option<String>,
    pub default_rule: bool,
}

/// Dosya aramasında bir sonuç.
#[derive(Debug, Clone, Serialize)]
pub struct FileHit {
    pub folder: Uuid,
    /// Kökten göreli, `/` ile.
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    /// Bu cihazda var mı (inenler seçiminde dışarıda bırakılmış olabilir).
    pub on_disk: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TeamFolderDto {
    pub id: Uuid,
    pub name: String,
    pub shared_by: String,
    pub joined: bool,
    /// Bu cihaz paylaştı (paylaşımı herkes için kapatabilir).
    pub mine: bool,
    /// Bu klasörü senkronlayan çevrim içi üyelerin adları.
    pub synced_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TeamDto {
    pub id: Uuid,
    pub name: String,
    pub members: Vec<MemberDto>,
    pub folders: Vec<TeamFolderDto>,
    /// Geçerli dosya kilitleri.
    pub locks: Vec<LockDto>,
    pub settings: team::TeamSettings,
    /// Bu cihazın rolü ve yapabildikleri.
    pub my_role: team::Role,
    pub can_manage: bool,
    pub can_invite: bool,
    /// Rollerin izinleri (sahip değiştirir) ve bu cihazınkiler.
    pub perms: team::RolePerms,
    pub my_perms: team::Perms,
}

#[derive(Debug, Clone, Serialize)]
pub struct LockDto {
    pub folder: Uuid,
    pub path: String,
    /// Kilitleyenin kimliği (onaltılık) ve adı.
    pub owner: String,
    pub owner_name: String,
    pub at: i64,
    pub mine: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatDto {
    pub id: String,
    pub from: String,
    pub name: String,
    pub mine: bool,
    pub at: i64,
    pub text: String,
    pub attachment: Option<team::Attachment>,
    /// Mesaj beni (`@adım`) ya da herkesi (`@herkes`) anıyor.
    pub mentions_me: bool,
    /// Yanıtladığı mesajın kısa özeti (yanıt değilse yok).
    pub reply: Option<ReplyDto>,
    /// Son düzenleme zamanı (Unix sn); düzenlenmediyse yok.
    pub edited_at: Option<i64>,
    /// Silindi: yazı ve ek boş gelir.
    pub deleted: bool,
    pub reactions: Vec<ReactionDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReplyDto {
    pub id: String,
    /// Yanıtlanan mesajı yazan (bulunamadıysa boş).
    pub name: String,
    /// İlk 140 karakter; ekli mesajda yazı yoksa ekin adı.
    pub text: String,
    /// Yanıtlanan mesaj silinmiş ya da henüz gelmemiş.
    pub missing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReactionDto {
    pub emoji: String,
    pub count: usize,
    /// Ben de bu emojiyle tepki verdim.
    pub mine: bool,
    /// Tepki verenlerin adları (üstüne gelince gösterilir).
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Invite {
    pub ticket: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum EngineEvent {
    State { folder: Uuid, state: FolderState },
    LargeFile { folder: Uuid, path: PathBuf },
    /// Senkron sırasında aktarım ilerlemesi.
    Progress { folder: Uuid, transfer: crate::protocol::Transfer },
    /// Bu dosyalar şu an karşıya gönderiliyor (en fazla 50 yol; `more` kalanların sayısı).
    Uploading { folder: Uuid, paths: Vec<String>, more: usize },
    /// Bir senkron bitti: gönderilen ve gelen dosyalar (her biri en fazla 50 yol; `*_more` kalanlar).
    Delivered { folder: Uuid, sent: Vec<String>, sent_more: usize, received: Vec<String>, received_more: usize },
    /// Saklama sınırıyla eski sürüm içerikleri silindi.
    Pruned { folder: Uuid, removed: usize, freed_bytes: u64 },
    /// Okunamadığı için atlanan dosyalar (boş liste: artık atlanan yok). Bir süre sonra yeniden denenir.
    Skipped { folder: Uuid, files: Vec<crate::store::Skipped> },
    NoisyFile { folder: Uuid, path: PathBuf },
    PeerOnline { online: bool },
    /// Takım üyeleri, adı ya da paylaşılan klasörler değişti, ya da bir üyenin durumu değişti.
    TeamChanged,
    Chat(ChatDto),
    /// Var olan mesajlar düzenlendi, silindi ya da tepki aldı; arayüz sohbeti yeniden yüklesin.
    ChatChanged,
    InviteAccepted { name: String },
    InviteClosed { reason: String },
    /// Eski sürümle eşleşmiş cihaz bu bilgisayarda olmayan bir klasörü paylaşmak istiyor.
    FolderOffered { folder: Uuid, name: String },
    /// Senkron duraklatıldı ya da sürdürüldü (`paused` false ise sürüyor).
    PauseChanged { paused: bool, until: Option<i64> },
    /// Ağ beklemesi (mobil veride Wi-Fi beklemek) açıldı ya da kapandı.
    NetHold { on: bool },
    /// Bu cihazda dosya değiştirme izni yok: yapılan değişiklikler geri alındı, değişikliğin yanına kopya
    /// olarak kaydedildi (`copies`: klasörden göreli yeni dosya adları).
    ReadOnlyReverted { folder: Uuid, paths: Vec<String>, copies: Vec<String> },
    Error { message: String },
}

struct FState {
    cfg: FolderConfig,
    /// Kilit bekleyen gelen oturumların sahipleri (aynı anda karşılıklı bağlanınca bkz. accept_loop).
    in_waiting: HashSet<[u8; 32]>,
    debounce: Debouncer,
    pending: HashSet<PathBuf>,
    /// Commit'lenmiş ama henüz gönderilmemiş değişen yollar (üyelere "üzerinde çalışıyor" olarak gösterilir).
    unsynced: HashSet<PathBuf>,
    counts: HashMap<PathBuf, (u32, Instant)>,
    noisy_reported: HashSet<PathBuf>,
    conflict: Option<(Oid, Vec<Conflict>)>,
    dirty: bool,
    manual: bool,
    /// Elle modda "Senkronla"ya basıldıktan sonra kısa bir süre karşıdan gelen oturumlar da kabul edilir
    /// (iki taraf da elle moddaysa ikisi de basınca senkron olabilsin).
    manual_window: Option<Instant>,
    /// Son kayıtta okunamayan dosyalar (arayüze aynı liste tekrar tekrar bildirilmesin).
    skipped: Vec<crate::store::Skipped>,
    retry_at: Option<Instant>,
    last_attempt: Option<Instant>,
    last_activity: Instant,
    last_maintenance: Instant,
    /// Bu klasöre en son uygulanan saklama sınırı.
    applied_keep: Option<u32>,
    seen_gen: u64,
    backoff: Duration,
    aborts_in_row: u32,
    rescan: bool,
}

struct Folder {
    id: Uuid,
    root: PathBuf,
    name: String,
    /// Takım alanı: uygulama yazar, izleyici yok, çakışmalar kendiliğinden ve kayıpsız çözülür.
    internal: bool,
    store: AsyncMutex<Store>,
    ign: Mutex<IgnoreMatcher>,
    sw: SelfWrites,
    st: Mutex<FState>,
    wake: Notify,
    alive: AtomicBool,
    _watcher: Mutex<Option<FolderWatcher>>,
}

#[derive(Default, Clone)]
struct PeerState {
    online: Option<bool>,
    voice: bool,
    name: Option<String>,
    folders: Vec<Uuid>,
    working: Vec<(Uuid, Vec<String>)>,
}

struct Inner {
    data_dir: PathBuf,
    settings: Mutex<Settings>,
    net: Net,
    events: mpsc::Sender<EngineEvent>,
    folders: Mutex<HashMap<Uuid, Arc<Folder>>>,
    team: Mutex<Option<Arc<Folder>>>,
    invite: Mutex<Option<tokio::task::JoinHandle<()>>>,
    peers: Mutex<HashMap<[u8; 32], PeerState>>,
    any_online: Mutex<Option<bool>>,
    chat_seen: Mutex<HashSet<String>>,
    /// Görülen sohbet işlemi sayısı (düzenleme/silme/tepki); artınca `ChatChanged`.
    chat_ops_seen: std::sync::atomic::AtomicUsize,
    /// Saklama ayarı değişti: klasörler bir sonraki fırsatta budansın.
    prune_due: std::sync::atomic::AtomicU64,
    /// Motor kapatıldı (ekip değiştirme): döngüler biter, olay gönderilmez.
    closed: AtomicBool,
    /// Başkalarının kilidi yüzünden bu bilgisayarda salt okunur yaptığımız dosyalar (klasör → yollar).
    /// Diske kaydedilir: kilit uygulama kapalıyken açılırsa bir sonraki açılışta yazılabilir yapılır.
    ro_applied: Mutex<HashMap<Uuid, HashSet<String>>>,
    presence_wake: Notify,
    voice: Voice,
    /// Birlikte düzenleme oturumları.
    coedit: Arc<crate::coedit::CoEdit>,
    /// Tek seferlik dosya bağlantıları.
    links: Arc<crate::link::Links>,
    /// Senkron duraklatma: 0 = sürüyor, `i64::MAX` = elle sürdürülene kadar, diğerleri bitiş (Unix saniye).
    pause_until: std::sync::atomic::AtomicI64,
    /// Her duraklatma değişikliğinde artar; eski zamanlayıcı yeni duraklatmayı bitirmesin.
    pause_gen: std::sync::atomic::AtomicU64,
    /// Ağ beklemesi: telefon mobil veride ve sadece Wi-Fi'da senkron isteniyor. Kaydedilmez, uygulama her
    /// açılışta ağa bakıp kendisi söyler. Kullanıcının duraklatmasından ayrı tutuluyor ki biri ötekini bozmasın.
    net_hold: AtomicBool,
    /// Bu cihazın dosya değiştirme izni son bakışta yoktu (salt okunur yapılan dosyalar buna göre).
    ro_self: AtomicBool,
}

/// Ses kanalı durumu. Sadece kanaldayken bağlantı ve iş var; boşta hiçbir şey çalışmaz.
#[derive(Default)]
struct Voice {
    active: AtomicBool,
    conns: Mutex<HashMap<[u8; 32], Connection>>,
    /// Bağlantının kurulduğu an: üyenin "kanaldayım" bilgisi bağlantıdan sonra gelirse hemen kapatılmasın.
    since: Mutex<HashMap<[u8; 32], Instant>>,
    /// Üyeyi kanalda ama bağlantısız gördüğümüz ilk an (karşı taraf bağlanamazsa biz deneriz).
    waiting: Mutex<HashMap<[u8; 32], Instant>>,
    tx: Mutex<Option<mpsc::Sender<VoiceFrame>>>,
    seq: std::sync::atomic::AtomicU16,
    /// Bağlantıları yeniden düzenleme isteği (katılma/ayrılma, üye durumu değişti).
    wake: Notify,
    /// Teşhis: üye başına gönderilen/alınan paket ve son hata.
    stats: Mutex<HashMap<[u8; 32], VoicePeerStats>>,
    /// Ekran paylaşımı (ses bağlantıları üzerinden).
    screen: Arc<ScreenHub>,
}

/// Ses bağlantısı teşhisi (arayüzdeki "Bağlantı tanısı").
#[derive(Debug, Clone, Default, Serialize)]
pub struct VoicePeerStats {
    pub id: String,
    pub connected: bool,
    pub sent: u64,
    pub received: u64,
    pub send_errors: u64,
    pub last_error: Option<String>,
    /// Bağlantının izin verdiği en büyük ses paketi (yoksa karşı taraf paket kabul etmiyor).
    pub max_datagram: Option<usize>,
    pub connects: u64,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

fn now_millis() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Saklama sınırının en düşük değeri (birleştirme için yakın geçmiş gerekir).
pub const MIN_KEEP_VERSIONS: u32 = 3;
const LOCKS_APPLIED: &str = "locks-applied.json";

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn dir_is_empty(p: &Path) -> bool {
    std::fs::read_dir(p).map(|mut r| r.next().is_none()).unwrap_or(true)
}

/// Eski 2 kişilik kurulumdan geçişte iki tarafın da aynı takım kimliğini bulması için.
fn legacy_team_id(a: &[u8; 32], b: &[u8; 32]) -> Uuid {
    let (x, y) = if a < b { (a, b) } else { (b, a) };
    let mut h = blake3::Hasher::new();
    h.update(b"otonomsync-legacy-team");
    h.update(x);
    h.update(y);
    let mut id = [0u8; 16];
    id.copy_from_slice(&h.finalize().as_bytes()[..16]);
    uuid::Builder::from_random_bytes(id).into_uuid()
}

/// Veri kaybetmeyen otomatik çözüm (takım alanı için): metinde ikisi de, diğerlerinde değişen/ikisi.
fn lossless_resolution(conflicts: &[Conflict]) -> Vec<(PathBuf, Resolution)> {
    conflicts
        .iter()
        .map(|c| {
            let r = match &c.kind {
                ConflictKind::Text => Resolution::Text(c.hunks.iter().map(|h| (h.id, HunkChoice::Both)).collect()),
                ConflictKind::Binary => Resolution::KeepBoth,
                ConflictKind::DeleteModify { deleted_by_us } => {
                    if *deleted_by_us {
                        Resolution::KeepTheirs
                    } else {
                        Resolution::KeepOurs
                    }
                }
            };
            (c.path.clone(), r)
        })
        .collect()
}

impl Inner {
    fn emit(&self, e: EngineEvent) {
        if matches!(e, EngineEvent::TeamChanged) {
            // Ekip ayarları (saklama sınırı) değişmiş olabilir: klasörler bir dahaki turda yeniden baksın.
            self.prune_due.fetch_add(1, Ordering::SeqCst);
        }
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let _ = self.events.try_send(e);
    }

    fn set_state(&self, f: &Folder, state: FolderState) {
        if !f.internal {
            self.emit(EngineEvent::State { folder: f.id, state });
        }
    }

    /// Senkron şu an duraklatılmış mı (süresi dolmuşsa değil). Ağ beklemesi de duraklatma sayılır.
    fn paused(&self) -> bool {
        self.user_paused() || self.net_hold.load(Ordering::SeqCst)
    }

    /// Kullanıcının kendi duraklatması (ağ beklemesi hariç).
    fn user_paused(&self) -> bool {
        let until = self.pause_until.load(Ordering::SeqCst);
        until != 0 && now_secs() < until
    }

    /// Bu klasörde otomatik senkron şu an çalışıyor mu: klasör ayarı açık ve duraklatma yok.
    /// Ekip alanı (sohbet, üyeler) duraklatmadan etkilenmez.
    fn auto_on(&self, f: &Folder, st: &FState) -> bool {
        st.cfg.auto_sync && (f.internal || !self.paused())
    }

    /// Duraklatma bitişi arayüz için (`None` = elle sürdürülene kadar).
    fn pause_info(&self) -> Option<Option<i64>> {
        if !self.user_paused() {
            return None;
        }
        let until = self.pause_until.load(Ordering::SeqCst);
        Some((until != i64::MAX).then_some(until))
    }

    /// Otomatik senkron çalışmıyorken gösterilecek durum: duraklatıldıysa "duraklatıldı", değilse "elle".
    fn idle_state(&self, f: &Folder, pending: bool) -> FolderState {
        match self.pause_info() {
            Some(until) if !f.internal => FolderState::Paused { until, pending },
            _ if !f.internal && self.net_hold.load(Ordering::SeqCst) => FolderState::WaitingWifi { pending },
            _ => FolderState::Manual { pending },
        }
    }

    fn author(&self) -> String {
        self.settings.lock().unwrap().device_name.clone()
    }

    fn me(&self) -> [u8; 32] {
        self.net.node_id()
    }

    fn save_settings(&self) -> Result<()> {
        self.settings.lock().unwrap().save(&self.data_dir)
    }

    fn folder(&self, id: Uuid) -> Result<Arc<Folder>> {
        self.folders.lock().unwrap().get(&id).cloned().ok_or_else(|| anyhow::anyhow!("klasör bulunamadı"))
    }

    fn team_folder(&self) -> Option<Arc<Folder>> {
        self.team.lock().unwrap().clone()
    }

    /// Dosya kilitlerini diske yansıtır: başkasının kilitlediği dosyalar salt okunur, kilidi kalkanlar yazılabilir.
    fn apply_locks(&self) {
        let me = self.me();
        let locks = self.team_view().map(|v| v.locks).unwrap_or_default();
        let folders: Vec<(Uuid, PathBuf)> = self.folders.lock().unwrap().iter().map(|(id, f)| (*id, f.root.clone())).collect();
        let mut applied = self.ro_applied.lock().unwrap();
        let mut changed = false;
        for (id, root) in folders {
            let want: HashSet<String> = locks.iter().filter(|l| l.folder == id && l.owner != me).map(|l| l.path.clone()).collect();
            let had = applied.remove(&id).unwrap_or_default();
            for p in want.iter() {
                set_readonly(&root, p, true);
            }
            for p in had.difference(&want) {
                set_readonly(&root, p, false);
            }
            changed |= had != want;
            if !want.is_empty() {
                applied.insert(id, want);
            }
        }
        if changed {
            if let Ok(b) = serde_json::to_vec(&*applied) {
                let _ = std::fs::write(self.data_dir.join(LOCKS_APPLIED), b);
            }
        }
    }

    fn team_view(&self) -> Option<team::TeamView> {
        self.team_folder().map(|t| team::read_view(&t.root))
    }

    /// Senkron için: değiştirme izni olmayan üyeler ve bu cihazın kendisi değiştirebiliyor mu.
    fn edit_rights(&self) -> (HashSet<[u8; 32]>, bool) {
        match self.team_view() {
            Some(v) => (v.readonly_members(), !v.can_edit(&self.me())),
            None => (HashSet::new(), false),
        }
    }

    /// Bu cihaz klasörlerdeki dosyaları değiştirebiliyor mu (ekip yoksa evet).
    fn can_edit_me(&self) -> bool {
        self.team_view().is_none_or(|v| v.can_edit(&self.me()))
    }

    /// İzleyici gibi değiştirme izni olmayan cihazda klasörlerdeki bütün dosyaları salt okunur yapar; izin
    /// gelince geri açar (başkasının kilitlediği dosyalar hariç, onları kilit ayarı yönetiyor).
    /// `only`: sadece bu klasör (senkron sonrası yeni gelen dosyalar için). `None`: durum değiştiyse hepsi.
    fn apply_view_only(&self, only: Option<Uuid>) {
        let view = self.team_view();
        let me = self.me();
        if let Some(v) = &view {
            self.coedit.set_readonly(v.readonly_members());
        }
        let ro = view.as_ref().is_some_and(|v| !v.can_edit(&me));
        let was = self.ro_self.swap(ro, Ordering::SeqCst);
        let folders: Vec<(Uuid, PathBuf)> = self
            .folders
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, _)| match only {
                Some(o) => **id == o && ro,
                None => ro != was,
            })
            .map(|(id, f)| (*id, f.root.clone()))
            .collect();
        if folders.is_empty() {
            return;
        }
        let locked = self.ro_applied.lock().unwrap().clone();
        for (id, root) in folders {
            let keep = locked.get(&id).cloned().unwrap_or_default();
            set_readonly_tree(&root, &root, ro, &keep);
        }
    }

    /// İzinli cihazları takım listesinden (ve takım listesi gelene kadar davet edenden) yeniden kurar.
    fn refresh_peers(&self) {
        let me = self.me();
        let view = self.team_view();
        let bootstrap = self.settings.lock().unwrap().peer.clone();
        let mut list: Vec<PeerInfo> = Vec::new();
        if let Some(v) = &view {
            for m in &v.members {
                if m.node != me {
                    list.push(PeerInfo { node_id: m.node, name: m.name.clone() });
                }
            }
        }
        if let Some(b) = bootstrap {
            let removed = view.as_ref().is_some_and(|v| v.removed.contains(&b.node_id));
            if !removed && !list.iter().any(|p| p.node_id == b.node_id) {
                list.push(b);
            }
        }
        self.net.set_peers(list);
    }

    fn all_folders(&self) -> Vec<Arc<Folder>> {
        let mut v: Vec<_> = self.folders.lock().unwrap().values().cloned().collect();
        if let Some(t) = self.team_folder() {
            v.push(t);
        }
        v
    }

    /// Bu cihazın durumu: katıldığı klasörler ve gönderilmemiş değişiklikleri.
    fn my_presence(&self) -> Msg {
        let mut folders = Vec::new();
        let mut working = Vec::new();
        for f in self.folders.lock().unwrap().values() {
            folders.push(f.id);
            let st = f.st.lock().unwrap();
            let mut paths: Vec<String> = st
                .pending
                .iter()
                .chain(st.unsynced.iter())
                .map(|p| crate::store::git_path(p))
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            paths.sort();
            paths.truncate(WORKING_LIMIT);
            if !paths.is_empty() {
                working.push((f.id, paths));
            }
        }
        if let Some(t) = self.team_folder() {
            folders.push(t.id);
        }
        Msg::Presence {
            name: self.author(),
            folders,
            working,
            addrs: self.net.known_addrs(),
            voice: self.voice.active.load(Ordering::SeqCst),
        }
    }

    fn apply_presence(&self, peer: [u8; 32], msg: Msg) {
        if let Msg::Presence { name, folders, working, addrs, voice } = msg {
            self.net.learn_addrs(&addrs);
            let newly: Vec<Uuid> = {
                let mut g = self.peers.lock().unwrap();
                let e = g.entry(peer).or_default();
                e.voice = voice;
                let newly = folders.iter().filter(|f| !e.folders.contains(f)).copied().collect();
                // Çevrim içi durumu burada değil, `set_peer_online`da değişir (yoksa "yeni geldi" tetiği kaybolur).
                e.name = Some(crate::net::sanitize_name(&name));
                e.folders = folders;
                e.working =
                    working.into_iter().take(64).map(|(f, p)| (f, p.into_iter().take(WORKING_LIMIT).collect())).collect();
                newly
            };
            if self.voice.active.load(Ordering::SeqCst) {
                self.voice.wake.notify_one();
            }
            // Üye bizdeki bir klasöre yeni katıldıysa hemen senkronla.
            let local: Vec<Arc<Folder>> =
                self.folders.lock().unwrap().values().filter(|f| newly.contains(&f.id)).cloned().collect();
            for f in local {
                let mut st = f.st.lock().unwrap();
                if self.auto_on(&f, &st) {
                    st.manual = true;
                    drop(st);
                    f.wake.notify_one();
                }
            }
        }
        self.emit(EngineEvent::TeamChanged);
    }

    /// Bir üyenin çevrim içi durumunu günceller; yeni çevrim içi olduysa `true`.
    fn set_peer_online(&self, peer: [u8; 32], online: bool) -> bool {
        let (came, changed) = {
            let mut g = self.peers.lock().unwrap();
            let e = g.entry(peer).or_default();
            let came = online && e.online != Some(true);
            let changed = e.online != Some(online);
            e.online = Some(online);
            if !online {
                if e.voice {
                    self.voice.wake.notify_one();
                }
                e.voice = false;
                e.working.clear();
                // Geri gelince durum yeniden öğrenilir; eski klasör listesi "yeni katıldı" tetiğini bastırmasın.
                e.folders.clear();
            }
            (came, changed)
        };
        if changed {
            self.emit(EngineEvent::TeamChanged);
        }
        let any = self.peers.lock().unwrap().values().any(|p| p.online == Some(true));
        let mut a = self.any_online.lock().unwrap();
        if *a != Some(any) {
            *a = Some(any);
            self.emit(EngineEvent::PeerOnline { online: any });
        }
        came
    }

    /// Bir üye yeniden çevrim içi oldu: otomatik senkronlu tüm klasörler onunla senkronlansın
    /// (çevrim dışıyken kaçırdıklarını alsın, bizde bekleyenler gitsin).
    fn on_came_online(&self) {
        for f in self.all_folders() {
            let mut st = f.st.lock().unwrap();
            if self.auto_on(&f, &st) {
                st.manual = true;
                drop(st);
                f.wake.notify_one();
            }
        }
    }

    /// Bu klasör için senkronlanacak üyeler: çevrim dışı olduğu bilinmeyen ve klasöre katıldığı bilinen (ya da henüz bilinmeyen).
    fn targets(&self, f: &Folder) -> Vec<[u8; 32]> {
        let g = self.peers.lock().unwrap();
        self.net
            .peers()
            .into_iter()
            .map(|p| p.node_id)
            .filter(|id| match g.get(id) {
                None => true,
                Some(s) => {
                    s.online != Some(false) && (s.name.is_none() || f.internal || s.folders.contains(&f.id))
                }
            })
            .collect()
    }
}

impl Engine {
    pub async fn start(data_dir: PathBuf, mode: NetMode) -> Result<(Engine, mpsc::Receiver<EngineEvent>)> {
        crate::alloc::tune();
        std::fs::create_dir_all(&data_dir)?;
        let settings = Settings::load_or_create(&data_dir)?;
        let net = Net::start(settings.secret_key, mode).await?;
        net.set_speed_limits(settings.up_limit_kbps, settings.down_limit_kbps);
        let (tx, rx) = mpsc::channel(1024);
        let folders_cfg = settings.folders.clone();
        let ro_applied = std::fs::read(data_dir.join(LOCKS_APPLIED)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let coedit = crate::coedit::CoEdit::new(net.clone());
        let links = crate::link::Links::new(net.clone(), &data_dir);
        let inner = Arc::new(Inner {
            data_dir,
            settings: Mutex::new(settings),
            net,
            events: tx,
            folders: Mutex::new(HashMap::new()),
            team: Mutex::new(None),
            invite: Mutex::new(None),
            peers: Mutex::new(HashMap::new()),
            any_online: Mutex::new(None),
            chat_seen: Mutex::new(HashSet::new()),
            chat_ops_seen: std::sync::atomic::AtomicUsize::new(0),
            prune_due: std::sync::atomic::AtomicU64::new(0),
            closed: AtomicBool::new(false),
            ro_applied: Mutex::new(ro_applied),
            presence_wake: Notify::new(),
            voice: Voice::default(),
            coedit,
            links,
            pause_until: std::sync::atomic::AtomicI64::new(0),
            pause_gen: std::sync::atomic::AtomicU64::new(0),
            net_hold: AtomicBool::new(false),
            ro_self: AtomicBool::new(false),
        });
        inner.voice.screen.set_runtime(tokio::runtime::Handle::current());
        inner.voice.screen.set_trusted(trusted_set(&inner.settings.lock().unwrap().control_trusted));
        let engine = Engine { inner: inner.clone() };
        engine.migrate_legacy()?;
        // Uygulama kapanmadan önce duraklatıldıysa ve süresi dolmadıysa duraklatma sürer.
        let saved = inner.settings.lock().unwrap().paused_until;
        match saved {
            Some(until) if until > now_secs() => {
                inner.pause_until.store(until, Ordering::SeqCst);
                spawn_pause_timer(&inner);
            }
            Some(_) => {
                inner.settings.lock().unwrap().paused_until = None;
                let _ = inner.save_settings();
            }
            None => {}
        }
        let team_cfg = inner.settings.lock().unwrap().team.clone();
        if let Some(t) = team_cfg {
            engine.open_team(t.id)?;
        }
        inner.refresh_peers();
        engine.retire_orphan_repos();
        for cfg in folders_cfg {
            if let Err(e) = engine.open_folder(cfg.clone(), true).await {
                inner.emit(EngineEvent::Error { message: format!("{} açılamadı: {e}", cfg.path.display()) });
            }
        }
        // Uygulama kapalıyken açılan/alınan kilitler diske yansısın.
        inner.apply_locks();
        // Bu cihaz izleyiciyse dosyalar salt okunur olsun (ilk bakışta durum "değişti" sayılır).
        inner.ro_self.store(false, Ordering::SeqCst);
        inner.apply_view_only(None);
        tokio::spawn(accept_loop(inner.clone()));
        tokio::spawn(voice_accept_loop(inner.clone()));
        inner.coedit.spawn_accept();
        inner.coedit.spawn_watch();
        inner.links.spawn_accept();
        tokio::spawn(wake_watch(Arc::downgrade(&inner)));
        tokio::spawn(presence_loop(inner));
        crate::remote::spawn_server(engine.clone());
        Ok((engine, rx))
    }

    /// Eski 2 kişilik kurulum: aynı takım kimliğiyle takım alanı açılır, eşleşilen cihaz güvenilir kalır.
    fn migrate_legacy(&self) -> Result<()> {
        let me = self.inner.net.node_id();
        let mut s = self.inner.settings.lock().unwrap();
        if s.team.is_none() {
            if let Some(p) = &s.peer {
                s.team = Some(TeamConfig { id: legacy_team_id(&me, &p.node_id) });
                s.save(&self.inner.data_dir)?;
            }
        }
        Ok(())
    }

    fn team_root(&self, id: Uuid) -> PathBuf {
        self.inner.data_dir.join("team").join(id.to_string())
    }

    /// Takım alanını açar.
    fn open_team(&self, id: Uuid) -> Result<()> {
        anyhow::ensure!(!self.inner.closed.load(Ordering::SeqCst), "motor kapalı");
        let root = self.team_root(id);
        std::fs::create_dir_all(&root)?;
        let git_dir = self.inner.data_dir.join("repos").join(format!("{id}.git"));
        let mut store = Store::open_or_init(&git_dir, &root)?;
        let ign = IgnoreMatcher::internal(&root);
        store.commit_full_scan(&ign, &self.inner.author())?;
        let cfg = FolderConfig { id, path: root.clone(), debounce_secs: 1, max_wait_secs: 5, auto_sync: true, local_exclude: vec![] };
        let f = Arc::new(new_folder(cfg, store, ign, true, "takım".into()));
        *self.inner.team.lock().unwrap() = Some(f.clone());
        // Mevcut sohbetler bildirim olarak tekrar gösterilmesin.
        let seen: HashSet<String> = team::read_chat_raw(&root).into_iter().map(|m| m.id).collect();
        *self.inner.chat_seen.lock().unwrap() = seen;
        self.inner.chat_ops_seen.store(team::read_chat_ops(&root).len(), Ordering::SeqCst);
        tokio::spawn(folder_loop(self.inner.clone(), f));
        Ok(())
    }

    /// Takım alanına yazılan dosyaları commit'leyip üyelere gönderir.
    async fn team_commit(&self, paths: Vec<PathBuf>) -> Result<()> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        {
            let mut store = t.store.lock().await;
            let ign = t.ign.lock().unwrap();
            store.commit_written(&paths, &ign, &self.inner.author())?;
        }
        {
            let mut st = t.st.lock().unwrap();
            st.dirty = true;
            st.manual = true;
        }
        t.wake.notify_one();
        self.inner.refresh_peers();
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    fn ensure_self_member(&self, root: &Path) -> Result<Option<PathBuf>> {
        let me = self.inner.me();
        if team::read_view(root).member(&me).is_some() {
            return Ok(None);
        }
        Ok(Some(team::write_member(
            root,
            &Member { node: me, name: self.inner.author(), invited_by: None, joined_at: now_secs() },
        )?))
    }

    /// Uygulama arka plandan döndü ya da ağ değişti: bağlantıları tazele, üyelere hemen haber ver ve
    /// otomatik senkronlu klasörlerde kaçırılanı al.
    pub async fn resume(&self) {
        self.inner.net.network_changed().await;
        // Durum turu yeni döndüyse 5 sn beklemesin: telefon öne gelince üyeler onu hemen çevrim içi görsün.
        announce_now(&self.inner);
        self.inner.presence_wake.notify_one();
        self.inner.on_came_online();
    }

    pub fn node_id(&self) -> [u8; 32] {
        self.inner.net.node_id()
    }

    /// Bu cihazın ve bildiği üyelerin ağ adresleri. Gerçek kullanımda adresleri ağ kendisi buluyor;
    /// bunu yalnızca adres bulmanın kapalı olduğu testlerde "ağ buldu" yerine kullanıyoruz.
    #[doc(hidden)]
    pub fn known_addrs(&self) -> Vec<Vec<u8>> {
        self.inner.net.known_addrs()
    }

    /// Üyelerin adreslerini öğretir (sadece takımdaki cihazlar için geçerli). Bkz. `known_addrs`.
    #[doc(hidden)]
    pub fn learn_addrs(&self, addrs: &[Vec<u8>]) {
        self.inner.net.learn_addrs(addrs)
    }

    /// Cihazın ekipte görünen adı. Sadece ekibe katılmadan önce (telefonda ilk açılışta) değiştirilir.
    pub fn set_device_name(&self, name: &str) -> Result<()> {
        let name = name.trim();
        anyhow::ensure!(!name.is_empty() && name.chars().count() <= 60, "ad 1–60 karakter olmalı");
        anyhow::ensure!(self.team().is_none(), "ekipteyken ad buradan değişmez");
        self.inner.settings.lock().unwrap().device_name = name.to_string();
        self.inner.save_settings()
    }

    pub fn settings(&self) -> Settings {
        self.inner.settings.lock().unwrap().clone()
    }

    async fn open_folder(&self, cfg: FolderConfig, dirty: bool) -> Result<Uuid> {
        // Kapanırken süren bir komut kapanmış motora yeni döngü başlatmasın.
        anyhow::ensure!(!self.inner.closed.load(Ordering::SeqCst), "motor kapalı");
        let id = cfg.id;
        let git_dir = self.inner.data_dir.join("repos").join(format!("{id}.git"));
        let mut store = Store::open_or_init(&git_dir, &cfg.path)?;
        let mut ign = IgnoreMatcher::new(&cfg.path)?;
        let local: Vec<String> = cfg.local_exclude.iter().map(|e| e.path.clone()).collect();
        ign.set_local(local.clone());
        store.set_local_exclude(local);
        let committed = store.commit_full_scan(&ign, &self.inner.author())?.is_some();
        // Açılış taramasında atlananlar (hâlâ kopyalanan büyük dosya, başka programın kilitlediği dosya):
        // eskiden bunlar yeniden denenmiyordu, klasörde başka bir şey değişene kadar hiç gönderilmiyordu.
        let skipped = store.skipped();
        let name = cfg.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "klasör".into());
        let f = Arc::new(new_folder(cfg.clone(), store, ign, false, name));
        f.st.lock().unwrap().dirty = dirty || committed;
        let (wtx, wrx) = mpsc::unbounded_channel();
        *f._watcher.lock().unwrap() = Some(watch(&cfg.path, wtx)?);
        anyhow::ensure!(!self.inner.closed.load(Ordering::SeqCst), "motor kapalı");
        self.inner.folders.lock().unwrap().insert(id, f.clone());
        tokio::spawn(watch_loop(self.inner.clone(), f.clone(), wrx));
        tokio::spawn(folder_loop(self.inner.clone(), f.clone()));
        report_skipped(&self.inner, &f, skipped, true);
        let auto = self.inner.auto_on(&f, &f.st.lock().unwrap());
        self.inner.set_state(&f, if auto { FolderState::Idle } else { self.inner.idle_state(&f, false) });
        Ok(id)
    }

    /// `as_source`: bu bilgisayar klasörün kaynağı (takıma paylaşılır). Değilse klasör boş olmalı ve `id` takımdaki kimliktir.
    pub async fn add_folder(&self, path: PathBuf, as_source: bool, id: Option<Uuid>) -> Result<Uuid> {
        self.add_folder_except(path, as_source, id, Vec::new()).await
    }

    /// `add_folder` gibi ama `exclude` yolları ilk senkrondan önce bu cihaz için dışarıda bırakılır (telefon:
    /// "sadece seçtiklerimi indir"). Yollar `set_local_exclude` biçiminde: klasörler `/` ile biter.
    pub async fn add_folder_except(&self, path: PathBuf, as_source: bool, id: Option<Uuid>, exclude: Vec<String>) -> Result<Uuid> {
        anyhow::ensure!(!self.inner.closed.load(Ordering::SeqCst), "ekip değiştiriliyor");
        let now = now_secs();
        let mut local: Vec<crate::config::LocalExclude> = Vec::new();
        for p in exclude {
            let dir = p.ends_with('/') || p.ends_with('\\');
            let clean = p.replace('\\', "/").trim_matches('/').to_string();
            if clean.is_empty() {
                continue;
            }
            crate::writer::validate_path(Path::new(&clean))?;
            let e = if dir { format!("{clean}/") } else { clean };
            if !local.iter().any(|l| l.path == e) {
                local.push(crate::config::LocalExclude { path: e, at: now });
            }
        }
        std::fs::create_dir_all(&path)?;
        if !as_source && !dir_is_empty(&path) {
            anyhow::bail!("klasör boş değil");
        }
        let mut cfg = FolderConfig::new(path.clone());
        if let Some(id) = id {
            cfg.id = id;
        }
        cfg.local_exclude = local;
        {
            let s = self.inner.settings.lock().unwrap();
            if s.folders.iter().any(|f| f.id == cfg.id) {
                anyhow::bail!("bu klasör zaten ekli");
            }
            if s.folders.iter().any(|f| crate::profiles::same_path(&f.path, &path)) {
                anyhow::bail!("bu klasör zaten senkronlanıyor");
            }
            // İç içe klasör: aynı dosyalar iki ayrı geçmişe girip iki kere gidiyordu, birinin silmesi
            // öbürünün "geri getirmesi" gibi döngülere ve çakışmalara yol açabiliyordu. Hiç izin vermiyoruz.
            let tam = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let yeni = tam(&path);
            if let Some(f) = s.folders.iter().find(|f| {
                let eski = tam(&f.path);
                yeni.starts_with(&eski) || eski.starts_with(&yeni)
            }) {
                let ad = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| f.path.display().to_string());
                anyhow::bail!("Bu klasör senkronlanan \"{ad}\" klasörünün içinde ya da onu içeriyor. İç içe klasörler senkronlanamaz.");
            }
        }
        if !as_source {
            // Aynı kimlikle eski bir depo kaldıysa yeniden kullanma: boş klasöre karşı "hepsini sil" üretir.
            self.retire_repo(cfg.id)?;
        }
        self.inner.settings.lock().unwrap().folders.push(cfg.clone());
        self.inner.save_settings()?;
        let id = self.open_folder(cfg, true).await?;
        if as_source {
            if let Some(t) = self.inner.team_folder() {
                if !team::read_view(&t.root).perms_of(&self.inner.me()).share {
                    // Ayarlardan geri al ki yarım kalmasın.
                    let _ = self.remove_folder(id).await;
                    anyhow::bail!("Bu ekipte klasör paylaşma iznin yok. Ekip sahibi rol izinlerinden açabilir.");
                }
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "klasör".into());
                let rel = team::write_folder(&t.root, &SharedFolder { id, name, shared_by: self.inner.me(), at: now_secs() })?;
                self.team_commit(vec![rel]).await?;
            }
        }
        if as_source {
            self.inner.presence_wake.notify_one();
        } else {
            // Paylaşılan klasöre katıldık: klasördeki üyeler bunu bir sonraki durum turunda (5 sn'ye kadar)
            // öğreniyordu, ilk dosyalar ancak o zaman geliyordu. Hemen haber verelim; öğrenen üye bize gönderir.
            announce_now(&self.inner);
        }
        self.trigger(id);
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
        // Önce listeden çıkar ve kaydet: aşağıda ne olursa olsun klasör kaldırılmış olur.
        self.inner.settings.lock().unwrap().folders.retain(|f| f.id != id);
        self.inner.save_settings()?;
        let f = self.inner.folders.lock().unwrap().remove(&id);
        self.inner.presence_wake.notify_one();
        let Some(f) = f else {
            let _ = self.retire_repo(id);
            return Ok(());
        };
        f.alive.store(false, Ordering::SeqCst);
        f._watcher.lock().unwrap().take();
        f.wake.notify_one();
        // Süren senkronu en fazla birkaç saniye bekle; bitmezse depo bir sonraki açılışta kenara alınır.
        if let Ok(guard) = tokio::time::timeout(Duration::from_secs(5), f.store.lock()).await {
            drop(guard);
            // Windows'ta depo dosyaları hâlâ açıksa taşınamaz; o zaman da bir sonraki açılışta kenara alınır.
            let _ = self.retire_repo(id);
        }
        Ok(())
    }

    /// Listede olmayan klasörlerin depolarını kenara alır (kaldırılırken taşınamamış olanlar).
    fn retire_orphan_repos(&self) {
        let keep: HashSet<Uuid> = {
            let s = self.inner.settings.lock().unwrap();
            s.folders.iter().map(|f| f.id).chain(s.team.as_ref().map(|t| t.id)).collect()
        };
        let Ok(rd) = std::fs::read_dir(self.inner.data_dir.join("repos")) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".git").and_then(|n| Uuid::parse_str(n).ok()) else { continue };
            if !keep.contains(&id) {
                let _ = self.retire_repo(id);
            }
        }
    }

    /// Paylaşımı herkes için kapatır: klasör ekip listesinden kalkar, yeni kimse katılamaz.
    /// Dosyalara ve zaten senkronlayanların kopyalarına dokunulmaz. Sadece paylaşan yapabilir.
    pub async fn unshare_folder(&self, id: Uuid) -> Result<()> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let view = team::read_view(&t.root);
        let f = view.folders.iter().find(|f| f.id == id).ok_or_else(|| anyhow::anyhow!("klasör ekip listesinde yok"))?;
        if f.shared_by != self.inner.me() && !view.can_manage(&self.inner.me()) {
            anyhow::bail!("paylaşımı sadece klasörü paylaşan ya da bir yönetici kapatabilir");
        }
        let rel = PathBuf::from(format!("folders/{id}.json"));
        std::fs::remove_file(t.root.join(&rel))?;
        self.team_commit(vec![rel]).await?;
        self.inner.presence_wake.notify_one();
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Ekipteki bir klasöre katılır. Seçilen klasör boşsa oraya, doluysa içinde klasörün adıyla
    /// yeni bir alt klasör açılıp oraya (mevcut dosyalara asla dokunulmaz). Katılınan yolu döner.
    pub async fn join_shared(&self, id: Uuid, parent: PathBuf) -> Result<PathBuf> {
        self.join_shared_except(id, parent, Vec::new()).await
    }

    /// `join_shared` gibi; `exclude` yolları bu cihaza hiç inmez (bkz. `add_folder_except`).
    pub async fn join_shared_except(&self, id: Uuid, parent: PathBuf, exclude: Vec<String>) -> Result<PathBuf> {
        let name = self
            .team()
            .and_then(|t| t.folders.into_iter().find(|f| f.id == id).map(|f| f.name))
            .unwrap_or_else(|| "klasor".into());
        let target = if !parent.exists() || dir_is_empty(&parent) {
            parent
        } else {
            let safe: String = name
                .chars()
                .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c })
                .collect();
            let safe = safe.trim().trim_end_matches('.').to_string();
            let t = parent.join(if safe.is_empty() { "klasor".into() } else { safe });
            if t.exists() && !dir_is_empty(&t) {
                anyhow::bail!("{} zaten var ve boş değil; başka bir yer seç", t.display());
            }
            t
        };
        self.add_folder_except(target.clone(), false, Some(id), exclude).await?;
        Ok(target)
    }

    /// İç tetik: senkron dener ama elle moddaki klasörü karşıdan gelen oturumlara açmaz.
    fn trigger(&self, id: Uuid) {
        if let Ok(f) = self.inner.folder(id) {
            f.st.lock().unwrap().manual = true;
            f.wake.notify_one();
        }
    }

    /// Kullanıcı "Senkronla"ya bastı.
    /// Motoru kapatır (ekip değiştirirken). Klasör döngüleri ve izleyiciler durur, süren senkron
    /// turunun bitmesi en fazla 10 sn beklenir, ağ uç noktası kapanır. Sonra aynı veri klasörü
    /// yeni bir motorla açılabilir.
    pub async fn shutdown(&self) {
        let inner = &self.inner;
        if inner.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if inner.voice.active.load(Ordering::SeqCst) {
            self.voice_leave().await;
        }
        // Birlikte düzenlenen dosyalar yazıcısı bizsek son haliyle diske yazılsın.
        inner.coedit.close_all().await;
        if let Some(h) = inner.invite.lock().unwrap().take() {
            h.abort();
        }
        let mut all: Vec<Arc<Folder>> = inner.folders.lock().unwrap().values().cloned().collect();
        if let Some(t) = inner.team.lock().unwrap().clone() {
            all.push(t);
        }
        for f in &all {
            f.alive.store(false, Ordering::SeqCst);
            f._watcher.lock().unwrap().take();
            f.wake.notify_one();
        }
        inner.presence_wake.notify_one();
        // Süren senkron depo kilidini tutar; bırakılmasını bekle.
        let _ = tokio::time::timeout(Duration::from_secs(10), async {
            for f in &all {
                drop(f.store.lock().await);
            }
        })
        .await;
        inner.net.shutdown().await;
        // Kapanış sırasında araya giren bir klasör açılışı da durdurulsun.
        for f in inner.folders.lock().unwrap().drain().map(|(_, f)| f) {
            f.alive.store(false, Ordering::SeqCst);
            f._watcher.lock().unwrap().take();
            f.wake.notify_one();
        }
        inner.team.lock().unwrap().take();
    }

    pub async fn sync_now(&self, id: Uuid) {
        if let Ok(f) = self.inner.folder(id) {
            let mut st = f.st.lock().unwrap();
            st.manual = true;
            st.manual_window = Some(Instant::now() + MANUAL_WINDOW);
            drop(st);
            f.wake.notify_one();
        }
    }

    /// Bütün klasörlerin senkronunu duraklatır. `secs` = 0 ise elle sürdürülene kadar.
    /// Duraklatmada dosyalar yine sürüm olarak kaydedilir, sadece ekiple gidip gelmez;
    /// "Senkronla" yine tek seferlik senkron yapar. Ekip sohbeti ve üyeler etkilenmez.
    /// Bitiş zamanı (Unix saniye, `None` = süresiz) döner.
    pub fn pause_sync(&self, secs: u64) -> Result<Option<i64>> {
        let until = if secs == 0 { i64::MAX } else { now_secs().saturating_add(secs.min(366 * 24 * 3600) as i64) };
        self.inner.pause_until.store(until, Ordering::SeqCst);
        self.inner.settings.lock().unwrap().paused_until = Some(until);
        self.inner.save_settings()?;
        spawn_pause_timer(&self.inner);
        let shown = (until != i64::MAX).then_some(until);
        for f in self.inner.all_folders() {
            if f.internal {
                continue;
            }
            let pending = {
                let mut st = f.st.lock().unwrap();
                // Sayaç işliyorsa durdurulmaz: değişiklik yine yerel sürüm olur; sadece gönderilmez.
                st.retry_at = None;
                st.dirty || !st.pending.is_empty()
            };
            self.inner.set_state(&f, FolderState::Paused { until: shown, pending });
        }
        self.inner.emit(EngineEvent::PauseChanged { paused: true, until: shown });
        Ok(shown)
    }

    /// Duraklatmayı bitirir; bekleyen değişiklikler hemen gönderilir.
    pub fn resume_sync(&self) -> Result<()> {
        resume_now(&self.inner)
    }

    /// Senkron hız sınırı, KB/sn (0 = sınırsız). Bütün klasörlerin toplamı için geçerli;
    /// o an süren aktarımlar da hemen yeni hıza geçer. Ayar kaydedilir, uygulama açılınca geri gelir.
    pub fn set_speed_limits(&self, up_kbps: u32, down_kbps: u32) -> Result<()> {
        // Saçma büyük değerleri kırpıyoruz (1 GB/sn üstü zaten sınırsız demek).
        let (up, down) = (up_kbps.min(1_048_576), down_kbps.min(1_048_576));
        self.inner.net.set_speed_limits(up, down);
        {
            let mut s = self.inner.settings.lock().unwrap();
            s.up_limit_kbps = up;
            s.down_limit_kbps = down;
        }
        self.inner.save_settings()
    }

    /// (yükleme, indirme) KB/sn; 0 = sınırsız.
    pub fn speed_limits(&self) -> (u32, u32) {
        self.inner.net.speed_limits()
    }

    /// Senkron duraklatılmışsa bitiş zamanı (`Some(None)` = süresiz), değilse `None`.
    pub fn pause_state(&self) -> Option<Option<i64>> {
        self.inner.pause_info()
    }

    pub async fn set_debounce(&self, id: Uuid, quiet_secs: u64, max_wait_secs: u64) -> Result<()> {
        let f = self.inner.folder(id)?;
        {
            let mut st = f.st.lock().unwrap();
            st.cfg.debounce_secs = quiet_secs;
            st.cfg.max_wait_secs = max_wait_secs;
            st.debounce = Debouncer::new(Duration::from_secs(quiet_secs), Duration::from_secs(max_wait_secs));
        }
        self.update_cfg(id, |c| {
            c.debounce_secs = quiet_secs;
            c.max_wait_secs = max_wait_secs;
        })
    }

    /// Otomatik senkronu açar/kapatır. Kapalıyken hiçbir şey kendiliğinden gitmez ya da gelmez.
    pub async fn set_auto_sync(&self, id: Uuid, on: bool) -> Result<()> {
        let f = self.inner.folder(id)?;
        let pending = {
            let mut st = f.st.lock().unwrap();
            st.cfg.auto_sync = on;
            if on && !self.inner.paused() {
                st.manual = true;
            }
            st.dirty || !st.pending.is_empty()
        };
        self.update_cfg(id, |c| c.auto_sync = on)?;
        if on {
            f.wake.notify_one();
        } else {
            self.inner.set_state(&f, FolderState::Manual { pending });
        }
        Ok(())
    }

    fn update_cfg(&self, id: Uuid, change: impl FnOnce(&mut FolderConfig)) -> Result<()> {
        let mut s = self.inner.settings.lock().unwrap();
        if let Some(c) = s.folders.iter_mut().find(|c| c.id == id) {
            change(c);
        }
        s.save(&self.inner.data_dir)
    }

    pub async fn history(&self, id: Uuid, limit: usize) -> Result<Vec<CommitInfo>> {
        self.history_since(id, limit, None).await
    }

    /// `since`ten (Unix saniye) eski commit'ler atlanır, farkları hesaplanmaz.
    pub async fn history_since(&self, id: Uuid, limit: usize, since: Option<i64>) -> Result<Vec<CommitInfo>> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        // Fark hesabı uzun sürebilir: ağ işlerinin döndüğü iş parçacığını tıkamasın.
        blocking(|| store.history_since(limit, since))
    }

    /// Klasörde silinmiş ve şu an olmayan dosyalar (en yeni silinen başta). Önce diskteki kaydedilmemiş
    /// değişiklikler sürüm olur ki az önce silinen dosya da listede olsun.
    pub async fn deleted_files(&self, id: Uuid) -> Result<Vec<crate::store::DeletedFile>> {
        let f = self.inner.folder(id)?;
        commit_pending(&self.inner, &f).await;
        let store = f.store.lock().await;
        blocking(|| store.deleted_files(5_000))
    }

    /// Bu cihazdaki bütün klasörlerde adı `q` içeren dosyalar (ekibin son hâline göre).
    pub async fn search_files(&self, q: &str, limit: usize) -> Vec<FileHit> {
        let q = q.trim();
        let mut out = Vec::new();
        if q.chars().count() < 2 {
            return out;
        }
        let folders: Vec<Arc<Folder>> = self.inner.folders.lock().unwrap().values().cloned().collect();
        for f in folders {
            if out.len() >= limit {
                break;
            }
            let store = f.store.lock().await;
            let root = f.root.clone();
            let left = limit - out.len();
            if let Ok(found) = blocking(|| store.find_by_name(q, left)) {
                for h in found {
                    let on_disk = root.join(&h.path).exists();
                    out.push(FileHit { folder: f.id, path: h.path, is_dir: h.is_dir, size: h.size, on_disk });
                }
            }
        }
        out
    }

    /// Tek dosyanın sürüm geçmişi (en yenisi başta).
    pub async fn file_history(&self, id: Uuid, path: &Path, limit: usize) -> Result<Vec<crate::store::FileVersion>> {
        let f = self.inner.folder(id)?;
        // Diskte henüz kaydedilmemiş bir değişiklik varsa önce o da bir sürüm olsun: ekranda görünen "şu anki"
        // hâl gerçekten diskteki hâl olsun.
        commit_pending(&self.inner, &f).await;
        let store = f.store.lock().await;
        let p = path.to_path_buf();
        blocking(|| store.file_history(&p, limit, 20_000))
    }

    /// Diskteki bir yolun hangi klasöre ait olduğunu ve klasöre göre yolunu bulur (Gezgin'den sağ tık için).
    pub fn locate(&self, abs: &Path) -> Option<(Uuid, String)> {
        let s = self.inner.settings.lock().unwrap();
        // Bileşen bileşen karşılaştır: Windows'ta büyük/küçük harf önemsiz, ayraç \\ ya da / olabilir.
        let parts = |p: &Path| -> Vec<String> { p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect() };
        let a = parts(abs);
        s.folders
            .iter()
            .filter_map(|c| {
                let root = parts(&c.path);
                if a.len() <= root.len() || !root.iter().zip(&a).all(|(x, y)| x.to_lowercase() == y.to_lowercase()) {
                    return None;
                }
                Some((c.id, root.len(), a[root.len()..].join("/")))
            })
            // İç içe klasörlerde en derindeki kazanır.
            .max_by_key(|(_, depth, _)| *depth)
            .map(|(id, _, rel)| (id, rel))
    }

    pub async fn file_at(&self, id: Uuid, commit: Oid, path: &Path) -> Result<Option<Vec<u8>>> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        store.file_at(commit, path)
    }

    /// Dosyanın bir commit'teki ve öncesindeki boyutu (fark göstermeden önce büyüklük kontrolü için).
    pub async fn file_sizes(&self, id: Uuid, commit: Oid, path: &Path) -> Result<(Option<u64>, Option<u64>)> {
        let f = self.inner.folder(id)?;
        let store = f.store.lock().await;
        let c = store.repo().find_commit(commit)?;
        let before = match c.parent_ids().next() {
            Some(p) => store.file_size_at(p, path)?,
            None => None,
        };
        Ok((before, store.file_size_at(commit, path)?))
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

    /// Klasördeki bir dizinin içeriği, her girdinin hariç tutulup tutulmadığıyla (hariç tutma ekranı için).
    pub fn browse(&self, id: Uuid, rel: &Path) -> Result<Vec<BrowseEntry>> {
        if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            anyhow::bail!("geçersiz yol");
        }
        let f = self.inner.folder(id)?;
        let ign = f.ign.lock().unwrap();
        let mut out = Vec::new();
        for e in std::fs::read_dir(f.root.join(rel))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(m) = e.metadata() else { continue };
            if !m.is_dir() && !m.is_file() {
                continue;
            }
            let path = rel.join(&name);
            let why = ign.why(&path, m.is_dir());
            out.push(BrowseEntry {
                path: crate::store::git_path(&path),
                name,
                is_dir: m.is_dir(),
                size: m.is_file().then(|| m.len()),
                ignored: why.is_some(),
                rule: why.as_ref().map(|w| w.rule.clone()),
                default_rule: why.is_some_and(|w| w.default),
            });
        }
        out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| crate::sira::dogal(&a.name, &b.name)));
        Ok(out)
    }

    /// Seçici senkron ağacı: ekibin son hâlindeki `dir` altındaki öğeler ve bu bilgisayarda inip inmedikleri.
    pub async fn selective_tree(&self, id: Uuid, dir: &str) -> Result<Vec<SelectEntry>> {
        let dir = dir.replace('\\', "/").trim_matches('/').to_string();
        if !dir.is_empty() {
            crate::writer::validate_path(Path::new(&dir))?;
        }
        let f = self.inner.folder(id)?;
        let local: Vec<String> = f.st.lock().unwrap().cfg.local_exclude.iter().map(|e| e.path.clone()).collect();
        let store = f.store.lock().await;
        let Some(head) = store.head() else { return Ok(Vec::new()) };
        let repo = store.repo();
        let root_tree = repo.find_commit(head)?.tree()?;
        let tree = if dir.is_empty() {
            root_tree
        } else {
            match root_tree.get_path(Path::new(&dir)) {
                Ok(e) if e.kind() == Some(git2::ObjectType::Tree) => repo.find_tree(e.id())?,
                _ => return Ok(Vec::new()),
            }
        };
        let mut out = Vec::new();
        // Boyut için sadece nesnenin başlığını okuyoruz. Eskiden find_blob bütün dosyayı belleğe açıyordu:
        // büyük videolu bir klasörde Seçici senkron ekranı saniyelerce donuyor, bellek fırlıyordu.
        let odb = repo.odb()?;
        for e in tree.iter() {
            let Some(name) = e.name() else { continue };
            let is_dir = e.kind() == Some(git2::ObjectType::Tree);
            if !is_dir && e.kind() != Some(git2::ObjectType::Blob) {
                continue;
            }
            let path = if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") };
            let own = local.iter().any(|x| x.trim_end_matches('/') == path);
            let excluded = crate::ignore::locally_excluded(&local, Path::new(&path));
            let size = if is_dir { None } else { odb.read_header(e.id()).ok().map(|(n, _)| n as u64) };
            out.push(SelectEntry {
                on_disk: f.root.join(&path).exists(),
                name: name.to_string(),
                path,
                is_dir,
                size,
                excluded,
                inherited: excluded && !own,
            });
        }
        out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| crate::sira::dogal(&a.name, &b.name)));
        Ok(out)
    }

    pub fn local_exclude(&self, id: Uuid) -> Result<Vec<String>> {
        let f = self.inner.folder(id)?;
        let v = f.st.lock().unwrap().cfg.local_exclude.iter().map(|e| e.path.clone()).collect();
        Ok(v)
    }

    pub fn folder_root(&self, id: Uuid) -> Result<PathBuf> {
        Ok(self.inner.folder(id)?.root.clone())
    }

    /// Klasörün senkronlanan dosyaları ve geçmişinin kapladığı yer.
    pub async fn folder_size(&self, id: Uuid) -> Result<FolderSize> {
        let f = self.inner.folder(id)?;
        // Eskiden geçmiş klasörü deponun kilidi tutulurken geziliyordu: büyük bir geçmişte senkron
        // (aynı kilidi isteyen) ölçüm bitene kadar bekliyordu. Artık sadece yolu alıp kilidi bırakıyoruz.
        let repo = f.store.lock().await.repo_dir();
        let root = f.root.clone();
        let (files, files_bytes, history_bytes) = tokio::task::spawn_blocking(move || -> Result<(u64, u64, u64)> {
            let ign = IgnoreMatcher::new(&root)?;
            let (n, b) = crate::store::content_size(&root, &ign);
            Ok((n, b, crate::store::dir_size(&repo)))
        })
        .await??;
        Ok(FolderSize { files, files_bytes, history_bytes })
    }

    pub async fn repo_size(&self, id: Uuid) -> Result<u64> {
        let f = self.inner.folder(id)?;
        // folder_size'daki gibi: kilit sadece yolu almak için, ölçüm kilit dışında.
        let repo = f.store.lock().await.repo_dir();
        Ok(tokio::task::spawn_blocking(move || crate::store::dir_size(&repo)).await?)
    }

    pub fn conflicts(&self, id: Uuid) -> Result<Vec<Conflict>> {
        let f = self.inner.folder(id)?;
        let st = f.st.lock().unwrap();
        Ok(st.conflict.as_ref().map(|(_, c)| c.clone()).unwrap_or_default())
    }

    pub async fn resolve(&self, id: Uuid, res: Vec<(PathBuf, Resolution)>) -> Result<()> {
        let f = self.inner.folder(id)?;
        commit_pending(&self.inner, &f).await;
        let (theirs, shown) = f.st.lock().unwrap().conflict.clone().ok_or_else(|| anyhow::anyhow!("çakışma yok"))?;
        let store = f.store.lock().await;
        let merged = match store.resolve_expecting(theirs, &shown, &res, &self.inner.author()) {
            Ok(m) => m,
            Err(e) => {
                if let Ok(MergeOutcome::Conflicted(now)) = store.merge_with(theirs, &self.inner.author()) {
                    f.st.lock().unwrap().conflict = Some((theirs, now.clone()));
                    self.inner.set_state(&f, FolderState::Conflict { conflicts: now });
                }
                return Err(e);
            }
        };
        match checkout(&store, merged, &f.sw)? {
            ApplyResult::Done => {}
            ApplyResult::Aborted { changed } => anyhow::bail!("{} az önce değişti, tekrar dene", changed.display()),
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
        anyhow::ensure!(self.inner.can_edit_me(), "Bu ekipte dosya değiştirme iznin yok.");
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

    // ---------------- Ekip ----------------

    pub fn team(&self) -> Option<TeamDto> {
        let t = self.inner.team_folder()?;
        let view = team::read_view(&t.root);
        let me = self.inner.me();
        let peers = self.inner.peers.lock().unwrap().clone();
        let local: HashSet<Uuid> = self.inner.folders.lock().unwrap().keys().copied().collect();
        let (my_folders, my_working) = match self.inner.my_presence() {
            Msg::Presence { folders, working, .. } => (folders, working),
            _ => (vec![], vec![]),
        };
        let me_voice = self.inner.voice.active.load(Ordering::SeqCst);
        let vconns: HashSet<[u8; 32]> = self.inner.voice.conns.lock().unwrap().keys().copied().collect();
        let to_working = |w: Vec<(Uuid, Vec<String>)>| w.into_iter().map(|(folder, paths)| WorkingOn { folder, paths }).collect();
        let mut members: Vec<MemberDto> = view
            .members
            .iter()
            .map(|m| {
                let ps = peers.get(&m.node).cloned().unwrap_or_default();
                let mine = m.node == me;
                MemberDto {
                    id: team::hex(&m.node),
                    name: m.name.clone(),
                    me: mine,
                    online: if mine { Some(true) } else { ps.online },
                    in_voice: if mine { me_voice } else { ps.voice && ps.online == Some(true) },
                    voice_connected: !mine && vconns.contains(&m.node),
                    screen: if mine { self.inner.voice.screen.mine() } else { self.inner.voice.screen.sharer(&m.node) },
                    camera: if mine { self.inner.voice.screen.my_cam() } else { self.inner.voice.screen.cam_of(&m.node) },
                    working: if mine { to_working(my_working.clone()) } else { to_working(ps.working) },
                    folders: if mine { my_folders.clone() } else { ps.folders },
                    role: view.role(&m.node),
                    joined_at: m.joined_at,
                }
            })
            .collect();
        // Takım listesi henüz gelmediyse davet eden ve bu cihaz da görünsün.
        if !members.iter().any(|m| m.me) {
            members.insert(
                0,
                MemberDto {
                    id: team::hex(&me),
                    name: self.inner.author(),
                    me: true,
                    online: Some(true),
                    in_voice: me_voice,
                    voice_connected: false,
                    screen: self.inner.voice.screen.mine(),
                    camera: self.inner.voice.screen.my_cam(),
                    working: to_working(my_working),
                    folders: my_folders,
                    role: view.role(&me),
                    joined_at: now_secs(),
                },
            );
        }
        for p in self.inner.net.peers() {
            if !members.iter().any(|m| m.id == team::hex(&p.node_id)) {
                let ps = peers.get(&p.node_id).cloned().unwrap_or_default();
                members.push(MemberDto {
                    id: team::hex(&p.node_id),
                    name: ps.name.clone().unwrap_or(p.name),
                    me: false,
                    online: ps.online,
                    in_voice: ps.voice && ps.online == Some(true),
                    voice_connected: vconns.contains(&p.node_id),
                    screen: self.inner.voice.screen.sharer(&p.node_id),
                    camera: self.inner.voice.screen.cam_of(&p.node_id),
                    working: to_working(ps.working),
                    folders: ps.folders,
                    role: team::Role::Member,
                    joined_at: 0,
                });
            }
        }
        let name_of = |n: &[u8; 32]| view.member(n).map(|m| m.name.clone()).unwrap_or_else(|| "Bir üye".into());
        let folders = view
            .folders
            .iter()
            .map(|f| TeamFolderDto {
                id: f.id,
                name: f.name.clone(),
                shared_by: name_of(&f.shared_by),
                joined: local.contains(&f.id),
                mine: f.shared_by == me,
                synced_by: peers
                    .iter()
                    .filter(|(_, p)| p.online == Some(true) && p.folders.contains(&f.id))
                    .map(|(n, p)| p.name.clone().unwrap_or_else(|| name_of(n)))
                    .collect(),
            })
            .collect();
        let my_role = view.role(&me);
        let locks = view
            .locks
            .iter()
            .map(|l| LockDto { folder: l.folder, path: l.path.clone(), owner: team::hex(&l.owner), owner_name: name_of(&l.owner), at: l.at, mine: l.owner == me })
            .collect();
        Some(TeamDto {
            id: t.id,
            locks,
            can_manage: view.can_manage(&me),
            can_invite: view.can_invite(&me),
            perms: view.perms,
            my_perms: view.perms_of(&me),
            settings: view.settings.clone(),
            my_role,
            name: view.name,
            members,
            folders,
        })
    }

    /// Yeni bir ekip kurar (bu cihaz ilk üye olur). Zaten senkronlanan klasörler ekibe paylaşılır.
    pub async fn create_team(&self, name: &str) -> Result<Uuid> {
        if self.inner.team_folder().is_some() {
            anyhow::bail!("zaten bir ekiptesin");
        }
        let id = Uuid::new_v4();
        self.inner.settings.lock().unwrap().team = Some(TeamConfig { id });
        self.inner.save_settings()?;
        self.open_team(id)?;
        let root = self.team_root(id);
        let mut paths = vec![team::write_name(&root, if name.trim().is_empty() { "Ekip" } else { name })?];
        paths.extend(self.ensure_self_member(&root)?);
        let me = self.inner.me();
        let existing: Vec<(Uuid, String)> = self.inner.folders.lock().unwrap().values().map(|f| (f.id, f.name.clone())).collect();
        for (fid, fname) in existing {
            paths.push(team::write_folder(&root, &SharedFolder { id: fid, name: fname, shared_by: me, at: now_secs() })?);
        }
        self.team_commit(paths).await?;
        Ok(id)
    }

    pub async fn rename_team(&self, name: &str) -> Result<()> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        if !team::read_view(&t.root).can_manage(&self.inner.me()) {
            anyhow::bail!("ekip adını sadece sahip ya da yönetici değiştirebilir");
        }
        let rel = team::write_name(&t.root, name)?;
        self.team_commit(vec![rel]).await
    }

    /// Ekibe davet kodu üretir (ekip yoksa kurar). Aynı anda tek davet geçerlidir; yeni kod eskisini kapatır.
    pub async fn create_invite(&self) -> Result<Invite> {
        if self.inner.team_folder().is_none() {
            let name = format!("{} ekibi", self.inner.author());
            self.create_team(&name).await?;
        }
        let t = self.inner.team_folder().unwrap();
        {
            let view = team::read_view(&t.root);
            if !view.members.is_empty() && view.is_member(&self.inner.me()) && !view.can_invite(&self.inner.me()) {
                anyhow::bail!("bu ekipte sadece sahip ve yöneticiler davet edebilir");
            }
        }
        // Eski sürümden geçişte kendi kaydımız yoksa yaz.
        if let Some(rel) = self.ensure_self_member(&t.root)? {
            self.team_commit(vec![rel]).await?;
        }
        let team = TeamInfo { id: t.id, name: team::read_view(&t.root).name };
        // Kısa kod: koddan türeyen geçici bir kapı açılır, adres kodun içinde taşınmaz.
        let code = crate::net::new_short_code();
        let ticket = crate::net::format_short_code(&code);
        let gate = self.inner.net.open_short_gate(&code).await?;
        let expires_at = now_secs() + INVITE_TTL.as_secs() as i64;
        if let Some(old) = self.inner.invite.lock().unwrap().take() {
            old.abort();
        }
        let engine = self.clone();
        let handle = tokio::spawn(async move {
            let inner = engine.inner.clone();
            let name = inner.author();
            match tokio::time::timeout(INVITE_TTL, inner.net.pair_accept_short(gate, &code, &name, Some(team))).await {
                Ok(Ok(peer)) => {
                    if let Some(t) = inner.team_folder() {
                        let m = Member { node: peer.node_id, name: peer.name.clone(), invited_by: Some(inner.me()), joined_at: now_secs() };
                        match team::write_member(&t.root, &m) {
                            Ok(rel) => {
                                inner.net.add_peer(peer.clone());
                                let _ = engine.team_commit(vec![rel]).await;
                            }
                            Err(e) => inner.emit(EngineEvent::Error { message: format!("üye kaydedilemedi: {e}") }),
                        }
                    }
                    inner.presence_wake.notify_one();
                    inner.emit(EngineEvent::InviteAccepted { name: peer.name });
                    inner.emit(EngineEvent::InviteClosed { reason: "used".into() });
                }
                Ok(Err(e)) => inner.emit(EngineEvent::InviteClosed { reason: format!("failed: {e}") }),
                Err(_) => inner.emit(EngineEvent::InviteClosed { reason: "expired".into() }),
            }
            inner.invite.lock().unwrap().take();
        });
        *self.inner.invite.lock().unwrap() = Some(handle);
        Ok(Invite { ticket, expires_at })
    }

    pub fn cancel_invite(&self) {
        if let Some(h) = self.inner.invite.lock().unwrap().take() {
            h.abort();
            self.inner.emit(EngineEvent::InviteClosed { reason: "cancelled".into() });
        }
    }

    /// Davet koduyla ekibe katılır.
    pub async fn join(&self, ticket: &str) -> Result<()> {
        let (peer, team) = self.inner.net.pair_join_team(ticket, &self.inner.author()).await?;
        let current = self.inner.settings.lock().unwrap().team.clone();
        if let (Some(t), Some(c)) = (&team, &current) {
            if t.id != c.id {
                anyhow::bail!("zaten başka bir ekiptesin; katılmak için önce ekipten ayrıl");
            }
        }
        let me = self.inner.me();
        {
            let mut s = self.inner.settings.lock().unwrap();
            s.peer = Some(peer.clone());
            if let Some(t) = &team {
                s.team = Some(TeamConfig { id: t.id });
            } else if s.team.is_none() {
                // Davet eden eski sürüm: iki kişilik takım.
                s.team = Some(TeamConfig { id: legacy_team_id(&me, &peer.node_id) });
            }
            s.save(&self.inner.data_dir)?;
        }
        if self.inner.team_folder().is_none() {
            let id = self.inner.settings.lock().unwrap().team.clone().unwrap().id;
            self.open_team(id)?;
        }
        self.inner.net.add_peer(peer.clone());
        self.inner.refresh_peers();
        self.inner.emit(EngineEvent::TeamChanged);
        for f in self.inner.all_folders() {
            f.st.lock().unwrap().manual = true;
            f.wake.notify_one();
        }
        self.inner.presence_wake.notify_one();
        Ok(())
    }

    /// Bir üyeyi ekipten çıkarır; artık bu cihazlara bağlanamaz.
    pub async fn remove_member(&self, node_hex: &str) -> Result<()> {
        let node = team::unhex(node_hex).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?;
        if node == self.inner.me() {
            anyhow::bail!("kendini çıkaramazsın; ekipten ayrılmayı kullan");
        }
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        {
            let view = team::read_view(&t.root);
            let me = self.inner.me();
            if !view.can_manage(&me) {
                anyhow::bail!("üyeleri sadece sahip ya da yönetici çıkarabilir");
            }
            if view.role(&node) == team::Role::Owner || view.role(&node) > view.role(&me) {
                anyhow::bail!("bu üyeyi çıkarma yetkin yok");
            }
        }
        let rel = team::write_removed(&t.root, node, self.inner.me())?;
        {
            let mut s = self.inner.settings.lock().unwrap();
            if s.peer.as_ref().is_some_and(|p| p.node_id == node) {
                s.peer = None;
            }
            s.save(&self.inner.data_dir)?;
        }
        self.team_commit(vec![rel]).await?;
        self.inner.peers.lock().unwrap().remove(&node);
        Ok(())
    }

    /// Ekipten ayrılır. Klasörler ve geçmişleri bu bilgisayarda kalır, sadece senkron durur.
    pub async fn leave_team(&self) -> Result<()> {
        self.cancel_invite();
        let t = self.inner.team.lock().unwrap().take();
        if let Some(t) = t {
            t.alive.store(false, Ordering::SeqCst);
            t.wake.notify_one();
            let _s = t.store.lock().await;
            self.retire_repo(t.id)?;
            let _ = std::fs::rename(&t.root, t.root.with_file_name(format!("ayrildi-{}-{}", t.id, now_secs())));
        }
        {
            let mut s = self.inner.settings.lock().unwrap();
            s.team = None;
            s.peer = None;
            s.save(&self.inner.data_dir)?;
        }
        self.inner.net.set_peers(vec![]);
        self.inner.peers.lock().unwrap().clear();
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Bir üyenin rolünü değiştirir (sadece sahip).
    /// Sohbete yazma izni (sahip rol izinlerinden kapatabilir).
    fn ensure_chat(&self, root: &Path) -> Result<()> {
        anyhow::ensure!(team::read_view(root).perms_of(&self.inner.me()).chat, "Bu ekipte sohbete yazma iznin yok.");
        Ok(())
    }

    /// Rollerin izinlerini değiştirir (sadece sahip). Herkes yeni izinlere göre davranır; dosya değiştirme
    /// izni olmayanlardan gelen değişiklikleri hiçbir cihaz kabul etmez.
    pub async fn set_role_perms(&self, perms: team::RolePerms) -> Result<()> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let me = self.inner.me();
        if team::read_view(&t.root).role(&me) != team::Role::Owner {
            anyhow::bail!("rol izinlerini sadece ekip sahibi değiştirebilir");
        }
        let rel = team::write_perms(&t.root, me, &perms, now_millis())?;
        self.team_commit(vec![rel]).await?;
        self.inner.apply_locks();
        self.inner.apply_view_only(None);
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Bu üye klasörlerdeki dosyaları değiştirebilir mi (telefondan yükleme gibi istekler için).
    pub fn can_edit(&self, node: &[u8; 32]) -> bool {
        self.inner.team_view().is_none_or(|v| v.is_member(node) && v.can_edit(node))
    }

    /// Ağ beklemesi: `on` iken klasör senkronu (sohbet değil) durur, "Senkronla" yine tek seferlik çalışır.
    /// Telefon mobil verideyken ve sadece Wi-Fi seçiliyken açılır.
    pub fn set_net_hold(&self, on: bool) {
        if self.inner.net_hold.swap(on, Ordering::SeqCst) == on {
            return;
        }
        for f in self.inner.all_folders() {
            if f.internal {
                continue;
            }
            if on {
                let pending = {
                    let mut st = f.st.lock().unwrap();
                    st.retry_at = None;
                    st.dirty || !st.pending.is_empty()
                };
                if !self.inner.user_paused() {
                    self.inner.set_state(&f, FolderState::WaitingWifi { pending });
                }
            } else {
                let mut st = f.st.lock().unwrap();
                if st.cfg.auto_sync {
                    st.manual = true;
                }
                drop(st);
                f.wake.notify_one();
            }
        }
        self.inner.emit(EngineEvent::NetHold { on });
    }

    pub fn net_hold(&self) -> bool {
        self.inner.net_hold.load(Ordering::SeqCst)
    }

    /// Bu klasörün son hâli ve geçmişinden birkaç commit (karşıya "bende bunlar var" demek için).
    pub(crate) async fn recent_commits(&self, folder: Uuid, n: usize) -> Result<Vec<Oid>> {
        let f = self.inner.folder(folder)?;
        let store = f.store.lock().await;
        match store.head() {
            Some(h) => store.ancestry(h, n),
            None => Ok(vec![]),
        }
    }

    /// Karşıdaki cihaz `haves`'ten birine sahipse oradan bu yana, değilse baştan: bizden inecek dosyaların
    /// toplam boyutu ve sayısı. Telefon mobil veride "şu kadar inecek" diye sorabilsin diye.
    pub(crate) async fn outgoing_size(&self, folder: Uuid, haves: &[Oid]) -> Result<(u64, u64)> {
        let f = self.inner.folder(folder)?;
        let store = f.store.lock().await;
        let Some(head) = store.head() else { return Ok((0, 0)) };
        if haves.first() == Some(&head) {
            return Ok((0, 0));
        }
        let repo = store.repo();
        let base = haves.iter().find(|h| repo.find_commit(**h).is_ok());
        if base == Some(&head) {
            return Ok((0, 0));
        }
        let old = base.map(|b| repo.find_commit(*b).and_then(|c| c.tree())).transpose()?;
        let new = repo.find_commit(head)?.tree()?;
        let odb = repo.odb()?;
        let (mut bytes, mut files) = (0u64, 0u64);
        for c in store.changes_between(old.as_ref(), &new)? {
            if matches!(c.kind, crate::store::ChangeKind::Deleted) {
                continue;
            }
            let Ok(e) = new.get_path(&c.path) else { continue };
            if let Ok((size, _)) = odb.read_header(e.id()) {
                bytes += size as u64;
                files += 1;
            }
        }
        Ok((bytes, files))
    }

    /// Bu klasörde ekipteki bir bilgisayardan inecek olanın boyutu ve dosya sayısı (yaklaşık; sadece
    /// değişen dosyaların tam boyutu). Bilgisayar eski sürümse ya da açık değilse hata.
    pub async fn pending_download(&self, folder: Uuid) -> Result<(u64, u64)> {
        crate::remote::pending(self, folder).await
    }

    pub async fn set_role(&self, node_hex: &str, role: team::Role) -> Result<()> {
        let node = team::unhex(node_hex).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?;
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let me = self.inner.me();
        let view = team::read_view(&t.root);
        if view.role(&me) != team::Role::Owner {
            anyhow::bail!("rolleri sadece ekip sahibi değiştirebilir");
        }
        if role == team::Role::Owner || view.role(&node) == team::Role::Owner {
            anyhow::bail!("sahiplik değiştirilemez");
        }
        let rel = team::write_role(&t.root, me, node, role, now_millis())?;
        self.team_commit(vec![rel]).await?;
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Seçici senkron: bu bilgisayarda indirilmeyecek alt klasörleri (`dir/`) ve dosyaları ayarlar.
    /// Dışarıda bırakılan yollar diske yazılmaz ve buradan silinmeleri ekipte silme sayılmaz.
    /// Listeden çıkarılan yollar ekibin son hâliyle indirilir; dışarıda bırakıldıktan sonra burada
    /// değiştirilmiş kopyalar ise senin değişikliğin olarak kalır.
    pub async fn set_local_exclude(&self, id: Uuid, paths: Vec<String>) -> Result<()> {
        let f = self.inner.folder(id)?;
        let now = now_secs();
        let mut norm: Vec<String> = Vec::new();
        for p in paths {
            let dir = p.ends_with('/') || p.ends_with('\\');
            let clean = p.replace('\\', "/").trim_matches('/').to_string();
            if clean.is_empty() {
                continue;
            }
            crate::writer::validate_path(Path::new(&clean))?;
            let e = if dir { format!("{clean}/") } else { clean };
            if !norm.contains(&e) {
                norm.push(e);
            }
        }
        let old: Vec<crate::config::LocalExclude> = {
            let s = self.inner.settings.lock().unwrap();
            s.folders.iter().find(|c| c.id == id).map(|c| c.local_exclude.clone()).unwrap_or_default()
        };
        let next: Vec<crate::config::LocalExclude> = norm
            .iter()
            .map(|p| old.iter().find(|o| &o.path == p).cloned().unwrap_or(crate::config::LocalExclude { path: p.clone(), at: now }))
            .collect();
        let reincluded: Vec<crate::config::LocalExclude> = old.iter().filter(|o| !norm.contains(&o.path)).cloned().collect();
        {
            let mut s = self.inner.settings.lock().unwrap();
            if let Some(c) = s.folders.iter_mut().find(|c| c.id == id) {
                c.local_exclude = next;
            }
        }
        self.inner.save_settings()?;
        f.st.lock().unwrap().cfg.local_exclude = {
            let s = self.inner.settings.lock().unwrap();
            s.folders.iter().find(|c| c.id == id).map(|c| c.local_exclude.clone()).unwrap_or_default()
        };
        {
            let store = f.store.lock().await;
            store.set_local_exclude(norm.clone());
            f.ign.lock().unwrap().set_local(norm.clone());
            if !reincluded.is_empty() {
                // Geri alınan yolları ekibin son hâliyle diske yaz.
                blocking(|| materialize(&store, &f.sw, &reincluded))?;
            }
        }
        {
            let mut st = f.st.lock().unwrap();
            st.dirty = true;
            st.manual = true;
        }
        f.wake.notify_one();
        Ok(())
    }

    /// Bir dosyayı kilitler: ekipteki diğer herkeste salt okunur olur. Başkası kilitlemişse hata.
    pub async fn lock_file(&self, folder: Uuid, path: &str) -> Result<()> {
        let path = path.replace('\\', "/");
        crate::writer::validate_path(Path::new(&path))?;
        anyhow::ensure!(!path.is_empty(), "geçersiz dosya yolu");
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        anyhow::ensure!(self.inner.folders.lock().unwrap().contains_key(&folder), "bu klasör bu bilgisayarda senkronlanmıyor");
        let me = self.inner.me();
        let view = team::read_view(&t.root);
        anyhow::ensure!(view.perms_of(&me).lock, "Bu ekipte dosya kilitleme iznin yok.");
        if let Some(l) = view.lock_of(folder, &path) {
            if l.owner == me {
                return Ok(());
            }
            let who = view.member(&l.owner).map(|m| m.name.clone()).unwrap_or_else(|| "başka bir üye".into());
            anyhow::bail!("{who} bu dosyayı kilitledi");
        }
        let rel = team::write_lock(&t.root, me, folder, &path, true, now_millis())?;
        self.team_commit(vec![rel]).await?;
        self.inner.apply_locks();
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Kilidi açar: kendi kilidini herkes, başkasınınkini sahip ya da yönetici (zorla).
    pub async fn unlock_file(&self, folder: Uuid, path: &str) -> Result<()> {
        let path = path.replace('\\', "/");
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let me = self.inner.me();
        let view = team::read_view(&t.root);
        let Some(l) = view.lock_of(folder, &path).cloned() else { return Ok(()) };
        let rel = if l.owner == me {
            team::write_lock(&t.root, me, folder, &path, false, now_millis())?
        } else if view.can_manage(&me) {
            team::write_lock_break(&t.root, me, folder, &path, now_millis())?
        } else {
            anyhow::bail!("başkasının kilidini sadece ekip sahibi ya da yönetici açabilir");
        };
        self.team_commit(vec![rel]).await?;
        self.inner.apply_locks();
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Ekip ayarlarını değiştirir (sahip/yönetici). Saklama sınırı tüm klasörlerde bir sonraki bakımda uygulanır.
    pub async fn set_team_settings(&self, settings: team::TeamSettings) -> Result<()> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let me = self.inner.me();
        if !team::read_view(&t.root).can_manage(&me) {
            anyhow::bail!("ekip ayarlarını sadece sahip ya da yönetici değiştirebilir");
        }
        if settings.keep_versions.is_some_and(|n| n < MIN_KEEP_VERSIONS) {
            anyhow::bail!("en az {MIN_KEEP_VERSIONS} sürüm saklanmalı");
        }
        let rel = team::write_settings(&t.root, me, &settings, now_millis())?;
        self.team_commit(vec![rel]).await?;
        self.inner.prune_due.fetch_add(1, Ordering::SeqCst);
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    /// Diskteki bir dosyayı ya da klasörü (zip'lenerek) sohbete gönderir. `name`: gösterilecek ad (yoksa yolun adı).
    pub async fn send_chat_path(&self, text: &str, path: &Path, name: Option<&str>) -> Result<ChatDto> {
        let (path, name) = (path.to_path_buf(), name.map(str::to_string));
        let p = tokio::task::spawn_blocking(move || crate::attach::prepare(&path, name.as_deref())).await??;
        self.send_chat_attachment(text, &p.name, p.mime, p.kind, None, &p.data).await
    }

    /// Ekli sohbet mesajı gönderir (fotoğraf, ses kaydı, dosya; en fazla 100 MB).
    pub async fn send_chat_attachment(&self, text: &str, name: &str, mime: &str, kind: &str, duration_ms: Option<u64>, data: &[u8]) -> Result<ChatDto> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        self.ensure_chat(&t.root)?;
        let me = self.inner.me();
        let file = team::write_attachment(&t.root, me, name, data)?;
        let kind = match kind {
            "image" | "audio" => kind,
            _ => "file",
        };
        let att = team::Attachment {
            name: name.chars().take(120).collect(),
            path: crate::store::git_path(&file),
            size: data.len() as u64,
            mime: mime.chars().take(100).collect(),
            kind: kind.into(),
            duration_ms,
        };
        let (rel, msg) = team::append_chat_with(&t.root, me, text, Some(att), now_secs())?;
        self.inner.chat_seen.lock().unwrap().insert(msg.id.clone());
        self.team_commit(vec![file, rel]).await?;
        Ok(self.chat_one(&t.root, &msg.id).unwrap_or_else(|| chat_dto(&self.inner, &team::read_view(&t.root), msg, &HashMap::new())))
    }

    /// Bir sohbet ekinin içeriği.
    pub fn read_attachment(&self, rel: &str) -> Result<Vec<u8>> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let p = Path::new(rel);
        if !rel.starts_with("attachments/") || p.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            anyhow::bail!("geçersiz ek");
        }
        std::fs::read(t.root.join(p)).map_err(|e| anyhow::anyhow!("ek henüz gelmedi ya da okunamadı: {e}"))
    }

    pub async fn send_chat(&self, text: &str) -> Result<ChatDto> {
        self.send_chat_reply(text, None).await
    }

    /// Mesaj gönderir; `reply_to` verilirse o mesaja yanıt olarak.
    pub async fn send_chat_reply(&self, text: &str, reply_to: Option<&str>) -> Result<ChatDto> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        self.ensure_chat(&t.root)?;
        let (rel, msg) = team::append_chat_reply(&t.root, self.inner.me(), text, None, reply_to, now_secs())?;
        self.inner.chat_seen.lock().unwrap().insert(msg.id.clone());
        self.team_commit(vec![rel]).await?;
        Ok(self.chat_one(&t.root, &msg.id).unwrap_or_else(|| chat_dto(&self.inner, &team::read_view(&t.root), msg, &HashMap::new())))
    }

    /// Kendi mesajının yazısını değiştirir.
    pub async fn edit_chat(&self, id: &str, text: &str) -> Result<ChatDto> {
        let text = text.trim();
        self.chat_op(id, team::ChatOpKind::Edit { text: text.to_string() }, |m, me, _| {
            anyhow::ensure!(m.from == me, "sadece kendi mesajını düzenleyebilirsin");
            anyhow::ensure!(!text.is_empty() || m.attachment.is_some(), "mesaj boş kalamaz; silmek için Sil'i kullan");
            Ok(())
        })
        .await
    }

    /// Mesajı siler: kendi mesajını herkes, başkasınınkini ekip sahibi ve yöneticiler.
    pub async fn delete_chat(&self, id: &str) -> Result<ChatDto> {
        self.chat_op(id, team::ChatOpKind::Delete, |m, me, view| {
            anyhow::ensure!(m.from == me || view.can_manage(&me), "başkasının mesajını sadece ekip sahibi ya da yönetici silebilir");
            Ok(())
        })
        .await
    }

    /// Emoji tepkisi ekler (`on`) ya da kaldırır.
    pub async fn react_chat(&self, id: &str, emoji: &str, on: bool) -> Result<ChatDto> {
        self.chat_op(id, team::ChatOpKind::React { emoji: emoji.to_string(), on }, |m, _, _| {
            let has = m.reactions.iter().any(|(e, _)| e == emoji.trim());
            anyhow::ensure!(!on || has || m.reactions.len() < team::MAX_REACTION_KINDS, "bir mesaja en fazla {} farklı emoji", team::MAX_REACTION_KINDS);
            Ok(())
        })
        .await
    }

    async fn chat_op(
        &self,
        id: &str,
        kind: team::ChatOpKind,
        check: impl FnOnce(&ChatMessage, [u8; 32], &team::TeamView) -> Result<()>,
    ) -> Result<ChatDto> {
        let t = self.inner.team_folder().ok_or_else(|| anyhow::anyhow!("bir ekipte değilsin"))?;
        let me = self.inner.me();
        let view = team::read_view(&t.root);
        let all = team::read_chat(&t.root, usize::MAX);
        let m = all.iter().find(|m| m.id == id).ok_or_else(|| anyhow::anyhow!("mesaj bulunamadı"))?;
        anyhow::ensure!(!m.deleted, "bu mesaj silinmiş");
        // Kendi mesajını silmek her zaman serbest; düzenleme ve tepki sohbete yazma sayılır.
        if !matches!(kind, team::ChatOpKind::Delete) {
            anyhow::ensure!(view.perms_of(&me).chat, "Bu ekipte sohbete yazma iznin yok.");
        }
        check(m, me, &view)?;
        let (rel, _) = team::append_chat_op(&t.root, me, id, kind, now_secs())?;
        // Kendi işlemimiz için ayrıca "değişti" olayı gelmesin.
        self.inner.chat_ops_seen.fetch_add(1, Ordering::SeqCst);
        self.team_commit(vec![rel]).await?;
        self.chat_one(&t.root, id).ok_or_else(|| anyhow::anyhow!("mesaj bulunamadı"))
    }

    fn chat_one(&self, root: &Path, id: &str) -> Option<ChatDto> {
        let view = team::read_view(root);
        let all = team::read_chat(root, usize::MAX);
        let idx = chat_index(&all);
        let m = all.iter().find(|m| m.id == id)?.clone();
        Some(chat_dto(&self.inner, &view, m, &idx))
    }

    pub fn chat(&self, limit: usize) -> Vec<ChatDto> {
        let Some(t) = self.inner.team_folder() else { return vec![] };
        let view = team::read_view(&t.root);
        let all = team::read_chat(&t.root, usize::MAX);
        let idx = chat_index(&all);
        let skip = all.len().saturating_sub(limit);
        all[skip..].iter().map(|m| chat_dto(&self.inner, &view, m.clone(), &idx)).collect()
    }

    /// Bütün sohbet geçmişinde arar (yazı ve ek adları); en yeni önce, en çok `limit` mesaj.
    pub fn search_chat(&self, query: &str, limit: usize) -> Vec<ChatDto> {
        let Some(t) = self.inner.team_folder() else { return vec![] };
        let view = team::read_view(&t.root);
        let all = team::read_chat(&t.root, usize::MAX);
        let idx = chat_index(&all);
        team::search_chat(&t.root, query, limit).into_iter().map(|m| chat_dto(&self.inner, &view, m, &idx)).collect()
    }

    // ---------------- Ses kanalı ----------------

    /// Ses kanalına katılır; diğer üyelerden gelen ses paketleri dönen kanaldan okunur.
    pub async fn voice_join(&self) -> Result<mpsc::Receiver<VoiceFrame>> {
        if self.inner.team_folder().is_none() {
            anyhow::bail!("bir ekipte değilsin");
        }
        let (tx, rx) = mpsc::channel(512);
        self.inner.voice.stats.lock().unwrap().clear();
        *self.inner.voice.tx.lock().unwrap() = Some(tx);
        self.inner.voice.active.store(true, Ordering::SeqCst);
        // Durum turunu beklemeden haber ver: tur yeni döndüyse diğerleri bizi kanalda 5 sn geç görüyordu.
        announce_now(&self.inner);
        self.inner.voice.wake.notify_one();
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(rx)
    }

    /// Ses kanalından ayrılır; tüm ses bağlantıları kapanır.
    pub async fn voice_leave(&self) {
        self.inner.voice.active.store(false, Ordering::SeqCst);
        self.inner.voice.tx.lock().unwrap().take();
        for (_, c) in self.inner.voice.conns.lock().unwrap().drain() {
            c.close(0u32.into(), b"ayrildi");
        }
        self.inner.voice.since.lock().unwrap().clear();
        self.inner.voice.waiting.lock().unwrap().clear();
        self.inner.voice.screen.reset();
        announce_now(&self.inner);
        self.inner.emit(EngineEvent::TeamChanged);
    }

    pub fn in_voice(&self) -> bool {
        self.inner.voice.active.load(Ordering::SeqCst)
    }

    /// Bir ses çerçevesini kanaldaki herkese gönderir (kayıp tolere edilir, beklenmez).
    pub fn voice_send(&self, data: &[u8]) {
        if !self.inner.voice.active.load(Ordering::SeqCst) || data.len() > 1000 {
            return;
        }
        let seq = self.inner.voice.seq.fetch_add(1, Ordering::Relaxed);
        let mut pkt = Vec::with_capacity(2 + data.len());
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.extend_from_slice(data);
        let pkt = bytes::Bytes::from(pkt);
        let conns: Vec<([u8; 32], Connection)> = self.inner.voice.conns.lock().unwrap().iter().map(|(k, c)| (*k, c.clone())).collect();
        let mut stats = self.inner.voice.stats.lock().unwrap();
        for (peer, c) in conns {
            let r = c.send_datagram(pkt.clone());
            let st = stats.entry(peer).or_default();
            match r {
                Ok(()) => st.sent += 1,
                Err(e) => {
                    st.send_errors += 1;
                    st.last_error = Some(e.to_string());
                }
            }
        }
    }

    /// Ses bağlantısı teşhisi.
    /// Ekran paylaşımı olaylarını dinler (kareler ve anahtar kare istekleri). Yeni dinleyici eskisinin yerini alır.
    pub fn screen_events(&self) -> mpsc::Receiver<ScreenEvent> {
        self.inner.voice.screen.subscribe()
    }

    fn voice_conns(&self) -> Vec<([u8; 32], Connection)> {
        self.inner.voice.conns.lock().unwrap().iter().map(|(k, c)| (*k, c.clone())).collect()
    }

    /// Ekranını ses kanalındakilere açar; kareler sadece izleyenlere gider.
    pub fn screen_start(&self, info: ScreenInfo) -> Result<()> {
        anyhow::ensure!(self.in_voice(), "ekran paylaşmak için ses kanalına katıl");
        anyhow::ensure!(info.width > 0 && info.height > 0 && (1..=60).contains(&info.fps), "geçersiz görüntü ayarı");
        self.inner.voice.screen.start(info, &self.voice_conns());
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    pub fn screen_stop(&self) {
        self.inner.voice.screen.stop(&self.voice_conns());
        self.inner.emit(EngineEvent::TeamChanged);
    }

    /// Ekranımı şu an paylaşıyor muyum (ses kanalından çıkınca kendiliğinden biter).
    pub fn screen_sharing(&self) -> bool {
        self.inner.voice.screen.mine().is_some()
    }

    /// Yayınımızı izleyen biri var mı.
    pub fn screen_watched(&self) -> bool {
        self.inner.voice.screen.watched()
    }

    /// Ağ yetişemediği için atılan yayın karesi sayısı (kodlayıcı bit hızını buna göre ayarlıyor).
    pub fn screen_drops(&self) -> u64 {
        self.inner.voice.screen.drops()
    }

    /// Yayın sesinden bir Opus paketi (sadece ekranımı izleyenlere).
    pub fn screen_audio_send(&self, data: &[u8]) {
        self.inner.voice.screen.audio_send(data);
    }

    pub fn screen_send(&self, key: bool, ts: u64, data: &[u8]) {
        self.inner.voice.screen.send(key, ts, data);
    }

    /// Kimin ekranını izleyeceğini seçer (`None`: izlemeyi bırak).
    pub fn screen_watch(&self, peer: Option<String>) -> Result<()> {
        let p = match peer {
            Some(h) => Some(team::unhex(&h).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?),
            None => None,
        };
        let conns = self.inner.voice.conns.lock().unwrap().clone();
        self.inner.voice.screen.watch(p, |k| conns.get(k).cloned());
        Ok(())
    }

    /// İzlerken görüntü bozulduysa anahtar kare ister.
    pub fn screen_request_key(&self) {
        let conns = self.inner.voice.conns.lock().unwrap().clone();
        self.inner.voice.screen.request_key(|k| conns.get(k).cloned());
    }

    /// Dosyayı birlikte düzenlemeye açar. Dönen: belgenin tam hali (Yjs güncellemesi) ve olaylar.
    pub async fn coedit_open(&self, folder: Uuid, path: &str) -> Result<(Vec<u8>, mpsc::UnboundedReceiver<crate::coedit::CoEvent>)> {
        crate::writer::validate_path(Path::new(path))?;
        anyhow::ensure!(!path.is_empty() && !path.starts_with('/'), "geçersiz dosya yolu");
        let root = self.folder_root(folder)?;
        self.inner.coedit.open(folder, path, root.join(path)).await
    }

    pub fn coedit_update(&self, folder: Uuid, path: &str, data: &[u8]) -> Result<()> {
        anyhow::ensure!(self.inner.can_edit_me(), "Bu klasörde dosya değiştirme iznin yok.");
        self.inner.coedit.local_update(folder, path, data)
    }

    pub fn coedit_aware(&self, folder: Uuid, path: &str, data: String) -> Result<()> {
        self.inner.coedit.local_aware(folder, path, data)
    }

    #[doc(hidden)]
    pub fn net_ref(&self) -> &Net {
        &self.inner.net
    }

    /// Ekip klasöründe bir dizin; klasörü tutan bir üyeden okunur (telefon için).
    pub async fn remote_list(&self, folder: Uuid, dir: &str) -> Result<Vec<crate::remote::RemoteEntry>> {
        crate::remote::list(self, folder, dir).await
    }

    /// Ekip klasöründeki bir dosyayı `dest`e indirir (doğrulanmış).
    pub async fn remote_fetch(&self, folder: Uuid, path: &str, dest: &Path, progress: impl Fn(u64, u64)) -> Result<()> {
        crate::remote::fetch(self, folder, path, dest, progress).await
    }

    /// Telefondaki bir dosyayı ekip klasörüne yükler (klasörü tutan bir üyeye); kaydedilen yolu verir.
    pub async fn remote_put(&self, folder: Uuid, dir: &str, src: &Path, name: &str, progress: impl Fn(u64, u64)) -> Result<String> {
        crate::remote::put(self, folder, dir, src, name, progress).await
    }

    /// Klasördeki bir dosya için tek seferlik bağlantı (ttl saniye).
    pub async fn link_create(&self, folder: Uuid, path: &str, ttl: u64) -> Result<crate::link::LinkInfo> {
        crate::writer::validate_path(Path::new(path))?;
        anyhow::ensure!(!path.is_empty() && !path.starts_with('/'), "geçersiz dosya yolu");
        let root = self.folder_root(folder)?;
        let abs = root.join(path);
        // Kısayol (symlink) ile klasör dışına çıkılmasın.
        let (rc, ac) = (std::fs::canonicalize(&root)?, std::fs::canonicalize(&abs)?);
        anyhow::ensure!(ac.starts_with(&rc), "dosya klasörün dışında");
        self.inner.links.create(ac, ttl).await
    }

    pub fn link_list(&self) -> Vec<crate::link::LinkInfo> {
        self.inner.links.list()
    }

    pub fn link_revoke(&self, id: &str) -> Result<()> {
        self.inner.links.revoke(id)
    }

    pub fn link_forget(&self, id: &str) -> Result<()> {
        self.inner.links.forget(id)
    }

    /// Bağlantıdaki dosyanın adı ve boyutu (indirmeden).
    pub async fn link_peek(&self, ticket: &str) -> Result<crate::link::LinkPeek> {
        crate::link::peek(&self.inner.net, ticket).await
    }

    /// Bağlantıdaki dosyayı `dir` içine indirir; doğrulanmış dosyanın yolunu verir.
    pub async fn link_receive(&self, ticket: &str, dir: &Path, progress: impl Fn(u64, u64)) -> Result<PathBuf> {
        crate::link::receive(&self.inner.net, ticket, dir, progress).await
    }

    pub async fn coedit_close(&self, folder: Uuid, path: &str) -> Result<()> {
        self.inner.coedit.close(folder, path).await
    }

    /// Belgedeki güncel metin (teşhis/test).
    pub fn coedit_text(&self, folder: Uuid, path: &str) -> Option<String> {
        self.inner.coedit.text(folder, path)
    }

    pub fn coedit_is_writer(&self, folder: Uuid, path: &str) -> bool {
        self.inner.coedit.is_writer(folder, path)
    }

    pub fn coedit_participants(&self, folder: Uuid, path: &str) -> usize {
        self.inner.coedit.participants(folder, path)
    }

    fn voice_conn_map(&self) -> HashMap<[u8; 32], Connection> {
        self.inner.voice.conns.lock().unwrap().clone()
    }

    // ---------------- Kamera ----------------

    /// Kamerayı ses kanalındakilere açar; kareler sadece izleyenlere gider.
    pub fn camera_start(&self, info: ScreenInfo) -> Result<()> {
        anyhow::ensure!(self.in_voice(), "kamerayı açmak için ses kanalına katıl");
        anyhow::ensure!(info.width > 0 && info.height > 0 && info.width <= 1920 && info.height <= 1080 && (1..=60).contains(&info.fps), "geçersiz görüntü ayarı");
        self.inner.voice.screen.cam_start(info, &self.voice_conns());
        self.inner.emit(EngineEvent::TeamChanged);
        Ok(())
    }

    pub fn camera_stop(&self) {
        self.inner.voice.screen.cam_stop(&self.voice_conns());
        self.inner.emit(EngineEvent::TeamChanged);
    }

    /// Kameramızı izleyen var mı (yoksa kodlamaya gerek yok).
    pub fn camera_watched(&self) -> bool {
        self.inner.voice.screen.cam_watched()
    }

    pub fn camera_send(&self, key: bool, ts: u64, data: &[u8]) {
        self.inner.voice.screen.cam_send(key, ts, data);
    }

    /// Kamerasını izleyeceğimiz üyeler (boş: hiçbiri).
    pub fn camera_watch(&self, peers: Vec<String>) -> Result<()> {
        let mut set = HashSet::new();
        for h in peers {
            set.insert(team::unhex(&h).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?);
        }
        let conns = self.voice_conn_map();
        self.inner.voice.screen.cam_watch(set, |k| conns.get(k).cloned());
        Ok(())
    }

    pub fn camera_request_key(&self, peer: &str) {
        if let Some(p) = team::unhex(peer) {
            let conns = self.voice_conn_map();
            self.inner.voice.screen.cam_request_key(p, |k| conns.get(k).cloned());
        }
    }

    // ---------------- Uzaktan kontrol ----------------

    pub fn control_state(&self) -> ControlState {
        self.inner.voice.screen.control_state()
    }

    /// İzlediğimiz ekranı kontrol etmek için izin ister.
    pub fn control_request(&self, peer: &str) -> Result<()> {
        let p = team::unhex(peer).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?;
        let conns = self.voice_conn_map();
        self.inner.voice.screen.control_request(p, |k| conns.get(k).cloned())
    }

    /// İsteğimizden vazgeçer ya da kontrolü bırakır.
    pub fn control_release(&self) {
        let conns = self.voice_conn_map();
        self.inner.voice.screen.control_release(|k| conns.get(k).cloned());
    }

    /// Paylaşan olarak bir kontrol isteğine izin verir ya da reddeder.
    pub fn control_answer(&self, peer: &str, allow: bool) -> Result<()> {
        let p = team::unhex(peer).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?;
        let conns = self.voice_conn_map();
        self.inner.voice.screen.control_answer(p, allow, |k| conns.get(k).cloned())
    }

    /// Ekranımı sormadan kontrol edebilecek üyeler (onaltılık kimlik).
    pub fn control_trusted(&self) -> Vec<String> {
        self.inner.settings.lock().unwrap().control_trusted.clone()
    }

    /// Bir üyeye sormadan kontrol iznini açar ya da kapatır. Kendine ve ekipte olmayana verilmez.
    pub fn set_control_trusted(&self, peer: &str, on: bool) -> Result<()> {
        let p = team::unhex(peer).ok_or_else(|| anyhow::anyhow!("geçersiz üye"))?;
        anyhow::ensure!(p != self.node_id(), "kendine kontrol izni veremezsin");
        if on {
            let known = self.team().is_some_and(|t| t.members.iter().any(|m| m.id == peer));
            anyhow::ensure!(known, "bu kişi ekipte değil");
        }
        let list = {
            let mut s = self.inner.settings.lock().unwrap();
            s.control_trusted.retain(|x| x != peer);
            if on {
                s.control_trusted.push(peer.to_string());
            }
            s.control_trusted.clone()
        };
        self.inner.voice.screen.set_trusted(trusted_set(&list));
        self.inner.save_settings()
    }

    /// Paylaşan olarak kontrolü geri alır.
    pub fn control_revoke(&self) {
        let conns = self.voice_conn_map();
        self.inner.voice.screen.control_revoke(|k| conns.get(k).cloned());
    }

    /// Kontrol ettiğimiz ekrana fare/klavye olayları gönderir. Kontrol bizde değilse `false`.
    pub fn control_input(&self, events: &[InputEvent]) -> bool {
        let conns = self.voice_conn_map();
        self.inner.voice.screen.control_input(events, |k| conns.get(k).cloned())
    }

    pub fn voice_stats(&self) -> Vec<VoicePeerStats> {
        let conns = self.inner.voice.conns.lock().unwrap();
        let stats = self.inner.voice.stats.lock().unwrap();
        let mut ids: Vec<[u8; 32]> = stats.keys().chain(conns.keys()).copied().collect();
        ids.sort();
        ids.dedup();
        ids.into_iter()
            .map(|p| {
                let mut s = stats.get(&p).cloned().unwrap_or_default();
                s.id = team::hex(&p);
                s.connected = conns.contains_key(&p);
                s.max_datagram = conns.get(&p).and_then(|c| c.max_datagram_size());
                s
            })
            .collect()
    }

    /// Eski API: davet kodu.
    pub async fn pairing_ticket(&self) -> Result<String> {
        Ok(self.create_invite().await?.ticket)
    }

    /// Eski API: davet koduyla katıl.
    pub async fn pair_join(&self, ticket: &str) -> Result<()> {
        self.join(ticket).await
    }
}

fn chat_index(all: &[ChatMessage]) -> HashMap<String, &ChatMessage> {
    all.iter().map(|m| (m.id.clone(), m)).collect()
}

fn chat_dto(inner: &Inner, view: &team::TeamView, m: ChatMessage, idx: &HashMap<String, &ChatMessage>) -> ChatDto {
    let member_name = |n: &[u8; 32]| view.member(n).map(|x| x.name.clone()).unwrap_or_else(|| "Bir üye".into());
    let name = member_name(&m.from);
    let me = inner.me();
    let mine = m.from == me;
    let my_name = view.member(&me).map(|x| x.name.as_str()).unwrap_or("");
    let mentions_me = !mine && !m.deleted && team::mentions(&m.text, my_name);
    let reply = m.reply_to.as_ref().map(|rid| match idx.get(rid) {
        Some(r) if !r.deleted => {
            let base = if r.text.is_empty() { r.attachment.as_ref().map(|a| a.name.clone()).unwrap_or_default() } else { r.text.clone() };
            ReplyDto { id: rid.clone(), name: member_name(&r.from), text: base.chars().take(140).collect(), missing: false }
        }
        Some(r) => ReplyDto { id: rid.clone(), name: member_name(&r.from), text: String::new(), missing: true },
        None => ReplyDto { id: rid.clone(), name: String::new(), text: String::new(), missing: true },
    });
    let reactions = m
        .reactions
        .iter()
        .map(|(e, people)| ReactionDto { emoji: e.clone(), count: people.len(), mine: people.contains(&me), names: people.iter().map(&member_name).collect() })
        .collect();
    ChatDto {
        id: m.id,
        from: team::hex(&m.from),
        name,
        mine,
        at: m.at,
        text: m.text,
        attachment: m.attachment,
        mentions_me,
        reply,
        edited_at: m.edited_at,
        deleted: m.deleted,
        reactions,
    }
}

fn new_folder(cfg: FolderConfig, store: Store, ign: IgnoreMatcher, internal: bool, name: String) -> Folder {
    Folder {
        id: cfg.id,
        root: cfg.path.clone(),
        name,
        internal,
        store: AsyncMutex::new(store),
        ign: Mutex::new(ign),
        sw: SelfWrites::default(),
        st: Mutex::new(FState {
            debounce: Debouncer::new(Duration::from_secs(cfg.debounce_secs), Duration::from_secs(cfg.max_wait_secs)),
            cfg,
            pending: HashSet::new(),
            unsynced: HashSet::new(),
            counts: HashMap::new(),
            noisy_reported: HashSet::new(),
            conflict: None,
            dirty: true,
            manual: false,
            manual_window: None,
            skipped: Vec::new(),
            retry_at: None,
            last_attempt: None,
            last_activity: Instant::now(),
            last_maintenance: Instant::now(),
            applied_keep: None,
            seen_gen: u64::MAX,
            backoff: ABORT_RETRY,
            aborts_in_row: 0,
            in_waiting: HashSet::new(),
            rescan: false,
        }),
        wake: Notify::new(),
        alive: AtomicBool::new(true),
        _watcher: Mutex::new(None),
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
        if is_ignore_file(&rel) {
            let _ = f.ign.lock().unwrap().reload();
            // Kurallar değişti: artık dahil olan dosyalar da kaydedilsin.
            let mut st = f.st.lock().unwrap();
            st.rescan = true;
            st.debounce.on_change(Instant::now());
            drop(st);
            f.wake.notify_one();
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
        let (noisy, first_change) = {
            let mut st = f.st.lock().unwrap();
            let first = st.pending.is_empty();
            st.pending.insert(rel.clone());
            st.debounce.on_change(now);
            st.last_activity = now;
            let e = st.counts.entry(rel.clone()).or_insert((0, now));
            if now.duration_since(e.1) > NOISY_WINDOW {
                *e = (0, now);
            }
            e.0 += 1;
            let noisy = e.0 >= NOISY_COUNT;
            (noisy && st.noisy_reported.insert(rel.clone()), first)
        };
        if noisy {
            inner.emit(EngineEvent::NoisyFile { folder: f.id, path: rel });
        }
        if first_change {
            // Üyeler "üzerinde çalışıyor" bilgisini erken görsün.
            inner.presence_wake.notify_one();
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
    if !f.internal && !inner.can_edit_me() {
        // Değiştirme iznimiz yok: değişikliği kaydetmiyoruz, dosyayı ekipteki hâline döndürüyoruz.
        // Kullanıcının yazdığı kaybolmasın diye önce yanına kopya olarak saklanıyor.
        let store = f.store.lock().await;
        let res = blocking(|| revert_local(&store, &f.sw, &paths, rescan));
        drop(store);
        match res {
            Ok((reverted, copies)) if !reverted.is_empty() => {
                inner.emit(EngineEvent::ReadOnlyReverted { folder: f.id, paths: reverted, copies });
            }
            Ok(_) => {}
            Err(e) => inner.set_state(f, FolderState::Error { message: format!("salt okunur geri alma: {e}") }),
        }
        return;
    }
    let mut store = f.store.lock().await;
    let res = {
        let author = inner.author();
        // Büyük dosyaları okumak/özetlemek uzun sürebilir: ağ ve diğer klasörler beklemesin.
        blocking(|| {
            let ign = f.ign.lock().unwrap();
            if rescan {
                store.commit_full_scan(&ign, &author)
            } else {
                store.commit_paths(&paths, &ign, &author)
            }
        })
    };
    report_skipped(inner, f, store.skipped(), res.is_ok());
    match res {
        Ok(Some(_)) => {
            {
                let mut st = f.st.lock().unwrap();
                st.dirty = true;
                st.unsynced.extend(paths.iter().cloned());
            }
            for p in store.large_files(&paths, LARGE_FILE_BYTES) {
                inner.emit(EngineEvent::LargeFile { folder: f.id, path: p });
            }
        }
        Ok(None) => {}
        Err(e) => {
            // Yolları kaybetme; bir sonraki turda tekrar denenir.
            {
                let mut st = f.st.lock().unwrap();
                st.pending.extend(paths);
                st.rescan |= rescan;
            }
            inner.set_state(f, FolderState::Error { message: format!("kayıt hatası: {e}") });
        }
    }
}

/// Diskteki dosya depodaki nesneyle aynı mı. Eskiden ikisi de baştan sona belleğe okunup karşılaştırılıyordu
/// (400 MB'lık dosyada 800 MB); şimdi boy nesnenin başlığından, içerik dosyanın git özetinden (akıtarak).
fn ayni_icerik(m: &std::fs::Metadata, abs: &Path, odb: &git2::Odb, id: git2::Oid) -> bool {
    let Ok((boy, _)) = odb.read_header(id) else { return false };
    m.len() == boy as u64 && git2::Oid::hash_file(git2::ObjectType::Blob, abs).map(|h| h == id).unwrap_or(false)
}

/// Seçici senkronda geri alınan yolları HEAD'deki hâliyle yazar. Eksik dosyalar yazılır; mevcut ve farklı
/// olanlar yalnızca dışarıda bırakıldıktan sonra burada değiştirilmemişse güncellenir.
fn materialize(store: &Store, sw: &SelfWrites, items: &[crate::config::LocalExclude]) -> Result<()> {
    let Some(head) = store.head() else { return Ok(()) };
    let repo = store.repo();
    let tree = repo.find_commit(head)?.tree()?;
    let root = store.root().to_path_buf();
    let mut todo: Vec<(String, git2::Oid, i64, bool)> = Vec::new();
    tree.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
        if e.kind() != Some(git2::ObjectType::Blob) {
            return git2::TreeWalkResult::Ok;
        }
        let rel = format!("{dir}{}", e.name().unwrap_or(""));
        if let Some(x) = items.iter().find(|x| crate::ignore::locally_excluded(std::slice::from_ref(&x.path), Path::new(&rel))) {
            todo.push((rel, e.id(), x.at, e.filemode() as u32 == crate::writer::EXEC_MODE));
        }
        git2::TreeWalkResult::Ok
    })?;
    let odb = repo.odb()?;
    for (rel, oid, at, exec) in todo {
        if crate::writer::validate_path(Path::new(&rel)).is_err() || store.is_local_excluded(Path::new(&rel)) {
            continue;
        }
        let abs = root.join(&rel);
        if let Ok(m) = std::fs::metadata(&abs) {
            if !m.is_file() || ayni_icerik(&m, &abs, &odb, oid) {
                continue;
            }
            let modified = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(i64::MAX);
            if modified > at {
                // Dışarıdayken burada değiştirilmiş: kullanıcının değişikliği olarak kalsın.
                continue;
            }
        }
        let blob = repo.find_blob(oid)?;
        let data = blob.content();
        if let Some(dir) = abs.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::space::ensure(&root, data.len() as u64)?;
        sw.record(Path::new(&rel), blake3::hash(data).into());
        // Geçici dosya ".rustsync-tmp-" ile başlıyor ki senkron görmesin. Eskiden "rapor.rustsync-tmp" gibi
        // uzantısı değişmiş bir ad kullanılıyordu: hariç tutma kuralına uymuyordu, taşıma başarısız olursa
        // klasörde kalıp ekibe bile gidebiliyordu.
        let tmp = crate::writer::write_temp(abs.parent().unwrap_or(&root), data)?;
        if exec {
            crate::writer::set_exec(&tmp, true);
        }
        if let Ok(m) = std::fs::metadata(&abs) {
            let mut p = m.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            p.set_readonly(false);
            let _ = std::fs::set_permissions(&abs, p);
        }
        if let Err(e) = std::fs::rename(&tmp, &abs) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
    }
    Ok(())
}

/// Klasördeki bütün dosyaların salt okunur özniteliğini ayarlar (`keep`: dokunulmayacak göreli yollar).
/// Uygulamanın kendi klasörleri (.rustsync gibi) ve bağlantılar atlanır.
fn set_readonly_tree(root: &Path, dir: &Path, on: bool, keep: &HashSet<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(".rustsync") || name == ".git" {
            continue;
        }
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() {
            set_readonly_tree(root, &p, on, keep);
        } else if t.is_file() {
            let rel = p.strip_prefix(root).map(crate::store::git_path).unwrap_or_default();
            if !rel.is_empty() && !keep.contains(&rel) {
                set_readonly(root, &rel, on);
            }
        }
    }
}

/// Değiştirme izni olmayan cihazda yerel değişiklikleri geri alır: dosya ekipteki son hâline (HEAD) döner;
/// kullanıcının değiştirdiği hâl "ad (senin değişikliğin).uzantı" olarak yanında kalır. Ekipte olmayan yeni
/// dosyalara dokunulmaz (zaten gönderilmiyorlar). (geri alınanlar, kopyalar) döner.
fn revert_local(store: &Store, sw: &SelfWrites, paths: &[PathBuf], rescan: bool) -> Result<(Vec<String>, Vec<String>)> {
    let Some(head) = store.head() else { return Ok((vec![], vec![])) };
    let repo = store.repo();
    let tree = repo.find_commit(head)?.tree()?;
    let odb = repo.odb()?;
    let root = store.root().to_path_buf();
    let mut todo: Vec<String> = Vec::new();
    if rescan {
        tree.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
            if e.kind() == Some(git2::ObjectType::Blob) {
                todo.push(format!("{dir}{}", e.name().unwrap_or("")));
            }
            git2::TreeWalkResult::Ok
        })?;
    } else {
        todo.extend(paths.iter().map(|p| crate::store::git_path(p.strip_prefix(&root).unwrap_or(p))));
    }
    let (mut reverted, mut copies) = (Vec::new(), Vec::new());
    for rel in todo {
        if rel.is_empty() || crate::writer::validate_path(Path::new(&rel)).is_err() || store.is_local_excluded(Path::new(&rel)) {
            continue;
        }
        let Ok(entry) = tree.get_path(Path::new(&rel)) else { continue };
        if entry.kind() != Some(git2::ObjectType::Blob) {
            continue;
        }
        let abs = root.join(&rel);
        match std::fs::symlink_metadata(&abs) {
            Ok(m) if m.is_file() => {
                if ayni_icerik(&m, &abs, &odb, entry.id()) {
                    continue;
                }
                // Kullanıcının hâlini sakla.
                let name = abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let p = Path::new(&name);
                let backup = match (p.file_stem().and_then(|x| x.to_str()), p.extension().and_then(|x| x.to_str())) {
                    (Some(st), Some(e)) if !st.is_empty() => format!("{st} (senin değişikliğin).{e}"),
                    _ => format!("{name} (senin değişikliğin)"),
                };
                let dir = abs.parent().unwrap_or(&root);
                let dest = crate::remote::free_name(dir, &backup)?;
                let mut perm = m.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                let _ = std::fs::set_permissions(&abs, perm);
                std::fs::rename(&abs, &dest)?;
                copies.push(dest.strip_prefix(&root).map(crate::store::git_path).unwrap_or_default());
            }
            Ok(_) => continue, // klasör ya da bağlantı olmuş: dokunmuyoruz
            Err(_) => {}       // silinmiş: geri koyacağız
        }
        let blob = repo.find_blob(entry.id())?;
        let data = blob.content();
        if let Some(dir) = abs.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::space::ensure(&root, data.len() as u64)?;
        sw.record(Path::new(&rel), blake3::hash(data).into());
        let tmp = crate::writer::write_temp(abs.parent().unwrap_or(&root), data)?;
        if entry.filemode() as u32 == crate::writer::EXEC_MODE {
            crate::writer::set_exec(&tmp, true);
        }
        if let Err(e) = std::fs::rename(&tmp, &abs) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        set_readonly(&root, &rel, true);
        reverted.push(rel);
    }
    Ok((reverted, copies))
}

/// Kilitli dosyanın salt okunur özniteliğini ayarlar (dosya yoksa ya da klasörse dokunmaz).
fn set_readonly(root: &Path, rel: &str, on: bool) {
    if crate::writer::validate_path(Path::new(rel)).is_err() || rel.is_empty() {
        return;
    }
    let abs = root.join(rel);
    let Ok(m) = std::fs::metadata(&abs) else { return };
    if !m.is_file() || m.permissions().readonly() == on {
        return;
    }
    let mut p = m.permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    p.set_readonly(on);
    let _ = std::fs::set_permissions(&abs, p);
}

/// Çok iş parçacıklı çalışma zamanında ağır, bekleten işi zaman uyumsuz iş parçacığından çıkarır.
pub(crate) fn blocking<R>(f: impl FnOnce() -> R) -> R {
    match tokio::runtime::Handle::try_current() {
        Ok(h) if h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(f),
        _ => f(),
    }
}

/// Okunamayan dosyaları bildirir ve bir süre sonra yeniden denenmek üzere sıraya koyar.
fn report_skipped(inner: &Inner, f: &Folder, now: Vec<crate::store::Skipped>, committed: bool) {
    if !committed {
        return;
    }
    let changed = {
        let mut st = f.st.lock().unwrap();
        let changed = st.skipped != now;
        st.skipped = now.clone();
        changed
    };
    if changed {
        inner.emit(EngineEvent::Skipped { folder: f.id, files: now.clone() });
    }
    if now.is_empty() {
        return;
    }
    let Ok(f) = inner.folder(f.id) else { return };
    let paths: Vec<PathBuf> = now.into_iter().map(|s| s.path).collect();
    tokio::spawn(async move {
        tokio::time::sleep(SKIPPED_RETRY).await;
        if !f.alive.load(Ordering::SeqCst) {
            return;
        }
        {
            let mut st = f.st.lock().unwrap();
            st.pending.extend(paths);
            st.debounce.on_change(Instant::now());
            // Kullanıcı az önce Senkronla'ya bastıysa (elle mod), bekleyen dosya hazır olunca o da gitsin.
            if st.manual_window.is_some_and(|t| Instant::now() < t) {
                st.manual = true;
            }
        }
        f.wake.notify_one();
    });
}

/// Duraklatmayı bitirir ve klasörleri uyandırır (çevrim içi üyelerle hemen senkronlansın).
fn resume_now(inner: &Inner) -> Result<()> {
    inner.pause_gen.fetch_add(1, Ordering::SeqCst);
    let was = inner.pause_until.swap(0, Ordering::SeqCst) != 0;
    {
        let mut s = inner.settings.lock().unwrap();
        if s.paused_until.is_some() {
            s.paused_until = None;
            drop(s);
            inner.save_settings()?;
        }
    }
    if !was {
        return Ok(());
    }
    for f in inner.all_folders() {
        if f.internal {
            continue;
        }
        let mut st = f.st.lock().unwrap();
        if st.cfg.auto_sync {
            st.manual = true;
        }
        drop(st);
        f.wake.notify_one();
    }
    inner.emit(EngineEvent::PauseChanged { paused: false, until: None });
    Ok(())
}

/// Süreli duraklatma dolunca senkronu kendiliğinden sürdürür. Duraklatma değişirse eski zamanlayıcı biter.
fn spawn_pause_timer(inner: &Arc<Inner>) {
    let gen = inner.pause_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let until = inner.pause_until.load(Ordering::SeqCst);
    if until == 0 || until == i64::MAX {
        return;
    }
    let weak = Arc::downgrade(inner);
    tokio::spawn(async move {
        loop {
            let left = until - now_secs();
            if left <= 0 {
                break;
            }
            // Bilgisayar uykudan dönünce saat ileri atlamış olabilir: uzun uyku yerine dakikada bir bakılır.
            tokio::time::sleep(Duration::from_secs(left.clamp(1, 60) as u64)).await;
            let Some(inner) = weak.upgrade() else { return };
            if inner.pause_gen.load(Ordering::SeqCst) != gen || inner.closed.load(Ordering::SeqCst) {
                return;
            }
        }
        let Some(inner) = weak.upgrade() else { return };
        if inner.pause_gen.load(Ordering::SeqCst) == gen && !inner.closed.load(Ordering::SeqCst) {
            let _ = resume_now(&inner);
        }
    });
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
            let auto = inner.auto_on(&f, &st);
            // Elle senkron penceresi açıkken de yeniden denenir: iki taraf aynı anda "Senkronla"ya basınca
            // bağlantılar çakışıp ikisi de düşebilir; tekrar denenmezse dosyalar hiç geçmez.
            let window = st.manual_window.is_some_and(|t| now < t);
            let periodic = (st.dirty && auto).then(|| st.last_attempt.map(|t| t + PERIODIC).unwrap_or(now));
            [st.debounce.deadline(), st.retry_at.filter(|_| auto || window), periodic].into_iter().flatten().min()
        };
        match wake_at {
            Some(at) => tokio::select! {
                _ = f.wake.notified() => {}
                _ = tokio::time::sleep_until(at.into()) => {}
            },
            None => f.wake.notified().await,
        }
        if !f.alive.load(Ordering::SeqCst) {
            return;
        }
        let now = Instant::now();
        let (fire, manual, periodic_due, retry_due, remaining, auto, window) = {
            let mut st = f.st.lock().unwrap();
            let window = st.manual_window.is_some_and(|t| now < t);
            let fire = st.debounce.poll(now);
            let manual = std::mem::take(&mut st.manual);
            let periodic_due = st.dirty && st.last_attempt.map(|t| now >= t + PERIODIC).unwrap_or(true);
            let retry_due = st.retry_at.map(|t| now >= t).unwrap_or(false);
            if retry_due {
                st.retry_at = None;
            }
            (fire, manual, periodic_due, retry_due, st.debounce.remaining(now), inner.auto_on(&f, &st), window)
        };
        if fire || manual {
            commit_pending(&inner, &f).await;
        }
        let dirty = f.st.lock().unwrap().dirty;
        if manual || (auto && (periodic_due || (dirty && (fire || retry_due)))) || (!auto && window && dirty && retry_due) {
            sync_out(&inner, &f, dirty || manual).await;
        } else if let Some(r) = remaining.filter(|_| f.internal || !inner.paused()) {
            inner.set_state(&f, FolderState::Waiting { remaining_secs: r.as_secs() });
        } else if !auto {
            let pending = dirty || !f.st.lock().unwrap().pending.is_empty();
            inner.set_state(&f, inner.idle_state(&f, pending));
        }
        maybe_maintain(&inner, &f).await;
    }
}

/// Üyelerin durumu: her dakika ve kendi durumumuz değişince (en sık 5 sn'de bir).
/// Bilgisayar uykudan uyandı mı? Uyurken hiçbir şey çalışmıyor; uyanınca durum turu bir dakikaya kadar
/// beklenip üyelerin bu arada yaptıkları değişiklikler o kadar geç geliyordu (karşı taraf da bize gönderemeyip
/// artan beklemeyle sırasını bekliyordu). Duvar saati 10 sn'lik beklemeden çok daha fazla ilerlediyse
/// uyanmışız demektir: ağı tazele, üyelere hemen haber ver, otomatik klasörler senkronlansın.
async fn wake_watch(inner: std::sync::Weak<Inner>) {
    let mut last = std::time::SystemTime::now();
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let Some(inner) = inner.upgrade() else { return };
        if inner.closed.load(Ordering::SeqCst) {
            return;
        }
        let now = std::time::SystemTime::now();
        let gap = now.duration_since(last).unwrap_or_default();
        last = now;
        if gap > Duration::from_secs(40) {
            inner.net.network_changed().await;
            announce_now(&inner);
            inner.presence_wake.notify_one();
            inner.on_came_online();
        }
    }
}

async fn presence_loop(inner: Arc<Inner>) {
    let mut last = Instant::now() - PRESENCE_EVERY;
    loop {
        if inner.closed.load(Ordering::SeqCst) {
            return;
        }
        let gap = last.elapsed();
        if gap < PRESENCE_MIN_GAP {
            tokio::time::sleep(PRESENCE_MIN_GAP - gap).await;
        }
        last = Instant::now();
        for p in inner.net.peers() {
            let inner2 = inner.clone();
            tokio::spawn(async move {
                let reply = exchange_presence(&inner2, p.node_id).await;
                let came = inner2.set_peer_online(p.node_id, reply.is_some());
                if let Some(m) = reply {
                    inner2.apply_presence(p.node_id, m);
                }
                if came {
                    inner2.on_came_online();
                }
            });
        }
        tokio::select! {
            _ = tokio::time::sleep(PRESENCE_EVERY) => {}
            _ = inner.presence_wake.notified() => {}
        }
    }
}

/// Durum turunu beklemeden bütün üyelerle durum alışverişi (karşı taraf da bizimkini hemen öğrenir).
fn announce_now(inner: &Arc<Inner>) {
    let inner = inner.clone();
    tokio::spawn(async move {
        let one = |id: [u8; 32]| {
            let inner = inner.clone();
            tokio::spawn(async move {
                let reply = exchange_presence(&inner, id).await;
                let ok = reply.is_some();
                let came = inner.set_peer_online(id, ok);
                if let Some(m) = reply {
                    inner.apply_presence(id, m);
                }
                if came {
                    inner.on_came_online();
                }
                ok
            })
        };
        let tasks: Vec<_> = inner.net.peers().into_iter().map(|p| (p.node_id, one(p.node_id))).collect();
        let mut failed = Vec::new();
        let mut any_ok = false;
        for (id, t) in tasks {
            match t.await {
                Ok(true) => any_ok = true,
                _ => failed.push(id),
            }
        }
        // Ulaşamadığımız üyenin adresini ulaştığımız üyelerin cevabından yeni öğrenmiş olabiliriz
        // (yeni katılan üye): bir kez daha deneyelim, yoksa bir sonraki tura kadar "çevrim dışı" kalıyor.
        if any_ok {
            for id in failed {
                let _ = one(id).await;
            }
        }
    });
}

async fn exchange_presence(inner: &Inner, peer: [u8; 32]) -> Option<Msg> {
    let res = tokio::time::timeout(Duration::from_secs(15), async {
        let mut s = inner.net.connect_to(&peer, Uuid::nil(), "").await?;
        send(&mut s, &inner.my_presence()).await?;
        let reply = recv(&mut s).await?;
        s.close().await;
        anyhow::Ok(reply)
    })
    .await;
    match res {
        Ok(Ok(m)) => Some(m),
        _ => None,
    }
}

async fn maybe_maintain(inner: &Inner, f: &Folder) {
    // Ekip alanı (sohbet, üyeler) her zaman son 10 sürümle sınırlı: eski hâllerin değeri yok.
    let keep = if f.internal {
        Some(10)
    } else if inner.prune_due.load(Ordering::SeqCst) != f.st.lock().unwrap().seen_gen || f.st.lock().unwrap().last_maintenance.elapsed() > PRUNE_EVERY {
        f.st.lock().unwrap().seen_gen = inner.prune_due.load(Ordering::SeqCst);
        inner.team_folder().and_then(|t| team::read_view(&t.root).settings.keep_versions)
    } else {
        f.st.lock().unwrap().applied_keep
    };
    let due = {
        let st = f.st.lock().unwrap();
        let idle = st.last_activity.elapsed();
        // Ayar değiştiyse bir dakikalık sessizlikten sonra hemen, yoksa günde bir boşta.
        (idle > MAINTENANCE_IDLE && st.last_maintenance.elapsed() > PRUNE_EVERY)
            || (keep.is_some() && keep != st.applied_keep && idle > Duration::from_secs(60))
    };
    if !due {
        return;
    }
    if let Ok(mut store) = f.store.try_lock() {
        let _ = blocking(|| store.maintenance());
        if let Some(k) = keep {
            let now = now_secs();
            if let Ok(r) = blocking(|| store.prune(k.max(MIN_KEEP_VERSIONS), now)) {
                if r.removed > 0 && !f.internal {
                    inner.emit(EngineEvent::Pruned { folder: f.id, removed: r.removed, freed_bytes: r.freed_bytes });
                }
            }
        }
        let mut st = f.st.lock().unwrap();
        st.last_maintenance = Instant::now();
        st.applied_keep = keep;
    }
}

/// Sonuçları birleştirmek için öncelik (büyük olan kazanır).
fn rank(s: &FolderState) -> u8 {
    match s {
        FolderState::Conflict { .. } => 9,
        FolderState::Pending { .. } => 8,
        FolderState::DiskFull { .. } | FolderState::Error { .. } => 7,
        FolderState::Waiting { .. } => 6,
        FolderState::PeerConflict => 5,
        FolderState::Manual { .. } | FolderState::Paused { .. } | FolderState::WaitingWifi { .. } => 4,
        FolderState::Synced { .. } => 3,
        FolderState::Syncing => 2,
        FolderState::PeerOffline => 1,
        FolderState::Idle => 0,
    }
}

async fn sync_out(inner: &Arc<Inner>, f: &Arc<Folder>, wants: bool) {
    f.st.lock().unwrap().last_attempt = Some(Instant::now());
    let targets = inner.targets(f);
    if targets.is_empty() {
        let any_peer = !inner.net.peers().is_empty();
        let no_conflict = f.st.lock().unwrap().conflict.is_none();
        if no_conflict {
            inner.set_state(f, if any_peer { FolderState::PeerOffline } else { FolderState::Idle });
        }
        return;
    }
    let mut best: Option<FolderState> = None;
    let mut all_ok = true;
    for peer in targets {
        // Bu üyenin hangi klasörlerde olduğunu henüz bilmiyorsak (bağlantı yeni, durum alışverişi olmadı)
        // önce soralım: klasörde olmayan birine oturum açınca "early eof" hatası klasörü bir an hatalı
        // gösteriyor, bekleme süresini de büyütüp asıl üyeye gidişi geciktiriyordu.
        if !f.internal && inner.peers.lock().unwrap().get(&peer).is_none_or(|e| e.name.is_none()) {
            let reply = exchange_presence(inner, peer).await;
            let came = inner.set_peer_online(peer, reply.is_some());
            match reply {
                Some(m) => inner.apply_presence(peer, m),
                None => {
                    all_ok = false;
                    continue;
                }
            }
            if came {
                inner.on_came_online();
            }
            if !inner.peers.lock().unwrap().get(&peer).is_some_and(|e| e.folders.contains(&f.id)) {
                continue;
            }
        }
        let stream = match inner.net.connect_to(&peer, f.id, &f.name).await {
            Ok(s) => s,
            Err(_) => {
                inner.set_peer_online(peer, false);
                all_ok = false;
                continue;
            }
        };
        if inner.set_peer_online(peer, true) {
            inner.on_came_online();
        }
        let (state, ok) = {
            let mut store = f.store.lock().await;
            run_and_handle(inner, f, &mut store, stream, wants, false).await
        };
        // Karşılıklı aynı anda bağlandık, karşı taraf bizimkini bıraktı ve onun oturumu bizde sırada:
        // bu bir hata değil, birazdan o oturumla senkronlanıyoruz. Klasör bir an "hata" göstermesin.
        let state = match state {
            FolderState::Error { .. } if f.st.lock().unwrap().in_waiting.contains(&peer) => FolderState::Syncing,
            s => s,
        };
        all_ok &= ok;
        if best.as_ref().is_none_or(|b| rank(&state) > rank(b)) {
            best = Some(state);
        }
    }
    if all_ok {
        let mut st = f.st.lock().unwrap();
        st.dirty = false;
        st.unsynced.clear();
        st.backoff = ABORT_RETRY;
        st.aborts_in_row = 0;
    }
    let (no_conflict, auto) = {
        let st = f.st.lock().unwrap();
        (st.conflict.is_none(), inner.auto_on(f, &st))
    };
    let state = match best {
        Some(FolderState::Synced { .. }) if !auto => inner.idle_state(f, false),
        Some(s) => s,
        None if no_conflict => FolderState::PeerOffline,
        None => return,
    };
    inner.set_state(f, state);
    inner.presence_wake.notify_one();
}

/// Bir oturumu çalıştırır ve sonucu klasör durumuna yansıtır. (durum, başarılı mı) döner.
async fn run_and_handle(
    inner: &Arc<Inner>,
    f: &Arc<Folder>,
    store: &mut Store,
    mut stream: NetStream,
    wants: bool,
    incoming: bool,
) -> (FolderState, bool) {
    let (paused, auto) = {
        let st = f.st.lock().unwrap();
        let window = st.manual_window.is_some_and(|t| Instant::now() < t);
        (st.conflict.is_some(), inner.auto_on(f, &st) || window)
    };
    if !paused {
        inner.set_state(f, FolderState::Syncing);
    }
    // Arayüze dosya bazında "yükleniyor / yüklendi" diyebilmek için oturumdan önceki hâl.
    let head_before = store.head();
    let sending: Vec<String> = if f.internal {
        vec![]
    } else {
        let mut v: Vec<String> = f.st.lock().unwrap().unsynced.iter().map(|p| crate::store::git_path(p)).collect();
        v.sort();
        v
    };
    if !paused && !sending.is_empty() {
        let (paths, more) = cap_list(sending.clone());
        inner.emit(EngineEvent::Uploading { folder: f.id, paths, more });
    }
    // Ekip alanında herkes kendi dosyasını yazıyor (sohbet, üyelik); izinler sadece klasörler için.
    let (readonly_peers, me_readonly) = if f.internal { (HashSet::new(), false) } else { inner.edit_rights() };
    let res = {
        let side = Side {
            store: &mut *store,
            folder: f.id,
            node: inner.net.node_id(),
            wants_sync: wants,
            author: inner.author(),
            self_writes: &f.sw,
            paused_for_conflict: paused,
            // Otomatik senkron kapalıysa dışarıdan başlatılan oturum hiçbir şey değiştiremez.
            manual_paused: incoming && !auto,
            readonly_peers,
            me_readonly,
        };
        // İlerleme en fazla ~4 kez/sn bildirilir.
        let last = Mutex::new(Instant::now() - Duration::from_secs(1));
        let (folder, emitter) = (f.id, inner.events.clone());
        let progress: crate::protocol::ProgressFn = Arc::new(move |t| {
            let mut l = last.lock().unwrap();
            if l.elapsed() >= Duration::from_millis(250) {
                *l = Instant::now();
                let _ = emitter.try_send(EngineEvent::Progress { folder, transfer: t });
            }
        });
        tokio::time::timeout(SESSION_TIMEOUT, crate::session::run_session_with(side, &mut stream, (!f.internal).then_some(progress))).await
    };
    stream.close().await;
    let out = match res {
        Ok(r) => r,
        Err(_) => Err(anyhow::anyhow!("senkron zaman aşımına uğradı")),
    };
    let synced = matches!(out, Ok(SessionOutcome::Synced { .. }));
    let result = handle_outcome(inner, f, store, out);
    if synced && !f.internal {
        let received = received_paths(store, head_before);
        let (sent, sent_more) = cap_list(sending);
        let (received, received_more) = cap_list(received);
        inner.emit(EngineEvent::Delivered { folder: f.id, sent, sent_more, received, received_more });
    } else if !paused && !sending.is_empty() {
        // Gönderilemedi (karşı taraf elle modda, çakışma vb.): "yükleniyor" yazısı askıda kalmasın.
        inner.emit(EngineEvent::Delivered { folder: f.id, sent: vec![], sent_more: 0, received: vec![], received_more: 0 });
    }
    result
}
/// Arayüze giden listeler kısa kalsın (binlerce dosyalık ilk senkronda bellek ve kanal şişmesin).
fn cap_list(mut v: Vec<String>) -> (Vec<String>, usize) {
    const MAX: usize = 50;
    let more = v.len().saturating_sub(MAX);
    v.truncate(MAX);
    (v, more)
}

/// Oturum boyunca karşıdan gelip bu bilgisayarda değişen dosyalar.
fn received_paths(store: &Store, before: Option<Oid>) -> Vec<String> {
    let Some(after) = store.head() else { return vec![] };
    if Some(after) == before {
        return vec![];
    }
    let tree = |id: Oid| store.repo().find_commit(id).and_then(|c| c.tree()).ok();
    let Some(new) = tree(after) else { return vec![] };
    let old = before.and_then(tree);
    let mut v: Vec<String> = store
        .changes_between(old.as_ref(), &new)
        .map(|c| c.into_iter().map(|c| crate::store::git_path(&c.path)).collect())
        .unwrap_or_default();
    v.sort();
    v.dedup();
    v
}

fn handle_outcome(inner: &Inner, f: &Folder, store: &mut Store, out: Result<SessionOutcome>) -> (FolderState, bool) {
    let now = Instant::now();
    let ok = matches!(
        out,
        Ok(SessionOutcome::Synced { .. }) | Ok(SessionOutcome::NothingToDo) | Ok(SessionOutcome::PeerManual)
    );
    let state = match out {
        Ok(SessionOutcome::Synced { .. }) | Ok(SessionOutcome::NothingToDo) => FolderState::Synced { at: now_secs() },
        // Birlikte düzenlenen dosyada, iki tarafı da oturumda yazılmış sürümler olan çakışma (yazıcı
        // değişirken olur): içerik zaten ortak belgede, bizimkiyle çöz; yazıcı belgenin son halini yazar.
        Ok(SessionOutcome::Conflicted { theirs, conflicts }) if !f.internal && inner.coedit.covers(f.id, &conflicts) => {
            let res: Vec<(PathBuf, Resolution)> = conflicts.iter().map(|c| (c.path.clone(), Resolution::KeepOurs)).collect();
            let applied = store
                .resolve(theirs, &res, &inner.author())
                .and_then(|m| checkout(store, m, &f.sw))
                .map(|r| r == ApplyResult::Done)
                .unwrap_or(false);
            let mut st = f.st.lock().unwrap();
            st.dirty = true;
            if applied {
                st.retry_at = Some(now + ABORT_RETRY);
            } else {
                st.rescan = true;
                st.manual = true;
                st.retry_at = Some(now + st.backoff);
                st.backoff = (st.backoff * 2).min(MAX_BACKOFF);
            }
            FolderState::Syncing
        }
        Ok(SessionOutcome::Conflicted { theirs, conflicts }) if f.internal => {
            // Takım alanı: kayıpsız otomatik çözüm, sonra tekrar gönder.
            let res = lossless_resolution(&conflicts);
            let applied = store
                .resolve(theirs, &res, &inner.author())
                .and_then(|m| checkout(store, m, &f.sw))
                .map(|r| r == ApplyResult::Done)
                .unwrap_or(false);
            let mut st = f.st.lock().unwrap();
            st.dirty = true;
            if applied {
                st.retry_at = Some(now + ABORT_RETRY);
            } else {
                // Disk HEAD'den farklı (ör. yarım kalmış bir yazma): önce diskteki hâli kaydet, sonra artan beklemeyle dene.
                st.rescan = true;
                st.manual = true;
                let jitter = Duration::from_millis(rand::random::<u64>() % 1500);
                st.retry_at = Some(now + st.backoff + jitter);
                st.backoff = (st.backoff * 2).min(MAX_BACKOFF);
            }
            FolderState::Syncing
        }
        Ok(SessionOutcome::Conflicted { theirs, conflicts }) => {
            f.st.lock().unwrap().conflict = Some((theirs, conflicts.clone()));
            FolderState::Conflict { conflicts }
        }
        Ok(SessionOutcome::Paused) => {
            let st = f.st.lock().unwrap();
            match &st.conflict {
                Some((_, c)) => FolderState::Conflict { conflicts: c.clone() },
                None => FolderState::Manual { pending: st.dirty },
            }
        }
        Ok(SessionOutcome::PeerPaused) => FolderState::PeerConflict,
        Ok(SessionOutcome::ReadOnly) => {
            // Bu cihazda eskiden (izin varken) yapılıp gönderilmemiş değişiklikler var; ekip artık almıyor.
            // Hiçbir şey silinmiyor, bu cihazın geçmişinde duruyor.
            let mut st = f.st.lock().unwrap();
            st.retry_at = Some(now + MAX_BACKOFF);
            FolderState::Error {
                message: "Bu klasörde dosya değiştirme iznin yok; bu cihazdaki değişiklikler ekibe gönderilmedi (Geçmiş'te duruyor).".into(),
            }
        }
        // Karşıda otomatik senkron kapalı: bu üye kendisi senkronlayınca alacak.
        Ok(SessionOutcome::PeerManual) => FolderState::Synced { at: now_secs() },
        Ok(SessionOutcome::Aborted { .. }) => {
            let mut st = f.st.lock().unwrap();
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
            let mut st = f.st.lock().unwrap();
            st.dirty = true;
            st.retry_at = Some(now + PENDING_RETRY);
            FolderState::Pending { paths }
        }
        Err(e) if crate::space::disk_full(&e).is_some() => {
            // Disk dolu: geri çekilme süresini büyütmeden dakikada bir bakalım; yer açılınca hemen devam etsin.
            let d = crate::space::disk_full(&e).unwrap();
            let mut st = f.st.lock().unwrap();
            st.retry_at = Some(now + DISK_FULL_RETRY);
            st.dirty = true;
            FolderState::DiskFull { need: d.need, free: d.free }
        }
        Err(e) => {
            let mut st = f.st.lock().unwrap();
            // Çakışan eşzamanlı bağlantılar burada biter; kısa ve rastgele bir gecikmeyle tekrar dene.
            let jitter = Duration::from_millis(rand::random::<u64>() % 1500);
            st.retry_at = Some(now + st.backoff + jitter);
            st.backoff = (st.backoff * 2).min(MAX_BACKOFF);
            st.dirty = true;
            FolderState::Error { message: e.to_string() }
        }
    };
    if f.internal {
        after_team_sync(inner);
    } else {
        // Uzaktan gelen yazma dosyayı yeniden yazılabilir bırakmış olabilir: kilidi tekrar uygula.
        inner.apply_locks();
        inner.apply_view_only(Some(f.id));
    }
    (state, ok)
}

/// Takım alanı değiştiyse: izinli cihazlar, arayüz ve yeni sohbet mesajları.
fn after_team_sync(inner: &Inner) {
    inner.refresh_peers();
    inner.apply_locks();
    inner.apply_view_only(None);
    inner.emit(EngineEvent::TeamChanged);
    let Some(t) = inner.team_folder() else { return };
    let view = team::read_view(&t.root);
    let me = inner.me();
    let all = team::read_chat(&t.root, usize::MAX);
    let idx = chat_index(&all);
    let fresh: Vec<ChatMessage> = {
        let mut seen = inner.chat_seen.lock().unwrap();
        let skip = all.len().saturating_sub(200);
        all[skip..].iter().filter(|m| seen.insert(m.id.clone()) && m.from != me).cloned().collect()
    };
    for m in fresh {
        inner.emit(EngineEvent::Chat(chat_dto(inner, &view, m, &idx)));
    }
    // Düzenleme, silme ya da tepki geldiyse arayüz listeyi tazelesin.
    let ops = team::read_chat_ops(&t.root).len();
    if inner.chat_ops_seen.swap(ops, Ordering::SeqCst) < ops {
        inner.emit(EngineEvent::ChatChanged);
    }
}

async fn accept_loop(inner: Arc<Inner>) {
    loop {
        let Ok((peer, folder, name, stream)) = inner.net.accept_from().await else { return };
        let inner = inner.clone();
        tokio::spawn(async move {
            if inner.set_peer_online(peer, true) {
                inner.on_came_online();
            }
            if folder.is_nil() {
                // Durum alışverişi.
                let mut stream = stream;
                if let Ok(Ok(m)) = tokio::time::timeout(Duration::from_secs(10), recv(&mut stream)).await {
                    let _ = send(&mut stream, &inner.my_presence()).await;
                    inner.apply_presence(peer, m);
                }
                stream.close().await;
                return;
            }
            let team = inner.team_folder().filter(|t| t.id == folder);
            let f = team.or_else(|| inner.folders.lock().unwrap().get(&folder).cloned());
            let Some(f) = f else {
                // Takımda paylaşılan ama bu bilgisayarda katılınmamış klasör: arayüz takım listesinden gösterir.
                let listed = inner.team_view().is_some_and(|v| v.folders.iter().any(|x| x.id == folder));
                if !listed {
                    inner.emit(EngineEvent::FolderOffered { folder, name });
                }
                stream.close().await;
                return;
            };
            // Bu klasörde zaten bir senkron sürüyorsa: iki taraf aynı anda birbirine bağlanınca ikisi de
            // karşısınınkini bırakıyordu, ikisi de düşüp artan beklemeyle tekrar deniyordu (yeni katılan
            // birine ilk dosyalar 10-20 sn geç geliyordu). Şimdi kimliği küçük olan taraf biraz bekliyor;
            // büyük olan bırakıyor, böylece küçüğün kendi gönderimi düşüp kilidi bırakınca gelen oturum işleniyor.
            let mut store = match f.store.try_lock() {
                Ok(s) => s,
                Err(_) if inner.me() < peer => {
                    f.st.lock().unwrap().in_waiting.insert(peer);
                    let got = tokio::time::timeout(Duration::from_secs(5), f.store.lock()).await;
                    f.st.lock().unwrap().in_waiting.remove(&peer);
                    match got {
                        Ok(s) => s,
                        Err(_) => {
                            drop(stream);
                            return;
                        }
                    }
                }
                Err(_) => {
                    drop(stream);
                    return;
                }
            };
            let before = store.head();
            let (state, ok) = run_and_handle(&inner, &f, &mut store, stream, false, true).await;
            let advanced = store.head() != before;
            drop(store);
            let others = inner.net.peers().len() > 1;
            let auto = {
                let mut st = f.st.lock().unwrap();
                if ok && !others {
                    // Tek diğer üye varsa gönderilmemiş değişiklik kalmadı.
                    st.dirty = false;
                    st.unsynced.clear();
                } else if ok && advanced && others {
                    // Gelen değişikliği diğer üyelere de ilet (o üyeyle doğrudan bağlantısı olmayanlar için).
                    st.dirty = true;
                    if inner.auto_on(&f, &st) {
                        st.manual = true;
                    }
                }
                inner.auto_on(&f, &st)
            };
            if ok && advanced && others {
                f.wake.notify_one();
            }
            let state = match state {
                FolderState::Synced { .. } if !auto => inner.idle_state(&f, false),
                s => s,
            };
            inner.set_state(&f, state);
        });
    }
}

/// Ses kanalındaki üyelerle bağlantıları kurar ve kanalda olmayanları kapatır.
/// Çift bağlantı olmasın diye kimliği küçük olan taraf bağlanır.
async fn voice_reconcile(inner: Arc<Inner>) {
    /// Yeni bağlantı, karşı tarafın "kanaldayım" bilgisi gelmeden kapatılmasın.
    const GRACE: Duration = Duration::from_secs(15);
    /// Kimliği küçük olan bağlanamazsa (NAT vb.) bu süreden sonra diğer taraf da dener.
    const FALLBACK: Duration = Duration::from_secs(8);
    loop {
        if inner.closed.load(Ordering::SeqCst) {
            return;
        }
        if inner.voice.active.load(Ordering::SeqCst) {
            let me = inner.me();
            let wanted: Vec<[u8; 32]> = {
                let g = inner.peers.lock().unwrap();
                g.iter().filter(|(_, p)| p.voice && p.online == Some(true)).map(|(id, _)| *id).collect()
            };
            let mut changed = false;
            {
                let since = inner.voice.since.lock().unwrap();
                let mut conns = inner.voice.conns.lock().unwrap();
                conns.retain(|id, c| {
                    let fresh = since.get(id).is_some_and(|t| t.elapsed() < GRACE);
                    let keep = c.close_reason().is_none() && (wanted.contains(id) || fresh);
                    if !keep {
                        c.close(0u32.into(), b"kanalda-degil");
                        changed = true;
                    }
                    keep
                });
            }
            inner.voice.waiting.lock().unwrap().retain(|id, _| wanted.contains(id));
            for peer in wanted {
                if inner.voice.conns.lock().unwrap().contains_key(&peer) {
                    inner.voice.waiting.lock().unwrap().remove(&peer);
                    continue;
                }
                let waited = *inner.voice.waiting.lock().unwrap().entry(peer).or_insert_with(Instant::now);
                if me < peer || waited.elapsed() >= FALLBACK {
                    match inner.net.connect_voice(&peer).await {
                        Ok(c) if inner.voice.active.load(Ordering::SeqCst) => add_voice_conn(&inner, peer, c),
                        Ok(c) => c.close(0u32.into(), b"ayrildi"),
                        Err(e) => {
                            // Birazdan yeniden denenir; neden tanıda görünsün.
                            inner.voice.stats.lock().unwrap().entry(peer).or_default().last_error = Some(format!("bağlanamadı: {e:#}"));
                        }
                    }
                }
            }
            if changed {
                inner.emit(EngineEvent::TeamChanged);
            }
        }
        tokio::select! {
            _ = inner.voice.wake.notified() => {}
            // Kanaldayken kopan bağlantıları ara sıra yeniden kur.
            _ = tokio::time::sleep(Duration::from_secs(3)), if inner.voice.active.load(Ordering::SeqCst) => {}
        }
    }
}

fn add_voice_conn(inner: &Arc<Inner>, peer: [u8; 32], c: Connection) {
    if let Some(old) = inner.voice.conns.lock().unwrap().insert(peer, c.clone()) {
        old.close(0u32.into(), b"yenilendi");
    }
    inner.voice.since.lock().unwrap().insert(peer, Instant::now());
    inner.voice.stats.lock().unwrap().entry(peer).or_default().connects += 1;
    inner.voice.waiting.lock().unwrap().remove(&peer);
    inner.emit(EngineEvent::TeamChanged);
    {
        let w = Arc::downgrade(inner);
        inner.voice.screen.on_connect(peer, c.clone(), move || {
            if let Some(i) = w.upgrade() {
                i.emit(EngineEvent::TeamChanged);
            }
        });
    }
    let inner = inner.clone();
    tokio::spawn(async move {
        let id = team::hex(&peer);
        while let Ok(d) = c.read_datagram().await {
            if d.len() < 2 || !inner.voice.active.load(Ordering::SeqCst) {
                continue;
            }
            if let Some(st) = inner.voice.stats.lock().unwrap().get_mut(&peer) {
                st.received += 1;
            }
            let frame = VoiceFrame { peer: id.clone(), seq: u16::from_be_bytes([d[0], d[1]]), data: d[2..].to_vec() };
            let tx = inner.voice.tx.lock().unwrap().clone();
            if let Some(tx) = tx {
                // Arayüz yetişemiyorsa eski paketler düşer (ses için beklemekten iyidir).
                let _ = tx.try_send(frame);
            }
        }
        let removed = {
            let mut conns = inner.voice.conns.lock().unwrap();
            if conns.get(&peer).is_some_and(|x| x.stable_id() == c.stable_id()) {
                conns.remove(&peer);
                true
            } else {
                false
            }
        };
        if removed {
            inner.emit(EngineEvent::TeamChanged);
            // Hemen yeniden bağlanmayı dene (üye hâlâ kanaldaysa).
            inner.voice.wake.notify_one();
        }
    });
}

async fn voice_accept_loop(inner: Arc<Inner>) {
    tokio::spawn(voice_reconcile(inner.clone()));
    loop {
        let Ok((peer, c)) = inner.net.accept_voice().await else { return };
        if inner.voice.active.load(Ordering::SeqCst) {
            add_voice_conn(&inner, peer, c);
        } else {
            c.close(0u32.into(), b"kanalda-degil");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_team_id_is_same_on_both_sides() {
        let a = [7u8; 32];
        let b = [9u8; 32];
        assert_eq!(legacy_team_id(&a, &b), legacy_team_id(&b, &a));
        assert_ne!(legacy_team_id(&a, &b), legacy_team_id(&a, &[8u8; 32]));
    }

    #[test]
    fn lossless_resolution_keeps_everything() {
        let c = |kind| Conflict { path: "x".into(), kind, ours: None, theirs: None, base: None, hunks: vec![] };
        let r = lossless_resolution(&[c(ConflictKind::Binary), c(ConflictKind::DeleteModify { deleted_by_us: true })]);
        assert!(matches!(r[0].1, Resolution::KeepBoth));
        assert!(matches!(r[1].1, Resolution::KeepTheirs));
    }
}

/// Ayarlardaki onaltılık kimlik listesini kümeye çevirir (bozuk girdiler düşer).
fn trusted_set(list: &[String]) -> std::collections::HashSet<[u8; 32]> {
    list.iter().filter_map(|h| team::unhex(h)).collect()
}
