<script lang="ts">
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { bytes } from "./api";
  import { m } from "./state.svelte";
  import { upd } from "./update.svelte";
  import { canUpdateInBrowser } from "./android";

  const st = $derived(upd.st);
  const busy = $derived(st?.durum === "iniyor");
  const ready = $derived(st?.durum === "indi");
  const pct = $derived(st && st.toplam ? Math.floor((st.alinan / st.toplam) * 100) : 0);
  // İndirme sürerken pencere kapanabilir; iş arkada devam ediyor, hap da ilerlemeyi gösteriyor.
  const close = () => (upd.open = false);
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && close()}>
    <span class="grip" aria-hidden="true"></span>
    <b class="sh-t">{t("Yeni sürüm: v{v}", { v: upd.latest })}</b>
    <p class="muted small">{t("Şu an v{v} kullanıyorsun. Güncelleme GitHub'daki RustSync sürümünden iner; kurmadan önce imzanın bu uygulamayla aynı olduğuna bakılır. Ekip, klasörler ve ayarlar yerinde kalır.", { v: upd.current })}</p>
    {#if m.net.metered && !ready}
      <p class="warn small">{t("Şu an mobil veridesin; uygulama onlarca MB tutabilir.")}</p>
    {/if}
    {#if busy}
      <div class="bar"><span style="width:{pct}%"></span></div>
      <p class="muted small">{bytes(st?.alinan ?? 0)}{#if st?.toplam} / {bytes(st.toplam)} · %{pct}{/if}</p>
    {/if}
    {#if st?.durum === "hata"}<p class="err small">{t("Güncelleme inemedi: {e}", { e: st.hata })}</p>{/if}
    {#if upd.note === "izin"}
      <p class="muted small">{t("Android önce RustSync'in uygulama kurmasına izin vermeni istiyor. Açılan ekranda izni ver, geri dön ve «Kur»a tekrar bas.")}</p>
    {:else if upd.note === "tarayici"}
      <p class="muted small">{t("APK Chrome'da açıldı. İnince bildirime ya da İndirilenler'deki dosyaya bas, Android kurulum ekranını açar.")}</p>
    {:else if upd.note.startsWith("hata")}
      <p class="err small">{t("Kurulum ekranı açılamadı ({e}). Chrome ile indirmeyi dene.", { e: upd.note.slice(5) || "?" })}</p>
    {/if}
    {#if ready}
      <button class="act primary" onclick={() => upd.install()}>{t("Kur")}</button>
    {:else}
      <button class="act primary" disabled={busy} onclick={() => upd.download()}>{busy ? t("İniyor…") : t("İndir ve kur")}</button>
    {/if}
    {#if canUpdateInBrowser()}
      <button class="act" onclick={() => upd.inBrowser()}>{t("Chrome ile indir")}</button>
    {/if}
    <button class="act" onclick={close}>{busy ? t("Arka planda insin") : t("Sonra")}</button>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 45; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 10px; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); margin-bottom: 4px; }
  .sh-t { font-size: 17px; }
  p { margin: 0; }
  .small { font-size: 13px; line-height: 1.45; }
  .warn { color: var(--warn, #f5b74e); }
  .err { color: var(--bad); }
  .bar { height: 6px; border-radius: 3px; background: var(--ink); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.2s; }
  .act { min-height: 50px; font-size: 15px; }
</style>
