// Sadece tarayıcı önizlemesi için: Tauri IPC'yi sahte verilerle taklit eder. Pakete girmez.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

const scene = new URLSearchParams(location.search).get("s") ?? "pano";
const now = Math.floor(Date.now() / 1000);
const F = "5f1c0f6e-1111-4a3b-9c1d-000000000001";
const F2 = "5f1c0f6e-1111-4a3b-9c1d-000000000002";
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
  name: "Otonom Ekip",
  members: [
    { id: ME, name: "EREN-PC", me: true, online: true, in_voice: false, voice_connected: false, working: [], folders: [F], role: "owner", joined_at: now - 86400 * 60 },
    { id: TOPRAK, name: "Toprak-PC", me: false, online: true, in_voice: true, voice_connected: true, working: [{ folder: F, paths: ["src/motor/pid.rs", "src/motor/mod.rs"] }], folders: [F], role: "admin", joined_at: now - 86400 * 58 },
    { id: CAN, name: "Can-Laptop", me: false, online: true, in_voice: false, voice_connected: false, working: [], folders: [F, F2], role: "member", joined_at: now - 86400 * 30 },
    { id: DENIZ, name: "Deniz", me: false, online: false, in_voice: false, voice_connected: false, working: [], folders: [F], role: "member", joined_at: now - 86400 * 3 },
  ],
  folders: [
    { id: F, name: "robot-projesi", shared_by: "EREN-PC", joined: scene !== "bos", mine: true, synced_by: ["Toprak-PC", "Can-Laptop"] },
    { id: F2, name: "tasarimlar", shared_by: "Can-Laptop", joined: false, mine: false, synced_by: ["Can-Laptop"] },
    ...(scene === "bos" ? [{ id: "5f1c0f6e-1111-4a3b-9c1d-000000000003", name: "portfolio", shared_by: "EREN-PC", joined: false, mine: true, synced_by: ["Toprak-PC"] }] : []),
  ],
  settings: { keep_versions: 25, members_can_invite: true },
  locks: [
    { folder: F, path: "src/motor/pid.rs", owner: TOPRAK, owner_name: "Toprak-PC", at: Date.now() - 40 * 60_000, mine: false },
    { folder: F, path: "README.md", owner: ME, owner_name: "EREN-PC", at: Date.now() - 5 * 60_000, mine: true },
  ],
  my_role: "owner",
  can_manage: true,
  can_invite: true,
};
const chat = [
  { id: "1", from: TOPRAK, name: "Toprak-PC", mine: false, at: now - 3600 * 3, text: "PID katsayılarını güncelledim, test eder misiniz?" },
  { id: "2", from: TOPRAK, name: "Toprak-PC", mine: false, at: now - 3600 * 3 + 40, text: "src/motor/pid.rs içinde." },
  { id: "3", from: ME, name: "EREN-PC", mine: true, at: now - 3600 * 2, text: "Bakıyorum, planlayıcıda da hız sınırını değiştiriyorum." },
  { id: "4", from: CAN, name: "Can-Laptop", mine: false, at: now - 600, text: "Yeni logo taslaklarını tasarimlar klasörüne koydum 🎨" },
  { id: "5", from: CAN, name: "Can-Laptop", mine: false, at: now - 580, text: "İlki bu:", attachment: { name: "logo-taslak-1.png", path: "attachments/c/a1-logo.png", size: 284_113, mime: "image/png", kind: "image" } },
  { id: "6", from: ME, name: "EREN-PC", mine: true, at: now - 300, text: "", attachment: { name: "sesli-mesaj.webm", path: "attachments/e/v1.webm", size: 41_220, mime: "audio/webm", kind: "audio", duration_ms: 14_000 } },
  { id: "7", from: TOPRAK, name: "Toprak-PC", mine: false, at: now - 120, text: "Test raporu ekte.", attachment: { name: "pid-test-raporu.pdf", path: "attachments/t/r.pdf", size: 1_204_551, mime: "application/pdf", kind: "file" } },
];

