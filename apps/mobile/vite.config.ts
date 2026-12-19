import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Masaüstünün ses, ekran izleme ve kamera kodu (voice/screen/camera.svelte.ts) aynen kullanılıyor.
// 0.9.42'ye kadar ekran kodunun yerine boş bir taslak veriliyordu; artık telefon da yayın izliyor.

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // Ses işleyicisi (voice-worklet.js) ve logo masaüstüyle ortak.
  publicDir: "../desktop/public",
  resolve: { dedupe: ["svelte", "@tauri-apps/api"] },
  server: { port: 5174, strictPort: true, host: host || false, hmr: host ? { protocol: "ws", host, port: 5175 } : undefined },
  build: { target: "es2022", outDir: "dist" },
});
