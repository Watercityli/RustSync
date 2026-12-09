<script lang="ts">
  import { api } from "../lib/api";
  import { app, type Tab } from "../lib/state.svelte";
  import Icon from "../lib/Icon.svelte";
  import Pano from "./Pano.svelte";
  import Gecmis from "./Gecmis.svelte";
  import Cakisma from "./Cakisma.svelte";
  import Haric from "./Haric.svelte";

  import FolderMenu from "../lib/FolderMenu.svelte";
  import SharedFolders from "../lib/SharedFolders.svelte";

  let { onshare }: { onshare: () => void } = $props();
  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const st = $derived(folder ? app.states[folder.id] : undefined);
  let menu = $state<{ x: number; y: number } | null>(null);
  let showSkipped = $state(false);
  const skipped = $derived(folder ? (app.skipped[folder.id] ?? []) : []);
  const waits = (s: { reason: string }) => s.reason.includes("kopyalanıyor") || s.reason.includes("Veritabanı");
  const writing = $derived(skipped.filter((s) => s.reason.includes("kopyalanıyor")));
  const dbs = $derived(skipped.filter((s) => s.reason.includes("Veritabanı")));
  const blocked = $derived(skipped.filter((s) => !waits(s)));
  const cloud = $derived(blocked.some((s) => s.reason.includes("OneDrive")));
  const conflicts = $derived(st?.type === "Conflict" ? st.conflicts.length : 0);
  const tabs: { id: Tab; label: string }[] = [
    { id: "genel", label: "Genel" },
    { id: "gecmis", label: "Geçmiş" },
    { id: "cakisma", label: "Çakışmalar" },
    { id: "haric", label: "Hariç tutulanlar" },
  ];

  function toggleAuto() {
    if (folder) app.toggleAuto(folder.id);
  }
  function openMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.right - 236, y: r.bottom + 6 };
  }
</script>

