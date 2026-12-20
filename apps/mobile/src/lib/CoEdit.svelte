<script lang="ts">
  // Telefonda birlikte düzenleme. Belge, gönderme ve birleştirme masaüstündekiyle aynı (CoSession);
  // burası telefona göre dizilmiş tam ekran bir yazı alanı. Telefonda Ctrl+Z olmadığı için geri al /
  // yinele düğmeleri altta. Başkalarının imleçlerini burada çizmiyoruz, kimin içeride olduğunu üstte gösteriyoruz.
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { CoSession } from "../../../desktop/src/lib/coedit.svelte";
  import { m } from "./state.svelte";

  let { folder, path, onclose }: { folder: string; path: string; onclose: () => void } = $props();

  const s = untrack(() => new CoSession(folder, path));
  let ta = $state<HTMLTextAreaElement | null>(null);
  let composing = false;
  let openErr = $state<string | null>(null);
  let now = $state(Date.now());
  const tickTimer = setInterval(() => (now = Date.now()), 1000);

  const name = $derived(path.split("/").pop() ?? path);
  const members = $derived(m.team?.members ?? []);
  const who = (id: string) => members.find((x) => x.id === id)?.name ?? t("Biri");
  const meId = $derived(members.find((x) => x.me)?.id ?? "");
  const readOnly = $derived(!m.canEdit);
  const status = $derived.by(() => {
    if (openErr) return openErr;
    if (s.error) return t("Diske yazılamadı: {e}", { e: s.error });
    if (!s.ready) return t("Açılıyor…");
    if (readOnly) return t("Sadece bakabilirsin; bu ekipte dosya değiştirme iznin yok");
    if (!s.peers.length) return s.saved && now - s.saved < 4000 ? t("Kaydedildi") : t("Sadece sen varsın, değişiklikler kendiliğinden kaydediliyor");
    if (s.writer === meId) return s.saved && now - s.saved < 4000 ? t("Kaydedildi, ötekilere senkronla gidiyor") : t("Dosyayı bu telefon kaydediyor");
    return t("Dosyayı {name} kaydediyor, sana senkronla gelir", { name: who(s.writer) });
  });

  s.getSel = () => (ta ? [ta.selectionStart, ta.selectionEnd] : null);
  s.setSel = (a, b) => ta?.setSelectionRange(Math.min(a, b), Math.max(a, b));
  s.onRemote = () => {
    if (ta && ta.value !== s.text) ta.value = s.text;
  };

  onMount(async () => {
    try {
      await s.open();
      await tick();
      if (ta) {
        ta.value = s.text;
        ta.setSelectionRange(0, 0);
      }
    } catch (e) {
      openErr = String(e);
    }
    window.addEventListener("rustsync-back", back);
  });
  onDestroy(() => {
    clearInterval(tickTimer);
    window.removeEventListener("rustsync-back", back);
    s.close();
  });
  function back(ev: Event) {
    ev.preventDefault();
    onclose();
  }

  function onInput() {
    if (!ta || composing || readOnly) return;
    s.input(ta.value);
    sendSel();
  }
  function sendSel() {
    if (!ta) return;
    s.selection(ta.selectionStart, ta.selectionEnd);
  }
  function step(redo: boolean) {
    const sel = ta ? ta.selectionStart : 0;
    s.undoStep(redo);
    ta?.setSelectionRange(Math.min(sel, s.text.length), Math.min(sel, s.text.length));
  }
</script>

<div class="co" role="dialog" aria-modal="true" aria-label={t("Birlikte düzenle")}>
  <div class="top">
    <button class="back" onclick={onclose} aria-label={t("Kapat")}>‹</button>
    <div class="where">
      <span class="nm">{name}</span>
      <span class="sub" class:bad={!!s.error || !!openErr}>{status}</span>
    </div>
  </div>
  {#if s.peers.length}
    <div class="peers">
      <span class="faint">{t("Şu an burada:")}</span>
      {#each s.peers as p (p)}<span class="chip" class:w={p === s.writer}>{who(p)}</span>{/each}
    </div>
  {/if}
  <textarea
    bind:this={ta}
    readonly={readOnly || !s.ready}
    spellcheck="false"
    autocapitalize="off"
    oninput={onInput}
    onselect={sendSel}
    onkeyup={sendSel}
    onclick={sendSel}
    oncompositionstart={() => (composing = true)}
    oncompositionend={() => {
      composing = false;
      onInput();
    }}
  ></textarea>
  {#if !readOnly}
    <div class="bar">
      <button onclick={() => step(false)} disabled={!s.ready}>{t("↶ Geri al")}</button>
      <button onclick={() => step(true)} disabled={!s.ready}>{t("↷ Yinele")}</button>
      <button class="primary" onclick={onclose}>{t("Bitti")}</button>
    </div>
  {/if}
</div>

<style>
  .co { position: fixed; inset: 0; z-index: 36; display: flex; flex-direction: column; background: var(--ink); padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); }
  .top { display: flex; align-items: center; gap: 6px; padding: 8px 8px 8px 4px; border-bottom: 1px solid var(--line); }
  .back { width: 44px; height: 44px; padding: 0; font-size: 22px; border: none; background: transparent; color: var(--accent-hi); }
  .where { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; font-weight: 600; }
  .sub { font-size: 12px; color: var(--muted); }
  .sub.bad { color: var(--bad); }
  .peers { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 8px 12px; font-size: 12.5px; border-bottom: 1px solid var(--line); }
  .chip { padding: 3px 9px; border-radius: 999px; background: var(--ink-2); border: 1px solid var(--line); }
  .chip.w { border-color: var(--accent); }
  textarea { flex: 1; min-height: 0; resize: none; border: 0; border-radius: 0; padding: 12px 14px; background: transparent; color: var(--text); font-family: ui-monospace, "Cascadia Code", monospace; font-size: 14px; line-height: 1.55; tab-size: 4; outline: none; }
  .bar { display: flex; gap: 8px; padding: 10px; border-top: 1px solid var(--line); background: var(--ink-2); }
  .bar button { flex: 1; min-height: 46px; font-size: 14.5px; }
</style>
