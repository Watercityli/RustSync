import { t } from "./i18n.svelte";

// Hangi işletim sistemindeyiz? 0.9.8'den beri Linux ve macOS da var; "Windows" yazan yazılar her yerde doğru olmasın diye.
const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
export const OS: "windows" | "mac" | "linux" = /Windows/i.test(ua) ? "windows" : /Mac OS X|Macintosh/i.test(ua) ? "mac" : "linux";

/** "Dosya Gezgini'nde aç" ve benzerleri, sisteme göre. */
export const osText = {
  openIn: () => (OS === "windows" ? t("Dosya Gezgini'nde aç") : OS === "mac" ? t("Finder'da aç") : t("Dosya yöneticisinde aç")),
  showIn: () => (OS === "windows" ? t("Dosya Gezgini'nde göster") : OS === "mac" ? t("Finder'da göster") : t("Dosya yöneticisinde göster")),
  autostart: () => (OS === "windows" ? t("Windows açılınca başlat") : OS === "mac" ? t("Mac açılınca başlat") : t("Bilgisayar açılınca başlat")),
  camDenied: () =>
    OS === "windows"
      ? t("Kameraya erişilemedi. Windows ayarlarında kamera iznini kontrol et.")
      : OS === "mac"
        ? t("Kameraya erişilemedi. Sistem Ayarları → Gizlilik ve Güvenlik → Kamera'da RustSync'e izin ver.")
        : t("Kameraya erişilemedi. Başka bir uygulama kullanıyor olabilir ya da izin verilmemiş."),
  micDenied: () =>
    OS === "windows"
      ? t("Mikrofon izni verilmedi. Windows Ayarlar → Gizlilik ve güvenlik → Mikrofon'da masaüstü uygulamalarına izin ver.")
      : OS === "mac"
        ? t("Mikrofon izni verilmedi. Sistem Ayarları → Gizlilik ve Güvenlik → Mikrofon'da RustSync'e izin ver.")
        : t("Mikrofon izni verilmedi. Sistemin ses ayarlarında mikrofonun açık olduğunu kontrol et."),
};
