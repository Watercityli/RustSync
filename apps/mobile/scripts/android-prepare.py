"""CI'da `tauri android init` sonrası Android projesini telefona göre ayarlar.

1) İzinler (aşağıda).
2) Ekran: Tauri'nin şablonu uygulamayı sistem çubuklarının altına kadar çiziyor (edge-to-edge); WebView bu
   boşlukları her telefonda bildirmediği için üst çubuk saatin altında, alt sekmeler gezinme çubuğunun altında
   kalabiliyordu. Kök görünüm sistem çubukları, çentik ve klavye kadar içeri alınır; çubuk simgeleri koyu
   temaya göre açık renk olur. Klavye açılınca sayfa kısalır, mesaj kutusu klavyenin altında kalmaz.

Mikrofon (ses kanalı), kamera (0.9.42'den beri telefonda kamera açılıyor; izin ilk açışta sorulur), ağ
durumu (bağlantı değişince yeniden bağlanmak için) ve yerel ağda bilgisayarı bulmak için çok noktaya yayın izni.

3) 0.9.43: arka planda senkron. Uygulama kapalıyken de süreç ayakta kalsın diye "veri senkronu" türünde bir ön
   plan servisi (SenkronServisi) var; bildirim çubuğunda küçük bir RustSync bildirimi durur (Android bunu şart
   koşuyor). Android 15+ bu türe günde 6 saat veriyor; süre dolunca servis kendini kapatıyor, uygulama açılınca
   yeniden başlıyor. Ayrıca ağ türünü (Wi-Fi / mobil veri) motora söyleyen küçük bir Ag nesnesi.
"""

import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "src-tauri/gen/android")
manifest = root / "app/src/main/AndroidManifest.xml"
text = manifest.read_text(encoding="utf-8")
perms = [
    "android.permission.INTERNET",
    "android.permission.RECORD_AUDIO",
    "android.permission.MODIFY_AUDIO_SETTINGS",
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.ACCESS_WIFI_STATE",
    "android.permission.CHANGE_WIFI_MULTICAST_STATE",
    "android.permission.WAKE_LOCK",
    "android.permission.CAMERA",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.POST_NOTIFICATIONS",
    # Uygulama içi güncelleme: indirilen APK için Android'in kurulum ekranını açabilmek.
    "android.permission.REQUEST_INSTALL_PACKAGES",
    # Telefonun kendi ekranını paylaşması (ekran yakalama ön plan servisi, Android 14+).
    "android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION",
]
add = "".join(f'    <uses-permission android:name="{p}" />\n' for p in perms if p not in text)
# Kamerası olmayan cihaza da kurulabilsin.
if "android.hardware.camera" not in text:
    add += '    <uses-feature android:name="android.hardware.camera" android:required="false" />\n'
text = re.sub(r"(<manifest[^>]*>\n)", lambda m: m.group(1) + add, text, count=1)
manifest.write_text(text, encoding="utf-8")
print("izinler eklendi:", add.count("uses-permission"))

# Klavye açılınca pencere kısalsın.
if "windowSoftInputMode" not in text:
    text = text.replace('android:name=".MainActivity"', 'android:windowSoftInputMode="adjustResize"\n            android:name=".MainActivity"', 1)
    manifest.write_text(text, encoding="utf-8")
    print("klavye ayarı eklendi")

