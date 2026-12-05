package dev.dewansh.hark.service

import android.accessibilityservice.AccessibilityService
import android.animation.ObjectAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.Looper
import android.text.Spannable
import android.text.SpannableString
import android.text.style.ForegroundColorSpan
import android.util.DisplayMetrics
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.accessibility.AccessibilityWindowInfo
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView

/** What the overlay's buttons do. */
interface OverlayActions {
    fun key()

    fun esc()

    fun copy(text: String)

    fun showOriginal(original: String)

    fun redo()
}

/** The Talk handle and the one panel docked on the keyboard's top edge. */
class Overlay(private val service: AccessibilityService, private val actions: OverlayActions) {
    private val wm = service.getSystemService(Context.WINDOW_SERVICE) as WindowManager
    private val density = service.resources.displayMetrics.density
    private val main = Handler(Looper.getMainLooper())
    private val slop = ViewConfiguration.get(service).scaledTouchSlop

    private var panel: FrameLayout? = null
    private var handle: View? = null
    private var keyboardTop = -1
    private var dragOffset = 0
    private var ui = UiState.IDLE
    private var listeningSince = 0L
    private var timerView: TextView? = null
    private var captionView: TextView? = null
    private var enabled = true
    private var reviewShowsOriginal = false

    private val tick = object : Runnable {
        override fun run() {
            val t = timerView ?: return
            val s = (System.currentTimeMillis() - listeningSince) / 1000
            t.text = "${s / 60}:${(s % 60).toString().padStart(2, '0')} · tap to finish"
            main.postDelayed(this, 500)
        }
    }

    private fun dp(v: Float) = (v * density).toInt()

    private fun screen(): Pair<Int, Int> {
        val m = DisplayMetrics()
        @Suppress("DEPRECATION")
        wm.defaultDisplay.getRealMetrics(m)
        return m.widthPixels to m.heightPixels
    }

    fun setEnabled(on: Boolean) {
        enabled = on
        if (!on) removeAll() else render(ui)
    }

    fun refreshKeyboard() {
        var top = -1
        for (w in service.windows) {
            if (w.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD) {
                val r = Rect()
                w.getBoundsInScreen(r)
                if (r.height() > 0) top = r.top
            }
        }
        if (top != keyboardTop) {
            keyboardTop = top
            render(ui)
        }
    }

    fun destroy() {
        main.removeCallbacks(tick)
        removeAll()
    }

    private fun removeAll() {
        panel?.let { runCatching { wm.removeView(it) } }
        handle?.let { runCatching { wm.removeView(it) } }
        panel = null
        handle = null
        timerView = null
    }

    fun render(next: UiState) {
        if (next.state != "ready") reviewShowsOriginal = false
        if (next.state == "listening" && ui.state != "listening") listeningSince = System.currentTimeMillis()
        val prev = ui
        ui = next
        if (!enabled) return
        val live = next.state == "listening" || next.state == "finishing" || next.state == "cleaning"
        val cv = captionView
        if (live && cv != null && prev.state == next.state && prev.warming == next.warming && panel?.parent != null) {
            cv.text = captionSpan(next)
            place()
            return
        }
        main.removeCallbacks(tick)
        timerView = null
        captionView = null
        if (next.state == "idle") {
            hidePanel()
            if (keyboardTop >= 0) showHandle() else hideHandle()
        } else {
            hideHandle()
            showPanel(buildPanel(next))
        }
    }

