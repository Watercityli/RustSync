<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api } from "./lib/api";
  import { app, type View } from "./lib/state.svelte";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";
  import Members from "./lib/Members.svelte";
  import InviteModal from "./lib/InviteModal.svelte";
  import FolderView from "./routes/FolderView.svelte";
  import Sohbet from "./routes/Sohbet.svelte";
  import Ayarlar from "./routes/Ayarlar.svelte";
  import Welcome from "./routes/Welcome.svelte";
  import VoicePanel from "./lib/VoicePanel.svelte";
  import { voice } from "./lib/voice.svelte";

  const win = getCurrentWindow();
  let ready = $state(false);
  onMount(async () => {
    await app.init();
    ready = true;
  });

  const conflictCount = (id: string) => {
    const s = app.states[id];
    return s?.type === "Conflict" ? s.conflicts.length : 0;
  };
  function dot(id: string) {
    const s = app.states[id];
    switch (s?.type) {
      case "Synced": case "Idle": return "ok";
      case "Waiting": case "Syncing": case "Pending": return "busy";
      case "Conflict": case "PeerConflict": case "Error": return "bad";
      case "Manual": return s.pending ? "busy" : "manual";
      default: return "off";
    }
  }
  const joinable = $derived(app.team?.folders.filter((f) => !f.joined) ?? []);
  const nav: { id: View; label: string; icon: string }[] = [
    { id: "klasor", label: "Klasörler", icon: "folder" },
    { id: "sohbet", label: "Sohbet", icon: "chat" },
    { id: "ayarlar", label: "Ayarlar", icon: "ayarlar" },
  ];

  async function share() {
    const path = await open({ directory: true, title: "Ekiple paylaşılacak klasörü seç" });
    if (typeof path !== "string") return;
    try {
      const id = await api.addFolder(path, true);
      await app.reload();
      app.selected = id;
      app.view = "klasor";
      app.tab = "genel";
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  async function joinFolder(f: { id: string; name: string }) {
    const path = await open({ directory: true, title: `"${f.name}" nereye kaydedilsin? Boş bir klasör seç.` });
    if (typeof path !== "string") return;
    try {
      await api.addFolder(path, false, f.id);
      app.offers = app.offers.filter((o) => o.folder !== f.id);
      await app.reload();
      app.selected = f.id;
      app.view = "klasor";
    } catch (e) {
      const msg = String(e);
      app.notify(msg.includes("boş değil") ? "Seçtiğin klasör boş değil. Ekip klasörü için boş bir klasör seç ya da yeni bir klasör oluştur." : msg, "error");
    }
  }
</script>

<div class="shell">
  <header class="titlebar" data-tauri-drag-region>
    <span class="brand" data-tauri-drag-region><Logo size={18} /> {app.team?.name ?? "OtonomSync"}</span>
    <div class="controls">
      <button aria-label="Küçült" onclick={() => win.minimize()}>
        <svg width="10" height="10"><path d="M1 5h8" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
      <button aria-label="Büyüt" onclick={() => win.toggleMaximize()}>
        <svg width="10" height="10"><rect x="1.5" y="1.5" width="7" height="7" fill="none" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
      <button class="close" aria-label="Kapat" onclick={() => win.close()}>
        <svg width="10" height="10"><path d="M1.5 1.5l7 7M8.5 1.5l-7 7" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
    </div>
  </header>

  {#if app.update.kind === "available" || app.update.kind === "downloading" || app.update.kind === "installing"}
    <div class="update">
      {#if app.update.kind === "available"}
        <span>OtonomSync {app.update.version} hazır.</span>
        <button class="primary small" onclick={() => app.installUpdate()}>Şimdi güncelle</button>
      {:else if app.update.kind === "downloading"}
        <span>Güncelleme indiriliyor… %{app.update.percent}</span>
        <span class="bar"><span style="width:{app.update.percent}%"></span></span>
      {:else}
        <span>Kuruluyor, uygulama yeniden başlayacak…</span>
      {/if}
    </div>
  {/if}

  {#if !ready}
    <div class="center muted">Yükleniyor…</div>
  {:else if !app.team}
    <Welcome />
  {:else}
    <div class="body">
      <nav class="appbar" aria-label="Bölümler">
        {#each nav as n}
          <button class="app-btn" class:active={app.view === n.id} onclick={() => app.open(n.id)} aria-current={app.view === n.id ? "page" : undefined} title={n.label}>
            <Icon name={n.icon} size={20} />
            <span>{n.label}</span>
            {#if n.id === "sohbet" && app.unread > 0}<span class="badge num">{app.unread}</span>{/if}
            {#if n.id === "ayarlar" && voice.joined && app.view === "ayarlar"}<span class="live" title="Ses kanalındasın"></span>{/if}
          </button>
        {/each}
      </nav>

      {#if app.view !== "ayarlar"}
        <aside class="sidebar">
          <div class="side-head">
            <h3>Klasörler</h3>
            <button class="icon-btn" title="Klasör paylaş" aria-label="Klasör paylaş" onclick={share}>
              <svg width="14" height="14" viewBox="0 0 14 14"><path d="M7 2v10M2 7h10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
            </button>
          </div>
          <div class="list">
            {#each app.settings?.folders ?? [] as f (f.id)}
              <button class="chan" class:active={app.view === "klasor" && app.selected === f.id} onclick={() => { app.selected = f.id; app.view = "klasor"; }}>
                <span class="sdot {dot(f.id)}"></span>
                <span class="chan-name">{f.name}</span>
                {#if conflictCount(f.id)}<span class="badge num">{conflictCount(f.id)}</span>{/if}
                {#if !f.auto_sync}<span class="tag">elle</span>{/if}
              </button>
            {/each}
            {#if (app.settings?.folders.length ?? 0) === 0}
              <p class="faint small pad">Henüz klasör yok.</p>
            {/if}
          </div>
          {#if joinable.length || app.offers.length}
            <div class="side-head sub"><h3>Katılabileceğin klasörler</h3></div>
            <div class="list">
              {#each joinable as f (f.id)}
                <div class="join">
                  <div class="chan-name">{f.name}<div class="faint small">{f.shared_by} paylaştı</div></div>
                  <button class="small" onclick={() => joinFolder(f)}>Katıl</button>
                </div>
              {/each}
              {#each app.offers.filter((o) => !joinable.some((j) => j.id === o.folder)) as o (o.folder)}
                <div class="join">
                  <div class="chan-name">{o.name}<div class="faint small">paylaşılmak isteniyor</div></div>
                  <button class="small" onclick={() => joinFolder({ id: o.folder, name: o.name })}>Katıl</button>
                </div>
              {/each}
            </div>
          {/if}
          <button class="share" onclick={share}>Klasör paylaş</button>
          <div class="sep"></div>
          <VoicePanel />
        </aside>
      {/if}

      <main>
        {#if app.view === "klasor"}<FolderView onshare={share} />
        {:else if app.view === "sohbet"}<Sohbet />
        {:else}<Ayarlar />{/if}
      </main>

      {#if app.view !== "ayarlar"}<Members />{/if}
    </div>
  {/if}

  {#if app.inviteOpen}<InviteModal />{/if}

  <div class="notices" aria-live="polite">
    {#each app.notices as n (n.id)}
      <div class="notice {n.tone}">
        <span>{n.text}</span>
        {#if n.action}
          <button class="small" onclick={() => { n.action!.run(); app.dismiss(n.id); }}>{n.action.label}</button>
        {/if}
        <button class="x" aria-label="Kapat" onclick={() => app.dismiss(n.id)}>×</button>
      </div>
    {/each}
  </div>
</div>

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  .titlebar { height: 40px; flex: none; display: flex; align-items: center; justify-content: space-between; padding-left: 14px; border-bottom: 1px solid var(--line); user-select: none; }
  .brand { font-weight: 650; letter-spacing: -0.02em; display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .controls { display: flex; height: 100%; }
  .controls button { border: 0; border-radius: 0; background: transparent; width: 46px; height: 100%; display: grid; place-items: center; color: var(--muted); }
  .controls button:hover { background: var(--glass-hi); color: var(--text); }
  .controls .close:hover { background: #c42b1c; color: #fff; }
  .update { display: flex; align-items: center; justify-content: center; gap: 14px; padding: 7px 14px; background: linear-gradient(90deg, rgba(91, 140, 255, 0.18), rgba(154, 140, 255, 0.18)); border-bottom: 1px solid rgba(91, 140, 255, 0.3); font-size: 13px; }
  .bar { width: 160px; height: 4px; border-radius: 2px; background: rgba(255, 255, 255, 0.1); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 300ms; }
  .center { flex: 1; display: grid; place-items: center; }
  .body { flex: 1; display: flex; min-height: 0; }
  .appbar { width: 68px; flex: none; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 10px 0; border-right: 1px solid var(--line); background: rgba(0, 0, 0, 0.18); }
  .app-btn { position: relative; width: 58px; padding: 8px 0 6px; border: 0; background: transparent; color: var(--muted); display: flex; flex-direction: column; align-items: center; gap: 4px; font-size: 10.5px; border-radius: 10px; }
  .app-btn:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .app-btn.active { color: #cfdcff; background: var(--accent-soft); }
  .app-btn.active::before { content: ""; position: absolute; left: -5px; top: 10px; bottom: 10px; width: 3px; border-radius: 0 3px 3px 0; background: linear-gradient(var(--accent), var(--violet)); }
  .app-btn .badge { position: absolute; top: 2px; right: 8px; }
  .sidebar { width: 232px; flex: none; border-right: 1px solid var(--line); padding: 16px 10px 12px; display: flex; flex-direction: column; gap: 8px; overflow: auto; }
  .side-head { display: flex; align-items: center; justify-content: space-between; padding: 0 6px; }
  .side-head h3 { font-size: 13px; color: var(--muted); font-weight: 600; }
  .side-head.sub { margin-top: 14px; }
  .icon-btn { width: 26px; height: 26px; padding: 0; display: grid; place-items: center; border-radius: 7px; color: var(--muted); }
  .list { display: flex; flex-direction: column; gap: 2px; }
  .chan { border: 0; background: transparent; display: flex; align-items: center; gap: 9px; padding: 8px 10px; text-align: left; color: var(--muted); border-radius: 8px; }
  .chan:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .chan.active { color: var(--text); background: var(--glass-hi); }
  .chan-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sdot { width: 8px; height: 8px; border-radius: 50%; flex: none; background: var(--faint); }
  .sdot.ok { background: var(--ok); }
  .sdot.busy { background: var(--accent); }
  .sdot.bad { background: var(--bad); }
  .sdot.manual { background: transparent; border: 1.5px solid var(--muted); }
  .tag { font-size: 10.5px; color: var(--muted); border: 1px solid var(--line); border-radius: 6px; padding: 0 5px; }
  .join { display: flex; align-items: center; gap: 8px; padding: 7px 10px; border-radius: 8px; border: 1px dashed var(--line); }
  .share { margin-top: auto; }
  .sep { height: 1px; background: var(--line); margin: 6px 0; }
  .live { position: absolute; top: 6px; right: 12px; width: 8px; height: 8px; border-radius: 50%; background: var(--ok); }
  .pad { padding: 4px 10px; }
  .small { font-size: 12px; }
  button.small { padding: 4px 10px; font-size: 12.5px; }
  .badge { background: var(--bad); color: #1a0d0d; font-size: 11px; font-weight: 700; border-radius: 10px; padding: 0 6px; line-height: 17px; }
  main { flex: 1; overflow: auto; padding: 24px 30px 36px; min-width: 0; }
  .notices { position: fixed; right: 18px; bottom: 18px; display: flex; flex-direction: column; gap: 8px; max-width: 420px; z-index: 30; }
  .notice { display: flex; gap: 10px; align-items: center; padding: 10px 12px; border-radius: var(--r-md); background: rgba(19, 24, 36, 0.96); border: 1px solid var(--line); box-shadow: 0 14px 40px -18px rgba(0, 0, 0, 0.9); }
  .notice span { flex: 1; }
  .notice.warn { border-color: rgba(245, 180, 74, 0.35); }
  .notice.error { border-color: rgba(248, 113, 113, 0.45); }
  .notice.ok { border-color: rgba(61, 220, 151, 0.4); }
  .notice .x { border: 0; background: transparent; padding: 0 4px; color: var(--muted); font-size: 18px; }
</style>
