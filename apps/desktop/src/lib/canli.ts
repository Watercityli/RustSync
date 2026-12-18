// "Canlı" pencere: Windows ve Linux'ta ana pencere artık yerel (Slint). Sohbet, ses, ayarlar,
// klasörün ayrıntılı sekmeleri gibi ekranlar bu ayrı WebView penceresinde açılıyor.
// Rust tarafı pencereyi kurarken window.__CANLI__'ye hangi ekranla açılacağını yazıyor;
// pencere zaten açıksa "canli-git" olayıyla yeni rotayı yolluyor.
import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    __CANLI__?: string;
  }
}

/** Bu pencere canlı pencere mi (kenar çubuğu yok, güncelleme denetimi yok). */
export const canli = typeof window !== "undefined" && typeof window.__CANLI__ === "string";

/** İlk açılış rotası. */
export const ilkRota = canli ? (window.__CANLI__ as string) : "";

/** Yerel pencereye "durumu baştan oku" der (klasör/ayar/ekip değişince). Canlı değilse bir şey yapmaz. */
export function yerliYenile() {
  if (!canli) return;
  invoke("native_yenile").catch(() => {});
}

/** Yerel pencerenin dilini de değiştirir. Canlı değilse (macOS ya da eski kabuk) sessizce geçer. */
export function yerliDil(dil: string) {
  invoke("native_dil", { dil }).catch(() => {});
}

/** Yerel taraftaki hata kayıtları (pencere açılamadı, tepsi vb.). */
export async function yerliHatalar(): Promise<{ at: number; source: string; message: string }[]> {
  try {
    const v = await invoke<unknown>("native_hatalar_al");
    return Array.isArray(v) ? (v as { at: number; source: string; message: string }[]) : [];
  } catch {
    return [];
  }
}
