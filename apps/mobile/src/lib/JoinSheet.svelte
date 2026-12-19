<script lang="ts">
  // Ekip klasörünü telefona indirme (bilgisayardaki "Katıl" gibi). Telefonda yer az olabilir: önce üst düzeydeki
  // klasör ve dosyalar listelenir, istemediklerinin işaretini kaldırırsın, onlar telefona hiç inmez.
  import { onMount } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, type RemoteEntry, type TeamFolder } from "./api";
  import { m } from "./state.svelte";

  let { folder, onclose, onjoined }: { folder: TeamFolder; onclose: () => void; onjoined: (id: string) => void } = $props();

  let entries = $state<RemoteEntry[] | null>(null);
  let listErr = $state(false);
  let off = $state<Record<string, boolean>>({});
  let free = $state<number | null>(null);
  let busy = $state(false);

  onMount(() => {
    api.list(folder.id, "").then((v) => (entries = v)).catch(() => (listErr = true));
    api.storage().then(([, f]) => (free = f)).catch(() => {});
    const back = (ev: Event) => {
      ev.preventDefault();
      onclose();
    };
    window.addEventListener("rustsync-back", back);
    return () => window.removeEventListener("rustsync-back", back);
  });

  const picked = $derived((entries ?? []).filter((e) => !off[e.path]));
  // Klasörlerin boyutunu uzaktan bilmiyoruz; sadece seçili dosyaların toplamı.
  const fileBytes = $derived(picked.filter((e) => !e.is_dir).reduce((a, e) => a + e.size, 0));
  const dirCount = $derived(picked.filter((e) => e.is_dir).length);

  async function join() {
    busy = true;
    try {
      const exclude = (entries ?? []).filter((e) => off[e.path]).map((e) => (e.is_dir ? e.path + "/" : e.path));
      await api.joinFolder(folder.id, exclude);
      await m.loadFolders();
      await m.refresh();
      m.notify(t("{name} telefona iniyor. Uygulama açıkken senkron sürer.", { name: folder.name }));
      onjoined(folder.id);
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }
</script>

<div class="backdrop" role="presentation" onclick={onclose}>
  <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <span class="grip" aria-hidden="true"></span>
    <h2>{t("Telefona indir: {name}", { name: folder.name })}</h2>
    <p class="muted">{t("Seçtiklerin telefona iner ve bilgisayardaki gibi senkronlanır: telefonda eklediğin, değiştirdiğin ya da sildiğin dosya herkese gider. İşaretini kaldırdıkların telefona hiç inmez.")}</p>

    {#if entries === null && !listErr}
      <p class="muted">{t("Yükleniyor…")}</p>
    {:else if listErr}
      <p class="faint">{t("Klasörü tutan bilgisayar şu an kapalı; içeriği göremiyorum. Yine de katılabilirsin, bilgisayar açılınca tamamı iner.")}</p>
    {:else if entries}
      <ul class="list">
        {#each entries as e (e.path)}
          <li>
            <label class="row">
              <input type="checkbox" checked={!off[e.path]} onchange={(ev) => (off[e.path] = !(ev.currentTarget as HTMLInputElement).checked)} />
              <span class="nm">{e.is_dir ? "📁 " : ""}{e.name}</span>
              {#if !e.is_dir}<span class="faint small">{bytes(e.size)}</span>{/if}
            </label>
          </li>
        {/each}
        {#if !entries.length}<li class="row faint">{t("Bu klasör boş.")}</li>{/if}
      </ul>
      <p class="faint small">
        {dirCount ? t("{n} klasör ve {size} dosya seçili", { n: dirCount, size: bytes(fileBytes) }) : t("{size} dosya seçili", { size: bytes(fileBytes) })}{#if free !== null} · {t("Telefonda {size} boş", { size: bytes(free) })}{/if}
      </p>
    {/if}

    <div class="btns">
      <button onclick={onclose}>{t("Vazgeç")}</button>
      <button class="primary" disabled={busy || (!!entries && entries.length > 0 && !picked.length)} onclick={join}>{busy ? t("Hazırlanıyor…") : t("Telefona indir")}</button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 30; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 12px; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; max-height: 90vh; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); }
  h2 { margin: 0; font-size: 19px; }
  p { margin: 0; font-size: 13.5px; line-height: 1.5; }
  .list { list-style: none; margin: 0; padding: 0; overflow: auto; flex: 1; min-height: 0; border: 1px solid var(--line); border-radius: 12px; background: var(--ink); }
  .list li + li { border-top: 1px solid var(--line); }
  .row { display: flex; align-items: center; gap: 12px; padding: 0 14px; min-height: 50px; }
  .row input { width: 20px; height: 20px; accent-color: var(--accent); flex: none; }
  .nm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .small { font-size: 12.5px; }
  .btns { display: flex; gap: 10px; }
  .btns button { flex: 1; min-height: 50px; font-size: 15px; }
</style>
