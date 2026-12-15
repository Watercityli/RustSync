<script lang="ts">
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, hue } from "./api";
  import { m } from "./state.svelte";
  import { getVersion } from "@tauri-apps/api/app";

  let version = $state("");
  getVersion().then((v) => (version = v)).catch(() => {});

  let confirmLeave = $state(false);
  async function leave() {
    try {
      await api.leave();
      confirmLeave = false;
      m.chat = [];
      await m.refresh();
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  async function clear() {
    const n = await api.clearCache().catch(() => 0);
    m.notify(t("{size} yer açıldı.", { size: bytes(n) }));
  }
</script>

<section class="team">
  <h2>{m.team?.name}</h2>
  <ul class="people">
    {#each m.team?.members ?? [] as p (p.id)}
      <li>
        <span class="av" style="--h:{hue(p.id)}">{p.name.slice(0, 1).toLocaleUpperCase("tr")}</span>
        <span class="nm">{p.name}{p.me ? ` (${t("bu telefon")})` : ""}</span>
        <span class="dot" class:on={p.me || p.online} title={p.me || p.online ? t("Çevrimiçi") : t("Çevrimdışı")}></span>
      </li>
    {/each}
  </ul>

  <div class="block">
    <span class="label">{t("Dil")}</span>
    <div class="seg">
      <button class:on={i18n.lang === "tr"} onclick={() => i18n.set("tr")}>Türkçe</button>
      <button class:on={i18n.lang === "en"} onclick={() => i18n.set("en")}>English</button>
    </div>
  </div>
  <button onclick={clear}>{t("Açılan dosyaların önbelleğini temizle")}</button>

  {#if confirmLeave}
    <div class="confirm">
      <p>{t("Bu telefon ekipten çıkar. Bilgisayarlardaki dosyalara bir şey olmaz; tekrar katılmak için yeni davet kodu gerekir.")}</p>
      <div class="row">
        <button onclick={() => (confirmLeave = false)}>{t("Vazgeç")}</button>
        <button class="danger" onclick={leave}>{t("Ekipten ayrıl")}</button>
      </div>
    </div>
  {:else}
    <button class="danger" onclick={() => (confirmLeave = true)}>{t("Ekipten ayrıl")}</button>
  {/if}
  <p class="faint small">RustSync {version}</p>
</section>

<style>
  .team { display: flex; flex-direction: column; gap: 14px; padding: 18px 16px; height: 100%; overflow: auto; }
  .people { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .people li { display: flex; align-items: center; gap: 12px; padding: 10px 12px; border-radius: 12px; background: var(--ink-2); border: 1px solid var(--line); }
  .av { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; font-weight: 700; background: hsl(var(--h) 55% 32%); color: hsl(var(--h) 80% 88%); flex: none; }
  .nm { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--faint); }
  .dot.on { background: var(--ok); }
  .block { display: flex; flex-direction: column; gap: 6px; }
  .seg { display: flex; gap: 6px; }
  .seg button { flex: 1; height: 44px; }
  .seg button.on { border-color: var(--accent); color: var(--accent-hi); background: var(--accent-soft); }
  button { min-height: 46px; }
  .confirm { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 12px; border: 1px solid rgba(248, 113, 113, 0.4); background: rgba(248, 113, 113, 0.06); }
  .row { display: flex; gap: 8px; }
  .row button { flex: 1; }
  .small { text-align: center; font-size: 12px; }
</style>
