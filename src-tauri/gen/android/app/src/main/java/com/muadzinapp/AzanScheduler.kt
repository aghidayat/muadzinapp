package com.muadzinapp

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Calendar
import java.util.TimeZone

/**
 * Menjadwalkan alarm azan dari file jadwal30.json yang ditulis Rust
 * (60 hari, di dataDir aplikasi — path yang sama dengan app_data_dir Tauri).
 * AlarmManager yang membangunkan AzanReceiver tepat waktu, walau aplikasi
 * ditutup / layar mati / proses dibunuh.
 */
object AzanScheduler {
  const val ACTION_FIRE = "com.muadzinapp.AZAN_FIRE"
  const val FILE_NAME = "jadwal30.json"

  private val PRAYERS = listOf("Subuh", "Zuhur", "Asar", "Maghrib", "Isya")

  fun dataDir(context: Context): File = File(context.applicationInfo.dataDir)

  fun scheduleFile(context: Context): File = File(dataDir(context), FILE_NAME)

  private fun loadDays(context: Context): JSONArray? {
    val file = scheduleFile(context)
    if (!file.exists()) return null
    return try {
      JSONArray(file.readText())
    } catch (e: Exception) {
      null
    }
  }

  /** Label salat berikutnya dari file jadwal, mis. "Zuhur · 11.45". "" bila tak ada. */
  fun nextLabel(context: Context): String {
    val days = loadDays(context) ?: return ""
    val now = System.currentTimeMillis()
    val tz = TimeZone.getTimeZone("GMT+07:00")
    var best = Long.MAX_VALUE
    var label = ""
    for (d in 0 until days.length()) {
      val day: JSONObject = days.getJSONObject(d)
      val dateParts = day.getString("date").split("-").map { it.toInt() }
      val times = day.getJSONArray("times")
      for (t in 0 until times.length()) {
        val row = times.getJSONObject(t)
        val name = row.getString("name")
        if (name == "Terbit") continue
        val mins = row.getInt("minutes")
        val cal = Calendar.getInstance(tz).apply {
          set(Calendar.YEAR, dateParts[0])
          set(Calendar.MONTH, dateParts[1] - 1)
          set(Calendar.DAY_OF_MONTH, dateParts[2])
          set(Calendar.HOUR_OF_DAY, mins / 60)
          set(Calendar.MINUTE, mins % 60)
          set(Calendar.SECOND, 0)
          set(Calendar.MILLISECOND, 0)
        }
        val trigger = cal.timeInMillis
        if (trigger > now && trigger < best) {
          best = trigger
          label = "$name · ${row.getString("display")}"
        }
      }
      if (best != Long.MAX_VALUE) break
    }
    return label
  }

  /**
   * Jadwalkan 7 hari ke depan dari file. Mengembalikan true bila file berhasil
   * dibaca (walau tidak ada alarm baru dalam horizon).
   */
  fun schedule(context: Context): Boolean {
    val file = scheduleFile(context)
    if (!file.exists()) return false
    val days: JSONArray = try {
      JSONArray(file.readText())
    } catch (e: Exception) {
      return false
    }
    val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
    val now = System.currentTimeMillis()
    val horizon = now + 7L * 24 * 3600 * 1000
    val tz = TimeZone.getTimeZone("GMT+07:00")

    for (d in 0 until days.length()) {
      val day: JSONObject = days.getJSONObject(d)
      val dateParts = day.getString("date").split("-").map { it.toInt() }
      val dateInt = dateParts[0] * 10000 + dateParts[1] * 100 + dateParts[2]
      val times = day.getJSONArray("times")
      for (t in 0 until times.length()) {
        val row = times.getJSONObject(t)
        val name = row.getString("name")
        if (name == "Terbit") continue
        val mins = row.getInt("minutes")
        val cal = Calendar.getInstance(tz).apply {
          set(Calendar.YEAR, dateParts[0])
          set(Calendar.MONTH, dateParts[1] - 1)
          set(Calendar.DAY_OF_MONTH, dateParts[2])
          set(Calendar.HOUR_OF_DAY, mins / 60)
          set(Calendar.MINUTE, mins % 60)
          set(Calendar.SECOND, 0)
          set(Calendar.MILLISECOND, 0)
        }
        val trigger = cal.timeInMillis
        if (trigger <= now + 1000 || trigger > horizon) continue

        val prayerIdx = PRAYERS.indexOf(name).coerceAtLeast(0)
        val intent = Intent(context, AzanReceiver::class.java).apply {
          action = ACTION_FIRE
          putExtra("prayer", name)
          putExtra("time", row.getString("display"))
          putExtra("subuh", name == "Subuh")
        }
        // Request code stabil per tanggal+salat, supaya penjadwalan ulang
        // meng-update alarm yang sama (bukan alarm yatim).
        val code = dateInt * 10 + prayerIdx + 1
        val pi = PendingIntent.getBroadcast(
          context, code, intent,
          PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val exact: Boolean =
          Build.VERSION.SDK_INT < Build.VERSION_CODES.S || am.canScheduleExactAlarms()
        try {
          if (exact) {
            am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger, pi)
          } else {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger, pi)
          }
        } catch (e: SecurityException) {
          // Exact alarm dicabut di tengah jalan: fallback alarm tidak tepat.
          try {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger, pi)
          } catch (_: Exception) {
          }
        }
      }
    }
    return true
  }

  /**
   * Seperti [schedule] tapi mencoba lagi beberapa kali. Dipakai MainActivity:
   * Rust menulis file jadwal sesaat setelah proses mulai, jadi percobaan pertama
   * bisa mendahului file itu di pemasangan pertama.
   */
  fun scheduleWithRetry(context: Context) {
    val appContext = context.applicationContext
    val handler = Handler(Looper.getMainLooper())
    var attempt = 0
    val task = object : Runnable {
      override fun run() {
        attempt++
        if (schedule(appContext)) return
        if (attempt < 20) handler.postDelayed(this, 1000)
      }
    }
    handler.post(task)
  }
}
