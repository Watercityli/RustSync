// Sadece tarayıcı önizlemesi için: Tauri IPC'yi sahte verilerle taklit eder. Pakete girmez.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
// Sürümü elle yazmıyoruz, gerçek uygulama da bunu okuyor. Yoksa ekran görüntülerinde eski sürüm kalıyordu.
import tauriConf from "../src-tauri/tauri.conf.json";

const scene = new URLSearchParams(location.search).get("s") ?? "pano";
// Her sahne temiz başlasın: önceki sahnenin kaydettiği görünüm ya da dil sonrakine sızmasın.
// `&lang=tr` / `&lang=en` ile dil sabitlenebilir; yoksa tarayıcının diline bakılır.
localStorage.clear();
const lang = new URLSearchParams(location.search).get("lang");
if (lang === "tr" || lang === "en") localStorage.setItem("rustsync.lang", lang);
const now = Math.floor(Date.now() / 1000);
const F = "5f1c0f6e-1111-4a3b-9c1d-000000000001";
const F2 = "5f1c0f6e-1111-4a3b-9c1d-000000000002";
const VERSION: string = tauriConf.version;
const NEXT = VERSION.replace(/\d+$/, (n) => String(Number(n) + 1));
const enc = (s: string) => Array.from(new TextEncoder().encode(s));
const ME = "a1".repeat(32), TOPRAK = "b2".repeat(32), CAN = "c3".repeat(32), DENIZ = "d4".repeat(32);

const conflicts = [
  {
    path: "src/planlayici.rs",
    kind: { type: "Text" },
    ours: enc("x"), theirs: enc("y"), base: enc("z"),
    hunks: [{ id: 0, ours: ["    let hiz = 0.8;\n", "    let menzil = 12;\n"], theirs: ["    let hiz = 1.2;\n"], base: ["    let hiz = 1.0;\n"] }],
  },
  { path: "assets/logo.png", kind: { type: "Binary" }, ours: [1], theirs: [2], base: null, hunks: [] },
];
const team = {
  id: "team",
  name: "Atölye Ekibi",
  members: [
    { id: ME, name: "Masaüstü", me: true, online: true, in_voice: false, voice_connected: false, working: [], folders: [F], role: "owner", joined_at: now - 86400 * 60 },
    { id: TOPRAK, name: "Atölye-PC", me: false, online: true, in_voice: true, voice_connected: true, working: [{ folder: F, paths: ["src/motor/pid.rs", "src/motor/mod.rs"] }], folders: [F], role: "admin", joined_at: now - 86400 * 58 },
    { id: CAN, name: "Dizüstü", me: false, online: true, in_voice: false, voice_connected: false, working: [], folders: [F, F2], role: "member", joined_at: now - 86400 * 30 },
    { id: DENIZ, name: "Tablet", me: false, online: false, in_voice: false, voice_connected: false, working: [], folders: [F], role: "member", joined_at: now - 86400 * 3 },
  ],
  folders: [
    { id: F, name: "ornek-proje", shared_by: "Masaüstü", joined: scene !== "bos", mine: true, synced_by: ["Atölye-PC", "Dizüstü"] },
    { id: F2, name: "tasarimlar", shared_by: "Dizüstü", joined: false, mine: false, synced_by: ["Dizüstü"] },
    ...(scene === "bos" ? [{ id: "5f1c0f6e-1111-4a3b-9c1d-000000000003", name: "portfolio", shared_by: "Masaüstü", joined: false, mine: true, synced_by: ["Atölye-PC"] }] : []),
  ],
  settings: { keep_versions: 25, members_can_invite: true },
  locks: [
    { folder: F, path: "src/motor/pid.rs", owner: TOPRAK, owner_name: "Atölye-PC", at: Date.now() - 40 * 60_000, mine: false },
    { folder: F, path: "README.md", owner: ME, owner_name: "Masaüstü", at: Date.now() - 5 * 60_000, mine: true },
  ],
  my_role: "owner",
  can_manage: true,
  can_invite: true,
};
const chat = [
  { id: "1", from: TOPRAK, name: "Atölye-PC", mine: false, at: now - 3600 * 3, text: "PID katsayılarını güncelledim, test eder misiniz?" },
  { id: "2", from: TOPRAK, name: "Atölye-PC", mine: false, at: now - 3600 * 3 + 40, text: "@Masaüstü src/motor/pid.rs içinde.", mentions_me: true },
  { id: "3", from: ME, name: "Masaüstü", mine: true, at: now - 3600 * 2, text: "Bakıyorum, planlayıcıda da hız sınırını değiştiriyorum.", reply: { id: "2", name: "Atölye-PC", text: "@Masaüstü src/motor/pid.rs içinde.", missing: false }, edited_at: now - 3500, reactions: [{ emoji: "👍", count: 2, mine: false, names: ["Atölye-PC", "Dizüstü"] }] },
  { id: "4", from: CAN, name: "Dizüstü", mine: false, at: now - 600, text: "Yeni logo taslaklarını tasarimlar klasörüne koydum 🎨", reactions: [{ emoji: "🎉", count: 1, mine: true, names: ["Masaüstü"] }, { emoji: "🔥", count: 1, mine: false, names: ["Atölye-PC"] }] },
  { id: "5", from: CAN, name: "Dizüstü", mine: false, at: now - 580, text: "İlki bu:", attachment: { name: "logo-taslak-1.png", path: "attachments/c/a1-logo.png", size: 284_113, mime: "image/png", kind: "image" } },
  { id: "6", from: ME, name: "Masaüstü", mine: true, at: now - 300, text: "", attachment: { name: "sesli-mesaj.webm", path: "attachments/e/v1.webm", size: 41_220, mime: "audio/webm", kind: "audio", duration_ms: 14_000 } },
  { id: "7", from: TOPRAK, name: "Atölye-PC", mine: false, at: now - 120, text: "Test raporu ekte.", attachment: { name: "pid-test-raporu.pdf", path: "attachments/t/r.pdf", size: 1_204_551, mime: "application/pdf", kind: "file" } },
];


