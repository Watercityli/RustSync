import { Channel, invoke } from "@tauri-apps/api/core";
import { screenShare } from "./screen.svelte";
import { t } from "./i18n.svelte";
import { osText } from "./os";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isClick } from "./voicefx";

const RATE = 48000;
/** Bluetooth kulaklığın eller serbest mikrofonu (açılınca kulaklık telefon kalitesine düşer). */
export const BT_MIC = /bluetooth|hands-?free|eller serbest/i;
/** Mikrofon olmayan kayıt aygıtları (bilgisayarın kendi sesini kaydeden "Stereo Karışımı" ve sanal kablolar).
 *  Mikrofon yerine bunlar açılırsa karşı taraf senin duyduğun her şeyi duyar. */
export const LOOPBACK = /stereo mix|stereo karışımı|what u hear|loopback|cable output|virtual|sanal/i;
export const MIC_WORD = /mikrofon|microphone|\bmic\b|dizi|array/i;
const FRAME = 960; // 20 ms
const KEY = "rustsync.voice";
// OtonomSync dönemindeki anahtar; ayarlar kaybolmasın diye bir kez taşınır.
try {
  const old = localStorage.getItem("otonomsync.voice");
  if (old !== null && localStorage.getItem(KEY) === null) localStorage.setItem(KEY, old);
} catch {
  /* depolama yok */
}
/** Ses eşiği açıldıktan sonra bu kadar süre açık kalır (kelime sonları kesilmesin). */
const HANGOVER_MS = 300;

export type VoiceSettings = {
  inputId: string;
  outputId: string;
  /** Yüzde (0–200). */
  inputVolume: number;
  outputVolume: number;
  echoCancellation: boolean;
  noiseSuppression: boolean;
  autoGain: boolean;
  /** Otomatik hassasiyet: arka plan gürültüsüne göre eşik kendini ayarlar. */
  autoSensitivity: boolean;
  /** Elle eşik (dBFS, -80…0). Bunun altındaki ses gönderilmez. */
  sensitivityDb: number;
  /** kbit/s */
  bitrate: number;
  sounds: boolean;
  /** Üye başına ses düzeyi (yüzde). */
  peerVolume: Record<string, number>;
  /** Klavye tıkırtıları ses eşiğini açmasın. */
  keyboardFilter: boolean;
  /** Bas-konuş: sadece tuş basılıyken ses gider. */
  pttMode: boolean;
  /** Windows sanal tuş kodu (fare yan tuşları 5 ve 6). */
  pttVk: number;
  pttLabel: string;
};

/** Karşı taraf konuşurken mikrofon eşiğine eklenen pay (dB) ve sesin bitişinden sonra tutma süresi.
 *  Yankı engelleme açıkken payı küçük tutuyoruz; büyük pay ikiniz aynı anda konuşunca sözünü kesiyordu. */
const ECHO_GUARD_DB = 14;
const ECHO_GUARD_AEC_DB = 6;
/** Eşik açılınca, açılmadan hemen önceki bu kadar parça (20 ms) da gönderilir: kelimenin ilk hecesi kesilmesin. */
const PRE_ROLL = 2;
const ECHO_HOLD_MS = 250;
/** Her ses paketinde (konuşan başına saniyede 50) yeni çözücü açmayalım. */
const UTF8 = new TextDecoder();

const DEFAULTS: VoiceSettings = {
  inputId: "default",
  outputId: "default",
  inputVolume: 100,
  outputVolume: 100,
  echoCancellation: true,
  noiseSuppression: true,
  autoGain: true,
  autoSensitivity: true,
  sensitivityDb: -50,
  bitrate: 64,
  sounds: true,
  peerVolume: {},
  keyboardFilter: true,
  pttMode: false,
  pttVk: 86,
  pttLabel: "V",
};
/** Bas-konuş tuşu bırakıldıktan sonra son hece kesilmesin diye bu kadar daha gönderilir. */
const PTT_TAIL_MS = 200;

function load(): VoiceSettings {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const s = { ...DEFAULTS, ...JSON.parse(raw) } as VoiceSettings;
      // Eski varsayılan 48'di; Opus konuşmada 64'te belirgin daha temiz. Elle seçilen 24/96'ya dokunmuyoruz.
      if (s.bitrate === 48) s.bitrate = 64;
      if (s.bitrate === 96) s.bitrate = 128;
      return s;
    }
  } catch {}
  return { ...DEFAULTS };
}

function rms(a: Float32Array) {
  let s = 0;
  for (let i = 0; i < a.length; i++) s += a[i] * a[i];
  return Math.sqrt(s / a.length);
}
const toDb = (r: number) => (r > 0 ? Math.max(-100, 20 * Math.log10(r)) : -100);

