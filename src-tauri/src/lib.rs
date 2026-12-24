use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::Serialize;
#[cfg(target_os = "android")]
use tauri::Emitter;
use tauri::{Manager, State};

use hya_engine::{
    compute, Coordinates, Date as HyaDate, Instant as HyaInstant, Method, Parameters,
};

// Asia/Jakarta = UTC+7 (WIB), no DST.
const WIB_OFFSET_MIN: i64 = 7 * 60;

// Folder kerja app (jadwal.json, mp3, app.log).
const APP_DIR: &str = "/Users/aghan/Downloads/sites/azan";

// Jadwal dikunci ke Bandung (pusat kota). Ganti di sini kalau pindah daerah.
const CITY: &str = "Bandung";
const LAT: f64 = -6.9175;
const LNG: f64 = 107.6191;

#[derive(Serialize, Clone)]
struct PrayerTime {
    name: String,    // Subuh / Terbit / Zuhur / Asar / Maghrib / Isya
    minutes: i64,    // minutes since local WIB midnight
    display: String, // "04.03"
}

#[derive(Serialize, Clone)]
struct Schedule {
    date: String, // YYYY-MM-DD (WIB)
    city: String,
    lat: f64,
    lng: f64,
    times: Vec<PrayerTime>,
}

struct SharedPlayer(Mutex<Option<Child>>);
struct SharedLocation(Mutex<(String, f64, f64)>);
struct AppDir(std::path::PathBuf);

fn flog(msg: &str) {
    use std::io::Write;
    let line = format!(
        "[{}] {msg}\n",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{APP_DIR}/app.log"))
    {
        let _ = f.write_all(line.as_bytes());
    }
}

fn now_unix_min() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
        / 60
}

