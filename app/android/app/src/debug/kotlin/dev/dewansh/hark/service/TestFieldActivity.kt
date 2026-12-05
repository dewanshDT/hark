package dev.dewansh.hark.service

import android.app.Activity
import android.os.Bundle
import android.view.WindowManager
import android.widget.EditText

/** A bare text field the instrumented test dictates into. Debug builds only. */
class TestFieldActivity : Activity() {
    lateinit var field: EditText

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON or WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED)
        field = EditText(this)
        field.hint = "Dictate here"
        setContentView(field)
        field.requestFocus()
    }
}