// ---- Ekran paylaşımı seçicisi için sahte pencereler ----
// Gerçek bir masaüstü yok; her kaynak için tuvale basit bir pencere çiziyoruz.
const SOURCES = [
  { id: "m:1", kind: "screen", title: "Ekran 1", app: "", width: 2560, height: 1440, primary: true, minimized: false, own: false },
  { id: "m:2", kind: "screen", title: "Ekran 2", app: "", width: 1920, height: 1080, primary: false, minimized: false, own: false },
  { id: "w:1", kind: "window", title: "planlayici.rs - ornek-proje - Visual Studio Code", app: "Visual Studio Code", width: 1600, height: 1000, primary: false, minimized: false, own: false },
  { id: "w:2", kind: "window", title: "Yapılacaklar - Tarayıcı", app: "Tarayıcı", width: 1440, height: 900, primary: false, minimized: false, own: false },
  { id: "w:3", kind: "window", title: "Montaj 3B - Tasarım", app: "Tasarım", width: 1600, height: 900, primary: false, minimized: false, own: false },
  { id: "w:4", kind: "window", title: "Terminal", app: "Windows Terminal", width: 1100, height: 650, primary: false, minimized: false, own: false },
  { id: "w:5", kind: "window", title: "ornek-proje", app: "Dosya Gezgini", width: 1200, height: 760, primary: false, minimized: false, own: false },
  { id: "w:6", kind: "window", title: "Sunum taslağı", app: "Sunu", width: 1280, height: 720, primary: false, minimized: true, own: false },
  { id: "w:7", kind: "window", title: "RustSync", app: "RustSync", width: 1280, height: 800, primary: false, minimized: false, own: true },
];
const ICON_COL: Record<string, string> = { "w:1": "#2f80ed", "w:2": "#5b8cff", "w:3": "#3ddc97", "w:4": "#4b5568", "w:5": "#7aa2ff", "w:6": "#9a8cff", "w:7": "#5b8cff" };
let tick = 0;
function drawWin(g: CanvasRenderingContext2D, id: string, x: number, y: number, w: number, h: number) {
  g.save(); g.translate(x, y);
  const bar = Math.max(10, h * 0.06);
  if (id === "w:1") {
    g.fillStyle = "#1e1e1e"; g.fillRect(0, 0, w, h);
    g.fillStyle = "#252526"; g.fillRect(0, 0, w * 0.2, h);
    g.fillStyle = "#333"; g.fillRect(0, 0, w, bar);
    const cols = ["#569cd6", "#9cdcfe", "#ce9178", "#6a9955", "#dcdcaa", "#c586c0"];
    for (let i = 0; i < 26; i++) { g.fillStyle = cols[(i * 7) % cols.length]; g.fillRect(w * 0.23 + ((i * 37) % 5) * w * 0.02, bar + 8 + i * h * 0.033, w * (0.2 + ((i * 53) % 9) * 0.04), h * 0.014); }
    for (let i = 0; i < 9; i++) { g.fillStyle = "#4a4a4a"; g.fillRect(w * 0.02, bar + 10 + i * h * 0.05, w * 0.14, h * 0.016); }
  } else if (id === "w:2") {
    g.fillStyle = "#f6f7fb"; g.fillRect(0, 0, w, h);
    g.fillStyle = "#dfe3ec"; g.fillRect(0, 0, w, bar * 1.6);
    g.fillStyle = "#fff"; g.fillRect(w * 0.15, bar * 0.4, w * 0.6, bar * 0.8);
    g.fillStyle = "#5b8cff"; g.fillRect(w * 0.12, bar * 2.6, w * 0.3, h * 0.05);
    for (let i = 0; i < 6; i++) { g.fillStyle = i % 2 ? "#e8ecf5" : "#eef1f8"; g.fillRect(w * 0.12, bar * 3 + h * 0.08 + i * h * 0.11, w * 0.76, h * 0.09); g.fillStyle = i < 2 ? "#3ddc97" : "#c9cfdd"; g.beginPath(); g.arc(w * 0.15, bar * 3 + h * 0.125 + i * h * 0.11, h * 0.018, 0, 7); g.fill(); g.fillStyle = "#9aa3b5"; g.fillRect(w * 0.18, bar * 3 + h * 0.115 + i * h * 0.11, w * (0.3 + (i % 3) * 0.1), h * 0.02); }
  } else if (id === "w:3") {
    const gr = g.createLinearGradient(0, 0, 0, h); gr.addColorStop(0, "#2a3346"); gr.addColorStop(1, "#11161f"); g.fillStyle = gr; g.fillRect(0, 0, w, h);
    g.fillStyle = "#1a2030"; g.fillRect(0, 0, w, bar); g.fillRect(w * 0.82, bar, w * 0.18, h);
    g.strokeStyle = "rgba(255,255,255,0.06)"; for (let i = 0; i < 14; i++) { g.beginPath(); g.moveTo(0, h * 0.55 + i * h * 0.04); g.lineTo(w * 0.82, h * 0.55 + i * h * 0.04); g.stroke(); }
    const cx = w * 0.4 + Math.sin(tick / 3) * w * 0.02, cy = h * 0.5, r = h * 0.22;
    g.fillStyle = "#5b8cff"; g.beginPath(); g.moveTo(cx, cy - r); g.lineTo(cx + r, cy - r * 0.5); g.lineTo(cx, cy); g.lineTo(cx - r, cy - r * 0.5); g.fill();
    g.fillStyle = "#3a62c4"; g.beginPath(); g.moveTo(cx - r, cy - r * 0.5); g.lineTo(cx, cy); g.lineTo(cx, cy + r); g.lineTo(cx - r, cy + r * 0.5); g.fill();
    g.fillStyle = "#7aa2ff"; g.beginPath(); g.moveTo(cx + r, cy - r * 0.5); g.lineTo(cx, cy); g.lineTo(cx, cy + r); g.lineTo(cx + r, cy + r * 0.5); g.fill();
  } else if (id === "w:4") {
    g.fillStyle = "#0c0c10"; g.fillRect(0, 0, w, h); g.fillStyle = "#1f1f27"; g.fillRect(0, 0, w, bar);
    for (let i = 0; i < 14; i++) { g.fillStyle = i % 4 === 0 ? "#3ddc97" : "#b8c0d0"; g.fillRect(w * 0.03, bar + 8 + i * h * 0.06, w * (0.15 + ((i * 29) % 7) * 0.07), h * 0.022); }
  } else if (id === "w:5") {
    g.fillStyle = "#1b1f2a"; g.fillRect(0, 0, w, h); g.fillStyle = "#232838"; g.fillRect(0, 0, w, bar * 1.8); g.fillRect(0, 0, w * 0.2, h);
    for (let i = 0; i < 12; i++) { const cx = w * 0.25 + (i % 6) * w * 0.12, cy = bar * 2.5 + Math.floor(i / 6) * h * 0.3; g.fillStyle = i % 3 ? "#7aa2ff" : "#ffd27a"; g.fillRect(cx, cy, w * 0.08, h * 0.12); g.fillStyle = "#8a93a8"; g.fillRect(cx, cy + h * 0.15, w * 0.08, h * 0.02); }
  } else {
    g.fillStyle = "#0a0d14"; g.fillRect(0, 0, w, h); g.fillStyle = "#080b11"; g.fillRect(0, 0, w * 0.2, h);
    g.fillStyle = "#5b8cff"; g.beginPath(); g.arc(w * 0.55, h * 0.45, h * 0.16, -1.57, -1.57 + 4.6); g.lineWidth = h * 0.03; g.strokeStyle = "#5b8cff"; g.stroke();
    g.fillStyle = "#161b28"; for (let i = 0; i < 4; i++) g.fillRect(w * 0.3, h * 0.7 + i * h * 0.06, w * 0.5, h * 0.04);
  }
  g.restore();
}
function drawScreen(g: CanvasRenderingContext2D, id: string, w: number, h: number) {
  const gr = g.createLinearGradient(0, 0, w, h);
  if (id === "m:1") { gr.addColorStop(0, "#0d1a3a"); gr.addColorStop(1, "#2b4fae"); } else { gr.addColorStop(0, "#141824"); gr.addColorStop(1, "#30405f"); }
  g.fillStyle = gr; g.fillRect(0, 0, w, h);
  if (id === "m:1") { drawWin(g, "w:1", w * 0.04, h * 0.06, w * 0.56, h * 0.78); drawWin(g, "w:7", w * 0.5, h * 0.2, w * 0.46, h * 0.66); }
  else { drawWin(g, "w:3", w * 0.08, h * 0.08, w * 0.84, h * 0.76); }
  g.fillStyle = "rgba(8,11,17,0.92)"; g.fillRect(0, h * 0.94, w, h * 0.06);
}
function mockThumb(id: string, mw: number, mh: number): ArrayBuffer {
  const s = SOURCES.find((x) => x.id === id);
  if (!s) return new ArrayBuffer(0);
  tick++;
  const sc = Math.min(mw / s.width, mh / s.height);
  const w = Math.max(2, Math.round(s.width * sc)), h = Math.max(2, Math.round(s.height * sc));
  const c = document.createElement("canvas"); c.width = w; c.height = h;
  const g = c.getContext("2d")!;
  if (s.kind === "screen") drawScreen(g, id, w, h); else drawWin(g, id, 0, 0, w, h);
  const rgba = g.getImageData(0, 0, w, h).data;
  const ic = document.createElement("canvas"); ic.width = 32; ic.height = 32;
  const ig = ic.getContext("2d")!;
  const hasIcon = s.kind === "window";
  if (hasIcon) {
    ig.fillStyle = ICON_COL[id] ?? "#5b8cff"; ig.beginPath(); (ig as any).roundRect(2, 2, 28, 28, 7); ig.fill();
    ig.fillStyle = "#fff"; ig.font = "bold 16px sans-serif"; ig.textAlign = "center"; ig.textBaseline = "middle"; ig.fillText(s.app[0] ?? "?", 16, 17);
  }
  // Gerçek uygulama gibi: kendi penceremiz ve simge durumundakiler boş gelir, sadece simgesiyle.
  const blank = s.minimized || s.own;
  const out = new Uint8Array(6 + (blank ? 4 : rgba.length) + (hasIcon ? 4096 : 0));
  const dv = new DataView(out.buffer);
  if (blank) { dv.setUint16(0, 1, true); dv.setUint16(2, 1, true); } else { dv.setUint16(0, w, true); dv.setUint16(2, h, true); out.set(rgba, 6); }
  out[4] = blank ? 1 : 0; out[5] = hasIcon ? 1 : 0;
  if (hasIcon) out.set(ig.getImageData(0, 0, 32, 32).data, 6 + (blank ? 4 : rgba.length));
  return out.buffer;
}
let selfCh: any = null;

