package dev.dewansh.hark.service

import android.Manifest
import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import java.io.File
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Dictates jfk.wav into a real EditText through the real AccessibilityService. The script
 * installs the APKs and enables the service first (see scripts/android-service-test.sh).
 */
@RunWith(AndroidJUnit4::class)
class ServiceDictationTest {
    @get:Rule
    val grant: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.RECORD_AUDIO, Manifest.permission.POST_NOTIFICATIONS)

    private val inst = InstrumentationRegistry.getInstrumentation()
    private val ctx = inst.targetContext

    private fun waitFor(what: String, seconds: Long, cond: () -> Boolean) {
        val end = System.currentTimeMillis() + seconds * 1000
        while (System.currentTimeMillis() < end) {
            if (cond()) return
            Thread.sleep(200)
        }
        throw AssertionError("timed out waiting for $what (state ${Dictation.ui})")
    }

    // Force-stopping the app for the instrumentation switches its accessibility service off.
    private fun enableAccessibility() {
        val name = "${ctx.packageName}/${HarkAccessibilityService::class.java.name}"
        val cr = ctx.contentResolver
        android.provider.Settings.Secure.putString(cr, android.provider.Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, name)
        android.provider.Settings.Secure.putInt(cr, android.provider.Settings.Secure.ACCESSIBILITY_ENABLED, 1)
    }

    private fun main(block: () -> Unit) = inst.runOnMainSync(block)

    @Test
    fun dictatesIntoAnEditTextThroughTheAccessibilityService() {
        enableAccessibility()
        waitFor("the accessibility service", 90) { HarkAccessibilityService.instance != null }
        assertTrue(Dictation.ensureStarted(ctx))
        val root = Dictation.root(ctx)
        File(root, "config.toml").writeText("[engine]\nname = \"moonshine-tiny\"\nthreads = 4\n")
        assertEquals("", Native.downloadModel("moonshine-tiny"))

        val wav = File(ctx.cacheDir, "jfk.wav")
        if (!wav.exists() || wav.length() < 1000) {
            URL("https://github.com/ggml-org/whisper.cpp/raw/master/samples/jfk.wav").openStream().use { i ->
                wav.outputStream().use { i.copyTo(it) }
            }
        }
        val finished = CountDownLatch(1)
        Dictation.sourceFactory = { WavSource(wav, 4f) { finished.countDown() } }

        var field: android.widget.EditText? = null
        val scenario = ActivityScenario.launch<TestFieldActivity>(
            Intent(ctx, TestFieldActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
        scenario.onActivity { field = it.field }
        val service = HarkAccessibilityService.instance!!
        waitFor("the field to take input focus", 30) { service.insertion?.focusedField() != null }

        main { Dictation.key() }
        waitFor("listening", 30) { Dictation.ui.state == "listening" && !Dictation.ui.warming }
        assertTrue("the audio source never finished", finished.await(60, TimeUnit.SECONDS))
        main { Dictation.key() }
        waitFor("the text to be inserted", 90) { Dictation.ui.state == "inserted" }

        var text = ""
        main { text = field!!.text.toString() }
        println("HARK_A1 inserted: $text")
        assertTrue(text, text.lowercase().contains("ask not what your country"))
        assertNotNull(Dictation.ui.original)

        main { Dictation.esc() }
        waitFor("undo", 10) { Dictation.ui.state == "idle" }
        main { text = field!!.text.toString() }
        assertEquals("", text)
        scenario.close()
    }
}
