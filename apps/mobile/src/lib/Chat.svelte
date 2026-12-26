<script lang="ts">
  import EmojiPicker from "../../../desktop/src/lib/EmojiPicker.svelte";
  import { QUICK, remember } from "../../../desktop/src/lib/emoji";
  import { tick, untrack } from "svelte";
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, upLocked, type Chat } from "./api";
  import { m } from "./state.svelte";
  // Gün başlığı ve isim rengi masaüstüyle aynı olsun (orada "Bugün" yazarken burada "15 Aralık" yazıyordu).
  import { dayLabel, hue as tone } from "../../../desktop/src/lib/api";
  // @isim'ler masaüstündeki gibi renkli görünsün; telefonda düz yazı kalıyordu.
  import { segments } from "../../../desktop/src/lib/mention";

  const names = $derived((m.team?.members ?? []).map((x) => x.name));
  const myName = $derived(m.team?.members.find((x) => x.me)?.name ?? "");
  let text = $state("");
  let sending = $state(false);
  let list = $state<HTMLElement | null>(null);
  // Resim ekleri istenince yüklenir (telefonda RAM ve veri harcamasın).
  let images = $state<Record<string, string>>({});

  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const day = (at: number) => new Date(at * 1000).toDateString();

  // Kullanıcı eski mesajları okurken yeni mesaj gelince sayfa aşağı zıplamasın.
  let atBottom = true;
  const onScroll = () => {
    if (list) atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 80;
  };
  async function toBottom(force = false) {
    if (!force && !atBottom) return;
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
    atBottom = true;
  }
  // Sadece son mesaj değişince bakıyoruz. Eskiden eski bir mesaja tepki verince ya da düzenleyince
  // (liste yenileniyor) son mesaj seninse en alta zıplıyordu; okuduğun yer kayboluyordu.
  let lastId: string | null = null;
  $effect(() => {
    const last = m.chat[m.chat.length - 1];
    m.unread = 0;
    const id = last?.id ?? null;
    if (id === lastId) return;
    // Önceki son mesaj listede yoksa liste baştan yüklendi: en alttan başla.
    const fresh = lastId === null || !untrack(() => m.chat.some((x) => x.id === lastId));
    lastId = id;
    toBottom(fresh || !!last?.mine);
  });
  // Klavye açılınca liste kısalır: son mesaj klavyenin altında kalmasın.
  $effect(() => {
    const vv = window.visualViewport;
    const keep = () => atBottom && list?.scrollTo({ top: list.scrollHeight });
    vv?.addEventListener("resize", keep);
    window.addEventListener("resize", keep);
    return () => {
      vv?.removeEventListener("resize", keep);
      window.removeEventListener("resize", keep);
    };
  });
  // Mesaja uzun basınca (ya da dokununca) işlem menüsü: tepki, yanıtla, düzenle, sil.
  // Hızlı tepkiler ve tam seçici bilgisayardakiyle aynı (lib/emoji.ts).
  let more = $state(false);
  let popped = $state("");
  let menu = $state<Chat | null>(null);
  let replyTo = $state<Chat | null>(null);
  let editing = $state<Chat | null>(null);
  let confirmDel = $state(false);
  let input = $state<HTMLInputElement | null>(null);
  const canManage = $derived(!!(m.team as { can_manage?: boolean } | null)?.can_manage);
  function openMenu(c: Chat) {
    if (c.deleted) return;
    menu = c;
    more = false;
    confirmDel = false;
  }
  async function react(c: Chat, emoji: string) {
    menu = null;
    const on = !(c.reactions ?? []).some((r) => r.emoji === emoji && r.mine);
    more = false;
    if (on) {
      remember(emoji);
      popped = `${c.id}/${emoji}`;
      setTimeout(() => { if (popped === `${c.id}/${emoji}`) popped = ""; }, 400);
    }
    try {
      m.updateChat(await api.react(c.id, emoji, on));
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  function reply(c: Chat) {
    menu = null;
    editing = null;
    replyTo = c;
    input?.focus();
  }
  function edit(c: Chat) {
    menu = null;
    replyTo = null;
    editing = c;
    text = c.text;
    input?.focus();
  }
  async function remove(c: Chat) {
    if (!confirmDel) { confirmDel = true; return; }
    menu = null;
    try {
      m.updateChat(await api.remove(c.id));
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  function cancelExtra() {
    if (editing) text = "";
    replyTo = null;
    editing = null;
  }
  const short = (s: string, n = 70) => (s.length > n ? s.slice(0, n) + "…" : s);
  // Alıntıya dokununca asıl mesaja kay ve bir an parlat, hangisi olduğu belli olsun.
  let flash = $state<string | null>(null);
  function jump(id: string) {
    const el = document.getElementById(`m-${id}`);
    if (!el) {
      m.notify(t("Asıl mesaj daha yukarıda; sohbette biraz yukarı kaydır."));
      return;
    }
    el.scrollIntoView({ block: "center", behavior: "smooth" });
    flash = id;
    setTimeout(() => flash === id && (flash = null), 1400);
  }
  // Alıntılar için tek seferlik harita: uzun sohbette her alıntıda listeyi baştan aramayalım.
  const byId = $derived(new Map(m.chat.map((x) => [x.id, x] as const)));
  const original = (id: string) => byId.get(id);
  async function copy(c: Chat) {
    menu = null;
    try {
      await navigator.clipboard.writeText(c.text);
      m.notify(t("Mesaj kopyalandı."));
    } catch {
      m.notify(t("Kopyalanamadı."), "error");
    }
  }
  let pressTimer: ReturnType<typeof setTimeout> | null = null;

  // Sohbette arama (bilgisayardaki gibi bütün geçmişte). Sonuca dokununca mesaj ekrandaysa oraya gidilir.
  let searchOpen = $state(false);
  let query = $state("");
  let found = $state<Chat[] | null>(null);
  let searchSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onQuery(e: Event) {
    clearTimeout(searchTimer);
    // bind:value bu olaydan sonra güncellenebiliyor; değeri doğrudan kutudan al.
    const q = (e.currentTarget as HTMLInputElement).value.trim();
    if (q.length < 2) {
      found = null;
      return;
    }
    const seq = ++searchSeq;
    searchTimer = setTimeout(async () => {
      const r = await api.searchChat(q).catch(() => []);
      if (seq === searchSeq) found = r.reverse();
    }, 250);
  }
  function closeSearch() {
    searchOpen = false;
    query = "";
    found = null;
  }
  function goTo(c: Chat) {
    if (!m.chat.some((x) => x.id === c.id)) {
      m.notify(t("Bu mesaj çok eski; ekranda yüklü olanların dışında."));
      return;
    }
    closeSearch();
    tick().then(() => jump(c.id));
  }
  $effect(() => {
    if (!searchOpen) return;
    const back = (ev: Event) => {
      ev.preventDefault();
      closeSearch();
    };
    window.addEventListener("rustsync-back", back);
    return () => window.removeEventListener("rustsync-back", back);
  });
  function pressStart(c: Chat) {
    pressTimer = setTimeout(() => openMenu(c), 450);
  }
  function pressEnd() {
    if (pressTimer) clearTimeout(pressTimer);
    pressTimer = null;
  }

  // Sohbete dosya/fotoğraf: her tür dosya gider, en fazla 100 MB. Yazılan metin ilk dosyanın açıklaması olur.
  const MAX_ATT = 100 * 1024 * 1024;
  const PART = 1024 * 1024;
  let picker = $state<HTMLInputElement | null>(null);
  let att = $state<{ name: string; got: number; size: number } | null>(null);
  let attStop = false;
  async function picked() {
    const files = [...(picker?.files ?? [])];
    if (picker) picker.value = "";
    await dosyalariGonder(files);
  }

  // Uzun yazı yapıştırınca kutu 2000 karakterde sessizce kesiyordu. Sığmayacaksa metin dosyası olarak gönder.
  function pasted(e: ClipboardEvent) {
    const yazi = e.clipboardData?.getData("text") ?? "";
    const el = e.currentTarget as HTMLInputElement;
    const secili = (el.selectionEnd ?? 0) - (el.selectionStart ?? 0);
    if (yazi.length <= 2000 - (text.length - secili)) return;
    e.preventDefault();
    const ad = `metin-${new Date().toISOString().slice(11, 19).replaceAll(":", "")}.txt`;
    m.notify(t("Yapıştırdığın yazı bir mesaja sığmıyor (en fazla 2000 karakter); dosya olarak eklendi."));
    dosyalariGonder([new File([yazi], ad, { type: "text/plain" })]);
  }

  async function dosyalariGonder(files: File[]) {
    let caption = text.trim();
    for (const f of files) {
      const name = f.name || "dosya";
      if (f.size > MAX_ATT) {
        m.notify(t("\"{name}\" 100 MB'tan büyük; büyük dosyaları paylaşılan bir klasörle gönder.", { name }), "error");
        continue;
      }
      attStop = false;
      att = { name, got: 0, size: f.size };
      try {
        const c = await upLocked(async () => {
          await api.upBegin(f.size);
          for (let off = 0; off < f.size; off += PART) {
            if (attStop) throw new Error(t("İptal edildi."));
            const got = await api.upPart(new Uint8Array(await f.slice(off, off + PART).arrayBuffer()));
            if (att) att.got = got;
          }
          if (attStop) throw new Error(t("İptal edildi."));
          return api.upChat(name, caption);
        });
        if (caption) {
          caption = "";
          text = "";
        }
        if (!m.chat.some((x) => x.id === c.id)) m.chat = [...m.chat, c];
        toBottom(true);
      } catch (e) {
        api.upCancel().catch(() => {});
        if (!attStop) m.notify(String(e), "error");
        if (attStop) break;
      } finally {
        att = null;
      }
    }
  }

  async function send() {
    const v = text.trim();
    if (sending) return;
    if (editing) {
      const target = editing;
      if (!v && !target.attachment) return;
      sending = true;
      try {
        if (v !== target.text) m.updateChat(await api.edit(target.id, v));
        editing = null;
        text = "";
      } catch (e) {
        m.notify(String(e), "error");
      } finally {
        sending = false;
      }
      return;
    }
    if (!v) return;
    sending = true;
    try {
      const c = await api.send(v, replyTo?.id);
      text = "";
      replyTo = null;
      if (!m.chat.some((x) => x.id === c.id)) m.chat = [...m.chat, c];
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      sending = false;
    }
  }
  async function loadImage(c: Chat) {
    if (!c.attachment || images[c.id]) return;
    try {
      const b = await api.attachment(c.attachment.path);
      images[c.id] = URL.createObjectURL(new Blob([b], { type: c.attachment.mime }));
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  $effect(() => () => Object.values(images).forEach((u) => URL.revokeObjectURL(u)));
</script>

<section class="chat">
  <div class="sbar">
    {#if searchOpen}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="sq" bind:value={query} oninput={onQuery} placeholder={t("Sohbette ara")} autofocus enterkeyhint="search" />
      <button class="sb" aria-label={t("Kapat")} onclick={closeSearch}>✕</button>
    {:else}
      <span class="grow"></span>
      <button class="sb" aria-label={t("Sohbette ara")} onclick={() => (searchOpen = true)}>
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" /></svg>
      </button>
    {/if}
  </div>
  {#if searchOpen && found}
    <div class="found">
      {#if !found.length}<p class="muted empty">{t("Sonuç yok.")}</p>{/if}
      {#each found as c (c.id)}
        <button class="hit" onclick={() => goTo(c)}>
          <span class="hm"><b style="color:{tone(c.from)}">{c.name}</b> <span class="faint">{dayLabel(c.at)} {time(c.at)}</span></span>
          <span class="ht">{short(c.text || c.attachment?.name || "", 140)}</span>
        </button>
      {/each}
    </div>
  {/if}
  <div class="msgs" bind:this={list} onscroll={onScroll} class:hidden={searchOpen && !!found}>
    {#if !m.chat.length}
      <p class="muted empty">{t("Henüz mesaj yok. İlk mesajı sen yaz.")}</p>
    {/if}
    {#each m.chat as c, i (c.id)}
      {#if i === 0 || day(c.at) !== day(m.chat[i - 1].at)}<p class="day">{dayLabel(c.at)}</p>{/if}
      <div class="msg" class:mine={c.mine} class:flash={flash === c.id} id="m-{c.id}">
        {#if !c.mine && (i === 0 || m.chat[i - 1].from !== c.from)}<span class="who" style="color:{tone(c.from)}">{c.name}</span>{/if}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="bubble" class:gone={c.deleted} oncontextmenu={(e) => { e.preventDefault(); openMenu(c); }} ontouchstart={() => pressStart(c)} ontouchend={pressEnd} ontouchmove={pressEnd}>
          {#if c.reply}
            {@const o = original(c.reply.id)}
            <!-- Alıntı: yazanın rengiyle bir şerit, adı ve iki satıra kadar metin. Eskiden tek satır gri yazıydı, kimin neyine cevap verildiği zor seçiliyordu. -->
            <button type="button" class="quote" style="--q: {tone(o?.from ?? c.reply.name)}" disabled={c.reply.missing} onclick={() => jump(c.reply!.id)}>
              {#if c.reply.missing}<span class="qt">{t("Asıl mesaj silinmiş ya da henüz gelmedi")}</span>{:else}<b class="qn">{o?.mine ? t("Sen") : c.reply.name}</b><span class="qt">{#if o?.attachment && !c.reply.text}📎 {/if}{c.reply.text || o?.attachment?.name || t("(ek)")}</span>{/if}
            </button>
          {/if}
          {#if c.deleted}<p class="del">{t("Bu mesaj silindi.")}</p>{/if}
          {#if c.text}<p>{#each segments(c.text, names, myName) as sg}{#if sg.mention}<span class="mention" class:me={sg.me}>{sg.text}</span>{:else}{sg.text}{/if}{/each}</p>{/if}
          {#if c.attachment}
            {#if c.attachment.kind === "image"}
              {#if images[c.id]}<img src={images[c.id]} alt={c.attachment.name} />{:else}<button class="att" onclick={() => loadImage(c)}>🖼 {c.attachment.name} · {t("Göster")}</button>{/if}
            {:else}
              <!-- masaüstündeki gibi küçük dosya kartı: solda uzantı, yanında ad ve boyut -->
              <span class="fcard"><span class="ext">{(c.attachment.name.split(".").pop() ?? "").slice(0, 4).toUpperCase() || "?"}</span><span class="fmeta"><span class="fname">{c.attachment.name}</span><span class="fsize">{bytes(c.attachment.size)}</span></span></span>
            {/if}
          {/if}
          <span class="at">{#if c.edited_at}{t("(düzenlendi)")} {/if}{time(c.at)}</span>
        </div>
        {#if c.reactions?.length}
          <div class="reacts">
            {#each c.reactions as r (r.emoji)}
              <button type="button" class="rc" class:on={r.mine} class:pop={popped === `${c.id}/${r.emoji}`} aria-pressed={r.mine} onclick={() => react(c, r.emoji)}><span class="e">{r.emoji}</span><span class="n">{r.count}</span></button>
            {/each}
            {#if !c.deleted}
              <button type="button" class="rc add" aria-label={t("Tepki ekle")} onclick={() => { openMenu(c); more = true; }}>
                <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><circle cx="7" cy="8.5" r="5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5.2 9.8c.5.6 1.1.9 1.8.9s1.3-.3 1.8-.9M5.4 7h.01M8.6 7h.01M12.5 1.5v4M10.5 3.5h4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
              </button>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>
  {#if replyTo || editing}
    <div class="bar">
      <span class="grow">{#if editing}{t("Düzenleniyor")}{:else if replyTo}{t("Yanıtlanıyor:")} <b>{replyTo.mine ? t("Sen") : replyTo.name}</b> {short(replyTo.text || replyTo.attachment?.name || "", 50)}{/if}</span>
      <button type="button" class="x" aria-label={t("Vazgeç")} onclick={cancelExtra}>×</button>
    </div>
  {/if}
  {#if att}
    <div class="bar">
      <span class="grow">📎 {att.name} · {att.size ? Math.floor((att.got / att.size) * 100) : 100}%</span>
      <button type="button" class="x" aria-label={t("Vazgeç")} onclick={() => (attStop = true)}>×</button>
    </div>
  {/if}
  {#if m.team?.my_perms && !m.team.my_perms.chat}
    <p class="noperm">{t("Bu ekipte sohbete yazma iznin yok.")}</p>
  {:else}
  <form class="compose" onsubmit={(e) => (e.preventDefault(), send())}>
    {#if !editing}
      <button type="button" class="clip" aria-label={t("Dosya ya da fotoğraf ekle")} disabled={!!att} onclick={() => picker?.click()}>
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 11.5l-8.6 8.6a5.5 5.5 0 0 1-7.8-7.8l9.2-9.2a3.7 3.7 0 0 1 5.2 5.2l-9.2 9.2a1.8 1.8 0 0 1-2.6-2.6l8.5-8.5" /></svg>
      </button>
      <input bind:this={picker} type="file" multiple hidden onchange={picked} />
    {/if}
    <input bind:this={input} bind:value={text} onpaste={pasted} placeholder={t("Mesaj yaz…")} maxlength="2000" enterkeyhint="send" autocomplete="off" />
    <button class="primary" type="submit" disabled={(!text.trim() && !editing?.attachment) || sending} aria-label={editing ? t("Kaydet") : t("Gönder")}>
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6" /></svg>
    </button>
  </form>
  {/if}
  {#if menu}
    {@const c = menu}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="sheet-bg" onclick={() => (menu = null)}>
      <div class="sheet" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <span class="grip" aria-hidden="true"></span>
        {#if more}
          <EmojiPicker compact mine={(c.reactions ?? []).filter((r) => r.mine).map((r) => r.emoji)} onpick={(e) => react(c, e)} />
        {:else}
          <div class="emojis">
            {#each QUICK as e (e)}
              <button type="button" role="menuitem" class:on={(c.reactions ?? []).some((r) => r.emoji === e && r.mine)} aria-label={t("{e} ile tepki ver", { e })} onclick={() => react(c, e)}>{e}</button>
            {/each}
            <button type="button" class="more" role="menuitem" aria-label={t("Başka tepki")} onclick={() => (more = true)}>
              <svg viewBox="0 0 16 16" width="20" height="20" aria-hidden="true"><path d="M8 3.5v9M3.5 8h9" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
            </button>
          </div>
          <div class="acts">
            <button type="button" role="menuitem" onclick={() => reply(c)}>
              <svg viewBox="0 0 16 16" width="18" height="18" aria-hidden="true"><path d="M6.5 4 3 7.5 6.5 11M3.5 7.5h6a3.5 3.5 0 0 1 3.5 3.5v1" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
              {t("Yanıtla")}
            </button>
            {#if c.text && !c.deleted}
              <button type="button" role="menuitem" onclick={() => copy(c)}>
                <svg viewBox="0 0 16 16" width="18" height="18" aria-hidden="true"><rect x="5" y="5" width="8.5" height="8.5" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M10.5 3.5V3a1 1 0 0 0-1-1H3a1 1 0 0 0-1 1v6.5a1 1 0 0 0 1 1h.5" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
                {t("Kopyala")}
              </button>
            {/if}
            {#if c.mine}
              <button type="button" role="menuitem" onclick={() => edit(c)}>
                <svg viewBox="0 0 16 16" width="18" height="18" aria-hidden="true"><path d="M10.5 2.8l2.7 2.7L6 12.7l-3.3.6.6-3.3z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg>
                {t("Düzenle")}
              </button>
            {/if}
            {#if c.mine || canManage}
              <button type="button" role="menuitem" class="danger" onclick={() => remove(c)}>
                <svg viewBox="0 0 16 16" width="18" height="18" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M7 7v4M9 7v4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
                {confirmDel ? t("Silmek için tekrar bas") : t("Sil")}
              </button>
            {/if}
          </div>
        {/if}
        <button type="button" class="ghost" onclick={() => (menu = null)}>{t("Vazgeç")}</button>
      </div>
    </div>
  {/if}
</section>

<style>
  .noperm { margin: 0; padding: 14px 16px calc(14px + env(safe-area-inset-bottom)); border-top: 1px solid var(--line); color: var(--muted); font-size: 13.5px; text-align: center; }
  .chat { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .sbar { display: flex; align-items: center; gap: 8px; padding: 6px 10px 0; }
  .sbar .grow { flex: 1; }
  .sb { width: 38px; height: 38px; min-height: 0; padding: 0; display: grid; place-items: center; border-radius: 10px; background: transparent; border-color: transparent; color: var(--muted); }
  .sq { flex: 1; height: 40px; font-size: 15px; }
  .found { flex: 1; min-height: 0; overflow: auto; padding: 8px 12px; display: flex; flex-direction: column; gap: 6px; }
  .hit { all: unset; box-sizing: border-box; display: flex; flex-direction: column; gap: 3px; padding: 10px 12px; border-radius: 12px; border: 1px solid var(--line); background: var(--ink-2); }
  .hm { font-size: 12.5px; }
  .ht { font-size: 14.5px; word-break: break-word; }
  .msgs.hidden { display: none; }
  .msgs { flex: 1; min-height: 0; overflow: auto; padding: 12px 12px 4px; display: flex; flex-direction: column; gap: 4px; -webkit-overflow-scrolling: touch; }
  .empty { margin: auto; }
  .day { align-self: center; margin: 10px 0 4px; font-size: 11.5px; color: var(--faint); }
  .msg { display: flex; flex-direction: column; align-items: flex-start; max-width: 85%; }
  .msg.mine { align-self: flex-end; align-items: flex-end; }
  .who { font-size: 12px; font-weight: 600; margin: 6px 0 2px 10px; }
  .bubble { padding: 8px 12px 6px; border-radius: 16px; background: var(--ink-3); border: 1px solid var(--line); display: flex; flex-direction: column; gap: 4px; min-width: 60px; }
  .mine .bubble { background: rgba(91, 140, 255, 0.22); border-color: rgba(91, 140, 255, 0.35); }
  .bubble p { white-space: pre-wrap; word-break: break-word; font-size: 15px; }
  .mention { color: var(--accent-hi, #8fb0ff); font-weight: 600; }
  .mention.me { background: rgba(251, 146, 60, 0.16); color: var(--warn, #fb923c); border-radius: 4px; padding: 0 3px; }
  .bubble img { max-width: 100%; border-radius: 10px; }
  .fcard { display: flex; align-items: center; gap: 10px; padding: 8px 10px 8px 8px; margin: 2px 0; border-radius: 12px; background: rgba(255, 255, 255, 0.04); border: 1px solid var(--line); max-width: 100%; box-sizing: border-box; }
  .ext { flex: none; width: 38px; height: 38px; border-radius: 9px; display: grid; place-items: center; font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; color: var(--accent-hi); background: var(--accent-soft); }
  .fmeta { display: flex; flex-direction: column; min-width: 0; }
  .fname { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fsize { font-size: 12px; color: var(--faint); }
  .att { font-size: 13px; color: var(--signal); text-align: left; padding: 0; border: none; background: none; }
  .at { align-self: flex-end; font-size: 10.5px; color: var(--faint); }
  .bubble { -webkit-user-select: none; user-select: none; -webkit-touch-callout: none; }
  .bubble.gone .del { font-style: italic; color: var(--faint); font-size: 14px; }
  .quote { display: flex; flex-direction: column; gap: 1px; width: 100%; min-width: 160px; box-sizing: border-box; margin-bottom: 4px; padding: 6px 10px; border: none; border-left: 3px solid var(--q); border-radius: 8px; background: color-mix(in srgb, var(--q) 13%, transparent); text-align: left; font: inherit; }
  .quote .qn { color: var(--q); font-size: 12.5px; font-weight: 700; }
  .quote .qt { color: var(--text); opacity: 0.8; font-size: 13px; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; word-break: break-word; }
  .msg.flash .bubble { animation: flash 1.3s ease-out; }
  @keyframes flash { 0%, 30% { box-shadow: 0 0 0 3px var(--accent); } 100% { box-shadow: 0 0 0 0 transparent; } }
  .reacts { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; margin-top: 4px; }
  .mine .reacts { justify-content: flex-end; }
  .rc { display: inline-flex; align-items: center; gap: 5px; height: 30px; padding: 0 10px 0 8px; border: 1px solid var(--line); border-radius: 999px; background: var(--ink-2); color: var(--text); -webkit-tap-highlight-color: transparent; }
  .rc .e { font-size: 16px; line-height: 1; }
  .rc .n { font-size: 12.5px; font-weight: 600; font-variant-numeric: tabular-nums; color: var(--muted); }
  .rc.on { border-color: rgba(91, 140, 255, 0.55); background: rgba(91, 140, 255, 0.16); }
  .rc.on .n { color: var(--accent-hi); }
  .rc.pop { animation: rc-pop 360ms cubic-bezier(0.3, 1.6, 0.5, 1); }
  @keyframes rc-pop { 40% { transform: scale(1.18); } }
  .rc.add { width: 34px; padding: 0; justify-content: center; color: var(--faint); }
  .bar { display: flex; align-items: center; gap: 8px; padding: 6px 10px; border-top: 1px solid var(--line); background: var(--ink-2); font-size: 13px; }
  .bar .grow { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar .x { width: 34px; height: 34px; padding: 0; border: none; background: none; color: var(--muted); font-size: 20px; }
  .sheet-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.45); display: flex; align-items: flex-end; z-index: 50; }
  .sheet { width: 100%; padding: 12px 12px calc(12px + env(safe-area-inset-bottom)); border-radius: 18px 18px 0 0; background: var(--ink-2); border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: 6px; }
  .grip { width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); align-self: center; margin-bottom: 4px; }
  .acts { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; overflow: hidden; }
  .acts button { display: flex; align-items: center; gap: 12px; min-height: 50px; padding: 0 16px; border: none; border-radius: 0; background: transparent; text-align: left; font-size: 16px; color: var(--text); }
  .acts button + button { border-top: 1px solid var(--line); }
  .acts button svg { color: var(--muted); flex: none; }
  .acts .danger, .acts .danger svg { color: var(--bad, #f87171); }
  .sheet .ghost { text-align: center; background: transparent; border-color: transparent; color: var(--muted); }
  .emojis { display: flex; justify-content: space-between; padding: 2px 2px 10px; }
  .emojis button { width: 44px; height: 44px; padding: 0; border: 1px solid transparent; border-radius: 50%; background: var(--ink-3); font-size: 23px; display: grid; place-items: center; transition: transform 120ms cubic-bezier(0.3, 1.4, 0.5, 1); }
  .emojis button:active { transform: scale(0.88); }
  .emojis button.on { border-color: rgba(91, 140, 255, 0.55); background: rgba(91, 140, 255, 0.18); }
  .emojis .more { color: var(--muted); }
  .compose { display: flex; gap: 8px; padding: 8px 10px; border-top: 1px solid var(--line); background: var(--ink-2); }
  .compose input { flex: 1; height: 46px; font-size: 16px; border-radius: 23px; padding: 0 16px; }
  .compose .clip { background: transparent; border-color: transparent; color: var(--muted); }
  .compose button { width: 46px; height: 46px; padding: 0; border-radius: 50%; display: grid; place-items: center; }
</style>
