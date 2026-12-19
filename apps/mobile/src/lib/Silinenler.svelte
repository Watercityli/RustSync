<script lang="ts">
  // Silinenler: klasörde silinmiş ve şu an olmayan dosyalar, tek dokunuşla geri gelir. Geri getirmek bir
  // sürüme dönmektir; hiçbir şeyi silmez, dosya silinmeden önceki hâliyle döner ve herkese gider.
  import { onMount } from "svelte";
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { dayLabel } from "../../../desktop/src/lib/api";
  import { api, bytes, type DeletedFile } from "./api";
  import { m } from "./state.svelte";

  let { folderId, onclose }: { folderId: string; onclose: () => void } = $props();

  let list = $state<DeletedFile[] | null>(null);
  let error = $state<string | null>(null);
  let filter = $state("");
  let busy = $state<string | null>(null);
  let confirmAll = $state(false);
  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });

  async function load() {
    error = null;
    try {
      list = await api.deleted(folderId);
    } catch (e) {
      error = String(e);
    }
  }
  onMount(() => {
    load();
    const back = (ev: Event) => {
      ev.preventDefault();
      onclose();
    };
    window.addEventListener("rustsync-back", back);
    return () => window.removeEventListener("rustsync-back", back);
  });
  const shown = $derived((list ?? []).filter((d) => !filter || d.path.toLocaleLowerCase("tr").includes(filter.toLocaleLowerCase("tr"))));

  async function bring(d: DeletedFile, quiet = false) {
    busy = d.path;
    try {
      await api.restore(folderId, d.commit, d.path);
      if (!quiet) m.notify(t("{name} geri geldi.", { name: d.path.split("/").pop()! }));
      list = (list ?? []).filter((x) => x.path !== d.path);
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      busy = null;
    }
  }
  async function bringAll() {
    if (!confirmAll) {
      confirmAll = true;
      return;
    }
    confirmAll = false;
    const items = shown.filter((d) => d.available);
    for (const d of items) await bring(d, true);
    m.notify(t("{n} dosya geri geldi.", { n: items.length }));
  }
</script>

<div class="page" role="dialog" aria-modal="true">
  <div class="top">
    <button class="back" onclick={onclose} aria-label={t("Geri")}>‹</button>
    <div class="where">
      <span class="nm">{t("Silinenler")}</span>
      <span class="sub">{t("Tek dokunuşla geri getir; silinmeden önceki hâli gelir")}</span>
    </div>
  </div>
  {#if (list?.length ?? 0) > 8}<input class="search" placeholder={t("Silinenlerde ara")} bind:value={filter} />{/if}
  <div class="body">
    {#if error}<p class="err">{error}</p>
    {:else if list === null}<p class="muted">{t("Yükleniyor…")}</p>
    {:else if !shown.length}<p class="muted">{filter ? t("Eşleşen dosya yok.") : t("Silinmiş dosya yok.")}</p>
    {:else}
      <ul class="list">
        {#each shown as d (d.path)}
          <li>
            <span class="txt">
              <span class="nm">{d.path.split("/").pop()}</span>
              <span class="sub">{d.path.includes("/") ? d.path.split("/").slice(0, -1).join("/") + " · " : ""}{t("{name} sildi", { name: d.by })} · {dayLabel(d.at)} {time(d.at)}{#if d.size !== null}&nbsp;· {bytes(d.size)}{/if}</span>
            </span>
            {#if d.available}
              <button class="mini" disabled={busy !== null} onclick={() => bring(d)}>{busy === d.path ? "…" : t("Geri getir")}</button>
            {:else}
              <span class="faint small">{t("içeriği yok")}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if shown.filter((d) => d.available).length > 1}
    <div class="foot">
      <button class:warn={confirmAll} disabled={busy !== null} onclick={bringAll}>{confirmAll ? t("Emin misin? {n} dosya geri gelecek", { n: shown.filter((d) => d.available).length }) : t("Hepsini geri getir")}</button>
    </div>
  {/if}
</div>

<style>
  .page { position: fixed; inset: 0; z-index: 32; background: var(--ink); display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .top { display: flex; align-items: center; gap: 6px; padding: 10px 8px 10px 6px; border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .search { margin: 10px 12px 0; height: 42px; font-size: 15px; }
  .body { flex: 1; min-height: 0; overflow: auto; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12.5px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .list { list-style: none; margin: 0; padding: 0; }
  .list li { display: flex; align-items: center; gap: 10px; padding: 8px 12px 8px 16px; min-height: 60px; }
  .list li + li { border-top: 1px solid var(--line); }
  .mini { min-height: 38px; padding: 0 12px; font-size: 13.5px; flex: none; }
  .muted, .err { padding: 16px; }
  .err { color: var(--bad); }
  .small { font-size: 12px; }
  .foot { padding: 10px 12px; border-top: 1px solid var(--line); background: var(--ink-2); }
  .foot button { width: 100%; min-height: 48px; font-size: 15px; }
  .warn { color: #fff; background: var(--warn, #fb923c); border-color: transparent; }
</style>
