<script lang="ts">
  import { api, ago, dayLabel, stateKey, type Change, type Commit, type Diff } from "../lib/api";
  import { lineDiff } from "../lib/linediff";
  import ImageDiff from "../lib/ImageDiff.svelte";
  const IMG = /\.(png|jpe?g|gif|webp|bmp|svg|avif|ico)$/i;
  import { app } from "../lib/state.svelte";
  import { t, i18n } from "../lib/i18n.svelte";
  import { osText } from "../lib/os";

  const folderId = $derived(app.selected);
  let commits = $state<Commit[]>([]);
  let loading = $state(true);
  let sel = $state<{ commit: Commit; change: Change } | null>(null);
  let diff = $state<Diff | null>(null);
  let confirmAll = $state<string | null>(null);

  // Ekran açıkken her senkronda 200 sürümün farkı baştan hesaplanıyordu. Aynı klasörde yeni sürümler
  // sadece üste eklendiyse (birleştirme yoksa) son 40'a bakıp yenileri başa koymak yetiyor; emin
  // olamadığımız her durumda (birleştirme, çok sayıda yeni sürüm, sıra tutmuyor) eskisi gibi baştan.
  let loadedFor: string | null = null;
  async function fresh(fid: string): Promise<boolean> {
    if (loadedFor !== fid || !commits.length) return false;
    const top = await api.history(fid, 40);
    const i = top.findIndex((c) => c.id === commits[0].id);
    if (i < 0 || top.slice(0, i).some((c) => c.merge)) return false;
    const rest = top.slice(i);
    if (rest.some((c, k) => commits[k]?.id !== c.id && k < commits.length)) return false;
    if (folderId !== fid) return true;
    if (i > 0) commits = [...top.slice(0, i), ...commits].slice(0, 200);
    return true;
  }
  async function load() {
    if (!folderId) return;
    const fid = folderId;
    if (!app.historyFocus && (await fresh(fid).catch(() => false))) return;
    loading = true;
    const list = await api.history(fid);
    if (folderId !== fid) return;
    commits = list;
    loadedFor = fid;
    loading = false;
    // Etkinlik akışından gelindiyse o sürümün o dosyasını aç.
    const f = app.historyFocus;
    if (f && f.folder === folderId) {
      app.historyFocus = null;
      const c = commits.find((x) => x.id === f.commit);
      const ch = c?.changed.find((x) => x.path === f.path);
      if (c && ch) await pick(c, ch);
    }
  }
  // Sadece durum türü değişince yükle; bekleme sırasında her dosya kaydında geçmişi yeniden okuyordu.
  const key = $derived(stateKey(app.states[folderId ?? ""]));
  $effect(() => {
    folderId;
    void key;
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
      app.notify(t("{path} geri yüklendi.", { path: change.path }));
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
      app.notify(t("Klasör bu sürüme döndürüldü. Önceki hâli geçmişte duruyor."));
      await load();
    } catch (e) {
      app.notify(String(e), "error");
    }
  }

  const me = $derived(app.settings?.device_name ?? "");
  const groups = $derived.by(() => {
    const out: { day: string; items: Commit[] }[] = [];
    for (const c of commits) {
      const day = dayLabel(c.time);
      if (out.at(-1)?.day !== day) out.push({ day, items: [] });
      out.at(-1)!.items.push(c);
    }
    return out;
  });
  const clock = (ts: number) => new Date(ts * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });

  const kindLabel = { added: "Eklendi", modified: "Değiştirildi", deleted: "Silindi", renamed: "Yeniden adlandırıldı" } as const;
  /** GitHub tarzı 5 bölmeli fark çubuğu: her bölme "add" | "del" | "nil". */
  function blocks(a: number, d: number): ("add" | "del" | "nil")[] {
    const total = a + d;
    if (!total) return Array(5).fill("nil");
    let g = Math.round((a / total) * 5);
    let r = Math.round((d / total) * 5);
    if (a && !g) g = 1;
    if (d && !r) r = 1;
    while (g + r > 5) g > r ? g-- : r--;
    // Küçük değişiklikler çubuğu doldurmasın.
    if (total < 5) { g = Math.min(g, a); r = Math.min(r, d); }
    return [...Array(g).fill("add"), ...Array(r).fill("del"), ...Array(5 - g - r).fill("nil")];
  }
  function split(p: string) {
    const i = p.lastIndexOf("/");
    return i < 0 ? { dir: "", base: p } : { dir: p.slice(0, i + 1), base: p.slice(i + 1) };
  }
  // Çok uzun farkın hepsini çizmek pencereyi donduruyordu.
  const MAX_LINES = 5000;
  const lines = $derived(diff && !diff.binary ? lineDiff(diff.before ?? "", diff.after ?? "") : []);
