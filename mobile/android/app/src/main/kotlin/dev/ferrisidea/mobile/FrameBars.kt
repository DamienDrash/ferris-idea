package dev.ferrisidea.mobile

import android.view.KeyEvent
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.BarPlace
import uniffi.ferris_idea_mobile.ControlPlace
import uniffi.ferris_idea_mobile.FrameBar
import uniffi.ferris_idea_mobile.FrameControl
import uniffi.ferris_idea_mobile.FrameFocus
import uniffi.ferris_idea_mobile.FrameRect
import uniffi.ferris_idea_mobile.ShellFrame
import uniffi.ferris_idea_mobile.SizeClass
import uniffi.ferris_idea_mobile.StripRest
import uniffi.ferris_idea_mobile.TerminalKey

/** One bar of the frame: its background, its controls, and what fills the rest of strip and key row. */
@Composable
internal fun Bar(model: AppModel, shell: Shell, frame: ShellFrame, bar: BarPlace, focus: FrameFocus) {
    val colours = Theme.colours
    val reads = bar.bar == FrameBar.TAB_ROW || bar.bar == FrameBar.TOP_ROW
    Box(Modifier.at(bar.area).background(if (reads) colours.island else colours.window))
    val rest = rest(bar.area, bar.controls.map { it.touch })
    when (bar.bar) {
        FrameBar.STRIP -> StripAtRest(model, shell, rest, frame)
        FrameBar.KEY_ROW -> KeyRow(model, shell, rest, frame, focus)
        else -> {}
    }
}

/** A control at its place. Its box is the hit area; its icon stands on the mark, clear of the corners. */
@Composable
internal fun Control(model: AppModel, shell: Shell, frame: ShellFrame, place: ControlPlace) {
    val scope = rememberCoroutineScope()
    val keyboard = LocalSoftwareKeyboardController.current
    val view = LocalView.current
    val run = { work: () -> Unit -> scope.launch { model.run { work() } } }
    fun caret(code: Int) {
        view.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        view.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
    }
    val file = shell.selected
    val actions = file?.let { shell.actions[it] }
    val tool = toolOf(place.control)
    when (place.control) {
        FrameControl.PROJECT_NAME ->
            Menu(place, "Project ${shell.name}", "project-widget", { ProjectMark(shell) }, shell.name, true) { close ->
                ProjectEntries(model, shell, close)
            }
        FrameControl.BRANCH -> {
            val branch = shell.branch
            Menu(
                place,
                if (branch == null) "No Git branch" else "Branch $branch",
                "branch",
                { Picture(R.drawable.branch) },
                branch ?: "No Git",
                enabled = branch != null,
            ) { close ->
                BranchEntries(model, shell, close)
            }
        }
        FrameControl.TABS -> Box(Modifier.at(place.touch)) { if (shell.files.isNotEmpty()) EditorTabs(shell) }
        FrameControl.CONNECTION -> Connection(model, shell, place.touch)
        FrameControl.POSITION -> Position(shell, place.touch)
        FrameControl.STATE_CELL -> StateCell(model, shell, place, frame.row)
        FrameControl.MORE ->
            Menu(place, "More", "more", { Picture(R.drawable.more) }) { close -> MoreEntries(model, shell, frame, close) }
        FrameControl.KEYBOARD ->
            Key(place, "Keyboard", { Glyph(Glyphs.keyboard) }, enabled = actions?.code?.writable == true) {
                if (shell.covered) shell.hide()
                actions?.code?.type()
            }
        FrameControl.UNDO ->
            Key(place, "Undo", { Glyph(Glyphs.undo) }, enabled = actions?.step != null) { actions?.step?.invoke(true) }
        FrameControl.REDO ->
            Key(place, "Redo", { Glyph(Glyphs.redo) }, enabled = actions?.step != null) { actions?.step?.invoke(false) }
        FrameControl.SEARCH ->
            Key(place, "Search in files", { Picture(R.drawable.search) }, text = "Search in files") { shell.show(Tool.SEARCH) }
        FrameControl.RUN -> RunKey(model, shell, place)
        FrameControl.CONFIGURATION ->
            Menu(place, "Run configuration ${shell.config ?: "none"}", "configuration", { Picture(R.drawable.settings) }, shell.config) { close ->
                RunEntries(shell, close)
            }
        FrameControl.DEBUG -> Key(place, "Debug", { Picture(R.drawable.debug) }) { shell.show(Tool.DEBUG) }
        FrameControl.STOP -> {
            val stops = shell.running.filter { it.byKey }.mapNotNull { r -> r.stop?.let { r.name to it } }
            if (stops.size > 1) {
                Menu(place, "Stop", "stop", { Picture(R.drawable.stop) }) { close ->
                    for ((name, stop) in stops) DropdownMenuItem({ Text("Stop $name") }, { close(); run(stop) })
                }
            } else {
                Key(place, "Stop", { Picture(R.drawable.stop) }, enabled = stops.isNotEmpty()) { run(stops.first().second) }
            }
        }
        FrameControl.HIDE_KEYBOARD -> Key(place, "Hide keyboard", { Glyph(Glyphs.hideKeyboard) }) { keyboard?.hide() }
        FrameControl.ESCAPE -> TextKey(place, "Esc", shell.terminalKey != null) { shell.terminalKey?.invoke(TerminalKey.ESCAPE) }
        FrameControl.TAB -> TextKey(place, "Tab", shell.terminalKey != null) { shell.terminalKey?.invoke(TerminalKey.TAB) }
        FrameControl.CARET_LEFT -> TextKey(place, "←", label = "Caret left") { caret(KeyEvent.KEYCODE_DPAD_LEFT) }
        FrameControl.CARET_RIGHT -> TextKey(place, "→", label = "Caret right") { caret(KeyEvent.KEYCODE_DPAD_RIGHT) }
        FrameControl.MORE_TOOLS ->
            Menu(place, "More tool windows", "more-tools", { Glyph(Glyphs.dots) }) { close ->
                val shown = frame.bars.flatMap { it.controls }.mapNotNull { toolOf(it.control) }
                for (other in Tool.entries.filter { it !in shown }) {
                    DropdownMenuItem({ Text(other.title) }, { close(); shell.show(other) }, leadingIcon = { Icon(other.icon) })
                }
            }
        else -> if (tool != null) ToolKey(shell, place, tool)
    }
}

