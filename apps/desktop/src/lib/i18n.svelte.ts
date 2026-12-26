/// <reference types="vite/client" />
// Arayüz dili. Kaynak metinler Türkçe yazılır ve anahtar olarak kullanılır;
// İngilizce karşılıkları lib/i18n/*.ts dosyalarındaki sözlüklerdedir (her dosya bir ekranın metinleri).
// Sözlükte olmayan metin Türkçe görünür, böylece eksik çeviri arayüzü bozmaz.

import { yerliDil } from "./canli";

export type Lang = "tr" | "en";
const KEY = "rustsync.lang";
// OtonomSync dönemindeki anahtar; ayarlar kaybolmasın diye bir kez taşınır.
try {
  const old = localStorage.getItem("otonomsync.lang");
  if (old !== null && localStorage.getItem(KEY) === null) localStorage.setItem(KEY, old);
} catch {
  /* depolama yok */
}

function initial(): Lang {
  try {
    const v = localStorage.getItem(KEY);
    if (v === "tr" || v === "en") return v;
  } catch {
    /* depolama yoksa sistem diline bak */
  }
  return (navigator.language || "tr").toLowerCase().startsWith("tr") ? "tr" : "en";
}

class I18n {
  lang = $state<Lang>(initial());
  set(l: Lang) {
    this.lang = l;
    try {
      localStorage.setItem(KEY, l);
    } catch {
      /* yoksay */
    }
    document.documentElement.lang = l;
    // Yerel (Slint) pencere de aynı dile geçsin.
    yerliDil(l);
  }
  /** Tarih ve sayı biçimleri için yerel ayar. */
  get locale() {
    return this.lang === "en" ? "en-GB" : "tr-TR";
  }
}

export const i18n = new I18n();
if (typeof document !== "undefined") document.documentElement.lang = i18n.lang;

const dict: Record<string, string> = Object.assign(
  {},
  ...Object.values(import.meta.glob<Record<string, string>>("./i18n/*.ts", { eager: true, import: "default" })),
);

/** Yüzde: Türkçede işaret önde (%80), İngilizcede arkada (80%). */
export function yuzde(n: number): string {
  return i18n.lang === "en" ? `${n}%` : `%${n}`;
}

/**
 * Metni seçili dile çevirir. `{ad}` biçimindeki yer tutucular `vars` ile doldurulur:
 * t("{n} üye", { n: 4 }) → "4 üye" / "4 members".
 */
export function t(s: string, vars?: Record<string, string | number>): string {
  let out = i18n.lang === "en" ? (dict[s] ?? s) : s;
  // "{n} new error|{n} new errors": İngilizcede tekil/çoğul ayrımı. n 1 ise soldaki, değilse sağdaki.
  if (out.includes("|")) {
    const [bir, cok] = out.split("|");
    out = vars && Number(vars.n) === 1 ? bir : cok;
  }
  if (vars) out = out.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  return out;
}
