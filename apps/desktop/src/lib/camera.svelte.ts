// Ses kanalında kamera. Görüntüyü burada VP8'e kodlayıp ham baytlarla Rust'a veriyoruz, Rust da sadece
// izleyenlere yolluyor. Kimse izlemiyorsa kodlayıcı hiç çalışmıyor; işlemci boşuna yanmasın.
// Gelen kameraları da burada çözüp her kişinin kendi küçük tuvaline çiziyoruz.

import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n.svelte";
import { osText } from "./os";
import { screenShare } from "./screen.svelte";

// 0.9.48: 640x360/24 fps/600 kbps çok bulanıktı (Eren "kameralar çok kötü duruyor" dedi). Şimdi 960x540,
// 30 fps. Kodlayıcı izleyen başına bir kez değil bir kez çalışıyor; aynı kare herkese gidiyor.
const W = 960;
const H = 540;
const FPS = 30;
const BITRATE = 1_400_000;
/** Bu kadar karede bir anahtar kare: kare kaybolursa görüntü en geç birkaç saniyede düzelsin. */
const KEY_EVERY = FPS * 4;

// soft/errs: donanım çözücü bu kamerayı çözemezse (iki hata, arada kare yok) yazılımla çöz.
type Remote = { dec: VideoDecoder | null; codec: string; waitKey: boolean; lastKeyAsk: number; soft?: boolean; errs?: number };
type Surface = { canvas: HTMLCanvasElement; ctx: CanvasRenderingContext2D | null };

class Camera {
  on = $state(false);
  starting = $state(false);
  error = $state<string | null>(null);
  /** Kendi önizlememiz: kendi görüntümüzü çözmeye gerek yok, doğrudan video öğesine bağlanıyor. */
  stream = $state<MediaStream | null>(null);
  /** Kimin kamerasından görüntü geldi (döşemede "bekleniyor" yazısı kalksın diye). */
  live = $state<Record<string, boolean>>({});

  private enc: VideoEncoder | null = null;
  private stopReader: (() => void) | null = null;
  private watched = false;
  private wantKey = true;
  private count = 0;
  private poll: ReturnType<typeof setInterval> | null = null;
  private remotes = new Map<string, Remote>();
  /** Döşemelerin tuvalleri. Ayrı tutuluyor: döşeme, izleme listesi güncellenmeden önce de takılabiliyor.
   *  Eskiden tuval o anda bilinmeyen kişiye takılınca düşüyordu ve kamera hiç çizilmiyordu; sadece açan
   *  kişi (kendi videosunu doğrudan gösterdiği için) görebiliyordu. */
  private surfaces = new Map<string, Surface>();
  private watchingSet = "";
  /** Kişinin kodek bilgisi; arayüz ekip listesinden bağlıyor. */
  codecFor: (peer: string) => string | null = () => null;

  constructor() {
    screenShare.onCamFrame = (peer, key, ts, data) => this.decode(peer, key, ts, data);
    screenShare.onCamKey = () => {
      this.watched = true;
      this.wantKey = true;
    };
  }

  // ---- Kendi kameramız ----

  async toggle() {
    if (this.on) await this.stop();
    else await this.start();
  }

