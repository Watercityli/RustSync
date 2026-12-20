<script lang="ts">
  import { Channel, convertFileSrc } from "@tauri-apps/api/core";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, isText, mime, upLocked, type FileHit, type RemoteEntry, type TeamFolder } from "./api";
  import { m } from "./state.svelte";
  import LocalFolderView from "./LocalFolder.svelte";
  import JoinSheet from "./JoinSheet.svelte";
  import ReceiveSheet from "./ReceiveSheet.svelte";

  let folder = $state<TeamFolder | null>(null);
  let receiving = $state(false);
  let dir = $state("");
  let entries = $state<RemoteEntry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let filter = $state("");
  // Açık dosya: indirme ilerlemesi ve önizleme.
  let open = $state<{ e: RemoteEntry; got: number; total: number; url: string | null; text: string | null; kind: string; err: string | null } | null>(null);
  let seq = 0;

  const folders = $derived(m.team?.folders ?? []);
  // Telefonda senkronlanan klasörler: bunlar telefondaki kopyadan açılır.
  let localId = $state<string | null>(null);
  // Aramadan açılınca: klasördeki alt dizin ve gösterilecek dosya.
  let localAt = $state<{ dir: string; file: string | null }>({ dir: "", file: null });
  let fq = $state("");
  let hits = $state<FileHit[] | null>(null);
  let hitSeq = 0;
  let hitTimer: ReturnType<typeof setTimeout> | undefined;
  function onFind(e: Event) {
    const q = (e.currentTarget as HTMLInputElement).value.trim();
    clearTimeout(hitTimer);
    if (q.length < 2) {
      hits = null;
      return;
    }
    const my = ++hitSeq;
    hitTimer = setTimeout(async () => {
      const r = await api.searchFiles(q).catch(() => []);
      if (my === hitSeq) hits = r;
    }, 250);
  }
  function openHit(h: FileHit) {
    const parts = h.path.split("/");
    localAt = h.is_dir ? { dir: h.path, file: null } : { dir: parts.slice(0, -1).join("/"), file: h.path };
    localId = h.folder;
    fq = "";
    hits = null;
  }
  const folderName = (id: string) => m.folders.find((x) => x.id === id)?.name ?? "";
  const local = $derived(localId ? (m.folders.find((x) => x.id === localId) ?? null) : null);
  const lfOf = (id: string) => m.folders.find((x) => x.id === id);
  // Ekip listesinde artık olmayan ama telefonda duran klasörler de görünsün.
  const orphans = $derived(m.folders.filter((x) => !folders.some((f) => f.id === x.id)));
  let joining = $state<TeamFolder | null>(null);
  let sharing = $state<string | null>(null);
  function lfSub(id: string): string {
    const s = lfOf(id)?.state;
    if (m.paused) return t("Telefonda · duraklatıldı");
    switch (s?.type) {
      case "Syncing": return t("Telefonda · senkronlanıyor…");
      case "Conflict": return t("Telefonda · çakışma var");
      case "PeerOffline": return t("Telefonda · tutan bilgisayar kapalı");
      case "DiskFull": return t("Telefonda · yer yok");
      case "Error": return t("Telefonda · hata");
      default: return t("Telefonda · senkron");
    }
  }
  async function share() {
    const n = (sharing ?? "").trim();
    sharing = null;
    if (!n) return;
    try {
      const id = await api.shareFolder(n);
      await m.loadFolders();
      await m.refresh();
      localId = id;
      m.notify(t("{name} ekiple paylaşıldı. + ile telefondan dosya ekle.", { name: n }));
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  async function pause(secs: number) {
    try {
      const until = await api.pause(secs);
      m.paused = { until };
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  async function resumeAll() {
    await api.resumeSync().catch((e) => m.notify(String(e), "error"));
    m.paused = null;
  }
  const crumbs = $derived(dir ? dir.split("/") : []);
  // Çok dosyalı klasörde hepsi birden çizilmesin (telefon donmasın): parça parça.
  const STEP = 200;
  let limit = $state(STEP);
  $effect(() => {
    void dir;
    void filter;
    void folder;
    limit = STEP;
  });
  const shown = $derived(entries.filter((e) => !filter || e.name.toLocaleLowerCase("tr").includes(filter.toLocaleLowerCase("tr"))));
  // Klasörü tutan çevrimiçi üye sayısı.
  const holders = (f: TeamFolder) => m.team?.members.filter((x) => !x.me && x.folders.includes(f.id) && x.online) ?? [];

  async function load() {
    if (!folder) return;
    const my = ++seq;
    loading = true;
    error = null;
    try {
      const v = await api.list(folder.id, dir);
      if (my === seq) entries = v;
    } catch (e) {
      if (my === seq) {
        error = String(e);
        entries = [];
      }
    } finally {
      if (my === seq) loading = false;
    }
  }
  function go(f: TeamFolder | null, d = "") {
    folder = f;
    dir = d;
    filter = "";
    entries = [];
    if (f) load();
  }
  function up() {
    if (!dir) return go(null);
    dir = crumbs.slice(0, -1).join("/");
    load();
  }

  async function view(e: RemoteEntry) {
    if (!folder) return;
    // Mobil veride büyük dosyayı sormadan indirmeyelim (Telefon ayarlarındaki eşik).
    if (!(await m.okOnMobile(e.size, t("Bu dosya mobil veride {size}. İndirilsin mi?", { size: bytes(e.size) })))) return;
    closeView();
    const media = mime(e.name).split("/")[0];
    const kind = ["image", "video", "audio"].includes(media) ? media : isText(e.name) && e.size <= 2 * 1024 * 1024 ? "text" : "other";
    open = { e, got: 0, total: e.size, url: null, text: null, kind, err: null };
    const ch = new Channel<[number, number]>();
    ch.onmessage = ([g, tt]) => {
      if (open && open.e === e) {
        open.got = g;
        open.total = tt;
      }
    };
    try {
      if (kind === "text") {
        const buf = await api.open(folder.id, e.path, e.size, ch);
        if (!open || open.e !== e) return;
        open.text = new TextDecoder().decode(buf);
      } else {
        // Resim, video, ses: dosya telefona iner ve oradan oynatılır; büyük video belleği doldurmaz.
        const p = await api.path(folder.id, e.path, e.size, ch);
        if (!open || open.e !== e) return;
        if (kind === "image" || kind === "video" || kind === "audio") open.url = convertFileSrc(p);
      }
      open.got = open.total;
    } catch (err) {
      if (open && open.e === e) open.err = String(err);
    }
  }
  /** Oynatıcı dosyayı doğrudan açamazsa (eski WebView vb.) küçük dosyada belleğe alıp göster. */
  async function fallback() {
    if (!open || !folder || open.url?.startsWith("blob:")) return;
    const o = open;
    if (o.e.size > 64 * 1024 * 1024) {
      o.err = t("Bu dosya telefonda oynatılamadı.");
      return;
    }
    try {
      const buf = await api.open(folder.id, o.e.path, o.e.size, new Channel<[number, number]>());
      if (open !== o) return;
      o.url = URL.createObjectURL(new Blob([buf], { type: mime(o.e.name) || "application/octet-stream" }));
    } catch (err) {
      if (open === o) o.err = String(err);
    }
  }
  function closeView() {
    if (open && open.got < open.total && !open.err) api.cancel().catch(() => {});
    if (open?.url?.startsWith("blob:")) URL.revokeObjectURL(open.url);
    open = null;
  }
  // Başka sekmeye geçince açık önizleme kapansın: indirme boşa sürmesin, bellek boşalsın.
  $effect(() => () => closeView());
  // Android geri tuşu: önce önizleme, sonra üst klasör.
  $effect(() => {
    const onPop = (ev: Event) => {
      if (joining || sharing !== null) {
        sharing = null;
        return;
      }
      if (open) closeView();
      else if (folder) up();
      else return;
      ev.preventDefault();
    };
    window.addEventListener("rustsync-back", onPop);
    return () => window.removeEventListener("rustsync-back", onPop);
  });
  const pct = $derived(open && open.total ? Math.floor((open.got / open.total) * 100) : 0);

  // --- Yükleme: telefondan bu klasöre dosya/fotoğraf ---
  // Sıra halinde, tek tek gider. Önce dosya telefonda hazırlanır (parça parça okunur), sonra bilgisayara gönderilir.
  type Up = { key: number; file: File; folder: TeamFolder; dir: string; phase: "wait" | "prep" | "send" | "done" | "err" | "cancel"; got: number; saved: string | null; err: string | null };
  let ups = $state<Up[]>([]);
  let upKey = 0;
  let running = false;
  let picker: HTMLInputElement | undefined = $state();
  const PART = 1024 * 1024;
  const MAX_UP = 4 * 1024 * 1024 * 1024;

  function pick(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement;
    const files = Array.from(input.files ?? []);
    input.value = "";
    if (!folder || !files.length) return;
    // Önceki bitmiş satırlar temizlensin, liste uzamasın.
    ups = ups.filter((u) => u.phase === "wait" || u.phase === "prep" || u.phase === "send");
    for (const file of files) {
      ups.push({ key: ++upKey, file, folder, dir, phase: "wait", got: 0, saved: null, err: null });
    }
    runQueue();
  }

  async function runQueue() {
    if (running) return;
    running = true;
    try {
      for (;;) {
        const u = ups.find((x) => x.phase === "wait");
        if (!u) break;
        await upLocked(() => uploadOne(u));
        // Bitince, hâlâ aynı klasördeysek listeyi yenile.
        if (u.phase === "done" && folder?.id === u.folder.id && dir === u.dir) load();
      }
    } finally {
      running = false;
    }
  }

  async function uploadOne(u: Up) {
    if (u.file.size > MAX_UP) {
      u.phase = "err";
      u.err = t("Dosya çok büyük (4 GB üstü).");
      return;
    }
    try {
      u.phase = "prep";
      u.got = 0;
      await api.upBegin(u.file.size);
      for (let off = 0; off < u.file.size; off += PART) {
        if (u.phase !== "prep") return;
        const b = new Uint8Array(await u.file.slice(off, off + PART).arrayBuffer());
        u.got = await api.upPart(b);
      }
      if (u.phase !== "prep") return;
      u.phase = "send";
      u.got = 0;
      const ch = new Channel<[number, number]>();
      ch.onmessage = ([g]) => {
        if (u.phase === "send") u.got = g;
      };
      u.saved = await api.upSend(u.folder.id, u.dir, u.file.name || "dosya", ch);
      u.phase = "done";
    } catch (e) {
      if (u.phase === "cancel") return;
      u.phase = "err";
      u.err = String(e);
    }
  }

  function cancelUp(u: Up) {
    if (u.phase === "prep" || u.phase === "send") api.upCancel().catch(() => {});
    if (u.phase === "wait" || u.phase === "prep" || u.phase === "send") u.phase = "cancel";
  }
  function retryUp(u: Up) {
    u.phase = "wait";
    u.err = null;
    runQueue();
  }
  const upPct = (u: Up) => (u.file.size ? Math.floor((u.got / u.file.size) * 100) : 100);
  const shownUps = $derived(ups.filter((u) => u.phase !== "cancel"));
  const busy = $derived(ups.some((u) => u.phase === "wait" || u.phase === "prep" || u.phase === "send"));
</script>

{#if local}
  {#key local.id + localAt.dir + (localAt.file ?? "")}
    <LocalFolderView lf={local} initDir={localAt.dir} initFile={localAt.file} onback={() => { localId = null; localAt = { dir: "", file: null }; }} />
  {/key}
{:else if !folder}
  <section class="pad scrollpad">
    <h2>{t("Klasörler")}</h2>
    {#if m.folders.length}
      <input class="find" placeholder={t("Telefondaki klasörlerde dosya ara")} bind:value={fq} oninput={onFind} enterkeyhint="search" />
    {/if}
    {#if hits}
      <ul class="list">
        {#each hits as h (h.folder + h.path)}
          <li>
            <button class="item" onclick={() => openHit(h)}>
              <span class="ic">{h.is_dir ? "📁" : "📄"}</span>
              <span class="txt"><span class="nm">{h.path.split("/").pop()}</span><span class="sub">{folderName(h.folder)}/{h.path.split("/").slice(0, -1).join("/")}{#if h.size !== null} · {bytes(h.size)}{/if}{#if !h.on_disk} · {t("telefonda yok")}{/if}</span></span>
              <span class="chev" aria-hidden="true">›</span>
            </button>
          </li>
        {/each}
        {#if !hits.length}<li class="none muted">{t("Sonuç yok.")}</li>{/if}
      </ul>
    {/if}
    {#if !folders.length && !orphans.length}
      <p class="muted">{t("Ekipte henüz paylaşılan klasör yok. Bir bilgisayardan ya da aşağıdan telefondan klasör paylaşınca burada görünür.")}</p>
    {:else}
      <ul class="list">
        {#each folders as f (f.id)}
          {@const h = holders(f)}
          {@const lf = lfOf(f.id)}
          <li>
            {#if lf}
              <button class="item" onclick={() => (localId = lf.id)}>
                <svg class="ic" width="22" height="22" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4h5l1.5 1.5h6.5v8h-13z" fill="currentColor" fill-opacity="0.18" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
                <span class="txt">
                  <span class="nm">{f.name}</span>
                  <span class="sub on">{lfSub(f.id)}</span>
                </span>
                <span class="chev" aria-hidden="true">›</span>
              </button>
            {:else}
              <div class="item split">
                <button class="itm" onclick={() => go(f)}>
                  <svg class="ic" width="22" height="22" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4h5l1.5 1.5h6.5v8h-13z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
                  <span class="txt">
                    <span class="nm">{f.name}</span>
                    <span class="sub" class:off={!h.length}>{h.length ? t("{who} bilgisayarından", { who: h.map((x) => x.name).join(", ") }) : t("Tutan bilgisayar şu an kapalı")}</span>
                  </span>
                </button>
                <button class="mini" onclick={() => (joining = f)}>{t("İndir")}</button>
              </div>
            {/if}
          </li>
        {/each}
        {#each orphans as lf (lf.id)}
          <li>
            <button class="item" onclick={() => (localId = lf.id)}>
              <svg class="ic" width="22" height="22" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4h5l1.5 1.5h6.5v8h-13z" fill="currentColor" fill-opacity="0.18" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
              <span class="txt"><span class="nm">{lf.name}</span><span class="sub">{t("Telefonda · ekipte artık paylaşılmıyor")}</span></span>
              <span class="chev" aria-hidden="true">›</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <button class="wide" onclick={() => (sharing = "")}>{t("Telefondan klasör paylaş")}</button>
    <button class="wide" onclick={() => (receiving = true)}>{t("Bağlantıyla dosya al")}</button>
    {#if m.folders.length}
      <div class="pause">
        {#if m.paused}
          <span class="grow">{t("Senkron duraklatıldı")}</span>
          <button class="mini" onclick={resumeAll}>{t("Sürdür")}</button>
        {:else}
          <span class="grow">{t("Senkronu duraklat")}</span>
          <button class="mini" onclick={() => pause(3600)}>{t("1 saat")}</button>
          <button class="mini" onclick={() => pause(0)}>{t("Ben açana kadar")}</button>
        {/if}
      </div>
      <!-- Arka plan senkronu açıksa uygulama kapalıyken de senkronlanıyor (0.9.43); yazı ona göre. -->
      <p class="faint small">{m.net.background ? t("Telefondaki klasörler uygulama kapalıyken de arka planda senkronlanır; bildirim çubuğunda küçük bir bildirim durur.") : t("Telefondaki klasörler uygulama açıkken senkronlanır. Uygulama kapalıyken telefonda yaptığın değişiklikler açınca gider.")}</p>
    {/if}
  </section>
{:else}
  <section class="browse">
    <div class="top">
      <button class="back" onclick={up} aria-label={t("Geri")}>‹</button>
      <div class="where">
        <span class="nm">{crumbs.length ? crumbs[crumbs.length - 1] : folder.name}</span>
        <span class="sub">{crumbs.length ? `${folder.name}/${crumbs.slice(0, -1).join("/")}` : t("Klasör")}</span>
      </div>
      {#if m.canEdit}
      <button class="back" onclick={() => picker?.click()} aria-label={t("Bu klasöre yükle")} title={t("Bu klasöre yükle")}>
        <svg width="22" height="22" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 11V2.5M4.5 6 8 2.5 11.5 6M2.5 10.5v3h11v-3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
      {/if}
      <button class="back" onclick={load} aria-label={t("Yenile")} disabled={loading}>↻</button>
      <button class="mini" onclick={() => (joining = folder)}>{t("İndir")}</button>
      <input bind:this={picker} class="hidden" type="file" multiple onchange={pick} />
    </div>
    {#if shownUps.length}
      <ul class="ups">
        {#each shownUps as u (u.key)}
          <li class:err={u.phase === "err"}>
            <span class="txt">
              <span class="nm">{u.saved ? u.saved.split("/").pop() : u.file.name}</span>
              <span class="sub">
                {#if u.phase === "wait"}{t("Sırada")}
                {:else if u.phase === "prep"}{t("Telefonda hazırlanıyor · {p}%", { p: String(upPct(u)) })}
                {:else if u.phase === "send"}{t("Gönderiliyor · {p}%", { p: String(upPct(u)) })}
                {:else if u.phase === "done"}{t("Yüklendi · {to}", { to: u.folder.name })}
                {:else}{u.err}{/if}
              </span>
              {#if u.phase === "prep" || u.phase === "send"}<span class="bar small"><span style="width:{upPct(u)}%"></span></span>{/if}
            </span>
            {#if u.phase === "err"}
              <button class="mini" onclick={() => retryUp(u)}>{t("Tekrar dene")}</button>
            {:else if u.phase !== "done"}
              <button class="mini" onclick={() => cancelUp(u)} aria-label={t("Vazgeç")}>✕</button>
            {:else}
              <span class="ok" aria-hidden="true">✓</span>
            {/if}
          </li>
        {/each}
        {#if !busy}
          <li class="clear"><button class="mini" onclick={() => (ups = [])}>{t("Listeyi temizle")}</button></li>
        {/if}
      </ul>
    {/if}
    {#if entries.length > 12}<input class="search" placeholder={t("Bu klasörde ara")} bind:value={filter} />{/if}
    {#if error}
      <div class="pad"><p class="err">{error}</p><button onclick={load}>{t("Tekrar dene")}</button></div>
    {:else if loading && !entries.length}
      <p class="pad muted">{t("Yükleniyor…")}</p>
    {:else if !shown.length}
      <p class="pad muted">{filter ? t("Eşleşen dosya yok.") : t("Bu klasör boş.")}</p>
    {:else}
      <ul class="list scroll">
        {#each shown.slice(0, limit) as e (e.path)}
          <li>
            <button class="item" onclick={() => (e.is_dir ? ((dir = e.path), (filter = ""), load()) : view(e))}>
              {#if e.is_dir}
                <svg class="ic" width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4h5l1.5 1.5h6.5v8h-13z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
              {:else}
                <svg class="ic file" width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.5h5.5L13 5v9.5H4z M9.5 1.5V5H13" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
              {/if}
              <span class="txt"><span class="nm">{e.name}</span>{#if !e.is_dir}<span class="sub">{bytes(e.size)}</span>{/if}</span>
              {#if e.is_dir}<span class="chev" aria-hidden="true">›</span>{/if}
            </button>
          </li>
        {/each}
        {#if shown.length > limit}
          <li><button class="item more" onclick={() => (limit += STEP * 3)}>{t("{n} dosya daha göster", { n: String(shown.length - limit) })}</button></li>
        {/if}
      </ul>
    {/if}
  </section>
{/if}

{#if joining}
  <JoinSheet folder={joining} onclose={() => (joining = null)} onjoined={(id) => { joining = null; folder = null; localId = id; }} />
{/if}
{#if sharing !== null}
  <div class="backdrop" role="presentation" onclick={() => (sharing = null)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && (sharing = null)}>
      <b>{t("Telefondan klasör paylaş")}</b>
      <p class="muted small">{t("Telefonda yeni bir klasör açılır ve ekiple paylaşılır. İçine + ile fotoğraf ve dosya eklersin; ekipteki bilgisayarlar katılınca onlara da iner.")}</p>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="ren" bind:value={sharing} maxlength="80" placeholder={t("Klasör adı")} autofocus onkeydown={(ev) => ev.key === "Enter" && share()} />
      <button class="primary act" disabled={!sharing.trim()} onclick={share}>{t("Paylaş")}</button>
    </div>
  </div>
{/if}

{#if open}
  <div class="viewer" role="dialog" aria-modal="true" aria-label={open.e.name}>
    <div class="vtop">
      <button class="back" onclick={closeView} aria-label={t("Kapat")}>✕</button>
      <span class="nm">{open.e.name}</span>
    </div>
    <div class="vbody">
      {#if open.err}
        <p class="err">{open.err}</p>
        <button onclick={() => open && view(open.e)}>{t("Tekrar dene")}</button>
      {:else if open.got < open.total || (!open.url && open.text === null && open.kind !== "other")}
        <div class="prog">
          <div class="bar"><span style="width:{pct}%"></span></div>
          <p class="muted">{bytes(open.got)} / {bytes(open.total)} · {pct}%</p>
        </div>
      {:else if open.kind === "image" && open.url}
        <img src={open.url} alt={open.e.name} onerror={fallback} />
      {:else if open.kind === "video" && open.url}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src={open.url} controls playsinline onerror={fallback}></video>
      {:else if open.kind === "audio" && open.url}
        <audio src={open.url} controls onerror={fallback}></audio>
      {:else if open.text !== null}
        <pre>{open.text}</pre>
      {:else}
        <p class="muted center">{t("Bu dosya türü telefonda önizlenemiyor. Dosya doğrulanarak indirildi; bilgisayarda açabilirsin.")}</p>
      {/if}
    </div>
  </div>
{/if}


{#if receiving}<ReceiveSheet onclose={() => (receiving = false)} />{/if}

<style>
  .pad { padding: 16px; display: flex; flex-direction: column; gap: 12px; }
  .find { height: 44px; font-size: 15px; }
  .none { padding: 14px 16px; }
  .scrollpad { height: 100%; overflow: auto; box-sizing: border-box; }
  .scrollpad > * { flex-shrink: 0; }
  .sub.on { color: var(--ok, #3ddc97); }
  .item.split { display: flex; padding-right: 12px; cursor: default; }
  .itm { all: unset; flex: 1; min-width: 0; display: grid; grid-template-columns: 28px minmax(0, 1fr); gap: 12px; align-items: center; cursor: pointer; }
  .wide { min-height: 48px; font-size: 15px; }
  .pause { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 12px; background: var(--ink-2); font-size: 14px; }
  .pause .grow { flex: 1; }
  .small { font-size: 12.5px; margin: 0; }
  .backdrop { position: fixed; inset: 0; z-index: 35; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 10px; padding: 16px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; }
  .ren { height: 48px; font-size: 16px; }
  .act { min-height: 50px; font-size: 15px; }
  .browse { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .top, .vtop { display: flex; align-items: center; gap: 8px; padding: 10px 10px 10px 6px; border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); flex: none; }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .search { margin: 10px 12px 0; height: 42px; font-size: 15px; }
  .list { list-style: none; margin: 0; padding: 0; }
  /* ana sayfadaki klasör listesi Ekip ekranıyla aynı tek çerçeveli kart */
  .pad > .list { border: 1px solid var(--line); border-radius: 14px; background: var(--ink-2); overflow: hidden; }
  .scroll { overflow: auto; flex: 1; -webkit-overflow-scrolling: touch; padding-bottom: 12px; }
  .list li + li { border-top: 1px solid var(--line); }
  .item { all: unset; box-sizing: border-box; width: 100%; min-height: 60px; display: grid; grid-template-columns: 28px minmax(0, 1fr) auto; gap: 12px; align-items: center; padding: 10px 16px; cursor: pointer; -webkit-tap-highlight-color: transparent; }
  .item:active { background: rgba(91, 140, 255, 0.1); }
  .ic { color: var(--accent); }
  .ic.file { color: var(--muted); }
  .txt { display: flex; flex-direction: column; min-width: 0; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12.5px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sub.off { color: var(--faint); }
  .chev { color: var(--faint); font-size: 22px; }
  .item.more { display: block; text-align: center; color: var(--accent-hi); font-size: 14px; }
  .err { color: var(--bad); }
  .viewer { position: fixed; inset: 0; z-index: 30; background: var(--ink); display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .vtop .nm { flex: 1; }
  .vbody { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; padding: 12px; }
  .vbody img, .vbody video { max-width: 100%; max-height: 100%; object-fit: contain; }
  .vbody audio { width: 100%; }
  .vbody pre { align-self: stretch; margin: 0; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, monospace; font-size: 12.5px; line-height: 1.55; flex: 1; }
  .prog { width: 80%; display: flex; flex-direction: column; gap: 8px; align-items: center; }
  .bar { width: 100%; height: 8px; border-radius: 999px; background: var(--ink-3); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.2s linear; }
  .center { text-align: center; max-width: 30ch; }
  .hidden { display: none; }
  .ups { list-style: none; margin: 0; padding: 4px 12px; border-bottom: 1px solid var(--line); max-height: 32vh; overflow: auto; }
  .ups li { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 10px; align-items: center; padding: 8px 4px; }
  .ups li + li { border-top: 1px solid var(--line); }
  .ups li.err .sub { color: var(--bad); white-space: normal; }
  .ups li.clear { display: flex; justify-content: flex-end; }
  .bar.small { height: 4px; margin-top: 6px; }
  .mini { min-height: 36px; padding: 0 12px; font-size: 13px; }
  .ok { color: var(--good, var(--accent)); font-size: 18px; padding: 0 8px; }
</style>
