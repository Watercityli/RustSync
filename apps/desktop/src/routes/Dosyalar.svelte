<script lang="ts">
  import { api, bytes, type LinkInfo, type SelectEntry } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n.svelte";
  import LinkModal from "../lib/LinkModal.svelte";
  import ReceiveLinkModal from "../lib/ReceiveLinkModal.svelte";
  import { looksText } from "../lib/looksText";
  // Ortak düzenleyici yjs ile geliyor, ağır; sadece biri dosya açınca yüklensin
  const loadEditor = () => import("../lib/CoEditor.svelte");

  const MAX_EDIT = 1024 * 1024;
  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  let dir = $state("");
  let entries = $state<SelectEntry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let filter = $state("");
  let editing = $state<string | null>(null);
  let linking = $state<SelectEntry | null>(null);
  let receiving = $state(false);
  // Gönderdiğin bağlantılar: açık bağlantı varken birkaç saniyede bir tazelenir (indirme ilerlemesi için).
  let links = $state<LinkInfo[]>([]);
  async function loadLinks() {
    links = await api.linkList().catch(() => []);
  }
  $effect(() => {
    void linking;
    loadLinks();
    const timer = setInterval(() => {
      // Sadece bekleyen ya da inen bağlantı varken sor; liste boşken 3 sn'de bir boşuna çağırıyordu.
      if (document.visibilityState === "visible" && links.some((l) => l.state === "waiting" || l.state === "sending")) loadLinks();
    }, 3000);
    return () => clearInterval(timer);
  });
  const STATE: Record<LinkInfo["state"], string> = {
    waiting: "Bekliyor",
    sending: "İndiriliyor",
    used: "İndirildi",
    revoked: "İptal edildi",
    locked: "Kapandı (yanlış denemeler)",
    expired: "Süresi doldu",
  };

  const crumbs = $derived(dir ? dir.split("/") : []);
  const shown = $derived(
    entries
      .filter((e) => e.on_disk && !e.excluded)
      .filter((e) => !filter || e.name.toLocaleLowerCase("tr").includes(filter.toLocaleLowerCase("tr")))
      // numeric: "not2" "not10"dan önce gelsin (Gezgin'deki gibi)
      .sort((a, b) => Number(b.is_dir) - Number(a.is_dir) || a.name.localeCompare(b.name, "tr", { numeric: true })),
  );
  // Binlerce dosyalı klasörde hepsini birden çizmek pencereyi donduruyordu: parça parça gösterilir.
  const STEP = 300;
  let limit = $state(STEP);
  $effect(() => {
    void dir;
    void filter;
    limit = STEP;
  });
  // Başkası şu an bu dosyalardan birini birlikte düzenliyorsa üye listesinden görünür.
  const editable = (e: SelectEntry) => !e.is_dir && looksText(e.name) && (e.size ?? 0) <= MAX_EDIT;

  async function load() {
    if (!folder) return;
    loading = true;
    error = null;
    try {
      entries = await api.selectiveTree(folder.id, dir);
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
    editing = null;
  });
  // Başka yerden "bu dosyayı aç" istendiyse (komut paleti, sohbet).
  $effect(() => {
    if (app.coeditRequest && folder && app.coeditRequest.folder === folder.id) {
      editing = app.coeditRequest.path;
      app.coeditRequest = null;
    }
  });
</script>

