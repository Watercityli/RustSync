<script lang="ts">
  // Telefonda senkronlanan bir klasör: dosyalar telefonda duruyor, bilgisayardaki gibi gezilir, açılır,
  // eklenir, silinir; geçmiş, çakışmalar ve "telefona inenler" de burada. Senkronu motor yapıyor; bu ekran
  // sadece dosya sistemine dokunuyor, değişikliği motor görüp herkese gönderiyor.
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, isText, mime, upLocked, type BrowseEntry, type ConflictItem, type LocalFolder } from "./api";
  import { m } from "./state.svelte";
  import { canOpenFiles, openWith, shareFile } from "./android";
  import Gecmis from "./Gecmis.svelte";
  import PhoneSelect from "./PhoneSelect.svelte";
  import Silinenler from "./Silinenler.svelte";
  import LinkSheet from "./LinkSheet.svelte";
  import CoEdit from "./CoEdit.svelte";

  // initDir/initFile: aramadan gelince o klasör açılır, dosya da hemen gösterilir.
  let { lf, onback, initDir = "", initFile = null }: { lf: LocalFolder; onback: () => void; initDir?: string; initFile?: string | null } = $props();

  // svelte-ignore state_referenced_locally
  let dir = $state(initDir);
  let entries = $state<BrowseEntry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let filter = $state("");
  let seq = 0;
  const crumbs = $derived(dir ? dir.split("/") : []);
  const shown = $derived(entries.filter((e) => !e.ignored && (!filter || e.name.toLocaleLowerCase("tr").includes(filter.toLocaleLowerCase("tr")))));
  const STEP = 200;
  let limit = $state(STEP);

  async function load() {
    const my = ++seq;
    loading = true;
    error = null;
    try {
      const v = await api.browse(lf.id, dir);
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
  function cd(d: string) {
    dir = d;
    filter = "";
    limit = STEP;
    load();
  }
  function up() {
    if (!dir) return onback();
    cd(crumbs.slice(0, -1).join("/"));
  }
  load().then(() => {
    const e = initFile ? entries.find((x) => x.path === initFile) : null;
    if (e) view(e);
  });
  // Senkron bitince ya da dosya gelince açık klasör tazelensin.
  let lastTick = m.changedTick;
  $effect(() => {
    if (m.changedTick !== lastTick) {
      lastTick = m.changedTick;
      load();
    }
  });

  // --- Durum ---
  const st = $derived(lf.state);
  function stateText(): string {
    if (m.paused) return m.paused.until ? t("Duraklatıldı · {time}'e kadar", { time: new Date(m.paused.until * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" }) }) : t("Duraklatıldı");
    switch (st?.type) {
      case "Syncing": return t("Senkronlanıyor…");
      case "Synced": return t("Senkron tamam");
      case "Waiting": return t("Değişiklik var, birazdan gönderilecek");
      case "PeerOffline": return t("Ekipte bu klasörü tutan kimse çevrim içi değil");
      case "Conflict": return t("Çakışma var");
      case "Manual": return st.pending ? t("Otomatik senkron kapalı · bekleyen değişiklik var") : t("Otomatik senkron kapalı");
      case "Paused": return t("Duraklatıldı");
      case "WaitingWifi": return st.pending ? t("Wi-Fi bekleniyor, gönderilmedi") : t("Wi-Fi bekleniyor");
      case "DiskFull": return t("Telefonda yer yok; yer açılınca kendiliğinden sürer ({size} gerekiyor)", { size: bytes(st.need) });
      case "Error": return st.message;
      default: return t("Hazır");
    }
  }
  const bad = $derived(st?.type === "Error" || st?.type === "DiskFull" || st?.type === "Conflict");

  // --- Çakışmalar: telefonda dosya başına seçim (satır satır birleştirme bilgisayarda) ---
  let conflicts = $state<ConflictItem[]>([]);
  $effect(() => {
    if (st?.type === "Conflict") api.conflicts(lf.id).then((c) => (conflicts = c)).catch(() => {});
    else conflicts = [];
  });
  let choices = $state<Record<string, "mine" | "theirs" | "both">>({});
  async function resolve() {
    const list = conflicts.map((c) => [c.path, choices[c.path]] as [string, "mine" | "theirs" | "both"]);
    if (list.some(([, c]) => !c)) return m.notify(t("Her dosya için bir seçim yap."), "error");
    try {
      await api.resolve(lf.id, list);
      choices = {};
      m.notify(t("Çakışma çözüldü; sonuç ekibe gidiyor."));
    } catch (e) {
      m.notify(String(e), "error");
    }
  }

  // --- Dosya açma ---
  let open = $state<{ e: BrowseEntry; url: string | null; text: string | null; kind: string; path: string; err: string | null } | null>(null);
  async function view(e: BrowseEntry) {
    const media = mime(e.name).split("/")[0];
    const kind = ["image", "video", "audio"].includes(media) ? media : isText(e.name) && (e.size ?? 0) <= 2 * 1024 * 1024 ? "text" : "other";
    try {
      const path = await api.localPath(lf.id, e.path);
      open = { e, url: null, text: null, kind, path, err: null };
      if (kind === "text") open.text = new TextDecoder().decode(await api.localRead(lf.id, e.path));
      else if (kind !== "other") open.url = convertFileSrc(path);
    } catch (err) {
      m.notify(String(err), "error");
    }
  }
  function withApp(path: string, name: string) {
    if (!openWith(path, mime(name))) m.notify(t("Bu dosyayı açacak bir uygulama bulunamadı."), "error");
  }

  // --- Dosya işlemleri ---
  let sheet = $state<BrowseEntry | null>(null);
  // Dosya kilitleri (bilgisayardaki gibi): kilitli dosya diğerlerinde salt okunur.
  const lockOf = (p: string) => m.team?.locks?.find((l) => l.folder === lf.id && l.path === p);
  async function toggleLock(e: BrowseEntry) {
    const l = lockOf(e.path);
    sheet = null;
    try {
      if (l) await api.unlock(lf.id, e.path);
      else await api.lock(lf.id, e.path);
      await m.refresh();
      m.notify(l ? t("Kilit açıldı.") : t("{name} kilitlendi; diğerlerinde salt okunur.", { name: e.name }));
    } catch (err) {
      m.notify(String(err), "error");
    }
  }
  let confirmDel = $state(false);
  let renaming = $state<string | null>(null);
  let history = $state<{ path: string | null } | null>(null);
  let select = $state(false);
  let deleted = $state(false);
  // Hariç tutulanlar: bilgisayardaki gibi .gitignore biçiminde kurallar, ekipteki herkes için.
  let ignoreText = $state<string | null>(null);
  async function openIgnore() {
    menu = false;
    ignoreText = await api.getIgnore(lf.id).catch(() => "");
  }
  async function saveIgnore() {
    try {
      await api.setIgnore(lf.id, ignoreText ?? "");
      m.notify(t("Kurallar kaydedildi; ekipteki herkese gidiyor."));
      ignoreText = null;
      load();
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  let menu = $state(false);
  // Tek seferlik bağlantı: dosya verilirse oluştur, "list" ise gönderilenler.
  let linkFor = $state<BrowseEntry | "list" | null>(null);
  // Birlikte düzenlenen dosyanın yolu (metin dosyaları).
  let coedit = $state<string | null>(null);
  let confirmLeave = $state(false);
  let deleteCopy = $state(false);

  async function del(e: BrowseEntry) {
    if (!confirmDel) {
      confirmDel = true;
      return;
    }
    sheet = null;
    try {
      await api.del(lf.id, e.path);
      m.notify(t("{name} silindi. Geçmişte duruyor, istersen geri getirebilirsin.", { name: e.name }));
      load();
    } catch (err) {
      m.notify(String(err), "error");
    }
  }
  async function doRename(e: BrowseEntry) {
    const n = (renaming ?? "").trim();
    sheet = null;
    renaming = null;
    if (!n || n === e.name) return;
    try {
      await api.rename(lf.id, e.path, n);
      load();
    } catch (err) {
      m.notify(String(err), "error");
    }
  }
  let newDirName = $state<string | null>(null);
  async function makeDir() {
    const n = (newDirName ?? "").trim();
    newDirName = null;
    if (!n) return;
    try {
      await api.newDir(lf.id, dir, n);
      load();
    } catch (err) {
      m.notify(String(err), "error");
    }
  }

  // --- Telefondan dosya ekleme (galeri, dosyalar...) ---
  type Add = { key: number; file: File; dir: string; phase: "wait" | "prep" | "done" | "err" | "cancel"; got: number; err: string | null };
  let adds = $state<Add[]>([]);
  let addKey = 0;
  let running = false;
  let picker: HTMLInputElement | undefined = $state();
  const PART = 1024 * 1024;
  function pick(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement;
    const files = Array.from(input.files ?? []);
    input.value = "";
    adds = adds.filter((a) => a.phase === "wait" || a.phase === "prep");
    for (const file of files) adds.push({ key: ++addKey, file, dir, phase: "wait", got: 0, err: null });
    run();
  }
  async function run() {
    if (running) return;
    running = true;
    try {
      for (;;) {
        const a = adds.find((x) => x.phase === "wait");
        if (!a) break;
        await upLocked(() => addOne(a));
        if (a.phase === "done" && a.dir === dir) load();
      }
    } finally {
      running = false;
    }
  }
  async function addOne(a: Add) {
    try {
      a.phase = "prep";
      await api.upBegin(a.file.size);
      for (let off = 0; off < a.file.size; off += PART) {
        if (a.phase !== "prep") return;
        a.got = await api.upPart(new Uint8Array(await a.file.slice(off, off + PART).arrayBuffer()));
      }
      if (a.phase !== "prep") return;
      await api.addFile(lf.id, a.dir, a.file.name || "dosya");
      a.phase = "done";
    } catch (e) {
      if (a.phase === "cancel") return;
      a.phase = "err";
      a.err = String(e);
    }
  }
  function cancelAdd(a: Add) {
    if (a.phase === "prep") api.upCancel().catch(() => {});
    a.phase = "cancel";
  }
  const shownAdds = $derived(adds.filter((a) => a.phase !== "cancel"));
  const pctOf = (a: Add) => (a.file.size ? Math.floor((a.got / a.file.size) * 100) : 100);

  // --- Klasör menüsü ---
  async function syncNow() {
    menu = false;
    await api.syncNow(lf.id).catch((e) => m.notify(String(e), "error"));
  }
  // Mobil veride elle senkron: önce bilgisayara "ne kadar inecek" diye soruyoruz, boyutu söyleyip onay alıyoruz.
  async function syncMobile() {
    menu = false;
    let text: string;
    try {
      const [b, n] = await api.pendingDownload(lf.id);
      if (b === 0) return syncNow();
      text = t("Mobil veride {size} inecek ({n} dosya). İndirilsin mi?", { size: bytes(b), n });
    } catch {
      text = t("Mobil veride senkronlansın mı? İnecek boyut öğrenilemedi (bilgisayar açık değil ya da eski sürüm).");
    }
    if (await m.ask(text, t("İndir"))) await syncNow();
  }
  async function toggleAuto() {
    menu = false;
    try {
      await api.setAutoSync(lf.id, !lf.auto_sync);
      await m.loadFolders();
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  async function leave() {
    try {
      await api.leaveFolder(lf.id, deleteCopy);
      await m.loadFolders();
      await m.refresh();
      m.notify(deleteCopy ? t("Klasör telefondan kaldırıldı ve kopyası silindi. Ekipte hiçbir şey silinmedi.") : t("Klasör telefonda senkronlanmıyor. Ekipte hiçbir şey silinmedi."));
      onback();
    } catch (e) {
      m.notify(String(e), "error");
    }
  }

  // Android geri tuşu: önce açık pencere, sonra üst klasör.
  $effect(() => {
    const onPop = (ev: Event) => {
      if (history || select || deleted || coedit) return; // onlar kendi geri tuşlarını dinliyor
      if (linkFor) linkFor = null;
      else if (open) open = null;
      else if (sheet) sheet = null;
      else if (menu) menu = false;
      else up();
      ev.preventDefault();
    };
    window.addEventListener("rustsync-back", onPop);
    return () => window.removeEventListener("rustsync-back", onPop);
  });
</script>

<section class="browse">
  <div class="top">
    <button class="back" onclick={up} aria-label={t("Geri")}>‹</button>
    <div class="where">
      <span class="nm">{crumbs.length ? crumbs[crumbs.length - 1] : lf.name}</span>
      <span class="sub" class:bad>{crumbs.length ? `${lf.name}/${crumbs.slice(0, -1).join("/")}` : stateText()}</span>
    </div>
    {#if m.canEdit}
      <button class="back" onclick={() => picker?.click()} aria-label={t("Bu klasöre dosya ekle")} title={t("Bu klasöre dosya ekle")}>
        <svg width="22" height="22" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
      </button>
    {/if}
    <button class="back" onclick={() => (menu = true)} aria-label={t("Klasör işlemleri")}>⋯</button>
    <input bind:this={picker} class="hidden" type="file" multiple onchange={pick} />
  </div>

  {#if !m.canEdit}
    <p class="viewer">{t("İzleyicisin: dosyalara bakabilirsin, değiştiremezsin.")}</p>
  {/if}
  {#if conflicts.length}
    <div class="conf">
      <p><b>{t("Aynı dosyalar iki yerde değişti.")}</b> {t("Her dosya için hangisinin kalacağını seç. Satır satır birleştirmek için bilgisayarı kullan.")}</p>
      {#each conflicts as c (c.path)}
        <div class="crow">
          <span class="nm">{c.path}</span>
          <div class="seg">
            <button class:on={choices[c.path] === "mine"} onclick={() => (choices[c.path] = "mine")}>{t("Benimki")}</button>
            <button class:on={choices[c.path] === "theirs"} onclick={() => (choices[c.path] = "theirs")}>{t("Onunki")}</button>
            <button class:on={choices[c.path] === "both"} onclick={() => (choices[c.path] = "both")}>{t("İkisi de")}</button>
          </div>
        </div>
      {/each}
      <button class="primary" onclick={resolve}>{t("Uygula")}</button>
    </div>
  {/if}

  {#if shownAdds.length}
    <ul class="ups">
      {#each shownAdds as a (a.key)}
        <li class:err={a.phase === "err"}>
          <span class="txt">
            <span class="nm">{a.file.name}</span>
            <span class="sub">{#if a.phase === "wait"}{t("Sırada")}{:else if a.phase === "prep"}{t("Ekleniyor · {p}%", { p: String(pctOf(a)) })}{:else if a.phase === "done"}{t("Eklendi; senkronla herkese gidiyor")}{:else}{a.err}{/if}</span>
          </span>
          {#if a.phase === "wait" || a.phase === "prep"}<button class="mini" onclick={() => cancelAdd(a)} aria-label={t("Vazgeç")}>✕</button>{:else if a.phase === "done"}<span class="ok">✓</span>{/if}
        </li>
      {/each}
      {#if !adds.some((a) => a.phase === "wait" || a.phase === "prep")}<li class="clear"><button class="mini" onclick={() => (adds = [])}>{t("Listeyi temizle")}</button></li>{/if}
    </ul>
  {/if}

  {#if entries.length > 12}<input class="search" placeholder={t("Bu klasörde ara")} bind:value={filter} />{/if}
  {#if error}
    <div class="pad"><p class="err">{error}</p><button onclick={load}>{t("Tekrar dene")}</button></div>
  {:else if loading && !entries.length}
    <p class="pad muted">{t("Yükleniyor…")}</p>
  {:else if !shown.length}
    <p class="pad muted">{filter ? t("Eşleşen dosya yok.") : t("Bu klasör boş. Sağ üstteki + ile telefondan dosya ekleyebilirsin.")}</p>
  {:else}
    <ul class="list scroll">
      {#each shown.slice(0, limit) as e (e.path)}
        <li>
          <button class="item" onclick={() => (e.is_dir ? cd(e.path) : view(e))} oncontextmenu={(ev) => { ev.preventDefault(); sheet = e; confirmDel = false; }}>
            {#if e.is_dir}
              <svg class="ic" width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4h5l1.5 1.5h6.5v8h-13z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
            {:else}
              <svg class="ic file" width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.5h5.5L13 5v9.5H4z M9.5 1.5V5H13" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" /></svg>
            {/if}
            <span class="txt"><span class="nm">{#if lockOf(e.path)}🔒 {/if}{e.name}</span>{#if !e.is_dir && e.size !== null}<span class="sub">{bytes(e.size)}{#if lockOf(e.path)} · {t("{name} kilitledi", { name: lockOf(e.path)!.mine ? t("Sen") : lockOf(e.path)!.owner_name })}{/if}</span>{/if}</span>
            <span class="more" role="button" tabindex="-1" aria-label={t("Dosya işlemleri")} onclick={(ev) => { ev.stopPropagation(); sheet = e; confirmDel = false; renaming = null; }} onkeydown={() => {}}>⋯</span>
          </button>
        </li>
      {/each}
      {#if shown.length > limit}
        <li><button class="item moreb" onclick={() => (limit += STEP * 3)}>{t("{n} dosya daha göster", { n: String(shown.length - limit) })}</button></li>
      {/if}
    </ul>
  {/if}
</section>

{#if open}
  <div class="viewer" role="dialog" aria-modal="true" aria-label={open.e.name}>
    <div class="vtop">
      <button class="back" onclick={() => (open = null)} aria-label={t("Kapat")}>✕</button>
      <span class="nm">{open.e.name}</span>
      {#if canOpenFiles()}<button class="mini" onclick={() => open && withApp(open.path, open.e.name)}>{t("Birlikte aç")}</button>{/if}
    </div>
    <div class="vbody">
      {#if open.kind === "image" && open.url}
        <img src={open.url} alt={open.e.name} />
      {:else if open.kind === "video" && open.url}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src={open.url} controls playsinline></video>
      {:else if open.kind === "audio" && open.url}
        <audio src={open.url} controls></audio>
      {:else if open.text !== null}
        <pre>{open.text}</pre>
      {:else}
        <p class="muted center">{t("Bu dosya türü uygulamanın içinde açılmıyor.")}</p>
        {#if canOpenFiles()}<button class="primary" onclick={() => open && withApp(open.path, open.e.name)}>{t("Başka uygulamayla aç")}</button>{/if}
      {/if}
    </div>
  </div>
{/if}

{#if coedit}
  {#key coedit}<CoEdit folder={lf.id} path={coedit} onclose={() => (coedit = null)} />{/key}
{/if}

{#if linkFor}
  <LinkSheet folder={lf.id} entry={linkFor === "list" ? null : linkFor} onclose={() => (linkFor = null)} />
{/if}

{#if sheet}
  {@const e = sheet}
  <div class="backdrop" role="presentation" onclick={() => (sheet = null)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && (sheet = null)}>
      <span class="grip" aria-hidden="true"></span>
      <b class="sh-t">{e.name}</b>
      {#if renaming !== null}
        <input class="ren" bind:value={renaming} maxlength="200" onkeydown={(ev) => ev.key === "Enter" && doRename(e)} />
        <button class="act primary" onclick={() => doRename(e)}>{t("Kaydet")}</button>
      {:else}
        {#if !e.is_dir && canOpenFiles()}
          <button class="act" onclick={async () => { sheet = null; withApp(await api.localPath(lf.id, e.path), e.name); }}>{t("Başka uygulamayla aç")}</button>
          <button class="act" onclick={async () => { sheet = null; shareFile(await api.localPath(lf.id, e.path), mime(e.name)); }}>{t("Paylaş")}</button>
        {/if}
        {#if !e.is_dir && isText(e.name)}<button class="act" onclick={() => { sheet = null; coedit = e.path; }}>{m.canEdit ? t("Birlikte düzenle") : t("Canlı bak")}</button>{/if}
        {#if !e.is_dir}<button class="act" onclick={() => { sheet = null; linkFor = e; }}>{t("Bağlantıyla gönder")}</button>{/if}
        {#if !e.is_dir}<button class="act" onclick={() => { sheet = null; history = { path: e.path }; }}>{t("Sürüm geçmişi")}</button>{/if}
        {#if !e.is_dir}
          {@const l = lockOf(e.path)}
          {#if !l}<button class="act" onclick={() => toggleLock(e)}>{t("Kilitle")}</button>
          {:else if l.mine}<button class="act" onclick={() => toggleLock(e)}>{t("Kilidi aç")}</button>
          {:else if m.team?.can_manage}<button class="act" onclick={() => toggleLock(e)}>{t("Zorla aç ({name} kilitledi)", { name: l.owner_name })}</button>{/if}
        {/if}
        <button class="act" onclick={() => (renaming = e.name)}>{t("Yeniden adlandır")}</button>
        <button class="act bad" onclick={() => del(e)}>{confirmDel ? t("Emin misin? Herkeste silinir") : t("Sil")}</button>
      {/if}
      <button class="act" onclick={() => (sheet = null)}>{t("Vazgeç")}</button>
    </div>
  </div>
{/if}

{#if menu}
  <div class="backdrop" role="presentation" onclick={() => { menu = false; confirmLeave = false; }}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && (menu = false)}>
      <span class="grip" aria-hidden="true"></span>
      <b class="sh-t">{lf.name}</b>
      {#if confirmLeave}
        <p class="muted">{t("Bu klasör telefonda senkronlanmaz. Ekipte ve diğer cihazlarda hiçbir şey silinmez.")}</p>
        <label class="chk"><input type="checkbox" bind:checked={deleteCopy} /> {t("Telefondaki kopyayı da sil (yer açar)")}</label>
        <button class="act bad" onclick={leave}>{t("Telefonda senkronu bırak")}</button>
        <button class="act" onclick={() => (confirmLeave = false)}>{t("Vazgeç")}</button>
      {:else}
        {#if m.net.metered && st?.type === "WaitingWifi"}
          <button class="act" onclick={syncMobile}>{t("Mobil veriyle senkronla")}</button>
        {:else}
          <button class="act" onclick={syncNow}>{t("Şimdi senkronla")}</button>
        {/if}
        {#if m.canEdit}<button class="act" onclick={() => { menu = false; newDirName = ""; }}>{t("Yeni klasör")}</button>{/if}
        <button class="act" onclick={() => { menu = false; history = { path: null }; }}>{t("Klasör geçmişi")}</button>
        <button class="act" onclick={() => { menu = false; deleted = true; }}>{t("Silinenler")}</button>
        <button class="act" onclick={() => { menu = false; select = true; }}>{t("Bu telefona inenler")}</button>
        <button class="act" onclick={() => { menu = false; linkFor = "list"; }}>{t("Gönderdiğin bağlantılar")}</button>
        <button class="act" onclick={openIgnore}>{t("Hariç tutulanlar")}</button>
        <button class="act" onclick={toggleAuto}>{lf.auto_sync ? t("Otomatik senkronu kapat") : t("Otomatik senkronu aç")}</button>
        <button class="act bad" onclick={() => (confirmLeave = true)}>{t("Telefonda senkronu bırak")}</button>
      {/if}
    </div>
  </div>
{/if}

{#if newDirName !== null}
  <div class="backdrop" role="presentation" onclick={() => (newDirName = null)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && (newDirName = null)}>
      <span class="grip" aria-hidden="true"></span>
      <b class="sh-t">{t("Yeni klasör")}</b>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="ren" bind:value={newDirName} maxlength="120" autofocus onkeydown={(ev) => ev.key === "Enter" && makeDir()} />
      <button class="act primary" onclick={makeDir}>{t("Oluştur")}</button>
    </div>
  </div>
{/if}

{#if history}<Gecmis folderId={lf.id} path={history.path} onclose={() => { history = null; load(); }} />{/if}
{#if ignoreText !== null}
  <div class="backdrop" role="presentation" onclick={() => (ignoreText = null)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && (ignoreText = null)}>
      <span class="grip" aria-hidden="true"></span>
      <b class="sh-t">{t("Hariç tutulanlar")}</b>
      <p class="muted">{t("Her satır bir kural: *.tmp, build/, gizli.txt gibi. Bu dosyalar kimseyle senkronlanmaz.")}</p>
      <textarea class="ign" bind:value={ignoreText} spellcheck="false" autocapitalize="off"></textarea>
      <button class="act primary" onclick={saveIgnore}>{t("Kaydet")}</button>
    </div>
  </div>
{/if}
{#if deleted}<Silinenler folderId={lf.id} onclose={() => { deleted = false; load(); }} />{/if}
{#if select}<PhoneSelect folderId={lf.id} onclose={() => { select = false; load(); }} />{/if}

<style>
  .viewer { margin: 8px 12px 0; padding: 10px 12px; border-radius: 12px; font-size: 13.5px; color: #a8e6cf; background: rgba(61, 220, 151, 0.08); border: 1px solid rgba(61, 220, 151, 0.3); }
  .browse { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .top, .vtop { display: flex; align-items: center; gap: 6px; padding: 10px 8px 10px 6px; border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); flex: none; display: grid; place-items: center; }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .pad { padding: 16px; display: flex; flex-direction: column; gap: 12px; }
  .search { margin: 10px 12px 0; height: 42px; font-size: 15px; }
  .list { list-style: none; margin: 0; padding: 0; }
  .scroll { overflow: auto; flex: 1; -webkit-overflow-scrolling: touch; padding-bottom: 12px; }
  .list li + li { border-top: 1px solid var(--line); }
  .item { all: unset; box-sizing: border-box; width: 100%; min-height: 60px; display: grid; grid-template-columns: 28px minmax(0, 1fr) auto; gap: 12px; align-items: center; padding: 10px 6px 10px 16px; cursor: pointer; -webkit-tap-highlight-color: transparent; }
  .item:active { background: rgba(91, 140, 255, 0.1); }
  .item.moreb { display: block; text-align: center; color: var(--accent-hi); font-size: 14px; }
  .more { width: 40px; height: 40px; display: grid; place-items: center; color: var(--muted); font-size: 20px; }
  .ic { color: var(--accent); }
  .ic.file { color: var(--muted); }
  .txt { display: flex; flex-direction: column; min-width: 0; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12.5px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sub.bad { color: var(--warn, #fb923c); }
  .err { color: var(--bad); }
  .hidden { display: none; }
  .conf { margin: 10px 12px 0; padding: 12px; border-radius: 12px; border: 1px solid rgba(251, 146, 60, 0.45); background: rgba(251, 146, 60, 0.07); display: flex; flex-direction: column; gap: 10px; }
  .conf p { margin: 0; font-size: 13.5px; line-height: 1.5; }
  .crow { display: flex; flex-direction: column; gap: 6px; }
  .seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 3px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); }
  .seg button { min-height: 0; height: 34px; border: 0; background: transparent; font-size: 13.5px; }
  .seg button.on { color: #fff; background: var(--accent); }
  .ups { list-style: none; margin: 0; padding: 4px 12px; border-bottom: 1px solid var(--line); max-height: 30vh; overflow: auto; }
  .ups li { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 10px; align-items: center; padding: 8px 4px; }
  .ups li + li { border-top: 1px solid var(--line); }
  .ups li.err .sub { color: var(--bad); white-space: normal; }
  .ups li.clear { display: flex; justify-content: flex-end; }
  .mini { min-height: 36px; padding: 0 12px; font-size: 13px; }
  .ok { color: var(--ok, var(--accent)); font-size: 18px; padding: 0 8px; }
  .viewer { position: fixed; inset: 0; z-index: 30; background: var(--ink); display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .vtop .nm { flex: 1; }
  .vbody { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; padding: 12px; }
  .vbody img, .vbody video { max-width: 100%; max-height: 100%; object-fit: contain; }
  .vbody audio { width: 100%; }
  .vbody pre { align-self: stretch; margin: 0; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, monospace; font-size: 12.5px; line-height: 1.55; flex: 1; }
  .center { text-align: center; max-width: 30ch; }
  .backdrop { position: fixed; inset: 0; z-index: 35; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 8px; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; }
  .sheet p { margin: 0; font-size: 13.5px; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); margin-bottom: 4px; }
  .sh-t { padding: 2px 2px 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .act { min-height: 50px; font-size: 15px; }
  .act.bad { color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
  .ren { height: 48px; font-size: 16px; }
  .ign { min-height: 180px; font-family: ui-monospace, monospace; font-size: 14px; padding: 10px; border-radius: 10px; }
  .chk { display: flex; align-items: center; gap: 10px; font-size: 14px; min-height: 44px; }
  .chk input { width: 20px; height: 20px; accent-color: var(--accent); }
</style>
