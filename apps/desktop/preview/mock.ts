// Sadece tarayıcı önizlemesi için: Tauri IPC'yi sahte verilerle taklit eder. Pakete girmez.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

const scene = new URLSearchParams(location.search).get("s") ?? "pano";
const now = Math.floor(Date.now() / 1000);
const F = "5f1c0f6e-1111-4a3b-9c1d-000000000001";
const enc = (s: string) => Array.from(new TextEncoder().encode(s));
const conflicts = [
  {
    path: "src/planlayici.rs",
    kind: { type: "Text" },
    ours: enc("x"), theirs: enc("y"), base: enc("z"),
    hunks: [
      { id: 0, ours: ["    let hiz = 0.8;\n", "    let menzil = 12;\n"], theirs: ["    let hiz = 1.2;\n"], base: ["    let hiz = 1.0;\n"] },
    ],
  },
  { path: "assets/logo.png", kind: { type: "Binary" }, ours: [1], theirs: [2], base: null, hunks: [] },
];
mockWindows("main");
mockIPC((cmd) => {
  switch (cmd) {
    case "get_settings":
      return { device_name: "EREN-PC", peer_name: scene === "eslesme" ? null : "Arda-Laptop", folders: [{ id: F, path: "C:\\Users\\Eren\\Desktop\\otonomkod", name: "otonomkod", debounce_secs: 20 }] };
    case "get_history":
      return [
        { id: "c3", author: "Arda-Laptop", time: now - 120, merge: false, changed: [{ path: "src/motor/pid.rs", kind: "modified", from: null }, { path: "src/motor/mod.rs", kind: "modified", from: null }] },
        { id: "c2", author: "EREN-PC", time: now - 1900, merge: false, changed: [{ path: "src/planlayici.rs", kind: "added", from: null }, { path: "notlar/eski.md", kind: "deleted", from: null }] },
        { id: "c1", author: "EREN-PC", time: now - 86400 * 2, merge: false, changed: [{ path: "README.md", kind: "added", from: null }] },
      ];
    case "get_file_diff":
      return { before: "pub fn hesapla(e: f32) -> f32 {\n    let kp = 0.6;\n    kp * e\n}\n", after: "pub fn hesapla(e: f32, dt: f32) -> f32 {\n    let kp = 0.6;\n    let ki = 0.05;\n    kp * e + ki * e * dt\n}\n", binary: false };
    case "get_conflicts":
      return conflicts;
    case "get_ignore": return "*.log\n";
    case "get_repo_size": return 3_480_000;
    case "plugin:autostart|is_enabled": return true;
    case "plugin:event|listen": return 1;
    default: return null;
  }
});

await import("../src/main.ts");
const { app } = await import("../src/lib/state.svelte");
setTimeout(() => {
  if (scene === "gecmis") app.route = "gecmis";
  if (scene === "cakisma") app.route = "cakisma";
  if (scene === "ayarlar") app.route = "ayarlar";
  const ev = (payload: unknown) => (app as any).onEvent(payload);
  ev({ type: "PeerOnline", online: true });
  if (scene === "pano") ev({ type: "State", folder: F, state: { type: "Waiting", remaining_secs: 13 } });
  if (scene === "syncing") ev({ type: "State", folder: F, state: { type: "Syncing" } });
  if (scene === "offline") { ev({ type: "PeerOnline", online: false }); ev({ type: "State", folder: F, state: { type: "PeerOffline" } }); }
  if (scene === "synced") ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } });
  if (scene === "cakisma") ev({ type: "State", folder: F, state: { type: "Conflict", conflicts } });
  if (scene === "offer") { ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } }); ev({ type: "FolderOffered", folder: "x", name: "tasarimlar" }); }
}, 50);
void emit;
