<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Secim from "./Secim.svelte";
  import { api, type VoicePeerStats } from "./api";
  import { app } from "./state.svelte";
  import { voice, BT_MIC, LOOPBACK, MIC_WORD } from "./voice.svelte";
  import Avatar from "./Avatar.svelte";
  import { t, yuzde } from "./i18n.svelte";

  const s = $derived(voice.settings);
  const MIN_DB = -80;
  /** dBFS → göstergedeki yüzde. */
  const pct = (db: number) => Math.max(0, Math.min(100, ((db - MIN_DB) / -MIN_DB) * 100));
  const others = $derived(app.team?.members.filter((m) => !m.me) ?? []);
  const live = $derived(voice.joined || voice.testing);

  let eng = $state<VoicePeerStats[]>([]);
  let copied = $state(false);
  onMount(() => {
    voice.refreshDevices();
    const iv = setInterval(() => {
      if (voice.joined) api.voiceStats().then((v) => (eng = v)).catch(() => {});
    }, 1000);
    return () => clearInterval(iv);
  });
  onDestroy(() => voice.stopTest());
  const nameOf = (id: string) => app.team?.members.find((m) => m.id === id)?.name ?? id.slice(0, 8);

  async function copyDiag() {
    const d = await voice.diagnostics(eng.map((e) => ({ ...e, ad: nameOf(e.id), id: e.id.slice(0, 8) })));
    await navigator.clipboard.writeText(JSON.stringify(d, null, 2));
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  // Bas-konuş tuşu atama: düğmeye bas, sonra istediğin tuşa (ya da farenin yan tuşuna) bas.
  let binding = $state(false);
  // Dinleme sürerken ekran kapanırsa (başka sekmeye geçince) dinleyiciler pencerede kalıyordu: sonra
  // sohbette yazdığın ilk harf bas-konuş tuşu oluyor ve harf yutuluyordu. Artık ekranla birlikte kapanıyor.
  let stopBind: (() => void) | null = null;
  onDestroy(() => stopBind?.());
  function keyName(e: KeyboardEvent) {
    if (e.code === "Space") return t("Boşluk");
    if (e.key.length === 1) return e.key.toLocaleUpperCase("tr");
    return e.key;
  }
  function startBind() {
    stopBind?.();
    binding = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const done = () => {
      binding = false;
      clearTimeout(timer);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("mousedown", onMouse, true);
      stopBind = null;
    };
    stopBind = done;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key !== "Escape" && e.keyCode) voice.update({ pttVk: e.keyCode, pttLabel: keyName(e) });
      done();
    };
    const onMouse = (e: MouseEvent) => {
      // Başka bir yere normal tıklamak atamayı bırakır (tuş beklemeye devam etmesin).
      if (e.button !== 3 && e.button !== 4) return done();
      e.preventDefault();
      voice.update({ pttVk: e.button === 3 ? 5 : 6, pttLabel: e.button === 3 ? t("Fare yan tuşu 1") : t("Fare yan tuşu 2") });
      done();
    };
    // Düğmenin kendi tıklaması yakalanmasın diye bir sonraki turda dinlemeye başla.
    timer = setTimeout(() => {
      window.addEventListener("keydown", onKey, true);
      window.addEventListener("mousedown", onMouse, true);
    });
  }

  function testToggle() {
    voice.testing ? voice.stopTest() : voice.startTest();
  }

  // Bluetooth kulaklığın mikrofonu seçiliyse (ya da varsayılan oysa) uyar ve başka bir mikrofon öner.
  const BT = BT_MIC;
  // Açık olan mikrofona bak: seçilen açılamayınca başkası açılmış olabilir.
  const micLabel = $derived((live && voice.activeMic) || (voice.inputs.find((d) => d.id === s.inputId)?.label ?? ""));
  const btMic = $derived(BT.test(micLabel));
  // "Stereo Karışımı" gibi bilgisayarın sesini kaydedenleri mikrofon diye önerme.
  const altMics = $derived(voice.inputs.filter((d) => d.id !== "default" && d.id !== "communications" && !BT.test(d.label) && !LOOPBACK.test(d.label)));
  const altMic = $derived(altMics.find((d) => MIC_WORD.test(d.label)) ?? altMics[0]);
