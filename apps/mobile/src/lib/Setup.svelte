<script lang="ts">
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api } from "./api";
  import { m } from "./state.svelte";
  import CodeBoxes from "./CodeBoxes.svelte";

  let name = $state(m.status?.name ?? "Telefon");
  let code = $state("");
  let busy = $state(false);

  async function join() {
    if (!code || busy) return;
    busy = true;
    try {
      if (name.trim() && name.trim() !== m.status?.name) await api.setName(name.trim());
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
</script>

<section class="setup">
  <img src="/logo.png" alt="" width="56" height="56" />
  <h1>{t("Telefonunu ekibine bağla")}</h1>
  <p class="muted">{t("Bilgisayardaki RustSync'te «Ekibe davet et»e bas, çıkan RS ile başlayan kodu buraya yaz. Telefon klasörleri indirmez; dosyalara ekipteki bilgisayardan bakar, sohbete ve sese katılır.")}</p>

  <label class="field">
    <span class="label">{t("Bu telefonun ekipte görünen adı")}</span>
    <input bind:value={name} maxlength="60" autocomplete="off" />
  </label>
  <div class="field">
    <span class="label">{t("Davet kodu")}</span>
    <CodeBoxes bind:value={code} onenter={join} />
  </div>
  <button class="primary big" disabled={!code || busy} onclick={join}>{busy ? t("Bağlanıyor…") : t("Ekibe katıl")}</button>
  <p class="faint small">{t("Kod 2 dakika geçerli ve tek kullanımlık.")}</p>
</section>

<style>
  .setup { display: flex; flex-direction: column; gap: 16px; padding: 28px 20px calc(28px + env(safe-area-inset-bottom)); overflow: auto; height: 100%; }
  h1 { font-size: 30px; }
  .field { display: flex; flex-direction: column; gap: 8px; }
  .field input { height: 48px; font-size: 16px; }
  .big { height: 52px; font-size: 16px; }
  .small { font-size: 12.5px; text-align: center; }
</style>
