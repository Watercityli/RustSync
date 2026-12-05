<script lang="ts">
  import { icons } from "./icons";
  let { name, size = 16 }: { name: string; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" aria-hidden="true">{@html icons[name] ?? ""}</svg>
