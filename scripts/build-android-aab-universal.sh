#!/bin/sh
# Build AAB universal (semua ABI) untuk Play Store, dengan auto-bump versi.
#
# Pakai:
#   ./scripts/build-android-aab-universal.sh            # versionCode +1 saja
#   ./scripts/build-android-aab-universal.sh patch      # + patch, versionCode +1
#   ./scripts/build-android-aab-universal.sh minor      # + minor (patch reset)
#   ./scripts/build-android-aab-universal.sh major      # + major (minor/patch reset)
#
# Diubah konsisten: src-tauri/tauri.conf.json (version + bundle.android.versionCode),
# src-tauri/Cargo.toml (package.version), gen/android/app/tauri.properties.
# Bump dilakukan SEBELUM build; bila build gagal, nomor sudah terpakai — tidak apa,
# Play Store hanya menolak versionCode duplikat, bukan yang lompat.
# Hasil: Azan-android-universal-v<VERSI>.aab di build/android/ (proguard.map dibuang, signed),
# berdampingan dengan salinan release-notes/v<VERSI>.md/.txt.
set -eu
cd "$(dirname "$0")/.."

BUMP="${1:-none}"
if [ $# -gt 1 ]; then
  echo "Pakai: $0 [major|minor|patch]" >&2
  exit 2
fi
case "$BUMP" in
  major|minor|patch|none) ;;
  *) echo "Argumen tidak dikenal: $BUMP (pakai major|minor|patch)" >&2; exit 2 ;;
esac

# --- Bump versi (python3 bawaan macOS) -------------------------------------
eval "$(python3 - "$BUMP" <<'PY'
import json, re, sys

mode = sys.argv[1]
conf_path = 'src-tauri/tauri.conf.json'
cargo_path = 'src-tauri/Cargo.toml'
props_path = 'src-tauri/gen/android/app/tauri.properties'

conf = json.load(open(conf_path))
parts = [int(x) for x in conf['version'].split('-')[0].split('.')]
if len(parts) != 3:
    sys.exit(f"Versi tidak dikenal: {conf['version']}")
major, minor, patch = parts
if mode == 'major':
    major, minor, patch = major + 1, 0, 0
elif mode == 'minor':
    minor, patch = minor + 1, 0
elif mode == 'patch':
    patch += 1
new_version = f"{major}.{minor}.{patch}"

android = conf.setdefault('bundle', {}).setdefault('android', {})
code = android.get('versionCode')
if code is None:  # belum diset di conf: ambil dari tauri.properties terakhir
    m = re.search(r'tauri\.android\.versionCode=(\d+)',
                  open(props_path).read())
    code = int(m.group(1)) if m else 1
code += 1

conf['version'] = new_version
android['versionCode'] = code
with open(conf_path, 'w') as f:
    json.dump(conf, f, indent=2)
    f.write('\n')

cargo = open(cargo_path).read()
cargo, n = re.subn(r'^version = "[^"]+"', f'version = "{new_version}"',
                   cargo, count=1, flags=re.M)
assert n == 1, 'package.version tidak ditemukan di Cargo.toml'
open(cargo_path, 'w').write(cargo)

props = open(props_path).read()
for key, val in (('tauri.android.versionName', new_version),
                 ('tauri.android.versionCode', str(code))):
    if re.search(rf'^{re.escape(key)}=', props, flags=re.M):
        props = re.sub(rf'^{re.escape(key)}=.*$', f'{key}={val}',
                       props, flags=re.M)
    else:
        props += f'{key}={val}\n'
open(props_path, 'w').write(props)

print(f"NEW_VERSION={new_version}")
print(f"NEW_CODE={code}")
PY
)"
echo "Versi baru: $NEW_VERSION (versionCode $NEW_CODE, bump: $BUMP)"

# Release notes dari commit sejak tag terakhir (skill `commit`).
sh scripts/generate-release-notes.sh "$NEW_VERSION" "$NEW_CODE"

# --- Env (sama seperti scripts/build-android.sh) ---------------------------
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

# --- Build AAB universal (semua target, tanpa --apk) ------------------------
rustup target add aarch64-linux-android armv7-linux-androideabi \
  i686-linux-android x86_64-linux-android
npx tauri android build --aab --ci

UNSIGNED_AAB="src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab"
test -f "$UNSIGNED_AAB"
# Buang proguard.map (±1 MB) dari bundle sebelum signing; tidak diperlukan Play.
zip -q -d "$UNSIGNED_AAB" 'BUNDLE-METADATA/com.android.tools.build.obfuscation/*' 2>/dev/null || true

AAB_OUT="${AAB_OUT:-$PWD/build/android/Azan-android-universal-v$NEW_VERSION.aab}"
mkdir -p "$(dirname "$AAB_OUT")"
rm -f "$AAB_OUT"
BUILD_TOOLS=$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1)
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

cp "release-notes/v$NEW_VERSION.md" "release-notes/v$NEW_VERSION.txt" build/android/

echo
echo "AAB universal v$NEW_VERSION (versionCode $NEW_CODE) siap upload/testing Play Store:"
echo "$AAB_OUT"
ls -lh "$AAB_OUT"
echo
echo "Release notes (salinan di build/android/):"
ls -lh "build/android/v$NEW_VERSION.md" "build/android/v$NEW_VERSION.txt"