@Composable
private fun ToolKey(shell: Shell, place: ControlPlace, tool: Tool) {
    val open = shell.tool == tool
    val runs = shell.running.any { it.tool == tool }
    Key(
        place,
        if (runs) "${tool.title}, something runs" else tool.title,
        {
            Picture(tool.icon)
            if (runs) Box(Modifier.align(Alignment.TopEnd).size(6.dp).background(Theme.colours.success, RoundedCornerShape(3.dp)))
        },
        open = open,
        tag = "tool ${tool.name.lowercase()}",
    ) {
        shell.toggle(tool)
    }
}

/** Run stays Run while its configuration runs: another start asks first, as the desktop does. */
@Composable
private fun RunKey(model: AppModel, shell: Shell, place: ControlPlace) {
    val scope = rememberCoroutineScope()
    var asking by remember { mutableStateOf<Running?>(null) }
    val refusal = shell.runRefusal
    Key(place, "Run ${shell.config ?: ""}".trim(), { Picture(R.drawable.run) }, locked = refusal != null) {
        val present = shell.runs
        when {
            refusal != null -> model.notice = refusal
            present != null -> asking = present
            else -> shell.start()
        }
    }
    asking?.let { present ->
        Question("${present.name} is still running", "Stop and run again", { asking = null }) {
            // It may have ended while the question stood.
            if (shell.runs == null) shell.start()
            else {
                shell.again = shell.config
                scope.launch { model.run { present.stop?.invoke() } ?: run { shell.again = null } }
            }
        }
    }
}

// ---- the parts of the bars -------------------------------------------------------------------------

