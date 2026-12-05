<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { app, type Route } from "./lib/state.svelte";
  import Pano from "./routes/Pano.svelte";
  import Gecmis from "./routes/Gecmis.svelte";
  import Cakisma from "./routes/Cakisma.svelte";
  import Ayarlar from "./routes/Ayarlar.svelte";
  import Eslesme from "./routes/Eslesme.svelte";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";

  const win = getCurrentWindow();
  let ready = $state(false);
  onMount(async () => {
    await app.init();
    ready = true;
  });

  const conflictCount = $derived(
    Object.values(app.states).reduce((n, s) => n + (s.type === "Conflict" ? s.conflicts.length : 0), 0),
  );
  const nav: { id: Route; label: string }[] = [
    { id: "pano", label: "Pano" },
    { id: "gecmis", label: "Geçmiş" },
    { id: "cakisma", label: "Çakışmalar" },
    { id: "ayarlar", label: "Ayarlar" },
  ];
</script>

<div class="shell">
  <header class="titlebar" data-tauri-drag-region>
    <span class="brand" data-tauri-drag-region><Logo size={18} /> OtonomSync</span>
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

  {#if !ready}
    <div class="center muted">Yükleniyor…</div>
  {:else if !app.settings?.peer_name}
    <Eslesme />
  {:else}
    <div class="body">
      <aside class="rail">
        <nav>
          {#each nav as n}
            <button class="nav" class:active={app.route === n.id} onclick={() => (app.route = n.id)} aria-current={app.route === n.id ? "page" : undefined}>
              <Icon name={n.id} />
              <span class="nav-label">{n.label}</span>
              {#if n.id === "cakisma" && conflictCount > 0}<span class="badge num">{conflictCount}</span>{/if}
            </button>
          {/each}
        </nav>
        {#if app.settings.folders.length > 1}
          <div class="folders">
            <div class="faint small rail-label">Klasörler</div>
            {#each app.settings.folders as f}
              <button class="nav folder" class:active={app.selected === f.id} onclick={() => (app.selected = f.id)}>
                <Icon name="folder" /><span class="nav-label">{f.name}</span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="peer">
          <span class="dot" class:on={app.peerOnline === true}></span>
          <div class="peer-text">
            <div class="peer-name">{app.settings.peer_name}</div>
            <div class="faint small">
              {app.peerOnline === true ? "Çevrim içi" : app.peerOnline === false ? "Çevrim dışı" : "Bakılıyor"}
            </div>
          </div>
        </div>
      </aside>
      <main>
        {#if app.route === "pano"}<Pano />
        {:else if app.route === "gecmis"}<Gecmis />
        {:else if app.route === "cakisma"}<Cakisma />
        {:else}<Ayarlar />{/if}
      </main>
    </div>
  {/if}

  <div class="notices" aria-live="polite">
    {#each app.notices as n (n.id)}
      <div class="notice glass {n.tone}">
        <span>{n.text}</span>
        {#if n.action}
          <button onclick={() => { n.action!.run(); app.dismiss(n.id); }}>{n.action.label}</button>
        {/if}
        <button class="x" aria-label="Kapat" onclick={() => app.dismiss(n.id)}>×</button>
      </div>
    {/each}
  </div>
</div>

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  .titlebar {
    height: 40px; flex: none; display: flex; align-items: center; justify-content: space-between;
    padding-left: 18px; border-bottom: 1px solid var(--line); user-select: none;
  }
  .brand { font-weight: 650; letter-spacing: -0.02em; display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .controls { display: flex; height: 100%; }
  .controls button { border: 0; border-radius: 0; background: transparent; width: 46px; height: 100%; display: grid; place-items: center; color: var(--muted); }
  .controls button:hover { background: var(--glass-hi); color: var(--text); }
  .controls .close:hover { background: #c42b1c; color: #fff; }
  .center { flex: 1; display: grid; place-items: center; }
  .body { flex: 1; display: flex; min-height: 0; }
  .rail { width: 220px; flex: none; padding: 18px 12px 14px; border-right: 1px solid var(--line); display: flex; flex-direction: column; gap: 22px; background: rgba(255, 255, 255, 0.012); }
  .peer { margin-top: auto; display: flex; gap: 10px; align-items: center; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--r-md); background: rgba(255, 255, 255, 0.025); }
  .peer-text { min-width: 0; }
  .peer-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .peer-name { font-weight: 550; }
  .small { font-size: 12px; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--faint); flex: none; }
  .dot.on { background: var(--ok); box-shadow: 0 0 0 4px rgba(52, 211, 153, 0.15); }
  .dot.off { background: var(--faint); }
  nav, .folders { display: flex; flex-direction: column; gap: 2px; }
  .rail-label { padding: 0 10px 6px; }
  .nav { border: 0; background: transparent; text-align: left; padding: 8px 10px; display: flex; gap: 10px; align-items: center; color: var(--muted); position: relative; }
  .nav-label { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nav:hover { color: var(--text); }
  .nav.active { background: var(--glass-hi); color: var(--text); }
  .nav.active::before { content: ""; position: absolute; left: -12px; top: 8px; bottom: 8px; width: 3px; border-radius: 0 3px 3px 0; background: linear-gradient(var(--accent), var(--violet)); }
  .folder { font-size: 13px; }
  .badge { background: var(--bad); color: #1a0d0d; font-size: 11px; font-weight: 700; border-radius: 10px; padding: 0 7px; }
  main { flex: 1; overflow: auto; padding: 30px 36px 40px; min-width: 0; }
  .notices { position: fixed; right: 18px; bottom: 18px; display: flex; flex-direction: column; gap: 8px; max-width: 420px; z-index: 10; }
  .notice { display: flex; gap: 10px; align-items: center; padding: 10px 12px; border-radius: var(--r-md); background: rgba(19, 24, 36, 0.92); }
  .notice span { flex: 1; }
  .notice.warn { border-color: rgba(245, 180, 74, 0.35); }
  .notice.error { border-color: rgba(248, 113, 113, 0.4); }
  .notice .x { border: 0; background: transparent; padding: 0 4px; color: var(--muted); font-size: 18px; }
</style>
