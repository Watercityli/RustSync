import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";

// Masaüstünün ses kodu (voice.svelte.ts) aynen kullanılıyor. O dosya ekran paylaşımını da çağırıyor;
// telefonda ekran paylaşımı yok, o yüzden onun yerine boş bir taslak veriyoruz.
const stub = fileURLToPath(new URL("./src/lib/screen-stub.ts", import.meta.url));
const noScreen: Plugin = {
  name: "telefonda-ekran-yok",
  enforce: "pre",
  resolveId(source, importer) {
    if (source === "./screen.svelte" && importer?.replace(/\\/g, "/").includes("/desktop/src/lib/")) return stub;
    return null;
  },
};

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [noScreen, svelte()],
  clearScreen: false,
  // Ses işleyicisi (voice-worklet.js) ve logo masaüstüyle ortak.
  publicDir: "../desktop/public",
  resolve: { dedupe: ["svelte", "@tauri-apps/api"] },
  server: { port: 5174, strictPort: true, host: host || false, hmr: host ? { protocol: "ws", host, port: 5175 } : undefined },
  build: { target: "es2022", outDir: "dist" },
});
