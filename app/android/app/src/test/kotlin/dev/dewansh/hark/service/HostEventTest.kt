package dev.dewansh.hark.service

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Parses the lines `hark-session` serialises (the same fixture its Rust test checks). */
class HostEventTest {
    private val events = File("../../../crates/hark-session/tests/fixtures/events.jsonl")
        .readLines()
        .map { HostEvent.parse(it)!! }

    @Test fun parsesEveryFixtureLine() {
        assertEquals(8, events.size)
    }

    @Test fun states() {
        val warming = (events[0] as HostEvent.State).ui
        assertEquals("listening", warming.state)
        assertTrue(warming.warming && warming.dictating)
        assertEquals("Messages", warming.target)
        assertNull(warming.error)
        val ready = (events[1] as HostEvent.State).ui
        assertEquals(3, ready.fixes)
        assertEquals("yes we are um", ready.original)
        assertNull(ready.target)
        assertEquals("mic_denied", (events[2] as HostEvent.State).ui.error)
    }

    @Test fun effects() {
        assertEquals(HostEvent.StartMic, events[3])
        assertEquals(HostEvent.StopMic, events[4])
        assertEquals(HostEvent.Insert("Hello there", 12L), events[5])
        assertEquals(HostEvent.Insert("x", null), events[6])
        assertEquals(HostEvent.Undo, events[7])
    }
}
