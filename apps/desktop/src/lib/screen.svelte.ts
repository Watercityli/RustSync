import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n.svelte";
import type { ScreenInfo } from "./api";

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

  private subscribed = false;
  private decoder: VideoDecoder | null = null;
  private decCodec = "";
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

  private async subscribe() {
    if (this.subscribed) return;
    const ch = new Channel<ArrayBuffer | number[]>();
    ch.onmessage = (m) => this.onEvent(m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m));
    await invoke("screen_subscribe", { onEvent: ch });
    this.subscribed = true;
  }

  private onEvent(b: Uint8Array) {
    // 1: biri anahtar kare istedi. Bunu artık Rust kendisi hallediyor.
    if (b[0] === 1) return;
    if (b[0] !== 0 || b.length < 74) return;
    const peer = new TextDecoder().decode(b.subarray(1, 65));
    if (peer !== this.watching) return;
    const key = b[65] === 1;
    const view = new DataView(b.buffer, b.byteOffset + 66, 8);
    const ts = Number(view.getBigUint64(0));
    this.decode(key, ts, b.subarray(74));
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
      // Başka kaynağa geçtiysek açık önizleme yeni yayından devam etsin.
      if (this.selfView !== "off") await this.openSelf();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.starting = false;
    }
  }

  private cleanupShare() {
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

  private async openSelf() {
    this.closeSelf();
    try {
      const d = new VideoDecoder({
        output: (f) => this.drawSelf(f),
        error: () => {
          this.selfWaitKey = true;
        },
      });
      d.configure({ codec: SELF_CODEC, optimizeForLatency: true } as VideoDecoderConfig);
      this.selfDecoder = d;
    } catch {
      return;
    }
    this.selfWaitKey = true;
    const ch = new Channel<ArrayBuffer | number[]>();
    ch.onmessage = (m) => {
      const b = m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m);
      const d = this.selfDecoder;
      if (!d || b.length < 10) return;
      const key = b[0] === 1;
      if (this.selfWaitKey && !key) return;
      if (d.state !== "configured") {
        // Hata sonrası çözücü kapandıysa baştan kur.
        this.openSelf();
        return;
      }
      if (d.decodeQueueSize > 3 && !key) return;
      const ts = Number(new DataView(b.buffer, b.byteOffset + 1, 8).getBigUint64(0));
      try {
        d.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts, data: b.subarray(9) }));
        if (key) this.selfWaitKey = false;
      } catch {
        this.selfWaitKey = true;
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
    this.viewStats = { fps: 0, kbps: 0, w: info?.width ?? 0, h: info?.height ?? 0 };
    if (peer) {
      await this.subscribe();
      this.waitingKey = true;
    }
    await invoke("screen_watch", { peer }).catch((e) => (this.error = String(e)));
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
      const d = new VideoDecoder({
        output: (f) => this.draw(f),
        error: () => {
          // Bozuk akış: temiz anahtar kare iste.
          this.closeDecoder();
          this.waitingKey = true;
          invoke("screen_request_key").catch(() => {});
        },
      });
      d.configure({ codec, optimizeForLatency: true } as VideoDecoderConfig);
      this.decoder = d;
      this.decCodec = codec;
      return true;
    } catch {
      return false;
    }
  }

  /** İzlenen kişinin kodek bilgisi; arayüz ekip listesinden günceller. */
  codecFor: (peer: string) => string | null = () => null;

  private decode(key: boolean, ts: number, data: Uint8Array) {
    if (this.waitingKey && !key) return;
    const codec = this.watching ? this.codecFor(this.watching) : null;
    if (!codec || !this.ensureDecoder(codec)) return;
    const d = this.decoder!;
    if (d.decodeQueueSize > 3 && !key) {
      // Çözücü geride: araya kare sokmak görüntüyü bozar, anahtar kareye kadar bekle.
      this.waitingKey = true;
      invoke("screen_request_key").catch(() => {});
      return;
    }
    try {
      d.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts, data }));
      if (key) this.waitingKey = false;
    } catch {
      this.waitingKey = true;
      invoke("screen_request_key").catch(() => {});
    }
    this.counter.bytes += data.byteLength;
  }

  private draw(f: VideoFrame) {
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
  }
}

export const screenShare = new Screen();
