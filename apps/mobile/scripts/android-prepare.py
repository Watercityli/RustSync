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
  <cache-path name="onbellek" path="dosyalar/" />
</paths>
""",
    encoding="utf-8",
)
text = manifest.read_text(encoding="utf-8")
if "androidx.core.content.FileProvider" not in text:
    provider = """        <provider
            android:name="androidx.core.content.FileProvider"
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
activity.write_text(
    pkg
    + """

import android.Manifest
import android.content.ActivityNotFoundException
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
import java.io.File
import androidx.core.view.WindowInsetsCompat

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
