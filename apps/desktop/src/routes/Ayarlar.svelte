<script lang="ts">
  import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { api, bytes } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import VoiceSettings from "../lib/VoiceSettings.svelte";

  import type { SettingsTab } from "../lib/state.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const tabs: { id: SettingsTab; label: string }[] = [
    { id: "genel", label: "Genel" },
    { id: "ses", label: "Ses ve mikrofon" },
    { id: "ekip", label: "Ekip" },
    { id: "klasor", label: "Klasörler" },
  ];
  let debounce = $state(20);
  let ignore = $state("");
  let ignoreSaved = $state(true);
  let size = $state<number | null>(null);
  let autostart = $state(false);
  let confirmRemove = $state(false);
  let confirmLeave = $state(false);
  let confirmKick = $state<string | null>(null);
  let teamName = $state("");

  $effect(() => {
    teamName = app.team?.name ?? "";
  });
  $effect(() => {
    if (!folder) return;
    debounce = folder.debounce_secs;
    api.getIgnore(folder.id).then((t) => { ignore = t; ignoreSaved = true; }).catch(() => {});
    api.repoSize(folder.id).then((n) => (size = n)).catch(() => {});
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
  function toggleAuto() {
    app.toggleAuto(folder!.id);
  }
  async function toggleAutostart() {
    autostart ? await disable() : await enable();
    autostart = await isEnabled();
  }
  const mineShared = $derived(!!folder && !!app.team?.folders.find((t) => t.id === folder.id)?.mine);
  async function removeFolder(unshare = false) {
    if (!confirmRemove) { confirmRemove = true; return; }
    confirmRemove = false;
    await app.removeFolder(folder!.id, unshare);
  }
  async function rename() {
    if (!teamName.trim() || teamName === app.team?.name) return;
    await api.renameTeam(teamName.trim());
    await app.reload();
    app.notify("Ekip adı değişti.");
  }
  async function kick(id: string, name: string) {
    if (confirmKick !== id) { confirmKick = id; return; }
    confirmKick = null;
    try {
      await api.removeMember(id);
      await app.reload();
      app.notify(`${name} ekipten çıkarıldı. Artık bu ekibin klasörlerine bağlanamaz.`);
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  async function leave() {
    if (!confirmLeave) { confirmLeave = true; return; }
    confirmLeave = false;
    await api.leaveTeam();
    await app.reload();
    app.notify("Ekipten ayrıldın. Klasörlerin ve geçmişleri bu bilgisayarda duruyor.");
  }
</script>

<section class="wrap">
  <h1>Ayarlar</h1>
  <nav class="stabs" aria-label="Ayar bölümleri">
    {#each tabs as t (t.id)}
      {#if t.id !== "ekip" && t.id !== "ses" || app.team}
        <button class:active={app.settingsTab === t.id} onclick={() => (app.settingsTab = t.id)} aria-current={app.settingsTab === t.id ? "page" : undefined}>{t.label}</button>
      {/if}
    {/each}
  </nav>

  {#if app.settingsTab === "genel"}
  <div class="group panel">
    <h2>Uygulama</h2>
    <div class="row between">
      <div>
        <div>OtonomSync <span class="num">{app.version}</span></div>
        <div class="faint small">
          {#if app.update.kind === "checking"}Güncellemeler denetleniyor…
          {:else if app.update.kind === "none"}En son sürümü kullanıyorsun.
          {:else if app.update.kind === "available"}Yeni sürüm hazır: {app.update.version}
          {:else if app.update.kind === "downloading"}İndiriliyor… %{app.update.percent}
          {:else if app.update.kind === "installing"}Kuruluyor, uygulama yeniden başlayacak…
          {:else if app.update.kind === "error"}Denetlenemedi: {app.update.message}
          {:else}Güncellemeler GitHub'dan alınır, imzası doğrulanarak kurulur.{/if}
        </div>
      </div>
      {#if app.update.kind === "available"}
        <button class="primary" onclick={() => app.installUpdate()}>Şimdi güncelle</button>
      {:else}
        <button disabled={app.update.kind === "checking" || app.update.kind === "downloading" || app.update.kind === "installing"} onclick={() => app.checkUpdate()}>Güncellemeleri denetle</button>
      {/if}
    </div>
    <div class="row between">
      <span>Windows açılınca başlat</span>
      <button class="toggle" class:on={autostart} onclick={toggleAutostart} role="switch" aria-checked={autostart}><span class="knob"></span>{autostart ? "Açık" : "Kapalı"}</button>
    </div>
    <div class="row between">
      <span class="muted">Bu bilgisayarın adı</span>
      <span>{app.settings?.device_name}</span>
    </div>
  </div>

  {:else if app.settingsTab === "ses"}
    <VoiceSettings />
  {:else if app.settingsTab === "ekip" && app.team}
    <div class="group panel">
      <h2>Ekip</h2>
      <label class="field">
        <span class="label">Ekip adı</span>
        <div class="row">
          <input bind:value={teamName} maxlength="60" class="grow" onkeydown={(e) => e.key === "Enter" && rename()} />
          <button disabled={!teamName.trim() || teamName === app.team.name} onclick={rename}>Kaydet</button>
        </div>
      </label>
      <div class="field">
        <span class="label">Üyeler</span>
        <ul class="members">
          {#each app.team.members as m (m.id)}
            <li>
              <Avatar id={m.id} name={m.name} size={28} online={m.me ? true : m.online === true} />
              <span class="grow">{m.name}{#if m.me}<span class="faint">&nbsp;(sen)</span>{/if}</span>
              {#if !m.me}
                <button class="danger small" onclick={() => kick(m.id, m.name)}>{confirmKick === m.id ? "Emin misin? Çıkar" : "Ekipten çıkar"}</button>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
      <div class="row">
        <button onclick={() => { app.inviteOpen = true; if (app.invite.kind !== "open") app.newInvite(); }}>Davet et</button>
        <span class="grow"></span>
        <button class="danger" onclick={leave}>{confirmLeave ? "Emin misin? Ekipten ayrıl" : "Ekipten ayrıl"}</button>
      </div>
    </div>

  {:else if app.settingsTab === "klasor"}
    {#if !folder}
      <div class="group panel"><p class="muted">Henüz senkronlanan klasör yok.</p></div>
    {:else}
    <div class="group panel">
      <div class="fpick">
        <label class="field grow">
          <span class="label">Klasör</span>
          <select value={folder.id} onchange={(e) => { app.selected = e.currentTarget.value; confirmRemove = false; }}>
            {#each app.settings?.folders ?? [] as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
          </select>
        </label>
        <button onclick={() => app.openFolder(folder.id)}>Dosya Gezgini'nde aç</button>
      </div>
      <p class="faint path">{folder.path}</p>
      <div class="row between">
        <div>
          <div>Otomatik senkron</div>
          <div class="faint small">Kapalıyken değişiklikler sadece Senkronla'ya bastığında gidip gelir. Sürüm geçmişi yine kaydedilir.</div>
        </div>
        <button class="toggle" class:on={folder.auto_sync} onclick={toggleAuto} role="switch" aria-checked={folder.auto_sync}><span class="knob"></span>{folder.auto_sync ? "Açık" : "Kapalı"}</button>
      </div>
      <label class="field">
        <span class="label">Son değişiklikten sonra bekleme süresi</span>
        <div class="row">
          <input type="number" min="3" max="600" bind:value={debounce} class="short num" />
          <span class="muted">saniye</span>
          <button disabled={debounce === folder.debounce_secs} onclick={saveDebounce}>Kaydet</button>
        </div>
        <small class="faint">Sürekli değişiklik olsa bile en geç 2 dakikada bir senkronlanır.</small>
      </label>
      <label class="field">
        <span class="label row between">Senkronlanmayacak dosyalar <button class="small" onclick={() => { app.tab = "haric"; app.open("klasor"); }}>Dosya listesinden seç…</button></span>
        <small class="faint">Her satıra bir kural (.gitignore gibi). node_modules, target, build ve dist zaten hariç.</small>
        <textarea rows="5" bind:value={ignore} oninput={() => (ignoreSaved = false)} placeholder={"*.log\nout/"}></textarea>
        <div class="row"><button disabled={ignoreSaved} onclick={saveIgnore}>Listeyi kaydet</button></div>
      </label>
      <div class="row between">
        <span class="muted">Geçmişin kapladığı alan: <span class="num">{size === null ? "…" : bytes(size)}</span></span>
        {#if !confirmRemove}
          <button class="danger" onclick={() => removeFolder()}>Senkrondan çıkar…</button>
        {:else}
          <div class="row">
            <button class="danger" onclick={() => removeFolder(false)}>Sadece bu bilgisayarda durdur</button>
            {#if mineShared}<button class="danger" onclick={() => removeFolder(true)}>Herkes için paylaşımı kapat</button>{/if}
            <button onclick={() => (confirmRemove = false)}>Vazgeç</button>
          </div>
        {/if}
      </div>
      {#if confirmRemove}<small class="faint">Dosyaların ve geçmişi bu bilgisayarda kalır; hiçbir şey silinmez.</small>{/if}
    </div>
    {/if}
  {/if}
</section>

<style>
  .wrap { max-width: 820px; display: flex; flex-direction: column; gap: 18px; }
  .stabs { display: flex; gap: 4px; border-bottom: 1px solid var(--line); margin-bottom: 4px; flex-wrap: wrap; }
  .stabs button { border: 0; border-radius: 0; background: transparent; padding: 9px 14px; color: var(--muted); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .stabs button:hover { color: var(--text); background: transparent; }
  .stabs button.active { color: var(--text); border-bottom-color: var(--accent); }
  .fpick { display: flex; gap: 10px; align-items: flex-end; }
  select { font: inherit; color: var(--text); background: var(--ink-2); border: 1px solid var(--line); border-radius: var(--r-sm); padding: 7px 9px; width: 100%; min-width: 0; }
  .group { padding: 20px; display: flex; flex-direction: column; gap: 16px; }
  .path { font-size: 12.5px; margin-top: -8px; word-break: break-all; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .between { justify-content: space-between; }
  .grow { flex: 1; min-width: 0; }
  .short { width: 90px; }
  .small { font-size: 12px; }
  button.small { padding: 4px 10px; font-size: 12.5px; }
  .members { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .members li { display: flex; gap: 10px; align-items: center; }
  .toggle { display: inline-flex; align-items: center; gap: 9px; padding: 6px 12px 6px 6px; border-radius: 20px; color: var(--muted); }
  .knob { width: 30px; height: 18px; border-radius: 10px; background: rgba(255, 255, 255, 0.12); position: relative; }
  .knob::after { content: ""; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: #cfd5e2; transition: transform 150ms; }
  .toggle.on { color: var(--text); }
  .toggle.on .knob { background: var(--accent); }
  .toggle.on .knob::after { transform: translateX(12px); background: #fff; }
</style>
