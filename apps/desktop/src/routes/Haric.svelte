<script lang="ts">
  import { api, bytes, type BrowseEntry } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { fly, slide } from "svelte/transition";
  import { t } from "../lib/i18n.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  let dir = $state("");
  let entries = $state<BrowseEntry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let picked = $state<Record<string, boolean>>({});
  let filter = $state<"all" | "ignored" | "synced">("all");
  let rulesText = $state("");
  let pickedRules = $state<Record<string, boolean>>({});
  let newRule = $state("");
  let busy = $state(false);

  const rules = $derived(rulesText.split(/\r?\n/).map((l) => l.trim()).filter((l) => l && !l.startsWith("#")));
  const shown = $derived(entries.filter((e) => (filter === "all" ? true : filter === "ignored" ? e.ignored : !e.ignored)));
  // Binlerce öğeli klasörde hepsi birden çizilmesin (pencere donmasın): parça parça.
  const STEP = 300;
  let limit = $state(STEP);
  $effect(() => {
    void dir;
    void filter;
    limit = STEP;
  });
  const sel = $derived(shown.filter((e) => picked[e.path]));
  const crumbs = $derived(dir ? dir.split("/") : []);
  const allPicked = $derived(shown.length > 0 && shown.every((e) => picked[e.path]));
  const selRules = $derived(rules.filter((r) => pickedRules[r]));
  const somePicked = $derived(sel.length > 0 && !allPicked);
  const selIgnored = $derived(sel.filter((e) => e.ignored));
  const selSynced = $derived(sel.filter((e) => !e.ignored));
  const counts = $derived({ all: entries.length, ignored: entries.filter((e) => e.ignored).length, synced: entries.filter((e) => !e.ignored).length });
  const filters = [
    { id: "all", label: "Tümü" },
    { id: "ignored", label: "Hariç tutulanlar" },
    { id: "synced", label: "Senkronlananlar" },
  ] as const;
  const defaults = ["node_modules/", "target/", "build/", "dist/", ".git/", ".vs/", ".idea/", "__pycache__/", "*.pyc", ".venv/", "venv/", ".pytest_cache/", ".mypy_cache/", ".ruff_cache/", ".next/", ".turbo/", "*.tmp", "desktop.ini", "Thumbs.db", "~$*"];
  let showDefaults = $state(false);
  const togglePick = (path: string) => (picked = { ...picked, [path]: !picked[path] });
  const extOf = (n: string) => {
    const i = n.lastIndexOf(".");
    return i > 0 ? n.slice(i + 1).slice(0, 4).toUpperCase() : "";
  };

  async function load() {
    if (!folder) return;
    loading = true;
    error = null;
    try {
      entries = await api.browse(folder.id, dir);
      rulesText = await api.getIgnore(folder.id);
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
    picked = {};
    load();
  });
  $effect(() => {
    void folder?.id;
    dir = "";
  });

  function go(path: string) {
    dir = path;
  }
  function toggleAll() {
    const v = !allPicked;
    const next: Record<string, boolean> = {};
    if (v) for (const e of shown) next[e.path] = true;
    picked = next;
  }
  const ruleFor = (e: BrowseEntry) => `/${e.path}${e.is_dir ? "/" : ""}`;

  async function save(text: string) {
    await api.setIgnore(folder!.id, text.replace(/\n*$/, "\n"));
    rulesText = text;
    // İzleyicinin kuralları yeniden okuması için kısa bir an.
    await new Promise((r) => setTimeout(r, 250));
    await load();
  }

  async function exclude(list: BrowseEntry[]) {
    if (!folder || !list.length) return;
    busy = true;
    try {
      await app.addIgnoreRules(folder.id, list.map(ruleFor), true);
      await new Promise((r) => setTimeout(r, 250));
      await load();
      app.notify(list.length === 1 ? t("{name} artık senkronlanmayacak. Diğer üyelerdeki kopyası silinmez.", { name: list[0].name }) : t("{n} öğe hariç tutuldu. Diğer üyelerdeki kopyaları silinmez.", { n: list.length }), "ok");
    } finally {
      busy = false;
    }
  }

  async function include(list: BrowseEntry[]) {
    if (!folder || !list.length) return;
    busy = true;
    try {
      const lines = rulesText.split(/\r?\n/);
      const exact = (e: BrowseEntry) => {
        const p = e.path;
        return new Set([`/${p}`, p, `/${p}/`, `${p}/`]);
      };
      // 1) Doğrudan bu öğeyi hariç tutan satırları sil. 2) Başka bir kurala takılıyorsa ters kural ekle.
      const drop = new Set<string>();
      for (const e of list) for (const l of lines) if (exact(e).has(l.trim())) drop.add(l.trim());
      const kept = lines.filter((l) => !drop.has(l.trim()));
      while (kept.length && !kept[kept.length - 1].trim()) kept.pop();
      for (const e of list) {
        if (e.rule && !exact(e).has(e.rule)) {
          const neg = `!${ruleFor(e)}`;
          if (!kept.some((l) => l.trim() === neg)) kept.push(neg);
        }
      }
      await save(kept.join("\n"));
      const still = entries.filter((x) => list.some((e) => e.path === x.path) && x.ignored);
      if (still.length) {
        app.notify(t("{names} dahil edilemedi: üst klasörü hariç tutuluyor. Önce üst klasörü dahil et.", { names: still.map((x) => x.name).join(", ") }), "warn");
      } else {
        app.notify(list.length === 1 ? t("{name} yeniden senkronlanacak.", { name: list[0].name }) : t("{n} öğe yeniden senkronlanacak.", { n: list.length }), "ok");
      }
      picked = {};
    } finally {
      busy = false;
    }
  }

  async function removeRules(list: string[] = selRules) {
    if (!list.length) return;
    busy = true;
    try {
      const drop = new Set(list);
      await save(rulesText.split(/\r?\n/).filter((l) => !drop.has(l.trim())).join("\n"));
      pickedRules = {};
      app.notify(t("{n} kural kaldırıldı; eşleşen dosyalar yeniden senkronlanacak.", { n: drop.size }), "ok");
    } finally {
      busy = false;
    }
  }

  async function addRule() {
    const r = newRule.trim();
    if (!r || !folder) return;
    busy = true;
    try {
      await app.addIgnoreRules(folder.id, [r], true);
      newRule = "";
      rulesText = await api.getIgnore(folder.id);
      await load();
    } finally {
      busy = false;
    }
  }