{#if editing && folder}
  {#key editing}
    {#await loadEditor() then { default: CoEditor }}
      <CoEditor folder={folder.id} path={editing} onclose={() => (editing = null)} />
    {/await}
  {/key}
{:else if folder}
  <section class="files">
    <div class="bar">
      <nav class="crumbs" aria-label={t("Konum")}>
        <button class="crumb" onclick={() => (dir = "")}>{folder.name}</button>
        {#each crumbs as c, i (i)}
          <span class="sep">/</span>
          <button class="crumb" onclick={() => (dir = crumbs.slice(0, i + 1).join("/"))}>{c}</button>
        {/each}
      </nav>
      <div class="tools">
        <input class="search" placeholder={t("Bu klasörde ara")} bind:value={filter} aria-label={t("Bu klasörde ara")} />
        <button class="small" onclick={() => (receiving = true)}>{t("Bağlantıyla dosya al")}</button>
      </div>
    </div>
    <p class="lead muted">{t("Bir metin dosyasını ekiple aynı anda düzenleyebilir ya da herhangi bir dosyayı ekipte olmayan birine tek seferlik bağlantıyla gönderebilirsin.")}</p>
    {#if error}
      <p class="err">{error}</p>
    {:else if loading && !entries.length}
      <p class="muted">{t("Yükleniyor…")}</p>
    {:else if !shown.length}
      <p class="muted">{filter ? t("Eşleşen dosya yok.") : t("Bu klasör boş.")}</p>
    {:else}
      <ul class="list">
        {#if dir}
          <li><button class="row up" onclick={() => (dir = crumbs.slice(0, -1).join("/"))}><span class="ic">↰</span><span>{t("Üst klasör")}</span></button></li>
        {/if}
        {#each shown.slice(0, limit) as e (e.path)}
          <li>
            {#if e.is_dir}
              <button class="row" onclick={() => ((dir = e.path), (filter = ""))}>
                <svg class="ic" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4h5l1.5 1.5h6.5v8h-13z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
                <span class="nm">{e.name}</span>
              </button>
            {:else}
              <div class="row file">
                <svg class="ic" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.5h5.5L13 5v9.5H4z M9.5 1.5V5H13" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
                <span class="nm" title={e.path}>{e.name}</span>
                <span class="size faint">{e.size !== null ? bytes(e.size) : ""}</span>
                <span class="acts">
                  {#if editable(e)}<button class="small" onclick={() => (editing = e.path)}>{t("Birlikte düzenle")}</button>{/if}
                  <button class="small" onclick={() => (linking = e)}>{t("Bağlantıyla gönder")}</button>
                </span>
              </div>
            {/if}
          </li>
        {/each}
        {#if shown.length > limit}
          <li><button class="row more" onclick={() => (limit += STEP * 3)}>{t("{n} dosya daha göster", { n: String(shown.length - limit) })}</button></li>
        {/if}
      </ul>
    {/if}
    {#if links.length}
      <h3 class="sub">{t("Gönderdiğin bağlantılar")}</h3>
      <ul class="list">
        {#each links as l (l.id)}
          <li>
            <div class="row link">
              <span class="dot" class:live={l.state === "waiting" || l.state === "sending"} aria-hidden="true"></span>
              <span class="nm" title={l.name}>{l.name}</span>
              <span class="size faint">
                {t(STATE[l.state])}{l.state === "sending" && l.size ? ` · ${Math.floor((l.sent / l.size) * 100)}%` : ""}
              </span>
              <span class="acts">
                {#if l.state === "waiting"}
                  <button class="small" onclick={() => navigator.clipboard.writeText(l.ticket).then(() => app.notify(t("Bağlantı kopyalandı."), "ok"))}>{t("Kopyala")}</button>
                  <button class="small" onclick={() => api.linkRevoke(l.id).then(loadLinks)}>{t("İptal et")}</button>
                {:else if l.state !== "sending"}
                  <button class="small" onclick={() => api.linkForget(l.id).then(loadLinks)}>{t("Listeden kaldır")}</button>
                {/if}
              </span>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
  {#if receiving}<ReceiveLinkModal onclose={() => (receiving = false)} />{/if}
  {#if linking}<LinkModal folder={folder.id} entry={linking} onclose={() => (linking = null)} />{/if}
{/if}

<style>
  .files { display: flex; flex-direction: column; gap: 12px; }
  .bar { display: flex; justify-content: space-between; gap: 12px; align-items: center; flex-wrap: wrap; }
  .crumbs { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; min-width: 0; }
  .crumb { border: 0; background: transparent; padding: 4px 6px; color: var(--muted); border-radius: 6px; }
  .crumb:last-child { color: var(--text); }
  .crumb:hover { color: var(--accent); background: transparent; }
  .sep { color: var(--faint); }
  .tools { display: flex; gap: 8px; align-items: center; }
  .search { width: 220px; min-width: 0; flex: 0 1 220px; }
  .tools .small { white-space: nowrap; flex: none; }
  .sub { margin: 8px 0 0; font-size: 13px; color: var(--muted); font-weight: 600; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--faint); justify-self: center; }
  .dot.live { background: var(--accent); }
  .lead { margin: 0; font-size: 12.5px; color: var(--faint); }
  .err { color: var(--bad); }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: var(--r-md, 12px); overflow: hidden; }
  .list li + li { border-top: 1px solid var(--line); }
  .row { all: unset; box-sizing: border-box; width: 100%; display: grid; grid-template-columns: 20px minmax(0, 1fr) auto minmax(64px, auto); gap: 10px; align-items: center; padding: 9px 14px; cursor: pointer; }
  /* dosya satırında gizli butonlar satırı uzatıyordu; klasör satırlarıyla aynı boy olsun */
  .row.file { cursor: default; padding-block: 5.5px; }
  .row.more { display: block; text-align: center; color: var(--accent-hi); font-size: 13px; }
  button.row:hover, button.row:focus-visible { background: rgba(91, 140, 255, 0.08); }
  .row.up { grid-template-columns: 20px 1fr; color: var(--muted); }
  .ic { color: var(--accent); }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* boyut hep en sağda dursun, butonlar solunda açılsın; yoksa satırdan satıra kayıyordu */
  .size { font-size: 12px; order: 2; text-align: right; }
  /* Düğmeler satırın üstüne gelince çıkar; liste sakin dursun. Klavyeyle gezerken de görünür. */
  .acts { order: 1; display: flex; gap: 6px; opacity: 0; transition: opacity 120ms; }
  .row:hover .acts, .row:focus-within .acts { opacity: 1; }
  button.small { padding: 4px 10px; font-size: 12.5px; }
</style>
