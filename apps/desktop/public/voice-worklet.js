// Ses kanalı için AudioWorklet işlemcileri (ses iş parçacığında çalışır, arayüz donsa da ses akar).

const FRAME = 960; // 20 ms @ 48 kHz

// Mikrofon: 20 ms'lik (960 örnek) mono bloklar halinde ana iş parçacığına gönderir.
class Capture extends AudioWorkletProcessor {
  constructor() {
    super();
    this.buf = new Float32Array(FRAME);
    this.n = 0;
  }
  process(inputs) {
    const ch = inputs[0] && inputs[0][0];
    if (ch) {
      for (let i = 0; i < ch.length; i++) {
        this.buf[this.n++] = ch[i];
        if (this.n === FRAME) {
          this.port.postMessage(this.buf, [this.buf.buffer]);
          this.buf = new Float32Array(FRAME);
          this.n = 0;
        }
      }
    }
    return true;
  }
}

// 16 bitlik sıra numaraları 65535'ten sonra 0'a döner; karşılaştırmayı ona göre yapıyoruz.
const ahead = (a, b) => (a - b) & 0xffff; // a, b'den kaç adım ileride
const before = (a, b) => {
  const d = ahead(b, a);
  return d !== 0 && d < 0x8000;
};

// Ufak bir sınırlayıcı: üst üste konuşunca sert kırpma (cızırtı) yerine yumuşakça bastırır.
function limit(x) {
  const a = x < 0 ? -x : x;
  if (a <= 0.9) return x;
  return (x < 0 ? -1 : 1) * (0.9 + 0.1 * Math.tanh((a - 0.9) / 0.1));
}

function quiet(a) {
  let s = 0;
  for (let i = 0; i < a.length; i += 8) s += a[i] * a[i];
  return Math.sqrt(s / (a.length / 8)) < 0.003;
}

const MIN_TARGET = 2; // 40 ms
const MAX_TARGET = 10; // 200 ms
const SHRINK_AFTER = 8; // bu kadar sn sorunsuz geçince tampon bir parça küçülür
const FADE_IN = 96; // ≈2 ms

// Oynatıcı: üye başına titreşim tamponu.
// Eskiden paketler geldiği sırayla çalınıyordu; ağda sırası karışan ya da kaybolan paket direkt
// çıtırtı/kesik demekti, tampon da hiç büyümüyordu. Şimdi:
//  - paketler sıra numarasına göre dizilir, geç kalan atılır,
//  - kaybolan paketin yerine bir öncekini sönümleyerek çalıyoruz (kulak boşluğu fark etmiyor),
//  - tampon derinliği ağa göre kendini ayarlıyor (geç paket geldikçe büyür, sakinleşince küçülür),
//  - başlarken ve biterken kısa geçiş var, tık sesi yok.
class Player extends AudioWorkletProcessor {
  constructor() {
    super();
    this.peers = new Map();
    this.gains = new Map();
    this.lastReport = 0;
    this.port.onmessage = (e) => {
      const { id, pcm, seq, leave, gain } = e.data;
      if (leave) {
        this.peers.delete(id);
        return;
      }
      if (gain !== undefined) {
        this.gains.set(id, gain);
        const p = this.peers.get(id);
        if (p) p.gain = gain;
        return;
      }
      if (pcm) this.push(id, seq, pcm);
    };
  }

  peer(id) {
    let p = this.peers.get(id);
    if (!p) {
      p = {
        buf: new Map(),
        next: -1,
        cur: null,
        off: 0,
        playing: false,
        target: 3,
        last: null,
        plc: 0,
        tailed: false,
        fade: 0,
        gain: this.gains.get(id) ?? 1,
        stoppedAt: -1,
        calmSince: currentTime,
        late: 0,
        lost: 0,
      };
      this.peers.set(id, p);
    }
    return p;
  }