  async start() {
    if (this.on || this.starting) return;
    this.error = null;
    this.starting = true;
    let stream: MediaStream | null = null;
    try {
      await screenShare.subscribe();
      stream = await navigator.mediaDevices.getUserMedia({
        video: { width: { ideal: W }, height: { ideal: H }, frameRate: { ideal: FPS, max: 30 } },
        audio: false,
      });
      const track = stream.getVideoTracks()[0];
      if (!track) throw new Error(t("Kamera bulunamadı."));
      const s = track.getSettings();
      // Oranı koruyup en fazla 640 genişliğe indir; kodlayıcı çift sayı istiyor.
      const sw = s.width || W;
      const sh = s.height || H;
      const k = Math.min(1, W / sw);
      const width = Math.max(2, Math.round(sw * k) & ~1);
      const height = Math.max(2, Math.round(sh * k) & ~1);
      const enc = new VideoEncoder({
        output: (chunk) => this.sendChunk(chunk),
        error: () => {
          this.wantKey = true;
        },
      });
      enc.configure({ codec: "vp8", width, height, bitrate: BITRATE, framerate: FPS, latencyMode: "realtime" } as VideoEncoderConfig);
      this.enc = enc;
      await invoke("camera_start", { info: { width, height, fps: FPS, codec: "vp8" } });
      this.stream = stream;
      this.on = true;
      this.count = 0;
      this.wantKey = true;
      this.startReader(track);
      // İzleyen var mı diye ara ara bak; yoksa kodlamayı bırak.
      this.poll = setInterval(async () => {
        const w = await invoke<boolean>("camera_watched").catch(() => false);
        if (w && !this.watched) this.wantKey = true;
        this.watched = w;
      }, 1000);
    } catch (e) {
      stream?.getTracks().forEach((tr) => tr.stop());
      this.closeEncoder();
      const msg = e instanceof Error ? e.message : String(e);
      this.error = /NotAllowed|Permission/i.test(msg) ? osText.camDenied() : /NotFound|bulunamadı/i.test(msg) ? t("Kamera bulunamadı.") : msg;
    } finally {
      this.starting = false;
    }
  }

  private startReader(track: MediaStreamTrack) {
    const encode = (frame: VideoFrame) => {
      const e = this.enc;
      if (!e || e.state !== "configured" || !this.watched || e.encodeQueueSize > 2) {
        frame.close();
        return;
      }
      const key = this.wantKey || this.count % KEY_EVERY === 0;
      this.wantKey = false;
      this.count++;
      try {
        // Boyut farklıysa Chromium'un kodlayıcısı kendisi sığdırıyor.
        e.encode(frame, { keyFrame: key });
      } catch {
        this.wantKey = true;
      }
      frame.close();
    };
    // Chromium'da MediaStreamTrackProcessor var: pencere arkada kalsa da kareler kısılmıyor.
    const P = (globalThis as unknown as { MediaStreamTrackProcessor?: new (o: { track: MediaStreamTrack }) => { readable: ReadableStream<VideoFrame> } }).MediaStreamTrackProcessor;
    if (P) {
      const reader = new P({ track }).readable.getReader();
      let alive = true;
      this.stopReader = () => {
        alive = false;
        reader.cancel().catch(() => {});
      };
      (async () => {
        while (alive) {
          const { value, done } = await reader.read().catch(() => ({ value: undefined, done: true }));
          if (done || !value) break;
          encode(value);
        }
      })();
      return;
    }
    // Yedek yol: video öğesinden kare al.
    const v = document.createElement("video");
    v.muted = true;
    v.srcObject = new MediaStream([track]);
    v.play().catch(() => {});
    const timer = setInterval(() => {
      if (v.readyState < 2) return;
      try {
        encode(new VideoFrame(v, { timestamp: performance.now() * 1000 }));
      } catch {}
    }, 1000 / FPS);
    this.stopReader = () => {
      clearInterval(timer);
      v.srcObject = null;
    };
  }

  private sendChunk(chunk: EncodedVideoChunk) {
    const b = new Uint8Array(9 + chunk.byteLength);
    b[0] = chunk.type === "key" ? 1 : 0;
    new DataView(b.buffer).setBigUint64(1, BigInt(Math.max(0, Math.round(chunk.timestamp))));
    chunk.copyTo(b.subarray(9));
    invoke("camera_send", b).catch(() => {});
  }

  private closeEncoder() {
    try {
      this.enc?.close();
    } catch {}
    this.enc = null;
  }

  async stop() {
    const was = this.on;
    this.on = false;
    if (this.poll) clearInterval(this.poll);
    this.poll = null;
    this.stopReader?.();
    this.stopReader = null;
    this.closeEncoder();
    this.stream?.getTracks().forEach((tr) => tr.stop());
    this.stream = null;
    this.watched = false;
    if (was) await invoke("camera_stop").catch(() => {});
  }

  // ---- Başkalarının kamerası ----