function micError(e: unknown): string {
  const name = (e as { name?: string })?.name ?? "";
  if (name === "NotAllowedError" || String(e).includes("NotAllowed"))
    return osText.micDenied();
  // OverconstrainedError: hiç mikrofon yokken de bu geliyor (istenen aygıt/ayar bulunamadı); kullanıcıya
  // "Invalid constraint" demek bir şey anlatmıyordu.
  if (name === "NotFoundError" || name === "OverconstrainedError")
    return t("Mikrofon bulunamadı. Bir mikrofon tak ya da ses ayarlarından başka bir giriş seç.");
  if (name === "NotReadableError") return t("Mikrofon açılamadı: başka bir uygulama kullanıyor olabilir.");
  // Arkasına başka cümle ekleniyor; nokta olmazsa iki cümle birbirine yapışıyordu.
  const m = t("Mikrofon açılamadı: {error}", { error: String(e) });
  return /[.!?]$/.test(m) ? m : `${m}.`;
}

export type Device = { id: string; label: string };

/** Discord tarzı ses kanalı: mikrofon → Opus → motor (iroh datagram) → üyeler. */
class VoiceState {
  joined = $state(false);
  joining = $state(false);
  muted = $state(false);
  deafened = $state(false);
  /** Konuşan üyeler. */
  speaking = $state<Record<string, boolean>>({});
  error = $state<string | null>(null);
  /** Mikrofon açılamadı ama kanaldayız: sadece dinliyoruz, arka planda tekrar deniyoruz. */
  micDown = $state(false);
  private micRetry: ReturnType<typeof setInterval> | null = null;
  private micBusy = false;
  settings = $state<VoiceSettings>(load());
  inputs = $state<Device[]>([]);
  outputs = $state<Device[]>([]);
  /** Anlık mikrofon düzeyi (dBFS) ve şu an gönderiliyor mu (eşik açık). */
  levelDb = $state(-100);
  gateOpen = $state(false);
  /** Otomatik hassasiyetin şu anki eşiği. */
  autoThresholdDb = $state(-50);
  /** Ses motoru durumu: "suspended" ise tarayıcı sesi durdurmuştur, bir tıklamayla başlar. */
  ctxState = $state<AudioContextState | "none">("none");
  testing = $state(false);
  hearSelf = $state(false);
  /** Teşhis sayaçları. */
  stats = $state({ sent: 0, received: 0, decoded: 0 });
  /** Oynatıcının üye başına tampon durumu (teşhis). */
  playerStats: Record<string, { tamponMs: number; gecKalan: number; kayip: number }> = {};
  /** Bluetooth kulaklıkta çıkış otomatik olarak "Kulaklık (…)" ucuna alındıysa açıklaması. */
  sinkNote = $state<string | null>(null);
  /** Gerçekte açılan mikrofonun adı (seçilen açılamayınca başkası açılmış olabilir). */
  activeMic = $state("");
  /** Bluetooth kulaklığın mikrofonu yerine kullanılan mikrofon (boşsa böyle bir değişiklik yok). */
  btAvoided = $state("");
  meId = "";
  /** Bas-konuş tuşu şu an basılı mı (pencere içinden ya da Windows genelinden). */
  pttDown = $state(false);
  private pttLocal = false;
  private pttGlobal = false;
  private pttUntil = 0;
  private pttUnlisten: UnlistenFn | null = null;
  private pttWatching = false;

  private ctx: AudioContext | null = null;
  private stream: MediaStream | null = null;
  private src: MediaStreamAudioSourceNode | null = null;
  private inGain: GainNode | null = null;
  private cap: AudioWorkletNode | null = null;
  private monitor: GainNode | null = null;
  private encoder: AudioEncoder | null = null;
  private player: AudioWorkletNode | null = null;
  private out: GainNode | null = null;
  private decoders = new Map<string, AudioDecoder>();
  private lastHeard = new Map<string, number>();
  private ts = 0;
  private openUntil = 0;
  private noiseFloor = -60;
  /** Karşı tarafın sesi bu ana kadar çalınıyor sayılır (yankı koruması). */
  private remoteUntil = 0;
  private lastSeq = new Map<string, number>();
  private decSeqs = new Map<string, number[]>();
  /** Eşik kapalıyken son birkaç parça; açılınca önce bunlar gönderilir. */
  private preRoll: Float32Array<ArrayBuffer>[] = [];
  private wasTalking = false;
  private lastLevelPush = 0;
  private tick: ReturnType<typeof setInterval> | null = null;
  private resumeOnGesture = () => this.ctx?.state === "suspended" && this.ctx.resume().catch(() => {});

  constructor() {
    if (typeof navigator !== "undefined" && navigator.mediaDevices) {
      navigator.mediaDevices.addEventListener?.("devicechange", () => this.refreshDevices());
    }
    if (typeof document !== "undefined") {
      document.addEventListener("pointerdown", this.resumeOnGesture, true);
      document.addEventListener("keydown", this.resumeOnGesture, true);
    }
  }

  supported() {
    return typeof AudioEncoder !== "undefined" && typeof AudioDecoder !== "undefined" && !!navigator.mediaDevices?.getUserMedia;
  }

  // ---------------- Ayarlar ----------------

  save() {
    try {
      localStorage.setItem(KEY, JSON.stringify(this.settings));
    } catch {}
  }

