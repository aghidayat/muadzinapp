# Muadzin App — Release ke Google Play

Package name / Application ID: **`com.muadzinapp`**
Nama tampilan: **Muadzin App**
Versi saat ini: `0.1.0` (versionCode `1000`)

---

## 1. Status penandatanganan (sudah siap)

| Item | Nilai |
|---|---|
| Keystore | `azan-release.keystore` (root proyek) |
| Alias | `azan` |
| Password | `azan1234` (**ganti sebelum keystore dipakai produksi** — lihat §2) |
| CN | Adi Gunawan Hidayat, Bandung, ID |
| SHA-256 | `91:F0:F5:B1:01:A3:42:38:88:EA:CF:F6:36:ED:34:BE:D8:B6:DF:25:80:37:AA:67:44:52:A1:05:E8:B9:3A:9D` |
| Berlaku sampai | 28 April 2054 (±27 tahun — memenuhi syarat Play) |

Signing sudah dirangkai ke Gradle: `src-tauri/gen/android/keystore.properties`
(berisi path + password, **jangan di-commit**) dibaca oleh
`app/build.gradle.kts`, sehingga `npx tauri android build ... --aab --ci`
menghasilkan **AAB yang sudah ditandatangani** tanpa `apksigner` manual.

⚠️ **Kunci upload vs kunci app**: Google Play App Signing akan menandatangani
ulang dengan kunci milik Google; keystore ini berfungsi sebagai **upload key**.
Simpan `azan-release.keystore` + passwordnya secara permanen — hilang = tidak
bisa update app (kecuali minta reset upload key ke Google).

## 2. Ganti password keystore (disarankan sebelum upload pertama)

```bash
keytool -storepasswd -keystore azan-release.keystore -storepass azan1234 -new <PASSWORD_BARU>
keytool -keypasswd -keystore azan-release.keystore -alias azan -storepass <PASSWORD_BARU> -keypass azan1234 -new <PASSWORD_BARU>
```
Lalu perbarui `keystore.properties`.

## 3. Build AAB untuk Play

Butuh JDK 17, Android SDK + NDK (lihat ANDROID.md):

```bash
cd ~/Downloads/sites/azan
export JAVA_HOME=/Library/Java/JavaVirtualMachines/jdk-17.jdk/Contents/Home
export ANDROID_HOME=$HOME/Library/Android/sdk
export NDK_HOME=$ANDROID_HOME/ndk/27.1.12297006

# Naikkan versi dulu di src-tauri/tauri.conf.json ("version"),
# lalu (versionCode naik otomatis: 0.1.1 -> 1001, dst.):
npx tauri android build --target aarch64 --target x86_64 --aab --apk --ci
```

Kompatibilitas 16 KB page size: **sudah lolos** (Des 2026). Diperbaiki lewat
`.cargo/config.toml` — rustflags harus berbentuk
`-C link-arg=-Wl,-z,max-page-size=16384` (bukan `-Wl,...` polos, itu dibaca
rustc sebagai flag lint). Terverifikasi: semua PT_LOAD `p_align=0x4000` dan
`vaddr ≡ offset (mod 16KB)` di arm64+x86_64, `zipalign -c -P 16` lolos, dan
install bersih di emulator 16KB tanpa dialog kompatibilitas.

Hasil (sudah ditandatangani):
- AAB: `src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab`
- APK: `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk`

Salinan siap upload: `MuadzinApp-release.aab`, `MuadzinApp-release.apk`.

Catatan versionCode: Tauri menghitung `versionCode = minor*1000 + patch*10?`
dari field `version` (0.1.0 → 1000). Syarat Play: setiap update **versionCode
harus lebih besar** dari sebelumnya — cukup naikkan `version` di
`tauri.conf.json`.

## 4. Checklist upload ke Play Console

