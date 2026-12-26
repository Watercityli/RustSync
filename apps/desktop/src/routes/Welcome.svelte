<script lang="ts">
  import { api } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Logo from "../lib/Logo.svelte";
  import { t } from "../lib/i18n.svelte";
  import ReceiveLinkModal from "../lib/ReceiveLinkModal.svelte";

  // Yanlışlıkla davet yerine dosya bağlantısı yapıştırılırsa dosya alma penceresi açılır.
  let receiving = $state<string | null>(null);

  let teamName = $state("");
  let busy = $state<"" | "create" | "join">("");

  // Davet kodu 5 kutu: RSxxx-xxxxx-xxxxx-xxxxx-xxxxx. O→0, I/L→1 gibi karışanları düzeltiyoruz.
  const ALPHA = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
  let boxes = $state(["", "", "", "", ""]);
  let inputs: HTMLInputElement[] = [];
  // Eski sürümlerin uzun "OS1-…" kodu yapıştırılırsa onu da kabul ediyoruz.
  let legacy = $state("");
  function norm(v: string) {
    return v
      // Türkçe klavyede "i/ı" büyüyünce "İ" ya da "I" oluyor; "İ" eskiden atılıyordu, kod eksik kalıyordu.
      .replace(/[iıİ]/g, "I")
      .toUpperCase()
      .replace(/O/g, "0")
      .replace(/[IL]/g, "1")
      .replace(/[^0-9A-Z]/g, "")
      .split("")
      .filter((c) => ALPHA.includes(c))
      .join("");
  }
  const isLegacy = (v: string) => /^OS1-?[A-Z2-7-]{20,}$/i.test(v) || /^[A-Z2-7]{20,}-[A-Z2-7]{6,}$/i.test(v);
  const joined = $derived(boxes.join(""));
  const looks = $derived(legacy ? "ok" : !joined ? "" : joined.length === 25 && joined.startsWith("RS") ? "ok" : joined.length === 25 || !"RS".startsWith(joined.slice(0, 2)) ? "bad" : "");
  const clean = $derived(legacy || (looks === "ok" ? boxes.join("-") : ""));
  function fill(raw: string, from = 0) {
    const s = raw.replace(/\s+/g, "");
    if (/^RSL1-/i.test(s)) {
      receiving = s;
      return;
    }
    if (isLegacy(s)) {
      legacy = s;
      boxes = ["", "", "", "", ""];
      return;
    }
    legacy = "";
    let n = norm(s);
    // Tam kod yapıştırıldıysa en baştan doldur.
    if (n.length >= 23 && from > 0) from = 0;
    if (n.length === 23 && from === 0 && !n.startsWith("RS")) n = "RS" + n;
    const next = [...boxes];
    let i = from;
    while (n && i < 5) {
      next[i] = n.slice(0, 5);
      n = n.slice(5);
      i++;
    }
    boxes = next;
    const focus = Math.min(next.findIndex((b) => b.length < 5) === -1 ? 4 : next.findIndex((b) => b.length < 5), 4);
    queueMicrotask(() => inputs[focus]?.focus());
  }
  function onInput(i: number, e: Event) {
    const el = e.target as HTMLInputElement;
    const v = norm(el.value);
    if (v.length > 5) return fill(el.value, i);
    boxes[i] = v;
    el.value = v;
    if (v.length === 5 && i < 4) inputs[i + 1]?.focus();
  }
  function onKey(i: number, e: KeyboardEvent) {
    const el = e.target as HTMLInputElement;
    if (e.key === "Backspace" && !el.value && i > 0) {
      e.preventDefault();
      boxes[i - 1] = boxes[i - 1].slice(0, -1);
      inputs[i - 1]?.focus();
    } else if (e.key === "ArrowLeft" && el.selectionStart === 0 && i > 0) inputs[i - 1]?.focus();
    else if (e.key === "ArrowRight" && el.selectionStart === el.value.length && i < 4) inputs[i + 1]?.focus();
    else if (e.key === "Enter" && looks === "ok") join();
  }
  function onPaste(i: number, e: ClipboardEvent) {
    e.preventDefault();
    fill(e.clipboardData?.getData("text") ?? "", i);
  }
  function clearCode() {
    legacy = "";
    boxes = ["", "", "", "", ""];
    queueMicrotask(() => inputs[0]?.focus());
  }
  async function paste() {
    try {
      fill((await navigator.clipboard.readText()).trim());
    } catch {
      /* pano izni yoksa elle yazılır */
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
      <p class="lead muted">{t("RustSync seçtiğin klasörleri ekipteki bilgisayarlar arasında doğrudan ve şifreli taşır. Her değişikliği sürüm olarak saklar, hiçbir dosyayı kaybettirmez.")}</p>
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
      <p class="muted">{t("Ekipten birinin gönderdiği RS ile başlayan kodu yaz ya da yapıştır. Kod 2 dakika geçerli ve tek kullanımlık.")}</p>
      {#if legacy}
        <div class="legacy ok">
          <span>{t("Eski uzun davet kodu algılandı, bu da çalışır.")}</span>
          <button class="pbtn" onclick={clearCode}>{t("Temizle")}</button>
        </div>
      {:else}
        <div class="code" class:ok={looks === "ok"} class:bad={looks === "bad"} role="group" aria-label={t("Davet kodu")}>
          {#each boxes as b, i (i)}
            <input
              bind:this={inputs[i]}
              value={b}
              maxlength="40"
              inputmode="text"
              autocomplete="off"
              autocapitalize="characters"
              spellcheck="false"
              placeholder={i === 0 ? "RS···" : "·····"}
              aria-label={t("Kutu {n}", { n: String(i + 1) })}
              oninput={(e) => onInput(i, e)}
              onkeydown={(e) => onKey(i, e)}
              onpaste={(e) => onPaste(i, e)}
            />
            {#if i < 4}<span class="dash">-</span>{/if}
          {/each}
        </div>
        <div class="row">
          {#if !joined}
            <button class="pbtn" onclick={paste}>{t("Panodan yapıştır")}</button>
          {:else}
            <span class="hint" class:ok={looks === "ok"} class:bad={looks === "bad"}>{looks === "ok" ? t("Kod biçimi doğru") : looks === "bad" ? t("Bu bir davet kodu gibi görünmüyor") : t("{n}/25 karakter", { n: String(joined.length) })}</span>
            <button class="pbtn" onclick={clearCode}>{t("Temizle")}</button>
          {/if}
        </div>
      {/if}
      <button class="outline" disabled={!clean || busy !== ""} onclick={join}>{busy === "join" ? t("Bağlanıyor…") : t("Ekibe katıl")}</button>
    </section>
  </div>
  <p class="recv muted">
    {t("Biri sana dosya bağlantısı mı gönderdi?")}
    <button class="linkbtn" onclick={() => (receiving = "")}>{t("Bağlantıyla dosya al")}</button>
  </p>
</div>
{#if receiving !== null}<ReceiveLinkModal ticket={receiving} onclose={() => (receiving = null)} />{/if}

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
  .code { display: flex; align-items: center; gap: 4px; width: 100%; }
  .code input { flex: 1; min-width: 0; height: 44px; padding: 0; text-align: center; font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 15px; letter-spacing: 0.08em; text-transform: uppercase; border: 1px solid var(--line); border-radius: 9px; background: var(--ink); outline: none; transition: border-color 0.15s; }
  .code input:focus { border-color: var(--accent); }
  .code.ok input { border-color: rgba(61, 220, 151, 0.5); }
  .code.bad input { border-color: rgba(248, 113, 113, 0.5); }
  .dash { color: var(--faint); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; min-height: 26px; }
  .legacy { display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; padding: 10px 12px; border-radius: 10px; border: 1px solid rgba(61, 220, 151, 0.5); background: var(--ink); font-size: 13px; }
  .pbtn { height: 26px; padding: 0 10px; font-size: 12px; margin-left: auto; }
  .hint { font-size: 11.5px; color: var(--muted); }
  .hint.ok { color: var(--ok); }
  .hint.bad { color: var(--bad); }
  .recv { margin: -20px 0 0; font-size: 13px; display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .linkbtn { padding: 0; border: none; background: none; color: var(--accent-hi); font-size: 13px; text-decoration: underline; text-underline-offset: 3px; }
  .field { display: flex; flex-direction: column; gap: 6px; width: 100%; }
  @media (max-width: 820px) { .cols, .hero { grid-template-columns: 1fr; } .ornament { display: none; } h1 { font-size: 38px; } }
</style>
