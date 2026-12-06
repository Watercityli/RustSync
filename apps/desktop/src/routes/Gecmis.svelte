<script lang="ts">
  import { api, ago, type Change, type Commit, type Diff } from "../lib/api";
  import { lineDiff } from "../lib/linediff";
  import { app } from "../lib/state.svelte";

  const folderId = $derived(app.selected);
  let commits = $state<Commit[]>([]);
  let loading = $state(true);
  let sel = $state<{ commit: Commit; change: Change } | null>(null);
  let diff = $state<Diff | null>(null);
  let confirmAll = $state<string | null>(null);

  async function load() {
    if (!folderId) return;
    loading = true;
    commits = await api.history(folderId);
    loading = false;
  }
  $effect(() => {
    folderId;
    app.states[folderId ?? ""];
    load();
  });

  async function pick(commit: Commit, change: Change) {
    sel = { commit, change };
    diff = await api.fileDiff(folderId!, commit.id, change.path);
  }

  async function restoreFile() {
    if (!sel) return;
    const { commit, change } = sel;
    try {
      await api.restore(folderId!, commit.id, change.path);
      app.notify(`${change.path} geri yüklendi.`);
      await load();
    } catch (e) {
      app.notify(String(e), "error");
    }
  }

  async function restoreAll(c: Commit) {
    if (confirmAll !== c.id) {
      confirmAll = c.id;
      return;
    }
    confirmAll = null;
    try {
      await api.restore(folderId!, c.id);
      app.notify("Klasör bu sürüme döndürüldü. Önceki hâli geçmişte duruyor.");
      await load();
    } catch (e) {
      app.notify(String(e), "error");
    }
  }

  function dayLabel(t: number) {
    const d = new Date(t * 1000);
    const today = new Date();
    const y = new Date();
    y.setDate(today.getDate() - 1);
    if (d.toDateString() === today.toDateString()) return "Bugün";
    if (d.toDateString() === y.toDateString()) return "Dün";
    return d.toLocaleDateString("tr-TR", { day: "numeric", month: "long", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" });
  }
  const groups = $derived.by(() => {
    const out: { day: string; items: Commit[] }[] = [];
    for (const c of commits) {
      const day = dayLabel(c.time);
      if (out.at(-1)?.day !== day) out.push({ day, items: [] });
      out.at(-1)!.items.push(c);
    }
    return out;
  });
  const clock = (t: number) => new Date(t * 1000).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" });

  const glyph = { added: "+", modified: "~", deleted: "−", renamed: "↻" } as const;
  const lines = $derived(diff && !diff.binary ? lineDiff(diff.before ?? "", diff.after ?? "") : []);
</script>

<div class="layout">
  <section class="timeline">
    {#if loading && commits.length === 0}
      <p class="muted">Yükleniyor…</p>
    {:else if commits.length === 0}
      <p class="muted">Henüz kayıtlı bir sürüm yok. Klasörde bir dosyayı değiştirdiğinde burada görünecek.</p>
    {/if}
    {#each groups as g (g.day)}
    <h3 class="day">{g.day}</h3>
    <ol>
      {#each g.items as c (c.id)}
        <li class:merge={c.merge}>
          <div class="head">
            <span class="who">{c.author}</span>
            <span class="faint num" title={ago(c.time)}>{clock(c.time)}</span>
            <button class="ghost" class:warn={confirmAll === c.id} onclick={() => restoreAll(c)}>
              {confirmAll === c.id ? "Emin misin? Döndür" : "Bu sürüme döndür"}
            </button>
          </div>
          {#if c.merge}
            <p class="faint small">{c.changed.length ? "Birleştirme: çakışan dosyalar elle çözüldü" : "Değişiklikler birleştirildi"}</p>
          {/if}
          <ul>
            {#each c.changed as ch}
              <li>
                <button class="file {ch.kind}" class:active={sel?.commit.id === c.id && sel?.change.path === ch.path} onclick={() => pick(c, ch)}>
                  <span class="g">{glyph[ch.kind]}</span><span class="p">{ch.path}{#if ch.from}<span class="faint"> ({ch.from} adından)</span>{/if}</span>
                  {#if ch.additions !== null}<span class="st num"><span class="add">+{ch.additions}</span> <span class="del">−{ch.deletions}</span></span>{:else}<span class="st faint">ikili</span>{/if}
                </button>
              </li>
            {/each}
          </ul>
        </li>
      {/each}
    </ol>
    {/each}
  </section>

  {#if sel}
    <aside class="diff glass">
      <div class="diff-head">
        <h3>{sel.change.path}</h3>
        <div class="dacts">
          {#if sel.change.kind !== "deleted"}<button class="ghost" onclick={() => app.reveal(app.selected!, sel!.change.path)} title="Dosya Gezgini'nde göster">Klasörde göster</button>{/if}
          <button onclick={restoreFile}>{sel.change.kind === "deleted" ? "Dosyayı geri getir" : "Bu hâline geri yükle"}</button>
        </div>
      </div>
      {#if !diff}
        <p class="muted">Yükleniyor…</p>
      {:else if diff.too_large}
        <p class="muted">Dosya çok büyük (2 MB üstü); farkı burada gösterilmiyor. Geri yükleyebilirsin.</p>
      {:else if diff.binary}
        <p class="muted">İkili dosya; içerik farkı gösterilemiyor.</p>
      {:else}
        <pre>{#each lines as l}<div class="l {l.kind}"><span class="m">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>{l.text}</div>{/each}</pre>
      {/if}
    </aside>
  {/if}
</div>

<style>
  .layout { display: flex; gap: 24px; align-items: flex-start; }
  .timeline { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
  .day { font-size: 13px; color: var(--muted); font-weight: 550; margin-top: 8px; }
  ol { list-style: none; margin: 0; padding: 0 0 0 18px; border-left: 1px solid var(--line); }
  ol > li { position: relative; padding: 0 0 22px 18px; }
  ol > li::before { content: ""; position: absolute; left: -23px; top: 6px; width: 9px; height: 9px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 0 4px var(--ink); }
  ol > li.merge::before { background: transparent; border: 2px solid var(--accent); }
  .head { display: flex; gap: 10px; align-items: baseline; }
  .who { font-weight: 600; }
  .ghost { margin-left: auto; border: 0; background: transparent; color: var(--faint); padding: 2px 6px; font-size: 12px; }
  .ghost:hover { color: var(--text); }
  .ghost.warn { color: var(--warn); }
  .small { font-size: 12px; }
  ul { list-style: none; padding: 6px 0 0; margin: 0; display: flex; flex-direction: column; gap: 1px; }
  .file { border: 0; background: transparent; padding: 3px 8px; text-align: left; width: 100%; font-size: 13px; border-radius: 6px; color: var(--muted); display: flex; gap: 6px; align-items: baseline; }
  .p { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .st { font-size: 12px; font-weight: 600; flex: none; }
  .st .add { color: var(--ok); }
  .st .del { color: var(--bad); }
  .file:hover, .file.active { background: var(--glass-hi); color: var(--text); }
  .g { display: inline-block; width: 16px; font-weight: 700; }
  .added .g { color: var(--ok); }
  .modified .g { color: var(--accent); }
  .deleted .g { color: var(--bad); }
  .renamed .g { color: var(--warn); }
  .diff { width: 50%; flex: none; padding: 16px; background: rgba(16, 20, 30, 0.85); position: sticky; top: 0; max-height: calc(100vh - 110px); display: flex; flex-direction: column; gap: 12px; }
  .diff-head { display: flex; justify-content: space-between; gap: 10px; align-items: center; }
  .diff-head h3 { word-break: break-all; }
  pre { margin: 0; overflow: auto; flex: 1; line-height: 1.55; }
  .l { white-space: pre; padding-right: 12px; }
  .m { display: inline-block; width: 18px; color: var(--faint); user-select: none; }
  .add { background: rgba(52, 211, 153, 0.1); }
  .add .m { color: var(--ok); }
  .del { background: rgba(248, 113, 113, 0.1); }
  .del .m { color: var(--bad); }
  .dacts { display: flex; gap: 8px; flex: none; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .ghost:hover { color: var(--text); }
</style>
