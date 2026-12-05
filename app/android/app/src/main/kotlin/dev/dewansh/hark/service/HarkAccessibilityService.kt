package dev.dewansh.hark.service

import android.accessibilityservice.AccessibilityService
import android.content.ComponentCallbacks2
import android.content.pm.PackageManager
import android.view.accessibility.AccessibilityEvent

class HarkAccessibilityService : AccessibilityService(), OverlayActions {
    var overlay: Overlay? = null
        private set
    var insertion: Insertion? = null
        private set

    override fun onServiceConnected() {
        instance = this
        overlay = Overlay(this, this)
        insertion = Insertion(this)
        Dictation.ensureStarted(this)
        overlay?.refreshKeyboard()
        overlay?.render(Dictation.ui)
        if (HarkService.wanted(this)) HarkService.start(this)
        Dictation.changed.toList().forEach { it() }
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        when (event.eventType) {
            AccessibilityEvent.TYPE_WINDOWS_CHANGED,
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED,
            AccessibilityEvent.TYPE_VIEW_FOCUSED,
            -> overlay?.refreshKeyboard()
        }
    }

    override fun onInterrupt() {}

    override fun onTrimMemory(level: Int) {
        if (level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) Dictation.trim()
    }

    override fun onUnbind(intent: android.content.Intent?): Boolean {
        overlay?.destroy()
        overlay = null
        insertion = null
        if (instance === this) instance = null
        Dictation.changed.toList().forEach { it() }
        return super.onUnbind(intent)
    }

    fun appLabel(pkg: String): String = try {
        packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString()
    } catch (e: PackageManager.NameNotFoundException) {
        pkg
    }

    override fun key() = Dictation.key()

    override fun esc() = Dictation.esc()

    override fun copy(text: String) {
        insertion?.copy(text)
    }

    override fun showOriginal(original: String) {
        insertion?.showOriginal(original)
    }

    override fun redo() {
        Dictation.esc()
        Dictation.key()
    }

    companion object {
        @Volatile var instance: HarkAccessibilityService? = null
    }
}
