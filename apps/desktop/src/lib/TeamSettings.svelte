<script lang="ts">
  import { api, type Member, type Perms, type Role, type RolePerms } from "./api";
  import { app } from "./state.svelte";
  import Avatar from "./Avatar.svelte";
  import { t, i18n } from "./i18n.svelte";

  const team = $derived(app.team!);
  const RANK: Record<Role, number> = { viewer: -1, member: 0, admin: 1, owner: 2 };
  const ROLE_NAME: Record<Role, string> = { owner: "Sahip", admin: "Yönetici", member: "Üye", viewer: "İzleyici" };
  // Motorun varsayılanı (eski sürümle kurulmuş ekipte izin dosyası yoksa bunlar geçerli).
  const DEFAULT_PERMS: RolePerms = {
    viewer: { edit: false, share: false, lock: false, chat: true },
    member: { edit: true, share: true, lock: true, chat: true },
    admin: { edit: true, share: true, lock: true, chat: true },
  };
  const PERM_ROWS: { key: keyof Perms; label: string; hint: string }[] = [
    { key: "edit", label: "Dosyaları değiştirme", hint: "Ekleme, silme, düzenleme, telefondan yükleme ve birlikte düzenleme. Kapalıysa o kişinin yaptığı değişikliği hiçbir cihaz almaz." },
    { key: "share", label: "Klasör paylaşma", hint: "Ekibe yeni klasör ekleme." },
    { key: "lock", label: "Dosya kilitleme", hint: "Kapatınca o roldekilerin kilitleri de kalkar." },
    { key: "chat", label: "Sohbete yazma", hint: "Mesaj, ek ve emoji tepkisi." },
  ];
  const perms = $derived(team.perms ?? DEFAULT_PERMS);
  function togglePerm(role: keyof RolePerms, key: keyof Perms) {
    const next: RolePerms = { viewer: { ...perms.viewer }, member: { ...perms.member }, admin: { ...perms.admin } };
    next[role][key] = !next[role][key];
    run(() => api.setRolePerms(next), t("İzinler değişti; ekipteki herkese gidiyor."));
  }
  const KEEP = [null, 3, 5, 10, 25, 50, 100] as const;

  let teamName = $state("");
  $effect(() => {
    teamName = app.team?.name ?? "";
  });
  let confirmKick = $state<string | null>(null);
  let confirmLeave = $state(false);
  let menu = $state<string | null>(null);
  let busy = $state(false);

  const members = $derived(
    [...team.members].sort((a, b) => RANK[b.role] - RANK[a.role] || Number(b.me) - Number(a.me) || a.name.localeCompare(b.name, "tr")),
  );
  const counts = $derived({
    owner: team.members.filter((m) => m.role === "owner").length,
    admin: team.members.filter((m) => m.role === "admin").length,
    member: team.members.filter((m) => m.role === "member").length,
    viewer: team.members.filter((m) => m.role === "viewer").length,
  });

  const isOwner = $derived(team.my_role === "owner");
  function canRemove(m: Member) {
    return !m.me && team.can_manage && m.role !== "owner" && RANK[team.my_role] >= RANK[m.role];
  }
  function joined(at: number) {
    if (!at) return "";
    return new Date(at * (at > 1e12 ? 1 : 1000)).toLocaleDateString(i18n.locale, { day: "numeric", month: "short", year: "numeric" });
  }

  async function run(f: () => Promise<unknown>, ok?: string) {
    busy = true;
    try {
      await f();
      await app.reload();
      if (ok) app.notify(ok, "ok");
    } catch (e) {
      app.notify(String(e), "error");
    } finally {
      busy = false;
    }
  }
  let sonAd = "";
  function rename() {
    // Kutu boşaltılıp çıkılınca ad boş görünüyordu; eski ad geri gelsin.
    if (!teamName.trim()) { teamName = team.name; return; }
    const ad = teamName.trim();
    // Enter'a basınca hem Enter hem ardından odaktan çıkma aynı adı iki kez kaydediyordu.
    if (ad === team.name || ad === sonAd) return;
    sonAd = ad;
    setTimeout(() => (sonAd = ""), 2000);
    run(() => api.renameTeam(ad), t("Ekip adı değişti."));
  }
  function setRole(m: Member, role: Role) {
    menu = null;
    const msg = role === "admin" ? t("{name} artık yönetici.", { name: m.name }) : role === "viewer" ? t("{name} artık izleyici: dosyalara bakabilir, değiştiremez.", { name: m.name }) : t("{name} artık üye.", { name: m.name });
    run(() => api.setRole(m.id, role), msg);
  }
  function kick(m: Member) {
    if (confirmKick !== m.id) {
      confirmKick = m.id;
      return;
    }
    confirmKick = null;
    menu = null;
    run(() => api.removeMember(m.id), t("{name} ekipten çıkarıldı. Artık bu ekibin klasörlerine bağlanamaz.", { name: m.name }));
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
  async function leave() {
    if (!confirmLeave) {
      confirmLeave = true;
      return;
    }
    confirmLeave = false;
    await run(() => api.leaveTeam(), t("Ekipten ayrıldın. Klasörlerin ve geçmişleri bu bilgisayarda duruyor."));
  }
  function invite() {
    app.inviteOpen = true;
    if (app.invite.kind !== "open") app.newInvite();
  }
</script>

<svelte:window onclick={() => (menu = null)} />

<div class="team">
  <!-- Ekip kartı -->
  <div class="card head">
    <div class="crest" aria-hidden="true">{team.name.slice(0, 1).toUpperCase()}</div>
    <div class="grow">
      {#if team.can_manage}
        <div class="rename">
          <input bind:value={teamName} maxlength="60" aria-label={t("Ekip adı")} onkeydown={(e) => e.key === "Enter" && rename()} onblur={rename} />
        </div>
      {:else}
        <h2>{team.name}</h2>
      {/if}
      <div class="sub muted">
        {t("{n} üye", { n: team.members.length })} · {t("Senin rolün")} <span class="role r-{team.my_role}">{t(ROLE_NAME[team.my_role])}</span>
      </div>
    </div>
    {#if team.can_invite}
      <button class="primary" onclick={invite}>
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
        {t("Davet et")}
      </button>
    {/if}
  </div>

  <!-- Üyeler -->
  <div class="card">
    <div class="ch">
      <h3>{t("Üyeler")}</h3>
      <span class="faint small">{t("{owner} sahip · {admin} yönetici · {member} üye", { owner: counts.owner, admin: counts.admin, member: counts.member })}{#if counts.viewer}&nbsp;· {t("{n} izleyici", { n: counts.viewer })}{/if}</span>
    </div>
    <ul class="list">
      {#each members as m (m.id)}
        <li>
          <Avatar id={m.id} name={m.name} size={34} online={m.me ? true : m.online === true} />
          <div class="who">
            <div class="nm">{m.name}{#if m.me}<span class="faint">&nbsp;{t("(sen)")}</span>{/if}</div>
            <div class="faint small">
              {m.me ? t("Bu bilgisayar") : m.online ? t("Çevrim içi") : m.online === false ? t("Çevrim dışı") : t("Bakılıyor")}{#if m.joined_at}&nbsp;· {t("{date} tarihinde katıldı", { date: joined(m.joined_at) })}{/if}
            </div>
          </div>
          <span class="role r-{m.role}">
            {#if m.role === "owner"}<svg viewBox="0 0 24 24" width="12" height="12" fill="currentColor"><path d="M3 18h18l-1.5-10-5 4L12 5l-2.5 7-5-4z" /></svg>{/if}
            {#if m.role === "admin"}<svg viewBox="0 0 24 24" width="12" height="12" fill="currentColor"><path d="M12 2l8 3.5v6c0 5-3.4 9.3-8 10.5-4.6-1.2-8-5.5-8-10.5v-6z" /></svg>{/if}
            {#if m.role === "viewer"}<svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" /></svg>{/if}
            {t(ROLE_NAME[m.role])}
          </span>
          {#if (isOwner && !m.me && m.role !== "owner") || canRemove(m)}
            <div class="mw">
              <button class="more" aria-label={t("{name} için işlemler", { name: m.name })} aria-expanded={menu === m.id} onclick={(e) => { e.stopPropagation(); menu = menu === m.id ? null : m.id; confirmKick = null; }}>
                <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor"><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg>
              </button>
              {#if menu === m.id}
                <div class="menu" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && (menu = null)}>
                  {#if isOwner && m.role === "member"}
                    <button role="menuitem" disabled={busy} onclick={() => setRole(m, "admin")}>{t("Yönetici yap")}</button>
                    <button role="menuitem" disabled={busy} onclick={() => setRole(m, "viewer")}>{t("İzleyici yap")}</button>
                  {:else if isOwner && m.role === "admin"}
                    <button role="menuitem" disabled={busy} onclick={() => setRole(m, "member")}>{t("Üyeliğe indir")}</button>
                    <button role="menuitem" disabled={busy} onclick={() => setRole(m, "viewer")}>{t("İzleyici yap")}</button>
                  {:else if isOwner && m.role === "viewer"}
                    <button role="menuitem" disabled={busy} onclick={() => setRole(m, "member")}>{t("Üye yap")}</button>
                  {/if}
                  {#if canRemove(m)}
                    <button role="menuitem" class="bad" disabled={busy} onclick={() => kick(m)}>{confirmKick === m.id ? t("Emin misin? Çıkar") : t("Ekipten çıkar")}</button>
                  {/if}
                </div>
              {/if}
            </div>
          {:else}
            <span class="mw"></span>
          {/if}
        </li>
      {/each}
    </ul>
  </div>

  <!-- Kurallar -->
  <div class="card">
    <div class="ch">
      <h3>{t("Ekip kuralları")}</h3>
      {#if !team.can_manage}<span class="faint small">{t("Sadece sahip ve yöneticiler değiştirebilir")}</span>{/if}
    </div>

    <div class="rule">
      <div>
        <div class="rt">{t("Sürüm geçmişi")}</div>
        <div class="faint small">{t("Her dosyanın kaç eski sürümü tutulsun? Az tutmak yer kazandırır. Son 48 saatin sürümleri ve dosyaların şu anki hâli her zaman korunur.")}</div>
      </div>
      <div class="seg" role="radiogroup" aria-label={t("Saklanacak sürüm sayısı")}>
        {#each KEEP as k (k)}
          <button role="radio" aria-checked={team.settings.keep_versions === k} class:on={team.settings.keep_versions === k} disabled={!team.can_manage || busy} onclick={() => setKeep(k)}>{k === null ? t("Hepsi") : k}</button>
        {/each}
      </div>
    </div>

    <div class="rule">
      <div>
        <div class="rt">{t("Üyeler davet edebilsin")}</div>
        <div class="faint small">{t("Kapalıyken sadece sahip ve yöneticiler davet kodu oluşturabilir.")}</div>
      </div>
      <!-- Ayarlar'daki diğer anahtarlar gibi yanında Açık/Kapalı yazsın -->
      <button class="toggle" class:on={team.settings.members_can_invite} role="switch" aria-checked={team.settings.members_can_invite} aria-label={t("Üyeler davet edebilsin")} disabled={!team.can_manage || busy} onclick={toggleInvite}><span class="knob"></span>{team.settings.members_can_invite ? t("Açık") : t("Kapalı")}</button>
    </div>
  </div>

  <!-- Roller -->
  <div class="card">
    <div class="ch">
      <h3>{t("Roller ne yapabilir?")}</h3>
      <span class="faint small">{isOwner ? t("Kutulara basarak değiştir") : t("Sadece sahip değiştirebilir")}</span>
    </div>
    <table class="perm">
      <thead><tr><th></th><th>{t("İzleyici")}</th><th>{t("Üye")}</th><th>{t("Yönetici")}</th><th>{t("Sahip")}</th></tr></thead>
      <tbody>
        {#each PERM_ROWS as row (row.key)}
          <tr>
            <td><div>{t(row.label)}</div><div class="faint small">{t(row.hint)}</div></td>
            {#each ["viewer", "member", "admin"] as const as r (r)}
              <td>
                <button class="pc" class:on={perms[r][row.key]} role="switch" aria-checked={perms[r][row.key]} aria-label={t("{role}: {perm}", { role: t(ROLE_NAME[r]), perm: t(row.label) })} disabled={!isOwner || busy} onclick={() => togglePerm(r, row.key)}>{perms[r][row.key] ? "✓" : "–"}</button>
              </td>
            {/each}
            <td>✓</td>
          </tr>
        {/each}
        <tr><td>{t("Davet etme")}</td><td>–</td><td>{team.settings.members_can_invite ? "✓" : "–"}</td><td>✓</td><td>✓</td></tr>
        <tr><td>{t("Ekip adı ve kurallarını değiştirme")}</td><td>–</td><td>–</td><td>✓</td><td>✓</td></tr>
        <tr><td>{t("Üye çıkarma, başkasının klasör paylaşımını kapatma")}</td><td>–</td><td>–</td><td>✓</td><td>✓</td></tr>
        <tr><td>{t("Rol ve izin atama")}</td><td>–</td><td>–</td><td>–</td><td>✓</td></tr>
      </tbody>
    </table>
    <p class="faint small">{t("İzleyici dosyalara bakar ve senkronlar ama değiştiremez; bilgisayarında dosyalar salt okunur olur. Yine de değiştirirse dosya ekipteki hâline döner, onun yazdığı yanında kopya olarak kalır.")}</p>
  </div>

  <div class="card danger-zone">
    <div>
      <div class="rt">{t("Ekipten ayrıl")}</div>
      <div class="faint small">{t("Klasörlerin ve geçmişleri bu bilgisayarda kalır; sadece ekiple senkron durur.")}</div>
    </div>
    <div class="row">
      {#if confirmLeave}<button onclick={() => (confirmLeave = false)}>{t("Vazgeç")}</button>{/if}
      <button class="danger" onclick={leave}>{confirmLeave ? t("Evet, ayrıl") : t("Ekipten ayrıl")}</button>
    </div>
  </div>
</div>

<style>
  .team { display: flex; flex-direction: column; gap: 14px; }
  .card { padding: 18px 20px; border: 1px solid var(--line); border-radius: 14px; background: var(--ink-2); display: flex; flex-direction: column; gap: 14px; }
  .head { flex-direction: row; align-items: center; gap: 16px; }
  .crest { width: 52px; height: 52px; border-radius: 14px; display: grid; place-items: center; font-family: var(--display); font-size: 24px; font-weight: 700; color: #fff; background: linear-gradient(135deg, var(--accent), #3a5fd0); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.25); flex: none; }
  .grow { flex: 1; min-width: 0; }
  h2 { margin: 0; font-family: var(--display); font-size: 20px; }
  .rename input { font-family: var(--display); font-size: 20px; font-weight: 650; border: 1px solid transparent; background: transparent; padding: 2px 6px; margin-left: -7px; border-radius: 8px; width: 100%; max-width: 360px; }
  .rename input:hover { border-color: var(--line); }
  .rename input:focus { border-color: var(--accent); background: var(--ink); outline: none; }
  .sub { font-size: 13px; margin-top: 4px; display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .head .primary { display: inline-flex; align-items: center; gap: 6px; }

  .ch { display: flex; align-items: baseline; justify-content: space-between; gap: 10px; }
  h3 { margin: 0; font-size: 15px; }
  .small { font-size: 12px; }
  .list { list-style: none; margin: 0 -8px; padding: 0; display: flex; flex-direction: column; }
  .list li { display: grid; grid-template-columns: auto 1fr auto 32px; gap: 12px; align-items: center; padding: 8px; border-radius: 10px; }
  .list li:hover { background: var(--ink-3); }
  .who { min-width: 0; }
  .nm { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .role { display: inline-flex; align-items: center; gap: 5px; font-size: 11.5px; font-weight: 600; padding: 3px 9px; border-radius: 999px; border: 1px solid var(--line); color: var(--muted); white-space: nowrap; }
  .r-owner { color: #c7d6ff; background: rgba(91, 140, 255, 0.16); border-color: rgba(91, 140, 255, 0.4); }
  .r-admin { color: #cbc4ff; background: rgba(154, 140, 255, 0.12); border-color: rgba(154, 140, 255, 0.35); }

  .mw { position: relative; width: 32px; }
  .more { width: 32px; height: 32px; padding: 0; display: grid; place-items: center; border-radius: 8px; border-color: transparent; background: transparent; color: var(--muted); }
  .more:hover, .more[aria-expanded="true"] { background: var(--ink); color: var(--text); }
  .menu { position: absolute; right: 0; top: 36px; z-index: 5; min-width: 180px; padding: 5px; border-radius: 10px; background: var(--ink-3); border: 1px solid var(--line-strong); box-shadow: 0 12px 30px rgba(0, 0, 0, 0.45); display: flex; flex-direction: column; }
  .menu button { text-align: left; border: none; background: transparent; padding: 8px 10px; border-radius: 7px; font-size: 13px; }
  .menu button:hover { background: var(--ink-2); }
  .menu .bad { color: var(--bad); }

  .rule { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding-top: 14px; border-top: 1px solid var(--line); }
  .ch + .rule { border-top: none; padding-top: 0; }
  .rt { font-weight: 600; margin-bottom: 3px; }
  .rule .small { max-width: 52ch; line-height: 1.5; }
  .seg { display: flex; padding: 3px; border-radius: 10px; background: var(--ink); border: 1px solid var(--line); flex: none; }
  .seg button { border: none; background: transparent; padding: 6px 11px; border-radius: 7px; font-size: 12.5px; color: var(--muted); min-width: 36px; }
  .seg button.on { background: var(--accent); color: #fff; }
  .seg button:not(.on):not(:disabled):hover { color: var(--text); }
  button:disabled { opacity: 0.55; cursor: default; }

  .perm { width: 100%; border-collapse: collapse; font-size: 13px; }
  .perm th { font-weight: 600; font-size: 12px; color: var(--muted); text-align: center; padding: 0 6px 8px; }
  .perm td { padding: 8px 6px; border-top: 1px solid var(--line); text-align: center; color: var(--ok); }
  .perm td:first-child { text-align: left; color: var(--text); }
  .perm td:first-child .small { font-size: 11.5px; line-height: 1.4; margin-top: 2px; }
  .pc { width: 30px; height: 28px; padding: 0; border-radius: 8px; font-size: 13px; color: var(--muted); background: var(--ink); }
  .pc.on { color: var(--ok); border-color: rgba(61, 220, 151, 0.4); }
  .r-viewer { color: #a8e6cf; background: rgba(61, 220, 151, 0.1); border-color: rgba(61, 220, 151, 0.3); }
  .danger-zone { flex-direction: row; align-items: center; justify-content: space-between; border-color: rgba(248, 113, 113, 0.25); }
  .row { display: flex; gap: 8px; }
  @media (max-width: 720px) { .rule { flex-direction: column; align-items: flex-start; } }
</style>
