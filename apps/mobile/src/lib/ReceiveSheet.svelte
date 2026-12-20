<script lang="ts">
  import { Channel } from "@tauri-apps/api/core";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, mime, type LinkPeek } from "./api";
  import { canOpenFiles, openWith, shareFile } from "./android";

  // Akış masaüstündekiyle aynı: bağlantıyı yapıştır → adı/boyutu gör → indir → aç ya da paylaş.
  let { onclose }: { onclose: () => void } = $props();

  let ticket = $state("");
  let peek = $state<LinkPeek | null>(null);
  let phase = $state<"idle" | "peeking" | "ready" | "receiving" | "done">("idle");
  let got = $state(0);
  let total = $state(0);
  let err = $state<string | null>(null);
  let saved = $state("");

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
  async function paste() {
    try {
      await look(await navigator.clipboard.readText());
    } catch {
      err = t("Panoya erişilemedi; bağlantıyı kutuya yapıştır.");
    }
  }
  async function receive() {
    phase = "receiving";
    err = null;
    const ch = new Channel<[number, number]>();
    ch.onmessage = ([d, tt]) => {
      got = d;
      total = tt;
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
  const fileName = $derived(saved.split("/").pop() ?? "");
</script>

<div class="backdrop" role="presentation" onclick={() => phase !== "receiving" && onclose()}>
  <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && phase !== "receiving" && onclose()}>
    <span class="grip" aria-hidden="true"></span>
    <b class="sh-t">{t("Bağlantıyla dosya al")}</b>
    {#if phase !== "done"}
      <p class="muted small">{t("Sana gönderilen RSL1- ile başlayan bağlantıyı yapıştır. Ekibe katılman gerekmez.")}</p>
      <div class="paste">
        <input value={ticket} placeholder="RSL1-…" autocomplete="off" autocapitalize="off" spellcheck="false" disabled={phase === "receiving"} oninput={(e) => look(e.currentTarget.value)} />
        <button disabled={phase === "receiving"} onclick={paste}>{t("Yapıştır")}</button>
      </div>
      {#if phase === "peeking"}<p class="muted small">{t("Bağlantıya bakılıyor…")}</p>{/if}
      {#if peek}
        <div class="file"><span class="name">{peek.name}</span><span class="muted">{bytes(peek.size)}</span></div>
      {/if}
      {#if phase === "receiving"}
        <div class="bar"><span style="width:{pct}%"></span></div>
        <p class="muted small">{bytes(got)} / {bytes(total)} · %{pct}</p>
      {/if}
      {#if err}<p class="err">{err}</p>{/if}
      <button class="act primary" disabled={phase !== "ready"} onclick={receive}>{phase === "receiving" ? t("İniyor…") : t("İndir")}</button>
    {:else}
      <div class="file"><span class="name">{fileName}</span><span class="muted">{bytes(total)}</span></div>
      <p class="ok small">{t("Dosya indi ve gönderilenle bayt bayt aynı olduğu doğrulandı.")}</p>
      {#if canOpenFiles()}
        <div class="two">
          <button class="act primary" onclick={() => openWith(saved, mime(fileName))}>{t("Aç")}</button>
          <button class="act" onclick={() => shareFile(saved, mime(fileName))}>{t("Paylaş")}</button>
        </div>
      {/if}
    {/if}
    <button class="act" disabled={phase === "receiving"} onclick={onclose}>{phase === "done" ? t("Tamam") : t("Vazgeç")}</button>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 40; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; max-height: 88vh; overflow: auto; box-sizing: border-box; display: flex; flex-direction: column; gap: 10px; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); margin-bottom: 4px; }
  .sh-t { font-size: 17px; }
  p { margin: 0; }
  .small { font-size: 13px; line-height: 1.45; }
  .paste { display: flex; gap: 8px; }
  .paste input { flex: 1; min-width: 0; height: 48px; font-size: 15px; font-family: ui-monospace, monospace; }
  .paste button { height: 48px; padding: 0 14px; }
  .file { display: flex; justify-content: space-between; gap: 12px; padding: 12px; border-radius: 12px; background: var(--ink); border: 1px solid var(--line); font-size: 14.5px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; min-width: 0; }
  .bar { height: 6px; border-radius: 3px; background: var(--ink); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.2s; }
  .act { min-height: 50px; font-size: 15px; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .err { color: var(--bad); font-size: 13.5px; }
  .ok { color: var(--ok, #3ecf8e); }
</style>
