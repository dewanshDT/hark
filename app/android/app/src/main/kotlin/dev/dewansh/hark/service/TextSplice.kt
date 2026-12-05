package dev.dewansh.hark.service

/** Where inserted text went, enough to take it back or swap it. */
data class SpliceRecord(val start: Int, val end: Int, val inserted: String, val replaced: String)

data class SpliceResult(val text: String, val caret: Int, val record: SpliceRecord)

/** Pure text arithmetic for inserting dictation into an editable field. */
object TextSplice {
    /**
     * Puts [insert] over the selection `[selStart, selEnd)` of [current]. A negative selection
     * means "unknown" and appends. Adds a space on a side that would glue two words together.
     */
    fun splice(current: String, selStart: Int, selEnd: Int, insert: String): SpliceResult {
        val len = current.length
        var a = if (selStart < 0) len else selStart.coerceIn(0, len)
        var b = if (selEnd < 0) len else selEnd.coerceIn(0, len)
        if (a > b) {
            val t = a
            a = b
            b = t
        }
        val before = current.substring(0, a)
        val replaced = current.substring(a, b)
        val after = current.substring(b)
        val lead = if (before.isNotEmpty() && !before.last().isWhitespace() && insert.firstOrNull()?.isLetterOrDigit() == true) " " else ""
        val tail = if (after.isNotEmpty() && after.first().isLetterOrDigit() && insert.lastOrNull()?.let { !it.isWhitespace() } == true) " " else ""
        val piece = lead + insert + tail
        val start = a
        val end = a + piece.length
        return SpliceResult(before + piece + after, end - tail.length, SpliceRecord(start, end, piece, replaced))
    }

    /**
     * Swaps the span of [record] for [with] when the field still holds exactly what was
     * inserted there. Returns null when the user changed it since, so nothing is clobbered.
     */
    fun swap(current: String, record: SpliceRecord, with: String): SpliceResult? {
        if (record.end > current.length || current.substring(record.start, record.end) != record.inserted) return null
        val text = current.substring(0, record.start) + with + current.substring(record.end)
        val end = record.start + with.length
        return SpliceResult(text, end, SpliceRecord(record.start, end, with, record.replaced))
    }
}
