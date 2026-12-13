<script lang="ts">
  // Güncelleme sırasında klasik kurulum penceresi yerine bu ekran görünür. Kurulum arkada sessizce
  // yapılır, bitince uygulama kendiliğinden yeniden açılır.
  import { app } from "./state.svelte";
  import { pendingNotes } from "./update";
  import { t } from "./i18n.svelte";

  const u = $derived(app.update);
  const version = $derived(u.kind === "downloading" || u.kind === "installing" ? u.version : "");
  const percent = $derived(u.kind === "downloading" ? u.percent : 100);
  // Notlardaki markdown işaretlerini at, düz satırlar olarak göster.
  const notes = $derived(
    pendingNotes()
      .split(/\r?\n/)
      .map((l) => l.replace(/^#+\s*/, "").replace(/^\s*[-*]\s+/, "• ").replace(/\*\*/g, "").trim())
      .filter((l) => l.length > 0)
      .slice(0, 12),
  );
</script>

<div class="overlay" role="dialog" aria-modal="true" aria-label={t("RustSync güncelleniyor")}>
  <div class="card">
    <img src="/logo.png" width="72" height="72" alt="" />
    <h2>{t("RustSync {v} kuruluyor", { v: version })}</h2>
    <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent}>
      <div class="fill" class:busy={u.kind === "installing"} style={`width:${percent}%`}></div>
    </div>
    <p class="step">
      {#if u.kind === "downloading"}{t("İndiriliyor… %{p}", { p: percent })}
      {:else}{t("Kuruluyor, uygulama birazdan kendiliğinden yeniden açılacak…")}{/if}
    </p>
    <p class="safe">{t("Dosyaların, geçmişin ve ayarların olduğu gibi kalır. Güncelleme imzası doğrulanarak kurulur.")}</p>
    {#if notes.length}
      <div class="notes">
        <span class="lab">{t("Bu sürümde")}</span>
        {#each notes as n}<p>{n}</p>{/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; background: radial-gradient(ellipse at 50% 20%, rgba(91, 140, 255, 0.16), transparent 60%), rgba(8, 11, 17, 0.97); }
  .card { width: min(460px, calc(100% - 48px)); display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; }
  img { border-radius: 22%; box-shadow: 0 18px 50px -16px rgba(91, 140, 255, 0.55); }
  h2 { margin: 6px 0 2px; font-family: var(--display); font-size: 20px; font-weight: 650; }
  .bar { width: 100%; height: 6px; border-radius: 3px; background: rgba(255, 255, 255, 0.07); overflow: hidden; }
  .fill { height: 100%; border-radius: 3px; background: linear-gradient(90deg, var(--accent), var(--accent-hi)); transition: width 0.25s ease; }
  .fill.busy { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.55; } }
  @media (prefers-reduced-motion: reduce) { .fill.busy { animation: none; } }
  .step { margin: 0; font-size: 13px; color: var(--text); }
  .safe { margin: 0; font-size: 12px; color: var(--muted); line-height: 1.5; }
  .notes { width: 100%; margin-top: 8px; max-height: 220px; overflow: auto; text-align: left; padding: 12px 14px; border-radius: 12px; background: var(--glass); border: 1px solid var(--line); }
  .notes .lab { display: block; margin-bottom: 6px; font-size: 11.5px; color: var(--accent-hi); font-weight: 600; }
  .notes p { margin: 0 0 4px; font-size: 12.5px; color: var(--muted); line-height: 1.45; }
</style>
