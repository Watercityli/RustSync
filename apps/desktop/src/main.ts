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

mount(App, { target: document.getElementById("app")! });
