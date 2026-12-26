<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api, clock, bytes, hue, type Attachment, type ChatMsg } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import EmojiPicker from "../lib/EmojiPicker.svelte";
  import { QUICK, remember } from "../lib/emoji";
  import ChatAttachment from "../lib/ChatAttachment.svelte";
  import { t, i18n } from "../lib/i18n.svelte";
  import { voice } from "../lib/voice.svelte";
  import { segments, typingMention, fold, EVERYONE } from "../lib/mention";

  const MAX = 100 * 1024 * 1024;
  let text = $state("");
  let sending = $state(false);
  let list: HTMLElement | undefined = $state();
  let picker: HTMLInputElement | undefined = $state();
  let textarea: HTMLTextAreaElement | undefined = $state();

  // Anılabilecek adlar: ekip üyeleri (ben hariç) ve "herkes".
  const others = $derived((app.team?.members ?? []).filter((m) => !m.me));
  const names = $derived((app.team?.members ?? []).map((m) => m.name));
  const myName = $derived(app.team?.members.find((m) => m.me)?.name ?? "");

  // ---- Yanıtla, düzenle, sil, tepki ----
  // Discord'daki gibi: mesajın üstüne gelince sağda küçük bir araç çubuğu çıkıyor.
  // Az önce tepki eklenen çip bir kez "zıplasın" (mesaj kimliği + emoji).
  let popped = $state("");
  let replyTo = $state<ChatMsg | null>(null);
  let editing = $state<string | null>(null);
  let editText = $state("");
  let emojiFor = $state<string | null>(null);
  // Sağ tık menüsü: telefondaki uzun basma menüsünün aynısı (tepki, yanıtla, kopyala, düzenle, sil).
  let ctx = $state<{ m: ChatMsg; x: number; y: number } | null>(null);
  function openCtx(e: MouseEvent, m: ChatMsg) {
    if (m.deleted || editing === m.id) return;
    // Seçili yazı varsa tarayıcının kendi menüsü kalsın (kopyalamak için).
    if (window.getSelection()?.toString()) return;
    e.preventDefault();
    emojiFor = null;
    ctx = { m, x: Math.min(e.clientX, window.innerWidth - 230), y: Math.min(e.clientY, window.innerHeight - 260) };
  }
  async function copyMsg(m: ChatMsg) {
    ctx = null;
    try {
      await navigator.clipboard.writeText(m.text ?? "");
      app.notify(t("Mesaj kopyalandı."), "ok");
    } catch {
      app.notify(t("Kopyalanamadı."), "error");
    }
  }
  // Yanıtlanan mesajı her alıntı için listede baştan aramak yerine bir kere haritaya koyuyoruz; uzun sohbette
  // açılış ve her yeni mesajdaki yeniden çizim hızlanıyor.
  const byId = $derived(new Map(app.chat.map((x) => [x.id, x] as const)));
  const original = (id: string) => byId.get(id);
  let confirmDel = $state<string | null>(null);
  const canManage = $derived(!!app.team?.can_manage);

  function startReply(m: ChatMsg) {
    replyTo = m;
    editing = null;
    tick().then(() => textarea?.focus());
  }
  function startEdit(m: ChatMsg) {
    editing = m.id;
    editText = m.text;
    emojiFor = null;
    confirmDel = null;
  }
  async function saveEdit(m: ChatMsg) {
    const body = editText.trim();
    if (body === m.text) { editing = null; return; }
    if (!body && !m.attachment) { app.notify(t("Mesaj boş kalamaz; silmek için Sil'i kullan."), "warn"); return; }
    try {
      app.updateChat(await api.editChat(m.id, body));
      editing = null;
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  function onEditKey(e: KeyboardEvent, m: ChatMsg) {
    if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); saveEdit(m); }
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); editing = null; }
  }
  async function remove(m: ChatMsg) {
    if (confirmDel !== m.id) { confirmDel = m.id; return; }
    confirmDel = null;
    try {
      app.updateChat(await api.deleteChat(m.id));
      if (replyTo?.id === m.id) replyTo = null;
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  async function react(m: ChatMsg, emoji: string) {
    emojiFor = null;
    const on = !(m.reactions ?? []).some((r) => r.emoji === emoji && r.mine);
    if (on) {
      remember(emoji);
      popped = `${m.id}/${emoji}`;
      setTimeout(() => { if (popped === `${m.id}/${emoji}`) popped = ""; }, 400);
    }
    try {
      app.updateChat(await api.reactChat(m.id, emoji, on));
    } catch (e) {
      app.notify(String(e), "error");
    }
  }
  function short(s: string, n = 90) {
    return s.length > n ? s.slice(0, n) + "…" : s;
  }

  // ---- Arama ----
  let searchOpen = $state(false);
  let query = $state("");
  let results = $state<typeof app.chat>([]);
  let searching = $state(false);
  let searchBox: HTMLInputElement | undefined = $state();
  let flash = $state("");
  let searchSeq = 0;
  $effect(() => {
    const q = query.trim();
    const seq = ++searchSeq;
    if (!q) {
      results = [];
      searching = false;
      return;
    }
    searching = true;
    // Her tuşta diske gitmesin; yazmayı bırakınca arasın.
    const tm = setTimeout(async () => {
      try {
        const r = await api.searchChat(q, 200);
        if (seq === searchSeq) results = r;
      } catch (e) {
        app.notify(String(e), "error");
      } finally {
        if (seq === searchSeq) searching = false;
      }
    }, 220);
    return () => clearTimeout(tm);
  });
  async function openSearch() {
    searchOpen = true;
    await tick();
    searchBox?.focus();
    searchBox?.select();
  }
  function closeSearch() {
    searchOpen = false;
    query = "";
  }
  /** Arama sonucuna tıklanınca sohbette o mesaja gider; eskiyse önce daha fazla geçmiş yükler. */
  async function jump(id: string) {
    closeSearch();
    if (!app.chat.some((m) => m.id === id)) {
      try {
        const more = await api.chat(1000);
        const have = new Set(more.map((m) => m.id));
        app.chat = [...more, ...app.chat.filter((m) => !have.has(m.id))].sort((a, b) => a.at - b.at);
      } catch {}
    }
    await tick();
    const el = document.getElementById(`msg-${id}`);
    if (!el) {
      app.notify(t("Bu mesaj çok eski, sohbette gösterilemiyor; yukarıdaki arama sonucunda tamamı var."), "info");
      return;
    }
    el.scrollIntoView({ block: "center" });
    flash = id;
    setTimeout(() => flash === id && (flash = ""), 1800);
  }
  function onWinKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      openSearch();
    } else if (e.key === "Escape" && emojiFor) {
      emojiFor = null;
    } else if (e.key === "Escape" && searchOpen) {
      closeSearch();
    }
  }
  function fullDate(ts: number) {
    return new Date(ts * 1000).toLocaleString(i18n.locale, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
  }

  // ---- @anma önerileri ----
  let mention = $state<{ start: number; q: string } | null>(null);
  let pick = $state(0);
  const suggestions = $derived.by(() => {
    if (!mention) return [];
    const q = fold(mention.q);
    const list = [
      ...others.map((m) => ({ id: m.id, name: m.name, everyone: false })),
      { id: "*", name: i18n.locale.startsWith("tr") ? EVERYONE[0] : EVERYONE[1], everyone: true },
    ];
    return list.filter((x) => fold(x.name).startsWith(q) || fold(x.name).includes(" " + q)).slice(0, 6);
  });
  function caretCheck() {
    if (!textarea) return;
    const pos = textarea.selectionStart ?? text.length;
    if (pos !== textarea.selectionEnd) {
      mention = null;
      return;
    }
    const m = typingMention(text.slice(0, pos));
    if (m?.q !== mention?.q || m?.start !== mention?.start) pick = 0;
    mention = m;
  }
  async function choose(name: string) {
    if (!mention || !textarea) return;
    const end = textarea.selectionStart ?? text.length;
    const ins = `@${name} `;
    text = text.slice(0, mention.start) + ins + text.slice(end);
    const caret = mention.start + ins.length;
    mention = null;
    await tick();
    textarea.focus();
    textarea.setSelectionRange(caret, caret);
  }
  function onComposerKey(e: KeyboardEvent) {
    if (mention && suggestions.length) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        pick = (pick + (e.key === "ArrowDown" ? 1 : suggestions.length - 1)) % suggestions.length;
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        choose(suggestions[Math.min(pick, suggestions.length - 1)].name);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        mention = null;
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      send();
      return;
    }
    if (e.key === "Escape" && replyTo) {
      e.preventDefault();
      e.stopPropagation();
      replyTo = null;
      return;
    }
    // Boş kutuda yukarı ok: son kendi mesajını düzenle.
    if (e.key === "ArrowUp" && !text && !staged.length) {
      const last = [...app.chat].reverse().find((m) => m.mine && !m.deleted && m.text);
      if (last) {
        e.preventDefault();
        startEdit(last);
        tick().then(() => document.getElementById(`msg-${last.id}`)?.scrollIntoView({ block: "nearest" }));
      }
    }
  }

  // Göndermeden önce bekleyen ekler.
  /** Bekleyen ek: seçilen/yapıştırılan dosyalar `file` ile, sürüklenip bırakılanlar diskteki `path` ile gelir. */
  type Staged = { id: number; file?: Blob; path?: string; name: string; mime: string; kind: Attachment["kind"]; preview?: string; duration_ms?: number };
  let staged = $state<Staged[]>([]);
  let seq = 0;
  function kindOf(mime: string): Attachment["kind"] {
    return mime.startsWith("image/") ? "image" : mime.startsWith("audio/") ? "audio" : "file";
  }
  function stage(file: Blob, name: string, extra: Partial<Staged> = {}) {
    if (file.size > MAX) {
      app.notify(t("\"{name}\" 100 MB'tan büyük; büyük dosyaları paylaşılan bir klasörle gönder.", { name }), "error");
      return;
    }
    const mime = file.type || "application/octet-stream";
    const kind = kindOf(mime);
    staged = [...staged, { id: ++seq, file, name, mime, kind, preview: kind === "image" ? URL.createObjectURL(file) : undefined, ...extra }];
  }
  // Sürükle-bırak: dosyalar hemen gitmez, mesaj kutusunda bekler.
  const IMG = /\.(png|jpe?g|gif|webp|bmp)$/i;
  const AUD = /\.(mp3|ogg|opus|wav|m4a|webm)$/i;
  $effect(() => {
    if (!app.chatDrops.length) return;
    const paths = app.chatDrops;
    app.chatDrops = [];
    for (const p of paths) {
      const name = p.split(/[\\/]/).pop() || p;
      const kind: Attachment["kind"] = IMG.test(name) ? "image" : AUD.test(name) ? "audio" : "file";
      staged = [...staged, { id: ++seq, path: p, name, mime: "", kind }];
    }
    textarea?.focus();
  });
  function unstage(id: number) {
    const s = staged.find((x) => x.id === id);
    if (s?.preview) URL.revokeObjectURL(s.preview);
    staged = staged.filter((x) => x.id !== id);
  }
  // Sohbetten çıkınca eklenmiş ama gönderilmemiş resimlerin önizlemesi bellekte kalmasın.
  $effect(() => () => staged.forEach((s) => s.preview && URL.revokeObjectURL(s.preview)));
  function picked(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    for (const f of input.files ?? []) stage(f, f.name);
    input.value = "";
  }
  function pasted(e: ClipboardEvent) {
    for (const item of e.clipboardData?.items ?? []) {
      if (item.kind !== "file") continue;
      const f = item.getAsFile();
      if (!f) continue;
      e.preventDefault();
      const ext = (f.type.split("/")[1] || "png").replace("jpeg", "jpg");
      stage(f, f.name && f.name !== "image.png" ? f.name : `pano-${new Date().toISOString().slice(11, 19).replaceAll(":", "")}.${ext}`);
      return;
    }
    // Uzun yazı yapıştırınca kutu 2000 karakterde sessizce kesiyordu, sonu kayboluyordu. Sığmayacaksa
    // haber verelim: istersen dosya olarak gönderebilirsin.
    const yazi = e.clipboardData?.getData("text") ?? "";
    const ta = e.currentTarget as HTMLTextAreaElement;
    const kalan = 2000 - (text.length - (ta.selectionEnd - ta.selectionStart));
    if (yazi.length > kalan) {
      e.preventDefault();
      const ad = `metin-${new Date().toISOString().slice(11, 19).replaceAll(":", "")}.txt`;
      stage(new File([yazi], ad, { type: "text/plain" }), ad);
      app.notify(t("Yapıştırdığın yazı bir mesaja sığmıyor (en fazla 2000 karakter); dosya olarak eklendi."));
    }
  }

  // --- Sesli mesaj kaydı ---
  let rec = $state<{ start: number; level: number } | null>(null);
  let recNow = $state(Date.now());
  let recorder: MediaRecorder | null = null;
  let chunks: Blob[] = [];
  let stopTimer: (() => void) | null = null;
  let discard = false;
  async function startRec() {
    try {
      // Ses ayarlarında seçilen mikrofonla kaydet (Windows'un varsayılanı başka bir aygıt olabilir).
      const vs = voice.settings;
      const want = (id?: string): MediaTrackConstraints => ({
        ...(id && id !== "default" ? { deviceId: { exact: id } } : {}),
        echoCancellation: vs.echoCancellation,
        noiseSuppression: vs.noiseSuppression,
        autoGainControl: vs.autoGain,
      });
      // Mikrofon başka uygulamadaysa ya da ayarları kaldıramıyorsa sırayla gevşet: seçili → varsayılan → ayarsız.
      const gum = (audio: MediaTrackConstraints | true) => navigator.mediaDevices.getUserMedia({ audio });
      const stream = await gum(want(vs.inputId))
        .catch((e) => {
          if ((e as { name?: string })?.name === "NotAllowedError") throw e;
          return vs.inputId !== "default" ? gum(want()) : Promise.reject(e);
        })
        .catch((e) => {
          if ((e as { name?: string })?.name === "NotAllowedError") throw e;
          return gum(true);
        });
      const mime = ["audio/webm;codecs=opus", "audio/webm", "audio/ogg;codecs=opus"].find((m) => MediaRecorder.isTypeSupported(m)) ?? "";
      recorder = new MediaRecorder(stream, mime ? { mimeType: mime, audioBitsPerSecond: 32000 } : undefined);
      chunks = [];
      discard = false;
      const ctx = new AudioContext();
      const an = ctx.createAnalyser();
      an.fftSize = 512;
      ctx.createMediaStreamSource(stream).connect(an);
      const buf = new Uint8Array(an.fftSize);
      const start = Date.now();
      rec = { start, level: 0 };
      const iv = setInterval(() => {
        an.getByteTimeDomainData(buf);
        let peak = 0;
        for (const v of buf) peak = Math.max(peak, Math.abs(v - 128));
        recNow = Date.now();
        if (rec) rec.level = Math.min(1, peak / 64);
        if (recNow - start > 5 * 60 * 1000) stopRec(); // en fazla 5 dakika
      }, 80);
      stopTimer = () => {
        clearInterval(iv);
        ctx.close().catch(() => {});
        stream.getTracks().forEach((tr) => tr.stop());
      };
      recorder.ondataavailable = (e) => e.data.size && chunks.push(e.data);
      recorder.onstop = () => {
        const ms = Date.now() - start;
        stopTimer?.();
        rec = null;
        if (discard || ms < 600) return;
        const type = recorder?.mimeType.split(";")[0] || "audio/webm";
        const blob = new Blob(chunks, { type });
        sendNow([{ id: ++seq, file: blob, name: `sesli-mesaj.${type.includes("ogg") ? "ogg" : "webm"}`, mime: type, kind: "audio", duration_ms: ms }]);
      };
      recorder.start(250);
    } catch {
      app.notify(t("Mikrofona erişilemedi. Ses ayarlarından mikrofon iznini kontrol et."), "error");
    }
  }
  function stopRec(cancel = false) {
    discard = cancel;
    if (recorder?.state === "recording") recorder.stop();
  }
  const recLen = $derived(rec ? Math.max(0, recNow - rec.start) : 0);

  function dayLabel(ts: number) {
    const d = new Date(ts * 1000);
    const today = new Date();
    const y = new Date();
    y.setDate(today.getDate() - 1);
    if (d.toDateString() === today.toDateString()) return t("Bugün");
    if (d.toDateString() === y.toDateString()) return t("Dün");
    return d.toLocaleDateString(i18n.locale, { day: "numeric", month: "long" });
  }
  // Aynı kişinin art arda (5 dk içinde) mesajları tek blokta.
  const blocks = $derived.by(() => {
    const out: { day?: string; from: string; name: string; mine: boolean; at: number; items: typeof app.chat }[] = [];
    let lastDay = "";
    for (const m of app.chat) {
      const day = dayLabel(m.at);
      const prev = out.at(-1);
      // Blok en çok 10 dakika sürer: art arda saatlerce yazınca hepsi ilk mesajın saatiyle görünüyordu.
      if (prev && prev.from === m.from && m.at - prev.items.at(-1)!.at < 300 && m.at - prev.at < 600 && day === lastDay) {
        prev.items.push(m);
      } else {
        out.push({ day: day !== lastDay ? day : undefined, from: m.from, name: m.name, mine: m.mine, at: m.at, items: [m] });
      }
      lastDay = day;
    }
    return out;
  });

  // Eskiden mesaj sayısı her değişince en alta zıplıyordu: eski mesajları okurken biri yazınca sayfa
  // kayıyordu, 1000 mesaja ulaşınca da sayı sabit kaldığı için yeni mesajda hiç aşağı inmiyordu.
  // Artık son mesaj değişince bakıyoruz: zaten alttaysan ya da mesaj senin ise aşağı iniyoruz.
  let atBottom = true;
  const onListScroll = () => {
    if (list) atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 120;
  };
  let lastId: string | null = null;
  const toBottom = () =>
    tick().then(() => {
      list?.scrollTo({ top: list.scrollHeight });
      atBottom = true;
    });
  $effect(() => {
    const last = app.chat[app.chat.length - 1];
    const id = last?.id ?? null;
    if (id === lastId) return;
    // Önceki son mesaj listede yoksa liste baştan yüklendi (ekip değişti gibi): en alttan başla.
    const fresh = lastId === null || !untrack(() => app.chat.some((x) => x.id === lastId));
    lastId = id;
    if (fresh || atBottom || last?.mine) toBottom();
  });
  // Aramadan dönünce liste yeniden kuruluyor: en alttan başlasın.
  $effect(() => {
    if (list) toBottom();
  });
  // Pencere küçülünce ya da yazı alanı büyüyünce (yanıt çubuğu, eklenen dosya) liste kısalıyor; alttaysan
  // son mesajlar alta gizleniyordu. Alttaysan altta kalsın.
  $effect(() => {
    const el = list;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      if (atBottom) el.scrollTop = el.scrollHeight;
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  function push(m: typeof app.chat[number]) {
    if (!app.chat.some((x) => x.id === m.id)) app.chat = [...app.chat, m];
  }
  async function sendNow(items: Staged[], body = "") {
    sending = true;
    try {
      // Yazı ilk ekin açıklaması olur; ek yoksa düz mesaj.
      if (!items.length) push(await api.sendChat(body, replyTo?.id));
      for (const [i, s] of items.entries()) {
        const text = i === 0 ? body : "";
        if (s.path) {
          push(await api.sendChatFile(s.path, text));
        } else if (s.file) {
          const data = new Uint8Array(await s.file.arrayBuffer());
          push(await api.sendAttachment(data, { text, name: s.name, mime: s.mime, kind: s.kind, duration_ms: s.duration_ms }));
        }
        if (s.preview) URL.revokeObjectURL(s.preview);
      }
      return true;
    } catch (e) {
      app.notify(String(e), "error");
      return false;
    } finally {
      sending = false;
    }
  }
  async function send() {
    const body = text.trim();
    if ((!body && !staged.length) || sending) return;
    const items = staged;
    if (await sendNow(items, body)) {
      text = "";
      staged = [];
      mention = null;
      replyTo = null;
    }
  }
</script>

<svelte:window onkeydown={(e) => { if (ctx && e.key === "Escape") { ctx = null; return; } onWinKey(e); }} onpointerdown={(e) => { const el = e.target as HTMLElement; if (emojiFor && !el.closest(".emoji-pop, .tools, .rc.add")) emojiFor = null; if (ctx && !el.closest(".ctx")) ctx = null; }} />

<section class="chat">
  <header>
    <div class="head-row">
      <h1>{t("Sohbet")}</h1>
      {#if searchOpen}
        <div class="search">
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" /></svg>
          <input bind:this={searchBox} bind:value={query} placeholder={t("Sohbette ara")} aria-label={t("Sohbette ara")} />
          <button type="button" class="st-x" aria-label={t("Aramayı kapat")} onclick={closeSearch}>×</button>
        </div>
      {:else}
        <button type="button" class="icon" title={t("Sohbette ara (Ctrl+F)")} aria-label={t("Sohbette ara")} onclick={openSearch}>
          <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" /></svg>
        </button>
      {/if}
    </div>
    <p class="muted">{app.team?.name} · {t("Mesajlar çevrim dışı üyelere açıldıklarında ulaşır.")}</p>
  </header>
  {#if searchOpen && query.trim()}
    <div class="list results" aria-live="polite">
      <p class="faint count">
        {#if searching && !results.length}{t("Aranıyor…")}{:else if !results.length}{t("\"{q}\" geçen mesaj yok.", { q: query.trim() })}{:else}{t("{n} sonuç, en yeni üstte", { n: results.length })}{/if}
      </p>
      {#each results as r (r.id)}
        <button type="button" class="hit" onclick={() => jump(r.id)}>
          <Avatar id={r.from} name={r.name} size={26} />
          <div class="hit-b">
            <div class="who"><strong>{r.mine ? t("Sen") : r.name}</strong> <span class="faint num">{fullDate(r.at)}</span></div>
            {#if r.text}<p class="msg">{#each segments(r.text, names, myName, query) as sg}{#if sg.hit}<mark>{sg.text}</mark>{:else if sg.mention}<span class="mention" class:me={sg.me}>{sg.text}</span>{:else}{sg.text}{/if}{/each}</p>{/if}
            {#if r.attachment}<p class="faint att-name">📎 {#each segments(r.attachment.name, [], "", query) as sg}{#if sg.hit}<mark>{sg.text}</mark>{:else}{sg.text}{/if}{/each}</p>{/if}
          </div>
        </button>
      {/each}
    </div>
  {:else}
  <div class="list" bind:this={list} onscroll={onListScroll} onloadcapture={() => list && list.scrollHeight - list.scrollTop - list.clientHeight < 400 && list.scrollTo({ top: list.scrollHeight })}>
    {#if app.chat.length === 0}
      <div class="empty">
        <p>{t("Henüz mesaj yok.")}</p>
        <p class="muted">{t("Yazabilir, dosya ya da fotoğraf sürükleyebilir, mikrofon düğmesine basıp sesli mesaj bırakabilirsin.")}</p>
      </div>
    {/if}
    {#each blocks as b, i (b.items[0].id)}
      {#if b.day}<div class="day"><span>{b.day}</span></div>{/if}
      <div class="block" class:mine={b.mine}>
        <Avatar id={b.from} name={b.name} size={32} />
        <div class="body">
          <div class="who"><strong>{b.mine ? t("Sen") : b.name}</strong> <span class="faint num">{clock(b.at)}</span></div>
          {#each b.items as m (m.id)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="m" id="msg-{m.id}" class:me-mention={m.mentions_me} class:flash={flash === m.id} class:hot={emojiFor === m.id || confirmDel === m.id} oncontextmenu={(e) => openCtx(e, m)}>
              {#if m.reply}
                {@const o = original(m.reply.id)}
                <!-- Alıntı: yazanın rengiyle şerit, adı ve iki satıra kadar metin. Tıklayınca asıl mesaja gider. -->
                <button type="button" class="quote" style="--q: {hue(o?.from ?? m.reply.name)}" disabled={m.reply.missing} onclick={() => jump(m.reply!.id)} title={m.reply.missing ? "" : t("Yanıtlanan mesaja git")}>
                  {#if m.reply.missing}<span class="qt faint">{t("Asıl mesaj silinmiş ya da henüz gelmedi")}</span>
                  {:else}<strong class="qn">{o?.mine ? t("Sen") : m.reply.name}</strong><span class="qt">{#if o?.attachment && !m.reply.text}📎 {/if}{m.reply.text || o?.attachment?.name || t("(ek)")}</span>{/if}
                </button>
              {/if}
              {#if m.deleted}
                <p class="msg gone">{t("Bu mesaj silindi.")}</p>
              {:else if editing === m.id}
                <div class="edit">
                  <!-- svelte-ignore a11y_autofocus -->
                  <textarea rows="1" maxlength="2000" bind:value={editText} onkeydown={(e) => onEditKey(e, m)} autofocus aria-label={t("Mesajı düzenle")}></textarea>
                  <small class="faint">{t("Enter kaydeder, Esc vazgeçer.")} <button type="button" class="link" onclick={() => (editing = null)}>{t("Vazgeç")}</button> · <button type="button" class="link" onclick={() => saveEdit(m)}>{t("Kaydet")}</button></small>
                </div>
              {:else}
                {#if m.text}<p class="msg">{#each segments(m.text, names, myName) as sg}{#if sg.mention}<span class="mention" class:me={sg.me}>{sg.text}</span>{:else}{sg.text}{/if}{/each}{#if m.edited_at}<span class="edited faint" title={fullDate(m.edited_at)}> {t("(düzenlendi)")}</span>{/if}</p>{/if}
                {#if m.attachment}<div class="att"><ChatAttachment a={m.attachment} mine={m.mine} /></div>{/if}
              {/if}
              {#if m.reactions?.length}
                <div class="reacts">
                  {#each m.reactions as r (r.emoji)}
                    <button type="button" class="rc" class:mine={r.mine} class:pop={popped === `${m.id}/${r.emoji}`} title={r.names.join(", ")} aria-pressed={r.mine} aria-label={t("{e} tepkisi, {n} kişi", { e: r.emoji, n: r.count })} onclick={() => react(m, r.emoji)}><span class="e">{r.emoji}</span><span class="num">{r.count}</span></button>
                  {/each}
                  {#if !m.deleted}
                    <button type="button" class="rc add" title={t("Tepki ekle")} aria-label={t("Tepki ekle")} onclick={() => { emojiFor = emojiFor === m.id ? null : m.id; confirmDel = null; }}>
                      <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><circle cx="7" cy="8.5" r="5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.2 9.8c.5.6 1.1.9 1.8.9s1.3-.3 1.8-.9M5.4 7h.01M8.6 7h.01M12.5 1.5v4M10.5 3.5h4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
                    </button>
                  {/if}
                </div>
              {/if}
              {#if !m.deleted && editing !== m.id}
                <div class="tools" role="toolbar" aria-label={t("Mesaj işlemleri")}>
                  {#each QUICK.slice(0, 3) as e (e)}
                    <button type="button" class="qk" title={t("{e} ile tepki ver", { e })} aria-label={t("{e} ile tepki ver", { e })} onclick={() => react(m, e)}>{e}</button>
                  {/each}
                  <button type="button" class:on={emojiFor === m.id} title={t("Başka tepki")} aria-label={t("Başka tepki")} aria-expanded={emojiFor === m.id} onclick={() => { emojiFor = emojiFor === m.id ? null : m.id; confirmDel = null; }}>
                    <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><circle cx="7" cy="8.5" r="5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.2 9.8c.5.6 1.1.9 1.8.9s1.3-.3 1.8-.9M5.4 7h.01M8.6 7h.01M12.5 1.5v4M10.5 3.5h4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
                  </button>
                  <span class="sep" aria-hidden="true"></span>
                  <button type="button" title={t("Yanıtla")} aria-label={t("Yanıtla")} onclick={() => startReply(m)}>
                    <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M6.5 4 3 7.5 6.5 11M3.5 7.5h6a3.5 3.5 0 0 1 3.5 3.5v1" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
                  </button>
                  {#if m.mine && m.text !== undefined}
                    <button type="button" title={t("Düzenle")} aria-label={t("Düzenle")} onclick={() => startEdit(m)}>
                      <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M10.5 2.8l2.7 2.7L6 12.7l-3.3.6.6-3.3z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
                    </button>
                  {/if}
                  {#if m.mine || canManage}
                    <button type="button" class="del" class:danger={confirmDel === m.id} title={confirmDel === m.id ? t("Silmek için tekrar bas") : t("Sil")} aria-label={t("Sil")} onclick={() => remove(m)}>
                      {#if confirmDel === m.id}{t("Sil?")}{:else}<svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M7 7v4M9 7v4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}
                    </button>
                  {/if}
                </div>
                {#if emojiFor === m.id}
                  <!-- svelte-ignore a11y_click_events_have_key_events -->
                  <div class="emoji-pop" role="presentation" onclick={(e) => e.stopPropagation()}>
                    <EmojiPicker mine={(m.reactions ?? []).filter((r) => r.mine).map((r) => r.emoji)} onpick={(e) => react(m, e)} />
                  </div>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
      </div>
      {#if i === blocks.length - 1}<span></span>{/if}
    {/each}
  </div>
  {/if}
  {#if ctx}
    {@const cm = ctx.m}
    <div class="ctx" role="menu" style="left: {ctx.x}px; top: {ctx.y}px">
      <div class="ctx-e">
        {#each QUICK as e (e)}
          <button type="button" role="menuitem" class:on={(cm.reactions ?? []).some((r) => r.emoji === e && r.mine)} aria-label={t("{e} ile tepki ver", { e })} onclick={() => { react(cm, e); ctx = null; }}>{e}</button>
        {/each}
        <button type="button" role="menuitem" aria-label={t("Başka tepki")} onclick={() => { emojiFor = cm.id; ctx = null; }}>＋</button>
      </div>
      <button type="button" role="menuitem" onclick={() => { startReply(cm); ctx = null; }}>{t("Yanıtla")}</button>
      {#if cm.text}<button type="button" role="menuitem" onclick={() => copyMsg(cm)}>{t("Kopyala")}</button>{/if}
      {#if cm.mine && cm.text !== undefined}<button type="button" role="menuitem" onclick={() => { startEdit(cm); ctx = null; }}>{t("Düzenle")}</button>{/if}
      {#if cm.mine || canManage}<button type="button" role="menuitem" class="bad" onclick={() => { ctx = null; remove(cm); }}>{t("Sil")}</button>{/if}
    </div>
  {/if}
  <form class="composer" onsubmit={(e) => { e.preventDefault(); send(); }}>
    {#if staged.length}
      <div class="tray">
        {#each staged as s (s.id)}
          <div class="st">
            {#if s.preview}<img src={s.preview} alt="" />{:else}<span class="st-ic">{s.kind === "audio" ? "♪" : (s.name.split(".").pop() ?? "").slice(0, 4).toUpperCase()}</span>{/if}
            <div class="st-m"><span title={s.path ?? s.name}>{s.name}</span><small class="faint">{s.file ? bytes(s.file.size) : s.kind === "image" ? t("Fotoğraf") : s.kind === "audio" ? t("Ses") : t("Dosya")}</small></div>
            <button type="button" class="st-x" aria-label={t("Kaldır: {name}", { name: s.name })} onclick={() => unstage(s.id)}>×</button>
          </div>
        {/each}
      </div>
    {/if}
    {#if replyTo}
      <div class="replying">
        <span class="q-ic" aria-hidden="true">↱</span>
        <span class="grow">{t("Yanıtlanıyor:")} <strong>{replyTo.mine ? t("Sen") : replyTo.name}</strong> <span class="muted">{short(replyTo.text || replyTo.attachment?.name || "", 70)}</span></span>
        <button type="button" class="st-x" aria-label={t("Yanıtı iptal et")} onclick={() => (replyTo = null)}>×</button>
      </div>
    {/if}
    {#if rec}
      <div class="recbar" role="status">
        <span class="dot" style="--l:{rec.level}"></span>
        <span class="num">{Math.floor(recLen / 60000)}:{String(Math.floor((recLen % 60000) / 1000)).padStart(2, "0")}</span>
        <span class="lvl"><span style="width:{Math.round(rec.level * 100)}%"></span></span>
        <button type="button" class="ghost" onclick={() => stopRec(true)}>{t("Vazgeç")}</button>
        <button type="button" class="primary" onclick={() => stopRec()}>{t("Gönder")}</button>
      </div>
    {:else}
      {#if mention && suggestions.length}
        <div class="suggest" role="listbox" aria-label={t("Kimden bahsedeceksin?")}>
          {#each suggestions as s, i (s.id)}
            <button type="button" role="option" aria-selected={i === pick} class:on={i === pick} onmousedown={(e) => { e.preventDefault(); choose(s.name); }}>
              {#if s.everyone}<span class="ev">@</span>{:else}<Avatar id={s.id} name={s.name} size={20} />{/if}
              <span>{s.name}</span>
              {#if s.everyone}<small class="faint">{t("ekipteki herkese haber verir")}</small>{/if}
            </button>
          {/each}
        </div>
      {/if}
      <div class="box">
        <button type="button" class="icon" title={t("Dosya ya da fotoğraf ekle")} aria-label={t("Dosya ekle")} onclick={() => picker?.click()}>
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21.4 11.1l-9.2 9.2a6 6 0 0 1-8.5-8.5l9.2-9.2a4 4 0 0 1 5.7 5.7l-9.2 9.2a2 2 0 0 1-2.8-2.8l8.5-8.5" /></svg>
        </button>
        <input bind:this={picker} type="file" multiple hidden onchange={picked} />
        <textarea
          bind:this={textarea}
          rows="1"
          maxlength="2000"
          bind:value={text}
          placeholder={staged.length ? t("Bir açıklama ekle (isteğe bağlı)") : t("Ekibe bir mesaj yaz")}
          onpaste={pasted}
          oninput={caretCheck}
          onclick={caretCheck}
          onkeyup={(e) => { if (e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "Home" || e.key === "End") caretCheck(); }}
          onblur={() => (mention = null)}
          onkeydown={onComposerKey}
        ></textarea>
        {#if text.trim() || staged.length}
          <button class="send" disabled={sending} aria-label={t("Gönder")}>
            <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h13M13 6l6 6-6 6" /></svg>
          </button>
        {:else}
          <button type="button" class="icon mic" title={t("Sesli mesaj kaydet")} aria-label={t("Sesli mesaj kaydet")} onclick={startRec}>
            <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3" width="6" height="12" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
          </button>
        {/if}
      </div>
    {/if}
  </form>
</section>

<style>
  /* geniş ekranda sağda koca boşluk kalmasın diye biraz daha geniş (eskiden 860) */
  .chat { height: 100%; display: flex; flex-direction: column; gap: 14px; max-width: 1040px; }
  header p { margin-top: 4px; }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 14px; padding-right: 6px; min-height: 200px; }
  .empty { margin: auto; text-align: center; max-width: 42ch; display: flex; flex-direction: column; gap: 6px; }
  .empty p { margin: 0; }
  .att { margin: 4px 0 2px; }
  .day { display: flex; align-items: center; gap: 10px; color: var(--faint); font-size: 12px; }
  .day::before, .day::after { content: ""; flex: 1; height: 1px; background: var(--line); }
  .block { display: flex; gap: 12px; align-items: flex-start; }
  .body { min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .who { font-size: 13px; }
  .msg { margin: 0; white-space: pre-wrap; word-break: break-word; line-height: 1.5; }
  .block.mine .who strong { color: #bcd0ff; }
  .composer { display: flex; flex-direction: column; gap: 8px; padding-top: 10px; }
  .box { display: flex; align-items: flex-end; gap: 4px; padding: 6px; border: 1px solid var(--line); border-radius: 14px; background: var(--ink-2); transition: border-color 0.15s; }
  .box:focus-within { border-color: rgba(91, 140, 255, 0.55); }
  .box textarea { flex: 1; border: none; background: transparent; outline: none; font-family: inherit; font-size: 14px; resize: none; padding: 8px 6px; max-height: 160px; field-sizing: content; min-height: 36px; }
  .icon, .send { width: 36px; height: 36px; padding: 0; border-radius: 10px; display: grid; place-items: center; flex: none; border-color: transparent; background: transparent; color: var(--muted); }
  .icon:hover { color: var(--text); background: var(--ink-3); }
  .send { background: var(--accent); border-color: var(--accent); color: #fff; }
  .send:hover { background: var(--accent-hi); }
  .tray { display: flex; gap: 8px; flex-wrap: wrap; }
  .st { display: flex; align-items: center; gap: 8px; padding: 6px 6px 6px 6px; border: 1px solid var(--line); border-radius: 10px; background: var(--ink-2); max-width: 240px; }
  .st img, .st-ic { width: 36px; height: 36px; border-radius: 7px; object-fit: cover; flex: none; }
  .st-ic { display: grid; place-items: center; background: var(--accent-soft); color: var(--accent-hi); font-size: 10px; font-weight: 700; }
  .st-m { min-width: 0; display: flex; flex-direction: column; font-size: 12.5px; }
  .st-m span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .st-x { width: 24px; height: 24px; padding: 0; border-radius: 6px; border-color: transparent; background: transparent; color: var(--muted); font-size: 16px; line-height: 1; }
  .st-x:hover { color: var(--bad); }
  .recbar { display: flex; align-items: center; gap: 12px; padding: 8px 8px 8px 16px; border: 1px solid rgba(248, 113, 113, 0.4); border-radius: 14px; background: rgba(248, 113, 113, 0.06); }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--bad); box-shadow: 0 0 0 calc(var(--l) * 8px) rgba(248, 113, 113, 0.25); transition: box-shadow 0.08s; }
  .lvl { flex: 1; height: 4px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .lvl span { display: block; height: 100%; background: var(--bad); transition: width 0.08s; }
  .ghost { border-color: transparent; background: transparent; color: var(--muted); }
  .head-row { display: flex; align-items: center; gap: 10px; }
  .head-row h1 { flex: 1; }
  .search { display: flex; align-items: center; gap: 6px; padding: 0 4px 0 10px; border: 1px solid var(--line); border-radius: 10px; background: var(--ink-2); color: var(--muted); width: min(320px, 50%); }
  .search:focus-within { border-color: rgba(91, 140, 255, 0.55); }
  .search input { flex: 1; min-width: 0; border: none; background: transparent; outline: none; padding: 7px 0; font-size: 13.5px; }
  .results { gap: 4px; }
  .count { margin: 0 0 6px; font-size: 12.5px; }
  .hit { display: flex; gap: 10px; align-items: flex-start; text-align: left; padding: 8px 10px; border: 1px solid transparent; border-radius: 10px; background: transparent; color: var(--text); font: inherit; }
  .hit:hover { background: var(--ink-2); border-color: var(--line); }
  .hit-b { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .att-name { margin: 0; font-size: 12.5px; }
  mark { background: rgba(91, 140, 255, 0.28); color: inherit; border-radius: 3px; padding: 0 1px; }
  .mention { color: var(--accent-hi); font-weight: 600; }
  .mention.me { background: rgba(251, 146, 60, 0.16); color: var(--warn); border-radius: 4px; padding: 0 3px; }
  .m { border-radius: 8px; transition: background-color 0.6s; position: relative; padding-right: 4px; }
  .m:hover, .m.hot { background: rgba(255, 255, 255, 0.025); }
  /* Mesajın üstündeki araç çubuğu: 3 hızlı tepki, daha fazlası, sonra yanıtla/düzenle/sil. Hepsi aynı çizgide ikon. */
  .tools { position: absolute; top: -17px; right: 6px; display: none; align-items: center; gap: 1px; padding: 3px; border: 1px solid var(--line-strong); border-radius: 11px; background: var(--ink-3); box-shadow: 0 8px 22px -8px rgba(0, 0, 0, 0.55); z-index: 2; animation: tools-in 120ms ease-out; }
  .m:hover .tools, .m.hot .tools, .m:focus-within .tools { display: flex; }
  .tools button { width: 28px; height: 28px; padding: 0; border: none; border-radius: 8px; background: transparent; color: var(--muted); display: grid; place-items: center; line-height: 1; transition: background 120ms, color 120ms, transform 120ms cubic-bezier(0.3, 1.4, 0.5, 1); }
  .tools button:hover, .tools button.on { background: rgba(255, 255, 255, 0.07); color: var(--text); }
  .tools .qk { font-size: 16px; }
  .tools .qk:hover { transform: scale(1.2); background: transparent; }
  .tools .del:hover { color: var(--bad); }
  .tools button.danger { width: auto; padding: 0 9px; color: #fff; background: var(--bad); font-size: 12px; font-weight: 600; }
  .sep { width: 1px; height: 16px; margin: 0 3px; background: var(--line-strong); }
  .emoji-pop { position: absolute; top: 16px; right: 6px; z-index: 4; border: 1px solid var(--line-strong); border-radius: 14px; background: var(--ink-3); box-shadow: 0 18px 40px -12px rgba(0, 0, 0, 0.6); animation: pop-in 140ms cubic-bezier(0.2, 1, 0.4, 1); transform-origin: top right; }
  @keyframes tools-in { from { opacity: 0; transform: translateY(3px); } }
  @keyframes pop-in { from { opacity: 0; transform: scale(0.94) translateY(-4px); } }
  .reacts { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; margin: 5px 0 2px; }
  .rc { display: inline-flex; align-items: center; gap: 5px; height: 26px; padding: 0 9px 0 7px; border: 1px solid var(--line); border-radius: 999px; background: rgba(255, 255, 255, 0.03); color: var(--text); font-size: 14px; transition: border-color 120ms, background 120ms, transform 120ms; }
  .rc:hover { border-color: var(--line-strong); background: rgba(255, 255, 255, 0.06); }
  .rc .e { font-size: 15px; line-height: 1; }
  .rc .num { font-size: 12px; font-weight: 600; font-variant-numeric: tabular-nums; color: var(--muted); }
  .rc.mine { border-color: rgba(91, 140, 255, 0.55); background: rgba(91, 140, 255, 0.14); }
  .rc.mine .num { color: var(--accent-hi); }
  .rc.pop { animation: rc-pop 360ms cubic-bezier(0.3, 1.6, 0.5, 1); }
  @keyframes rc-pop { 40% { transform: scale(1.18); } }
  .rc.add { width: 30px; padding: 0; justify-content: center; color: var(--faint); opacity: 0; }
  .m:hover .rc.add, .m.hot .rc.add, .rc.add:focus-visible { opacity: 1; }
  .rc.add:hover { color: var(--text); }
  @media (prefers-reduced-motion: reduce) { .tools, .emoji-pop, .rc.pop { animation: none; } }
  .quote { display: flex; flex-direction: column; gap: 1px; max-width: min(100%, 560px); margin: 2px 0 4px; padding: 5px 10px; border: none; border-left: 3px solid var(--q); border-radius: 8px; background: color-mix(in srgb, var(--q) 11%, transparent); color: var(--text); font: inherit; text-align: left; }
  .quote:disabled { cursor: default; }
  .quote:not(:disabled):hover { background: color-mix(in srgb, var(--q) 18%, transparent); }
  .quote .qn { color: var(--q); font-size: 12.5px; }
  .quote .qt { font-size: 13px; opacity: 0.82; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; word-break: break-word; }
  .ctx { position: fixed; z-index: 70; min-width: 210px; padding: 6px; display: flex; flex-direction: column; gap: 2px; border-radius: 12px; background: var(--ink-2); border: 1px solid var(--line-strong); box-shadow: 0 16px 40px rgba(0, 0, 0, 0.45); }
  .ctx > button { text-align: left; border: none; background: transparent; padding: 7px 10px; border-radius: 8px; font-size: 13.5px; }
  .ctx > button:hover { background: var(--ink-3); }
  .ctx > button.bad { color: var(--bad); }
  .ctx-e { display: flex; gap: 2px; padding: 2px 2px 6px; margin-bottom: 4px; border-bottom: 1px solid var(--line); }
  .ctx-e button { width: 32px; height: 32px; padding: 0; border: none; background: transparent; border-radius: 8px; font-size: 18px; }
  .ctx-e button:hover, .ctx-e button.on { background: var(--accent-soft); }
  .q-ic { color: var(--faint); flex: none; }
  .gone { font-style: italic; color: var(--faint); }
  .edited { font-size: 11.5px; }
  .edit { display: flex; flex-direction: column; gap: 4px; padding: 4px 0; }
  .edit textarea { width: 100%; border: 1px solid rgba(91, 140, 255, 0.55); border-radius: 10px; background: var(--ink-2); padding: 7px 9px; font: inherit; font-size: 14px; resize: none; field-sizing: content; max-height: 200px; outline: none; }
  .link { padding: 0; border: none; background: transparent; color: var(--accent-hi); font: inherit; font-size: inherit; }
  .replying { display: flex; align-items: center; gap: 8px; padding: 6px 6px 6px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--ink-2); font-size: 13px; min-width: 0; }
  .replying .grow { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .m.me-mention { border-left: 3px solid var(--warn); padding-left: 8px; margin-left: -11px; }
  .m.flash { background: rgba(91, 140, 255, 0.16); }
  .suggest { display: flex; flex-direction: column; padding: 4px; border: 1px solid var(--line); border-radius: 12px; background: var(--ink-3); max-width: 340px; }
  .suggest button { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border: none; border-radius: 8px; background: transparent; color: var(--text); font: inherit; font-size: 13.5px; text-align: left; }
  .suggest button.on, .suggest button:hover { background: var(--accent-soft); }
  .suggest small { margin-left: auto; font-size: 11.5px; }
  .ev { width: 20px; height: 20px; border-radius: 50%; display: grid; place-items: center; background: var(--accent-soft); color: var(--accent-hi); font-weight: 700; font-size: 12px; }
</style>
