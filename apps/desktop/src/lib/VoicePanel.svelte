<script lang="ts">
  import { app } from "./state.svelte";
  import { voice, BT_MIC } from "./voice.svelte";
  import { screenShare } from "./screen.svelte";
  import { camera } from "./camera.svelte";
  import Avatar from "./Avatar.svelte";
  import { t, yuzde } from "./i18n.svelte";

  const inside = $derived(app.team?.members.filter((m) => m.in_voice || (m.me && voice.joined)) ?? []);
  const me = $derived(app.team?.members.find((m) => m.me));
  const waiting = $derived(voice.joined ? inside.filter((m) => !m.me && !m.voice_connected) : []);
  let volFor = $state<string | null>(null);
  /** Kendi yayınımızın küçük penceresi açık mı. */
  let livePop = $state(false);
  $effect(() => {
    if (!screenShare.sharing) livePop = false;
  });
  function toggleLivePop() {
    livePop = !livePop;
    // Pencere kapanınca küçük önizleme de kapanır: arkada çizim kalmasın.
    if (!livePop && screenShare.selfView === "mini") screenShare.viewSelf("off");
  }
  function watchPeer(m: { id: string; screen?: import("./api").ScreenInfo | null }) {
    screenShare.watch(screenShare.watching === m.id ? null : m.id, m.screen ?? undefined);
  }

  function shareButton() {
    if (screenShare.sharing) screenShare.stop();
    else screenShare.openPicker();
  }
  /** Küçük önizlemenin tuvali: açıldığında bağla, kapanınca bırak. */
  function mini(node: HTMLCanvasElement) {
    screenShare.attachMini(node);
    return { destroy: () => screenShare.attachMini(null) };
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

  const camsOn = $derived(inside.filter((m) => !m.me && m.camera).length + (camera.on ? 1 : 0));
  async function toggleCamera() {
    await camera.toggle();
    if (camera.error) app.notify(camera.error, "error");
    // Kamerayı açınca kendini görebilesin diye sahne de açılsın.
    else if (camera.on && !screenShare.watching && screenShare.selfView !== "full") screenShare.stage = true;
  }

  async function join() {
    await voice.join(me?.id ?? "");
    // Kontrol istekleri ve kamera kareleri ekrana bakmasan da gelsin.
    if (voice.joined) screenShare.subscribe().catch(() => {});
    await app.reload();
    if (voice.error) app.notify(voice.error, "error");
    // Bluetooth kulaklığın mikrofonu açıldıysa kulaklık telefon kalitesine düşüyor; nedenini bir kere söyle.
    else if (voice.joined && voice.btAvoided && !btTold) {
      btTold = true;
      app.notify(t("Bluetooth kulaklık net kalsın diye \"{mic}\" kullanılıyor. Kulaklığın mikrofonunu istersen Ses ayarlarında Giriş aygıtından seçebilirsin.", { mic: voice.btAvoided }));
    } else if (voice.joined && BT_MIC.test(voice.activeMic) && !btTold) {
      btTold = true;
      app.notify(t("Bluetooth kulaklığın mikrofonu açık, bu yüzden Windows kulaklığı telefon kalitesine düşürdü. Ses ayarlarından bilgisayarın mikrofonunu seçersen kulaklık net kalır."));
    }
  }
  let btTold = false;
  // Yerel penceredeki "Katıl" buraya geldi: bir daha bastırmadan gir.
  $effect(() => {
    if (!app.sesIstek) return;
    app.sesIstek = false;
    if (!voice.joined && !voice.joining) join();
  });
  async function leave() {
    screenShare.pickerOpen = false;
    await camera.reset();
    await screenShare.reset();
    await voice.leave();
    await app.reload();
  }
</script>

<div class="voice" class:card={!voice.joined}>
  <button class="chan" class:on={voice.joined} onclick={() => (voice.joined ? null : join())} disabled={voice.joining} title={voice.joined ? t("Ses kanalındasın") : t("Ses kanalına katıl")}>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 6h2.5L9 3v10L5.5 10H3z" fill="currentColor" /><path d="M11.5 5.5a3.5 3.5 0 0 1 0 5M13.2 3.8a6 6 0 0 1 0 8.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
    <span class="name">{t("Ses kanalı")}</span>
    {#if !voice.joined}<span class="join">{voice.joining ? t("Bağlanıyor…") : t("Katıl")}</span>{/if}
  </button>
  {#if inside.length}
    <ul>
      {#each inside as m (m.id)}
        <li class:talk={!!voice.speaking[m.id]}>
          <button class="person" disabled={(m.me && !(m.screen && screenShare.sharing)) || !voice.joined} onclick={() => (m.me ? toggleLivePop() : (volFor = volFor === m.id ? null : m.id))} title={m.me ? (m.screen ? t("Kendi yayınını izle") : "") : t("Ses düzeyini ayarla")}>
            <Avatar id={m.id} name={m.name} size={22} speaking={!!voice.speaking[m.id]} />
            <span class="who">{m.name}{#if m.me}<span class="faint">&nbsp;({t("sen")})</span>{/if}</span>
            {#if m.screen}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span
                class="live"
                class:on={m.me ? livePop : screenShare.watching === m.id}
                title={m.me ? t("Kendi yayınını izle") : t("{name} yayında, izlemek için tıkla", { name: m.name })}
                onclick={(e) => {
                  e.stopPropagation();
                  if (!voice.joined) return;
                  if (m.me) toggleLivePop();
                  else watchPeer(m);
                }}>{t("YAYINDA")}</span>
            {/if}
            {#if m.camera}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span
                class="cam"
                title={m.me ? t("Kameran açık") : t("{name} kamerası açık, görmek için tıkla", { name: m.name })}
                onclick={(e) => {
                  e.stopPropagation();
                  if (voice.joined) screenShare.stage = true;
                }}><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="4" width="9" height="8" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="m10.5 7 4-2.2v6.4l-4-2.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg></span>
            {/if}
            {#if m.me && voice.deafened}<span class="tag bad" title={t("Sağırlaştırıldı")}>{t("sağır")}</span>
            {:else if m.me && voice.micDown}<span class="tag warn" title={t("Mikrofon açılamadı, dinleme modundasın")}>{t("dinliyor")}</span>
            {:else if m.me && voice.muted}<span class="tag bad" title={t("Mikrofon kapalı")}>{t("sessiz")}</span>
            {:else if m.me && voice.settings.pttMode}<span class="tag" class:ptt={voice.pttDown} title={t("Bas-konuş: {key}", { key: voice.settings.pttLabel })}>{voice.pttDown ? t("konuşuyor") : voice.settings.pttLabel}</span>
            {:else if voice.speaking[m.id]}<span class="wave" aria-label={t("konuşuyor")}><i></i><i></i><i></i></span>
            {:else if !m.me && voice.joined && !m.voice_connected}<span class="tag warn" title={t("Ses bağlantısı kuruluyor")}>{t("bağlanıyor")}</span>
            {:else if !m.me && voice.peerVolume(m.id) !== 100}<span class="tag num">{yuzde(voice.peerVolume(m.id))}</span>{/if}
          </button>
          {#if m.screen && voice.joined}
            {#if m.me}
              {#if livePop && screenShare.sharing}
                <div class="livepop" role="dialog" aria-label={t("Kendi yayının")}>
                  <div class="lp-head">
                    <span class="live on">{t("YAYINDA")}</span>
                    <span class="lp-meta num" title={screenShare.source?.title ?? ""}>{#if screenShare.source}<b>{screenShare.source.kind === "screen" ? t("Ekran") : screenShare.source.app || screenShare.source.title}</b> · {/if}{m.screen.height}p · {m.screen.fps} fps</span>
                    <button class="lp-x" aria-label={t("Kapat")} onclick={toggleLivePop}>×</button>
                  </div>
                  {#if screenShare.selfView === "mini"}
                    <canvas class="lp-video" use:mini></canvas>
                  {:else}
                    <p class="lp-hint">{t("Başkalarının gördüğünü sen de izleyebilirsin. Önizleme açık değilken ek bellek ya da işlemci harcanmaz.")}</p>
                  {/if}
                  <div class="lp-acts">
                    {#if screenShare.selfView === "mini"}
                      <button onclick={() => screenShare.viewSelf("off")}>{t("Önizlemeyi kapat")}</button>
                      <button onclick={() => { screenShare.viewSelf("full"); livePop = false; }}>{t("Büyük izle")}</button>
                    {:else}
                      <button class="primary" onclick={() => screenShare.viewSelf("mini")}>{t("Yayınımı izle")}</button>
                      <button onclick={() => { screenShare.viewSelf("full"); livePop = false; }}>{t("Büyük izle")}</button>
                    {/if}
                    <button onclick={() => { livePop = false; screenShare.openPicker(); }}>{t("Kaynağı değiştir")}</button>
                    <button class="lp-stop" onclick={() => screenShare.stop()}>{t("Yayını bitir")}</button>
                  </div>
                </div>
              {/if}
            {:else}
              <button class="watch" class:on={screenShare.watching === m.id} onclick={() => watchPeer(m)}>
                <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
                {screenShare.watching === m.id ? t("İzliyorsun") : t("Ekranını izle")}
              </button>
            {/if}
          {/if}
          {#if volFor === m.id}
            <div class="vol">
              <input type="range" min="0" max="200" step="5" value={voice.peerVolume(m.id)} oninput={(e) => voice.setPeerVolume(m.id, +e.currentTarget.value)} aria-label={t("{name} ses düzeyi", { name: m.name })} />
              <span class="num small">{yuzde(voice.peerVolume(m.id))}</span>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if voice.joined && camsOn > 0 && !screenShare.stage && !screenShare.watching}
    <button class="watch cams-btn" onclick={() => (screenShare.stage = true)}>
      <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="4" width="9" height="8" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="m10.5 7 4-2.2v6.4l-4-2.2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
      {t("Kameraları göster ({n})", { n: camsOn })}
    </button>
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
      <button class="ic" class:live={screenShare.sharing} onclick={shareButton} disabled={screenShare.starting} title={screenShare.sharing ? t("Ekran paylaşımını bitir") : t("Ekranını paylaş")} aria-pressed={screenShare.sharing} aria-haspopup="dialog">
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />{#if screenShare.sharing}<path d="m6 5 4 4M10 5 6 9" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />{:else}<path d="M8 9.2V4.8M6.2 6.5 8 4.7l1.8 1.8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />{/if}</svg>
      </button>
      <button class="ic" class:live={camera.on} onclick={toggleCamera} disabled={camera.starting} title={camera.on ? t("Kamerayı kapat") : t("Kamerayı aç")} aria-pressed={camera.on}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="4" width="9" height="8" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="m10.5 7 4-2.2v6.4l-4-2.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />{#if !camera.on}<path d="M2 2l12 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />{/if}</svg>
      </button>
      <button class="ic" onclick={openSettings} title={t("Ses ayarları")}>
        <svg width="16" height="16" viewBox="0 0 16 16"><circle cx="8" cy="8" r="2.2" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
      </button>
      <button class="ic leave" onclick={leave} title={t("Kanaldan ayrıl")}>
        <svg width="16" height="16" viewBox="0 0 16 16"><path d="M2 9.5c3.5-3 8.5-3 12 0l-1.6 1.8-2.4-1V8.8a7 7 0 0 0-4 0v1.5l-2.4 1z" fill="currentColor" /></svg>
      </button>
      </div>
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
  /* Sese girmeden önce yereldeki ses kutusuyla aynı görünsün (çerçeveli kart); sohbete geçince kutu
     kaybolup yazı kayınca pencere değişti sanılıyordu. */
  .voice.card { padding: 7px; border-radius: 10px; background: var(--glass); border: 1px solid var(--line); }
  .voice.card .chan { height: 30px; padding: 0 6px; border-radius: 7px; color: var(--text); font-size: 13.5px; font-weight: 500; }
  .voice.card .chan svg { color: var(--muted); }
  .voice.card .join { font-size: 12.5px; color: var(--signal); }
  ul { list-style: none; margin: 0 0 4px; padding: 0 0 0 26px; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; flex-direction: column; min-width: 0; font-size: 13px; color: var(--muted); }
  .person { all: unset; display: flex; align-items: center; gap: 8px; cursor: pointer; border-radius: 6px; padding: 1px 4px 1px 0; }
  .person:disabled { cursor: default; }
  .person:not(:disabled):hover { background: rgba(255, 255, 255, 0.04); }
  .tag { font-size: 10.5px; padding: 0 6px; border-radius: 10px; background: rgba(255, 255, 255, 0.06); color: var(--muted); }
  .tag.bad { color: var(--bad); background: rgba(248, 113, 113, 0.1); }
  .tag.warn { color: var(--warn); background: var(--warn-soft); }
  .vol { display: flex; align-items: center; gap: 8px; padding: 4px 4px 2px 30px; }
  .vol input { flex: 1; accent-color: var(--accent); min-width: 0; }
  .bar.pending { background: var(--warn-soft); border-color: var(--warn-line); }
  .wait { color: var(--warn); font-size: 12.5px; font-weight: 600; }
  .resume { font-size: 12.5px; color: var(--warn); border-color: var(--warn-line); background: var(--warn-soft); padding: 6px 10px; }
  li.talk { color: var(--text); }
  .tag.ptt { color: var(--ok); border-color: rgba(61, 220, 151, 0.4); }
  /* Konuşanın yanında küçük ses dalgası. */
  .wave { margin-left: auto; display: inline-flex; gap: 2px; align-items: center; height: 12px; }
  .wave i { width: 2px; height: 100%; border-radius: 1px; background: var(--ok); animation: wv 0.9s ease-in-out infinite; }
  .wave i:nth-child(2) { animation-delay: -0.3s; }
  .wave i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes wv { 0%, 100% { transform: scaleY(0.35); } 50% { transform: scaleY(1); } }
  @media (prefers-reduced-motion: reduce) { .wave i { animation: none; } }
  li.talk .person { color: var(--text); }
  .who { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; }
  .bar { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 12px; background: rgba(61, 220, 151, 0.08); border: 1px solid rgba(61, 220, 151, 0.25); }
  .status { min-width: 0; display: flex; flex-direction: column; line-height: 1.25; padding: 0 4px; }
  .controls { display: grid; grid-template-columns: repeat(7, 1fr); gap: 4px; }
  .cam { display: inline-grid; place-items: center; width: 20px; height: 18px; border-radius: 5px; color: var(--accent-hi); background: var(--accent-soft); cursor: pointer; flex: none; }
  .cams-btn { margin: 6px 0 2px 10px; }
  .ic.live { color: #fff; background: var(--accent); }
  .ic.live:hover { background: var(--accent-hi); }
  .watch { align-self: flex-start; margin: 3px 0 0 30px; display: inline-flex; align-items: center; gap: 6px; font-size: 11.5px; padding: 3px 9px; border-radius: 7px; color: var(--accent-hi); background: var(--accent-soft); border-color: transparent; }
  .watch.on { background: var(--accent); color: #fff; }
  /* Discord'daki gibi "yayında" rozeti; renkler mavi paletten. */
  .live { flex: none; font-size: 9.5px; font-weight: 700; letter-spacing: 0.06em; line-height: 1; padding: 3px 6px; border-radius: 5px; color: #fff; background: var(--accent); cursor: pointer; }
  .live:hover, .live.on { background: var(--accent-hi); }
  .livepop { margin: 6px 0 2px 30px; min-width: 0; grid-template-columns: minmax(0, 1fr); display: grid; gap: 8px; padding: 10px; border-radius: 11px; background: #121826; border: 1px solid rgba(91, 140, 255, 0.35); box-shadow: 0 14px 34px -14px rgba(0, 0, 0, 0.85); }
  .lp-head { display: flex; align-items: center; gap: 8px; }
  .lp-meta { flex: 1; min-width: 0; font-size: 11.5px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lp-meta b { color: var(--text); font-weight: 600; }
  .lp-x { border: 0; background: transparent; padding: 0 4px; color: var(--muted); font-size: 17px; line-height: 1; }
  .lp-video { width: 100%; max-height: 150px; aspect-ratio: 16 / 9; object-fit: contain; border-radius: 7px; background: #000; display: block; }
  .lp-hint { margin: 0; font-size: 11.5px; line-height: 1.45; color: var(--faint); }
  .lp-acts { display: flex; flex-wrap: wrap; gap: 5px; }
  .lp-acts button { flex: 1 1 auto; font-size: 12px; padding: 5px 8px; white-space: nowrap; }
  .lp-stop:hover { color: #fff; background: #c42b1c; border-color: transparent; }
  .bar { position: relative; }
  .status .faint { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ok { color: var(--ok); font-size: 12.5px; font-weight: 600; }
  .ic { width: 100%; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; border-color: transparent; background: transparent; color: var(--muted); }
  .ic:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }
  .ic.active { color: var(--bad); }
  .ic.hear { color: var(--accent-hi); background: var(--accent-soft); }
  .ic.leave:hover { color: #fff; background: #c42b1c; }
</style>
