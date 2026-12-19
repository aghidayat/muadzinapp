# Azan for Android (Tauri)

APK release (arm64): `Azan-android-arm64.apk` — package `com.adi.azan`, ~22 MB.
Install: kirim file ke HP lalu tap, atau `adb install Azan-android-arm64.apk`.
Setelah install, **buka aplikasi sekali**: izinkan notifikasi bila
diminta, dan service standby "Azan aktif" akan tampil di notification shade.

## Notifikasi & suara azan (background)

Berbunyi walau aplikasi ditutup dan layar mati — mekanisme native Android,
bukan WebView:

1. Rust menulis `jadwal30.json` (jadwal 60 hari) di `dataDir` aplikasi setiap
   aplikasi dibuka / ganti hari.
2. `AzanScheduler.kt` (di `app/src/main/java/com/adi/azan/`) membaca file itu
   dan menjadwalkan **AlarmManager exact** 7 hari ke depan (digulung terus
   setiap alarm berbunyi; `BootReceiver` menjadwalkan ulang setelah reboot).
3. Saat waktu salat tiba, `AzanReceiver` menjalankan `AzanService`
   (foreground service type `mediaPlayback`): notifikasi **"Waktu Maghrib"**
   + suara mp3 via MediaPlayer stream ALARM (`subuh.mp3` khusus Subuh,
   selain itu suara aktif dari `sounds/` atau default `umum.mp3` yang ada di
   `res/raw/`). Tombol **Stop** di notifikasi menghentikan suara.
4. **Service standby**: saat aplikasi terlihat, `AzanService` juga dimulai
   dalam mode standby (notifikasi "Azan aktif — Berikutnya …"). Selain
   informatif, ini memberi kapabilitas *while-in-use* yang disyaratkan
   **Android 17 background audio hardening** untuk playback dari background —
   terbukti lolos mode strict hardening (`cmd audio set-hardening enable`)
   di emulator: tidak ada log bloking dan gain track normal. Service ini
   juga menjaga proses tetap hidup sehingga file jadwal selalu baru.

Volume: `AzanService` memakai `LoudnessEnhancer` (+6 dB, di-clamp ke
kemampuan perangkat) + audio focus stream ALARM + volume player maksimal,
jadi suara tidak ikut kecil hanya karena stream terduking aplikasi lain.
Salinan Android `subuh.mp3` (di `ui/` dan `res/raw/`) dinormalisasi ke
±13 LUFS — file aslinya hanya -21.8 LUFS vs `umum.mp3` -11.8 LUFS; file
di folder root (untuk macOS) tidak diubah. Tetap berlaku: output akhir
tetap dikali volume **Alarm** di Settings HP, naikkan itu bila azan masih
terasa pelan di perangkat tertentu.

Izin yang dipakai: `POST_NOTIFICATIONS`, `MODIFY_AUDIO_SETTINGS`
(untuk LoudnessEnhancer), `USE_EXACT_ALARM` +
`SCHEDULE_EXACT_ALARM`, `FOREGROUND_SERVICE(_MEDIA_PLAYBACK)`,
`RECEIVE_BOOT_COMPLETED`, `WAKE_LOCK`. Exact alarm otomatis aktif karena
`USE_EXACT_ALARM`.

Tips keandalan di HP tertentu (Xiaomi/Oppo/Vivo/Samsung): izinkan aplikasi
bekerja di background / baterai "Unrestricted" di Settings, karena OEM
tersebut sering membunuh service. Alarm exact sendiri tetap dikirim sistem
walau app mati; yang rentan dibunuh OEM adalah service standby-nya.

Desktop (macOS) tidak berubah: tetap `afplay` + dialog `osascript`, dan di
Android pemutaran terjadwal lewat WebView dimatikan (native yang menangani,
supaya tidak dobel). Tombol Test suara di UI tetap memutar lewat WebView
saat aplikasi terbuka.

## File native Android (JANGAN dihapus)

Di `src-tauri/gen/android/` ada kode buatan sendiri yang tidak digenerate
Tauri dan akan hilang bila `tauri android init` dijalankan ulang:

- `app/src/main/java/com/adi/azan/AzanScheduler.kt` — AlarmManager + baca jadwal
- `app/src/main/java/com/adi/azan/AzanReceiver.kt` — receiver alarm/boot + fallback notifikasi bersuara
- `app/src/main/java/com/adi/azan/AzanService.kt` — foreground service standby + pemutar azan
- `app/src/main/java/com/adi/azan/MainActivity.kt` — mulai scheduler + service standby + minta izin notifikasi
- `app/src/main/AndroidManifest.xml` — permission, service, receiver
- `app/src/main/res/raw/subuh.mp3`, `umum.mp3` — sumber MediaPlayer native

## Build ulang

Butuh JDK 17, Android SDK + NDK, target Rust `aarch64-linux-android`:

```bash
cd ~/Downloads/sites/azan
export JAVA_HOME=/Library/Java/JavaVirtualMachines/jdk-17.jdk/Contents/Home
export ANDROID_HOME=$HOME/Library/Android/sdk
export NDK_HOME=$ANDROID_HOME/ndk/27.1.12297006

# APK debug (langsung bisa di-install, ~260 MB):
npx tauri android build --debug --target aarch64 --apk --ci

# APK release (~22 MB), lalu tanda tangani:
npx tauri android build --target aarch64 --apk --ci
$ANDROID_HOME/build-tools/35.0.0/apksigner sign \
  --ks azan-release.keystore --ks-pass pass:azan1234 --key-pass pass:azan1234 \
  --out Azan-android-arm64.apk \
  src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
```

`package.json` wajib punya script `"tauri": "tauri"` — plugin Gradle
memanggilnya (`npm run tauri ...`) saat build Rust.

### Uji background di emulator

1. Boot AVD, `adb install` APK debug (debuggable → bisa `run-as`).
2. Jadwalkan azan ~1 menit lagi: tulis `jadwal30.json` berisi satu salat
   dengan `minutes` = menit WIB target, `chmod 444` (agar Rust tidak
   menimpanya), force-stop, buka app, HOME, kunci layar (`keyevent 26`).
3. Bukti hijau: `dumpsys notification --noredact` memuat `Waktu <salat>`,
   track di `dumpsys media.audio_flinger` gain bukan `-inf`, dan tidak ada
   log `AudioHardening ... muted` (uji juga dengan
   `cmd audio set-hardening enable` untuk mode strict Android 17).

## Signing

- Keystore: `azan-release.keystore`, alias `azan`, password `azan1234`
  (simpan keystore ini — update APK berikutnya harus ditandatangani
  keystore yang sama agar bisa di-install menimpa versi lama).
