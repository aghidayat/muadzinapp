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
