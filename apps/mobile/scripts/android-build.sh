#!/usr/bin/env bash
# Android APK'sını derler ve imzalar (CI'da, apps/mobile içinde çalışır). Çıktı: RustSync-Android.apk
# İmza: ANDROID_KEYSTORE (PKCS12, base64) ve ANDROID_KEYSTORE_PASSWORD gizli bilgileri varsa onlarla;
# yoksa geçici bir anahtar üretilir (o zaman telefonda güncelleme için eski uygulamayı silmek gerekir).
set -euo pipefail

# GitHub makinesinde ANDROID_HOME hazır; NDK, iş akışının kurduğu sürüm.
export NDK_HOME="${NDK_HOME:-${ANDROID_HOME:-$ANDROID_SDK_ROOT}/ndk/27.2.12479018}"
echo "NDK: $NDK_HOME"
ls "$NDK_HOME" >/dev/null

npx tauri android init --ci
npx tauri icon src-tauri/icons/icon.png
python3 scripts/android-prepare.py src-tauri/gen/android
npx tauri android build --apk --target aarch64 --ci

APK=$(find src-tauri/gen/android/app/build/outputs/apk -name '*release-unsigned.apk' | head -n 1)
echo "imzasız APK: $APK"
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -n 1)

if [ -n "${ANDROID_KEYSTORE:-}" ] && [ -n "${ANDROID_KEYSTORE_PASSWORD:-}" ]; then
  echo "$ANDROID_KEYSTORE" | base64 -d > ks.p12
  export KS_PASS="$ANDROID_KEYSTORE_PASSWORD"
else
  echo "::warning::ANDROID_KEYSTORE yok; APK geçici anahtarla imzalanıyor. Telefonda güncellemek için eski uygulamayı silmek gerekir."
  export KS_PASS="gecici-$(date +%s)"
  keytool -genkeypair -storetype PKCS12 -keystore ks.p12 -alias rustsync -keyalg RSA -keysize 2048 -validity 3650 \
    -storepass "$KS_PASS" -keypass "$KS_PASS" -dname "CN=RustSync" >/dev/null
fi
"$BT/zipalign" -p -f 4 "$APK" aligned.apk
"$BT/apksigner" sign --ks ks.p12 --ks-type PKCS12 --ks-pass env:KS_PASS --out RustSync-Android.apk aligned.apk
"$BT/apksigner" verify --print-certs RustSync-Android.apk | head -n 3

# Uzaktan kontrol eki: aynı anahtarla imzalanmalı, ana uygulama sadece aynı imzalı eke dokunuş veriyor.
(cd src-tauri/gen/android && ./gradlew :kontrol:assembleRelease --no-daemon -q)
EK=$(find src-tauri/gen/android/kontrol/build/outputs/apk -name '*release-unsigned.apk' | head -n 1)
"$BT/zipalign" -p -f 4 "$EK" aligned-ek.apk
"$BT/apksigner" sign --ks ks.p12 --ks-type PKCS12 --ks-pass env:KS_PASS --out RustSync-Kontrol.apk aligned-ek.apk
rm -f ks.p12 aligned.apk aligned-ek.apk
"$BT/aapt" dump badging RustSync-Kontrol.apk | grep -E "^(package|uses-permission)" || true
# İzinler ve en düşük Android sürümü (günlükte görünsün)
"$BT/aapt" dump badging RustSync-Android.apk | grep -E "^(package|sdkVersion|targetSdkVersion|uses-permission|native-code)" || true
ls -la RustSync-Android.apk RustSync-Kontrol.apk
