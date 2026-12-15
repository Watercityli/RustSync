import { listen } from "@tauri-apps/api/event";
import { api, type Chat, type Status } from "./api";

export type Tab = "dosyalar" | "sohbet" | "ses" | "ekip";

class MobileState {
  ready = $state(false);
  status = $state<Status | null>(null);
  chat = $state<Chat[]>([]);
  tab = $state<Tab>("dosyalar");
  /** Okunmamış sohbet mesajı sayısı (sohbet sekmesi açık değilken). */
  unread = $state(0);
  toast = $state<{ text: string; kind: "ok" | "error" } | null>(null);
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

  async start() {
    await this.refresh();
    if (this.team) this.chat = await api.chat().catch(() => []);
    this.ready = true;
    await listen<Record<string, unknown> | string>("engine-event", (e) => {
      const p = e.payload;
      // Motor olayları {"type": "Chat", ...} biçiminde geliyor (eskiden {"Chat": {...}} sanılıyordu,
      // bu yüzden telefonda yeni mesajlar uygulama yeniden açılana kadar görünmüyordu). İkisini de anlıyoruz.
      const kind = typeof p === "string" ? p : typeof p.type === "string" ? p.type : Object.keys(p)[0];
      if (kind === "TeamChanged" || kind === "PeerOnline" || kind === "InviteClosed") this.refresh();
      if (kind === "ChatChanged") this.reloadChat();
      else if (kind === "Chat" && typeof p === "object") {
        const c = (typeof p.type === "string" ? p : p.Chat) as Chat;
        if (!this.chat.some((x) => x.id === c.id)) {
          this.chat = [...this.chat.slice(-499), c];
          if (this.tab !== "sohbet" && !c.mine) this.unread++;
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

  notify(text: string, kind: "ok" | "error" = "ok") {
    this.toast = { text, kind };
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => (this.toast = null), kind === "error" ? 5000 : 2500);
  }
}

export const m = new MobileState();
