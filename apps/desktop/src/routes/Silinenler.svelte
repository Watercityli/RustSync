<script lang="ts">
  // Silinenler: klasörde silinmiş ve şu an olmayan dosyalar tek ekranda. "Geri getir" dosyayı silinmeden
  // önceki hâliyle geri koyar (bir sürüme dönmek gibi; hiçbir şey silinmez, sonuç ekibe gider).
  import { api, bytes, dayLabel, stateKey, type DeletedFile } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { t, i18n } from "../lib/i18n.svelte";

  const folderId = $derived(app.selected);
  let list = $state<DeletedFile[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let filter = $state("");
  let picked = $state<Record<string, boolean>>({});
  let busy = $state(false);

  async function load() {
    if (!folderId) return;
    loading = true;
    error = null;
    try {
      list = await api.deleted(folderId);
    } catch (e) {
      error = String(e);
      list = [];
    } finally {
      loading = false;
    }
  }
  const key = $derived(stateKey(app.states[folderId ?? ""]));
  $effect(() => {
    folderId;
    void key;
    load();
  });

  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const shown = $derived(list.filter((d) => !filter || d.path.toLocaleLowerCase("tr").includes(filter.toLocaleLowerCase("tr"))));
  const chosen = $derived(shown.filter((d) => picked[d.path] && d.available));
  const groups = $derived.by(() => {
    const out: { day: string; items: DeletedFile[] }[] = [];
    for (const d of shown) {
      const day = dayLabel(d.at);
      if (out.at(-1)?.day !== day) out.push({ day, items: [] });
      out.at(-1)!.items.push(d);
    }
    return out;
  });

  async function bring(items: DeletedFile[]) {
    if (!folderId || !items.length) return;
    busy = true;
    let ok = 0;
    try {
      for (const d of items) {
        await api.restore(folderId, d.commit, d.path);
        ok++;
      }
      app.notify(items.length === 1 ? t("{name} geri geldi.", { name: items[0].path.split("/").pop()! }) : t("{n} dosya geri geldi.", { n: ok }), "ok");
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = false;
      picked = {};
      await load();
    }
  }
</script>

<div class="wrap">
  <div class="bar">
    <input class="search" placeholder={t("Silinenlerde ara")} bind:value={filter} />
    {#if chosen.length}
      <button class="primary" disabled={busy} onclick={() => bring(chosen)}>{t("Seçilenleri geri getir ({n})", { n: chosen.length })}</button>
    {/if}
  </div>
  {#if error}
    <p class="bad">{error}</p>
  {:else if loading && !list.length}
    <p class="muted">{t("Yükleniyor…")}</p>
  {:else if !shown.length}
    <div class="empty">
      <p>{filter ? t("Eşleşen dosya yok.") : t("Silinmiş dosya yok.")}</p>
      <p class="faint small">{t("Bu klasörde silinen her dosya burada görünür; tek tıkla silinmeden önceki hâliyle geri gelir.")}</p>
    </div>
  {:else}
    {#each groups as g (g.day)}
      <div class="day">{g.day}</div>
      <ul>
        {#each g.items as d (d.path)}
          <li>
            <input type="checkbox" disabled={!d.available} bind:checked={picked[d.path]} aria-label={d.path} />
            <div class="txt">
              <div class="nm">{d.path.split("/").pop()}</div>
              <div class="faint small">{d.path.includes("/") ? d.path.split("/").slice(0, -1).join("/") + " · " : ""}{t("{name} sildi", { name: d.by })} · {time(d.at)}{#if d.size !== null}&nbsp;· {bytes(d.size)}{/if}</div>
            </div>
            {#if d.available}
              <button disabled={busy} onclick={() => bring([d])}>{t("Geri getir")}</button>
            {:else}
              <span class="faint small" title={t("Saklama sınırı yüzünden içeriği silinmiş; geri getirilemez.")}>{t("içeriği yok")}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/each}
  {/if}
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 10px; max-width: 900px; }
  .bar { display: flex; gap: 10px; align-items: center; }
  .search { flex: 1; max-width: 360px; }
  .day { font-size: 13px; color: var(--muted); font-weight: 550; margin-top: 8px; }
  ul { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 12px; background: var(--ink-2); overflow: hidden; }
  li { display: flex; align-items: center; gap: 12px; padding: 8px 14px; }
  li + li { border-top: 1px solid var(--line); }
  li input { width: 16px; height: 16px; accent-color: var(--accent); }
  .txt { flex: 1; min-width: 0; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; }
  .empty { padding: 30px 0; text-align: center; }
  .bad { color: var(--bad); }
</style>
