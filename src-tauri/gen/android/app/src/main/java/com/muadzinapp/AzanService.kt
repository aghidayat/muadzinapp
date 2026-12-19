package com.muadzinapp

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.res.AssetFileDescriptor
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.audiofx.LoudnessEnhancer
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.content.pm.ServiceInfo
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import java.io.File

/** Channel notifikasi foreground service. Suara diputar MediaPlayer, bukan channel. */
object AzanChannels {
  const val SERVICE_CHANNEL = "azan_alert"

  fun ensureServiceChannel(context: android.content.Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val nm = context.getSystemService(NotificationManager::class.java)
    if (nm.getNotificationChannel(SERVICE_CHANNEL) != null) return
    val ch = NotificationChannel(
      SERVICE_CHANNEL,
      "Azan",
      NotificationManager.IMPORTANCE_HIGH
    ).apply {
      description = "Notifikasi waktu salat dan suara azan"
      lockscreenVisibility = android.app.Notification.VISIBILITY_PUBLIC
      setSound(null, null)
      enableVibration(false)
    }
    nm.createNotificationChannel(ch)
  }
}

/**
 * Foreground service pemutar azan: memposting notifikasi "Waktu …" lalu memutar
 * mp3 lewat MediaPlayer (stream ALARM) sampai selesai atau ditekan Stop.
 * Dijalankan sebagai foreground service type mediaPlayback.
 *
 * Mode standby: bila service dimulai dari MainActivity saat aplikasi terlihat
 * (ACTION_STANDBY), service tetap hidup dengan notifikasi "Azan aktif" dan
 * instance yang sama memutar azan saat alarm tiba. Service yang dimulai saat
 * aplikasi terlihat memiliki kapabilitas while-in-use (WIU) — syarat audio
 * background Android 17 — sedangkan service yang baru dimulai dari alarm
 * (background) tidak. Setelah azan selesai, mode standby kembali ke
 * notifikasi standby; tombol Stop di notifikasi mematikan semuanya.
 */
class AzanService : Service() {
  companion object {
    const val NOTIF_ID = 1001
    const val ACTION_STOP = "com.muadzinapp.STOP"
    const val ACTION_STANDBY = "com.muadzinapp.STANDBY"
    private const val TAG = "AzanService"
    // Target boost LoudnessEnhancer dalam millibel: 600 mB = +6 dB.
    private const val GAIN_MB = 600
  }

  private var player: MediaPlayer? = null
  private var rawFd: AssetFileDescriptor? = null
  private var session: MediaSession? = null
  private var standby = false
  private var enhancer: LoudnessEnhancer? = null
  private var focusRequest: AudioFocusRequest? = null

  private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
    if (change == AudioManager.AUDIOFOCUS_LOSS) {
      stopPlayback()
      if (standby) {
        updateStandbyNotification()
      } else {
        stopSelf()
      }
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent?.action == ACTION_STOP) {
      standby = false
      stopPlayback()
      stopForeground(STOP_FOREGROUND_REMOVE)
      stopSelf()
      return START_NOT_STICKY
    }
    if (intent?.action == ACTION_STANDBY || intent == null) {
      standby = true
      AzanChannels.ensureServiceChannel(this)
      startForegroundCompat(buildStandbyNotification())
      return START_STICKY
    }
    val prayer = intent.getStringExtra("prayer") ?: "Salat"
    val time = intent.getStringExtra("time") ?: ""
    val subuh = intent.getBooleanExtra("subuh", false)

    AzanChannels.ensureServiceChannel(this)
    val notif = buildNotification(prayer, time)
    // Foreground wajib dipasang cepat setelah startForegroundService().
    startForegroundCompat(notif)

