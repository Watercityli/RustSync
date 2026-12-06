<script lang="ts">
  import { api, ago, bytes, type Commit } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Icon from "../lib/Icon.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import Orb from "./Orb.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const st = $derived(folder ? app.states[folder.id] : undefined);
  const others = $derived(app.team?.members.filter((m) => !m.me && (!folder || m.folders.includes(folder.id) || m.online === null)) ?? []);
  const onlineCount = $derived(others.filter((m) => m.online).length);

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
    st;
    if (!id) return;
    api.history(id, 8).then((h) => (recent = h)).catch(() => {});
    api.repoSize(id).then((n) => (size = n)).catch(() => {});
  });
  const recentFiles = $derived(
    recent.flatMap((c) => c.changed.map((ch) => ({ ...ch, author: c.author, time: c.time }))).slice(0, 7),
  );

  const tr = $derived(folder ? app.transfers[folder.id] : undefined);
  const headline = $derived.by(() => {
    switch (st?.type) {
      case "Synced": return "Her şey senkron";
      case "Idle": return "Hazır";
      case "Waiting": return remaining !== null ? `${Math.ceil(remaining / 1000)} sn sonra gönderilecek` : "Değişiklik bekleniyor";
      case "Syncing": return tr && (tr.to_send || tr.received) ? "Dosyalar aktarılıyor" : "Değişiklikler aktarılıyor";
      case "Conflict": return `${st.conflicts.length} çakışma seni bekliyor`;
      case "PeerConflict": return "Bir üye çakışma çözüyor";
      case "PeerOffline": return others.length ? "Ekipte çevrim içi kimse yok" : "Bu klasörde henüz başka üye yok";
      case "Manual": return st.pending ? "Gönderilmeyi bekleyen değişiklik var" : "Otomatik senkron kapalı";
      case "Pending": return `${st.paths.length} dosya kilitli`;
      case "Error": return "Senkron yapılamadı";
      default: return "Durum alınıyor";
    }
  });
  const detail = $derived.by(() => {
    switch (st?.type) {
      case "Syncing": {
        if (!tr) return "";
        const parts = [];
        if (tr.to_send) parts.push(`Gönderilen ${bytes(tr.sent)} / ${bytes(tr.to_send)}`);
        if (tr.received) parts.push(`Alınan ${bytes(tr.received)}`);
        return parts.join(" · ");
      }
      case "Synced": return `Son senkron ${ago(st.at)}.`;
      case "Waiting": return "Kaydetmeye devam ettikçe sayaç baştan başlar.";
      case "PeerOffline": return others.length ? "Değişikliklerin burada saklanıyor, biri çevrim içi olunca kendiliğinden gidecek." : "Ekipten biri bu klasöre katılınca senkron başlar.";
      case "PeerConflict": return "O çözünce senkron kendiliğinden devam edecek.";
      case "Conflict": return "Aynı satırlar değiştirildi. Hangisinin kalacağını sen seç.";
      case "Manual": return "Hiçbir şey kendiliğinden gidip gelmez. Hazır olduğunda Senkronla'ya bas.";
      case "Pending": return `Bir program bu dosyaları açık tutuyor: ${st.paths.join(", ")}`;
      case "Error": return st.message;
      default: return "";
    }
  });
  const link = $derived(st?.type === "Syncing" ? "flow" : onlineCount === 0 ? "down" : "up");
  const kindLabel = { added: "ekledi", modified: "değiştirdi", deleted: "sildi", renamed: "taşıdı" } as const;
  const ext = (p: string) => (p.split("/").pop()?.split(".").pop() ?? "").slice(0, 4).toLowerCase();

  async function sync() {
    if (folder) await api.syncNow(folder.id);
  }
</script>

