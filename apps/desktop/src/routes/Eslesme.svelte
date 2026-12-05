<script lang="ts">
  import { api } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Logo from "../lib/Logo.svelte";

  let ticket = $state<string | null>(null);
  let code = $state("");
  let joining = $state(false);
  let copied = $state(false);

  async function create() {
    ticket = await api.pairingCode();
  }
  async function copy() {
    await navigator.clipboard.writeText(ticket!);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  async function join() {
    joining = true;
    try {
      await api.pairJoin(code.trim());
      await app.reload();
    } catch (e) {
      app.notify(`Eşleşilemedi: ${e}. Kodu doğru kopyaladığından ve diğer bilgisayarda uygulamanın açık olduğundan emin ol.`, "error");
    } finally {
      joining = false;
    }
  }
</script>

<div class="pair">
  <div class="mark"><Logo size={44} /></div>
  <h1>İki bilgisayarı eşleştir</h1>
  <p class="muted lead">
    Bir bilgisayarda kod oluştur, diğerinde gir. Bu bir kere yapılır. Sonra iki cihaz birbirini şifreli kimlikleriyle tanır ve başka hiçbir cihaz bağlanamaz.
  </p>
  <div class="cols">
    <section class="panel">
      <h2>Kod oluştur</h2>
      <p class="muted">Kodu arkadaşına güvendiğin bir yoldan gönder. 10 dakika ve tek kullanım için geçerli.</p>
      {#if ticket}
        <div class="ticket"><code>{ticket}</code></div>
        <div class="row">
          <button class="primary" onclick={copy}>{copied ? "Kopyalandı" : "Kodu kopyala"}</button>
          <span class="faint">Arkadaşın girene kadar bekleniyor…</span>
        </div>
      {:else}
        <button class="primary" onclick={create}>Kod oluştur</button>
      {/if}
    </section>
    <section class="panel">
      <h2>Kod gir</h2>
      <p class="muted">Arkadaşının gönderdiği kodu yapıştır.</p>
      <textarea rows="4" bind:value={code} placeholder="Kodu buraya yapıştır"></textarea>
      <button class="primary" disabled={!code.trim() || joining} onclick={join}>{joining ? "Bağlanıyor…" : "Eşleş"}</button>
    </section>
  </div>
</div>

<style>
  .mark { margin-bottom: 6px; }
  .pair { max-width: 880px; margin: 8vh auto 0; padding: 0 32px; display: flex; flex-direction: column; gap: 14px; overflow: auto; }
  .lead { max-width: 620px; margin-bottom: 18px; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  section { padding: 22px; display: flex; flex-direction: column; gap: 12px; align-items: flex-start; }
  .ticket { width: 100%; background: rgba(0, 0, 0, 0.3); border: 1px solid var(--line); border-radius: var(--r-sm); padding: 10px; max-height: 120px; overflow: auto; word-break: break-all; }
  .row { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  @media (max-width: 760px) { .cols { grid-template-columns: 1fr; } }
</style>
