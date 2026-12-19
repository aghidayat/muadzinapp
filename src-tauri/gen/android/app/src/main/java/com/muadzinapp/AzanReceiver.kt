package com.muadzinapp

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat

/**
 * Menerima alarm azan dari AlarmManager, lalu menjalankan AzanService
 * (foreground service) untuk memutar suara + notifikasi. AlarmManager
 * tetap mengantarkan broadcast ini walau aplikasi tidak sedang berjalan.
 */
class AzanReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val prayer = intent.getStringExtra("prayer")
    if (prayer != null) {
      val svc = Intent(context, AzanService::class.java).apply {
        putExtra("prayer", prayer)
        putExtra("time", intent.getStringExtra("time") ?: "")
        putExtra("subuh", intent.getBooleanExtra("subuh", false))
      }
      var started = false
      try {
        ContextCompat.startForegroundService(context, svc)
        started = true
      } catch (e: Exception) {
        // Pembatasan background/OEM: coba jalan biasa (API < 26 akan lolos
        // lewat startForegroundService), terakhir fallback notifikasi bersuara.
        try {
          context.startService(svc)
          started = true
        } catch (_: Exception) {
        }
      }
      if (!started) {
        AzanFallback.notify(
          context, prayer,
          intent.getStringExtra("time") ?: "",
          intent.getBooleanExtra("subuh", false)
        )
      }
    }
    // Gulung horizon jadwal 7 hari dari file (tetap 60 hari tersedia di file).
    AzanScheduler.schedule(context)
  }
}

/** Jadwalkan ulang alarm setelah reboot / ganti zona waktu / update aplikasi. */
class BootReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    AzanScheduler.schedule(context)
  }
}

/**
 * Cadangan bila foreground service tidak bisa dimulai dari background:
 * notifikasi HIGH dengan suara mp3 sebagai suara notifikasi (stream alarm).
 */
object AzanFallback {
  fun notify(context: Context, prayer: String, time: String, subuh: Boolean) {
    val resId = if (subuh) R.raw.subuh else R.raw.umum
    val channelId = if (subuh) "azan_sound_subuh" else "azan_sound_umum"
    val soundUri = Uri.parse("android.resource://${context.packageName}/$resId")

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val nm = context.getSystemService(NotificationManager::class.java)
      if (nm.getNotificationChannel(channelId) == null) {
        val attrs = AudioAttributes.Builder()
          .setUsage(AudioAttributes.USAGE_ALARM)
          .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
          .build()
        val ch = NotificationChannel(channelId, "Azan", NotificationManager.IMPORTANCE_HIGH).apply {
          description = "Suara azan waktu salat"
          lockscreenVisibility = android.app.Notification.VISIBILITY_PUBLIC
          setSound(soundUri, attrs)
        }
        nm.createNotificationChannel(ch)
      }
    }

    val openIntent = Intent(context, MainActivity::class.java).apply {
      flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    val openPi = PendingIntent.getActivity(
      context, 97, openIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
    val notif = NotificationCompat.Builder(context, channelId)
      .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
      .setContentTitle("Waktu $prayer")
      .setContentText("Bandung · $time — azan berkumandang")
      .setCategory(NotificationCompat.CATEGORY_ALARM)
      .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setAutoCancel(true)
      .setContentIntent(openPi)
      .apply {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) setSound(soundUri)
      }
      .build()

    try {
      NotificationManagerCompat.from(context).notify(1002, notif)
    } catch (_: Exception) {
      // POST_NOTIFICATIONS belum diberikan: tidak ada yang bisa ditampilkan.
    }
  }
}
