package com.vnerxy.voltrix.popup

import android.app.*
import android.content.*
import android.os.Build
import androidx.core.app.NotificationCompat

class ChargeEventReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val event = intent.getStringExtra("event") ?: return
    if (event != "connected" && event != "disconnected") return
    val manager = context.getSystemService(NotificationManager::class.java)
    val channelId = "voltrix_charging"
    if (Build.VERSION.SDK_INT >= 26 && manager.getNotificationChannel(channelId) == null) {
      manager.createNotificationChannel(NotificationChannel(channelId, "Charging profiles", NotificationManager.IMPORTANCE_HIGH).apply { description = "Charger connection and profile selection" })
    }
    val open = Intent(context, MainActivity::class.java).putExtra("route", "popup").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
    val content = PendingIntent.getActivity(context, 1, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    val builder = NotificationCompat.Builder(context, channelId)
      .setSmallIcon(android.R.drawable.stat_sys_upload_done)
      .setContentTitle(if (event == "connected") "Charger connected" else "Charger disconnected")
      .setContentText(if (event == "connected") "Choose a VOLTRIX charging profile" else "Charging profile is ready for the next connection")
      .setPriority(NotificationCompat.PRIORITY_MAX)
      .setCategory(NotificationCompat.CATEGORY_STATUS)
      .setAutoCancel(true)
      .setContentIntent(content)
    if (event == "connected") {
      builder.addAction(android.R.drawable.ic_media_ff, "67W", profileIntent(context, "fast", 11))
      builder.addAction(android.R.drawable.ic_menu_agenda, "Normal", profileIntent(context, "normal", 12))
      builder.addAction(android.R.drawable.ic_media_pause, "Slow", profileIntent(context, "slow", 13))
    }
    try {
      if (manager.areNotificationsEnabled()) manager.notify(2001, builder.build())
    } catch (security: SecurityException) {
      android.util.Log.w("VOLTRIX", "Notification permission unavailable", security)
    }
  }
  private fun profileIntent(context: Context, profile: String, requestCode: Int): PendingIntent {
    val i = Intent(context, ProfileActionReceiver::class.java).setAction("com.vnerxy.voltrix.popup.SET_PROFILE").putExtra("profile", profile)
    return PendingIntent.getBroadcast(context, requestCode, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
  }
}