/// (y, m, d) untuk hari ini + offset hari di WIB. Howard Hinnant civil_from_days.
fn ymd_wib(day_offset: i64) -> (i64, i64, i64) {
    let days = (now_unix_min() + WIB_OFFSET_MIN).div_euclid(1440) + day_offset;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn fmt_hm(total_min: i64) -> String {
    format!(
        "{:02}.{:02}",
        total_min.div_euclid(60),
        total_min.rem_euclid(60)
    )
}

/// Menit-since-epoch UTC -> menit sejak tengah malam WIB.
fn minutes_of_day_wib(instant: HyaInstant) -> i64 {
    (instant.unix_minutes() + WIB_OFFSET_MIN).rem_euclid(1440)
}

fn today_wib() -> (i64, i64, i64) {
    ymd_wib(0)
}

/// Jadwal Bandung untuk hari ini + `day_offset` hari.
fn schedule_for(day_offset: i64) -> Schedule {
    let (y, m, d) = ymd_wib(day_offset);
    let date = HyaDate::new(y as i16, m as u8, d as u8).expect("tanggal valid");

    // Singapore (Fajr 20°, Isha 18°) ≈ Kemenag/Google, Asar Shafi default.
    let params = Parameters::from(Method::Singapore);
    let coords = Coordinates::new(LAT, LNG).expect("koordinat Bandung valid");
    let times = compute(date, coords, params).expect("compute jadwal berhasil");

    let rows = [
        ("Subuh", times.fajr()),
        ("Terbit", times.sunrise()),
        ("Zuhur", times.dhuhr()),
        ("Asar", times.asr()),
        ("Maghrib", times.maghrib()),
        ("Isya", times.isha()),
    ];
    Schedule {
        date: format!("{y:04}-{m:02}-{d:02}"),
        city: CITY.to_string(),
        lat: LAT,
        lng: LNG,
        times: rows
            .iter()
            .map(|(name, t)| {
                let mins = minutes_of_day_wib(*t);
                PrayerTime {
                    name: name.to_string(),
                    minutes: mins,
                    display: fmt_hm(mins),
                }
            })
            .collect(),
    }
}

// Suara azan: file aktif (nama disimpan di sound.txt) dari folder sounds/,
// fallback umum.mp3.
const AUDIO_EXTS: [&str; 8] = ["mp3", "m4a", "wav", "aiff", "aif", "aac", "caf", "webm"];

/// Suara bawaan (nama muadzin ditampilkan UI): hanya 2 default — umum + subuh.
/// File lean mono 48 kbps di assets/default-sounds/ (asli full-quality tetap di
/// root project). Varian lain tidak dibundel; pengguna bisa upload manual lewat
/// Pengaturan. Disalin ke sounds/ saat startup bila belum ada. ponytail: file
/// bawaan yang dihapus pengguna akan muncul lagi di startup berikutnya — disengaja.
/// Di Android salinan ini TIDAK ditanam ke binary (hemat ±3 MB): MainActivity.kt
/// mengekstrak res/raw ke sounds/ sebagai gantinya.
#[cfg(not(target_os = "android"))]
const DEFAULT_SOUNDS: [(&str, &[u8]); 2] = [
    ("umum.mp3", include_bytes!("../../assets/default-sounds/umum.mp3")),
    ("subuh.mp3", include_bytes!("../../assets/default-sounds/subuh.mp3")),
];
#[cfg(target_os = "android")]
const DEFAULT_SOUNDS: [(&str, &[u8]); 0] = [];

fn seed_default_sounds(dir: &std::path::Path) {
    let sd = sounds_dir(dir);
    if std::fs::create_dir_all(&sd).is_err() {
        return;
    }
    for (name, bytes) in DEFAULT_SOUNDS {
        let p = sd.join(name);
        if !p.is_file() {
            let _ = std::fs::write(&p, bytes);
        }
    }
}

/// SQLite (muadzin.db): konfigurasi aplikasi + master data suara.
/// AzanService.kt tetap membaca sound.txt/sound_subuh.txt, jadi set_active
/// menulis mirror txt di samping DB.
const DEFAULT_CATALOG: [(&str, &str, &str); 2] = [
    ("umum.mp3", "Syaikh Marwan Qasas", "umum"),
    ("subuh.mp3", "Syaikh Mishary Rashid Alafasy", "subuh"),
];

fn db(dir: &std::path::Path) -> rusqlite::Result<rusqlite::Connection> {
    let conn = rusqlite::Connection::open(dir.join("muadzin.db"))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS config(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS sounds(name TEXT PRIMARY KEY, muezzin TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'custom', builtin INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS backgrounds(name TEXT PRIMARY KEY, path TEXT NOT NULL, kind TEXT NOT NULL DEFAULT 'custom', builtin INTEGER NOT NULL DEFAULT 0);",
    )?;
    Ok(conn)
}

fn cfg_get(dir: &std::path::Path, key: &str) -> String {
    db(dir)
        .ok()
        .and_then(|c| {
            c.query_row("SELECT value FROM config WHERE key=?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .ok()
        })
        .unwrap_or_default()
}

fn cfg_set(dir: &std::path::Path, key: &str, value: &str) {
    if let Ok(c) = db(dir) {
        let _ = c.execute(
            "INSERT INTO config(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [key, value],
        );
    }
}

/// Isi katalog master suara + import suara aktif dari file txt lama (sekali,
/// hanya bila DB masih kosong). Dipanggil tiap startup; semua INSERT OR IGNORE.
fn seed_db(dir: &std::path::Path) {
    if let Ok(c) = db(dir) {
        for (name, muezzin, kind) in DEFAULT_CATALOG {
            let _ = c.execute(
                "INSERT OR IGNORE INTO sounds(name,muezzin,kind,builtin) VALUES(?1,?2,?3,1)",
                [name, muezzin, kind],
            );
        }
        for name in list_sounds_in(dir) {
            let _ = c.execute(
                "INSERT OR IGNORE INTO sounds(name,muezzin,kind,builtin) VALUES(?1,'','custom',0)",
                [&name],
            );
        }
    }
    for (txt, key) in [("sound.txt", "sound"), ("sound_subuh.txt", "sound_subuh")] {
        if cfg_get(dir, key).is_empty() {
            let v = read_active(dir, txt);
            if !v.is_empty() {
                cfg_set(dir, key, &v);
            }
        }
    }


}
/// Seed backgrounds from assets/backgrounds folder and import from old txt files.
fn seed_backgrounds(dir: &std::path::Path) {
    if let Ok(c) = db(dir) {
        // Import from assets/backgrounds folder
        let bg_dir = std::path::Path::new("assets/backgrounds");
        if bg_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(bg_dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let path = entry.path().to_string_lossy().to_string();
                    let ext = std::path::Path::new(&name)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let allowed = ["png", "jpg", "jpeg", "webp"];
                    if allowed.contains(&ext.as_str()) {
                        let _ = c.execute(
                            "INSERT OR IGNORE INTO backgrounds(name,path,kind,builtin) VALUES(?1,?2,'custom',0)",
                            [&name, &path],
                        );
                    }
                }
            }
        }
        // Import from old txt files
        for (txt, key) in [("background.txt", "background"), ("background_subuh.txt", "background_subuh")] {
            if cfg_get(dir, key).is_empty() {
                let v = read_active(dir, txt);
                if !v.is_empty() {
                    cfg_set(dir, key, &v);
                }
            }
        }
    }
}

/// Simpan suara aktif ke DB + mirror txt untuk AzanService.kt.
fn set_active(dir: &std::path::Path, subuh: bool, name: &str) {
    cfg_set(dir, if subuh { "sound_subuh" } else { "sound" }, name);
    let _ = std::fs::write(dir.join(sound_file(subuh)), name);
}

fn sounds_dir(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("sounds")
}

fn read_active(dir: &std::path::Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn active_name(dir: &std::path::Path) -> String {
    let v = cfg_get(dir, "sound");
    if v.is_empty() {
        read_active(dir, "sound.txt")
    } else {
        v
    }
}

fn active_subuh_name(dir: &std::path::Path) -> String {
    let v = cfg_get(dir, "sound_subuh");
    if v.is_empty() {
        read_active(dir, "sound_subuh.txt")
    } else {
        v
    }
}

/// sounds/<nama> bila nama valid & file ada. Tolak pemisah path supaya nama
/// tidak bisa keluar dari sounds/.
fn sound_in(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    if name.is_empty() || name.contains(['/', '\\']) {
        return None;
    }
    let p = sounds_dir(dir).join(name);
    p.is_file().then_some(p)
}

fn sound_path(dir: &std::path::Path) -> std::path::PathBuf {
    sound_in(dir, &active_name(dir)).unwrap_or_else(|| sounds_dir(dir).join("umum.mp3"))
}

fn subuh_sound_path(dir: &std::path::Path) -> std::path::PathBuf {
    sound_in(dir, &active_subuh_name(dir)).unwrap_or_else(|| sounds_dir(dir).join("subuh.mp3"))
}

/// Target suara untuk frontend Android: path absolut file di sounds/ (diakses
/// frontend via asset protocol). Default = file hasil seed 2 suara bawaan.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn azan_payload(dir: &std::path::Path, is_subuh: bool) -> String {
    let custom = if is_subuh {
        sound_in(dir, &active_subuh_name(dir))
    } else {
        sound_in(dir, &active_name(dir))
    };
    let p = custom.unwrap_or_else(|| sounds_dir(dir).join(if is_subuh { "subuh.mp3" } else { "umum.mp3" }));
    p.to_string_lossy().into_owned()
}

/// Putar suara azan. Desktop: afplay. Android: event "azan:play" ke WebView (<audio>).
/// `target` = path absolut (desktop) atau payload azan_payload (Android).
/// Mengembalikan true bila suara berhasil dimulai.
fn play_sound(app: &tauri::AppHandle, player: &SharedPlayer, target: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        let _ = player;
        app.emit("azan:play", target.to_string()).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        let path = std::path::Path::new(target);
        if !path.exists() {
            flog(&format!("azan: file suara tidak ada {target}"));
            return false;
        }
        match Command::new("afplay")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                flog(&format!("azan: afplay spawned pid={}", child.id()));
                *player.0.lock().unwrap() = Some(child);
                true
            }
            Err(e) => {
                flog(&format!("azan: afplay gagal {e}"));
                false
            }
        }
    }
}

