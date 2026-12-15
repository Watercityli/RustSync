<script lang="ts">
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes } from "./api";
  import Avatar from "../../../desktop/src/lib/Avatar.svelte";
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
  const members = $derived(m.team?.members ?? []);
  const online = $derived(members.filter((p) => p.me || p.online === true).length);
  async function clear() {
    const n = await api.clearCache().catch(() => 0);
    m.notify(t("{size} yer açıldı.", { size: bytes(n) }));
  }
</script>

<section class="team">
  <!-- Ekip adı zaten üst çubukta; burada üye sayısı ve tek parça bir liste yeter (her üye ayrı kart kalabalıktı). -->
  <div class="head">
    <h2>{t("Ekip")}</h2>
    <p class="muted">{t("{n} üye", { n: members.length })} · {t("{n} çevrim içi", { n: online })}</p>
  </div>
  <ul class="list">
    {#each members as p (p.id)}
      <li>
        <Avatar id={p.id} name={p.name} size={34} online={p.me ? true : p.online === true} />
        <span class="nm">{p.name}</span>
        {#if p.me}<span class="faint small">{t("bu telefon")}</span>{:else if p.online !== true}<span class="faint small">{t("Çevrim dışı")}</span>{/if}
      </li>
    {/each}
  </ul>

  <h3 class="sub">{t("Bu telefon")}</h3>
  <div class="list">
    <div class="item">
      <span class="nm">{t("Dil")}</span>
      <div class="seg">
        <button class:on={i18n.lang === "tr"} onclick={() => i18n.set("tr")}>Türkçe</button>
        <button class:on={i18n.lang === "en"} onclick={() => i18n.set("en")}>English</button>
      </div>
    </div>
    <button class="item link" onclick={clear}>{t("Açılan dosyaların önbelleğini temizle")}</button>
  </div>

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
  .head h2 { margin: 0; }
  .head p { margin: 2px 0 0; font-size: 13.5px; }
  .sub { margin: 8px 0 -4px; font-size: 12px; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--faint); }
  /* tek çerçeveli liste: satırlar arasında ince çizgi */
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; background: var(--ink-2); overflow: hidden; }
  .list > * + * { border-top: 1px solid var(--line); }
  .list li, .item { display: flex; align-items: center; gap: 12px; padding: 10px 14px; min-height: 52px; box-sizing: border-box; }
  .item.link { all: unset; box-sizing: border-box; display: flex; align-items: center; padding: 0 14px; min-height: 52px; font-size: 15px; width: 100%; }
  .item + .item.link { border-top: 1px solid var(--line); }
  .item.link:active { background: rgba(255, 255, 255, 0.04); }
  .nm { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .seg { display: flex; gap: 4px; padding: 3px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); }
  .seg button { min-height: 0; height: 32px; padding: 0 12px; border: 0; background: transparent; font-size: 13.5px; }
  .seg button.on { color: #fff; background: var(--accent); }
  button { min-height: 46px; }
  .confirm { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 12px; border: 1px solid rgba(248, 113, 113, 0.4); background: rgba(248, 113, 113, 0.06); }
  .row { display: flex; gap: 8px; }
  .row button { flex: 1; }
  .small { text-align: center; font-size: 12px; }
</style>
