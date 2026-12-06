package dev.dewansh.hark.service

import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.view.accessibility.AccessibilityNodeInfo

/** Puts dictated text into the focused editable field through the accessibility service. */
class Insertion(private val service: AccessibilityService) {
    private var last: SpliceRecord? = null

    fun focusedField(): AccessibilityNodeInfo? {
        val root = service.rootInActiveWindow ?: return null
        val node = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return null
        return if (node.isEditable && !node.isPassword) node else null
    }

    fun focusedPackage(): String? = focusedField()?.packageName?.toString()

    private fun fieldText(node: AccessibilityNodeInfo): String {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && node.isShowingHintText) return ""
        return node.text?.toString() ?: ""
    }

    private fun setText(node: AccessibilityNodeInfo, text: String, caret: Int): Boolean {
        val args = Bundle()
        args.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
        if (!node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)) return false
        node.refresh()
        if (fieldText(node) != text) return false
        val sel = Bundle()
        sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, caret)
        sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, caret)
        node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, sel)
        return true
    }

    /** Inserts [text] at the caret or over the selection. On failure the text is left on the clipboard. */
    fun insert(text: String): Boolean {
        for (attempt in 0..1) {
            val node = focusedField() ?: continue
            val current = fieldText(node)
            val result = TextSplice.splice(current, node.textSelectionStart, node.textSelectionEnd, text)
            if (setText(node, result.text, result.caret)) {
                last = result.record
                return true
            }
        }
        last = null
        val node = focusedField()
        copy(text)
        if (node != null) {
            val ok = node.performAction(AccessibilityNodeInfo.ACTION_PASTE)
            if (ok) return true
        }
        return false
    }

    /** Takes the last insert back, unless the user edited it since. */
    fun undo(): Boolean = swapLast { it.replaced }

    /** Replaces the last insert with [original], the raw engine text. */
    fun showOriginal(original: String): Boolean = swapLast { original }

    private fun swapLast(with: (SpliceRecord) -> String): Boolean {
        val record = last ?: return false
        val node = focusedField() ?: return false
        val result = TextSplice.swap(fieldText(node), record, with(record)) ?: return false
        val ok = setText(node, result.text, result.caret)
        last = if (ok) result.record else null
        return ok
    }

    fun copy(text: String) {
        val cm = service.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText("Hark", text))
    }
}