/** A key: finger size, its icon on the mark, its name for TalkBack; `text` beside the icon where it is wide. */
@Composable
internal fun Key(
    place: ControlPlace,
    label: String,
    icon: @Composable BoxScope.() -> Unit,
    text: String? = null,
    open: Boolean? = null,
    enabled: Boolean = true,
    locked: Boolean = false,
    bold: Boolean = false,
    tag: String = label,
    onClick: () -> Unit,
) {
    val (touch, mark) = place.touch to place.mark
    val x = mark.x - touch.x
    val y = mark.y - touch.y
    Box(
        Modifier.at(touch)
            .clickable(enabled, role = Role.Button, onClick = onClick)
            .testTag(tag)
            .semantics {
                contentDescription = if (locked) "$label, not available" else label
                if (open != null) selected = open
            }
    ) {
        if (open == true) {
            Box(
                Modifier.offset((x - 8).dp, (y - 8).dp)
                    .size(36.dp)
                    .background(Theme.colours.selection, RoundedCornerShape(Tokens.radiusControl))
            )
        }
        Box(Modifier.offset(x.dp, y.dp).size(20.dp).alpha(if (enabled) 1f else 0.4f)) {
            icon()
            if (locked) Picture(R.drawable.lock, Modifier.align(Alignment.BottomEnd).size(10.dp))
        }
        if (text != null && touch.width >= 1.5 * touch.height) {
            Text(
                text,
                Modifier.align(Alignment.CenterStart).padding(start = (x + 28).dp, end = 8.dp).clearAndSetSemantics {},
                fontWeight = if (bold) FontWeight.Bold else null,
                style = MaterialTheme.typography.bodyMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** A key that opens a menu beside it. */
@Composable
private fun Menu(
    place: ControlPlace,
    label: String,
    tag: String,
    icon: @Composable BoxScope.() -> Unit,
    text: String? = null,
    bold: Boolean = false,
    enabled: Boolean = true,
    entries: @Composable (close: () -> Unit) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Key(place, label, icon, text, bold = bold, enabled = enabled, tag = tag) { open = true }
    Box(Modifier.at(place.touch)) { DropdownMenu(open, { open = false }) { entries { open = false } } }
}

@Composable
private fun TextKey(place: ControlPlace, text: String, enabled: Boolean = true, label: String = text, onClick: () -> Unit) =
    Key(
        place,
        label,
        { Text(text, Modifier.align(Alignment.Center).clearAndSetSemantics {}, softWrap = false, overflow = TextOverflow.Visible) },
        enabled = enabled,
        onClick = onClick,
    )

@Composable
internal fun Picture(@DrawableRes id: Int, modifier: Modifier = Modifier.fillMaxSize()) = Image(painterResource(id), null, modifier)

@Composable
private fun ProjectMark(shell: Shell) =
    Box(Modifier.fillMaxSize().background(Theme.colours.accent, RoundedCornerShape(Tokens.radiusSelection)), Alignment.Center) {
        Text(
            shell.name.take(1).uppercase(),
            Modifier.clearAndSetSemantics {},
            color = Theme.colours.onAccent,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.Bold,
        )
    }

@Composable
private fun Small(text: String, modifier: Modifier = Modifier) =
    Text(
        text,
        modifier,
        color = Theme.colours.textMuted,
        style = MaterialTheme.typography.bodySmall,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )

/** The connection's mark, the host where there is room, and its latency; a tap tells more. */
@Composable
private fun Connection(model: AppModel, shell: Shell, area: FrameRect) {
    var details by remember { mutableStateOf(false) }
    val remote = shell.project != null
    val state = if (!remote) "On this phone" else if (model.connected) "Connected to ${shell.host}" else "${shell.host} not connected"
    val latency = model.latency?.takeIf { remote && model.connected }
    Row(
        Modifier.at(area)
            .clickable(remote, role = Role.Button, onClickLabel = "Show the connection") { details = true }
            .testTag("connection")
            .clearAndSetSemantics {
                contentDescription = listOfNotNull(state, latency?.let { "$it milliseconds" }).joinToString(", ")
                if (remote) {
                    role = Role.Button
                    onClick("Show the connection") { details = true; true }
                }
            }
            .padding(horizontal = 12.dp),
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        if (remote) Icon(if (model.connected) R.drawable.lock else R.drawable.offline, size = 13.dp)
        if (area.width >= 120) Small(if (remote) shell.host else state, Modifier.weight(1f, fill = false))
        if (remote) Small(if (model.connected) latency?.let { "$it ms" } ?: "" else "Offline")
    }
    if (details) ConnectionDialog(model, shell) { details = false }
}

/** Line and column of the caret. */
@Composable
private fun Position(shell: Shell, area: FrameRect) {
    val at = shell.carets[shell.selected ?: return] ?: return
    Box(Modifier.at(area).padding(horizontal = 6.dp), Alignment.Center) {
        Small(at, Modifier.semantics { contentDescription = "Line ${at.substringBefore(':')}, column ${at.substringAfter(':')}" })
    }
}

/** The strip with nothing to offer: the connection and the caret's place, or the file's path. */
@Composable
private fun StripAtRest(model: AppModel, shell: Shell, area: FrameRect, frame: ShellFrame) {
    val row = FrameRect(area.x, area.y, area.width, minOf(area.height, frame.row))
    when (frame.stripRest) {
        StripRest.ABSENT -> {}
        StripRest.CONNECTION_AND_POSITION -> {
            val place = minOf(72.0, row.width / 2)
            Connection(model, shell, FrameRect(row.x, row.y, row.width - place, row.height))
            Position(shell, FrameRect(row.x + row.width - place, row.y, place, row.height))
        }
        StripRest.PATH_AND_SCOPE ->
            Box(Modifier.at(row).padding(horizontal = 12.dp), Alignment.CenterStart) { shell.selected?.let { Small(it) } }
    }
}

/** What a phone's keyboard hides behind other pages; the turned phone shows the first eight. */
internal val CODE_KEYS = listOf("\t", "(", ")", ":", "=", "\"", "[", "]", "{", "}", "'", "_", ".", ",", "<", ">", "/", ";", "#")

internal val TERMINAL_KEYS =
    listOf(
        TerminalKey.INTERRUPT to "^C",
        TerminalKey.UP to "↑",
        TerminalKey.DOWN to "↓",
        TerminalKey.LEFT to "←",
        TerminalKey.RIGHT to "→",
        TerminalKey.END_OF_INPUT to "^D",
        TerminalKey.TAB to "Tab",
        TerminalKey.ESCAPE to "Esc",
    )

/** The terminal's keys for the row or strip: a turned phone has Tab and Esc at its left already. */
internal fun terminalKeys(shown: List<FrameControl>) =
    TERMINAL_KEYS.filterNot { (key, _) ->
        (key == TerminalKey.TAB && FrameControl.TAB in shown) || (key == TerminalKey.ESCAPE && FrameControl.ESCAPE in shown)
    }

/** The keys above the keyboard: those of code, or the terminal's. */
@Composable
private fun KeyRow(model: AppModel, shell: Shell, area: FrameRect, frame: ShellFrame, focus: FrameFocus) {
    val code = shell.selected?.let { shell.actions[it]?.code }
    val keys: List<Pair<String, () -> Unit>> =
        when (focus) {
            FrameFocus.CODE ->
                if (code?.writable != true) emptyList()
                else CODE_KEYS.map { k -> if (k == "\t") "Tab" to code::indent else k to { code.insert(k) } }
            FrameFocus.TERMINAL ->
                shell.terminalKey?.let { press ->
                    terminalKeys(frame.bars.flatMap { it.controls }.map { it.control }).map { (key, name) -> name to { press(key) } }
                }.orEmpty()
            FrameFocus.TOOL_FIELD -> emptyList()
        }
    if (frame.`class` == SizeClass.SHORT) {
        val (width, height) = area.width / 4 to area.height / 2
        keys.take(8).forEachIndexed { i, (name, press) ->
            val at = FrameRect(area.x + i % 4 * width, area.y + i / 4 * height, width, height)
            CodeKey(name, Modifier.at(at), press)
        }
    } else {
        LazyRow(Modifier.at(area)) {
            items(keys, key = { it.first }) { (name, press) -> CodeKey(name, Modifier.width(48.dp).fillMaxHeight(), press) }
        }
    }
}

/** The names TalkBack says instead of a sign it would skip. */
private val SPOKEN =
    mapOf(
        "(" to "Open parenthesis", ")" to "Close parenthesis", ":" to "Colon", "=" to "Equals", "\"" to "Quote",
        "[" to "Open bracket", "]" to "Close bracket", "{" to "Open brace", "}" to "Close brace", "'" to "Apostrophe",
        "_" to "Underscore", "." to "Full stop", "," to "Comma", "<" to "Less than", ">" to "Greater than",
        "/" to "Slash", ";" to "Semicolon", "#" to "Number sign", "^C" to "Control C", "^D" to "Control D",
        "↑" to "Up", "↓" to "Down", "←" to "Left", "→" to "Right",
    )

@Composable
private fun CodeKey(name: String, modifier: Modifier, press: () -> Unit) =
    Box(
        modifier.clickable(role = Role.Button, onClick = press).semantics { contentDescription = SPOKEN[name] ?: name },
        Alignment.Center,
    ) {
        Text(name, Modifier.clearAndSetSemantics {}, fontFamily = Mono, style = MaterialTheme.typography.bodyMedium)
    }

// ---- the menus' entries ----------------------------------------------------------------------------

@Composable
private fun ProjectEntries(model: AppModel, shell: Shell, close: () -> Unit) {
    // The model's scope would outlive the screen; the project closes before the next one opens.
    fun switch(open: suspend () -> Unit) = shell.leave { model.leaveProject(open) }
    for (host in model.hosts.filter { it.address != shell.address }) {
        DropdownMenuItem({ Text("${host.folder ?: host.address} on ${host.address}") }, { close(); switch { model.open(host.address) } })
    }
    for (name in model.phoneProjects.filter { shell.project != null || it != shell.name }) {
        DropdownMenuItem({ Text("$name on this phone") }, { close(); switch { model.openLocal(name) } })
    }
    HorizontalDivider()
    DropdownMenuItem({ Text("Close project") }, { close(); switch {} })
}

@Composable
private fun BranchEntries(model: AppModel, shell: Shell, close: () -> Unit) {
    val scope = rememberCoroutineScope()
    for (b in shell.branches?.branches.orEmpty()) {
        DropdownMenuItem(
            { Text(if (b.current) "✓ ${b.name}" else b.name) },
            {
                close()
                scope.launch {
                    shell.project?.let { p -> model.run { p.checkout(b.name) } }
                    shell.load()
                }
            },
            enabled = !b.current && "vcs-write" in shell.rights,
        )
    }
    HorizontalDivider()
    DropdownMenuItem({ Text("Commit, fetch, pull and push…") }, { close(); shell.show(Tool.COMMIT) })
}

/** The configurations, the chosen one marked, and Debug (behaviour 21). */
@Composable
private fun RunEntries(shell: Shell, close: () -> Unit) {
    for (name in shell.configs?.names.orEmpty()) {
        DropdownMenuItem({ Text(if (name == shell.config) "✓ $name" else name) }, { close(); shell.config = name })
    }
    DropdownMenuItem({ Text("Debug…") }, { close(); shell.show(Tool.DEBUG) }, leadingIcon = { Icon(R.drawable.debug) })
}

/** Everything that has no place of its own in this frame. */
@Composable
private fun MoreEntries(model: AppModel, shell: Shell, frame: ShellFrame, close: () -> Unit) {
    var details by remember { mutableStateOf(false) }
    val shown = frame.bars.flatMap { it.controls }.map { it.control }
    if (shell.project != null && FrameControl.CONFIGURATION !in shown) {
        RunEntries(shell, close)
        HorizontalDivider()
    }
    shell.selected?.let { path ->
        Small("This file", Modifier.padding(horizontal = 12.dp, vertical = 6.dp))
        FileEntries(shell, path, close)
        HorizontalDivider()
    }
    if (shell.project != null) DropdownMenuItem({ Text("Connection") }, { details = true })
    DropdownMenuItem({ Text("Close project") }, { close(); shell.leave { model.leaveProject {} } })
    if (details) ConnectionDialog(model, shell) { details = false; close() }
}