    private fun params(): WindowManager.LayoutParams {
        val p = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        )
        p.gravity = Gravity.TOP or Gravity.START
        return p
    }

    private fun showPanel(content: View) {
        val root = panel ?: FrameLayout(service).also { panel = it }
        root.removeAllViews()
        root.addView(content)
        place()
        if (ui.state == "listening" && timerView != null) main.post(tick)
    }

    private fun place() {
        val root = panel ?: return
        val (w, h) = screen()
        root.measure(
            View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.AT_MOST),
        )
        val height = root.measuredHeight
        val bottom = if (keyboardTop >= 0) keyboardTop else h
        val p = params()
        p.width = w
        p.height = height
        p.x = 0
        p.y = bottom - height
        if (root.parent == null) wm.addView(root, p) else wm.updateViewLayout(root, p)
    }

    private fun hidePanel() {
        panel?.let { runCatching { wm.removeView(it) } }
        panel = null
    }

    private fun hideHandle() {
        handle?.let { runCatching { wm.removeView(it) } }
        handle = null
    }

    private fun showHandle() {
        if (handle != null) return
        val v = LinearLayout(service)
        v.orientation = LinearLayout.HORIZONTAL
        v.gravity = Gravity.CENTER_VERTICAL
        v.setPadding(dp(TokenAndroid.handlePaddingX), 0, dp(TokenAndroid.handlePaddingX), 0)
        v.background = pill(TokenCaption.ink, TokenDark.lineStrong)
        v.contentDescription = "Dictate with Hark"
        v.addView(IconView(service, IconView.BARS, TokenCaption.text), LinearLayout.LayoutParams(dp(16f), dp(16f)))
        val label = TextView(service)
        label.text = "Talk"
        label.setTextColor(TokenCaption.text)
        label.setTextSize(TypedValue.COMPLEX_UNIT_SP, TokenAndroid.handleTextSize)
        label.typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT)
        lp.marginStart = dp(6f)
        v.addView(label, lp)
        val (w, _) = screen()
        v.measure(
            View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.AT_MOST),
            View.MeasureSpec.makeMeasureSpec(dp(TokenAndroid.handleHeight), View.MeasureSpec.EXACTLY),
        )
        val p = params()
        p.height = dp(TokenAndroid.handleHeight)
        p.x = w - v.measuredWidth - dp(14f)
        p.y = keyboardTop - dp(TokenAndroid.handleHeight) - dp(8f) + dragOffset
        v.setOnTouchListener(handleTouch(p))
        handle = v
        wm.addView(v, p)
    }

    private fun handleTouch(p: WindowManager.LayoutParams) = object : View.OnTouchListener {
        var downY = 0f
        var startOffset = 0
        var dragging = false
        var holding = false
        val hold = Runnable {
            holding = true
            actions.key()
        }

        override fun onTouch(v: View, e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downY = e.rawY
                    startOffset = dragOffset
                    dragging = false
                    holding = false
                    main.postDelayed(hold, TokenAndroid.holdToTalkMs.toLong())
                }
                MotionEvent.ACTION_MOVE -> if (!holding) {
                    val dy = (e.rawY - downY).toInt()
                    if (dragging || Math.abs(dy) > slop) {
                        dragging = true
                        main.removeCallbacks(hold)
                        dragOffset = startOffset + dy
                        p.y = keyboardTop - dp(TokenAndroid.handleHeight) - dp(8f) + dragOffset
                        wm.updateViewLayout(v, p)
                    }
                }
                MotionEvent.ACTION_UP -> {
                    main.removeCallbacks(hold)
                    if (!dragging) actions.key()
                }
                MotionEvent.ACTION_CANCEL -> main.removeCallbacks(hold)
            }
            return true
        }
    }

    private fun pill(fill: Int, stroke: Int): GradientDrawable {
        val d = GradientDrawable()
        d.setColor(fill)
        d.cornerRadius = dp(TokenRadius.full).toFloat()
        d.setStroke(dp(1f), stroke)
        return d
    }

    private fun panelBackground(strip: Boolean): GradientDrawable {
        val d = GradientDrawable()
        d.setColor(TokenCaption.ink)
        val r = dp(TokenAndroid.panelRadius).toFloat()
        d.cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
        d.setStroke(dp(1f), TokenDark.line)
        return d
    }

    private fun text(s: CharSequence, size: Float, color: Int, medium: Boolean = false): TextView {
        val t = TextView(service)
        t.text = s
        t.setTextColor(color)
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
        if (medium) t.typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        return t
    }

    private fun statusRow(dot: View?, label: String, detail: String?, detailColor: Int = TokenDark.muted): LinearLayout {
        val row = LinearLayout(service)
        row.orientation = LinearLayout.HORIZONTAL
        row.gravity = Gravity.CENTER_VERTICAL
        if (dot != null) {
            val lp = LinearLayout.LayoutParams(dp(if (dot is IconView) 13f else TokenOverlayDot), dp(if (dot is IconView) 13f else TokenOverlayDot))
            lp.marginEnd = dp(8f)
            row.addView(dot, lp)
        }
        row.addView(text(label, TokenAndroid.panelStatusSize, TokenCaption.text, true))
        if (detail != null) {
            val d = text(" · $detail", TokenAndroid.panelStatusSize, detailColor)
            row.addView(d)
            if (ui.state == "listening" && !ui.warming) timerView = d
        }
        return row
    }

    private fun dot(color: Int, pulse: Boolean): View {
        val v = View(service)
        val d = GradientDrawable()
        d.shape = GradientDrawable.OVAL
        d.setColor(color)
        v.background = d
        if (pulse) {
            ObjectAnimator.ofFloat(v, "alpha", 1f, 0.35f).apply {
                duration = 600
                repeatMode = ObjectAnimator.REVERSE
                repeatCount = ObjectAnimator.INFINITE
                start()
            }
        }
        return v
    }

    private fun iconButton(kind: Int, desc: String, primary: Boolean, onClick: () -> Unit): FrameLayout {
        val box = FrameLayout(service)
        val inner = IconView(service, kind, if (primary) TokenCaption.primaryInk else TokenCaption.text)
        val bg = GradientDrawable()
        bg.shape = GradientDrawable.OVAL
        bg.setColor(if (primary) TokenCaption.primary else TokenDark.raised)
        inner.background = bg
        val lp = FrameLayout.LayoutParams(dp(TokenAndroid.iconButton), dp(TokenAndroid.iconButton), Gravity.CENTER)
        box.addView(inner, lp)
        box.contentDescription = desc
        box.setOnClickListener { onClick() }
        box.minimumWidth = dp(TokenAndroid.touchTarget)
        box.minimumHeight = dp(TokenAndroid.touchTarget)
        return box
    }

    private fun textButton(label: String, color: Int = TokenCaption.text, primary: Boolean = false, onClick: () -> Unit): TextView {
        val t = text(label, TokenAndroid.textButtonTextSize, if (primary) TokenCaption.primaryInk else color, true)
        t.gravity = Gravity.CENTER
        t.minHeight = dp(TokenAndroid.textButtonHeight)
        t.setPadding(dp(12f), 0, dp(12f), 0)
        if (primary) {
            val bg = GradientDrawable()
            bg.setColor(TokenCaption.primary)
            bg.cornerRadius = dp(TokenRadius.control).toFloat()
            t.background = bg
        }
        t.setOnClickListener { onClick() }
        return t
    }

    private fun captionSpan(ui: UiState): CharSequence {
        val s = SpannableString(ui.caption.ifEmpty { if (ui.warming) "• • •" else "" })
        var words = 0
        var i = 0
        val str = s.toString()
        while (i < str.length && words < ui.stableWords) {
            while (i < str.length && str[i].isWhitespace()) i++
            while (i < str.length && !str[i].isWhitespace()) i++
            words++
        }
        if (ui.stableWords > 0 && i < str.length) {
            val dim = Color.argb((255 * 0.55f).toInt(), 255, 255, 255)
            s.setSpan(ForegroundColorSpan(dim), i, str.length, Spannable.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        return s
    }

    private fun captionText(ui: UiState): TextView {
        val t = text(captionSpan(ui), TokenAndroid.panelTextSize, TokenCaption.text, true)
        t.setLineSpacing(0f, TokenAndroid.panelTextLine / 1.2f)
        captionView = t
        return t
    }

    private fun column(strip: Boolean): LinearLayout {
        val c = LinearLayout(service)
        c.orientation = LinearLayout.VERTICAL
        c.background = panelBackground(strip)
        c.setPadding(
            dp(TokenAndroid.panelPaddingX),
            dp(TokenAndroid.panelPaddingTop),
            dp(TokenAndroid.panelPaddingX),
            dp(TokenAndroid.panelPaddingBottom),
        )
        return c
    }

    private fun gap(c: LinearLayout, v: View) {
        val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT)
        if (c.childCount > 0) lp.topMargin = dp(TokenAndroid.panelGap)
        c.addView(v, lp)
    }

    private fun strip(left: View, vararg right: View): LinearLayout {
        val c = LinearLayout(service)
        c.orientation = LinearLayout.HORIZONTAL
        c.gravity = Gravity.CENTER_VERTICAL
        c.background = panelBackground(true)
        c.setPadding(dp(TokenAndroid.panelPaddingX), 0, dp(4f), 0)
        c.minimumHeight = dp(TokenAndroid.stripHeight)
        c.addView(left, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        for (r in right) c.addView(r)
        return c
    }

    private fun buildPanel(ui: UiState): View = when (ui.state) {
        "listening" -> listening(ui)
        "finishing", "cleaning" -> tidying(ui)
        "ready" -> review(ui)
        "inserted" -> strip(
            statusRow(IconView(service, IconView.CHECK, TokenCaption.done), "Inserted", null),
            textButton("Undo", TokenCaption.focus) { actions.esc() },
            textButton("Original") { actions.showOriginal(ui.original) },
        )
        "nothing_heard" -> strip(statusRow(null, "Didn't catch that", null))
        "cancelled" -> strip(statusRow(null, "Cancelled", null))
        "error" -> strip(statusRow(IconView(service, IconView.BANG, TokenDark.attention), errorText(ui.error), null))
        else -> strip(statusRow(null, ui.state, null))
    }

    private fun errorText(kind: String?) = when (kind) {
        "mic_denied" -> "Hark can't use the microphone"
        "mic_unavailable" -> "No microphone available"
        "model_load" -> "The speech model isn't ready"
        "transcription" -> "Couldn't transcribe that"
        "insert" -> "Couldn't insert · text copied"
        else -> "Something went wrong"
    }

    private fun listening(ui: UiState): View {
        val c = column(false)
        val head = LinearLayout(service)
        head.orientation = LinearLayout.HORIZONTAL
        head.gravity = Gravity.CENTER_VERTICAL
        val label = if (ui.warming) "Listening · getting ready" else "Listening"
        val status = statusRow(dot(TokenCaption.live, true), label, if (ui.warming) null else "0:00 · tap to finish")
        head.addView(status, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        head.addView(iconButton(IconView.CROSS, "Cancel", false) { actions.esc() })
        head.addView(iconButton(IconView.STOP, "Finish", true) { actions.key() })
        gap(c, head)
        gap(c, captionText(ui))
        return c
    }

    private fun tidying(ui: UiState): View {
        val c = column(false)
        gap(c, statusRow(dot(TokenCaption.done, false), "Tidying up", null))
        gap(c, captionText(ui))
        return c
    }

    private fun review(ui: UiState): View {
        val c = column(false)
        val detail = if (ui.fixes > 0) "${ui.fixes} fixes" else null
        gap(c, statusRow(IconView(service, IconView.CHECK, TokenCaption.done), "Cleaned up", detail))
        gap(c, text(if (reviewShowsOriginal) ui.original else ui.text, TokenAndroid.panelTextSize, TokenCaption.text, true))
        val row = LinearLayout(service)
        row.orientation = LinearLayout.HORIZONTAL
        row.gravity = Gravity.CENTER_VERTICAL
        row.addView(textButton("Copy") { actions.copy(ui.text) })
        row.addView(textButton(if (reviewShowsOriginal) "Cleaned" else "Original") {
            reviewShowsOriginal = !reviewShowsOriginal
            render(ui)
        })
        row.addView(textButton("Redo") { actions.redo() })
        row.addView(View(service), LinearLayout.LayoutParams(0, 1, 1f))
        row.addView(iconButton(IconView.CROSS, "Discard", false) { actions.esc() })
        row.addView(textButton("Insert", primary = true) { actions.key() })
        gap(c, row)
        return c
    }

    private companion object {
        const val TokenOverlayDot = 8f
    }
}

/** A few drawn glyphs, so the panel needs no drawable resources. */
class IconView(ctx: Context, private val kind: Int, private val color: Int) : View(ctx) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        this.color = this@IconView.color
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }

    override fun onDraw(c: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        paint.strokeWidth = maxOf(1.5f, w / 10f)
        when (kind) {
            CROSS -> {
                c.drawLine(w * .32f, h * .32f, w * .68f, h * .68f, paint)
                c.drawLine(w * .68f, h * .32f, w * .32f, h * .68f, paint)
            }
            STOP -> {
                paint.style = Paint.Style.FILL
                c.drawRoundRect(w * .34f, h * .34f, w * .66f, h * .66f, w * .06f, w * .06f, paint)
                paint.style = Paint.Style.STROKE
            }
            CHECK -> {
                c.drawLine(w * .17f, h * .54f, w * .42f, h * .75f, paint)
                c.drawLine(w * .42f, h * .75f, w * .83f, h * .29f, paint)
            }
            BANG -> {
                c.drawLine(w * .5f, h * .15f, w * .5f, h * .6f, paint)
                c.drawPoint(w * .5f, h * .85f, paint)
            }
            BARS -> {
                c.drawLine(w * .15f, h * .4f, w * .15f, h * .6f, paint)
                c.drawLine(w * .35f, h * .25f, w * .35f, h * .75f, paint)
                c.drawLine(w * .55f, h * .15f, w * .55f, h * .85f, paint)
                c.drawLine(w * .75f, h * .3f, w * .75f, h * .7f, paint)
            }
        }
    }

    companion object {
        const val CROSS = 0
        const val STOP = 1
        const val CHECK = 2
        const val BANG = 3
        const val BARS = 4
    }
}
