<script lang="ts">
  // Telefonda geçmiş: klasörün senkron geçmişi ya da tek dosyanın sürümleri. Bilgisayardakiyle aynı kural:
  // bir sürüme dönmek hiçbir şeyi silmez, şu anki hâl de geçmişte kalır.
  import { onMount } from "svelte";
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { dayLabel } from "../../../desktop/src/lib/api";
  import { lineDiff } from "../../../desktop/src/lib/linediff";
  import { api, bytes, mime, type Commit, type Diff, type FileVersion } from "./api";
  import { m } from "./state.svelte";

  let { folderId, path, onclose }: { folderId: string; path: string | null; onclose: () => void } = $props();

  // Klasör geçmişinden bir dosyaya dokununca dosya görünümüne geçilir.
  // svelte-ignore state_referenced_locally
  let file = $state<string | null>(path);
  let commits = $state<Commit[] | null>(null);
  let versions = $state<FileVersion[] | null>(null);
  let sel = $state<FileVersion | null>(null);
  let diff = $state<Diff | null>(null);
  let confirm = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const KIND: Record<string, string> = { added: "Oluşturuldu", modified: "Değiştirildi", deleted: "Silindi", renamed: "Taşındı" };
  const name = $derived(file ? file.split("/").pop()! : "");

  async function load() {
    error = null;
    try {
      if (file) versions = await api.fileHistory(folderId, file);
      else commits = await api.history(folderId, 150);
    } catch (e) {
      error = String(e);
    }
  }
  load();

  // Resim dosyasında farkı yan yana göster: önceki sürüm ve bu sürüm.
  let imgs = $state<{ before: string | null; after: string | null; err: string | null } | null>(null);
  const isImage = $derived(!!file && mime(file).startsWith("image/"));
  function dropImgs() {
    if (imgs?.before) URL.revokeObjectURL(imgs.before);
    if (imgs?.after) URL.revokeObjectURL(imgs.after);
    imgs = null;
  }
  $effect(() => () => dropImgs());
  async function loadImgs(v: FileVersion) {
    dropImgs();
    const f = file!;
    const type = mime(f);
    const url = (b: ArrayBuffer) => (b.byteLength ? URL.createObjectURL(new Blob([b], { type })) : null);
    try {
      const [b, a] = await Promise.all([api.fileBytes(folderId, v.id, f, false), api.fileBytes(folderId, v.id, f, true)]);
      if (sel !== v) return;
      imgs = { before: url(b), after: url(a), err: null };
    } catch (e) {
      if (sel === v) imgs = { before: null, after: null, err: String(e) };
    }
  }
  async function pick(v: FileVersion) {
    sel = v;
    confirm = false;
    diff = null;
    dropImgs();
    if (!file) return;
    if (isImage) loadImgs(v);
    else diff = await api.fileDiff(folderId, v.id, file).catch(() => null);
  }
  const isCurrent = (v: FileVersion) => versions?.[0]?.id === v.id && v.kind !== "deleted";
  async function restore(v: FileVersion) {
    if (!confirm) {
      confirm = true;
      return;
    }
    busy = true;
    try {
      await api.restore(folderId, v.id, file);
      m.notify(t("{name} seçtiğin sürüme döndü. Önceki hâli de geçmişte duruyor.", { name }));
      sel = null;
      await load();
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }
  const lines = $derived(diff && !diff.binary && (diff.before !== null || diff.after !== null) ? lineDiff(diff.before ?? "", diff.after ?? "").slice(0, 3000) : null);

  function back() {
    if (sel) sel = null;
    else if (file && !path) {
      file = null;
      versions = null;
    } else onclose();
  }
  onMount(() => {
    const onPop = (ev: Event) => {
      ev.preventDefault();
      back();
    };
    window.addEventListener("rustsync-back", onPop);
    return () => window.removeEventListener("rustsync-back", onPop);
  });
  function openFile(p: string) {
    file = p;
    sel = null;
    load();
  }
</script>

<div class="page" role="dialog" aria-modal="true">
  <div class="top">
    <button class="back" onclick={back} aria-label={t("Geri")}>‹</button>
    <div class="where">
      <span class="nm">{file ? name : t("Klasör geçmişi")}</span>
      <span class="sub">{file ? t("Sürüm geçmişi") : t("Her senkron bir sürüm")}</span>
    </div>
  </div>
  <div class="body">
    {#if error}
      <p class="err">{error}</p>
    {:else if sel && file}
      <div class="card">
        <b>{t(KIND[sel.kind])} · {sel.author}</b>
        <span class="faint small">{dayLabel(sel.time)} {time(sel.time)}{#if sel.size !== null} · {bytes(sel.size)}{/if}</span>
      </div>
      {#if !sel.available}
        <p class="muted">{t("Bu sürümün içeriği saklama sınırı yüzünden silinmiş; geri dönülemez.")}</p>
      {:else if !isCurrent(sel)}
        <button class="primary big" class:warn={confirm} disabled={busy} onclick={() => restore(sel!)}>
          {confirm ? t("Emin misin? Dön") : sel.kind === "deleted" ? t("Silinmeden önceki hâlini geri getir") : t("Bu sürüme dön")}
        </button>
      {/if}
      {#if isImage}
        {#if !imgs}<p class="muted">{t("Yükleniyor…")}</p>
        {:else if imgs.err}<p class="muted">{imgs.err}</p>
        {:else}
          <div class="pair">
            <figure><figcaption>{t("Önce")}</figcaption>{#if imgs.before}<img src={imgs.before} alt={t("Önce")} />{:else}<span class="none">{t("Yoktu")}</span>{/if}</figure>
            <figure><figcaption>{t("Sonra")}</figcaption>{#if imgs.after}<img src={imgs.after} alt={t("Sonra")} />{:else}<span class="none">{t("Silindi")}</span>{/if}</figure>
          </div>
        {/if}
      {:else if diff?.too_large}<p class="muted">{t("Dosya farkı göstermek için çok büyük.")}</p>
      {:else if diff?.binary}<p class="muted">{t("Bu dosya metin değil; farkı satır satır gösterilemiyor.")}</p>
      {:else if lines}
        <pre class="diff">{#each lines as l, i (i)}<span class={l.kind}>{l.kind === "add" ? "+ " : l.kind === "del" ? "- " : "  "}{l.text}</span>{/each}</pre>
      {/if}
    {:else if file}
      {#if versions === null}<p class="muted">{t("Yükleniyor…")}</p>
      {:else if !versions.length}<p class="muted">{t("Bu dosyanın geçmişi yok.")}</p>
      {:else}
        <ul class="list">
          {#each versions as v, i (v.id + i)}
            {#if i === 0 || dayLabel(v.time) !== dayLabel(versions[i - 1].time)}<li class="day">{dayLabel(v.time)}</li>{/if}
            <li>
              <button class="row {v.kind}" onclick={() => pick(v)}>
                <span class="dot"></span>
                <span class="txt"><span class="nm">{t(KIND[v.kind])}{#if isCurrent(v)} · {t("şu anki")}{/if}</span><span class="sub">{v.author} · {time(v.time)}{#if v.size !== null} · {bytes(v.size)}{/if}</span></span>
                <span class="chev">›</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else}
      {#if commits === null}<p class="muted">{t("Yükleniyor…")}</p>
      {:else if !commits.length}<p class="muted">{t("Henüz geçmiş yok.")}</p>
      {:else}
        <ul class="list">
          {#each commits as c, i (c.id)}
            {#if i === 0 || dayLabel(c.time) !== dayLabel(commits[i - 1].time)}<li class="day">{dayLabel(c.time)}</li>{/if}
            <li class="commit">
              <span class="sub">{c.author} · {time(c.time)}{#if c.merge} · {t("birleştirme")}{/if}</span>
              {#each c.changed.slice(0, 30) as ch (ch.path)}
                <button class="chg {ch.kind}" onclick={() => openFile(ch.path)}><i>{ch.kind === "added" ? "+" : ch.kind === "deleted" ? "−" : ch.kind === "renamed" ? "→" : "~"}</i>{ch.path}</button>
              {/each}
              {#if c.changed.length > 30}<span class="faint small">{t("ve {n} dosya daha", { n: c.changed.length - 30 })}</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </div>
</div>

<style>
  .page { position: fixed; inset: 0; z-index: 32; background: var(--ink); display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .top { display: flex; align-items: center; gap: 6px; padding: 10px 8px 10px 6px; border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 12px; display: flex; flex-direction: column; gap: 12px; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12.5px; color: var(--muted); }
  .small { font-size: 12px; }
  .err { color: var(--bad); }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .day { font-size: 12px; color: var(--faint); margin-top: 6px; }
  .row { all: unset; box-sizing: border-box; width: 100%; display: grid; grid-template-columns: 12px minmax(0, 1fr) auto; gap: 12px; align-items: center; padding: 10px 14px; border-radius: 12px; border: 1px solid var(--line); background: var(--ink-2); }
  .txt { display: flex; flex-direction: column; min-width: 0; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--accent); }
  .row.deleted .dot { background: var(--bad); }
  .row.added .dot { background: var(--ok); }
  .chev { color: var(--faint); font-size: 20px; }
  .commit { display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border-radius: 12px; border: 1px solid var(--line); background: var(--ink-2); }
  .chg { all: unset; display: flex; gap: 8px; font-size: 13.5px; padding: 4px 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chg i { font-style: normal; width: 12px; color: var(--muted); }
  .chg.added i { color: var(--ok); }
  .chg.deleted i { color: var(--bad); }
  .card { display: flex; flex-direction: column; gap: 3px; padding: 12px; border-radius: 12px; border: 1px solid var(--line); background: var(--ink-2); }
  .big { min-height: 50px; font-size: 15px; }
  .warn { background: var(--warn, #fb923c); border-color: transparent; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .pair figure { margin: 0; display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 12px; border: 1px solid var(--line); background: var(--ink-2); min-width: 0; }
  .pair figcaption { font-size: 12px; color: var(--muted); }
  .pair img { width: 100%; height: auto; max-height: 50vh; object-fit: contain; border-radius: 6px; background: repeating-conic-gradient(#222 0 25%, #2a2a2a 0 50%) 0 0 / 16px 16px; }
  .none { font-size: 13px; color: var(--faint); padding: 20px 0; text-align: center; }
  .diff { margin: 0; padding: 10px; border-radius: 10px; background: var(--ink-2); border: 1px solid var(--line); font-family: ui-monospace, monospace; font-size: 12px; line-height: 1.5; white-space: pre-wrap; word-break: break-word; }
  .diff .add { color: #6ee7a8; background: rgba(61, 220, 151, 0.08); display: block; }
  .diff .del { color: #fca5a5; background: rgba(248, 113, 113, 0.08); display: block; }
  .diff .same { color: var(--muted); display: block; }
</style>
