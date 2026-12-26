import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { api, bytes, type ProfileInfo, type ChatMsg, type EngineEvent, type FolderState, type Invite, type Settings, type Skipped, type Team, type Transfer, type PauseInfo } from "./api";
import { checkForUpdate, installUpdate, currentVersion, type UpdateState } from "./update";
import { dnd } from "./dnd.svelte";
import { t, i18n, hataMetni } from "./i18n.svelte";
import { canli, yerliYenile, yerliHatalar } from "./canli";

export type Notice = { id: number; key?: string; text: string; tone: "info" | "warn" | "error" | "ok" | "sync"; action?: { label: string; run: () => void } };
/** Aynı anda en fazla bu kadar bildirim görünür. */
const MAX_NOTICES = 4;
const MAX_ERRORS = 200;
const ERRORS_KEY = "rustsync.errors";

export type ErrorEntry = { id: number; at: number; source: "uygulama" | "senkron" | "arayüz"; message: string; detail?: string; team?: string; count?: number };

function loadErrors(): ErrorEntry[] {
  try {
    const v = JSON.parse(localStorage.getItem(ERRORS_KEY) ?? "[]");
    // 0.9.95'ten önce zararsız tarayıcı uyarısı (ResizeObserver) hata diye kaydediliyordu; listede
    // sonsuza dek "hata" gibi durmasın.
    return Array.isArray(v) ? v.filter((e: ErrorEntry) => !/^ResizeObserver loop/.test(e?.message ?? "")).slice(-MAX_ERRORS) : [];
  } catch {
    return [];
  }
}
function saveErrors(list: ErrorEntry[]) {
  try {
    localStorage.setItem(ERRORS_KEY, JSON.stringify(list.slice(-MAX_ERRORS)));
  } catch {
    /* depolama dolu ya da yok */
  }
}
export type View = "klasor" | "sohbet" | "etkinlik" | "ayarlar";
export type Tab = "genel" | "dosyalar" | "gecmis" | "cakisma" | "secici" | "haric" | "silinenler";
export type SettingsTab = "genel" | "ses" | "ekip" | "klasor";
export type InviteState =
  | { kind: "none" }
  | { kind: "open"; invite: Invite }
  | { kind: "closed"; reason: "used" | "expired" | "failed" | "cancelled"; who?: string; message?: string };

