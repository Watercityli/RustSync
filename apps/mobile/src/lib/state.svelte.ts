import { listen } from "@tauri-apps/api/event";
import { api, type Approval, type Chat, type FolderState, type Invite, type LocalFolder, type NetSettings, type Status } from "./api";
import { androidBackground } from "./android";
import { t, hataMetni } from "../../../desktop/src/lib/i18n.svelte";
import { dnd } from "../../../desktop/src/lib/dnd.svelte";

export type Tab = "dosyalar" | "sohbet" | "ses" | "ekip";
export type InviteState =
  | { kind: "none" }
  | { kind: "open"; invite: Invite }
  | { kind: "closed"; reason: "used" | "expired" | "failed" | "cancelled" };

class MobileState {
  ready = $state(false);
  status = $state<Status | null>(null);
  chat = $state<Chat[]>([]);
  tab = $state<Tab>("dosyalar");
  /** Okunmamış sohbet mesajı sayısı (sohbet sekmesi açık değilken). */
  unread = $state(0);
  toast = $state<{ text: string; kind: "ok" | "error" } | null>(null);
  /** Davet kodu penceresi (bilgisayardakiyle aynı mantık: 2 dakika, tek kullanımlık). */
  invite = $state<InviteState>({ kind: "none" });
  /** Telefonda senkronlanan klasörler (bilgisayardaki gibi gerçek kopya). */
  folders = $state<LocalFolder[]>([]);
  /** Senkron duraklatıldıysa bitiş zamanı (null: sürdürülene kadar). */
  paused = $state<{ until: number | null } | null>(null);
  /** Bir klasörde dosyalar değişti (gelen ya da giden): açık liste yenilensin. Sayaç. */
  changedTick = $state(0);
  inviteOpen = $state(false);
  /** Ağ ayarları ve şu an mobil veride mi. */
  net = $state<NetSettings>({ wifi_only: true, ask_mb: 10, background: true, metered: false });
  /** Mobil veride cevap bekleyen "şu kadar inecek" soruları. */
  approvals = $state<Approval[]>([]);
  /** Ekranın altında evet/hayır sorusu (mobil veride büyük dosya açarken gibi). */
  question = $state<{ text: string; yes: string; answer: (ok: boolean) => void } | null>(null);
  ask(text: string, yes: string): Promise<boolean> {
    return new Promise((res) => {
      this.question?.answer(false);
      this.question = { text, yes, answer: (ok) => { this.question = null; res(ok); } };
    });
  }
  /** Mobil veride ve bu boyut eşiği aşıyorsa sor (ask_mb 0: her zaman). Wi-Fi'da hep evet. */
  async okOnMobile(size: number, text: string): Promise<boolean> {
    if (!this.net.metered) return true;
    if (this.net.ask_mb > 0 && size <= this.net.ask_mb * 1024 * 1024) return true;
    return this.ask(text, t("İndir"));
  }
  /** Şu an dosya değiştirebiliyor muyuz (izleyici değilse). */
  get canEdit() {
    return this.team?.my_perms?.edit ?? true;
  }
  private toastTimer: ReturnType<typeof setTimeout> | undefined;
  private refreshing: Promise<void> | null = null;

  get team() {
    return this.status?.team ?? null;
  }

  private chatSeq = 0;
  /** Sohbeti baştan alır (biri mesajını düzenledi, sildi ya da tepki verdi). */
  reloadChat() {
    const seq = ++this.chatSeq;
    api.chat().then((c) => { if (seq === this.chatSeq) this.chat = c; }).catch(() => {});
  }
  /** Tek mesajı yeniler; ona yanıt veren mesajların alıntısı da değişmiş olabilir. */
  updateChat(c: Chat) {
    this.chat = this.chat.map((x) => (x.id === c.id ? c : x));
    if (this.chat.some((x) => x.reply?.id === c.id)) this.reloadChat();
  }

  /** Telefondaki klasör listesini yeniden okur. */
  async loadFolders() {
    this.folders = await api.folders().catch(() => this.folders);
    this.syncBackground();
    const ps = await api.pauseState().catch(() => null);
    if (ps) this.paused = ps.paused ? { until: ps.until } : null;
  }

  /** Arka plan servisi: ayar açıksa ve telefonda senkron klasör varsa çalışsın (boşuna bildirim durmasın). */
  syncBackground() {
    androidBackground(this.net.background && this.folders.length > 0);
  }

  async loadNet() {
    this.net = await api.netSettings().catch(() => this.net);
    this.approvals = await api.approvals().catch(() => this.approvals);
    this.syncBackground();
  }

  async saveNet(next: Partial<NetSettings>) {
    const n = { ...this.net, ...next };
    try {
      await api.setNetSettings(n.wifi_only, n.ask_mb, n.background);
      this.net = n;
      this.syncBackground();
    } catch (e) {
      this.notify(String(e), "error");
    }
  }

