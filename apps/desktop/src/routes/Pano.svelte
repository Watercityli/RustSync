<script lang="ts">
  import { api, ago, bytes, stateKey, transferProgress, type Commit, type FolderSize } from "../lib/api";
  import { app, pauseClock } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import Orb from "./Orb.svelte";
  import { t, i18n, yuzde } from "../lib/i18n.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const st = $derived(folder ? app.states[folder.id] : undefined);
  const others = $derived(app.team?.members.filter((m) => !m.me && (!folder || m.folders.includes(folder.id) || m.online === null)) ?? []);
  const onlineCount = $derived(others.filter((m) => m.online).length);

  const deadline = $derived(folder ? app.deadlines[folder.id] : undefined);
  const remaining = $derived(deadline ? Math.max(0, deadline - app.now) : null);
  const progress = $derived(folder && remaining !== null ? remaining / 1000 / (app.waitTotal[folder.id] || folder.debounce_secs) : null);

  let recent = $state<Commit[]>([]);
  let size = $state<FolderSize | null>(null);
  // Sadece durum türü değişince (ya da yeni bir senkron bitince) yenile. Önce her durum olayında
  // yeniliyordu; bekleme sırasında her dosya kaydında tüm klasör yeniden taranıyordu (boşuna CPU/disk).
  const refreshKey = $derived(stateKey(st));
  $effect(() => {
    const id = folder?.id;
    void refreshKey;
    if (!id) return;
    api.history(id, 8).then((h) => (recent = h)).catch(() => {});
    measure(id);
  });
  // Boyut ölçmek bütün klasörü ve geçmişi geziyor: yazarken birkaç saniyede bir değil, klasör
  // değişince ya da en az 30 saniye arayla ölç; atlanan ölçüm süre dolunca bir kere yapılır.
  let sizeFor = "";
  let sizeAt = 0;
  let sizeTimer: ReturnType<typeof setTimeout> | undefined;
  function measure(id: string) {
    const gap = Date.now() - sizeAt;
    if (id === sizeFor && gap < 30_000) {
      sizeTimer ??= setTimeout(() => {
        sizeTimer = undefined;
        if (folder?.id === id) measure(id);
      }, 30_000 - gap);
      return;
    }
    sizeFor = id;
    sizeAt = Date.now();
    api.folderSize(id).then((n) => folder?.id === id && (size = n)).catch(() => {});
  }
  $effect(() => () => clearTimeout(sizeTimer));
  const recentFiles = $derived(
    recent.flatMap((c) => c.changed.map((ch) => ({ ...ch, author: c.author, time: c.time }))).slice(0, 7),
  );

  const tr = $derived(folder ? app.transfers[folder.id] : undefined);
  // Aktarım sırasında ne kadarının bittiği (bilinmiyorsa null).
  const xfer = $derived(st?.type === "Syncing" ? transferProgress(tr) : null);
  const locks = $derived(folder ? (app.team?.locks ?? []).filter((l) => l.folder === folder.id) : []);

  // Kilitlenecek dosyayı seç: klasörün içinden olmalı.
  async function pickLock() {
    if (!folder) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ defaultPath: folder.path, multiple: false, title: t("Kilitlenecek dosyayı seç") });
    if (typeof picked !== "string") return;
    const norm = (p: string) => p.replaceAll("\\", "/").replace(/\/+$/, "");
    const root = norm(folder.path) + "/";
    const full = norm(picked);
    if (!full.toLowerCase().startsWith(root.toLowerCase())) {
      app.notify(t("Sadece bu klasörün içindeki dosyalar kilitlenebilir."), "error");
      return;
    }
    await app.lockFile(folder.id, full.slice(root.length));
  }
  const headline = $derived.by(() => {
    switch (st?.type) {
      case "Synced": return t("Her şey senkron");
      case "Idle": return t("Hazır");
      case "Waiting": return remaining !== null ? t("{n} sn sonra gönderilecek", { n: Math.ceil(remaining / 1000) }) : t("Değişiklik bekleniyor");
      case "Syncing": return tr && (tr.to_send || tr.received) ? t("Dosyalar aktarılıyor") : t("Değişiklikler aktarılıyor");
      case "Conflict": return t("{n} çakışma seni bekliyor", { n: st.conflicts.length });
      case "PeerConflict": return t("Bir üye çakışma çözüyor");
      case "PeerOffline": return others.length ? t("Ekipte çevrim içi kimse yok") : t("Bu klasörde henüz başka üye yok");
      case "Manual": return st.pending ? t("Gönderilmeyi bekleyen değişiklik var") : t("Otomatik senkron kapalı");
      case "Paused": return t("Senkron duraklatıldı");
      case "Pending": return t("{n} dosya kilitli", { n: st.paths.length });
      case "DiskFull": return t("Diskte yer kalmadı");
      case "Error": return t("Senkron yapılamadı");
      default: return t("Durum alınıyor");
    }
  });
  const detail = $derived.by(() => {
    switch (st?.type) {
      case "Syncing": {
        if (!tr) return "";
        const parts = [];
        if (tr.to_send) parts.push(t("Gönderilen {sent} / {total}", { sent: bytes(tr.sent), total: bytes(tr.to_send) }));
        if (tr.to_receive) parts.push(t("Alınan {got} / {total}", { got: bytes(Math.min(tr.received, tr.to_receive)), total: bytes(tr.to_receive) }));
        else if (tr.received) parts.push(t("Alınan {n}", { n: bytes(tr.received) }));
        return parts.join(", ");
      }
      case "Synced": return t("Son senkron {ago}.", { ago: ago(st.at) });
      case "Waiting": return t("Kaydetmeye devam ettikçe sayaç baştan başlar.");
      case "PeerOffline": return others.length ? t("Değişikliklerin burada saklanıyor, biri çevrim içi olunca kendiliğinden gidecek.") : t("Ekipten biri bu klasöre katılınca senkron başlar.");
      case "PeerConflict": return t("O çözünce senkron kendiliğinden devam edecek.");
      case "Conflict": return t("Aynı satırlar değiştirildi. Hangisinin kalacağını sen seç.");
      case "Manual": return t("Hiçbir şey kendiliğinden gidip gelmez. Hazır olduğunda Senkronla'ya bas.");
      case "Paused": return (st.until == null ? t("Sen sürdürene kadar") : t("Bitiş: {time}", { time: pauseClock(st.until) })) + ". " + (st.pending ? t("Değişikliklerin burada sürüm olarak saklanıyor, süre dolunca gidecek.") : t("Değişiklikler burada sürüm olarak saklanır, süre dolunca gider."));
      case "Pending": return t("Bir program bu dosyaları açık tutuyor: {paths}", { paths: st.paths.join(", ") });
      // Hiçbir dosyaya dokunulmadı; yer açılınca dakikada bir yeniden deneniyor. 64 MB, çekirdekteki güvenlik payı.
      case "DiskFull":
        return st.need
          ? t("Gelen değişiklikler için {need} gerekiyor, diskte {free} boş. Hiçbir dosyaya dokunulmadı; biraz yer açınca kendiliğinden devam eder.", { need: bytes(st.need + 64 * 1024 * 1024), free: bytes(st.free) })
          : t("Hiçbir dosya yarım kalmadı. Biraz yer açınca senkron kendiliğinden devam eder.");
      case "Error": return st.message;
      default: return "";
    }
  });
  const link = $derived(st?.type === "Syncing" ? "flow" : onlineCount === 0 ? "down" : "up");
  const kindLabel = { added: "{who} ekledi", modified: "{who} değiştirdi", deleted: "{who} sildi", renamed: "{who} taşıdı" } as const;
  const ext = (p: string) => (p.split("/").pop()?.split(".").pop() ?? "").slice(0, 4).toLowerCase();

  async function sync() {
    if (folder) await api.syncNow(folder.id);
  }
