<script lang="ts">
  import { api } from "./api";
  import { app } from "./state.svelte";

  let now = $state(Date.now());
  $effect(() => {
    if (app.invite.kind !== "open") return;
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  const left = $derived(app.invite.kind === "open" ? Math.max(0, app.invite.invite.expires_at * 1000 - now) : 0);
  const mmss = $derived(`${Math.floor(left / 60000)}:${String(Math.floor((left % 60000) / 1000)).padStart(2, "0")}`);
  // Süre arayüzde dolduysa motorun kapanış olayını beklemeden geçersiz göster.
  const expired = $derived(app.invite.kind === "open" && left === 0);
  let copied = $state(false);

  async function copy() {
    if (app.invite.kind !== "open") return;
    await navigator.clipboard.writeText(app.invite.invite.ticket);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  async function close() {
    app.inviteOpen = false;
  }
  async function cancel() {
    await api.cancelInvite();
    app.invite = { kind: "none" };
    app.inviteOpen = false;
  }
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div class="modal panel" role="dialog" aria-modal="true" aria-labelledby="inv-t" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && close()}>
    <h2 id="inv-t">Ekibe davet et</h2>
    <p class="muted">Bu kodu davet etmek istediğin kişiye güvendiğin bir yoldan gönder. O, OtonomSync'te <b>Davetle katıl</b>'a yapıştırsın.</p>

    {#if app.invite.kind === "open" && !expired}
      <div class="code"><code>{app.invite.invite.ticket}</code></div>
      <div class="row">
        <button class="primary" onclick={copy}>{copied ? "Kopyalandı" : "Kodu kopyala"}</button>
        <span class="muted num">Kalan süre {mmss}</span>
        <span class="grow"></span>
        <button onclick={() => app.newInvite()}>Yeni kod</button>
        <button class="ghost" onclick={cancel}>Kodu iptal et</button>
      </div>
      <p class="faint small">Kod tek kullanımlıktır ve 10 dakika geçerlidir. Biri katıldığında bu pencerede görürsün.</p>
    {:else}
      <div class="closed">
        {#if app.invite.kind === "closed" && app.invite.reason === "used"}
          <p class="ok">{app.invite.who} ekibe katıldı.</p>
        {:else if expired || (app.invite.kind === "closed" && app.invite.reason === "expired")}
          <p>Kodun süresi doldu, artık geçersiz.</p>
        {:else if app.invite.kind === "closed" && app.invite.reason === "failed"}
          <p>Kod çok fazla hatalı denemeden sonra kapatıldı.</p>
        {:else if app.invite.kind === "closed" && app.invite.reason === "cancelled"}
          <p>Kod iptal edildi.</p>
        {:else}
          <p class="muted">Kod hazırlanıyor…</p>
        {/if}
        <button class="primary" onclick={() => app.newInvite()}>Yeni kod oluştur</button>
      </div>
    {/if}
    <div class="foot"><button onclick={close}>Kapat</button></div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(5, 7, 12, 0.6); backdrop-filter: blur(4px); display: grid; place-items: center; z-index: 20; }
  .modal { width: min(560px, 92vw); padding: 24px; display: flex; flex-direction: column; gap: 14px; background: #121722; }
  .code { background: rgba(0, 0, 0, 0.35); border: 1px solid var(--line); border-radius: var(--r-sm); padding: 12px; max-height: 120px; overflow: auto; word-break: break-all; }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .grow { flex: 1; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .small { font-size: 12px; }
  .closed { display: flex; flex-direction: column; gap: 12px; align-items: flex-start; padding: 6px 0; }
  .ok { color: var(--ok); font-weight: 600; }
  .foot { display: flex; justify-content: flex-end; }
</style>
