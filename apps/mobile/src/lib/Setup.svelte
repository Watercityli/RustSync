<script lang="ts">
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api } from "./api";
  import { m } from "./state.svelte";
  import CodeBoxes from "./CodeBoxes.svelte";
  import QrScan from "./QrScan.svelte";
  import ReceiveSheet from "./ReceiveSheet.svelte";

  // Bilgisayardaki karşılama ekranı gibi iki yol var: davetle katıl ya da telefondan yeni ekip kur.
  let mode = $state<"join" | "create">("join");
  let name = $state(m.status?.name ?? "Telefon");
  let code = $state("");
  let teamName = $state("");
  let busy = $state(false);
  let scanning = $state(false);
  // Ekipte olmayan biri de bağlantıyla gönderilen dosyayı alabilsin (masaüstündeki karşılama ekranı gibi).
  let receiving = $state(false);
  // QR okununca kodu yazmaya gerek yok, hemen katılıyoruz.
  function scanned(c: string) {
    scanning = false;
    code = c;
    join();
  }

  async function saveName() {
    if (name.trim() && name.trim() !== m.status?.name) await api.setName(name.trim());
  }

  async function join() {
    if (!code || busy) return;
    busy = true;
    try {
      await saveName();
      await api.join(code);
      await m.refresh();
      m.notify(t("Ekibe katıldın. Üyeler ve klasörler birkaç saniye içinde görünecek."));
    } catch (e) {
      const s = String(e);
      m.notify(s.includes("başka bir ekip") ? s : t("Katılamadın. Kodun süresi dolmuş, kullanılmış ya da eksik kopyalanmış olabilir; davet edenden yeni kod iste."), "error");
    } finally {
      busy = false;
    }
  }

  async function create() {
    if (!teamName.trim() || busy) return;
    busy = true;
    try {
      await saveName();
      await api.createTeam(teamName.trim());
      await m.refresh();
      m.tab = "ekip";
      m.notify(t("Ekip kuruldu. Şimdi «Davet et» ile üye ekleyebilirsin."));
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }
</script>

<section class="setup">
  <img src="/logo.png" alt="" width="56" height="56" />
  <h1>{mode === "join" ? t("Ekibine bağlan") : t("Yeni ekip kur")}</h1>

  <div class="seg" role="tablist">
    <button role="tab" aria-selected={mode === "join"} class:on={mode === "join"} onclick={() => (mode = "join")}>{t("Davetle katıl")}</button>
    <button role="tab" aria-selected={mode === "create"} class:on={mode === "create"} onclick={() => (mode = "create")}>{t("Ekip kur")}</button>
  </div>

  <label class="field">
    <span class="label">{t("Bu telefonun ekipte görünen adı")}</span>
    <input bind:value={name} maxlength="60" autocomplete="off" />
  </label>

  {#if mode === "join"}
    <p class="muted">{t("Ekipteki bir cihazda «Davet et»e bas, çıkan RS ile başlayan kodu buraya yaz.")}</p>
    <div class="field">
      <span class="label">{t("Davet kodu")}</span>
      <CodeBoxes bind:value={code} onenter={join} />
    </div>
    <button class="big" disabled={busy} onclick={() => (scanning = true)}>
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3M8 8h3v3H8zM13 13h3v3h-3z" /></svg>
      {t("QR okut")}
    </button>
    <button class="primary big" disabled={!code || busy} onclick={join}>{busy ? t("Bağlanıyor…") : t("Ekibe katıl")}</button>
    <p class="faint small">{t("Kod 2 dakika geçerli ve tek kullanımlık.")}</p>
  {:else}
    <p class="muted">{t("Ekibin sahibi bu telefon olur. Sonra bilgisayarları ve diğer telefonları davet kodu ile eklersin.")}</p>
    <label class="field">
      <span class="label">{t("Ekip adı")}</span>
      <input bind:value={teamName} maxlength="60" autocomplete="off" placeholder={t("ör. Robot Kulübü")} onkeydown={(e) => e.key === "Enter" && create()} />
    </label>
    <button class="primary big" disabled={!teamName.trim() || busy} onclick={create}>{busy ? t("Kuruluyor…") : t("Ekibi kur")}</button>
  {/if}
  <button class="link" onclick={() => (receiving = true)}>{t("Bağlantıyla dosya al")}</button>
</section>

{#if scanning}<QrScan ondone={scanned} onclose={() => (scanning = false)} />{/if}
{#if receiving}<ReceiveSheet onclose={() => (receiving = false)} />{/if}

<style>
  .setup { display: flex; flex-direction: column; gap: 16px; padding: 28px 20px calc(28px + env(safe-area-inset-bottom)); overflow: auto; height: 100%; box-sizing: border-box; }
  h1 { font-size: 30px; margin: 0; }
  p { margin: 0; }
  .seg { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; padding: 4px; border-radius: 12px; background: var(--ink-2); border: 1px solid var(--line); }
  .seg button { height: 40px; border: 0; background: transparent; font-size: 14.5px; color: var(--muted); }
  .seg button.on { color: #fff; background: var(--accent); }
  .field { display: flex; flex-direction: column; gap: 8px; }
  .field input { height: 48px; font-size: 16px; }
  .big { height: 52px; font-size: 16px; display: inline-flex; align-items: center; justify-content: center; gap: 8px; }
  .small { font-size: 12.5px; text-align: center; }
  .link { align-self: center; border: 0; background: transparent; color: var(--accent-hi); font-size: 14.5px; height: 40px; }
</style>
