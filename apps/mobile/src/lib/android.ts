// Android'in kendi pencerelerine (paylaş menüsü, dosya izni) köprü. MainActivity bunu
// `RustSyncAndroid` adıyla sayfaya bağlıyor (bkz. scripts/android-prepare.py). Tarayıcıda ya da eski
// bir APK'da yoksa sessizce geçiyoruz, düğmeler de hiç görünmüyor.

type Bridge = {
  share?: (text: string) => void;
  arkaPlan?: (on: boolean) => void;
  openFile?: (path: string, mime: string) => boolean;
  shareFile?: (path: string, mime: string) => boolean;
  guncellemeDenetle?: () => void;
  guncellemeIndir?: (surum: string) => void;
  guncellemeDurum?: () => string;
  guncellemeKur?: (surum: string) => string;
  guncellemeTarayici?: (surum: string) => void;
  ekranPaylas?: () => void;
  ekranBitir?: () => void;
  ekranDurum?: () => string;
  tamEkran?: (acik: boolean, yatay: boolean) => void;
  kontrolServisiAcik?: () => boolean;
  kontrolEkiKurulu?: () => boolean;
  kontrolEkiIndir?: () => void;
  kontrolAyarlari?: () => void;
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

// Uygulama içi güncelleme (Guncelleyici.kt). Eski APK'da köprü yok, o zaman hiç görünmüyor.
export type UpdateState = {
  durum: "bos" | "denetleniyor" | "denetlendi" | "iniyor" | "indi" | "hata";
  yeni: string;
  alinan: number;
  toplam: number;
  hata: string;
};

export const canUpdate = () => typeof bridge()?.guncellemeDurum === "function";

export function updateCheck() {
  try {
    bridge()?.guncellemeDenetle?.();
  } catch {
    /* eski APK */
  }
}

export function updateDownload(version: string) {
  try {
    bridge()?.guncellemeIndir?.(version);
  } catch {
    /* eski APK */
  }
}

export function updateState(): UpdateState | null {
  try {
    const s = bridge()?.guncellemeDurum?.();
    return s ? (JSON.parse(s) as UpdateState) : null;
  } catch {
    return null;
  }
}

/** "izin": Android önce bilinmeyen kaynak iznini sordu. "acildi": kurulum ekranı açıldı. */
export function updateInstall(version: string): string {
  try {
    return bridge()?.guncellemeKur?.(version) ?? "hata";
  } catch {
    return "hata";
  }
}

/** Yeni sürümün APK'sını tarayıcıda açar (Chrome indirir, bildirimden kurulur). Eski APK'da yok. */
export const canUpdateInBrowser = () => typeof bridge()?.guncellemeTarayici === "function";
export function updateInBrowser(version: string) {
  try {
    bridge()?.guncellemeTarayici?.(version);
  } catch {
    /* eski APK */
  }
}

/** a, b'den yeni mi (0.9.45 gibi üç parçalı sürümler). */
export function newer(a: string, b: string): boolean {
  const x = a.split(".").map(Number);
  const y = b.split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
}

// Telefonun kendi ekranını paylaşması (EkranServisi.kt). Eski APK'da köprü yok, düğme de görünmüyor.
export type ScreenState = "yok" | "izin" | "acik" | "hata";
export const canShareScreen = () => typeof bridge()?.ekranPaylas === "function";

export function screenShareStart() {
  try {
    bridge()?.ekranPaylas?.();
  } catch {
    /* eski APK */
  }
}

export function screenShareStop() {
  try {
    bridge()?.ekranBitir?.();
  } catch {
    /* eski APK */
  }
}

export function screenShareState(): ScreenState {
  try {
    return (bridge()?.ekranDurum?.() as ScreenState) ?? "yok";
  } catch {
    return "yok";
  }
}

/** Görüntü sahnesinde tam ekran: Android'in çubukları gizlenir, istenirse telefon yana döner. */
export function setFullscreen(on: boolean, landscape: boolean) {
  try {
    bridge()?.tamEkran?.(on, on && landscape);
  } catch {
    /* eski APK: sadece sayfa içi tam ekran */
  }
}

/** Bu APK uzaktan kontrolü biliyor mu (0.9.51+). */
export const canPhoneControl = () => typeof bridge()?.kontrolServisiAcik === "function";

/** Android'in Erişilebilirlik ayarlarında "RustSync uzaktan kontrol" açık mı. */
export function phoneControlServiceOn(): boolean {
  try {
    return !!bridge()?.kontrolServisiAcik?.();
  } catch {
    return false;
  }
}

/** 0.9.99'dan beri uzaktan kontrol ayrı bir ekte (RustSync Kontrol). Eski APK'da hep içerideydi. */
export function phoneControlAddonInstalled(): boolean {
  try {
    const f = bridge()?.kontrolEkiKurulu;
    return f ? !!f() : true;
  } catch {
    return true;
  }
}

/** Eki tarayıcıda indirir (son sürümün RustSync-Kontrol.apk'sı). */
export function downloadControlAddon() {
  try {
    bridge()?.kontrolEkiIndir?.();
  } catch {
    /* eski APK */
  }
}

/** Erişilebilirlik ayarlarını açar; servisi kullanıcı kendisi açıyor. */
export function openAccessibilitySettings() {
  try {
    bridge()?.kontrolAyarlari?.();
  } catch {
    /* eski APK */
  }
}