class AppState {
  settings = $state<Settings | null>(null);
  team = $state<Team | null>(null);
  states = $state<Record<string, FolderState>>({});
  /** Yerel penceredeki "Katıl"a basıldı: canlı pencere açılınca ses kanalına kendiliğinden girsin. */
  sesIstek = $state(false);
  /** Debounce geri sayımının bittiği an (ms), klasör başına. */
  deadlines = $state<Record<string, number>>({});
  waitTotal = $state<Record<string, number>>({});
  /** Geri sayımlar için tek ortak saat; sadece bekleyen klasör varken tıklar. */
  now = $state(Date.now());
  private clock: ReturnType<typeof setInterval> | null = null;
  /** Süren aktarımın ilerlemesi (klasör başına). */
  transfers = $state<Record<string, Transfer>>({});
  /** Okunamadığı için atlanan dosyalar (klasör başına). */
  skipped = $state<Record<string, Skipped[]>>({});
  peerOnline = $state<boolean | null>(null);
  offers = $state<{ folder: string; name: string }[]>([]);
  notices = $state<Notice[]>([]);
  view = $state<View>("klasor");
  /** Başka bir yerden "bu dosyayı birlikte düzenle" isteği (Dosyalar sekmesi açar). */
  coeditRequest = $state<{ folder: string; path: string } | null>(null);
  tab = $state<Tab>("genel");
  settingsTab = $state<SettingsTab>("genel");
  /** Sağdaki üye paneli (dar pencerede kendiliğinden kapanır). */
  membersOpen = $state(typeof window === "undefined" || window.innerWidth >= 1100);
  selected = $state<string | null>(null);
  chat = $state<ChatMsg[]>([]);
  unread = $state(0);
  /** Okunmamış mesajlardan kaçı beni anıyor. */
  mentions = $state(0);
  /** Biri benden bahsedince çağrılır (pencere görev çubuğunda yanıp söner). */
  onMention?: () => void;
  invite = $state<InviteState>({ kind: "none" });
  inviteOpen = $state(false);
  update = $state<UpdateState>({ kind: "idle" });
  version = $state("");
  /** Bu bilgisayardaki ekipler; aynı anda yalnızca biri çalışır. */
  profiles = $state<ProfileInfo[]>([]);
  /** Yeni ekip eklenirken vazgeçilirse dönülecek ekip. */
  returningTo = $state<string | null>(null);
  /** Etkinlik akışından açılan fark: Geçmiş sekmesi bu sürümü ve dosyayı seçili açar. */
  historyFocus = $state<{ folder: string; commit: string; path: string } | null>(null);
  /** Açık "Sürüm geçmişi" penceresi: tek bir dosyanın bütün sürümleri. */
  fileHistory = $state<{ folder: string; path: string } | null>(null);
  /** Sohbete sürüklenip bırakılan, mesaj kutusunda bekleyecek dosya yolları. */
  chatDrops = $state<string[]>([]);
  /** Hata izleme: uygulamada olan hatalar (en yenisi sonda). Yeniden açılışta korunur. */
  errors = $state<ErrorEntry[]>(loadErrors());
  /** Hata panelinin son açıldığı andan sonra gelen hata sayısı. */
  unseenErrors = $state(0);
  errorsOpen = $state(false);
  /** Geçiş sürüyorsa hedef ekibin adı. */
  switching = $state<string | null>(null);
  /** Senkron duraklatıldı mı, ne zamana kadar (Unix saniye; null = sürdürülene kadar). */
  pause = $state<PauseInfo>({ paused: false, until: null });
  private seq = Math.max(0, ...this.errors.map((e) => e.id));
  private noticeTimers = new Map<number, ReturnType<typeof setTimeout>>();
  private chatCounts = new Map<string, number>();
  private noisy = new Map<string, Set<string>>();
  private noisyTimer: ReturnType<typeof setTimeout> | null = null;
  private noisyShown = new Set<string>();
  private teamTimer: ReturnType<typeof setTimeout> | null = null;

  private chatSeq = 0;
  /** Sohbeti diskten yeniden okur (düzenleme/silme/tepki sonrası). Üst üste gelirse sadece sonuncusu yazar. */
  async refreshChat() {
    const seq = ++this.chatSeq;
    try {
      const list = await api.chat();
      if (seq === this.chatSeq) this.chat = list;
    } catch {}
  }

  /** Tek bir mesajı yeniler; ona yanıt veren mesajların alıntısı da değişmiş olabilir, onlar için listeyi tazeler. */
  updateChat(m: ChatMsg) {
    this.chat = this.chat.map((x) => (x.id === m.id ? m : x));
    if (this.chat.some((x) => x.reply?.id === m.id)) this.refreshChat();
  }

  async init() {
    await this.reload();
    this.chat = await api.chat();
    this.version = await currentVersion();
    await listen<EngineEvent>("engine-event", (e) => this.onEvent(e.payload));
    await listen<string>("profile-switched", () => this.afterSwitch());
    await this.loadProfiles();
    if (canli) {
      // Klasörlerin şu anki durumu: yoksa noktalar ilk olaya kadar gri kalıyor. Bu arada gelen olay daha yeni.
      const son = await invoke<EngineEvent[]>("folder_states").catch(() => []);
      for (const e of son) if (e.type === "State" && !this.states[e.folder]) this.onEvent(e);
      // Canlı pencerede güncellemeyi yerel pencere denetliyor; burada sadece onun hata kaydını alalım.
      await this.yerliHatalariAl();
      return;
    }
    // Açılışta sessizce güncelleme denetimi.
    setTimeout(() => this.checkUpdate(true), 4000);
  }

