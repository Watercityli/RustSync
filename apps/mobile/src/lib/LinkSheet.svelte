<script lang="ts">
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, type LinkInfo } from "./api";
  import { m } from "./state.svelte";
  import { androidShare, canShare } from "./android";

  // İki hâli var: dosya verilirse o dosya için bağlantı oluşturuyoruz, verilmezse gönderdiğin bağlantıların listesi.
  let {
    folder = "",
    entry = null,
    onclose,
  }: { folder?: string; entry?: { name: string; path: string; size: number | null } | null; onclose: () => void } = $props();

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
  let list = $state<LinkInfo[]>([]);

  async function load() {
    list = await api.linkList().catch(() => []);
  }
  $effect(() => {
    if (!entry) {
      load();
      // Liste açıkken durumlar değişebiliyor (indirildi, süresi doldu), arada bir tazele.
      const id = setInterval(load, 3000);
      return () => clearInterval(id);
    }
  });

  async function create() {
    if (!entry) return;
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
  async function copy(ticket: string) {
    try {
      await navigator.clipboard.writeText(ticket);
      copied = true;
      setTimeout(() => (copied = false), 1600);
    } catch {
      m.notify(t("Kopyalanamadı; bağlantıyı basılı tutup seçebilirsin."), "error");
    }
  }
  async function revoke(id: string) {
    try {
      await api.linkRevoke(id);
      m.notify(t("Bağlantı iptal edildi."));
    } catch (e) {
      m.notify(String(e), "error");
    }
    if (link?.id === id) onclose();
    else load();
  }
  async function forget(id: string) {
    await api.linkForget(id).catch((e) => m.notify(String(e), "error"));
    load();
  }
  const when = (s: number) => new Date(s * 1000).toLocaleString(i18n.locale);
  const STATE: Record<LinkInfo["state"], string> = {
    waiting: "Bekliyor",
    sending: "Gönderiliyor",
    used: "İndirildi",
    revoked: "İptal edildi",
    locked: "Kilitlendi",
    expired: "Süresi doldu",
  };
  const live = (l: LinkInfo) => l.state === "waiting" || l.state === "sending";
</script>

<div class="backdrop" role="presentation" onclick={() => !busy && onclose()}>
  <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && onclose()}>
    <span class="grip" aria-hidden="true"></span>
    {#if entry}
      <b class="sh-t">{t("Bağlantıyla gönder")}</b>
      <p class="muted small">{t("Ekipte olmayan birine tek seferlik bağlantı. Dosya sunucuya yüklenmez; bu telefondan şifreli olarak doğrudan gider.")}</p>
      <div class="file"><span class="name">{entry.name}</span><span class="muted">{bytes(entry.size ?? 0)}</span></div>
      {#if !link}
        <span class="label">{t("Geçerlilik süresi")}</span>
        <div class="seg" role="radiogroup" aria-label={t("Geçerlilik süresi")}>
          {#each TTLS as o (o.s)}
            <button role="radio" aria-checked={ttl === o.s} class:on={ttl === o.s} onclick={() => (ttl = o.s)}>{t(o.label)}</button>
          {/each}
        </div>
        {#if err}<p class="err">{err}</p>{/if}
        <button class="act primary" disabled={busy} onclick={create}>{busy ? t("Dosya doğrulanıyor…") : t("Bağlantı oluştur")}</button>
      {:else}
        <code class="ticket">{link.ticket}</code>
        <div class="two">
          <button class="act primary" onclick={() => link && copy(link.ticket)}>{copied ? t("Kopyalandı") : t("Kopyala")}</button>
          {#if canShare()}<button class="act" onclick={() => link && androidShare(link.ticket)}>{t("Paylaş")}</button>{/if}
        </div>
        <ul class="facts">
          <li>{t("Tek seferlik: bir kişi indirip doğruladığında biter")}</li>
          <li>{t("{when} tarihine kadar geçerli", { when: when(link.expires) })}</li>
          <li>{t("Karşı tarafta RustSync 0.9.0 ya da yenisi kurulu olmalı; ekibe katılması gerekmez")}</li>
          <li>{t("İndirme bitene kadar bu telefon açık ve internete bağlı olmalı; RustSync'i kapatma")}</li>
          <li>{t("Dosyayı bu arada değiştirirsen bağlantı çalışmaz; yenisini oluşturursun")}</li>
        </ul>
        <button class="act bad" onclick={() => link && revoke(link.id)}>{t("Bağlantıyı iptal et")}</button>
      {/if}
    {:else}
      <b class="sh-t">{t("Gönderdiğin bağlantılar")}</b>
      {#if list.length === 0}
        <p class="muted small">{t("Henüz bağlantı göndermedin. Bir dosyanın ⋯ menüsünde «Bağlantıyla gönder» var.")}</p>
      {:else}
        <div class="list">
          {#each list as l (l.id)}
            <div class="row">
              <div class="info">
                <span class="name">{l.name}</span>
                <span class="muted small">{t(STATE[l.state])} · {bytes(l.size)}{#if live(l)} · {t("{when} tarihine kadar geçerli", { when: when(l.expires) })}{/if}</span>
              </div>
              {#if live(l)}
                <button class="mini" onclick={() => copy(l.ticket)}>{t("Kopyala")}</button>
                <button class="mini bad" onclick={() => revoke(l.id)}>{t("İptal et")}</button>
              {:else}
                <button class="mini" onclick={() => forget(l.id)}>{t("Listeden kaldır")}</button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {/if}
    <button class="act" onclick={onclose}>{link ? t("Tamam") : t("Kapat")}</button>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 40; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; max-height: 88vh; overflow: auto; box-sizing: border-box; display: flex; flex-direction: column; gap: 10px; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); margin-bottom: 4px; }
  .sh-t { font-size: 17px; }
  p { margin: 0; }
  .small { font-size: 13px; line-height: 1.45; }
  .label { font-size: 12.5px; color: var(--muted); }
  .file { display: flex; justify-content: space-between; gap: 12px; padding: 12px; border-radius: 12px; background: var(--ink); border: 1px solid var(--line); font-size: 14.5px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; min-width: 0; }
  .seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .seg button { height: 44px; font-size: 14.5px; }
  .seg button.on { border-color: var(--accent); color: var(--accent-hi); background: var(--accent-soft); }
  .act { min-height: 50px; font-size: 15px; }
  .act.bad, .mini.bad { color: var(--bad); }
  .two { display: grid; grid-template-columns: repeat(auto-fit, minmax(0, 1fr)); gap: 8px; }
  .ticket { display: block; max-height: 110px; overflow: auto; padding: 12px; border-radius: 12px; background: var(--ink); border: 1px dashed rgba(122, 162, 255, 0.35); font-family: ui-monospace, monospace; font-size: 12.5px; line-height: 1.6; word-break: break-all; color: var(--signal); user-select: all; }
  .facts { margin: 0; padding: 0; list-style: none; display: grid; gap: 6px; font-size: 13px; color: var(--muted); }
  .facts li { display: flex; gap: 8px; align-items: flex-start; }
  .facts li::before { content: ""; width: 6px; height: 6px; margin-top: 7px; border-radius: 50%; background: var(--accent); flex: none; }
  .err { color: var(--bad); font-size: 13.5px; }
  .list { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .mini { height: 36px; padding: 0 12px; font-size: 13.5px; }
</style>
