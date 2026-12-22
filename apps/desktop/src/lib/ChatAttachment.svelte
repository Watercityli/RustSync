<script lang="ts" module>
  import { odakla } from "./odak";
  // Aynı ek birden çok kez çizilse de bir kez okunur. Bellek şişmesin diye en son kullanılan
  // 12 ek tutulur; eskileri bırakılır (yeniden görünürlerse tekrar okunur).
  const MAX = 12;
  const cache = new Map<string, Promise<string>>();
  export function attachmentUrl(path: string, mime: string, read: (p: string) => Promise<ArrayBuffer>): Promise<string> {
    let p = cache.get(path);
    if (p) {
      cache.delete(path);
      cache.set(path, p);
      return p;
    }
    p = read(path).then((b) => URL.createObjectURL(new Blob([b], { type: mime || "application/octet-stream" })));
    p.catch(() => cache.delete(path));
    cache.set(path, p);
    while (cache.size > MAX) {
      const [old, op] = cache.entries().next().value!;
      cache.delete(old);
      op.then((u) => setTimeout(() => URL.revokeObjectURL(u), 30_000)).catch(() => {});
    }
    return p;
  }
</script>

<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, bytes, type Attachment } from "./api";
  import { app } from "./state.svelte";
  import { t } from "./i18n.svelte";

  let { a, mine = false }: { a: Attachment; mine?: boolean } = $props();

  let url = $state<string | null>(null);
  let failed = $state<string | null>(null);
  let zoom = $state(false);

  // Görsel ve ses kendiliğinden yüklenir; dosyalar sadece kaydedilirken okunur.
  // Mesaj ekten önce gelebiliyor (ek klasör senkronuyla taşınıyor). Eskiden ilk okuma
  // patlarsa ek sonsuza kadar "yok" kalıyordu; şimdi artan aralıklarla birkaç dakika deniyoruz.
  let tries = $state(0);
  let attempt = $state(0);
  // Uzun sohbette bütün görseller ve ses kayıtları açılır açılmaz okunuyordu: yüzlerce ek birden
  // diskten okunup pencereye taşınınca sohbete girmek ağırlaşıyordu (12'lik önbellek de boşuna
  // dönüp duruyordu). Artık ek listede görünmeye yaklaşınca okunuyor.
  let near = $state(typeof IntersectionObserver === "undefined");
  function yakin(node: HTMLElement) {
    if (near) return;
    const io = new IntersectionObserver(
      (es) => {
        if (es.some((e) => e.isIntersecting)) {
          near = true;
          io.disconnect();
        }
      },
      { root: node.closest(".list"), rootMargin: "800px 0px" },
    );
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }
  $effect(() => {
    if (a.kind === "file" || !near) return;
    attempt;
    let gone = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let n = 0;
    const load = () => {
      attachmentUrl(a.path, a.mime, api.readAttachment)
        .then((u) => { if (!gone) { url = u; failed = null; } })
        .catch((e) => {
          if (gone) return;
          n++;
          tries = n;
          if (n >= 8) failed = String(e);
          else timer = setTimeout(load, Math.min(2000 * 2 ** (n - 1), 30_000));
        });
    };
    failed = null;
    load();
    return () => { gone = true; clearTimeout(timer); };
  });
  const retry = () => attempt++;

  async function saveAs() {
    const dest = await save({ defaultPath: a.name });
    if (!dest) return;
    try {
      await api.saveAttachment(a.path, dest);
      app.notify(t("\"{name}\" kaydedildi.", { name: a.name }), "ok");
    } catch (e) {
      app.notify(String(e), "error");
    }
  }

  // --- Ses oynatıcı ---
  let audio: HTMLAudioElement | undefined = $state();
  let playing = $state(false);
  let pos = $state(0);
  let loaded = $state(0);
  const dur = $derived(loaded || (a.duration_ms ?? 0) / 1000);
  function toggle() {
    if (!audio) return;
    if (audio.paused) audio.play().catch(() => {});
    else audio.pause();
  }
  function seek(e: MouseEvent) {
    if (!audio || !dur) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    audio.currentTime = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * dur;
  }
  const fmt = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  // Ses dalgası görünümü: dosya yolundan türetilen sabit çubuklar (her ek kendi desenine sahip).
  const bars = $derived.by(() => {
    let h = 2166136261;
    for (const c of a.path) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
    return Array.from({ length: 36 }, (_, i) => {
      h = Math.imul(h ^ (i + 1), 16777619);
      return 0.25 + ((h >>> 0) % 1000) / 1333;
    });
  });

  const ext = $derived((a.name.split(".").pop() ?? "").slice(0, 4).toUpperCase());
</script>

