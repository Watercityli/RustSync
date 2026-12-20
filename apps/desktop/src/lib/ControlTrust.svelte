<script lang="ts">
  // Ayarlar > Ses: ekranımı sormadan kim kontrol edebilir. Bu cihaza özel bir liste; ekibe gitmez.
  // Listedeki kişi "Kontrol iste"ye basınca izin penceresi çıkmaz, kontrol hemen ona geçer. Yine de
  // üstte "kontrol ediyor" şeridi durur ve Ctrl+Alt+Esc ile her an geri alırsın.
  import { onMount } from "svelte";
  import { app } from "./state.svelte";
  import { screenShare } from "./screen.svelte";
  import Avatar from "./Avatar.svelte";
  import { t } from "./i18n.svelte";

  const others = $derived(app.team?.members.filter((m) => !m.me) ?? []);
  onMount(() => {
    screenShare.loadTrusted();
  });
</script>

<div class="group panel">
  <h2>{t("Sormadan kontrol")}</h2>
  <small class="faint">{t("Seçtiğin kişiler ekranını kontrol etmek isteyince sana sorulmaz, kontrol hemen onlara geçer. Sadece bu bilgisayar için geçerli. Kontrol ederken üstte şerit durur, Ctrl+Alt+Esc ile her an geri alırsın.")}</small>
  {#if others.length}
    <ul class="list">
      {#each others as m (m.id)}
        {@const on = screenShare.trusted.includes(m.id)}
        <li>
          <Avatar id={m.id} name={m.name} size={28} />
          <span class="nm">{m.name}</span>
          <button class="toggle" class:on role="switch" aria-checked={on} aria-label={t("{name} sormadan kontrol edebilsin", { name: m.name })} onclick={() => screenShare.setTrusted(m.id, !on)}>
            <span class="knob"></span>{on ? t("Tam yetki") : t("Sorulsun")}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <small class="faint">{t("Ekipte başka kimse yok.")}</small>
  {/if}
</div>

<style>
  .group { padding: 20px; display: flex; flex-direction: column; gap: 10px; margin-top: 16px; }
  h2 { margin: 0; font-size: 16px; }
  .list { list-style: none; margin: 4px 0 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 12px; overflow: hidden; }
  li { display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  .nm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* Anahtar ve düğmenin görünüşü app.css'teki ortak .toggle'dan geliyor. Eskiden burada .knob'u yeniden
     tanımlamıştım, ortak kuralla çakışıp topuz yazının üstüne biniyordu; sadece genişliği sabitliyoruz. */
  .toggle { flex: none; min-width: 128px; font-size: 13px; }
</style>
