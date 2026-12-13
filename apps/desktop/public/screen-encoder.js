// Ekran paylaşımının kodlayıcısı ayrı bir iş parçacığında koşuyor. Kare okumak, kodlayıcıyı kurmak
// ve kodlamak arayüzü hiç beklemesin diye: yayını açarken yaşanan o kısa kasma buradan geliyordu.
// Ana iş parçacığı sadece hazır paketi Rust'a iletiyor.

/** Anahtar kare aralığı (ms): yeni izleyen en geç bu kadar bekler. */
const KEY_EVERY = 4000;

/** Kodlayıcı adayları: önce donanımla hızlanan H.264, olmazsa VP9/VP8. */
function codecs(h, fps) {
  const avcLevel = h > 720 || fps > 30 ? "2A" : "1F";
  return [`avc1.42E0${avcLevel}`, `avc1.4D40${avcLevel}`, "vp09.00.41.08", "vp8"];
}

/** Görüntü kalitesine göre bit hızı (bit/sn). */
function bitrate(h, fps) {
  const base = h > 720 ? 4_500_000 : 2_200_000;
  return Math.round(base * Math.max(0.5, Math.min(1.6, fps / 30)));
}

let res = 1080;
let fps = 30;
let encoder = null;
let reader = null;
let running = false;
let forceKey = true;
let lastKey = 0;
let encW = 0;
let encH = 0;
let codec = "";

/** Kaynak boyutunu seçilen yüksekliğe sığdırır (çift sayılar: kodlayıcılar ister). */
function fit(sw, sh) {
  const scale = Math.min(1, res / sh);
  const w = Math.max(2, Math.round((sw * scale) / 2) * 2);
  const h = Math.max(2, Math.round((sh * scale) / 2) * 2);
  return { w, h };
}

function sendChunk(chunk) {
  const b = new Uint8Array(9 + chunk.byteLength);
  b[0] = chunk.type === "key" ? 1 : 0;
  new DataView(b.buffer).setBigUint64(1, BigInt(Math.max(0, Math.round(chunk.timestamp))));
  chunk.copyTo(b.subarray(9));
  self.postMessage({ type: "chunk", data: b }, [b.buffer]);
}

async function configure(w, h) {
  // Önce ekran kartının kodlayıcısı (işlemciyi yormaz), yoksa yazılımla.
  for (const hw of ["prefer-hardware", "no-preference"]) {
    for (const c of codecs(h, fps)) {
      const cfg = {
        codec: c,
        width: w,
        height: h,
        bitrate: bitrate(h, fps),
        framerate: fps,
        latencyMode: "realtime",
        hardwareAcceleration: hw,
        ...(c.startsWith("avc1") ? { avc: { format: "annexb" } } : {}),
      };
      const ok = await VideoEncoder.isConfigSupported(cfg).catch(() => null);
      if (!ok || !ok.supported) continue;
      try {
        encoder && encoder.close();
      } catch {}
      encoder = new VideoEncoder({
        output: sendChunk,
        error: (e) => fail(e.message || String(e)),
      });
      encoder.configure(cfg);
      codec = c;
      encW = w;
      encH = h;
      forceKey = true;
      self.postMessage({ type: "configured", width: w, height: h, fps, codec });
      return;
    }
  }
  throw new Error("no-encoder");
}

function fail(message) {
  self.postMessage({ type: "error", message });
  stop();
}

function stop() {
  running = false;
  if (reader) reader.cancel().catch(() => {});
  reader = null;
  try {
    encoder && encoder.close();
  } catch {}
  encoder = null;
}

async function pump(readable, width, height) {
  reader = readable.getReader();
  running = true;
  try {
    const first = fit(width, height);
    await configure(first.w, first.h);
  } catch (e) {
    fail(e && e.message === "no-encoder" ? "no-encoder" : String(e));
    return;
  }
  const minGap = 1000 / fps - 2;
  let last = 0;
  while (running && reader) {
    const r = await reader.read().catch(() => null);
    if (!r || r.done) break;
    const frame = r.value;
    try {
      const now = performance.now();
      // Kaynak daha hızlıysa kare atla; kodlayıcı geride kaldıysa bekletme, at.
      if (!encoder || now - last < minGap || encoder.encodeQueueSize > 2) continue;
      last = now;
      const { w, h } = fit(frame.displayWidth, frame.displayHeight);
      if (w !== encW || h !== encH) await configure(w, h); // paylaşılan pencere boyut değiştirdi
      const key = forceKey || now - lastKey > KEY_EVERY;
      if (key) {
        forceKey = false;
        lastKey = now;
      }
      encoder.encode(frame, { keyFrame: key });
    } catch {
      // Tek karelik hata akışı durdurmasın.
    } finally {
      frame.close();
    }
  }
  if (running) self.postMessage({ type: "ended" });
  stop();
}

self.onmessage = (e) => {
  const m = e.data;
  if (m.type === "start") {
    if (typeof VideoEncoder === "undefined") {
      self.postMessage({ type: "unsupported" });
      return;
    }
    res = m.res;
    fps = m.fps;
    pump(m.readable, m.width, m.height);
  } else if (m.type === "key") {
    forceKey = true;
  } else if (m.type === "stop") {
    stop();
  }
};
