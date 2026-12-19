<script lang="ts">
  import { odakla } from "./odak";
  import { Channel } from "@tauri-apps/api/core";
  import { api, bytes, type LinkPeek } from "./api";
  import { t } from "./i18n.svelte";

  let { ticket: initial = "", onclose }: { ticket?: string; onclose: () => void } = $props();

  // Akış: bağlantıyı yapıştır → adı/boyutu gör → indir → klasörde göster.
  let ticket = $state("");
  let peek = $state<LinkPeek | null>(null);
  let phase = $state<"idle" | "peeking" | "ready" | "receiving" | "done">("idle");
  let got = $state(0);
  let total = $state(0);
  let err = $state<string | null>(null);
  let saved = $state("");
  let speed = $state(0);
  let mark = { at: 0, bytes: 0 };

  async function look(v: string) {
    ticket = v.trim();
    err = null;
    peek = null;
    if (!ticket) return (phase = "idle");
    if (!(await api.linkLooks(ticket))) {
      phase = "idle";
      err = t("Bu bir RustSync dosya bağlantısı gibi görünmüyor. RSL1- ile başlamalı.");
      return;
    }
    phase = "peeking";
    try {
      peek = await api.linkPeek(ticket);
      phase = "ready";
    } catch (e) {
      err = String(e);
      phase = "idle";
    }
  }
  $effect(() => {
    if (initial) look(initial);
  });
  async function paste() {
    try {
      await look(await navigator.clipboard.readText());
    } catch {
      /* pano izni yoksa elle yapıştırılır */
    }
  }
  async function receive() {
    phase = "receiving";
    err = null;
    mark = { at: performance.now(), bytes: 0 };
    const ch = new Channel<[number, number]>();
    ch.onmessage = ([d, tt]) => {
      got = d;
      total = tt;
      const now = performance.now();
      if (now - mark.at > 800) {
        speed = ((d - mark.bytes) * 1000) / (now - mark.at);
        mark = { at: now, bytes: d };
      }
    };
    try {
      saved = await api.linkReceive(ticket, ch);
      phase = "done";
    } catch (e) {
      err = String(e);
      phase = "ready";
    }
  }
  const pct = $derived(total ? Math.floor((got / total) * 100) : 0);
  const fileName = $derived(saved.split(/[\\/]/).pop() ?? "");
</script>

<div class="backdrop" role="presentation" onclick={() => phase !== "receiving" && onclose()}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="rcv-t" tabindex="-1" use:odakla onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && phase !== "receiving" && onclose()}>
    <header>
      <div class="badge" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12M7 10l5 5 5-5"/><path d="M5 21h14"/></svg>
      </div>
      <div>
        <h2 id="rcv-t">{t("Bağlantıyla dosya al")}</h2>
        <p class="muted">{t("Biri sana RSL1- ile başlayan bir bağlantı gönderdiyse buraya yapıştır. Ekibe katılman gerekmez.")}</p>
      </div>
      <button class="x" aria-label={t("Kapat")} disabled={phase === "receiving"} onclick={onclose}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
      </button>
    </header>

    {#if phase === "done"}
      <div class="done">
        <p class="ok">{t("Dosya geldi ve doğrulandı.")}</p>
        <p class="muted">{t("İndirilenler klasörüne {name} adıyla kaydedildi.", { name: fileName })}</p>
        <div class="row">
          <button onclick={() => api.linkReveal(saved).catch(() => {})}>{t("Klasörde göster")}</button>
          <span class="grow"></span>
          <button class="primary" onclick={onclose}>{t("Tamam")}</button>
        </div>
      </div>
    {:else}
      {#if phase === "idle" || phase === "peeking"}
        <div class="paste">
          <textarea rows="3" spellcheck="false" placeholder="RSL1-…" value={ticket} oninput={(e) => look((e.target as HTMLTextAreaElement).value)}></textarea>
          {#if !ticket}<button class="pbtn" onclick={paste}>{t("Panodan yapıştır")}</button>{/if}
        </div>
        {#if phase === "peeking"}<p class="muted small">{t("Gönderenin bilgisayarına bağlanılıyor…")}</p>{/if}
      {/if}
      {#if peek && (phase === "ready" || phase === "receiving")}
        <div class="file">
          <span class="name" title={peek.name}>{peek.name}</span>
          <span class="muted">{bytes(peek.size)}</span>
        </div>
        {#if phase === "receiving"}
          <div class="bar" role="progressbar" aria-valuenow={pct} aria-valuemin="0" aria-valuemax="100"><span style="width:{pct}%"></span></div>
          <p class="muted small">{bytes(got)} / {bytes(total)} · {pct}%{speed > 0 ? ` · ${bytes(speed)}/s` : ""}</p>
        {:else}
          <p class="muted small">{t("İndirilenler klasörüne kaydedilir. Aynı adda dosya varsa üstüne yazılmaz, yeni adla kaydedilir.")}</p>
          <button class="primary big" onclick={receive}>{t("İndir")}</button>
        {/if}
      {/if}
      {#if err}<p class="err">{err}</p>{/if}
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(5, 7, 12, 0.7); display: grid; place-items: center; z-index: 20; }
  .modal { width: min(520px, 92vw); padding: 22px; display: flex; flex-direction: column; gap: 14px; background: var(--ink-2); border: 1px solid var(--line-strong); border-radius: 16px; box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5); }
  header { display: grid; grid-template-columns: auto 1fr auto; gap: 14px; align-items: start; }
  header h2 { margin: 0 0 4px; font-family: var(--display); font-size: 19px; }
  header p { margin: 0; font-size: 13px; line-height: 1.5; }
  .badge { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; color: var(--accent-hi); background: var(--accent-soft); border: 1px solid rgba(91, 140, 255, 0.3); }
  .x { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; background: transparent; border-color: transparent; color: var(--muted); }
  .x:hover { background: var(--ink-3); color: var(--text); }
  .paste { position: relative; border: 1px solid var(--line); border-radius: 10px; background: var(--ink); }
  .paste:focus-within { border-color: var(--accent); }
  .paste textarea { width: 100%; border: none; background: transparent; resize: none; padding: 12px 12px 34px; font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 12px; word-break: break-all; outline: none; }
  .pbtn { position: absolute; right: 8px; bottom: 8px; height: 26px; padding: 0 10px; font-size: 12px; }
  .file { display: flex; justify-content: space-between; gap: 12px; padding: 10px 12px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); font-size: 13.5px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .bar { height: 8px; border-radius: 999px; background: var(--ink); border: 1px solid var(--line); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.2s linear; }
  .small { margin: 0; font-size: 12.5px; }
  .big { height: 42px; font-size: 14px; }
  .done { display: flex; flex-direction: column; gap: 10px; }
  .done p { margin: 0; }
  .ok { color: var(--ok); font-weight: 600; }
  .row { display: flex; gap: 10px; align-items: center; }
  .grow { flex: 1; }
  .err { margin: 0; color: var(--bad); font-size: 13px; }
</style>
