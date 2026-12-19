#!/bin/sh
# Generate deskripsi release dari commit sejak tag terakhir.
#
# Pakai:
#   ./scripts/generate-release-notes.sh [versi] [versionCode]
# Tanpa argumen: versi + versionCode diambil dari src-tauri/tauri.conf.json.
#
# Sumber: subject commit Conventional Commits (skill `commit`), digroup per type.
# Tanpa tag: semua commit. File yang belum di-commit dicantumkan di seksi
# terakhir (abaikan file versi & artefak build) agar tidak ada perubahan hilang.
# Hasil: release-notes/v<VERSI>.md (lengkap) + .txt (feat/fix saja, untuk
# kolom "What's new" Play Console).
# Dipanggil otomatis oleh scripts/build-android.sh dan
# scripts/build-android-aab-universal.sh.
set -eu
cd "$(dirname "$0")/.."

if [ -z "${1:-}" ]; then
  VERSION=$(python3 -c "import json;print(json.load(open('src-tauri/tauri.conf.json'))['version'])")
else
  VERSION="$1"
fi
CODE="${2:-}"
if [ -z "$CODE" ]; then
  CODE=$(python3 -c "
import json
try: print(json.load(open('src-tauri/tauri.conf.json'))['bundle']['android']['versionCode'])
except Exception: print('')
")
fi

mkdir -p release-notes
MD="release-notes/v$VERSION.md"
TXT="release-notes/v$VERSION.txt"

{
  echo "# Azan v$VERSION${CODE:+ (versionCode $CODE)}"
  echo
  echo "Tanggal: $(date +%Y-%m-%d)"
  echo
} > "$MD"
: > "$TXT"

section() { # judul, lalu bullet dari stdin; kosong = dilewati
  _b=$(cat)
  if [ -n "$_b" ]; then
    printf '\n## %s\n\n%s\n' "$1" "$_b" >> "$MD"
  fi
}

strip_prefix() { # "feat(ui): teks" -> "teks"
  printf '%s' "$1" | sed -E 's/^[a-z]+(\([^)]*\))?!?:[[:space:]]+//'
}

if command -v git >/dev/null 2>&1 && git rev-parse --git-dir >/dev/null 2>&1; then
  LAST_TAG=$(git describe --tags --abbrev=0 2>/dev/null || true)
  if [ -n "$LAST_TAG" ]; then RANGE="$LAST_TAG..HEAD"; else RANGE="HEAD"; fi
  SUBJECTS=$(git log --no-merges --format=%s "$RANGE" 2>/dev/null || true)

  for spec in \
    "Fitur Baru|feat" \
    "Perbaikan|fix" \
    "Performa|perf" \
    "Peningkatan Internal|refactor style test chore build ci" \
    "Dokumentasi|docs"
  do
    title=$(printf '%s' "$spec" | cut -d'|' -f1)
    types=$(printf '%s' "$spec" | cut -d'|' -f2)
    bullets=""
    for t in $types; do
      while IFS= read -r line; do
        [ -n "$line" ] || continue
        case "$line" in
          "$t:"*|"$t("* ) bullets="${bullets}- $(strip_prefix "$line")
" ;;
        esac
      done <<EOF
$SUBJECTS
EOF
    done
    # "Lainnya" hanya sekali, setelah semua type dikenal
    section "$title" <<EOF
$bullets
EOF
    case "$title" in
      "Fitur Baru"|"Perbaikan") printf '%s' "$bullets" >> "$TXT" ;;
    esac
  done

  others=""
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    case "$line" in
      feat:*|feat\(*|fix:*|fix\(*|perf:*|perf\(*|refactor:*|refactor\(*|\
      style:*|style\(*|test:*|test\(*|chore:*|chore\(*|build:*|build\(*|\
      ci:*|ci\(*|docs:*|docs\(* ) ;;
      *) others="${others}- $(strip_prefix "$line")
" ;;
    esac
  done <<EOF
$SUBJECTS
EOF
  section "Lainnya" <<EOF
$others
EOF

  if [ -z "$SUBJECTS" ]; then
    printf '\nBelum ada commit sejak %s. Commit perubahan dengan skill `commit` agar masuk release notes.\n' "${LAST_TAG:-awal repo}" >> "$MD"
  fi

  # ponytail: fallback working tree — path saja, tanpa ringkasan isi diff.
  # Upgrade: parse `git diff --stat` bila daftar path terasa kurang informatif.
  uncommitted=$(git status --porcelain | sed -E 's/^...//' | sed -E 's/.* -> //' | grep -v -E \
    '^release-notes/|\.(aab|apk|idsig|log)$|^src-tauri/(tauri\.conf\.json|Cargo\.(toml|lock))$|^src-tauri/gen/android/app/tauri\.properties$' \
    || true)
  if [ -n "$uncommitted" ]; then
    bullets=$(printf '%s\n' "$uncommitted" | sed 's/^/- /')
    section "Perubahan Belum Di-commit" <<EOF
$bullets
EOF
  fi
else
  echo "Bukan repo git — release notes hanya berisi header." >> "$MD"
fi

echo "Release notes: $MD"
echo "What's new Play Console: $TXT"
