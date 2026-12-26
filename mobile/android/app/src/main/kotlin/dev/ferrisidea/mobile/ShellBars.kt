package dev.ferrisidea.mobile

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** An icon as a button, 48 dp each way; TalkBack reads `label`. */
@Composable
internal fun IconButton(
    @DrawableRes icon: Int,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    Box(
        modifier
            .sizeIn(48.dp, 48.dp)
            .clickable(enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label }
            .alpha(if (enabled) 1f else 0.4f),
        Alignment.Center,
    ) {
        Icon(icon)
    }
}

/** The open files; a modified one has a dot, the selected one the desktop's underline. */
@Composable
internal fun EditorTabs(shell: Shell) {
    val state = rememberLazyListState()
    LaunchedEffect(shell.selected, shell.files.size) {
        val at = shell.files.indexOfFirst { it.path == shell.selected }
        if (at >= 0) state.animateScrollToItem(at)
    }
    Column(Modifier.background(Theme.colours.island)) {
        LazyRow(Modifier.fillMaxWidth().weight(1f), state) {
            items(shell.files, key = { it.path }) { file -> EditorTab(shell, file) }
        }
        HorizontalDivider()
    }
}

/** What can be done with an open file: in the menu of its tab and in More, as "This file". */
@Composable
internal fun FileEntries(shell: Shell, path: String, close: () -> Unit) {
    val actions = shell.actions[path]
    for ((name, act) in actions?.more.orEmpty()) DropdownMenuItem({ Text(name) }, { close(); act() })
    actions?.step?.let { step -> DropdownMenuItem({ Text("Redo") }, { close(); step(false) }) }
    DropdownMenuItem({ Text("Close ${path.substringAfterLast('/')}") }, { close(); shell.askClose(path) })
}

@Composable
private fun EditorTab(shell: Shell, file: OpenFile) {
    val selected = shell.selected == file.path
    val modified = file.path in shell.modified
    val line = Theme.colours.tabUnderline
    var menu by remember { mutableStateOf(false) }
    Row(
        Modifier.then(if (selected) Modifier.background(Theme.colours.tabSelected) else Modifier)
            .drawBehind {
                val height = Tokens.tabUnderlineHeight.toPx()
                if (selected) drawRect(line, Offset(0f, size.height - height), Size(size.width, height))
            },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.heightIn(min = 48.dp)
                .selectable(selected, role = Role.Tab) { if (selected) menu = true else shell.selected = file.path }
                .testTag("tab ${file.path}")
                .semantics {
                    contentDescription = if (modified) "${file.name}, modified" else file.name
                    if (selected) onClick("Show what can be done with the file", null)
                }
                .padding(start = 12.dp),
            Arrangement.spacedBy(6.dp),
            Alignment.CenterVertically,
        ) {
            Icon(fileIcon(file.name), size = 16.dp)
            Text(file.name, Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.bodyMedium)
            if (modified) Box(Modifier.size(7.dp).background(Theme.colours.accent, CircleShape))
            if (selected) Icon(R.drawable.chevron_down, size = 14.dp)
        }
        DropdownMenu(menu, { menu = false }) { FileEntries(shell, file.path) { menu = false } }
        IconButton(R.drawable.close, "Close ${file.name}") { shell.askClose(file.path) }
    }
}

/** The path and the actions above an editor's text. */
@Composable
internal fun EditorBar(file: OpenFile, actions: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().background(Theme.colours.island).heightIn(min = 48.dp).padding(start = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            file.line?.let { "${file.path}:$it" } ?: file.path,
            Modifier.weight(1f),
            color = Theme.colours.textMuted,
            style = MaterialTheme.typography.bodySmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        actions()
    }
}

/** The connection behind its mark in the bars. */
@Composable
internal fun ConnectionDialog(model: AppModel, shell: Shell, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    @Composable
    fun Fact(name: String, value: String, mono: Boolean = false) =
        Column(Modifier.padding(vertical = 6.dp)) {
            Text(name, color = Theme.colours.textMuted, style = MaterialTheme.typography.bodySmall)
            Text(value, fontFamily = if (mono) Mono else null)
        }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Connection") },
        text = {
            Column {
                model.error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                Fact("Host", shell.address)
                model.hosts.firstOrNull { it.address == shell.address }?.let { Fact("Host key", it.fingerprint, true) }
                Fact("State", if (model.connected) "Connected, encrypted" else "Not connected")
                Fact("This device may", shell.rights.sorted().joinToString(", "))
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Done") } },
        dismissButton = { TextButton(onClick = { scope.launch { model.reconnect() } }) { Text("Reconnect") } },
    )
}

internal fun unsavedChanges(files: Int) =
    if (files == 1) "1 file has unsaved changes" else "$files files have unsaved changes"
