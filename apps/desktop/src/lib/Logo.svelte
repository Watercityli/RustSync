<script lang="ts">
  // Uygulamanın logosu (turuncu R ve dosya). Kaynak: public/logo.png, 96 px; küçük boyutlarda da net kalır.
  let { size = 22 }: { size?: number } = $props();
</script>

<img src="/logo.png" width={size} height={size} alt="" aria-hidden="true" draggable="false" />

<style>
  img { display: inline-block; flex: none; border-radius: 22%; user-select: none; }
</style>
