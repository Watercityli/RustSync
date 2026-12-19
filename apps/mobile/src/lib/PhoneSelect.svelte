<script lang="ts">
  // "Bu telefona inenler": bilgisayardaki "Bu bilgisayara inenler" ile aynı. İşareti kaldırılan şey telefona
  // inmez ve güncellenmez; ekipte silinmiş sayılmaz. Telefonda yer az olduğu için istersen kaldırdıklarının
  // telefondaki kopyası da silinir (bu silme de ekibe gitmez).
  import { onMount } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, type SelectEntry } from "./api";
  import { m } from "./state.svelte";

  let { folderId, onclose }: { folderId: string; onclose: () => void } = $props();

  let dir = $state("");
  let entries = $state<SelectEntry[] | null>(null);
  // Kaydedilecek dışarıda bırakma listesi (klasörler "/" ile biter).
  let excl = $state<string[]>([]);
  let orig: string[] = [];
  let freeSpace = $state(true);
  let busy = $state(false);

  onMount(() => {
    api.localExclude(folderId).then((v) => ((excl = [...v]), (orig = [...v]))).catch(() => {});
    load();
    const onPop = (ev: Event) => {
      ev.preventDefault();
      if (dir) cd(dir.split("/").slice(0, -1).join("/"));
      else onclose();
    };
    window.addEventListener("rustsync-back", onPop);
    return () => window.removeEventListener("rustsync-back", onPop);
  });

  async function load() {
    entries = null;
    entries = await api.selectTree(folderId, dir).catch(() => []);
  }
  function cd(d: string) {
    dir = d;
    load();
  }
  const key = (e: SelectEntry) => (e.is_dir ? e.path + "/" : e.path);
  // Üst klasörü dışarıdaysa bu da dışarıda sayılır (kutusu pasif).
  const parentOut = $derived(excl.some((x) => x.endsWith("/") && (dir + "/").startsWith(x)));
  const isOut = (e: SelectEntry) => parentOut || excl.includes(key(e));
  function toggle(e: SelectEntry) {
    const k = key(e);
    excl = excl.includes(k) ? excl.filter((x) => x !== k) : [...excl.filter((x) => !x.startsWith(k)), k];
  }
  const changed = $derived(excl.length !== orig.length || excl.some((x) => !orig.includes(x)));
  const added = $derived(excl.filter((x) => !orig.includes(x)).length);

  async function save() {
    busy = true;
    try {
      await api.setLocalExclude(folderId, excl, freeSpace);
      m.notify(t("Kaydedildi. İşaretlediklerin telefona iniyor, kaldırdıkların inmiyor."));
      onclose();
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }
</script>

<div class="page" role="dialog" aria-modal="true">
  <div class="top">
    <button class="back" onclick={() => (dir ? cd(dir.split("/").slice(0, -1).join("/")) : onclose())} aria-label={t("Geri")}>‹</button>
    <div class="where">
      <span class="nm">{dir ? dir.split("/").pop() : t("Bu telefona inenler")}</span>
      <span class="sub">{t("İşaretini kaldırdığın şey bu telefona inmez")}</span>
    </div>
  </div>
  <div class="body">
    {#if entries === null}
      <p class="muted">{t("Yükleniyor…")}</p>
    {:else if !entries.length}
      <p class="muted">{t("Bu klasör boş.")}</p>
    {:else}
      <ul class="list">
        {#each entries as e (e.path)}
          <li>
            <input type="checkbox" checked={!isOut(e)} disabled={parentOut} onchange={() => toggle(e)} aria-label={e.name} />
            <button class="nmb" disabled={!e.is_dir} onclick={() => cd(e.path)}>
              <span class="nm">{e.is_dir ? "📁 " : ""}{e.name}</span>
              <span class="sub">{#if e.size !== null}{bytes(e.size)}{/if}{#if !e.on_disk && !e.is_dir} · {t("telefonda yok")}{/if}</span>
            </button>
            {#if e.is_dir}<span class="chev">›</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if changed}
    <div class="foot">
      {#if added}<label class="chk"><input type="checkbox" bind:checked={freeSpace} /> {t("Kaldırdıklarımın telefondaki kopyasını sil (ekipte kalır)")}</label>{/if}
      <button class="primary big" disabled={busy} onclick={save}>{t("Kaydet")}</button>
    </div>
  {/if}
</div>

<style>
  .page { position: fixed; inset: 0; z-index: 32; background: var(--ink); display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .top { display: flex; align-items: center; gap: 6px; padding: 10px 8px 10px 6px; border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .body { flex: 1; min-height: 0; overflow: auto; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12.5px; color: var(--muted); }
  .list { list-style: none; margin: 0; padding: 0; }
  .list li { display: flex; align-items: center; gap: 12px; padding: 0 12px 0 16px; min-height: 58px; }
  .list li + li { border-top: 1px solid var(--line); }
  .list input { width: 22px; height: 22px; accent-color: var(--accent); flex: none; }
  .nmb { all: unset; flex: 1; min-width: 0; display: flex; flex-direction: column; padding: 8px 0; }
  .chev { color: var(--faint); font-size: 20px; }
  .muted { padding: 16px; }
  .foot { display: flex; flex-direction: column; gap: 8px; padding: 12px; border-top: 1px solid var(--line); background: var(--ink-2); }
  .chk { display: flex; align-items: center; gap: 10px; font-size: 13.5px; }
  .chk input { width: 20px; height: 20px; accent-color: var(--accent); }
  .big { min-height: 50px; font-size: 15px; }
</style>