</script>

{#if folder}
  <!-- Özet: solda durum halkası (tıklayınca senkronlar), ortada durum, sağda bu klasördeki üyeler. -->
  <section class="hero panel">
    <Orb state={st} progress={xfer ?? progress} secs={folder ? app.secsLeft(folder.id) : null} onsync={sync} size={84} compact />
    <div class="hero-txt">
      <h2>{headline}</h2>
      {#if detail}<p class="muted">{detail}</p>{/if}
      {#if xfer !== null}
        <div class="xfer" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.floor(xfer * 100)} aria-label={t("Aktarım")}>
          <span class="xfer-track"><i style="width: {xfer * 100}%"></i></span>
          <span class="num">{yuzde(Math.floor(xfer * 100))}</span>
        </div>
      {/if}
      {#if st?.type === "Paused"}<button class="outline resume" onclick={() => app.resumeSync()}>{t("Senkronu sürdür")}</button>{/if}
    </div>
    <div class="peers" class:dim={link === "down"}>
      <span class="stack">
        <!-- Üst üste binen avatarlarda nokta komşuyu kesiyordu; çevrim dışı olan soluk (gri) görünsün yeter. -->
        {#each others.slice(0, 4) as m (m.id)}<span class="si" class:off={m.online !== true} title={m.name}><Avatar id={m.id} name={m.name} size={26} /></span>{/each}
      </span>
      <span class="peer-txt">
        <!-- sayı sen dahil; yandaki Klasör kartıyla aynı olsun diye (önce biri 2 biri 3 diyordu) -->
        <strong>{others.length ? (others.length === 1 ? others[0].name : t("{n} üye", { n: others.length + 1 })) : t("Sadece sen")}</strong>
        <span class="faint small">{others.length === 1 ? t(others[0].online ? "Çevrim içi" : "Çevrim dışı") : others.length ? t("{n} çevrim içi", { n: onlineCount + 1 }) : t("Henüz kimse yok")}</span>
      </span>
    </div>
  </section>

  <section class="grid">
    <div class="panel block">
      <div class="block-head">
        <h3>{t("Son değişiklikler")}</h3>
        <button class="link" onclick={() => (app.tab = "gecmis")}>{t("Tüm geçmiş")}</button>
      </div>
      {#if recentFiles.length === 0}
        <p class="muted small">{t("Henüz değişiklik yok. Klasörde bir dosyayı kaydettiğinde burada görünecek.")}</p>
      {:else}
        <ul class="files">
          {#each recentFiles as f}
            <li>
              <span class="chip {f.kind}">{ext(f.path) || "·"}</span>
              <span class="fname" title={f.path}>{f.path}</span>
              <span class="stats num">
                {#if f.additions !== null}{#if f.additions}<span class="add">+{f.additions}</span>{/if} {#if f.deletions}<span class="del">−{f.deletions}</span>{/if}{/if}
              </span>
              <span class="faint small meta">{t(kindLabel[f.kind], { who: f.author })}, {ago(f.time)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="panel block">
      <h3>{t("Klasör")}</h3>
      <dl>
        <dt>{t("Senkron")}</dt><dd>{folder.auto_sync ? t("Otomatik") : t("Elle")}</dd>
        <dt>{t("Dosyalar")}</dt><dd class="num" title={size ? t("{n} dosya", { n: size.files.toLocaleString(i18n.locale) }) : ""}>{size === null ? "…" : bytes(size.files_bytes)}</dd>
        <dt>{t("Dosya sayısı")}</dt><dd class="num">{size === null ? "…" : size.files.toLocaleString(i18n.locale)}</dd>
        <dt>{t("Geçmişin boyutu")}</dt><dd class="num">{size === null ? "…" : bytes(size.history_bytes)}</dd>
        <dt>{t("Üyeler")}</dt><dd class="num">{others.length + 1}</dd>
        <dt>{t("Bağlantı")}</dt><dd>{t("Şifreli")}</dd>
      </dl>
      {#if size && size.files_bytes + size.history_bytes > 0}
        {@const total = size.files_bytes + size.history_bytes}
        <div class="usage" role="img" aria-label={t("Dosyalar {a}, geçmiş {b}", { a: bytes(size.files_bytes), b: bytes(size.history_bytes) })}>
          <span class="u-files" style="width:{(size.files_bytes / total) * 100}%"></span>
          <span class="u-hist" style="width:{(size.history_bytes / total) * 100}%"></span>
        </div>
        <div class="legend faint small"><span><i class="u-files"></i>{t("Dosyalar")}</span><span><i class="u-hist"></i>{t("Geçmiş")}</span><span class="num">{bytes(total)}</span></div>
      {/if}
    </div>
  </section>

  <section class="panel block locks">
    <div class="block-head">
      <h3>{t("Kilitli dosyalar")}</h3>
      <button class="small" onclick={pickLock} disabled={!app.team}>
        <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="7" width="10" height="7" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
        {t("Dosya kilitle…")}
      </button>
    </div>
    {#if !locks.length}
      <p class="muted small">{t("Kilitli dosya yok. Bir dosyayı kilitleyince ekipteki diğerlerinde salt okunur olur; sen açana kadar kimse değiştiremez.")}</p>
    {:else}
      <ul class="lock-list">
        {#each locks as l (l.path)}
          <li>
            <svg class="lk" width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="7" width="10" height="7" rx="1.6" fill="currentColor" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
            <span class="fname" title={l.path}>{l.path}</span>
            <span class="faint small">{l.mine ? t("Sen kilitledin") : t("{name} kilitledi", { name: l.owner_name })}, {ago(Math.floor(l.at / 1000))}</span>
            {#if l.mine}
              <button class="small" onclick={() => app.unlockFile(l.folder, l.path)}>{t("Kilidi aç")}</button>
            {:else if app.team?.can_manage}
              <button class="small danger-txt" onclick={() => app.unlockFile(l.folder, l.path)}>{t("Zorla aç")}</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .hero { display: flex; align-items: center; gap: 22px; padding: 20px 24px; margin-bottom: 16px; }
  .hero-txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .hero-txt h2 { font-size: 21px; letter-spacing: -0.015em; font-weight: 600; font-variation-settings: "opsz" 36, "wdth" 96; }
  .hero-txt p { font-size: 13.5px; }
  .peers { display: flex; align-items: center; gap: 12px; padding-left: 22px; border-left: 1px solid var(--line); transition: opacity 300ms; }
  .peers.dim { opacity: 0.5; }
  .peer-txt { display: flex; flex-direction: column; gap: 2px; }
  .peer-txt strong { font-family: var(--display); font-weight: 600; font-size: 14px; white-space: nowrap; }
  .stack { display: flex; align-items: center; }
  .si { margin-left: -7px; border-radius: 50%; box-shadow: 0 0 0 2px var(--ink-2); }
  .si:first-child { margin-left: 0; }
  .si.off :global(.av) { filter: saturate(0.25) brightness(0.6); }
  .grid { display: grid; grid-template-columns: minmax(0, 1.6fr) minmax(250px, 1fr); gap: 16px; }
  .block { padding: 18px 20px; display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .block-head { display: flex; justify-content: space-between; align-items: baseline; }
  .link { border: 0; background: transparent; padding: 0; color: var(--accent); font-size: 13px; }
  .link:hover { color: var(--accent-hi); background: transparent !important; }
  .files { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .files li { display: grid; grid-template-columns: auto 1fr auto; grid-template-rows: auto auto; column-gap: 12px; align-items: center; padding: 9px 0; border-top: 1px solid var(--line); }
  .files li:first-child { border-top: 0; padding-top: 0; }
  .files .chip { grid-row: span 2; }
  .fname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13.5px; font-weight: 500; }
  .stats { font-size: 12.5px; font-weight: 600; text-align: right; }
  .meta { grid-column: 2 / 4; }
  .add { color: var(--ok); }
  .locks { margin-top: 16px; }
  .locks .small { display: inline-flex; align-items: center; gap: 6px; }
  .lock-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .lock-list li { display: grid; grid-template-columns: auto minmax(0, 1fr) auto auto; gap: 12px; align-items: center; padding: 9px 0; border-top: 1px solid var(--line); }
  .lock-list li:first-child { border-top: 0; }
  .lk { color: var(--accent-hi); }
  .danger-txt { color: var(--bad); }
  .usage { display: flex; height: 8px; border-radius: 999px; overflow: hidden; background: var(--ink); border: 1px solid var(--line); }
  .usage span { display: block; height: 100%; }
  .u-files { background: var(--accent); }
  .u-hist { background: var(--violet); }
  .legend { display: flex; gap: 14px; align-items: center; }
  .legend span { display: inline-flex; align-items: center; gap: 6px; }
  .legend .num { margin-left: auto; }
  .legend i { width: 8px; height: 8px; border-radius: 2px; display: inline-block; }
  .del { color: var(--bad); }
  .chip { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; font-size: 10px; font-weight: 700; letter-spacing: 0.02em; color: var(--muted); background: var(--ink-3); border: 1px solid var(--line); }
  .chip.added { color: var(--ok); border-color: rgba(95, 211, 160, 0.3); }
  .chip.deleted { color: var(--bad); border-color: rgba(255, 125, 115, 0.3); }
  .chip.modified { color: var(--accent); border-color: rgba(91, 140, 255, 0.3); }
  .chip.renamed { color: var(--signal); }
  .small { font-size: 12px; }
  dl { margin: 0; display: grid; grid-template-columns: auto 1fr; gap: 0; }
  dt, dd { padding: 10px 0; border-top: 1px solid var(--line); }
  dt:first-of-type, dd:first-of-type { border-top: 0; padding-top: 2px; }
  dt { color: var(--muted); white-space: nowrap; }
  dd { margin: 0; text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; font-weight: 500; }
  @media (max-width: 1100px) { .grid { grid-template-columns: 1fr; } }
  @media (max-width: 820px) { .peers { display: none; } }
  .xfer { display: flex; align-items: center; gap: 10px; width: min(420px, 100%); margin-top: 8px; }
  .xfer-track { flex: 1; height: 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.07); overflow: hidden; }
  .xfer-track i { display: block; height: 100%; border-radius: 999px; background: linear-gradient(90deg, var(--accent), var(--signal)); transition: width 300ms ease; }
  .xfer .num { font-size: 12px; font-weight: 650; color: var(--signal); min-width: 38px; text-align: right; }
  .resume { margin-top: 8px; align-self: flex-start; }
</style>
