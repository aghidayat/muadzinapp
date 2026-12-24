# AGENTS.md — Muadzin App (azan)

Tauri 2 app (identifier `com.muadzinapp`, product "Muadzin App"):
Rust backend all in `src-tauri/src/lib.rs` (~850 lines, prayer calc via
`hya-engine`, playback, SQLite config) + single-file frontend
`ui/index.html` (inline CSS/JS, no bundler, talks to Rust via
`window.__TAURI__` invoke). Docs: `ANDROID.md` (native background audio),
`RELEASE.md` (Play listing/signing). Trust code over docs — several are stale.

## Commands

- Tests: `cargo test --manifest-path src-tauri/Cargo.toml` (2 unit tests in
  `lib.rs`). Single: append the test name. `npm test` is a stub that exits 1.
- **Known red:** `db_config_and_sound_catalog` fails pre-existing — asserts 5
  builtin sounds, `DEFAULT_CATALOG` now has 2. Update the assertion if you
  touch that area; do not re-add sounds to satisfy it.
- Desktop build: `npx tauri build --debug`. Bundle is named after
  `productName`: `src-tauri/target/debug/bundle/macos/Muadzin App.app`
  (README's `Azan.app` copy step is stale). No frontend dev server exists
  (`devUrl :5173` has nothing serving it) — build debug to test UI changes.
- No lint/format/typecheck config, no CI.
- Android arm64 APK+AAB: `npm run build:android` (forces JDK 17, zipaligns,
  signs, strips `proguard.map` from the AAB).
- Play universal AAB + version bump: `npm run build:aab-universal
  [patch|minor|major]`. Bump happens **before** build and mutates version +
  versionCode in `tauri.conf.json`, `Cargo.toml`, and `tauri.properties` — a
  failed build still consumes the number (versionCode gaps OK, duplicates
  rejected by Play).
- Release notes: `npm run release-notes` → `release-notes/v<V>.md/.txt` from
  Conventional-Commit subjects since the last git tag (no tags yet, so all
  commits). Both build scripts run it automatically.

## Architecture gotchas

- Location/time are **hardcoded** in `lib.rs`: Bandung (-6.9175, 107.6191),
  WIB = fixed UTC+7 (UI JS also hardcodes +7h), `Method::Singapore` with no
  adjustments. README/PLANS/RELEASE claims (ipapi auto-detect, Hanafi,
  Fajr −4) are stale. Change city via the `CITY`/`LAT`/`LNG` consts only.
- Desktop data dir = `$AZAN_DIR` or hardcoded `APP_DIR`
  (`/Users/aghan/Downloads/sites/azan/data`); `flog()` always appends
  `{APP_DIR}/app.log` (silent no-op on Android). Android uses `app_data_dir`.
  Runtime files in `data/` (gitignored): `jadwal.json`, `jadwal30.json`,
  `sounds/`, `muadzin.db`, `sound.txt`/`sound_subuh.txt`.
- Layout: `assets/` holds audio/images (default/extra/original sounds,
  Play Store images); `web/` holds landing page + privacy policy;
  `build/android/` + `build/macos/` hold build outputs (gitignored).
  Android build scripts version filenames (`Azan-android-arm64-v<V>.apk`)
  and copy release notes beside them.
- `write_today()` writes `jadwal.json` (today) and `jadwal30.json` (**60 days**,
  name is a lie). Android `AzanScheduler.kt` reads the latter to schedule
  AlarmManager exact alarms 7 days out; the Rust 15s tick thread on Android
  only refreshes files, never plays audio.
- Playback is split: desktop Rust plays via `afplay` (skips Terbit, skips if
  >60 min late). Android scheduled playback is native Kotlin
  (AlarmManager → `AzanService` foreground `mediaPlayback`); WebView `<audio>`
  is only for the Test button via the `azan:play` event. Adding scheduled
  WebView playback on Android causes double-play.
- Sound state is dual-written: SQLite `muadzin.db` is the source of truth,
  but `set_active()` also mirrors `sound.txt`/`sound_subuh.txt` because
  `AzanService.kt` reads the txt files. Keep both in sync. Sound names reject
  path separators (`sound_in`) — keep that traversal guard.
- Default sounds differ per platform: desktop embeds
  `assets/default-sounds/{umum,subuh}.mp3` (lean mono 48 kbps) and re-seeds
  them on startup if deleted (intentional). Android embeds none
  (`DEFAULT_SOUNDS` is empty) — `MainActivity.kt` extracts `res/raw/` copies
  (loudness-normalized, ≠ full-quality root mp3s) into `sounds/`.
- Palette bug: Rust `set_config` accepts `auto|madinah|makkah|aqsha` but the
  UI select sends `auto|nabawi|makkah`, so choosing "nabawi" is rejected and
  the JS swallows the error. Fix both sides together if touching palettes.
- Version source of truth is `tauri.conf.json` (`version` +
  `bundle.android.versionCode`); version numbers in RELEASE.md/PLANS.md
  are stale.

## `src-tauri/gen/android/` — do not regenerate blindly

`tauri android init` would clobber hand-written code that the app depends on:

- `app/src/main/java/com/muadzinapp/*.kt` — `AzanScheduler` (AlarmManager),
  `AzanReceiver`, `AzanService` (player + standby service), `MainActivity`
  (scheduler start, notification permission, `res/raw` extraction).
- `AndroidManifest.xml` — permissions, `mediaPlayback` service, receivers,
  and `leanback required="false"` (Tauri's default `true` makes Play filter
  out every non-TV phone).
- `app/src/main/res/raw/{subuh,umum}.mp3` — native MediaPlayer sources.

Signing: `app/build.gradle.kts` reads `keystore.properties` (gitignored);
root `azan-release.keystore` is tracked in git — never rotate its password or
stage it casually (see `RELEASE.md` §9). `.cargo/config.toml` 16 KB page-size
rustflags must keep the exact `-C link-arg=-Wl,...` form. `package.json` must
keep the `"tauri": "tauri"` script — the Gradle plugin shells out to it.

## Working in this repo

- Build/runtime artifacts live in gitignored `build/` and `data/`:
  stage per-path only, never `git add .`/`-A`. Commit rules live in
  `.opencode/skills/commit/SKILL.md`.
- Commits: Conventional Commits (`<type>(<scope>): <subject>`, Indonesian
  subjects fine) — release notes group by type; `feat`/`fix` become the Play
  "What's new" text. Tag `v<VERSION>` after a release.
- Root `CLAUDE.md` contains only generic RTK instructions, no project rules.
- Legacy/dead: `azan.mjs` + `com.adi.azan.plist` (old Node scheduler using
  the `adhan` dep). `card/` is a separate Swift app (AzanCard), not part of
  the Tauri build. `stop-azan.command`
  (`pkill afplay`) still works. Old app id `com.adi.azan` ≠ `com.muadzinapp`
  — not directly upgradable on Android.
