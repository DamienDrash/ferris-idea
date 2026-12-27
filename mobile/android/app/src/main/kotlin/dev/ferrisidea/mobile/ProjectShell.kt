package dev.ferrisidea.mobile

import android.app.Activity
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.FrameBar
import uniffi.ferris_idea_mobile.FrameFocus
import uniffi.ferris_idea_mobile.FrameRect
import uniffi.ferris_idea_mobile.FrameWindow
import uniffi.ferris_idea_mobile.FrameWork
import uniffi.ferris_idea_mobile.ShellFrame
import uniffi.ferris_idea_mobile.SizeClass
import uniffi.ferris_idea_mobile.ToolSize
import uniffi.ferris_idea_mobile.shellFrame
import uniffi.ferris_idea_mobile.toolDock

/** The shell around a tool window or an editor; `null` on the start screens. */
internal val LocalShell = staticCompositionLocalOf<Shell?> { null }

/** The part is on screen: a platform view needs it, because it knows nothing of its Compose parents. */
internal val LocalShown = compositionLocalOf { true }

/** The core's frame with the places a tablet's dock takes from it. */
internal class Placed(val window: FrameWindow, val frame: ShellFrame, size: ToolSize?) {
    private val dock = size?.let { toolDock(frame, it) }
    val tool: FrameRect? = dock?.tool ?: frame.tool
    val code: FrameRect? = if (dock != null) dock.code else frame.code
    val bars =
        frame.bars.mapNotNull { bar ->
            if (dock == null || bar.bar != FrameBar.TAB_ROW) return@mapNotNull bar
            val tabs = dock.tabs ?: return@mapNotNull null
            bar.copy(area = tabs, controls = bar.controls.map { it.copy(touch = tabs) })
        }

    /** What the state cell takes from the end of the open tool window's title row. */
    val titleEnd: Double =
        tool?.let { t ->
            frame.bars.firstOrNull { it.bar == FrameBar.TOP_ROW && it.area.x < t.x + t.width }
                ?.let { t.x + t.width - it.area.x }
        } ?: 0.0
}

/**
 * A project's screen (SPEC-0382 behaviours 16 to 21, 50 and 51). The core says where every bar, control,
 * tool window and the code stand; this draws them there, in one tree for all size classes, so that a
 * turn keeps files, carets, typed text and shells.
 */
