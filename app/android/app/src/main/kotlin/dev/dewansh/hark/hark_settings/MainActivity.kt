package dev.dewansh.hark.hark_settings

import dev.dewansh.hark.service.ServiceChannel
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        ServiceChannel.register(flutterEngine, this)
        UpdateInstaller(this).register(flutterEngine)
    }

    override fun onResume() {
        super.onResume()
        ServiceChannel.emit()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        ServiceChannel.onPermissionResult(requestCode)
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        ServiceChannel.unregister()
        super.cleanUpFlutterEngine(flutterEngine)
    }
}
