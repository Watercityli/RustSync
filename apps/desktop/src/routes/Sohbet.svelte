<script lang="ts">
  import { tick } from "svelte";
  import { api, clock, bytes, type Attachment } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import ChatAttachment from "../lib/ChatAttachment.svelte";
  import { t, i18n } from "../lib/i18n.svelte";
  import { voice } from "../lib/voice.svelte";
  import { segments, typingMention, fold, EVERYONE } from "../lib/mention";

  const MAX = 25 * 1024 * 1024;
  let text = $state("");
  let sending = $state(false);
  let list: HTMLElement | undefined = $state();
  let picker: HTMLInputElement | undefined = $state();
  let textarea: HTMLTextAreaElement | undefined = $state();

  // Anılabilecek adlar: ekip üyeleri (ben hariç) ve "herkes".
  const others = $derived((app.team?.members ?? []).filter((m) => !m.me));
  const names = $derived((app.team?.members ?? []).map((m) => m.name));
  const myName = $derived(app.team?.members.find((m) => m.me)?.name ?? "");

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
      app.notify(t("\"{name}\" 25 MB'tan büyük; büyük dosyaları paylaşılan bir klasörle gönder.", { name }), "error");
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
      const stream = await navigator.mediaDevices.getUserMedia({ audio: want(vs.inputId) }).catch((e) => {
        if (vs.inputId !== "default") return navigator.mediaDevices.getUserMedia({ audio: want() });
        throw e;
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
      if (prev && prev.from === m.from && m.at - prev.items.at(-1)!.at < 300 && day === lastDay) {
        prev.items.push(m);
      } else {
        out.push({ day: day !== lastDay ? day : undefined, from: m.from, name: m.name, mine: m.mine, at: m.at, items: [m] });
      }
      lastDay = day;
    }
    return out;
  });

  $effect(() => {
    app.chat.length;
    tick().then(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  function push(m: typeof app.chat[number]) {
    if (!app.chat.some((x) => x.id === m.id)) app.chat = [...app.chat, m];
  }
  async function sendNow(items: Staged[], body = "") {
    sending = true;
    try {
      // Yazı ilk ekin açıklaması olur; ek yoksa düz mesaj.
      if (!items.length) push(await api.sendChat(body));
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
    }
  }
</script>

<svelte:window onkeydown={onWinKey} />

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
  <div class="list" bind:this={list} onloadcapture={() => list && list.scrollHeight - list.scrollTop - list.clientHeight < 400 && list.scrollTo({ top: list.scrollHeight })}>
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
            <div class="m" id="msg-{m.id}" class:me-mention={m.mentions_me} class:flash={flash === m.id}>
              {#if m.text}<p class="msg">{#each segments(m.text, names, myName) as sg}{#if sg.mention}<span class="mention" class:me={sg.me}>{sg.text}</span>{:else}{sg.text}{/if}{/each}</p>{/if}
              {#if m.attachment}<div class="att"><ChatAttachment a={m.attachment} mine={m.mine} /></div>{/if}
            </div>
          {/each}
        </div>
      </div>
      {#if i === blocks.length - 1}<span></span>{/if}
    {/each}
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
  .chat { height: 100%; display: flex; flex-direction: column; gap: 14px; max-width: 860px; }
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
  .m { border-radius: 8px; transition: background-color 0.6s; }
  .m.me-mention { border-left: 3px solid var(--warn); padding-left: 8px; margin-left: -11px; }
  .m.flash { background: rgba(91, 140, 255, 0.16); }
  .suggest { display: flex; flex-direction: column; padding: 4px; border: 1px solid var(--line); border-radius: 12px; background: var(--ink-3); max-width: 340px; }
  .suggest button { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border: none; border-radius: 8px; background: transparent; color: var(--text); font: inherit; font-size: 13.5px; text-align: left; }
  .suggest button.on, .suggest button:hover { background: var(--accent-soft); }
  .suggest small { margin-left: auto; font-size: 11.5px; }
  .ev { width: 20px; height: 20px; border-radius: 50%; display: grid; place-items: center; background: var(--accent-soft); color: var(--accent-hi); font-weight: 700; font-size: 12px; }
</style>
