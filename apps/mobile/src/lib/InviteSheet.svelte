<script lang="ts">
  // Telefondan davet: bilgisayardaki davet penceresinin aynısı, alttan açılan bir sayfa olarak.
  // Kod 2 dakika geçerli, tek kullanımlık; kalan süre halkada akıyor.
  import { onMount } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api } from "./api";
  import { m } from "./state.svelte";
  import { androidShare, canShare } from "./android";

  const TOTAL = 2 * 60 * 1000;
  let now = $state(Date.now());
  $effect(() => {
    if (m.invite.kind !== "open") return;
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const left = $derived(m.invite.kind === "open" ? Math.max(0, m.invite.invite.expires_at * 1000 - now) : 0);
  const mmss = $derived(`${Math.floor(left / 60000)}:${String(Math.floor((left % 60000) / 1000)).padStart(2, "0")}`);
  const frac = $derived(Math.min(1, left / TOTAL));
  // Süre ekranda dolduysa motorun kapanış olayını beklemeden geçersiz göster.
  const expired = $derived(m.invite.kind === "open" && left === 0);
  const ticket = $derived(m.invite.kind === "open" ? m.invite.invite.ticket : "");
  const groups = $derived(ticket.split("-").filter(Boolean));
  // Başka bir telefon bu QR'ı «QR okut» ile okutup katılabilir.
  let qr = $state("");
  $effect(() => {
    const code = ticket;
    qr = "";
    if (code) api.inviteQr(code).then((s) => { if (code === ticket) qr = s; }).catch(() => {});
  });
  let copied = $state(false);

  async function copy() {
    if (!ticket) return;
    try {
      await navigator.clipboard.writeText(ticket);
      copied = true;
      setTimeout(() => (copied = false), 1600);
    } catch {
      m.notify(t("Kopyalanamadı; kodu elle yazabilirsin."), "error");
    }
  }
  function share() {
    if (!ticket) return;
    androidShare(t("RustSync ekibime katıl: {code} (2 dakika geçerli)", { code: ticket }));
  }
  function close() {
    m.inviteOpen = false;
  }
  async function cancel() {
    await api.cancelInvite().catch(() => {});
    m.invite = { kind: "none" };
    m.inviteOpen = false;
  }

  // Android geri tuşu önce bu sayfayı kapatsın.
  onMount(() => {
    const back = (ev: Event) => {
      ev.preventDefault();
      close();
    };
    window.addEventListener("rustsync-back", back);
    return () => window.removeEventListener("rustsync-back", back);
  });
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="inv-t" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && close()}>
    <span class="grip" aria-hidden="true"></span>
    <h2 id="inv-t">{t("Ekibe davet et")}</h2>
    <p class="muted">{t("Kodu güvendiğin bir yoldan gönder; karşı taraf «Davetle katıl» alanına yapıştırsın.")}</p>

    {#if m.invite.kind === "open" && !expired}
      <div class="ticket">
        <div class="ring" title={t("Kalan süre")}>
          <svg viewBox="0 0 44 44"><circle class="trk" cx="22" cy="22" r="19" /><circle class="arc" cx="22" cy="22" r="19" pathLength="100" stroke-dasharray="{frac * 100} 100" /></svg>
          <span class="num">{mmss}</span>
        </div>
        <div class="chips" aria-label={t("Davet kodu")}>
          {#each groups as g, i (i)}<span class="chip" class:pre={i === 0}>{g}</span>{/each}
        </div>
      </div>
      {#if qr}
        <!-- SVG'yi motor üretiyor (dışarıdan gelen bir şey değil) -->
        <div class="qr" role="img" aria-label={t("Davet kodunun QR'ı")}>{@html qr}</div>
      {/if}
      <div class="row">
        <button class="primary big" onclick={copy}>{copied ? t("Kopyalandı") : t("Kodu kopyala")}</button>
        {#if canShare()}<button class="big" onclick={share}>{t("Paylaş")}</button>{/if}
      </div>
      <ul class="facts">
        <li>{t("Tek kullanımlık, 2 dakika geçerli")}</li>
        <li>{t("Her yeni kod tamamen farklıdır; eskisi hemen geçersiz olur")}</li>
        <li>{t("5 yanlış denemede kod kendiliğinden kapanır")}</li>
      </ul>
      <div class="row">
        <button class="ghost" onclick={cancel}>{t("Kodu iptal et")}</button>
        <button onclick={() => m.newInvite()}>{t("Yeni kod")}</button>
      </div>
    {:else}
      <div class="closed">
        {#if m.invite.kind === "closed" && m.invite.reason === "used"}
          <p class="ok">{t("Kod kullanıldı; yeni üye ekibe katıldı.")}</p>
        {:else if expired || (m.invite.kind === "closed" && m.invite.reason === "expired")}
          <p>{t("Kodun süresi doldu, artık geçersiz.")}</p>
        {:else if m.invite.kind === "closed" && m.invite.reason === "failed"}
          <p>{t("Çok fazla hatalı deneme yapıldığı için kod kapatıldı.")}</p>
        {:else if m.invite.kind === "closed" && m.invite.reason === "cancelled"}
          <p>{t("Kod iptal edildi.")}</p>
        {:else}
          <p class="muted">{t("Kod hazırlanıyor…")}</p>
        {/if}
        <button class="primary big" onclick={() => m.newInvite()}>{t("Yeni kod oluştur")}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .qr { width: 180px; height: 180px; align-self: center; padding: 8px; border-radius: 14px; background: #fff; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .backdrop { position: fixed; inset: 0; z-index: 30; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 14px; padding: 10px 18px calc(20px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; max-height: 92vh; overflow: auto; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); }
  h2 { margin: 2px 0 0; font-size: 21px; }
  p { margin: 0; font-size: 14px; line-height: 1.5; }
  .ticket { display: flex; gap: 14px; align-items: center; padding: 14px; border-radius: 14px; background: linear-gradient(180deg, rgba(91, 140, 255, 0.07), rgba(91, 140, 255, 0.02)); border: 1px dashed rgba(122, 162, 255, 0.35); }
  .ring { position: relative; width: 56px; height: 56px; flex: none; }
  .ring svg { width: 100%; height: 100%; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 3.5; }
  .trk { stroke: var(--line); }
  .arc { stroke: var(--accent); stroke-linecap: round; transition: stroke-dasharray 1s linear; }
  .num { position: absolute; inset: 0; display: grid; place-items: center; font-size: 12px; font-weight: 600; color: var(--signal); }
  .chips { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { font-family: ui-monospace, monospace; font-size: 16px; letter-spacing: 0.06em; padding: 6px 8px; border-radius: 8px; background: var(--ink); border: 1px solid var(--line); }
  .chip.pre { color: var(--accent-hi); border-color: rgba(91, 140, 255, 0.35); }
  .row { display: flex; gap: 10px; }
  .row button { flex: 1; min-height: 46px; }
  .big { height: 50px; font-size: 15px; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .facts { margin: 0; padding: 0; list-style: none; display: grid; gap: 6px; font-size: 13px; color: var(--muted); }
  .facts li { display: flex; gap: 8px; align-items: center; }
  .facts li::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--ok); flex: none; }
  .closed { display: flex; flex-direction: column; gap: 12px; }
  .ok { color: var(--ok); font-weight: 600; }
</style>