/// Hentikan suara yang sedang diputar.
fn stop_sound(app: &tauri::AppHandle, player: &SharedPlayer) {
    #[cfg(target_os = "android")]
    {
        let _ = player;
        let _ = app.emit("azan:stop", ());
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        if let Some(child) = player.0.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
        *player.0.lock().unwrap() = None;
    }
}

fn audio_name_ok(name: &str) -> bool {
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    AUDIO_EXTS.contains(&ext.as_str())
}

fn list_sounds_in(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(sounds_dir(dir))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| audio_name_ok(n))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

// Azan tick: cek tiap 15 detik di thread background, mainkan mp3 saat masuk waktu.
fn spawn_azan_thread(app: tauri::AppHandle, player: std::sync::Arc<SharedPlayer>, dir: std::path::PathBuf) {
    std::thread::spawn(move || {
        let mut played: Vec<String> = Vec::new();
        let mut day_key = String::new();
        let mut sched: Option<Schedule> = None;
        loop {
            let mins_now = (now_unix_min() + WIB_OFFSET_MIN).rem_euclid(1440);
            let (y, m, d) = today_wib();
            let key = format!("{y:04}-{m:02}-{d:02}");
            if key != day_key {
                day_key = key;
                played.clear();
                // Hitung ulang tiap ganti hari. Dulu baca jadwal.json yang cuma ditulis
                // saat app start, jadi setelah tengah malam tanggalnya basi -> azan bisu.
                sched = Some(write_today(&dir));
                flog("azan: jadwal hari ini dimuat ulang");
            }
            if let Some(s) = &sched {
                for row in &s.times {
                    if row.name == "Terbit" {
                        continue; // terbit bukan waktu azan
                    }
                    if mins_now >= row.minutes && !played.contains(&row.name) {
                        // Jangan replay waktu yang sudah lewat >60 menit (mis. laptop bangun dari sleep lama)
                        if mins_now - row.minutes <= 60 {
                            played.push(row.name.clone());
                            #[cfg(target_os = "android")]
                            let target = azan_payload(&dir, row.name == "Subuh");
                            #[cfg(not(target_os = "android"))]
                            let target = if row.name == "Subuh" {
                                subuh_sound_path(&dir).to_string_lossy().into_owned()
                            } else {
                                sound_path(&dir).to_string_lossy().into_owned()
                            };
                            flog(&format!(
                                "azan tick: {} lewat {mins_now} vs {}, target={target}",
                                row.name, row.minutes
                            ));
                            // Android: suara terjadwal diputar service native
                            // (AlarmManager -> AzanService), bukan WebView — supaya
                            // tetap berbunyi saat app mati/layar mati dan tidak dobel.
                            // Thread ini di Android hanya menjaga file jadwal tetap baru.
                            #[cfg(not(target_os = "android"))]
                            {
                                stop_sound(&app, &player);
                                if !play_sound(&app, &player, &target) {
                                    flog(&format!("azan: gagal memutar {target}"));
                                }
                            }
                        } else {
                            played.push(row.name.clone());
                            flog(&format!(
                                "azan terlewat: {} (telat {} menit)",
                                row.name,
                                mins_now - row.minutes
                            ));
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(15));
        }
    });
}

#[tauri::command]
fn ping(msg: String) {
    flog(&format!("ui: {msg}"));
}

/// Hitung jadwal hari ini dan tulis ke jadwal.json (dipakai widget menu bar).
/// Sekaligus tulis jadwal30.json (60 hari) yang dibaca scheduler native Android
/// (AzanScheduler.kt) untuk AlarmManager — file ini yang membuat azan berbunyi
/// walau aplikasi ditutup.
fn write_today(dir: &std::path::Path) -> Schedule {
    let s = schedule_for(0);
    if let Ok(json) = serde_json::to_string(&s) {
        let _ = std::fs::write(dir.join("jadwal.json"), json);
    }
    let range: Vec<Schedule> = (0..60).map(schedule_for).collect();
    if let Ok(json) = serde_json::to_string(&range) {
        let _ = std::fs::write(dir.join("jadwal30.json"), json);
    }
    s
}

#[tauri::command]
fn get_schedule(dir: State<AppDir>) -> Schedule {
    let s = write_today(&dir.0);
    flog(&format!("get_schedule: {} @ {}", s.date, s.city));
    s
}

#[tauri::command]
fn get_location(loc: State<SharedLocation>) -> (String, f64, f64) {
    loc.0.lock().unwrap().clone()
}

#[tauri::command]
fn get_range(days: u32) -> Vec<Schedule> {
    (0..days.min(60) as i64).map(schedule_for).collect()
}

#[tauri::command]
fn get_sound(dir: State<AppDir>) -> String {
    active_name(&dir.0)
}

/// Nama suara subuh aktif ('' = default subuh.mp3).
#[tauri::command]
fn get_subuh_sound(dir: State<AppDir>) -> String {
    active_subuh_name(&dir.0)
}

#[derive(Serialize)]
struct AppConfig {
    theme: String,
    palette: String,
}

/// Konfigurasi tampilan tersimpan di SQLite (tabel config).
#[tauri::command]
fn get_config(dir: State<AppDir>) -> AppConfig {
    let theme = cfg_get(&dir.0, "theme");
    let palette = cfg_get(&dir.0, "palette");
    AppConfig {
        theme: if theme.is_empty() { "dark".into() } else { theme },
        palette: if palette.is_empty() { "auto".into() } else { palette },
    }
}

#[tauri::command]
fn set_config(key: String, value: String, dir: State<AppDir>) -> Result<(), String> {
    let ok = matches!(
        (key.as_str(), value.as_str()),
        ("theme", "dark" | "light" | "system") | ("palette", "auto" | "madinah" | "makkah" | "aqsha")
    );
    if !ok {
        return Err("nilai konfigurasi tidak valid".into());
    }
    cfg_set(&dir.0, &key, &value);
    Ok(())
}

#[derive(Serialize)]
struct SoundInfo {
    name: String,
    muezzin: String,
    kind: String, // umum | subuh | custom — UI memfilter per slot dari sini
}

/// Daftar file suara di sounds/ beserta nama muadzin dari master data SQLite.
#[tauri::command]
fn list_sounds(dir: State<AppDir>) -> Vec<SoundInfo> {
    let mut meta: std::collections::HashMap<String, (String, String)> = Default::default();
    if let Ok(c) = db(&dir.0) {
        if let Ok(mut stmt) = c.prepare("SELECT name, muezzin, kind FROM sounds") {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            }) {
                for row in rows.flatten() {
                    meta.insert(row.0, (row.1, row.2));
                }
            }
        }
    }
    list_sounds_in(&dir.0)
        .into_iter()
        .map(|name| {
            let (muezzin, kind) = meta.get(&name).cloned().unwrap_or_default();
            SoundInfo { name, muezzin, kind }
        })
        .collect()
}

/// Tandai file upload sebagai suara slot tertentu (umum/subuh) di master data.
/// Baris bawaan tidak pernah berubah kategorinya.
fn tag_sound_kind(dir: &std::path::Path, name: &str, subuh: bool) {
    if let Ok(c) = db(dir) {
        let kind = if subuh { "subuh" } else { "umum" };
        let _ = c.execute(
            "INSERT INTO sounds(name,muezzin,kind,builtin) VALUES(?1,'',?2,0) \
             ON CONFLICT(name) DO UPDATE SET kind=excluded.kind WHERE builtin=0",
            [name, kind],
        );
    }
}

fn sound_file(subuh: bool) -> &'static str {
    if subuh { "sound_subuh.txt" } else { "sound.txt" }
}