# Telefondaki senkron klasörlerinin dosyaları başka uygulamalarla açılabilsin (galeri, PDF okuyucu, Word...).
# Android dosya yolu yerine geçici izinli bir content:// adresi ister; bunu FileProvider veriyor. Sadece
# uygulamanın kendi alanları paylaşılır.
xml = root / "app/src/main/res/xml"
xml.mkdir(parents=True, exist_ok=True)
(xml / "rustsync_dosyalar.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<paths>
  <external-files-path name="klasorler" path="RustSync/" />
  <external-files-path name="alinanlar" path="Alinanlar/" />
  <cache-path name="onbellek" path="dosyalar/" />
</paths>
""",
    encoding="utf-8",
)
text = manifest.read_text(encoding="utf-8")
# Dikkat: Tauri'nin şablonunda zaten bir FileProvider var (yetki ".fileprovider"). Eskiden "FileProvider
# var mı" diye bakıyorduk, o yüzden bizimki hiç eklenmiyordu ve ".dosyalar" adresi bulunamayıp
# güncelleme kurulumu "açılamadı" diyordu. Aynı sınıfı iki kere yazamadığımız için kendi boş alt
# sınıfımızı (DosyaSaglayici) kullanıyoruz, kontrolü de kendi yetkimize göre yapıyoruz.
if ".dosyalar" not in text:
    provider = """        <provider
            android:name=".DosyaSaglayici"
            android:authorities="${applicationId}.dosyalar"
            android:exported="false"
            android:grantUriPermissions="true">
            <meta-data
                android:name="android.support.FILE_PROVIDER_PATHS"
                android:resource="@xml/rustsync_dosyalar" />
        </provider>
"""
    text = text.replace("</application>", provider + "    </application>", 1)
    manifest.write_text(text, encoding="utf-8")
    print("dosya paylaşımı eklendi")

# Telefonu uzaktan kontrol: erişilebilirlik servisi dokunma hareketlerini uyguluyor. Kullanıcı Ayarlar >
# Erişilebilirlik'ten kendisi açmadıkça hiçbir şey yapamıyor; açık olsa bile sadece telefon ekranı paylaşılıp
# "uzaktan kontrole izin ver" açıkken ve izin verilen kişinin dokunuşlarını uyguluyor.
(xml / "rustsync_kontrol.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<accessibility-service xmlns:android="http://schemas.android.com/apk/res/android"
    android:description="@string/rustsync_kontrol_aciklama"
    android:accessibilityEventTypes="typeWindowStateChanged"
    android:accessibilityFeedbackType="feedbackGeneric"
    android:notificationTimeout="100"
    android:canPerformGestures="true"
    android:canRetrieveWindowContent="true" />
""",
    encoding="utf-8",
)
values = root / "app/src/main/res/values"
values.mkdir(parents=True, exist_ok=True)
(values / "rustsync_metinler.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<resources>
  <string name="rustsync_kontrol_aciklama">RustSync ekranını paylaşırken, senin izin verdiğin ekip üyesinin bu telefona dokunabilmesi ve yazı yazabilmesi için. Sadece paylaşım sırasında ve uygulamada uzaktan kontrole izin verdiysen çalışır; istediğin an kapatabilirsin.</string>
</resources>
""",
    encoding="utf-8",
)
text = manifest.read_text(encoding="utf-8")
if ".KontrolServisi" not in text:
    servis = """        <service
            android:name=".KontrolServisi"
            android:exported="false"
            android:label="RustSync uzaktan kontrol"
            android:permission="android.permission.BIND_ACCESSIBILITY_SERVICE">
            <intent-filter>
                <action android:name="android.accessibilityservice.AccessibilityService" />
            </intent-filter>
            <meta-data
                android:name="android.accessibilityservice"
                android:resource="@xml/rustsync_kontrol" />
        </service>
"""
    text = text.replace("</application>", servis + "    </application>", 1)
    manifest.write_text(text, encoding="utf-8")
    print("uzaktan kontrol servisi eklendi")

text = manifest.read_text(encoding="utf-8")
if ".EkranServisi" not in text:
    servis = """        <service
            android:name=".EkranServisi"
            android:exported="false"
            android:foregroundServiceType="mediaProjection" />
"""
    text = text.replace("</application>", servis + "    </application>", 1)
    manifest.write_text(text, encoding="utf-8")
    print("ekran paylaşımı servisi eklendi")

text = manifest.read_text(encoding="utf-8")
if ".SenkronServisi" not in text:
    servis = """        <service
            android:name=".SenkronServisi"
            android:exported="false"
            android:foregroundServiceType="dataSync" />
"""
    text = text.replace("</application>", servis + "    </application>", 1)
    manifest.write_text(text, encoding="utf-8")
    print("arka plan servisi eklendi")

activity = next(root.joinpath("app/src/main/java").rglob("MainActivity.kt"))
old = activity.read_text(encoding="utf-8")
pkg = re.search(r"^package\s+[\w.]+", old, re.M).group(0)

# Kendi FileProvider'ımız: içi boş, sadece Tauri'ninkiyle çakışmasın diye ayrı bir sınıf.
(activity.parent / "DosyaSaglayici.kt").write_text(
    pkg
    + """

import androidx.core.content.FileProvider

class DosyaSaglayici : FileProvider()
""",
    encoding="utf-8",
)

(activity.parent / "KontrolServisi.kt").write_text(
    pkg
    + """

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.content.ComponentName
import android.content.Context
import android.graphics.Path
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import org.json.JSONArray

fun gercekOlcu(ctx: Context): android.util.DisplayMetrics {
  val m = android.util.DisplayMetrics()
  try {
    val d = ctx.getSystemService(android.hardware.display.DisplayManager::class.java).getDisplay(android.view.Display.DEFAULT_DISPLAY)
    @Suppress("DEPRECATION")
    d.getRealMetrics(m)
  } catch (_: Exception) {
    m.setTo(ctx.resources.displayMetrics)
  }
  return m
}

// Telefonu uzaktan kontrol. Kontrol eden kişinin fare/dokunma olayları Rust'tan geliyor (çekirdek izni
// zaten denetledi), biz de Android'in erişilebilirlik hareketleriyle ekrana uyguluyoruz. Koordinatlar
// 0..1 arası, paylaşılan görüntüye göre; telefonun gerçek ekran boyutuyla çarpıyoruz.
class KontrolServisi : AccessibilityService() {
  @Volatile private var calis = false
  private var is_: Thread? = null

  // Basılı tutulan parmak: bırakınca tek hareket olarak gönderiyoruz (dokunma, uzun basma ya da kaydırma).
  private var basili = false
  private var yol: Path? = null
  private var basla = 0L
  private var sonX = 0f
  private var sonY = 0f
  private var ilkX = 0f
  private var ilkY = 0f

  companion object {
    fun acik(ctx: Context): Boolean {
      val acik = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
      val ben = ComponentName(ctx, KontrolServisi::class.java).flattenToString()
      return acik.split(':').any { it.equals(ben, ignoreCase = true) }
    }
  }

  override fun onServiceConnected() {
    calis = true
    is_ = Thread {
      while (calis) {
        val json = try { Ekran.girdiBekle() } catch (_: Throwable) { null } ?: continue
        try {
          uygula(JSONArray(json))
        } catch (_: Exception) {}
      }
    }.also { it.start() }
  }

  override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
  override fun onInterrupt() {}

  override fun onDestroy() {
    calis = false
    super.onDestroy()
  }

  // Gerçek ekran boyutu (gezinme çubuğu dahil). Paylaşılan görüntü de bununla kuruluyor (EkranServisi),
  // ikisi aynı olmazsa dokunuşlar biraz kayıyordu.
  private fun ekran(): Pair<Float, Float> {
    val m = gercekOlcu(this)
    return Pair(m.widthPixels.toFloat(), m.heightPixels.toFloat())
  }

  private fun uygula(a: JSONArray) {
    val (w, h) = ekran()
    for (i in 0 until a.length()) {
      val e = a.getJSONObject(i)
      when (e.optString("t")) {
        "move" -> {
          sonX = (e.optDouble("x", 0.0).toFloat() * w).coerceIn(0f, w - 1)
          sonY = (e.optDouble("y", 0.0).toFloat() * h).coerceIn(0f, h - 1)
          if (basili) yol?.lineTo(sonX, sonY)
        }
        "btn" -> {
          val b = e.optInt("b")
          val down = e.optBoolean("down")
          if (b == 0) {
            if (down) {
              basili = true
              basla = System.currentTimeMillis()
              ilkX = sonX
              ilkY = sonY
              yol = Path().apply { moveTo(sonX, sonY) }
            } else if (basili) {
              basili = false
              val p = yol ?: continue
              yol = null
              // Neredeyse kıpırdamadıysa yerinde dokunma (uzun tuttuysa uzun basma).
              val sure = (System.currentTimeMillis() - basla).coerceIn(40L, 3000L)
              if (Math.hypot((sonX - ilkX).toDouble(), (sonY - ilkY).toDouble()) < 12) {
                p.reset()
                p.moveTo(ilkX, ilkY)
              }
              hareket(p, sure)
            }
          } else if (down && b == 1) {
            // Sağ tık: geri
            performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
          }
        }
        "wheel" -> {
          // Tekerlek: parmakla kaydırma. 120 = bir çentik, yaklaşık ekranın sekizde biri.
          val dy = e.optInt("dy")
          val dx = e.optInt("dx")
          val p = Path().apply {
            moveTo(sonX, sonY)
            lineTo((sonX - dx / 120f * w / 8f).coerceIn(0f, w - 1), (sonY - dy / 120f * h / 8f).coerceIn(0f, h - 1))
          }
          hareket(p, 120)
        }
        "key" -> if (e.optBoolean("down")) tus(e.optString("code"))
        "text" -> yaz(e.optString("s"))
      }
    }
  }

  private fun hareket(p: Path, sure: Long) {
    try {
      val g = GestureDescription.Builder().addStroke(GestureDescription.StrokeDescription(p, 0, sure)).build()
      dispatchGesture(g, null, null)
    } catch (_: Exception) {}
  }

  private fun tus(code: String) {
    when (code) {
      "Escape", "BrowserBack" -> performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
      "Home", "MetaLeft", "MetaRight" -> performGlobalAction(AccessibilityService.GLOBAL_ACTION_HOME)
      "Backspace" -> {
        val n = odak() ?: return
        val t = n.text?.toString() ?: return
        if (t.isNotEmpty()) metin(n, t.dropLast(1))
      }
      "Enter", "NumpadEnter" -> {
        val n = odak() ?: return
        if (Build.VERSION.SDK_INT >= 30) n.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
        else metin(n, (n.text?.toString() ?: "") + "\\n")
      }
    }
  }

  private fun yaz(s: String) {
    if (s.isEmpty()) return
    val n = odak() ?: return
    // İpucu yazısı (hint) gerçek metin değil; boşsa üstüne yazmasın.
    val eski = if (n.isShowingHintText) "" else (n.text?.toString() ?: "")
    metin(n, eski + s)
  }

  private fun odak(): AccessibilityNodeInfo? = try { rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) } catch (_: Exception) { null }

  private fun metin(n: AccessibilityNodeInfo, t: String) {
    val b = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, t) }
    n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, b)
  }
}
""",
    encoding="utf-8",
)
activity.write_text(
    pkg
    + """

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.media.projection.MediaProjectionManager
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import android.content.pm.ActivityInfo
import java.io.File
import androidx.core.view.WindowInsetsCompat

