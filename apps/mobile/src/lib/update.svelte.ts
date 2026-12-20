// Telefonun kendini güncellemesi: açılışta ve 6 saatte bir GitHub'daki son sürüme bakıyoruz. Yeni varsa
// üstteki sürüm hapı "v0.9.45 → v0.9.46" olur, basınca indirip Android'in kurulum ekranını açıyoruz.
// Asıl iş Kotlin tarafında (Guncelleyici.kt); burada sadece durumu okuyup ekranı güncelliyoruz.
import { canUpdate, newer, updateCheck, updateDownload, updateInBrowser, updateInstall, updateState, type UpdateState } from "./android";

class Updater {
  current = $state("");
  latest = $state("");
  st = $state<UpdateState | null>(null);
  open = $state(false);
  /** Kurulum ekranı açılamadığında ya da izin istendiğinde gösterilen not. */
  note = $state("");
  private timer: ReturnType<typeof setInterval> | undefined;

  start(current: string) {
    this.current = current;
    if (!canUpdate()) return;
    this.check();
    setInterval(() => this.check(), 6 * 3600 * 1000);
  }

  check() {
    if (this.st?.durum === "iniyor") return;
    updateCheck();
    this.poll();
  }

  download() {
    if (!this.latest) return;
    this.note = "";
    updateDownload(this.latest);
    this.poll();
  }

  /** "izin", "acildi", "tarayici" (kurulum ekranı açılmadı, Chrome'da açıldı) ya da "hata:sebep". */
  install() {
    this.note = updateInstall(this.latest);
  }

  inBrowser() {
    updateInBrowser(this.latest);
    this.note = "tarayici";
  }

  // Kotlin tarafı iş bitene kadar durumu güncelliyor; biz de o sırada sık sık okuyoruz.
  private poll() {
    clearInterval(this.timer);
    this.timer = setInterval(() => {
      const s = updateState();
      if (!s) return;
      this.st = s;
      if (s.durum === "denetlendi" && s.yeni && newer(s.yeni, this.current)) this.latest = s.yeni;
      if (s.durum !== "denetleniyor" && s.durum !== "iniyor") clearInterval(this.timer);
    }, 300);
  }
}

export const upd = new Updater();
