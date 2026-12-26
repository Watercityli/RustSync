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
// Arka taraftan gelen hata metnini İngilizceye çevirir: önce birebir, sonra {..} kalıplarıyla.
let kaliplar: { re: RegExp; adlar: string[]; en: string; sabit: number }[] | null = null;
export function hataMetni(s: string): string {
  if (i18n.lang !== "en") return s;
  const ham = s.replace(/^Error:\s*/, "").trim();
  if (dict[ham]) return dict[ham];
  kaliplar ??= Object.entries(dict)
    // En az birkaç harf sabit olsun; yoksa "{role}: {perm}" gibi kalıplar her şeye uyar.
    .filter(([k]) => /\{\w*\}/.test(k) && k.replace(/\{\w*\}/g, "").replace(/[^\p{L}]/gu, "").length >= 4)
    .map(([k, en]) => {
      const adlar: string[] = [];
      const kacis = k.split(/\{(\w*)\}/).map((p, i) => (i % 2 ? (adlar.push(p), "(.+?)") : p.replace(/[.*+?^$()|[\]\\]/g, "\\$&"))).join("");
      return { re: new RegExp(`^${kacis}$`, "s"), adlar, en, sabit: k.replace(/\{\w*\}/g, "").length };
    })
    // Birden çok kalıp uyabilir; sabit kısmı en uzun olan (en özel) önce denensin.
    .sort((a, b) => b.sabit - a.sabit);
  for (const k of kaliplar) {
    const m = ham.match(k.re);
    if (m) return k.en.replace(/\{(\w*)\}/g, (x, ad) => { const i = k.adlar.indexOf(ad); return i >= 0 ? m[i + 1] : x; });
  }
  return s;
}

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

/** Aramada büyük/küçük harf ve Türkçe harf farkını yok sayar: "Image" de "image" de "ımage" de aynı.
 *  Eskiden toLocaleLowerCase("tr") kullanılıyordu; o "I"yı "ı" yapıyor, "image" araması "Image.png"yi bulamıyordu. */
export function katla(s: string): string {
  return s.toLocaleLowerCase("tr").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/ı/g, "i");
}