private const val EKRAN_IZNI = 43

class MainActivity : TauriActivity() {
  // Sayfaya Android'in kendi pencerelerini açan küçük bir köprü (src/lib/android.ts). Sadece zararsız
  // işler: paylaş menüsü, dosyayı başka uygulamayla açma. Sayfa kendi içeriğimiz; dışarıdan site yüklenmiyor.
  // Dosya sadece uygulamanın kendi alanındaysa açılır (FileProvider başka yeri zaten vermez).
  inner class Bridge {
    private fun uri(path: String) = FileProvider.getUriForFile(this@MainActivity, "$packageName.dosyalar", File(path))

    @JavascriptInterface
    fun openFile(path: String, mime: String): Boolean {
      return try {
        val u = uri(path)
        runOnUiThread {
          val view = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(u, mime.ifEmpty { "*/*" })
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
          }
          try {
            startActivity(Intent.createChooser(view, null))
          } catch (_: ActivityNotFoundException) {
          }
        }
        true
      } catch (_: Exception) {
        false
      }
    }

    @JavascriptInterface
    fun shareFile(path: String, mime: String): Boolean {
      return try {
        val u = uri(path)
        runOnUiThread {
          val send = Intent(Intent.ACTION_SEND).apply {
            type = mime.ifEmpty { "*/*" }
            putExtra(Intent.EXTRA_STREAM, u)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
          }
          startActivity(Intent.createChooser(send, null))
        }
        true
      } catch (_: Exception) {
        false
      }
    }

    // Arka planda senkron (Telefon ayarları). Açıksa ve telefonda senkron klasör varsa servis çalışır.
    @JavascriptInterface
    fun arkaPlan(acik: Boolean) {
      getSharedPreferences("rustsync", MODE_PRIVATE).edit().putBoolean("arka_plan", acik).apply()
      runOnUiThread { if (acik) servisiAc(true) else stopService(Intent(this@MainActivity, SenkronServisi::class.java)) }
    }

    // Uygulama içi güncelleme (bkz. Guncelleyici.kt). Hepsi hemen döner, iş arkada sürer; durum ayrı okunur.
    // Telefonun kendi ekranını paylaşması (bkz. EkranServisi.kt). Android önce kendi izin penceresini açıyor.
    @JavascriptInterface
    fun ekranPaylas() {
      runOnUiThread {
        Ekran.durum = "izin"
        try {
          val mpm = getSystemService(MediaProjectionManager::class.java)
          @Suppress("DEPRECATION")
          startActivityForResult(mpm.createScreenCaptureIntent(), EKRAN_IZNI)
        } catch (_: Exception) {
          Ekran.durum = "hata"
        }
      }
    }

    @JavascriptInterface
    fun ekranBitir() {
      runOnUiThread {
        try {
          startService(Intent(this@MainActivity, EkranServisi::class.java).setAction("dur"))
        } catch (_: Exception) {
        }
      }
    }

    @JavascriptInterface
    fun ekranDurum(): String = Ekran.durum

    // Görüntü sahnesinde tam ekran: sistem çubukları gizlenir (kenardan kaydırınca bir an görünür),
    // yatay bir ekranı izlerken telefon yana döner. Kapanınca her şey eskisine döner.
    @JavascriptInterface
    fun tamEkran(acik: Boolean, yatay: Boolean) {
      runOnUiThread {
        val c = WindowCompat.getInsetsController(window, window.decorView)
        if (acik) {
          c.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
          c.hide(WindowInsetsCompat.Type.systemBars())
        } else {
          c.show(WindowInsetsCompat.Type.systemBars())
        }
        requestedOrientation = if (acik && yatay) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
      }
    }

