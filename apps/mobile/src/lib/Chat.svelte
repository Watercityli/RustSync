<script lang="ts">
  import { tick } from "svelte";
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
  $effect(() => {
    const last = m.chat[m.chat.length - 1];
    m.unread = 0;
    toBottom(!!last?.mine);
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
  const QUICK = ["👍", "❤️", "😂", "🎉", "😮", "😢", "🙏", "🔥"];
  let menu = $state<Chat | null>(null);
  let replyTo = $state<Chat | null>(null);
  let editing = $state<Chat | null>(null);
  let confirmDel = $state(false);
  let input = $state<HTMLInputElement | null>(null);
  const canManage = $derived(!!(m.team as { can_manage?: boolean } | null)?.can_manage);
  function openMenu(c: Chat) {
    if (c.deleted) return;
    menu = c;
    confirmDel = false;
  }
  async function react(c: Chat, emoji: string) {
    menu = null;
    const on = !(c.reactions ?? []).some((r) => r.emoji === emoji && r.mine);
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
  function jump(id: string) {
    const el = document.getElementById(`m-${id}`);
    el?.scrollIntoView({ block: "center", behavior: "smooth" });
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
      <div class="msg" class:mine={c.mine} id="m-{c.id}">
        {#if !c.mine && (i === 0 || m.chat[i - 1].from !== c.from)}<span class="who" style="color:{tone(c.from)}">{c.name}</span>{/if}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="bubble" class:gone={c.deleted} oncontextmenu={(e) => { e.preventDefault(); openMenu(c); }} ontouchstart={() => pressStart(c)} ontouchend={pressEnd} ontouchmove={pressEnd}>
          {#if c.reply}
            <button type="button" class="quote" disabled={c.reply.missing} onclick={() => jump(c.reply!.id)}>
              {#if c.reply.missing}{t("Asıl mesaj silinmiş ya da henüz gelmedi")}{:else}<b>{c.reply.name}</b> {short(c.reply.text || t("(ek)"))}{/if}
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
              <button type="button" class="rc" class:on={r.mine} aria-pressed={r.mine} onclick={() => react(c, r.emoji)}>{r.emoji} {r.count}</button>
            {/each}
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
    <input bind:this={input} bind:value={text} placeholder={t("Mesaj yaz…")} maxlength="2000" enterkeyhint="send" autocomplete="off" />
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
        <div class="emojis">
          {#each QUICK as e (e)}<button type="button" role="menuitem" onclick={() => react(c, e)}>{e}</button>{/each}
        </div>
        <button type="button" role="menuitem" onclick={() => reply(c)}>↩ {t("Yanıtla")}</button>
        {#if c.mine}<button type="button" role="menuitem" onclick={() => edit(c)}>✎ {t("Düzenle")}</button>{/if}
        {#if c.mine || canManage}
          <button type="button" role="menuitem" class="danger" onclick={() => remove(c)}>🗑 {confirmDel ? t("Silmek için tekrar bas") : t("Sil")}</button>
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
  .quote { display: block; max-width: 100%; padding: 4px 8px; border: none; border-left: 3px solid rgba(91, 140, 255, 0.6); border-radius: 6px; background: rgba(255, 255, 255, 0.05); color: var(--muted); font-size: 12.5px; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .reacts { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 3px; }
  .rc { padding: 2px 9px; min-height: 28px; border: 1px solid var(--line); border-radius: 999px; background: var(--ink-3); color: var(--text); font-size: 13px; }
  .rc.on { border-color: rgba(91, 140, 255, 0.6); background: rgba(91, 140, 255, 0.2); }
  .bar { display: flex; align-items: center; gap: 8px; padding: 6px 10px; border-top: 1px solid var(--line); background: var(--ink-2); font-size: 13px; }
  .bar .grow { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar .x { width: 34px; height: 34px; padding: 0; border: none; background: none; color: var(--muted); font-size: 20px; }
  .sheet-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.45); display: flex; align-items: flex-end; z-index: 50; }
  .sheet { width: 100%; padding: 12px 12px calc(12px + env(safe-area-inset-bottom)); border-radius: 18px 18px 0 0; background: var(--ink-2); border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: 6px; }
  .sheet > button { min-height: 48px; text-align: left; padding: 0 14px; border-radius: 12px; font-size: 16px; }
  .sheet .danger { color: var(--bad, #f87171); }
  .sheet .ghost { text-align: center; background: transparent; border-color: transparent; color: var(--muted); }
  .emojis { display: flex; justify-content: space-between; padding: 4px 2px 8px; }
  .emojis button { width: 42px; height: 42px; padding: 0; border: none; border-radius: 50%; background: var(--ink-3); font-size: 22px; }
  .compose { display: flex; gap: 8px; padding: 8px 10px; border-top: 1px solid var(--line); background: var(--ink-2); }
  .compose input { flex: 1; height: 46px; font-size: 16px; border-radius: 23px; padding: 0 16px; }
  .compose .clip { background: transparent; border-color: transparent; color: var(--muted); }
  .compose button { width: 46px; height: 46px; padding: 0; border-radius: 50%; display: grid; place-items: center; }
</style>
