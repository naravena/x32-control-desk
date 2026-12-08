package com.x32controldesk.app

import android.os.Bundle
import android.os.Build
import android.content.pm.PackageManager
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // UDP/discovery needs explicit LAN permission on Android 17+. Denial never
    // starts a session or retries writes; DEMO remains available without LAN.
    if (Build.VERSION.SDK_INT >= 37 &&
        checkSelfPermission("android.permission.ACCESS_LOCAL_NETWORK") != PackageManager.PERMISSION_GRANTED) {
      requestPermissions(arrayOf("android.permission.ACCESS_LOCAL_NETWORK"), 3201)
    }
  }
}
