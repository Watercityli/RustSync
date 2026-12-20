<script lang="ts">
  // Görüntü sahnesi: birinin ekranını izlerken, kendi yayınına bakarken ya da sadece kameralar
  // açıkken burası açılıyor. Üstte kimi izlediğin ve görüntünün durumu düz cümleyle yazıyor,
  // altta da yapabileceklerin (kontrol iste, tam ekran) tek bir çubukta duruyor.
  import { app } from "./state.svelte";
  import { screenShare } from "./screen.svelte";
  import { camera } from "./camera.svelte";
  import Avatar from "./Avatar.svelte";
  import { t } from "./i18n.svelte";
  import type { InputEvent } from "./api";

  let canvas = $state<HTMLCanvasElement | null>(null);
  let stage = $state<HTMLDivElement | null>(null);
  let full = $state(false);

  const sharers = $derived(app.team?.members.filter((m) => !m.me && m.screen) ?? []);
  const cur = $derived(sharers.find((m) => m.id === screenShare.watching) ?? null);
  /** Kendi yayınımızı büyük izliyoruz: izleyenlere giden kareler aynı tuvale çizilir. */
  const self = $derived(screenShare.selfView === "full" && !screenShare.watching);
  const me = $derived(app.team?.members.find((m) => m.me) ?? null);
  /** Ekran yoksa sahnede sadece kameralar var. */
  const screenShown = $derived(!!screenShare.watching || self);
  const cams = $derived(app.team?.members.filter((m) => !m.me && m.camera) ?? []);
  const myCam = $derived(camera.on && camera.stream ? me : null);
  const tiles = $derived(cams.length + (myCam ? 1 : 0));

  const ctl = $derived(screenShare.control);
  const controlling = $derived(!!cur && ctl.controlling === cur.id);
  const asked = $derived(!!cur && ctl.requested === cur.id);

  function close() {
    if (controlling || asked) screenShare.releaseControl();
    if (self) screenShare.viewSelf("off");
    else if (screenShare.watching) screenShare.watch(null);
    screenShare.stage = false;
  }

  $effect(() => {
    screenShare.attach(canvas);
    return () => screenShare.attach(null);
  });
  $effect(() => {
    screenShare.codecFor = (id) => app.team?.members.find((m) => m.id === id)?.screen?.codec ?? null;
    camera.codecFor = (id) => app.team?.members.find((m) => m.id === id)?.camera?.codec ?? null;
  });
  $effect(() => {
    screenShare.infoChanged(cur?.screen);
  });
  // Sahne açıkken kamerası açık herkesi izle; kapanınca hiçbirini (boşuna bant genişliği gitmesin).
  $effect(() => {
    camera.watch(cams.map((m) => m.id));
  });
  $effect(() => () => {
    camera.watch([]);
  });
  // İzlenen kişi paylaşımı bitirdi ya da kanaldan çıktı.
  let seen = false;
  $effect(() => {
    if (cur) seen = true;
    else if (seen && screenShare.watching) {
      const name = app.team?.members.find((m) => m.id === screenShare.watching)?.name ?? "";
      screenShare.watch(null);
      app.notify(t("{name} ekran paylaşımını bitirdi.", { name }));
    }
  });
  // Kimse kalmadıysa (ekran da kamera da yok) sahne kendiliğinden kapansın.
  $effect(() => {
    if (!screenShown && screenShare.stage && tiles === 0) screenShare.stage = false;
  });

  function toggleFull() {
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    else stage?.requestFullscreen().catch(() => {});
  }
  $effect(() => {
    const on = () => (full = !!document.fullscreenElement);
    document.addEventListener("fullscreenchange", on);
    return () => document.removeEventListener("fullscreenchange", on);
  });
  function onkey(e: KeyboardEvent) {
    // Kontrol ederken bütün tuşlar karşıya gidiyor; kısayollarımız devre dışı.
    if (controlling) return;
    if (e.key === "Escape" && !document.fullscreenElement) close();
    if (e.key.toLowerCase() === "f" && !(e.target instanceof HTMLInputElement) && screenShown) toggleFull();
  }

  // ---- Uzaktan kontrol: fare ve klavye tuvalden karşıya ----

  /** Tuvalde görüntünün gerçekten çizildiği alan (tam ekranda kenarlarda siyah boşluk kalabiliyor). */
  function pos(e: MouseEvent): { x: number; y: number } | null {
    const c = canvas;
    if (!c || !c.width || !c.height) return null;
    const r = c.getBoundingClientRect();
    const k = Math.min(r.width / c.width, r.height / c.height);
    const w = c.width * k;
    const h = c.height * k;
    if (!w || !h) return null;
    const left = r.left + (r.width - w) / 2;
    const top = r.top + (r.height - h) / 2;
    const x = (e.clientX - left) / w;
    const y = (e.clientY - top) / h;
    return { x: Math.min(1, Math.max(0, x)), y: Math.min(1, Math.max(0, y)) };
  }
  // Tarayıcıda 0 sol, 1 orta, 2 sağ; bizde 0 sol, 1 sağ, 2 orta.
  const BTN: Record<number, number> = { 0: 0, 1: 2, 2: 1, 3: 3, 4: 4 };
  function send(ev: InputEvent) {
    screenShare.input(ev);
  }
  function onmove(e: PointerEvent) {
    if (!controlling) return;
    const p = pos(e);
    if (p) send({ t: "move", ...p });
  }
  function ondown(e: PointerEvent) {
    if (!controlling) return;
    e.preventDefault();
    stage?.focus();
    canvas?.setPointerCapture(e.pointerId);
    const p = pos(e);
    if (p) send({ t: "move", ...p });
    if (e.button in BTN) send({ t: "btn", b: BTN[e.button], down: true });
  }
  function onup(e: PointerEvent) {
    if (!controlling) return;
    e.preventDefault();
    if (e.button in BTN) send({ t: "btn", b: BTN[e.button], down: false });
  }
  function onwheel(e: WheelEvent) {
    if (!controlling) return;
    e.preventDefault();
    // Piksel cinsinden ~100 = bir çentik; Windows'ta bir çentik 120.
    const m = e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? 800 : 1;
    const dy = Math.round(-e.deltaY * m * 1.2);
    const dx = Math.round(e.deltaX * m * 1.2);
    if (dx || dy) send({ t: "wheel", dx, dy });
  }
  function onkeydown(e: KeyboardEvent) {
    if (!controlling || !e.code) return;
    e.preventDefault();
    e.stopPropagation();
    send({ t: "key", code: e.code, down: true });
  }
  function onkeyup(e: KeyboardEvent) {
    if (!controlling || !e.code) return;
    e.preventDefault();
    e.stopPropagation();
    send({ t: "key", code: e.code, down: false });
  }
  // Odak kaçarsa (Alt+Tab vs.) basılı kalan tuş karşıda takılı kalmasın.
  function onblur() {
    screenShare.releaseHeld();
  }
  $effect(() => {
    if (controlling) stage?.focus();
  });

  /** Kendi kameramızın önizlemesi. */
  function selfCam(node: HTMLVideoElement, s: MediaStream | null) {
    node.srcObject = s;
    return {
      update(n: MediaStream | null) {
        node.srcObject = n;
      },
      destroy() {
        node.srcObject = null;
      },
    };
  }
  function remoteCam(node: HTMLCanvasElement, id: string) {
    camera.attach(id, node);
    return { destroy: () => camera.attach(id, null) };
  }

  const status = $derived.by(() => {
    if (self) return me?.screen ? t("Başkalarının gördüğü görüntü · {h}p · {fps} fps", { h: me.screen.height, fps: me.screen.fps }) : t("Başkalarının gördüğü görüntü");
    if (!cur) return t("{n} kamera açık", { n: tiles });
    const s = screenShare.viewStats;
    if (screenShare.waitingKey || !s.fps) return t("Görüntü bağlanıyor…");
    const quality = s.h >= 1000 ? t("Net görüntü") : s.h >= 700 ? t("İyi görüntü") : t("Düşük çözünürlük");
    return `${quality} · ${s.w}×${s.h} · ${s.fps} fps · ${(s.kbps / 1000).toFixed(1)} Mbit/sn`;
  });
