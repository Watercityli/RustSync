<script lang="ts">
  import { hue, initials } from "./api";
  let { id, name, size = 32, online = null, speaking = false }: { id: string; name: string; size?: number; online?: boolean | null; speaking?: boolean } = $props();
</script>

<span class="av" class:speaking style="--s:{size}px; --c:{hue(id)}" title={name}>
  {initials(name)}
  {#if online !== null}<span class="dot" class:on={online}></span>{/if}
</span>

<style>
  .av {
    position: relative; width: var(--s); height: var(--s); border-radius: 50%; flex: none;
    display: grid; place-items: center; font-size: calc(var(--s) * 0.38); font-weight: 650; letter-spacing: 0.02em;
    color: #0b0e15; background: var(--c);
  }
  .av.speaking { box-shadow: 0 0 0 2px var(--ink), 0 0 0 4px var(--ok) !important; }
  .dot { position: absolute; right: -1px; bottom: -1px; width: 32%; height: 32%; min-width: 8px; min-height: 8px; border-radius: 50%; background: var(--faint); box-shadow: 0 0 0 2px var(--ink); }
  .dot.on { background: var(--ok); }
</style>
