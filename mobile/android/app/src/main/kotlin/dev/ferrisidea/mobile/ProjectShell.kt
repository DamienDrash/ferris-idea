package dev.ferrisidea.mobile

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** The shell around a tool window or an editor; `null` on the start screens. */
internal val LocalShell = staticCompositionLocalOf<Shell?> { null }

/**
 * A project laid out like the New UI (SPEC-0382 behaviour 5): header, editor area, the docked tool
 * window over it, the tool windows' bar and the status line.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ProjectShell(
    model: AppModel,
    shell: Shell,
    editor: @Composable (OpenFile) -> Unit,
    window: @Composable (Tool) -> Unit,
) {
    val typing = WindowInsets.isImeVisible
    val focus = LocalFocusManager.current
    LaunchedEffect(shell) { shell.load() }
    // What is typed never goes to an editor or a tool window that is hidden.
    LaunchedEffect(shell.selected, shell.tool, shell.full) { focus.clearFocus() }
    var inEditor by remember { mutableStateOf(false) }
    CompositionLocalProvider(LocalShell provides shell) {
        Column(Modifier.fillMaxSize().background(Theme.colours.window)) {
            ShellHeader(model, shell)
            ShellError(model, shell)
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
                // Typing goes on in sight: the keyboard leaves room for one part, the one typed in.
                val open = shell.tool != null && !(typing && inEditor)
                val half = maxHeight * 0.55f
                val height = if (shell.full || typing) maxHeight else half
                Column(
                    Modifier.fillMaxWidth()
                        .height(if (!open) maxHeight else maxHeight - half)
                        .shown(!open || height < maxHeight)
                        .onFocusChanged { inEditor = it.hasFocus }
                        .background(Theme.colours.island)
                ) {
                    if (shell.files.isEmpty()) {
                        Box(Modifier.fillMaxSize(), Alignment.Center) {
                            Text("Open a file from Project or Search", color = Theme.colours.textMuted)
                        }
                    } else {
                        EditorTabs(shell)
                        // Every open file keeps its editor: its text, its undo steps and its place.
                        Box(Modifier.weight(1f)) {
                            for (file in shell.files) {
                                key(file.path) { Box(Modifier.shown(shell.selected == file.path)) { editor(file) } }
                            }
                        }
                    }
                }
                Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(height).shown(open)) {
                    for (tool in Tool.entries.filter { it in shell.used }) {
                        key(tool) {
                            Box(Modifier.fillMaxSize().shown(shell.tool == tool).background(Theme.colours.island)) {
                                window(tool)
                            }
                        }
                    }
                    HorizontalDivider()
                }
            }
            // The keyboard takes their room.
            if (!typing) {
                ToolBar(shell)
                StatusBar(model, shell)
            }
        }
    }
}

/** Hidden, a part keeps its state but is not drawn, takes no touch and is not read out. */
private fun Modifier.shown(on: Boolean) =
    layout { measurable, constraints ->
        val placeable = measurable.measure(constraints)
        layout(placeable.width, placeable.height) { if (on) placeable.place(0, 0) }
    }

/** A tool window's header: its name, its actions, and the buttons for its height and to hide it. */
@Composable
internal fun ToolWindowTitle(shell: Shell, text: String, actions: (@Composable () -> Unit)?) {
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            text,
            Modifier.weight(1f),
            style = MaterialTheme.typography.titleSmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        actions?.invoke()
        IconButton(
            if (shell.full) R.drawable.down else R.drawable.up,
            if (shell.full) "Half height" else "Full height",
        ) { shell.full = !shell.full }
        IconButton(R.drawable.hide, "Hide tool window") { shell.hide() }
    }
    HorizontalDivider()
}

/** The last failure, once for the whole project screen. */
@Composable
private fun ShellError(model: AppModel, shell: Shell) {
    val scope = rememberCoroutineScope()
    val error = model.error ?: return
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
