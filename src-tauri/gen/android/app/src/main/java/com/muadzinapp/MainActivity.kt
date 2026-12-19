package com.muadzinapp

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import androidx.core.content.ContextCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    seedDefaultSounds()
    super.onCreate(savedInstanceState)
    // Jadwalkan alarm azan dari jadwal30.json (ditulis Rust). Retry menutup
    // race dengan Rust yang menulis file sesaat setelah proses mulai.
    AzanScheduler.scheduleWithRetry(applicationContext)
    // Izin notifikasi (Android 13+): tanpa ini notifikasi azan tidak tampil.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
      ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 100)
    }
  }

  // Salin 2 suara default dari res/raw ke sounds/ di dataDir Tauri bila belum
  // ada — padanan seed_default_sounds Rust di desktop, tanpa salinan mp3 di .so.
  private fun seedDefaultSounds() {
    try {
      val dir = java.io.File(AzanScheduler.dataDir(applicationContext), "sounds").apply { mkdirs() }
      for ((resId, name) in listOf(R.raw.umum to "umum.mp3", R.raw.subuh to "subuh.mp3")) {
        val f = java.io.File(dir, name)
        if (!f.isFile) {
          resources.openRawResource(resId).use { input ->
            f.outputStream().use { input.copyTo(it) }
          }
        }
      }
    } catch (e: Exception) {
      android.util.Log.w("Azan", "seed suara default gagal: ${e.message}")
    }
  }

  override fun onResume() {
    super.onResume()
    // Mulai service standby saat aplikasi terlihat: instance inilah yang
    // mendapat kapabilitas while-in-use untuk audio background (Android 17),
    // dan tetap hidup untuk memutar azan dari alarm walau layar mati.
    try {
      ContextCompat.startForegroundService(
        this,
        Intent(this, AzanService::class.java).setAction(AzanService.ACTION_STANDBY)
      )
    } catch (_: Exception) {
    }
  }
}