    @JavascriptInterface
    fun guncellemeDenetle() = Guncelleyici.denetle()

    @JavascriptInterface
    fun guncellemeIndir(surum: String) = Guncelleyici.indir(this@MainActivity, surum)

    @JavascriptInterface
    fun guncellemeDurum(): String = Guncelleyici.durum()

    @JavascriptInterface
    fun guncellemeKur(surum: String): String {
      var sonuc = "hata"
      val bitti = java.util.concurrent.CountDownLatch(1)
      runOnUiThread {
        sonuc = try { Guncelleyici.kur(this@MainActivity, surum) } catch (e: Exception) { "hata:" + e.javaClass.simpleName }
        bitti.countDown()
      }
      // Cevap gelmeden dönersek ekran "açılamadı" yazmasın: büyük ihtimalle açılıyordur.
      if (!bitti.await(5, java.util.concurrent.TimeUnit.SECONDS)) return "acildi"
      return sonuc
    }

    // Kurulum ekranı hiç açılmıyorsa (bazı Samsung'lar) APK'yı Chrome'da indir.
    @JavascriptInterface
    fun guncellemeTarayici(surum: String) {
      runOnUiThread { Guncelleyici.tarayicida(this@MainActivity, surum) }
    }

    // Uzaktan kontrol için erişilebilirlik servisi açık mı? Kullanıcı Ayarlar'dan kendisi açıyor;
    // biz sadece bakıyoruz ve o sayfayı açıyoruz.
    @JavascriptInterface
    fun kontrolServisiAcik(): Boolean = KontrolServisi.acik(this@MainActivity)

    @JavascriptInterface
    fun kontrolAyarlari() {
      runOnUiThread {
        try {
          startActivity(Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: Exception) {}
      }
    }

    @JavascriptInterface
    fun share(text: String) {
      runOnUiThread {
        val send = Intent(Intent.ACTION_SEND).apply {
          type = "text/plain"
          putExtra(Intent.EXTRA_TEXT, text)
        }
        startActivity(Intent.createChooser(send, null))
      }
    }
  }

  // Servisi başlatır. Ekran öndeyken çağrılıyor (Android arka plandan başlatmaya izin vermiyor).
  // Bildirim izni (Android 13+) bir kez soruluyor; verilmezse servis yine çalışır, sadece bildirim gizli kalır.
  private fun servisiAc(izinSor: Boolean) {
    val prefs = getSharedPreferences("rustsync", MODE_PRIVATE)
    if (izinSor && Build.VERSION.SDK_INT >= 33 && !prefs.getBoolean("bildirim_soruldu", false) &&
      ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) {
      prefs.edit().putBoolean("bildirim_soruldu", true).apply()
      requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 7)
    }
    try {
      ContextCompat.startForegroundService(this, Intent(this, SenkronServisi::class.java))
    } catch (_: Exception) {
      // Android izin vermediyse (ör. arka plandan) sessizce geç; ekran bir dahaki açılışta yine dener.
    }
  }

  // Ekran yakalama izni geldi: işi ön plan servisi yapıyor (Android 14+ bunu şart koşuyor).
  @Deprecated("TauriActivity'de sonuç almanın en kısa yolu bu")
  override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
    @Suppress("DEPRECATION")
    super.onActivityResult(requestCode, resultCode, data)
    if (requestCode != EKRAN_IZNI) return
    if (resultCode != Activity.RESULT_OK || data == null) {
      Ekran.durum = "yok"
      return
    }
    val i = Intent(this, EkranServisi::class.java).putExtra("sonuc", resultCode).putExtra("veri", data)
    try {
      ContextCompat.startForegroundService(this, i)
    } catch (_: Exception) {
      Ekran.durum = "hata"
    }
  }

  override fun onResume() {
    super.onResume()
    if (getSharedPreferences("rustsync", MODE_PRIVATE).getBoolean("arka_plan", false)) servisiAc(false)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(Bridge(), "RustSyncAndroid")
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Uygulama koyu: durum ve gezinme çubuğu simgeleri her zaman açık renk.
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
    // Wi-Fi mi mobil veri mi: motor buna göre senkronu bekletiyor (Telefon ayarları).
    Ag.izle(applicationContext)
    val content = findViewById<View>(android.R.id.content)
    content.setBackgroundColor(Color.rgb(10, 13, 20))
    // Sayfa sistem çubuklarının, çentiğin ve klavyenin altında kalmasın.
    ViewCompat.setOnApplyWindowInsetsListener(content) { v, insets ->
      val b = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
      )
      v.setPadding(b.left, b.top, b.right, b.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }
}
""",
    encoding="utf-8",
)
print("ekran ayarı:", activity)

# Ağ türünü motora söyleyen nesne ve arka plan servisi (MainActivity ile aynı pakette).
(activity.parent / "Ag.kt").write_text(
    pkg
    + """

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities

// Telefon Wi-Fi'da mı, mobil veride mi? Değişince Rust tarafına (src-tauri/src/ag.rs) söylüyoruz;
// motor mobil veride klasör senkronunu bekletiyor ya da boyutu sorup indiriyor.
object Ag {
  init {
    try {
      System.loadLibrary("rustsync_mobile_lib")
    } catch (_: Throwable) {
    }
  }

  @JvmStatic external fun degisti(olculen: Boolean)

  @Volatile private var kuruldu = false

  fun izle(ctx: Context) {
    if (kuruldu) return
    kuruldu = true
    val cm = ctx.getSystemService(ConnectivityManager::class.java) ?: return
    bildir(cm.isActiveNetworkMetered)
    try {
      cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
          bildir(!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED))
        }

        override fun onLost(network: Network) {
          bildir(cm.isActiveNetworkMetered)
        }
      })
    } catch (_: Exception) {
    }
  }

  private fun bildir(olculen: Boolean) {
    try {
      degisti(olculen)
    } catch (_: Throwable) {
      // Kütüphane henüz yüklenmediyse bir sonraki değişiklikte söyleriz.
    }
  }
}
""",
    encoding="utf-8",
)
# Telefonun kendini güncellemesi. GitHub'daki son sürüme bakıyor, APK'yı indiriyor ve Android'in kendi
# kurulum ekranını açıyor; kurmayı her zaman kullanıcı onaylıyor.
(activity.parent / "Guncelleyici.kt").write_text(
    pkg
    + """

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