  push(id, seq, pcm) {
    const p = this.peer(id);
    if (typeof seq !== "number") seq = p.next < 0 ? 0 : (p.next + p.buf.size) & 0xffff;
    if (p.next >= 0 && p.playing && before(seq, p.next)) {
      // Çalma sırası geçmiş: geç geldi. Tampon az geliyor demek, biraz büyüt.
      p.late++;
      this.grow(p);
      return;
    }
    // Az önce boşaldıysak ve beklenen paket hemen şimdi geldiyse bu konuşma sonu değil, gecikmeydi.
    if (!p.playing && p.stoppedAt >= 0 && seq === p.next && currentTime - p.stoppedAt < 0.12) this.grow(p);
    if (!p.playing && (p.next < 0 || p.buf.size === 0 || before(seq, p.next))) p.next = seq;
    p.buf.set(seq, pcm);
    // Tampon çok şiştiyse (ör. pencere arka plandaydı) gecikme birikmesin: en eskileri at.
    while (p.buf.size > p.target + 8) this.dropOldest(p);
  }

  grow(p) {
    if (p.target < MAX_TARGET) p.target++;
    p.calmSince = currentTime;
  }

  oldest(p) {
    let best = -1;
    let bestD = 1e9;
    for (const k of p.buf.keys()) {
      const d = ahead(k, p.next);
      if (d < bestD) {
        bestD = d;
        best = k;
      }
    }
    return best;
  }

  dropOldest(p) {
    const k = this.oldest(p);
    if (k < 0) return;
    p.buf.delete(k);
    p.next = (k + 1) & 0xffff;
  }

  /** Sıradaki 20 ms: gerçek paket, kayıp gizleme, bitiş geçişi ya da (tamamen boşsa) null. */
  pull(p) {
    const got = p.buf.get(p.next);
    if (got) {
      p.buf.delete(p.next);
      p.next = (p.next + 1) & 0xffff;
      p.plc = 0;
      p.tailed = false;
      p.last = got;
      // Saat kayması: tampon hedefin epey üstündeyse sessiz bir parçayı atla (duyulmaz).
      if (p.buf.size > p.target + 3 && quiet(got)) return this.pull(p) ?? got;
      return got;
    }
    if (p.buf.size > 0) {
      if (p.plc < 3 && p.last) {
        // Paket kayıp: öncekini sönümleyerek tekrar çal.
        p.plc++;
        p.lost++;
        p.next = (p.next + 1) & 0xffff;
        const k = Math.pow(0.55, p.plc);
        const out = new Float32Array(FRAME);
        for (let i = 0; i < FRAME; i++) out[i] = p.last[i] * k;
        return out;
      }
      // Uzun boşluk: elimizdeki en eski pakete atla.
      p.next = this.oldest(p);
      p.plc = 0;
      return this.pull(p);
    }
    if (p.last && !p.tailed) {
      // Konuşma bitti ya da tampon boşaldı: son parçayı yumuşakça söndür ki "tık" olmasın.
      p.tailed = true;
      const out = new Float32Array(FRAME);
      for (let i = 0; i < FRAME; i++) out[i] = p.last[i] * 0.5 * (1 - i / FRAME);
      return out;
    }
    return null;
  }

  process(_inputs, outputs) {
    const out = outputs[0][0];
    out.fill(0);
    for (const p of this.peers.values()) {
      if (!p.playing) {
        if (p.buf.size < p.target) continue;
        p.playing = true;
        p.cur = null;
        p.off = 0;
        p.fade = 0;
        p.stoppedAt = -1;
      }
      for (let i = 0; i < out.length; i++) {
        if (!p.cur || p.off >= p.cur.length) {
          p.cur = this.pull(p);
          p.off = 0;
          if (!p.cur) {
            p.playing = false;
            p.stoppedAt = currentTime;
            break;
          }
        }
        let s = p.cur[p.off++] * p.gain;
        if (p.fade < FADE_IN) s *= p.fade++ / FADE_IN;
        out[i] += s;
      }
      // Uzun süre sorunsuzsa gecikmeyi geri al.
      if (currentTime - p.calmSince > SHRINK_AFTER && p.target > MIN_TARGET) {
        p.target--;
        p.calmSince = currentTime;
      }
    }
    for (let i = 0; i < out.length; i++) out[i] = limit(out[i]);
    for (let c = 1; c < outputs[0].length; c++) outputs[0][c].set(out);
    if (currentTime - this.lastReport > 2) {
      this.lastReport = currentTime;
      const st = {};
      for (const [id, p] of this.peers) st[id] = { tamponMs: p.target * 20, gecKalan: p.late, kayip: p.lost };
      this.port.postMessage({ stats: st });
    }
    return true;
  }
}

registerProcessor("otonom-capture", Capture);
registerProcessor("otonom-player", Player);
