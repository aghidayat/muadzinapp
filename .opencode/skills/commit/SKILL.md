---
name: commit
description: Commit perubahan dengan Conventional Commits agar release notes ter-generate otomatis dari riwayat commit. Gunakan saat commit perubahan, menulis pesan commit, atau menyiapkan rilis dan tag.
---

# Commit

Satu commit = satu perubahan logis, dengan pesan yang bisa dibaca mesin
(`scripts/generate-release-notes.sh` meng-group subject per type menjadi
seksi release notes) dan manusia enam bulan lagi.

## Format

```
<type>(<scope>): <subject imperatif>

<body: kenapa perubahan ini dibuat, wrap 72 kolom>

<footer: BREAKING CHANGE / referensi issue, bila ada>
```

- Subject ≤ 72 karakter, imperatif, huruf kecil di awal, tanpa titik akhir.
  "tambah kompas kiblat", bukan "menambahkan kompas" atau "update".
- Scope = area singkat (`ui`, `api`, `db`, `build`, `deps`, `docs`,
  `release`); kosongkan bila perubahan lintas area.
- Breaking change: beri `!` setelah type/scope (`feat(api)!: ...`) dan
  footer `BREAKING CHANGE: <dampak + migrasi>`.
- Body menjelaskan alasan, bukan mengulang diff. Subject yang sudah jelas
  (`chore: bump version`) boleh tanpa body.

## Type → seksi release notes

| Type | Arti | Seksi |
|---|---|---|
| `feat` | fitur baru untuk pengguna | Fitur Baru |
| `fix` | perbaikan bug | Perbaikan |
| `perf` | lebih cepat/ringan, perilaku sama | Performa |
| `refactor` | ubah struktur, perilaku sama | Peningkatan Internal |
| `style` | format saja, tanpa ubah perilaku | Peningkatan Internal |
| `test` | tambah/ubah test | Peningkatan Internal |
| `chore` | pemeliharaan, bump versi, bersih-bersih | Peningkatan Internal |
| `build` | build, dependensi, packaging | Peningkatan Internal |
| `ci` | pipeline CI | Peningkatan Internal |
| `docs` | dokumentasi | Dokumentasi |
| `revert` | revert commit lain | Lainnya |

Subject non-conventional masuk seksi "Lainnya" — type yang benar selalu
dikomunikasikan lewat tabel ini, jadi pilih type dari daftar di atas.

## Langkah

1. Petakan perubahan: `git status` dan `git diff`. Setiap file terikat ke
   satu perubahan logis dalam commit ini; file di luar perubahan itu
   ditinggalkan di working tree.
2. Stage per path: `git add <path> <path>`. Path artefak build (`.apk`,
   `.aab`, `.idsig`, log) tidak pernah ikut commit.
3. Verifikasi isi stage: `git diff --staged`. Isi yang terlihat = maksud
   commit, tidak kurang tidak lebih.
4. Tulis pesan sesuai format di atas. Subject menyebut hasil perubahan,
   bukan proses ("perbaiki signing AAB", bukan "fix bug tadi").
5. Verifikasi: `git log -1 --format=%B` menampilkan subject berformat
   benar dan body bila alasan tidak terlihat dari subject.

## Contoh

```
feat(ui): tambah kompas kiblat dari lokasi saat ini

Bearing dihitung di JS dari lokasi aplikasi ke Kaaba; dial mengikuti
arah hadap HP via deviceorientation bila sensor tersedia.

fix(build): buang proguard.map dari AAB sebelum signing

perf: strip binary release dan aktifkan LTO fat

chore(release): bump version ke 0.2.0

docs: dokumentasikan script build AAB universal
```

## Selesai bila

Setiap file staged terwakili subject, format `<type>(<scope>): ...`
terpenuhi, dan `git log -1` menunjukkan pesan persis seperti yang
ditulis. Commit yang lolos kriteria ini menghasilkan satu bullet bersih
di release notes berikutnya.
