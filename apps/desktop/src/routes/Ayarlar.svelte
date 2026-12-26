<script lang="ts">
  import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { api, bytes } from "../lib/api";
  import Secim from "../lib/Secim.svelte";
  import { app } from "../lib/state.svelte";
  import { dnd, type DndMode } from "../lib/dnd.svelte";
  import VoiceSettings from "../lib/VoiceSettings.svelte";
  import ControlTrust from "../lib/ControlTrust.svelte";
  import TeamSettings from "../lib/TeamSettings.svelte";
  import { i18n, t, type Lang } from "../lib/i18n.svelte";
  import { OS, osText } from "../lib/os";

  import type { SettingsTab } from "../lib/state.svelte";

  const folder = $derived(app.settings?.folders.find((f) => f.id === app.selected) ?? null);
  const tabs: { id: SettingsTab; label: string }[] = [
    { id: "genel", label: "Genel" },
    { id: "ses", label: "Ses ve mikrofon" },
    { id: "ekip", label: "Ekip" },
    { id: "klasor", label: "Klasörler" },
  ];
  const LANGS: { id: Lang; name: string }[] = [
    { id: "tr", name: "Türkçe" },
    { id: "en", name: "English" },
  ];
  let debounce = $state(20);
  let ignore = $state("");
  let ignoreSaved = $state(true);
  let size = $state<number | null>(null);
  let autostart = $state(false);
  let confirmRemove = $state(false);
  // Klasör değişince yükle. Önce ayarlar her yenilendiğinde de çalışıyordu; o sırada kurallar
  // kutusuna yazdığın kaydedilmemiş satırlar siliniyordu.
  const folderId = $derived(folder?.id ?? null);
  const debounceSecs = $derived(folder?.debounce_secs ?? null);
  $effect(() => {
    if (debounceSecs !== null) debounce = debounceSecs;
  });
  $effect(() => {
    const id = folderId;
    if (!id) return;
    ignoreSaved = true;
    api.getIgnore(id).then((t) => { if (id === folderId) { ignore = t; ignoreSaved = true; } }).catch(() => {});
    api.repoSize(id).then((n) => { if (id === folderId) size = n; }).catch(() => {});
  });
  isEnabled().then((v) => (autostart = v)).catch(() => {});
  // Az bellek modu WebView kurulurken okunuyor; değişiklik ancak yeniden başlatınca geçer
  let lowMem = $state(false);
  let lowMemActive = $state<boolean | null>(null);
  api.lowMemoryGet().then(([saved, active]) => { lowMem = saved; lowMemActive = active; }).catch(() => {});

  // Hız sınırı: KB/sn, boş ya da 0 = sınırsız. Kaydedince o an süren aktarımlar da yeni hıza geçiyor.
  let upKb = $state(0);
  let downKb = $state(0);
  let savedUp = $state(0);
  let savedDown = $state(0);
  api.getSpeedLimits().then((l) => { upKb = savedUp = l.up_kbps; downKb = savedDown = l.down_kbps; }).catch(() => {});
  const clampKb = (v: unknown) => Math.max(0, Math.min(1048576, Math.round(Number(v) || 0)));
  const speedDirty = $derived(clampKb(upKb) !== savedUp || clampKb(downKb) !== savedDown);
  function speedText(kb: number) {
    if (!kb) return t("sınırsız");
    return kb >= 1024 ? t("{n} MB/sn", { n: (kb / 1024).toFixed(kb % 1024 ? 1 : 0) }) : t("{n} KB/sn", { n: kb });
  }
  async function saveSpeed() {
    try {
      const l = await api.setSpeedLimits(clampKb(upKb), clampKb(downKb));
      upKb = savedUp = l.up_kbps;
      downKb = savedDown = l.down_kbps;
      app.notify(t("Hız sınırı: yükleme {u}, indirme {d}.", { u: speedText(l.up_kbps), d: speedText(l.down_kbps) }));
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  function clearSpeed() {
    upKb = 0;
    downKb = 0;
    saveSpeed();
  }

  async function saveDebounce() {
    // Kutu boş bırakılınca ya da 2.5 gibi küsuratlı yazılınca Rust tarafı kabul etmiyor, hata çıkıyordu.
    // Sınırlar da arka taraftakiyle aynı: 3–600 sn. Bildirimde de gerçekten kaydedilen sayı yazsın.
    const n = Number(debounce);
    debounce = Number.isFinite(n) && n > 0 ? Math.min(600, Math.max(3, Math.round(n))) : folder!.debounce_secs;
    await api.setDebounce(folder!.id, debounce);
    await app.reload();
    app.notify(t("Değişiklikten {n} sn sonra senkronlanacak.", { n: debounce }));
  }
  async function saveIgnore() {
    await api.setIgnore(folder!.id, ignore);
    ignoreSaved = true;
    app.notify(t("Hariç tutma listesi kaydedildi."));
  }
  function toggleAuto() {
    app.toggleAuto(folder!.id);
  }
  async function toggleLowMem() {
    await api.lowMemorySet(!lowMem).catch(() => {});
    lowMem = (await api.lowMemoryGet().catch(() => [lowMem, lowMemActive] as const))[0];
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
</script>

<section class="wrap">
  <h1>{t("Ayarlar")}</h1>
  <nav class="stabs" aria-label={t("Ayar bölümleri")}>
    {#each tabs as tb (tb.id)}
      {#if tb.id !== "ekip" && tb.id !== "ses" || app.team}
        <button class:active={app.settingsTab === tb.id} onclick={() => (app.settingsTab = tb.id)} aria-current={app.settingsTab === tb.id ? "page" : undefined}>{t(tb.label)}</button>
      {/if}
    {/each}
  </nav>

  {#if app.settingsTab === "genel"}
  <div class="group panel">
    <h2>{t("Uygulama")}</h2>
    <div class="row between">
      <div>
        <div>RustSync <span class="num">{app.version}</span></div>
        <div class="faint small">
          {#if app.update.kind === "checking"}{t("Güncellemeler denetleniyor…")}
          {:else if app.update.kind === "none"}{t("En son sürümü kullanıyorsun.")}
          {:else if app.update.kind === "available"}{t("Yeni sürüm hazır: {v}", { v: app.update.version })}
          {:else if app.update.kind === "downloading"}{t("İndiriliyor… %{p}", { p: app.update.percent })}
          {:else if app.update.kind === "installing"}{t("Kuruluyor, uygulama yeniden başlayacak…")}
          {:else if app.update.kind === "error"}{t("Denetlenemedi: {m}", { m: app.update.message })}
          {:else}{t("Güncellemeler GitHub'dan alınır, imzası doğrulanarak kurulur.")}{/if}
        </div>
      </div>
      {#if app.update.kind === "available"}
        <button class="primary" onclick={() => app.installUpdate()}>{t("Şimdi güncelle")}</button>
      {:else}
        <button disabled={app.update.kind === "checking" || app.update.kind === "downloading" || app.update.kind === "installing"} onclick={() => app.checkUpdate()}>{t("Güncellemeleri denetle")}</button>
      {/if}
    </div>
    <div class="row between">
      <div>
        <div>{t("RustSync'e destek ol")}</div>
        <div class="faint small">{t("RustSync'i beğendiysen Patreon'dan geliştirilmesine destek olabilirsin. Tarayıcında açılır.")}</div>
      </div>
      <button class="support" onclick={() => api.openSupport().catch((e) => app.notify(String(e), "error"))}>
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 6h9v3.5a3.5 3.5 0 0 1-3.5 3.5H6a3.5 3.5 0 0 1-3.5-3.5z M11.5 7h.8a1.7 1.7 0 0 1 0 3.4h-1" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /><path d="M5.5 2.5c-.5.8.5 1.2 0 2M8 2.5c-.5.8.5 1.2 0 2" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" /></svg>
        {t("Destek ol")}
      </button>
    </div>
    <div class="row between">
      <div>
        <div>{t("Rahatsız etme")} <span class="faint small">· {dnd.label()}</span></div>
        <div class="faint small">{t("Sohbet ve senkron bildirimleri susar; sadece biri @ ile seslenince haber gelir. Okunmamış sayısı yine artar.")}</div>
      </div>
      <div class="dnd-pick">
        <Secim
          label={t("Rahatsız etme")}
          value={dnd.on ? "" : "off"}
          options={[
            ...(dnd.on ? [{ value: "", label: dnd.label() }] : []),
            { value: "off", label: t("Kapalı") },
            { value: "1h", label: t("1 saat") },
            { value: "3h", label: t("3 saat") },
            { value: "morning", label: t("Yarın sabaha kadar") },
            { value: "forever", label: t("Ben kapatana kadar") },
          ]}
          onchange={(v) => v && dnd.set(v as DndMode)}
        />
      </div>
    </div>
    <div class="row between">
      <div>
        <div>{t("Dil")}</div>
        <div class="faint small">{t("Arayüz dili. Değişiklik hemen uygulanır.")}</div>
      </div>
      <div class="seg" role="radiogroup" aria-label={t("Dil")}>
        {#each LANGS as l (l.id)}
          <button role="radio" aria-checked={i18n.lang === l.id} class:on={i18n.lang === l.id} onclick={() => i18n.set(l.id)}>{l.name}</button>
        {/each}
      </div>
    </div>
    <div class="row between">
      <span>{osText.autostart()}</span>
      <button class="toggle" class:on={autostart} onclick={toggleAutostart} role="switch" aria-checked={autostart}><span class="knob"></span>{autostart ? t("Açık") : t("Kapalı")}</button>
    </div>
    {#if OS === "windows"}
      <div class="row between">
        <span>{t("Az bellek modu")}<small class="faint hint">{t("Pencere açıkken daha az RAM; çizim ara ara biraz yavaşlayabilir.")}{#if lowMemActive !== null && lowMem !== lowMemActive} {t("Uygulamayı yeniden başlatınca geçerli olur.")}{/if}</small></span>
        <button class="toggle" class:on={lowMem} onclick={toggleLowMem} role="switch" aria-checked={lowMem}><span class="knob"></span>{lowMem ? t("Açık") : t("Kapalı")}</button>
      </div>
    {/if}
    <div class="row between">
      <span class="muted">{t("Bu bilgisayarın adı")}</span>
      <span>{app.settings?.device_name}</span>
    </div>
  </div>

  <div class="group panel">
    <h2>{t("Hız sınırı")}</h2>
    <small class="faint">{t("Senkron internetini tamamen kaplamasın diye. Bütün klasörlerin toplamına uygulanır; 0 yazarsan sınır yok.")}</small>
    <div class="speed">
      <label class="field">
        <span class="label">{t("Yükleme (gönderme)")}</span>
        <div class="row">
          <input type="number" min="0" max="1048576" step="64" bind:value={upKb} class="mid num" aria-label={t("Yükleme sınırı, KB/sn")} />
          <span class="muted">{t("KB/sn")}</span>
        </div>
        <small class="faint">{t("Şu an: {v}", { v: speedText(savedUp) })}</small>
      </label>
      <label class="field">
        <span class="label">{t("İndirme (alma)")}</span>
        <div class="row">
          <input type="number" min="0" max="1048576" step="64" bind:value={downKb} class="mid num" aria-label={t("İndirme sınırı, KB/sn")} />
          <span class="muted">{t("KB/sn")}</span>
        </div>
        <small class="faint">{t("Şu an: {v}", { v: speedText(savedDown) })}</small>
      </label>
    </div>
    <div class="row">
      <button class="primary" disabled={!speedDirty} onclick={saveSpeed}>{t("Kaydet")}</button>
      {#if savedUp || savedDown}<button onclick={clearSpeed}>{t("Sınırı kaldır")}</button>{/if}
    </div>
  </div>

  {:else if app.settingsTab === "ses"}
    <VoiceSettings />
    {#if app.team}<ControlTrust />{/if}
  {:else if app.settingsTab === "ekip" && app.team}
    <TeamSettings />

  {:else if app.settingsTab === "klasor"}
    {#if !folder}
      <div class="group panel"><p class="muted">{t("Henüz senkronlanan klasör yok.")}</p></div>
    {:else}
    <div class="group panel">
      <div class="fpick">
        <div class="field grow">
          <span class="label">{t("Klasör")}</span>
          <Secim label={t("Klasör")} value={folder.id} options={(app.settings?.folders ?? []).map((f) => ({ value: f.id, label: f.name }))} onchange={(v) => { app.selected = v; confirmRemove = false; }} />
        </div>
        <button onclick={() => app.openFolder(folder.id)}>{osText.openIn()}</button>
      </div>
      <p class="faint path">{folder.path}</p>
      <div class="row between">
        <div>
          <div>{t("Otomatik senkron")}</div>
          <div class="faint small">{t("Kapalıyken değişiklikler sadece Senkronla'ya bastığında gidip gelir. Sürüm geçmişi yine kaydedilir.")}</div>
        </div>
        <button class="toggle" class:on={folder.auto_sync} onclick={toggleAuto} role="switch" aria-checked={folder.auto_sync}><span class="knob"></span>{folder.auto_sync ? t("Açık") : t("Kapalı")}</button>
      </div>
      <label class="field">
        <span class="label">{t("Son değişiklikten sonra bekleme süresi")}</span>
        <div class="row">
          <input type="number" min="3" max="600" bind:value={debounce} class="short num" />
          <span class="muted">{t("saniye")}</span>
          <button disabled={debounce === folder.debounce_secs} onclick={saveDebounce}>{t("Kaydet")}</button>
        </div>
        <small class="faint">{t("Sürekli değişiklik olsa bile en geç 2 dakikada bir senkronlanır.")}</small>
      </label>
      <label class="field">
        <span class="label row between">{t("Senkronlanmayacak dosyalar")} <button class="small" onclick={() => { app.tab = "haric"; app.open("klasor"); }}>{t("Dosya listesinden seç…")}</button></span>
        <small class="faint">{t("Her satıra bir kural (.gitignore gibi). node_modules, target, build ve dist zaten hariç.")}</small>
        <textarea rows="5" bind:value={ignore} oninput={() => (ignoreSaved = false)} placeholder={"*.log\nout/"}></textarea>
        <div class="row"><button disabled={ignoreSaved} onclick={saveIgnore}>{t("Listeyi kaydet")}</button></div>
      </label>
      <div class="row between">
        <span class="muted">{t("Geçmişin kapladığı alan:")} <span class="num">{size === null ? "…" : bytes(size)}</span></span>
        {#if !confirmRemove}
          <!-- Klasör menüsüyle aynı adlar; biri "Senkrondan çıkar", öbürü "RustSync'ten kaldır" diyordu. -->
          <button class="danger" onclick={() => removeFolder()}>{t("RustSync'ten kaldır…")}</button>
        {:else}
          <div class="row">
            <button class="danger" onclick={() => removeFolder(false)}>{t("RustSync'ten kaldır")}</button>
            {#if mineShared}<button class="danger" onclick={() => removeFolder(true)}>{t("Kaldır ve paylaşımı herkes için kapat")}</button>{/if}
            <button onclick={() => (confirmRemove = false)}>{t("Vazgeç")}</button>
          </div>
        {/if}
      </div>
      {#if confirmRemove}<small class="faint">{t("Dosyalar ve geçmişi bu bilgisayarda kalır, hiçbir şey silinmez.")}</small>{/if}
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
  .dnd-pick { flex: none; width: 210px; }
  .group { padding: 20px; display: flex; flex-direction: column; gap: 16px; }
  .path { font-size: 12.5px; margin-top: -8px; word-break: break-all; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .between { justify-content: space-between; }
  .grow { flex: 1; min-width: 0; }
  .short { width: 90px; }
  .mid { width: 120px; }
  .speed { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 16px; }
  .small { font-size: 12px; }
  button.small { padding: 4px 10px; font-size: 12.5px; }
  .seg { display: flex; padding: 3px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); }
  .seg button { border: none; background: transparent; padding: 6px 14px; border-radius: 7px; font-size: 13px; color: var(--muted); }
  .seg button.on { background: var(--accent); color: #fff; }
  .support { display: inline-flex; align-items: center; gap: 6px; color: var(--accent-hi); border-color: rgba(91, 140, 255, 0.35); background: var(--accent-soft); }
  .support:hover { color: #fff; background: var(--accent); }
  .hint { display: block; margin-top: 2px; max-width: 46ch; }
</style>
