<script lang="ts">
  import { app } from "./state.svelte";
  import { voice } from "./voice.svelte";
  import { screenShare, FPS_CHOICES, type ScreenRes } from "./screen.svelte";
  import Avatar from "./Avatar.svelte";
  import { t } from "./i18n.svelte";

  const inside = $derived(app.team?.members.filter((m) => m.in_voice || (m.me && voice.joined)) ?? []);
  const me = $derived(app.team?.members.find((m) => m.me));
  const waiting = $derived(voice.joined ? inside.filter((m) => !m.me && !m.voice_connected) : []);
  let volFor = $state<string | null>(null);
  let sharePick = $state(false);
  let pickRes = $state<ScreenRes>(screenShare.res);
  let pickFps = $state(screenShare.fps);

  async function startShare() {
    sharePick = false;
    await screenShare.start(pickRes, pickFps);
    if (screenShare.error) app.notify(screenShare.error, "error");
  }
  function shareButton() {
    if (screenShare.sharing) screenShare.stop();
    else {
      pickRes = screenShare.res;
      pickFps = screenShare.fps;
      sharePick = !sharePick;
    }
  }

  // Biri kanala girince/çıkınca kısa ses.
  let prev = new Set<string>();
  $effect(() => {
    const now = new Set(inside.filter((m) => !m.me).map((m) => m.id));
    if (voice.joined) {
      for (const id of now) if (!prev.has(id)) voice.chime("peer-join");
      for (const id of prev) if (!now.has(id)) voice.chime("peer-leave");
    }
    prev = now;
  });

  function openSettings() {
    app.openSettings("ses");
  }

  async function join() {
    await voice.join(me?.id ?? "");
    await app.reload();
    if (voice.error) app.notify(voice.error, "error");
  }
  async function leave() {
    sharePick = false;
    await screenShare.reset();
    await voice.leave();
    await app.reload();
  }
</script>

