<script lang="ts">
  import { api } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Logo from "../lib/Logo.svelte";

  let teamName = $state("");
  let code = $state("");
  let busy = $state<"" | "create" | "join">("");

  async function create() {
    busy = "create";
    try {
      await api.createTeam(teamName.trim() || `${app.settings?.device_name} ekibi`);
      await app.reload();
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = "";
    }
  }
  async function join() {
    busy = "join";
    try {
      await api.joinTeam(code.trim());
      await app.reload();
      app.notify("Ekibe katıldın. Üyeler ve klasörler birkaç saniye içinde görünecek.", "ok");
    } catch (e) {
      const m = String(e);
      app.notify(
        m.includes("başka bir ekip") ? m : "Katılamadın. Kodun süresi dolmuş, kullanılmış ya da eksik kopyalanmış olabilir; davet edenden yeni kod iste.",
        "error",
      );
    } finally {
      busy = "";
    }
  }
</script>

<div class="welcome">
  <Logo size={48} />
  <h1>OtonomSync'e hoş geldin</h1>
  <p class="muted lead">Bir ekip kur ve arkadaşlarını davet et ya da sana gönderilen davet koduyla bir ekibe katıl. Klasörlerin sadece ekip üyeleri arasında, doğrudan ve şifreli olarak senkronlanır.</p>
  <div class="cols">
    <section class="panel">
      <h2>Ekip kur</h2>
      <p class="muted">İlk üye sen olursun. Sonra davet kodlarıyla istediğin kadar kişi ekleyebilirsin.</p>
      <label class="field">
        <span class="label">Ekip adı</span>
        <input bind:value={teamName} placeholder="ör. Otonom Ekip" maxlength="60" onkeydown={(e) => e.key === "Enter" && create()} />
      </label>
      <button class="primary" disabled={busy !== ""} onclick={create}>{busy === "create" ? "Kuruluyor…" : "Ekibi kur"}</button>
    </section>
    <section class="panel">
      <h2>Davetle katıl</h2>
      <p class="muted">Ekipten birinin gönderdiği kodu yapıştır.</p>
      <textarea rows="4" bind:value={code} placeholder="Davet kodunu buraya yapıştır"></textarea>
      <button class="primary" disabled={!code.trim() || busy !== ""} onclick={join}>{busy === "join" ? "Bağlanıyor…" : "Katıl"}</button>
    </section>
  </div>
</div>

<style>
  .welcome { max-width: 900px; margin: 9vh auto 0; padding: 0 32px 40px; display: flex; flex-direction: column; gap: 12px; overflow: auto; }
  .lead { max-width: 640px; margin-bottom: 16px; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  section { padding: 22px; display: flex; flex-direction: column; gap: 12px; align-items: flex-start; }
  .field { display: flex; flex-direction: column; gap: 6px; width: 100%; }
  @media (max-width: 760px) { .cols { grid-template-columns: 1fr; } }
</style>