// Uygulama içi güncelleme. Masaüstündeki güncelleyici gibi latest.json'dan son sürümü öğreniyoruz,
// APK'yı uygulamanın önbelleğine indiriyoruz. Kurmadan önce paket adı, sürüm ve imza kontrol ediliyor:
// imza şu an kurulu olanla aynı değilse dosyayı hiç önermiyoruz (Android de zaten kurmaz).
object Guncelleyici {
  private const val DEPO = "https://github.com/Watercityli/rustsync/releases"

  // bos, denetleniyor, denetlendi, iniyor, indi, hata
  @Volatile private var durum = "bos"
  @Volatile private var yeni = ""
  @Volatile private var alinan = 0L
  @Volatile private var toplam = 0L
  @Volatile private var hata = ""
  @Volatile private var calisiyor = false

  fun durum(): String =
    JSONObject().put("durum", durum).put("yeni", yeni).put("alinan", alinan).put("toplam", toplam).put("hata", hata).toString()

  // GitHub indirmeyi başka bir alan adına yönlendiriyor; yönlendirmeyi elle izliyoruz ki https dışına çıkılmasın.
  // ilkBayt: sadece dosya var mı diye bakmak için ilk baytı iste (koca APK inmesin).
  private fun ac(adres: String, ilkBayt: Boolean = false): HttpURLConnection {
    var url = URL(adres)
    repeat(6) {
      val c = url.openConnection() as HttpURLConnection
      c.instanceFollowRedirects = false
      c.connectTimeout = 15000
      c.readTimeout = 30000
      c.setRequestProperty("User-Agent", "RustSync-Android")
      if (ilkBayt) c.setRequestProperty("Range", "bytes=0-0")
      val kod = c.responseCode
      when {
        kod in 300..399 -> {
          val yer = c.getHeaderField("Location") ?: throw Exception("yönlendirme boş")
          c.disconnect()
          url = URL(url, yer)
          if (url.protocol != "https") throw Exception("güvensiz yönlendirme")
        }
        kod == 200 || (ilkBayt && kod == 206) -> return c
        kod == 404 -> {
          c.disconnect()
          throw Exception("bu sürümün telefon dosyası henüz yüklenmemiş, birkaç dakika sonra tekrar dene")
        }
        else -> {
          c.disconnect()
          throw Exception("sunucu $kod döndü")
        }
      }
    }
    throw Exception("çok fazla yönlendirme")
  }

  fun denetle() {
    if (calisiyor) return
    calisiyor = true
    durum = "denetleniyor"
    hata = ""
    Thread {
      try {
        val c = ac("$DEPO/latest/download/latest.json")
        val metin = c.inputStream.bufferedReader().use { it.readText() }
        c.disconnect()
        val v = JSONObject(metin).getString("version").removePrefix("v")
        // Yeni sürüm çıkınca önce bilgisayar dosyaları (ve latest.json) yükleniyor, telefon dosyası birkaç
        // dakika sonra geliyor. O arada güncelleme önerirsek indirme 404 alıyordu (0.9.47'de Eren'in başına
        // geldi). APK gerçekten yerinde değilse şimdilik güncelleme yokmuş gibi davranıyoruz.
        val apkVar = try {
          ac("$DEPO/download/v$v/RustSync-Android.apk", ilkBayt = true).disconnect()
          true
        } catch (_: Exception) {
          false
        }
        yeni = if (apkVar) v else ""
        durum = "denetlendi"
      } catch (e: Exception) {
        hata = e.message ?: "bilinmeyen hata"
        durum = "hata"
      }
      calisiyor = false
    }.start()
  }

  private fun dosya(ctx: Context, surum: String) = File(File(ctx.cacheDir, "dosyalar/guncelleme"), "RustSync-$surum.apk")

  fun indir(ctx: Context, surum: String) {
    val parca = surum.split(".")
    if (calisiyor || parca.size != 3 || parca.any { it.isEmpty() || !it.all(Char::isDigit) }) return
    calisiyor = true
    durum = "iniyor"
    hata = ""
    alinan = 0
    toplam = 0
    val app = ctx.applicationContext
    Thread {
      val hedef = dosya(app, surum)
      try {
        // Eski indirmeler yer kaplamasın.
        hedef.parentFile?.listFiles()?.forEach { it.delete() }
        hedef.parentFile?.mkdirs()
        val c = ac("$DEPO/download/v$surum/RustSync-Android.apk")
        toplam = c.contentLengthLong.coerceAtLeast(0)
        c.inputStream.use { gir ->
          hedef.outputStream().use { cik ->
            val tampon = ByteArray(64 * 1024)
            while (true) {
              val n = gir.read(tampon)
              if (n < 0) break
              cik.write(tampon, 0, n)
              alinan += n
            }
          }
        }
        c.disconnect()
        if (toplam > 0 && alinan != toplam) throw Exception("indirme yarım kaldı")
        dogrula(app, hedef, surum)
        durum = "indi"
      } catch (e: Exception) {
        hedef.delete()
        hata = e.message ?: "bilinmeyen hata"
        durum = "hata"
      }
      calisiyor = false
    }.start()
  }

  private fun parmakIzleri(p: PackageInfo?): Set<String> {
    if (p == null) return emptySet()
    val imzalar = if (Build.VERSION.SDK_INT >= 28) p.signingInfo?.apkContentsSigners else @Suppress("DEPRECATION") p.signatures
    return imzalar?.map { i ->
      MessageDigest.getInstance("SHA-256").digest(i.toByteArray()).joinToString("") { "%02x".format(it) }
    }?.toSet() ?: emptySet()
  }

