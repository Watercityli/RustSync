<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { api, bytes } from "../lib/api";
  import { app } from "../lib/state.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  let debounce = $state(20);
  let ignore = $state("");
  let ignoreSaved = $state(true);
  let size = $state<number | null>(null);
  let autostart = $state(false);
  let confirmRemove = $state(false);

  $effect(() => {
    if (!folder) return;
    debounce = folder.debounce_secs;
    api.getIgnore(folder.id).then((t) => { ignore = t; ignoreSaved = true; });
    api.repoSize(folder.id).then((n) => (size = n));
  });
  isEnabled().then((v) => (autostart = v)).catch(() => {});

  async function saveDebounce() {
    await api.setDebounce(folder!.id, debounce);
    await app.reload();
    app.notify(`Değişiklikten ${debounce} sn sonra senkronlanacak.`);
  }
  async function saveIgnore() {
    await api.setIgnore(folder!.id, ignore);
    ignoreSaved = true;
    app.notify("Hariç tutma listesi kaydedildi.");
  }
  async function toggleAutostart() {
    autostart ? await disable() : await enable();
    autostart = await isEnabled();
  }
  async function addFolder() {
    const path = await open({ directory: true, title: "Senkronlanacak klasörü seç" });
    if (typeof path !== "string") return;
    try {
      app.selected = await api.addFolder(path, true);
      await app.reload();
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  async function removeFolder() {
    if (!confirmRemove) { confirmRemove = true; return; }
    confirmRemove = false;
    await api.removeFolder(folder!.id);
    await app.reload();
    app.notify("Klasör senkrondan çıkarıldı. Dosyaların yerinde duruyor.");
  }
</script>

<section class="wrap">
  <h1>Ayarlar</h1>

  {#if folder}
    <div class="group glass">
      <h2>{folder.name}</h2>
      <p class="faint path">{folder.path}</p>
      <label class="field">
        <span>Son değişiklikten sonra bekleme süresi</span>
        <div class="row">
          <input type="number" min="3" max="600" bind:value={debounce} class="short num" />
          <span class="muted">saniye</span>
          <button disabled={debounce === folder.debounce_secs} onclick={saveDebounce}>Kaydet</button>
        </div>
        <small class="faint">Sürekli değişiklik olsa bile en geç 2 dakikada bir senkronlanır.</small>
      </label>
      <label class="field">
        <span>Senkronlanmayacak dosyalar</span>
        <small class="faint">Her satıra bir kural (.gitignore gibi). node_modules, target, build ve dist zaten hariç.</small>
        <textarea rows="6" bind:value={ignore} oninput={() => (ignoreSaved = false)} placeholder={"*.log\nout/"}></textarea>
        <div class="row"><button disabled={ignoreSaved} onclick={saveIgnore}>Listeyi kaydet</button></div>
      </label>
      <div class="row between">
        <span class="muted">Geçmişin kapladığı alan: <span class="num">{size === null ? "…" : bytes(size)}</span></span>
        <button class="danger" onclick={removeFolder}>{confirmRemove ? "Emin misin? Senkrondan çıkar" : "Senkrondan çıkar"}</button>
      </div>
    </div>
  {/if}

  <div class="group glass">
    <h2>Genel</h2>
    <div class="row between">
      <span>Windows açılınca başlat</span>
      <button class:chosen={autostart} onclick={toggleAutostart}>{autostart ? "Açık" : "Kapalı"}</button>
    </div>
    <div class="row between">
      <span>Eşleşilen bilgisayar: <strong>{app.settings?.peer_name}</strong></span>
      <span class="faint">Bu bilgisayar: {app.settings?.device_name}</span>
    </div>
    <div class="row"><button onclick={addFolder}>Başka bir klasör ekle</button></div>
  </div>
</section>

<style>
  .wrap { max-width: 720px; display: flex; flex-direction: column; gap: 18px; }
  .group { padding: 20px; display: flex; flex-direction: column; gap: 16px; }
  .path { font-size: 12.5px; margin-top: -10px; word-break: break-all; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .between { justify-content: space-between; }
  .short { width: 90px; }
</style>
