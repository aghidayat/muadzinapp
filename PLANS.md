# PLANS.md — Roadmap Muadzin App

Package: `com.muadzinapp` · v0.1.0
Legenda: [x] sudah ada · [ ] belum · ◐ ada sebagian

## MVP

### P1 — inti aplikasi

- [x] **Prayer times** — jadwal 6 waktu (Subuh–Isya) dihitung offline via
  engine adhan/astronomis lokal, metode Singapore ≈ Kemenag, asar Hanafi.

- [x] **Offline first** — tanpa server: jadwal dihitung di perangkat, tanpa
  akun, tanpa pelacakan. Satu-satunya fitur butuh jaringan adalah apapun
  yang nanti masuk fase "next".

- [x] **Countdown next adzan** — hitung mundur azan terdekat sampai detik,
  highlight chip waktu berikutnya, auto-refresh ganti hari.

- [x] **Informasi tanggal & jam saat ini** — jam besar dengan detik emas,
  tanggal Masehi + Hijriyah (Umm al-Qura) di header.

### P2 — kelengkapan tampilan

- [x] **Kalender Masehi & Hijriyah** — Masehi tampil harian + tabel 30 hari;
  Hijriyah tampil di header (per bulan Hijriyah penuh: belum).

- [x] **Pilihan background / slides** — 3 foto gratis (Madinah, Makkah,
  Aqsha) slideshow crossfade + palet warna ikut latar, tema terang/gelap/sistem.

### P3 — audio

- ◐ **3 list suara adzan** — sudah ada: bundel default umum.mp3 & subuh.mp3
  + pilih/upload dari folder `sounds/`. Kurang: kurasi 3 suara muadzin pilihan
  yang dibundel agar pilihan tersedia tanpa upload.

## Next (urut prioritas)

### P4 — konten & akun (fondasi monetisasi)

- [ ] **Otentikasi / daftar** — akun user (email/OAuth) sebagai prasyarat
  upload, rating, dan favorit.

- [ ] **Record suara azan sendiri + echo otomatis** — rekam langsung di app,
  effect echo/reverb otomatis, hasil bisa dipakai lokal tanpa upload.

- [ ] **Subs plan: upload & publish suara azan** — langganan membuka fitur
  unggah & publikasikan rekaman ke katalog publik.

### P5 — komunitas

- [ ] **Rate azan sound orang lain** — penilaian (bintang) suara di katalog.

- [ ] **Claim suara azan** — klaim kepemilikan rekaman (bukti muadzin asli).

- [ ] **Favorite muazin** — ikuti/masukkan muadzin ke daftar favorit.

- [ ] **Likes** — suka suara azan; agregat jadi popularitas katalog.
