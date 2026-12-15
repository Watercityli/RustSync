<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { CoSession } from "./coedit.svelte";
  import { app } from "./state.svelte";
  import { hue } from "./api";
  import Avatar from "./Avatar.svelte";
  import { t } from "./i18n.svelte";

  let { folder, path, onclose }: { folder: string; path: string; onclose: () => void } = $props();

  // Her dosya için ayrı bileşen açılıyor (üstte {#key} var), o yüzden ilk değer yeter.
  const s = untrack(() => new CoSession(folder, path));
  let ta = $state<HTMLTextAreaElement | null>(null);
  let mirror = $state<HTMLDivElement | null>(null);
  let scrollTop = $state(0);
  let scrollLeft = $state(0);
  let composing = false;
  let openErr = $state<string | null>(null);
  // Diğer kişilerin imleçlerinin ekrandaki yeri.
  let marks = $state<{ peer: string; x: number; y: number; h: number; sel: { x: number; y: number; w: number; h: number }[] }[]>([]);

  const name = $derived(path.split("/").pop() ?? path);
  const members = $derived(app.team?.members ?? []);
  const who = (id: string) => members.find((m) => m.id === id)?.name ?? t("Biri");
  const meId = $derived(members.find((m) => m.me)?.id ?? "");
  const iWrite = $derived(!!s.writer && s.writer === meId);
  let now = $state(Date.now());
  const tickTimer = setInterval(() => (now = Date.now()), 1000);

  const status = $derived.by(() => {
    if (openErr) return openErr;
    if (s.error) return t("Diske yazılamadı: {e}", { e: s.error });
    if (!s.ready) return t("Açılıyor…");
    if (!s.peers.length) return s.saved && now - s.saved < 4000 ? t("Kaydedildi") : t("Sadece sen varsın, değişiklikler kendiliğinden kaydediliyor");
    if (iWrite) return s.saved && now - s.saved < 4000 ? t("Kaydedildi, ötekilere senkronla gidiyor") : t("Dosyayı senin bilgisayarın kaydediyor");
    return t("Dosyayı {name} kaydediyor, sana senkronla gelir", { name: who(s.writer) });
  });

  s.getSel = () => (ta ? [ta.selectionStart, ta.selectionEnd] : null);
  s.setSel = (a, b) => ta?.setSelectionRange(Math.min(a, b), Math.max(a, b));
  s.onRemote = () => {
    if (ta && ta.value !== s.text) ta.value = s.text;
    queueMarks();
  };

  onMount(async () => {
    try {
      await s.open();
      await tick();
      if (ta) {
        ta.value = s.text;
        ta.focus();
        ta.setSelectionRange(0, 0);
      }
      queueMarks();
    } catch (e) {
      openErr = String(e);
    }
  });
  onDestroy(() => {
    clearInterval(tickTimer);
    if (raf) cancelAnimationFrame(raf);
    s.close();
  });

  function onInput() {
    if (!ta || composing) return;
    s.input(ta.value);
    sendSel();
    queueMarks();
  }
  function sendSel() {
    if (!ta) return;
    const back = ta.selectionDirection === "backward";
    s.selection(back ? ta.selectionEnd : ta.selectionStart, back ? ta.selectionStart : ta.selectionEnd);
  }
  function onKey(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && !e.altKey && (e.key === "z" || e.key === "Z" || e.key === "y" || e.key === "Y")) {
      // Geri al sadece kendi yazdıklarını geri alır, başkasınınkine dokunmaz.
      e.preventDefault();
      const redo = e.key === "y" || e.key === "Y" || e.shiftKey;
      const sel = ta ? ta.selectionStart : 0;
      s.undoStep(redo);
      ta?.setSelectionRange(Math.min(sel, s.text.length), Math.min(sel, s.text.length));
      return;
    }
    if (e.key === "Tab" && !mod && !e.altKey) {
      // Sekme tuşu odak değiştirmesin, girinti yapsın.
      e.preventDefault();
      document.execCommand("insertText", false, "\t");
    }
    if (e.key === "Escape") onclose();
  }

  // İmleç yerini bulmak için görünmez bir kopya: metni o konuma kadar yazıp işaretin yerine bakıyoruz.
  let raf = 0;
  function queueMarks() {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      computeMarks();
    });
  }
  function point(pos: number): { x: number; y: number; h: number } | null {
    if (!mirror || !ta) return null;
    const text = s.text;
    mirror.textContent = text.slice(0, pos);
    const span = document.createElement("span");
    span.textContent = text.slice(pos, pos + 1) || "​";
    mirror.appendChild(span);
    return { x: span.offsetLeft, y: span.offsetTop, h: span.offsetHeight || 18 };
  }
  function computeMarks() {
    if (!mirror || !ta) return;
    mirror.style.width = `${ta.clientWidth}px`;
    // Çok büyük dosyada her imleç için kopya pahalı; ilk 8 kişiyle sınırlı.
    marks = s.cursors.slice(0, 8).flatMap((c) => {
      const p = point(c.head);
      if (!p) return [];
      const sel: { x: number; y: number; w: number; h: number }[] = [];
      const [from, to] = [Math.min(c.anchor, c.head), Math.max(c.anchor, c.head)];
      if (to > from && to - from < 20000) {
        const a = point(from);
        const b = point(to);
        if (a && b) {
          if (a.y === b.y) sel.push({ x: a.x, y: a.y, w: Math.max(2, b.x - a.x), h: a.h });
          else {
            const w = ta!.clientWidth;
            sel.push({ x: a.x, y: a.y, w: w - a.x, h: a.h });
            if (b.y - a.y > a.h) sel.push({ x: 0, y: a.y + a.h, w, h: b.y - a.y - a.h });
            sel.push({ x: 0, y: b.y, w: b.x, h: b.h });
          }
        }
      }
      return [{ peer: c.peer, ...p, sel }];
    });
    mirror.textContent = "";
  }
  $effect(() => {
    void s.cursors;
    queueMarks();
  });
