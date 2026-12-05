package dev.dewansh.hark.service

import android.Manifest
import android.content.Context
import android.os.Handler
import android.os.Looper
import java.io.File

/** Glue between the Rust session host, the microphone and the accessibility surfaces. Main thread only unless noted. */
object Dictation : NativeListener {
    private val main = Handler(Looper.getMainLooper())
    private var started = false
    private var source: PcmSource? = null
    private lateinit var appContext: Context

    @Volatile var ui: UiState = UiState.IDLE
        private set

    /** Replaced by tests to feed a WAV instead of the microphone. */
    @Volatile var sourceFactory: () -> PcmSource = { MicSource() }

    val changed = mutableListOf<() -> Unit>()

    fun root(ctx: Context) = File(ctx.filesDir, "hark")

    /** Loads the library and starts the host once per process; [root] holds config, data and models. */
    @Synchronized
    fun ensureStarted(ctx: Context, root: File = root(ctx)): Boolean {
        if (started) return true
        appContext = ctx.applicationContext
        root.mkdirs()
        Native.load()
        started = Native.init(
            File(root, "config.toml").path,
            File(root, "data").path,
            File(root, "models").path,
            this,
        )
        return started
    }

    @Synchronized
    fun stop() {
        if (!started) return
        source?.stop()
        source = null
        Native.shutdown()
        started = false
        ui = UiState.IDLE
        main.post { HarkAccessibilityService.instance?.overlay?.render(ui) }
    }

    override fun onEvent(json: String) {
        main.post {
            val event = try {
                HostEvent.parse(json)
            } catch (e: Exception) {
                null
            } ?: return@post
            handle(event)
        }
    }

    private fun handle(event: HostEvent) {
        when (event) {
            is HostEvent.State -> {
                ui = event.ui
                HarkAccessibilityService.instance?.overlay?.render(event.ui)
                changed.toList().forEach { it() }
            }
            HostEvent.StartMic -> startMic()
            HostEvent.StopMic -> {
                source?.stop()
                source = null
            }
            is HostEvent.Insert -> {
                val ok = HarkAccessibilityService.instance?.insertion?.insert(event.text) ?: false
                Native.inserted(ok)
            }
            HostEvent.Undo -> HarkAccessibilityService.instance?.insertion?.undo()
        }
    }

    private fun startMic() {
        source?.stop()
        val src = sourceFactory()
        if (src is MicSource && !ServiceStatus.granted(appContext, Manifest.permission.RECORD_AUDIO)) {
            Native.micFailed(true)
            return
        }
        try {
            src.start { buf, n -> Native.audio(buf, n) }
            source = src
        } catch (e: MicException) {
            Native.micFailed(e.denied)
        }
    }

    /** The talk control: starts, finishes, or inserts in review. */
    fun key() {
        if (!started) return
        if (!ui.dictating && ui.state != "ready") {
            val service = HarkAccessibilityService.instance
            Native.target(service?.insertion?.focusedPackage()?.let { service.appLabel(it) } ?: "")
        }
        Native.key()
    }

    fun esc() {
        if (started) Native.esc()
    }

    fun trim() {
        if (started && !ui.dictating) Native.unload()
    }
}