@Composable
internal fun ProjectShell(
    model: AppModel,
    shell: Shell,
    editor: @Composable (OpenFile) -> Unit,
    window: @Composable (Tool) -> Unit,
) {
    val keyboardFocus = LocalFocusManager.current
    LaunchedEffect(shell) { shell.load() }
    LaunchedEffect(shell) {
        if (model.phoneProjects.isEmpty()) model.refreshLocal()
        while ("agents" in shell.rights) {
            // Its own page reads the list itself.
            if (shell.tool != Tool.AGENTS && model.connected) shell.agents?.count()
            delay(15_000)
        }
    }
    // Another tool window: something may have been started or ended in the last one.
    LaunchedEffect(shell, shell.tool) {
        while (shell.project != null) {
            if (model.connected) shell.countRunning()
            delay(15_000)
        }
    }
    // What is typed never goes to an editor or a tool window that is hidden.
    LaunchedEffect(shell.selected, shell.tool) { keyboardFocus.clearFocus() }
    var inEditor by remember { mutableStateOf(false) }
    var inTool by remember { mutableStateOf(false) }
    var pressed by remember { mutableStateOf(false) }
    BoxWithConstraints(
        Modifier.fillMaxSize().background(Theme.colours.window).pointerInput(Unit) {
            awaitEachGesture {
                do {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    pressed = event.changes.any { it.pressed }
                } while (pressed)
            }
        }
    ) {
        val (start, glass) = currentWindow(maxWidth, maxHeight)
        val focus =
            when {
                inTool && !inEditor && shell.tool == Tool.TERMINAL -> FrameFocus.TERMINAL
                inTool && !inEditor -> FrameFocus.TOOL_FIELD
                else -> FrameFocus.CODE
            }
        val work = frameWork(shell, focus)
        val wanted = remember(glass, work) { Placed(glass, shellFrame(glass, work), work.tool) }
        // While a finger is down nothing moves under it, but a turn and the drag of a tool window (behaviour 16).
        val last = remember { arrayOf(wanted) }
        val holds =
            pressed && !shell.dragging && last[0].window.let { it.width == glass.width && it.height == glass.height }
        val placed = if (holds) last[0] else wanted
        SideEffect { last[0] = placed }
        val frame = placed.frame
        SideEffect {
            shell.upright = frame.`class` == SizeClass.COMPACT
            shell.covered = placed.code == null
            shell.short = frame.`class` == SizeClass.SHORT
            shell.typing = glass.keyboardHeight > 0
            shell.titled = frame.toolTitle || frame.`class` > SizeClass.COMPACT
            shell.titleEnd = placed.titleEnd
        }
        HidesStatusBar(frame.hidesStatusBar)
        CompositionLocalProvider(LocalShell provides shell) {
            Box(Modifier.offset(start.dp).fillMaxSize()) {
                for (bar in placed.bars) key(bar.bar) { Bar(model, shell, frame, bar, focus) }
                // Tab walks in the order of this list. The code is its end, since Tab leaves it for the start
                // (`CodeView.leave`); what lies over tool window and code is therefore lifted, not last.
                Box(Modifier.fillMaxSize().zIndex(1f)) {
                    for (place in placed.bars.flatMap { it.controls }) {
                        key(place.control) { Control(model, shell, frame, place) }
                    }
                    frame.clock?.let { Clock(it) }
                    (placed.code ?: placed.tool)?.let {
                        // Its lines and buttons stand clear of the gesture handle.
                        val free = glass.height - glass.safe.bottom - it.y
                        ShellError(model, shell, it.copy(height = minOf(it.height, free)))
                    }
                }
                ToolWindows(shell, placed, window, Modifier.onFocusChanged { inTool = it.hasFocus })
                Code(shell, placed, editor, Modifier.onFocusChanged { inEditor = it.hasFocus })
            }
        }
    }
    shell.leaving?.let { go ->
        Question(unsavedChanges(shell.modified.size), "Discard and leave", { shell.leaving = null }) { go() }
    }
}

/** Every open file keeps its editor: its text, its undo steps and its place. */
@Composable
private fun Code(shell: Shell, placed: Placed, editor: @Composable (OpenFile) -> Unit, modifier: Modifier) {
    val kept = remember { arrayOf(placed.code) }
    SideEffect { placed.code?.let { kept[0] = it } }
    val area = placed.code ?: kept[0] ?: FrameRect(0.0, 0.0, 320.0, 480.0)
    Shown(placed.code != null, modifier.at(area)) {
        if (shell.files.isEmpty()) {
            Box(Modifier.fillMaxSize().background(Theme.colours.island), Alignment.Center) {
                Text("Open a file from Project or Search", color = Theme.colours.textMuted)
            }
        }
        for (file in shell.files) {
            key(file.path) {
                Shown(shell.selected == file.path, Modifier.fillMaxSize().background(Theme.colours.island)) { editor(file) }
            }
        }
    }
}

/** The tool windows opened so far; the hidden ones keep their state and their size. */
@Composable
private fun ToolWindows(shell: Shell, placed: Placed, window: @Composable (Tool) -> Unit, modifier: Modifier) {
    val kept = remember { arrayOf(placed.tool) }
    SideEffect { placed.tool?.let { kept[0] = it } }
    val area = placed.tool ?: kept[0] ?: FrameRect(0.0, 0.0, 320.0, 480.0)
    Shown(placed.tool != null, modifier.at(area)) {
        for (tool in Tool.entries.filter { it in shell.used }) {
            key(tool) {
                Shown(shell.tool == tool, Modifier.fillMaxSize().background(Theme.colours.island)) { window(tool) }
            }
        }
        HorizontalDivider()
    }
}

/** Hidden, a part keeps its state but is not drawn, takes no touch and is not read out. */
@Composable
internal fun Shown(on: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val shown = LocalShown.current && on
    CompositionLocalProvider(LocalShown provides shown) {
        Box(
            modifier.layout { measurable, constraints ->
                val placeable = measurable.measure(constraints)
                layout(placeable.width, placeable.height) { if (on) placeable.place(0, 0) }
            }
        ) {
            content()
        }
    }
}

