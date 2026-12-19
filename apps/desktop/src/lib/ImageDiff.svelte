<script lang="ts">
  // Resim farkı: bir sürümde değişen resmin eski ve yeni hâli yan yana. "Kaydır" ile ikisi üst üste gelir,
  // sürgüyle hangi kısmın değiştiği karşılaştırılır. Resimler sadece bu ekran açıkken bellekte durur.
  import { api } from "./api";
  import { t } from "./i18n.svelte";

  let { folder, commit, path }: { folder: string; commit: string; path: string } = $props();

  const EXT: Record<string, string> = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp", bmp: "image/bmp", svg: "image/svg+xml", avif: "image/avif", ico: "image/x-icon" };
  const type = $derived(EXT[path.split(".").pop()?.toLowerCase() ?? ""] ?? "");

  let before = $state<string | null>(null);
  let after = $state<string | null>(null);
  let err = $state<string | null>(null);
  let loading = $state(true);
  let mode = $state<"side" | "slide">("side");
  let cut = $state(50);

  $effect(() => {
    const key = `${folder}|${commit}|${path}`;
    let alive = true;
    let urls: string[] = [];
    loading = true;
    err = null;
    before = after = null;
    const url = (b: ArrayBuffer) => {
      if (!b.byteLength) return null;
      const u = URL.createObjectURL(new Blob([b], { type: type || "application/octet-stream" }));
      urls.push(u);
      return u;
    };
    Promise.all([api.fileBytes(folder, commit, path, false), api.fileBytes(folder, commit, path, true)])
      .then(([b, a]) => {
        if (!alive) return;
        before = url(b);
        after = url(a);
      })
      .catch((e) => alive && (err = String(e)))
      .finally(() => alive && (loading = false));
    void key;
    return () => {
      alive = false;
      urls.forEach((u) => URL.revokeObjectURL(u));
      urls = [];
    };
  });
</script>

{#if loading}
  <p class="muted small">{t("Yükleniyor…")}</p>
{:else if err}
  <p class="muted small">{err}</p>
{:else}
  <div class="tools">
    <span class="faint small">{t("Resim farkı")}</span>
    {#if before && after}
      <div class="seg">
        <button class:on={mode === "side"} onclick={() => (mode = "side")}>{t("Yan yana")}</button>
        <button class:on={mode === "slide"} onclick={() => (mode = "slide")}>{t("Üst üste")}</button>
      </div>
    {/if}
  </div>
  {#if mode === "slide" && before && after}
    <div class="slide">
      <img src={before} alt={t("Önce")} />
      <img class="top" src={after} alt={t("Sonra")} style="clip-path: inset(0 0 0 {cut}%)" />
      <input type="range" min="0" max="100" bind:value={cut} aria-label={t("Karşılaştır")} />
    </div>
    <div class="labels faint small"><span>← {t("Önce")}</span><span>{t("Sonra")} →</span></div>
  {:else}
    <div class="pair">
      <figure><figcaption>{t("Önce")}</figcaption>{#if before}<img src={before} alt={t("Önce")} />{:else}<span class="none">{t("Yoktu")}</span>{/if}</figure>
      <figure><figcaption>{t("Sonra")}</figcaption>{#if after}<img src={after} alt={t("Sonra")} />{:else}<span class="none">{t("Silindi")}</span>{/if}</figure>
    </div>
  {/if}
{/if}

<style>
  .tools { display: flex; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 8px; }
  .seg { display: flex; gap: 2px; padding: 2px; border-radius: 8px; border: 1px solid var(--line); background: var(--ink); }
  .seg button { border: 0; background: transparent; padding: 3px 10px; font-size: 12px; border-radius: 6px; }
  .seg button.on { background: var(--accent); color: #fff; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  figure { margin: 0; display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  figcaption { font-size: 12px; color: var(--muted); }
  img { max-width: 100%; max-height: 360px; object-fit: contain; border-radius: 8px; border: 1px solid var(--line); background: repeating-conic-gradient(#1b1f29 0 25%, #232836 0 50%) 0 0 / 16px 16px; }
  .none { font-size: 12.5px; color: var(--faint); padding: 30px 0; text-align: center; border: 1px dashed var(--line); border-radius: 8px; }
  .slide { position: relative; display: grid; }
  .slide img { grid-area: 1 / 1; width: 100%; max-height: 420px; }
  .slide input { grid-area: 1 / 1; align-self: end; margin: 0 0 8px; width: 100%; }
  .labels { display: flex; justify-content: space-between; margin-top: 4px; }
  .small { font-size: 12px; }
</style>
