<script lang="ts">
  // Kendi ekran paylaşımı seçicimiz. WebView2'nin gri penceresinin yerine geçiyor.
  // Önizlemeler sadece bu pencere açıkken çekiliyor; kapanınca hepsi bırakılıyor, RAM'de bir şey kalmıyor.
  import { streamAudio } from "./streamAudio.svelte";
  import { onDestroy, onMount } from "svelte";
  import { app } from "./state.svelte";
  import { screenShare, FPS_CHOICES, type ScreenRes, type ScreenSource, type ScreenThumb } from "./screen.svelte";
  import { t } from "./i18n.svelte";

  type Tab = "window" | "screen";
  const TAB_KEY = "rustsync.screen.tab";
  /** Kart önizlemesinin en büyük boyutu (piksel). Ekran yoğunluğu yüksekse biraz büyütüyoruz. */
  const TW = Math.round(300 * Math.min(2, window.devicePixelRatio || 1));
  const TH = Math.round((TW * 9) / 16);

  let list = $state<ScreenSource[]>([]);
  let loaded = $state(false);
  let failed = $state<string | null>(null);
  let tab = $state<Tab>(initialTab());
  let picked = $state<string | null>(screenShare.source?.id ?? null);
  let res = $state<ScreenRes>(screenShare.res);
  let fps = $state<number>(screenShare.fps);
  /** id → son önizleme. `$state.raw`: içindeki büyük diziler derin izlenmesin. */
  let thumbs = $state.raw<Record<string, ScreenThumb | null>>({});
  let alive = true;

  const windows = $derived(list.filter((s) => s.kind === "window"));
  const screens = $derived(list.filter((s) => s.kind === "screen"));
  const shown = $derived(tab === "window" ? windows : screens);
  const chosen = $derived(list.find((s) => s.id === picked) ?? null);
  const switching = $derived(screenShare.sharing);

  function initialTab(): Tab {
    try {
      return localStorage.getItem(TAB_KEY) === "screen" ? "screen" : "window";
    } catch {
      return "window";
    }
  }
  function setTab(v: Tab) {
    tab = v;
    try {
      localStorage.setItem(TAB_KEY, v);
    } catch {}
    // Sekme değişince seçim de o sekmenin içinden olsun.
    if (!shown.some((s) => s.id === picked)) picked = defaultPick();
    refreshThumbs();
  }
  function defaultPick() {
    if (tab === "screen") return (screens.find((s) => s.primary) ?? screens[0])?.id ?? null;
    return null;
  }

  async function loadList() {
    try {
      const l = await screenShare.sources();
      if (!alive) return;
      list = l;
      failed = null;
      // Kapanan pencerelerin önizlemesini de unut.
      const ids = new Set(l.map((s) => s.id));
      if (Object.keys(thumbs).some((k) => !ids.has(k))) thumbs = Object.fromEntries(Object.entries(thumbs).filter(([k]) => ids.has(k)));
      if (!loaded) {
        loaded = true;
        // Pencere yoksa (hepsi simge durumunda değil, gerçekten yok) ekranlar sekmesiyle aç.
        if (tab === "window" && !l.some((s) => s.kind === "window" && !s.own)) tab = "screen";
        if (!picked || !l.some((s) => s.id === picked)) picked = defaultPick();
      } else if (picked && !ids.has(picked)) picked = defaultPick();
    } catch (e) {
      failed = e instanceof Error ? e.message : String(e);
      loaded = true;
    }
  }

  // Önizlemeler tek tek ve sırayla geliyor; aralarda arayüze nefes aldırıyoruz. İlk turda hepsi, sonra
  // sadece ekranda görünen kartlar yenileniyor. Kendi penceremiz (RustSync) bir kez, sadece simgesi için soruluyor.
  const visible = new Set<string>();
  let running = false;
  let again = false;
  const breathe = () => new Promise<void>((r) => setTimeout(r, 30));
  async function refreshThumbs() {
    if (running) {
      again = true;
      return;
    }
    running = true;
    try {
      do {
        again = false;
        const firstTime = shown.filter((s) => !(s.id in thumbs));
        const stale = shown.filter((s) => s.id in thumbs && visible.has(s.id) && !s.own && !s.minimized);
        for (const s of [...firstTime, ...stale]) {
          if (!alive) return;
          const th = await screenShare.thumb(s.id, TW, TH);
          if (!alive) return;
          // Simge değişmiyor: eskisini tut ki simge tuvali boşuna yeniden çizilmesin.
          const prev = thumbs[s.id];
          if (th && prev?.icon) th.icon = prev.icon;
          thumbs = { ...thumbs, [s.id]: th };
          await breathe();
        }
      } while (again && alive);
    } finally {
      running = false;
    }
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  async function loop() {
    if (!alive) return;
    // Pencere arkadaysa (simge durumunda) hiç uğraşma.
    if (!document.hidden) {
      await loadList();
      await refreshThumbs();
    }
    if (!alive) return;
    timer = setTimeout(loop, 3000);
  }

  /** Kart ekranda görünüyor mu? Kaydırınca görünmeyenlerin önizlemesi yenilenmiyor. */
  let io: IntersectionObserver | undefined;
  function seen(node: HTMLElement, id: string) {
    node.dataset.sid = id;
    io ??= new IntersectionObserver((es) => {
      for (const e of es) {
        const k = (e.target as HTMLElement).dataset.sid;
        if (!k) continue;
        if (e.isIntersecting) visible.add(k);
        else visible.delete(k);
      }
    });
    io.observe(node);
    return {
      destroy() {
        io?.unobserve(node);
        visible.delete(id);
      },
    };
  }

  onMount(() => {
    // Seçici açıkken arkadaki animasyonlar (konuşma dalgası vs.) dursun; zaten koyu perdenin arkasındalar.
    document.documentElement.classList.add("sp-open");
    loop();
  });
  onDestroy(() => {
    document.documentElement.classList.remove("sp-open");
    alive = false;
    io?.disconnect();
    clearTimeout(timer);
    thumbs = {};
    list = [];
  });

  function close() {
    screenShare.pickerOpen = false;
  }
  async function go() {
    const s = chosen;
    if (!s || screenShare.starting) return;
    await screenShare.start(s, res, fps);
    if (screenShare.error) app.notify(screenShare.error, "error");
    else close();
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "Enter" && chosen && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      go();
    }
  }

  /** Önizlemeyi tuvale basar; yeni önizleme gelince günceller. */
  function paint(node: HTMLCanvasElement, th: ScreenThumb | null | undefined) {
    const draw = (v: ScreenThumb | null | undefined) => {
      if (!v || v.blank || v.width < 1 || v.height < 1) return;
      if (node.width !== v.width || node.height !== v.height) {
        node.width = v.width;
        node.height = v.height;
      }
      node.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(v.rgba), v.width, v.height), 0, 0);
    };
    draw(th);
    return {
      update: draw,
      destroy() {
        // Tuvalin belleğini hemen bırak.
        node.width = 0;
        node.height = 0;
      },
    };
  }
  /** 32x32 uygulama simgesi. */
  function icon(node: HTMLCanvasElement, rgba: Uint8ClampedArray | null | undefined) {
    const draw = (v: Uint8ClampedArray | null | undefined) => {
      node.width = 32;
      node.height = 32;
      if (v) node.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(v), 32, 32), 0, 0);
    };
    draw(rgba);
    return { update: draw };
  }

  function sub(s: ScreenSource) {
    if (s.kind === "screen") return `${s.width}×${s.height}${s.primary ? " · " + t("ana ekran") : ""}`;
    return s.app && s.app !== s.title ? s.app : `${s.width}×${s.height}`;
  }
  function name(s: ScreenSource, i: number) {
    if (s.kind === "screen") return s.title || t("Ekran {n}", { n: i + 1 });
    return s.title;
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="sp-title">
    <header>
      <span class="badge" aria-hidden="true">
        <svg width="20" height="20" viewBox="0 0 16 16"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /><path d="M8 9.2V4.8M6.2 6.5 8 4.7l1.8 1.8" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </span>
      <div>
        <h2 id="sp-title">{switching ? t("Başka bir şey paylaş") : t("Ne paylaşmak istiyorsun?")}</h2>
        <p class="muted">{t("Seçtiğin pencere ya da ekran ses kanalındakilere gider. Kimse izlemiyorsa hiçbir şey gönderilmez.")}</p>
      </div>
      <button class="x" aria-label={t("Kapat")} onclick={close}>
        <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="m4.2 4.2 5.6 5.6M9.8 4.2l-5.6 5.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
      </button>
    </header>

    <div class="tabs" role="tablist" aria-label={t("Kaynak türü")}>
      <button role="tab" aria-selected={tab === "window"} class:on={tab === "window"} onclick={() => setTab("window")}>
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="11" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M1.5 5.5h13" stroke="currentColor" stroke-width="1.3" /></svg>
        {t("Pencereler")}<span class="count num">{loaded ? windows.length : "…"}</span>
      </button>
      <button role="tab" aria-selected={tab === "screen"} class:on={tab === "screen"} onclick={() => setTab("screen")}>
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
        {t("Ekranlar")}<span class="count num">{loaded ? screens.length : "…"}</span>
      </button>
    </div>

    <div class="grid" role="listbox" aria-label={tab === "window" ? t("Pencereler") : t("Ekranlar")}>
      {#if !loaded}
        {#each Array(6) as _}
          <div class="card skel" aria-hidden="true"><div class="thumb"></div><div class="meta"><i></i><i class="short"></i></div></div>
        {/each}
      {:else if failed}
        <p class="empty">{t("Pencereler listelenemedi: {error}", { error: failed })}</p>
      {:else if !shown.length}
        <p class="empty">{tab === "window" ? t("Paylaşılabilecek açık pencere yok. Bir uygulama aç ya da bütün ekranı paylaş.") : t("Ekran bulunamadı.")}</p>
      {:else}
        {#each shown as s, i (s.id)}
          {@const th = thumbs[s.id]}
          <button
            use:seen={s.id}
            class="card"
            role="option"
            aria-selected={picked === s.id}
            class:on={picked === s.id}
            onclick={() => (picked = s.id)}
            ondblclick={() => {
              picked = s.id;
              go();
            }}
            title={s.title}
          >
            <div class="thumb">
              {#if th && !th.blank}
                <canvas use:paint={th}></canvas>
              {:else if th || s.minimized}
                <!-- Önizleme çekilemedi (simge durumunda ya da GPU ile çizen pencere): simgesiyle gösterelim. -->
                <div class="ph">
                  {#if th?.icon}<canvas class="ph-ic" use:icon={th.icon}></canvas>{:else}<svg width="30" height="30" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="11" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.1" /><path d="M1.5 5.5h13" stroke="currentColor" stroke-width="1.1" /></svg>{/if}
                  <span>{s.minimized ? t("Simge durumunda") : t("Önizleme yok")}</span>
                </div>
              {:else}
                <div class="ph loading" aria-hidden="true"></div>
              {/if}
              {#if screenShare.sharing && screenShare.source?.id === s.id}<span class="flag live">{t("YAYINDA")}</span>
              {:else if s.own}<span class="flag">RustSync</span>{/if}
              {#if picked === s.id}
                <span class="tick" aria-hidden="true"><svg width="12" height="12" viewBox="0 0 16 16"><path d="m3.5 8.5 3 3 6-7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
              {/if}
            </div>
            <div class="meta">
              {#if s.kind === "window"}
                {#if th?.icon}<canvas class="ic" use:icon={th.icon} aria-hidden="true"></canvas>{:else}<span class="ic blank" aria-hidden="true"></span>{/if}
              {:else}
                <span class="ic scr" aria-hidden="true"><svg width="14" height="14" viewBox="0 0 16 16"><rect x="1.5" y="2.5" width="13" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.5 14h5M8 11.5V14" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg></span>
              {/if}
              <span class="txt">
                <strong>{name(s, i)}</strong>
                <span class="faint num">{sub(s)}</span>
              </span>
            </div>
          </button>
        {/each}
      {/if}
    </div>

    <footer>
      <div class="opts">
        <div class="opt">
          <span class="lab">{t("Kalite")}</span>
          <div class="seg" role="radiogroup" aria-label={t("Kalite")}>
            {#each [720, 1080] as r}
              <button role="radio" aria-checked={res === r} class:on={res === r} onclick={() => (res = r as ScreenRes)}>{r}p</button>
            {/each}
          </div>
        </div>
        <div class="opt">
          <span class="lab">{t("Kare hızı")}</span>
          <div class="seg" role="radiogroup" aria-label={t("Kare hızı")}>
            {#each FPS_CHOICES as f}
              <button role="radio" aria-checked={fps === f} class:on={fps === f} onclick={() => (fps = f)}>{f}</button>
            {/each}
          </div>
        </div>
        {#if streamAudio.supported}
          <label class="check aud">
            <input type="checkbox" class="sr" checked={streamAudio.want} onchange={(e) => streamAudio.setWant(e.currentTarget.checked)} />
            <span class="knob" aria-hidden="true"></span>
            <span class="lab">{t("Bilgisayar sesini de paylaş")}</span>
          </label>
        {/if}
        <p class="hint faint">{t("Yavaş bilgisayarlarda 720p ve 30 fps daha akıcıdır.")}</p>
      </div>
      <div class="acts">
        <button class="ghost" onclick={close}>{t("Vazgeç")}</button>
        <button class="primary go" disabled={!chosen || screenShare.starting} onclick={go}>
          {#if screenShare.starting}<span class="spin" aria-hidden="true"></span>{t("Başlatılıyor…")}
          {:else if switching}{t("Bunu paylaş")}
          {:else}{t("Paylaşmaya başla")}{/if}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  /* Arkayı bulanıklaştırmıyoruz: WebView ekran kartsız çalışıyor, bulanıklık her karede işlemciyle baştan
     hesaplanıyordu (arkada biri konuşurken dalga animasyonu yüzünden saniyede 60 kez). Kasmanın büyük kısmı buydu. */
  .backdrop { position: fixed; inset: 0; background: rgba(5, 7, 12, 0.8); display: grid; place-items: center; z-index: 20; contain: strict; }
  .modal { width: min(900px, 94vw); max-height: min(720px, 88vh); padding: 20px 22px; display: flex; flex-direction: column; gap: 14px; background: var(--ink-2); border: 1px solid var(--line-strong); border-radius: 16px; box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45); contain: layout paint; }
  header { display: grid; grid-template-columns: auto 1fr auto; gap: 14px; align-items: start; }
  header h2 { margin: 0 0 4px; font-family: var(--display); font-size: 19px; }
  header p { margin: 0; font-size: 13px; line-height: 1.5; }
  .badge { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; color: var(--accent-hi); background: var(--accent-soft); border: 1px solid rgba(91, 140, 255, 0.3); }
  .x { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; background: transparent; border-color: transparent; color: var(--muted); }
  .x:hover { background: var(--ink-3); color: var(--text); }

  .tabs { display: flex; gap: 4px; padding: 3px; align-self: flex-start; border-radius: 11px; background: rgba(255, 255, 255, 0.03); border: 1px solid var(--line); }
  .tabs button { display: inline-flex; align-items: center; gap: 7px; border: 0; background: transparent; padding: 6px 12px; border-radius: 8px; font-size: 13px; color: var(--muted); }
  .tabs button:hover { color: var(--text); }
  .tabs button.on { background: var(--accent-soft); color: var(--text); }
  .count { font-size: 11px; padding: 1px 6px; border-radius: 9px; background: rgba(255, 255, 255, 0.06); color: var(--muted); }
  .tabs button.on .count { background: var(--accent); color: #fff; }

  .grid { flex: 1; min-height: 220px; overflow-y: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(196px, 1fr)); gap: 12px; align-content: start; padding: 2px 4px 4px 2px; margin: 0 -4px 0 -2px; }
  .card { all: unset; box-sizing: border-box; cursor: pointer; display: flex; flex-direction: column; gap: 8px; padding: 7px; border-radius: 12px; background: rgba(255, 255, 255, 0.025); border: 1px solid var(--line); transition: border-color 0.12s, background 0.12s; contain: layout paint; }
  .card:hover { background: rgba(91, 140, 255, 0.06); border-color: rgba(91, 140, 255, 0.35); }
  .card:focus-visible { outline: 2px solid var(--accent-hi); outline-offset: 2px; }
  .card.on { background: rgba(91, 140, 255, 0.1); border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent), 0 10px 26px -14px rgba(91, 140, 255, 0.7); }
  .thumb { position: relative; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; background: #05070c; display: grid; place-items: center; }
  .thumb canvas { max-width: 100%; max-height: 100%; display: block; }
  .ph { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; color: var(--faint); font-size: 11.5px; background: radial-gradient(120% 90% at 50% 30%, rgba(91, 140, 255, 0.14), transparent 70%), #070a11; }
  .ph-ic { width: 40px !important; height: 40px !important; image-rendering: auto; }
  /* Yüklenirken parıltı animasyonu yok: sürekli çizim istiyordu. Düz bir zemin yeter, önizleme zaten hemen geliyor. */
  .ph.loading, .skel .thumb { background: linear-gradient(160deg, #0d121d, #0a0e16); }
  .flag { position: absolute; top: 6px; left: 6px; font-size: 9.5px; font-weight: 700; letter-spacing: 0.05em; padding: 3px 6px; border-radius: 5px; color: var(--signal); background: rgba(10, 13, 20, 0.85); border: 1px solid var(--line-strong); }
  .flag.live { color: #fff; background: var(--accent); border-color: transparent; }
  .tick { position: absolute; top: 6px; right: 6px; width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; color: #fff; background: var(--accent); box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5); }
  .meta { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 0 2px 1px; }
  .ic { width: 20px; height: 20px; flex: none; border-radius: 5px; }
  .ic.blank { background: rgba(255, 255, 255, 0.06); }
  .ic.scr { display: grid; place-items: center; color: var(--accent-hi); background: var(--accent-soft); }
  .txt { display: flex; flex-direction: column; min-width: 0; line-height: 1.3; }
  .txt strong { font-size: 12.5px; font-weight: 600; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt span { font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .skel { cursor: default; }
  .skel .meta i { display: block; height: 9px; border-radius: 4px; background: rgba(255, 255, 255, 0.06); width: 70%; }
  .skel .meta { flex-direction: column; align-items: flex-start; gap: 6px; padding: 2px 4px 4px; }
  .skel .meta i.short { width: 40%; }
  .empty { grid-column: 1 / -1; margin: 40px 0; text-align: center; color: var(--muted); font-size: 13px; }

  footer { display: flex; align-items: flex-end; gap: 16px; padding-top: 14px; border-top: 1px solid var(--line); }
  .opts { flex: 1; display: flex; flex-wrap: wrap; align-items: flex-end; gap: 10px 16px; }
  .opt { display: grid; gap: 5px; }
  .lab { font-size: 11.5px; color: var(--muted); }
  .seg { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(46px, 1fr); gap: 3px; padding: 3px; border-radius: 9px; background: rgba(255, 255, 255, 0.03); border: 1px solid var(--line); }
  .seg button { border: 0; background: transparent; padding: 5px 8px; border-radius: 6px; font-size: 12.5px; color: var(--muted); }
  .seg button:hover { color: var(--text); }
  .seg button.on { background: var(--accent); color: #fff; }
  .hint { margin: 0 0 6px; font-size: 11.5px; }
  .acts { display: flex; gap: 8px; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .ghost:hover { color: var(--text); background: var(--ink-3); }
  .go { display: inline-flex; align-items: center; gap: 8px; min-width: 150px; justify-content: center; height: 38px; font-size: 13.5px; }
  .spin { width: 13px; height: 13px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.3); border-top-color: #fff; animation: sp 0.8s linear infinite; }
  @keyframes sp { to { transform: rotate(360deg); } }
  :global(html.sp-open *:not(.spin)) { animation-play-state: paused !important; }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  @media (max-width: 640px) { footer { flex-direction: column; align-items: stretch; } .acts { justify-content: flex-end; } }
  .aud { display: inline-flex; align-items: center; gap: 8px; cursor: pointer; }
</style>
