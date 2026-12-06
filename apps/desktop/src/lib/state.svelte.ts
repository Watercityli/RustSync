import { listen } from "@tauri-apps/api/event";
import { api, type ChatMsg, type EngineEvent, type FolderState, type Invite, type Settings, type Skipped, type Team, type Transfer } from "./api";
import { checkForUpdate, installUpdate, currentVersion, type UpdateState } from "./update";

export type Notice = { id: number; text: string; tone: "info" | "warn" | "error" | "ok"; action?: { label: string; run: () => void } };
export type View = "klasor" | "sohbet" | "ayarlar";
export type Tab = "genel" | "gecmis" | "cakisma";
export type SettingsTab = "genel" | "ses" | "ekip" | "klasor";
export type InviteState =
  | { kind: "none" }
  | { kind: "open"; invite: Invite }
  | { kind: "closed"; reason: "used" | "expired" | "failed" | "cancelled"; who?: string; message?: string };

class AppState {
  settings = $state<Settings | null>(null);
  team = $state<Team | null>(null);
  states = $state<Record<string, FolderState>>({});
  /** Debounce geri sayımının bittiği an (ms), klasör başına. */
  deadlines = $state<Record<string, number>>({});
  waitTotal = $state<Record<string, number>>({});
  /** Süren aktarımın ilerlemesi (klasör başına). */
  transfers = $state<Record<string, Transfer>>({});
  /** Okunamadığı için atlanan dosyalar (klasör başına). */
  skipped = $state<Record<string, Skipped[]>>({});
  peerOnline = $state<boolean | null>(null);
  offers = $state<{ folder: string; name: string }[]>([]);
  notices = $state<Notice[]>([]);
  view = $state<View>("klasor");
  tab = $state<Tab>("genel");
  settingsTab = $state<SettingsTab>("genel");
  /** Sağdaki üye paneli (dar pencerede kendiliğinden kapanır). */
  membersOpen = $state(typeof window === "undefined" || window.innerWidth >= 1180);
  selected = $state<string | null>(null);
  chat = $state<ChatMsg[]>([]);
  unread = $state(0);
  invite = $state<InviteState>({ kind: "none" });
  inviteOpen = $state(false);
  update = $state<UpdateState>({ kind: "idle" });
  version = $state("");
  private seq = 0;
  private teamTimer: ReturnType<typeof setTimeout> | null = null;

  async init() {
    await this.reload();
    this.chat = await api.chat();
    this.version = await currentVersion();
    await listen<EngineEvent>("engine-event", (e) => this.onEvent(e.payload));
    // Açılışta sessizce güncelleme denetimi.
    setTimeout(() => this.checkUpdate(true), 4000);
  }

