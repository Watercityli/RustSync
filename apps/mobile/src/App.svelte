<script lang="ts">
  import { onMount } from "svelte";
  import { t, i18n } from "../../desktop/src/lib/i18n.svelte";
  import { voice } from "../../desktop/src/lib/voice.svelte";
  import { m, type Tab } from "./lib/state.svelte";
  import Setup from "./lib/Setup.svelte";
  import Files from "./lib/Files.svelte";
  import Chat from "./lib/Chat.svelte";
  import Voice from "./lib/Voice.svelte";
  import Team from "./lib/Team.svelte";
  import Approval from "./lib/Approval.svelte";
  import UpdateSheet from "./lib/UpdateSheet.svelte";
  import { upd } from "./lib/update.svelte";
  import { getVersion } from "@tauri-apps/api/app";
  // Sürüm üst çubukta hep görünsün (Eren istedi); sadece Ekip sekmesinin en altında kalıyordu.
  // Yeni sürüm varsa aynı hap güncelleme düğmesine dönüşüyor.
  let version = $state("");
  getVersion()
    .then((v) => {
      version = v;
      upd.start(v);
    })
    .catch(() => {});

  onMount(() => {
    m.start();
    // Android geri tuşu: önce açık sayfa/önizleme kapanır, sonra Dosyalar sekmesine dönülür. Ana sayfada
    // bir kez basınca uyarı çıkar, iki saniye içinde tekrar basınca uygulama kapanır.
    history.pushState(null, "");
    let rearm: ReturnType<typeof setTimeout> | undefined;
    const onPop = () => {
      const ev = new Event("rustsync-back", { cancelable: true });
      window.dispatchEvent(ev);
      if (ev.defaultPrevented) {
        history.pushState(null, "");
      } else if (m.team && m.tab !== "dosyalar") {
        m.tab = "dosyalar";
        history.pushState(null, "");
      } else {
        // Geçmiş boş kaldı: bir sonraki geri tuşu uygulamayı kapatır.
        m.notify(t("Çıkmak için tekrar geri tuşuna bas"));
        clearTimeout(rearm);
        rearm = setTimeout(() => history.pushState(null, ""), 2000);
      }
    };
    window.addEventListener("popstate", onPop);
    return () => {
      clearTimeout(rearm);
      window.removeEventListener("popstate", onPop);
    };
  });

  // en: İngilizcede sekmeye özel ad ("Ses" sözlükte ses dosyası için "Audio"; sekme için "Voice" doğru)
  const TABS: { id: Tab; label: string; en?: string; icon: string }[] = [
    { id: "dosyalar", label: "Klasörler", en: "Folders", icon: "M3 6h6l2 2h10v11H3z" },
    { id: "sohbet", label: "Sohbet", icon: "M4 5h16v11H9l-5 4z" },
    { id: "ses", label: "Ses", en: "Voice", icon: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3" },
    { id: "ekip", label: "Ekip", icon: "M16 20v-2a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4v2M9.5 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM21 20v-2a4 4 0 0 0-3-3.9M16 3.1a3.5 3.5 0 0 1 0 6.8" },
  ];
</script>

<main class="shell">
  {#if !m.ready}
    <div class="splash"><img src="/logo.png" alt="" width="64" height="64" /></div>
  {:else if !m.team}
    <Setup />
    {#if upd.latest}<button class="ver corner new" onclick={() => (upd.open = true)}>v{version} → v{upd.latest}</button>
    {:else if version}<span class="ver corner" title={t("RustSync sürümü")}>v{version}</span>{/if}
  {:else}
    <header class="bar">
      <img src="/logo.png" alt="" width="24" height="24" />
      <span class="team">{m.team.name}</span>
      {#if voice.joined}<button class="live" onclick={() => (m.tab = "ses")}>{t("Sesli")}</button>{/if}
      {#if upd.latest}
        <button class="ver new" onclick={() => (upd.open = true)}>
          {#if upd.st?.durum === "iniyor" && upd.st.toplam}v{upd.latest} · %{Math.floor((upd.st.alinan / upd.st.toplam) * 100)}
          {:else if upd.st?.durum === "indi"}v{upd.latest} · {t("Kur")}
          {:else}v{version} → v{upd.latest}{/if}
        </button>
      {:else if version}<span class="ver" title={t("RustSync sürümü")}>v{version}</span>{/if}
    </header>
    <div class="page">
      {#if m.tab === "dosyalar"}<Files />
      {:else if m.tab === "sohbet"}<Chat />
      {:else if m.tab === "ses"}<Voice />
      {:else}<Team />{/if}
    </div>
    <nav class="tabs">
      {#each TABS as tab (tab.id)}
        <button class:on={m.tab === tab.id} onclick={() => (m.tab = tab.id)} aria-current={m.tab === tab.id ? "page" : undefined}>
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d={tab.icon} /></svg>
          <span>{i18n.lang === "en" && tab.en ? tab.en : t(tab.label)}</span>
          {#if tab.id === "sohbet" && m.unread}<i class="badge">{m.unread > 99 ? "99+" : m.unread}</i>{/if}
        </button>
      {/each}
    </nav>
  {/if}
  <Approval />
  {#if m.toast}
    <div class="toast" class:bad={m.toast.kind === "error"} role="status">{m.toast.text}</div>
  {/if}
</main>

{#if upd.open && upd.latest}<UpdateSheet />{/if}

<style>
  .shell { height: 100%; display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); }
  .splash { flex: 1; display: grid; place-items: center; }
  .bar { display: flex; align-items: center; gap: 10px; padding: 10px 16px; border-bottom: 1px solid var(--line); }
  .team { flex: 1; font-family: var(--display); font-weight: 600; font-size: 17px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ver { flex: none; height: 24px; padding: 0 9px; display: inline-flex; align-items: center; border-radius: 999px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.03); color: var(--faint); font-size: 11.5px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .ver.new { height: 28px; min-height: 0; padding: 0 11px; gap: 6px; color: #fff; background: var(--accent); border-color: transparent; font-size: 12px; box-shadow: 0 0 0 3px var(--accent-soft); }
  .corner { position: fixed; top: calc(12px + env(safe-area-inset-top)); right: 14px; z-index: 5; }
  .live { height: 30px; padding: 0 12px; border-radius: 999px; font-size: 12.5px; color: var(--ok); border-color: rgba(61, 220, 151, 0.45); }
  .page { flex: 1; min-height: 0; }
  .tabs { display: grid; grid-template-columns: repeat(4, 1fr); border-top: 1px solid var(--line); background: var(--ink-2); padding-bottom: env(safe-area-inset-bottom); }
  .tabs button { position: relative; border: none; background: transparent; border-radius: 0; display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 8px 0 10px; font-size: 11.5px; color: var(--muted); min-height: 58px; -webkit-tap-highlight-color: transparent; }
  .tabs button.on { color: var(--accent-hi); }
  .badge { position: absolute; top: 4px; left: calc(50% + 6px); min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--accent); color: #fff; font-style: normal; font-size: 11px; font-weight: 700; display: grid; place-items: center; }
  .toast { position: fixed; left: 12px; right: 12px; bottom: calc(76px + env(safe-area-inset-bottom)); z-index: 40; padding: 12px 14px; border-radius: 12px; background: var(--ink-3); border: 1px solid var(--line-strong); font-size: 14px; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); }
  .toast.bad { border-color: rgba(248, 113, 113, 0.5); }
</style>