/** The turned phone has no status bar; a swipe shows it for a moment and moves nothing (behaviour 50). */
@Composable
private fun HidesStatusBar(on: Boolean) {
    val view = LocalView.current
    DisposableEffect(view, on) {
        val window = (view.context as? Activity)?.window
        if (!on || window == null) return@DisposableEffect onDispose {}
        val bars = WindowCompat.getInsetsController(window, view)
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(WindowInsetsCompat.Type.statusBars())
        onDispose { bars.show(WindowInsetsCompat.Type.statusBars()) }
    }
}

/**
 * A tool window's title row: its name, its actions, and the buttons for its size and to hide it. Beside
 * the code a drag of the row sideways sets the width.
 */
@Composable
internal fun ToolWindowTitle(shell: Shell, text: String, actions: (@Composable () -> Unit)?) {
    if (!shell.titled) return
    val density = LocalDensity.current.density
    var width by remember { mutableStateOf(0.0) }
    val drag = rememberDraggableState { by ->
        width += by / density
        shell.toolWidth = width
    }
    BoxWithConstraints {
        val now = maxWidth.value.toDouble()
        Row(
            Modifier.fillMaxWidth()
                .draggable(
                    drag,
                    Orientation.Horizontal,
                    enabled = !shell.upright && !shell.covered,
                    onDragStarted = { width = now; shell.dragging = true },
                    onDragStopped = { shell.dragging = false },
                )
                .heightIn(min = 48.dp)
                .padding(start = 16.dp, end = shell.titleEnd.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text,
                Modifier.weight(1f),
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            actions?.invoke()
            WindowButtons(shell)
        }
    }
    HorizontalDivider()
}

/** A tool window's buttons for its size and to hide it. */
@Composable
internal fun WindowButtons(shell: Shell) {
    // Without room for both the core gives it the whole middle: no other size to choose.
    if (shell.whole || !shell.covered) {
        IconButton(
            if (shell.whole) R.drawable.down else R.drawable.up,
            if (shell.whole) "Smaller tool window" else "Larger tool window",
        ) { shell.whole = !shell.whole }
    }
    IconButton(R.drawable.hide, "Hide tool window") { shell.hide() }
}

/** The last failure, once for the whole project screen, at the lower edge of what is read. */
@Composable
private fun ShellError(model: AppModel, shell: Shell, area: FrameRect) {
    val scope = rememberCoroutineScope()
    val error = model.error ?: return
    Box(Modifier.at(area), Alignment.BottomCenter) {
        Row(Modifier.fillMaxWidth().background(Theme.colours.island), verticalAlignment = Alignment.CenterVertically) {
            Text(
                error,
                Modifier.weight(1f).padding(horizontal = 16.dp, vertical = 8.dp).testTag("error"),
                color = MaterialTheme.colorScheme.error,
            )
            if (shell.project != null && !model.connected) {
                TextButton(onClick = { scope.launch { model.reconnect() } }) { Text("Reconnect") }
            }
            IconButton(R.drawable.close, "Dismiss") { model.error = null }
        }
    }
}

/** A question with one answer that acts, in the colour of what cannot be taken back. */
@Composable
internal fun Question(title: String, act: String, close: () -> Unit, run: () -> Unit) =
    AlertDialog(
        onDismissRequest = close,
        title = { Text(title) },
        confirmButton = { TextButton({ close(); run() }) { Text(act, color = MaterialTheme.colorScheme.error) } },
        dismissButton = { TextButton(close) { Text("Cancel") } },
    )

/** What is open, for the core's layout. */
internal fun frameWork(shell: Shell, focus: FrameFocus) =
    FrameWork(
        focus = focus,
        tool = shell.tool?.let { if (shell.whole) ToolSize.Whole else ToolSize.Beside(shell.toolWidth) },
        stripOffers = false,
        debugging = shell.debugging != null,
        lite = shell.project == null,
        wired = wired(shell.project == null),
    )
