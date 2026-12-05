package dev.dewansh.hark.service

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

/** `dev.dewansh.hark/service`: how the Flutter app sees and controls the dictation service. */
object ServiceChannel : MethodChannel.MethodCallHandler, EventChannel.StreamHandler {
    private const val METHODS = "dev.dewansh.hark/service"
    private const val EVENTS = "dev.dewansh.hark/service/events"
    private const val REQUEST = 4711

    private val main = Handler(Looper.getMainLooper())
    private var activity: Activity? = null
    private var sink: EventChannel.EventSink? = null
    private var pending: MethodChannel.Result? = null
    private var pendingPermission = ""
    private val listener: () -> Unit = { emit() }

    fun register(engine: FlutterEngine, activity: Activity) {
        this.activity = activity
        MethodChannel(engine.dartExecutor.binaryMessenger, METHODS).setMethodCallHandler(this)
        EventChannel(engine.dartExecutor.binaryMessenger, EVENTS).setStreamHandler(this)
        Dictation.ensureStarted(activity)
        if (HarkService.wanted(activity) && ServiceStatus.granted(activity, Manifest.permission.RECORD_AUDIO)) HarkService.start(activity)
    }

    fun unregister() {
        activity = null
    }

    override fun onListen(arguments: Any?, events: EventChannel.EventSink?) {
        sink = events
        Dictation.changed.add(listener)
        emit()
    }

    override fun onCancel(arguments: Any?) {
        sink = null
        Dictation.changed.remove(listener)
    }

    /** Pushes the current status to Dart; call after returning from a settings screen. */
    fun emit() {
        val a = activity ?: return
        val s = sink ?: return
        main.post { s.success(ServiceStatus.read(a).toMap()) }
    }

    fun onPermissionResult(requestCode: Int) {
        if (requestCode != REQUEST) return
        val a = activity
        pending?.success(a != null && ServiceStatus.granted(a, pendingPermission))
        pending = null
        emit()
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        val a = activity
        if (a == null) {
            result.error("no_activity", "The app is not in the foreground", null)
            return
        }
        when (call.method) {
            "status" -> result.success(ServiceStatus.read(a).toMap())
            "openAccessibilitySettings" -> open(a, Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS), result)
            "requestOverlayPermission" ->
                open(a, Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${a.packageName}")), result)
            "requestIgnoreBatteryOptimizations" ->
                open(a, Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${a.packageName}")), result)
            "requestMicrophone" -> ask(a, Manifest.permission.RECORD_AUDIO, result)
            "requestNotifications" ->
                if (Build.VERSION.SDK_INT >= 33) ask(a, Manifest.permission.POST_NOTIFICATIONS, result) else result.success(true)
            "setServiceEnabled" -> setEnabled(a, enabledArgument(call), result)
            "testDictation" -> testDictation(a, result)
            else -> result.notImplemented()
        }
    }

    private fun enabledArgument(call: MethodCall): Boolean = when (val v = call.arguments) {
        is Boolean -> v
        is Map<*, *> -> v["enabled"] as? Boolean ?: false
        else -> false
    }

    private fun open(a: Activity, intent: Intent, result: MethodChannel.Result) {
        a.startActivity(intent)
        result.success(null)
    }

    private fun ask(a: Activity, permission: String, result: MethodChannel.Result) {
        if (ServiceStatus.granted(a, permission)) {
            result.success(true)
            return
        }
        pending?.success(false)
        pending = result
        pendingPermission = permission
        a.requestPermissions(arrayOf(permission), REQUEST)
    }

    private fun setEnabled(a: Activity, on: Boolean, result: MethodChannel.Result) {
        if (!on) {
            HarkService.setWanted(a, false)
            HarkService.stop(a)
            result.success(null)
            emit()
            return
        }
        if (!ServiceStatus.granted(a, Manifest.permission.RECORD_AUDIO)) {
            result.error("microphone", "The microphone permission is needed first", null)
            return
        }
        HarkService.setWanted(a, true)
        if (HarkService.start(a)) result.success(null) else result.error("start_failed", "Android refused to start the service", null)
        emit()
    }

    private fun testDictation(a: Activity, result: MethodChannel.Result) {
        if (!ServiceStatus.granted(a, Manifest.permission.RECORD_AUDIO)) {
            result.error("microphone", "The microphone permission is needed first", null)
            return
        }
        if (!Dictation.ensureStarted(a)) {
            result.error("start_failed", "The speech engine did not start", null)
            return
        }
        if (!Dictation.ui.dictating) Dictation.key()
        result.success(null)
    }
}
