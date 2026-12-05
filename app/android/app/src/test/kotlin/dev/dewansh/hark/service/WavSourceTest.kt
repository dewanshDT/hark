package dev.dewansh.hark.service

import java.io.ByteArrayOutputStream
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class WavSourceTest {
    private fun wav(samples: ShortArray): File {
        val out = ByteArrayOutputStream()
        fun le(v: Int, n: Int) = repeat(n) { out.write((v shr (8 * it)) and 0xFF) }
        out.write("RIFF".toByteArray())
        le(36 + samples.size * 2, 4)
        out.write("WAVEfmt ".toByteArray())
        le(16, 4); le(1, 2); le(1, 2); le(16000, 4); le(32000, 4); le(2, 2); le(16, 2)
        out.write("LIST".toByteArray())
        le(3, 4)
        out.write(byteArrayOf(1, 2, 3, 0))
        out.write("data".toByteArray())
        le(samples.size * 2, 4)
        samples.forEach { le(it.toInt(), 2) }
        return File.createTempFile("hark", ".wav").also { it.writeBytes(out.toByteArray()); it.deleteOnExit() }
    }

    @Test fun readsPcm16SkippingOtherChunks() {
        val s = WavSource.readWav(wav(shortArrayOf(0, 16384, -16384, Short.MIN_VALUE)))
        assertEquals(4, s.size)
        assertEquals(0.5f, s[1], 1e-6f)
        assertEquals(-0.5f, s[2], 1e-6f)
        assertEquals(-1f, s[3], 1e-6f)
    }
}
