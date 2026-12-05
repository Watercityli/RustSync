<script lang="ts">
  import { tick } from "svelte";
  import { api, clock } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Avatar from "../lib/Avatar.svelte";

  let text = $state("");
  let sending = $state(false);
  let list: HTMLElement | undefined = $state();

  function dayLabel(t: number) {
    const d = new Date(t * 1000);
    const today = new Date();
    const y = new Date();
    y.setDate(today.getDate() - 1);
    if (d.toDateString() === today.toDateString()) return "Bugün";
    if (d.toDateString() === y.toDateString()) return "Dün";
    return d.toLocaleDateString("tr-TR", { day: "numeric", month: "long" });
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

  async function send() {
    const t = text.trim();
    if (!t || sending) return;
    sending = true;
    try {
      const m = await api.sendChat(t);
      app.chat = [...app.chat, m];
      text = "";
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      sending = false;
    }
  }
</script>

<section class="chat">
  <header>
    <h1>Sohbet</h1>
    <p class="muted">{app.team?.name} · Mesajlar çevrim dışı üyelere açıldıklarında ulaşır.</p>
  </header>
  <div class="list" bind:this={list}>
    {#if app.chat.length === 0}
      <p class="muted empty">Henüz mesaj yok. Ekibe ilk mesajı sen yaz.</p>
    {/if}
    {#each blocks as b, i (b.items[0].id)}
      {#if b.day}<div class="day"><span>{b.day}</span></div>{/if}
      <div class="block" class:mine={b.mine}>
        <Avatar id={b.from} name={b.name} size={32} />
        <div class="body">
          <div class="who"><strong>{b.mine ? "Sen" : b.name}</strong> <span class="faint num">{clock(b.at)}</span></div>
          {#each b.items as m (m.id)}<p class="msg">{m.text}</p>{/each}
        </div>
      </div>
      {#if i === blocks.length - 1}<span></span>{/if}
    {/each}
  </div>
  <form class="composer" onsubmit={(e) => { e.preventDefault(); send(); }}>
    <textarea
      rows="2"
      maxlength="2000"
      bind:value={text}
      placeholder="Ekibe bir mesaj yaz"
      onkeydown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); } }}
    ></textarea>
    <button class="primary" disabled={!text.trim() || sending}>Gönder</button>
  </form>
</section>

<style>
  .chat { height: 100%; display: flex; flex-direction: column; gap: 14px; max-width: 860px; }
  header p { margin-top: 4px; }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 14px; padding-right: 6px; min-height: 200px; }
  .empty { margin: auto; }
  .day { display: flex; align-items: center; gap: 10px; color: var(--faint); font-size: 12px; }
  .day::before, .day::after { content: ""; flex: 1; height: 1px; background: var(--line); }
  .block { display: flex; gap: 12px; align-items: flex-start; }
  .body { min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .who { font-size: 13px; }
  .msg { margin: 0; white-space: pre-wrap; word-break: break-word; line-height: 1.5; }
  .block.mine .who strong { color: #bcd0ff; }
  .composer { display: flex; gap: 10px; align-items: flex-end; padding-top: 10px; border-top: 1px solid var(--line); }
  .composer textarea { font-family: inherit; font-size: 14px; resize: none; }
</style>