/// Set suara azan. Nama kosong = kembali ke default (umum.mp3 / subuh.mp3).
/// `subuh` = atur suara khusus Subuh, bukan suara azan umum.
#[tauri::command]
fn set_sound(name: String, subuh: Option<bool>, dir: State<AppDir>) -> Result<String, String> {
    let file = sound_file(subuh.unwrap_or(false));
    if name.is_empty() {
        set_active(&dir.0, subuh.unwrap_or(false), "");
        return Ok(String::new());
    }
    if name.contains(['/', '\\']) || !list_sounds_in(&dir.0).contains(&name) {
        return Err("file suara tidak ada".into());
    }
    set_active(&dir.0, subuh.unwrap_or(false), &name);
    flog(&format!("set_sound({file}): {name}"));
    Ok(name)
}

/// Hapus file suara yang sudah di-upload. Bila sedang aktif, kembali ke default.
#[tauri::command]
fn delete_sound(name: String, dir: State<AppDir>) -> Result<(), String> {
    let path = sound_in(&dir.0, &name).ok_or("file suara tidak ada")?;
    std::fs::remove_file(&path).map_err(|e| format!("gagal menghapus: {e}"))?;
    if active_name(&dir.0) == name {
        set_active(&dir.0, false, "");
    }
    if active_subuh_name(&dir.0) == name {
        set_active(&dir.0, true, "");
    }
    if let Ok(c) = db(&dir.0) {
        let _ = c.execute("DELETE FROM sounds WHERE name=?1", [&name]);
    }
    flog(&format!("delete_sound: {name}"));
    Ok(())
}

