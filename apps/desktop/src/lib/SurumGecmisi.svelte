<script lang="ts">
  import { odakla } from "./odak";
  // Tek bir dosyanın bütün sürümleri, zaman çizgisinde. Dosya Gezgini'nde sağ tık ya da Geçmiş ekranından açılır.
  // Geri dönüş asla bir şey sildirmez: motor seçilen hâli yeni bir sürüm olarak yazar, şu anki hâl geçmişte kalır.
  import { api, ago, bytes, dayLabel, type Diff, type FileVersion } from "./api";
  import { lineDiff } from "./linediff";
  import ImageDiff from "./ImageDiff.svelte";
  const IMG = /\.(png|jpe?g|gif|webp|bmp|svg|avif|ico)$/i;
  import { app } from "./state.svelte";
  import { t, i18n } from "./i18n.svelte";

  const target = $derived(app.fileHistory!);
  let versions = $state<FileVersion[]>([]);
  let loading = $state(true);
  let sel = $state<FileVersion | null>(null);
  let diff = $state<Diff | null>(null);
  let confirm = $state<string | null>(null);
  let busy = $state(false);

  const folderName = $derived(app.settings?.folders.find((f) => f.id === target.folder)?.name ?? "");
  const name = $derived(target.path.split("/").pop() ?? target.path);
  const me = $derived(app.settings?.device_name ?? "");

  async function load(keepSel = false) {
    loading = true;
    try {
      versions = await api.fileHistory(target.folder, target.path);
      if (!keepSel || !sel || !versions.some((v) => v.id === sel!.id)) await pick(versions[0] ?? null);
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      loading = false;
    }
  }
  $effect(() => {
    target.folder;
    target.path;
    sel = null;
    load();
  });

  async function pick(v: FileVersion | null) {
    sel = v;
    confirm = null;
    diff = null;
    if (v) diff = await api.fileDiff(target.folder, v.id, target.path).catch(() => null);
  }

  // En üstteki (silinmemişse) dosyanın şu anki hâli; ona "dönmek" anlamsız.
  const isCurrent = (v: FileVersion) => versions[0]?.id === v.id && v.kind !== "deleted";

  async function restore(v: FileVersion) {
    if (confirm !== v.id) {
      confirm = v.id;
      return;
    }
    busy = true;
    try {
      await api.restore(target.folder, v.id, target.path);
      app.notify(t("{name} seçtiğin sürüme döndü. Önceki hâli de geçmişte duruyor.", { name }), "ok");
      confirm = null;
      await load();
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }

  function close() {
    app.fileHistory = null;
  }

  const groups = $derived.by(() => {
    const out: { day: string; items: FileVersion[] }[] = [];
    for (const v of versions) {
      const day = dayLabel(v.time);
      if (out.at(-1)?.day !== day) out.push({ day, items: [] });
      out.at(-1)!.items.push(v);
    }
    return out;
  });
  const clock = (ts: number) => new Date(ts * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const kindLabel = { added: "Oluşturuldu", modified: "Değiştirildi", deleted: "Silindi" } as const;
  const lines = $derived(diff && !diff.binary && !diff.too_large ? lineDiff(diff.before ?? "", diff.after ?? "") : []);
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="sg-t" tabindex="-1" use:odakla onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && close()}>
    <header>
      <div class="ttl">
        <h2 id="sg-t">{t("Sürüm geçmişi")}</h2>
        <p class="muted" title={target.path}><strong>{name}</strong>{#if folderName}<span class="faint"> · {folderName}</span>{/if}</p>
      </div>
      <button class="x" onclick={close} aria-label={t("Kapat")}>
        <svg width="14" height="14" viewBox="0 0 14 14"><path d="M3 3l8 8M11 3l-8 8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
      </button>
    </header>

    <div class="body">
      <section class="line">
        {#if loading && versions.length === 0}
          <p class="muted">{t("Yükleniyor…")}</p>
        {:else if versions.length === 0}
          <p class="muted">{t("Bu dosyanın kayıtlı bir sürümü yok.")}</p>
        {/if}
        {#each groups as g (g.day)}
          <h3 class="day">{g.day}</h3>
          <ol>
            {#each g.items as v (v.id)}
              <li class={v.kind} class:active={sel?.id === v.id} class:gone={!v.available}>
                <button class="ver" onclick={() => pick(v)}>
                  <span class="row1">
                    <span class="num">{clock(v.time)}</span>
                    <span class="who">{v.author === me ? t("Sen") : v.author}</span>
                    {#if isCurrent(v)}<span class="now">{t("Şu anki")}</span>{/if}
                  </span>
                  <span class="row2 faint">
                    {t(kindLabel[v.kind])}{#if v.size !== null}<span class="dot">·</span>{bytes(v.size)}{/if}{#if v.merge}<span class="dot">·</span>{t("birleştirme")}{/if}
                    <span class="dot">·</span><span title={new Date(v.time * 1000).toLocaleString(i18n.locale)}>{ago(v.time)}</span>
                  </span>
                </button>
              </li>
            {/each}
          </ol>
        {/each}
      </section>

      <aside class="side">
        {#if sel}
          <div class="acts">
            {#if isCurrent(sel)}
              <span class="faint small">{t("Dosya şu an bu hâlde.")}</span>
            {:else if !sel.available}
              <span class="faint small">{t("Bu sürümün içeriği saklama sınırı yüzünden silinmiş; geri dönülemez.")}</span>
            {:else}
              <button class="primary" class:warn={confirm === sel.id} disabled={busy} onclick={() => restore(sel!)}>
                {confirm === sel.id
                  ? t("Emin misin? Dön")
                  : sel.kind === "deleted"
                    ? t("Silinmeden önceki hâlini geri getir")
                    : t("Bu sürüme dön")}
              </button>
              <span class="faint small">{t("Şu anki hâli kaybolmaz, geçmişte yeni bir sürüm olarak kalır.")}</span>
            {/if}
          </div>
          {#if IMG.test(target.path) && sel.available}
            <ImageDiff folder={target.folder} commit={sel.id} path={target.path} />
          {:else if !diff}
            <p class="muted small">{sel.kind === "deleted" ? "" : t("Yükleniyor…")}</p>
          {:else if diff.too_large}
            <p class="muted small">{t("Dosya çok büyük (2 MB üstü); farkı burada gösterilmiyor. Geri dönebilirsin.")}</p>
          {:else if diff.binary}
            <p class="muted small">{t("İkili dosya; içerik farkı gösterilemiyor.")}</p>
          {:else}
            <p class="faint small">{t("Bu sürümde ne değişti:")}</p>
            <pre>{#each lines as l}<div class="l {l.kind}"><span class="m">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>{l.text}</div>{/each}</pre>
          {/if}
        {/if}
      </aside>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(5, 7, 12, 0.8); display: grid; place-items: center; z-index: 20; }
  .modal { width: min(940px, 94vw); height: min(640px, 88vh); padding: 20px 22px; display: flex; flex-direction: column; gap: 14px; background: var(--ink-2); border: 1px solid var(--line-strong); border-radius: 16px; box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5); }
  header { display: flex; gap: 14px; align-items: flex-start; justify-content: space-between; }
  .ttl { min-width: 0; }
  header h2 { margin: 0 0 4px; font-family: var(--display); font-size: 19px; }
  header p { margin: 0; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; background: transparent; border-color: transparent; color: var(--muted); flex: none; }
  .x:hover { background: var(--ink-3); color: var(--text); }
  .body { flex: 1; min-height: 0; display: flex; gap: 18px; }
  .line { width: 320px; flex: none; overflow: auto; padding-right: 6px; }
  .day { font-size: 12.5px; color: var(--muted); font-weight: 550; margin: 6px 0 8px; }
  ol { list-style: none; margin: 0 0 10px; padding: 0 0 0 14px; border-left: 1px solid var(--line); }
  li { position: relative; padding: 0 0 6px 12px; }
  li::before { content: ""; position: absolute; left: -19px; top: 12px; width: 9px; height: 9px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 0 4px var(--ink-2); }
  li.deleted::before { background: var(--bad); }
  li.gone::before { background: var(--faint); }
  .ver { width: 100%; text-align: left; display: flex; flex-direction: column; gap: 2px; padding: 7px 10px; border-radius: 10px; border: 1px solid transparent; background: transparent; color: var(--muted); }
  .ver:hover { background: rgba(255, 255, 255, 0.04); color: var(--text); }
  li.active .ver { background: var(--accent-soft); border-color: rgba(91, 140, 255, 0.35); color: var(--text); }
  li.gone .ver { opacity: 0.6; }
  .row1 { display: flex; gap: 8px; align-items: baseline; }
  .row1 .num { font-weight: 650; color: var(--text); }
  .who { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .now { margin-left: auto; font-size: 11px; font-weight: 650; padding: 1px 7px; border-radius: 999px; color: var(--accent-hi); background: var(--accent-soft); border: 1px solid rgba(91, 140, 255, 0.35); }
  .row2 { font-size: 12px; }
  .dot { margin: 0 5px; }
  .side { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 10px; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; padding-bottom: 10px; border-bottom: 1px solid var(--line); }
  .primary { font-size: 13px; padding: 7px 14px; }
  .primary.warn { color: var(--bad); border-color: rgba(248, 113, 113, 0.45); background: rgba(248, 113, 113, 0.1); }
  .small { font-size: 12px; margin: 0; }
  pre { margin: 0; overflow: auto; flex: 1; line-height: 1.55; font-size: 12.5px; }
  .l { white-space: pre; padding-right: 12px; }
  .m { display: inline-block; width: 18px; color: var(--faint); user-select: none; }
  .l.add { background: rgba(52, 211, 153, 0.1); }
  .l.add .m { color: var(--ok); }
  .l.del { background: rgba(248, 113, 113, 0.1); }
  .l.del .m { color: var(--bad); }
</style>