{#if !folder}
  <section class="empty">
    {#if app.team?.folders.some((f) => !f.joined)}
      <h1>Ekipte seni bekleyen klasörler</h1>
      <p class="muted">Katılınca dosyalar seçtiğin yere iner. Seçtiğin klasör doluysa içinde klasörün adıyla yeni bir klasör açılır; oradaki dosyalarına dokunulmaz.</p>
      <div class="cards"><SharedFolders big /></div>
      <div class="or"><span>ya da</span></div>
      <button onclick={onshare}>Kendi klasörünü paylaş</button>
    {:else}
      <h1>Hangi klasörü paylaşalım?</h1>
      <p class="muted">Seçtiğin klasör sadece {app.team?.name} üyeleriyle paylaşılır. Masaüstün, belgelerin ve diğer her şey olduğu yerde kalır. Klasörü pencereye sürükleyip bırakabilirsin de.</p>
      <button class="primary" onclick={onshare}>Klasör paylaş</button>
    {/if}
  </section>
{:else}
  <header class="fhead">
    <div class="titles">
      <h1>{folder.name}</h1>
      <button class="path" onclick={() => app.openFolder(folder.id)} title="Dosya Gezgini'nde aç">
        {folder.path}
        <svg width="12" height="12" viewBox="0 0 16 16"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v4h-9v-9h4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </div>
    <div class="actions">
      <button class="toggle" class:on={folder.auto_sync} onclick={toggleAuto} role="switch" aria-checked={folder.auto_sync} title="Otomatik senkron">
        <span class="knob"></span>
        <span>{folder.auto_sync ? "Otomatik senkron" : "Elle senkron"}</span>
      </button>
      <button class="primary" onclick={() => api.syncNow(folder.id)}><Icon name="sync" /> Senkronla</button>
      <button class="iconb" onclick={openMenu} title="Klasör işlemleri" aria-label="Klasör işlemleri">
        <svg width="16" height="16" viewBox="0 0 16 16"><circle cx="3.5" cy="8" r="1.4" fill="currentColor" /><circle cx="8" cy="8" r="1.4" fill="currentColor" /><circle cx="12.5" cy="8" r="1.4" fill="currentColor" /></svg>
      </button>
    </div>
  </header>
  {#if menu}<FolderMenu {folder} x={menu.x} y={menu.y} onclose={() => (menu = null)} />{/if}

  {#if blocked.length}
    <div class="banner warn" role="status">
      <div class="bhead">
        <strong>{blocked.length} dosya okunamadı, şimdilik atlandı</strong>
        <span class="muted small">Eski hâlleri korunuyor, kimsede silinmez. 20 sn'de bir yeniden deneniyor.</span>
        <button class="small" onclick={() => (showSkipped = !showSkipped)}>{showSkipped ? "Gizle" : "Ayrıntılar"}</button>
      </div>
      {#if cloud}
        <p class="small tip">Bu dosyalar OneDrive'da "yalnızca çevrimiçi" duruyor ve OneDrive kapalı. Ya OneDrive'ı başlat, ya da dosyaya sağ tıklayıp <b>Bu cihazda her zaman tut</b>'u seç. En iyisi ekip klasörünü OneDrive dışında bir yere (ör. <code>C:\Projeler</code>) almak.</p>
      {/if}
      {#if showSkipped}
        <ul class="skips">
          {#each blocked as s (s.path)}
            <li>
              <span class="sp" title={s.path}>{s.path}</span>
              <span class="faint small">{s.reason}</span>
              <button class="small link" onclick={() => app.reveal(folder.id, s.path)}>Göster</button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
  {#if writing.length}
    <div class="banner info" role="status">
      <span class="spin"></span>
      <span class="small">{writing.length === 1 ? writing[0].path : `${writing.length} büyük dosya`} hâlâ kopyalanıyor; bitince kendiliğinden gönderilecek.</span>
    </div>
  {/if}
  {#if dbs.length}
    <div class="banner info" role="status">
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><ellipse cx="8" cy="3.8" rx="5" ry="2" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M3 3.8v8.4c0 1.1 2.2 2 5 2s5-.9 5-2V3.8M3 8c0 1.1 2.2 2 5 2s5-.9 5-2" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
      <span class="small">{dbs.length === 1 ? dbs[0].path : `${dbs.length} veritabanı`} şu an bir program tarafından açık. Yarım hâli gönderilmiyor; program kapanınca son hâli gidecek.</span>
    </div>
  {/if}
  <nav class="tabs" aria-label="Klasör sekmeleri">
    {#each tabs as t}
      <button class:active={app.tab === t.id} onclick={() => (app.tab = t.id)}>
        {t.label}
        {#if t.id === "cakisma" && conflicts}<span class="badge num">{conflicts}</span>{/if}
      </button>
    {/each}
  </nav>
  <div class="content">
    {#if app.tab === "genel"}<Pano />
    {:else if app.tab === "gecmis"}<Gecmis />
    {:else if app.tab === "haric"}<Haric />
    {:else}<Cakisma />{/if}
  </div>
{/if}

<style>
  .empty { max-width: 580px; margin: 10vh auto 0; display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
  .cards { width: 100%; }
  .or { width: 100%; display: flex; align-items: center; gap: 10px; color: var(--faint); font-size: 12px; }
  .or::before, .or::after { content: ""; flex: 1; height: 1px; background: var(--line); }
  .fhead { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; }
  .titles { min-width: 0; }
  .path { all: unset; cursor: pointer; font-size: 12.5px; margin-top: 6px; word-break: break-all; color: var(--faint); display: inline-flex; align-items: center; gap: 6px; border-radius: 6px; }
  .path:hover, .path:focus-visible { color: var(--accent); }
  .iconb { width: 38px; height: 38px; padding: 0; display: grid; place-items: center; border-radius: 10px; color: var(--muted); }
  .iconb:hover { color: var(--text); }
  .banner { margin-top: 16px; padding: 12px 14px; border-radius: var(--r-md); display: flex; flex-direction: column; gap: 8px; }
  .banner.warn { background: rgba(245, 180, 74, 0.08); border: 1px solid rgba(245, 180, 74, 0.3); }
  .banner.info { flex-direction: row; align-items: center; gap: 10px; background: rgba(125, 180, 255, 0.08); border: 1px solid rgba(125, 180, 255, 0.25); }
  .bhead { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .bhead strong { color: var(--warn); font-weight: 600; }
  .bhead .muted { flex: 1; min-width: 200px; }
  .small { font-size: 12.5px; }
  button.small { padding: 4px 10px; }
  .tip { margin: 0; color: var(--text); }
  .tip code { font-size: 12px; background: rgba(255, 255, 255, 0.06); padding: 1px 5px; border-radius: 4px; }
  .skips { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; max-height: 180px; overflow: auto; }
  .skips li { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr) auto; gap: 10px; align-items: center; }
  .sp { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .link { border: 0; background: transparent; color: var(--accent); }
  .spin { width: 14px; height: 14px; border-radius: 50%; border: 2px solid rgba(125, 180, 255, 0.3); border-top-color: var(--accent); animation: spin 0.9s linear infinite; flex: none; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .actions { display: flex; gap: 10px; align-items: center; }
  .actions .primary { display: inline-flex; gap: 8px; align-items: center; }
  .toggle { display: inline-flex; align-items: center; gap: 9px; padding: 6px 12px 6px 6px; border-radius: 20px; color: var(--muted); }
  .knob { width: 30px; height: 18px; border-radius: 10px; background: rgba(255, 255, 255, 0.12); position: relative; transition: background 150ms; }
  .knob::after { content: ""; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: #cfd5e2; transition: transform 150ms; }
  .toggle.on { color: var(--text); }
  .toggle.on .knob { background: var(--accent); }
  .toggle.on .knob::after { transform: translateX(12px); background: #fff; }
  .tabs { display: flex; gap: 4px; margin: 18px 0 20px; border-bottom: 1px solid var(--line); }
  .tabs button { border: 0; border-radius: 0; background: transparent; padding: 9px 14px; color: var(--muted); border-bottom: 2px solid transparent; margin-bottom: -1px; display: inline-flex; gap: 6px; align-items: center; }
  .tabs button:hover { color: var(--text); background: transparent; }
  .tabs button.active { color: var(--text); border-bottom-color: var(--accent); }
  .badge { background: var(--bad); color: #1a0d0d; font-size: 11px; font-weight: 700; border-radius: 10px; padding: 0 6px; }
</style>