/// Pilih file suara via dialog native macOS, salin ke sounds/<nama file>.
/// Di Android tidak dipakai: frontend memakai <input type=file> + save_sound.
#[cfg(target_os = "android")]
#[tauri::command]
fn pick_sound(_dir: State<AppDir>, _subuh: Option<bool>) -> Result<String, String> {
    Err("di Android pilih file lewat pemilih file bawaan".into())
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
fn pick_sound(subuh: Option<bool>, dir: State<AppDir>) -> Result<String, String> {
    let out = Command::new("osascript")
        .args([
            "-e",
            "POSIX path of (choose file with prompt \"Pilih file suara azan\" of type {\"public.audio\"})",
        ])
        .output()
        .map_err(|e| format!("osascript gagal: {e}"))?;
    if !out.status.success() {
        return Err("dibatalkan".into());
    }
    let src = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let path = std::path::Path::new(&src);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !AUDIO_EXTS.contains(&ext.as_str()) {
        return Err(format!("format .{ext} tidak didukung"));
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("azan")
        .to_string();
    let dest_dir = sounds_dir(&dir.0);
    std::fs::create_dir_all(&dest_dir).map_err(|e| format!("gagal buat folder: {e}"))?;
    std::fs::copy(path, dest_dir.join(&name)).map_err(|e| format!("gagal menyalin: {e}"))?;
    let file = sound_file(subuh.unwrap_or(false));
    set_active(&dir.0, subuh.unwrap_or(false), &name);
    tag_sound_kind(&dir.0, &name, subuh.unwrap_or(false));
    flog(&format!("pick_sound({file}): {name} ({src})"));
    Ok(name)
}

/// Simpan file suara dari frontend (dipakai Android: file dibaca JS sebagai base64).
/// Salin ke sounds/<nama file> dan jadikan suara aktif (umum, atau Subuh bila `subuh`).
#[tauri::command]
fn save_sound(
    name: String,
    data_base64: String,
    subuh: Option<bool>,
    dir: State<AppDir>,
) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let clean = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("azan")
        .trim()
        .to_string();
    if !audio_name_ok(&clean) {
        return Err(format!("format file {clean} tidak didukung"));
    }
    let bytes = STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|e| format!("data file rusak: {e}"))?;
    let dest_dir = sounds_dir(&dir.0);
    std::fs::create_dir_all(&dest_dir).map_err(|e| format!("gagal buat folder: {e}"))?;
    std::fs::write(dest_dir.join(&clean), &bytes).map_err(|e| format!("gagal menyimpan: {e}"))?;
    let file = sound_file(subuh.unwrap_or(false));
    set_active(&dir.0, subuh.unwrap_or(false), &clean);
    tag_sound_kind(&dir.0, &clean, subuh.unwrap_or(false));
    flog(&format!("save_sound({file}): {clean} ({} byte)", bytes.len()));
    Ok(clean)
}