  /** Yerel pencerede biriken hataları listeye ekler (yerel taraf kendi listesini boşaltır). */
  async yerliHatalariAl() {
    const list = await yerliHatalar();
    if (!list.length) return;
    const yeni: ErrorEntry[] = list.map((h) => ({
      id: ++this.seq,
      at: h.at,
      source: h.source === "senkron" ? "senkron" : "uygulama",
      message: h.message,
      team: this.team?.name,
    }));
    this.errors = [...this.errors, ...yeni].sort((a, b) => a.at - b.at).slice(-MAX_ERRORS);
    saveErrors(this.errors);
  }

  async reload() {
    this.settings = await api.settings();
    this.team = await api.team();
    this.pause = await api.getPause().catch(() => ({ paused: false, until: null }));
    if (!this.selected || !this.settings.folders.some((f) => f.id === this.selected)) {
      this.selected = this.settings.folders[0]?.id ?? null;
    }
    // Canlı pencerede bir şey değiştiyse yerel pencere de baştan okusun.
    yerliYenile();
  }

  async loadProfiles() {
    try {
      const p = await api.listProfiles();
      this.profiles = p.profiles;
      this.returningTo = p.returning_to;
    } catch {
      /* önizlemede ya da eski kabukta yok */
    }
  }

  /** Başka bir ekibe geçer. Ses kanalındaysan önce kanaldan çıkılır. */
  async switchTeam(id: string) {
    const target = this.profiles.find((p) => p.id === id);
    if (!target || target.active || this.switching !== null) return;
    // Kilit sesten çıkmadan önce: hızlı iki tık iki geçiş başlatmasın.
    this.switching = target.team_name ?? t("Yeni ekip");
    await this.leaveVoice();
    try {
      await api.switchProfile(id);
    } catch (e) {
      this.switching = null;
      this.notify(String(e), "error");
    }
  }

  /** Yeni ekip kurmak ya da katılmak için boş bir ekip açar (karşılama ekranı gelir). */
  async addTeam() {
    if (this.switching !== null) return;
    this.switching = t("Yeni ekip");
    await this.leaveVoice();
    try {
      await api.newProfile();
    } catch (e) {
      this.switching = null;
      this.notify(String(e), "error");
    }
  }

  async cancelAddTeam() {
    if (this.switching !== null) return;
    this.switching = this.returningTo ?? "";
    try {
      await api.cancelNewProfile();
    } catch (e) {
      this.switching = null;
      this.notify(String(e), "error");
    }
  }

  private async leaveVoice() {
    const { voice } = await import("./voice.svelte");
    if (voice.joined) await voice.leave();
  }

  /** Motor yeni ekiple açıldı: önceki ekibin bütün durumunu bırak, yenisini yükle. */
  private async afterSwitch() {
    this.states = {};
    this.deadlines = {};
    this.syncClock();
    this.waitTotal = {};
    this.transfers = {};
    this.skipped = {};
    this.offers = [];
    this.chat = [];
    this.unread = 0;
    this.mentions = 0;
    this.chatCounts.clear();
    this.invite = { kind: "none" };
    this.inviteOpen = false;
    this.selected = null;
    this.view = "klasor";
    this.tab = "genel";
    this.peerOnline = null;
    try {
      await this.reload();
      this.chat = await api.chat();
    } finally {
      await this.loadProfiles();
      this.switching = null;
    }
  }

  /** Takım olayları sık gelebilir; arayüzü en fazla saniyede birkaç kez yenile. */
  private refreshTeamSoon() {
    if (this.teamTimer) return;
    this.teamTimer = setTimeout(async () => {
      this.teamTimer = null;
      await this.reload();
    }, 250);
  }

  /** Hatayı hata izleme listesine ekler (bildirim göstermez). */
  logError(message: string, source: ErrorEntry["source"], detail?: string) {
    const last = this.errors[this.errors.length - 1];
    // Aynı hata art arda geliyorsa yığma, sayacını artır.
    if (last && last.message === message && last.source === source && Date.now() - last.at < 60_000) {
      last.count = (last.count ?? 1) + 1;
      last.at = Date.now();
      this.errors = [...this.errors];
    } else {
      this.errors = [...this.errors, { id: ++this.seq, at: Date.now(), source, message, detail, team: this.team?.name }].slice(-MAX_ERRORS);
    }
    if (!this.errorsOpen) this.unseenErrors++;
    saveErrors(this.errors);
  }