    try {
      play(prayer, subuh)
    } catch (e: Exception) {
      if (standby) {
        updateStandbyNotification()
      } else {
        stopSelf()
      }
    }
    return if (standby) START_STICKY else START_NOT_STICKY
  }

  private fun startForegroundCompat(notif: android.app.Notification) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    } else {
      startForeground(NOTIF_ID, notif)
    }
  }

  private fun updateStandbyNotification() {
    try {
      NotificationManagerCompat.from(this).notify(NOTIF_ID, buildStandbyNotification())
    } catch (_: Exception) {
    }
  }

  private fun buildStandbyNotification(): android.app.Notification {
    val next = AzanScheduler.nextLabel(this)
    val text = if (next.isNotEmpty()) "Berikutnya $next · Bandung" else "Jadwal salat · Bandung"
    return NotificationCompat.Builder(this, AzanChannels.SERVICE_CHANNEL)
      .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
      .setContentTitle("Azan aktif")
      .setContentText(text)
      .setCategory(NotificationCompat.CATEGORY_SERVICE)
      .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
      .setPriority(NotificationCompat.PRIORITY_LOW)
      .setOngoing(true)
      .setContentIntent(openAppPendingIntent())
      .addAction(android.R.drawable.ic_notification_clear_all, "Stop", stopPendingIntent())
      .build()
  }

  private fun openAppPendingIntent(): PendingIntent {
    val openIntent = Intent(this, MainActivity::class.java).apply {
      flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    return PendingIntent.getActivity(
      this, 98, openIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
  }

  private fun stopPendingIntent(): PendingIntent {
    val stopIntent = Intent(this, AzanService::class.java).setAction(ACTION_STOP)
    return PendingIntent.getService(
      this, 99, stopIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
  }

  private fun buildNotification(prayer: String, time: String): android.app.Notification {
    val openIntent = Intent(this, MainActivity::class.java).apply {
      flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    val openPi = PendingIntent.getActivity(
      this, 98, openIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
    val stopIntent = Intent(this, AzanService::class.java).setAction(ACTION_STOP)
    val stopPi = PendingIntent.getService(
      this, 99, stopIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
    return NotificationCompat.Builder(this, AzanChannels.SERVICE_CHANNEL)
      .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
      .setContentTitle("Waktu $prayer")
      .setContentText("Bandung · $time — azan berkumandang")
      .setCategory(NotificationCompat.CATEGORY_ALARM)
      .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setOngoing(true)
      .setContentIntent(openPi)
      .addAction(android.R.drawable.ic_notification_clear_all, "Stop", stopPi)
      .build()
  }

  private fun play(prayer: String, subuh: Boolean) {
    stopPlayback()
    // MediaSession aktif = pengecualian resmi dari pembisuan audio background
    // (AudioHardening). Diaktifkan sebelum playback dimulai supaya sistem
    // tidak membisukan suara azan saat layar mati.
    val ms = MediaSession(applicationContext, "AzanSession")
    ms.setCallback(object : MediaSession.Callback() {
      override fun onStop() {
        stopSelf()
      }
    })
    ms.setPlaybackState(
      PlaybackState.Builder()
        .setState(PlaybackState.STATE_PLAYING, 0L, 1.0f)
        .build()
    )
    ms.isActive = true
    session = ms

    val mp = MediaPlayer()
    val attrs = AudioAttributes.Builder()
      .setUsage(AudioAttributes.USAGE_ALARM)
      .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
      .build()
    mp.setAudioAttributes(attrs)
    // Volume player eksplisit maksimal (jangan sampai sisa ducking sesi lain).
    mp.setVolume(1.0f, 1.0f)
    // Minta audio focus stream ALARM supaya playback azan tidak terduking
    // aplikasi lain. Hasil gagal (mis. hardening) tidak menggagalkan playback.
    try {
      val am = getSystemService(AudioManager::class.java)
      val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_EXCLUSIVE)
        .setAudioAttributes(attrs)
        .setOnAudioFocusChangeListener(focusListener)
        .build()
      focusRequest = req
      val result = am.requestAudioFocus(req)
      Log.i(TAG, "audio focus request result=$result")
    } catch (e: Exception) {
      Log.w(TAG, "audio focus request gagal: ${e.message}")
    }
    mp.setWakeMode(applicationContext, PowerManager.PARTIAL_WAKE_LOCK)
    mp.setOnCompletionListener {
      if (standby) {
        stopPlayback()
        updateStandbyNotification()
      } else {
        stopSelf()
      }
    }
    mp.setOnErrorListener { _, _, _ ->
      stopSelf()
      true
    }
    val custom = customSoundFile(subuh)
    if (custom != null) {
      mp.setDataSource(custom.absolutePath)
    } else {
      val afd = resources.openRawResourceFd(if (subuh) R.raw.subuh else R.raw.umum)
      rawFd = afd
      mp.setDataSource(afd.fileDescriptor, afd.startOffset, afd.length)
    }
    mp.prepare()
    // Boost loudness dinamis +6 dB (di-clamp ke rentang perangkat): menaikkan
    // suara yang pelan/tertekan volume stream tanpa mengubah file sumber.
    // LoudnessEnhancer menaikkan bagian pelan lebih besar daripada peak.
    try {
      val enh = LoudnessEnhancer(mp.audioSessionId)
      var appliedMb = 0
      // LoudnessEnhancer tidak mengekspos rentang gain; coba target dulu,
      // turunkan bila perangkat menolak nilai itu.
      for (candidate in intArrayOf(GAIN_MB, 300, 0)) {
        try {
          enh.setTargetGain(candidate)
          appliedMb = candidate
          break
        } catch (e: Exception) {
          Log.w(TAG, "target gain $candidate mB ditolak: ${e.message}")
        }
      }
      enh.enabled = true
      enhancer = enh
      Log.i(TAG, "loudness boost applied ${appliedMb / 100.0} dB")
    } catch (e: Exception) {
      Log.w(TAG, "loudness enhancer gagal: ${e.message}")
    }
    mp.start()
    player = mp
  }

  /** File suara kustom aktif dari sounds/<nama di sound.txt>, bila ada.
   *  `subuh` = pakai sound_subuh.txt (suara khusus Subuh). */
  private fun customSoundFile(subuh: Boolean): File? {
    val dir = AzanScheduler.dataDir(this)
    val name = try {
      File(dir, if (subuh) "sound_subuh.txt" else "sound.txt").readText().trim()
    } catch (e: Exception) {
      ""
    }
    if (name.isEmpty() || name.contains('/') || name.contains('\\')) return null
    val f = File(File(dir, "sounds"), name)
    return if (f.isFile) f else null
  }

  private fun stopPlayback() {
    try {
      enhancer?.release()
    } catch (_: Exception) {
    }
    enhancer = null
    try {
      focusRequest?.let { getSystemService(AudioManager::class.java).abandonAudioFocusRequest(it) }
    } catch (_: Exception) {
    }
    focusRequest = null
    try {
      player?.stop()
    } catch (_: Exception) {
    }
    try {
      player?.release()
    } catch (_: Exception) {
    }
    player = null
    try {
      rawFd?.close()
    } catch (_: Exception) {
    }
    rawFd = null
    try {
      session?.isActive = false
      session?.release()
    } catch (_: Exception) {
    }
    session = null
  }

  override fun onDestroy() {
    stopPlayback()
    super.onDestroy()
  }
}
