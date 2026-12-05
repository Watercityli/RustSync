<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, ago } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Orb from "./Orb.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const st = $derived(folder ? app.states[folder.id] : undefined);

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 250);
    return () => clearInterval(t);
  });
  const remaining = $derived(folder && app.deadlines[folder.id] ? Math.max(0, app.deadlines[folder.id] - now) : null);
  const progress = $derived(
    folder && remaining !== null ? remaining / 1000 / (app.waitTotal[folder.id] || folder.debounce_secs) : null,
  );

  const headline = $derived.by(() => {
    switch (st?.type) {
      case "Synced": return "Her şey senkron";
      case "Idle": return "Hazır";
      case "Waiting": return remaining !== null ? `${Math.ceil(remaining / 1000)} sn sonra senkronlanacak` : "Değişiklik bekleniyor";
      case "Syncing": return "Senkronlanıyor";
      case "Conflict": return `${st.conflicts.length} çakışma çözülmeyi bekliyor`;
      case "PeerConflict": return `${app.settings?.peer_name}'da çözülmemiş çakışma var`;
      case "PeerOffline": return `${app.settings?.peer_name} çevrim dışı`;
      case "Pending": return `${st.paths.length} dosya kilitli, bekleniyor`;
      case "Error": return "Senkron yapılamadı";
      default: return "Durum alınıyor";
    }
  });
  const detail = $derived.by(() => {
    switch (st?.type) {
      case "Synced": return `Son senkron ${ago(st.at)}.`;
      case "Waiting": return "Kaydetmeye devam ettikçe sayaç baştan başlar.";
      case "PeerOffline": return "Değişikliklerin burada saklanıyor; açıldığında otomatik gönderilecek.";
      case "Conflict": return "İkiniz aynı satırları değiştirdiniz. Hangisinin kalacağını sen seç.";
      case "Pending": return `Bir program bu dosyaları açık tutuyor: ${st.paths.join(", ")}`;
      case "Error": return st.message;
      default: return "";
    }
  });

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
</script>

{#each app.offers as offer (offer.folder)}
  <div class="offer glass">
    <div>
      <h3>{app.settings?.peer_name} "{offer.name}" klasörünü paylaşmak istiyor</h3>
      <p class="muted">Kabul edersen boş bir klasör seç; içerik oraya gelecek.</p>
    </div>
    <div class="row">
      <button onclick={() => (app.offers = app.offers.filter((o) => o.folder !== offer.folder))}>Şimdilik değil</button>
      <button class="primary" onclick={() => acceptOffer(offer)}>Klasör seç ve al</button>
    </div>
  </div>
{/each}

{#if !folder}
  <section class="empty">
    <h1>Hangi klasörü senkronlayalım?</h1>
    <p class="muted">Sadece seçtiğin klasör {app.settings?.peer_name} ile paylaşılır. Başka hiçbir yere dokunulmaz.</p>
    <button class="primary" onclick={addSource}>Klasör seç</button>
  </section>
{:else}
  <section class="hero">
    <Orb state={st} {progress} onsync={sync} />
    <div class="info">
      <h1>{folder.name}</h1>
      <p class="path faint">{folder.path}</p>
      <h2 class="headline num">{headline}</h2>
      {#if detail}<p class="muted">{detail}</p>{/if}
      <div class="row actions">
        {#if st?.type === "Conflict"}
          <button class="primary" onclick={() => (app.route = "cakisma")}>Çakışmaları çöz</button>
        {/if}
        <button onclick={() => (app.route = "gecmis")}>Geçmişi gör</button>
      </div>
    </div>
  </section>
{/if}

<style>
  .offer { display: flex; justify-content: space-between; align-items: center; gap: 20px; padding: 16px 20px; margin-bottom: 24px; border-color: rgba(91, 140, 255, 0.35); }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .empty { max-width: 520px; margin: 12vh auto 0; display: flex; flex-direction: column; gap: 14px; align-items: flex-start; }
  .hero { display: flex; gap: 48px; align-items: center; margin-top: 6vh; flex-wrap: wrap; }
  .info { display: flex; flex-direction: column; gap: 8px; max-width: 520px; min-width: 260px; }
  .path { font-size: 12.5px; word-break: break-all; margin-bottom: 18px; }
  .headline { font-size: 20px; }
  .actions { margin-top: 16px; }
</style>
