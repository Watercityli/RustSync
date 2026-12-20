<script lang="ts">
  // Paylaşan tarafta uzaktan kontrol: biri kontrol isteyince uygulamanın neresinde olursan ol burada
  // sorulur; izin verdiysen üstte "kontrol sende değil" şeridi durur ve tek tıkla geri alırsın.
  import { app } from "./state.svelte";
  import { screenShare } from "./screen.svelte";
  import Avatar from "./Avatar.svelte";
  import { t } from "./i18n.svelte";

  const name = (id: string) => app.team?.members.find((m) => m.id === id)?.name ?? t("Biri");
  const ctl = $derived(screenShare.control);
  const requests = $derived(screenShare.sharing ? ctl.requests.filter((id) => id !== ctl.controller) : []);
  // "Bundan sonra sorma" işaretlenen istekler: izin verince kişi listeye de eklenir (Ayarlar > Ses).
  let always = $state<Record<string, boolean>>({});
  async function allow(id: string) {
    if (always[id]) await screenShare.setTrusted(id, true);
    await screenShare.answer(id, true);
  }
</script>

{#if screenShare.sharing && ctl.controller}
  <div class="banner" role="status" aria-live="polite">
    <Avatar id={ctl.controller} name={name(ctl.controller)} size={22} />
    <span><b>{name(ctl.controller)}</b> {t("ekranını kontrol ediyor.")} <span class="hint">{t("Ctrl+Alt+Esc ile her an geri alabilirsin.")}</span></span>
    <button class="primary" onclick={() => screenShare.revoke()}>{t("Kontrolü geri al")}</button>
  </div>
{/if}

{#if requests.length}
  <div class="asks" role="alertdialog" aria-label={t("Kontrol isteği")}>
    {#each requests as id (id)}
      <div class="ask">
        <Avatar id={id} name={name(id)} size={34} />
        <div class="txt">
          <strong>{t("{name} ekranını kontrol etmek istiyor", { name: name(id) })}</strong>
          <span>{t("İzin verirsen paylaştığın {what} içinde faren ve klavyenle çalışabilir. İstediğin an geri alırsın.", { what: screenShare.source?.kind === "screen" ? t("ekran") : t("pencere") })}</span>
        </div>
        <label class="always"><input type="checkbox" bind:checked={always[id]} /> {t("Bundan sonra {name} için sorma", { name: name(id) })}</label>
        <div class="btns">
          <button onclick={() => screenShare.answer(id, false)}>{t("Reddet")}</button>
          <button class="primary" onclick={() => allow(id)}>{t("İzin ver")}</button>
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .banner { position: fixed; top: 44px; left: 50%; transform: translateX(-50%); z-index: 60; display: flex; align-items: center; gap: 10px; padding: 8px 8px 8px 12px; border-radius: 12px; font-size: 13px; background: rgba(22, 60, 140, 0.96); color: #fff; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.35); max-width: calc(100vw - 40px); }
  .banner .hint { opacity: 0.75; font-size: 12px; margin-left: 4px; }
  .banner button { font-size: 12.5px; padding: 5px 12px; }
  .asks { position: fixed; right: 18px; bottom: 44px; z-index: 61; display: flex; flex-direction: column; gap: 10px; width: min(420px, calc(100vw - 36px)); }
  .ask { display: grid; grid-template-columns: auto 1fr; gap: 10px 12px; padding: 14px; border-radius: 14px; background: var(--ink-2); border: 1px solid var(--accent-soft, rgba(80, 140, 255, 0.35)); box-shadow: 0 16px 40px rgba(0, 0, 0, 0.4); animation: pop 0.18s ease-out; }
  .txt { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .txt strong { font-size: 13.5px; }
  .txt span { font-size: 12.5px; color: var(--muted); line-height: 1.45; }
  .always { grid-column: 1 / -1; display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--muted); cursor: pointer; }
  .btns { grid-column: 1 / -1; display: flex; justify-content: flex-end; gap: 8px; }
  .btns button { font-size: 13px; padding: 6px 14px; }
  @keyframes pop { from { transform: translateY(8px); opacity: 0; } to { transform: none; opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .ask { animation: none; } }
</style>
