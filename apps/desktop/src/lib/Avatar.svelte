<script lang="ts">
  import { hueDeg, initials } from "./api";
  let { id, name, size = 32, online = null, speaking = false }: { id: string; name: string; size?: number; online?: boolean | null; speaking?: boolean } = $props();
</script>

<span class="av" class:speaking style="--s:{size}px; --h:{hueDeg(id)}" title={name}>
  {initials(name)}
  {#if online !== null}<span class="dot" class:on={online}></span>{/if}
</span>

<style>
  .av {
    position: relative; width: var(--s); height: var(--s); border-radius: 50%; flex: none;
    display: grid; place-items: center; font-size: calc(var(--s) * 0.36); font-weight: 700; letter-spacing: 0.03em;
    font-family: var(--display);
    color: hsl(var(--h) 60% 82%);
    background: radial-gradient(circle at 50% 30%, hsl(var(--h) 32% 30%), hsl(var(--h) 34% 18%));
    box-shadow: inset 0 0 0 1px hsl(var(--h) 40% 45% / 0.55);
  }
  .av.speaking { box-shadow: 0 0 0 2px var(--ink), 0 0 0 4px var(--ok) !important; }
  .dot { position: absolute; right: -1px; bottom: -1px; width: 32%; height: 32%; min-width: 8px; min-height: 8px; border-radius: 50%; background: var(--faint); box-shadow: 0 0 0 2px var(--ink); }
  .dot.on { background: var(--ok); }
</style>
