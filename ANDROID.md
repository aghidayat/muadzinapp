# Azan for Android (Tauri)

APK release (arm64): `build/android/Azan-android-arm64-v<VERSI>.apk` — package `com.muadzinapp`, ~9,7 MiB.
AAB release (arm64): `build/android/Azan-android-arm64-v<VERSI>.aab` — ~6,2 MiB, untuk upload/testing Play Store.
Install: kirim file ke HP lalu tap, atau `adb install build/android/Azan-android-arm64-v<VERSI>.apk`.
Setelah install, **buka aplikasi sekali**: izinkan notifikasi bila
diminta, dan service standby "Azan aktif" akan tampil di notification shade.

## Notifikasi & suara azan (background)

Berbunyi walau aplikasi ditutup dan layar mati — mekanisme native Android,
bukan WebView:

1. Rust menulis `jadwal30.json` (jadwal 60 hari) di `dataDir` aplikasi setiap
   aplikasi dibuka / ganti hari.
2. `AzanScheduler.kt` (di `app/src/main/java/com/muadzinapp/`) membaca file itu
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

- `app/src/main/java/com/muadzinapp/AzanScheduler.kt` — AlarmManager + baca jadwal
- `app/src/main/java/com/muadzinapp/AzanReceiver.kt` — receiver alarm/boot + fallback notifikasi bersuara
- `app/src/main/java/com/muadzinapp/AzanService.kt` — foreground service standby + pemutar azan
- `app/src/main/java/com/muadzinapp/MainActivity.kt` — mulai scheduler + service standby + minta izin notifikasi + ekstrak 2 suara default dari `res/raw/` ke `sounds/`
- `app/src/main/AndroidManifest.xml` — permission, service, receiver
- `app/src/main/res/raw/subuh.mp3`, `umum.mp3` — sumber MediaPlayer native

## Build ulang

```bash
npm run build:android
```

AAB universal semua ABI + auto-bump versi untuk rilis Play Store:

```bash
./scripts/build-android-aab-universal.sh          # versionCode +1 saja
./scripts/build-android-aab-universal.sh patch    # version + patch, versionCode +1
./scripts/build-android-aab-universal.sh minor    # version + minor (patch reset)
./scripts/build-android-aab-universal.sh major    # version + major (minor/patch reset)
# atau: npm run build:aab-universal
```

Script menaikkan `versionCode` tiap jalan dan `version` sesuai argumen secara
serentak di `tauri.conf.json` (+ `bundle.android.versionCode`), `Cargo.toml`,
dan `tauri.properties`, lalu build `--aab` semua target, buang `proguard.map`,
dan sign. Hasil: `build/android/Azan-android-universal-v<VERSI>.aab`, berdampingan dengan salinan release notes. Bump terjadi
sebelum build — nomor yang terpakai karena build gagal aman (lompat boleh,
duplikat tidak).

Kedua script build otomatis menjalankan `scripts/generate-release-notes.sh`
(juga bisa manual: `npm run release-notes`) yang menulis deskripsi release
`release-notes/v<VERSI>.md` + `.txt` (feat/fix saja, untuk "What's new" Play
Console) dari subject commit sejak tag terakhir, digroup per type
Conventional Commits. Format commit diatur skill `commit`
(`.opencode/skills/commit/SKILL.md`): commit perubahan demi perubahan dengan
`<type>(<scope>): <subject>` agar bullet release notes bersih; perubahan yang
belum di-commit dicantumkan sebagai fallback. Beri `git tag v<VERSI>` setelah
rilis agar generate berikutnya mulai dari titik itu.

Troubleshooting “perangkat tidak kompatibel dengan versi ini” di halaman
Play Store: template Tauri memasang
`<uses-feature android:name="android.software.leanback" android:required="true"/>`
di `AndroidManifest.xml`, sehingga Play menyaring keluar semua HP non-TV
(emulator biasanya punya fitur leanback, jadi install lokal lolos). Sudah
dihapus total dari manifest (elemen `uses-feature`, kategori
`LEANBACK_LAUNCHER`, atribut `android:banner`) — bila `tauri android init`
me-regenerasi manifest, hapus kembali ketiganya.

Script `scripts/build-android.sh` mengatur semua env (JDK 17 dipaksa —
`JAVA_HOME` shell bisa terisi Java 11 dari jenv), lalu menjalankan
`tauri android build --target aarch64 --apk --aab --ci`, zipalign + sign APK,
buang `proguard.map` dari AAB, dan sign AAB. Hasil di `build/android/`:
`Azan-android-arm64-v<VERSI>.apk` (~9,7 MiB) dan `Azan-android-arm64-v<VERSI>.aab` (~6,2 MiB),
berdampingan dengan salinan release notes `v<VERSI>.md/.txt`.

Ukuran kecil didapat dari: profil release Cargo (`strip`, LTO fat,
`opt-level = "s"`, panic abort), hanya 2 suara default lean mono 48 kbps
(`assets/default-sounds/` untuk desktop; di Android binary tidak menanam mp3 —
`MainActivity` mengekstrak `res/raw/` ke `sounds/`), varian suara lain tidak
dibundel (disimpan di `assets/extra-sounds/`; pengguna upload manual lewat
Pengaturan), dan background JPG dikompres 1080px.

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
