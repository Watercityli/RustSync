<script lang="ts">
  import { onMount } from "svelte";

  // Nadiren açılan ekranlar ilk açılışta yüklenmesin; biri açınca gelsin (bellek ve açılış hızı için)
  const loadSohbet = () => import("./routes/Sohbet.svelte");
  const loadAyarlar = () => import("./routes/Ayarlar.svelte");
  const loadWelcome = () => import("./routes/Welcome.svelte");
  const loadScreenViewer = () => import("./lib/ScreenViewer.svelte");
  const loadScreenPicker = () => import("./lib/ScreenPicker.svelte");
  const loadCommandPalette = () => import("./lib/CommandPalette.svelte");
  const loadEtkinlik = () => import("./routes/Etkinlik.svelte");
  const loadErrorLog = () => import("./lib/ErrorLog.svelte");
  const loadSurumGecmisi = () => import("./lib/SurumGecmisi.svelte");
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, ago, bytes, transferProgress, type Folder } from "./lib/api";
  import { app, type View } from "./lib/state.svelte";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";
  import Members from "./lib/Members.svelte";
  import InviteModal from "./lib/InviteModal.svelte";
  import FolderView from "./routes/FolderView.svelte";
  import VoicePanel from "./lib/VoicePanel.svelte";
  import UpdateOverlay from "./lib/UpdateOverlay.svelte";
  import { screenShare } from "./lib/screen.svelte";
  import ControlPrompt from "./lib/ControlPrompt.svelte";
  import { UserAttentionType } from "@tauri-apps/api/window";
  import { canli, ilkRota, canliHazir, canliBoyandi, yerliyeDon, yerelUyeler, yereldeBildir, sesDurumunuYereleBildir } from "./lib/canli";
  import { camera } from "./lib/camera.svelte";
  import type { Tab } from "./lib/state.svelte";
  // Başka bir sayfaya geçince izleme biter (görüntü ana alanı kaplıyor).
  let lastView = "";
  $effect(() => {
    const v = app.view;
    if (lastView && v !== lastView && screenShare.watching) screenShare.watch(null);
    if (lastView && v !== lastView && screenShare.selfView === "full") screenShare.viewSelf("off");
    if (lastView && v !== lastView) screenShare.stage = false;
    lastView = v;
  });
  // Ses kanalındayken kontrol istekleri ve kamera kareleri her zaman gelsin.
  $effect(() => {
    if (voice.joined) screenShare.subscribe().catch(() => {});
  });
  // Uzaktan kontrolde olan biteni kısa notlarla söyleyelim.
  screenShare.onControl = (prev, now) => {
    const nameOf = (id: string | null) => app.team?.members.find((m) => m.id === id)?.name ?? "";
    // İzleyen taraf: isteğimize cevap geldi ya da kontrol geri alındı.
    if (prev.requested && !now.requested && now.controlling === prev.requested) app.notify(t("{name} izin verdi, kontrol sende.", { name: nameOf(now.controlling) }));
    else if (prev.requested && !now.requested && !now.controlling) app.notify(t("{name} kontrol isteğini kabul etmedi.", { name: nameOf(prev.requested) }));
    if (prev.controlling && !now.controlling && !now.requested) app.notify(t("Kontrol sona erdi."));
    // Paylaşan taraf: yeni istek geldi. RustSync arkada kalmış olabilir, görev çubuğunda yanıp sönsün.
    if (now.requests.some((id) => !prev.requests.includes(id))) {
      voice.chime("peer-join");
      win.requestUserAttention(UserAttentionType.Informational).catch(() => {});
    }
  };
  // Biri sohbette benden bahsedince RustSync arkadaysa görev çubuğunda yanıp sönsün.
  app.onMention = () => {
    voice.chime("peer-join");
    win.requestUserAttention(UserAttentionType.Informational).catch(() => {});
  };
  // Paylaşılan pencere kapanınca ya da yakalama bozulunca haber verelim.
  screenShare.onEnded = (why) =>
    app.notify(why === "closed" ? t("Paylaştığın pencere kapandı, yayın bitti.") : why === "failed" ? t("Ekran yakalanamadı, yayın durdu.") : why, why === "closed" ? "info" : "error");
  import { voice } from "./lib/voice.svelte";
  import FolderMenu from "./lib/FolderMenu.svelte";
  import SharedFolders from "./lib/SharedFolders.svelte";
  import { t } from "./lib/i18n.svelte";
  import TeamSwitcher from "./lib/TeamSwitcher.svelte";
  import PauseMenu from "./lib/PauseMenu.svelte";
  import { listen } from "@tauri-apps/api/event";

  let palette = $state(false);
  // Klavye kısayolları (ekipteyken).
  function onKey(e: KeyboardEvent) {
    if (!app.team) return;
    const mod = e.ctrlKey || e.metaKey;
    if (!mod) return;
    const k = e.key.toLowerCase();
    const digit = /^Digit([1-9])$/.exec(e.code);
    if (e.shiftKey && digit) {
      e.preventDefault();
      const p = app.profiles[+digit[1] - 1];
      if (p) app.switchTeam(p.id);
      return;
    }
    if (k === "k") {
      e.preventDefault();
      palette = !palette;
    } else if (k === "enter" && app.selected) {
      e.preventDefault();
      api.syncNow(app.selected);
      app.notify(t("Senkron başlatıldı."), "info", undefined, "kisayol-sync");
    } else if (k === ",") {
      e.preventDefault();
      app.openSettings("genel");
    } else if (["1", "2", "3", "4"].includes(e.key) && !e.shiftKey) {
      e.preventDefault();
      app.open((["klasor", "sohbet", "etkinlik", "ayarlar"] as const)[+e.key - 1]);
    } else if (e.shiftKey && k === "m" && voice.joined) {
      e.preventDefault();
      voice.toggleMute();
    }
  }
  const activeTransfer = $derived.by(() => {
    for (const f of app.settings?.folders ?? []) {
      if (app.states[f.id]?.type === "Syncing") {
        const tr = app.transfers[f.id];
        const pr = transferProgress(tr);
        if (pr !== null) return t("{name}: aktarılıyor %{p}", { name: f.name, p: Math.floor(pr * 100) });
        if (tr?.received) return t("{name}: alınıyor {size}", { name: f.name, size: bytes(tr.received) });
        return t("{name}: aktarılıyor", { name: f.name });
      }
    }
    return null;
  });
  import { getCurrentWebview } from "@tauri-apps/api/webview";

  let menu = $state<{ folder: Folder; x: number; y: number } | null>(null);
  let dropping = $state(false);
  // Kısa durum satırı (kenar çubuğunda klasör adının altında).
  function statusLine(id: string): string {
    const s = app.states[id];
    const tr = app.transfers[id];
    const skipped = app.skipped[id]?.length ?? 0;
    switch (s?.type) {
      case "Syncing":
        if (tr?.to_send && tr.sent < tr.to_send && !tr.to_receive) return t("Gönderiliyor {p}%", { p: Math.floor((tr.sent / tr.to_send) * 100) });
        if (tr?.to_receive && tr.received < tr.to_receive && !tr.to_send) return t("Alınıyor {p}%", { p: Math.floor((tr.received / tr.to_receive) * 100) });
        if (transferProgress(tr) !== null) return t("Aktarılıyor {p}%", { p: Math.floor(transferProgress(tr)! * 100) });
        if (tr?.received) return t("Alınıyor {size}", { size: bytes(tr.received) });
        return t("Aktarılıyor…");
      case "Waiting": return t("{n} sn sonra gönderilecek", { n: app.secsLeft(id) ?? s.remaining_secs });
      case "Synced": return skipped ? t("{n} dosya bekliyor", { n: skipped }) : t("Senkron, {ago}", { ago: ago(s.at) });
      case "Conflict": return t("{n} çakışma", { n: s.conflicts.length });
      case "PeerConflict": return t("Üye çakışma çözüyor");
      case "PeerOffline": return t("Çevrim içi üye yok");
      case "Manual": return s.pending ? t("Elle, gönderilmedi") : t("Elle senkron");
      case "Paused": return s.pending ? t("Duraklatıldı, gönderilmedi") : t("Duraklatıldı");
      case "Pending": return t("{n} dosya kilitli", { n: s.paths.length });
      case "DiskFull": return t("Diskte yer yok");
      case "Error": return t("Hata");
      case "Idle": return t("Hazır");
      default: return "";
    }
  }
  function openMenu(e: MouseEvent, f: Folder) {
    e.preventDefault();
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { folder: f, x: e.type === "contextmenu" ? e.clientX : r.right - 8, y: e.type === "contextmenu" ? e.clientY : r.bottom + 4 };
  }
  async function shareAt(path: string) {
    try {
      const id = await api.addFolder(path, true);
      await app.reload();
      app.selected = id;
      app.view = "klasor";
      app.tab = "genel";
      app.notify(t('"{name}" ekiple paylaşıldı.', { name: path.split(/[\\/]/).pop() ?? path }), "ok");
    } catch (e) {
      const msg = String(e);
      app.notify(msg.includes("klasör değil") || msg.includes("Not a directory") ? t("Sadece klasör sürükleyebilirsin.") : msg, "error");
    }
  }
  onMount(() => {
    let un: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (!app.team) return;
        if (e.payload.type === "over" || e.payload.type === "enter") dropping = true;
        else if (e.payload.type === "leave") dropping = false;
        else if (e.payload.type === "drop") {
          dropping = false;
          if (app.view === "sohbet") app.chatDrops = [...app.chatDrops, ...e.payload.paths];
          else for (const p of e.payload.paths) shareAt(p);
        }
      })
      .then((f) => (un = f))
      .catch(() => {});
    // Dar pencerede üye paneli kendiliğinden kapanır.
    // Canlı pencere gizli kuruluyor, boyu sonradan yerelinkine getiriliyor; o ilk boy değişimi
    // "genişledi" sayılıp paneli açıyordu. Canlıda eşiği pencere gösterilince başlatıyoruz.
    let wide: boolean | null = canli ? null : window.innerWidth >= 1100;
    const onResize = () => {
      const w = window.innerWidth >= 1100;
      if (wide !== null && w !== wide && (!canli || rotaHazir)) app.membersOpen = w;
      if (!canli || rotaHazir) wide = w;
    };
    window.addEventListener("resize", onResize);
    return () => {
      un?.();
      window.removeEventListener("resize", onResize);
    };
  });

  const win = getCurrentWindow();
  // Pencere büyütülmüşse "geri al" simgesi gösterilir.
  let maximized = $state(false);
  onMount(() => {
    let un: (() => void) | undefined;
    const sync = () => win.isMaximized().then((m) => (maximized = !!m)).catch(() => {});
    sync();
    win.onResized(sync).then((f) => (un = f)).catch(() => {});
    return () => un?.();
  });
  function versionClick() {
    const u = app.update;
    if (u.kind === "available") app.installUpdate();
    else if (u.kind !== "downloading" && u.kind !== "installing" && u.kind !== "checking") app.checkUpdate(false);
  }
  const versionTitle = $derived.by(() => {
    const u = app.update;
    switch (u.kind) {
      case "available": return t("RustSync {v} hazır. Tıkla: indir ve kur", { v: u.version });
      case "downloading": return t("Güncelleme indiriliyor… %{p}", { p: u.percent });
      case "installing": return t("Kuruluyor, uygulama yeniden başlayacak…");
      case "checking": return t("Güncelleme denetleniyor…");
      case "none": return t("En güncel sürümü kullanıyorsun. Tıkla: yeniden denetle");
      case "error": return t("Güncelleme denetlenemedi: {message}", { message: u.message });
      default: return t("Güncellemeleri denetle");
    }
  });
  let ready = $state(false);
  // Dosya Gezgini'nde sağ tık → "RustSync: Sürüm geçmişi" ile gelen tam yol.
  async function openFromExplorer(full: string) {
    try {
      const hit = await api.locatePath(full);
      if (hit) app.fileHistory = hit;
      else app.notify(t("Bu dosya RustSync'te paylaşılan bir klasörde değil."), "error");
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  onMount(() => {
    let un: (() => void) | undefined;
    // Hazır değilken gelirse Rust tarafında bekler, aşağıda init bitince alınır.
    listen<string>("gecmis-ac", async () => {
      if (!ready) return;
      const p = await api.takePendingHistory().catch(() => null);
      if (p) openFromExplorer(p);
    }).then((f) => (un = f)).catch(() => {});
    return () => un?.();
  });
  onMount(async () => {
    await app.init();
    ready = true;
    // Uygulama Gezgin'den açıldıysa o dosyanın geçmişini göster.
    const pending = await api.takePendingHistory().catch(() => null);
    if (pending) openFromExplorer(pending);
    if (canli) {
      const u = await yerelUyeler();
      if (u !== null) app.membersOpen = u;
      await git(ilkRota);
      sonAnahtar = anahtar();
      rotaHazir = true;
      canliHazir();
    }
  });

  // ---- Canlı pencere ----
  // Windows ve Linux'ta ana pencere yerel. Yerelin çizemediği bir ekrana (sohbet, dosyalar, ayarlar…)
  // geçince bu WebView ana pencerenin tam yerine, aynı boyda açılıyor ve yerel gizleniyor; yani kullanıcı
  // tek pencere görüyor. Klasörün Genel sekmesine dönünce de tersine: yerel geri geliyor, bu kapanıyor.
  let rotaHazir = false;
  let sonAnahtar = "";
  onMount(() => {
    if (!canli) return;
    let un: (() => void) | undefined;
    listen<string>("canli-git", async (e) => {
      rotaHazir = false;
      const u = await yerelUyeler();
      if (u !== null) app.membersOpen = u;
      await git(e.payload);
      sonAnahtar = anahtar();
      rotaHazir = true;
      // Pencere gizli bekliyorduysa yeni ekran çizilince öne gelsin (eski ekran bir an görünmesin).
      setTimeout(canliHazir, 16);
    }).then((f) => (un = f)).catch(() => {});
    // Pencere öne geldi: iki kare çizilince Rust'a haber ver, yereli o zaman gizlesin (arada boş ekran olmasın).
    let un5: (() => void) | undefined;
    listen<number>("canli-gosterildi", (e) => {
      requestAnimationFrame(() => requestAnimationFrame(() => canliBoyandi(e.payload)));
    }).then((f) => (un5 = f)).catch(() => {});
    // Yerel öndeyken Ctrl+Shift+M: ses burada çalışıyor, mikrofonu burada çevirip yerelde haber ver.
    let un2: (() => void) | undefined;
    listen("ses-sustur", () => {
      if (!voice.joined) return;
      voice.toggleMute();
      yereldeBildir(t(voice.muted ? "Mikrofon kapatıldı." : "Mikrofon açıldı."), "ses-sustur");
    }).then((f) => (un2 = f)).catch(() => {});
    // yereldeki kulaklık ve "ayrıl" düğmeleri
    let un3: (() => void) | undefined;
    let un4: (() => void) | undefined;
    listen("ses-sagir", () => {
      if (voice.joined) voice.toggleDeafen();
    }).then((f) => (un3 = f)).catch(() => {});
    listen("ses-ayril", async () => {
      if (!voice.joined) return;
      screenShare.pickerOpen = false;
      await camera.reset();
      await screenShare.reset();
      await voice.leave();
      await app.reload();
    }).then((f) => (un4 = f)).catch(() => {});
    return () => { un?.(); un2?.(); un3?.(); un4?.(); un5?.(); };
  });
  // mikrofon/kulaklık hâlini yerele bildir, oradaki ses düğmeleri doğru görünsün
  $effect(() => {
    if (!canli) return;
    sesDurumunuYereleBildir(voice.muted, voice.deafened);
  });
  const anahtar = () => `${app.view}|${app.tab}|${app.selected ?? ""}`;
  // Kullanıcı burada Genel sekmesine (Pano) geçti: o ekran yerelde var, oraya dön.
  $effect(() => {
    const k = `${app.view}|${app.tab}|${app.selected ?? ""}`;
    if (!canli || !ready || !app.team) return;
    if (!rotaHazir) { sonAnahtar = k; return; }
    if (k === sonAnahtar) return;
    sonAnahtar = k;
    if (app.view === "klasor" && app.tab === "genel" && !screenShare.watching && screenShare.selfView !== "full" && !screenShare.stage) yerliyeDon(app.selected, app.membersOpen);
  });
  // Yerelden açılan bir katman (komut paleti, davet, hata kaydı, sürüm geçmişi) Genel'in üstünde
  // kapandıysa yerel ekrana dön; kullanıcı yerelde başlamıştı.
  let paletAcikti = false;
  $effect(() => {
    const acik = palette || app.inviteOpen || app.errorsOpen || !!app.fileHistory;
    if (paletAcikti && !acik && canli && ready && app.team && app.view === "klasor" && app.tab === "genel" && !screenShare.watching && screenShare.selfView !== "full" && !screenShare.stage) yerliyeDon(app.selected, app.membersOpen);
    paletAcikti = acik;
  });
  // Canlı pencerede ekip kurulunca ya da katılınca yerel pencere ekibi gösteriyor; oraya dön.
  let ekipVardi: boolean | null = null;
  $effect(() => {
    const var_ = !!app.team;
    if (canli && ready && ekipVardi === false && var_) setTimeout(() => yerliyeDon(null, app.membersOpen), 1200);
    if (ready) ekipVardi = var_;
  });
  const SEKMELER: Tab[] = ["genel", "dosyalar", "gecmis", "cakisma", "secici", "haric", "silinenler"];
  async function git(rota: string) {
    if (!ready) return; // init bitince onMount'taki çağrı ilk rotayı açar
    const [bas, a, b] = rota.split("/");
    // Başka ekrana geçerken açık kalan katmanları kapat.
    palette = false;
    switch (bas) {
      case "klasor":
        if (a) app.selected = a;
        app.open("klasor");
        app.tab = SEKMELER.includes(b as Tab) ? (b as Tab) : "genel";
        break;
      case "ayarlar":
        if (a === "klasor" && b) app.openSettings("klasor", b);
        else app.open("ayarlar");
        break;
      case "sohbet":
      case "etkinlik":
        app.open(bas);
        break;
      case "ses":
        if (app.view === "ayarlar") app.open("sohbet");
        app.sesIstek = true;
        break;
      case "davet":
        app.inviteOpen = true;
        if (app.invite.kind !== "open") app.newInvite();
        break;
      case "ekip-ekle":
        await app.addTeam();
        break;
      case "hatalar":
        app.openErrors();
        break;
      case "palet":
        palette = true;
        break;
      case "surum": {
        const p = await api.takePendingHistory().catch(() => null);
        if (p) openFromExplorer(p);
        break;
      }
      // "hosgeldin/*": ekip yoksa karşılama zaten açılıyor.
    }
  }

  const conflictCount = (id: string) => {
    const s = app.states[id];
    return s?.type === "Conflict" ? s.conflicts.length : 0;
  };
  function dot(id: string) {
    const s = app.states[id];
    switch (s?.type) {
      case "Synced": case "Idle": return "ok";
      case "Waiting": case "Syncing": case "Pending": return "busy";
      case "Conflict": case "PeerConflict": case "Error": case "DiskFull": return "bad";
      case "Manual": case "Paused": return s.pending ? "busy" : "manual";
      default: return "off";
    }
  }
  const joinableCount = $derived((app.team?.folders.filter((f) => !f.joined).length ?? 0) + app.offers.length);
  const nav: { id: View; label: string; icon: string }[] = [
    { id: "klasor", label: "Klasörler", icon: "folder" },
    { id: "sohbet", label: "Sohbet", icon: "chat" },
    { id: "etkinlik", label: "Etkinlik", icon: "activity" },
    { id: "ayarlar", label: "Ayarlar", icon: "ayarlar" },
  ];

  async function share() {
    const path = await open({ directory: true, title: t("Ekiple paylaşılacak klasörü seç") });
    if (typeof path !== "string") return;
    await shareAt(path);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="shell" class:solo={!ready || !app.team} class:canli>
  {#if ready && app.team}
    <aside class="sidebar">
      <TeamSwitcher />

      <button class="search" onclick={() => (palette = true)}>
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.6" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="m10.5 10.5 3.5 3.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
        <span>{t("Git ya da komut ara")}</span>
        <kbd>Ctrl K</kbd>
      </button>

      <nav class="nav" aria-label={t("Bölümler")}>
        {#each nav as n}
          <button class="nav-row" class:active={app.view === n.id} onclick={() => app.open(n.id)} aria-current={app.view === n.id ? "page" : undefined}>
            <Icon name={n.icon} size={18} />
            <span>{t(n.label)}</span>
            {#if n.id === "sohbet" && app.unread > 0}<span class="badge num" title={app.mentions ? t("Senden bahseden mesaj var") : undefined}>{app.mentions ? "@ " : ""}{app.unread}</span>{/if}
          </button>
        {/each}
      </nav>

      <div class="side-head">
        <h3>{t("Klasörler")}</h3>
        <button class="icon-btn" title={t("Klasör paylaş")} aria-label={t("Klasör paylaş")} onclick={share}>
          <svg width="14" height="14" viewBox="0 0 14 14"><path d="M7 2v10M2 7h10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
        </button>
      </div>
      <div class="list">
        {#each app.settings?.folders ?? [] as f (f.id)}
          <div class="chan-row" class:active={app.view === "klasor" && app.selected === f.id}>
            <button class="chan" onclick={() => { if (canli && app.view !== "klasor") app.tab = "genel"; app.selected = f.id; app.view = "klasor"; }} oncontextmenu={(e) => openMenu(e, f)} title={f.path}>
              <span class="sdot {dot(f.id)}"></span>
              <span class="chan-text">
                <span class="chan-name">{f.name}</span>
                <span class="chan-sub">{statusLine(f.id)}</span>
                {#if app.states[f.id]?.type === "Syncing" && transferProgress(app.transfers[f.id]) !== null}
                  <span class="chan-bar" aria-hidden="true"><i style="width: {transferProgress(app.transfers[f.id])! * 100}%"></i></span>
                {/if}
              </span>
              {#if conflictCount(f.id)}<span class="badge num">{conflictCount(f.id)}</span>
              {:else if app.skipped[f.id]?.length}<span class="warnb num" title={t("Okunamayan dosya var")}>!</span>{/if}
            </button>
            <button class="more" title={t("Klasör işlemleri")} aria-label={t("{name} işlemleri", { name: f.name })} onclick={(e) => openMenu(e, f)}>
              <svg width="14" height="14" viewBox="0 0 16 16"><circle cx="3.5" cy="8" r="1.3" fill="currentColor" /><circle cx="8" cy="8" r="1.3" fill="currentColor" /><circle cx="12.5" cy="8" r="1.3" fill="currentColor" /></svg>
            </button>
          </div>
        {/each}
        {#if (app.settings?.folders.length ?? 0) === 0}
          <button class="addrow" onclick={share}>
            <svg width="14" height="14" viewBox="0 0 14 14"><path d="M7 2v10M2 7h10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
            {t("Klasör paylaş")}
          </button>
        {/if}
      </div>
      {#if joinableCount && (app.settings?.folders.length ?? 0) > 0}
        <div class="side-head sub"><h3>{t("Ekipte paylaşılan")}</h3></div>
        <SharedFolders />
      {/if}
      <div class="grow"></div>
      <VoicePanel />
    </aside>
  {/if}

  <div class="col">
    <header class="titlebar" data-tauri-drag-region>
      {#if !ready || !app.team}
        <span class="brand" data-tauri-drag-region><Logo size={18} /> RustSync</span>
      {:else}
        <span data-tauri-drag-region></span>
      {/if}
      <div class="controls">
        {#if app.team && app.view !== "ayarlar"}
          <button class="tb-toggle" class:on={app.membersOpen} onclick={() => (app.membersOpen = !app.membersOpen)} title={app.membersOpen ? t("Üye panelini gizle") : t("Üye panelini göster")} aria-pressed={app.membersOpen} aria-label={t("Üyeler")}>
            <svg width="16" height="16" viewBox="0 0 16 16"><circle cx="6" cy="5.5" r="2.4" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M1.8 13c.6-2.4 2.3-3.6 4.2-3.6s3.6 1.2 4.2 3.6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /><path d="M10.5 3.4a2.3 2.3 0 0 1 0 4.3M12 9.6c1.2.4 2 1.5 2.3 3.2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
          </button>
        {/if}
        {#if canli && app.version}
          <!-- Canlı pencerede güncellemeyi yerel pencere yönetiyor; burada sadece sürüm hep görünsün. -->
          <span class="ver" title={t("RustSync sürümü")}><span class="ver-dot" aria-hidden="true"></span><span class="num">v{app.version}</span></span>
        {:else if app.version}
          <button
            class="ver {app.update.kind}"
            onclick={versionClick}
            title={versionTitle}
            aria-label={versionTitle}
            aria-busy={app.update.kind === "checking" || app.update.kind === "downloading" || app.update.kind === "installing"}
            style={app.update.kind === "downloading" ? `--p:${app.update.percent}%` : undefined}
          >
            {#if app.update.kind === "available"}
              <span class="ver-pulse" aria-hidden="true"></span>
              <span class="num">v{app.version} → {t("v{v} hazır", { v: app.update.version })}</span>
              <span class="ver-sep" aria-hidden="true"></span>
              <span class="ver-cta">
                <svg width="11" height="11" viewBox="0 0 12 12" aria-hidden="true"><path d="M6 1.8v6.4M3.2 5.6 6 8.4l2.8-2.8M2.2 10.4h7.6" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
                {t("Güncelle")}
              </span>
            {:else if app.update.kind === "downloading"}
              <span class="ver-fill" aria-hidden="true"></span>
              <span class="num">v{app.version} · {t("İndiriliyor %{p}", { p: app.update.percent })}</span>
            {:else if app.update.kind === "installing"}
              <span class="ver-spin" aria-hidden="true"></span>
              <span>v{app.version} · {t("Kuruluyor…")}</span>
            {:else if app.update.kind === "checking"}
              <span class="ver-spin" aria-hidden="true"></span>
              <span class="num">v{app.version}</span>
            {:else}
              <span class="ver-dot" aria-hidden="true"></span>
              <span class="num">v{app.version}</span>
            {/if}
          </button>
        {/if}
        <div class="wc" role="group" aria-label={t("Pencere")}>
          <button class="wc-btn min" aria-label={t("Küçült")} title={t("Küçült")} onclick={() => win.minimize()}>
            <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M3.5 7h7" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
          </button>
          <button class="wc-btn max" aria-label={maximized ? t("Geri al") : t("Büyüt")} title={maximized ? t("Geri al") : t("Büyüt")} onclick={() => win.toggleMaximize()}>
            {#if maximized}
              <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M8.6 3.4h1.4a.6.6 0 0 1 .6.6v1.4M5.4 10.6H4a.6.6 0 0 1-.6-.6V8.6M10.6 3.4 7.9 6.1M3.4 10.6l2.7-2.7" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
            {:else}
              <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M7.8 3.2h3v3M6.2 10.8h-3v-3M10.8 3.2 8 6M3.2 10.8 6 8" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
            {/if}
          </button>
          <button class="wc-btn close" aria-label={t("Kapat")} title={t("Kapat")} onclick={() => win.close()}>
            <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="m4.2 4.2 5.6 5.6M9.8 4.2l-5.6 5.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
          </button>
        </div>
      </div>
    </header>

    {#if !ready}
      <div class="center muted">{t("Yükleniyor…")}</div>
    {:else if !app.team}
      {#await loadWelcome() then { default: Welcome }}<Welcome />{/await}
    {:else}
      <div class="body">
        <main class:watching={!!screenShare.watching || screenShare.selfView === "full" || screenShare.stage}>
          {#if screenShare.watching || screenShare.selfView === "full" || screenShare.stage}{#await loadScreenViewer() then { default: ScreenViewer }}<ScreenViewer />{/await}
          {:else if app.view === "klasor"}<FolderView onshare={share} />
          {:else if app.view === "sohbet"}{#await loadSohbet() then { default: Sohbet }}<Sohbet />{/await}
          {:else if app.view === "etkinlik"}{#await loadEtkinlik() then { default: Etkinlik }}<Etkinlik />{/await}
          {:else}{#await loadAyarlar() then { default: Ayarlar }}<Ayarlar />{/await}{/if}
        </main>
        {#if app.view !== "ayarlar" && app.membersOpen}<Members />{/if}
      </div>
      <footer class="statusbar">
        {#if activeTransfer}<span class="sb-item busy">{activeTransfer}</span>{/if}
        <span class="sb-grow"></span>
        {#if voice.joined}<span class="sb-item voice">{voice.muted ? t("Ses kanalında, mikrofon kapalı") : t("Ses kanalında")}</span>{/if}
        <PauseMenu />
        <button
          class="sb-item sb-btn errs"
          class:has={app.unseenErrors > 0}
          aria-expanded={app.errorsOpen}
          title={t("Hata izleme")}
          aria-label={t("Hata izleme")}
          onclick={(e) => { e.stopPropagation(); if (app.errorsOpen) app.errorsOpen = false; else app.openErrors(); }}
        >
          <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.8 14.6 13.5H1.4z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /><path d="M8 6v3.4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /><circle cx="8" cy="11.4" r=".85" fill="currentColor" /></svg>
          {#if app.unseenErrors > 0}{t("{n} yeni hata", { n: app.unseenErrors })}{/if}
        </button>
      </footer>
    {/if}
  </div>

  {#if app.inviteOpen}<InviteModal />{/if}
  {#if screenShare.pickerOpen}{#await loadScreenPicker() then { default: ScreenPicker }}<ScreenPicker />{/await}{/if}
  <ControlPrompt />
  {#if app.fileHistory}{#await loadSurumGecmisi() then { default: SurumGecmisi }}<SurumGecmisi />{/await}{/if}
  {#if app.switching !== null}
    <div class="switching" role="status" aria-live="polite">
      <div class="sw-bar"></div>
      <div class="sw-card">
        <span class="sw-spin" aria-hidden="true"></span>
        {app.switching ? t("{team} ekibine geçiliyor…", { team: app.switching }) : t("Ekip değiştiriliyor…")}
      </div>
    </div>
  {/if}
  {#if app.errorsOpen}{#await loadErrorLog() then { default: ErrorLog }}<ErrorLog />{/await}{/if}
  {#if palette}{#await loadCommandPalette() then { default: CommandPalette }}<CommandPalette onclose={() => (palette = false)} onshare={share} />{/await}{/if}
  {#if menu}{@const m = menu}<FolderMenu folder={m.folder} x={m.x} y={m.y} onclose={() => (menu = null)} />{/if}
  {#if dropping}
    <div class="drop" aria-hidden="true">
      <div class="drop-card">
        <svg width="34" height="34" viewBox="0 0 16 16"><path d="M1.5 4.5v8h13v-6.5H8L6.5 4.5z" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linejoin="round" /><path d="M8 7.5v4M6 9.5h4" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" /></svg>
        {#if app.view === "sohbet"}
          <strong>{t("Bırak, mesajına ekleyelim")}</strong>
          <span class="muted">{t("Göndermeden önce açıklama yazabilirsin. Klasörler .zip olarak gider; en fazla 100 MB.")}</span>
        {:else}
          <strong>{t("Bırak, ekiple paylaşalım")}</strong>
          <span class="muted">{t("Klasör {team} üyeleriyle senkron olur.", { team: app.team?.name ?? "" })}</span>
        {/if}
      </div>
    </div>
  {/if}

  {#if app.update.kind === "downloading" || app.update.kind === "installing"}<UpdateOverlay />{/if}

  <div class="notices" aria-live="polite">
    {#each app.notices as n (n.id)}
      <div class="notice {n.tone}">
        <span>{n.text}</span>
        {#if n.action}
          <button class="small" onclick={() => { n.action!.run(); app.dismiss(n.id); }}>{n.action.label}</button>
        {/if}
        <button class="x" aria-label={t("Kapat")} onclick={() => app.dismiss(n.id)}>×</button>
      </div>
    {/each}
  </div>
</div>

<style>
  .shell { height: 100%; display: flex; }
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .titlebar { height: 38px; flex: none; display: flex; align-items: center; justify-content: space-between; padding-left: 14px; user-select: none; }
  .solo .titlebar { border-bottom: 1px solid var(--line); }
  .brand { font-family: var(--display); font-weight: 620; display: flex; align-items: center; gap: 8px; font-size: 13.5px; }
  .controls { display: flex; align-items: center; gap: 8px; height: 100%; }
  /* Sürüm hapı */
  .ver { position: relative; overflow: hidden; display: inline-flex; align-items: center; gap: 7px; height: 24px; padding: 0 10px; border-radius: 999px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.025); color: var(--faint); font-size: 11.5px; font-weight: 550; letter-spacing: 0.01em; white-space: nowrap; transition: color 160ms, border-color 160ms, background 160ms, box-shadow 160ms; }
  .ver:hover:not(:disabled) { color: var(--text); border-color: var(--line-strong); background: rgba(255, 255, 255, 0.05); }
  .ver > span { position: relative; }
  .ver-dot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; opacity: 0.55; }
  .ver.none .ver-dot { background: var(--ok); opacity: 1; }
  .ver.error .ver-dot { background: var(--bad); opacity: 1; }
  .ver-ok { color: var(--ok); }
  .ver.checking { color: var(--muted); cursor: progress; }
  .ver-spin { width: 10px; height: 10px; border-radius: 50%; border: 1.5px solid rgba(169, 193, 255, 0.25); border-top-color: var(--signal); animation: ver-spin 0.8s linear infinite; }
  @keyframes ver-spin { to { transform: rotate(360deg); } }
  .ver.available { color: #e8efff; border-color: rgba(91, 140, 255, 0.55); background: linear-gradient(180deg, rgba(91, 140, 255, 0.3), rgba(91, 140, 255, 0.16)); box-shadow: 0 0 0 3px rgba(91, 140, 255, 0.1), 0 6px 18px -8px rgba(91, 140, 255, 0.8); padding: 0 4px 0 10px; }
  .ver.available:hover:not(:disabled) { color: #fff; border-color: var(--accent-hi); background: linear-gradient(180deg, rgba(91, 140, 255, 0.42), rgba(91, 140, 255, 0.24)); }
  .ver-pulse { width: 7px; height: 7px; border-radius: 50%; background: var(--signal); box-shadow: 0 0 0 0 rgba(169, 193, 255, 0.6); animation: ver-pulse 2s ease-out 4; }
  @keyframes ver-pulse { 0% { box-shadow: 0 0 0 0 rgba(169, 193, 255, 0.55); } 70%, 100% { box-shadow: 0 0 0 6px rgba(169, 193, 255, 0); } }
  .ver-sep { width: 1px; height: 12px; background: rgba(169, 193, 255, 0.3); }
  .ver-cta { display: inline-flex; align-items: center; gap: 5px; height: 18px; padding: 0 8px; border-radius: 999px; background: var(--accent); color: #fff; font-weight: 650; }
  .ver.available:hover .ver-cta { background: var(--accent-hi); }
  .ver.downloading, .ver.installing { color: var(--signal); border-color: rgba(91, 140, 255, 0.4); background: rgba(91, 140, 255, 0.08); cursor: progress; }
  .ver-fill { position: absolute !important; inset: 0 auto 0 0; width: var(--p, 0%); background: linear-gradient(90deg, rgba(91, 140, 255, 0.18), rgba(91, 140, 255, 0.38)); transition: width 300ms ease; }
  /* Pencere düğmeleri */
  /* Pencere düğmeleri: sürüm rozetiyle aynı dilde küçük bir kapsül. */
  .wc { display: flex; align-items: center; gap: 2px; height: 28px; margin: 0 8px 0 4px; padding: 2px; border-radius: 999px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.025); }
  .wc-btn { width: 30px; height: 22px; padding: 0; border: 0; border-radius: 999px; background: transparent; display: grid; place-items: center; color: var(--muted); transition: background 150ms, color 150ms, box-shadow 150ms; }
  .wc-btn svg { transition: transform 180ms cubic-bezier(0.3, 1.4, 0.5, 1); }
  .wc-btn:hover:not(:disabled) { background: rgba(255, 255, 255, 0.08); color: var(--text); }
  .wc-btn.min:hover svg { transform: translateY(2px); }
  .wc-btn.max:hover svg { transform: scale(1.12); }
  .wc-btn:active:not(:disabled) svg { transform: scale(0.85); }
  .wc-btn.close:hover:not(:disabled) { background: #e5484d; color: #fff; box-shadow: 0 4px 12px -4px rgba(229, 72, 77, 0.8); }
  .wc-btn.close:active:not(:disabled) { background: #c93a3f; }
  .wc-btn.close:hover svg { transform: rotate(90deg); }
  .wc-btn:focus-visible { outline-offset: 1px; }
  @media (prefers-reduced-motion: reduce) { .wc-btn svg { transition: none; } }
  .switching { position: fixed; inset: 0; z-index: 70; background: rgba(5, 7, 12, 0.7); display: grid; place-items: center; }
  .sw-bar { position: absolute; top: 0; left: 0; height: 2px; width: 40%; background: linear-gradient(90deg, transparent, var(--accent-hi), transparent); animation: sw-bar 1.1s ease-in-out infinite; }
  @keyframes sw-bar { from { transform: translateX(-100%); } to { transform: translateX(260%); } }
  .sw-card { display: flex; align-items: center; gap: 12px; padding: 14px 20px; border-radius: 14px; background: var(--ink-3); border: 1px solid var(--line-strong); box-shadow: 0 20px 50px rgba(0, 0, 0, 0.5); font-weight: 600; }
  .sw-spin { width: 16px; height: 16px; border-radius: 50%; border: 2px solid rgba(169, 193, 255, 0.25); border-top-color: var(--accent-hi); animation: ver-spin 0.8s linear infinite; }
  @media (prefers-reduced-motion: reduce) { .sw-bar, .sw-spin { animation: none; } }
  .center { flex: 1; display: grid; place-items: center; }
  .body { flex: 1; display: flex; min-height: 0; }
  .sidebar { width: 272px; flex: none; background: var(--side); border-right: 1px solid var(--line); padding: 0 12px 12px; display: flex; flex-direction: column; gap: 6px; overflow: auto; }
  .search { display: flex; align-items: center; gap: 9px; margin: 2px 0 10px; padding: 7px 10px; border-radius: 8px; color: var(--faint); background: rgba(255, 255, 255, 0.03); border: 1px solid var(--line); text-align: left; font-size: 13px; }
  .search:hover { color: var(--muted); border-color: var(--line-strong); }
  .search span { flex: 1; }
  kbd { font: inherit; font-size: 10.5px; color: var(--muted); border: 1px solid var(--line-strong); border-radius: 5px; padding: 0 5px; }
  .errs { display: inline-flex; align-items: center; gap: 6px; }
  .errs.has { color: #fff; background: var(--bad); border-color: var(--bad); font-weight: 600; }
  .errs.has:hover { background: #ef5b5b; }
  .statusbar { height: 28px; flex: none; display: flex; align-items: center; gap: 16px; padding: 0 14px; border-top: 1px solid var(--line); font-size: 12px; color: var(--muted); background: rgba(0, 0, 0, 0.15); }
  .sb-item { display: inline-flex; align-items: center; gap: 7px; white-space: nowrap; }
  .sb-item.busy { color: var(--signal); }
  .sb-item.voice { color: var(--ok); }
  .sb-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--faint); }
  .sb-dot.on { background: var(--ok); }
  .sb-grow { flex: 1; }
  .sb-btn { border: 1px solid var(--line-strong); background: transparent; padding: 0 6px; border-radius: 5px; font-size: 11px; color: var(--muted); }
  .nav { display: flex; flex-direction: column; gap: 1px; margin-bottom: 14px; }
  .nav-row { position: relative; display: flex; align-items: center; gap: 11px; padding: 8px 10px; border: 0; background: transparent; color: var(--muted); border-radius: 8px; text-align: left; }
  .nav-row:hover { color: var(--text); background: rgba(255, 255, 255, 0.05) !important; }
  .nav-row.active { color: var(--text); background: rgba(255, 255, 255, 0.06); }
  .nav-row.active::before { content: ""; position: absolute; left: -12px; top: 8px; bottom: 8px; width: 2px; border-radius: 0 2px 2px 0; background: var(--accent); }
  .nav-row.active :global(svg) { color: var(--accent); }
  .nav-row span:not(.badge) { flex: 1; }
  .side-head { display: flex; align-items: center; justify-content: space-between; padding: 0 0 0 6px; }
  .side-head h3 { font-family: inherit; font-size: 12.5px; color: var(--faint); font-weight: 600; letter-spacing: 0.01em; }
  .side-head.sub { margin-top: 14px; }
  .icon-btn { width: 26px; height: 26px; padding: 0; display: grid; place-items: center; border-radius: 7px; color: var(--muted); }
  /* "Klasörler" başlığındaki artı da yereldeki gibi çerçevesiz. */
  .side-head .icon-btn { width: 24px; height: 24px; margin: 1px 0; border-color: transparent; background: transparent; }
  .side-head .icon-btn:hover { background: rgba(255, 255, 255, 0.07); color: var(--text); }
  .list { display: flex; flex-direction: column; gap: 2px; }
  .chan-row { position: relative; display: flex; align-items: center; border-radius: 8px; color: var(--muted); }
  .chan-row:hover { color: var(--text); background: rgba(255, 255, 255, 0.045); }
  .chan-row.active { color: var(--text); background: rgba(255, 255, 255, 0.075); box-shadow: inset 0 0 0 1px var(--line); }
  .chan { flex: 1; min-width: 0; border: 0; background: transparent; display: flex; align-items: center; gap: 9px; padding: 7px 4px 7px 10px; text-align: left; color: inherit; border-radius: 8px; }
  .chan:hover { background: transparent; }
  .chan-text { flex: 1; min-width: 0; display: flex; flex-direction: column; line-height: 1.3; }
  .chan-name { font-weight: 550; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chan-bar { display: block; height: 3px; margin-top: 4px; border-radius: 2px; background: rgba(255, 255, 255, 0.07); overflow: hidden; }
  .chan-bar i { display: block; height: 100%; border-radius: 2px; background: linear-gradient(90deg, var(--accent), var(--signal)); transition: width 300ms ease; }
  .chan-sub { font-size: 11.5px; color: var(--faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chan-row.active .chan-sub { color: var(--muted); }
  .more { opacity: 0; width: 26px; height: 26px; padding: 0; margin-right: 4px; display: grid; place-items: center; border: 0; background: transparent; color: var(--muted); border-radius: 6px; flex: none; }
  .chan-row:hover .more, .chan-row.active .more, .more:focus-visible { opacity: 1; }
  .more:hover { background: rgba(255, 255, 255, 0.08); color: var(--text); }
  .warnb { background: var(--warn); color: #2a1206; font-size: 11px; font-weight: 800; border-radius: 10px; padding: 0 6px; line-height: 17px; }
  .drop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: rgba(8, 11, 18, 0.82); pointer-events: none; }
  .drop-card { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 34px 46px; border-radius: 20px; border: 2px dashed rgba(91, 140, 255, 0.6); background: rgba(91, 140, 255, 0.08); color: var(--accent-hi); }
  .drop-card strong { font-size: 17px; }
  .sdot { width: 8px; height: 8px; border-radius: 50%; flex: none; background: var(--faint); }
  .sdot.ok { background: var(--ok); }
  .sdot.busy { background: var(--accent); box-shadow: 0 0 0 3px rgba(91, 140, 255, 0.18); }
  .sdot.bad { background: var(--bad); }
  .sdot.manual { background: transparent; border: 1.5px solid var(--muted); }
  .tag { font-size: 10.5px; color: var(--muted); border: 1px solid var(--line); border-radius: 6px; padding: 0 5px; }
  .join { display: flex; align-items: center; gap: 8px; padding: 7px 10px; border-radius: 8px; border: 1px dashed var(--line); }
  .grow { flex: 1; min-height: 8px; }
  /* Yereldeki (Slint) kenar çubuğuyla birebir aynı dursun: sohbete geçince bu düğme şekil değiştirince
     pencere değişmiş gibi hissettiriyordu. Slint'te kesik çizgi yok, o yüzden ikisi de düz çizgili. */
  .addrow { display: flex; align-items: center; justify-content: center; gap: 8px; height: 38px; padding: 0 10px; border: 1px solid var(--line); background: transparent; color: var(--muted); border-radius: 8px; }
  .addrow:hover { background: transparent; border-color: var(--line-strong); }
  .tb-toggle { height: 26px; padding: 0 10px; display: inline-flex; gap: 7px; align-items: center; font-size: 12.5px; border: 1px solid transparent; background: transparent; border-radius: 8px; color: var(--muted); }
  .tb-toggle:hover:not(:disabled) { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .tb-toggle.on { color: var(--text); background: rgba(255, 255, 255, 0.045); border-color: var(--line); }
  .tb-toggle.on svg { color: var(--signal); }
  .live { position: absolute; top: 6px; right: 12px; width: 8px; height: 8px; border-radius: 50%; background: var(--ok); }
  .pad { padding: 4px 10px; }
  .small { font-size: 12px; }
  button.small { padding: 4px 10px; font-size: 12.5px; }
  .badge { background: var(--bad); color: #1a0d0d; font-size: 11px; font-weight: 700; border-radius: 10px; padding: 0 6px; line-height: 17px; }
  /* Kaydırma çubuğunun yeri hep ayrılıyor (overflow-y: scroll; scrollbar-gutter'ı bilmeyen WebKitGTK için de) ve sağ boşluk o kadar az: içerik kaysa da kaymasa da yerel
     penceredeki gibi sağdan 40 px içeride bitiyor (eskiden kaydırma çıkınca 10 px daralıyordu, klasörün
     Genel'inden Dosyalar'a geçince başlıktaki düğmeler sola kayıyordu). */
  main { flex: 1; overflow-x: auto; overflow-y: scroll; scrollbar-gutter: stable; padding: 14px 30px 40px 40px; min-width: 0; position: relative; }
  main.watching { overflow: hidden; }
  /* 0.9.50'de buraya üst kenar solması (mask-image) koymuştum; ama maske, içerideki sabit konumlu pencereleri
     (açılır listeler, sağ tık menüsü, onay pencereleri) de ana alanın sınırında kesiyordu. Geri aldım. */
  .notices { position: fixed; right: 18px; bottom: 40px; display: flex; flex-direction: column; gap: 8px; max-width: 420px; z-index: 30; }
  .notice { display: flex; gap: 10px; align-items: center; padding: 11px 12px 11px 14px; border-radius: var(--r-md); background: rgba(20, 28, 46, 0.97); border: 1px solid var(--line); box-shadow: 0 14px 40px -18px rgba(0, 0, 0, 0.9); }
  .notice span { flex: 1; min-width: 0; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .notice.warn { border-color: var(--warn-line); }
  .notice.error { border-color: rgba(248, 113, 113, 0.45); }
  .notice.ok { border-color: rgba(61, 220, 151, 0.4); }
  .notice.sync { border-color: rgba(91, 140, 255, 0.45); }
  .notice .x { border: 0; background: transparent; padding: 0 4px; color: var(--muted); font-size: 18px; }
</style>