</script>

<svelte:window onkeydown={onkey} onblur={onblur} />

<section class="viewer" aria-label={t("Görüntü")}>
  <header>
    <div class="who">
      {#if self && me}<Avatar id={me.id} name={me.name} size={30} />{:else if cur}<Avatar id={cur.id} name={cur.name} size={30} />{/if}
      <div class="titles">
        <strong>
          {#if self}{t("Senin yayının")}<span class="live">{t("YAYINDA")}</span>
          {:else if cur}{t("{name} ekranını izliyorsun", { name: cur.name })}
          {:else}{t("Kameralar")}{/if}
        </strong>
        <span class="meta num">{status}</span>
      </div>
    </div>
    {#if !self && sharers.length > 1}
      <div class="pick" role="radiogroup" aria-label={t("Kimi izleyeceğini seç")}>
        {#each sharers as m (m.id)}
          <button role="radio" aria-checked={m.id === screenShare.watching} class:on={m.id === screenShare.watching} onclick={() => screenShare.watch(m.id, m.screen ?? undefined)}>
            <Avatar id={m.id} name={m.name} size={18} />{m.name}
          </button>
        {/each}
      </div>
    {/if}
    <button class="close" onclick={close}>
      <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
      {screenShown ? t("İzlemeyi bırak") : t("Kapat")}
    </button>
  </header>

  <div class="body">
    {#if screenShown}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        class="stage"
        class:ctl={controlling}
        bind:this={stage}
        ondblclick={() => !controlling && toggleFull()}
        onkeydown={onkeydown}
        onkeyup={onkeyup}
        tabindex="-1"
        role="application"
        aria-label={controlling ? t("{name} ekranını kontrol ediyorsun", { name: cur?.name ?? "" }) : t("Ekran görüntüsü")}
      >
        <canvas
          bind:this={canvas}
          onpointermove={onmove}
          onpointerdown={ondown}
          onpointerup={onup}
          onwheel={onwheel}
          oncontextmenu={(e) => controlling && e.preventDefault()}
        ></canvas>
        {#if !self && screenShare.waitingKey}
          <div class="wait"><span class="spin" aria-hidden="true"></span>{t("Görüntü bekleniyor…")}</div>
        {/if}
        {#if controlling}
          <div class="ctl-tag">{t("Kontrol sende: farenle ve klavyenle kullanabilirsin")}</div>
        {/if}
        <div class="dock" class:show={controlling || asked}>
          {#if cur}
            {#if controlling}
              <button class="primary" onclick={() => screenShare.releaseControl()}>{t("Kontrolü bırak")}</button>
            {:else if asked}
              <span class="asking"><span class="spin" aria-hidden="true"></span>{t("{name} onayını bekliyor…", { name: cur.name })}</span>
              <button onclick={() => screenShare.releaseControl()}>{t("Vazgeç")}</button>
            {:else if cur.screen?.control !== false}
              <button onclick={() => screenShare.requestControl()} title={t("{name} izin verirse fareni ve klavyeni onun ekranında kullanabilirsin.", { name: cur.name })}>
                <svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 2l9.5 5.2-4.1 1 2.3 4.4-1.6.8-2.3-4.4L3.8 12z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
                {t("Kontrol iste")}
              </button>
            {/if}
          {/if}
          <button class="ic" onclick={toggleFull} title={full ? t("Tam ekrandan çık (F)") : t("Tam ekran (F)")} aria-label={full ? t("Tam ekrandan çık (F)") : t("Tam ekran (F)")}>
            <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
              {#if full}<path d="M6 2v4H2M10 2v4h4M6 14v-4H2M10 14v-4h4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
              {:else}<path d="M2 6V2h4M14 6V2h-4M2 10v4h4M14 10v4h-4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />{/if}
            </svg>
          </button>
        </div>
      </div>
    {/if}

    {#if tiles > 0}
      <div class="cams" class:grid={!screenShown}>
        {#if myCam}
          <figure class="tile">
            <video use:selfCam={camera.stream} autoplay muted playsinline class="mirror"></video>
            <figcaption>{t("Sen")}</figcaption>
          </figure>
        {/if}
        {#each cams as m (m.id)}
          <figure class="tile">
            <canvas use:remoteCam={m.id}></canvas>
            {#if !camera.live[m.id]}<div class="tile-wait"><Avatar id={m.id} name={m.name} size={40} /></div>{/if}
            <figcaption>{m.name}</figcaption>
          </figure>
        {/each}
      </div>
    {:else if !screenShown}
      <div class="empty">{t("Şu an kamerası açık kimse yok.")}</div>
    {/if}
  </div>
</section>

<style>
  .viewer { position: absolute; inset: 0; display: flex; flex-direction: column; background: var(--bg, #0b0f17); z-index: 5; }
  header { display: flex; align-items: center; gap: 14px; padding: 12px 18px; border-bottom: 1px solid var(--line); }
  .who { display: flex; align-items: center; gap: 11px; min-width: 0; flex: 1; }
  .titles { display: flex; flex-direction: column; min-width: 0; line-height: 1.3; }
  .titles strong { font-size: 14.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: 12px; color: var(--muted); }
  .pick { display: flex; gap: 4px; padding: 3px; border: 1px solid var(--line); border-radius: 10px; background: rgba(255, 255, 255, 0.02); }
  .pick button { display: inline-flex; align-items: center; gap: 6px; border: 0; background: transparent; padding: 4px 10px 4px 5px; border-radius: 7px; font-size: 12.5px; color: var(--muted); }
  .pick button.on { background: var(--accent-soft); color: var(--text); }
  .close { display: inline-flex; align-items: center; gap: 7px; font-size: 13px; padding: 6px 12px; }
  .body { position: relative; flex: 1; min-height: 0; display: flex; }
  .stage { position: relative; flex: 1; min-width: 0; min-height: 0; overflow: hidden; display: grid; place-items: center; background: #000; outline: none; }
  .stage.ctl { box-shadow: inset 0 0 0 2px var(--accent-hi); }
  /* Telefonun dik görüntüsünde sadece üst yarı görünüyordu: ızgara satırı tuvalin kendi yüksekliğine
     uzuyor, max-height %100 de işe yaramıyordu. Tuval artık alanı tamamen kaplıyor, görüntü object-fit
     ile oranı korunarak sığıyor (dik, yatık, hepsi). Fare konumu hesabı bu boşlukları zaten biliyor. */
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; display: block; }
  .live { margin-left: 8px; vertical-align: 2px; font-size: 9.5px; font-weight: 700; letter-spacing: 0.06em; padding: 3px 6px; border-radius: 5px; color: #fff; background: var(--accent); }
  .wait { position: absolute; display: flex; align-items: center; gap: 10px; color: var(--muted); font-size: 13px; }
  .spin { width: 14px; height: 14px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.15); border-top-color: var(--accent-hi); animation: sp 0.8s linear infinite; flex: none; }
  @keyframes sp { to { transform: rotate(360deg); } }
  .ctl-tag { position: absolute; top: 12px; left: 50%; transform: translateX(-50%); padding: 6px 12px; border-radius: 999px; font-size: 12px; color: #fff; background: rgba(30, 90, 200, 0.85); pointer-events: none; white-space: nowrap; }
  .dock { position: absolute; bottom: 16px; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 8px; padding: 8px; border-radius: 14px; background: rgba(12, 18, 30, 0.86); border: 1px solid rgba(255, 255, 255, 0.08); opacity: 0; transition: opacity 0.18s; }
  .stage:hover .dock, .dock:focus-within, .dock.show { opacity: 1; }
  .dock button { display: inline-flex; align-items: center; gap: 7px; font-size: 13px; padding: 6px 12px; }
  .dock .ic { width: 34px; height: 32px; padding: 0; justify-content: center; }
  .asking { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--muted); padding: 0 6px; }
  .cams { display: flex; flex-direction: column; gap: 10px; padding: 10px; width: 232px; overflow-y: auto; border-left: 1px solid var(--line); }
  .cams.grid { flex: 1; width: auto; border: 0; flex-direction: row; flex-wrap: wrap; align-content: center; justify-content: center; gap: 14px; padding: 24px; }
  .tile { position: relative; margin: 0; aspect-ratio: 16 / 9; border-radius: 12px; overflow: hidden; background: #05080e; border: 1px solid var(--line); flex: none; }
  .cams.grid .tile { width: min(46%, 560px); }
  .tile canvas, .tile video { width: 100%; height: 100%; object-fit: cover; display: block; max-width: none; max-height: none; }
  .mirror { transform: scaleX(-1); }
  .tile figcaption { position: absolute; left: 8px; bottom: 8px; font-size: 12px; padding: 3px 8px; border-radius: 6px; background: rgba(0, 0, 0, 0.55); color: #fff; }
  .tile-wait { position: absolute; inset: 0; display: grid; place-items: center; }
  .empty { margin: auto; color: var(--muted); font-size: 13px; }
</style>
