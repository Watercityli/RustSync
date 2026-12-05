<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, ago, bytes, type Commit } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Icon from "../lib/Icon.svelte";
  import Orb from "./Orb.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const st = $derived(folder ? app.states[folder.id] : undefined);
  const peer = $derived(app.settings?.peer_name ?? "Arkadaşın");

  // Geri sayım saati sadece sayaç varken çalışır (boşta zamanlayıcı yok).
  let now = $state(Date.now());
  const deadline = $derived(folder ? app.deadlines[folder.id] : undefined);
  $effect(() => {
    if (!deadline) return;
    now = Date.now();
    const t = setInterval(() => (now = Date.now()), 250);
    return () => clearInterval(t);
  });
  const remaining = $derived(deadline ? Math.max(0, deadline - now) : null);
  const progress = $derived(folder && remaining !== null ? remaining / 1000 / (app.waitTotal[folder.id] || folder.debounce_secs) : null);

  let recent = $state<Commit[]>([]);
  let size = $state<number | null>(null);
  $effect(() => {
    const id = folder?.id;
    st; // durum değişince yenile
    if (!id) return;
    api.history(id, 6).then((h) => (recent = h));
    api.repoSize(id).then((n) => (size = n));
  });
  const recentFiles = $derived(
    recent.flatMap((c) => c.changed.map((ch) => ({ ...ch, author: c.author, time: c.time }))).slice(0, 6),
  );

  const headline = $derived.by(() => {
    switch (st?.type) {
      case "Synced": return "Her şey senkron";
      case "Idle": return "Hazır";
      case "Waiting": return remaining !== null ? `${Math.ceil(remaining / 1000)} sn sonra gönderilecek` : "Değişiklik bekleniyor";
      case "Syncing": return `${peer} ile değişiklikler aktarılıyor`;
      case "Conflict": return `${st.conflicts.length} çakışma seni bekliyor`;
      case "PeerConflict": return `${peer} bir çakışmayı çözüyor`;
      case "PeerOffline": return `${peer} çevrim dışı`;
      case "Pending": return `${st.paths.length} dosya kilitli`;
      case "Error": return "Senkron yapılamadı";
      default: return "Durum alınıyor";
    }
  });
  const detail = $derived.by(() => {
    switch (st?.type) {
      case "Synced": return `Son senkron ${ago(st.at)}.`;
      case "Waiting": return "Kaydetmeye devam ettikçe sayaç baştan başlar.";
      case "PeerOffline": return "Değişikliklerin burada saklanıyor, bilgisayarı açılınca kendiliğinden gidecek.";
      case "PeerConflict": return "O çözünce senkron kendiliğinden devam edecek.";
      case "Conflict": return "İkiniz aynı satırları değiştirdiniz. Hangisinin kalacağını sen seç.";
      case "Pending": return `Bir program bu dosyaları açık tutuyor: ${st.paths.join(", ")}`;
      case "Error": return st.message;
      default: return "";
    }
  });
  const link = $derived(st?.type === "Syncing" ? "flow" : st?.type === "PeerOffline" || app.peerOnline === false ? "down" : "up");

  async function sync() {
    if (folder) await api.syncNow(folder.id);
  }
  async function addSource() {
    const path = await open({ directory: true, title: "Senkronlanacak klasörü seç" });
    if (typeof path !== "string") return;
    try {
      const id = await api.addFolder(path, true);
      await app.reload();
      app.selected = id;
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  async function acceptOffer(offer: { folder: string; name: string }) {
    const path = await open({ directory: true, title: `"${offer.name}" nereye kaydedilsin? Boş bir klasör seç.` });
    if (typeof path !== "string") return;
    try {
      await api.addFolder(path, false, offer.folder);
      app.offers = app.offers.filter((o) => o.folder !== offer.folder);
      await app.reload();
      app.selected = offer.folder;
    } catch (e) {
      const msg = String(e);
      app.notify(msg.includes("boş değil") ? "Seçtiğin klasör boş değil. Paylaşılan klasör için boş bir klasör seç." : msg, "error");
    }
  }
  const kindLabel = { added: "eklendi", modified: "değişti", deleted: "silindi", renamed: "taşındı" } as const;
  const ext = (p: string) => (p.split("/").pop()?.split(".").pop() ?? "").slice(0, 4).toLowerCase();
</script>

{#each app.offers as offer (offer.folder)}
  <div class="offer panel">
    <span class="offer-ico"><Icon name="folder" size={18} /></span>
    <div class="offer-text">
      <h3>{peer}, "{offer.name}" klasörünü paylaşmak istiyor</h3>
      <p class="muted">Kabul edersen boş bir klasör seç; içerik oraya gelecek.</p>
    </div>
    <button onclick={() => (app.offers = app.offers.filter((o) => o.folder !== offer.folder))}>Şimdilik değil</button>
    <button class="primary" onclick={() => acceptOffer(offer)}>Klasör seç ve al</button>
  </div>
{/each}

{#if !folder}
  <section class="empty">
    <h1>Hangi klasörü senkronlayalım?</h1>
    <p class="muted">Sadece seçtiğin klasör {peer} ile paylaşılır. Masaüstün, belgelerin ve diğer her şey olduğu yerde kalır.</p>
    <button class="primary" onclick={addSource}>Klasör seç</button>
  </section>
{:else}
  <header class="title">
    <div>
      <h1>{folder.name}</h1>
      <p class="faint path">{folder.path}</p>
    </div>
    {#if st?.type === "Conflict"}
      <button class="primary" onclick={() => (app.route = "cakisma")}>Çakışmaları çöz</button>
    {/if}
  </header>

  <section class="stage panel">
    <div class="device">
      <span class="dev-ico"><Icon name="pc" size={20} /></span>
      <strong>{app.settings?.device_name}</strong>
      <span class="label">Bu bilgisayar</span>
    </div>
    <div class="wire left {link}"><span class="pulse"></span></div>
    <Orb state={st} {progress} onsync={sync} />
    <div class="wire right {link}"><span class="pulse"></span></div>
    <div class="device" class:dim={link === "down"}>
      <span class="dev-ico"><Icon name="pc" size={20} /></span>
      <strong>{peer}</strong>
      <span class="label">{app.peerOnline === false ? "Çevrim dışı" : app.peerOnline ? "Doğrudan bağlı" : "Bakılıyor"}</span>
    </div>
  </section>

  <section class="status">
    <h2>{headline}</h2>
    {#if detail}<p class="muted">{detail}</p>{/if}
  </section>

  <section class="grid">
    <div class="panel block">
      <div class="block-head">
        <h3>Son değişiklikler</h3>
        <button class="link" onclick={() => (app.route = "gecmis")}>Tüm geçmiş</button>
      </div>
      {#if recentFiles.length === 0}
        <p class="muted small">Henüz değişiklik yok. Klasörde bir dosyayı kaydettiğinde burada görünecek.</p>
      {:else}
        <ul class="files">
          {#each recentFiles as f}
            <li>
              <span class="chip {f.kind}">{ext(f.path) || "·"}</span>
              <span class="fname" title={f.path}>{f.path}</span>
              <span class="faint small">{f.author}, {kindLabel[f.kind]} · {ago(f.time)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="panel block facts">
      <h3>Klasör</h3>
      <dl>
        <dt>Bekleme süresi</dt><dd class="num">{folder.debounce_secs} sn</dd>
        <dt>Geçmişin boyutu</dt><dd class="num">{size === null ? "…" : bytes(size)}</dd>
        <dt>Bağlantı</dt><dd>Uçtan uca şifreli, sunucusuz</dd>
      </dl>
    </div>
  </section>
{/if}

<style>
  .offer { display: flex; align-items: center; gap: 14px; padding: 14px 16px; margin-bottom: 22px; border-color: rgba(91, 140, 255, 0.35); }
  .offer-ico { width: 36px; height: 36px; border-radius: 10px; display: grid; place-items: center; background: var(--accent-soft); color: #bcd0ff; flex: none; }
  .offer-text { flex: 1; min-width: 0; }
  .empty { max-width: 540px; margin: 14vh auto 0; display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
  .title { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; }
  .path { font-size: 12.5px; margin-top: 6px; word-break: break-all; }
  .stage { margin-top: 22px; padding: 30px 28px; display: flex; align-items: center; justify-content: center; gap: 0; }
  .device { display: flex; flex-direction: column; align-items: center; gap: 6px; width: 150px; text-align: center; transition: opacity 300ms; }
  .device strong { font-weight: 600; max-width: 150px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .device.dim { opacity: 0.45; }
  .dev-ico { width: 44px; height: 44px; border-radius: 14px; display: grid; place-items: center; background: rgba(255, 255, 255, 0.05); border: 1px solid var(--line); color: var(--muted); margin-bottom: 4px; }
  .wire { position: relative; flex: 1; min-width: 30px; max-width: 160px; height: 2px; background: linear-gradient(90deg, rgba(91, 140, 255, 0.15), rgba(91, 140, 255, 0.5)); overflow: hidden; }
  .wire.right { background: linear-gradient(90deg, rgba(91, 140, 255, 0.5), rgba(91, 140, 255, 0.15)); }
  .wire.down { background: repeating-linear-gradient(90deg, var(--faint) 0 6px, transparent 6px 12px); opacity: 0.6; }
  .pulse { position: absolute; top: -2px; left: -30%; width: 30%; height: 6px; border-radius: 3px; background: radial-gradient(closest-side, #cfe0ff, transparent); opacity: 0; }
  .flow .pulse { opacity: 1; animation: travel 1.1s linear infinite; }
  .right.flow .pulse { animation-delay: 0.55s; }
  @keyframes travel { to { left: 100%; } }
  .status { margin: 22px 0 26px; display: flex; flex-direction: column; gap: 6px; align-items: center; text-align: center; }
  .status h2 { font-size: 22px; letter-spacing: -0.02em; }
  .grid { display: grid; grid-template-columns: 1.6fr 1fr; gap: 16px; }
  .block { padding: 18px 20px; display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .block-head { display: flex; justify-content: space-between; align-items: center; }
  .link { border: 0; background: transparent; padding: 0; color: #a9c1ff; font-size: 13px; }
  .link:hover { color: #fff; background: transparent !important; }
  .files { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 9px; }
  .files li { display: grid; grid-template-columns: auto 1fr; grid-template-rows: auto auto; column-gap: 10px; align-items: center; }
  .files .chip { grid-row: span 2; }
  .fname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13.5px; }
  .chip { width: 34px; height: 34px; border-radius: 9px; display: grid; place-items: center; font-size: 10.5px; font-weight: 700; color: var(--muted); background: rgba(255, 255, 255, 0.05); border: 1px solid var(--line); }
  .chip.added { color: var(--ok); }
  .chip.deleted { color: var(--bad); }
  .chip.modified { color: #a9c1ff; }
  .chip.renamed { color: var(--warn); }
  .small { font-size: 12px; }
  dl { margin: 0; display: grid; grid-template-columns: auto 1fr; gap: 10px 16px; }
  dt { color: var(--muted); white-space: nowrap; }
  dd { margin: 0; text-align: right; }
  @media (max-width: 900px) { .grid { grid-template-columns: 1fr; } .device { width: 110px; } }
</style>
