<script lang="ts">
  import { t, i18n } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes, type Member, type Perms, type Role, type RolePerms } from "./api";
  import Avatar from "../../../desktop/src/lib/Avatar.svelte";
  import { m } from "./state.svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { canUpdate } from "./android";
  import { upd } from "./update.svelte";
  import InviteSheet from "./InviteSheet.svelte";
  import { dnd, type DndMode } from "../../../desktop/src/lib/dnd.svelte";
  const DND: { id: DndMode; label: string }[] = [
    { id: "off", label: "Kapalı" },
    { id: "1h", label: "1 saat" },
    { id: "morning", label: "Sabaha kadar" },
    { id: "forever", label: "Sürekli" },
  ];

  let version = $state("");
  getVersion().then((v) => (version = v)).catch(() => {});

  // Bilgisayardaki Ekip ayarlarıyla aynı kurallar: sahip yönetici atar, sahip ve yöneticiler
  // üye çıkarır, adı ve kuralları değiştirir. Telefon artık ekibin sahibi de olabilir.
  const RANK: Record<Role, number> = { viewer: -1, member: 0, admin: 1, owner: 2 };
  const ROLE_NAME: Record<Role, string> = { owner: "Sahip", admin: "Yönetici", member: "Üye", viewer: "İzleyici" };
  // Rol izinleri (bilgisayardaki tablonun aynısı; sahip değiştirir). Motorun varsayılanı:
  const DEFAULT_PERMS: RolePerms = {
    viewer: { edit: false, share: false, lock: false, chat: true },
    member: { edit: true, share: true, lock: true, chat: true },
    admin: { edit: true, share: true, lock: true, chat: true },
  };
  const PERM_ROWS: { key: keyof Perms; label: string }[] = [
    { key: "edit", label: "Dosyaları değiştirme" },
    { key: "share", label: "Klasör paylaşma" },
    { key: "lock", label: "Dosya kilitleme" },
    { key: "chat", label: "Sohbete yazma" },
  ];
  const ROLES = ["viewer", "member", "admin"] as const;
  const perms = $derived(m.team?.perms ?? DEFAULT_PERMS);
  function togglePerm(role: keyof RolePerms, key: keyof Perms) {
    const next: RolePerms = { viewer: { ...perms.viewer }, member: { ...perms.member }, admin: { ...perms.admin } };
    next[role][key] = !next[role][key];
    run(() => api.setRolePerms(next), t("İzinler değişti; ekipteki herkese gidiyor."));
  }
  // Mobil veride bundan büyükse sor (MB). 0: her zaman.
  const ASK = [0, 10, 50, 200] as const;
  const KEEP = [null, 3, 5, 10, 25, 50, 100] as const;

  const team = $derived(m.team!);
  const members = $derived(
    [...(team?.members ?? [])].sort((a, b) => RANK[b.role ?? "member"] - RANK[a.role ?? "member"] || Number(b.me) - Number(a.me) || a.name.localeCompare(b.name, "tr")),
  );
  const online = $derived(members.filter((p) => p.me || p.online === true).length);
  const isOwner = $derived(team?.my_role === "owner");

  let teamName = $state("");
  $effect(() => {
    teamName = m.team?.name ?? "";
  });
  let busy = $state(false);
  let sheet = $state<Member | null>(null);
  let confirmKick = $state(false);
  let confirmLeave = $state(false);

  function canRemove(p: Member) {
    return !p.me && team.can_manage && p.role !== "owner" && RANK[team.my_role] >= RANK[p.role];
  }
  const canAct = (p: Member) => (isOwner && !p.me && p.role !== "owner") || canRemove(p);
  function joined(at: number) {
    if (!at) return "";
    return new Date(at * (at > 1e12 ? 1 : 1000)).toLocaleDateString(i18n.locale, { day: "numeric", month: "short", year: "numeric" });
  }

  async function run(f: () => Promise<unknown>, ok?: string) {
    busy = true;
    try {
      await f();
      await m.refresh();
      if (ok) m.notify(ok);
    } catch (e) {
      m.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }
  function rename() {
    const n = teamName.trim();
    if (!n || n === team.name) return;
    run(() => api.renameTeam(n), t("Ekip adı değişti."));
  }
  function openSheet(p: Member) {
    if (!canAct(p)) return;
    sheet = p;
    confirmKick = false;
  }
  function setRole(p: Member, role: Role) {
    sheet = null;
    const msg = role === "admin" ? t("{name} artık yönetici.", { name: p.name }) : role === "viewer" ? t("{name} artık izleyici: dosyalara bakabilir, değiştiremez.", { name: p.name }) : t("{name} artık üye.", { name: p.name });
    run(() => api.setRole(p.id, role), msg);
  }
  function kick(p: Member) {
    if (!confirmKick) {
      confirmKick = true;
      return;
    }
    sheet = null;
    run(() => api.removeMember(p.id), t("{name} ekipten çıkarıldı. Artık bu ekibin klasörlerine bağlanamaz.", { name: p.name }));
  }
  function setKeep(k: number | null) {
    if (k === team.settings.keep_versions) return;
    run(
      () => api.setTeamSettings({ ...team.settings, keep_versions: k }),
      k === null ? t("Tüm sürümler saklanacak.") : t("Her dosyanın son {n} sürümü saklanacak; eskileri boştayken temizlenir.", { n: k }),
    );
  }
  function toggleInvite() {
    run(() => api.setTeamSettings({ ...team.settings, members_can_invite: !team.settings.members_can_invite }));
  }
  function invite() {
    m.inviteOpen = true;
    if (m.invite.kind !== "open") m.newInvite();
  }

  async function leave() {
    try {
      await api.leave();
      confirmLeave = false;
      m.chat = [];
      await m.refresh();
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  // Hız sınırı (KB/sn, 0 sınırsız): telefonun mobil verisi bitmesin.
  let up = $state(0);
  let down = $state(0);
  api.speedLimits().then(([u, d]) => ((up = u), (down = d))).catch(() => {});
  async function saveSpeed() {
    try {
      await api.setSpeedLimits(Math.max(0, Math.round(up || 0)), Math.max(0, Math.round(down || 0)));
      m.notify(t("Hız sınırı kaydedildi."));
    } catch (e) {
      m.notify(String(e), "error");
    }
  }
  async function clear() {
    const n = await api.clearCache().catch(() => 0);
    m.notify(t("{size} yer açıldı.", { size: bytes(n) }));
  }

  $effect(() => {
    if (!sheet) return;
    const back = (ev: Event) => {
      ev.preventDefault();
      sheet = null;
    };
    window.addEventListener("rustsync-back", back);
    return () => window.removeEventListener("rustsync-back", back);
  });
</script>

{#if team}
<section class="team">
  <div class="head">
    <div class="crest" aria-hidden="true">{team.name.slice(0, 1).toUpperCase()}</div>
    <div class="grow">
      {#if team.can_manage}
        <input class="rename" bind:value={teamName} maxlength="60" aria-label={t("Ekip adı")} onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()} onblur={rename} />
      {:else}
        <h2>{team.name}</h2>
      {/if}
      <p class="muted">{t("{n} üye", { n: members.length })} · {t("{n} çevrim içi", { n: online })} · <span class="role r-{team.my_role}">{t(ROLE_NAME[team.my_role])}</span></p>
    </div>
  </div>
  {#if team.can_invite}
    <button class="primary big" onclick={invite}>
      <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
      {t("Davet et")}
    </button>
  {/if}

  <h3 class="sub">{t("Üyeler")}</h3>
  <ul class="list">
    {#each members as p (p.id)}
      <li>
        <button class="mrow" disabled={!canAct(p)} onclick={() => openSheet(p)}>
          <Avatar id={p.id} name={p.name} size={34} online={p.me ? true : p.online === true} />
          <span class="who">
            <span class="nm">{p.name}{#if p.me}<span class="faint">&nbsp;{t("(sen)")}</span>{/if}</span>
            <span class="faint small">
              {p.me ? t("bu telefon") : p.online ? t("Çevrim içi") : p.online === false ? t("Çevrim dışı") : t("Bakılıyor")}{#if p.joined_at}&nbsp;· {joined(p.joined_at)}{/if}
            </span>
          </span>
          {#if p.role && p.role !== "member"}<span class="role r-{p.role}">{t(ROLE_NAME[p.role])}</span>{/if}
          {#if canAct(p)}<span class="dots" aria-hidden="true">⋯</span>{/if}
        </button>
      </li>
    {/each}
  </ul>

  <h3 class="sub">{t("Ekip kuralları")}</h3>
  <div class="list">
    <div class="rule">
      <span class="nm">{t("Üyeler davet edebilsin")}</span>
      <button class="toggle" class:on={team.settings.members_can_invite} role="switch" aria-checked={team.settings.members_can_invite} aria-label={t("Üyeler davet edebilsin")} disabled={!team.can_manage || busy} onclick={toggleInvite}><span class="knob"></span>{team.settings.members_can_invite ? t("Açık") : t("Kapalı")}</button>
    </div>
    <div class="rule col">
      <span class="nm">{t("Sürüm geçmişi")}</span>
      <span class="faint small">{t("Her dosyanın kaç eski sürümü tutulsun? Az tutmak yer kazandırır. Son 48 saatin sürümleri ve dosyaların şu anki hâli her zaman korunur.")}</span>
      <div class="seg wrap" role="radiogroup" aria-label={t("Saklanacak sürüm sayısı")}>
        {#each KEEP as k (k)}
          <button role="radio" aria-checked={team.settings.keep_versions === k} class:on={team.settings.keep_versions === k} disabled={!team.can_manage || busy} onclick={() => setKeep(k)}>{k === null ? t("Hepsi") : k}</button>
        {/each}
      </div>
    </div>
    {#if !team.can_manage}<p class="faint small pad">{t("Sadece sahip ve yöneticiler değiştirebilir")}</p>{/if}
  </div>

  <h3 class="sub">{t("Roller ne yapabilir?")}</h3>
  <div class="list">
    <table class="perm">
      <thead><tr><th></th>{#each ROLES as r (r)}<th>{t(ROLE_NAME[r])}</th>{/each}</tr></thead>
      <tbody>
        {#each PERM_ROWS as row (row.key)}
          <tr>
            <td>{t(row.label)}</td>
            {#each ROLES as r (r)}
              <td><button class="pc" class:on={perms[r][row.key]} role="switch" aria-checked={perms[r][row.key]} aria-label={t("{role}: {perm}", { role: t(ROLE_NAME[r]), perm: t(row.label) })} disabled={!isOwner || busy} onclick={() => togglePerm(r, row.key)}>{perms[r][row.key] ? "✓" : "–"}</button></td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="faint small pad">{isOwner ? t("Sahip her şeyi yapar. Kutulara basarak değiştir.") : t("Sadece sahip değiştirebilir")}</p>
  </div>

  <h3 class="sub">{t("Bu telefon")}</h3>
  <div class="list">
    <div class="item">
      <span class="nm">{t("Dil")}</span>
      <div class="seg">
        <button class:on={i18n.lang === "tr"} onclick={() => i18n.set("tr")}>Türkçe</button>
        <button class:on={i18n.lang === "en"} onclick={() => i18n.set("en")}>English</button>
      </div>
    </div>
    <div class="rule col">
      <span class="nm">{t("Rahatsız etme")}{#if dnd.on} <span class="faint small">· {dnd.label()}</span>{/if}</span>
      <span class="faint small">{t("Sohbet bildirimleri susar; sadece biri @ ile seslenince haber gelir.")}</span>
      <div class="seg wrap">
        {#each DND as d (d.id)}
          <button class:on={d.id === "off" ? !dnd.on : false} onclick={() => dnd.set(d.id)}>{t(d.label)}</button>
        {/each}
      </div>
    </div>
    <div class="rule">
      <span class="nm">{t("Arka planda senkron")}<br /><span class="faint small">{t("Uygulama kapalıyken de klasörler senkronlansın. Android bildirim çubuğunda küçük bir RustSync bildirimi durur.")}</span></span>
      <button class="toggle" class:on={m.net.background} role="switch" aria-checked={m.net.background} aria-label={t("Arka planda senkron")} onclick={() => m.saveNet({ background: !m.net.background })}><span class="knob"></span>{m.net.background ? t("Açık") : t("Kapalı")}</button>
    </div>
    <div class="rule col">
      <span class="nm">{t("Mobil veri")}{#if m.net.metered} <span class="faint small">· {t("şu an mobil veridesin")}</span>{/if}</span>
      <div class="seg wrap">
        <button class:on={m.net.wifi_only} onclick={() => m.saveNet({ wifi_only: true })}>{t("Sadece Wi-Fi")}</button>
        <button class:on={!m.net.wifi_only} onclick={() => m.saveNet({ wifi_only: false })}>{t("Wi-Fi ve mobil veri")}</button>
      </div>
      <span class="faint small">{t("Mobil veride şundan büyükse sor")}</span>
      <div class="seg wrap">
        {#each ASK as a (a)}
          <button class:on={m.net.ask_mb === a} onclick={() => m.saveNet({ ask_mb: a })}>{a === 0 ? t("Her zaman sor") : `${a} MB`}</button>
        {/each}
      </div>
      <span class="faint small">{m.net.wifi_only ? t("Mobil veride klasörler Wi-Fi'yı bekler; klasör menüsünden «Mobil veriyle senkronla» dersen önce ne kadar ineceği sorulur.") : t("Mobil veride bundan küçük indirmeler kendiliğinden iner, büyükler için boyutu söyleyip sorar. Büyük dosya açarken de aynı.")}</span>
    </div>
    <div class="rule col">
      <span class="nm">{t("Hız sınırı")}</span>
      <span class="faint small">{t("KB/sn; 0 sınırsız. Mobil veride kotan bitmesin diye.")}</span>
      <div class="speed">
        <label>{t("Yükleme")}<input type="number" min="0" inputmode="numeric" bind:value={up} /></label>
        <label>{t("İndirme")}<input type="number" min="0" inputmode="numeric" bind:value={down} /></label>
        <button onclick={saveSpeed}>{t("Kaydet")}</button>
      </div>
    </div>
    <button class="item link" onclick={clear}>{t("Açılan dosyaların önbelleğini temizle")}</button>
  </div>

  {#if confirmLeave}
    <div class="confirm">
      <p>{isOwner ? t("Ekibin sahibi sensin. Ayrılırsan ekip diğer üyelerle sürer; tekrar katılmak için yeni davet kodu gerekir.") : t("Bu telefon ekipten çıkar. Bilgisayarlardaki dosyalara bir şey olmaz; tekrar katılmak için yeni davet kodu gerekir.")}</p>
      <div class="row">
        <button onclick={() => (confirmLeave = false)}>{t("Vazgeç")}</button>
        <button class="danger" onclick={leave}>{t("Ekipten ayrıl")}</button>
      </div>
    </div>
  {:else}
    <button class="danger" onclick={() => (confirmLeave = true)}>{t("Ekipten ayrıl")}</button>
  {/if}
  <p class="faint small center">RustSync {version}</p>
  <!-- Elle güncelleme denetimi; yeni sürüm varsa üstteki hap da değişiyor. -->
  {#if canUpdate()}
    {#if upd.latest}
      <button class="upd" onclick={() => (upd.open = true)}>{t("v{v} hazır, güncelle", { v: upd.latest })}</button>
    {:else}
      <button class="upd ghost" disabled={upd.st?.durum === "denetleniyor"} onclick={() => upd.check()}>
        {upd.st?.durum === "denetleniyor" ? t("Bakılıyor…") : upd.st?.durum === "denetlendi" ? t("Son sürümü kullanıyorsun") : upd.st?.durum === "hata" ? t("Bakılamadı; tekrar dene") : t("Güncellemeye bak")}
      </button>
    {/if}
  {/if}
</section>
{/if}

{#if sheet}
  {@const p = sheet}
  <div class="backdrop" role="presentation" onclick={() => (sheet = null)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && (sheet = null)}>
      <span class="grip" aria-hidden="true"></span>
      <div class="sh-head">
        <Avatar id={p.id} name={p.name} size={40} online={p.online === true} />
        <div><b>{p.name}</b><div class="faint small">{t(ROLE_NAME[p.role])}</div></div>
      </div>
      {#if isOwner && p.role === "member"}
        <button class="act" disabled={busy} onclick={() => setRole(p, "admin")}>{t("Yönetici yap")}</button>
        <button class="act" disabled={busy} onclick={() => setRole(p, "viewer")}>{t("İzleyici yap")}</button>
      {:else if isOwner && p.role === "admin"}
        <button class="act" disabled={busy} onclick={() => setRole(p, "member")}>{t("Üyeliğe indir")}</button>
        <button class="act" disabled={busy} onclick={() => setRole(p, "viewer")}>{t("İzleyici yap")}</button>
      {:else if isOwner && p.role === "viewer"}
        <button class="act" disabled={busy} onclick={() => setRole(p, "member")}>{t("Üye yap")}</button>
      {/if}
      {#if canRemove(p)}
        <button class="act bad" disabled={busy} onclick={() => kick(p)}>{confirmKick ? t("Emin misin? Çıkar") : t("Ekipten çıkar")}</button>
      {/if}
      <button class="act" onclick={() => (sheet = null)}>{t("Vazgeç")}</button>
    </div>
  </div>
{/if}

{#if m.inviteOpen}<InviteSheet />{/if}

<style>
  .team { display: flex; flex-direction: column; gap: 14px; padding: 18px 16px; height: 100%; overflow: auto; box-sizing: border-box; }
  .team > * { flex-shrink: 0; }
  .head { display: flex; align-items: center; gap: 14px; }
  .crest { width: 50px; height: 50px; border-radius: 14px; display: grid; place-items: center; font-family: var(--display); font-size: 23px; font-weight: 700; color: #fff; background: linear-gradient(135deg, var(--accent), #3a5fd0); flex: none; }
  .grow { flex: 1; min-width: 0; }
  .head h2 { margin: 0; font-size: 21px; }
  .head p { margin: 3px 0 0; font-size: 13px; }
  .rename { width: 100%; box-sizing: border-box; font-family: var(--display); font-size: 20px; font-weight: 650; height: 38px; padding: 0 8px; margin-left: -9px; border: 1px solid transparent; background: transparent; border-radius: 9px; }
  .rename:focus { border-color: var(--accent); background: var(--ink); outline: none; }
  .big { height: 48px; font-size: 15px; display: inline-flex; align-items: center; justify-content: center; gap: 8px; }
  .role { font-size: 11.5px; font-weight: 600; padding: 2px 8px; border-radius: 999px; border: 1px solid var(--line); color: var(--muted); white-space: nowrap; }
  .r-owner { color: #f5c451; border-color: rgba(245, 196, 81, 0.4); }
  .r-viewer { color: #a8e6cf; border-color: rgba(61, 220, 151, 0.35); }
  .perm { width: 100%; border-collapse: collapse; font-size: 13.5px; }
  .perm th { font-size: 11.5px; font-weight: 600; color: var(--muted); padding: 10px 4px 6px; }
  .perm td { padding: 6px 4px; border-top: 1px solid var(--line); text-align: center; }
  .perm td:first-child { text-align: left; padding-left: 12px; }
  .pc { width: 38px; height: 34px; padding: 0; border-radius: 9px; font-size: 14px; color: var(--muted); background: var(--ink); }
  .pc.on { color: var(--ok); border-color: rgba(61, 220, 151, 0.4); }
  .r-admin { color: var(--accent-hi); border-color: rgba(91, 140, 255, 0.4); }
  .sub { margin: 8px 0 -4px; font-size: 12px; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--faint); }
  /* tek çerçeveli liste: satırlar arasında ince çizgi */
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; background: var(--ink-2); overflow: hidden; }
  .list > * + * { border-top: 1px solid var(--line); }
  .mrow { all: unset; box-sizing: border-box; width: 100%; display: flex; align-items: center; gap: 12px; padding: 9px 14px; min-height: 58px; }
  .mrow:not(:disabled):active { background: rgba(255, 255, 255, 0.04); }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .dots { color: var(--muted); font-size: 18px; padding: 0 2px; }
  .item, .rule { display: flex; align-items: center; gap: 12px; padding: 10px 14px; min-height: 52px; box-sizing: border-box; }
  .rule.col { flex-direction: column; align-items: stretch; gap: 8px; padding: 12px 14px; }
  /* dar telefonda kural adı "Üyeler davet edebi…" diye kesiliyordu: alt satıra geçsin, düğme küçülmesin */
  .rule > .nm { white-space: normal; }
  .rule > .toggle { flex: none; }
  .pad { padding: 8px 14px; margin: 0; }
  .item.link { all: unset; box-sizing: border-box; display: flex; align-items: center; padding: 0 14px; min-height: 52px; font-size: 15px; width: 100%; }
  .item.link:active { background: rgba(255, 255, 255, 0.04); }
  .nm { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .seg { display: flex; gap: 4px; padding: 3px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); }
  .seg.wrap { flex-wrap: wrap; }
  /* Sürüm sayıları tek satıra sığsın: dar telefonda "100" alta tek başına düşüp yamuk duruyordu. */
  .seg.wrap button { padding: 0 4px; min-width: 0; flex: 1 1 0; }
  .seg.wrap button:first-child { flex-grow: 1.6; }
  .seg button { min-height: 0; height: 34px; padding: 0 12px; border: 0; background: transparent; font-size: 13.5px; flex: 1; }
  .seg button.on { color: #fff; background: var(--accent); }
  .danger { min-height: 46px; }
  .speed { display: flex; gap: 8px; align-items: flex-end; }
  .speed label { flex: 1; display: flex; flex-direction: column; gap: 4px; font-size: 12.5px; color: var(--muted); }
  .speed input { height: 40px; font-size: 15px; min-width: 0; }
  .speed button { min-height: 40px; }
  .confirm { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 12px; border: 1px solid rgba(248, 113, 113, 0.4); background: rgba(248, 113, 113, 0.06); }
  .confirm p { margin: 0; }
  .row { display: flex; gap: 8px; }
  .row button { flex: 1; min-height: 46px; }
  .small { font-size: 12px; }
  .center { text-align: center; }
  .backdrop { position: fixed; inset: 0; z-index: 30; background: rgba(5, 7, 12, 0.72); display: flex; align-items: flex-end; }
  .sheet { width: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 8px; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 20px 20px 0 0; }
  .grip { align-self: center; width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); margin-bottom: 4px; }
  .sh-head { display: flex; align-items: center; gap: 12px; padding: 4px 2px 8px; }
  .act { min-height: 50px; font-size: 15px; }
  .act.bad { color: var(--bad); border-color: rgba(248, 113, 113, 0.4); }
  .upd { align-self: center; height: 40px; padding: 0 16px; font-size: 14px; margin: -4px auto 0; display: block; }
  .upd.ghost { background: transparent; color: var(--muted); }
</style>