mockWindows("main");
// Ses döngüsü: gönderilen her çerçeve, Toprak'tan gelmiş gibi geri verilir.
let voiceCh: any = null;
let vseq = 0;
let mockLocal: string[] = ["modeller/", "sunum.mp4", "src/cizimler/"];
mockIPC((cmd, args: any) => {
  if (cmd === "voice_join") { voiceCh = args.onFrame; return null; }
  if (cmd === "voice_leave") { voiceCh = null; return null; }
  if (cmd === "voice_send") {
    if (voiceCh && (scene === "voice" || scene === "sesayar")) {
      const data = args as Uint8Array;
      const b = new Uint8Array(66 + data.length);
      b.set(new TextEncoder().encode(TOPRAK), 0);
      b[64] = (vseq >> 8) & 255; b[65] = vseq & 255; vseq = (vseq + 1) & 0xffff;
      b.set(data, 66);
      voiceCh.onmessage(b.buffer);
    }
    return null;
  }
  if (cmd === "open_folder" || cmd === "reveal_file" || cmd === "unshare_folder") return null;
  if (cmd === "get_ignore") return "/avi/artifacts/\n*.log\n!onemli.log\n";
  if (cmd === "screen_subscribe") return null;
  if (cmd === "screen_start") { const tp = team.members.find((m: any) => m.id === TOPRAK) as any; tp.screen = (args as any).info; return null; }
  if (cmd === "screen_sources") return new Promise((r) => setTimeout(() => r(SOURCES), 350));
  if (cmd === "screen_thumb") return new Promise((r) => setTimeout(() => r(mockThumb(args.id, args.maxW, args.maxH)), 60));
  if (cmd === "screen_share_start") {
    const me = team.members.find((m: any) => m.me) as any;
    me.screen = { width: 1920, height: 1080, fps: args.fps, codec: "avc1.42E02A" };
    return null;
  }
  if (cmd === "screen_self_view") { selfCh = args.onFrame; return null; }
  if (cmd === "screen_self_view_off") { selfCh = null; return null; }
  if (cmd === "screen_stop") { const me = team.members.find((m: any) => m.me) as any; me.screen = null; return null; }
  if (cmd.startsWith("screen_")) return null;
  if (cmd === "get_local_exclude") return mockLocal;
  if (cmd === "set_local_exclude") { mockLocal = (args as any).paths; return null; }
  if (cmd === "selective_tree") {
    const d = (args as any).dir as string;
    const pre = d ? d + "/" : "";
    const ex = (p: string) => mockLocal.some((x) => p === x.replace(/\/$/, "") || p.startsWith(x.endsWith("/") ? x : x + "/"));
    const own = (p: string) => mockLocal.some((x) => x.replace(/\/$/, "") === p);
    const mk = (name: string, is_dir: boolean, size: number | null, on_disk = true) => {
      const path = pre + name;
      return { name, path, is_dir, size, excluded: ex(path), inherited: ex(path) && !own(path), on_disk: ex(path) ? on_disk : true };
    };
    if (d === "") return [mk("avi", true, null), mk("modeller", true, null, false), mk("src", true, null), mk("sunum.mp4", false, 812_400_000, false), mk("README.md", false, 5120)];
    return [mk("cizimler", true, null), mk("motor.step", false, 24_800_000, false), mk("notlar.md", false, 2210)];
  }
  if (cmd === "browse") {
    const d = (args as any).path as string;
    const pre = d ? d + "/" : "";
    if (d === "") return [
      { name: "avi", path: "avi", is_dir: true, size: null, ignored: false, rule: null, default_rule: false },
      { name: "node_modules", path: "node_modules", is_dir: true, size: null, ignored: true, rule: "node_modules/", default_rule: true },
      { name: "src", path: "src", is_dir: true, size: null, ignored: false, rule: null, default_rule: false },
      { name: ".rustsyncignore", path: ".rustsyncignore", is_dir: false, size: 38, ignored: false, rule: null, default_rule: false },
      { name: "derleme.log", path: "derleme.log", is_dir: false, size: 48211, ignored: true, rule: "*.log", default_rule: false },
      { name: "README.md", path: "README.md", is_dir: false, size: 5120, ignored: false, rule: null, default_rule: false },
    ];
    return [
      { name: "artifacts", path: pre + "artifacts", is_dir: true, size: null, ignored: true, rule: "/avi/artifacts/", default_rule: false },
      { name: "backend", path: pre + "backend", is_dir: true, size: null, ignored: false, rule: null, default_rule: false },
      { name: "ayarlar.json", path: pre + "ayarlar.json", is_dir: false, size: 812, ignored: false, rule: null, default_rule: false },
    ];
  }
  if (cmd === "voice_stats") return [{ id: TOPRAK, connected: true, sent: 1520, received: 1498, send_errors: 0, last_error: null, max_datagram: 1180, connects: 1 }];
  if (cmd === "join_shared") return "C:\\Projeler\\tasarimlar";
  switch (cmd) {
    case "get_settings":
      return { device_name: "Masaüstü", peer_name: null, folders: scene === "bos" ? [] : [{ id: F, path: "C:\\Projeler\\ornek-proje", name: "ornek-proje", debounce_secs: 20, auto_sync: scene !== "manual" }] };
    case "get_team":
      return scene === "welcome" ? null : team;
    case "get_pause":
      return scene === "duraklat" ? { paused: true, until: now + 5400 } : { paused: false, until: null };
    case "get_speed_limits":
      return scene === "hiz" ? { up_kbps: 512, down_kbps: 2048 } : { up_kbps: 0, down_kbps: 0 };
    case "set_speed_limits":
      return { up_kbps: (args as { upKbps: number }).upKbps, down_kbps: (args as { downKbps: number }).downKbps };
    case "pause_sync":
      return { paused: true, until: (args as { secs: number }).secs ? now + (args as { secs: number }).secs : null };
    case "read_attachment": {
      const c = document.createElement("canvas");
      c.width = 480; c.height = 300;
      const g = c.getContext("2d")!;
      const gr = g.createLinearGradient(0, 0, 480, 300);
      gr.addColorStop(0, "#1a2340"); gr.addColorStop(1, "#5b8cff");
      g.fillStyle = gr; g.fillRect(0, 0, 480, 300);
      g.strokeStyle = "#e6eaf2"; g.lineWidth = 10; g.beginPath(); g.arc(240, 150, 70, 0.3, Math.PI * 1.8); g.stroke();
      const b64 = c.toDataURL("image/png").split(",")[1];
      return Uint8Array.from(atob(b64), (ch) => ch.charCodeAt(0)).buffer;
    }
    case "list_profiles":
      return {
        profiles: [
          { id: "p1", team_name: "Atölye Ekibi", last_opened: now - 60, active: true },
          { id: "p2", team_name: "Hafta Sonu Kulübü", last_opened: now - 3600 * 5, active: false },
          { id: "p3", team_name: "Ders Projesi", last_opened: now - 86400 * 2, active: false },
        ],
        returning_to: null,
      };
    case "get_chat":
      return chat;
    case "search_chat": {
      const q = String(args?.query ?? "").toLocaleLowerCase("tr");
      return [...chat].reverse().filter((m) => m.text.toLocaleLowerCase("tr").includes(q) || (m.attachment?.name ?? "").toLocaleLowerCase("tr").includes(q));
    }
    case "get_history":
      return [
        { id: "c4", author: "Atölye-PC", time: now - 120, merge: false, changed: [
          { path: "src/motor/pid.rs", kind: "modified", from: null, additions: 213, deletions: 20 },
          { path: "src/motor/mod.rs", kind: "modified", from: null, additions: 4, deletions: 1 }] },
        { id: "c3", author: "Masaüstü", time: now - 900, merge: true, changed: [] },
        { id: "c2", author: "Masaüstü", time: now - 1900, merge: false, changed: [
          { path: "src/planlayici.rs", kind: "added", from: null, additions: 86, deletions: 0 },
          { path: "notlar/eski.md", kind: "deleted", from: null, additions: 0, deletions: 31 },
          { path: "assets/logo.png", kind: "modified", from: null, additions: null, deletions: null }] },
        { id: "c1", author: "Dizüstü", time: now - 86400 * 2, merge: false, changed: [{ path: "README.md", kind: "added", from: null, additions: 42, deletions: 0 }] },
      ];
    case "get_file_history":
      return [
        { id: "c4", author: "Atölye-PC", time: now - 120, kind: "modified", size: 4210, available: true, merge: false },
        { id: "c3", author: "Masaüstü", time: now - 900, kind: "modified", size: 3990, available: true, merge: true },
        { id: "c2", author: "Masaüstü", time: now - 3600 * 5, kind: "modified", size: 3720, available: true, merge: false },
        { id: "c1b", author: "Dizüstü", time: now - 86400 - 3600 * 2, kind: "modified", size: 3105, available: true, merge: false },
        { id: "c1", author: "Dizüstü", time: now - 86400 * 2, kind: "added", size: 2210, available: true, merge: false },
        { id: "c0", author: "Masaüstü", time: now - 86400 * 9, kind: "added", size: 1800, available: false, merge: false },
      ];
    case "get_file_diff":
      return { before: "pub fn hesapla(e: f32) -> f32 {\n    let kp = 0.6;\n    kp * e\n}\n", after: "pub fn hesapla(e: f32, dt: f32) -> f32 {\n    let kp = 0.6;\n    let ki = 0.05;\n    kp * e + ki * e * dt\n}\n", binary: false };
    case "get_conflicts":
      return conflicts;
    case "create_invite":
      // README görüntüsünde kodun ortası gizli: sadece başı ve sonu görünsün.
      return { ticket: "RS7KQ-•••••-•••••-•••••-HTYVA", expires_at: now + 107 };
    case "get_ignore": return "*.log\n";
    case "get_repo_size": return 3_480_000;
    case "get_folder_size": return { files: 1284, files_bytes: 48_200_000, history_bytes: 13_480_000 };
    case "plugin:autostart|is_enabled": return true;
    case "plugin:app|version": return VERSION;
    case "plugin:updater|check":
      return scene === "update" ? { rid: 1, currentVersion: VERSION, version: NEXT, date: null, body: "", rawJson: {} } : null;
    case "plugin:event|listen": return 1;
    default: return null;
  }
});

