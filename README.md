# Azan Scheduler (macOS)

Aplikasi desktop Tauri: jadwal sholat WIB + suara azan otomatis di background.

Android: APK di `build/android/Azan-android-arm64-v<VERSI>.apk` (notifikasi + suara azan background
via AlarmManager). Detail di [ANDROID.md](ANDROID.md).

## Pakai
- Buka `build/macos/Azan.app` (atau otomatis saat login via LaunchAgent `com.adi.azan.app`).
- Jadwal tampil di window: Subuh, Terbit, Zuhur, Asar, Maghrib, Isya.
- Saat masuk waktu azan: suara `subuh.mp3` (Subuh) / `umum.mp3` (lainnya) diputar otomatis.
- Tombol **Stop azan** mematikan suara yang sedang berbunyi.
- Tombol **Test suara** memutar `umum.mp3` sebentar.

## Detail
- Lokasi: deteksi otomatis via ipapi.co saat app start, fallback Jakarta. Pindah kota → restart app.
- Metode: Singapore (hya-engine) + Asar Hanafi + Fajr −4 menit — pendekatan Kemenag RI (preset Kemenag tidak ada di library). Sesuaikan `params.adjustments` di `src-tauri/src/lib.rs` bila perlu.
- Suara via `afplay` (bawaan macOS). Ganti mp3: replace `subuh.mp3`/`umum.mp3` di folder ini.
- Jadwal hari ini ditulis ke `data/jadwal.json` oleh app.

## Build ulang
```bash
cd ~/azan && npx tauri build --debug
cp -R src-tauri/target/debug/bundle/macos/Azan.app ~/azan/build/macos/Azan.app
```

## LaunchAgent (auto-start saat login)
- Matikan: `launchctl unload ~/Library/LaunchAgents/com.adi.azan.app.plist`
- Nyalakan: `launchctl load ~/Library/LaunchAgents/com.adi.azan.app.plist`

## Lama (tidak dipakai lagi)
`azan.mjs` + `com.adi.azan.plist` = scheduler Node sebelumnya, sudah dimatikan. `stop-azan.command` masih berfungsi (`pkill afplay`).
