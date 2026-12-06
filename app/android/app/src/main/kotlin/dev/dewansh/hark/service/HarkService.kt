package dev.dewansh.hark.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

/** Foreground service of type microphone: keeps the process alive while Hark is switched on. */
class HarkService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = true
        Dictation.ensureStarted(this)
        Dictation.changed.toList().forEach { it() }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26) {
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Hark", NotificationManager.IMPORTANCE_LOW))
        }
        val open = packageManager.getLaunchIntentForPackage(packageName)
        val pending = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE)
        @Suppress("DEPRECATION")
        val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
        val notification = builder
            .setContentTitle("Hark is ready")
            .setContentText("Models load when you talk")
            .setSmallIcon(android.R.drawable.ic_btn_speak_now)
            .setContentIntent(pending)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= 30) {
            startForeground(ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        } else {
            startForeground(ID, notification)
        }
        return START_STICKY
    }

    override fun onTrimMemory(level: Int) {
        if (level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) Dictation.trim()
    }

    override fun onDestroy() {
        running = false
        Dictation.changed.toList().forEach { it() }
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL = "hark_service"
        private const val ID = 1

        @Volatile var running = false

        fun prefs(ctx: Context) = ctx.getSharedPreferences("hark_service", Context.MODE_PRIVATE)

        fun wanted(ctx: Context) = prefs(ctx).getBoolean("enabled", false)

        fun setWanted(ctx: Context, on: Boolean) {
            prefs(ctx).edit().putBoolean("enabled", on).apply()
        }

        /** Starts the service; false when Android refuses (no microphone permission, or from the background). */
        fun start(ctx: Context): Boolean = try {
            val intent = Intent(ctx, HarkService::class.java)
            if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(intent) else ctx.startService(intent)
            true
        } catch (e: Exception) {
            false
        }

        fun stop(ctx: Context) {
            ctx.stopService(Intent(ctx, HarkService::class.java))
        }
    }
}
