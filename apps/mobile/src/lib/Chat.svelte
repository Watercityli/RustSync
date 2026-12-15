<script lang="ts">
  import { tick } from "svelte";
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, hue, type Chat } from "./api";
  import { m } from "./state.svelte";

  let text = $state("");
  let sending = $state(false);
  let list = $state<HTMLElement | null>(null);
  // Resim ekleri istenince yüklenir (telefonda RAM ve veri harcamasın).
  let images = $state<Record<string, string>>({});

  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
  const day = (at: number) => new Date(at * 1000).toLocaleDateString(i18n.locale, { day: "numeric", month: "long" });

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
  async function send() {
    const v = text.trim();
    if (!v || sending) return;
    sending = true;
    try {
      const c = await api.send(v);
      text = "";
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
  <div class="msgs" bind:this={list} onscroll={onScroll}>
    {#if !m.chat.length}
      <p class="muted empty">{t("Henüz mesaj yok. İlk mesajı sen yaz.")}</p>
    {/if}
    {#each m.chat as c, i (c.id)}
      {#if i === 0 || day(c.at) !== day(m.chat[i - 1].at)}<p class="day">{day(c.at)}</p>{/if}
      <div class="msg" class:mine={c.mine}>
        {#if !c.mine && (i === 0 || m.chat[i - 1].from !== c.from)}<span class="who" style="color:hsl({hue(c.from)} 70% 72%)">{c.name}</span>{/if}
        <div class="bubble">
          {#if c.text}<p>{c.text}</p>{/if}
          {#if c.attachment}
            {#if c.attachment.kind === "image"}
              {#if images[c.id]}<img src={images[c.id]} alt={c.attachment.name} />{:else}<button class="att" onclick={() => loadImage(c)}>🖼 {c.attachment.name} · {t("Göster")}</button>{/if}
            {:else}
              <span class="att">📎 {c.attachment.name} · {bytes(c.attachment.size)}</span>
            {/if}
          {/if}
          <span class="at">{time(c.at)}</span>
        </div>
      </div>
    {/each}
  </div>
  <form class="compose" onsubmit={(e) => (e.preventDefault(), send())}>
    <input bind:value={text} placeholder={t("Mesaj yaz…")} maxlength="4000" enterkeyhint="send" autocomplete="off" />
    <button class="primary" type="submit" disabled={!text.trim() || sending} aria-label={t("Gönder")}>
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6" /></svg>
    </button>
  </form>
</section>

<style>
  .chat { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .msgs { flex: 1; min-height: 0; overflow: auto; padding: 12px 12px 4px; display: flex; flex-direction: column; gap: 4px; -webkit-overflow-scrolling: touch; }
  .empty { margin: auto; }
  .day { align-self: center; margin: 10px 0 4px; font-size: 11.5px; color: var(--faint); }
  .msg { display: flex; flex-direction: column; align-items: flex-start; max-width: 85%; }
  .msg.mine { align-self: flex-end; align-items: flex-end; }
  .who { font-size: 12px; font-weight: 600; margin: 6px 0 2px 10px; }
  .bubble { padding: 8px 12px 6px; border-radius: 16px; background: var(--ink-3); border: 1px solid var(--line); display: flex; flex-direction: column; gap: 4px; min-width: 60px; }
  .mine .bubble { background: rgba(91, 140, 255, 0.22); border-color: rgba(91, 140, 255, 0.35); }
  .bubble p { white-space: pre-wrap; word-break: break-word; font-size: 15px; }
  .bubble img { max-width: 100%; border-radius: 10px; }
  .att { font-size: 13px; color: var(--signal); text-align: left; padding: 0; border: none; background: none; }
  .at { align-self: flex-end; font-size: 10.5px; color: var(--faint); }
  .compose { display: flex; gap: 8px; padding: 8px 10px; border-top: 1px solid var(--line); background: var(--ink-2); }
  .compose input { flex: 1; height: 46px; font-size: 16px; border-radius: 23px; padding: 0 16px; }
  .compose button { width: 46px; height: 46px; padding: 0; border-radius: 50%; display: grid; place-items: center; }
</style>
