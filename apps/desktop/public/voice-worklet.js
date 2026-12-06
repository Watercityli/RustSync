// Ses kanalı için AudioWorklet işlemcileri (ses iş parçacığında çalışır).

// Mikrofon: 20 ms'lik (960 örnek @48 kHz) mono bloklar halinde ana iş parçacığına gönderir.
class Capture extends AudioWorkletProcessor {
  constructor() {
    super();
    this.buf = new Float32Array(960);
    this.n = 0;
  }
  process(inputs) {
    const ch = inputs[0] && inputs[0][0];
    if (ch) {
      for (let i = 0; i < ch.length; i++) {
        this.buf[this.n++] = ch[i];
        if (this.n === 960) {
          this.port.postMessage(this.buf, [this.buf.buffer]);
          this.buf = new Float32Array(960);
          this.n = 0;
        }
      }
    }
    return true;
  }
}

// Oynatıcı: üye başına küçük titreşim tamponu; gecikme büyürse eski parçalar atılır.
class Player extends AudioWorkletProcessor {
  constructor() {
    super();
    this.peers = new Map(); // id -> { q: Float32Array[], off: number, started: boolean, gain: number }
    this.gains = new Map(); // id -> üye başına ses düzeyi
    this.port.onmessage = (e) => {
      const { id, pcm, leave, gain } = e.data;
      if (leave) { this.peers.delete(id); return; }
      if (gain !== undefined) {
        this.gains.set(id, gain);
        const q = this.peers.get(id);
        if (q) q.gain = gain;
        return;
      }
      let p = this.peers.get(id);
      if (!p) { p = { q: [], off: 0, started: false, gain: this.gains.get(id) ?? 1 }; this.peers.set(id, p); }
      p.q.push(pcm);
      // 200 ms'den fazla birikirse en eskileri at (gecikme büyümesin).
      while (p.q.length > 10) { p.q.shift(); p.off = 0; }
    };
  }
  process(_inputs, outputs) {
    const out = outputs[0][0];
    out.fill(0);
    for (const p of this.peers.values()) {
      // Başlamadan önce 2 parça (40 ms) biriksin.
      if (!p.started) { if (p.q.length >= 2) p.started = true; else continue; }
      let i = 0;
      while (i < out.length && p.q.length) {
        const cur = p.q[0];
        const take = Math.min(out.length - i, cur.length - p.off);
        for (let k = 0; k < take; k++) out[i + k] += cur[p.off + k] * p.gain;
        i += take;
        p.off += take;
        if (p.off >= cur.length) { p.q.shift(); p.off = 0; }
      }
      if (!p.q.length) p.started = false;
    }
    for (let i = 0; i < out.length; i++) out[i] = Math.max(-1, Math.min(1, out[i]));
    for (let c = 1; c < outputs[0].length; c++) outputs[0][c].set(out);
    return true;
  }
}

registerProcessor("otonom-capture", Capture);
registerProcessor("otonom-player", Player);