  async reload() {
    this.settings = await api.settings();
    this.team = await api.team();
    if (!this.selected || !this.settings.folders.some((f) => f.id === this.selected)) {
      this.selected = this.settings.folders[0]?.id ?? null;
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

  notify(text: string, tone: Notice["tone"] = "info", action?: Notice["action"]) {
    const id = ++this.seq;
    this.notices = [...this.notices, { id, text, tone, action }];
    if (!action) setTimeout(() => this.dismiss(id), 6000);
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
    const path = await open({ directory: true, title: `"${f.name}" nereye indirilsin?` });
    if (typeof path !== "string") return;
    try {
      const at = await api.joinShared(f.id, path);
      this.offers = this.offers.filter((o) => o.folder !== f.id);
      await this.reload();
      this.selected = f.id;
      this.tab = "genel";
      this.open("klasor");
      this.notify(at === path ? `"${f.name}" bu klasöre indiriliyor.` : `"${f.name}" için ${at} oluşturuldu, dosyalar oraya iniyor.`, "ok");
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** Paylaşımı herkes için kapatır (sadece paylaşan). */
  async unshare(id: string, name: string) {
    try {
      await api.unshareFolder(id);
      await this.reload();
      this.notify(`"${name}" artık ekipte paylaşılmıyor. Dosyalara ve zaten senkronlayanların kopyalarına dokunulmadı.`);
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  /** Klasörü senkrondan çıkarır (dosyalar ve geçmiş yerinde kalır). */
  async removeFolder(id: string, unshare = false) {
    const name = this.settings?.folders.find((f) => f.id === id)?.name ?? "Klasör";
    try {
      await api.removeFolder(id);
      if (unshare) await api.unshareFolder(id);
      await this.reload();
      this.notify(
        unshare
          ? `"${name}" senkrondan çıkarıldı ve ekipte paylaşımı kapatıldı. Dosyaların bu bilgisayarda duruyor.`
          : `"${name}" bu bilgisayarda senkrondan çıkarıldı. Dosyaların duruyor; istersen ekip listesinden yeniden katılabilirsin.`,
      );
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async toggleAuto(id: string) {
    const f = this.settings?.folders.find((x) => x.id === id);
    if (!f) return;
    try {
      await api.setAutoSync(id, !f.auto_sync);
      await this.reload();
      this.notify(f.auto_sync ? "Otomatik senkron kapatıldı. Değişiklikler sadece Senkronla'ya bastığında gidip gelecek." : "Otomatik senkron açıldı.");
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
    this.notices = this.notices.filter((n) => n.id !== id);
  }

  open(view: View) {
    this.view = view;
    if (view === "sohbet") this.unread = 0;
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

  private onEvent(e: EngineEvent) {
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
        break;
      case "PeerOnline":
        this.peerOnline = e.online;
        break;
      case "TeamChanged":
        this.refreshTeamSoon();
        break;
      case "Chat": {
        const { type: _, ...m } = e;
        if (!this.chat.some((x) => x.id === m.id)) this.chat = [...this.chat, m].sort((a, b) => a.at - b.at);
        if (this.view !== "sohbet") {
          this.unread += 1;
          this.notify(`${m.name}: ${m.text.length > 80 ? m.text.slice(0, 80) + "…" : m.text}`, "info", {
            label: "Aç",
            run: () => this.open("sohbet"),
          });
        }
        break;
      }
      case "InviteAccepted":
        this.invite = { kind: "closed", reason: "used", who: e.name };
        this.notify(`${e.name} ekibe katıldı.`, "ok");
        this.refreshTeamSoon();
        break;
      case "InviteClosed":
        if (e.reason === "used") break;
        if (this.invite.kind === "open") {
          const reason = e.reason.startsWith("failed") ? "failed" : (e.reason as "expired" | "cancelled");
          this.invite = { kind: "closed", reason, message: e.reason.replace(/^failed: ?/, "") };
        }
        break;
      case "FolderOffered":
        if (!this.offers.some((o) => o.folder === e.folder)) this.offers = [...this.offers, { folder: e.folder, name: e.name }];
        break;
      case "Progress":
        this.transfers = { ...this.transfers, [e.folder]: e.transfer };
        break;
      case "Skipped":
        this.skipped = { ...this.skipped, [e.folder]: e.files };
        break;
      case "LargeFile":
        this.notify(`${e.path} büyük bir dosya (50 MB üstü). Gönderilir ama her sürümü geçmişte yer kaplar.`, "warn");
        break;
      case "NoisyFile":
        this.notify(`${e.path} sürekli değişiyor. Senkrondan hariç tutmak ister misin?`, "warn", {
          label: "Hariç tut",
          run: async () => {
            const cur = await api.getIgnore(e.folder);
            await api.setIgnore(e.folder, `${cur.trimEnd()}\n${e.path.replaceAll("\\", "/")}\n`.trimStart());
            this.notify(`${e.path} artık senkronlanmayacak.`);
          },
        });
        break;
      case "Error":
        this.notify(e.message, "error");
        break;
    }
  }
}

export const app = new AppState();
