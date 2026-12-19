<script lang="ts">
  // Telefonda görüntü sahnesi: birinin ekranını ya da kameraları izlemek, telefonun kamerasını göstermek.
  // Kod çözme ve kodlama masaüstüyle aynı modüllerde (screen.svelte.ts, camera.svelte.ts); burası sadece
  // telefona göre dizilmiş ekran. Kontrol izni gelince parmakla dokunmak fare tıklaması olarak gider.
  import { onMount } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { screenShare } from "../../../desktop/src/lib/screen.svelte";
  import { camera } from "../../../desktop/src/lib/camera.svelte";
  import type { InputEvent } from "../../../desktop/src/lib/api";
  import { m } from "./state.svelte";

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
  let seen = false;
  $effect(() => {
    if (cur) seen = true;
    else if (seen && screenShare.watching) {
      const name = members.find((x) => x.id === screenShare.watching)?.name ?? "";
      screenShare.watch(null);
      m.notify(t("{name} ekran paylaşımını bitirdi.", { name }));
      if (!cams.length && !camera.on) onclose();
    }
  });

  function close() {
    if (controlling || asked) screenShare.releaseControl();
    if (screenShare.watching) screenShare.watch(null);
    onclose();
  }

  // ---- Parmakla kontrol: tek parmak fare, iki parmak kaydırma ----
  function pos(x: number, y: number): { x: number; y: number } | null {
    const c = canvas;
    if (!c || !c.width || !c.height) return null;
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
  let lastY: number | null = null;
  let down = false;
  function ts(e: TouchEvent) {
    if (!controlling) return;
    e.preventDefault();
    if (e.touches.length >= 2) {
      // İki parmak: kaydırma. Basılı tuş varsa bırak.
      if (down) send({ t: "btn", b: 0, down: false });
      down = false;
      lastY = (e.touches[0].clientY + e.touches[1].clientY) / 2;
      return;
    }
    const p = pos(e.touches[0].clientX, e.touches[0].clientY);
    if (!p) return;
    send({ t: "move", ...p });
    send({ t: "btn", b: 0, down: true });
    down = true;
  }
  function tm(e: TouchEvent) {
    if (!controlling) return;
    e.preventDefault();
    if (e.touches.length >= 2 && lastY !== null) {
      const y = (e.touches[0].clientY + e.touches[1].clientY) / 2;
      const dy = Math.round((y - lastY) * 4);
      if (dy) send({ t: "wheel", dx: 0, dy });
      lastY = y;
      return;
    }
    const p = pos(e.touches[0].clientX, e.touches[0].clientY);
    if (p) send({ t: "move", ...p });
  }
  function te(e: TouchEvent) {
    if (!controlling) return;
    e.preventDefault();
    if (!e.touches.length) {
      if (down) send({ t: "btn", b: 0, down: false });
      down = false;
      lastY = null;
    }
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
  async function toggleCam() {
    await camera.toggle();
    if (camera.error) m.notify(camera.error, "error");
  }
</script>

<div class="stage" role="dialog" aria-modal="true" aria-label={t("Görüntü")}>
  <div class="top">
    <button class="back" onclick={close} aria-label={t("Kapat")}>‹</button>
    <div class="where">
      <span class="nm">{cur ? t("{name} ekranını izliyorsun", { name: cur.name }) : t("Kameralar")}</span>
      <span class="sub">{status}</span>
    </div>
  </div>

  {#if cur}
    <div class="screen" class:ctl={controlling}>
      <canvas bind:this={canvas} ontouchstart={ts} ontouchmove={tm} ontouchend={te} ontouchcancel={te}></canvas>
    </div>
  {/if}

  {#if cams.length || (camera.on && camera.stream)}
    <div class="cams" class:only={!cur}>
      {#if camera.on && camera.stream}
        <div class="tile"><video use:selfCam={camera.stream} autoplay muted playsinline></video><span>{t("Sen")}</span></div>
      {/if}
      {#each cams as c (c.id)}
        <div class="tile"><canvas use:remoteCam={c.id}></canvas><span>{c.name}</span></div>
      {/each}
    </div>
  {:else if !cur}
    <p class="muted empty">{t("Şu an kimsenin kamerası açık değil.")}</p>
  {/if}

  <div class="bar">
    <button class:on={camera.on} disabled={camera.starting} onclick={toggleCam}>{camera.on ? t("Kamerayı kapat") : t("Kamerayı aç")}</button>
    {#if cur}
      {#if controlling}
        <button class="on" onclick={() => screenShare.releaseControl()}>{t("Kontrolü bırak")}</button>
      {:else if asked}
        <button onclick={() => screenShare.releaseControl()}>{t("İzin bekleniyor · vazgeç")}</button>
      {:else}
        <button onclick={() => screenShare.requestControl()}>{t("Kontrol iste")}</button>
      {/if}
    {/if}
  </div>
  {#if controlling}<p class="faint small">{t("Dokunmak tıklama, sürüklemek sürükleme, iki parmakla kaydırmak tekerlek olarak gider.")}</p>{/if}
</div>

<style>
  .stage { position: fixed; inset: 0; z-index: 33; background: #000; display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .top { display: flex; align-items: center; gap: 6px; padding: 8px 8px 8px 4px; background: var(--ink); border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .sub { font-size: 12px; color: var(--muted); }
  .screen { flex: 1; min-height: 0; display: grid; place-items: center; }
  .screen canvas { max-width: 100%; max-height: 100%; width: 100%; height: 100%; object-fit: contain; touch-action: pinch-zoom; }
  .screen.ctl canvas { touch-action: none; outline: 2px solid var(--accent); }
  .cams { display: flex; gap: 6px; padding: 6px; overflow-x: auto; flex: none; }
  .cams.only { flex: 1; flex-wrap: wrap; align-content: flex-start; overflow: auto; }
  .tile { position: relative; width: 140px; aspect-ratio: 4 / 3; border-radius: 10px; overflow: hidden; background: var(--ink-2); flex: none; }
  .cams.only .tile { width: calc(50% - 3px); }
  .tile canvas, .tile video { width: 100%; height: 100%; object-fit: cover; display: block; }
  .tile span { position: absolute; left: 6px; bottom: 6px; font-size: 11.5px; padding: 2px 6px; border-radius: 6px; background: rgba(0, 0, 0, 0.55); }
  .empty { flex: 1; display: grid; place-items: center; text-align: center; padding: 20px; }
  .bar { display: flex; gap: 8px; padding: 10px; background: var(--ink); border-top: 1px solid var(--line); }
  .bar button { flex: 1; min-height: 48px; font-size: 14.5px; }
  .bar button.on { color: var(--ok, #3ddc97); border-color: rgba(61, 220, 151, 0.45); }
  .small { font-size: 12px; text-align: center; margin: 0 0 8px; background: var(--ink); padding: 0 10px 6px; }
</style>
