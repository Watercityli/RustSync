<script lang="ts">
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { complete, isLegacy, norm } from "./code";

  // value: katılmak için gönderilecek kod (tamam değilse boş).
  let { value = $bindable(""), onenter }: { value?: string; onenter?: () => void } = $props();
  let boxes = $state(["", "", "", "", ""]);
  let legacy = $state("");
  let inputs: HTMLInputElement[] = [];
  const joined = $derived(boxes.join(""));
  const ok = $derived(!!legacy || complete(joined));
  const bad = $derived(!legacy && joined.length > 0 && (joined.length === 25 || !"RS".startsWith(joined.slice(0, 2))) && !ok);
  $effect(() => {
    value = legacy || (ok ? boxes.join("-") : "");
  });

  function fill(raw: string, from = 0) {
    const s = raw.replace(/\s+/g, "");
    if (isLegacy(s)) {
      legacy = s;
      return;
    }
    legacy = "";
    let n = norm(s);
    if (n.length >= 23) from = 0;
    if (n.length === 23 && !n.startsWith("RS")) n = "RS" + n;
    const next = [...boxes];
    for (let i = from; n && i < 5; i++) {
      next[i] = n.slice(0, 5);
      n = n.slice(5);
    }
    boxes = next;
    const empty = next.findIndex((b) => b.length < 5);
    queueMicrotask(() => inputs[empty === -1 ? 4 : empty]?.focus());
  }
  function onInput(i: number, e: Event) {
    const el = e.target as HTMLInputElement;
    const v = norm(el.value);
    if (v.length > 5) return fill(el.value, i);
    boxes[i] = v;
    el.value = v;
    if (v.length === 5 && i < 4) inputs[i + 1]?.focus();
  }
  function onKey(i: number, e: KeyboardEvent) {
    const el = e.target as HTMLInputElement;
    if (e.key === "Backspace" && !el.value && i > 0) {
      e.preventDefault();
      boxes[i - 1] = boxes[i - 1].slice(0, -1);
      inputs[i - 1]?.focus();
    } else if (e.key === "Enter" && ok) onenter?.();
  }
  async function paste() {
    try {
      fill(await navigator.clipboard.readText());
    } catch {
      /* pano izni yoksa elle yazılır */
    }
  }
  function clear() {
    legacy = "";
    boxes = ["", "", "", "", ""];
  }
</script>

{#if legacy}
  <div class="legacy">
    <span>{t("Eski uzun davet kodu algılandı, bu da çalışır.")}</span>
    <button class="small" onclick={clear}>{t("Temizle")}</button>
  </div>
{:else}
  <div class="code" class:ok class:bad role="group" aria-label={t("Davet kodu")}>
    {#each boxes as b, i (i)}
      <input
        bind:this={inputs[i]}
        value={b}
        maxlength="40"
        autocomplete="off"
        autocapitalize="characters"
        autocorrect="off"
        spellcheck="false"
        enterkeyhint={i === 4 ? "go" : "next"}
        placeholder={i === 0 ? "RS···" : "·····"}
        aria-label={t("Kutu {n}", { n: String(i + 1) })}
        oninput={(e) => onInput(i, e)}
        onkeydown={(e) => onKey(i, e)}
        onpaste={(e) => {
          e.preventDefault();
          fill(e.clipboardData?.getData("text") ?? "", i);
        }}
      />
    {/each}
  </div>
  <div class="row">
    <span class="hint" class:okc={ok} class:badc={bad}>
      {ok ? t("Kod biçimi doğru") : bad ? t("Bu bir davet kodu gibi görünmüyor") : t("{n}/25 karakter", { n: String(joined.length) })}
    </span>
    {#if joined}<button class="small" onclick={clear}>{t("Temizle")}</button>{:else}<button class="small" onclick={paste}>{t("Panodan yapıştır")}</button>{/if}
  </div>
{/if}

<style>
  .code { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 6px; width: 100%; }
  .code input { min-width: 0; height: 52px; padding: 0; text-align: center; font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 16px; letter-spacing: 0.04em; text-transform: uppercase; border: 1px solid var(--line); border-radius: 10px; background: var(--ink); color: var(--text); outline: none; }
  .code input:focus { border-color: var(--accent); }
  /* 360 px telefonda 5 harf kutuya sığmıyor, "RS···" sola yapışıyordu */
  @media (max-width: 380px) { .code input { font-size: 14px; letter-spacing: 0; } }
  .code.ok input { border-color: rgba(61, 220, 151, 0.55); }
  .code.bad input { border-color: rgba(248, 113, 113, 0.55); }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 8px; min-height: 34px; }
  .hint { font-size: 12.5px; color: var(--muted); }
  .okc { color: var(--ok); }
  .badc { color: var(--bad); }
  .legacy { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 12px; border-radius: 10px; border: 1px solid rgba(61, 220, 151, 0.5); background: var(--ink); font-size: 13.5px; }
</style>
