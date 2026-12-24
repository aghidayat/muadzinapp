#!/usr/bin/env bash
# Build APK + AAB arm64-v8a saja, di-zipalign, ditandatangani.
# Binary di-strip via profil release Cargo.toml agar ukuran <10 MB.
# Hasil: Azan-android-arm64-v<VERSI>.apk + .aab di build/android/,
# berdampingan dengan salinan release-notes/v<VERSI>.md/.txt.
set -euo pipefail
cd "$(dirname "$0")/.."

# Paksa JDK 17: JAVA_HOME shell bisa terisi Java 11 (jenv), Gradle butuh 17+.
if [ -d /Library/Java/JavaVirtualMachines/jdk-17.jdk/Contents/Home ]; then
  export JAVA_HOME=/Library/Java/JavaVirtualMachines/jdk-17.jdk/Contents/Home
else
  export JAVA_HOME=$(/usr/libexec/java_home -v 17)
fi
export PATH="$JAVA_HOME/bin:$PATH"
(cd src-tauri/gen/android && ./gradlew --stop >/dev/null 2>&1 || true)
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
if [ -z "${NDK_HOME:-}" ]; then
  if [ -d "$ANDROID_HOME/ndk/27.1.12297006" ]; then
    export NDK_HOME="$ANDROID_HOME/ndk/27.1.12297006"
  else
    export NDK_HOME=$(ls -d "$ANDROID_HOME"/ndk/*/ | sort -V | tail -1)
  fi
fi
case ":$PATH:" in *":$HOME/.cargo/bin:"*) ;; *) export PATH="$HOME/.cargo/bin:$PATH" ;; esac

KS_PASS="${AZAN_KEYSTORE_PASS:-azan1234}"
KEY_PASS="${AZAN_KEY_PASS:-azan1234}"
VERSION=$(python3 -c "import json;print(json.load(open('src-tauri/tauri.conf.json'))['version'])")
OUT="${OUT:-$PWD/build/android/Azan-android-arm64-v$VERSION.apk}"
mkdir -p "$(dirname "$OUT")"
UNSIGNED="src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk"

rustup target add aarch64-linux-android
npx tauri android build --target aarch64 --apk --aab --ci

if [ ! -f "$UNSIGNED" ]; then
  UNSIGNED="src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk"
fi
test -f "$UNSIGNED"

BUILD_TOOLS=$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1)
"$BUILD_TOOLS/zipalign" -f -p 4 "$UNSIGNED" "$UNSIGNED.aligned.apk"
"$BUILD_TOOLS/apksigner" sign \
  --ks azan-release.keystore --ks-pass "pass:$KS_PASS" --key-pass "pass:$KEY_PASS" \
  --out "$OUT" "$UNSIGNED.aligned.apk"
rm -f "$UNSIGNED.aligned.apk"
"$BUILD_TOOLS/apksigner" verify "$OUT"

UNSIGNED_AAB="src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab"
test -f "$UNSIGNED_AAB"
# Buang proguard.map (±1 MB) dari bundle sebelum signing; tidak diperlukan Play.
zip -q -d "$UNSIGNED_AAB" 'BUNDLE-METADATA/com.android.tools.build.obfuscation/*' 2>/dev/null || true
AAB_OUT="${AAB_OUT:-$PWD/build/android/Azan-android-arm64-v$VERSION.aab}"
mkdir -p "$(dirname "$AAB_OUT")"
if "$BUILD_TOOLS/apksigner" sign \
  --ks azan-release.keystore --ks-pass "pass:$KS_PASS" --key-pass "pass:$KEY_PASS" \
  --out "$AAB_OUT" "$UNSIGNED_AAB" 2>/dev/null; then
  "$BUILD_TOOLS/apksigner" verify "$AAB_OUT"
else
  jarsigner -keystore azan-release.keystore -storepass "$KS_PASS" -keypass "$KEY_PASS" \
    -sigalg SHA256withRSA -digestalg SHA-256 \
    -signedjar "$AAB_OUT" "$UNSIGNED_AAB" azan >/dev/null
  jarsigner -verify "$AAB_OUT" >/dev/null
fi

# Release notes dari commit sejak tag terakhir (skill `commit`).
sh scripts/generate-release-notes.sh
cp "release-notes/v$VERSION.md" "release-notes/v$VERSION.txt" build/android/

echo
echo "APK arm64 siap install:"
echo "$OUT"
ls -lh "$OUT"
echo
echo "AAB arm64 siap upload/testing Play Store:"
echo "$AAB_OUT"
ls -lh "$AAB_OUT"
echo
echo "Release notes (salinan di build/android/):"
ls -lh "build/android/v$VERSION.md" "build/android/v$VERSION.txt"
