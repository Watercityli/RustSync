// Android'in kendi pencerelerine (paylaş menüsü, dosya izni) köprü. MainActivity bunu
// `RustSyncAndroid` adıyla sayfaya bağlıyor (bkz. scripts/android-prepare.py). Tarayıcıda ya da eski
// bir APK'da yoksa sessizce geçiyoruz, düğmeler de hiç görünmüyor.

type Bridge = {
  share?: (text: string) => void;
  arkaPlan?: (on: boolean) => void;
  openFile?: (path: string, mime: string) => boolean;
  shareFile?: (path: string, mime: string) => boolean;
};

const bridge = (): Bridge | undefined => (window as unknown as { RustSyncAndroid?: Bridge }).RustSyncAndroid;

export const canShare = () => typeof bridge()?.share === "function";

/** Android'in "Paylaş" menüsünü açar (WhatsApp, Telegram, SMS...). */
export function androidShare(text: string) {
  try {
    bridge()?.share?.(text);
  } catch {
    /* köprü yoksa bir şey yapma */
  }
}

/** Arka plan senkronu servisini açar/kapatır (Android bildirim çubuğunda küçük bir bildirim). */
export function androidBackground(on: boolean) {
  try {
    bridge()?.arkaPlan?.(on);
  } catch {
    /* eski APK */
  }
}

export const canOpenFiles = () => typeof bridge()?.openFile === "function";

/** Dosyayı telefondaki başka bir uygulamayla açar (galeri, PDF okuyucu...). Açamazsa false. */
export function openWith(path: string, mime: string): boolean {
  try {
    return bridge()?.openFile?.(path, mime) ?? false;
  } catch {
    return false;
  }
}

/** Dosyayı Android'in Paylaş menüsüyle gönderir. */
export function shareFile(path: string, mime: string): boolean {
  try {
    return bridge()?.shareFile?.(path, mime) ?? false;
  } catch {
    return false;
  }
}
