package dev.ferrisidea.mobile

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.text.Editable
import android.text.InputType
import android.text.Layout
import android.text.Spanned
import android.text.TextWatcher
import android.text.style.ForegroundColorSpan
import android.util.TypedValue
import android.view.GestureDetector
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.OverScroller
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.res.ResourcesCompat
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.HighlightKind
import uniffi.ferris_idea_mobile.HighlightRun
import uniffi.ferris_idea_mobile.Highlighter

/** A larger file opens without highlighting (SPEC-0382 behaviour 15; the core keeps this limit). */
private const val HIGHLIGHT_MAX_BYTES = 1 shl 20

/** The scheme's colour of a part of code. */
internal fun Tokens.Palette.colour(kind: HighlightKind): Color =
    when (kind) {
        HighlightKind.KEYWORD -> keyword
        HighlightKind.STRING -> string
        HighlightKind.NUMBER -> number
        HighlightKind.COMMENT -> comment
        HighlightKind.FUNCTION -> function
        HighlightKind.TYPE -> type
        HighlightKind.METADATA -> metadata
        HighlightKind.ESCAPE -> escape
    }

private fun Tokens.Palette.of(kind: HighlightKind) = colour(kind).toArgb()

/** What to replace so that `old` becomes `new`: from, to and the text; `null` when they are equal. */
internal fun replacement(old: String, new: String): Triple<Int, Int, String>? {
    if (old == new) return null
    val most = minOf(old.length, new.length)
    var start = 0
    while (start < most && old[start] == new[start]) start++
    var end = 0
    while (end < most - start && old[old.length - 1 - end] == new[new.length - 1 - end]) end++
    return Triple(start, old.length - end, new.substring(start, new.length - end))
}

/** Where each line starts. */
internal fun lineStarts(text: String): IntArray {
    val starts = mutableListOf(0)
    var at = text.indexOf('\n')
    while (at >= 0) {
        starts += at + 1
        at = text.indexOf('\n', at + 1)
    }
    return starts.toIntArray()
}

/** The line of a place in the text, from 0. */
internal fun lineOf(starts: IntArray, at: Int): Int = starts.binarySearch(at).let { if (it < 0) -it - 2 else it }

/** A change of the text and the selection after it. */
internal data class Indent(val from: Int, val to: Int, val text: String, val selection: Pair<Int, Int>)

/**
 * What Tab makes of a selection, and Shift+Tab with `back`, as on the desktop (SPEC-0057 behaviour 6): several
 * lines move by one step, within a line the caret goes to the next step; back always moves the lines. A file
 * indented with tabs gets one, any other four spaces. `null` when nothing changes.
 */
internal fun indented(text: String, from: Int, to: Int, back: Boolean): Indent? {
    val unit = if (text.startsWith("\t") || "\n\t" in text) "\t" else "    "
    val first = text.lastIndexOf('\n', from - 1) + 1
    if (!back && '\n' !in text.substring(from, to)) {
        val step = if (unit == "\t") unit else " ".repeat(4 - (from - first) % 4)
        return Indent(from, to, step, from + step.length to from + step.length)
    }
    // A line whose start only ends the selection is not part of it.
    val end = text.indexOf('\n', if (to > from && text[to - 1] == '\n') to - 1 else to).let { if (it < 0) text.length else it }
    val new = StringBuilder()
    var (a, b) = from to to
    var at = first
    for (line in text.substring(first, end).split('\n')) {
        val less = if (!back) 0 else if (line.startsWith("\t")) 1 else line.take(4).takeWhile { it == ' ' }.length
        val more = if (back || line.isBlank()) "" else unit
        new.append(more).append(line, less, line.length).append('\n')
        // The end of the selection stays with its character, its start at the start of a line.
        fun moved(place: Int) = if (place > at) more.length - minOf(less, place - at) else 0
        a += moved(from)
        b += moved(to)
        at += line.length + 1
    }
    new.setLength(new.length - 1)
    return if (new.contentEquals(text.substring(first, end))) null else Indent(first, end, new.toString(), a to b)
}

/** The bars' way to the text on screen: type at the caret, and open the keyboard. */
internal class CodeHandle {
    internal var view: EditText? by mutableStateOf(null)

    val writable: Boolean
        get() = view?.keyListener != null

    /** As if typed: the selection is replaced and the change goes the way of every key. */
    fun insert(text: String) {
        val v = view ?: return
        val (from, to) = minOf(v.selectionStart, v.selectionEnd) to maxOf(v.selectionStart, v.selectionEnd)
        if (from >= 0) v.editableText.replace(from, to, text)
    }

