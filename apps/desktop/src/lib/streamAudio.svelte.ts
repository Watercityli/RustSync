// Yayın sesi (gönderen taraf): ekranı paylaşırken bilgisayarın çaldığı sesi de izleyenlere yolluyoruz.
//
// Sesi Rust yakalıyor (Windows, RustSync'in kendi sesi hariç; yoksa ses kanalındakiler kendi seslerini
// yankı gibi duyardı). Bize 48 kHz stereo ham örnekler geliyor, burada Opus'a çevirip motora veriyoruz;
// motor da sadece ekranımızı izleyenlere gönderiyor. İzleyen taraf bunu ses kanalının oynatıcısında
// ayrı bir kaynak gibi çalıyor (bkz. voice.svelte.ts → streamAudio).

import { Channel, invoke } from "@tauri-apps/api/core";

const RATE = 48000;
/** Windows stereo veriyor; ses kanalının oynatıcısı her kaynağı tek kanal karıştırdığı için burada
 *  tek kanala indirip öyle kodluyoruz (yarı bant genişliği). */
const CH = 1;
/** Opus 20 ms'lik parçalarla çalışıyor. */
const FRAME = 960;

class StreamAudio {
  /** Seçicideki "Bilgisayar sesini de paylaş" kutusu. */
  want = $state(true);
  on = $state(false);
  error = $state<string | null>(null);
  readonly supported = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows") && typeof AudioEncoder !== "undefined";

  private enc: AudioEncoder | null = null;
  private pending = new Float32Array(FRAME * CH * 4);
  private fill = 0;
  private ts = 0;

  constructor() {
    try {
      const v = localStorage.getItem("rustsync.screen.audio");
      if (v !== null) this.want = v === "1";
    } catch {}
  }

  setWant(on: boolean) {
    this.want = on;
    try {
      localStorage.setItem("rustsync.screen.audio", on ? "1" : "0");
    } catch {}
  }

  /** Paylaşım başlayınca çağrılıyor. Açılamazsa görüntü yine gider, sadece hata yazılır. */
  async start() {
    if (!this.supported || !this.want || this.on) return;
    this.error = null;
    try {
      const enc = new AudioEncoder({
        output: (chunk) => {
          const b = new Uint8Array(chunk.byteLength);
          chunk.copyTo(b);
          invoke("screen_audio_send", b).catch(() => {});
        },
        error: () => this.stop(),
      });
      enc.configure({ codec: "opus", sampleRate: RATE, numberOfChannels: CH, bitrate: 96_000, opus: { frameDuration: 20000, complexity: 8 } } as AudioEncoderConfig);
      this.enc = enc;
      this.fill = 0;
      this.ts = 0;
      const ch = new Channel<ArrayBuffer | number[]>();
      ch.onmessage = (m) => this.onPcm(m instanceof ArrayBuffer ? new Float32Array(m) : new Float32Array(new Uint8Array(m).buffer));
      await invoke("screen_audio_start", { onPcm: ch });
      this.on = true;
    } catch (e) {
      this.error = String(e);
      this.closeEncoder();
    }
  }

  async stop() {
    const was = this.on;
    this.on = false;
    this.closeEncoder();
    if (was) await invoke("screen_audio_stop").catch(() => {});
  }

  private closeEncoder() {
    try {
      this.enc?.close();
    } catch {}
    this.enc = null;
  }

  // Windows parçaları 10 ms civarı geliyor; 20 ms'lik (960 örneklik) parçalara toplayıp kodluyoruz.
  private onPcm(stereo: Float32Array) {
    const enc = this.enc;
    if (!enc || enc.state !== "configured") return;
    const pcm = new Float32Array(stereo.length >> 1);
    for (let k = 0; k < pcm.length; k++) pcm[k] = (stereo[2 * k] + stereo[2 * k + 1]) * 0.5;
    let i = 0;
    while (i < pcm.length) {
      const n = Math.min(pcm.length - i, FRAME * CH - this.fill);
      this.pending.set(pcm.subarray(i, i + n), this.fill);
      this.fill += n;
      i += n;
      if (this.fill === FRAME * CH) {
        // Kodlayıcı geride kaldıysa (çok nadir) parçayı atla; birikip gecikme yapmasın.
        if (enc.encodeQueueSize < 10) {
          const data = new AudioData({ format: "f32", sampleRate: RATE, numberOfChannels: CH, numberOfFrames: FRAME, timestamp: this.ts, data: this.pending.slice(0, FRAME * CH) });
          enc.encode(data);
          data.close();
        }
        this.ts += (FRAME * 1_000_000) / RATE;
        this.fill = 0;
      }
    }
  }
}

export const streamAudio = new StreamAudio();
