import { streamAudio } from "./streamAudio.svelte";
import { voice } from "./voice.svelte";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n.svelte";
import type { ControlState, InputEvent, ScreenInfo } from "./api";

export type ScreenRes = 720 | 1080;
export const FPS_CHOICES = [15, 30, 45, 60] as const;

/** Seçicide gösterilen bir pencere ya da ekran (Rust'taki `Source`). */
export type ScreenSource = {
  id: string;
  kind: "window" | "screen";
  title: string;
  app: string;
  width: number;
  height: number;
  primary: boolean;
  minimized: boolean;
  /** RustSync'in kendi penceresi: listede en sona atılır. */
  own: boolean;
};

/** Önizleme: küçük resim ve uygulama simgesi (ikisi de düz RGBA). */
export type ScreenThumb = { width: number; height: number; blank: boolean; rgba: Uint8ClampedArray; icon: Uint8ClampedArray | null };

const PREF = "rustsync.screen";
const ICON = 32;
/** Kendi yayınımızı çözerken: H.264 ana profil 4.2, bizim kodlayıcının çıkardığı her boyutu kapsıyor. */
const SELF_CODEC = "avc1.42E02A";
/** Her karede yeni çözücü açıp çöpe atmayalım; telefonda saniyede 30+ kare geliyor. */
const UTF8 = new TextDecoder();

class Screen {
  sharing = $state(false);
  starting = $state(false);
  res = $state<ScreenRes>(1080);
  fps = $state<number>(30);
  /** Seçici penceresi açık mı. */
  pickerOpen = $state(false);
  /** Paylaştığımız kaynak (rozette adı yazsın diye). */
  source = $state<ScreenSource | null>(null);
  /** İzlenen kişinin kimliği. */
  watching = $state<string | null>(null);
  error = $state<string | null>(null);
  /** İzlerken: saniyedeki kare ve kbit/sn. */
  viewStats = $state({ fps: 0, kbps: 0, w: 0, h: 0 });
  waitingKey = $state(false);
  /** Kendi yayınını izleme: kapalıyken hiçbir şey çizilmez, kodlayıcı da kimse izlemiyorsa durur. */
  selfView = $state<"off" | "mini" | "full">("off");
  /** Paylaşım kendi kendine bittiğinde (pencere kapandı vs.) arayüz bildirim göstersin diye. */
  onEnded: (why: string) => void = () => {};
  /** Kamera ve sohbet görüntüsü sahnesi açık mı (ekran izlemeden de açılabiliyor). */
  stage = $state(false);
  /** Uzaktan kontrol durumu: kim istedi, kim kontrol ediyor. */
  control = $state<ControlState>({ requests: [], controller: null, requested: null, controlling: null });
  /** Kontrol durumu değişince (izin geldi, reddedildi, geri alındı) arayüz kısa bir not göstersin diye. */
  onControl: (prev: ControlState, now: ControlState) => void = () => {};
  /** Kamera kareleri ve kamera için anahtar kare istekleri kamera modülüne gidiyor. */
  onCamFrame: (peer: string, key: boolean, ts: number, data: Uint8Array) => void = () => {};
  onCamKey: () => void = () => {};

  private subscribed = false;
  private decoder: VideoDecoder | null = null;
  private decCodec = "";
  /** Donanım çözücü bu yayını çözemedi (bazı telefonların görüntüsü, tuhaf boyutlar): yazılımla çöz.
   *  Eskiden her anahtar karede aynı hata tekrar ediyordu, izleyen hiç görüntü göremiyordu. */
  private softDecode = false;
  private decErrors = 0;
  private canvas: HTMLCanvasElement | null = null;
  private ctx2d: CanvasRenderingContext2D | null = null;
  private miniCanvas: HTMLCanvasElement | null = null;
  private miniCtx: CanvasRenderingContext2D | null = null;
  private selfDecoder: VideoDecoder | null = null;
  private selfWaitKey = true;
  private counter = { frames: 0, bytes: 0, at: performance.now() };

  constructor() {
    try {
      const p = JSON.parse(localStorage.getItem(PREF) ?? "{}");
      if (p.res === 720 || p.res === 1080) this.res = p.res;
      if (FPS_CHOICES.includes(p.fps)) this.fps = p.fps;
    } catch {}
    // Paylaşılan pencere kapanırsa ya da yakalama bozulursa Rust haber veriyor.
    listen<string>("screen-share-ended", (e) => {
      if (!this.sharing) return;
      this.sharing = false;
      this.cleanupShare();
      this.onEnded(e.payload);
    }).catch(() => {});
  }