  openErrors() {
    if (canli) this.yerliHatalariAl();
    this.errorsOpen = true;
    this.unseenErrors = 0;
  }

  clearErrors() {
    this.errors = [];
    this.unseenErrors = 0;
    saveErrors([]);
  }

  /** Bildirim gösterir. `key` verilirse aynı anahtarlı eski bildirimin yerine geçer (yığılmaz). */
  notify(text: string, tone: Notice["tone"] = "info", action?: Notice["action"], key?: string, log = true) {
    // Canlı pencerede motor olaylarının bildirimlerini ve hata kaydını yerel pencere yapıyor; iki kere çıkmasın.
    if (this.olayda) return;
    if (tone === "error" && log) this.logError(text, "uygulama");
    // Rust'tan gelen hata metinleri Türkçe; İngilizce seçiliyse çevrilsin (kayda aslı düşüyor).
    if (tone === "error") text = hataMetni(text);
    const old = key ? this.notices.find((n) => n.key === key) : undefined;
    const id = old?.id ?? ++this.seq;
    const n: Notice = { id, key, text, tone, action };
    let list = old ? this.notices.map((x) => (x.id === id ? n : x)) : [...this.notices, n];
    // Fazlaysa en eskileri at.
    while (list.length > MAX_NOTICES) {
      this.clearTimer(list[0].id);
      list = list.slice(1);
    }
    this.notices = list;
    this.clearTimer(id);
    const ms = action ? 12000 : tone === "error" ? 9000 : 6000;
    this.noticeTimers.set(id, setTimeout(() => this.dismiss(id), ms));
  }

  private clearTimer(id: number) {
    const tm = this.noticeTimers.get(id);
    if (tm) clearTimeout(tm);
    this.noticeTimers.delete(id);
  }

  /** Bir dosya listesini kısaca anlatır: tek dosyaysa adı, değilse "a.txt ve 3 dosya daha". */
  private describeFiles(paths: string[], more: number): string {
    const name = (p: string) => p.split("/").pop() || p;
    const total = paths.length + more;
    if (total === 1) return `"${name(paths[0])}"`;
    if (total === 2 && paths.length === 2) return t('"{a}" ve "{b}"', { a: name(paths[0]), b: name(paths[1]) });
    return t('"{a}" ve {n} dosya daha', { a: name(paths[0]), n: total - 1 });
  }

  /** Senkron başladı, değişen dosyalar karşıya gidiyor. Aynı anahtarla gelen "yüklendi" bunun yerine geçer. */
  private onUploading(folder: string, paths: string[], more: number) {
    if (paths.length === 0 || dnd.on) return;
    this.notify(t("{files} karşı tarafa yükleniyor…", { files: this.describeFiles(paths, more) }), "sync", undefined, `sync:${folder}`);
  }

  /** Senkron bitti: ne gittiyse "yüklendi", ne geldiyse "geldi", hiçbiri yoksa sessiz kalırız. */
  private onDelivered(folder: string, sent: string[], sentMore: number, received: string[], receivedMore: number) {
    const parts: string[] = [];
    if (sent.length) parts.push(t("{files} karşıya yüklendi.", { files: this.describeFiles(sent, sentMore) }));
    if (received.length) parts.push(t("{files} bu bilgisayara geldi.", { files: this.describeFiles(received, receivedMore) }));
    if (!parts.length || dnd.on) {
      // "Yükleniyor" yazısı açık kaldıysa onu kapat.
      const old = this.notices.find((n) => n.key === `sync:${folder}`);
      if (old) this.dismiss(old.id);
      return;
    }
    const name = this.settings?.folders.find((f) => f.id === folder)?.name;
    const done = name ? t("{name}: senkron tamamlandı.", { name }) : t("Senkron tamamlandı.");
    this.notify(`${done} ${parts.join(" ")}`, "ok", undefined, `sync:${folder}`);
  }