/// Simpan background image dari frontend (base64).
/// Disimpan ke assets/backgrounds/<nama_file> dan diregistrasi di SQLite.
/// Bisa dipilih sebagai latar belakang azan (umum/subuh).
#[tauri::command]
fn save_background_image(
    name: String,
    data_base64: String,
    kind: Option<String>,
    dir: State<AppDir>,
) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    let clean = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("background")
        .trim()
        .to_string();

    // Validate format: only png, jpg, webp
    let ext = std::path::Path::new(&clean)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let allowed_exts = ["png", "jpg", "jpeg", "webp"];
    if !allowed_exts.contains(&ext.as_str()) {
        return Err(format!("format .{ext} tidak didukung untuk background. Gunakan png, jpg, atau webp"));
    }

    let bytes = STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|e| format!("data file rusak: {e}"))?;

    // Validasi ukuran: max 2MB
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("file terlalu besar (max 2MB)".into());
    }

    let dest_dir = std::path::PathBuf::from("assets/backgrounds");
    std::fs::create_dir_all(&dest_dir).map_err(|e| format!("gagal buat folder: {e}"))?;

    let dest_path = dest_dir.join(&clean);
    std::fs::write(&dest_path, &bytes).map_err(|e| format!("gagal menyimpan: {e}"))?;

    // Register di SQLite
    let kind_val = kind.unwrap_or_else(|| "custom".to_string());
