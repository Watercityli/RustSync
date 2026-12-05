<script lang="ts">
  import { api } from "../lib/api";
  import { app, type Tab } from "../lib/state.svelte";
  import Icon from "../lib/Icon.svelte";
  import Pano from "./Pano.svelte";
  import Gecmis from "./Gecmis.svelte";
  import Cakisma from "./Cakisma.svelte";

  let { onshare }: { onshare: () => void } = $props();
  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const st = $derived(folder ? app.states[folder.id] : undefined);
  const conflicts = $derived(st?.type === "Conflict" ? st.conflicts.length : 0);
  const tabs: { id: Tab; label: string }[] = [
    { id: "genel", label: "Genel" },
    { id: "gecmis", label: "Geçmiş" },
    { id: "cakisma", label: "Çakışmalar" },
  ];

  async function toggleAuto() {
    if (!folder) return;
    try {
      await api.setAutoSync(folder.id, !folder.auto_sync);
      await app.reload();
      app.notify(
        folder.auto_sync
          ? "Otomatik senkron kapatıldı. Değişiklikler sadece Senkronla'ya bastığında gidip gelecek."
          : "Otomatik senkron açıldı.",
      );
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
</script>

{#if !folder}
  <section class="empty">
    <h1>Hangi klasörü paylaşalım?</h1>
    <p class="muted">Seçtiğin klasör sadece {app.team?.name} üyeleriyle paylaşılır. Masaüstün, belgelerin ve diğer her şey olduğu yerde kalır. Ekipten biri paylaştıysa soldaki <b>Katılabileceğin klasörler</b> bölümünden katılabilirsin.</p>
    <button class="primary" onclick={onshare}>Klasör paylaş</button>
  </section>
{:else}
  <header class="fhead">
    <div class="titles">
      <h1>{folder.name}</h1>
      <p class="faint path">{folder.path}</p>
    </div>
    <div class="actions">
      <button class="toggle" class:on={folder.auto_sync} onclick={toggleAuto} role="switch" aria-checked={folder.auto_sync} title="Otomatik senkron">
        <span class="knob"></span>
        <span>{folder.auto_sync ? "Otomatik senkron" : "Elle senkron"}</span>
      </button>
      <button class="primary" onclick={() => api.syncNow(folder.id)}><Icon name="sync" /> Senkronla</button>
    </div>
  </header>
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
    {:else}<Cakisma />{/if}
  </div>
{/if}

<style>
  .empty { max-width: 560px; margin: 12vh auto 0; display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
  .fhead { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; }
  .titles { min-width: 0; }
  .path { font-size: 12.5px; margin-top: 6px; word-break: break-all; }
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