  private savePref() {
    try {
      localStorage.setItem(PREF, JSON.stringify({ res: this.res, fps: this.fps }));
    } catch {}
  }

  /** Ses kanalına girince çağrılıyor: kontrol istekleri ve kamera kareleri de bu kanaldan geliyor. */
  async subscribe() {
    if (this.subscribed) return;
    const ch = new Channel<ArrayBuffer | number[]>();
    ch.onmessage = (m) => this.onEvent(m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m));
    await invoke("screen_subscribe", { onEvent: ch });
    this.subscribed = true;
  }

  private onEvent(b: Uint8Array) {
    switch (b[0]) {
      // 1: biri anahtar kare istedi. Bunu Rust kendisi hallediyor.
      case 1:
        return;
      case 3: {
        try {
          const now = JSON.parse(UTF8.decode(b.subarray(1))) as ControlState;
          const prev = this.control;
          this.control = now;
          if (!now.controlling) this.releaseHeld();
          this.onControl(prev, now);
        } catch {}
        return;
      }
      case 4:
        this.onCamKey();
        return;
      // 5: izlediğim yayının sesi `[5][üye 64][sıra 2][opus]`.
      case 5: {
        if (b.length < 68) return;
        const peer = UTF8.decode(b.subarray(1, 65));
        if (peer !== this.watching) return;
        voice.streamAudio(peer, (b[65] << 8) | b[66], b.subarray(67));
        return;
      }
    }
    if ((b[0] !== 0 && b[0] !== 2) || b.length < 74) return;
    const peer = UTF8.decode(b.subarray(1, 65));
    const key = b[65] === 1;
    const view = new DataView(b.buffer, b.byteOffset + 66, 8);
    const ts = Number(view.getBigUint64(0));
    if (b[0] === 2) {
      this.onCamFrame(peer, key, ts, b.subarray(74));
      return;
    }
    if (peer !== this.watching) return;
    this.decode(key, ts, b.subarray(74));
  }

  // ---- Uzaktan kontrol ----

  private queue: InputEvent[] = [];
  private flushing = false;
  /** Bizim bastığımız ve henüz bırakmadığımız tuşlar/düğmeler; kontrol bitince ya da odak kaçınca bırakıyoruz. */
  private heldKeys = new Set<string>();
  private heldButtons = new Set<number>();

  async refreshControl() {
    const c = await invoke<ControlState>("control_state").catch(() => null);
    if (c) this.control = c;
  }

  async requestControl() {
    if (!this.watching) return;
    try {
      await invoke("control_request", { peer: this.watching });
    } catch (e) {
      this.error = String(e);
    }
    await this.refreshControl();
  }

  /** İsteğimizden vazgeçer ya da kontrolü bırakır. */
  async releaseControl() {
    this.releaseHeld();
    await this.flush();
    await invoke("control_release").catch(() => {});
    await this.refreshControl();
  }

  /** Paylaşan olarak: isteğe izin ver ya da reddet. */
  async answer(peer: string, allow: boolean) {
    await invoke("control_answer", { peer, allow }).catch((e) => (this.error = String(e)));
    await this.refreshControl();
  }

  /** Ekranımı sormadan kontrol edebilecek üyeler (bu cihazın ayarı). */
  trusted = $state<string[]>([]);
  async loadTrusted() {
    this.trusted = (await invoke<string[] | null>("control_trusted").catch(() => this.trusted)) ?? [];
  }
  async setTrusted(peer: string, on: boolean) {
    try {
      await invoke("set_control_trusted", { peer, on });
    } catch (e) {
      this.error = String(e);
    }
    await this.loadTrusted();
  }

  /** Paylaşan olarak: kontrolü geri al. */
  async revoke() {
    await invoke("control_revoke").catch(() => {});
    await this.refreshControl();
  }

  /** Kontrol ederken olay ekler; aynı karedeki fare hareketleri tek harekete iner. */
  input(ev: InputEvent) {
    if (!this.control.controlling) return;
    if (ev.t === "key") {
      if (ev.down) this.heldKeys.add(ev.code);
      else if (!this.heldKeys.delete(ev.code)) return;
    } else if (ev.t === "btn") {
      if (ev.down) this.heldButtons.add(ev.b);
      else if (!this.heldButtons.delete(ev.b)) return;
    }
    const last = this.queue[this.queue.length - 1];
    if (ev.t === "move" && last?.t === "move") this.queue[this.queue.length - 1] = ev;
    else this.queue.push(ev);
    if (!this.flushing) {
      this.flushing = true;
      requestAnimationFrame(() => this.flush());
    }
  }

  /** Basılı kalan her şeyi bırakır (pencere odağı kaçtı, kontrol bitti). */
  releaseHeld() {
    if (!this.heldKeys.size && !this.heldButtons.size) return;
    const ups: InputEvent[] = [...this.heldKeys].map((code) => ({ t: "key", code, down: false }) as InputEvent);
    for (const b of this.heldButtons) ups.push({ t: "btn", b, down: false });
    this.heldKeys.clear();
    this.heldButtons.clear();
    if (this.control.controlling) {
      this.queue.push(...ups);
      this.flush();
    }
  }

  private async flush() {
    this.flushing = false;
    if (!this.queue.length) return;
    const events = this.queue.splice(0, this.queue.length);
    const ok = await invoke<boolean>("control_input", { events }).catch(() => false);
    if (!ok) await this.refreshControl();
  }

  // ---- Paylaşma ----

  /** Seçiciyi açar. Zaten paylaşıyorsak da açılır: başka pencereye geçmek için. */
  openPicker() {
    this.error = null;
    this.pickerOpen = true;
  }

  async sources(): Promise<ScreenSource[]> {
    return (await invoke<ScreenSource[]>("screen_sources")) ?? [];
  }

  /** Bir kaynağın önizlemesi. Kaynak kaybolduysa `null`. */
  async thumb(id: string, maxW: number, maxH: number): Promise<ScreenThumb | null> {
    const r = await invoke<ArrayBuffer | number[] | null>("screen_thumb", { id, maxW, maxH }).catch(() => null);
    if (!r) return null;
    const b = r instanceof ArrayBuffer ? new Uint8Array(r) : new Uint8Array(r);
    if (b.length < 6) return null;
    const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const width = v.getUint16(0, true);
    const height = v.getUint16(2, true);
    const len = width * height * 4;
    if (b.length < 6 + len) return null;
    const rgba = new Uint8ClampedArray(b.buffer, b.byteOffset + 6, len);
    const il = ICON * ICON * 4;
    const icon = b[5] === 1 && b.length >= 6 + len + il ? new Uint8ClampedArray(b.buffer, b.byteOffset + 6 + len, il) : null;
    return { width, height, blank: b[4] === 1, rgba, icon };
  }

  async start(source: ScreenSource, res: ScreenRes, fps: number) {
    if (this.starting) return;
    this.res = res;
    this.fps = fps;
    this.savePref();
    this.error = null;
    this.starting = true;
    try {
      await this.subscribe();
      await invoke("screen_share_start", { source: source.id, res, fps });
      this.source = source;
      this.sharing = true;
      // Bilgisayar sesi de istenmişse başlat; açılmazsa görüntü yine gider, sadece haber veriyoruz.
      if (streamAudio.want) {
        streamAudio.start().then(() => {
          if (streamAudio.error) this.error = t("Görüntü paylaşılıyor ama bilgisayar sesi açılamadı: {error}", { error: streamAudio.error });
        });
      } else streamAudio.stop();
      // Başka kaynağa geçtiysek açık önizleme yeni yayından devam etsin.
      if (this.selfView !== "off") await this.openSelf();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.starting = false;
    }
  }

  private cleanupShare() {
    streamAudio.stop();
    this.closeSelf();
    this.selfView = "off";
    this.source = null;
  }

  async stop() {
    const was = this.sharing;
    this.sharing = false;
    this.cleanupShare();
    if (was) await invoke("screen_stop").catch(() => {});
  }

  // ---- Kendi yayınını izleme ----

  /** Küçük önizleme penceresi kendi tuvalini buradan bağlıyor. */
  attachMini(canvas: HTMLCanvasElement | null) {
    this.miniCanvas = canvas;
    this.miniCtx = canvas?.getContext("2d", { alpha: false, desynchronized: true }) ?? null;
  }

  /** Kendi yayınımız için çözücü. Hata verirse hemen temiz anahtar kare istiyor. */
  private makeSelfDecoder(): VideoDecoder | null {
    try {
      const d: VideoDecoder = new VideoDecoder({
        output: (f) => this.drawSelf(f),
        error: () => {
          if (this.selfDecoder !== d) return;
          this.selfWaitKey = true;
          this.askSelfKey();
        },
      });
      d.configure({ codec: SELF_CODEC, optimizeForLatency: true } as VideoDecoderConfig);
      return d;
    } catch {
      return null;
    }
  }

  private async openSelf() {
    this.closeSelf();
    const first = this.makeSelfDecoder();
    if (!first) return;
    this.selfDecoder = first;
    this.selfWaitKey = true;
    const ch = new Channel<ArrayBuffer | number[]>();
    ch.onmessage = (m) => {
      const b = m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m);
      let d = this.selfDecoder;
      if (!d || b.length < 10) return;
      const key = b[0] === 1;
      if (this.selfWaitKey && !key) {
        // Kendi yayınını izlerken de: anahtar kare beklerken isteği tekrarla, düzenli kareyi bekleme.
        this.askSelfKey();
        return;
      }
      if (d.state !== "configured") {
        // Hata sonrası çözücü kapandıysa sadece çözücüyü yeniden kuruyoruz ve bu anahtar kareyi hemen
        // çözüyoruz. Eskiden bütün kendi-görüntü bağlantısı kapatılıp açılıyor, bu kare de çöpe gidiyordu;
        // görüntü bir sonraki anahtar kareye kadar donuk kalıyordu.
        const n = this.makeSelfDecoder();
        if (!n) return;
        this.selfDecoder = d = n;
      }
      // Ara kareyi atıp sonrakini çözmek görüntüyü bozuyordu (kayan, lekeli kareler). Çok gerideysek
      // atıyoruz ama o zaman temiz bir anahtar kareye kadar bekliyoruz.
      if (d.decodeQueueSize > 10 && !key) {
        this.selfWaitKey = true;
        this.askSelfKey();
        return;
      }
      const ts = Number(new DataView(b.buffer, b.byteOffset + 1, 8).getBigUint64(0));
      try {
        d.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts, data: b.subarray(9) }));
        if (key) this.selfWaitKey = false;
      } catch {
        this.selfWaitKey = true;
        this.askSelfKey();
      }
    };
    await invoke("screen_self_view", { onFrame: ch }).catch(() => {});
  }

  private closeSelf() {
    if (this.selfDecoder) {
      try {
        this.selfDecoder.close();
      } catch {}
      this.selfDecoder = null;
      invoke("screen_self_view_off").catch(() => {});
    }
  }

  private drawSelf(f: VideoFrame) {
    try {
      const full = this.selfView === "full";
      const c = full ? this.canvas : this.miniCanvas;
      const g = full ? this.ctx2d : this.miniCtx;
      if (!c || !g) return;
      if (c.width !== f.displayWidth || c.height !== f.displayHeight) {
        c.width = f.displayWidth;
        c.height = f.displayHeight;
      }
      g.drawImage(f, 0, 0);
    } finally {
      f.close();
    }
  }

  // ---- İzleme ----

  attach(canvas: HTMLCanvasElement | null) {
    this.canvas = canvas;
    this.ctx2d = canvas?.getContext("2d", { alpha: false, desynchronized: true }) ?? null;
  }

  /** Kendi yayınını izleme: "mini" küçük pencerede, "full" izleme alanında. */
  viewSelf(mode: "off" | "mini" | "full") {
    if (mode !== "off" && !this.sharing) return;
    if (mode === "full" && this.watching) this.watch(null);
    this.selfView = mode;
    // Mini ↔ büyük geçişte de baştan açıyoruz: Rust yeni kanalı görünce anahtar kare yolluyor,
    // ekran durağan olsa bile yeni tuval boş kalmıyor.
    if (mode === "off") this.closeSelf();
    else this.openSelf();
  }

  async watch(peer: string | null, info?: ScreenInfo) {
    if (peer && this.selfView === "full") this.viewSelf("off");
    if (peer === this.watching) return;
    this.closeDecoder();
    this.watching = peer;
    this.softDecode = false;
    this.decErrors = 0;
    this.viewStats = { fps: 0, kbps: 0, w: info?.width ?? 0, h: info?.height ?? 0 };
    if (peer) {
      await this.subscribe();
      this.waitingKey = true;
    }
    await invoke("screen_watch", { peer }).catch((e) => (this.error = String(e)));
    // Başka ekrana geçince ya da izlemeyi bırakınca kontrol de biter.
    this.releaseHeld();
    await this.refreshControl();
  }

  /** Paylaşan ayarı değiştirdiyse (ör. pencere boyutu) çözücü yeniden kurulur. */
  infoChanged(info: ScreenInfo | null | undefined) {
    if (!info) return;
    if (info.codec !== this.decCodec) this.closeDecoder();
  }

  private closeDecoder() {
    try {
      this.decoder?.close();
    } catch {}
    this.decoder = null;
    this.decCodec = "";
  }

  private ensureDecoder(codec: string) {
    if (this.decoder && this.decCodec === codec && this.decoder.state === "configured") return true;
    this.closeDecoder();
    try {
      const d: VideoDecoder = new VideoDecoder({
        output: (f) => this.draw(f),
        error: () => {
          // Eski bir çözücünün geç gelen hatası yenisini kapatmasın (ör. kodek değişince).
          if (this.decoder !== d) return;
          // Arada hiç kare çıkmadan iki kez hata verdiyse donanım bu akışı çözemiyor: yazılıma geç.
          if (!this.softDecode && ++this.decErrors >= 2) this.softDecode = true;
          // Bozuk akış: temiz anahtar kare iste.
          this.closeDecoder();
          this.waitingKey = true;
          invoke("screen_request_key").catch(() => {});
        },
      });
      d.configure({ codec, optimizeForLatency: true, ...(this.softDecode ? { hardwareAcceleration: "prefer-software" } : {}) } as VideoDecoderConfig);
      this.decoder = d;
      this.decCodec = codec;
      return true;
    } catch {
      return false;
    }
  }

  /** İzlenen kişinin kodek bilgisi; arayüz ekip listesinden günceller. */
  codecFor: (peer: string) => string | null = () => null;

  private lastKeyAsk = 0;
  private lastSelfKeyAsk = 0;
  /** Kendi yayınımız için anahtar kare: istek kendi kodlayıcımıza gider. En sık 700 ms'de bir. */
  private askSelfKey() {
    const now = performance.now();
    if (now - this.lastSelfKeyAsk < 700) return;
    this.lastSelfKeyAsk = now;
    invoke("screen_self_key").catch(() => {});
  }
  /** Anahtar kare bekliyorsak isteği tekrarla: ilk istek ya da cevabı yolda kaybolursa 4 saniyelik
   *  düzenli anahtar kareyi beklemek "donma" gibi görünüyordu. En sık 700 ms'de bir. */
  private askKey() {
    const now = performance.now();
    if (now - this.lastKeyAsk < 700) return;
    this.lastKeyAsk = now;
    invoke("screen_request_key").catch(() => {});
  }

  private decode(key: boolean, ts: number, data: Uint8Array) {
    if (this.waitingKey && !key) {
      this.askKey();
      return;
    }
    const codec = this.watching ? this.codecFor(this.watching) : null;
    if (!codec || !this.ensureDecoder(codec)) return;
    const d = this.decoder!;
    // Eskiden 3 karede bir sıra dolunca anahtar kare bekleniyordu; telefonda ve yoğun sahnede bu sık
    // donmaya yol açıyordu. Kısa bir gecikmeyi çözücü kendisi eritiyor, ancak iyice geride kalınca bekliyoruz.
    if (d.decodeQueueSize > 10 && !key) {
      // Çözücü çok geride: araya kare sokmak görüntüyü bozar, anahtar kareye kadar bekle.
      this.waitingKey = true;
      this.askKey();
      return;
    }
    try {
      d.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts, data }));
      if (key) this.waitingKey = false;
    } catch {
      this.waitingKey = true;
      this.askKey();
    }
    this.counter.bytes += data.byteLength;
  }

  private draw(f: VideoFrame) {
    this.decErrors = 0;
    try {
      const c = this.canvas;
      if (c && this.ctx2d) {
        if (c.width !== f.displayWidth || c.height !== f.displayHeight) {
          c.width = f.displayWidth;
          c.height = f.displayHeight;
        }
        this.ctx2d.drawImage(f, 0, 0);
      }
      this.counter.frames++;
      const now = performance.now();
      const dt = now - this.counter.at;
      if (dt >= 1000) {
        this.viewStats = { fps: Math.round((this.counter.frames * 1000) / dt), kbps: Math.round((this.counter.bytes * 8) / dt), w: f.displayWidth, h: f.displayHeight };
        this.counter = { frames: 0, bytes: 0, at: now };
      }
    } finally {
      f.close();
    }
  }

  /** Ses kanalından çıkınca her şey kapanır. */
  async reset() {
    await this.stop();
    this.closeDecoder();
    this.watching = null;
    this.stage = false;
    this.queue = [];
    this.heldKeys.clear();
    this.heldButtons.clear();
    this.control = { requests: [], controller: null, requested: null, controlling: null };
  }
}

export const screenShare = new Screen();
