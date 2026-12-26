<script lang="ts">
  import { odakla } from "./odak";
  import { api, bytes, type LinkInfo, type SelectEntry } from "./api";
  import { app } from "./state.svelte";
  import { t, i18n } from "./i18n.svelte";

  let { folder, entry, onclose }: { folder: string; entry: SelectEntry; onclose: () => void } = $props();

  // Süre seçenekleri (saniye).
  const TTLS = [
    { s: 3600, label: "1 saat" },
    { s: 24 * 3600, label: "1 gün" },
    { s: 7 * 24 * 3600, label: "7 gün" },
  ];
  let ttl = $state(24 * 3600);
  let busy = $state(false);
  let link = $state<LinkInfo | null>(null);
  let copied = $state(false);
  let err = $state<string | null>(null);

  async function create() {
    busy = true;
    err = null;
    try {
      link = await api.linkCreate(folder, entry.path, ttl);
    } catch (e) {
      err = String(e);
    } finally {
      busy = false;
    }
  }
  async function copy() {
    if (!link) return;
    await navigator.clipboard.writeText(link.ticket);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  async function revoke() {
    if (!link) return;
    await api.linkRevoke(link.id).catch((e) => app.notify(String(e), "error"));
    app.notify(t("Bağlantı iptal edildi."), "ok");
    onclose();
  }
  const until = $derived(link ? new Date(link.expires * 1000).toLocaleString(i18n.locale) : "");
</script>

<div class="backdrop" role="presentation" onclick={onclose}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="lnk-t" tabindex="-1" use:odakla onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <header>
      <div class="badge" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7"/><path d="M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7"/></svg>
      </div>
      <div>
        <h2 id="lnk-t">{t("Bağlantıyla gönder")}</h2>
        <p class="muted">{t("Ekipte olmayan birine tek seferlik bağlantı. Dosya sunucuya yüklenmez; senin bilgisayarından şifreli olarak doğrudan gider.")}</p>
      </div>
      <button class="x" aria-label={t("Kapat")} onclick={onclose}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
      </button>
    </header>

    <div class="file">
      <span class="name" title={entry.path}>{entry.name}</span>
      <span class="muted">{bytes(entry.size ?? 0)}</span>
    </div>

    {#if !link}
      <div class="ttl" role="radiogroup" aria-label={t("Geçerlilik süresi")}>
        <span class="label">{t("Geçerlilik süresi")}</span>
        <div class="seg">
          {#each TTLS as o (o.s)}
            <button role="radio" aria-checked={ttl === o.s} class:on={ttl === o.s} onclick={() => (ttl = o.s)}>{t(o.label)}</button>
          {/each}
        </div>
      </div>
      {#if err}<p class="err">{err}</p>{/if}
      <button class="primary big" disabled={busy} onclick={create}>{busy ? t("Dosya doğrulanıyor…") : t("Bağlantı oluştur")}</button>
    {:else}
      <code class="ticket">{link.ticket}</code>
      <button class="primary big" onclick={copy}>{copied ? t("Kopyalandı") : t("Bağlantıyı kopyala")}</button>
      <ul class="facts">
        <li>{t("Tek seferlik: bir kişi indirip doğruladığında biter")}</li>
        <li>{t("{when} tarihine kadar geçerli", { when: until })}</li>
        <li>{t("Karşı tarafta RustSync 0.9.0 ya da yenisi kurulu olmalı; ekibe katılması gerekmez")}</li>
        <li>{t("İndirme bitene kadar bu bilgisayar açık ve RustSync çalışıyor olmalı")}</li>
        <li>{t("Dosyayı bu arada değiştirirsen bağlantı çalışmaz; yenisini oluşturursun")}</li>
      </ul>
      <div class="row">
        <button class="ghost" onclick={revoke}>{t("Bağlantıyı iptal et")}</button>
        <span class="grow"></span>
        <button onclick={onclose}>{t("Tamam")}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(5, 7, 12, 0.7); display: grid; place-items: center; z-index: 20; }
  .modal { width: min(520px, 92vw); padding: 22px; display: flex; flex-direction: column; gap: 16px; background: var(--ink-2); border: 1px solid var(--line-strong); border-radius: 16px; box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5); }
  header { display: grid; grid-template-columns: auto 1fr auto; gap: 14px; align-items: start; }
  header h2 { margin: 0 0 4px; font-family: var(--display); font-size: 19px; }
  header p { margin: 0; font-size: 13px; line-height: 1.5; }
  .badge { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; color: var(--accent-hi); background: var(--accent-soft); border: 1px solid rgba(91, 140, 255, 0.3); }
  .x { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; border-radius: 8px; background: transparent; border-color: transparent; color: var(--muted); }
  .x:hover { background: var(--ink-3); color: var(--text); }
  .file { display: flex; justify-content: space-between; gap: 12px; padding: 10px 12px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); font-size: 13.5px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .ttl { display: flex; flex-direction: column; gap: 8px; }
  .label { font-size: 12px; color: var(--muted); }
  .seg { display: flex; gap: 6px; }
  .seg button { flex: 1; height: 34px; font-size: 13px; }
  .seg button.on { border-color: var(--accent); color: var(--accent-hi); background: var(--accent-soft); }
  .ticket { display: block; max-height: 96px; overflow: auto; padding: 12px; border-radius: 10px; background: var(--ink); border: 1px dashed rgba(122, 162, 255, 0.35); font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 12px; line-height: 1.6; word-break: break-all; color: var(--signal); user-select: all; }
  .big { height: 42px; font-size: 14px; }
  .facts { margin: 0; padding: 0; list-style: none; display: grid; gap: 6px; font-size: 12.5px; color: var(--muted); }
  .facts li { display: flex; gap: 8px; align-items: flex-start; }
  .facts li::before { content: ""; width: 6px; height: 6px; margin-top: 6px; border-radius: 50%; background: var(--accent); flex: none; }
  .row { display: flex; gap: 10px; align-items: center; }
  .grow { flex: 1; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .ghost:hover { color: var(--bad); }
  .err { margin: 0; color: var(--bad); font-size: 13px; }
</style>