  /** Sürekli değişen dosyaları birkaç saniye toplayıp tek, anlamlı bir öneriyle bildirir. */
  private onNoisy(folder: string, path: string) {
    const p = path.replaceAll("\\", "/");
    if (!this.noisy.has(folder)) this.noisy.set(folder, new Set());
    this.noisy.get(folder)!.add(p);
    if (this.noisyTimer) return;
    this.noisyTimer = setTimeout(() => {
      this.noisyTimer = null;
      for (const [f, set] of this.noisy) {
        const paths = [...set];
        const dir = commonDir(paths);
        const key = `noisy:${f}:${dir}:${dir ? "" : paths.join("|")}`;
        if (this.noisyShown.has(key)) continue;
        this.noisyShown.add(key);
        const rule = dir ? `/${dir}/` : paths.length === 1 ? `/${paths[0]}` : null;
        const text = dir
          ? t('"{dir}" klasöründeki {n} dosya sürekli değişiyor (önbellek ya da geçici dosya olabilir). Senkrondan hariç tutmak ister misin?', { dir, n: paths.length })
          : paths.length === 1
            ? t('"{path}" sürekli değişiyor (önbellek ya da geçici dosya olabilir). Senkrondan hariç tutmak ister misin?', { path: paths[0] })
            : t("{n} dosya sürekli değişiyor (önbellek ya da geçici dosya olabilir). Senkrondan hariç tutmak ister misin?", { n: paths.length });
        this.notify(
          text,
          "warn",
          rule
            ? { label: t("Hariç tut"), run: () => this.addIgnoreRules(f, [rule]) }
            : { label: t("Seç…"), run: () => { this.selected = f; this.tab = "haric"; this.open("klasor"); } },
          `noisy:${f}`,
        );
      }
      this.noisy.clear();
    }, 2500);
  }

  /** Hariç tutma kuralları ekler (zaten varsa eklemez; varsa ters kuralını kaldırır). */
  async addIgnoreRules(folder: string, rules: string[], quiet = false) {
    const cur = (await api.getIgnore(folder)).split(/\r?\n/);
    const set = new Set(cur.map((l) => l.trim()));
    const lines = cur.filter((l) => !rules.some((r) => l.trim() === `!${r}`));
    while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
    for (const r of rules) if (!set.has(r)) lines.push(r);
    await api.setIgnore(folder, lines.join("\n") + "\n");
    if (!quiet) this.notify(rules.length === 1 ? t("{rule} artık senkronlanmayacak.", { rule: rules[0] }) : t("{n} öğe hariç tutuldu.", { n: rules.length }), "ok");
  }

  /** Ayarlar'ı belirli bir bölümde açar. */
  openSettings(tab: SettingsTab, folderId?: string) {
    if (folderId) this.selected = folderId;
    this.settingsTab = tab;
    this.open("ayarlar");
  }

