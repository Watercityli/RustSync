"""CI'da `tauri android init` sonrası Android projesini telefona göre ayarlar.

1) İzinler (aşağıda).
2) Ekran: Tauri'nin şablonu uygulamayı sistem çubuklarının altına kadar çiziyor (edge-to-edge); WebView bu
   boşlukları her telefonda bildirmediği için üst çubuk saatin altında, alt sekmeler gezinme çubuğunun altında
   kalabiliyordu. Kök görünüm sistem çubukları, çentik ve klavye kadar içeri alınır; çubuk simgeleri koyu
   temaya göre açık renk olur. Klavye açılınca sayfa kısalır, mesaj kutusu klavyenin altında kalmaz.

Mikrofon (ses kanalı), kamera (0.9.42'den beri telefonda kamera açılıyor; izin ilk açışta sorulur), ağ
durumu (bağlantı değişince yeniden bağlanmak için) ve yerel ağda bilgisayarı bulmak için çok noktaya yayın izni.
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

activity = next(root.joinpath("app/src/main/java").rglob("MainActivity.kt"))
old = activity.read_text(encoding="utf-8")
pkg = re.search(r"^package\s+[\w.]+", old, re.M).group(0)
activity.write_text(
    pkg
    + """

import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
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
