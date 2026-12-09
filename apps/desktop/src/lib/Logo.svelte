<script lang="ts">
  let { size = 22 }: { size?: number } = $props();
</script>

<!-- İki kadran tek eksende: iki bilgisayar, aynı zaman. -->
<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
  <defs>
    <linearGradient id="otonom-brass" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#f0d6a6" />
      <stop offset="0.55" stop-color="#d6b47c" />
      <stop offset="1" stop-color="#a8844e" />
    </linearGradient>
  </defs>
  <circle cx="8.2" cy="12" r="5.6" fill="none" stroke="url(#otonom-brass)" stroke-width="1.9" />
  <circle cx="15.8" cy="12" r="5.6" fill="none" stroke="url(#otonom-brass)" stroke-width="1.9" />
  <circle cx="12" cy="12" r="1.35" fill="#f0d6a6" />
</svg>
