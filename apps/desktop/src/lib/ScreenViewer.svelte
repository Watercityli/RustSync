<script lang="ts">
  import { app } from "./state.svelte";
  import { screenShare } from "./screen.svelte";
  import Avatar from "./Avatar.svelte";
  import { t } from "./i18n.svelte";
  import { srcObject } from "./srcObject";

  let canvas = $state<HTMLCanvasElement | null>(null);
  let stage = $state<HTMLDivElement | null>(null);
  let full = $state(false);

  const sharers = $derived(app.team?.members.filter((m) => !m.me && m.screen) ?? []);
  const cur = $derived(sharers.find((m) => m.id === screenShare.watching) ?? null);
  /** Kendi yayınımızı büyük izliyoruz: çözücü yok, yakalanan görüntü doğrudan gösterilir. */
  const self = $derived(screenShare.selfView === "full" && !screenShare.watching);
  const me = $derived(app.team?.members.find((m) => m.me) ?? null);
  function close() {
    if (self) screenShare.viewSelf("off");
    else screenShare.watch(null);
  }

  $effect(() => {
    screenShare.attach(canvas);
    return () => screenShare.attach(null);
  });
  $effect(() => {
    screenShare.codecFor = (id) => app.team?.members.find((m) => m.id === id)?.screen?.codec ?? null;
  });
  $effect(() => {
    screenShare.infoChanged(cur?.screen);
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
    if (e.key === "Escape" && !document.fullscreenElement) close();
    if (e.key.toLowerCase() === "f" && !(e.target instanceof HTMLInputElement)) toggleFull();
  }
</script>

<svelte:window onkeydown={onkey} />

<section class="viewer" aria-label={t("Ekran paylaşımı")}>
  <header>
    <div class="who">
      {#if self && me}<Avatar id={me.id} name={me.name} size={26} />{:else if cur}<Avatar id={cur.id} name={cur.name} size={26} />{/if}
      <div class="titles">
        <strong>{#if self}{t("Senin yayının")} <span class="live">{t("YAYINDA")}</span>{:else}{t("{name} ekranı", { name: cur?.name ?? "" })}{/if}</strong>
        <span class="meta num">
          {#if self}{t("Başkalarının gördüğü görüntü")}{#if me?.screen} · {me.screen.height}p · {me.screen.fps} fps{/if}
          {:else if screenShare.viewStats.fps}{screenShare.viewStats.w}×{screenShare.viewStats.h} · {screenShare.viewStats.fps} fps · {(screenShare.viewStats.kbps / 1000).toFixed(1)} Mbit/sn
          {:else if cur?.screen}{cur.screen.height}p · {cur.screen.fps} fps{/if}
        </span>
      </div>
    </div>
    {#if !self && sharers.length > 1}
      <div class="pick" role="radiogroup" aria-label={t("Kimi izleyeceğini seç")}>
        {#each sharers as m (m.id)}
          <button role="radio" aria-checked={m.id === screenShare.watching} class:on={m.id === screenShare.watching} onclick={() => screenShare.watch(m.id, m.screen ?? undefined)}>{m.name}</button>
        {/each}
      </div>
    {/if}
    <div class="acts">
      <button class="ic" onclick={toggleFull} title={full ? t("Tam ekrandan çık (F)") : t("Tam ekran (F)")}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          {#if full}<path d="M6 2v4H2M10 2v4h4M6 14v-4H2M10 14v-4h4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
          {:else}<path d="M2 6V2h4M14 6V2h-4M2 10v4h4M14 10v4h-4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />{/if}
        </svg>
      </button>
      <button class="close" onclick={close}>{t("İzlemeyi bırak")}</button>
    </div>
  </header>
  <div class="stage" bind:this={stage} ondblclick={toggleFull} role="presentation">
    {#if self}
      <video muted playsinline autoplay use:srcObject={screenShare.local}></video>
    {:else}
      <canvas bind:this={canvas}></canvas>
    {/if}
    {#if !self && screenShare.waitingKey}
      <div class="wait"><span class="spin" aria-hidden="true"></span>{t("Görüntü bekleniyor…")}</div>
    {/if}
  </div>
</section>

<style>
  .viewer { position: absolute; inset: 0; display: flex; flex-direction: column; background: var(--bg, #0b0f17); z-index: 5; }
  header { display: flex; align-items: center; gap: 14px; padding: 12px 18px; border-bottom: 1px solid var(--line); }
  .who { display: flex; align-items: center; gap: 10px; min-width: 0; flex: 1; }
  .titles { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; }
  .titles strong { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: 12px; color: var(--muted); }
  .pick { display: flex; gap: 4px; padding: 3px; border: 1px solid var(--line); border-radius: 10px; background: rgba(255, 255, 255, 0.02); }
  .pick button { border: 0; background: transparent; padding: 4px 10px; border-radius: 7px; font-size: 12.5px; color: var(--muted); }
  .pick button.on { background: var(--accent-soft); color: var(--text); }
  .acts { display: flex; align-items: center; gap: 8px; }
  .ic { width: 32px; height: 32px; padding: 0; display: grid; place-items: center; border-radius: 8px; }
  .close { font-size: 13px; padding: 6px 12px; }
  .stage { position: relative; flex: 1; min-height: 0; display: grid; place-items: center; background: #000; }
  canvas { max-width: 100%; max-height: 100%; width: auto; height: auto; object-fit: contain; display: block; }
  .stage:fullscreen canvas { width: 100%; height: 100%; }
  video { max-width: 100%; max-height: 100%; display: block; object-fit: contain; }
  .stage:fullscreen video { width: 100%; height: 100%; }
  .live { margin-left: 6px; vertical-align: 2px; font-size: 9.5px; font-weight: 700; letter-spacing: 0.06em; padding: 3px 6px; border-radius: 5px; color: #fff; background: var(--accent); }
  .wait { position: absolute; display: flex; align-items: center; gap: 10px; color: var(--muted); font-size: 13px; }
  .spin { width: 14px; height: 14px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.15); border-top-color: var(--accent-hi); animation: sp 0.8s linear infinite; }
  @keyframes sp { to { transform: rotate(360deg); } }
</style>
