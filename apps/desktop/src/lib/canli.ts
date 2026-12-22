// "Canlı" pencere: Windows ve Linux'ta ana pencere artık yerel (Slint). Sohbet, ses, ayarlar,
// klasörün ayrıntılı sekmeleri gibi ekranlar bu WebView penceresinde açılıyor; pencere yerelin tam
// yerine konuyor, yerel gizleniyor, yani kullanıcı ikinci bir pencere görmüyor.
// Rust tarafı pencereyi kurarken window.__CANLI__'ye hangi ekranla açılacağını yazıyor;
// pencere zaten açıksa "canli-git" olayıyla yeni rotayı yolluyor.
import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    __CANLI__?: string;
  }
}

/** Bu pencere canlı pencere mi (güncelleme denetimi yok, yerel pencere yapıyor). */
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

/** İlk ekran çizildi: Rust pencereyi şimdi gösterip yereli gizlesin (boş beyaz pencere görünmesin). */
export function canliHazir() {
  invoke("canli_hazir").catch(() => {});
}

/** Pencere öne geldikten sonra ilk karesini çizdi: yerel şimdi gizlenebilir. */
export function canliBoyandi(n: number) {
  invoke("canli_boyandi", { n }).catch(() => {});
}

/** Yerelde de olan bir ekrana (klasörün Genel sekmesi) geçildi: yereli bu pencerenin yerinde aç, bunu kapat. */
export function yerliyeDon(klasor: string | null, uyeler?: boolean) {
  invoke("native_don", { klasor, uyeler }).catch(() => {});
}

/** Yereldeki üye paneli açık mıydı (canlı pencere aynı hâlde açılsın). Bilinmiyorsa null. */
export async function yerelUyeler(): Promise<boolean | null> {
  if (!canli) return null;
  try {
    const v = await invoke<boolean | null>("native_uyeler");
    return typeof v === "boolean" ? v : null;
  } catch {
    return null;
  }
}

/** Yerel pencere öndeyken (bu pencere gizli) yerelde kısa bir bildirim göster. */
export function yereldeBildir(yazi: string, anahtar?: string) {
  invoke("native_bildir", { yazi, anahtar }).catch(() => {});
}

/** Mikrofon ve kulaklık hâli; yereldeki ses düğmeleri bunu gösteriyor. */
export function sesDurumunuYereleBildir(muted: boolean, deafened: boolean) {
  invoke("native_ses_durum", { muted, deafened }).catch(() => {});
}
