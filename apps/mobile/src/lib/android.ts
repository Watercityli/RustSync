// Android'in kendi pencerelerine (paylaş menüsü, dosya izni) köprü. MainActivity bunu
// `RustSyncAndroid` adıyla sayfaya bağlıyor (bkz. scripts/android-prepare.py). Tarayıcıda ya da eski
// bir APK'da yoksa sessizce geçiyoruz, düğmeler de hiç görünmüyor.

type Bridge = {
  share?: (text: string) => void;
  hasAllFiles?: () => boolean;
  askAllFiles?: () => void;
  openFile?: (path: string, mime: string) => boolean;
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