{#if a.kind === "image"}
  <button class="img" use:yakin onclick={() => url && (zoom = true)} aria-label={t("Görseli büyüt: {name}", { name: a.name })}>
    {#if url}<img src={url} alt={a.name} loading="lazy" decoding="async" />{:else if failed}<span class="miss">{t("Ek açılamadı.")} <span class="link" role="button" tabindex="0" onclick={(e) => { e.stopPropagation(); retry(); }} onkeydown={(e) => e.key === "Enter" && retry()}>{t("Tekrar dene")}</span></span>{:else}<span class="ph" title={tries ? t("Ek henüz gelmedi, bekleniyor…") : undefined}></span>{/if}
  </button>
  {#if zoom && url}
    <div class="lightbox" role="presentation" tabindex="-1" use:odakla onclick={() => (zoom = false)} onkeydown={(e) => e.key === "Escape" && (zoom = false)}>
      <img src={url} alt={a.name} />
      <div class="lb-bar" role="presentation" onclick={(e) => e.stopPropagation()}>
        <span>{a.name} · {bytes(a.size)}</span>
        <button onclick={saveAs}>{t("Kaydet")}</button>
        <button onclick={() => (zoom = false)}>{t("Kapat")}</button>
      </div>
    </div>
  {/if}
{:else if a.kind === "audio"}
  <div class="voice" class:mine use:yakin>
    <button class="play" onclick={toggle} disabled={!url} aria-label={playing ? t("Duraklat") : t("Oynat")}>
      {#if playing}
        <svg viewBox="0 0 24 24" width="14" height="14"><rect x="6" y="5" width="4" height="14" rx="1" fill="currentColor" /><rect x="14" y="5" width="4" height="14" rx="1" fill="currentColor" /></svg>
      {:else}
        <svg viewBox="0 0 24 24" width="14" height="14"><path d="M8 5.5v13l11-6.5z" fill="currentColor" /></svg>
      {/if}
    </button>
    <div class="wave" role="presentation" onclick={seek}>
      {#each bars as b, i (i)}<span style="height:{b * 100}%" class:on={dur > 0 && i / bars.length < pos / dur}></span>{/each}
    </div>
    <span class="t num">{fmt(playing || pos ? pos : dur)}</span>
    {#if url}
      <audio
        bind:this={audio}
        src={url}
        preload="metadata"
        onplay={() => (playing = true)}
        onpause={() => (playing = false)}
        onended={() => { playing = false; pos = 0; }}
        ontimeupdate={() => (pos = audio?.currentTime ?? 0)}
        onloadedmetadata={() => { if (audio && isFinite(audio.duration)) loaded = audio.duration; }}
      ></audio>
    {/if}
  </div>
{:else}
  <div class="file">
    <span class="ext">{ext || t("DOSYA")}</span>
    <div class="meta">
      <strong title={a.name}>{a.name}</strong>
      <span class="faint">{bytes(a.size)}</span>
    </div>
    <button class="dl" onclick={saveAs} aria-label={t("Kaydet: {name}", { name: a.name })}>
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11M7 10l5 5 5-5M5 20h14" /></svg>
    </button>
  </div>
{/if}

<style>
  .img { display: block; padding: 0; border: 1px solid var(--line); border-radius: 12px; overflow: hidden; background: var(--ink-3); max-width: min(360px, 100%); cursor: zoom-in; }
  .img img { display: block; max-width: 100%; max-height: 280px; object-fit: cover; }
  .ph { display: block; width: 240px; height: 160px; background: linear-gradient(90deg, var(--ink-3), var(--ink-2), var(--ink-3)); background-size: 200% 100%; animation: sh 1.2s linear infinite; }
  .miss { display: block; padding: 14px; font-size: 12px; color: var(--muted); }
  .link { color: var(--signal); text-decoration: underline; cursor: pointer; }
  @keyframes sh { to { background-position: -200% 0; } }
  @media (prefers-reduced-motion: reduce) { .ph { animation: none; } }
  .lightbox { position: fixed; inset: 0; z-index: 40; background: rgba(4, 6, 10, 0.88); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; padding: 40px; cursor: zoom-out; }
  .lightbox img { max-width: 100%; max-height: calc(100% - 60px); border-radius: 8px; box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6); }
  .lb-bar { display: flex; gap: 10px; align-items: center; color: var(--muted); font-size: 13px; cursor: default; }

  .voice { display: flex; align-items: center; gap: 10px; padding: 8px 12px 8px 8px; border-radius: 999px; background: var(--ink-3); border: 1px solid var(--line); width: 300px; max-width: 100%; box-sizing: border-box; }
  .voice.mine { background: rgba(91, 140, 255, 0.12); border-color: rgba(91, 140, 255, 0.3); }
  .play { width: 32px; height: 32px; padding: 0; border-radius: 50%; display: grid; place-items: center; background: var(--accent); border-color: var(--accent); color: #fff; flex: none; }
  .wave { flex: 1; height: 26px; display: flex; align-items: center; gap: 2px; cursor: pointer; }
  .wave span { flex: 1; min-width: 2px; border-radius: 2px; background: var(--faint); opacity: 0.6; }
  .wave span.on { background: var(--accent-hi); opacity: 1; }
  .t { font-size: 12px; color: var(--muted); min-width: 32px; text-align: right; }

  .file { display: flex; align-items: center; gap: 12px; padding: 10px 10px 10px 12px; border-radius: 12px; background: var(--ink-3); border: 1px solid var(--line); width: min(340px, 100%); }
  .ext { width: 38px; height: 44px; flex: none; display: grid; place-items: center; border-radius: 6px 12px 6px 6px; background: var(--accent-soft); color: var(--accent-hi); font-size: 10px; font-weight: 700; letter-spacing: 0.04em; }
  .meta { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 2px; font-size: 13px; }
  .meta strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .meta span { font-size: 12px; }
  .dl { width: 34px; height: 34px; padding: 0; display: grid; place-items: center; border-radius: 9px; flex: none; }
</style>
