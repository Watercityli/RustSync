// Rahatsız etme: sohbet ve senkron bildirimleri bir süreliğine susar; sadece biri @ ile seslenince
// (ya da @herkes yazınca) haber gelir. Okunmamış sayısı yine artar, hiçbir mesaj kaybolmaz.
// Bilgisayarda ve telefonda aynı modül; ayar o cihazda saklanır.
import { t, i18n } from "./i18n.svelte";

const KEY = "rustsync.dnd";
/** Süresiz: kullanıcı kapatana kadar. */
const FOREVER = Number.MAX_SAFE_INTEGER;

export type DndMode = "off" | "1h" | "3h" | "morning" | "forever";

function load(): number {
  try {
    const v = Number(localStorage.getItem(KEY) ?? 0);
    return Number.isFinite(v) ? v : 0;
  } catch {
    return 0;
  }
}

class Dnd {
  /** Bitiş (ms); 0 kapalı. */
  until = $state(load());
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.arm();
  }

  get on(): boolean {
    return this.until > Date.now();
  }

  set(mode: DndMode) {
    const now = Date.now();
    if (mode === "off") this.until = 0;
    else if (mode === "1h") this.until = now + 3600_000;
    else if (mode === "3h") this.until = now + 3 * 3600_000;
    else if (mode === "forever") this.until = FOREVER;
    else {
      // Yarın sabah 08:00.
      const d = new Date();
      d.setDate(d.getDate() + (d.getHours() < 8 ? 0 : 1));
      d.setHours(8, 0, 0, 0);
      this.until = d.getTime();
    }
    try {
      localStorage.setItem(KEY, String(this.until));
    } catch {
      /* depolama yoksa sadece bu oturumda */
    }
    this.arm();
  }

  /** Süre dolunca arayüz kendiliğinden "kapalı"ya dönsün. */
  private arm() {
    clearTimeout(this.timer);
    if (!this.on || this.until === FOREVER) return;
    const left = Math.min(this.until - Date.now(), 2 ** 31 - 1);
    this.timer = setTimeout(() => {
      this.until = 0;
    }, left);
  }

  /** "Rahatsız etme · 15:30'a kadar" gibi. */
  label(): string {
    if (!this.on) return t("Kapalı");
    if (this.until === FOREVER) return t("Sen kapatana kadar");
    const d = new Date(this.until);
    const today = new Date().toDateString() === d.toDateString();
    const hm = d.toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
    return today ? t("{time}'e kadar", { time: hm }) : t("Yarın {time}'e kadar", { time: hm });
  }
}

export const dnd = new Dnd();
