package dev.dewansh.hark.service

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.io.File

class MicException(val denied: Boolean, message: String) : Exception(message)

/** Where dictation audio comes from: 16 kHz mono floats pushed to [sink]. */
interface PcmSource {
    fun start(sink: (FloatArray, Int) -> Unit)

    fun stop()
}

const val SAMPLE_RATE = 16_000

class MicSource : PcmSource {
    private var record: AudioRecord? = null
    private var thread: Thread? = null

    @Volatile private var running = false

    @SuppressLint("MissingPermission")
    override fun start(sink: (FloatArray, Int) -> Unit) {
        val min = AudioRecord.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_FLOAT)
        val rec = try {
            AudioRecord(
                MediaRecorder.AudioSource.VOICE_RECOGNITION,
                SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_FLOAT,
                maxOf(min, SAMPLE_RATE / 2 * 4),
            )
        } catch (e: SecurityException) {
            throw MicException(true, "microphone permission missing")
        } catch (e: RuntimeException) {
            throw MicException(false, "microphone unavailable")
        }
        if (rec.state != AudioRecord.STATE_INITIALIZED) {
            rec.release()
            throw MicException(false, "microphone unavailable")
        }
        try {
            rec.startRecording()
        } catch (e: IllegalStateException) {
            rec.release()
            throw MicException(false, "microphone busy")
        }
        record = rec
        running = true
        thread = Thread({
            val buf = FloatArray(SAMPLE_RATE / 10)
            while (running) {
                val n = rec.read(buf, 0, buf.size, AudioRecord.READ_BLOCKING)
                if (n > 0) sink(buf, n) else if (n < 0) break
            }
        }, "hark-mic").also { it.start() }
    }

    override fun stop() {
        running = false
        thread?.join(500)
        record?.let {
            try {
                it.stop()
            } catch (_: IllegalStateException) {
            }
            it.release()
        }
        record = null
    }
}

/** Replays a 16 kHz mono 16-bit WAV, for tests. [speed] 1 is real time. */
class WavSource(private val file: File, private val speed: Float = 1f, private val onFinished: () -> Unit = {}) : PcmSource {
    @Volatile private var running = false
    private var thread: Thread? = null

    override fun start(sink: (FloatArray, Int) -> Unit) {
        val samples = readWav(file)
        running = true
        thread = Thread({
            val step = SAMPLE_RATE / 10
            var at = 0
            val buf = FloatArray(step)
            while (running && at < samples.size) {
                val n = minOf(step, samples.size - at)
                System.arraycopy(samples, at, buf, 0, n)
                sink(buf, n)
                at += n
                Thread.sleep((100 / speed).toLong())
            }
            if (running) {
                val silence = FloatArray(step)
                repeat(12) { if (running) sink(silence, step) }
                onFinished()
            }
        }, "hark-wav").also { it.start() }
    }

    override fun stop() {
        running = false
    }

    companion object {
        fun readWav(file: File): FloatArray {
            val b = file.readBytes()
            var p = 12
            while (p + 8 <= b.size) {
                val id = String(b, p, 4, Charsets.US_ASCII)
                val size = le32(b, p + 4)
                if (id == "data") {
                    val end = minOf(b.size, p + 8 + size)
                    val out = FloatArray((end - p - 8) / 2)
                    for (i in out.indices) {
                        val lo = b[p + 8 + 2 * i].toInt() and 0xFF
                        val hi = b[p + 9 + 2 * i].toInt()
                        out[i] = ((hi shl 8) or lo).toShort() / 32768f
                    }
                    return out
                }
                p += 8 + size + (size and 1)
            }
            return FloatArray(0)
        }

        private fun le32(b: ByteArray, at: Int) =
            (b[at].toInt() and 0xFF) or ((b[at + 1].toInt() and 0xFF) shl 8) or
                ((b[at + 2].toInt() and 0xFF) shl 16) or ((b[at + 3].toInt() and 0xFF) shl 24)
    }
}