  private fun dogrula(ctx: Context, apk: File, surum: String) {
    val pm = ctx.packageManager
    val bayrak = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else @Suppress("DEPRECATION") PackageManager.GET_SIGNATURES
    val gelen = pm.getPackageArchiveInfo(apk.path, bayrak) ?: throw Exception("indirilen dosya bir uygulama değil")
    if (gelen.packageName != ctx.packageName) throw Exception("indirilen uygulama RustSync değil")
    if (gelen.versionName != null && gelen.versionName != surum) throw Exception("indirilen sürüm beklenen değil")
    // Bazı Android sürümleri arşivin imzasını okuyamıyor; o zaman karar Android'in kurulum ekranında.
    val onun = parmakIzleri(gelen)
    val benim = parmakIzleri(pm.getPackageInfo(ctx.packageName, bayrak))
    if (onun.isNotEmpty() && benim.isNotEmpty() && onun != benim) throw Exception("imza tutmuyor, kurulmadı")
  }

  // "izin": önce bilinmeyen kaynak izni ekranı açıldı. "acildi": kurulum ekranı açıldı. "yok": dosya yok.
  fun kur(act: Activity, surum: String): String {
    val f = dosya(act, surum)
    if (!f.exists()) return "yok"
    if (Build.VERSION.SDK_INT >= 26 && !act.packageManager.canRequestPackageInstalls()) {
      act.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${act.packageName}")))
      return "izin"
    }
    // Önce Android'in kendi kurulum ekranı; açılmazsa eski kurulum isteği; o da olmazsa APK'yı tarayıcıda
    // açıyoruz (Chrome indirir, bildirimden kurulur). Eren'in Samsung'unda 0.9.46'da kurulum ekranı açılmadı.
    val hatalar = mutableListOf<String>()
    try {
      val u = FileProvider.getUriForFile(act, "${act.packageName}.dosyalar", f)
      try {
        act.startActivity(
          Intent(Intent.ACTION_VIEW)
            .setDataAndType(u, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        )
        return "acildi"
      } catch (e: Exception) {
        hatalar.add(e.javaClass.simpleName)
      }
      try {
        @Suppress("DEPRECATION")
        act.startActivity(
          Intent(Intent.ACTION_INSTALL_PACKAGE)
            .setData(u)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            .putExtra(Intent.EXTRA_NOT_UNKNOWN_SOURCE, false)
        )
        return "acildi"
      } catch (e: Exception) {
        hatalar.add(e.javaClass.simpleName)
      }
    } catch (e: Exception) {
      hatalar.add(e.javaClass.simpleName + ": " + (e.message ?: ""))
    }
    return if (tarayicida(act, surum)) "tarayici" else "hata:" + hatalar.joinToString(", ")
  }

  // APK'yı tarayıcıda açar: Chrome indirir, inince bildirime basıp kurarsın. Adres sabit, sadece sürüm değişir.
  fun tarayicida(act: Activity, surum: String): Boolean {
    val parca = surum.split(".")
    if (parca.size != 3 || parca.any { it.isEmpty() || !it.all(Char::isDigit) }) return false
    return try {
      act.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("$DEPO/download/v$surum/RustSync-Android.apk")))
      true
    } catch (_: Exception) {
      false
    }
  }
}
""",
    encoding="utf-8",
)

# Telefonun kendi ekranını paylaşması: MediaProjection ile yakala, telefonun H.264 kodlayıcısıyla kodla,
# kareleri JNI ile Rust'a ver (bkz. src-tauri/src/ekran.rs). İzleyenler masaüstündeki gibi izliyor.
(activity.parent / "EkranServisi.kt").write_text(
    pkg
    + """

import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.view.Surface
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat

// Rust tarafı (ekran.rs). durum: yok, izin, acik, hata. Arayüz bunu okuyup düğmeyi gösteriyor.
object Ekran {
  @JvmStatic external fun basladi(w: Int, h: Int, fps: Int, profil: Int): Boolean
  @JvmStatic external fun kare(key: Boolean, ts: Long, veri: ByteArray): Boolean
  @JvmStatic external fun anahtarIstendi(): Boolean
  @JvmStatic external fun atilan(): Long
  @JvmStatic external fun girdiBekle(): String?
  @JvmStatic external fun yeniIstek(): String?
  @JvmStatic external fun bitti()

  @Volatile var durum = "yok"
}

private const val TABAN_HIZ = 2_500_000

