<script lang="ts">
  import { api, bytes, type SelectEntry } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  let dir = $state("");
  let entries = $state<SelectEntry[]>([]);
  let local = $state<string[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const crumbs = $derived(dir ? dir.split("/") : []);
  const key = (e: SelectEntry) => (e.is_dir ? `${e.path}/` : e.path);
  // Klasörün içinden bir şey dışarıda bırakılmışsa kutu yarı dolu görünür.
  const partial = (e: SelectEntry) => e.is_dir && !e.excluded && local.some((p) => p.startsWith(`${e.path}/`));
  const off = $derived(entries.filter((e) => e.excluded).length);

  async function load() {
    if (!folder) return;
    loading = true;
    error = null;
    try {
      [entries, local] = await Promise.all([api.selectiveTree(folder.id, dir), api.getLocalExclude(folder.id)]);
    } catch (e) {
      error = String(e);
      entries = [];
    } finally {
      loading = false;
    }
  }
  $effect(() => {
    void folder?.id;
    void dir;
    load();
  });
  $effect(() => {
    void folder?.id;
    dir = "";
  });

  async function save(next: string[], msg: string) {
    if (!folder) return;
    busy = true;
    try {
      await api.setLocalExclude(folder.id, next);
      app.notify(msg, "ok");
      await load();
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }

  function toggle(e: SelectEntry) {
    if (e.inherited) return;
    if (e.excluded) {
      save(local.filter((p) => p !== key(e)), t("{name} yeniden bu bilgisayara inecek.", { name: e.name }));
    } else {
      // Klasör kapatılınca içindeki ayrı seçimler gereksizleşir.
      const rest = e.is_dir ? local.filter((p) => !p.startsWith(`${e.path}/`)) : local;
      save([...rest, key(e)], t("{name} artık bu bilgisayarda güncellenmeyecek. Buradaki kopyası yerinde kalır.", { name: e.name }));
    }
  }
</script>

{#snippet check(on: boolean, mixed: boolean, label: string, onclick: () => void, disabled = false, title = "")}
  <button type="button" class="cb" class:on class:mixed role="checkbox" aria-checked={mixed ? "mixed" : on} aria-label={label} {title} {disabled} {onclick}>
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
      {#if mixed}<path d="M2.5 5h5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
      {:else}<path d="m2.2 5.2 1.9 1.9 3.8-4.1" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />{/if}
    </svg>
  </button>
{/snippet}

{#if folder}
  <div class="swrap">
    <p class="intro">
      {t("Bu bilgisayara hangi alt klasörlerin ve dosyaların ineceğini seç. Seçim sadece bu bilgisayar için geçerlidir; ekipte kimsenin dosyası silinmez.")}
      {t("İşaretini kaldırdığın şeyler burada kalır ama artık güncellenmez.")}
    </p>
    <section class="panel">
      <header class="bhead">
        <nav class="crumbs" aria-label={t("Konum")}>
          <button class="crumb root" class:cur={!dir} onclick={() => (dir = "")} title={folder.path}>
            <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25c0-.55.45-1 1-1h3.3l1.5 1.5h5.7c.55 0 1 .45 1 1v6.5c0 .55-.45 1-1 1H2.75c-.55 0-1-.45-1-1z" fill="currentColor" fill-opacity=".14" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
            <span>{folder.name}</span>
          </button>
          {#each crumbs as c, i}
            <svg class="sep" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m4.5 2.5 3.5 3.5-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" /></svg>
            <button class="crumb" class:cur={i === crumbs.length - 1} onclick={() => (dir = crumbs.slice(0, i + 1).join("/"))}>{c}</button>
          {/each}
        </nav>
        {#if local.length}
          <span class="sum">{t("{n} öğe bu bilgisayara inmiyor", { n: local.length })}</span>
        {/if}
      </header>

      <div class="cols">
        <span></span>
        <span>{t("Ad")}</span>
        <span class="c-size">{t("Boyut")}</span>
        <span class="c-stat">{t("Bu bilgisayarda")}</span>
      </div>

      {#if error}
        <div class="empty err"><span>{error}</span></div>
      {:else if loading && !entries.length}
        <div class="empty"><span class="spin" aria-hidden="true"></span><span>{t("Yükleniyor…")}</span></div>
      {:else}
        <ul class="rows" class:dim={loading}>
          {#if dir}
            <li class="row up">
              <span></span>
              <button class="name" onclick={() => (dir = crumbs.slice(0, -1).join("/"))}>
                <span class="ico up-ico"><svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M7 4 3 8l4 4M3.5 8H13" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
                <span class="nm">{t("Üst klasör")}</span>
              </button>
            </li>
          {/if}
          {#each entries as e (e.path)}
            <li class="row" class:off={e.excluded}>
              {@render check(!e.excluded, partial(e), t("{name} bu bilgisayara insin", { name: e.name }), () => toggle(e), busy || e.inherited, e.inherited ? t("Üst klasörü bu bilgisayara inmiyor") : "")}
              {#if e.is_dir}
                <button class="name" onclick={() => (dir = e.path)} title={t("Aç")}>
                  <span class="ico folder"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25c0-.55.45-1 1-1h3.3l1.5 1.5h5.7c.55 0 1 .45 1 1v6.5c0 .55-.45 1-1 1H2.75c-.55 0-1-.45-1-1z" fill="currentColor" fill-opacity=".18" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg></span>
                  <span class="nm">{e.name}</span>
                  <svg class="go" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m4.5 2.5 3.5 3.5-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" /></svg>
                </button>
              {:else}
                <span class="name file">
                  <span class="ico doc"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4.25 1.75h4.6l3.4 3.4v8.1c0 .55-.45 1-1 1h-7c-.55 0-1-.45-1-1V2.75c0-.55.45-1 1-1z" fill="currentColor" fill-opacity=".08" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /><path d="M8.75 1.9v3.35h3.35" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg></span>
                  <span class="nm">{e.name}</span>
                </span>
              {/if}
              <span class="size num">{e.size !== null ? bytes(e.size) : "—"}</span>
              <span class="st" class:in={!e.excluded}>
                {#if partial(e)}{t("Kısmen iniyor")}
                {:else if !e.excluded}{t("İniyor")}
                {:else if e.inherited}{t("Üst klasörle birlikte kapalı")}
                {:else if e.on_disk}{t("Eski kopya burada")}
                {:else}{t("İnmiyor")}{/if}
              </span>
            </li>
          {:else}
            <li class="empty"><span>{t("Ekipte bu klasörde henüz dosya yok.")}</span></li>
          {/each}
        </ul>
        {#if off && !dir}<p class="foot">{t("Yeni eklenen klasörler ve dosyalar varsayılan olarak iner.")}</p>{/if}
      {/if}
    </section>
  </div>
{/if}

<style>
  .swrap { display: grid; gap: 14px; container-type: inline-size; }
  .intro { margin: 0; color: var(--muted); font-size: 13px; line-height: 1.55; max-width: 72ch; }
  .panel { background: linear-gradient(180deg, rgba(22, 27, 40, 0.75), rgba(16, 20, 30, 0.75)); border: 1px solid var(--line); border-radius: var(--r-lg); overflow: hidden; }
  .bhead { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 12px; border-bottom: 1px solid var(--line); }
  .sum { font-size: 12px; color: var(--muted); white-space: nowrap; }
  .crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; min-width: 0; }
  .crumb { display: inline-flex; align-items: center; gap: 7px; border: 1px solid transparent; background: transparent; padding: 3px 8px; color: var(--muted); border-radius: 7px; font-size: 13px; }
  .crumb:hover { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .crumb.cur { color: var(--text); font-weight: 600; }
  .crumb.root svg { color: var(--accent-hi); }
  .sep { color: var(--faint); }
  .cb { width: 16px; height: 16px; padding: 0; flex: none; display: grid; place-items: center; border-radius: 5px; border: 1.5px solid rgba(255, 255, 255, 0.22); background: rgba(0, 0, 0, 0.2); color: transparent; transition: background 130ms, border-color 130ms, color 130ms; }
  .cb:hover:not(:disabled) { border-color: rgba(169, 193, 255, 0.65); background: rgba(91, 140, 255, 0.08); }
  .cb.on, .cb.mixed { background: var(--accent); border-color: var(--accent); color: #fff; }
  .cb:disabled { opacity: 0.45; cursor: not-allowed; }
  .cols, .row { display: grid; grid-template-columns: 16px minmax(0, 1fr) 76px 190px; gap: 14px; align-items: center; }
  .cols { padding: 8px 16px; font-size: 12px; font-weight: 600; color: var(--faint); border-bottom: 1px solid var(--line); }
  .c-size, .size { text-align: right; }
  .rows { list-style: none; margin: 0; padding: 6px; max-height: 58vh; overflow: auto; transition: opacity 150ms; }
  .rows.dim { opacity: 0.6; }
  .row { padding: 6px 10px; border-radius: 9px; min-height: 40px; }
  .row:hover { background: rgba(255, 255, 255, 0.03); }
  .row.up { grid-template-columns: 16px minmax(0, 1fr); }
  .row.off .nm, .row.off .ico { opacity: 0.55; }
  .name { all: unset; box-sizing: border-box; display: flex; align-items: center; gap: 10px; min-width: 0; cursor: pointer; color: var(--text); border-radius: 6px; }
  .name:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .name.file { cursor: default; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .go { color: var(--faint); margin-left: auto; }
  .ico { width: 28px; height: 28px; flex: none; display: grid; place-items: center; border-radius: 8px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.03); }
  .ico.folder { color: var(--accent-hi); background: rgba(91, 140, 255, 0.1); border-color: rgba(91, 140, 255, 0.22); }
  .ico.doc { color: var(--muted); }
  .ico.up-ico { color: var(--muted); border-style: dashed; }
  .size { color: var(--muted); font-size: 12.5px; }
  .st { font-size: 12.5px; color: var(--faint); }
  .st.in { color: var(--accent-hi); }
  .empty { display: flex; align-items: center; justify-content: center; gap: 10px; padding: 36px 12px; color: var(--muted); font-size: 13px; }
  .empty.err { color: var(--danger, #ff7b7b); }
  .foot { margin: 0; padding: 10px 16px; border-top: 1px solid var(--line); font-size: 12px; color: var(--faint); }
  .spin { width: 14px; height: 14px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.15); border-top-color: var(--accent-hi); animation: sp 0.8s linear infinite; }
  @keyframes sp { to { transform: rotate(360deg); } }
  @container (max-width: 560px) { .cols, .row { grid-template-columns: 16px minmax(0, 1fr) 120px; } .c-size, .size { display: none; } }
</style>
