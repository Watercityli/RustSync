<script lang="ts">
  import { api } from "./api";
  import { app } from "./state.svelte";
  import { voice } from "./voice.svelte";
  import { t } from "./i18n.svelte";
  import { osText } from "./os";
  import { dnd } from "./dnd.svelte";

  let { onclose, onshare }: { onclose: () => void; onshare: () => void } = $props();
  let q = $state("");
  let idx = $state(0);
  let input: HTMLInputElement | undefined = $state();

  type Cmd = { id: string; label: string; hint?: string; group: string; run: () => unknown };

  const cmds = $derived.by<Cmd[]>(() => {
    const list: Cmd[] = [];
    const cur = app.settings?.folders.find((f) => f.id === app.selected);
    for (const f of app.settings?.folders ?? []) {
      list.push({ id: `f:${f.id}`, group: t("Klasörler"), label: f.name, run: () => { app.selected = f.id; app.tab = "genel"; app.open("klasor"); } });
    }
    if (cur) {
      list.push(
        { id: "sync", group: cur.name, label: t("Şimdi senkronla"), hint: "Ctrl+Enter", run: () => api.syncNow(cur.id) },
        { id: "hist", group: cur.name, label: t("Geçmişi göster"), run: () => { app.tab = "gecmis"; app.open("klasor"); } },
        { id: "conf", group: cur.name, label: t("Çakışmalar"), run: () => { app.tab = "cakisma"; app.open("klasor"); } },
        { id: "del", group: cur.name, label: t("Silinenler"), run: () => { app.tab = "silinenler"; app.open("klasor"); } },
        { id: "ign", group: cur.name, label: t("Hariç tutulanlar"), run: () => { app.tab = "haric"; app.open("klasor"); } },
        { id: "exp", group: cur.name, label: osText.openIn(), run: () => app.openFolder(cur.id) },
        { id: "auto", group: cur.name, label: cur.auto_sync ? t("Otomatik senkronu kapat") : t("Otomatik senkronu aç"), run: () => app.toggleAuto(cur.id) },
      );
    }
    list.push(
      { id: "share", group: t("Ekip"), label: t("Klasör paylaş"), run: onshare },
      { id: "invite", group: t("Ekip"), label: t("Üye davet et"), run: () => { app.inviteOpen = true; if (app.invite.kind !== "open") app.newInvite(); } },
      { id: "chat", group: t("Ekip"), label: t("Sohbet"), hint: "Ctrl+2", run: () => app.open("sohbet") },
      {
        id: "voice", group: t("Ekip"), label: voice.joined ? t("Ses kanalından ayrıl") : t("Ses kanalına katıl"),
        run: () => (voice.joined ? voice.leave() : voice.join(app.team?.members.find((m) => m.me)?.id ?? "")),
      },
      ...(voice.joined ? [{ id: "mute", group: t("Ekip"), label: voice.muted ? t("Mikrofonu aç") : t("Mikrofonu kapat"), hint: "Ctrl+Shift+M", run: () => voice.toggleMute() }] : []),
      ...app.profiles.filter((p) => !p.active && p.team_name).map((p) => ({ id: `team:${p.id}`, group: t("Ekipler"), label: t("Ekibe geç: {team}", { team: p.team_name ?? "" }), run: () => app.switchTeam(p.id) })),
      { id: "addteam", group: t("Ekipler"), label: t("Ekip ekle"), run: () => app.addTeam() },
      ...(app.pause.paused
        ? [{ id: "resume", group: t("Senkron"), label: t("Senkronu sürdür"), run: () => app.resumeSync() }]
        : [
            { id: "p30", group: t("Senkron"), label: t("Senkronu 30 dakika duraklat"), run: () => app.pauseSync(1800) },
            { id: "p60", group: t("Senkron"), label: t("Senkronu 1 saat duraklat"), run: () => app.pauseSync(3600) },
            { id: "p180", group: t("Senkron"), label: t("Senkronu 3 saat duraklat"), run: () => app.pauseSync(10800) },
            { id: "pam", group: t("Senkron"), label: t("Senkronu yarın sabaha kadar duraklat"), run: () => app.pauseSync("morning") },
            { id: "pinf", group: t("Senkron"), label: t("Senkronu ben sürdürene kadar duraklat"), run: () => app.pauseSync(0) },
          ]),
      ...(dnd.on
        ? [{ id: "dndoff", group: t("Bildirimler"), label: t("Rahatsız etmeyi kapat"), hint: dnd.label(), run: () => dnd.set("off") }]
        : [
            { id: "dnd1", group: t("Bildirimler"), label: t("1 saat rahatsız etme"), run: () => dnd.set("1h") },
            { id: "dndam", group: t("Bildirimler"), label: t("Yarın sabaha kadar rahatsız etme"), run: () => dnd.set("morning") },
            { id: "dndinf", group: t("Bildirimler"), label: t("Ben kapatana kadar rahatsız etme"), run: () => dnd.set("forever") },
          ]),
      { id: "set", group: t("Uygulama"), label: t("Ayarlar"), hint: "Ctrl+,", run: () => app.openSettings("genel") },
      { id: "sound", group: t("Uygulama"), label: t("Ses ve mikrofon ayarları"), run: () => app.openSettings("ses") },
      { id: "upd", group: t("Uygulama"), label: t("Güncellemeleri denetle"), run: () => app.checkUpdate(false) },
    );
    return list;
  });

  // Dosya adıyla arama: bütün klasörlerde (ekibin son hâli). Komutların altında "Dosyalar" olarak çıkar;
  // seçince dosya Dosya Gezgini'nde gösterilir.
  let files = $state<Cmd[]>([]);
  let fseq = 0;
  $effect(() => {
    const query = q.trim();
    const my = ++fseq;
    if (query.length < 2) {
      files = [];
      return;
    }
    const timer = setTimeout(async () => {
      const hits = await api.searchFiles(query).catch(() => []);
      if (my !== fseq) return;
      const name = (id: string) => app.settings?.folders.find((f) => f.id === id)?.name ?? "";
      files = hits.map((h) => ({
        id: `file:${h.folder}:${h.path}`,
        group: t("Dosyalar"),
        label: `${h.is_dir ? "📁 " : ""}${name(h.folder)}/${h.path}`,
        hint: h.on_disk ? undefined : t("bu bilgisayarda yok"),
        run: () => (h.on_disk ? api.revealFile(h.folder, h.path).catch((e) => app.notify(String(e), "error")) : ((app.selected = h.folder), (app.tab = "secici"), app.open("klasor"))),
      }));
    }, 200);
    return () => clearTimeout(timer);
  });

  const norm = (s: string) => s.toLocaleLowerCase("tr").normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");
  const shown = $derived(q.trim() ? [...cmds.filter((c) => norm(`${c.group} ${c.label}`).includes(norm(q.trim()))), ...files] : cmds);

  $effect(() => {
    void q;
    idx = 0;
  });
  $effect(() => {
    input?.focus();
  });

  function run(c: Cmd | undefined) {
    if (!c) return;
    onclose();
    c.run();
  }
  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") { e.preventDefault(); idx = Math.min(shown.length - 1, idx + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); idx = Math.max(0, idx - 1); }
    else if (e.key === "Enter") { e.preventDefault(); run(shown[idx]); }
    else if (e.key === "Escape") { e.preventDefault(); onclose(); }
  }
