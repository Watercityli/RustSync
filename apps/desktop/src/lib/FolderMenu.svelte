<script lang="ts">
  import { api, type Folder } from "./api";
  import { app } from "./state.svelte";
  import { t } from "./i18n.svelte";
  import { osText } from "./os";

  let { folder, x, y, onclose }: { folder: Folder; x: number; y: number; onclose: () => void } = $props();
  let confirmRemove = $state(false);
  const mine = $derived(app.team?.folders.find((tf) => tf.id === folder.id)?.mine ?? false);
  let el: HTMLDivElement | undefined = $state();

  // Ekrandan taşmasın: gerçek boyuta göre konumla; aşağı sığmıyorsa yukarı aç.
  let size = $state({ w: 260, h: 340 });
  $effect(() => {
    if (!el) return;
    const ro = new ResizeObserver(() => el && (size = { w: el.offsetWidth, h: el.offsetHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  });
  const pos = $derived.by(() => {
    const vw = window.innerWidth, vh = window.innerHeight, m = 8;
    const left = Math.max(m, Math.min(x, vw - size.w - m));
    const top = y + size.h + m > vh ? Math.max(m, y - size.h) : y;
    return { left, top: Math.max(m, Math.min(top, vh - size.h - m)) };
  });

  $effect(() => {
    el?.querySelector<HTMLButtonElement>("button")?.focus();
    const off = (e: Event) => {
      if (el && !el.contains(e.target as Node)) onclose();
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onclose();
    setTimeout(() => window.addEventListener("pointerdown", off, true), 0);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", off, true);
      window.removeEventListener("keydown", esc);
    };
  });

  function run(fn: () => unknown) {
    fn();
    onclose();
  }
  async function remove(unshare: boolean) {
    // Menü kapanınca `folder` artık okunamaz (üstteki menü durumu null olur): kimliği önce al.
    const id = folder.id;
    onclose();
    await app.forgetFolder(id, unshare);
  }
</script>

<div class="menu" role="menu" bind:this={el} style:left="{pos.left}px" style:top="{pos.top}px">
  <div class="title">{folder.name}</div>
  <button role="menuitem" onclick={() => run(() => api.syncNow(folder.id))}>
    <svg width="15" height="15" viewBox="0 0 16 16"><path d="M13 6.5A5 5 0 0 0 4 4.2M3 9.5a5 5 0 0 0 9 2.3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /><path d="M3.5 1.8v2.8h2.8M12.5 14.2v-2.8H9.7" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
    {t("Şimdi senkronla")}
  </button>
  <button role="menuitem" onclick={() => run(() => app.openFolder(folder.id))}>
    <svg width="15" height="15" viewBox="0 0 16 16"><path d="M1.5 4.5v8h13v-6.5H8L6.5 4.5z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
    {osText.openIn()}
  </button>
  <button role="menuitem" onclick={() => run(() => app.toggleAuto(folder.id))}>
    <span class="sw" class:on={folder.auto_sync}><span></span></span>
    {folder.auto_sync ? t("Otomatik senkronu kapat") : t("Otomatik senkronu aç")}
  </button>
  <button role="menuitem" onclick={() => run(() => { app.selected = folder.id; app.tab = "gecmis"; app.open("klasor"); })}>
    <svg width="15" height="15" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M8 4.8V8l2.2 1.6" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
    {t("Geçmişi göster")}
  </button>
  <button role="menuitem" onclick={() => run(() => { app.selected = folder.id; app.tab = "haric"; app.open("klasor"); })}>
    <svg width="15" height="15" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M3.8 12.2 12.2 3.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
    {t("Hariç tutulanlar")}
  </button>
  <button role="menuitem" onclick={() => run(() => app.openSettings("klasor", folder.id))}>
    <svg width="15" height="15" viewBox="0 0 16 16"><path d="M2.5 4.5h7M12.5 4.5h1M2.5 11.5h1M6.5 11.5h7" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /><circle cx="11" cy="4.5" r="1.6" fill="none" stroke="currentColor" stroke-width="1.4" /><circle cx="5" cy="11.5" r="1.6" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
    {t("Klasör ayarları")}
  </button>
  <div class="sep"></div>
  {#if !confirmRemove}
    <button role="menuitem" class="danger" onclick={() => (confirmRemove = true)}>
      <svg width="15" height="15" viewBox="0 0 16 16"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
      {t("RustSync'ten kaldır…")}
    </button>
  {:else}
    <p class="hint">{t("Dosyalar ve geçmişi bu bilgisayarda kalır, hiçbir şey silinmez.")}</p>
    <button role="menuitem" class="danger" onclick={() => remove(false)}>
      <span class="opt"><b>{t("RustSync'ten kaldır")}</b><small>{t("Bu bilgisayarda hiçbir ekipte senkronlanmaz. Ekiptekiler devam eder.")}</small></span>
    </button>
    {#if mine}
      <button role="menuitem" class="danger" onclick={() => remove(true)}>
        <span class="opt"><b>{t("Kaldır ve paylaşımı herkes için kapat")}</b><small>{t("Ekip listesinden de kalkar, kimse yeni katılamaz.")}</small></span>
      </button>
    {/if}
    <button role="menuitem" onclick={() => (confirmRemove = false)}>{t("Vazgeç")}</button>
  {/if}
</div>

<style>
  .menu { position: fixed; z-index: 40; width: 260px; max-height: calc(100vh - 16px); overflow-y: auto; padding: 6px; border-radius: 12px; background: rgba(20, 25, 37, 0.98); border: 1px solid var(--line); box-shadow: 0 18px 50px -18px rgba(0, 0, 0, 0.9); display: flex; flex-direction: column; gap: 1px; }
  .title { font-size: 11.5px; color: var(--faint); padding: 4px 10px 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { border: 0; background: transparent; display: flex; align-items: center; gap: 10px; padding: 7px 10px; border-radius: 8px; text-align: left; font-size: 13px; color: var(--text); }
  button:hover, button:focus-visible { background: rgba(255, 255, 255, 0.07); outline: none; }
  button svg { color: var(--muted); flex: none; }
  .danger { color: var(--bad); }
  .danger svg { color: var(--bad); }
  .sep { height: 1px; background: var(--line); margin: 4px 2px; }
  .hint { font-size: 11.5px; color: var(--muted); padding: 2px 10px 4px; margin: 0; }
  .opt { display: flex; flex-direction: column; gap: 1px; }
  .opt b { font-weight: 550; }
  .opt small { font-size: 11.5px; color: var(--muted); line-height: 1.3; }
  .sw { width: 22px; height: 13px; border-radius: 8px; background: rgba(255, 255, 255, 0.14); position: relative; flex: none; margin: 0 -3px 0 -3px; }
  .sw span { position: absolute; top: 2px; left: 2px; width: 9px; height: 9px; border-radius: 50%; background: #cfd5e2; }
  .sw.on { background: var(--accent); }
  .sw.on span { left: 11px; background: #fff; }
</style>
