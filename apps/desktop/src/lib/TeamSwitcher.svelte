<script lang="ts">
  import { api, ago } from "./api";
  import { app } from "./state.svelte";
  import { t } from "./i18n.svelte";
  import Logo from "./Logo.svelte";

  let open = $state(false);
  const team = $derived(app.team!);
  // Sayılar sen dahil; Pano ve Ekip ayarlarıyla aynı olsun (önce burada 2/3, ayarlarda 4 üye yazıyordu).
  const others = $derived(team.members.filter((m) => !m.me));
  const online = $derived(others.filter((m) => m.online).length + 1);
  // Sıra sabit (eklenme sırası), böylece Ctrl+Shift+1…9 hep aynı ekibi açar.
  const list = $derived(app.profiles);
  const initial = (n: string | null) => (n ?? "?").trim().slice(0, 1).toLocaleUpperCase();

  function pick(id: string) {
    open = false;
    app.switchTeam(id);
  }
  async function forget(e: MouseEvent, id: string) {
    e.stopPropagation();
    try {
      await api.forgetProfile(id);
      await app.loadProfiles();
    } catch (err) {
      app.notify(String(err), "error");
    }
  }
  function add() {
    open = false;
    app.addTeam();
  }
  function toggle(e: MouseEvent) {
    e.stopPropagation();
    open = !open;
    if (open) app.loadProfiles();
  }
</script>

<svelte:window onclick={() => (open = false)} onkeydown={(e) => e.key === "Escape" && (open = false)} />

<div class="ts">
  <button class="cur" class:open onclick={toggle} aria-haspopup="menu" aria-expanded={open} title={t("Ekip değiştir")}>
    <Logo size={30} />
    <span class="bt">
      <strong title={team.name}>{team.name}</strong>
      <span>{others.length === 0 ? t("Ekipte başka üye yok") : t("{online} / {total} üye çevrim içi", { online, total: others.length + 1 })}</span>
    </span>
    <svg class="chev" width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M5 6.5 8 3.5l3 3M5 9.5l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
  </button>

  {#if open}
    <div class="menu" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
      <div class="mh">{t("Ekiplerin")}</div>
      {#each list as p, i (p.id)}
        <button class="row" class:on={p.active} role="menuitemradio" aria-checked={p.active} onclick={() => pick(p.id)}>
          <span class="crest" aria-hidden="true">{initial(p.team_name)}</span>
          <span class="rt">
            <strong>{p.team_name ?? t("Yeni ekip")}</strong>
            <small>{p.active ? t("Şu an açık") : t("En son {when}", { when: ago(p.last_opened) })}</small>
          </span>
          {#if p.active}
            <svg class="tick" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 8.4 2.8 2.8 6.2-6.4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
          {/if}
          {#if i < 9 && !p.active}
            <kbd>Ctrl ⇧ {i + 1}</kbd>
          {/if}
          {#if !p.active}
            <span class="x" role="button" tabindex="0" title={t("Listeden kaldır")} aria-label={t("Listeden kaldır")} onclick={(e) => forget(e, p.id)} onkeydown={(e) => e.key === "Enter" && forget(e as unknown as MouseEvent, p.id)}>×</span>
          {/if}
        </button>
      {/each}
      <div class="sep"></div>
      <button class="row add" role="menuitem" onclick={add}>
        <span class="crest plus" aria-hidden="true">
          <svg width="14" height="14" viewBox="0 0 16 16"><path d="M8 3v10M3 8h10" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" /></svg>
        </span>
        <span class="rt">
          <strong>{t("Ekip ekle")}</strong>
          <small>{t("Yeni ekip kur ya da davetle katıl")}</small>
        </span>
      </button>
      <p class="note">{t("Aynı anda yalnızca seçili ekip senkronlanır. Diğer ekiplerin değişiklikleri o ekibe geçince gelir.")}</p>
    </div>
  {/if}
</div>

<style>
  .ts { position: relative; margin: 0 -12px 6px; border-bottom: 1px solid var(--line); padding: 10px 8px; }
  .cur { width: 100%; display: flex; align-items: center; gap: 12px; padding: 8px 10px 8px 12px; border: 1px solid transparent; border-radius: 12px; background: transparent; text-align: left; }
  .cur:hover, .cur.open { background: rgba(255, 255, 255, 0.04); border-color: var(--line); }
  .bt { display: flex; flex-direction: column; min-width: 0; flex: 1; line-height: 1.25; }
  .bt strong { font-family: var(--display); font-size: 17px; font-weight: 640; letter-spacing: -0.015em; font-variation-settings: "opsz" 28, "wdth" 94; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); }
  .bt span { font-size: 12px; color: var(--muted); }
  .chev { color: var(--faint); flex: none; transition: color 150ms; }
  .cur:hover .chev, .cur.open .chev { color: var(--text); }

  .menu { position: absolute; z-index: 30; left: 12px; right: 12px; top: calc(100% - 4px); padding: 6px; border-radius: 14px; background: var(--ink-3); border: 1px solid var(--line-strong); box-shadow: 0 18px 40px rgba(0, 0, 0, 0.5); display: flex; flex-direction: column; gap: 2px; }
  .mh { padding: 6px 8px 4px; font-size: 12px; color: var(--faint); }
  .row { display: flex; align-items: center; gap: 10px; padding: 7px 8px; border: 0; border-radius: 9px; background: transparent; text-align: left; }
  .row:hover { background: rgba(255, 255, 255, 0.05); }
  .row.on { background: var(--accent-soft); }
  .crest { width: 30px; height: 30px; flex: none; border-radius: 9px; display: grid; place-items: center; font-family: var(--display); font-weight: 700; font-size: 14px; color: #fff; background: linear-gradient(135deg, #3d4a66, #2a3247); }
  .row.on .crest { background: linear-gradient(135deg, var(--accent), #3a5fd0); }
  .crest.plus { background: transparent; border: 1px dashed var(--line-strong); color: var(--muted); }
  .add:hover .crest.plus { color: var(--accent-hi); border-color: var(--accent); }
  .rt { display: flex; flex-direction: column; min-width: 0; flex: 1; line-height: 1.3; }
  .rt strong { font-size: 13.5px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rt small { font-size: 11.5px; color: var(--muted); }
  .tick { color: var(--accent-hi); flex: none; }
  kbd { font-size: 10.5px; color: var(--faint); border: 1px solid var(--line); border-radius: 5px; padding: 1px 5px; flex: none; }
  .x { display: none; width: 20px; height: 20px; border-radius: 6px; place-items: center; color: var(--faint); font-size: 15px; line-height: 1; flex: none; }
  .row:hover .x { display: grid; }
  .row:hover kbd { display: none; }
  .x:hover { color: var(--bad); background: rgba(248, 113, 113, 0.12); }
  .sep { height: 1px; background: var(--line); margin: 4px 2px; }
  .note { margin: 4px 8px 4px; font-size: 11.5px; line-height: 1.45; color: var(--faint); }
</style>