mockWindows("main");
// Ses döngüsü: gönderilen her çerçeve, Toprak'tan gelmiş gibi geri verilir.
let voiceCh: any = null;
let vseq = 0;
let screenCh: any = null;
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
  if (cmd === "screen_subscribe") { screenCh = (args as any).onEvent; return null; }
  if (cmd === "screen_start") { const tp = team.members.find((m: any) => m.id === TOPRAK) as any; tp.screen = (args as any).info; return null; }
  if (cmd === "screen_send" && scene === "ekrandongu" && screenCh) {
    // Kendi karelerimizi Toprak'tan geliyormuş gibi geri ver: kodlayıcı → ağ biçimi → çözücü.
    const d = args as Uint8Array;
    const b = new Uint8Array(65 + d.length);
    b[0] = 0;
    b.set(new TextEncoder().encode(TOPRAK), 1);
    b.set(d, 65);
    (window as any).__screenSent = ((window as any).__screenSent ?? 0) + 1;
    screenCh.onmessage(b.buffer);
    return null;
  }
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
      return { device_name: "EREN-PC", peer_name: null, folders: scene === "bos" ? [] : [{ id: F, path: "C:\\Projeler\\robot-projesi", name: "robot-projesi", debounce_secs: 20, auto_sync: scene !== "manual" }] };
    case "get_team":
      return scene === "welcome" ? null : team;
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
          { id: "p1", team_name: "Otonom Ekip", last_opened: now - 60, active: true },
          { id: "p2", team_name: "Robotik Kulübü", last_opened: now - 3600 * 5, active: false },
          { id: "p3", team_name: "Bitirme Projesi", last_opened: now - 86400 * 2, active: false },
        ],
        returning_to: null,
      };
    case "get_chat":
      return chat;
    case "get_history":
      return [
        { id: "c4", author: "Toprak-PC", time: now - 120, merge: false, changed: [
          { path: "src/motor/pid.rs", kind: "modified", from: null, additions: 213, deletions: 20 },
          { path: "src/motor/mod.rs", kind: "modified", from: null, additions: 4, deletions: 1 }] },
        { id: "c3", author: "EREN-PC", time: now - 900, merge: true, changed: [] },
        { id: "c2", author: "EREN-PC", time: now - 1900, merge: false, changed: [
          { path: "src/planlayici.rs", kind: "added", from: null, additions: 86, deletions: 0 },
          { path: "notlar/eski.md", kind: "deleted", from: null, additions: 0, deletions: 31 },
          { path: "assets/logo.png", kind: "modified", from: null, additions: null, deletions: null }] },
        { id: "c1", author: "Can-Laptop", time: now - 86400 * 2, merge: false, changed: [{ path: "README.md", kind: "added", from: null, additions: 42, deletions: 0 }] },
      ];
    case "get_file_diff":
      return { before: "pub fn hesapla(e: f32) -> f32 {\n    let kp = 0.6;\n    kp * e\n}\n", after: "pub fn hesapla(e: f32, dt: f32) -> f32 {\n    let kp = 0.6;\n    let ki = 0.05;\n    kp * e + ki * e * dt\n}\n", binary: false };
    case "get_conflicts":
      return conflicts;
    case "create_invite":
      return { ticket: "OS1-CBK7Q-M3XZD-9PLRW-HTYVA-4NGSE-QW2JF-K8UBM-ZRXTC-P5LWA-JDHQV-3TKXN-YB7EG", expires_at: now + 574 };
    case "get_ignore": return "*.log\n";
    case "get_repo_size": return 3_480_000;
    case "get_folder_size": return { files: 1284, files_bytes: 48_200_000, history_bytes: 13_480_000 };
    case "plugin:autostart|is_enabled": return true;
    case "plugin:app|version": return "0.2.0";
    case "plugin:updater|check":
      return scene === "update" ? { rid: 1, currentVersion: "0.2.0", version: "0.3.0", date: null, body: "", rawJson: {} } : null;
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
  if (scene === "cakisma") { app.tab = "cakisma"; ev({ type: "State", folder: F, state: { type: "Conflict", conflicts } }); }
  if (scene === "sohbet") app.view = "sohbet";
  if (scene === "ayarlar") app.view = "ayarlar";
  if (scene === "etkinlik") app.view = "etkinlik";
  if (scene === "surukle") {
    app.view = "sohbet";
    setTimeout(() => (app.chatDrops = ["C:\\Projeler\\robot\\devre-semasi.png", "C:\\Projeler\\robot\\test-raporu.pdf"]), 400);
  }
  if (scene === "hatalar") {
    app.logError("robot-projesi/build/çıktı.bin okunamadı: Erişim engellendi (os error 5)", "senkron");
    app.logError("Ek verisi alınamadı", "uygulama");
    app.logError("Cannot read properties of undefined (reading 'name')", "arayüz", "TypeError: Cannot read properties of undefined\n    at TeamSwitcher.svelte:12:4");
    app.logError("Toprak-PC ile bağlantı kurulamadı: zaman aşımı", "senkron");
    setTimeout(() => app.openErrors(), 200);
  }
  if (scene === "ekipler") setTimeout(() => (document.querySelector(".ts .cur") as HTMLButtonElement)?.click(), 300);
  if (scene === "geciliyor") app.switching = "Robotik Kulübü";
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
  if (scene === "ekrandongu") {
    import("../src/lib/voice.svelte").then(({ voice }) => voice.join(ME).catch(() => {}).then(async () => {
      voice.joined = true; voice.error = null;
      const cv = document.createElement("canvas");
      cv.width = 1920; cv.height = 1080;
      const g = cv.getContext("2d")!;
      let i = 0;
      setInterval(() => {
        i++;
        g.fillStyle = "#0e1726"; g.fillRect(0, 0, 1920, 1080);
        g.fillStyle = "#5b8cff"; g.fillRect(100 + (i * 17) % 1500, 300, 320, 320);
        g.fillStyle = "#fff"; g.font = "bold 90px sans-serif"; g.fillText("RustSync ekran " + i, 120, 200);
      }, 33);
      (navigator.mediaDevices as any).getDisplayMedia = async () => (cv as any).captureStream(30);
      const { screenShare } = await import("../src/lib/screen.svelte");
      (window as any).__screen = screenShare;
      await screenShare.start(1080, 30);
      await app.reload();
      const tp = team.members.find((m: any) => m.id === TOPRAK) as any;
      await screenShare.watch(TOPRAK, tp.screen);
    }));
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
  if (scene === "voice") {
    import("../src/lib/voice.svelte").then(({ voice }) => {
      (window as any).__voice = voice;
      voice.join(ME).then(() => (window as any).__voiceJoined = true);
    });
    ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } });
  }
  if (scene === "update") { ev({ type: "State", folder: F, state: { type: "Synced", at: now - 40 } }); app.checkUpdate(); }
}, 80);
