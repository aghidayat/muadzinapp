#!/usr/bin/env node
// Scheduler azan lokal — macOS, WIB (Asia/Jakarta).
// Mode: `node azan.mjs test` = uji suara 5 detik; tanpa arg = jalan terus.
import { spawn, execFile } from 'node:child_process';
import { existsSync, appendFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { Coordinates, CalculationMethod, PrayerTimes, Madhab } from 'adhan';

const DIR = path.dirname(fileURLToPath(import.meta.url));
const LOG = path.join(DIR, 'azan.log');
const JAKARTA = 'Asia/Jakarta';
const FALLBACK = { lat: -6.2, lng: 106.8166666, city: 'Jakarta' };

const log = (msg) => {
  const line = `[${new Date().toISOString()}] ${msg}`;
  console.log(line);
  try { appendFileSync(LOG, line + '\n'); } catch {}
};

const fmtWIB = (d) =>
  new Intl.DateTimeFormat('id-ID', { timeZone: JAKARTA, hour: '2-digit', minute: '2-digit', hour12: false }).format(d);

const dateInJakarta = (d) =>
  new Intl.DateTimeFormat('en-CA', { timeZone: JAKARTA }).format(d); // YYYY-MM-DD

async function detectLocation() {
  return new Promise((resolve) => {
    const t = setTimeout(() => resolve(FALLBACK), 5000);
    execFile('curl', ['-s', '--max-time', '4', 'https://ipapi.co/json/'], (err, stdout) => {
      clearTimeout(t);
      try {
        const j = JSON.parse(stdout);
        if (j.latitude && j.longitude)
          resolve({ lat: j.latitude, lng: j.longitude, city: j.city || '?' });
        else resolve(FALLBACK);
      } catch { resolve(FALLBACK); }
    });
  });
}

function buildSchedule(loc) {
  const dateStr = dateInJakarta(new Date());
  const [y, m, d] = dateStr.split('-').map(Number);
  const compDate = new Date(Date.UTC(y, m - 1, d, 6)); // ~13:00 WIB, aman di tanggal WIB yang sama
  // ponytail: adhan tak punya preset KEMENAG — kloning Singapore (18°/17°, zon Indonesia timur),
  // dipakai luas untuk jadwal RI; sesuaikan via params.adjustments kalau perlu.
  const params = CalculationMethod.Singapore();
  params.madhab = Madhab.Hanafi; // ashar Kemenag = Hanafi
  const times = new PrayerTimes(new Coordinates(loc.lat, loc.lng), compDate, params);
  const names = ['fajr', 'dhuhr', 'asr', 'maghrib', 'isha']; // adhan: Prayer pakai lowercase
  schedule = {
    date: dateStr,
    times: names.map((n) => ({ name: n, at: times.timeForPrayer(n) })),
  };
  played = new Set();
  // Awal start/restart: waktu yang sudah lewat tak diputar ulang,
  // kecuali masih dalam 60 detik setelah azan (restart pas menit azan tetap bunyi).
  const now = new Date();
  for (const t of schedule.times)
    if (t.at <= now && now - t.at > 60000) played.add(t.name);
  log(`Jadwal ${dateStr} @ ${loc.city} (${loc.lat.toFixed(3)},${loc.lng.toFixed(3)}): ` +
    schedule.times.map((t) => `${t.name} ${fmtWIB(t.at)}`).join(' | '));
}

let loc = FALLBACK;
let schedule = null;
let played = new Set();
let afplayProc = null;

function play(file, label) {
  if (!existsSync(file)) { log(`File ${file} tidak ada — azan ${label} dilewati.`); return; }
  if (afplayProc) { try { afplayProc.kill(); } catch {} }
  afplayProc = spawn('afplay', [file], { stdio: 'ignore' });
  log(`AZAN ${label} — memutar ${path.basename(file)}`);
}

function check() {
  const now = new Date();
  const today = dateInJakarta(now);
  if (!schedule || today !== schedule.date) {
    detectLocation().then((l) => { loc = l; buildSchedule(loc); });
    return;
  }
  for (const t of schedule.times) {
    if (t.at <= now && !played.has(t.name)) {
      played.add(t.name);
      play(path.join(DIR, t.name === 'fajr' ? 'subuh.mp3' : 'umum.mp3'), t.name);
    }
  }
}

// ---- entry ----
if (process.argv[2] === 'test') {
  const f = path.join(DIR, 'umum.mp3');
  if (!existsSync(f)) { console.log('umum.mp3 tidak ada di', DIR); process.exit(1); }
  const p = spawn('afplay', [f], { stdio: 'ignore' });
  setTimeout(() => { try { p.kill(); } catch {} process.exit(0); }, 5000);
  console.log('Uji suara 5 detik…');
} else {
  log(`Azan scheduler start (WIB). PID ${process.pid}`);
  detectLocation().then((l) => { loc = l; buildSchedule(loc); setInterval(check, 30000); });
}