</script>

{#snippet check(on: boolean, mixed: boolean, label: string, onclick: () => void, disabled = false)}
  <button type="button" class="cb" class:on class:mixed role="checkbox" aria-checked={mixed ? "mixed" : on} aria-label={label} {disabled} {onclick}>
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
      {#if mixed}<path d="M2.5 5h5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
      {:else}<path d="m2.2 5.2 1.9 1.9 3.8-4.1" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />{/if}
    </svg>
  </button>
{/snippet}

{#if folder}
  <div class="hwrap"><div class="haric">
    <section class="browser panel">
      <header class="bhead">
        <nav class="crumbs" aria-label={t("Konum")}>
          <button class="crumb root" class:cur={!dir} onclick={() => go("")} title={folder.path}>
            <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25c0-.55.45-1 1-1h3.3l1.5 1.5h5.7c.55 0 1 .45 1 1v6.5c0 .55-.45 1-1 1H2.75c-.55 0-1-.45-1-1z" fill="currentColor" fill-opacity=".14" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
            <span>{folder.name}</span>
          </button>
          {#each crumbs as c, i}
            <svg class="sep" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m4.5 2.5 3.5 3.5-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" /></svg>
            <button class="crumb" class:cur={i === crumbs.length - 1} onclick={() => go(crumbs.slice(0, i + 1).join("/"))}>{c}</button>
          {/each}
        </nav>
        <div class="seg" role="radiogroup" aria-label={t("Göster")}>
          {#each filters as f}
            <button role="radio" aria-checked={filter === f.id} class:on={filter === f.id} onclick={() => (filter = f.id)}>
              {t(f.label)}<span class="cnt num">{counts[f.id]}</span>
            </button>
          {/each}
        </div>
      </header>

      <div class="cols">
        {@render check(allPicked, somePicked, t("Tümünü seç"), toggleAll, !shown.length)}
        <span>{t("Ad")}</span>
        <span class="c-size">{t("Boyut")}</span>
        <span class="c-stat">{t("Durum")}</span>
      </div>

      {#if error}
        <div class="empty err">
          <svg width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.2" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M8 4.8v3.6M8 10.9v.1" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
          <span>{error}</span>
        </div>
      {:else if loading && !entries.length}
        <div class="empty"><span class="spin" aria-hidden="true"></span><span>{t("Yükleniyor…")}</span></div>
      {:else}
        <ul class="rows" class:dim={loading}>
          {#if dir}
            <li class="row up">
              <span></span>
              <button class="name" onclick={() => go(crumbs.slice(0, -1).join("/"))}>
                <span class="ico up-ico"><svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M7 4 3 8l4 4M3.5 8H13" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
                <span class="nm">{t("Üst klasör")}</span>
              </button>
            </li>
          {/if}
          {#each shown.slice(0, limit) as e (e.path)}
            <li class="row" class:off={e.ignored} class:on={picked[e.path]}>
              {@render check(!!picked[e.path], false, t("{name} seç", { name: e.name }), () => togglePick(e.path))}
              {#if e.is_dir}
                <button class="name dir" onclick={() => go(e.path)} title={t("Aç")}>
                  <span class="ico folder"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25c0-.55.45-1 1-1h3.3l1.5 1.5h5.7c.55 0 1 .45 1 1v6.5c0 .55-.45 1-1 1H2.75c-.55 0-1-.45-1-1z" fill="currentColor" fill-opacity=".18" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg></span>
                  <span class="nm">{e.name}</span>
                  {#if e.ignored && e.rule}<code class="rule" class:def={e.default_rule} title={e.default_rule ? t("Varsayılan kural") : t("Senin kuralın")}>{e.rule}</code>{/if}
                  <svg class="go" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m4.5 2.5 3.5 3.5-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" /></svg>
                </button>
              {:else}
                <span class="name file">
                  <span class="ico doc">
                    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4.25 1.75h4.6l3.4 3.4v8.1c0 .55-.45 1-1 1h-7c-.55 0-1-.45-1-1V2.75c0-.55.45-1 1-1z" fill="currentColor" fill-opacity=".08" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /><path d="M8.75 1.9v3.35h3.35" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
                  </span>
                  <span class="nm">{e.name}</span>
                  {#if extOf(e.name)}<span class="ext">{extOf(e.name)}</span>{/if}
                  {#if e.ignored && e.rule}<code class="rule" class:def={e.default_rule} title={e.default_rule ? t("Varsayılan kural") : t("Senin kuralın")}>{e.rule}</code>{/if}
                </span>
              {/if}
              <span class="size num">{e.size !== null ? bytes(e.size) : "—"}</span>
              <button
                class="stat"
                class:synced={!e.ignored}
                role="switch"
                aria-checked={!e.ignored}
                disabled={busy}
                onclick={() => (e.ignored ? include([e]) : exclude([e]))}
                title={e.ignored ? t("{kind}: {rule}. Tıkla: dahil et", { kind: e.default_rule ? t("Varsayılan kural") : t("Senin kuralın"), rule: e.rule ?? "" }) : t("Tıkla: hariç tut")}
              >
                <span class="track" aria-hidden="true"><span class="hk"></span></span>
                <span class="lbl">{e.ignored ? t("Hariç") : t("Senkronlanıyor")}</span>
              </button>
            </li>
          {:else}
            <li class="empty">
              <svg width="22" height="22" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25c0-.55.45-1 1-1h3.3l1.5 1.5h5.7c.55 0 1 .45 1 1v6.5c0 .55-.45 1-1 1H2.75c-.55 0-1-.45-1-1z" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linejoin="round" /></svg>
              <span>{filter === "ignored" ? t("Bu klasörde hariç tutulan bir şey yok.") : filter === "synced" ? t("Burada senkronlanan dosya yok.") : t("Bu klasör boş.")}</span>
            </li>
          {/each}
          {#if shown.length > limit}
            <li class="more-row"><button class="more-btn" onclick={() => (limit += STEP * 3)}>{t("{n} dosya daha göster", { n: String(shown.length - limit) })}</button></li>
          {/if}
        </ul>
      {/if}

      {#if sel.length}
        <div class="bulk" transition:fly={{ y: 10, duration: 160 }} role="toolbar" aria-label={t("Seçili öğeler")}>
          <span class="bcount"><span class="num">{sel.length}</span> {t("seçili")}</span>
          <span class="bdiv" aria-hidden="true"></span>
          <button class="bbtn ex" disabled={busy || !selSynced.length} onclick={() => exclude(selSynced)}>
            <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="m4.2 11.8 7.6-7.6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
            {t("Hariç tut")}{#if selSynced.length}<span class="bn num">{selSynced.length}</span>{/if}
          </button>
          <button class="bbtn in" disabled={busy || !selIgnored.length} onclick={() => include(selIgnored)}>
            <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 8.4 3 3 6-6.6" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
            {t("Dahil et")}{#if selIgnored.length}<span class="bn num">{selIgnored.length}</span>{/if}
          </button>
          <span class="grow"></span>
          <button class="bclear" onclick={() => (picked = {})}>{t("Seçimi temizle")}</button>
        </div>
      {/if}
    </section>

    <aside class="rules panel">
      <div class="rhead">
        <h3>{t("Kurallar")}</h3>
        {#if rules.length}<span class="rcount num">{rules.length}</span>{/if}
      </div>
      <p class="rdesc">{t("Ekipteki herkes için geçerlidir")} (<code>.rustsyncignore</code>). {t("Hariç tutmak hiçbir yerde dosya silmez.")}</p>
      <form class="add" onsubmit={(ev) => { ev.preventDefault(); addRule(); }}>
        <svg width="13" height="13" viewBox="0 0 14 14" aria-hidden="true"><path d="M7 2.5v9M2.5 7h9" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
        <input bind:value={newRule} placeholder={t("ör. *.log, /cikti/")} aria-label={t("Yeni kural")} spellcheck="false" autocomplete="off" />
        <button disabled={!newRule.trim() || busy}>{t("Ekle")}</button>
      </form>
      {#if rules.length}
        <ul class="chips">
          {#each rules as r (r)}
            <li class="chip" class:neg={r.startsWith("!")} class:on={pickedRules[r]}>
              <button class="ctext" onclick={() => (pickedRules = { ...pickedRules, [r]: !pickedRules[r] })} aria-pressed={!!pickedRules[r]} title={r.startsWith("!") ? t("Ters kural: yeniden dahil eder. Tıkla: seç") : t("Tıkla: seç")}><code>{r}</code></button>
              <button class="cx" disabled={busy} onclick={() => removeRules([r])} aria-label={t("{r} kuralını kaldır", { r })} title={t("Kaldır")}>
                <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="m2.5 2.5 5 5M7.5 2.5l-5 5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
              </button>
            </li>
          {/each}
        </ul>
        {#if selRules.length}
          <button class="rremove" transition:slide={{ duration: 140 }} disabled={busy} onclick={() => removeRules()}>{t("Seçilen kuralları kaldır")} <span class="num">({selRules.length})</span></button>
        {/if}
        <p class="hint">{#each t("{mark} ile başlayan kural, başka bir kurala takılan öğeyi yeniden dahil eder.").split("{mark}") as part, i (i)}{#if i}<code class="negc">!</code>{/if}{part}{/each}</p>
      {:else}
        <div class="rempty">{t("Henüz kural yok.")} {t("Soldan dosya ya da klasör seçip «Hariç tut» düğmesine bas.")}</div>
      {/if}
      <div class="defs">
        <button class="dtoggle" aria-expanded={showDefaults} onclick={() => (showDefaults = !showDefaults)}>
          <svg class:open={showDefaults} width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m4.5 2.5 3.5 3.5-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" /></svg>
          {t("Varsayılan kurallar")}
          <span class="rcount num">{defaults.length}</span>
        </button>
        {#if showDefaults}
          <div transition:slide={{ duration: 160 }}>
            <ul class="chips def">
              {#each defaults as d}<li class="chip def"><code>{d}</code></li>{/each}
            </ul>
            <p class="hint">{t("Bunlar da soldan «Dahil et» ile açılabilir.")}</p>
          </div>
        {/if}
      </div>
    </aside>
  </div></div>
{/if}

<style>
  .hwrap { container-type: inline-size; }
  .haric { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; align-items: start; }
  @container (min-width: 900px) { .haric { grid-template-columns: minmax(0, 1fr) 290px; } .rules { position: sticky; top: 0; } }
  .panel { background: linear-gradient(180deg, rgba(22, 27, 40, 0.75), rgba(16, 20, 30, 0.75)); border: 1px solid var(--line); border-radius: var(--r-lg); box-shadow: 0 1px 0 rgba(255, 255, 255, 0.03) inset, 0 20px 40px -30px rgba(0, 0, 0, 0.9); }
  .browser { position: relative; padding: 0; container-type: inline-size; }

  /* Üst çubuk */
  .bhead { display: flex; gap: 12px; align-items: center; justify-content: space-between; flex-wrap: wrap; padding: 12px 14px; border-bottom: 1px solid var(--line); }
  .crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; min-width: 0; }
  .crumb { display: inline-flex; align-items: center; gap: 7px; border: 1px solid transparent; background: transparent; padding: 3px 8px; color: var(--muted); border-radius: 7px; font-size: 13px; }
  .crumb:hover:not(:disabled) { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .crumb.cur { color: var(--text); font-weight: 600; }
  .crumb.root svg { color: var(--accent-hi); }
  .crumb.root.cur { background: rgba(255, 255, 255, 0.04); border-color: var(--line); }
  .sep { color: var(--faint); flex: none; }

  .seg { display: inline-flex; padding: 3px; gap: 2px; border-radius: 9px; background: rgba(0, 0, 0, 0.28); border: 1px solid var(--line); flex: none; }
  .seg button { display: inline-flex; align-items: center; gap: 6px; border: 0; background: transparent; padding: 4px 10px; border-radius: 6px; font-size: 12.5px; color: var(--muted); transition: background 150ms, color 150ms, box-shadow 150ms; }
  .seg button:hover:not(:disabled) { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .seg button.on { color: var(--text); background: var(--ink-3); box-shadow: 0 0 0 1px var(--line-strong), 0 2px 6px -2px rgba(0, 0, 0, 0.6); }
  .cnt { font-size: 10.5px; font-weight: 650; color: var(--faint); background: rgba(255, 255, 255, 0.06); border-radius: 5px; padding: 0 5px; line-height: 16px; min-width: 18px; text-align: center; }
  .seg button.on .cnt { color: var(--signal); background: var(--accent-soft); }

  /* Özel onay kutusu */
  .cb { width: 16px; height: 16px; padding: 0; flex: none; display: grid; place-items: center; border-radius: 5px; border: 1.5px solid rgba(255, 255, 255, 0.22); background: rgba(0, 0, 0, 0.2); color: transparent; transition: background 130ms, border-color 130ms, color 130ms, box-shadow 130ms; }
  .cb:hover:not(:disabled) { border-color: rgba(169, 193, 255, 0.65); background: rgba(91, 140, 255, 0.08); }
  .cb.on, .cb.mixed { background: var(--accent); border-color: var(--accent); color: #fff; box-shadow: 0 0 0 3px rgba(91, 140, 255, 0.15); }
  .cb.on:hover:not(:disabled), .cb.mixed:hover:not(:disabled) { background: var(--accent-hi); border-color: var(--accent-hi); }
  .cb svg { transform: scale(0.6); transition: transform 140ms ease; }
  .cb.on svg, .cb.mixed svg { transform: scale(1); }

  /* Sütunlar ve satırlar */
  .cols, .row { display: grid; grid-template-columns: 16px minmax(0, 1fr) 76px 156px; gap: 14px; align-items: center; }
  .cols { padding: 8px 16px; font-size: 11px; font-weight: 650; letter-spacing: 0.06em; text-transform: uppercase; color: var(--faint); border-bottom: 1px solid var(--line); }
  .c-size { text-align: right; }
  .c-stat { padding-left: 4px; }
  .rows { list-style: none; margin: 0; padding: 6px; max-height: 58vh; overflow: auto; transition: opacity 150ms; }
  .rows.dim { opacity: 0.6; }
  .more-row { list-style: none; display: flex; justify-content: center; padding: 6px; }
  .more-btn { font-size: 13px; color: var(--accent-hi); }
  .row { padding: 6px 10px; border-radius: 9px; border: 1px solid transparent; min-height: 40px; }
  .row:hover { background: rgba(255, 255, 255, 0.03); }
  .row.on { background: rgba(91, 140, 255, 0.09); border-color: rgba(91, 140, 255, 0.22); }
  .row.up { grid-template-columns: 16px minmax(0, 1fr); }
  .name { all: unset; box-sizing: border-box; display: flex; align-items: center; gap: 10px; min-width: 0; cursor: pointer; color: var(--text); border-radius: 6px; }
  .name:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .name.file { cursor: default; }
  .ico { width: 28px; height: 28px; flex: none; display: grid; place-items: center; border-radius: 8px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.03); }
  .ico.folder { color: var(--accent-hi); background: rgba(91, 140, 255, 0.1); border-color: rgba(91, 140, 255, 0.22); }
  .ico.doc { color: var(--muted); }
  .ico.up-ico { color: var(--muted); border-style: dashed; }
  .row.up .nm { color: var(--muted); }
  .row.up:hover .nm { color: var(--text); }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 520; }
  .name.dir:hover .nm { color: #fff; }
  .go { color: var(--faint); flex: none; opacity: 0; transform: translateX(-3px); transition: opacity 140ms, transform 140ms; margin-left: auto; }
  .name.dir:hover .go { opacity: 1; transform: none; }
  .ext { flex: none; font-size: 9.5px; font-weight: 700; letter-spacing: 0.06em; color: var(--faint); border: 1px solid var(--line); border-radius: 4px; padding: 0 4px; line-height: 15px; }
  .rule { flex: none; font-size: 11px; color: var(--muted); background: rgba(255, 255, 255, 0.05); border: 1px solid var(--line); border-radius: 5px; padding: 0 6px; line-height: 17px; max-width: 160px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rule.def { border-style: dashed; }
  .row.off .nm { color: var(--muted); text-decoration: line-through; text-decoration-color: rgba(255, 255, 255, 0.22); }
  .row.off .ico { opacity: 0.55; filter: grayscale(0.7); }
  .size { text-align: right; font-size: 12px; color: var(--faint); }

  /* Durum anahtarı */
  .stat { display: inline-flex; align-items: center; gap: 9px; border: 1px solid transparent; background: transparent; padding: 4px 8px 4px 4px; border-radius: 999px; font-size: 12px; color: var(--faint); justify-self: start; transition: background 150ms, border-color 150ms, color 150ms; }
  .stat:hover:not(:disabled) { background: rgba(255, 255, 255, 0.04); border-color: var(--line); color: var(--text); }
  .track { position: relative; width: 28px; height: 16px; flex: none; border-radius: 999px; background: rgba(255, 255, 255, 0.1); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.08); transition: background 180ms, box-shadow 180ms; }
  .hk { position: absolute; top: 2px; left: 2px; width: 12px; height: 12px; border-radius: 50%; background: #9aa3b8; box-shadow: 0 1px 2px rgba(0, 0, 0, 0.5); transition: transform 180ms cubic-bezier(0.3, 0.7, 0.4, 1), background 180ms; }
  .stat.synced { color: var(--muted); }
  .stat.synced .track { background: var(--accent); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12), 0 0 0 3px rgba(91, 140, 255, 0.12); }
  .stat.synced .hk { transform: translateX(12px); background: #fff; }
  .stat.synced:hover:not(:disabled) .track { background: rgba(248, 113, 113, 0.6); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12); }
  .stat:not(.synced):hover:not(:disabled) .track { background: rgba(91, 140, 255, 0.45); }
  .lbl { white-space: nowrap; }

  .empty { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 40px 16px; color: var(--muted); font-size: 13px; text-align: center; list-style: none; }
  .empty svg { color: var(--faint); }
  .empty.err { color: var(--bad); }
  .empty.err svg { color: var(--bad); }
  .spin { width: 16px; height: 16px; border-radius: 50%; border: 2px solid rgba(169, 193, 255, 0.2); border-top-color: var(--signal); animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }

  /* Toplu işlem çubuğu */
  .bulk { position: sticky; bottom: 10px; z-index: 2; margin: 4px 10px 10px; display: flex; align-items: center; gap: 8px; padding: 7px 8px 7px 14px; border-radius: 12px; background: rgba(22, 29, 46, 0.96); border: 1px solid rgba(91, 140, 255, 0.35); box-shadow: 0 18px 40px -16px rgba(0, 0, 0, 0.9), 0 0 0 1px rgba(0, 0, 0, 0.4); }
  .bcount { font-size: 13px; font-weight: 600; color: var(--text); white-space: nowrap; }
  .bcount .num { color: var(--signal); }
  .bdiv { width: 1px; height: 18px; background: var(--line-strong); margin: 0 4px; }
  .bbtn { display: inline-flex; align-items: center; gap: 7px; padding: 5px 11px; font-size: 12.5px; font-weight: 600; border-radius: 8px; white-space: nowrap; }
  .bbtn.ex:not(:disabled) { color: #ffb4b4; border-color: rgba(248, 113, 113, 0.35); background: rgba(248, 113, 113, 0.08); }
  .bbtn.ex:hover:not(:disabled) { background: rgba(248, 113, 113, 0.16); border-color: rgba(248, 113, 113, 0.55); }
  .bbtn.in:not(:disabled) { color: #fff; border-color: transparent; background: var(--accent); }
  .bbtn.in:hover:not(:disabled) { background: var(--accent-hi); }
  .bn { font-size: 10.5px; background: rgba(0, 0, 0, 0.25); border-radius: 5px; padding: 0 5px; line-height: 16px; }
  .bclear { border: 0; background: transparent; color: var(--muted); font-size: 12.5px; padding: 5px 8px; white-space: nowrap; }
  .bclear:hover:not(:disabled) { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .grow { flex: 1; }

  /* Kurallar paneli */
  .rules { display: flex; flex-direction: column; gap: 12px; padding: 16px; }
  .rhead { display: flex; align-items: center; gap: 8px; }
  .rcount { font-size: 10.5px; font-weight: 650; color: var(--muted); background: rgba(255, 255, 255, 0.06); border-radius: 5px; padding: 0 6px; line-height: 17px; }
  .rdesc { font-size: 12.5px; color: var(--faint); line-height: 1.5; }
  .rdesc code { font-size: 11.5px; color: var(--muted); }
  .add { display: flex; align-items: center; gap: 6px; padding: 3px 3px 3px 10px; border-radius: 9px; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.28); transition: border-color 150ms, box-shadow 150ms; }
  .add:focus-within { border-color: rgba(91, 140, 255, 0.55); box-shadow: 0 0 0 3px rgba(91, 140, 255, 0.14); }
  .add > svg { color: var(--faint); flex: none; }
  .add input { flex: 1; min-width: 0; border: 0; background: transparent; padding: 5px 2px; font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 12.5px; }
  .add input:focus-visible { outline: none; }
  .add input::placeholder { color: var(--faint); }
  .add button { padding: 4px 12px; font-size: 12.5px; font-weight: 600; border-radius: 6px; background: var(--accent); border-color: transparent; color: #fff; }
  .add button:hover:not(:disabled) { background: var(--accent-hi); }
  .add button:disabled { background: rgba(255, 255, 255, 0.06); color: var(--muted); opacity: 1; }
  .chips { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 6px; max-height: 260px; overflow: auto; }
  .chip { display: inline-flex; align-items: center; border-radius: 7px; border: 1px solid var(--line-strong); background: rgba(255, 255, 255, 0.04); overflow: hidden; transition: border-color 140ms, background 140ms; }
  .chip:hover { border-color: rgba(255, 255, 255, 0.22); }
  .chip.on { border-color: var(--accent); background: var(--accent-soft); }
  .chip.neg { border-color: rgba(61, 220, 151, 0.35); background: rgba(61, 220, 151, 0.07); }
  .chip.neg code { color: var(--ok); }
  .chip.neg.on { border-color: var(--accent); background: var(--accent-soft); }
  .ctext { border: 0; background: transparent; padding: 3px 4px 3px 9px; border-radius: 0; }
  .ctext:hover:not(:disabled) { background: transparent; }
  .cx { border: 0; background: transparent; width: 22px; height: 24px; padding: 0; display: grid; place-items: center; color: var(--faint); border-radius: 0; }
  .cx:hover:not(:disabled) { color: #fff; background: rgba(248, 113, 113, 0.55); }
  .chip.def { padding: 2px 8px; border-style: dashed; border-color: var(--line-strong); background: transparent; }
  .chip.def code { color: var(--muted); font-size: 11.5px; }
  .chips.def { max-height: none; margin-top: 10px; }
  code { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 12px; }
  .rremove { align-self: flex-start; font-size: 12.5px; padding: 5px 11px; color: var(--bad); border-color: rgba(248, 113, 113, 0.35); background: rgba(248, 113, 113, 0.07); }
  .rremove:hover:not(:disabled) { background: rgba(248, 113, 113, 0.14); }
  .hint { font-size: 11.5px; color: var(--faint); line-height: 1.5; }
  .negc { color: var(--ok); font-weight: 700; }
  .rempty { font-size: 12.5px; color: var(--muted); padding: 14px; border-radius: 10px; border: 1px dashed var(--line-strong); text-align: center; line-height: 1.5; }
  .defs { border-top: 1px solid var(--line); padding-top: 10px; }
  .dtoggle { display: flex; align-items: center; gap: 8px; width: 100%; border: 0; background: transparent; padding: 4px 2px; font-size: 12.5px; color: var(--muted); text-align: left; }
  .dtoggle:hover:not(:disabled) { background: transparent; color: var(--text); }
  .dtoggle svg { transition: transform 160ms ease; }
  .dtoggle svg.open { transform: rotate(90deg); }
  .dtoggle .rcount { margin-left: auto; }

  /* Dar genişlik */
  @container (max-width: 560px) {
    .cols, .row { grid-template-columns: 16px minmax(0, 1fr) 40px; }
    .row.up { grid-template-columns: 16px minmax(0, 1fr); }
    .size, .c-size, .ext, .rule { display: none; }
    .lbl { display: none; }
    .stat { padding: 4px; justify-self: end; }
    .seg button { padding: 4px 8px; }
  }
</style>
