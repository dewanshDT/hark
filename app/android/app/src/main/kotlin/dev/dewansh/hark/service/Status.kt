package dev.dewansh.hark.service

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.PowerManager
import android.provider.Settings

/** The map the `status()` method and the event channel carry. */
data class ServiceStatus(
    val running: Boolean,
    val dictating: Boolean,
    val accessibility: Boolean,
    val overlay: Boolean,
    val microphone: Boolean,
    val notifications: Boolean,
    val batteryUnrestricted: Boolean,
) {
    fun toMap(): Map<String, Boolean> = mapOf(
        "running" to running,
        "dictating" to dictating,
        "accessibility" to accessibility,
        "overlay" to overlay,
        "microphone" to microphone,
        "notifications" to notifications,
        "batteryUnrestricted" to batteryUnrestricted,
    )

    companion object {
        fun read(ctx: Context): ServiceStatus {
            val accessibility = accessibilityEnabled(ctx)
            return ServiceStatus(
                running = HarkService.running,
                dictating = Dictation.ui.dictating,
                accessibility = accessibility,
                overlay = accessibility || Settings.canDrawOverlays(ctx),
                microphone = granted(ctx, Manifest.permission.RECORD_AUDIO),
                notifications = Build.VERSION.SDK_INT < 33 || granted(ctx, Manifest.permission.POST_NOTIFICATIONS),
                batteryUnrestricted = (ctx.getSystemService(Context.POWER_SERVICE) as PowerManager)
                    .isIgnoringBatteryOptimizations(ctx.packageName),
            )
        }

        fun granted(ctx: Context, permission: String) =
            ctx.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

        fun accessibilityEnabled(ctx: Context): Boolean {
            val on = Settings.Secure.getInt(ctx.contentResolver, Settings.Secure.ACCESSIBILITY_ENABLED, 0) == 1
            if (!on) return false
            val list = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
            val me = ComponentName(ctx, HarkAccessibilityService::class.java)
            return list.split(':').any {
                val c = ComponentName.unflattenFromString(it)
                c != null && c == me
            }
        }
    }
}