  /** Hangi kişilerin kamerasını izleyeceğimiz; sahne kapalıyken boş liste. */
  async watch(peers: string[]) {
    const key = [...peers].sort().join(",");
    if (key === this.watchingSet) return;
    this.watchingSet = key;
    for (const [p, r] of this.remotes) {
      if (!peers.includes(p)) {
        this.closeDecoder(r);
        this.remotes.delete(p);
        delete this.live[p];
        this.surfaces.delete(p);
      }
    }
    for (const p of peers) if (!this.remotes.has(p)) this.remotes.set(p, { dec: null, codec: "", waitKey: true, lastKeyAsk: 0 });
    await invoke("camera_watch", { peers }).catch(() => {});
  }

  /** Döşemedeki tuvali bağlar. */
  attach(peer: string, canvas: HTMLCanvasElement | null) {
    if (!canvas) {
      this.surfaces.delete(peer);
      return;
    }
    this.surfaces.set(peer, { canvas, ctx: canvas.getContext("2d", { alpha: false, desynchronized: true }) });
    // Yeni tuval boş: bir sonraki anahtar kareyi beklemeden çizilsin diye anahtar kare iste.
    const r = this.remotes.get(peer);
    if (r && this.live[peer]) this.askKey(peer, r);
  }

  private closeDecoder(r: Remote) {
    try {
      r.dec?.close();
    } catch {}
    r.dec = null;
    r.codec = "";
  }

  private askKey(peer: string, r: Remote) {
    r.waitKey = true;
    const now = performance.now();
    if (now - r.lastKeyAsk < 500) return;
    r.lastKeyAsk = now;
    invoke("camera_request_key", { peer }).catch(() => {});
  }

  private decode(peer: string, key: boolean, ts: number, data: Uint8Array) {
    const r = this.remotes.get(peer);
    if (!r) return;
    if (r.waitKey && !key) {
      // Ekrandaki gibi: ilk istek ya da cevabı yolda kaybolduysa birkaç saniyelik düzenli anahtar kareyi
      // beklemek kamerayı donmuş gösteriyordu. İsteği tekrarla (en sık yarım saniyede bir).
      this.askKey(peer, r);
      return;
    }
    const codec = this.codecFor(peer) ?? "vp8";
    if (!r.dec || r.codec !== codec || r.dec.state !== "configured") {
      this.closeDecoder(r);
      try {
        const d: VideoDecoder = new VideoDecoder({
          output: (f) => this.draw(peer, f),
          error: () => {
            // Eski çözücünün geç gelen hatası yenisini kapatmasın.
            if (r.dec !== d) return;
            r.errs = (r.errs ?? 0) + 1;
            if (r.errs >= 2) r.soft = true;
            this.closeDecoder(r);
            this.askKey(peer, r);
          },
        });
        d.configure({ codec, optimizeForLatency: true, ...(r.soft ? { hardwareAcceleration: "prefer-software" } : {}) } as VideoDecoderConfig);
        r.dec = d;
        r.codec = codec;
      } catch {
        return;
      }
    }
    if (r.dec.decodeQueueSize > 8 && !key) {
      this.askKey(peer, r);
      return;
    }
    try {
      r.dec.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts, data }));
      if (key) r.waitKey = false;
    } catch {
      this.askKey(peer, r);
    }
  }

  private draw(peer: string, f: VideoFrame) {
    const r = this.remotes.get(peer);
    if (r) r.errs = 0;
    try {
      const s = this.surfaces.get(peer);
      if (!this.live[peer]) this.live[peer] = true;
      if (!s?.ctx) return;
      const c = s.canvas;
      if (c.width !== f.displayWidth || c.height !== f.displayHeight) {
        c.width = f.displayWidth;
        c.height = f.displayHeight;
      }
      s.ctx.drawImage(f, 0, 0);
    } finally {
      f.close();
    }
  }

  /** Ses kanalından çıkınca her şey kapanır. */
  async reset() {
    await this.stop();
    for (const r of this.remotes.values()) this.closeDecoder(r);
    this.remotes.clear();
    this.surfaces.clear();
    this.watchingSet = "";
    this.live = {};
  }
}

export const camera = new Camera();
