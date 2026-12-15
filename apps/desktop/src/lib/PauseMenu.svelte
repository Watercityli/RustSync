<script lang="ts">
  // Durum çubuğundaki "Duraklat" düğmesi: bütün klasörlerin senkronunu bir süre durdurur.
  // Duraklatılmışken ne zaman kendiliğinden süreceği yazar, tek tıkla sürdürülür.
  import { app, pauseClock } from "./state.svelte";
  import { t } from "./i18n.svelte";

  let open = $state(false);
  const options: { label: string; secs: number | "morning" }[] = [
    { label: "30 dakika", secs: 30 * 60 },
    { label: "1 saat", secs: 60 * 60 },
    { label: "3 saat", secs: 3 * 60 * 60 },
    { label: "Yarın sabaha kadar (08:00)", secs: "morning" },
    { label: "Ben sürdürene kadar", secs: 0 },
  ];

  function pick(secs: number | "morning") {
    open = false;
    app.pauseSync(secs);
  }
</script>

<svelte:window onclick={() => (open = false)} onkeydown={(e) => e.key === "Escape" && (open = false)} />

{#if app.pause.paused}
  <span class="sb-item paused" title={app.pauseText()}>
    <svg width="11" height="11" viewBox="0 0 12 12" aria-hidden="true"><rect x="2.5" y="2" width="2.4" height="8" rx="0.8" fill="currentColor" /><rect x="7.1" y="2" width="2.4" height="8" rx="0.8" fill="currentColor" /></svg>
    {app.pause.until == null ? t("Senkron duraklatıldı") : t("Duraklatıldı · bitiş {time}", { time: pauseClock(app.pause.until) })}
    <button class="sb-btn resume" onclick={() => app.resumeSync()}>{t("Sürdür")}</button>
  </span>
{:else}
  <span class="wrap">
    <button
      class="sb-item sb-btn"
      aria-haspopup="menu"
      aria-expanded={open}
      title={t("Senkronu bir süre duraklat")}
      onclick={(e) => { e.stopPropagation(); open = !open; }}
    >
      <svg width="10" height="10" viewBox="0 0 12 12" aria-hidden="true"><rect x="2.5" y="2" width="2.4" height="8" rx="0.8" fill="currentColor" /><rect x="7.1" y="2" width="2.4" height="8" rx="0.8" fill="currentColor" /></svg>
      {t("Duraklat")}
    </button>
    {#if open}
      <div class="menu" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
        <div class="head">{t("Senkronu duraklat")}</div>
        {#each options as o (o.label)}
          <button role="menuitem" onclick={() => pick(o.secs)}>{t(o.label)}</button>
        {/each}
        <p class="note">{t("Dosyaların yine sürüm olarak kaydedilir, sadece ekiple gidip gelmez. Sohbet ve ses çalışmaya devam eder.")}</p>
      </div>
    {/if}
  </span>
{/if}

<style>
  .wrap { position: relative; display: inline-flex; }
  .sb-item { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .sb-btn { border: 1px solid var(--line-strong); background: transparent; padding: 0 6px; border-radius: 5px; font-size: 11px; color: var(--muted); }
  .sb-btn:hover { color: var(--text); }
  .paused { color: var(--warn); }
  .resume { color: var(--text); }
  .menu {
    position: absolute; bottom: calc(100% + 8px); right: 0; z-index: 40; min-width: 230px; max-width: 280px;
    display: flex; flex-direction: column; padding: 6px; border: 1px solid var(--line-strong); border-radius: 10px;
    background: var(--ink-3); box-shadow: 0 10px 30px rgba(0, 0, 0, 0.35);
  }
  .head { padding: 6px 8px 4px; font-size: 11.5px; color: var(--faint); font-weight: 600; }
  .menu button { text-align: left; border: 0; background: transparent; color: var(--text); padding: 7px 8px; border-radius: 6px; font-size: 12.5px; }
  .menu button:hover, .menu button:focus-visible { background: rgba(255, 255, 255, 0.06); }
  .note { margin: 4px 8px 4px; font-size: 11px; line-height: 1.4; color: var(--faint); white-space: normal; }
</style>