</script>

{#if voice.btAvoided && live}
  <p class="note small">{t("Bluetooth kulaklık net kalsın diye \"{mic}\" kullanılıyor. Kulaklığın mikrofonunu istersen Giriş aygıtından seç.", { mic: voice.btAvoided })}</p>
{/if}
{#if btMic}
  <div class="bt-note" role="note">
    <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10-5 5V2l5 5L7 17" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
    <div>
      <strong>{t("Bluetooth kulaklığın mikrofonu kullanılıyor")}</strong>
      <p>{t("Bu mikrofon açıkken Windows kulaklığı telefon kalitesine düşürür; müzik ve diğer sesler boğuk duyulur. Bilgisayarın mikrofonunu seçersen kulaklık yüksek kalitede kalır.")}</p>
    </div>
    {#if altMic}
      <button class="primary" onclick={() => voice.update({ inputId: altMic.id })}>{t("{mic} kullan", { mic: altMic.label })}</button>
    {/if}
  </div>
{/if}

<div class="group panel" id="ses-ayarlari">
  {#if voice.joined}<div class="head"><span class="pill ok">{t("Ses kanalındasın: değişiklikler hemen uygulanır")}</span></div>{/if}

  <div class="grid">
    <div class="field">
      <span class="label">{t("Giriş aygıtı (mikrofon)")}</span>
      <Secim label={t("Giriş aygıtı (mikrofon)")} value={s.inputId} options={(voice.inputs.length ? voice.inputs : [{ id: "default", label: t("Varsayılan") }]).map((d) => ({ value: d.id, label: d.label }))} onchange={(v) => voice.update({ inputId: v })} />
    </div>
    <div class="field">
      <span class="label">{t("Çıkış aygıtı (hoparlör / kulaklık)")}</span>
      <Secim label={t("Çıkış aygıtı (hoparlör / kulaklık)")} value={s.outputId} options={(voice.outputs.length ? voice.outputs : [{ id: "default", label: t("Varsayılan") }]).map((d) => ({ value: d.id, label: d.label }))} onchange={(v) => voice.update({ outputId: v })} />
    </div>
    <label class="field">
      <span class="label">{t("Giriş ses düzeyi")} <span class="num val">{yuzde(s.inputVolume)}</span></span>
      <input type="range" min="0" max="200" step="5" value={s.inputVolume} oninput={(e) => voice.update({ inputVolume: +e.currentTarget.value })} />
    </label>
    <label class="field">
      <span class="label">{t("Çıkış ses düzeyi")} <span class="num val">{yuzde(s.outputVolume)}</span></span>
      <input type="range" min="0" max="200" step="5" value={s.outputVolume} oninput={(e) => voice.update({ outputVolume: +e.currentTarget.value })} />
    </label>
  </div>

  <div class="field">
    <div class="row between">
      <div>
        <div>{t("Mikrofon testi")}</div>
        <div class="faint small">
          {#if voice.joined}{t("Gösterge canlı sesini gösterir. Kendini duyarak ekibin seni nasıl duyduğunu dinleyebilirsin.")}
          {:else}{t("Konuş ve çubuğun hareket ettiğini gör. İstersen kendi sesini duy.")}{/if}
        </div>
      </div>
      <div class="row">
        {#if voice.testing || voice.joined}
          <button class:on={voice.hearSelf} class="small" onclick={() => voice.setHearSelf(!voice.hearSelf)} aria-pressed={voice.hearSelf}>
            {voice.hearSelf ? t("Kendimi duymayı kapat") : t("Kendimi duy")}
          </button>
        {/if}
        {#if !voice.joined}
          <button class:primary={!voice.testing} onclick={testToggle}>{voice.testing ? t("Testi bitir") : t("Mikrofonu test et")}</button>
        {/if}
      </div>
    </div>
    <div class="meter" class:idle={!live} title={t("Mikrofon düzeyi")}>
      <div class="fill" class:open={voice.gateOpen && live} style:width="{live ? pct(voice.levelDb) : 0}%"></div>
      <div class="thr" style:left="{pct(voice.thresholdDb())}%" title={t("Bu çizginin altındaki ses gönderilmez")}></div>
    </div>
    {#if voice.hearSelf}<small class="warn">{t("Kulaklık tak: hoparlörle kendini duymak yankı yapar.")}</small>{/if}
  </div>

  <div class="field">
    <div class="row between">
      <div>
        <div>{t("Giriş hassasiyeti")}</div>
        <div class="faint small">{t("Göstergedeki çizginin altındaki sesler (klavye, fan, oda gürültüsü) gönderilmez. Konuşurken çubuk yeşile dönmeli.")}</div>
      </div>
      <button class="toggle" class:on={s.autoSensitivity} onclick={() => voice.update({ autoSensitivity: !s.autoSensitivity })} role="switch" aria-checked={s.autoSensitivity}><span class="knob"></span>{t("Otomatik")}</button>
    </div>
    {#if !s.autoSensitivity}
      <input type="range" min={MIN_DB} max="0" step="1" value={s.sensitivityDb} oninput={(e) => voice.update({ sensitivityDb: +e.currentTarget.value })} aria-label={t("Eşik")} />
      <small class="faint num">{t("Eşik: {n} dB", { n: s.sensitivityDb })}</small>
    {/if}
  </div>

  <div class="field">
    <div class="row between">
      <div>
        <div>{t("Bas-konuş")}</div>
        <div class="faint small">{s.pttMode
          ? t("Sesin sadece {key} basılıyken gider. Oyundayken ya da başka pencere öndeyken de çalışır.", { key: s.pttLabel })
          : t("Kapalıyken konuşunca ses kendiliğinden açılır (yukarıdaki hassasiyete göre).")}</div>
      </div>
      <button class="toggle" class:on={s.pttMode} onclick={() => voice.update({ pttMode: !s.pttMode })} role="switch" aria-checked={s.pttMode}><span class="knob"></span>{s.pttMode ? t("Açık") : t("Kapalı")}</button>
    </div>
    {#if s.pttMode}
      <div class="row">
        <span class="faint small">{t("Tuş:")}</span>
        <button class="small" class:on={binding} onclick={startBind}>{binding ? t("Bir tuşa bas… (Esc: vazgeç)") : s.pttLabel}</button>
        {#if live}<span class="pill" class:ok={voice.pttDown}>{voice.pttDown ? t("Konuşuyorsun") : t("Tuş bırakıldı")}</span>{/if}
      </div>
    {/if}
  </div>

  <div class="field">
    <span class="label">{t("Ses işleme")}</span>
    <div class="checks">
      <label class="check"><input type="checkbox" class="sr" checked={s.noiseSuppression} onchange={(e) => voice.update({ noiseSuppression: e.currentTarget.checked })} /><span class="knob" aria-hidden="true"></span><span><b>{t("Gürültü bastırma")}</b><small class="faint">{t("Fan, klima, uğultu gibi sürekli sesleri azaltır.")}</small></span></label>
      <label class="check"><input type="checkbox" class="sr" checked={s.keyboardFilter} onchange={(e) => voice.update({ keyboardFilter: e.currentTarget.checked })} /><span class="knob" aria-hidden="true"></span><span><b>{t("Klavye seslerini engelle")}</b><small class="faint">{t("Konuşmuyorken tuş vuruşları mikrofonu açmaz, karşıya tıkırtı gitmez.")}</small></span></label>
      <label class="check"><input type="checkbox" class="sr" checked={s.echoCancellation} onchange={(e) => voice.update({ echoCancellation: e.currentTarget.checked })} /><span class="knob" aria-hidden="true"></span><span><b>{t("Yankı engelleme")}</b><small class="faint">{t("Hoparlörden gelen sesin mikrofona geri girmesini önler.")}</small></span></label>
      <label class="check"><input type="checkbox" class="sr" checked={s.autoGain} onchange={(e) => voice.update({ autoGain: e.currentTarget.checked })} /><span class="knob" aria-hidden="true"></span><span><b>{t("Otomatik kazanç")}</b><small class="faint">{t("Uzak ya da kısık konuşunca sesini dengeler.")}</small></span></label>
      <label class="check"><input type="checkbox" class="sr" checked={s.sounds} onchange={(e) => voice.update({ sounds: e.currentTarget.checked })} /><span class="knob" aria-hidden="true"></span><span><b>{t("Bildirim sesleri")}</b><small class="faint">{t("Biri kanala girince, çıkınca ve mikrofon açılıp kapanınca kısa ses.")}</small></span></label>
    </div>
  </div>

  <div class="field">
    <span class="label">{t("Ses kalitesi")}</span>
    <Secim
      label={t("Ses kalitesi")}
      value={String(s.bitrate)}
      options={[
        { value: "24", label: t("Düşük (24 kbit/s): zayıf internet için") },
        { value: "64", label: t("Normal (64 kbit/s)") },
        { value: "128", label: t("Yüksek (128 kbit/s): müzik, iyi mikrofon") },
      ]}
      onchange={(v) => voice.update({ bitrate: +v })}
    />
  </div>

  {#if others.length}
    <div class="field">
      <span class="label">{t("Üye ses düzeyleri")}</span>
      <ul class="peers">
        {#each others as m (m.id)}
          <li>
            <Avatar id={m.id} name={m.name} size={24} speaking={!!voice.speaking[m.id]} />
            <span class="pname">{m.name}</span>
            <input type="range" min="0" max="200" step="5" value={voice.peerVolume(m.id)} oninput={(e) => voice.setPeerVolume(m.id, +e.currentTarget.value)} aria-label={t("{name} ses düzeyi", { name: m.name })} />
            <span class="num val w">{yuzde(voice.peerVolume(m.id))}</span>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if voice.sinkNote}<p class="note small">{voice.sinkNote}</p>{/if}

  {#if voice.joined}
    <div class="diag">
      <div class="row between">
        <span class="label">{t("Bağlantı tanısı")}</span>
        <button class="small" onclick={copyDiag}>{copied ? t("Kopyalandı") : t("Tanıyı kopyala")}</button>
      </div>
      <div class="faint small num">
        {t("Bu bilgisayar: mikrofondan {sent} paket gönderildi · {received} paket geldi · {decoded} çözüldü · ses motoru {engine}", { sent: voice.stats.sent, received: voice.stats.received, decoded: voice.stats.decoded, engine: voice.ctxState === "running" ? t("çalışıyor") : voice.ctxState })}
      </div>
      {#each others.filter((m) => m.in_voice || eng.some((e) => e.id === m.id)) as m (m.id)}
        {@const e = eng.find((x) => x.id === m.id)}
        <div class="peer small">
          <b>{m.name}</b>
          {#if m.voice_connected || e?.connected}<span class="okc">{t("bağlı")}</span>{:else}<span class="warn">{t("bağlanıyor…")}</span>{/if}
          {#if e}
            <span class="faint num">{t("gönderilen {sent} · alınan {received}", { sent: e.sent, received: e.received })}{e.send_errors ? ` · ${t("hata {n}", { n: e.send_errors })}` : ""}{e.connects > 1 ? ` · ${t("{n}. bağlantı", { n: e.connects })}` : ""}</span>
            {#if e.connected && e.max_datagram === null}<span class="warn">{t("karşı taraf ses paketi kabul etmiyor (eski sürüm?)")}</span>{/if}
            {#if e.last_error}<span class="warn" title={e.last_error}>{e.last_error.slice(0, 90)}</span>{/if}
          {/if}
        </div>
      {/each}
      {#if !others.some((m) => m.in_voice)}<div class="faint small">{t("Kanalda senden başka kimse yok.")}</div>{/if}
      <p class="faint tiny">{t('Ses gelmiyorsa: "alınan" artıyorsa sorun bu bilgisayardaki çıkış aygıtında, artmıyorsa karşı tarafta (onun "gönderilen"ine bak). "Tanıyı kopyala" ile bana yapıştırabilirsin.')}</p>
    </div>
  {/if}

  {#if voice.error}<p class="err small">{voice.error}</p>{/if}
</div>

<style>
  .bt-note { display: flex; gap: 14px; align-items: center; padding: 14px 16px; margin-bottom: 14px; border-radius: 12px; border: 1px solid rgba(91, 140, 255, 0.35); background: rgba(91, 140, 255, 0.07); color: var(--accent-hi); }
  .bt-note > div { flex: 1; min-width: 0; color: var(--text); }
  .bt-note strong { font-size: 13.5px; }
  .bt-note p { margin: 3px 0 0; font-size: 12.5px; line-height: 1.5; color: var(--muted); }
  .bt-note button { flex: none; max-width: 240px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .group { padding: 20px; display: flex; flex-direction: column; gap: 18px; }
  .head { display: flex; align-items: center; gap: 10px; }
  .pill { font-size: 12px; padding: 2px 9px; border-radius: 20px; }
  .pill.ok { color: var(--ok); background: rgba(61, 220, 151, 0.1); }
  .grid { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px 20px; }
  @media (max-width: 720px) { .grid { grid-template-columns: 1fr; } }
  .field { display: flex; flex-direction: column; gap: 7px; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .between { justify-content: space-between; flex-wrap: nowrap; align-items: flex-start; }
  .between > div:first-child { flex: 1; min-width: 0; }
  .small, button.small { font-size: 12.5px; }
  button.small { padding: 4px 10px; }
  button.on:not(.toggle) { color: var(--ok); border-color: rgba(61, 220, 151, 0.4); }
  .val { color: var(--text); margin-left: 4px; }
  input[type="range"] { width: 100%; accent-color: var(--accent); }
  .meter { position: relative; height: 10px; border-radius: 6px; background: rgba(255, 255, 255, 0.06); overflow: hidden; }
  .meter.idle { opacity: 0.5; }
  .fill { height: 100%; background: #6b7590; transition: width 60ms linear; border-radius: 6px; }
  .fill.open { background: var(--ok); }
  .thr { position: absolute; top: -2px; bottom: -2px; width: 2px; background: var(--warn); }
  .warn { color: var(--warn); }
  .okc { color: var(--ok); }
  .err { color: var(--bad); }
  .checks { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 10px 20px; }
  @media (max-width: 720px) { .checks { grid-template-columns: 1fr; } }
  .check { display: flex; gap: 10px; align-items: flex-start; cursor: pointer; }
  .check .knob { margin-top: 1px; }
  .check span:not(.knob) { flex: 1; min-width: 0; }
  .check span:not(.knob) { display: flex; flex-direction: column; }
  .check b { font-weight: 500; }
  .check small { font-size: 12px; }
  .peers { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .peers li { display: grid; grid-template-columns: 24px minmax(0, 140px) minmax(0, 1fr) 48px; gap: 10px; align-items: center; }
  .pname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .w { text-align: right; }
  .diag { display: flex; flex-direction: column; gap: 6px; padding: 12px; border-radius: var(--r-md); background: rgba(255, 255, 255, 0.03); }
  .peer { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: baseline; }
  .note { margin: 0; color: var(--signal); background: rgba(91, 140, 255, 0.08); border: 1px solid rgba(91, 140, 255, 0.25); padding: 8px 10px; border-radius: var(--r-sm); }
  .tiny { font-size: 11.5px; margin: 0; }
</style>
