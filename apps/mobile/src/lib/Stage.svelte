<script lang="ts">
  // Telefonda görüntü sahnesi: birinin ekranını ya da kameraları izlemek, telefonun kamerasını göstermek.
  // Kod çözme ve kodlama masaüstüyle aynı modüllerde (screen.svelte.ts, camera.svelte.ts); burası sadece
  // telefona göre dizilmiş ekran. Kontrol izni gelince parmakla dokunmak fare tıklaması olarak gider.
  import { onMount, untrack } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { screenShare } from "../../../desktop/src/lib/screen.svelte";
  import { camera } from "../../../desktop/src/lib/camera.svelte";
  import type { InputEvent } from "../../../desktop/src/lib/api";
  import { m } from "./state.svelte";
  import { setFullscreen } from "./android";

  let { peer, onclose }: { peer: string | null; onclose: () => void } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  const members = $derived(m.team?.members ?? []);
  const cur = $derived(peer ? (members.find((x) => x.id === peer && x.screen) ?? null) : null);
  const cams = $derived(members.filter((x) => !x.me && x.camera));
  const ctl = $derived(screenShare.control);
  const controlling = $derived(!!cur && ctl.controlling === cur.id);
  const asked = $derived(!!cur && ctl.requested === cur.id);

  onMount(() => {
    screenShare.codecFor = (id) => m.team?.members.find((x) => x.id === id)?.screen?.codec ?? null;
    camera.codecFor = (id) => m.team?.members.find((x) => x.id === id)?.camera?.codec ?? null;
    screenShare.subscribe().catch(() => {});
    if (cur) screenShare.watch(cur.id, cur.screen ?? undefined);
    screenShare.refreshControl().catch(() => {});
    const back = (ev: Event) => {
      ev.preventDefault();
      close();
    };
    window.addEventListener("rustsync-back", back);
    return () => {
      window.removeEventListener("rustsync-back", back);
      screenShare.attach(null);
      camera.watch([]);
    };
  });
  $effect(() => {
    screenShare.attach(canvas);
  });
  $effect(() => {
    screenShare.infoChanged(cur?.screen);
  });
  $effect(() => {
    camera.watch(cams.map((x) => x.id));
  });
  // Paylaşan bitirdi: ekran kısmı kapanır, kameralar açıksa sahne kalır.
  // Kameralar için sahnede kaldıysan ve o kişi yeniden paylaşmaya başlarsa ekranı kendiliğinden yeniden
  // izliyoruz; eskiden kutu geri geliyordu ama izleme kapalı kaldığı için içi kapkara duruyordu.
  let seen = false;
  $effect(() => {
    if (cur) {
      // watching'i takip etmiyoruz: kapatırken izlemeyi bırakınca burası tekrar açmaya kalkmasın
      const c = cur;
      if (seen && !closing) untrack(() => !screenShare.watching && screenShare.watch(c.id, c.screen ?? undefined));
      seen = true;
    } else if (seen && screenShare.watching) {
      const name = members.find((x) => x.id === screenShare.watching)?.name ?? "";
      screenShare.watch(null);
      m.notify(t("{name} ekran paylaşımını bitirdi.", { name }));
      if (!cams.length && !camera.on) onclose();
    }
  });

  let closing = false;
  function close() {
    closing = true;
    if (controlling || asked) screenShare.releaseControl();
    if (screenShare.watching) screenShare.watch(null);
    onclose();
  }

  // ---- Parmakla kontrol ----
  // Tek parmak: dokunup kaldırmak tıklama, basılı tutmak sağ tık, dokunup sürüklemek sürükleme.
  // İki parmak: birlikte kaydırmak tekerlek, açıp kısmak yakınlaştırma. Yakınlaştırınca iki parmakla
  // görüntüyü gezdirirsin; küçük ekranda bilgisayarın küçük düğmelerine böyle rahat basılıyor.
  // Eskiden parmak değer değmez sol tuş basılıyordu: kaydırmaya çalışınca istemeden sürükleme oluyordu.
  function pos(x: number, y: number): { x: number; y: number } | null {
    const c = canvas;
    if (!c || !c.width || !c.height) return null;
    // Yakınlaştırma CSS dönüşümüyle; getBoundingClientRect onu da hesaba katıyor.
    const r = c.getBoundingClientRect();
    const k = Math.min(r.width / c.width, r.height / c.height);
    const w = c.width * k;
    const h = c.height * k;
    if (!w || !h) return null;
    const px = (x - (r.left + (r.width - w) / 2)) / w;
    const py = (y - (r.top + (r.height - h) / 2)) / h;
    return { x: Math.min(1, Math.max(0, px)), y: Math.min(1, Math.max(0, py)) };
  }
  const send = (ev: InputEvent) => screenShare.input(ev);
  const click = (p: { x: number; y: number }, b: number) => {
    send({ t: "move", ...p });
    send({ t: "btn", b, down: true });
    send({ t: "btn", b, down: false });
  };

  const TAP_MOVE = 10; // px: bundan az kıpırdarsa dokunuş sayılır
  const HOLD_MS = 550; // basılı tutunca sağ tık
  let screenEl = $state<HTMLDivElement | null>(null);
  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  type One = { x0: number; y0: number; p0: { x: number; y: number }; dragging: boolean; done: boolean; timer?: ReturnType<typeof setTimeout> };
  type Two = { d0: number; mx: number; my: number; mode: "?" | "scroll" | "zoom"; z0: number; u: number; v: number; rx: number; ry: number };
  let one: One | null = null;
  let two: Two | null = null;
  // Çift tıklama için: ikinci dokunuş az kaydıysa ilkinin yerine basıyoruz, Windows çift tık saysın.
  let lastTap: { at: number; x: number; y: number; p: { x: number; y: number } } | null = null;

  const mid = (e: TouchEvent) => ({ x: (e.touches[0].clientX + e.touches[1].clientX) / 2, y: (e.touches[0].clientY + e.touches[1].clientY) / 2 });
  const dist = (e: TouchEvent) => Math.hypot(e.touches[0].clientX - e.touches[1].clientX, e.touches[0].clientY - e.touches[1].clientY);
  function clampPan() {
    const r = screenEl?.getBoundingClientRect();
    if (!r || zoom <= 1.01) {
      zoom = 1;
      panX = panY = 0;
      return;
    }
    panX = Math.min(0, Math.max(r.width * (1 - zoom), panX));
    panY = Math.min(0, Math.max(r.height * (1 - zoom), panY));
  }
  function endOne() {
    if (one?.timer) clearTimeout(one.timer);
    if (one?.dragging) send({ t: "btn", b: 0, down: false });
    one = null;
  }

  function ts(e: TouchEvent) {
    e.preventDefault();
    if (e.touches.length >= 2) {
      // İkinci parmak geldi: tek parmak işi iptal (sürükleme varsa bırakılır).
      endOne();
      const r = screenEl?.getBoundingClientRect();
      const mm = mid(e);
      const rx = r?.left ?? 0;
      const ry = r?.top ?? 0;
      two = { d0: dist(e), mx: mm.x, my: mm.y, mode: "?", z0: zoom, u: (mm.x - rx - panX) / zoom, v: (mm.y - ry - panY) / zoom, rx, ry };
      return;
    }
    if (two || !controlling) return;
    const x0 = e.touches[0].clientX;
    const y0 = e.touches[0].clientY;
    let p0 = pos(x0, y0);
    if (!p0) return;
    if (lastTap && performance.now() - lastTap.at < 450 && Math.hypot(x0 - lastTap.x, y0 - lastTap.y) < 28) p0 = lastTap.p;
    // İmleç hemen parmağın altına gelsin; tıklama parmak kalkınca.
    send({ t: "move", ...p0 });
    const o: One = { x0, y0, p0, dragging: false, done: false };
    o.timer = setTimeout(() => {
      if (one !== o || o.dragging) return;
      o.done = true;
      click(o.p0, 1);
      navigator.vibrate?.(15);
    }, HOLD_MS);
    one = o;
  }
  function tm(e: TouchEvent) {
    e.preventDefault();
    if (two && e.touches.length >= 2) {
      const mm = mid(e);
      const d = dist(e);
      if (two.mode === "?") {
        if (Math.abs(d - two.d0) > 24) two.mode = "zoom";
        else if (Math.hypot(mm.x - two.mx, mm.y - two.my) > 10) two.mode = controlling && zoom <= 1.01 ? "scroll" : "zoom";
        else return;
      }
      if (two.mode === "zoom") {
        zoom = Math.min(4, Math.max(1, (two.z0 * d) / Math.max(1, two.d0)));
        panX = mm.x - two.rx - two.u * zoom;
        panY = mm.y - two.ry - two.v * zoom;
        clampPan();
      } else {
        // Parmaklar aşağı → sayfa yukarı (telefondaki gibi doğal kaydırma). 120 = bir çentik.
        const dy = Math.round((mm.y - two.my) * 4);
        const dx = Math.round((two.mx - mm.x) * 4);
        if (dy || dx) send({ t: "wheel", dx, dy });
        if (dy) two.my = mm.y;
        if (dx) two.mx = mm.x;
      }
      return;
    }
    const o = one;
    if (!o || o.done || !controlling) return;
    const x = e.touches[0].clientX;
    const y = e.touches[0].clientY;
    if (!o.dragging) {
      if (Math.hypot(x - o.x0, y - o.y0) < TAP_MOVE) return;
      // Kıpırdadı: sürükleme başlıyor, sol tuş ilk dokunulan yerde basılır.
      o.dragging = true;
      if (o.timer) clearTimeout(o.timer);
      send({ t: "move", ...o.p0 });
      send({ t: "btn", b: 0, down: true });
    }
    const p = pos(x, y);
    if (p) send({ t: "move", ...p });
  }
  function te(e: TouchEvent) {
    e.preventDefault();
    if (two) {
      if (e.touches.length < 2) {
        two = null;
        one = null; // kalan parmak yeni bir dokunuş sayılmasın
      }
      return;
    }
    if (e.touches.length || !one) return;
    const o = one;
    if (o.timer) clearTimeout(o.timer);
    if (o.dragging) send({ t: "btn", b: 0, down: false });
    else if (!o.done && controlling) {
      click(o.p0, 0);
      lastTap = { at: performance.now(), x: o.x0, y: o.y0, p: o.p0 };
    }
    one = null;
  }
  // Kontrol bitince yakınlaştırma kalabilir ama basılı kalan tuş kalmasın.
  $effect(() => {
    if (!controlling) {
      if (one?.timer) clearTimeout(one.timer);
      one = null;
      kbdOpen = false;
      mods = { ctrl: false, alt: false };
    }
  });

  // ---- Klavye ----
  // Telefon klavyesi gizli bir kutuya yazıyor; kutudaki değişikliği karşıya metin ve silme olarak
  // gönderiyoruz. Harfler karşının klavye düzeninden bağımsız gidiyor (ç, ş, ğ, emoji de çıkıyor).
  // Ctrl/Alt bir kez basılı sayılıyor: Ctrl'e dokunup "c" yazınca karşıda Ctrl+C oluyor.
  const SENT = "  "; // kutu hiç boşalmasın; boşken silme tuşunu Android haber vermiyor
  let kbd = $state<HTMLInputElement | null>(null);
  let kbdOpen = $state(false);
  let prev = SENT;
  let composing = false;
  let mods = $state({ ctrl: false, alt: false });
  const press = (code: string) => {
    send({ t: "key", code, down: true });
    send({ t: "key", code, down: false });
  };
  function openKbd() {
    kbdOpen = !kbdOpen;
    if (kbdOpen) {
      if (kbd) kbd.value = prev = SENT;
      setTimeout(() => kbd?.focus(), 0);
    } else kbd?.blur();
  }
  // Ctrl/Alt ile birlikte gelen harf tuş olarak gider (kısayollar fiziksel tuşla çalışıyor).
  function codeOf(ch: string): string | null {
    const c = ch.toUpperCase();
    if (c >= "A" && c <= "Z" && c.length === 1) return "Key" + c;
    if (ch >= "0" && ch <= "9" && ch.length === 1) return "Digit" + ch;
    if (ch === " ") return "Space";
    return null;
  }
  function typed(text: string) {
    if (!text) return;
    if (mods.ctrl || mods.alt) {
      const held = [mods.ctrl && "ControlLeft", mods.alt && "AltLeft"].filter(Boolean) as string[];
      for (const ch of Array.from(text)) {
        const code = codeOf(ch);
        if (!code) continue;
        for (const h of held) send({ t: "key", code: h, down: true });
        press(code);
        for (const h of held.reverse()) send({ t: "key", code: h, down: false });
      }
      mods = { ctrl: false, alt: false };
      return;
    }
    send({ t: "text", s: text });
  }
  function onKbdInput() {
    if (!kbd) return;
    const now = Array.from(kbd.value);
    const old = Array.from(prev);
    let i = 0;
    while (i < now.length && i < old.length && now[i] === old[i]) i++;
    for (let k = i; k < old.length; k++) press("Backspace");
    typed(now.slice(i).join(""));
    prev = kbd.value;
    // Kelime tamamlanırken kutuya dokunmuyoruz; sonra boşaltıp baştan başlıyoruz.
    if (!composing && (now.length < SENT.length || now.length > 40)) kbd.value = prev = SENT;
  }
  function onKbdKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      press("Enter");
    } else if (e.key === "Backspace" && kbd && kbd.value.length === 0) {
      e.preventDefault();
      press("Backspace");
    }
  }
  const KEYS: { label: string; code?: string; mod?: "ctrl" | "alt" }[] = [
    { label: "Esc", code: "Escape" },
    { label: "Tab", code: "Tab" },
    { label: "Ctrl", mod: "ctrl" },
    { label: "Alt", mod: "alt" },
    { label: "Del", code: "Delete" },
    { label: "←", code: "ArrowLeft" },
    { label: "↑", code: "ArrowUp" },
    { label: "↓", code: "ArrowDown" },
    { label: "→", code: "ArrowRight" },
  ];
  function keyBtn(k: (typeof KEYS)[number]) {
    if (k.mod) mods = { ...mods, [k.mod]: !mods[k.mod] };
    else if (k.code) {
      const held = [mods.ctrl && "ControlLeft", mods.alt && "AltLeft"].filter(Boolean) as string[];
      for (const h of held) send({ t: "key", code: h, down: true });
      press(k.code);
      for (const h of held.reverse()) send({ t: "key", code: h, down: false });
      mods = { ctrl: false, alt: false };
    }
    kbd?.focus();
  }
  function remoteCam(node: HTMLCanvasElement, id: string) {
    camera.attach(id, node);
    return { destroy: () => camera.attach(id, null) };
  }
  function selfCam(node: HTMLVideoElement, s: MediaStream | null) {
    node.srcObject = s;
    return { update: (n: MediaStream | null) => (node.srcObject = n), destroy: () => (node.srcObject = null) };
  }
  const status = $derived.by(() => {
    if (!cur) return t("{n} kamera açık", { n: cams.length + (camera.on ? 1 : 0) });
    const s = screenShare.viewStats;
    if (screenShare.waitingKey || !s.fps) return t("Görüntü bağlanıyor…");
    return `${s.w}×${s.h} · ${s.fps} fps`;
  });
  // ---- Tam ekran ----
  // Üst ve alt çubuklar gizlenir, Android'in durum ve gezinme çubukları da kalkar; yatay bir ekranı
  // izlerken telefon yana döner. Bir kameraya dokununca o kamera büyür (tekrar dokununca küçülür).
  let full = $state(false);
  let focus = $state<string | null>(null);
  const focusCam = $derived(focus === "me" ? (camera.on ? "me" : null) : focus && cams.some((c) => c.id === focus) ? focus : null);
  // Yön ayrı bir değer: her durum güncellemesinde (cur yenileniyor) Android'e boşuna tam ekran ve
  // yön isteği gitmesin, sadece gerçekten değişince gitsin.
  const wide = $derived(focusCam ? true : !!cur?.screen && cur.screen.width > cur.screen.height);
  $effect(() => {
    setFullscreen(full, wide);
  });
  $effect(() => () => setFullscreen(false, false));
  const tapTile = (id: string) => (focus = focus === id ? null : id);

  async function toggleCam() {
    await camera.toggle();
    if (camera.error) m.notify(camera.error, "error");
  }
