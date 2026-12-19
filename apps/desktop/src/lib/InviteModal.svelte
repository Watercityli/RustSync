<script lang="ts">
  import { odakla } from "./odak";
  import { api } from "./api";
  import { app } from "./state.svelte";
  import { t } from "./i18n.svelte";

  const TOTAL = 2 * 60 * 1000;
  let now = $state(Date.now());
  $effect(() => {
    if (app.invite.kind !== "open") return;
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const left = $derived(app.invite.kind === "open" ? Math.max(0, app.invite.invite.expires_at * 1000 - now) : 0);
  const mmss = $derived(`${Math.floor(left / 60000)}:${String(Math.floor((left % 60000) / 1000)).padStart(2, "0")}`);
  const frac = $derived(Math.min(1, left / TOTAL));
  // Süre arayüzde dolduysa motorun kapanış olayını beklemeden geçersiz göster.
  const expired = $derived(app.invite.kind === "open" && left === 0);
  let copied = $state(false);
  // Kodun QR'ı: telefon kamerayla okutup katılsın, 5 kutuya yazmakla uğraşmasın.
  let qr = $state("");

  const ticket = $derived(app.invite.kind === "open" ? app.invite.invite.ticket : "");
  // Kod 5 kutu: RSxxx-xxxxx-xxxxx-xxxxx-xxxxx. Hepsi görünür, sesli de okunabilir.
  const groups = $derived(ticket.split("-").filter(Boolean));
  $effect(() => {
    const code = ticket;
    qr = "";
    if (!code) return;
    api.inviteQr(code).then((s) => { if (code === ticket) qr = s; }).catch(() => (qr = ""));
  });

  async function copy() {
    if (!ticket) return;
    await navigator.clipboard.writeText(ticket);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  function close() {
    app.inviteOpen = false;
  }
  async function cancel() {
    await api.cancelInvite();
    app.invite = { kind: "none" };
    app.inviteOpen = false;
  }
  async function fresh() {
    await app.newInvite();
  }
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="inv-t" tabindex="-1" use:odakla onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && close()}>
    <header>
      <div class="badge" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M19 8v6M22 11h-6"/></svg>
      </div>
      <div>
        <h2 id="inv-t">{t("Ekibe davet et")}</h2>
        <p class="muted">{t("Kodu güvendiğin bir yoldan gönder; karşı taraf «Davetle katıl» alanına yapıştırsın.")}</p>
      </div>
      <button class="x" aria-label={t("Kapat")} onclick={close}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
      </button>
    </header>

    {#if app.invite.kind === "open" && !expired}
      <div class="ticket">
        <div class="ring" style="--f:{frac}" title={t("Kalan süre")}>
          <svg viewBox="0 0 44 44"><circle class="trk" cx="22" cy="22" r="19"/><circle class="arc" cx="22" cy="22" r="19" pathLength="100" stroke-dasharray="{frac * 100} 100"/></svg>
          <span class="num">{mmss}</span>
        </div>
        <div class="code-wrap">
          <div class="chips" aria-label={t("Davet kodu")}>
            {#each groups as g, i (i)}<span class="chip" class:pre={i === 0}>{g}</span>{/each}
          </div>
        </div>
      </div>

      {#if qr}
        <div class="qr">
          <!-- SVG'yi motor kendisi üretiyor (dışarıdan gelen bir şey değil) -->
          <div class="qr-img" aria-label={t("Davet kodunun QR'ı")} role="img">{@html qr}</div>
          <p class="muted">{t("Telefonda RustSync'te «Davetle katıl» > «QR okut»a bas ve kamerayı buna tut.")}</p>
        </div>
      {/if}

      <button class="primary big" onclick={copy}>
        {#if copied}
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5L20 7"/></svg> {t("Kopyalandı")}
        {:else}
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/></svg> {t("Kodu kopyala")}
        {/if}
      </button>

      <ul class="facts">
        <li>{t("Tek kullanımlık, 2 dakika geçerli")}</li>
        <li>{t("Her yeni kod tamamen farklıdır; eskisi hemen geçersiz olur")}</li>
        <li>{t("5 yanlış denemede kod kendiliğinden kapanır")}</li>
      </ul>

      <div class="row">
        <button class="ghost" onclick={cancel}>{t("Kodu iptal et")}</button>
        <span class="grow"></span>
        <button onclick={fresh}>{t("Yeni kod")}</button>
      </div>
    {:else}
      <div class="closed">
        {#if app.invite.kind === "closed" && app.invite.reason === "used"}
          <p class="ok">{t("{name} ekibe katıldı.", { name: app.invite.who ?? "" })}</p>
        {:else if expired || (app.invite.kind === "closed" && app.invite.reason === "expired")}
          <p>{t("Kodun süresi doldu, artık geçersiz.")}</p>
        {:else if app.invite.kind === "closed" && app.invite.reason === "failed"}
          <p>{t("Çok fazla hatalı deneme yapıldığı için kod kapatıldı.")}</p>
        {:else if app.invite.kind === "closed" && app.invite.reason === "cancelled"}
          <p>{t("Kod iptal edildi.")}</p>
        {:else}
          <p class="muted">{t("Kod hazırlanıyor…")}</p>
        {/if}
        <button class="primary" onclick={fresh}>{t("Yeni kod oluştur")}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(5, 7, 12, 0.8); display: grid; place-items: center; z-index: 20; }
  .modal { width: min(520px, 92vw); padding: 22px; display: flex; flex-direction: column; gap: 16px; background: var(--ink-2); border: 1px solid var(--line-strong); border-radius: 16px; box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5); }
  header { display: grid; grid-template-columns: auto 1fr auto; gap: 14px; align-items: start; }
  header h2 { margin: 0 0 4px; font-family: var(--display); font-size: 19px; }
  header p { margin: 0; font-size: 13px; line-height: 1.5; }
  .badge { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; color: var(--accent-hi); background: var(--accent-soft); border: 1px solid rgba(91, 140, 255, 0.3); }
  .x { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; background: transparent; border-color: transparent; color: var(--muted); }
  .x:hover { background: var(--ink-3); color: var(--text); }

  .ticket { display: flex; gap: 16px; align-items: center; padding: 16px; border-radius: 12px; background: linear-gradient(180deg, rgba(91, 140, 255, 0.07), rgba(91, 140, 255, 0.02)); border: 1px dashed rgba(122, 162, 255, 0.35); }
  .ring { position: relative; width: 56px; height: 56px; flex: none; }
  .ring svg { width: 100%; height: 100%; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 3.5; }
  .trk { stroke: var(--line); }
  .arc { stroke: var(--accent); stroke-linecap: round; transition: stroke-dasharray 1s linear; }
  .ring .num { position: absolute; inset: 0; display: grid; place-items: center; font-size: 12px; font-weight: 600; color: var(--signal); }
  .code-wrap { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .chip { font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 15px; letter-spacing: 0.06em; padding: 5px 8px; border-radius: 7px; background: var(--ink); border: 1px solid var(--line); color: var(--text); }
  .chip.pre { color: var(--accent-hi); border-color: rgba(91, 140, 255, 0.35); }

  .qr { display: flex; gap: 16px; align-items: center; }
  .qr-img { width: 148px; height: 148px; flex: none; padding: 6px; border-radius: 12px; background: #fff; }
  .qr-img :global(svg) { width: 100%; height: 100%; display: block; }
  .qr p { margin: 0; font-size: 13px; line-height: 1.5; }
  .big { display: inline-flex; justify-content: center; align-items: center; gap: 8px; height: 42px; font-size: 14px; }
  .facts { margin: 0; padding: 0; list-style: none; display: grid; gap: 6px; font-size: 12.5px; color: var(--muted); }
  .facts li { display: flex; gap: 8px; align-items: center; }
  .facts li::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--ok); flex: none; }
  .row { display: flex; gap: 10px; align-items: center; }
  .grow { flex: 1; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .ghost:hover { color: var(--bad); }
  .closed { display: flex; flex-direction: column; gap: 12px; align-items: flex-start; padding: 6px 0; }
  .ok { color: var(--ok); font-weight: 600; }
</style>
