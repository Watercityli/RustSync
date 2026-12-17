<script lang="ts">
  import type { FolderState } from "../lib/api";
  import { t } from "../lib/i18n.svelte";

  let { state, progress, secs = null, onsync, size = 224, compact = false }: { state: FolderState | undefined; progress: number | null; secs?: number | null; onsync: () => void; size?: number; compact?: boolean } = $props();

  // Kronograf kadranı: 60 çentik, içte ilerleme halkası, ortada senkron düğmesi.
  const R = 80;
  const C = 2 * Math.PI * R;
  const TICKS = Array.from({ length: 60 }, (_, i) => i);
  const tone = $derived.by(() => {
    switch (state?.type) {
      case "Synced": case "Idle": case "Manual": case "Paused": return "ok";
      case "Conflict": case "PeerConflict": case "Error": case "DiskFull": return "bad";
      case "PeerOffline": case undefined: return "off";
      default: return "busy";
    }
  });
  const syncing = $derived(state?.type === "Syncing");
  const frac = $derived(tone === "ok" ? 1 : progress === null ? (tone === "busy" ? 0 : 1) : Math.max(0, Math.min(1, progress)));
  const lit = $derived(Math.round(frac * 60));
  const sub = $derived.by(() => {
    switch (state?.type) {
      case "Waiting": return t("{n} sn", { n: secs ?? state.remaining_secs });
      case "Synced": case "Idle": return t("güncel");
      case "Manual": return state.pending ? t("bekleyen var") : t("elle");
      case "Paused": return t("duraklatıldı");
      case "Conflict": return t("çakışma");
      case "PeerOffline": return t("kimse yok");
      case "Error": return t("hata");
      case "DiskFull": return t("disk dolu");
      default: return "";
    }
  });
</script>

<button class="orb {tone}" class:syncing class:compact style="--s:{size}px" onclick={onsync} aria-label={t("Şimdi senkronla")}>
  <svg class="dial" viewBox="0 0 200 200" aria-hidden="true">
    {#if !compact}<g class="ticks">
      {#each TICKS as i}
        <line
          x1="100" y1={i % 5 === 0 ? 4 : 6} x2="100" y2={i % 5 === 0 ? 13 : 10}
          transform="rotate({i * 6} 100 100)"
          class:major={i % 5 === 0}
          class:lit={!syncing && i < lit}
        />
      {/each}
    </g>{/if}
    <circle cx="100" cy="100" r={R} class="track" />
    <circle cx="100" cy="100" r={R} class="ring" stroke-dasharray="{C * frac} {C}" transform="rotate(-90 100 100)" />
    {#if syncing}
      <g class="sweep">
        <circle cx="100" cy="100" r={R} class="comet" stroke-dasharray="70 {C}" transform="rotate(-90 100 100)" />
      </g>
    {/if}
  </svg>
  <span class="face">
    <svg width="24" height="24" viewBox="0 0 24 24" aria-hidden="true" class="glyph">
      <path d="M19 8a8 8 0 0 0-14.3 1.5M5 16a8 8 0 0 0 14.3-1.5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" />
      <path d="M19 3.5V8h-4.5M5 20.5V16h4.5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    {#if !compact}
      <span class="txt">{syncing ? t("Aktarılıyor") : t("Senkronla")}</span>
      {#if sub && !syncing}<span class="sub num">{sub}</span>{/if}
    {/if}
  </span>
</button>

<style>
  .orb {
    position: relative; width: var(--s); height: var(--s); border-radius: 50%; padding: 0; border: 0; flex: none;
    background: transparent; display: grid; place-items: center; transition: transform 220ms cubic-bezier(.2, .8, .2, 1);
  }
  .orb:hover { background: transparent !important; }
  .orb:active { transform: scale(0.985); }
  .dial { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  .ticks line { stroke: rgba(255, 255, 255, 0.16); stroke-width: 1; stroke-linecap: round; transition: stroke 400ms; }
  .ticks line.major { stroke: rgba(255, 255, 255, 0.3); stroke-width: 1.6; }
  .ok .ticks line.lit { stroke: rgba(95, 211, 160, 0.55); }
  .busy .ticks line.lit { stroke: var(--accent); }
  .bad .ticks line.lit { stroke: rgba(255, 125, 115, 0.6); }
  .track { fill: none; stroke: rgba(255, 255, 255, 0.06); stroke-width: 3; }
  .ring { fill: none; stroke-width: 3; stroke-linecap: round; transition: stroke-dasharray 900ms linear, stroke 300ms; }
  .ok .ring { stroke: var(--ok); }
  .busy .ring { stroke: var(--accent); }
  .bad .ring { stroke: var(--bad); }
  .off .ring { stroke: var(--faint); }
  .syncing .ring { stroke: rgba(91, 140, 255, 0.18); }
  .comet { fill: none; stroke: var(--accent-hi); stroke-width: 3.5; stroke-linecap: round; filter: drop-shadow(0 0 6px rgba(91, 140, 255, 0.7)); }
  .sweep { transform-origin: 100px 100px; animation: spin 1.4s linear infinite; }
  .face {
    position: relative; width: 70%; height: 70%; border-radius: 50%;
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px;
    background: radial-gradient(circle at 50% 30%, #1a2030 0%, #121722 55%, #0d111a 100%);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.07), inset 0 -10px 24px rgba(0, 0, 0, 0.35), 0 0 0 1px rgba(91, 140, 255, 0.16), 0 24px 50px -24px rgba(0, 0, 0, 0.9);
    transition: box-shadow 300ms, background 300ms;
  }
  .orb:hover .face { box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.09), inset 0 -10px 24px rgba(0, 0, 0, 0.3), 0 0 0 1px rgba(91, 140, 255, 0.45), 0 0 40px -8px rgba(91, 140, 255, 0.25), 0 24px 50px -24px rgba(0, 0, 0, 0.9); }
  .orb:focus-visible { outline: none; }
  .orb:focus-visible .face { box-shadow: 0 0 0 2px var(--signal); }
  .glyph { color: var(--accent); transition: transform 400ms; }
  .orb:hover .glyph { transform: rotate(-30deg); }
  .syncing .glyph { animation: spin 1.4s linear infinite; }
  .txt { font-family: var(--display); font-size: 17px; font-weight: 620; letter-spacing: -0.01em; font-variation-settings: "opsz" 24; }
  .sub { font-size: 12px; color: var(--muted); margin-top: -3px; }
  .ok .sub { color: var(--ok); }
  .bad .sub { color: var(--bad); }
  /* Küçük hâli: çentik ve yazı yok, sadece halka ve simge. Gölgesi de sade. */
  .compact .face { width: 78%; height: 78%; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06), 0 0 0 1px rgba(91, 140, 255, 0.14); }
  .compact:hover .face { box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08), 0 0 0 1px rgba(91, 140, 255, 0.4); }
  .compact .comet { filter: none; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
