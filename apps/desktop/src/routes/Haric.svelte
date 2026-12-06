<script lang="ts">
  import { api, bytes, type BrowseEntry } from "../lib/api";
  import { app } from "../lib/state.svelte";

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
  const sel = $derived(shown.filter((e) => picked[e.path]));
  const crumbs = $derived(dir ? dir.split("/") : []);
  const allPicked = $derived(shown.length > 0 && shown.every((e) => picked[e.path]));
  const selRules = $derived(rules.filter((r) => pickedRules[r]));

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
      app.notify(list.length === 1 ? `${list[0].name} artık senkronlanmayacak. Diğer üyelerdeki kopyası silinmez.` : `${list.length} öğe hariç tutuldu. Diğer üyelerdeki kopyaları silinmez.`, "ok");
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
        app.notify(`${still.map((x) => x.name).join(", ")} dahil edilemedi: üst klasörü hariç tutuluyor. Önce üst klasörü dahil et.`, "warn");
      } else {
        app.notify(list.length === 1 ? `${list[0].name} yeniden senkronlanacak.` : `${list.length} öğe yeniden senkronlanacak.`, "ok");
      }
      picked = {};
    } finally {
      busy = false;
    }
  }

  async function removeRules() {
    if (!selRules.length) return;
    busy = true;
    try {
      const drop = new Set(selRules);
      await save(rulesText.split(/\r?\n/).filter((l) => !drop.has(l.trim())).join("\n"));
      pickedRules = {};
      app.notify(`${drop.size} kural kaldırıldı; eşleşen dosyalar yeniden senkronlanacak.`, "ok");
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

{#if folder}
  <div class="hwrap"><div class="haric">
    <section class="browser panel">
      <div class="bar">
        <nav class="crumbs" aria-label="Konum">
          <button class:cur={!dir} onclick={() => go("")}>{folder.name}</button>
          {#each crumbs as c, i}
            <span class="sep">/</span>
            <button class:cur={i === crumbs.length - 1} onclick={() => go(crumbs.slice(0, i + 1).join("/"))}>{c}</button>
          {/each}
        </nav>
        <select bind:value={filter} aria-label="Göster">
          <option value="all">Tümü</option>
          <option value="ignored">Sadece hariç tutulanlar</option>
          <option value="synced">Sadece senkronlananlar</option>
        </select>
      </div>

      <div class="actions">
        <label class="chk"><input type="checkbox" checked={allPicked} onchange={toggleAll} disabled={!shown.length} /> Tümünü seç</label>
        <span class="faint small">{sel.length ? `${sel.length} seçili` : ""}</span>
        <span class="grow"></span>
        <button disabled={busy || !sel.some((e) => e.ignored)} onclick={() => include(sel.filter((e) => e.ignored))}>Dahil et{sel.filter((e) => e.ignored).length ? ` (${sel.filter((e) => e.ignored).length})` : ""}</button>
        <button class="warnb" disabled={busy || !sel.some((e) => !e.ignored)} onclick={() => exclude(sel.filter((e) => !e.ignored))}>Hariç tut{sel.filter((e) => !e.ignored).length ? ` (${sel.filter((e) => !e.ignored).length})` : ""}</button>
      </div>

      {#if error}
        <p class="err small">{error}</p>
      {:else if loading && !entries.length}
        <p class="muted pad">Yükleniyor…</p>
      {:else if !shown.length}
        <p class="muted pad">{filter === "ignored" ? "Bu klasörde hariç tutulan bir şey yok." : filter === "synced" ? "Burada senkronlanan dosya yok." : "Bu klasör boş."}</p>
      {:else}
        <ul class="rows">
          {#if dir}
            <li class="row up">
              <span></span>
              <button class="name" onclick={() => go(crumbs.slice(0, -1).join("/"))}>
                <svg width="15" height="15" viewBox="0 0 16 16"><path d="M7 4 3 8l4 4M3.5 8H13" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
                Üst klasör
              </button>
            </li>
          {/if}
          {#each shown as e (e.path)}
            <li class="row" class:off={e.ignored} class:on={picked[e.path]}>
              <input type="checkbox" checked={!!picked[e.path]} onchange={() => (picked = { ...picked, [e.path]: !picked[e.path] })} aria-label="{e.name} seç" />
              {#if e.is_dir}
                <button class="name" onclick={() => go(e.path)} title="Aç">
                  <svg width="15" height="15" viewBox="0 0 16 16"><path d="M1.5 4.5v8h13v-6.5H8L6.5 4.5z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
                  <span class="nm">{e.name}</span>
                </button>
              {:else}
                <span class="name file">
                  <svg width="15" height="15" viewBox="0 0 16 16"><path d="M4 1.5h5l3 3v10H4z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
                  <span class="nm">{e.name}</span>
                </span>
              {/if}
              <span class="size faint num">{e.size !== null ? bytes(e.size) : ""}</span>
              {#if e.ignored}
                <button class="chip off" disabled={busy} onclick={() => include([e])} title="{e.default_rule ? 'Varsayılan kural' : 'Senin kuralın'}: {e.rule}. Tıkla: dahil et">
                  <span class="idle">Hariç · <code>{e.rule}</code></span><span class="hover">Dahil et</span>
                </button>
              {:else}
                <button class="chip ok" disabled={busy} onclick={() => exclude([e])} title="Tıkla: hariç tut">
                  <span class="idle">Senkronlanıyor</span><span class="hover">Hariç tut</span>
                </button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <aside class="rules panel">
      <h3>Kurallar</h3>
      <p class="faint small">Ekipteki herkes için geçerlidir (.otonomsyncignore). Hariç tutmak hiçbir yerde dosya silmez.</p>
      <form class="add" onsubmit={(ev) => { ev.preventDefault(); addRule(); }}>
        <input bind:value={newRule} placeholder="ör. *.log ya da /cikti/" aria-label="Yeni kural" />
        <button disabled={!newRule.trim() || busy}>Ekle</button>
      </form>
      {#if rules.length}
        <ul class="rlist">
          {#each rules as r (r)}
            <li>
              <label class="chk"><input type="checkbox" checked={!!pickedRules[r]} onchange={() => (pickedRules = { ...pickedRules, [r]: !pickedRules[r] })} /> <code class:neg={r.startsWith("!")}>{r}</code></label>
            </li>
          {/each}
        </ul>
        <button class="danger" disabled={!selRules.length || busy} onclick={removeRules}>Seçilen kuralları kaldır{selRules.length ? ` (${selRules.length})` : ""}</button>
        <p class="faint tiny"><code>!</code> ile başlayan kural, başka bir kurala takılan öğeyi yeniden dahil eder.</p>
      {:else}
        <p class="muted small">Henüz kural yok. Soldan dosya ya da klasör seçip <b>Hariç tut</b>'a bas.</p>
      {/if}
      <details>
        <summary class="small muted">Varsayılan kurallar</summary>
        <p class="faint tiny">node_modules/, target/, build/, dist/, .git/, .vs/, .idea/, __pycache__/, *.pyc, .venv/, venv/, .pytest_cache/, .mypy_cache/, .ruff_cache/, .next/, .turbo/, *.tmp, desktop.ini, Thumbs.db, ~$*. Bunlar da soldan <b>Dahil et</b> ile açılabilir.</p>
      </details>
    </aside>
  </div></div>
{/if}

<style>
  .hwrap { container-type: inline-size; }
  .haric { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; align-items: start; }
  @container (min-width: 900px) { .haric { grid-template-columns: minmax(0, 1fr) 270px; } .rules { position: sticky; top: 0; } }
  .panel { padding: 14px; }
  .bar { display: flex; gap: 10px; align-items: center; justify-content: space-between; margin-bottom: 10px; }
  .crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; min-width: 0; }
  .crumbs button { border: 0; background: transparent; padding: 3px 6px; color: var(--muted); border-radius: 6px; font-size: 13px; }
  .crumbs button:hover { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .crumbs button.cur { color: var(--text); font-weight: 600; }
  .sep { color: var(--faint); }
  select { font: inherit; font-size: 13px; color: var(--text); background: var(--ink-2); border: 1px solid var(--line); border-radius: var(--r-sm); padding: 5px 8px; flex: none; }
  .actions { display: flex; gap: 8px; align-items: center; padding: 8px 6px; border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); }
  .actions button { padding: 5px 12px; font-size: 13px; }
  .warnb:not(:disabled) { color: var(--warn); border-color: rgba(245, 180, 74, 0.4); }
  .grow { flex: 1; }
  .chk { display: inline-flex; gap: 8px; align-items: center; font-size: 13px; cursor: pointer; }
  input[type="checkbox"] { width: 15px; height: 15px; accent-color: var(--accent); margin: 0; }
  .rows { list-style: none; margin: 4px 0 0; padding: 0; max-height: 58vh; overflow: auto; }
  .row { display: grid; grid-template-columns: 22px minmax(110px, 1fr) 62px 170px; gap: 10px; align-items: center; padding: 5px 6px; border-radius: 8px; }
  .row:hover { background: rgba(255, 255, 255, 0.03); }
  .row.on { background: var(--accent-soft); }
  .row.up { grid-template-columns: 22px 1fr; }
  .name { all: unset; display: flex; align-items: center; gap: 8px; min-width: 0; cursor: pointer; color: var(--text); }
  .name.file { cursor: default; }
  .name svg { color: var(--muted); flex: none; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row.off .nm { color: var(--muted); text-decoration: line-through; text-decoration-color: rgba(255, 255, 255, 0.25); }
  .size { text-align: right; font-size: 12px; }
  .chip { all: unset; box-sizing: border-box; cursor: pointer; font-size: 11.5px; padding: 2px 9px; border-radius: 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 170px; justify-self: end; border: 1px solid transparent; }
  .chip .hover { display: none; }
  .chip:hover .idle, .chip:focus-visible .idle { display: none; }
  .chip:hover .hover, .chip:focus-visible .hover { display: inline; }
  .chip.ok:hover { color: var(--warn); background: rgba(245, 180, 74, 0.1); border-color: rgba(245, 180, 74, 0.35); }
  .chip.off:hover { color: var(--ok); background: rgba(61, 220, 151, 0.1); border-color: rgba(61, 220, 151, 0.35); }
  .chip.ok { color: var(--ok); background: rgba(61, 220, 151, 0.08); }
  .chip.off { color: var(--warn); background: rgba(245, 180, 74, 0.08); }
  .chip code { font-size: 11px; }
  .rules { display: flex; flex-direction: column; gap: 10px; }
  .add { display: flex; gap: 6px; }
  .add input { flex: 1; min-width: 0; font-family: ui-monospace, monospace; font-size: 12.5px; }
  .add button { padding: 5px 10px; }
  .rlist { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 5px; max-height: 260px; overflow: auto; }
  code { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 12.5px; }
  code.neg { color: var(--ok); }
  .danger:not(:disabled) { color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
  .small { font-size: 12.5px; }
  .tiny { font-size: 11.5px; margin: 0; }
  .pad { padding: 14px 6px; }
  .err { color: var(--bad); }
  details summary { cursor: pointer; }
</style>
