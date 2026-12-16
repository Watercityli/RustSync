<script lang="ts">
  import { api, decode, type Conflict, type HunkChoice, type Resolution } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n.svelte";

  const folderId = $derived(app.selected);
  let conflicts = $state<Conflict[]>([]);
  // dosya → hunk id → seçim ; ya da dosya → bütün dosya kararı
  let hunkChoice = $state<Record<string, Record<number, HunkChoice>>>({});
  let fileChoice = $state<Record<string, Resolution>>({});
  let editing = $state<Record<string, string>>({});
  let busy = $state(false);
  const peer = $derived(t("Diğer üye"));

  // Klasör değişince ya da klasör çakışmaya düşünce bir kez yükle. Önceden etki `conflicts.length`'i de
  // okuyordu: çakışma yokken gelen boş liste etkiyi yeniden tetikliyor, get_conflicts durmadan çağrılıyordu
  // (sekme açık kaldıkça boşuna işlemci). Artık sadece klasör ve "çakışmada mı" bilgisine bakıyor.
  const inConflict = $derived(app.states[folderId ?? ""]?.type === "Conflict");
  $effect(() => {
    const id = folderId;
    void inConflict;
    if (!id) return;
    api.conflicts(id).then((c) => {
      if (id === app.selected) conflicts = c;
    });
  });

  const key = (path: string, id: number) => `${path}#${id}`;
  function choose(path: string, id: number, c: HunkChoice) {
    hunkChoice = { ...hunkChoice, [path]: { ...(hunkChoice[path] ?? {}), [id]: c } };
  }
  function isChosen(path: string, id: number, kind: HunkChoice["type"]) {
    return hunkChoice[path]?.[id]?.type === kind;
  }
  function done(c: Conflict) {
    if (c.kind.type === "Text") return c.hunks.every((h) => hunkChoice[c.path]?.[h.id]);
    return !!fileChoice[c.path];
  }
  const allDone = $derived(conflicts.length > 0 && conflicts.every(done));

  async function apply() {
    busy = true;
    const res: [string, Resolution][] = conflicts.map((c) =>
      c.kind.type === "Text"
        ? [c.path, { type: "Text", choices: c.hunks.map((h) => [h.id, hunkChoice[c.path][h.id]] as [number, HunkChoice]) }]
        : [c.path, fileChoice[c.path]],
    );
    try {
      await api.resolve(folderId!, res);
      app.notify(t("Çakışmalar çözüldü, senkron devam ediyor."));
      conflicts = [];
      hunkChoice = {};
      fileChoice = {};
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }

  const join = (l: string[]) => l.join("").replace(/\n$/, "");
</script>

<section class="wrap">
  <div class="top">
    <div>
      {#if conflicts.length > 0}
        <p class="muted">{t("İkiniz aynı yerleri değiştirdiniz. Her parça için hangisinin kalacağını seç; sonra Uygula.")}</p>
      {/if}
    </div>
    {#if conflicts.length > 0}
      <button class="primary" disabled={!allDone || busy} onclick={apply}>{t("Uygula")}</button>
    {/if}
  </div>

  {#if conflicts.length === 0}
    <p class="muted">{t("Çözülmeyi bekleyen çakışma yok.")}</p>
  {/if}

  {#each conflicts as c (c.path)}
    <article class="file panel">
      <h3>{c.path}</h3>
      {#if c.kind.type === "Text"}
        {#each c.hunks as h (h.id)}
          <div class="hunk">
            <div class="cols">
              <div class="col" class:picked={isChosen(c.path, h.id, "Ours") || isChosen(c.path, h.id, "Both")}>
                <div class="who">{t("Senin")}</div>
                <pre>{join(h.ours) || t("(boş)")}</pre>
              </div>
              <div class="col" class:picked={isChosen(c.path, h.id, "Theirs") || isChosen(c.path, h.id, "Both")}>
                <div class="who">{peer}</div>
                <pre>{join(h.theirs) || t("(boş)")}</pre>
              </div>
            </div>
            {#if h.base.length}<p class="faint base">{t("Önceki hâli:")} <code>{join(h.base)}</code></p>{/if}
            <div class="row">
              <button class:chosen={isChosen(c.path, h.id, "Ours")} onclick={() => choose(c.path, h.id, { type: "Ours" })}>{t("Benimki")}</button>
              <button class:chosen={isChosen(c.path, h.id, "Theirs")} onclick={() => choose(c.path, h.id, { type: "Theirs" })}>{t("Onunki")}</button>
              <button class:chosen={isChosen(c.path, h.id, "Both")} onclick={() => choose(c.path, h.id, { type: "Both" })}>{t("İkisi de")}</button>
              <button
                class:chosen={isChosen(c.path, h.id, "Custom")}
                onclick={() => {
                  editing = { ...editing, [key(c.path, h.id)]: editing[key(c.path, h.id)] ?? h.ours.join("") + h.theirs.join("") };
                  choose(c.path, h.id, { type: "Custom", text: editing[key(c.path, h.id)] });
                }}>{t("Düzenle")}</button>
            </div>
            {#if isChosen(c.path, h.id, "Custom")}
              <textarea
                rows="5"
                value={editing[key(c.path, h.id)]}
                oninput={(e) => {
                  const v = (e.target as HTMLTextAreaElement).value;
                  editing = { ...editing, [key(c.path, h.id)]: v };
                  choose(c.path, h.id, { type: "Custom", text: v.endsWith("\n") ? v : v + "\n" });
                }}></textarea>
            {/if}
          </div>
        {/each}
      {:else}
        <p class="muted">
          {#if c.kind.type === "Binary"}
            {t("İkili dosya; satır satır birleştirilemez.")}
          {:else if c.kind.deleted_by_us}
            {t("Sen bu dosyayı sildin, {peer} değiştirdi.", { peer })}
          {:else}
            {t("{peer} bu dosyayı sildi, sen değiştirdin.", { peer })}
          {/if}
        </p>
        <div class="row">
          <button class:chosen={fileChoice[c.path]?.type === "KeepOurs"} onclick={() => (fileChoice = { ...fileChoice, [c.path]: { type: "KeepOurs" } })}>
            {c.ours ? t("Benimkini tut") : t("Silinmiş kalsın")}
          </button>
          <button class:chosen={fileChoice[c.path]?.type === "KeepTheirs"} onclick={() => (fileChoice = { ...fileChoice, [c.path]: { type: "KeepTheirs" } })}>
            {c.theirs ? t("Onunkini tut") : t("Silinmiş kalsın")}
          </button>
          {#if c.kind.type === "Binary"}
            <button class:chosen={fileChoice[c.path]?.type === "KeepBoth"} onclick={() => (fileChoice = { ...fileChoice, [c.path]: { type: "KeepBoth" } })}>
              {t("İkisini de sakla")}
            </button>
          {/if}
        </div>
        {#if c.kind.type === "DeleteModify" && (c.ours || c.theirs)}
          <pre class="peek">{decode(c.ours ?? c.theirs).slice(0, 1200)}</pre>
        {/if}
      {/if}
    </article>
  {/each}
</section>

<style>
  .wrap { display: flex; flex-direction: column; gap: 18px; max-width: 1000px; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .top p { margin-top: 6px; }
  .file { padding: 18px; display: flex; flex-direction: column; gap: 14px; }
  .file h3 { word-break: break-all; }
  .hunk { display: flex; flex-direction: column; gap: 10px; padding-top: 14px; border-top: 1px solid var(--line); }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .col { border: 1px solid var(--line); border-radius: var(--r-md); overflow: hidden; transition: border-color 150ms; }
  .col.picked { border-color: var(--accent); }
  .who { font-size: 12px; color: var(--muted); padding: 6px 10px; border-bottom: 1px solid var(--line); background: rgba(0, 0, 0, 0.15); }
  pre { margin: 0; padding: 10px; white-space: pre-wrap; word-break: break-word; max-height: 260px; overflow: auto; }
  .base { font-size: 12px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .peek { border: 1px solid var(--line); border-radius: var(--r-md); color: var(--muted); }
</style>
