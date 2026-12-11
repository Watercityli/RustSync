<script lang="ts">
  import { tick } from "svelte";
  import { api, clock, bytes, type Attachment } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import ChatAttachment from "../lib/ChatAttachment.svelte";
  import { t, i18n } from "../lib/i18n.svelte";
  import { voice } from "../lib/voice.svelte";

  const MAX = 25 * 1024 * 1024;
  let text = $state("");
  let sending = $state(false);
  let list: HTMLElement | undefined = $state();
  let picker: HTMLInputElement | undefined = $state();
  let textarea: HTMLTextAreaElement | undefined = $state();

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
    }
  }
</script>

<section class="chat">
  <header>
    <h1>{t("Sohbet")}</h1>
    <p class="muted">{app.team?.name} · {t("Mesajlar çevrim dışı üyelere açıldıklarında ulaşır.")}</p>
  </header>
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
            {#if m.text}<p class="msg">{m.text}</p>{/if}
            {#if m.attachment}<div class="att"><ChatAttachment a={m.attachment} mine={m.mine} /></div>{/if}
          {/each}
        </div>
      </div>
      {#if i === blocks.length - 1}<span></span>{/if}
    {/each}
  </div>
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
          onkeydown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); } }}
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
</style>