if let Ok(c) = db(&dir.0) {
        let _ = c.execute(
            "INSERT OR REPLACE INTO backgrounds(name,path,kind,builtin) VALUES(?1,?2,?3,0)",
            [&clean, &dest_path.to_string_lossy().to_string(), &kind_val],
        );
    }

    // Mirror ke file txt untuk konsistensi
    let txt_file = if kind_val == "subuh" { "background_subuh.txt" } else { "background.txt" };
    let _ = std::fs::write(dir.0.join(txt_file), &clean);

    flog(&format!("save_background_image: {clean} ({} byte)", bytes.len()));
    Ok(clean)
}

#[tauri::command]
fn stop_azan(app: tauri::AppHandle, player: State<'_, std::sync::Arc<SharedPlayer>>) -> String {
    stop_sound(&app, &player);
    "stopped".into()
}

#[tauri::command]
fn test_sound(
    app: tauri::AppHandle,
    player: State<'_, std::sync::Arc<SharedPlayer>>,
    subuh: Option<bool>,
    dir: State<AppDir>,
) -> String {
    flog("test_sound: dipanggil");
    stop_sound(&app, &player);
    let subuh = subuh.unwrap_or(false);
    #[cfg(target_os = "android")]
    let target = azan_payload(&dir.0, subuh);
    #[cfg(not(target_os = "android"))]
    let target = if subuh {
        subuh_sound_path(&dir.0).to_string_lossy().into_owned()
    } else {
        sound_path(&dir.0).to_string_lossy().into_owned()
    };
    flog(&format!("test_sound: target={target}"));
    if play_sound(&app, &player, &target) {
        "playing".into()
    } else {
        "gagal: file suara tidak dapat diputar".into()
    }
}

