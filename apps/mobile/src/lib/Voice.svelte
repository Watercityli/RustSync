<script lang="ts">
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { voice } from "../../../desktop/src/lib/voice.svelte";
  // Masaüstüyle aynı avatar: aynı renk, aynı baş harfler.
  import Avatar from "../../../desktop/src/lib/Avatar.svelte";
  import { m } from "./state.svelte";
  import { camera } from "../../../desktop/src/lib/camera.svelte";
  import Stage from "./Stage.svelte";
  import { canShareScreen, screenShareStart, screenShareState, screenShareStop, type ScreenState } from "./android";

  // Yayınlar: ekranını ya da kamerasını paylaşanlar. Telefon izler, kendi kamerasını da açabilir.
  const sharers = $derived(m.team?.members.filter((x) => !x.me && x.screen) ?? []);
  const camCount = $derived((m.team?.members.filter((x) => !x.me && x.camera).length ?? 0) + (camera.on ? 1 : 0));
  let stage = $state<{ peer: string | null } | null>(null);

  const me = $derived(m.team?.members.find((x) => x.me));
  const inside = $derived(m.team?.members.filter((x) => x.in_voice || (x.me && voice.joined)) ?? []);

  // Telefonun kendi ekranı: izin penceresi, sonra bildirim çubuğunda "paylaşıyorsun" bildirimi.
  // Durum Kotlin tarafında; açıkken sık, değilken seyrek okuyoruz.
  let mine = $state<ScreenState>(canShareScreen() ? screenShareState() : "yok");
  $effect(() => {
    if (!canShareScreen()) return;
    const id = setInterval(() => {
      const prev = mine;
      mine = screenShareState();
      if (prev !== mine) {
        if (mine === "hata") m.notify(t("Ekran paylaşımı başlatılamadı. Ses kanalında olduğundan emin ol, tekrar dene."), "error");
        m.refresh();
      }
    }, 700);
    return () => clearInterval(id);
  });
  function toggleScreen() {
    if (mine === "acik" || mine === "izin") screenShareStop();
    else screenShareStart();
  }

  async function join() {
    await voice.join(me?.id ?? "");
    if (voice.error) m.notify(voice.error, "error");
    m.refresh();
  }
  async function leave() {
    if (camera.on) await camera.stop();
    if (mine === "acik") screenShareStop();
    await voice.leave();
    m.refresh();
  }
</script>

