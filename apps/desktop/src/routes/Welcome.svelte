<script lang="ts">
  import { api } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Logo from "../lib/Logo.svelte";
  import { t } from "../lib/i18n.svelte";

  let teamName = $state("");
  let code = $state("");
  let busy = $state<"" | "create" | "join">("");
  // Kodun biçimini katılmadan önce kabaca dene: yeni kodlar "OS1-" ile başlar.
  const clean = $derived(code.replace(/\s+/g, ""));
  const looks = $derived(!clean ? "" : /^OS1-?[A-Z2-7-]{20,}$/i.test(clean) || /^[A-Z2-7]{20,}-[A-Z2-7]{6,}$/i.test(clean) ? "ok" : "bad");
  async function paste() {
    try {
      code = (await navigator.clipboard.readText()).trim();
    } catch {
      /* pano izni yoksa elle yapıştırılır */
    }
  }

  async function create() {
    busy = "create";
    try {
      await api.createTeam(teamName.trim() || t("{name} ekibi", { name: app.settings?.device_name ?? "" }));
      await api.confirmNewProfile().catch(() => {});
      await app.reload();
      await app.loadProfiles();
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = "";
    }
  }
  async function join() {
    busy = "join";
    try {
      await api.joinTeam(clean);
      await api.confirmNewProfile().catch(() => {});
      await app.reload();
      await app.loadProfiles();
      app.notify(t("Ekibe katıldın. Üyeler ve klasörler birkaç saniye içinde görünecek."), "ok");
    } catch (e) {
      const m = String(e);
      app.notify(
        m.includes("başka bir ekip") ? m : t("Katılamadın. Kodun süresi dolmuş, kullanılmış ya da eksik kopyalanmış olabilir; davet edenden yeni kod iste."),
        "error",
      );
    } finally {
      busy = "";
    }
  }
</script>

