<script lang="ts">
  import { app } from "./state.svelte";
  import { t } from "./i18n.svelte";

  let { big = false }: { big?: boolean } = $props();
  let confirm = $state<string | null>(null);
  const joinable = $derived(app.team?.folders.filter((f) => !f.joined) ?? []);
  const offers = $derived(app.offers.filter((o) => !joinable.some((j) => j.id === o.folder)));

  function sub(f: { shared_by: string; mine: boolean; synced_by: string[] }) {
    const n = f.synced_by.length;
    if (!n) return f.mine ? t("Sen paylaşmıştın") : t("{who} paylaştı", { who: f.shared_by });
    if (n === 1)
      return f.mine
        ? t("Sen paylaşmıştın, {name} senkronluyor", { name: f.synced_by[0] })
        : t("{who} paylaştı, {name} senkronluyor", { who: f.shared_by, name: f.synced_by[0] });
    return f.mine
      ? t("Sen paylaşmıştın, {n} kişi senkronluyor", { n })
      : t("{who} paylaştı, {n} kişi senkronluyor", { who: f.shared_by, n });
  }
</script>

{#if joinable.length || offers.length}
  <div class="wrap" class:big>
    {#each joinable as f (f.id)}
      <div class="card" class:asking={confirm === f.id}>
        <div class="txt">
          <span class="name">{f.name}</span>
          <span class="sub" title={sub(f)}>{sub(f)}</span>
        </div>
        {#if confirm === f.id}
          <div class="confirm">
            <span class="small">{t("Herkes için paylaşım kapansın mı? Dosyalar silinmez.")}</span>
            <div class="row">
              <button class="small danger" onclick={() => { confirm = null; app.unshare(f.id, f.name); }}>{t("Kapat")}</button>
              <button class="small" onclick={() => (confirm = null)}>{t("Vazgeç")}</button>
            </div>
          </div>
        {:else}
          <div class="row">
            <button class="small" class:primary={big} class:outline={!big} onclick={() => app.joinShared(f)}>{f.mine ? t("Yeniden katıl") : t("Katıl")}</button>
            {#if f.mine}
              <button class="x" title={t("Paylaşımı herkes için kapat")} aria-label={t("{name} paylaşımını kapat", { name: f.name })} onclick={() => (confirm = f.id)}>
                <svg width="12" height="12" viewBox="0 0 12 12"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
              </button>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
    {#each offers as o (o.folder)}
      <div class="card">
        <div class="txt"><span class="name">{o.name}</span><span class="sub">{t("Paylaşılmak isteniyor")}</span></div>
        <button class="small" class:primary={big} class:outline={!big} onclick={() => app.joinShared({ id: o.folder, name: o.name })}>{t("Katıl")}</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .wrap { display: flex; flex-direction: column; gap: 6px; }
  /* Kenar çubuğunda sade bir satır: ad, kim paylaştı, sağda küçük "Katıl". Onay sorulurken alt alta açılır. */
  .card { display: flex; flex-direction: row; align-items: center; gap: 8px; padding: 6px 6px 6px 12px; border-radius: 8px; border: 1px solid transparent; background: transparent; }
  .card:hover { background: rgba(255, 255, 255, 0.03); }
  .card.asking { flex-direction: column; align-items: stretch; padding: 10px; border-color: var(--line); }
  .big .card { flex-direction: row; align-items: center; padding: 14px 16px; border-style: solid; border-color: var(--line); background: var(--glass); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; line-height: 1.3; }
  .name { font-weight: 550; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .big .name { font-size: 15px; }
  .sub { font-size: 11.5px; color: var(--faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .big .sub { font-size: 12.5px; color: var(--muted); }
  .row { display: flex; gap: 6px; align-items: center; }
  button.small { padding: 4px 12px; font-size: 12.5px; }
  .wrap:not(.big) .row button.outline { padding: 3px 10px; border-color: rgba(91, 140, 255, 0.35); color: var(--accent-hi); background: transparent; }
  .wrap:not(.big) .row button.outline:hover { background: var(--accent-soft); }
  .wrap:not(.big) .x { width: 24px; height: 24px; border-color: transparent; }
  .x { width: 28px; height: 28px; padding: 0; display: grid; place-items: center; color: var(--muted); background: transparent; border-color: var(--line); flex: none; }
  .x:hover { color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
  .confirm { display: flex; flex-direction: column; gap: 6px; }
  .small { font-size: 12px; }
  .danger { color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
</style>