  async refreshDevices() {
    try {
      const all = await navigator.mediaDevices.enumerateDevices();
      const map = (kind: MediaDeviceKind, def: string) =>
        all
          .filter((d) => d.kind === kind && d.deviceId !== "communications")
          .map((d, i) => ({ id: d.deviceId, label: d.deviceId === "default" ? (d.label ? t("Varsayılan ({name})", { name: d.label.replace(/^Default - |^Varsayılan - /, "") }) : t("Varsayılan")) : d.label || `${def} ${i + 1}` }));
      this.inputs = map("audioinput", t("Mikrofon"));
      this.outputs = map("audiooutput", t("Hoparlör"));
      if (!this.outputs.length) this.outputs = [{ id: "default", label: t("Varsayılan") }];
      if (!this.inputs.length) this.inputs = [{ id: "default", label: t("Varsayılan") }];
    } catch {}
  }

  /** Ayar değişti: kaydet ve çalışan ses yoluna uygula. */
  async update(patch: Partial<VoiceSettings>) {
    const prev = this.settings;
    this.settings = { ...prev, ...patch };
    this.save();
    const s = this.settings;
    if (this.inGain) this.inGain.gain.value = s.inputVolume / 100;
    if (this.out) this.out.gain.value = this.deafened ? 0 : s.outputVolume / 100;
    if (patch.outputId !== undefined && patch.outputId !== prev.outputId) await this.applySink();
    if (patch.bitrate !== undefined && patch.bitrate !== prev.bitrate && this.joined) this.makeEncoder();
    if (patch.pttMode !== undefined || patch.pttVk !== undefined) this.syncPtt();
    const inputChanged = ["inputId", "echoCancellation", "noiseSuppression", "autoGain"].some(
      (k) => k in patch && (patch as any)[k] !== (prev as any)[k],
    );
    if (inputChanged && (this.joined || this.testing)) {
      try {
        await this.openMic();
        await this.applySink();
        if (this.micDown) {
          this.micDown = false;
          this.error = null;
          this.stopMicRetry();
        }
      } catch (e) {
        if (this.joined) this.micFailed(e);
        else this.error = micError(e);
      }
    }
  }

  setPeerVolume(id: string, pct: number) {
    this.settings = { ...this.settings, peerVolume: { ...this.settings.peerVolume, [id]: pct } };
    this.save();
    this.player?.port.postMessage({ id, gain: pct / 100 });
  }

  peerVolume(id: string) {
    return this.settings.peerVolume[id] ?? 100;
  }

  /** Şu an kullanılan eşik. */
  thresholdDb() {
    return this.settings.autoSensitivity ? this.autoThresholdDb : this.settings.sensitivityDb;
  }

  // ---------------- Ses yolu ----------------

  /** AudioContext'i tıklamanın içinde (await'ten önce) oluşturur ki tarayıcı onu askıya almasın. */
  private ensureCtx() {
    if (this.ctx) return this.ctx;
    const ctx = new AudioContext({ sampleRate: RATE, latencyHint: "interactive" });
    ctx.resume().catch(() => {});
    ctx.onstatechange = () => (this.ctxState = ctx.state);
    this.ctxState = ctx.state;
    this.ctx = ctx;
    return ctx;
  }

  private workletFor: AudioContext | null = null;
  private async loadWorklet() {
    if (this.ctx && this.workletFor !== this.ctx) {
      await this.ctx.audioWorklet.addModule("/voice-worklet.js");
      this.workletFor = this.ctx;
    }
  }

  /**
   * Bluetooth kulaklıklarda mikrofon açılınca Windows kulaklığı "eller serbest" moduna alır ve stereo
   * "Kulaklıklar (…)" çıkışı susar; ses ancak aynı cihazın "Kulaklık (…)" çıkışından duyulur.
   * Çıkış "Varsayılan" bırakıldıysa doğru ucu kendimiz seçeriz.
   */
  private autoSink(): string | null {
    this.sinkNote = null;
    if (this.settings.outputId !== "default") return null;
    const inLabel = this.stream?.getAudioTracks()[0]?.label ?? "";
    const name = inLabel.match(/\(([^()]+)\)/)?.[1]?.trim();
    if (!name) return null;
    const stereo = /kulaklıklar|headphones|stereo/i;
    const def = this.outputs.find((o) => o.id === "default")?.label ?? "";
    const sameDevice = (l: string) => l.toLowerCase().includes(name.toLowerCase());
    // Varsayılan çıkış başka bir cihazsa (ör. hoparlör) karışma.
    if (def && !sameDevice(def)) return null;
    const headset = this.outputs.find((o) => o.id !== "default" && sameDevice(o.label) && !stereo.test(o.label));
    if (!headset) return null;
    if (def && !stereo.test(def) && sameDevice(def)) return null;
    this.sinkNote = t('Bluetooth kulaklık: mikrofon açıkken ses "{device}" çıkışından veriliyor (stereo çıkış bu sırada susar).', { device: headset.label });
    return headset.id;
  }

