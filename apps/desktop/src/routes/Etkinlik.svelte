<script lang="ts">
  import { untrack } from "svelte";
  import { api, dayLabel, stateKey, type Change, type Commit } from "../lib/api";
  import Secim from "../lib/Secim.svelte";
  import { app } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import { t, i18n } from "../lib/i18n.svelte";

  const DAYS = 7;
  type Entry = Commit & { folderId: string; folderName: string };

  let entries = $state<Entry[]>([]);
  let loading = $state(true);
  let who = $state("");
  let where = $state("");

  const folders = $derived(app.settings?.folders ?? []);

  // Bu bilgisayarda senkronlanan bütün klasörlerin son 7 günü, tek listede.
  async function load() {
    const since = Date.now() / 1000 - DAYS * 86400;
    const all = await Promise.all(
      folders.map((f) =>
        api
          .history(f.id, 400, since)
          .then((h) => h.filter((c) => c.time >= since && !c.merge && c.changed.length).map((c) => ({ ...c, folderId: f.id, folderName: f.name })))
          .catch(() => [] as Entry[]),
      ),
    );
    entries = all.flat().sort((a, b) => b.time - a.time);
    loading = false;
  }

  // Canlı: senkron durumu değişince (yeni sürüm geldi ya da gönderildi) yeniden yükle.
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Not: entries'i burada izlemiyoruz; load() onu değiştirince efekt yeniden çalışıp 0,8 sn'de bir
  // tüm klasörlerin geçmişini tekrar okuyordu (ekran açıkken sonsuz döngü).
  const statesKey = $derived(Object.keys(app.states).sort().map((k) => `${k}=${stateKey(app.states[k])}`).join("|"));
  $effect(() => {
    folders.length;
    void statesKey;
    clearTimeout(timer);
    timer = setTimeout(load, untrack(() => entries.length) ? 800 : 0);
    return () => clearTimeout(timer);
  });

  const people = $derived([...new Set(entries.map((e) => e.author))].sort((a, b) => a.localeCompare(b, i18n.locale)));
  const shown = $derived(entries.filter((e) => (!who || e.author === who) && (!where || e.folderId === where)));

  const days = $derived.by(() => {
    const out: { label: string; items: Entry[] }[] = [];
    for (const e of shown) {
      const label = dayLabel(e.time);
      const last = out[out.length - 1];
      if (last && last.label === label) last.items.push(e);
      else out.push({ label, items: [e] });
    }
    return out;
  });

  const clock = (sec: number) => new Date(sec * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const me = $derived(app.settings?.device_name ?? "");
  // Geçmişte yazar adı var; avatar rengi üye listesindekiyle aynı olsun diye adı üye kimliğine çeviriyoruz.
  const idOf = $derived(new Map((app.team?.members ?? []).map((m) => [m.name, m.id])));

  const totals = (c: Commit) =>
    c.changed.reduce((a, ch) => ({ add: a.add + (ch.additions ?? 0), del: a.del + (ch.deletions ?? 0) }), { add: 0, del: 0 });

  function openDiff(e: Entry, ch: Change) {
    app.historyFocus = { folder: e.folderId, commit: e.id, path: ch.path };
    app.selected = e.folderId;
    app.tab = "gecmis";
    app.open("klasor");
  }
  const KIND: Record<Change["kind"], string> = { added: "eklendi", modified: "değişti", deleted: "silindi", renamed: "taşındı" };
</script>

<div class="page">
  <header class="head">
    <div>
      <h1>{t("Etkinlik")}</h1>
      <p class="muted">{t("Ekipte son {n} günde kim hangi dosyayı değiştirdi.", { n: DAYS })}</p>
    </div>
    <div class="filters">
      <div class="pick"><Secim label={t("Kişi")} value={who} options={[{ value: "", label: t("Herkes") }, ...people.map((p) => ({ value: p, label: p === me ? t("{name} (sen)", { name: p }) : p }))]} onchange={(v) => (who = v)} /></div>
      <div class="pick"><Secim label={t("Klasör")} value={where} options={[{ value: "", label: t("Tüm klasörler") }, ...folders.map((f) => ({ value: f.id, label: f.name }))]} onchange={(v) => (where = v)} /></div>
    </div>
  </header>

  {#if loading}
    <p class="muted">{t("Yükleniyor…")}</p>
  {:else if !days.length}
    <div class="empty">
      <p>{who || where ? t("Bu süzgeçle son {n} günde değişiklik yok.", { n: DAYS }) : t("Son {n} günde değişiklik yok.", { n: DAYS })}</p>
      <p class="muted">{t("Ekipte biri bir dosyayı kaydettiğinde burada görünür.")}</p>
    </div>
  {:else}
    <div class="feed">
      {#each days as d (d.label)}
        <section>
          <h2>{d.label}</h2>
          <ol>
            {#each d.items as e (e.folderId + e.id)}
              {@const tot = totals(e)}
              <li>
                <Avatar id={idOf.get(e.author) ?? e.author} name={e.author} size={30} />
                <div class="body">
                  <div class="line">
                    <strong>{e.author === me ? t("Sen") : e.author}</strong>
                    <time class="num">{clock(e.time)}</time>
                    <span class="folder">{e.folderName}</span>
                    <span class="grow"></span>
                    <!-- Sadece ikili dosyalar değiştiyse satır sayısı yok; "+0 −0" yazmasın. -->
                    <!-- tek dosyalık değişiklikte toplam satırı aynı sayıyı iki kez gösteriyordu, o yüzden sadece birden çok dosyada -->
                    {#if e.changed.length > 1 && e.changed.some((ch) => ch.additions !== null)}<span class="num sum">{#if tot.add}<span class="add">+{tot.add}</span>{/if} {#if tot.del}<span class="del">−{tot.del}</span>{/if}</span>{/if}
                  </div>
                  <ul class="files">
                    {#each e.changed.slice(0, 12) as ch (ch.path)}
                      <li>
                        <button class="file" onclick={() => openDiff(e, ch)} title={t("Farkı göster")}>
                          <span class="k k-{ch.kind}" title={t(KIND[ch.kind])}></span>
                          <!-- Geçmiş ekranıyla aynı: klasör yolu soluk, dosya adı belirgin -->
                          <span class="path">{#if ch.path.includes("/")}<span class="dir">{ch.path.slice(0, ch.path.lastIndexOf("/") + 1)}</span>{/if}{ch.path.slice(ch.path.lastIndexOf("/") + 1)}</span>
                          {#if app.lockOf(e.folderId, ch.path)}<svg class="lock" width="12" height="12" viewBox="0 0 16 16"><title>{t("{name} kilitledi", { name: app.lockOf(e.folderId, ch.path)?.owner_name ?? "" })}</title><rect x="3" y="7" width="10" height="7" rx="1.6" fill="currentColor" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>{/if}
                          {#if ch.additions !== null}<span class="num st">{#if ch.additions}<span class="add">+{ch.additions}</span>{/if} {#if ch.deletions}<span class="del">−{ch.deletions}</span>{/if}</span>{/if}
                        </button>
                      </li>
                    {/each}
                    {#if e.changed.length > 12}<li class="more faint">{t("ve {n} dosya daha", { n: e.changed.length - 12 })}</li>{/if}
                  </ul>
                </div>
              </li>
            {/each}
          </ol>
        </section>
      {/each}
    </div>
  {/if}
</div>

<style>
  .page { display: flex; flex-direction: column; gap: 22px; max-width: 900px; }
  .head { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap; }
  h1 { margin: 0 0 4px; font-family: var(--display); font-size: 30px; letter-spacing: -0.02em; }
  .head p { margin: 0; }
  .filters { display: flex; gap: 8px; }
  .pick { width: 180px; }
  .empty { padding: 40px 0; text-align: center; }
  .empty p { margin: 4px 0; }
  .feed { display: flex; flex-direction: column; gap: 26px; }
  /* Yapışkan gün başlığının düz zemini sayfanın degradesinde koyu bir şerit gibi duruyordu; zemin sadece yazının arkasında. */
  h2 { margin: 0 0 10px; font-size: 13px; font-weight: 600; color: var(--muted); position: sticky; top: 0; background: var(--ink); padding: 4px 12px 4px 0; width: fit-content; border-radius: 0 8px 8px 0; z-index: 1; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border-left: 1px solid var(--line); margin-left: 15px; }
  ol > li { display: flex; gap: 12px; padding: 0 0 16px 0; margin-left: -15px; }
  .body { flex: 1; min-width: 0; padding-top: 4px; }
  .line { display: flex; align-items: baseline; gap: 10px; font-size: 13.5px; }
  .line time { color: var(--faint); font-size: 12.5px; }
  .folder { font-size: 12px; color: var(--accent-hi); background: var(--accent-soft); padding: 1px 8px; border-radius: 999px; }
  .grow { flex: 1; }
  .sum { font-size: 12.5px; font-weight: 600; }
  .add { color: var(--ok); }
  .del { color: var(--bad); }
  .files { list-style: none; margin: 6px 0 0; padding: 0; display: flex; flex-direction: column; gap: 1px; }
  .file { width: 100%; display: flex; align-items: center; gap: 9px; padding: 5px 8px; margin-left: -8px; border: 0; border-radius: 7px; background: transparent; text-align: left; font-size: 13px; color: var(--text); }
  .file:hover { background: rgba(255, 255, 255, 0.045); }
  .path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .dir { color: var(--faint); }
  .st { font-size: 12px; }
  .lock { color: var(--accent-hi); flex: none; }
  .k { width: 7px; height: 7px; border-radius: 2px; flex: none; }
  .k-added { background: var(--ok); }
  .k-modified { background: var(--accent); }
  .k-deleted { background: var(--bad); }
  .k-renamed { background: var(--violet); }
  .more { font-size: 12px; padding: 4px 0; }
</style>