    /** The Tab key of the bars. */
    fun indent() {
        (view as? CodeView)?.indent(false)
    }

    fun type() {
        val v = view ?: return
        // Shown again only after the next layout; a view that is hidden takes no focus.
        v.post {
            v.requestFocus()
            v.context.getSystemService(InputMethodManager::class.java).showSoftInput(v, 0)
        }
    }
}

/** Line and column of a place in the text, both from 1. */
internal fun lineAndColumn(text: CharSequence, at: Int): String {
    var line = 1
    var start = 0
    for (i in 0 until minOf(at, text.length)) if (text[i] == '\n') { line++; start = i + 1 }
    return "$line:${at - start + 1}"
}

/**
 * An open file's text in the desktop scheme's colours (SPEC-0382 behaviours 11 and 15), typed in
 * when `onChange` is given. The platform's own text view, not Compose's text field: that one lays
 * out the whole file again at every key, this one the changed line.
 */
@Composable
internal fun CodeEditor(
    path: String,
    text: String,
    onChange: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
    handle: CodeHandle? = null,
    onCaret: (String) -> Unit = {},
) {
    val shown = LocalShown.current
    val colours = Theme.colours
    val scale = LocalDensity.current.fontScale
    val highlighter = remember(path) { Highlighter(path) }
    val wishes = remember(path) { Channel<Unit>(Channel.CONFLATED) }
    val context = LocalContext.current
    val focus = LocalFocusManager.current
    val host = LocalView.current
    val v = remember(path) { CodeView(context, onChange == null) { wishes.trySend(Unit) } }
    var large by remember(path) { mutableStateOf(false) }
    // Once the keyboard is gone: until then most of the bars, where Tab goes on, are not there.
    var leaving by remember(path) { mutableStateOf<Boolean?>(null) }
    val typing = LocalShell.current?.typing == true
    LaunchedEffect(leaving, typing) {
        val back = leaving ?: return@LaunchedEffect
        if (typing) return@LaunchedEffect
        leaving = null
        // Tapped again meanwhile, the code keeps the focus.
        if (v.isFocused) return@LaunchedEffect
        v.isFocusable = false
        focus.moveFocus(if (back) FocusDirection.Previous else FocusDirection.Next)
        v.isFocusableInTouchMode = true
    }
    DisposableEffect(highlighter) { onDispose { highlighter.close() } }
    // Off the main thread and only the newest text; until then the colours move with the text.
    LaunchedEffect(v, highlighter) {
        var parsed: String? = null
        var on = false
        for (wish in wishes) {
            val now = v.now
            if (now !== parsed) {
                on = withContext(Dispatchers.Default) { highlighter.update(now) }
                large = !on && withContext(Dispatchers.Default) { now.encodeToByteArray().size > HIGHLIGHT_MAX_BYTES }
                parsed = now
            }
            val (from, to) = v.onScreen()
            val runs = if (on) withContext(Dispatchers.Default) { highlighter.runs(from.toUInt(), to.toUInt()) } else emptyList()
            // A key pressed meanwhile has asked again.
            if (v.now === now) v.colour(runs)
        }
    }
    Column(modifier) {
        if (large) Banner("Larger than 1 MB: shown without highlighting.", R.drawable.problem_info)
        AndroidView(
            { v },
            Modifier.fillMaxWidth().weight(1f).testTag(if (onChange == null) "file-text" else "editor"),
        ) {
            it.typed = onChange
            it.caret = onCaret
            handle?.view = it
            // TalkBack finds a covered platform view too, unless the view itself says no.
            it.importantForAccessibility =
                if (shown) View.IMPORTANT_FOR_ACCESSIBILITY_YES else View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            it.look(colours, scale)
            it.show(text)
            it.leave = { back ->
                // Compose loses the focus when it takes it out of a platform view itself: Tab went to
                // nothing, and then to the start from either side. So it is taken out first.
                context.getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(it.windowToken, 0)
                host.requestFocus()
                leaving = back
            }
        }
    }
}

private class Colour(val kind: HighlightKind, colour: Int) : ForegroundColorSpan(colour)

/** The text view; `wish` asks for new colours after a change of the text or of what is on screen. */
@SuppressLint("AppCompatCustomView", "ViewConstructor", "ClickableViewAccessibility")
private class CodeView(context: Context, readOnly: Boolean, private val wish: () -> Unit) : EditText(context) {
    var typed: ((String) -> Unit)? = null
    var caret: ((String) -> Unit)? = null

