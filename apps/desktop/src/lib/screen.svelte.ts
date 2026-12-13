import { Channel, invoke } from "@tauri-apps/api/core";
import { t } from "./i18n.svelte";

export type ScreenRes = 720 | 1080;
export const FPS_CHOICES = [15, 30, 45, 60] as const;
import type { ScreenInfo } from "./api";

// Chromium'a (WebView2) özgü; TypeScript'in DOM tanımlarında yok.
declare class MediaStreamTrackProcessor {
  constructor(init: { track: MediaStreamTrack });
  readable: ReadableStream<VideoFrame>;
}

const PREF = "rustsync.screen";
/** Anahtar kare aralığı (ms): yeni izleyen en geç bu kadar bekler. */
const KEY_EVERY = 4000;

/** Kodlayıcı adayları: önce donanımla hızlanan H.264, olmazsa VP9/VP8. */
function codecs(h: number, fps: number): string[] {
  const avcLevel = h > 720 || fps > 30 ? "2A" : "1F";
  return [`avc1.42E0${avcLevel}`, `avc1.4D40${avcLevel}`, "vp09.00.41.08", "vp8"];
}

/** Görüntü kalitesine göre bit hızı (bit/sn). */
function bitrate(h: number, fps: number) {
  const base = h > 720 ? 4_500_000 : 2_200_000;
  return Math.round(base * Math.max(0.5, Math.min(1.6, fps / 30)));
}

class Screen {
  sharing = $state(false);
  starting = $state(false);
  res = $state<ScreenRes>(1080);
  fps = $state<number>(30);
  /** İzlenen kişinin kimliği. */
  watching = $state<string | null>(null);
  error = $state<string | null>(null);
  /** İzlerken: saniyedeki kare ve kbit/sn. */
  viewStats = $state({ fps: 0, kbps: 0, w: 0, h: 0 });
  waitingKey = $state(false);
  /** Kendi yayınını izleme: kapalıyken hiçbir şey çizilmez, ek bellek/işlemci yok. */
  selfView = $state<"off" | "mini" | "full">("off");
  /** Kendi yayınımızın akışı (önizleme bunu gösterir; ayrıca kodlanmaz). */
  local = $state.raw<MediaStream | null>(null);

  private subscribed = false;
  private stream: MediaStream | null = null;
  private worker: Worker | null = null;
  private encoder: VideoEncoder | null = null;
  private reader: ReadableStreamDefaultReader<VideoFrame> | null = null;
  private forceKey = true;
  private lastKey = 0;
  private encW = 0;
  private encH = 0;
  private codec = "";
  private decoder: VideoDecoder | null = null;
  private decCodec = "";
  private canvas: HTMLCanvasElement | null = null;
  private ctx2d: CanvasRenderingContext2D | null = null;
  private counter = { frames: 0, bytes: 0, at: performance.now() };

  constructor() {
    try {
      const p = JSON.parse(localStorage.getItem(PREF) ?? "{}");
      if (p.res === 720 || p.res === 1080) this.res = p.res;
      if (FPS_CHOICES.includes(p.fps)) this.fps = p.fps;
    } catch {}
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
    if (b[0] === 1) {
      this.forceKey = true;
      this.worker?.postMessage({ type: "key" });
      return;
    }
    if (b[0] !== 0 || b.length < 74) return;
    const peer = new TextDecoder().decode(b.subarray(1, 65));
    if (peer !== this.watching) return;
    const key = b[65] === 1;
    const view = new DataView(b.buffer, b.byteOffset + 66, 8);
    const ts = Number(view.getBigUint64(0));
    this.decode(key, ts, b.subarray(74));
  }

  // ---- Paylaşma ----