await import("../src/main.ts");
const { app } = await import("../src/lib/state.svelte");
setTimeout(() => {
  const ev = (payload: unknown) => (app as any).onEvent(payload);
  ev({ type: "PeerOnline", online: true });
  if (scene === "gecmis") app.tab = "gecmis";
  if (scene === "surum") { ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } }); app.fileHistory = { folder: F, path: "src/motor/pid.rs" }; }
  if (scene === "cakisma") { app.tab = "cakisma"; ev({ type: "State", folder: F, state: { type: "Conflict", conflicts } }); }
  if (scene === "duraklat") ev({ type: "State", folder: F, state: { type: "Paused", until: now + 5400, pending: true } });
  if (scene === "sohbet") app.view = "sohbet";
  if (scene === "ayarlar") app.view = "ayarlar";
  if (scene === "etkinlik") app.view = "etkinlik";
  if (scene === "surukle") {
    app.view = "sohbet";
    setTimeout(() => (app.chatDrops = ["C:\\Projeler\\ornek\\devre-semasi.png", "C:\\Projeler\\ornek\\test-raporu.pdf"]), 400);
  }
  if (scene === "hatalar") {
    app.logError("ornek-proje/build/çıktı.bin okunamadı: Erişim engellendi (os error 5)", "senkron");
    app.logError("Ek verisi alınamadı", "uygulama");
    app.logError("Cannot read properties of undefined (reading 'name')", "arayüz", "TypeError: Cannot read properties of undefined\n    at TeamSwitcher.svelte:12:4");
    app.logError("Atölye-PC ile bağlantı kurulamadı: zaman aşımı", "senkron");
    setTimeout(() => app.openErrors(), 200);
  }
  if (scene === "ekipler") setTimeout(() => (document.querySelector(".ts .cur") as HTMLButtonElement)?.click(), 300);
  if (scene === "geciliyor") app.switching = "Hafta Sonu Kulübü";
  if (scene === "ekip") { app.view = "ayarlar"; app.settingsTab = "ekip"; }
  if (scene === "pano") ev({ type: "State", folder: F, state: { type: "Waiting", remaining_secs: 13 } });
  if (scene === "syncing") ev({ type: "State", folder: F, state: { type: "Syncing" } });
  if (scene === "synced") ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } });
  if (scene === "manual") ev({ type: "State", folder: F, state: { type: "Manual", pending: true } });
  if (scene === "invite") { app.inviteOpen = true; app.newInvite(); ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } }); }
  if (scene === "haric") app.tab = "haric";
  if (scene === "secici") app.tab = "secici";
  if (scene === "buyuk") {
    ev({ type: "State", folder: F, state: { type: "Syncing" } });
    ev({ type: "Progress", folder: F, transfer: { sent: 312 * 2 ** 20, to_send: 1.4 * 2 ** 30, received: 0 } });
    ev({ type: "Skipped", folder: F, files: [
      { path: "video/tanitim.mp4", reason: "OneDrive (bulut) dosyası bu bilgisayara indirilmemiş ve şu an okunamıyor" },
      { path: "veri/kayit_03.bag", reason: "Başka bir program dosyayı kullanıyor" },
    ] });
  }
  if (scene === "sesayar") {
    app.view = "ayarlar";
    app.settingsTab = "ses";
    import("../src/lib/voice.svelte").then(({ voice }) => voice.join(ME));
  }
  if (scene === "paylas" || scene === "yayin" || scene === "voice") {
    // Tarayıcıda mikrofon olmayabilir: ses kanalına girmiş gibi yapıyoruz.
    import("../src/lib/voice.svelte").then(async ({ voice }) => {
      voice.joined = true; voice.error = null;
      const me = team.members.find((m: any) => m.me) as any;
      me.in_voice = true; me.voice_connected = true;
      const tp = team.members.find((m: any) => m.id === TOPRAK) as any;
      tp.in_voice = true; tp.voice_connected = true;
      ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } });
      await app.reload();
      const { screenShare } = await import("../src/lib/screen.svelte");
      (window as any).__screen = screenShare;
      if (scene === "voice") {
        const cn = team.members.find((m: any) => m.id === CAN) as any;
        cn.in_voice = true; cn.voice_connected = true;
        tp.screen = { width: 1920, height: 1080, fps: 30, codec: "avc1.42E02A" };
        await app.reload();
        voice.speaking = { ...voice.speaking, [TOPRAK]: true };
      } else if (scene === "paylas") {
        // `&konusan` eklenirse arkada biri konuşuyor: seçicinin arkadaki animasyonla nasıl çalıştığını ölçmek için.
        if (new URLSearchParams(location.search).has("konusan")) voice.speaking = { ...voice.speaking, [TOPRAK]: true };
        screenShare.openPicker();
      }
      else {
        // Kenar çubuğu sığsın diye paylaşılan klasör kartını gizliyoruz.
        team.folders = team.folders.filter((f: any) => f.id === F);
        await screenShare.start(SOURCES[2] as any, 1080, 30);
        await app.reload();
        setTimeout(() => {
          (document.querySelector(".voice .person:not(:disabled)") as HTMLElement | null)?.click();

        }, 300);
      }
    });
  }
  if (scene === "ekran" || scene === "ekranizle") {
    const tp = team.members.find((m: any) => m.id === TOPRAK) as any;
    tp.screen = { width: 1920, height: 1080, fps: 30, codec: "avc1.42E02A" };
    const cn = team.members.find((m: any) => m.id === CAN) as any;
    cn.in_voice = true; cn.voice_connected = true; cn.screen = { width: 1280, height: 720, fps: 60, codec: "avc1.42E02A" };
    import("../src/lib/voice.svelte").then(({ voice }) => voice.join(ME).catch(() => {}).then(async () => {
      voice.joined = true; voice.error = null;
      (team.members.find((m: any) => m.me) as any).in_voice = true;
      (team.members.find((m: any) => m.me) as any).voice_connected = false;
      await app.reload();
      if (scene === "ekranizle") {
        const { screenShare } = await import("../src/lib/screen.svelte");
        await screenShare.watch(TOPRAK, tp.screen);
      } else {
        await new Promise((r) => setTimeout(r, 200));
        (document.querySelector('.voice button[aria-expanded]') as HTMLElement | null)?.click();
      }
    }));
  }
  if (scene === "update") { ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } }); app.checkUpdate(); }
}, 80);
