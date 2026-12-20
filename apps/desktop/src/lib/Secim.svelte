<script lang="ts">
  // Kendi açılır listemiz. Windows'ta çerçevesiz pencerede WebView2'nin yerleşik <select> açılır kutusu
  // bazen hiç açılmıyordu (Eren'in "ses kalitesine basıyom açılmıyo" dediği şey). Liste sayfanın içinde
  // çizildiği için böyle bir sorun yok; ok tuşları, Enter ve Escape de çalışıyor.
  import { tick } from "svelte";

  type Opt = { value: string; label: string };
  let {
    value,
    options,
    onchange,
    label = undefined,
    disabled = false,
  }: { value: string; options: Opt[]; onchange: (v: string) => void; label?: string; disabled?: boolean } = $props();

  let open = $state(false);
  let active = $state(0);
  let btn = $state<HTMLButtonElement | null>(null);
  let list = $state<HTMLUListElement | null>(null);
  let pos = $state({ left: 0, top: 0, width: 0, up: false, max: 280 });
  const current = $derived(options.find((o) => o.value === value) ?? options[0]);

  // Liste kaydırılan bir kutunun içinde kesilmesin diye pencereye göre (fixed) konumlanıyor; aşağıda yer
  // yoksa yukarı açılıyor.
  function place() {
    if (!btn) return;
    const r = btn.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 180 && above > below;
    pos = { left: r.left, top: up ? r.top - 4 : r.bottom + 4, width: r.width, up, max: Math.max(120, Math.min(320, up ? above : below)) };
  }

  async function show() {
    if (disabled || open) return;
    place();
    active = Math.max(0, options.findIndex((o) => o.value === value));
    open = true;
    await tick();
    list?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }
  function hide(focus = true) {
    open = false;
    if (focus) btn?.focus();
  }
  function choose(i: number) {
    const o = options[i];
    hide();
    if (o && o.value !== value) onchange(o.value);
  }
  function key(e: KeyboardEvent) {
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        show();
      }
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      hide();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      active = (active + (e.key === "ArrowDown" ? 1 : -1) + options.length) % options.length;
      list?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      choose(active);
    } else if (e.key === "Tab") hide(false);
  }
  function outside(e: PointerEvent) {
    if (!open) return;
    const el = e.target as Node;
    if (btn?.contains(el) || list?.contains(el)) return;
    hide(false);
  }
</script>

<svelte:window onpointerdown={outside} onresize={() => open && hide(false)} onscrollcapture={(e) => open && !list?.contains(e.target as Node) && hide(false)} />

<button
  bind:this={btn}
  type="button"
  class="secim"
  class:open
  {disabled}
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-label={label}
  onclick={() => (open ? hide() : show())}
  onkeydown={key}
>
  <span class="val">{current?.label ?? ""}</span>
  <svg width="10" height="6" viewBox="0 0 10 6" aria-hidden="true"><path d="M1 1l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
</button>

{#if open}
  <ul
    bind:this={list}
    class="secim-list"
    role="listbox"
    aria-label={label}
    style="left:{pos.left}px;{pos.up ? `bottom:${window.innerHeight - pos.top}px` : `top:${pos.top}px`};min-width:{pos.width}px;max-height:{pos.max}px"
  >
    {#each options as o, i (o.value)}
      <li
        role="option"
        data-i={i}
        aria-selected={o.value === value}
        class:on={o.value === value}
        class:active={i === active}
        onpointerenter={() => (active = i)}
        onclick={() => choose(i)}
        onkeydown={key}
      >
        {o.label}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .secim {
    display: inline-flex; align-items: center; justify-content: space-between; gap: 10px;
    font: inherit; font-size: 13px; color: var(--text); text-align: left;
    height: 34px; padding: 0 11px 0 10px; min-width: 0; width: 100%;
    background: var(--ink-2); border: 1px solid var(--line); border-radius: var(--r-sm);
    cursor: pointer; transition: border-color 150ms;
  }
  .secim:hover:not(:disabled), .secim.open { border-color: var(--line-strong); }
  .secim:disabled { opacity: 0.5; cursor: default; }
  .secim svg { flex: none; color: var(--muted); transition: transform 150ms; }
  .secim.open svg { transform: rotate(180deg); }
  .val { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .secim-list {
    position: fixed; z-index: 1000; margin: 0; padding: 4px; list-style: none; overflow-y: auto;
    background: var(--ink-2); border: 1px solid var(--line-strong); border-radius: var(--r-sm);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
  }
  li { padding: 7px 10px; border-radius: 6px; font-size: 13px; cursor: pointer; white-space: nowrap; }
  li.active { background: rgba(255, 255, 255, 0.06); }
  li.on { color: var(--accent-hi, #9cb8ff); }
</style>