</script>

<section class="coed" aria-label={t("Birlikte düzenleme")}>
  <header>
    <div class="file">
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.5h5.5L13 5v9.5H4z M9.5 1.5V5H13" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" /></svg>
      <div class="names">
        <strong title={path}>{name}</strong>
        <span class="st" class:bad={!!openErr || !!s.error}>{status}</span>
      </div>
    </div>
    <div class="who">
      {#each s.peers as p (p)}
        <span class="peer" style="--c:{hue(p)}" title={who(p)}><Avatar id={p} name={who(p)} size={24} /></span>
      {/each}
      {#if s.peers.length}<span class="cnt">{t("{n} kişi düzenliyor", { n: s.peers.length + 1 })}</span>{/if}
      <button class="small" onclick={onclose}>{t("Kapat")}</button>
    </div>
  </header>
  <div class="area">
    <textarea
      bind:this={ta}
      spellcheck="false"
      disabled={!s.ready}
      oninput={onInput}
      onkeydown={onKey}
      onselect={sendSel}
      onkeyup={sendSel}
      onmouseup={sendSel}
      onscroll={() => {
        scrollTop = ta?.scrollTop ?? 0;
        scrollLeft = ta?.scrollLeft ?? 0;
      }}
      oncompositionstart={() => (composing = true)}
      oncompositionend={() => {
        composing = false;
        onInput();
      }}
      aria-label={t("Dosya içeriği")}
    ></textarea>
    <div class="mirror" bind:this={mirror} aria-hidden="true"></div>
    <div class="overlay" aria-hidden="true" style="transform: translate({-scrollLeft}px, {-scrollTop}px)">
      {#each marks as m (m.peer)}
        {#each m.sel as r, i (i)}<i class="sel" style="left:{r.x}px; top:{r.y}px; width:{r.w}px; height:{r.h}px; --c:{hue(m.peer)}"></i>{/each}
        <i class="caret" style="left:{m.x}px; top:{m.y}px; height:{m.h}px; --c:{hue(m.peer)}"><b>{who(m.peer)}</b></i>
      {/each}
    </div>
  </div>
  <p class="hint">{t("Herkes aynı anda yazabilir; kimsenin yazdığı kaybolmaz. Ctrl+Z sadece senin yazdığını geri alır.")}</p>
</section>

<style>
  .coed { display: flex; flex-direction: column; gap: 10px; height: 100%; min-height: 420px; }
  header { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .file { display: flex; gap: 10px; align-items: center; min-width: 0; color: var(--accent); }
  .names { display: flex; flex-direction: column; min-width: 0; }
  .names strong { color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .st { font-size: 12px; color: var(--muted); }
  .st.bad { color: var(--bad); }
  .who { display: flex; align-items: center; gap: 6px; }
  .peer { border-radius: 50%; box-shadow: 0 0 0 2px var(--c); display: inline-flex; }
  .cnt { font-size: 12px; color: var(--muted); margin: 0 6px; }
  button.small { padding: 5px 12px; }
  .area { position: relative; flex: 1; min-height: 360px; border: 1px solid var(--line); border-radius: var(--r-md, 12px); overflow: hidden; background: var(--ink-2, rgba(255, 255, 255, 0.02)); }
  textarea, .mirror {
    font-family: var(--mono, ui-monospace, "Cascadia Mono", Consolas, monospace);
    font-size: 13.5px;
    line-height: 1.55;
    padding: 14px 16px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    tab-size: 4;
    box-sizing: border-box;
    letter-spacing: 0;
  }
  textarea { position: absolute; inset: 0; width: 100%; height: 100%; resize: none; border: 0; outline: none; background: transparent; color: var(--text); }
  .mirror { position: absolute; top: 0; left: 0; visibility: hidden; pointer-events: none; }
  .overlay { position: absolute; inset: 0; pointer-events: none; }
  .sel { position: absolute; background: color-mix(in srgb, var(--c) 22%, transparent); border-radius: 2px; }
  .caret { position: absolute; width: 2px; background: var(--c); }
  .caret b { position: absolute; bottom: 100%; left: -1px; font: 600 10.5px/1.4 system-ui, sans-serif; color: #0b1020; background: var(--c); padding: 0 5px; border-radius: 4px 4px 4px 0; white-space: nowrap; font-style: normal; }
  .hint { margin: 0; font-size: 12px; color: var(--faint); }
</style>
