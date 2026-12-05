import { listen } from "@tauri-apps/api/event";
import { api, type EngineEvent, type FolderState, type Settings } from "./api";

export type Notice = { id: number; text: string; tone: "info" | "warn" | "error"; action?: { label: string; run: () => void } };
export type Route = "pano" | "gecmis" | "cakisma" | "ayarlar";

class AppState {
  settings = $state<Settings | null>(null);
  states = $state<Record<string, FolderState>>({});
  /** Debounce geri sayımının bittiği an (ms), klasör başına. */
  deadlines = $state<Record<string, number>>({});
  waitTotal = $state<Record<string, number>>({});
  peerOnline = $state<boolean | null>(null);
  offers = $state<{ folder: string; name: string }[]>([]);
  notices = $state<Notice[]>([]);
  route = $state<Route>("pano");
  selected = $state<string | null>(null);
  private seq = 0;

  async init() {
    await this.reload();
    await listen<EngineEvent>("engine-event", (e) => this.onEvent(e.payload));
  }

  async reload() {
    this.settings = await api.settings();
    if (!this.selected || !this.settings.folders.some((f) => f.id === this.selected)) {
      this.selected = this.settings.folders[0]?.id ?? null;
    }
  }

  notify(text: string, tone: Notice["tone"] = "info", action?: Notice["action"]) {
    const id = ++this.seq;
    this.notices = [...this.notices, { id, text, tone, action }];
    if (!action) setTimeout(() => this.dismiss(id), 6000);
  }

  dismiss(id: number) {
    this.notices = this.notices.filter((n) => n.id !== id);
  }

  private onEvent(e: EngineEvent) {
    switch (e.type) {
      case "State":
        this.states = { ...this.states, [e.folder]: e.state };
        if (e.state.type === "Waiting") {
          const end = Date.now() + e.state.remaining_secs * 1000;
          const prev = this.deadlines[e.folder];
          if (!prev || Math.abs(prev - end) > 900) {
            this.deadlines = { ...this.deadlines, [e.folder]: end };
            const total = this.settings?.folders.find((f) => f.id === e.folder)?.debounce_secs ?? 20;
            this.waitTotal = { ...this.waitTotal, [e.folder]: Math.max(total, e.state.remaining_secs) };
          }
        } else {
          const { [e.folder]: _, ...rest } = this.deadlines;
          this.deadlines = rest;
        }
        break;
      case "PeerOnline":
        this.peerOnline = e.online;
        break;
      case "Paired":
        this.notify(`${e.name} ile eşleşildi.`);
        this.reload();
        break;
      case "FolderOffered":
        if (!this.offers.some((o) => o.folder === e.folder)) this.offers = [...this.offers, { folder: e.folder, name: e.name }];
        break;
      case "LargeFile":
        this.notify(`${e.path} 50 MB'tan büyük. Geçmişte yer kaplar; hariç tutmayı düşünebilirsin.`, "warn");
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
