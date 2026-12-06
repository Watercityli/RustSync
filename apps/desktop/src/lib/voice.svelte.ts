import { Channel, invoke } from "@tauri-apps/api/core";

const RATE = 48000;
const FRAME = 960; // 20 ms

function rms(a: Float32Array) {
  let s = 0;
  for (let i = 0; i < a.length; i++) s += a[i] * a[i];
  return Math.sqrt(s / a.length);
}

/** Discord tarzı ses kanalı: mikrofon → Opus → motor (iroh datagram) → üyeler. */
class VoiceState {
  joined = $state(false);
  joining = $state(false);
  muted = $state(false);
  deafened = $state(false);
  /** Konuşan üyeler (kimlik → son ses zamanı ms). */
  speaking = $state<Record<string, boolean>>({});
  error = $state<string | null>(null);

  private ctx: AudioContext | null = null;
  private stream: MediaStream | null = null;
  private encoder: AudioEncoder | null = null;
  private player: AudioWorkletNode | null = null;
  private out: GainNode | null = null;
  private decoders = new Map<string, AudioDecoder>();
  private lastHeard = new Map<string, number>();
  private ts = 0;
  private tick: ReturnType<typeof setInterval> | null = null;
  meId = "";
  /** Teşhis sayaçları (arayüzde gösterilmez). */
  stats = { sent: 0, received: 0, decoded: 0 };

  supported() {
    return typeof AudioEncoder !== "undefined" && typeof AudioDecoder !== "undefined" && !!navigator.mediaDevices?.getUserMedia;
  }

  async join(meId: string) {
    if (this.joined || this.joining) return;
    this.meId = meId;
    this.error = null;
    if (!this.supported()) {
      this.error = "Bu sistemde ses kodlama desteklenmiyor (WebView2'yi güncelle).";
      return;
    }
    this.joining = true;
    try {
      this.stream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1, sampleRate: RATE },
      });
      this.ctx = new AudioContext({ sampleRate: RATE, latencyHint: "interactive" });
      await this.ctx.audioWorklet.addModule("/voice-worklet.js");

      // Gönderme
      this.encoder = new AudioEncoder({
        output: (chunk) => {
          if (this.muted || this.deafened) return;
          const b = new Uint8Array(chunk.byteLength);
          chunk.copyTo(b);
          this.stats.sent++;
          invoke("voice_send", b).catch(() => {});
        },
        error: (e) => (this.error = `Kodlayıcı: ${e.message}`),
      });
      this.encoder.configure({ codec: "opus", sampleRate: RATE, numberOfChannels: 1, bitrate: 32000, opus: { frameDuration: 20000 } } as AudioEncoderConfig);
      const src = this.ctx.createMediaStreamSource(this.stream);
      const cap = new AudioWorkletNode(this.ctx, "otonom-capture", { numberOfInputs: 1, numberOfOutputs: 0 });
      cap.port.onmessage = (e: MessageEvent<Float32Array<ArrayBuffer>>) => this.onCapture(e.data);
      src.connect(cap);

      // Alma
      this.player = new AudioWorkletNode(this.ctx, "otonom-player", { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2] });
      this.out = this.ctx.createGain();
      this.player.connect(this.out).connect(this.ctx.destination);

      const ch = new Channel<ArrayBuffer | number[]>();
      ch.onmessage = (m) => this.onFrame(m instanceof ArrayBuffer ? new Uint8Array(m) : new Uint8Array(m));
      await invoke("voice_join", { onFrame: ch });
      this.joined = true;
      this.tick = setInterval(() => this.decay(), 150);
    } catch (e) {
      this.error = String(e).includes("NotAllowed") ? "Mikrofon izni verilmedi." : `Ses kanalına katılınamadı: ${e}`;
      await this.cleanup();
    } finally {
      this.joining = false;
    }
  }

  async leave() {
    await invoke("voice_leave").catch(() => {});
    await this.cleanup();
  }

  toggleMute() {
    this.muted = !this.muted;
    if (!this.muted && this.deafened) this.deafened = false;
  }

  toggleDeafen() {
    this.deafened = !this.deafened;
    if (this.out) this.out.gain.value = this.deafened ? 0 : 1;
  }

  private onCapture(pcm: Float32Array<ArrayBuffer>) {
    if (!this.encoder || this.encoder.state !== "configured") return;
    if (!this.muted && !this.deafened && rms(pcm) > 0.02) this.lastHeard.set(this.meId, performance.now());
    const data = new AudioData({ format: "f32", sampleRate: RATE, numberOfFrames: FRAME, numberOfChannels: 1, timestamp: this.ts, data: pcm });
    this.ts += 20000;
    this.encoder.encode(data);
    data.close();
  }

  private onFrame(b: Uint8Array) {
    if (b.length < 67 || !this.ctx || !this.player) return;
    this.stats.received++;
    const id = new TextDecoder().decode(b.subarray(0, 64));
    const seq = (b[64] << 8) | b[65];
    let dec = this.decoders.get(id);
    if (!dec || dec.state === "closed") {
      dec = new AudioDecoder({
        output: (a) => {
          const pcm = new Float32Array(a.numberOfFrames);
          a.copyTo(pcm, { planeIndex: 0, format: "f32-planar" });
          a.close();
          this.stats.decoded++;
          if (rms(pcm) > 0.02) this.lastHeard.set(id, performance.now());
          this.player?.port.postMessage({ id, pcm }, [pcm.buffer]);
        },
        error: () => this.decoders.delete(id),
      });
      dec.configure({ codec: "opus", sampleRate: RATE, numberOfChannels: 1 });
      this.decoders.set(id, dec);
    }
    dec.decode(new EncodedAudioChunk({ type: "key", timestamp: seq * 20000, data: b.subarray(66) }));
  }

  private decay() {
    const now = performance.now();
    const next: Record<string, boolean> = {};
    for (const [id, t] of this.lastHeard) if (now - t < 350) next[id] = true;
    const same = Object.keys(next).length === Object.keys(this.speaking).length && Object.keys(next).every((k) => this.speaking[k]);
    if (!same) this.speaking = next;
  }

  private async cleanup() {
    if (this.tick) clearInterval(this.tick);
    this.tick = null;
    this.stream?.getTracks().forEach((t) => t.stop());
    this.stream = null;
    try { this.encoder?.close(); } catch {}
    this.encoder = null;
    for (const d of this.decoders.values()) try { d.close(); } catch {}
    this.decoders.clear();
    await this.ctx?.close().catch(() => {});
    this.ctx = null;
    this.player = null;
    this.out = null;
    this.joined = false;
    this.speaking = {};
    this.lastHeard.clear();
  }
}

export const voice = new VoiceState();