{#if folder}
  <section class="stage panel">
    <div class="device">
      <span class="dev-ico"><Icon name="pc" size={20} /></span>
      <strong>{app.settings?.device_name}</strong>
      <span class="label">Bu bilgisayar</span>
    </div>
    <div class="wire left {link}"><span class="pulse"></span></div>
    <Orb state={st} {progress} onsync={sync} size={184} />
    <div class="wire right {link}"><span class="pulse"></span></div>
    <div class="device" class:dim={link === "down"}>
      <span class="stack">
        {#each others.slice(0, 4) as m (m.id)}<Avatar id={m.id} name={m.name} size={30} online={m.online === true} />{/each}
        {#if others.length === 0}<span class="dev-ico"><Icon name="pc" size={20} /></span>{/if}
      </span>
      <strong>{others.length ? (others.length === 1 ? others[0].name : `${others.length} üye`) : "Ekip"}</strong>
      <span class="label">{others.length ? `${onlineCount} çevrim içi` : "Henüz kimse yok"}</span>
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
        <button class="link" onclick={() => (app.tab = "gecmis")}>Tüm geçmiş</button>
      </div>
      {#if recentFiles.length === 0}
        <p class="muted small">Henüz değişiklik yok. Klasörde bir dosyayı kaydettiğinde burada görünecek.</p>
      {:else}
        <ul class="files">
          {#each recentFiles as f}
            <li>
              <span class="chip {f.kind}">{ext(f.path) || "·"}</span>
              <span class="fname" title={f.path}>{f.path}</span>
              <span class="stats num">
                {#if f.additions !== null}<span class="add">+{f.additions}</span> <span class="del">−{f.deletions}</span>{/if}
              </span>
              <span class="faint small meta">{f.author} {kindLabel[f.kind]} · {ago(f.time)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="panel block">
      <h3>Klasör</h3>
      <dl>
        <dt>Senkron</dt><dd>{folder.auto_sync ? "Otomatik" : "Elle"}</dd>
        <dt>Geçmişin boyutu</dt><dd class="num">{size === null ? "…" : bytes(size)}</dd>
        <dt>Üyeler</dt><dd class="num">{others.length + 1}</dd>
        <dt>Bağlantı</dt><dd>Şifreli</dd>
      </dl>
    </div>
  </section>
{/if}

<style>
  .stage { padding: 26px 24px; display: flex; align-items: center; justify-content: center; }
  .device { display: flex; flex-direction: column; align-items: center; gap: 6px; width: 150px; text-align: center; transition: opacity 300ms; }
  .device strong { font-weight: 600; max-width: 150px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .device.dim { opacity: 0.5; }
  .dev-ico { width: 44px; height: 44px; border-radius: 14px; display: grid; place-items: center; background: rgba(255, 255, 255, 0.05); border: 1px solid var(--line); color: var(--muted); margin-bottom: 4px; }
  .stack { display: flex; margin-bottom: 4px; height: 44px; align-items: center; }
  .stack :global(.av) { margin-left: -8px; box-shadow: 0 0 0 2px #121722; }
  .stack :global(.av:first-child) { margin-left: 0; }
  .wire { position: relative; flex: 1; min-width: 24px; max-width: 150px; height: 2px; background: linear-gradient(90deg, rgba(91, 140, 255, 0.15), rgba(91, 140, 255, 0.5)); overflow: hidden; }
  .wire.right { background: linear-gradient(90deg, rgba(91, 140, 255, 0.5), rgba(91, 140, 255, 0.15)); }
  .wire.down { background: repeating-linear-gradient(90deg, var(--faint) 0 6px, transparent 6px 12px); opacity: 0.6; }
  .pulse { position: absolute; top: -2px; left: -30%; width: 30%; height: 6px; border-radius: 3px; background: radial-gradient(closest-side, #cfe0ff, transparent); opacity: 0; }
  .flow .pulse { opacity: 1; animation: travel 1.1s linear infinite; }
  .right.flow .pulse { animation-delay: 0.55s; }
  @keyframes travel { to { left: 100%; } }
  .status { margin: 20px 0 22px; display: flex; flex-direction: column; gap: 6px; align-items: center; text-align: center; }
  .status h2 { font-size: 21px; letter-spacing: -0.02em; }
  .grid { display: grid; grid-template-columns: minmax(0, 1.6fr) minmax(250px, 1fr); gap: 16px; }
  .block { padding: 18px 20px; display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .block-head { display: flex; justify-content: space-between; align-items: center; }
  .link { border: 0; background: transparent; padding: 0; color: #a9c1ff; font-size: 13px; }
  .link:hover { color: #fff; background: transparent !important; }
  .files { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
  .files li { display: grid; grid-template-columns: auto 1fr auto; grid-template-rows: auto auto; column-gap: 10px; align-items: center; }
  .files .chip { grid-row: span 2; }
  .fname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13.5px; }
  .stats { font-size: 12.5px; font-weight: 600; text-align: right; }
  .meta { grid-column: 2 / 4; }
  .add { color: var(--ok); }
  .del { color: var(--bad); }
  .chip { width: 34px; height: 34px; border-radius: 9px; display: grid; place-items: center; font-size: 10.5px; font-weight: 700; color: var(--muted); background: rgba(255, 255, 255, 0.05); border: 1px solid var(--line); }
  .chip.added { color: var(--ok); }
  .chip.deleted { color: var(--bad); }
  .chip.modified { color: #a9c1ff; }
  .chip.renamed { color: var(--warn); }
  .small { font-size: 12px; }
  dl { margin: 0; display: grid; grid-template-columns: auto 1fr; gap: 10px 16px; }
  dt { color: var(--muted); white-space: nowrap; }
  dd { margin: 0; text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  @media (max-width: 1100px) { .grid { grid-template-columns: 1fr; } .device { width: 110px; } }
</style>
