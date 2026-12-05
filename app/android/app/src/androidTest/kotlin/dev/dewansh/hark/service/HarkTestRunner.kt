package dev.dewansh.hark.service

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.util.Log
import android.widget.EditText
import java.io.File
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * A bare Instrumentation instead of AndroidJUnitRunner: the JUnit runner connects UiAutomation,
 * which keeps every other accessibility service (ours included) from binding.
 *
 * Dictates jfk.wav into a real EditText through the real AccessibilityService. The script grants the
 * permissions and installs the APKs first (see scripts/android-service-test.sh).
 */
class HarkTestRunner : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        super.onStart()
        val out = Bundle()
        var code = Activity.RESULT_OK
        try {
            run(out)
        } catch (t: Throwable) {
            Log.e("HarkTest", "failed", t)
            code = Activity.RESULT_CANCELED
            out.putString("error", "$t")
        }
        finish(code, out)
    }

    private fun waitFor(what: String, seconds: Long, cond: () -> Boolean) {
        val end = System.currentTimeMillis() + seconds * 1000
        while (System.currentTimeMillis() < end) {
            if (cond()) return
            Thread.sleep(200)
        }
        throw AssertionError("timed out waiting for $what (state ${Dictation.ui})")
    }

    private fun enableAccessibility() {
        val ctx = targetContext
        val name = "${ctx.packageName}/${HarkAccessibilityService::class.java.name}"
        val cr = ctx.contentResolver
        Settings.Secure.putInt(cr, Settings.Secure.ACCESSIBILITY_ENABLED, 0)
        Settings.Secure.putString(cr, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, "")
        Thread.sleep(1500)
        Settings.Secure.putString(cr, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, name)
        Settings.Secure.putInt(cr, Settings.Secure.ACCESSIBILITY_ENABLED, 1)
    }

    private fun run(out: Bundle) {
        val ctx = targetContext
        enableAccessibility()
        waitFor("the accessibility service", 90) { HarkAccessibilityService.instance != null }
        check(Dictation.ensureStarted(ctx)) { "the host did not start" }
        File(Dictation.root(ctx), "config.toml").writeText("[engine]\nname = \"moonshine-tiny\"\nthreads = 4\n")
        val err = Native.downloadModel("moonshine-tiny")
        check(err.isEmpty()) { "model download: $err" }

        val wav = File(ctx.cacheDir, "jfk.wav")
        if (!wav.exists() || wav.length() < 1000) {
            URL("https://github.com/ggml-org/whisper.cpp/raw/master/samples/jfk.wav").openStream().use { i ->
                wav.outputStream().use { i.copyTo(it) }
            }
        }
        val finished = CountDownLatch(1)
        Dictation.sourceFactory = { WavSource(wav, 4f) { finished.countDown() } }

        val activity = startActivitySync(
            Intent(ctx, TestFieldActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        ) as TestFieldActivity
        val field: EditText = activity.field
        val service = HarkAccessibilityService.instance!!
        waitFor("the field to take input focus", 30) { service.insertion?.focusedField() != null }

        runOnMainSync { Dictation.key() }
        waitFor("listening", 30) { Dictation.ui.state == "listening" && !Dictation.ui.warming }
        check(finished.await(60, TimeUnit.SECONDS)) { "the audio source never finished" }
        runOnMainSync { Dictation.key() }
        waitFor("the text to be inserted", 90) { Dictation.ui.state == "inserted" }

        var text = ""
        runOnMainSync { text = field.text.toString() }
        Log.i("HarkTest", "HARK_A1 inserted: $text")
        out.putString("inserted", text)
        check(text.lowercase().contains("ask not what your country")) { "unexpected text: $text" }

        runOnMainSync { Dictation.esc() }
        waitFor("undo", 10) { Dictation.ui.state == "idle" }
        runOnMainSync { text = field.text.toString() }
        check(text.isEmpty()) { "undo left: $text" }
        out.putString("result", "HARK_A1_OK")
    }
}