1. Buat aplikasi di [Play Console](https://play.google.com/console) →
   **Create app** (nama: *Muadzin App*, default language: Indonesia, app/program).
2. **Internal testing** dulu (track tertutup) sebelum naik ke production.
3. **Store listing**: isi dari §5 di bawah.
4. **App content** (Policy → App content) — jawaban yang dipakai app ini:
   - **Ads**: tidak ada iklan.
   - **Content rating**: isi kuesioner → hasilnya **Everyone / 3+** (tanpa konten sensitif).
   - **Target audience**: 13+ (jangan menarget anak <13 — hindari kewajiban Families policy).
   - **Data safety**: app tidak mengumpulkan & tidak membagikan data; jadwal
     salat dihitung lokal di perangkat; lokasi **tidak** dikirim ke server
     (koordinat Bandung dikodekan statis di app). Tidak ada fitur login.
   - **Permissions** yang dideklarasikan manifest (harus dijelaskan bila diminta):
     `POST_NOTIFICATIONS`, `SCHEDULE_EXACT_ALARM`/`USE_EXACT_ALARM`,
     `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `RECEIVE_BOOT_COMPLETED`, `WAKE_LOCK`,
     `MODIFY_AUDIO_SETTINGS`, `INTERNET`.
     - Justifikasi **exact alarm** (wajib bila Play meminta): alarm azan adalah
       fitur inti pemberitahuan waktu salat yang harus berbunyi tepat waktu
       walau app ditutup/layar mati; `USE_EXACT_ALARM` diperbolehkan untuk app
       alarm/jam — kategori yang persis seperti ini.
     - Justifikasi **foreground service mediaPlayback**: memutar suara azan
       dari AlarmManager saat layar mati; notifikasi selalu tampil dengan
       tombol Stop.
   - **Government apps**: bukan.
5. **Upload AAB** ke track Internal testing → review (biasanya <24 jam untuk
   internal; produksi bisa beberapa hari).
6. Setelah lolos internal test & tampil wajar di perangkat uji → ajukan
   **production**.

## 5. Isian Store Listing (siap salin)

**Nama aplikasi (30 karakter maks):**
```
Muadzin App - Jadwal Salat & Azan
```
(41 karakter — jika ditolak, pakai `Muadzin App: Jadwal & Azan`)

**Ringkasan singkat (80 karakter maks):**
```
Jadwal salat akurat, countdown azan, pengingat adzan otomatis berbunyi.
```

**Deskripsi lengkap:**
```
Muadzin App membantu Anda menjaga waktu salat setiap hari. Jadwal salat
dihitung offline langsung di perangkat, tampil dalam satu layar sederhana
bersuai-suasana: jam besar, hitung mundur menuju azan berikutnya, dan jadwal
lengkap Subuh hingga Isya.

FITUR UTAMA
• Jadwal salat harian (Subuh, Terbit, Zuhur, Asar, Maghrib, Isya) — metode
  Singapore ≈ Kemenag, asar Hanafi
• Countdown azan terdekat sampai detik
• Tanggal Hijriyah otomatis (kalender Umm al-Qura)
• Azan otomatis berbunyi tepat waktu walau aplikasi ditutup dan layar mati
  (alarm native, tahan OEM membunuh background)
• Suara azan berbeda untuk Subuh dan waktu umum
• Upload suara azan sendiri (mp3/m4a/wav/aac) dan pilih muadzin favorit
• Latar belakang Masjid Nabawi (kubah hijau) dan Masjidil Haram yang berganti
  otomatis, palet warna mengikuti latar
• Tema gelap, terang, dan ikut sistem
• Kalender jadwal 30 hari ke depan
• Notifikasi dengan tombol Stop bila azan perlu dihentikan

TANPA IKLAN, TANPA AKUN
Tidak ada iklan, tidak ada pelacakan, tidak perlu daftar. Semua dihitung
lokal di perangkat Anda.

COCOK UNTUK
Salat harian di rumah, kantor, atau perjalanan — penguat kedisiplinan waktu
salat untuk pribadi dan keluarga.

Kata kunci: jadwal salat, waktu salat, adzan, azan, pengingat salat, alarm
masjid, kalender hijriyah, muadzin, mushaf waktu sholat.
```

**Kategori**: Lifestyle (primer) · Books & Reference (sekunder bila diminta)
**Tag**: prayer times, qibla-free, offline, alarm

### Detail teknis listing
| Kolom | Nilai |
|---|---|
| Application type | Aplikasi (bukan game) |
| Free / Paid | Gratis |
| Contains ads | Tidak |
| In-app purchases | Tidak |
| Email kontak | (isi email Anda — wajib) |
| Phone | opsional |
| Privacy policy URL | **wajib** — lihat §6 |
| Countries | pilih sendiri (Indonesia minimum) |

## 6. Kebijakan privasi (PRASYARAT — Play menolak tanpa ini)

Halaman statisnya sudah ada di `web/privacy-policy.html` (landing page di `web/index.html`).
Publish folder `web/` (GitHub Pages / Notion publik), isinya kira-kira:
```
Muadzin App tidak mengumpulkan, menyimpan, atau membagikan data pribadi apa
pun. Jadwal salat dihitung sepenuhnya di perangkat; aplikasi tidak mengirim
lokasi atau data lain ke server mana pun. File suara yang Anda unggah hanya
disimpan di penyimpanan lokal perangkat dan tidak pernah dikirim keluar.
```
Tempel URL-nya di Play Console → App content → Privacy policy.

## 7. Aset grafis yang harus disiapkan

| Aset | Spesifikasi | Sumber cepat |
|---|---|---|
| Ikon app 512×512 PNG | 512×512 | `src-tauri/icons/128x128@2x.png` diperbesar / export ulang |
| Screenshot minimum 2 | rasio 16:9 atau 9:16, min 320px sisi pendek | screenshot app Android berjalan (Home & Pengaturan) |
| Featured graphic 1024×500 | 1024×500 JPG/PNG | komposisi bg-madinah.jpg + teks "Muadzin App" |
| Video (opsional) | YouTube URL | screen record emulator |

## 8. Perbedaan penting Azan (lama) vs Muadzin App (ini)

`com.adi.azan` lama **tidak bisa di-upgrade langsung** jadi `com.muadzinapp`
— Android menganggapnya dua aplikasi berbeda. HP yang sudah memasang Azan
harus install baru (data suara kustom perlu diunggah ulang dari dalam app).
Keystore yang sama boleh dipakai untuk keduanya.

## 9. Keamanan — JANGAN di-commit / dibagikan

- `azan-release.keystore`
- `src-tauri/gen/android/keystore.properties`
- Password di dokumen ini setelah diganti
