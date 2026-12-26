<script lang="ts">
  import { app, type ErrorEntry } from "./state.svelte";
  import { t, i18n, hataMetni } from "./i18n.svelte";

  let filter = $state<"all" | ErrorEntry["source"]>("all");
  let open = $state<number | null>(null);
  let copied = $state(false);

  const list = $derived([...app.errors].reverse().filter((e) => filter === "all" || e.source === filter));
  const SOURCE: Record<ErrorEntry["source"], string> = { uygulama: "Uygulama", senkron: "Senkron", arayüz: "Arayüz" };

  function when(at: number) {
    const d = new Date(at);
    const today = new Date().toDateString() === d.toDateString();
    return d.toLocaleString(i18n.locale, today ? { hour: "2-digit", minute: "2-digit", second: "2-digit" } : { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  }

  async function copyAll() {
    const lines = [...app.errors].map(
      (e) => `[${new Date(e.at).toISOString()}] ${e.source}${e.team ? ` (${e.team})` : ""}${e.count && e.count > 1 ? ` ×${e.count}` : ""}: ${e.message}${e.detail ? `\n    ${e.detail.replaceAll("\n", "\n    ")}` : ""}`,
    );
    await navigator.clipboard.writeText(`RustSync v${app.version} — ${t("hata kaydı")}\n${lines.join("\n")}`);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (app.errorsOpen = false)} />

<div class="panel" role="dialog" aria-label={t("Hata izleme")}>
  <header>
    <div>
      <h2>{t("Hata izleme")}</h2>
      <p class="faint">{t("Uygulamada olan hatalar burada birikir. Bir sorun bildirirken tümünü kopyalayıp gönderebilirsin.")}</p>
    </div>
    <button class="x" aria-label={t("Kapat")} onclick={() => (app.errorsOpen = false)}>×</button>
  </header>

  <div class="bar">
    <div class="seg" role="radiogroup" aria-label={t("Kaynak")}>
      {#each [["all", "Hepsi"], ["senkron", "Senkron"], ["uygulama", "Uygulama"], ["arayüz", "Arayüz"]] as [id, label] (id)}
        <button role="radio" aria-checked={filter === id} class:on={filter === id} onclick={() => (filter = id as typeof filter)}>{t(label)}</button>
      {/each}
    </div>
    <span class="grow"></span>
    <button class="small" disabled={!app.errors.length} onclick={copyAll}>{copied ? t("Kopyalandı") : t("Tümünü kopyala")}</button>
    <button class="small ghost" disabled={!app.errors.length} onclick={() => app.clearErrors()}>{t("Temizle")}</button>
  </div>

  {#if !list.length}
    <div class="empty">
      <svg width="28" height="28" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
      <p>{t("Kayıtlı hata yok.")}</p>
    </div>
  {:else}
    <ul>
      {#each list as e (e.id)}
        <li class:openrow={open === e.id}>
          <button class="row" onclick={() => (open = open === e.id ? null : e.id)} aria-expanded={open === e.id}>
            <span class="src s-{e.source === 'arayüz' ? 'ui' : e.source}">{t(SOURCE[e.source])}</span>
            <span class="msg">{hataMetni(e.message)}</span>
            {#if e.count && e.count > 1}<span class="count">×{e.count}</span>{/if}
            <time class="faint">{when(e.at)}</time>
          </button>
          {#if open === e.id}
            <div class="detail">
              <pre>{e.message}{e.detail ? `\n\n${e.detail}` : ""}</pre>
              {#if e.team}<span class="faint">{t("Ekip: {team}", { team: e.team })}</span>{/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .panel { position: fixed; right: 14px; bottom: 40px; z-index: 45; width: min(560px, calc(100vw - 28px)); max-height: min(560px, calc(100vh - 110px)); display: flex; flex-direction: column; border-radius: 16px; background: var(--ink-2); border: 1px solid var(--line-strong); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55); overflow: hidden; }
  header { display: flex; gap: 12px; align-items: flex-start; padding: 16px 16px 10px 18px; }
  header > div { flex: 1; }
  h2 { margin: 0 0 4px; font-family: var(--display); font-size: 17px; }
  header p { margin: 0; font-size: 12.5px; line-height: 1.5; }
  .x { width: 30px; height: 30px; padding: 0; border-radius: 8px; border-color: transparent; background: transparent; color: var(--muted); font-size: 18px; line-height: 1; }
  .x:hover { background: var(--ink-3); color: var(--text); }
  .bar { display: flex; gap: 8px; align-items: center; padding: 0 16px 12px 18px; border-bottom: 1px solid var(--line); }
  .grow { flex: 1; }
  .seg { display: flex; padding: 3px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); }
  .seg button { border: none; background: transparent; padding: 4px 10px; border-radius: 7px; font-size: 12px; color: var(--muted); }
  .seg button.on { background: var(--accent); color: #fff; }
  .small { height: 28px; padding: 0 10px; font-size: 12px; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .ghost:hover:not(:disabled) { color: var(--bad); }
  ul { list-style: none; margin: 0; padding: 6px; overflow: auto; }
  li { border-radius: 10px; }
  li.openrow { background: rgba(255, 255, 255, 0.03); }
  .row { width: 100%; display: flex; gap: 10px; align-items: center; padding: 8px 10px; border: 0; border-radius: 10px; background: transparent; text-align: left; font-size: 13px; }
  .row:hover { background: rgba(255, 255, 255, 0.04); }
  .src { flex: none; font-size: 11px; font-weight: 600; padding: 2px 8px; border-radius: 999px; border: 1px solid var(--line); color: var(--muted); }
  .s-senkron { color: #c7d6ff; border-color: rgba(91, 140, 255, 0.4); background: rgba(91, 140, 255, 0.12); }
  .s-uygulama { color: #fca5a5; border-color: rgba(248, 113, 113, 0.35); background: rgba(248, 113, 113, 0.08); }
  .s-ui { color: #cbc4ff; border-color: rgba(154, 140, 255, 0.35); background: rgba(154, 140, 255, 0.1); }
  .msg { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { flex: none; font-size: 11px; color: var(--bad); font-weight: 600; }
  time { flex: none; font-size: 11.5px; font-variant-numeric: tabular-nums; }
  .detail { padding: 0 12px 12px; display: flex; flex-direction: column; gap: 6px; font-size: 12px; }
  pre { margin: 0; padding: 10px 12px; border-radius: 8px; background: var(--ink); border: 1px solid var(--line); font-size: 12px; line-height: 1.5; white-space: pre-wrap; word-break: break-word; max-height: 220px; overflow: auto; user-select: text; }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 36px 0 40px; color: var(--ok); }
  .empty p { margin: 0; color: var(--muted); font-size: 13px; }
</style>