class EkranServisi : Service() {
  private var mp: MediaProjection? = null
  private var vd: VirtualDisplay? = null
  private var kod: MediaCodec? = null
  private var yuzey: Surface? = null
  private var is_: Thread? = null
  @Volatile private var calis = false
  private var kapandi = false

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent?.action == "dur") {
      durdur()
      return START_NOT_STICKY
    }
    val sonuc = intent?.getIntExtra("sonuc", 0) ?: 0
    val veri: Intent? = if (Build.VERSION.SDK_INT >= 33) intent?.getParcelableExtra("veri", Intent::class.java) else @Suppress("DEPRECATION") intent?.getParcelableExtra("veri")
    val kanal = "ekran-paylasimi"
    val nm = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26 && nm != null) {
      nm.createNotificationChannel(NotificationChannel(kanal, "Ekran paylaşımı", NotificationManager.IMPORTANCE_LOW))
    }
    val dur = PendingIntent.getService(this, 1, Intent(this, EkranServisi::class.java).setAction("dur"), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    val n = NotificationCompat.Builder(this, kanal)
      .setSmallIcon(android.R.drawable.ic_menu_share)
      .setContentTitle("RustSync")
      .setContentText("Ekranını ses kanalındakilerle paylaşıyorsun")
      .setOngoing(true)
      .setSilent(true)
      .addAction(0, "Durdur", dur)
      .build()
    try {
      val tur = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION else 0
      ServiceCompat.startForeground(this, 42, n, tur)
    } catch (_: Exception) {
      Ekran.durum = "hata"
      stopSelf()
      return START_NOT_STICKY
    }
    if (veri == null || sonuc != Activity.RESULT_OK) {
      Ekran.durum = "yok"
      durdur()
      return START_NOT_STICKY
    }
    try {
      basla(sonuc, veri)
    } catch (_: Exception) {
      Ekran.durum = "hata"
      durdur()
    }
    return START_NOT_STICKY
  }

  private fun basla(sonuc: Int, veri: Intent) {
    val mpm = getSystemService(MediaProjectionManager::class.java)
    val p = mpm.getMediaProjection(sonuc, veri) ?: throw Exception("izin yok")
    mp = p
    // Android 14+: kullanıcı bildirimden ya da sistemden durdurursa buraya düşer.
    p.registerCallback(object : MediaProjection.Callback() {
      override fun onStop() {
        durdur()
      }
    }, Handler(Looper.getMainLooper()))
    val dm = gercekOlcu(this)
    val (w, h) = boyut()
    val fps = 30
    val (c, y) = kodlayici(w, h, fps)
    kod = c
    yuzey = y
    vd = p.createVirtualDisplay("RustSync", w, h, dm.densityDpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, y, null, null)
    calis = true
    Ekran.durum = "acik"
    is_ = Thread { cek(c, w, h, fps) }.also { it.start() }
  }

  // Uzun kenar en çok 1280; kodlayıcı çift boyut istiyor. Gerçek ekran boyutu (gezinme çubuğu dahil):
  // yoksa görüntünün altı kesilip oranı kayıyordu, uzaktan dokunuşlar da yanlış yere düşüyordu.
  // Telefon yan dönünce bu da dönüyor, cek() buna bakıp kodlayıcıyı yeni boyutla kuruyor.
  private fun boyut(): Pair<Int, Int> {
    val dm = gercekOlcu(this)
    val k = minOf(1f, 1280f / maxOf(dm.widthPixels, dm.heightPixels))
    return Pair(((dm.widthPixels * k).toInt() / 2) * 2, ((dm.heightPixels * k).toInt() / 2) * 2)
  }

  private fun kodlayici(w: Int, h: Int, fps: Int): Pair<MediaCodec, Surface> {
    val c = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
    // Sabit bit hızı (CBR) destekleniyorsa onu seç: değişken hızda kodlayıcı hareketli sahnede ani büyük
    // kareler üretiyor, Wi-Fi yetişemeyince yayın donuyordu. Gerçek zamanlı öncelik de istiyoruz.
    val cbr = try {
      c.codecInfo.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC).encoderCapabilities
        ?.isBitrateModeSupported(MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR) == true
    } catch (_: Exception) { false }
    val f = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h).apply {
      setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
      setInteger(MediaFormat.KEY_BIT_RATE, TABAN_HIZ)
      setInteger(MediaFormat.KEY_FRAME_RATE, fps)
      setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
      if (cbr) setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR)
      setInteger(MediaFormat.KEY_PRIORITY, 0)
      // Kodlayıcı kareyi biriktirmeden hemen versin (Android 11+; eski sürümler bu anahtarı yok sayıyor).
      // Bazı telefonlar birkaç kare tutup toplu veriyordu, izleyende yayın kesik kesik akıyordu.
      if (Build.VERSION.SDK_INT >= 30) setInteger(MediaFormat.KEY_LATENCY, 1)
      // Ekranda bir şey kıpırdamasa da arada kare gelsin; yeni izleyen boş ekranda kalmasın.
      setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 300_000L)
    }
    c.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
    val giris = c.createInputSurface()
    c.start()
    return Pair(c, giris)
  }

  // Kodlayıcının çıkışını okuyup Rust'a veriyoruz. Android'in H.264'ü zaten başlangıç kodlu (Annex B);
  // izleyen tarafın çözücüsü de bunu bekliyor. SPS/PPS'i her anahtar karenin önüne ekliyoruz ki sonradan
  // gelen izleyen de çözmeye başlayabilsin.
  private fun cek(ilk: MediaCodec, ilkW: Int, ilkH: Int, fps: Int) {
    var c = ilk
    var w = ilkW
    var h = ilkH
    var sonDonus = System.nanoTime()
    val bilgi = MediaCodec.BufferInfo()
    var ayar: ByteArray? = null
    var basladi = false
    // Uyarlanan bit hızı (masaüstündekiyle aynı mantık): ağ kare atınca %60'a in, 3 sn sorunsuz geçince
    // %15 aç. Donmak yerine kısa bir süre biraz bulanık oluyor, sonra toparlanıyor.
    var hiz = TABAN_HIZ
    var atilan = 0L
    var sakin = System.nanoTime()
    var sonBakis = 0L
    var sonIstek = 0L
    try {
      while (calis) {
        // Ekranını paylaşırken başka uygulamadasın; biri kontrol isterse bildirimle haber veriyoruz.
        val an = System.nanoTime()
        if (an - sonIstek > 700_000_000L) {
          sonIstek = an
          val ad = try { Ekran.yeniIstek() } catch (_: Throwable) { null }
          if (ad != null) istekBildir(ad)
        }
        if (basladi && Ekran.anahtarIstendi()) {
          c.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) })
        }
        // Telefon yan döndü mü? Eskiden yayın dik kalıyordu: yatay görüntü küçülüp kenarları siyah
        // kalıyordu, uzaktan dokunuşlar da kayıyordu. Döndüyse kodlayıcıyı yeni boyutla baştan kuruyoruz.
        if (an - sonDonus > 500_000_000L) {
          sonDonus = an
          val (nw, nh) = boyut()
          if (nw != w || nh != h) {
            // Kurulamazsa eskisiyle sürsün, yarım saniye sonra yine deneriz.
            val yeni = try { kodlayici(nw, nh, fps) } catch (_: Exception) { null }
            if (yeni == null) continue
            val (yc, ys) = yeni
            val eskiY = yuzey
            vd?.surface = ys
            vd?.resize(nw, nh, gercekOlcu(this).densityDpi)
            kod = yc
            yuzey = ys
            try { c.stop() } catch (_: Exception) {}
            try { c.release() } catch (_: Exception) {}
            try { eskiY?.release() } catch (_: Exception) {}
            c = yc
            w = nw
            h = nh
            ayar = null
            // Yeni ayar (SPS) gelince Ekran.basladi yeni boyutu duyuruyor; izleyenler oranı düzeltiyor.
            basladi = false
            hiz = TABAN_HIZ
            continue
          }
        }
        val simdi = System.nanoTime()
        if (basladi && simdi - sonBakis > 250_000_000L) {
          sonBakis = simdi
          val a = Ekran.atilan()
          var yeni = hiz
          if (a > atilan) {
            atilan = a
            sakin = simdi
            yeni = maxOf(TABAN_HIZ / 4, (hiz * 0.6).toInt())
          } else if (hiz < TABAN_HIZ && simdi - sakin > 3_000_000_000L) {
            sakin = simdi
            yeni = minOf(TABAN_HIZ, (hiz * 1.15).toInt())
          }
          if (yeni != hiz) {
            hiz = yeni
            try {
              c.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, hiz) })
            } catch (_: Exception) {}
          }
        }
        val i = c.dequeueOutputBuffer(bilgi, 100_000)
        if (i < 0) continue
        val b = c.getOutputBuffer(i)
        if (b != null && bilgi.size > 0) {
          val veri = ByteArray(bilgi.size)
          b.position(bilgi.offset)
          b.limit(bilgi.offset + bilgi.size)
          b.get(veri)
          if ((bilgi.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0) {
            ayar = veri
            if (!basladi) {
              basladi = Ekran.basladi(w, h, fps, profil(veri))
              if (!basladi) {
                Ekran.durum = "hata"
                calis = false
              }
            }
          } else if (basladi) {
            val key = (bilgi.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0
            val a = ayar
            val gonder = if (key && a != null) a + veri else veri
            // Ses kanalından çıkınca motor paylaşımı bitiriyor; o zaman biz de duruyoruz.
            if (!Ekran.kare(key, bilgi.presentationTimeUs, gonder)) calis = false
          }
        }
        c.releaseOutputBuffer(i, false)
      }
    } catch (_: Exception) {
    }
    Handler(Looper.getMainLooper()).post { durdur() }
  }

  private fun istekBildir(ad: String) {
    val nm = getSystemService(NotificationManager::class.java) ?: return
    val kanal = "kontrol-istegi"
    if (Build.VERSION.SDK_INT >= 26) {
      nm.createNotificationChannel(NotificationChannel(kanal, "Kontrol istekleri", NotificationManager.IMPORTANCE_HIGH))
    }
    val ac = packageManager.getLaunchIntentForPackage(packageName)?.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
    val pi = if (ac != null) PendingIntent.getActivity(this, 2, ac, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT) else null
    val n = NotificationCompat.Builder(this, kanal)
      .setSmallIcon(android.R.drawable.ic_menu_share)
      .setContentTitle("$ad telefonunu kontrol etmek istiyor")
      .setContentText("İzin vermek ya da reddetmek için RustSync'e dön")
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setAutoCancel(true)
      .apply { if (pi != null) setContentIntent(pi) }
      .build()
    try {
      nm.notify(43, n)
    } catch (_: Exception) {}
  }

  // SPS'teki profil, uyum ve seviye baytları: 00 00 00 01 67 PP CC LL ...
  private fun profil(sps: ByteArray): Int {
    var i = 0
    while (i + 6 < sps.size) {
      if (sps[i].toInt() == 0 && sps[i + 1].toInt() == 0 && sps[i + 2].toInt() == 1 && (sps[i + 3].toInt() and 0x1F) == 7) {
        return ((sps[i + 4].toInt() and 0xFF) shl 16) or ((sps[i + 5].toInt() and 0xFF) shl 8) or (sps[i + 6].toInt() and 0xFF)
      }
      i++
    }
    return 0x42E01F
  }

  // Birden çok yerden çağrılabiliyor (bildirimdeki Durdur, sistem, kodlayıcı hatası); bir kez çalışır.
  private fun durdur() {
    if (kapandi) return
    kapandi = true
    calis = false
    try {
      is_?.join(500)
    } catch (_: Exception) {
    }
    try {
      vd?.release()
    } catch (_: Exception) {
    }
    try {
      kod?.stop()
    } catch (_: Exception) {
    }
    try {
      kod?.release()
    } catch (_: Exception) {
    }
    try {
      yuzey?.release()
    } catch (_: Exception) {
    }
    yuzey = null
    try {
      mp?.stop()
    } catch (_: Exception) {
    }
    vd = null
    kod = null
    mp = null
    Ekran.bitti()
    if (Ekran.durum != "hata") Ekran.durum = "yok"
    ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
    stopSelf()
  }

  override fun onDestroy() {
    durdur()
    super.onDestroy()
  }
}
""",
    encoding="utf-8",
)

(activity.parent / "SenkronServisi.kt").write_text(
    pkg
    + """

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat

// Uygulama kapalıyken (son kartlardan kaydırılsa bile) süreç ayakta kalsın, motor senkronlamaya devam etsin.
// Kendisi hiçbir iş yapmıyor; işi aynı süreçteki Rust motoru yapıyor. Android buna bildirim şart koşuyor.
class SenkronServisi : Service() {
  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    val kanal = "arka-plan-senkron"
    val nm = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26 && nm != null) {
      val c = NotificationChannel(kanal, "Arka planda senkron", NotificationManager.IMPORTANCE_MIN)
      c.setShowBadge(false)
      nm.createNotificationChannel(c)
    }
    val ac = packageManager.getLaunchIntentForPackage(packageName)?.let {
      PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
    val n = NotificationCompat.Builder(this, kanal)
      .setSmallIcon(android.R.drawable.stat_notify_sync)
      .setContentTitle("RustSync")
      .setContentText("Klasörler arka planda senkronlanıyor")
      .setOngoing(true)
      .setSilent(true)
      .setPriority(NotificationCompat.PRIORITY_MIN)
      .setContentIntent(ac)
      .build()
    try {
      val tur = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0
      ServiceCompat.startForeground(this, 41, n, tur)
    } catch (_: Exception) {
      stopSelf()
    }
    // Süreç ölürse servisi tek başına geri getirme: motor olmadan "senkronlanıyor" demek yalan olur.
    return START_NOT_STICKY
  }

  // Android 15+: veri senkronu türüne günde 6 saat. Süre dolunca hemen kapanmazsak uygulama çöker.
  override fun onTimeout(startId: Int, fgsType: Int) {
    stopSelf()
  }
}
""",
    encoding="utf-8",
)
print("ağ ve arka plan servisi yazıldı")