  /** Ekipteki bir klasöre katılır (seçilen yer doluysa içine alt klasör açılır). */
  async joinShared(f: { id: string; name: string }) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ directory: true, title: t('"{name}" nereye indirilsin?', { name: f.name }) });
    if (typeof path !== "string") return;
    try {
      const at = await api.joinShared(f.id, path);
      this.offers = this.offers.filter((o) => o.folder !== f.id);
      await this.reload();
      this.selected = f.id;
      this.tab = "genel";
      this.open("klasor");
      this.notify(at === path ? t('"{name}" bu klasöre indiriliyor.', { name: f.name }) : t('"{name}" için {path} oluşturuldu, dosyalar oraya iniyor.', { name: f.name, path: at }), "ok");
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** Paylaşımı herkes için kapatır (sadece paylaşan). */
  async unshare(id: string, name: string) {
    try {
      await api.unshareFolder(id);
      await this.reload();
      this.notify(t('"{name}" artık ekipte paylaşılmıyor. Dosyalara ve zaten senkronlayanların kopyalarına dokunulmadı.', { name }));
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** Klasörü senkrondan çıkarır (dosyalar ve geçmiş yerinde kalır). */
  /** Klasördeki bir dosyanın kilidi (yoksa undefined). */
  lockOf(folder: string, path: string) {
    return this.team?.locks?.find((l) => l.folder === folder && l.path === path);
  }

  async lockFile(folder: string, path: string) {
    try {
      await api.lockFile(folder, path);
      this.team = await api.team();
      this.notify(t("\"{path}\" kilitlendi. Ekipteki diğerlerinde salt okunur.", { path }), "ok");
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async unlockFile(folder: string, path: string) {
    try {
      await api.unlockFile(folder, path);
      this.team = await api.team();
      this.notify(t("\"{path}\" kilidi açıldı.", { path }), "ok");
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** Klasörü RustSync'ten tamamen kaldırır (tüm ekiplerden); dosyalara dokunmaz. */
  async forgetFolder(id: string, unshare = false) {
    const name = this.settings?.folders.find((f) => f.id === id)?.name ?? t("Klasör");
    try {
      if (unshare) await api.unshareFolder(id).catch(() => {});
      await api.forgetFolder(id);
      if (this.selected === id) this.selected = null;
      await this.reload();
      this.notify(t('"{name}" RustSync\'ten kaldırıldı. Dosyaların bilgisayarında duruyor.', { name }), "ok");
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async removeFolder(id: string, unshare = false) {
    const name = this.settings?.folders.find((f) => f.id === id)?.name ?? t("Klasör");
    try {
      await api.removeFolder(id);
      if (unshare) await api.unshareFolder(id);
      await this.reload();
      this.notify(
        unshare
          ? t('"{name}" senkrondan çıkarıldı ve ekipte paylaşımı kapatıldı. Dosyaların bu bilgisayarda duruyor.', { name })
          : t('"{name}" bu bilgisayarda senkrondan çıkarıldı. Dosyaların duruyor; istersen ekip listesinden yeniden katılabilirsin.', { name }),
      );
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** Bütün klasörlerin senkronunu duraklatır. `secs` = 0: sürdürülene kadar; "morning": yarın 08.00'e kadar. */
  async pauseSync(secs: number | "morning") {
    let s = secs;
    if (s === "morning") {
      const d = new Date();
      d.setDate(d.getDate() + 1);
      d.setHours(8, 0, 0, 0);
      s = Math.max(60, Math.round((d.getTime() - Date.now()) / 1000));
    }
    try {
      this.pause = await api.pauseSync(s);
      this.notify(this.pauseText(), "info", { label: t("Sürdür"), run: () => this.resumeSync() }, "pause");
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async resumeSync() {
    try {
      await api.resumeSync();
      this.pause = { paused: false, until: null };
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** "Senkron duraklatıldı (bitiş: yarın 08:00)" gibi kısa açıklama. */
  pauseText(until: number | null = this.pause.until): string {
    if (until == null) return t("Senkron sen sürdürene kadar duraklatıldı.");
    return t("Senkron duraklatıldı. Bitiş: {time}", { time: pauseClock(until) });
  }

  async toggleAuto(id: string) {
    const f = this.settings?.folders.find((x) => x.id === id);
    if (!f) return;
    try {
      await api.setAutoSync(id, !f.auto_sync);
      await this.reload();
      this.notify(f.auto_sync ? t("Otomatik senkron kapatıldı. Değişiklikler sadece Senkronla'ya bastığında gidip gelecek.") : t("Otomatik senkron açıldı."));
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async openFolder(id: string) {
    try {
      await api.openFolder(id);
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async reveal(id: string, path: string) {
    try {
      await api.revealFile(id, path);
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  dismiss(id: number) {
    const n = this.notices.find((x) => x.id === id);
    if (n?.key?.startsWith("chat:")) this.chatCounts.delete(n.key);
    this.clearTimer(id);
    this.notices = this.notices.filter((x) => x.id !== id);
  }

  open(view: View) {
    this.view = view;
    if (view === "sohbet") {
      this.unread = 0;
      this.mentions = 0;
      for (const n of this.notices) if (n.key?.startsWith("chat:")) this.dismiss(n.id);
    }
  }

  async newInvite() {
    try {
      const invite = await api.createInvite();
      this.invite = { kind: "open", invite };
      await this.reload();
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async checkUpdate(silent = false) {
    if (this.update.kind === "downloading" || this.update.kind === "installing") return;
    this.update = { kind: "checking" };
    const s = await checkForUpdate();
    this.update = silent && s.kind === "error" ? { kind: "idle" } : s;
  }

  async installUpdate() {
    await installUpdate((s) => (this.update = s));
  }

  /** Klasörün gönderilmesine kaç saniye kaldı. Kenar çubuğu, kadran ve başlık hep aynı sayıyı göstersin diye tek yerden. */
  secsLeft(id: string): number | null {
    const d = this.deadlines[id];
    return d ? Math.max(0, Math.ceil((d - this.now) / 1000)) : null;
  }

  private syncClock() {
    const need = Object.keys(this.deadlines).length > 0;
    if (need && !this.clock) {
      this.now = Date.now();
      this.clock = setInterval(() => (this.now = Date.now()), 250);
    } else if (!need && this.clock) {
      clearInterval(this.clock);
      this.clock = null;
    }
  }

  /** Canlı pencerede motor olayı işlenirken true: bildirimler yerel pencerede çıkıyor. */
  private olayda = false;

  private onEvent(e: EngineEvent) {
    this.olayda = canli;
    try {
      this.olayIsle(e);
    } finally {
      this.olayda = false;
    }
  }

  private olayIsle(e: EngineEvent) {
    switch (e.type) {
      case "State":
        this.states = { ...this.states, [e.folder]: e.state };
        if (e.state.type !== "Syncing" && this.transfers[e.folder]) {
          const { [e.folder]: _t, ...restT } = this.transfers;
          this.transfers = restT;
        }
        if (e.state.type === "Waiting") {
          const end = Date.now() + e.state.remaining_secs * 1000;
          const prev = this.deadlines[e.folder];
          if (!prev || Math.abs(prev - end) > 900) {
            this.deadlines = { ...this.deadlines, [e.folder]: end };
            const total = this.settings?.folders.find((f) => f.id === e.folder)?.debounce_secs ?? 20;
            this.waitTotal = { ...this.waitTotal, [e.folder]: Math.max(total, e.state.remaining_secs) };
          }
        } else if (this.deadlines[e.folder]) {
          const { [e.folder]: _, ...rest } = this.deadlines;
          this.deadlines = rest;
        }
        this.syncClock();
        break;
      case "PeerOnline":
        this.peerOnline = e.online;
        break;
      case "TeamChanged":
        this.refreshTeamSoon();
        setTimeout(() => this.loadProfiles(), 400);
        break;
      case "Chat": {
        const { type: _, ...m } = e;
        // Uzun açık kalan pencerede liste sınırsız büyümesin (eskiler geçmişte durur).
        if (!this.chat.some((x) => x.id === m.id)) this.chat = [...this.chat, m].sort((a, b) => a.at - b.at).slice(-1000);
        // Beni ya da herkesi anan mesaj: sohbet açıkken bile pencere arkadaysa haber ver, görev çubuğunda yanıp sönsün.
        if (m.mentions_me && !m.mine && (this.view !== "sohbet" || !document.hasFocus())) {
          if (this.view !== "sohbet") this.unread += 1;
          this.mentions += this.view !== "sohbet" ? 1 : 0;
          const text = m.text.length > 90 ? m.text.slice(0, 90) + "…" : m.text;
          this.notify(t("{name} senden bahsetti: {text}", { name: m.name, text }), "warn", { label: t("Aç"), run: () => this.open("sohbet") }, `chat:mention:${m.id}`);
          this.onMention?.();
          break;
        }
        if (this.view !== "sohbet" && !m.mine) {
          this.unread += 1;
          // Rahatsız etme açıkken sadece seslenince haber ver; okunmamış sayısı yine artar.
          if (dnd.on) break;
          // Aynı kişinin mesajları tek bildirimde toplanır.
          const key = `chat:${m.from}`;
          const n = (this.chatCounts.get(key) ?? 0) + 1;
          this.chatCounts.set(key, n);
          const text = m.text.length > 90 ? m.text.slice(0, 90) + "…" : m.text;
          this.notify(`${m.name}: ${text}${n > 1 ? `  ${t("(+{n} mesaj)", { n: n - 1 })}` : ""}`, "info", { label: t("Aç"), run: () => this.open("sohbet") }, key);
        }
        break;
      }
      case "ChatChanged":
        // Biri mesajını düzenledi, sildi ya da tepki verdi: listeyi baştan al (sıra ve sayı aynı kalır).
        this.refreshChat();
        break;
      case "InviteAccepted":
        this.invite = { kind: "closed", reason: "used", who: e.name };
        this.notify(t("{name} ekibe katıldı.", { name: e.name }), "ok");
        this.refreshTeamSoon();
        break;
      case "InviteClosed":
        if (e.reason === "used") break;
        if (this.invite.kind === "open") {
          const reason = e.reason.startsWith("failed") ? "failed" : (e.reason as "expired" | "cancelled");
          this.invite = { kind: "closed", reason, message: e.reason.replace(/^failed: ?/, "") };
        }
        break;
      case "PauseChanged":
        this.pause = { paused: e.paused, until: e.until };
        if (!e.paused) this.notify(t("Senkron sürüyor; bekleyen değişiklikler gönderiliyor."), "sync", undefined, "pause");
        break;
      case "FolderOffered":
        if (!this.offers.some((o) => o.folder === e.folder)) this.offers = [...this.offers, { folder: e.folder, name: e.name }];
        break;
      case "Progress":
        this.transfers = { ...this.transfers, [e.folder]: e.transfer };
        break;
      case "Uploading":
        this.onUploading(e.folder, e.paths, e.more);
        break;
      case "Delivered":
        this.onDelivered(e.folder, e.sent, e.sent_more, e.received, e.received_more);
        break;
      case "Skipped":
        this.skipped = { ...this.skipped, [e.folder]: e.files };
        break;
      case "LargeFile":
        this.notify(t("{path} büyük bir dosya (50 MB üstü). Gönderilir ama her sürümü geçmişte yer kaplar.", { path: e.path }), "warn");
        break;
      case "NoisyFile":
        this.onNoisy(e.folder, e.path);
        break;
      case "Pruned":
        if (e.removed > 0) this.notify(t("Eski sürümler temizlendi: {n} dosya sürümü, {size} yer açıldı.", { n: e.removed, size: bytes(e.freed_bytes) }));
        break;
      case "Error":
        if (!canli) this.logError(e.message, "senkron");
        this.notify(e.message, "error", undefined, undefined, false);
        break;
    }
  }
}

/** Yolların ortak üst klasörü ("a/b/c.txt", "a/b/d/e" → "a/b"). */
/** Duraklatma bitişini saat olarak verir; bugün değilse "yarın" ya da tarih eklenir. */
export function pauseClock(until: number): string {
  const d = new Date(until * 1000);
  const now = new Date();
  const time = d.toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const tomorrow = new Date(now);
  tomorrow.setDate(now.getDate() + 1);
  if (d.toDateString() === now.toDateString()) return time;
  if (d.toDateString() === tomorrow.toDateString()) return t("yarın {time}", { time });
  return `${d.toLocaleDateString(i18n.locale, { day: "numeric", month: "short" })} ${time}`;
}

export function commonDir(paths: string[]): string {
  if (!paths.length) return "";
  const parts = paths.map((p) => p.split("/").slice(0, -1));
  const first = parts[0];
  let n = first.length;
  for (const p of parts) {
    let i = 0;
    while (i < n && i < p.length && p[i] === first[i]) i++;
    n = i;
  }
  return first.slice(0, n).join("/");
}

export const app = new AppState();
