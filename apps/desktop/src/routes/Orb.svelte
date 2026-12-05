<script lang="ts">
  import type { FolderState } from "../lib/api";

  let { state, progress, onsync, size = 200 }: { state: FolderState | undefined; progress: number | null; onsync: () => void; size?: number } = $props();

  const R = 88;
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
  const dash = $derived(progress === null ? C : C * Math.max(0, Math.min(1, progress)));
</script>

<button class="orb {tone}" class:syncing style="--s:{size}px" onclick={onsync} aria-label="Şimdi senkronla">
  <svg class="rings" viewBox="0 0 200 200" aria-hidden="true">
    <defs>
      <linearGradient id="busy-g" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#5b8cff" />
        <stop offset="1" stop-color="#9a8cff" />
      </linearGradient>
    </defs>
    <circle cx="100" cy="100" r={R} class="track" />
    <circle cx="100" cy="100" r={R} class="ring" stroke-dasharray="{dash} {C}" transform="rotate(-90 100 100)" />
  </svg>
  <span class="core">
    <svg width="26" height="26" viewBox="0 0 24 24" aria-hidden="true" class="glyph">
      <path d="M19 8a8 8 0 0 0-14.3 1.5M5 16a8 8 0 0 0 14.3-1.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />
      <path d="M19 3.5V8h-4.5M5 20.5V16h4.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <span class="txt">{syncing ? "Senkronlanıyor" : "Senkronla"}</span>
  </span>
</button>

<style>
  .orb {
    position: relative; width: var(--s); height: var(--s); border-radius: 50%; padding: 0; border: 0; flex: none;
    background: radial-gradient(circle at 50% 35%, #1a2030 0%, #121722 55%, #0d111a 100%);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.05), 0 30px 60px -25px rgba(0, 0, 0, 0.9), inset 0 1px 0 rgba(255, 255, 255, 0.06);
    display: grid; place-items: center; transition: transform 200ms ease, box-shadow 300ms;
  }
  .orb:hover { background: radial-gradient(circle at 50% 35%, #1e2537 0%, #141a26 55%, #0d111a 100%); }
  .orb:active { transform: scale(0.985); }
  .orb.ok { box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.05), 0 0 60px -10px rgba(61, 220, 151, 0.25), 0 30px 60px -25px rgba(0, 0, 0, 0.9); }
  .orb.busy { box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.05), 0 0 70px -10px rgba(91, 140, 255, 0.35), 0 30px 60px -25px rgba(0, 0, 0, 0.9); }
  .orb.bad { box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.05), 0 0 60px -10px rgba(248, 113, 113, 0.3), 0 30px 60px -25px rgba(0, 0, 0, 0.9); }
  .rings { position: absolute; inset: 0; width: 100%; height: 100%; }
  .track { fill: none; stroke: rgba(255, 255, 255, 0.06); stroke-width: 5; }
  .ring { fill: none; stroke-width: 5; stroke-linecap: round; transition: stroke-dasharray 1s linear, stroke 300ms; }
  .ok .ring { stroke: var(--ok); }
  .busy .ring { stroke: url(#busy-g); }
  .bad .ring { stroke: var(--bad); }
  .off .ring { stroke: var(--faint); }
  .syncing .rings { animation: spin 1.3s linear infinite; }
  .syncing .ring { stroke-dasharray: 140 600 !important; }
  .core { position: relative; display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .glyph { color: var(--muted); transition: color 200ms; }
  .orb:hover .glyph { color: var(--text); }
  .syncing .glyph { animation: spin 1.3s linear infinite; color: var(--accent); }
  .txt { font-size: 15px; font-weight: 600; letter-spacing: -0.01em; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
