import "./fonts.css";
import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { app } from "./lib/state.svelte";

// Arayüzde yakalanmayan hatalar da hata izlemeye düşsün.
window.addEventListener("error", (e) => {
  // Tarayıcının "ResizeObserver loop …" uyarısı hata değil (bir sonraki karede yine haber veriliyor);
  // sekmeler sığdırılırken çıkıyordu ve kullanıcıya kırmızı "yeni hata" diye görünüyordu.
  if (/^ResizeObserver loop/.test(e.message ?? "")) return;
  app.logError(e.message || String(e.error), "arayüz", e.error?.stack ?? `${e.filename}:${e.lineno}:${e.colno}`);
});
window.addEventListener("unhandledrejection", (e) => {
  const r = e.reason as { message?: string; stack?: string } | string;
  app.logError(typeof r === "string" ? r : (r?.message ?? String(r)), "arayüz", typeof r === "string" ? undefined : r?.stack);
});

// Boş bir yere sağ tıklayınca tarayıcının kendi menüsü çıkıyordu (Geri, Yenile, Yazdır…). "Yenile"ye
// basan uygulamanın penceresini baştan yüklüyordu, "Geri" ise sayfadan çıkarıyordu. Kendi menümüz olan
// yerler (mesaj, klasör) zaten kendisi açıyor; yazı kutularında ve seçili yazıda kopyala/yapıştır kalsın.
window.addEventListener("contextmenu", (e) => {
  if (e.defaultPrevented) return;
  const el = e.target as HTMLElement | null;
  if (el?.closest("input, textarea, [contenteditable=''], [contenteditable='true']")) return;
  if (window.getSelection()?.toString()) return;
  e.preventDefault();
});

// Aynı sebeple tarayıcının yenile/geri/ileri tuşları da uygulamada iş yapmasın (F5, Ctrl+R, Alt+←/→).
window.addEventListener("keydown", (e) => {
  const k = e.key;
  const yenile = k === "F5" || k === "BrowserRefresh" || ((e.ctrlKey || e.metaKey) && (k === "r" || k === "R"));
  const gezin = k === "BrowserBack" || k === "BrowserForward" || (e.altKey && (k === "ArrowLeft" || k === "ArrowRight"));
  if (yenile || gezin) e.preventDefault();
});

mount(App, { target: document.getElementById("app")! });