</script>

<div class="stage" class:full role="dialog" aria-modal="true" aria-label={t("Görüntü")}>
  {#if !full}
    <div class="top">
      <button class="back" onclick={close} aria-label={t("Kapat")}>‹</button>
      <div class="where">
        <span class="nm">{cur ? t("{name} ekranını izliyorsun", { name: cur.name }) : t("Kameralar")}</span>
        <span class="sub">{status}</span>
      </div>
      <button class="fsb" onclick={() => (full = true)} aria-label={t("Tam ekran")} title={t("Tam ekran")}>
        <svg width="20" height="20" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 6V2h4M10 2h4v4M14 10v4h-4M6 14H2v-4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </div>
  {:else}
    <div class="fs-tools">
      {#if controlling}
        <button class:on={kbdOpen} onpointerdown={(e) => e.preventDefault()} onclick={openKbd} aria-label={t("Klavye")}>⌨</button>
      {/if}
      <button onclick={() => (full = false)} aria-label={t("Tam ekrandan çık")}>
        <svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 2v4H2M10 2v4h4M6 14v-4H2M10 14v-4h4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </div>
  {/if}

  {#if cur}
    <div class="screen" class:ctl={controlling} class:hidden={!!focusCam} bind:this={screenEl}>
      <canvas
        bind:this={canvas}
        style="transform: translate({panX}px, {panY}px) scale({zoom})"
        ontouchstart={ts}
        ontouchmove={tm}
        ontouchend={te}
        ontouchcancel={te}
      ></canvas>
      {#if zoom > 1.01}
        <button class="zoom" onclick={() => { zoom = 1; panX = panY = 0; }}>{zoom.toFixed(1)}× · {t("Sığdır")}</button>
      {/if}
    </div>
    {#if controlling && kbdOpen}
      <div class="keys" role="toolbar" aria-label={t("Özel tuşlar")}>
        {#each KEYS as k (k.label)}
          <button class:on={k.mod && mods[k.mod]} onpointerdown={(e) => e.preventDefault()} onclick={() => keyBtn(k)}>{k.label}</button>
        {/each}
      </div>
    {/if}
    <input
      class="kbd"
      bind:this={kbd}
      value={SENT}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      enterkeyhint="enter"
      aria-hidden="true"
      tabindex="-1"
      oninput={onKbdInput}
      onkeydown={onKbdKey}
      oncompositionstart={() => (composing = true)}
      oncompositionend={() => { composing = false; onKbdInput(); }}
      onblur={() => (kbdOpen = false)}
    />
  {/if}

  {#if cams.length || (camera.on && camera.stream)}
    <div class="cams" class:only={!cur} class:focus={!!focusCam} class:hidden={full && !!cur && !focusCam} class:one={cams.length + (camera.on ? 1 : 0) === 1}>
      {#if camera.on && camera.stream}
        <button class="tile" class:f={focusCam === "me"} onclick={() => tapTile("me")}><video use:selfCam={camera.stream} autoplay muted playsinline></video><span>{t("Sen")}</span></button>
      {/if}
      {#each cams as c (c.id)}
        <button class="tile" class:f={focusCam === c.id} onclick={() => tapTile(c.id)}>
          <canvas use:remoteCam={c.id}></canvas>
          {#if !camera.live[c.id]}<i class="wait">{t("Görüntü bekleniyor…")}</i>{/if}
          <span>{c.name}</span>
        </button>
      {/each}
    </div>
  {:else if !cur}
    <p class="muted empty">{t("Şu an kimsenin kamerası açık değil.")}</p>
  {/if}

  <div class="bar" class:hidden={full}>
    <button class:on={camera.on} disabled={camera.starting} onclick={toggleCam}>{camera.on ? t("Kamerayı kapat") : t("Kamerayı aç")}</button>
    {#if cur}
      {#if controlling}
        <button class:on={kbdOpen} onpointerdown={(e) => e.preventDefault()} onclick={openKbd}>{t("Klavye")}</button>
        <button class="on" onclick={() => screenShare.releaseControl()}>{t("Kontrolü bırak")}</button>
      {:else if asked}
        <button onclick={() => screenShare.releaseControl()}>{t("İzin bekleniyor · vazgeç")}</button>
      {:else if cur.screen?.control !== false}
        <button onclick={() => screenShare.requestControl()}>{t("Kontrol iste")}</button>
      {/if}
    {/if}
  </div>
  {#if controlling && !kbdOpen && !full}<p class="faint small">{t("Dokun: tıkla · basılı tut: sağ tık · dokunup sürükle: sürükle · iki parmak: kaydır · iki parmağı aç: yakınlaştır")}</p>{/if}
</div>

<style>
  .stage { position: fixed; inset: 0; z-index: 33; background: #000; display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .top { display: flex; align-items: center; gap: 6px; padding: 8px 8px 8px 4px; background: var(--ink); border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12px; color: var(--muted); }
  .screen { position: relative; flex: 1; min-height: 0; overflow: hidden; }
  .screen canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; touch-action: none; transform-origin: 0 0; will-change: transform; }
  .screen.ctl { box-shadow: inset 0 0 0 2px var(--accent); }
  .zoom { position: absolute; right: 10px; top: 10px; height: 34px; padding: 0 12px; font-size: 13px; border-radius: 999px; background: rgba(10, 13, 20, 0.8); }
  .keys { display: flex; gap: 6px; padding: 8px; overflow-x: auto; background: var(--ink); border-top: 1px solid var(--line); flex: none; }
  .keys button { flex: none; min-width: 46px; height: 40px; padding: 0 10px; font-size: 14px; }
  .keys button.on { color: #fff; background: var(--accent); border-color: transparent; }
  .kbd { position: absolute; left: 0; bottom: 0; width: 1px; height: 1px; opacity: 0; pointer-events: none; border: 0; padding: 0; }
  .cams { display: flex; gap: 6px; padding: 6px; overflow-x: auto; flex: none; }
  .cams.only { flex: 1; display: grid; grid-template-columns: 1fr 1fr; align-content: center; overflow: auto; }
  .cams.only.one { grid-template-columns: 1fr; }
  .cams.focus { flex: 1; display: flex; padding: 0; }
  .cams.focus .tile:not(.f) { display: none; }
  .tile { position: relative; width: 168px; aspect-ratio: 16 / 9; padding: 0; border: 1px solid var(--line); border-radius: 12px; overflow: hidden; background: #05080e; flex: none; }
  .cams.only .tile { width: 100%; }
  .cams.focus .tile.f { width: 100%; height: 100%; aspect-ratio: auto; border: 0; border-radius: 0; }
  /* Kesmeden sığdır: yüz kenarda kalınca kırpılmasın. */
  .tile canvas, .tile video { width: 100%; height: 100%; object-fit: contain; display: block; }
  .tile span { position: absolute; left: 6px; bottom: 6px; font-size: 11.5px; padding: 2px 6px; border-radius: 6px; background: rgba(0, 0, 0, 0.55); color: #fff; }
  .tile .wait { position: absolute; inset: 0; display: grid; place-items: center; font-style: normal; font-size: 12px; color: var(--muted); }
  .hidden { display: none !important; }
  .fsb { width: 44px; height: 44px; padding: 0; display: grid; place-items: center; border: none; background: transparent; color: var(--muted); }
  .fs-tools { position: absolute; top: calc(8px + env(safe-area-inset-top)); right: 8px; z-index: 3; display: flex; gap: 6px; }
  .fs-tools button { width: 40px; height: 40px; padding: 0; display: grid; place-items: center; border-radius: 999px; background: rgba(10, 13, 20, 0.6); border-color: rgba(255, 255, 255, 0.15); color: #fff; font-size: 18px; opacity: 0.75; }
  .fs-tools button.on { background: var(--accent); opacity: 1; }
  .stage.full { padding: 0; }
  .empty { flex: 1; display: grid; place-items: center; text-align: center; padding: 20px; }
  .bar { display: flex; gap: 8px; padding: 10px; background: var(--ink); border-top: 1px solid var(--line); }
  .bar button { flex: 1; min-height: 48px; font-size: 14.5px; }
  .bar button.on { color: var(--ok, #3ddc97); border-color: rgba(61, 220, 151, 0.45); }
  .small { font-size: 12px; text-align: center; margin: 0 0 8px; background: var(--ink); padding: 0 10px 6px; }
</style>
