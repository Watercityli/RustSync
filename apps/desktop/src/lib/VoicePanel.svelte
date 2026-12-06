<script lang="ts">
  import { app } from "./state.svelte";
  import { voice } from "./voice.svelte";
  import Avatar from "./Avatar.svelte";

  const inside = $derived(app.team?.members.filter((m) => m.in_voice || (m.me && voice.joined)) ?? []);
  const me = $derived(app.team?.members.find((m) => m.me));

  async function join() {
    await voice.join(me?.id ?? "");
    await app.reload();
    if (voice.error) app.notify(voice.error, "error");
  }
  async function leave() {
    await voice.leave();
    await app.reload();
  }
</script>

<div class="voice">
  <button class="chan" class:on={voice.joined} onclick={() => (voice.joined ? null : join())} disabled={voice.joining} title={voice.joined ? "Ses kanalındasın" : "Ses kanalına katıl"}>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 6h2.5L9 3v10L5.5 10H3z" fill="currentColor" /><path d="M11.5 5.5a3.5 3.5 0 0 1 0 5M13.2 3.8a6 6 0 0 1 0 8.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
    <span class="name">Ses kanalı</span>
    {#if !voice.joined}<span class="join">{voice.joining ? "Bağlanıyor…" : "Katıl"}</span>{/if}
  </button>
  {#if inside.length}
    <ul>
      {#each inside as m (m.id)}
        <li class:talk={!!voice.speaking[m.id]}>
          <Avatar id={m.id} name={m.name} size={22} speaking={!!voice.speaking[m.id]} />
          <span class="who">{m.name}{#if m.me}<span class="faint">&nbsp;(sen)</span>{/if}</span>
          {#if m.me && voice.muted}<span class="faint small" title="Mikrofon kapalı">🔇</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if voice.joined}
    <div class="bar">
      <div class="status">
        <span class="ok">Ses bağlı</span>
        <span class="faint small">{app.team?.name}</span>
      </div>
      <button class="ic" class:active={voice.muted} onclick={() => voice.toggleMute()} title={voice.muted ? "Mikrofonu aç" : "Mikrofonu kapat"} aria-pressed={voice.muted}>
        {#if voice.muted}
          <svg width="16" height="16" viewBox="0 0 16 16"><rect x="5.5" y="1.5" width="5" height="8" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /><path d="M2 2l12 12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
        {:else}
          <svg width="16" height="16" viewBox="0 0 16 16"><rect x="5.5" y="1.5" width="5" height="8" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
        {/if}
      </button>
      <button class="ic" class:active={voice.deafened} onclick={() => voice.toggleDeafen()} title={voice.deafened ? "Sesi aç" : "Sağırlaştır"} aria-pressed={voice.deafened}>
        <svg width="16" height="16" viewBox="0 0 16 16"><path d="M2.5 10V8a5.5 5.5 0 0 1 11 0v2" fill="none" stroke="currentColor" stroke-width="1.4" /><rect x="1.8" y="9" width="3" height="4.5" rx="1" fill="currentColor" /><rect x="11.2" y="9" width="3" height="4.5" rx="1" fill="currentColor" />{#if voice.deafened}<path d="M2 2l12 12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />{/if}</svg>
      </button>
      <button class="ic leave" onclick={leave} title="Kanaldan ayrıl">
        <svg width="16" height="16" viewBox="0 0 16 16"><path d="M2 9.5c3.5-3 8.5-3 12 0l-1.6 1.8-2.4-1V8.8a7 7 0 0 0-4 0v1.5l-2.4 1z" fill="currentColor" /></svg>
      </button>
    </div>
  {/if}
</div>

<style>
  .voice { display: flex; flex-direction: column; gap: 4px; }
  .chan { border: 0; background: transparent; display: flex; align-items: center; gap: 9px; padding: 8px 10px; color: var(--muted); border-radius: 8px; text-align: left; }
  .chan:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .chan.on { color: var(--text); }
  .name { flex: 1; }
  .join { font-size: 12px; color: #a9c1ff; }
  ul { list-style: none; margin: 0 0 4px; padding: 0 0 0 26px; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); }
  li.talk { color: var(--text); }
  .who { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; }
  .bar { display: flex; align-items: center; gap: 4px; padding: 8px; border-radius: 10px; background: rgba(61, 220, 151, 0.08); border: 1px solid rgba(61, 220, 151, 0.25); }
  .status { flex: 1; min-width: 0; display: flex; flex-direction: column; line-height: 1.25; }
  .status .faint { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ok { color: var(--ok); font-size: 12.5px; font-weight: 600; }
  .ic { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; border-color: transparent; background: transparent; color: var(--muted); }
  .ic:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }
  .ic.active { color: var(--bad); }
  .ic.leave:hover { color: #fff; background: #c42b1c; }
</style>
