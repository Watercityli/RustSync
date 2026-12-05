<script lang="ts">
  let { size = 22 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
  <defs>
    <linearGradient id="lg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#5b8cff" />
      <stop offset="1" stop-color="#9a8cff" />
    </linearGradient>
  </defs>
  <circle cx="7" cy="12" r="4.2" fill="none" stroke="url(#lg)" stroke-width="2.2" />
  <circle cx="17" cy="12" r="4.2" fill="none" stroke="url(#lg)" stroke-width="2.2" />
</svg>
