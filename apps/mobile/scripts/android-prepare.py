"""CI'da `tauri android init` sonrası Android projesine telefonun ihtiyaç duyduğu izinleri ekler.

Mikrofon (ses kanalı), ağ durumu (bağlantı değişince yeniden bağlanmak için) ve yerel ağda
bilgisayarı bulmak için çok noktaya yayın izni. Kamera izni yok; telefonda kamera açılmıyor.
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
]
add = "".join(f'    <uses-permission android:name="{p}" />\n' for p in perms if p not in text)
text = re.sub(r"(<manifest[^>]*>\n)", lambda m: m.group(1) + add, text, count=1)
manifest.write_text(text, encoding="utf-8")
print("izinler eklendi:", add.count("uses-permission"))
