package dev.dewansh.hark.service

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TextSpliceTest {
    @Test fun insertsIntoAnEmptyField() {
        val r = TextSplice.splice("", 0, 0, "Hello there")
        assertEquals("Hello there", r.text)
        assertEquals(11, r.caret)
    }

    @Test fun unknownSelectionAppends() {
        val r = TextSplice.splice("Hi", -1, -1, "there")
        assertEquals("Hi there", r.text)
    }

    @Test fun addsASpaceAfterAWord() {
        assertEquals("Are we there", TextSplice.splice("Are we", 6, 6, "there").text)
    }

    @Test fun noSpaceAfterWhitespaceOrBeforePunctuation() {
        assertEquals("Hi there", TextSplice.splice("Hi ", 3, 3, "there").text)
        assertEquals("Hi, ok", TextSplice.splice("Hi", 2, 2, ", ok").text)
    }

    @Test fun addsASpaceBeforeAFollowingWord() {
        val r = TextSplice.splice("Hello world", 6, 6, "big")
        assertEquals("Hello big world", r.text)
        assertEquals(9, r.caret)
    }

    @Test fun replacesTheSelection() {
        val r = TextSplice.splice("Send it to Bob now", 11, 14, "Priya")
        assertEquals("Send it to Priya now", r.text)
        assertEquals("Bob", r.record.replaced)
    }

    @Test fun reversedSelectionIsNormalised() {
        assertEquals("a X c", TextSplice.splice("a b c", 3, 2, "X").text)
    }

    @Test fun undoRestoresTheReplacedText() {
        val r = TextSplice.splice("Send it to Bob now", 11, 14, "Priya")
        val back = TextSplice.swap(r.text, r.record, r.record.replaced)
        assertEquals("Send it to Bob now", back!!.text)
    }

    @Test fun undoRefusesWhenTheFieldChanged() {
        val r = TextSplice.splice("Hi", 2, 2, "there")
        assertNull(TextSplice.swap(r.text + "!", r.record.copy(end = r.record.end + 1), ""))
        assertNull(TextSplice.swap("Hi everyone", r.record, ""))
    }

    @Test fun swapToOriginalCanBeUndone() {
        val r = TextSplice.splice("", 0, 0, "Yes, we are.")
        val raw = TextSplice.swap(r.text, r.record, "yes we are um")!!
        assertEquals("yes we are um", raw.text)
        assertEquals("", TextSplice.swap(raw.text, raw.record, raw.record.replaced)!!.text)
    }
}