  async start(res: ScreenRes, fps: number) {
    if (this.sharing || this.starting) return;
    this.res = res;
    this.fps = fps;
    this.savePref();
    this.error = null;
    this.starting = true;
    try {
      if (typeof VideoEncoder === "undefined" || typeof MediaStreamTrackProcessor === "undefined") {
        throw new Error(t("Bu sistem ekran paylaşımını desteklemiyor."));
      }
      await this.subscribe();
      const stream = await navigator.mediaDevices.getDisplayMedia({
        video: { height: { max: res }, width: { max: Math.round((res * 16) / 9) }, frameRate: { ideal: fps, max: fps } },
        audio: false,
      });
      const track = stream.getVideoTracks()[0];
      track.contentHint = "detail";
      track.onended = () => this.stop();
      this.stream = stream;
      this.local = stream;
      const s = track.getSettings();
      // Kodlayıcı ayrı iş parçacığında: kurulumu ve her kare arayüzü kasmasın.
      if (!(await this.startWorker(track, s.width ?? 1920, s.height ?? 1080))) {
        const { w, h } = this.fit(s.width ?? 1920, s.height ?? 1080);
        await this.configure(w, h);
        await invoke("screen_start", { info: { width: w, height: h, fps, codec: this.codec } });
        this.sharing = true;
        this.pump(track);
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      // Kullanıcı seçim penceresini kapattıysa hata sayılmaz.
      if (!/NotAllowed|Permission|denied|AbortError/i.test(msg)) this.error = msg;
      this.cleanupShare();
    } finally {
      this.starting = false;
    }
  }

  /** Kodlamayı işçiye verir. İlk ayar oturunca `true`; işçi kullanılamıyorsa `false` (eski yol devreye girer). */
  private startWorker(track: MediaStreamTrack, width: number, height: number): Promise<boolean> {
    return new Promise((resolve, reject) => {
      let w: Worker;
      let settled = false;
      const done = (ok: boolean) => {
        if (settled) return;
        settled = true;
        if (!ok) {
          w?.terminate();
          if (this.worker === w) this.worker = null;
        }
        resolve(ok);
      };
      try {
        w = new Worker("/screen-encoder.js");
        const proc = new MediaStreamTrackProcessor({ track });
        w.onmessage = (e) => {
          const m = e.data;
          if (m.type === "chunk") {
            invoke("screen_send", m.data).catch(() => {});
          } else if (m.type === "configured") {
            this.codec = m.codec;
            invoke("screen_start", { info: { width: m.width, height: m.height, fps: m.fps, codec: m.codec } })
              .then(() => {
                if (!settled) {
                  this.sharing = true;
                  settled = true;
                  resolve(true);
                }
              })
              .catch((err) => {
                if (!settled) {
                  settled = true;
                  w.terminate();
                  this.worker = null;
                  reject(err);
                }
              });
          } else if (m.type === "unsupported") {
            done(false);
          } else if (m.type === "error") {
            const msg = m.message === "no-encoder" ? t("Görüntü kodlayıcı bulunamadı.") : t("Görüntü kodlayıcı: {error}", { error: m.message });
            if (!settled) {
              settled = true;
              w.terminate();
              this.worker = null;
              reject(new Error(msg));
            } else {
              this.error = msg;
              this.stop();
            }
          } else if (m.type === "ended") {
            this.stop();
          }
        };
        w.onerror = () => done(false);
        this.worker = w;
        w.postMessage({ type: "start", readable: proc.readable, width, height, res: this.res, fps: this.fps }, [proc.readable as unknown as Transferable]);
      } catch {
        done(false);
      }
    });
  }

  /** Kaynak boyutunu seçilen yüksekliğe sığdırır (çift sayılar: kodlayıcılar ister). */
  private fit(sw: number, sh: number) {
    const scale = Math.min(1, this.res / sh);
    const w = Math.max(2, Math.round((sw * scale) / 2) * 2);
    const h = Math.max(2, Math.round((sh * scale) / 2) * 2);
    return { w, h };
  }

  private async configure(w: number, h: number) {
    // Önce ekran kartının kodlayıcısı (işlemciyi yormaz), yoksa yazılımla.
    const tries = (["prefer-hardware", "no-preference"] as const).flatMap((hw) => codecs(h, this.fps).map((codec) => ({ codec, hw })));
    for (const { codec, hw } of tries) {
      const cfg: VideoEncoderConfig = {
        codec,
        width: w,
        height: h,
        bitrate: bitrate(h, this.fps),
        framerate: this.fps,
        latencyMode: "realtime",
        hardwareAcceleration: hw,
        ...(codec.startsWith("avc1") ? { avc: { format: "annexb" } } : {}),
      } as VideoEncoderConfig;
      const ok = await VideoEncoder.isConfigSupported(cfg).catch(() => null);
      if (!ok?.supported) continue;
      try {
        this.encoder?.close();
      } catch {}
      this.encoder = new VideoEncoder({
        output: (chunk) => this.sendChunk(chunk),
        error: (e) => {
          this.error = t("Görüntü kodlayıcı: {error}", { error: e.message });
          this.stop();
        },
      });
      this.encoder.configure(cfg);
      this.codec = codec;
      this.encW = w;
      this.encH = h;
      this.forceKey = true;
      return;
    }
    throw new Error(t("Görüntü kodlayıcı bulunamadı."));
  }

  private sendChunk(chunk: EncodedVideoChunk) {
    const b = new Uint8Array(9 + chunk.byteLength);
    b[0] = chunk.type === "key" ? 1 : 0;
    new DataView(b.buffer).setBigUint64(1, BigInt(Math.max(0, Math.round(chunk.timestamp))));
    chunk.copyTo(b.subarray(9));
    invoke("screen_send", b).catch(() => {});
  }

  private async pump(track: MediaStreamTrack) {
    const proc = new MediaStreamTrackProcessor({ track });
    this.reader = proc.readable.getReader();
    const minGap = 1000 / this.fps - 2;
    let last = 0;
    while (this.sharing && this.reader) {
      const r = await this.reader.read().catch(() => null);
      if (!r || r.done) break;
      const frame = r.value;
      try {
        const now = performance.now();
        const enc = this.encoder;
        // Kaynak daha hızlıysa kare atla; kodlayıcı geride kaldıysa bekletme, at.
        if (!enc || now - last < minGap || enc.encodeQueueSize > 2) continue;
        last = now;
        const { w, h } = this.fit(frame.displayWidth, frame.displayHeight);
        if (w !== this.encW || h !== this.encH) {
          // Paylaşılan pencere boyut değiştirdi.
          await this.configure(w, h);
          await invoke("screen_start", { info: { width: w, height: h, fps: this.fps, codec: this.codec } }).catch(() => {});
        }
        const key = this.forceKey || now - this.lastKey > KEY_EVERY;
        if (key) {
          this.forceKey = false;
          this.lastKey = now;
        }
        this.encoder!.encode(frame, { keyFrame: key });
      } catch {
        // Tek karelik hata akışı durdurmasın.
      } finally {
        frame.close();
      }
    }
  }

  private cleanupShare() {
    if (this.worker) {
      this.worker.postMessage({ type: "stop" });
      const w = this.worker;
      // Kodlayıcıyı kapatma fırsatı tanı, sonra iş parçacığını tamamen bırak.
      setTimeout(() => w.terminate(), 300);
      this.worker = null;
    }
    this.selfView = "off";
    this.local = null;
    this.reader?.cancel().catch(() => {});
    this.reader = null;
    this.stream?.getTracks().forEach((tr) => tr.stop());
    this.stream = null;
    try {
      this.encoder?.close();
    } catch {}
    this.encoder = null;
  }

  async stop() {
    const was = this.sharing;
    this.sharing = false;
    this.cleanupShare();
    if (was) await invoke("screen_stop").catch(() => {});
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
  }

  async watch(peer: string | null, info?: ScreenInfo) {
    if (peer && this.selfView === "full") this.selfView = "off";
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
