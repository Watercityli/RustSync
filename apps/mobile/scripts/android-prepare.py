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

# Telefonu uzaktan kontrol artık ayrı bir ekte (RustSync Kontrol, aşağıda "kontrol" modülü). Ana uygulamada
# erişilebilirlik servisi olunca Play Protect internetten indirilen APK'yı kurdurmuyordu (Eren 0.9.98'de takıldı).
# Ek, dokunuşları buradaki sağlayıcıdan alıyor; sağlayıcı sadece aynı imzalı eke cevap veriyor.
text = manifest.read_text(encoding="utf-8")
if ".GirdiSaglayici" not in text:
    saglayici = """        <provider
            android:name=".GirdiSaglayici"
            android:authorities="${applicationId}.girdi"
            android:exported="true" />
"""
    text = text.replace("</application>", saglayici + "    </application>", 1)
if "dev.egun.rustsync.kontrol" not in text:
    # Android 11+: başka paketi görebilmek için (ek kurulu mu, erişilebilirliği açık mı).
    text = text.replace("<application", """<queries>
        <package android:name="dev.egun.rustsync.kontrol" />
    </queries>
    <application""", 1)
manifest.write_text(text, encoding="utf-8")
print("kontrol eki bağlantısı eklendi")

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

(activity.parent / "KontrolEki.kt").write_text(
    pkg
    + """

import android.content.ComponentName
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.database.Cursor
import android.net.Uri
import android.os.Bundle
import android.provider.Settings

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

// Uzaktan kontrol eki (RustSync Kontrol). Dokunuşları o uyguluyor; biz sadece kurulu mu, erişilebilirliği
// açık mı diye bakıyoruz ve paylaşım başlayınca ona haber veriyoruz.
object KontrolEki {
  const val PAKET = "dev.egun.rustsync.kontrol"

  fun kurulu(ctx: Context): Boolean = try {
    ctx.packageManager.getPackageInfo(PAKET, 0)
    true
  } catch (_: Exception) {
    false
  }

  fun acik(ctx: Context): Boolean {
    val l = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
    return l.split(':').mapNotNull { ComponentName.unflattenFromString(it) }.any { it.packageName == PAKET }
  }

  fun haberVer(ctx: Context) {
    try {
      ctx.sendBroadcast(Intent("$PAKET.BASLA").setPackage(PAKET))
    } catch (_: Exception) {}
  }
}

// Ek buradan dokunuşları bekliyor (yarım saniye uzun yoklama). Başka uygulama sorarsa cevap yok: sadece
// aynı anahtarla imzalanmış ek.
class GirdiSaglayici : ContentProvider() {
  override fun onCreate() = true

  override fun call(method: String, arg: String?, extras: Bundle?): Bundle? {
    val ctx = context ?: return null
    val o = callingPackage ?: return null
    if (o != KontrolEki.PAKET || ctx.packageManager.checkSignatures(ctx.packageName, o) != PackageManager.SIGNATURE_MATCH) return null
    if (method != "bekle") return null
    // Paylaşım yoksa ek beklemeyi bıraksın; paylaşım başlayınca haberVer ile yeniden gelir.
    if (Ekran.durum != "acik") return Bundle().apply { putBoolean("bos", true) }
    val j = try {
      Ekran.girdiBekle()
    } catch (_: Throwable) {
      return null
    }
    return Bundle().apply { putString("j", j) }
  }

  override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor? = null
  override fun getType(uri: Uri): String? = null
  override fun insert(uri: Uri, v: ContentValues?): Uri? = null
  override fun delete(uri: Uri, s: String?, a: Array<out String>?): Int = 0
  override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?): Int = 0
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
    fun kontrolServisiAcik(): Boolean = KontrolEki.acik(this@MainActivity)

    // Uzaktan kontrol ayrı bir ekte; kurulu değilse arayüz indirme düğmesi gösteriyor.
    @JavascriptInterface
    fun kontrolEkiKurulu(): Boolean = KontrolEki.kurulu(this@MainActivity)

    @JavascriptInterface
    fun kontrolEkiIndir() {
      runOnUiThread {
        try {
          startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/Watercityli/rustsync/releases/latest/download/RustSync-Kontrol.apk")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: Exception) {}
      }
    }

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
import android.Manifest
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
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
  @JvmStatic external fun ses(veri: ByteArray)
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
  private var sesIs: Thread? = null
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
    KontrolEki.haberVer(this)
    is_ = Thread { cek(c, w, h, fps) }.also { it.start() }
    sesBasla(p)
  }

  // Yayın sesi: telefonda çalan ses (video, oyun, müzik) izleyenlere gidiyor. Android 10 ve üstü; uygulama
  // izin vermediyse (bazı uygulamalar yakalanmayı kapatıyor) o uygulamanın sesi gelmiyor, görüntü yine gider.
  // Kendi sesimiz (ses kanalındakilerin konuşması) hariç, yoksa herkes kendini yankı gibi duyardı.
  private fun sesBasla(p: MediaProjection) {
    if (Build.VERSION.SDK_INT < 29) return
    if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) return
    sesIs = Thread {
      try {
        if (Build.VERSION.SDK_INT >= 29) sesCek(p)
      } catch (_: Throwable) {
      }
    }.also { it.start() }
  }

  // 48 kHz tek kanal, 20 ms'lik Opus parçaları: bilgisayardaki yayın sesiyle aynı biçim, izleyen taraf
  // aynı çözücüyle çalıyor.
  @android.annotation.SuppressLint("MissingPermission")
  @androidx.annotation.RequiresApi(29)
  private fun sesCek(p: MediaProjection) {
    if (Build.VERSION.SDK_INT < 29) return
    val ayar = AudioPlaybackCaptureConfiguration.Builder(p)
      .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
      .addMatchingUsage(AudioAttributes.USAGE_GAME)
      .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
      .excludeUid(android.os.Process.myUid())
      .build()
    val bicim = AudioFormat.Builder()
      .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
      .setSampleRate(48000)
      .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
      .build()
    val parca = ByteArray(960 * 2)
    val enaz = AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
    val kayit = AudioRecord.Builder().setAudioFormat(bicim).setBufferSizeInBytes(maxOf(enaz, parca.size * 4)).setAudioPlaybackCaptureConfig(ayar).build()
    val kod = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_OPUS)
    try {
      val f = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_OPUS, 48000, 1).apply {
        setInteger(MediaFormat.KEY_BIT_RATE, 64_000)
      }
      kod.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
      kod.start()
      kayit.startRecording()
      val bilgi = MediaCodec.BufferInfo()
      var ts = 0L
      while (calis) {
        var n = 0
        while (n < parca.size && calis) {
          val r = kayit.read(parca, n, parca.size - n)
          if (r < 0) return
          n += r
        }
        if (!calis) break
        val i = kod.dequeueInputBuffer(10_000)
        if (i >= 0) {
          val b = kod.getInputBuffer(i)
          if (b != null) {
            b.clear()
            b.put(parca)
            kod.queueInputBuffer(i, 0, parca.size, ts, 0)
          } else {
            kod.queueInputBuffer(i, 0, 0, ts, 0)
          }
          ts += 20_000
        }
        while (true) {
          val o = kod.dequeueOutputBuffer(bilgi, 0)
          if (o < 0) break
          val b = kod.getOutputBuffer(o)
          // İlk çıkan Opus başlığı (yapılandırma), paket değil; onu göndermiyoruz.
          if (b != null && bilgi.size > 0 && (bilgi.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0) {
            val v = ByteArray(bilgi.size)
            b.position(bilgi.offset)
            b.limit(bilgi.offset + bilgi.size)
            b.get(v)
            Ekran.ses(v)
          }
          kod.releaseOutputBuffer(o, false)
        }
      }
    } finally {
      try { kayit.stop() } catch (_: Exception) {}
      try { kayit.release() } catch (_: Exception) {}
      try { kod.stop() } catch (_: Exception) {}
      try { kod.release() } catch (_: Exception) {}
    }
  }

  // Uzun kenar en çok 1280; boyutlar 16'nın katı: bazı telefonların kodlayıcısı başka boyutta ya hiç
  // açılmıyor ya da bilgisayardaki donanım çözücünün çözemediği akış üretiyordu (izleyen boş ekran görüyordu).
  // Oran en fazla %1-2 kayıyor, dokunuşlar 0..1 koordinatla gittiği için yerinden kaymıyor.
  // Gerçek ekran boyutu (gezinme çubuğu dahil): yoksa görüntünün altı kesilip oranı kayıyordu.
  // Telefon yan dönünce bu da dönüyor, cek() buna bakıp kodlayıcıyı yeni boyutla kuruyor.
  private fun boyut(): Pair<Int, Int> {
    val dm = gercekOlcu(this)
    val k = minOf(1f, 1280f / maxOf(dm.widthPixels, dm.heightPixels))
    val hiza = { v: Float -> maxOf(16, ((v + 8f).toInt() / 16) * 16) }
    return Pair(hiza(dm.widthPixels * k), hiza(dm.heightPixels * k))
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
      sesIs?.join(300)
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

# ---- RustSync Kontrol eki (ayrı APK) ----
# Telefonu uzaktan kontrol için erişilebilirlik servisi. Ana uygulamadan ayrı tutuyoruz: Play Protect,
# internetten kurulan ve erişilebilirlik isteyen uygulamayı engelliyor. Böylece RustSync her telefona
# kurulabiliyor, kontrol isteyen bu küçük eki ayrıca kuruyor. Java ile yazdık, Kotlin ayarlarıyla uğraşmasın.
import json as _json

ek = root / "kontrol"
ek_java = ek / "src/main/java/dev/egun/rustsync/kontrol"
ek_res = ek / "src/main/res"
ek_java.mkdir(parents=True, exist_ok=True)
(ek_res / "xml").mkdir(parents=True, exist_ok=True)
(ek_res / "values").mkdir(parents=True, exist_ok=True)

uygulama_gradle = (root / "app/build.gradle.kts").read_text(encoding="utf-8")
def _sayi(ad, varsayilan):
    m = re.search(ad + r"\s*=\s*(\d+)", uygulama_gradle)
    return int(m.group(1)) if m else varsayilan
compile_sdk = _sayi("compileSdk", 34)
target_sdk = _sayi("targetSdk", compile_sdk)
surum = _json.loads((root.parent.parent / "tauri.conf.json").read_text(encoding="utf-8"))["version"]
ma, mi, ya = (int(x) for x in surum.split("."))
surum_kodu = ma * 1_000_000 + mi * 1_000 + ya

(ek / "build.gradle.kts").write_text(
    f"""plugins {{
    id("com.android.application")
}}

android {{
    namespace = "dev.egun.rustsync.kontrol"
    compileSdk = {compile_sdk}
    defaultConfig {{
        applicationId = "dev.egun.rustsync.kontrol"
        minSdk = 26
        targetSdk = {target_sdk}
        versionCode = {surum_kodu}
        versionName = "{surum}"
    }}
    buildTypes {{
        getByName("release") {{
            isMinifyEnabled = false
        }}
    }}
    compileOptions {{
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }}
}}
""",
    encoding="utf-8",
)
for ad in ("settings.gradle.kts", "settings.gradle"):
    f = root / ad
    if f.exists():
        t = f.read_text(encoding="utf-8")
        if ":kontrol" not in t:
            f.write_text(t.rstrip() + '\ninclude(":kontrol")\n', encoding="utf-8")
        break

(ek / "src/main/AndroidManifest.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <queries>
        <package android:name="dev.egun.rustsync" />
    </queries>
    <application
        android:label="RustSync Kontrol"
        android:icon="@android:drawable/ic_menu_share"
        android:allowBackup="false">
        <activity
            android:name=".Ac"
            android:exported="true"
            android:theme="@android:style/Theme.NoDisplay">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
        <service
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
    </application>
</manifest>
""",
    encoding="utf-8",
)
(ek_res / "xml/rustsync_kontrol.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<accessibility-service xmlns:android="http://schemas.android.com/apk/res/android"
    android:description="@string/aciklama"
    android:accessibilityEventTypes="typeWindowStateChanged"
    android:accessibilityFeedbackType="feedbackGeneric"
    android:notificationTimeout="100"
    android:canPerformGestures="true"
    android:canRetrieveWindowContent="true" />
""",
    encoding="utf-8",
)
(ek_res / "values/metinler.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<resources>
  <string name="aciklama">RustSync ekranını paylaşırken, senin izin verdiğin ekip üyesinin bu telefona dokunabilmesi ve yazı yazabilmesi için. Sadece RustSync\\'te ekranını paylaşırken ve uzaktan kontrole izin verdiysen çalışır; istediğin an kapatabilirsin.</string>
</resources>
""",
    encoding="utf-8",
)
# Simgeye basınca Erişilebilirlik ayarları açılsın; ekin kendi ekranı yok.
(ek_java / "Ac.java").write_text(
    """package dev.egun.rustsync.kontrol;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.provider.Settings;

public class Ac extends Activity {
  @Override
  protected void onCreate(Bundle b) {
    super.onCreate(b);
    try {
      startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS));
    } catch (Exception e) {
      // ayar ekranı yoksa sessizce kapan
    }
    finish();
  }
}
""",
    encoding="utf-8",
)
(ek_java / "KontrolServisi.java").write_text(
    """package dev.egun.rustsync.kontrol;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.GestureDescription;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Path;
import android.hardware.display.DisplayManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.util.DisplayMetrics;
import android.view.Display;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import org.json.JSONArray;
import org.json.JSONObject;

// Telefonu uzaktan kontrol. Kontrol edenin fare/dokunma olayları RustSync'ten geliyor (izni orada çekirdek
// denetledi); biz Android'in erişilebilirlik hareketleriyle ekrana uyguluyoruz. Koordinatlar 0..1 arası,
// paylaşılan görüntüye göre; telefonun gerçek ekran boyutuyla çarpıyoruz.
public class KontrolServisi extends AccessibilityService {
  private static final Uri KAYNAK = Uri.parse("content://dev.egun.rustsync.girdi");
  private volatile boolean calis = false;
  private boolean dinliyor = false;

  private boolean basili = false;
  private Path yol = null;
  private long basla = 0;
  private float sonX = 0, sonY = 0, ilkX = 0, ilkY = 0;

  // RustSync paylaşımı başlatınca haber veriyor; o zamana kadar boşuna sormuyoruz (pil).
  private final BroadcastReceiver alici = new BroadcastReceiver() {
    @Override
    public void onReceive(Context c, Intent i) {
      dinle();
    }
  };

  @Override
  protected void onServiceConnected() {
    calis = true;
    IntentFilter f = new IntentFilter("dev.egun.rustsync.kontrol.BASLA");
    if (Build.VERSION.SDK_INT >= 33) registerReceiver(alici, f, Context.RECEIVER_EXPORTED);
    else registerReceiver(alici, f);
    dinle();
  }

  private void dinle() {
    synchronized (this) {
      if (dinliyor || !calis) return;
      dinliyor = true;
    }
    new Thread(() -> {
      try {
        while (calis) {
          Bundle b;
          try {
            b = getContentResolver().call(KAYNAK, "bekle", null, null);
          } catch (Exception e) {
            b = null;
          }
          // RustSync kapalı ya da paylaşım yok: haber gelene kadar dur.
          if (b == null || b.getBoolean("bos", false)) break;
          String j = b.getString("j");
          if (j == null) continue;
          try {
            uygula(new JSONArray(j));
          } catch (Exception e) {
            // bozuk olay: geç
          }
        }
      } finally {
        synchronized (this) {
          dinliyor = false;
        }
      }
    }).start();
  }

  @Override
  public void onAccessibilityEvent(AccessibilityEvent event) {}

  @Override
  public void onInterrupt() {}

  @Override
  public void onDestroy() {
    calis = false;
    try {
      unregisterReceiver(alici);
    } catch (Exception e) {
      // kayıtlı değildi
    }
    super.onDestroy();
  }

  // Gerçek ekran boyutu (gezinme çubuğu dahil); paylaşılan görüntü de bununla kuruluyor.
  private float[] ekran() {
    DisplayMetrics m = new DisplayMetrics();
    try {
      Display d = getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
      d.getRealMetrics(m);
    } catch (Exception e) {
      m.setTo(getResources().getDisplayMetrics());
    }
    return new float[] {m.widthPixels, m.heightPixels};
  }

  private static float sinirla(float v, float en) {
    return Math.max(0f, Math.min(en, v));
  }

  private void uygula(JSONArray a) throws Exception {
    float[] e0 = ekran();
    float w = e0[0], h = e0[1];
    for (int i = 0; i < a.length(); i++) {
      JSONObject e = a.getJSONObject(i);
      switch (e.optString("t")) {
        case "move":
          sonX = sinirla((float) e.optDouble("x", 0) * w, w - 1);
          sonY = sinirla((float) e.optDouble("y", 0) * h, h - 1);
          if (basili && yol != null) yol.lineTo(sonX, sonY);
          break;
        case "btn": {
          int b = e.optInt("b");
          boolean down = e.optBoolean("down");
          if (b == 0) {
            if (down) {
              basili = true;
              basla = System.currentTimeMillis();
              ilkX = sonX;
              ilkY = sonY;
              yol = new Path();
              yol.moveTo(sonX, sonY);
            } else if (basili) {
              basili = false;
              Path p = yol;
              yol = null;
              if (p == null) break;
              // Neredeyse kıpırdamadıysa yerinde dokunma (uzun tuttuysa uzun basma).
              long sure = Math.max(40L, Math.min(3000L, System.currentTimeMillis() - basla));
              if (Math.hypot(sonX - ilkX, sonY - ilkY) < 12) {
                p.reset();
                p.moveTo(ilkX, ilkY);
              }
              hareket(p, sure);
            }
          } else if (down && b == 1) {
            performGlobalAction(GLOBAL_ACTION_BACK);
          }
          break;
        }
        case "wheel": {
          // 120 = bir çentik, yaklaşık ekranın sekizde biri.
          int dy = e.optInt("dy"), dx = e.optInt("dx");
          Path p = new Path();
          p.moveTo(sonX, sonY);
          p.lineTo(sinirla(sonX - dx / 120f * w / 8f, w - 1), sinirla(sonY - dy / 120f * h / 8f, h - 1));
          hareket(p, 120);
          break;
        }
        case "key":
          if (e.optBoolean("down")) tus(e.optString("code"));
          break;
        case "text":
          yaz(e.optString("s"));
          break;
        default:
          break;
      }
    }
  }

  private void hareket(Path p, long sure) {
    try {
      GestureDescription g = new GestureDescription.Builder().addStroke(new GestureDescription.StrokeDescription(p, 0, sure)).build();
      dispatchGesture(g, null, null);
    } catch (Exception e) {
      // ekran kilitliyse vs.
    }
  }

  private void tus(String code) {
    switch (code) {
      case "Escape":
      case "BrowserBack":
        performGlobalAction(GLOBAL_ACTION_BACK);
        break;
      case "Home":
      case "MetaLeft":
      case "MetaRight":
        performGlobalAction(GLOBAL_ACTION_HOME);
        break;
      case "Backspace": {
        AccessibilityNodeInfo n = odak();
        if (n == null || n.getText() == null) return;
        String t = n.getText().toString();
        if (!t.isEmpty()) metin(n, t.substring(0, t.offsetByCodePoints(t.length(), -1)));
        break;
      }
      case "Enter":
      case "NumpadEnter": {
        AccessibilityNodeInfo n = odak();
        if (n == null) return;
        if (Build.VERSION.SDK_INT >= 30) n.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.getId());
        else metin(n, (n.getText() == null ? "" : n.getText().toString()) + "\\n");
        break;
      }
      default:
        break;
    }
  }

  private void yaz(String s) {
    if (s.isEmpty()) return;
    AccessibilityNodeInfo n = odak();
    if (n == null) return;
    // İpucu yazısı gerçek metin değil; boşsa üstüne yazmasın.
    String eski = n.isShowingHintText() || n.getText() == null ? "" : n.getText().toString();
    metin(n, eski + s);
  }

  private AccessibilityNodeInfo odak() {
    try {
      AccessibilityNodeInfo k = getRootInActiveWindow();
      return k == null ? null : k.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
    } catch (Exception e) {
      return null;
    }
  }

  private void metin(AccessibilityNodeInfo n, String t) {
    Bundle b = new Bundle();
    b.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, t);
    n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, b);
  }
}
""",
    encoding="utf-8",
)
print("kontrol eki yazıldı:", surum, surum_kodu)