  private async applySink() {
    const ctx = this.ctx as (AudioContext & { setSinkId?: (id: string) => Promise<void> }) | null;
    if (!ctx?.setSinkId) return;
    await this.refreshDevices();
    const auto = this.autoSink();
    const id = auto ?? (this.settings.outputId === "default" ? "" : this.settings.outputId);
    try {
      await ctx.setSinkId(id);
    } catch {
      // Cihaz çıkarılmış olabilir: varsayılana dön.
      this.sinkNote = null;
      await ctx.setSinkId("").catch(() => {});
    }
  }

  /** Sorun bildirmek için kopyalanabilir teşhis özeti. */
  async diagnostics(engine: unknown) {
    const track = this.stream?.getAudioTracks()[0];
    return {
      surum: await (await import("./update")).currentVersion().catch(() => "?"),
      kanalda: this.joined,
      sesMotoru: this.ctxState,
      ornekleme: this.ctx?.sampleRate,
      mikrofon: track ? { ad: track.label, acik: track.enabled && track.readyState === "live", ayar: track.getSettings?.() } : null,
      cikis: this.settings.outputId,
      otomatikCikis: this.sinkNote,
      duzeyDb: Math.round(this.levelDb),
      esik: Math.round(this.thresholdDb()),
      sessiz: this.muted,
      sagir: this.deafened,
      arayuz: { ...this.stats },
      oynatici: this.playerStats,
      iletim: await invoke("voice_ipc_stats").catch(() => null),
      motor: engine,
      hata: this.error,
    };
  }

