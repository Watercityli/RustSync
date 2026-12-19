<script lang="ts">
  // Tepki seçici: üstte son kullanılanlar, altında gruplar. Zaten verdiğin tepkiler işaretli (tekrar basınca kalkar).
  // Bilgisayarda mesajın yanında açılır pencere, telefonda alttan açılan sayfanın içinde aynı ızgara.
  import { t } from "./i18n.svelte";
  import { GROUPS, recent, remember } from "./emoji";

  let { mine = [], onpick, compact = false }: { mine?: string[]; onpick: (e: string) => void; compact?: boolean } = $props();
  const recents = recent();
  function pick(e: string) {
    remember(e);
    onpick(e);
  }
  function key(ev: KeyboardEvent) {
    // Ok tuşlarıyla ızgarada gezinme (8 sütun).
    const all = [...(ev.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>("button.em")];
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    if (i < 0) return;
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 8, ArrowUp: -8 }[ev.key];
    if (step) {
      ev.preventDefault();
      all[Math.max(0, Math.min(all.length - 1, i + step))]?.focus();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="picker" class:compact role="menu" tabindex="-1" aria-label={t("Tepki seç")} onkeydown={key}>
  {#if recents.length}
    <div class="sec">{t("Son kullanılanlar")}</div>
    <div class="grid">
      {#each recents as e (e)}<button type="button" class="em" class:on={mine.includes(e)} role="menuitem" title={e} onclick={() => pick(e)}>{e}</button>{/each}
    </div>
  {/if}
  {#each GROUPS as g (g.name)}
    <div class="sec">{t(g.name)}</div>
    <div class="grid">
      {#each g.list as e (e)}<button type="button" class="em" class:on={mine.includes(e)} role="menuitem" title={e} onclick={() => pick(e)}>{e}</button>{/each}
    </div>
  {/each}
</div>

<style>
  .picker { width: 300px; max-height: 300px; overflow-y: auto; padding: 8px; display: flex; flex-direction: column; gap: 2px; scrollbar-width: thin; }
  .picker.compact { width: 100%; max-height: 46vh; padding: 4px 2px; }
  .sec { position: sticky; top: -8px; z-index: 1; padding: 6px 4px 4px; font-size: 11px; font-weight: 650; letter-spacing: 0.05em; text-transform: uppercase; color: var(--faint); background: var(--ink-3); }
  .compact .sec { top: -4px; background: var(--ink-2); }
  .grid { display: grid; grid-template-columns: repeat(8, 1fr); gap: 2px; }
  .em { aspect-ratio: 1; width: 100%; padding: 0; border: 1px solid transparent; border-radius: 9px; background: transparent; font-size: 20px; line-height: 1; display: grid; place-items: center; transition: transform 120ms cubic-bezier(0.3, 1.4, 0.5, 1), background 120ms; }
  .compact .em { font-size: 24px; border-radius: 12px; }
  .em:hover, .em:focus-visible { background: rgba(255, 255, 255, 0.07); transform: scale(1.18); outline: none; }
  .em:active { transform: scale(0.92); }
  .em.on { background: var(--accent-soft); border-color: rgba(91, 140, 255, 0.45); }
  @media (prefers-reduced-motion: reduce) { .em { transition: none; } .em:hover { transform: none; } }
</style>