<div class="welcome">
  {#if !app.returningTo && app.profiles.some((p) => !p.active && p.team_name)}
    <div class="others">
      <span class="muted">{t("Ekiplerine dön:")}</span>
      {#each app.profiles.filter((p) => !p.active && p.team_name) as p (p.id)}
        <button class="chip" onclick={() => app.switchTeam(p.id)}>{p.team_name}</button>
      {/each}
    </div>
  {/if}
  {#if app.returningTo}
    <button class="back" onclick={() => app.cancelAddTeam()}>
      <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
      {t("Vazgeç, {team} ekibine dön", { team: app.returningTo })}
    </button>
  {/if}
  <section class="hero">
    <div class="copy">
      <Logo size={40} />
      <h1>{t("Klasörlerin ekibinle aynı anda, arada bulut olmadan.")}</h1>
      <p class="lead muted">{t("OtonomSync seçtiğin klasörleri ekipteki bilgisayarlar arasında doğrudan ve şifreli taşır. Her değişikliği sürüm olarak saklar, hiçbir dosyayı kaybettirmez.")}</p>
    </div>
    <svg class="ornament" viewBox="0 0 200 200" aria-hidden="true">
      {#each Array.from({ length: 60 }, (_, i) => i) as i}
        <line x1="100" y1={i % 5 === 0 ? 6 : 9} x2="100" y2={i % 5 === 0 ? 17 : 13} transform="rotate({i * 6} 100 100)" class:major={i % 5 === 0} class:lit={i < 42} />
      {/each}
      <circle cx="100" cy="100" r="74" class="trk" />
      <circle cx="100" cy="100" r="74" class="arc" stroke-dasharray="325 465" transform="rotate(-90 100 100)" />
      <circle cx="78" cy="100" r="26" class="ring" />
      <circle cx="122" cy="100" r="26" class="ring" />
      <circle cx="100" cy="100" r="4" class="pin" />
    </svg>
  </section>

  <div class="cols">
    <section class="panel">
      <h2>{t("Yeni ekip kur")}</h2>
      <p class="muted">{t("İlk üye sen olursun. Sonra davet koduyla istediğin kadar kişi eklersin.")}</p>
      <label class="field">
        <span class="label">{t("Ekip adı")}</span>
        <input bind:value={teamName} placeholder={t("ör. Otonom Ekip")} maxlength="60" onkeydown={(e) => e.key === "Enter" && create()} />
      </label>
      <button class="primary" disabled={busy !== ""} onclick={create}>{busy === "create" ? t("Ekip kuruluyor…") : t("Ekibi kur")}</button>
    </section>
    <section class="panel">
      <h2>{t("Davetle katıl")}</h2>
      <p class="muted">{t("Ekipten birinin gönderdiği kodu yapıştır. Kod 10 dakika geçerli ve tek kullanımlık.")}</p>
      <div class="paste" class:ok={looks === "ok"} class:bad={looks === "bad"}>
        <textarea rows="2" bind:value={code} spellcheck="false" placeholder="OS1-…" onkeydown={(e) => e.key === "Enter" && !e.shiftKey && (e.preventDefault(), looks === "ok" && join())}></textarea>
        {#if !code}
          <button class="pbtn" onclick={paste}>{t("Panodan yapıştır")}</button>
        {:else}
          <span class="hint">{looks === "ok" ? t("Kod biçimi doğru") : t("Bu bir davet kodu gibi görünmüyor")}</span>
        {/if}
      </div>
      <button class="outline" disabled={!clean || busy !== ""} onclick={join}>{busy === "join" ? t("Bağlanıyor…") : t("Ekibe katıl")}</button>
    </section>
  </div>
</div>

<style>
  .others { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-bottom: -16px; font-size: 13px; }
  .chip { height: 30px; padding: 0 12px; border-radius: 999px; font-size: 13px; }
  .back { align-self: flex-start; display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 12px 0 8px; border-radius: 999px; font-size: 13px; color: var(--muted); border: 1px solid var(--line); background: transparent; margin-bottom: -16px; }
  .back:hover { color: var(--text); border-color: var(--line-strong); }
  .welcome { flex: 1; overflow: auto; width: 100%; max-width: 980px; margin: 0 auto; padding: 7vh 40px 48px; display: flex; flex-direction: column; gap: 36px; }
  .hero { display: grid; grid-template-columns: minmax(0, 1fr) 240px; gap: 40px; align-items: center; }
  .copy { display: flex; flex-direction: column; gap: 18px; align-items: flex-start; }
  h1 { font-size: 46px; line-height: 1.02; letter-spacing: -0.035em; font-variation-settings: "opsz" 96, "wdth" 88; max-width: 15ch; }
  .lead { font-size: 15.5px; max-width: 54ch; line-height: 1.6; }
  .ornament { width: 240px; height: 240px; }
  .ornament line { stroke: rgba(255, 255, 255, 0.16); stroke-width: 1; stroke-linecap: round; }
  .ornament line.major { stroke: rgba(255, 255, 255, 0.3); stroke-width: 1.6; }
  .ornament line.lit { stroke: rgba(91, 140, 255, 0.75); }
  .trk { fill: none; stroke: rgba(255, 255, 255, 0.06); stroke-width: 2; }
  .arc { fill: none; stroke: var(--accent); stroke-width: 2; stroke-linecap: round; }
  .ring { fill: none; stroke: var(--accent); stroke-width: 2.4; opacity: 0.9; }
  .pin { fill: var(--accent-hi); }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  section.panel { padding: 24px; display: flex; flex-direction: column; gap: 12px; align-items: flex-start; }
  .paste { position: relative; width: 100%; border: 1px solid var(--line); border-radius: 10px; background: var(--ink); transition: border-color 0.15s; }
  .paste:focus-within { border-color: var(--accent); }
  .paste.ok { border-color: rgba(61, 220, 151, 0.5); }
  .paste.bad { border-color: rgba(248, 113, 113, 0.5); }
  .paste textarea { width: 100%; border: none; background: transparent; resize: none; padding: 12px 12px 30px; font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 12.5px; word-break: break-all; outline: none; }
  .pbtn { position: absolute; right: 8px; bottom: 8px; height: 26px; padding: 0 10px; font-size: 12px; }
  .hint { position: absolute; left: 12px; bottom: 8px; font-size: 11.5px; color: var(--muted); }
  .paste.ok .hint { color: var(--ok); }
  .paste.bad .hint { color: var(--bad); }
  .field { display: flex; flex-direction: column; gap: 6px; width: 100%; }
  @media (max-width: 820px) { .cols, .hero { grid-template-columns: 1fr; } .ornament { display: none; } h1 { font-size: 38px; } }
</style>