</script>

<div class="scrim" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && onclose()}>
  <div class="pal" role="dialog" aria-modal="true" aria-label={t("Komut paleti")}>
    <div class="search">
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.6" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="m10.5 10.5 3.5 3.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
      <input bind:this={input} bind:value={q} onkeydown={key} placeholder={t("Klasöre git, dosya ara ya da bir komut yaz…")} aria-label={t("Komut ara")} />
      <kbd>Esc</kbd>
    </div>
    <ul role="listbox">
      {#each shown as c, i (c.id)}
        {#if i === 0 || shown[i - 1].group !== c.group}<li class="grp" role="presentation">{c.group}</li>{/if}
        <li role="option" aria-selected={i === idx}>
          <button class:on={i === idx} onpointermove={() => (idx = i)} onclick={() => run(c)}>
            <span>{c.label}</span>
            <!-- Her klasör satırında "Aç" yazması kalabalıktı; seçili satırda Enter ipucu yeter. -->
            {#if c.hint}<kbd>{c.hint}</kbd>{:else if i === idx}<kbd class="enter">↵</kbd>{/if}
          </button>
        </li>
      {:else}
        <li class="none">{t("Eşleşen bir şey yok.")}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 60; background: rgba(5, 7, 12, 0.7); display: flex; justify-content: center; align-items: flex-start; padding-top: 14vh; }
  .pal { width: min(560px, calc(100vw - 40px)); border-radius: 14px; background: #121722; border: 1px solid var(--line-strong); box-shadow: 0 30px 80px -20px rgba(0, 0, 0, 0.9); overflow: hidden; }
  .search { display: flex; align-items: center; gap: 10px; padding: 12px 14px; border-bottom: 1px solid var(--line); color: var(--muted); }
  .search input { border: 0; background: transparent; padding: 4px 0; font-size: 15px; outline: none; }
  .search input:focus-visible { outline: none; }
  kbd { font: inherit; font-size: 11px; color: var(--muted); border: 1px solid var(--line-strong); border-radius: 5px; padding: 1px 6px; white-space: nowrap; }
  ul { list-style: none; margin: 0; padding: 6px; max-height: 50vh; overflow: auto; }
  .grp { font-size: 11.5px; color: var(--faint); padding: 8px 10px 4px; font-weight: 600; }
  li button { width: 100%; display: flex; align-items: center; justify-content: space-between; gap: 10px; border: 0; background: transparent; padding: 8px 10px; border-radius: 8px; text-align: left; }
  li button.on { background: var(--accent-soft); color: #fff; }
  .none { padding: 16px 10px; color: var(--muted); }
</style>
