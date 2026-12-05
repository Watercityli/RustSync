<script lang="ts">
  import type { FolderState } from "../lib/api";

  let { state, progress, onsync }: { state: FolderState | undefined; progress: number | null; onsync: () => void } = $props();

  const R = 96;
  const C = 2 * Math.PI * R;
  const tone = $derived.by(() => {
    switch (state?.type) {
      case "Synced": case "Idle": return "ok";
      case "Conflict": case "PeerConflict": case "Error": return "bad";
      case "PeerOffline": case undefined: return "off";
      default: return "busy";
    }
  });
  const syncing = $derived(state?.type === "Syncing");
  // Geri sayımda halka boşalır; diğer durumlarda dolu.
  const dash = $derived(progress === null ? C : C * Math.max(0, Math.min(1, progress)));
</script>

<button class="orb {tone}" class:syncing onclick={onsync} aria-label="Şimdi senkronla">
  <svg viewBox="0 0 220 220" aria-hidden="true">
    <circle cx="110" cy="110" r={R} class="track" />
    <circle cx="110" cy="110" r={R} class="ring" stroke-dasharray="{dash} {C}" transform="rotate(-90 110 110)" />
  </svg>
  <span class="label">
    {#if syncing}Senkronlanıyor{:else}Senkronla{/if}
  </span>
</button>

<style>
  .orb {
    position: relative; width: 220px; height: 220px; border-radius: 50%; padding: 0; border: 0;
    background: radial-gradient(circle at 50% 40%, rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0.015) 62%, transparent 63%);
    display: grid; place-items: center; flex: none;
  }
  .orb:hover:not(:disabled) { background: radial-gradient(circle at 50% 40%, rgba(255, 255, 255, 0.11), rgba(255, 255, 255, 0.025) 62%, transparent 63%); }
  svg { position: absolute; inset: 0; }
  .track { fill: none; stroke: rgba(255, 255, 255, 0.06); stroke-width: 6; }
  .ring { fill: none; stroke-width: 6; stroke-linecap: round; transition: stroke-dasharray 1s linear, stroke 300ms; }
  .ok .ring { stroke: var(--ok); }
  .busy .ring { stroke: var(--accent); }
  .bad .ring { stroke: var(--bad); }
  .off .ring { stroke: var(--faint); }
  .syncing svg { animation: spin 1.4s linear infinite; }
  .syncing .ring { stroke-dasharray: 120 600 !important; }
  .label { position: relative; font-size: 17px; font-weight: 600; letter-spacing: -0.01em; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