  /** Mikrofonu ne olursa olsun açmaya çalışır. Windows'ta başka bir uygulama (Discord, tarayıcıdaki
   *  bir görüşme...) aygıtı tutuyorsa ya da sürücü bizim istediğimiz ayarları (tek kanal, 48 kHz, yankı
   *  engelleme) kaldıramıyorsa "NotReadableError" geliyor. O yüzden sırayla gittikçe gevşeyen
   *  istekler deniyoruz: önce tam ayarlarla, sonra ayarsız, sonra varsayılan aygıt, en son da
   *  bilgisayardaki öbür mikrofonlar. İzin yoksa (NotAllowed) uğraşmıyoruz, o kullanıcının işi. */
  private async getMic() {
    const s = this.settings;
    const proc = { echoCancellation: s.echoCancellation, noiseSuppression: s.noiseSuppression, autoGainControl: s.autoGain };
    const pick = (id?: string): MediaTrackConstraints => (id && id !== "default" ? { deviceId: { exact: id } } : {});
    const tries: (MediaTrackConstraints | true)[] = [
      { ...pick(s.inputId), ...proc, channelCount: 1, sampleRate: RATE },
      { ...pick(s.inputId), ...proc },
      s.inputId !== "default" ? pick(s.inputId) : true,
    ];
    if (s.inputId !== "default") tries.push({ ...proc }, true);
    // Mikrofon "Varsayılan" bırakılmışsa ve Windows'un varsayılanı Bluetooth kulaklığın mikrofonuysa (kulaklık
    // bağlanınca Windows çoğu zaman bunu varsayılan yapıyor) başka bir mikrofon varken onu kullanıyoruz:
    // kulaklığın mikrofonu açılınca Windows kulaklığı telefon moduna alıyor ve her ses boğuklaşıyor.
    // Kulaklığın mikrofonunu isteyen Giriş aygıtından onu seçer; seçileni hep olduğu gibi kullanıyoruz.
    this.btAvoided = "";
    if (s.inputId === "default") {
      try {
        const devs = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === "audioinput");
        const def = devs.find((d) => d.deviceId === "default")?.label ?? "";
        const ok = devs.filter((d) => d.deviceId && d.deviceId !== "default" && d.deviceId !== "communications" && d.label && !BT_MIC.test(d.label) && !LOOPBACK.test(d.label));
        const alt = ok.find((d) => MIC_WORD.test(d.label)) ?? ok[0];
        if (BT_MIC.test(def) && alt) {
          tries.unshift({ deviceId: { exact: alt.deviceId }, ...proc, channelCount: 1, sampleRate: RATE }, { deviceId: { exact: alt.deviceId }, ...proc });
          this.btAvoided = alt.label;
        }
      } catch {}
    }
    try {
      // Bluetooth kulaklığın "eller serbest" mikrofonu en sona: o mikrofon açılınca Windows kulaklığı telefon
      // moduna alıyor, kulaklıktaki her ses (oyun, müzik, konuşanlar) boğuk ve tek kanallı oluyor. Eskiden
      // seçili mikrofon açılamayınca sıradaki olarak bu da seçilebiliyordu (Discord'da olmayan kalite düşüşü).
      const others = (await navigator.mediaDevices.enumerateDevices()).filter(
        (d) => d.kind === "audioinput" && d.deviceId && d.deviceId !== "default" && d.deviceId !== s.inputId,
      );
      // Sıra: gerçek mikrofonlar, sonra Bluetooth kulaklığınki, en son bilgisayarın sesini kaydedenler.
      const rank = (l: string) => (LOOPBACK.test(l) ? 2 : BT_MIC.test(l) ? 1 : 0);
      others.sort((a, b) => rank(a.label) - rank(b.label));
      for (const d of others) tries.push({ deviceId: { exact: d.deviceId } });
    } catch {}
    let last: unknown = null;
    for (let tur = 0; tur < 2; tur++) {
      for (const audio of tries) {
        try {
          return await navigator.mediaDevices.getUserMedia({ audio });
        } catch (e) {
          last = e;
          if ((e as { name?: string })?.name === "NotAllowedError") throw e;
        }
      }
      // İkinci tur: kendi açık tuttuğumuz akışı da bırakıp biraz bekleyelim, aygıt yeni boşalmış olabilir.
      this.stream?.getTracks().forEach((tr) => tr.stop());
      await new Promise((r) => setTimeout(r, 500));
    }
    throw last;
  }

  /** Kanaldayken mikrofon açılamadıysa: sesi dinlemeye devam, 3 saniyede bir mikrofonu tekrar dene. */
  private micFailed(e: unknown) {
    this.micDown = true;
    this.error = `${micError(e)} ${t("Şimdilik sadece dinliyorsun, mikrofonu arka planda tekrar açmayı deniyorum.")}`;
    this.micRetry ??= setInterval(async () => {
      if (!this.joined && !this.testing) return this.stopMicRetry();
      if (this.micBusy) return;
      this.micBusy = true;
      try {
        await this.openMic();
        this.micDown = false;
        this.error = null;
        this.stopMicRetry();
      } catch {
      } finally {
        this.micBusy = false;
      }
    }, 3000);
  }

  private stopMicRetry() {
    if (this.micRetry) clearInterval(this.micRetry);
    this.micRetry = null;
  }

  /** Mikrofonu (yeniden) açıp giriş zincirine bağlar: mikrofon → kazanç → yakalama (+ isteğe bağlı kendini duyma). */
  private async openMic() {
    const ctx = this.ensureCtx();
    // Zinciri mikrofondan önce kuruyoruz ki mikrofon açılmasa da kanal (dinleme) çalışsın.
    if (!this.inGain) {
      this.inGain = ctx.createGain();
      this.inGain.gain.value = this.settings.inputVolume / 100;
      this.cap = new AudioWorkletNode(ctx, "otonom-capture", { numberOfInputs: 1, numberOfOutputs: 0 });
      this.cap.port.onmessage = (e: MessageEvent<Float32Array<ArrayBuffer>>) => this.onCapture(e.data);
      this.inGain.connect(this.cap);
      this.monitor = ctx.createGain();
      this.monitor.gain.value = 0;
      this.inGain.connect(this.monitor).connect(ctx.destination);
    }
    const stream = await this.getMic();
    this.stream?.getTracks().forEach((tr) => tr.stop());
    this.src?.disconnect();
    this.stream = stream;
    this.activeMic = stream.getAudioTracks()[0]?.label ?? "";
    if (this.btAvoided && this.activeMic !== this.btAvoided) this.btAvoided = "";
    this.src = ctx.createMediaStreamSource(stream);
    this.src.connect(this.inGain);
    this.applyMonitor();
    // İzin verildikten sonra cihaz adları görünür.
    this.refreshDevices();
  }

  private makeEncoder() {
    try {
      this.encoder?.close();
    } catch {}
    const enc = new AudioEncoder({
      output: (chunk) => {
        const b = new Uint8Array(chunk.byteLength);
        chunk.copyTo(b);
        this.stats.sent++;
        invoke("voice_send", b).catch(() => {});
      },
      error: (e) => (this.error = t("Ses kodlayıcı: {error}", { error: e.message })),
    });
    enc.configure({
      codec: "opus",
      sampleRate: RATE,
      numberOfChannels: 1,
      bitrate: this.settings.bitrate * 1000,
      bitrateMode: "variable",
      // WebCodecs çözücüsü FEC verisini kullanamıyor (kayıpta önceki paketi biz gizliyoruz), o yüzden
      // FEC'e bit harcamak yerine hepsini ses kalitesine veriyoruz. En yüksek karmaşıklık: biraz daha
      // işlemci, belirgin daha temiz ses (20 ms'de bir küçük bir iş, fark edilmez).
      opus: { frameDuration: 20000, complexity: 10, usedtx: false, useinbandfec: false, packetlossperc: 0 },
    } as AudioEncoderConfig);
    this.encoder = enc;
  }

  async join(meId: string) {
    if (this.joined || this.joining) return;
    this.meId = meId;
    this.error = null;
    if (!this.supported()) {
      this.error = t("Bu sistemde ses kodlama desteklenmiyor (Microsoft Edge WebView2'yi güncelle).");
      return;
    }
    this.joining = true;
    // Tıklamanın içinde (ilk await'ten önce) oluştur: sonra oluşursa Windows'ta sessiz (askıda) başlayabiliyor.
    const ctx = this.ensureCtx();
    try {
      const ok = await AudioEncoder.isConfigSupported({ codec: "opus", sampleRate: RATE, numberOfChannels: 1, bitrate: this.settings.bitrate * 1000 });
      if (!ok.supported) {
        this.error = t("Bu sistemde Opus ses kodlaması desteklenmiyor. Microsoft Edge WebView2'yi güncelleyip tekrar dene.");
        this.joining = false;
        await this.cleanup();
        return;
      }
    } catch {}
    try {
      await this.loadWorklet();
      // Mikrofon açılmasa bile kanala gir: başkalarını duy, mikrofonu arkada denemeye devam et.
      let micErr: unknown = null;
      if (!this.stream) await this.openMic().catch((e) => (micErr = e));
      await this.applySink();
      this.makeEncoder();

      // Alma
      this.player = new AudioWorkletNode(ctx, "otonom-player", { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2] });
      this.out = ctx.createGain();
      this.out.gain.value = this.settings.outputVolume / 100;
      this.player.connect(this.out).connect(ctx.destination);
      this.player.port.onmessage = (e) => {
        if (e.data?.stats) this.playerStats = e.data.stats;
      };
      for (const [id, pct] of Object.entries(this.settings.peerVolume)) this.player.port.postMessage({ id, gain: pct / 100 });

      const ch = new Channel<ArrayBuffer | number[]>();
      ch.onmessage = (m) => this.onFrame(m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m));
      await invoke("voice_join", { onFrame: ch });
      await ctx.resume().catch(() => {});
      this.joined = true;
      this.testing = false;
      this.stats = { sent: 0, received: 0, decoded: 0 };
      this.tick ??= setInterval(() => this.decay(), 150);
      this.syncPtt();
      this.chime("join");
      if (micErr) this.micFailed(micErr);
    } catch (e) {
      this.error = (e as { name?: string })?.name ? micError(e) : t("Ses kanalına katılınamadı: {error}", { error: String(e) });
      await this.cleanup();
    } finally {
      this.joining = false;
    }
  }

  async leave() {
    await screenShare.reset();
    await invoke("voice_leave").catch(() => {});
    this.chime("leave");
    // Ayrılma sesi çalabilsin diye kısa bir süre bekle.
    await new Promise((r) => setTimeout(r, 180));
    await this.cleanup();
  }

  toggleMute() {
    if (this.deafened) {
      // Discord gibi: sağırken mikrofonu açmak sağırlığı da kaldırır.
      this.mutedBeforeDeafen = false;
      this.toggleDeafen();
      return;
    }
    this.muted = !this.muted;
    this.applyMonitor();
    this.chime(this.muted ? "off" : "on");
  }

  private mutedBeforeDeafen = false;
  toggleDeafen() {
    this.deafened = !this.deafened;
    queueMicrotask(() => this.applyMonitor());
    if (this.out) this.out.gain.value = this.deafened ? 0 : this.settings.outputVolume / 100;
    if (this.deafened) {
      this.mutedBeforeDeafen = this.muted;
      this.muted = true;
    } else {
      this.muted = this.mutedBeforeDeafen;
    }
    this.chime(this.deafened ? "off" : "on");
  }

  /** Ayarlar ekranındaki mikrofon testi: düzey göstergesi, isteğe bağlı kendini duyma. */
  async startTest() {
    if (this.testing || this.joined) return;
    this.error = null;
    const ctx = this.ensureCtx();
    try {
      await this.loadWorklet();
      await this.openMic();
      await this.applySink();
      this.testing = true;
      this.tick ??= setInterval(() => this.decay(), 150);
      this.syncPtt();
    } catch (e) {
      this.error = micError(e);
      await this.cleanup();
    }
  }

  async stopTest() {
    if (!this.testing) return;
    this.testing = false;
    this.setHearSelf(false);
    if (!this.joined) await this.cleanup();
  }

  setHearSelf(on: boolean) {
    this.hearSelf = on;
    this.applyMonitor();
  }

  /** Kendini duyma: kanaldayken sessiz ya da sağırken susar, böylece duyduğun gönderilenle aynıdır. */
  private applyMonitor() {
    if (!this.monitor) return;
    const on = this.hearSelf && !(this.joined && (this.muted || this.deafened));
    this.monitor.gain.setTargetAtTime(on ? 1 : 0, this.monitor.context.currentTime, 0.015);
  }

  async resume() {
    await this.ctx?.resume().catch(() => {});
  }

  private onCapture(pcm: Float32Array<ArrayBuffer>) {
    const now = performance.now();
    const db = toDb(rms(pcm));
    // Arka plan gürültüsü: hızla düşer; eşiğin altındayken ≈1 dB/sn, üstündeyken ≈0,25 dB/sn yükselir.
    // Konuşurken hızlı yükselseydi uzun konuşmalar birkaç saniye sonra eşiğin altında kalıp kesilirdi;
    // hiç yükselmeseydi sürekli bir uğultu (fan) eşiği hep açık tutardı.
    const gateThr = Math.min(-30, Math.max(-70, this.noiseFloor + 12));
    if (db < this.noiseFloor) this.noiseFloor = db;
    else this.noiseFloor += db < gateThr ? 0.02 : 0.005;
    const auto = Math.min(-30, Math.max(-70, this.noiseFloor + 12));
    const thr = this.settings.autoSensitivity ? auto : this.settings.sensitivityDb;
    // Kulaklıktan sızan karşı taraf sesi mikrofona girip geri gitmesin: karşı taraf konuşurken
    // ve hemen ardından eşik yükselir. Gerçek konuşma çok daha yüksek olduğu için geçer.
    const guard = now < this.remoteUntil ? (this.settings.echoCancellation ? ECHO_GUARD_AEC_DB : ECHO_GUARD_DB) : 0;
    // Klavye tıkırtısı eşiği açmaz ve açık eşiği uzatmaz; yazarken konuşmuyorsan karşıya tuş sesi gitmez.
    const click = this.settings.keyboardFilter && isClick(pcm);
    if (db >= thr + guard && !click) this.openUntil = now + HANGOVER_MS;
    // Bas-konuşta eşik yerine tuş karar verir: basılıyken her şey gider (fısıltı dahil).
    const open = this.settings.pttMode ? this.pttDown || now < this.pttUntil : now < this.openUntil;
    if (now - this.lastLevelPush > 60) {
      this.lastLevelPush = now;
      this.levelDb = db;
      this.gateOpen = open;
      this.autoThresholdDb = auto;
    }
    const talking = open && !this.muted && !this.deafened;
    if (talking) this.lastHeard.set(this.meId, now);
    const ready = this.joined && this.encoder && this.encoder.state === "configured";
    if (!talking || !ready) {
      // Eşik kapalı: son parçaları sakla, konuşma başlayınca baştaki hece kaybolmasın.
      this.wasTalking = false;
      this.preRoll.push(pcm);
      if (this.preRoll.length > PRE_ROLL) this.preRoll.shift();
      return;
    }
    if (!this.wasTalking) {
      this.wasTalking = true;
      for (const old of this.preRoll) this.encodePcm(old);
      this.preRoll = [];
    }
    this.encodePcm(pcm);
  }

  private encodePcm(pcm: Float32Array<ArrayBuffer>) {
    if (!this.encoder || this.encoder.state !== "configured") return;
    const data = new AudioData({ format: "f32", sampleRate: RATE, numberOfFrames: FRAME, numberOfChannels: 1, timestamp: this.ts, data: pcm });
    this.ts += 20000;
    this.encoder.encode(data);
    data.close();
  }

  private onFrame(b: Uint8Array) {
    if (b.length < 67 || !this.ctx || !this.player) return;
    this.stats.received++;
    const id = UTF8.decode(b.subarray(0, 64));
    const seq = (b[64] << 8) | b[65];
    this.play(id, seq, b.subarray(66), true);
  }

  /** İzlediğim yayının sesi: oynatıcıda ayrı bir kaynak gibi çalıyor (üyenin kendi sesinden bağımsız).
   *  Ses kanalında değilsem (oynatıcı yok) çalınmaz. */
  streamAudio(peer: string, seq: number, data: Uint8Array) {
    if (!this.ctx || !this.player || this.deafened) return;
    this.play(`${peer}:yayin`, seq, data, false);
  }

  private play(id: string, seq: number, data: Uint8Array, voiceSrc: boolean) {
    // Aynı paket iki kez gelirse (yeniden bağlanma sırasında olabilir) ikinciyi çalma.
    const last = this.lastSeq.get(id);
    if (last !== undefined && ((seq - last) & 0xffff) === 0) return;
    this.lastSeq.set(id, seq);
    let dec = this.decoders.get(id);
    if (!dec || dec.state === "closed") {
      dec = new AudioDecoder({
        output: (a) => {
          const pcm = new Float32Array(a.numberOfFrames);
          a.copyTo(pcm, { planeIndex: 0, format: "f32-planar" });
          a.close();
          this.stats.decoded++;
          // Yayın sesi (oyun, müzik) konuşma sayılmaz: yankı koruması mikrofonu sürekli kısmasın.
          if (voiceSrc && rms(pcm) > 0.01) {
            this.lastHeard.set(id, performance.now());
            // Yankı koruması: karşı taraf konuşuyor, kısa süre mikrofon eşiğini yükselt.
            this.remoteUntil = performance.now() + ECHO_HOLD_MS;
          }
          // Çözücü paketleri verildiği sırayla çıkarır; sıra numarasını kuyruktan alıp oynatıcıya
          // veriyoruz, o da ağda sırası karışanları düzeltip kayıpları gizliyor.
          const seq = this.decSeqs.get(id)?.shift();
          this.player?.port.postMessage({ id, seq, pcm }, [pcm.buffer]);
        },
        error: () => {
          this.decoders.delete(id);
          this.decSeqs.delete(id);
        },
      });
      dec.configure({ codec: "opus", sampleRate: RATE, numberOfChannels: 1 });
      this.decoders.set(id, dec);
    }
    let q = this.decSeqs.get(id);
    if (!q) this.decSeqs.set(id, (q = []));
    q.push(seq);
    if (q.length > 64) q.splice(0, q.length - 64);
    dec.decode(new EncodedAudioChunk({ type: "key", timestamp: seq * 20000, data }));
  }

  // ---------------- Bas-konuş ----------------

  private setPtt(local: boolean | null, global: boolean | null) {
    if (local !== null) this.pttLocal = local;
    if (global !== null) this.pttGlobal = global;
    const down = this.pttLocal || this.pttGlobal;
    if (this.pttDown && !down) this.pttUntil = performance.now() + PTT_TAIL_MS;
    this.pttDown = down;
  }
  private onKey = (e: KeyboardEvent) => {
    if (e.keyCode !== this.settings.pttVk || e.repeat) return;
    this.setPtt(e.type === "keydown", null);
  };
  private onMouse = (e: MouseEvent) => {
    // Fare yan tuşları: Windows'ta 5 ve 6, tarayıcıda 3 ve 4.
    const vk = e.button === 3 ? 5 : e.button === 4 ? 6 : 0;
    if (vk && vk === this.settings.pttVk) this.setPtt(e.type === "mousedown", null);
  };
  private onBlur = () => this.setPtt(false, null);

  /** Kanaldayken (ya da testte) bas-konuş açıksa tuşu dinlemeye başlar, değilse bırakır. */
  private async syncPtt() {
    const want = this.settings.pttMode && (this.joined || this.testing);
    if (!want) return this.stopPtt();
    if (!this.pttWatching) {
      this.pttWatching = true;
      window.addEventListener("keydown", this.onKey, true);
      window.addEventListener("keyup", this.onKey, true);
      window.addEventListener("mousedown", this.onMouse, true);
      window.addEventListener("mouseup", this.onMouse, true);
      window.addEventListener("blur", this.onBlur);
      this.pttUnlisten = await listen<boolean>("ptt", (e) => this.setPtt(null, e.payload)).catch(() => null);
    }
    // Pencere arkadayken de (oyun, tarayıcı) çalışsın: Windows'ta tuş durumunu motor izler.
    await invoke("ptt_watch", { vkey: this.settings.pttVk }).catch(() => {});
  }

  private stopPtt() {
    if (this.pttWatching) {
      window.removeEventListener("keydown", this.onKey, true);
      window.removeEventListener("keyup", this.onKey, true);
      window.removeEventListener("mousedown", this.onMouse, true);
      window.removeEventListener("mouseup", this.onMouse, true);
      window.removeEventListener("blur", this.onBlur);
      this.pttUnlisten?.();
      this.pttUnlisten = null;
      this.pttWatching = false;
      invoke("ptt_stop").catch(() => {});
    }
    this.pttLocal = this.pttGlobal = false;
    this.pttDown = false;
    this.pttUntil = 0;
  }

  private decay() {
    const now = performance.now();
    const next: Record<string, boolean> = {};
    for (const [id, t] of this.lastHeard) if (now - t < 350) next[id] = true;
    const same = Object.keys(next).length === Object.keys(this.speaking).length && Object.keys(next).every((k) => this.speaking[k]);
    if (!same) this.speaking = next;
  }

  /** Kısa bildirim sesleri (katıldı/ayrıldı/mikrofon). */
  chime(kind: "join" | "leave" | "on" | "off" | "peer-join" | "peer-leave") {
    if (!this.settings.sounds || !this.ctx || this.ctx.state !== "running") return;
    const ctx = this.ctx;
    const notes: Record<typeof kind, number[]> = {
      join: [523, 784],
      leave: [784, 523],
      "peer-join": [659, 880],
      "peer-leave": [659, 440],
      on: [880],
      off: [440],
    };
    const t0 = ctx.currentTime + 0.01;
    notes[kind].forEach((f, i) => {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = "sine";
      o.frequency.value = f;
      const at = t0 + i * 0.09;
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(0.12, at + 0.015);
      g.gain.exponentialRampToValueAtTime(0.0001, at + 0.16);
      o.connect(g).connect(ctx.destination);
      o.start(at);
      o.stop(at + 0.18);
    });
  }

  private async cleanup() {
    this.stopPtt();
    this.stopMicRetry();
    this.micDown = false;
    if (this.tick) clearInterval(this.tick);
    this.tick = null;
    this.stream?.getTracks().forEach((tr) => tr.stop());
    this.stream = null;
    try {
      this.encoder?.close();
    } catch {}
    this.encoder = null;
    for (const d of this.decoders.values())
      try {
        d.close();
      } catch {}
    this.decoders.clear();
    this.decSeqs.clear();
    this.preRoll = [];
    this.wasTalking = false;
    await this.ctx?.close().catch(() => {});
    this.ctx = null;
    this.ctxState = "none";
    this.src = this.inGain = this.cap = this.monitor = null;
    this.player = null;
    this.out = null;
    this.joined = false;
    this.testing = false;
    this.hearSelf = false;
    this.muted = false;
    this.deafened = false;
    this.speaking = {};
    this.lastHeard.clear();
    this.levelDb = -100;
    this.gateOpen = false;
  }
}

export const voice = new VoiceState();
