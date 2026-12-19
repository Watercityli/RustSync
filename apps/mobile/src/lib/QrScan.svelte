<script lang="ts">
  // Davet QR'ını kamerayla okur. Önce telefonun kendi okuyucusu (BarcodeDetector), yoksa jsQR.
  // Okunan yazı RS ile başlayan davet koduysa geri verir; değilse uyarır ve okumaya devam eder.
  import { onMount } from "svelte";
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { isLegacy, norm } from "./code";

  let { ondone, onclose }: { ondone: (code: string) => void; onclose: () => void } = $props();
  let video: HTMLVideoElement | undefined = $state();
  let err = $state("");
  let warned = $state("");

  /** Okunan yazıyı CodeBoxes'ın verdiği biçime çevirir (RSxxx-xxxxx-…). Davet değilse boş. */
  function asCode(raw: string): string {
    const s = raw.trim().replace(/\s+/g, "");
    if (isLegacy(s)) return s;
    const n = norm(s);
    if (n.length !== 25 || !n.startsWith("RS")) return "";
    return n.match(/.{5}/g)!.join("-");
  }

  onMount(() => {
    let stream: MediaStream | null = null;
    let timer: ReturnType<typeof setInterval> | undefined;
    let busy = false;
    let stopped = false;
    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d", { willReadFrequently: true });

    (async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" }, audio: false });
      } catch {
        err = t("Kamera açılamadı. Kodu kutulara yazabilirsin.");
        return;
      }
      if (stopped || !video) return stream.getTracks().forEach((tr) => tr.stop());
      video.srcObject = stream;
      await video.play().catch(() => {});
      type Detector = { detect: (v: HTMLVideoElement) => Promise<{ rawValue: string }[]> };
      const BD = (window as unknown as { BarcodeDetector?: new (o: { formats: string[] }) => Detector }).BarcodeDetector;
      let detector: Detector | null = null;
      try {
        detector = BD ? new BD({ formats: ["qr_code"] }) : null;
      } catch {
        detector = null;
      }
      const jsqr = detector ? null : (await import("jsqr")).default;
      timer = setInterval(async () => {
        if (busy || !video || video.readyState < 2) return;
        busy = true;
        try {
          let text = "";
          if (detector) {
            text = (await detector.detect(video))[0]?.rawValue ?? "";
          } else if (jsqr && ctx) {
            // Büyük kareleri küçültüyoruz: hem hızlı hem QR zaten ekranın ortasında büyük.
            const w = Math.min(640, video.videoWidth);
            const h = Math.round((video.videoHeight / video.videoWidth) * w);
            canvas.width = w;
            canvas.height = h;
            ctx.drawImage(video, 0, 0, w, h);
            text = jsqr(ctx.getImageData(0, 0, w, h).data, w, h, { inversionAttempts: "dontInvert" })?.data ?? "";
          }
          if (text) {
            const code = asCode(text);
            if (code) {
              stopped = true;
              clearInterval(timer);
              ondone(code);
            } else warned = t("Bu QR bir RustSync davet kodu değil.");
          }
        } catch {
          /* bir kare okunamadı, sonrakini dene */
        } finally {
          busy = false;
        }
      }, 250);
    })();

    return () => {
      stopped = true;
      clearInterval(timer);
      stream?.getTracks().forEach((tr) => tr.stop());
    };
  });
</script>

<div class="scan" role="dialog" aria-modal="true" aria-label={t("QR okut")}>
  {#if err}
    <p class="msg">{err}</p>
  {:else}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video bind:this={video} playsinline muted></video>
    <div class="frame" aria-hidden="true"></div>
    <p class="msg">{warned || t("Kamerayı bilgisayardaki QR'a tut")}</p>
  {/if}
  <button class="close" onclick={onclose}>{t("Vazgeç")}</button>
</div>

<style>
  .scan { position: fixed; inset: 0; z-index: 60; background: #000; display: flex; flex-direction: column; align-items: center; justify-content: center; }
  video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .frame { position: relative; width: min(70vw, 300px); aspect-ratio: 1; border: 3px solid rgba(255, 255, 255, 0.9); border-radius: 18px; box-shadow: 0 0 0 100vmax rgba(0, 0, 0, 0.45); }
  .msg { position: relative; margin: 22px 24px 0; color: #fff; text-align: center; font-size: 15px; }
  .close { position: absolute; left: 16px; right: 16px; bottom: calc(20px + env(safe-area-inset-bottom)); height: 52px; font-size: 16px; }
</style>