    /** The focus goes on, or back; the code is the last in the order. */
    var leave: ((back: Boolean) -> Unit)? = null

    /** The text as it was after its last change. */
    var now = ""
        private set

    private var starts = intArrayOf(0)
    private val numbers = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.RIGHT }
    private var gutter = 0f
    private var showing = false
    private var colours: Tokens.Palette? = null
    private var scale = 0f
    private val scroller = OverScroller(context)

    /** The finger scrolls: until it is lifted the text view itself sees no more of it. */
    private var scrolling = false

    /** Scrolled away from the caret, which must not pull the text back before it is used again. */
    private var away = false
    private var drawn = 0 to 0

    /** Scrolls with the finger and goes on after a throw, which a text view by itself does not. */
    private val scrolls =
        GestureDetector(
            context,
            object : GestureDetector.SimpleOnGestureListener() {
                override fun onScroll(from: MotionEvent?, to: MotionEvent, x: Float, y: Float): Boolean {
                    if (!scrolling && (hasSelection() || abs(x) > abs(y))) return false
                    scrolling = true
                    away = true
                    scrollTo(0, (scrollY + y.roundToInt()).coerceIn(0, lowest()))
                    return true
                }

                override fun onFling(from: MotionEvent?, to: MotionEvent, x: Float, y: Float): Boolean {
                    if (!scrolling) return false
                    scroller.fling(0, scrollY, 0, -y.toInt(), 0, 0, 0, lowest())
                    postInvalidateOnAnimation()
                    return false
                }
            },
        )

    init {
        gravity = Gravity.TOP or Gravity.START
        typeface = ResourcesCompat.getFont(context, R.font.jetbrains_mono_regular)
        inputType =
            InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        // In landscape the keyboard would else put a field of its own over the code.
        imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_FULLSCREEN
        breakStrategy = Layout.BREAK_STRATEGY_SIMPLE
        hyphenationFrequency = Layout.HYPHENATION_FREQUENCY_NONE
        importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
        if (readOnly) {
            keyListener = null
            showSoftInputOnFocus = false
            setTextIsSelectable(true)
        }
        addTextChangedListener(
            object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}

                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}

                override fun afterTextChanged(s: Editable) {
                    now = s.toString()
                    starts = lineStarts(now)
                    room()
                    if (!showing) {
                        away = false
                        typed?.invoke(now)
                    }
                    wish()
                }
            }
        )
    }

    /** The theme's colours and the phone's text size, which may change while the file is open. */
    fun look(colours: Tokens.Palette, scale: Float) {
        if (this.colours !== colours) {
            this.colours = colours
            setBackgroundColor(colours.editorBackground.toArgb())
            setTextColor(colours.editorText.toArgb())
            highlightColor = colours.editorSelection.toArgb()
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val wide = (2 * resources.displayMetrics.density).toInt()
                textCursorDrawable =
                    GradientDrawable().apply { setColor(colours.editorText.toArgb()); setSize(wide, 0) }
            }
            wish()
        }
        if (this.scale != scale) {
            this.scale = scale
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            room()
        }
    }

    /** Room for the line numbers: a finger's width, so that a tap there can mean the line (behaviour 10). */
    private fun room() {
        val dp = resources.displayMetrics.density
        numbers.typeface = typeface
        numbers.textSize = textSize
        gutter = maxOf(48 * dp, numbers.measureText("0") * starts.size.toString().length + 16 * dp)
        val left = (gutter + 4 * dp).toInt()
        if (left != paddingLeft) setPadding(left, (6 * dp).toInt(), (12 * dp).toInt(), (6 * dp).toInt())
    }

    /** The caret's row and the numbers of the lines on screen, below the text; a wrapped line has one number. */
    private fun drawLines(canvas: Canvas) {
        val l = layout ?: return
        val colours = colours ?: return
        val caret = lineOf(starts, maxOf(0, selectionEnd))
        val end = if (caret + 1 < starts.size) starts[caret + 1] - 1 else now.length
        val top = extendedPaddingTop
        numbers.color = colours.caretRow.toArgb()
        canvas.drawRect(
            0f,
            (top + l.getLineTop(l.getLineForOffset(starts[caret]))).toFloat(),
            width.toFloat(),
            (top + l.getLineBottom(l.getLineForOffset(end))).toFloat(),
            numbers,
        )
        val right = gutter - 8 * resources.displayMetrics.density
        for (row in l.getLineForVertical(scrollY - top)..l.getLineForVertical(scrollY + height - top)) {
            val line = starts.binarySearch(l.getLineStart(row))
            if (line < 0) continue
            numbers.color = (if (line == caret) colours.editorText else colours.lineNumber).toArgb()
            canvas.drawText("${line + 1}", right, (top + l.getLineBaseline(row)).toFloat(), numbers)
        }
    }

    /** Shows a text that was not typed here; only what differs is replaced, so the caret stays. */
    fun show(text: String) {
        val (from, to, new) = replacement(now, text) ?: return
        showing = true
        if (now.isEmpty()) setText(text) else editableText.replace(from, to, new)
        showing = false
    }

    /** The part of the text on screen, with as much above and below it. */
    fun onScreen(): Pair<Int, Int> {
        val l = layout ?: return 0 to 0
        val first = l.getLineForVertical(scrollY - height)
        val last = l.getLineForVertical(scrollY + 2 * height)
        return l.getLineStart(first) to l.getLineEnd(last)
    }

    /** Changes only the runs that differ: each change draws its part again. */
    fun colour(runs: List<HighlightRun>) {
        val colours = colours ?: return
        val text = editableText ?: return
        val wanted = runs.associateBy { Triple(it.start.toInt(), (it.start + it.length).toInt(), it.kind) }.toMutableMap()
        for (old in text.getSpans(0, text.length, Colour::class.java)) {
            val key = Triple(text.getSpanStart(old), text.getSpanEnd(old), old.kind)
            if (key !in wanted || old.foregroundColor != colours.of(old.kind)) text.removeSpan(old) else wanted.remove(key)
        }
        for ((start, end, kind) in wanted.keys) {
            if (end <= text.length && start < end) {
                text.setSpan(Colour(kind, colours.of(kind)), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
        }
    }

    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        val back = event.hasModifiers(KeyEvent.META_SHIFT_ON)
        when {
            code == KeyEvent.KEYCODE_ESCAPE && event.hasNoModifiers() -> leave?.invoke(false)
            code != KeyEvent.KEYCODE_TAB || !(back || event.hasNoModifiers()) -> return super.onKeyDown(code, event)
            // What cannot be changed is not indented: there Tab goes on at once.
            keyListener == null -> leave?.invoke(back)
            else -> indent(back)
        }
        return true
    }

    fun indent(back: Boolean) {
        val (from, to) = minOf(selectionStart, selectionEnd) to maxOf(selectionStart, selectionEnd)
        if (from < 0 || keyListener == null) return
        val change = indented(now, from, to, back) ?: return
        editableText.replace(change.from, change.to, change.text)
        setSelection(change.selection.first, change.selection.second)
    }

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        if (keyListener != null) info.hintText = "Tab indents, Escape leaves the code"
    }

    override fun onSelectionChanged(from: Int, to: Int) {
        super.onSelectionChanged(from, to)
        if (!showing) away = false
        // The text view calls this from its own constructor too.
        text?.let { caret?.invoke(lineAndColumn(it, to)) }
        // The row of the caret is drawn over the whole width, not only at the caret.
        invalidate()
    }

    /** The text view calls this before many a drawing, also after a change of colours only. */
    override fun bringPointIntoView(offset: Int): Boolean = !away && super.bringPointIntoView(offset)

    private fun lowest() = maxOf(0, (layout?.height ?: 0) + compoundPaddingTop + compoundPaddingBottom - height)

    /** Whatever moved the text, a part drawn for the first time asks for its colours. */
    override fun onDraw(canvas: Canvas) {
        // Cut off where the text is: a number of a line below the edge would lie on the bar there.
        canvas.save()
        canvas.clipRect(0, scrollY + extendedPaddingTop, width, scrollY + height - extendedPaddingBottom)
        drawLines(canvas)
        canvas.restore()
        super.onDraw(canvas)
        val part = onScreen()
        if (part != drawn) {
            drawn = part
            wish()
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) {
            scroller.forceFinished(true)
            scrolling = false
        }
        val before = scrolling
        scrolls.onTouchEvent(event)
        if (!scrolling) return super.onTouchEvent(event)
        // A scroll is no tap: it moves no caret and opens no keyboard.
        if (!before) {
            val cancel = MotionEvent.obtain(event).apply { action = MotionEvent.ACTION_CANCEL }
            super.onTouchEvent(cancel)
            cancel.recycle()
        }
        return true
    }

    override fun computeScroll() {
        super.computeScroll()
        if (scroller.computeScrollOffset()) {
            scrollTo(scrollX, scroller.currY)
            postInvalidateOnAnimation()
        }
    }
}
