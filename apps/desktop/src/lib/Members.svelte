<script lang="ts">
  import { app } from "./state.svelte";
  import Avatar from "./Avatar.svelte";
  import { voice } from "./voice.svelte";
  import { t, i18n } from "./i18n.svelte";

  const team = $derived(app.team);
  const folderId = $derived(app.view === "klasor" ? app.selected : null);
  const sorted = $derived(
    [...(team?.members ?? [])].sort((a, b) => Number(b.me) - Number(a.me) || Number(!!b.online) - Number(!!a.online) || a.name.localeCompare(b.name, i18n.locale)),
  );
  function working(m: (typeof sorted)[number]) {
    const all = folderId ? m.working.filter((w) => w.folder === folderId) : m.working;
    return all.flatMap((w) => w.paths);
  }
  function inFolder(m: (typeof sorted)[number]) {
    return !folderId || m.me || m.folders.includes(folderId) || m.online === null;
  }
</script>

<aside class="members">
  <div class="head">
    <h3>{t("Üyeler")} <span class="faint num">{team?.members.length ?? 0}</span></h3>
    {#if team?.can_invite !== false}<button class="outline small" onclick={() => { app.inviteOpen = true; if (app.invite.kind !== "open") app.newInvite(); }}>{t("Davet et")}</button>{/if}
  </div>
  <ul>
    {#each sorted as m (m.id)}
      {@const files = working(m)}
      <li class:dim={!inFolder(m)}>
        <Avatar id={m.id} name={m.name} size={34} online={m.me ? true : m.online === true} speaking={!!voice.speaking[m.id]} />
        <div class="info">
          <div class="name"><span class="nm">{m.name}{#if m.me}<span class="faint">&nbsp;({t("sen")})</span>{/if}</span>{#if m.role === "owner"}<span class="rb" title={t("Ekip sahibi")}><svg width="11" height="11" viewBox="0 0 24 24" fill="currentColor"><path d="M3 18h18l-1.5-10-5 4L12 5l-2.5 7-5-4z"/></svg></span>{:else if m.role === "admin"}<span class="rb adm" title={t("Yönetici")}><svg width="11" height="11" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2l8 3.5v6c0 5-3.4 9.3-8 10.5-4.6-1.2-8-5.5-8-10.5v-6z"/></svg></span>{/if}{#if m.in_voice}<span class="vic" title={t("Ses kanalında")}><svg width="12" height="12" viewBox="0 0 16 16"><path d="M3 6h2.5L9 3v10L5.5 10H3z" fill="currentColor"/><path d="M11.5 5.5a3.5 3.5 0 0 1 0 5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg></span>{/if}{#if m.screen}<span class="live" title={t("Ekranını paylaşıyor")}>{t("YAYINDA")}</span>{/if}</div>
          {#if files.length}
            <div class="working" title={files.join("\n")}>
              <span class="pulse"></span>
              <span class="file">{files[0].split("/").pop()}</span>
              {#if files.length > 1}<span class="faint">+{files.length - 1}</span>{/if}
            </div>
          {:else}
            <div class="faint small">
              {#if m.me}{t("Bu bilgisayar")}{:else if !inFolder(m)}{t("Bu klasörde değil")}{:else if m.online}{t("Çevrim içi")}{:else if m.online === false}{t("Çevrim dışı")}{:else}{t("Bakılıyor")}{/if}
            </div>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
  {#if folderId && sorted.some((m) => !m.me && working(m).length)}
    <p class="hint faint small">{t("Yeşil nokta: üyenin henüz gönderilmemiş değişikliği olan dosya. Aynı dosyada çalışmadan önce haber ver.")}</p>
  {/if}
</aside>

<style>
  .members { width: 260px; flex: none; border-left: 1px solid var(--line); padding: 18px 14px; display: flex; flex-direction: column; gap: 14px; overflow: auto; background: transparent; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h3 { font-size: 16px; }
  .small { font-size: 12px; }
  button.small { padding: 5px 10px; font-size: 12.5px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 12px; }
  li { display: flex; gap: 10px; align-items: center; transition: opacity 200ms; }
  li.dim { opacity: 0.5; }
  .info { min-width: 0; }
  .name { font-weight: 550; display: flex; align-items: center; min-width: 0; white-space: nowrap; }
  /* Uzun adda kısalan sadece ad olsun; YAYINDA rozeti ve simgeler hep tam görünsün. */
  .nm { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .name > :not(.nm) { flex: none; }
  .rb { color: var(--accent-hi); margin-left: 6px; vertical-align: -1px; }
  .rb.adm { color: var(--violet); }
  .vic { color: var(--ok); margin-left: 6px; vertical-align: -1px; }
  .working { display: flex; align-items: center; gap: 6px; font-size: 12px; color: #b9e6d2; min-width: 0; }
  .file { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pulse { width: 6px; height: 6px; border-radius: 50%; background: var(--ok); flex: none; animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.35; } }
  .hint { line-height: 1.45; }
  .live { margin-left: 6px; vertical-align: 1px; font-size: 9px; font-weight: 700; letter-spacing: 0.06em; padding: 2px 5px; border-radius: 4px; color: #fff; background: var(--accent); }
</style>