<section class="voice">
  <div class="head">
    <h2>{t("Ses kanalı")}</h2>
    <p class="muted">{inside.length ? t("{n} kişi kanalda", { n: String(inside.length) }) : t("Kanalda kimse yok")}</p>
  </div>

  {#if inside.length}
  <ul class="people">
    {#each inside as p (p.id)}
      <li class:talk={!!voice.speaking[p.id]}>
        <Avatar id={p.id} name={p.name} size={36} speaking={!!voice.speaking[p.id]} />
        <span class="nm">{p.name}{p.me ? ` (${t("sen")})` : ""}</span>
        {#if p.me && voice.deafened}<span class="tag">{t("sağır")}</span>
        {:else if p.me && voice.muted}<span class="tag">{t("sessiz")}</span>
        {:else if !p.me && voice.joined && !p.voice_connected}<span class="tag dim">{t("bağlanıyor")}</span>{/if}
      </li>
    {/each}
  </ul>
  {/if}

  {#if sharers.length || camCount || voice.joined}
    <h3 class="sub">{t("Görüntü")}</h3>
    <ul class="people">
      {#each sharers as p (p.id)}
        <li>
          <Avatar id={p.id} name={p.name} size={36} />
          <span class="nm">{t("{name} ekranını paylaşıyor", { name: p.name })}</span>
          <button class="mini" disabled={!voice.joined} onclick={() => (stage = { peer: p.id })}>{t("İzle")}</button>
        </li>
      {/each}
      {#if voice.joined && canShareScreen()}
        <li>
          <span class="nm">{mine === "acik" ? t("Ekranını paylaşıyorsun") : t("Bu telefonun ekranı")}</span>
          <button class="mini" class:live={mine === "acik"} disabled={mine === "izin"} onclick={toggleScreen}>{mine === "acik" ? t("Durdur") : mine === "izin" ? t("İzin bekleniyor…") : t("Ekranımı paylaş")}</button>
        </li>
      {/if}
      <li>
        <span class="nm">{camCount ? t("{n} kamera açık", { n: camCount }) : t("Kimsenin kamerası açık değil")}</span>
        {#if voice.joined}<button class="mini" onclick={() => (stage = { peer: null })}>{camera.on ? t("Kameralar") : t("Kamerayı aç")}</button>
        {/if}
      </li>
    </ul>
    {#if !voice.joined}<p class="faint small">{t("Görüntüler ses kanalının içinden gelir; izlemek için önce kanala katıl.")}</p>{/if}
  {/if}

  {#if !voice.supported()}
    <p class="err">{t("Bu telefonun tarayıcı bileşeni ses kodlamayı desteklemiyor. Android System WebView'u Play Store'dan güncelleyip tekrar dene.")}</p>
  {/if}

  <div class="controls">
    {#if voice.joined}
      <button class="round" class:off={voice.muted} onclick={() => voice.toggleMute()} aria-label={voice.muted ? t("Mikrofonu aç") : t("Mikrofonu kapat")}>
        <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" />{#if voice.muted}<path d="M4 4l16 16" />{/if}</svg>
        <span>{voice.muted ? t("Sessiz") : t("Mikrofon")}</span>
      </button>
      <button class="round" class:off={voice.deafened} onclick={() => voice.toggleDeafen()} aria-label={voice.deafened ? t("Sesi aç") : t("Sağırlaştır")}>
        <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 14v-2a8 8 0 0 1 16 0v2" /><rect x="3" y="14" width="4" height="6" rx="1.5" /><rect x="17" y="14" width="4" height="6" rx="1.5" />{#if voice.deafened}<path d="M4 4l16 16" />{/if}</svg>
        <span>{voice.deafened ? t("Sağır") : t("Hoparlör")}</span>
      </button>
      <button class="round leave" onclick={leave} aria-label={t("Ayrıl")}>
        <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 15c4-4 12-4 16 0l-2 3-3-1v-2a9 9 0 0 0-6 0v2l-3 1z" /></svg>
        <span>{t("Ayrıl")}</span>
      </button>
    {:else}
      <button class="primary big" disabled={voice.joining || !voice.supported()} onclick={join}>{voice.joining ? t("Bağlanıyor…") : t("Ses kanalına katıl")}</button>
    {/if}
  </div>
  <p class="faint small">{t("Uygulamayı arka plana alınca Android sesi kesebilir; konuşurken RustSync açık kalsın.")}</p>
</section>

{#if stage}<Stage peer={stage.peer} onclose={() => (stage = null)} />{/if}

<style>
  .voice { display: flex; flex-direction: column; gap: 16px; padding: 18px 16px; height: 100%; overflow: auto; }
  /* Ekip ekranıyla aynı tek çerçeveli liste; konuşan kişi avatarındaki yeşil halkadan belli */
  .people { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; background: var(--ink-2); overflow: hidden; }
  .people li { display: flex; align-items: center; gap: 12px; padding: 10px 14px; min-height: 52px; box-sizing: border-box; }
  .people li + li { border-top: 1px solid var(--line); }
  .people li.talk { background: rgba(52, 211, 153, 0.06); }
  .nm { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .tag { font-size: 11.5px; padding: 2px 8px; border-radius: 999px; background: rgba(248, 113, 113, 0.14); color: var(--bad); }
  .tag.dim { background: var(--accent-soft); color: var(--signal); }
  .controls { margin-top: auto; display: flex; justify-content: center; gap: 18px; }
  .round { width: 84px; height: 84px; border-radius: 50%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; font-size: 11.5px; padding: 0; }
  .round.off { color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
  .round.leave { background: rgba(248, 113, 113, 0.16); color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
  .big { width: 100%; height: 54px; font-size: 16px; }
  .sub { margin: 4px 0 -8px; font-size: 12px; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--faint); }
  .mini { min-height: 36px; padding: 0 14px; font-size: 13.5px; }
  .err { color: var(--bad); font-size: 13.5px; }
  .small { font-size: 12px; text-align: center; }
  .mini.live { color: var(--bad); border-color: rgba(240, 90, 90, 0.45); }
</style>