</script>

<div class="layout">
  <section class="timeline">
    {#if loading && commits.length === 0}
      <p class="muted">{t("Yükleniyor…")}</p>
    {:else if commits.length === 0}
      <p class="muted">{t("Henüz kayıtlı bir sürüm yok. Klasörde bir dosyayı değiştirdiğinde burada görünecek.")}</p>
    {/if}
    {#each groups as g (g.day)}
    <h3 class="day">{g.day}</h3>
    <ol>
      {#each g.items as c (c.id)}
        <li class:merge={c.merge}>
          <div class="head">
            <span class="who">{c.author === me ? t("Sen") : c.author}</span>
            <span class="faint num" title={ago(c.time)}>{clock(c.time)}</span>
            <button class="ghost" class:warn={confirmAll === c.id} onclick={() => restoreAll(c)}>
              {confirmAll === c.id ? t("Emin misin? Döndür") : t("Bu sürüme döndür")}
            </button>
          </div>
          {#if c.merge}
            <p class="faint small">{c.changed.length ? t("Birleştirme: çakışan dosyalar elle çözüldü") : t("Değişiklikler birleştirildi")}</p>
          {/if}
          <ul>
            {#each c.changed as ch}
              <li>
                <button class="file {ch.kind}" class:active={sel?.commit.id === c.id && sel?.change.path === ch.path} onclick={() => pick(c, ch)} oncontextmenu={(e) => { e.preventDefault(); app.fileHistory = { folder: folderId!, path: ch.path }; }} title="{t(kindLabel[ch.kind])}: {ch.path} ({t("sağ tık: sürüm geçmişi")})">
                  <span class="kind {ch.kind}" aria-label={t(kindLabel[ch.kind])}>
                    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                      {#if ch.kind === "added"}<path d="M5 2v6M2 5h6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
                      {:else if ch.kind === "deleted"}<path d="M2 5h6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
                      {:else if ch.kind === "renamed"}<path d="M2 5h5.5M5.5 2.8 7.8 5 5.5 7.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
                      {:else}<circle cx="5" cy="5" r="2" fill="currentColor" />{/if}
                    </svg>
                  </span>
                  <span class="p"><span class="dir">{split(ch.path).dir}</span><span class="base">{split(ch.path).base}</span>{#if ch.from}<span class="from"> ← {ch.from}</span>{/if}</span>
                  {#if ch.additions !== null}
                    <span class="st num">
                      {#if ch.additions}<span class="plus">+{ch.additions}</span>{/if}
                      {#if ch.deletions}<span class="minus">−{ch.deletions}</span>{/if}
                      {#if !ch.additions && !ch.deletions}<span class="zero">0</span>{/if}
                    </span>
                    <span class="bars" aria-hidden="true">{#each blocks(ch.additions, ch.deletions ?? 0) as b}<i class={b}></i>{/each}</span>
                  {:else}
                    <span class="bin">{t("ikili")}</span>
                  {/if}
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
        <div class="dtitle">
          <span class="kind {sel.change.kind}"><svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            {#if sel.change.kind === "added"}<path d="M5 2v6M2 5h6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
            {:else if sel.change.kind === "deleted"}<path d="M2 5h6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
            {:else if sel.change.kind === "renamed"}<path d="M2 5h5.5M5.5 2.8 7.8 5 5.5 7.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
            {:else}<circle cx="5" cy="5" r="2" fill="currentColor" />{/if}
          </svg></span>
          <div class="dt">
            <h3>{sel.change.path}</h3>
            <span class="dk">{t(kindLabel[sel.change.kind])}{#if sel.change.additions !== null}<span class="dot">·</span><span class="num plus-t">+{sel.change.additions}</span> <span class="num minus-t">−{sel.change.deletions}</span>{/if}</span>
          </div>
        </div>
        <div class="dacts">
          <button class="ghost" onclick={() => (app.fileHistory = { folder: folderId!, path: sel!.change.path })} title={t("Bu dosyanın bütün sürümleri")}>{t("Sürüm geçmişi")}</button>
          {#if sel.change.kind !== "deleted"}<button class="ghost" onclick={() => app.reveal(app.selected!, sel!.change.path)} title={osText.showIn()}>{t("Klasörde göster")}</button>{/if}
          {#if sel.change.kind !== "deleted" && app.team}
            {@const lk = app.lockOf(app.selected!, sel.change.path)}
            {#if !lk}
              <button class="ghost" onclick={() => app.lockFile(app.selected!, sel!.change.path)} title={t("Ekipteki diğerlerinde salt okunur olur")}>{t("Kilitle")}</button>
            {:else if lk.mine}
              <button class="ghost" onclick={() => app.unlockFile(lk.folder, lk.path)}>{t("Kilidi aç")}</button>
            {:else if app.team.can_manage}
              <button class="ghost" onclick={() => app.unlockFile(lk.folder, lk.path)} title={t("{name} kilitledi", { name: lk.owner_name })}>{t("Zorla aç")}</button>
            {:else}
              <span class="faint small">{t("{name} kilitledi", { name: lk.owner_name })}</span>
            {/if}
          {/if}
          <button onclick={restoreFile}>{sel.change.kind === "deleted" ? t("Dosyayı geri getir") : t("Bu hâline geri yükle")}</button>
        </div>
      </div>
      {#if IMG.test(sel.change.path)}
        <ImageDiff folder={app.selected!} commit={sel.commit.id} path={sel.change.path} />
      {:else if !diff}
        <p class="muted">{t("Yükleniyor…")}</p>
      {:else if diff.too_large}
        <p class="muted">{t("Dosya çok büyük (2 MB üstü); farkı burada gösterilmiyor. Geri yükleyebilirsin.")}</p>
      {:else if diff.binary}
        <p class="muted">{t("İkili dosya; içerik farkı gösterilemiyor.")}</p>
      {:else}
        <pre>{#each lines.slice(0, MAX_LINES) as l}<div class="l {l.kind}"><span class="m">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>{l.text}</div>{/each}</pre>
        {#if lines.length > MAX_LINES}<p class="faint">{t("İlk {n} satır gösteriliyor.", { n: String(MAX_LINES) })}</p>{/if}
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
  .ghost.warn { color: var(--bad); background: rgba(248, 113, 113, 0.1); }
  /* "Bu sürüme döndür" her satırda kalabalık yapıyordu; satırın üstüne gelince ya da klavyeyle odaklanınca görünsün. */
  .head .ghost { opacity: 0; transition: opacity 120ms; }
  li:hover .head .ghost, li:focus-within .head .ghost, .head .ghost.warn { opacity: 1; }
  @media (hover: none) { .head .ghost { opacity: 1; } }
  .small { font-size: 12px; }
  ul { list-style: none; padding: 8px 0 0; margin: 0; display: flex; flex-direction: column; gap: 2px; }
  .file { border: 1px solid transparent; background: transparent; padding: 5px 8px; text-align: left; width: 100%; font-size: 13px; border-radius: 8px; color: var(--muted); display: flex; gap: 10px; align-items: center; }
  .file:hover:not(:disabled) { background: rgba(255, 255, 255, 0.04); color: var(--text); }
  .file.active { background: var(--accent-soft); border-color: rgba(91, 140, 255, 0.35); color: var(--text); }
  .p { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dir { color: var(--faint); }
  .base { color: inherit; font-weight: 550; }
  .file:not(:hover):not(.active) .base { color: #c3cad9; }
  .file.deleted .base { text-decoration: line-through; text-decoration-color: rgba(248, 113, 113, 0.5); }
  .from { color: var(--faint); font-size: 12px; }
  /* Değişiklik türü işareti */
  .kind { flex: none; width: 18px; height: 18px; border-radius: 6px; display: grid; place-items: center; border: 1px solid; }
  .kind.added { color: var(--ok); background: rgba(61, 220, 151, 0.1); border-color: rgba(61, 220, 151, 0.28); }
  .kind.modified { color: var(--accent-hi); background: rgba(91, 140, 255, 0.12); border-color: rgba(91, 140, 255, 0.32); }
  .kind.deleted { color: var(--bad); background: rgba(248, 113, 113, 0.1); border-color: rgba(248, 113, 113, 0.3); }
  .kind.renamed { color: var(--violet); background: rgba(154, 140, 255, 0.12); border-color: rgba(154, 140, 255, 0.32); }
  /* +N −M ve fark çubuğu */
  .st { flex: none; display: inline-flex; align-items: center; height: 20px; border-radius: 6px; overflow: hidden; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.2); font-size: 11.5px; font-weight: 650; letter-spacing: 0.01em; }
  .st > span { padding: 0 7px; line-height: 18px; }
  .st > span + span { border-left: 1px solid var(--line); }
  .plus { color: var(--ok); background: rgba(61, 220, 151, 0.07); }
  .minus { color: var(--bad); background: rgba(248, 113, 113, 0.07); }
  .zero { color: var(--faint); }
  .bars { flex: none; display: inline-flex; gap: 2px; }
  .bars i { width: 7px; height: 7px; border-radius: 2px; background: rgba(255, 255, 255, 0.09); }
  .bars i.add { background: var(--ok); }
  .bars i.del { background: var(--bad); }
  .bin { flex: none; font-size: 11px; font-weight: 600; color: var(--muted); border: 1px solid var(--line); border-radius: 6px; padding: 0 7px; line-height: 18px; letter-spacing: 0.02em; }
  .diff { width: 50%; flex: none; padding: 16px; background: rgba(16, 20, 30, 0.85); position: sticky; top: 0; max-height: calc(100vh - 110px); display: flex; flex-direction: column; gap: 12px; }
  .diff-head { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 10px 14px; align-items: center; padding-bottom: 12px; border-bottom: 1px solid var(--line); }
  .diff-head h3 { overflow-wrap: anywhere; font-size: 14px; line-height: 1.35; }
  .dtitle { flex: 1 1 220px; display: flex; gap: 10px; align-items: flex-start; min-width: 0; }
  .dtitle .kind { margin-top: 2px; }
  .dt { display: flex; flex-direction: column; min-width: 0; gap: 2px; }
  .dk { font-size: 12px; color: var(--muted); }
  .dk .dot { margin: 0 6px; color: var(--faint); }
  .dacts button { font-size: 13px; padding: 6px 12px; }
  .dacts .ghost { margin-left: 0; border: 1px solid var(--line); background: transparent; color: var(--muted); }
  .dacts .ghost:hover:not(:disabled) { color: var(--text); background: var(--glass); }
  .plus-t { color: var(--ok); font-weight: 650; }
  .minus-t { color: var(--bad); font-weight: 650; }
  pre { margin: 0; overflow: auto; flex: 1; line-height: 1.55; }
  .l { white-space: pre; padding-right: 12px; }
  .m { display: inline-block; width: 18px; color: var(--faint); user-select: none; }
  .add { background: rgba(52, 211, 153, 0.1); }
  .add .m { color: var(--ok); }
  .del { background: rgba(248, 113, 113, 0.1); }
  .del .m { color: var(--bad); }
  /* dar pencerede (üye paneli açıkken) düğmeler panelden taşıp yatay kaydırma çıkarıyordu; artık alt satıra iniyor */
  .dacts { display: flex; flex-wrap: wrap; gap: 8px; flex: 0 1 auto; max-width: 100%; min-width: 0; }
  .dacts button { white-space: nowrap; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .ghost:hover { color: var(--text); }
</style>
