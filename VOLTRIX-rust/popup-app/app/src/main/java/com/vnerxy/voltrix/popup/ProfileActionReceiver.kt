package com.vnerxy.voltrix.popup

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.app.NotificationManager
import org.json.JSONObject

class ProfileActionReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val profile = intent.getStringExtra("profile") ?: return
    if (profile !in setOf("fast", "normal", "slow")) return
    val pending = goAsync()
    Thread {
      try {
        val cmd = "'/data/adb/modules/voltrix/bin/voltrixctl' 'set-profile' '$profile'"
        val p = ProcessBuilder("su", "-c", cmd).redirectErrorStream(true).start()
        val output = p.inputStream.bufferedReader().readText()
        val code = p.waitFor()
        if (code != 0) android.util.Log.e("VOLTRIX", "profile action failed: $output")
        else {
          android.util.Log.i("VOLTRIX", "profile selected: $profile")
          context.getSystemService(NotificationManager::class.java).cancel(2001)
        }
      } catch (e: Exception) { android.util.Log.e("VOLTRIX", "profile action error", e) }
      finally { pending.finish() }
    }.start()
  }
}