<div class="voice">
  <button class="chan" class:on={voice.joined} onclick={() => (voice.joined ? null : join())} disabled={voice.joining} title={voice.joined ? t("Ses kanalındasın") : t("Ses kanalına katıl")}>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 6h2.5L9 3v10L5.5 10H3z" fill="currentColor" /><path d="M11.5 5.5a3.5 3.5 0 0 1 0 5M13.2 3.8a6 6 0 0 1 0 8.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
    <span class="name">{t("Ses kanalı")}</span>
    {#if !voice.joined}<span class="join">{voice.joining ? t("Bağlanıyor…") : t("Katıl")}</span>{/if}
  </button>
  {#if inside.length}
    <ul>
      {#each inside as m (m.id)}
        <li class:talk={!!voice.speaking[m.id]}>
          <button class="person" disabled={m.me || !voice.joined} onclick={() => (volFor = volFor === m.id ? null : m.id)} title={m.me ? "" : t("Ses düzeyini ayarla")}>
            <Avatar id={m.id} name={m.name} size={22} speaking={!!voice.speaking[m.id]} />
            <span class="who">{m.name}{#if m.me}<span class="faint">&nbsp;({t("sen")})</span>{/if}</span>
            {#if m.me && voice.deafened}<span class="tag bad" title={t("Sağırlaştırıldı")}>{t("sağır")}</span>
            {:else if m.me && voice.muted}<span class="tag bad" title={t("Mikrofon kapalı")}>{t("sessiz")}</span>
            {:else if !m.me && voice.joined && !m.voice_connected}<span class="tag warn" title={t("Ses bağlantısı kuruluyor")}>{t("bağlanıyor")}</span>
            {:else if !m.me && voice.peerVolume(m.id) !== 100}<span class="tag num">%{voice.peerVolume(m.id)}</span>{/if}
          </button>
          {#if m.screen && voice.joined}
            {#if m.me}
              <span class="mine-live">{t("Ekranını paylaşıyorsun")} · {m.screen.height}p {m.screen.fps} fps</span>
            {:else}
              <button class="watch" class:on={screenShare.watching === m.id} onclick={() => screenShare.watch(screenShare.watching === m.id ? null : m.id, m.screen ?? undefined)}>
                <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
                {screenShare.watching === m.id ? t("İzliyorsun") : t("Ekranını izle")}
              </button>
            {/if}
          {/if}
          {#if volFor === m.id}
            <div class="vol">
              <input type="range" min="0" max="200" step="5" value={voice.peerVolume(m.id)} oninput={(e) => voice.setPeerVolume(m.id, +e.currentTarget.value)} aria-label={t("{name} ses düzeyi", { name: m.name })} />
              <span class="num small">%{voice.peerVolume(m.id)}</span>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if voice.joined && voice.ctxState === "suspended"}
    <button class="resume" onclick={() => voice.resume()}>{t("Ses durdu, başlatmak için tıkla")}</button>
  {/if}
  {#if voice.joined}
    <div class="bar" class:pending={waiting.length > 0}>
      <div class="status">
        {#if waiting.length}
          <span class="wait">{t("Bağlanıyor…")}</span>
          <span class="faint small">{waiting.map((m) => m.name).join(", ")}</span>
        {:else}
          <span class="ok">{t("Ses bağlı")}</span>
          <span class="faint small">{app.team?.name}</span>
        {/if}
      </div>
      <div class="controls">
      <button class="ic" class:active={voice.muted} onclick={() => voice.toggleMute()} title={voice.muted ? t("Mikrofonu aç") : t("Mikrofonu kapat")} aria-pressed={voice.muted}>
        {#if voice.muted}
          <svg width="16" height="16" viewBox="0 0 16 16"><rect x="5.5" y="1.5" width="5" height="8" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /><path d="M2 2l12 12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
        {:else}
          <svg width="16" height="16" viewBox="0 0 16 16"><rect x="5.5" y="1.5" width="5" height="8" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
        {/if}
      </button>
      <button class="ic" class:active={voice.deafened} onclick={() => voice.toggleDeafen()} title={voice.deafened ? t("Sesi aç") : t("Sağırlaştır")} aria-pressed={voice.deafened}>
        <svg width="16" height="16" viewBox="0 0 16 16"><path d="M2.5 10V8a5.5 5.5 0 0 1 11 0v2" fill="none" stroke="currentColor" stroke-width="1.4" /><rect x="1.8" y="9" width="3" height="4.5" rx="1" fill="currentColor" /><rect x="11.2" y="9" width="3" height="4.5" rx="1" fill="currentColor" />{#if voice.deafened}<path d="M2 2l12 12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />{/if}</svg>
      </button>
      <button class="ic" class:hear={voice.hearSelf} onclick={() => voice.setHearSelf(!voice.hearSelf)} title={voice.hearSelf ? t("Kendini duymayı kapat") : t("Kendini duy (kulaklıkla)")} aria-pressed={voice.hearSelf}>
        <svg width="16" height="16" viewBox="0 0 16 16"><path d="M5 6.5a3 3 0 1 1 5.2 2c-.9.9-1.7 1.4-1.7 2.8a2 2 0 0 1-3.5 1.3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /><path d="M7 7a1 1 0 0 1 2 0" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />{#if voice.hearSelf}<path d="M12.5 3.5a5 5 0 0 1 0 6" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />{/if}</svg>
      </button>
      <button class="ic" class:live={screenShare.sharing} onclick={shareButton} disabled={screenShare.starting} title={screenShare.sharing ? t("Ekran paylaşımını bitir") : t("Ekranını paylaş")} aria-pressed={screenShare.sharing} aria-expanded={sharePick}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />{#if screenShare.sharing}<path d="m6 5 4 4M10 5 6 9" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />{:else}<path d="M8 9.2V4.8M6.2 6.5 8 4.7l1.8 1.8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />{/if}</svg>
      </button>
      <button class="ic" onclick={openSettings} title={t("Ses ayarları")}>
        <svg width="16" height="16" viewBox="0 0 16 16"><circle cx="8" cy="8" r="2.2" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
      </button>
      <button class="ic leave" onclick={leave} title={t("Kanaldan ayrıl")}>
        <svg width="16" height="16" viewBox="0 0 16 16"><path d="M2 9.5c3.5-3 8.5-3 12 0l-1.6 1.8-2.4-1V8.8a7 7 0 0 0-4 0v1.5l-2.4 1z" fill="currentColor" /></svg>
      </button>
      </div>
      {#if sharePick}
        <div class="share" role="dialog" aria-label={t("Ekran paylaşımı ayarları")}>
          <span class="lab">{t("Kalite")}</span>
          <div class="seg" role="radiogroup" aria-label={t("Kalite")}>
            {#each [720, 1080] as r}
              <button role="radio" aria-checked={pickRes === r} class:on={pickRes === r} onclick={() => (pickRes = r as ScreenRes)}>{r}p</button>
            {/each}
          </div>
          <span class="lab">{t("Kare hızı")}</span>
          <div class="seg" role="radiogroup" aria-label={t("Kare hızı")}>
            {#each FPS_CHOICES as f}
              <button role="radio" aria-checked={pickFps === f} class:on={pickFps === f} onclick={() => (pickFps = f)}>{f}</button>
            {/each}
          </div>
          <p class="hint">{t("Kareler sadece izleyenlere gider; kimse izlemiyorsa ağ kullanılmaz. Yavaş bilgisayarlarda 720p ve 30 fps daha akıcıdır.")}</p>
          <div class="sacts">
            <button onclick={() => (sharePick = false)}>{t("Vazgeç")}</button>
            <button class="primary" onclick={startShare}>{t("Paylaşmaya başla")}</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .voice { display: flex; flex-direction: column; gap: 4px; }
  .chan { border: 0; background: transparent; display: flex; align-items: center; gap: 9px; padding: 8px 10px; color: var(--muted); border-radius: 8px; text-align: left; }
  .chan:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .chan.on { color: var(--text); }
  .name { flex: 1; }
  .join { font-size: 12px; color: var(--accent); font-weight: 600; }
  ul { list-style: none; margin: 0 0 4px; padding: 0 0 0 26px; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; flex-direction: column; font-size: 13px; color: var(--muted); }
  .person { all: unset; display: flex; align-items: center; gap: 8px; cursor: pointer; border-radius: 6px; padding: 1px 4px 1px 0; }
  .person:disabled { cursor: default; }
  .person:not(:disabled):hover { background: rgba(255, 255, 255, 0.04); }
  .tag { font-size: 10.5px; padding: 0 6px; border-radius: 10px; background: rgba(255, 255, 255, 0.06); color: var(--muted); }
  .tag.bad { color: var(--bad); background: rgba(248, 113, 113, 0.1); }
  .tag.warn { color: var(--warn); background: rgba(245, 180, 74, 0.1); }
  .vol { display: flex; align-items: center; gap: 8px; padding: 4px 4px 2px 30px; }
  .vol input { flex: 1; accent-color: var(--accent); min-width: 0; }
  .bar.pending { background: rgba(245, 180, 74, 0.08); border-color: rgba(245, 180, 74, 0.3); }
  .wait { color: var(--warn); font-size: 12.5px; font-weight: 600; }
  .resume { font-size: 12.5px; color: var(--warn); border-color: rgba(245, 180, 74, 0.4); background: rgba(245, 180, 74, 0.08); padding: 6px 10px; }
  li.talk { color: var(--text); }
  li.talk .person { color: var(--text); }
  .who { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; }
  .bar { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 12px; background: rgba(61, 220, 151, 0.08); border: 1px solid rgba(61, 220, 151, 0.25); }
  .status { min-width: 0; display: flex; flex-direction: column; line-height: 1.25; padding: 0 4px; }
  .controls { display: grid; grid-template-columns: repeat(6, 1fr); gap: 4px; }
  .ic.live { color: #fff; background: var(--accent); }
  .ic.live:hover { background: var(--accent-hi); }
  .watch { align-self: flex-start; margin: 3px 0 0 30px; display: inline-flex; align-items: center; gap: 6px; font-size: 11.5px; padding: 3px 9px; border-radius: 7px; color: var(--accent-hi); background: var(--accent-soft); border-color: transparent; }
  .watch.on { background: var(--accent); color: #fff; }
  .mine-live { margin: 2px 0 0 30px; font-size: 11.5px; color: var(--accent-hi); }
  .bar { position: relative; }
  .share { position: absolute; left: 0; right: 0; bottom: calc(100% + 8px); z-index: 20; display: grid; gap: 7px; padding: 12px; border-radius: 12px; background: #121826; border: 1px solid var(--line); box-shadow: 0 18px 40px -12px rgba(0, 0, 0, 0.8); }
  .lab { font-size: 11.5px; color: var(--muted); }
  .seg { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; gap: 3px; padding: 3px; border-radius: 9px; background: rgba(255, 255, 255, 0.03); border: 1px solid var(--line); }
  .seg button { border: 0; background: transparent; padding: 5px 0; border-radius: 6px; font-size: 12.5px; color: var(--muted); }
  .seg button.on { background: var(--accent); color: #fff; }
  .hint { margin: 2px 0 0; font-size: 11.5px; line-height: 1.45; color: var(--faint); }
  .sacts { display: flex; justify-content: flex-end; gap: 6px; }
  .sacts button { font-size: 12.5px; padding: 5px 10px; }
  .status .faint { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ok { color: var(--ok); font-size: 12.5px; font-weight: 600; }
  .ic { width: 100%; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; border-color: transparent; background: transparent; color: var(--muted); }
  .ic:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }
  .ic.active { color: var(--bad); }
  .ic.hear { color: var(--accent-hi); background: var(--accent-soft); }
  .ic.leave:hover { color: #fff; background: #c42b1c; }
</style>