#[tauri::command]
fn is_playing(player: State<'_, std::sync::Arc<SharedPlayer>>) -> bool {
    player
        .0
        .lock()
        .unwrap()
        .as_mut()
        .map(|c| c.try_wait().map(|o| o.is_none()).unwrap_or(false))
        .unwrap_or(false)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (city, lat, lng) = (CITY.to_string(), LAT, LNG);
    let player = std::sync::Arc::new(SharedPlayer(Mutex::new(None)));
    let thread_player = player.clone();

    tauri::Builder::default()
        .manage(player)
        .manage(SharedLocation(Mutex::new((city, lat, lng))))
        .setup(move |app| {
            // Folder kerja: Android = app_data_dir (internal, bisa ditulis);
            // desktop = AZAN_DIR / APP_DIR seperti sebelumnya.
            #[cfg(target_os = "android")]
            let dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("azan"));
            #[cfg(not(target_os = "android"))]
            let dir = std::path::PathBuf::from(
                std::env::var("AZAN_DIR").unwrap_or_else(|_| APP_DIR.into()),
            );
            let _ = std::fs::create_dir_all(&dir);
            write_today(&dir); // jadwal.json awal untuk widget
            // Migrasi sekali: custom.mp3 lama (satu file) -> sounds/custom.mp3.
            let old = dir.join("custom.mp3");
            if old.is_file() {
                let _ = std::fs::create_dir_all(sounds_dir(&dir));
                if std::fs::rename(&old, sounds_dir(&dir).join("custom.mp3")).is_ok() {
                    let _ = std::fs::write(dir.join("sound.txt"), "custom.mp3");
                }
            }
            seed_default_sounds(&dir);
            seed_db(&dir);
            seed_backgrounds(&dir);
            spawn_azan_thread(app.handle().clone(), thread_player.clone(), dir.clone());
            app.manage(AppDir(dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ping,
            get_schedule,
            get_location,
            get_range,
            get_sound,
            get_subuh_sound,
            get_config,
            set_config,
            list_sounds,
            set_sound,
            delete_sound,
            pick_sound,
            save_sound,
            save_background_image,
            stop_azan,
            test_sound,
            is_playing
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn schedule_and_sound_pick() {
        let s = super::schedule_for(0);
        assert_eq!(s.times.len(), 6);
        assert_eq!(s.city, "Bandung");
        assert!(s.times.iter().all(|t| (0..1440).contains(&t.minutes)));
        let subuh = s.times[0].minutes;
        let maghrib = s.times[4].minutes;
        assert!(subuh < maghrib);

        let dir = std::env::temp_dir().join(format!("azan-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("umum.mp3"), b"x").unwrap();
        assert!(super::sound_path(&dir).ends_with("umum.mp3"));
        std::fs::create_dir_all(super::sounds_dir(&dir)).unwrap();
        std::fs::write(super::sounds_dir(&dir).join("masjid.mp3"), b"y").unwrap();
        assert_eq!(super::list_sounds_in(&dir), vec!["masjid.mp3"]);
        std::fs::write(dir.join("sound.txt"), "masjid.mp3").unwrap();
        assert!(super::sound_path(&dir).ends_with("sounds/masjid.mp3"));
        // nama hilang / path traversal -> fallback umum.mp3
        std::fs::write(dir.join("sound.txt"), "../umum.mp3").unwrap();
        assert!(super::sound_path(&dir).ends_with("umum.mp3"));
        assert_eq!(super::list_sounds_in(&dir), vec!["masjid.mp3"]);
        // subuh: default subuh.mp3, ikut sound_subuh.txt bila diisi
        std::fs::write(dir.join("subuh.mp3"), b"z").unwrap();
        assert!(super::subuh_sound_path(&dir).ends_with("subuh.mp3"));
        std::fs::write(dir.join("sound_subuh.txt"), "masjid.mp3").unwrap();
        assert!(super::subuh_sound_path(&dir).ends_with("sounds/masjid.mp3"));
        assert!(super::sound_path(&dir).ends_with("umum.mp3")); // umum tak terpengaruh
        // write_today harus menulis jadwal tanggal hari ini (dipakai thread azan + widget)
        let s = super::write_today(&dir);
        assert_eq!(s.date, super::schedule_for(0).date);
        let text = std::fs::read_to_string(dir.join("jadwal.json")).unwrap();
        assert!(text.contains(&format!("\"date\":\"{}\"", s.date)));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn db_config_and_sound_catalog() {
        let dir = std::env::temp_dir().join(format!("azan-db-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(super::sounds_dir(&dir)).unwrap();
        std::fs::write(super::sounds_dir(&dir).join("masjid.mp3"), b"x").unwrap();
        std::fs::write(dir.join("sound.txt"), "masjid.mp3").unwrap();
        // DB kosong: katalog bawaan dibuat + suara aktif lama diimpor dari txt
        super::seed_db(&dir);
            super::seed_backgrounds(&dir);
        assert_eq!(super::active_name(&dir), "masjid.mp3");
        let names: Vec<String> = super::list_sounds_in(&dir);
        assert_eq!(names, vec!["masjid.mp3"]);
        let c = super::db(&dir).unwrap();
        let builtin: i64 = c
            .query_row("SELECT COUNT(*) FROM sounds WHERE builtin=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(builtin, 2);
        drop(c);
        // set_active: DB jadi sumber utama + mirror txt tetap ditulis
        super::set_active(&dir, false, "umum2.mp3");
        assert_eq!(super::active_name(&dir), "umum2.mp3");
        assert_eq!(std::fs::read_to_string(dir.join("sound.txt")).unwrap(), "umum2.mp3");
        super::cfg_set(&dir, "theme", "light");
        assert_eq!(super::cfg_get(&dir, "theme"), "light");
        std::fs::remove_dir_all(&dir).ok();
    }
}