  async start() {
    await this.loadNet();
    await listen<boolean>("ag-degisti", (e) => {
      this.net = { ...this.net, metered: !!e.payload };
      if (!e.payload) this.approvals = [];
    });
    await listen<Approval>("onay-gerek", (e) => {
      this.approvals = [...this.approvals.filter((a) => a.folder !== e.payload.folder), e.payload];
    });
    await this.refresh();
    await this.loadFolders();
    if (this.team) this.chat = await api.chat().catch(() => []);
    this.ready = true;
    await listen<Record<string, unknown> | string>("engine-event", (e) => {
      const p = e.payload;
      // Motor olayları {"type": "Chat", ...} biçiminde geliyor (eskiden {"Chat": {...}} sanılıyordu,
      // bu yüzden telefonda yeni mesajlar uygulama yeniden açılana kadar görünmüyordu). İkisini de anlıyoruz.
      const kind = typeof p === "string" ? p : typeof p.type === "string" ? p.type : Object.keys(p)[0];
      if (kind === "TeamChanged" || kind === "PeerOnline" || kind === "InviteClosed") this.refresh();
      if (kind === "InviteClosed" && typeof p === "object" && this.invite.kind === "open") {
        // Kod kullanıldıysa yeni gelen birkaç saniye içinde üye listesinde belirir.
        const r = String(p.reason ?? "");
        const reason = r === "used" ? "used" : r.startsWith("failed") ? "failed" : r === "cancelled" ? "cancelled" : "expired";
        this.invite = { kind: "closed", reason };
        if (reason === "used") this.notify(t("Davet kodu kullanıldı; yeni üye ekibe katılıyor."));
      }
      if (kind === "TeamChanged") this.loadFolders();
      if (kind === "State" && typeof p === "object") {
        const id = String(p.folder);
        const st = p.state as FolderState;
        const f = this.folders.find((x) => x.id === id);
        if (f) f.state = st;
        else this.loadFolders();
        if (st.type === "Synced") this.changedTick++;
      }
      if (kind === "Delivered") this.changedTick++;
      if (kind === "PauseChanged" && typeof p === "object") this.paused = p.paused ? { until: (p.until as number | null) ?? null } : null;
      if (kind === "ReadOnlyReverted" && typeof p === "object") {
        const copy = String((p.copies as string[] | undefined)?.[0] ?? "");
        if (copy) this.notify(t("Bu klasörde dosya değiştirme iznin yok; değişikliğin geri alındı, yazdığın \"{copy}\" olarak duruyor.", { copy }), "error");
      }
      if (kind === "ChatChanged") this.reloadChat();
      else if (kind === "Chat" && typeof p === "object") {
        const c = (typeof p.type === "string" ? p : p.Chat) as Chat;
        if (!this.chat.some((x) => x.id === c.id)) {
          // Çevrim dışıyken yazılıp sonradan gelen mesaj en alta değil, zamanına göre yerine girsin
          // (bilgisayardaki gibi); yoksa sıra ve gün ayırıcıları karışıyordu.
          this.chat = [...this.chat, c].sort((a, b) => a.at - b.at).slice(-500);
          if (this.tab !== "sohbet" && !c.mine) {
            this.unread++;
            // Bilgisayardaki gibi kısa bir haber; rahatsız etme açıkken sadece seslenilince.
            const text = c.text.length > 80 ? c.text.slice(0, 80) + "…" : c.text || c.attachment?.name || "";
            if (c.mentions_me) this.notify(t("{name} senden bahsetti: {text}", { name: c.name, text }));
            else if (!dnd.on) this.notify(`${c.name}: ${text}`);
          }
        }
      }
    });
    // Uygulama arka plandan dönünce ya da ağ geri gelince bağlantıları tazele (telefon uykudayken
    // bağlantılar kopmuş, Wi-Fi/mobil veri değişmiş olabilir), sonra ekranı güncelle.
    const wake = () => {
      api.resume().catch(() => {});
      this.refresh();
      if (this.team) api.chat().then((c) => (this.chat = c)).catch(() => {});
    };
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible") wake();
    });
    window.addEventListener("online", wake);
  }

  /** Aynı anda tek tazeleme; üst üste gelen olaylar birleşir. */
  refresh(): Promise<void> {
    if (this.refreshing) return this.refreshing;
    this.refreshing = (async () => {
      try {
        const had = !!this.team;
        this.status = await api.status();
        if (!had && this.team) this.chat = await api.chat().catch(() => []);
      } catch (e) {
        this.notify(String(e), "error");
      } finally {
        this.refreshing = null;
      }
    })();
    return this.refreshing;
  }

  /** Yeni davet kodu ister; öncekini geçersiz kılar. */
  async newInvite() {
    try {
      this.invite = { kind: "open", invite: await api.createInvite() };
    } catch (e) {
      this.invite = { kind: "none" };
      this.notify(String(e), "error");
    }
  }

  notify(text: string, kind: "ok" | "error" = "ok") {
    // Telefonun arka tarafından gelen hatalar Türkçe; İngilizce seçiliyse çevrilsin.
    if (kind === "error") text = hataMetni(text);
    this.toast = { text, kind };
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => (this.toast = null), kind === "error" ? 5000 : 2500);
  }
}

export const m = new MobileState();
