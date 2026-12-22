package dev.ferrisidea.mobile

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.isDatabaseName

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

/** A widget of the header: a name with a menu. */
@Composable
private fun Widget(
    label: String,
    modifier: Modifier = Modifier,
    content: @Composable RowScope.() -> Unit,
    menu: @Composable (close: () -> Unit) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        Row(
            Modifier.heightIn(min = 48.dp)
                .clickable(role = Role.DropdownList) { open = true }
                .clearAndSetSemantics { contentDescription = label }
                .padding(horizontal = 4.dp),
            Arrangement.spacedBy(4.dp),
            Alignment.CenterVertically,
        ) {
            content()
            Icon(R.drawable.chevron_down, size = 14.dp)
        }
        DropdownMenu(open, { open = false }) { menu { open = false } }
    }
}

@Composable
private fun Name(text: String, weight: FontWeight? = null) =
    Text(
        text,
        fontWeight = weight,
        style = MaterialTheme.typography.bodyMedium,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )

/** The header: project, branch and run widgets, as at the top of the desktop's window. */
@Composable
internal fun ShellHeader(model: AppModel, shell: Shell) {
    val scope = rememberCoroutineScope()
    Row(
        Modifier.fillMaxWidth().background(Theme.colours.window).padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ProjectWidget(model, shell, Modifier.weight(1f, fill = false))
        val branches = shell.branches
        if (branches != null) {
            Widget(
                "Branch ${shell.branch}",
                Modifier.weight(1f, fill = false),
                { Icon(R.drawable.branch, size = 16.dp); Box(Modifier.weight(1f, fill = false)) { Name(shell.branch ?: "") } },
            ) { close ->
                for (b in branches.branches) {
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
                DropdownMenuItem(
                    { Text("Commit, fetch, pull and push…") },
                    { close(); shell.show(Tool.COMMIT) },
                )
            }
        }
        Spacer(Modifier.weight(0.01f))
        if (shell.project != null) RunWidget(model, shell)
    }
    shell.leaving?.let { go ->
        AlertDialog(
            onDismissRequest = { shell.leaving = null },
            title = { Text("${shell.modified.size} files have unsaved changes") },
            confirmButton = {
                TextButton(onClick = { shell.leaving = null; go() }) {
                    Text("Discard and leave", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = { shell.leaving = null }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun ProjectWidget(model: AppModel, shell: Shell, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    // The model's scope would outlive the screen; the project closes before the next one opens.
    fun switch(open: suspend () -> Unit) = shell.leave { model.leaveProject(open) }
    LaunchedEffect(Unit) { if (model.phoneProjects.isEmpty()) scope.launch { model.refreshLocal() } }
    Widget(
        "Project ${shell.name}",
        modifier.testTag("project-widget"),
        {
            Box(
                Modifier.size(24.dp)
                    .background(Theme.colours.accent, RoundedCornerShape(Tokens.radiusSelection)),
                Alignment.Center,
            ) {
                Text(
                    shell.name.take(1).uppercase(),
                    color = Theme.colours.onAccent,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.Bold,
                )
            }
            Box(Modifier.weight(1f, fill = false)) { Name(shell.name, FontWeight.Bold) }
        },
    ) { close ->
        for (host in model.hosts.filter { it.address != shell.address }) {
            DropdownMenuItem(
                { Text("${host.folder ?: host.address} on ${host.address}") },
                { close(); switch { model.open(host.address) } },
            )
        }
        for (name in model.phoneProjects.filter { shell.project != null || it != shell.name }) {
            DropdownMenuItem(
                { Text("$name on this phone") },
                { close(); switch { model.openLocal(name) } },
            )
        }
        HorizontalDivider()
        DropdownMenuItem({ Text("Close project") }, { close(); switch {} })
    }
}

@Composable
private fun RunWidget(model: AppModel, shell: Shell) {
    val scope = rememberCoroutineScope()
    val names = shell.configs?.names.orEmpty()
    if (names.isNotEmpty()) {
        Widget(
            "Run configuration ${shell.config}",
            Modifier.sizeIn(maxWidth = 130.dp),
            { Box(Modifier.weight(1f, fill = false)) { Name(shell.config ?: "") } },
        ) { close ->
            for (name in names) {
                DropdownMenuItem(
                    { Text(if (name == shell.config) "✓ $name" else name) },
                    { close(); shell.config = name },
                )
            }
        }
    }
    val run = shell.run
    if (run != null) {
        IconButton(R.drawable.stop, "Stop") { scope.launch { model.run { run.stop() } } }
    } else {
        IconButton(R.drawable.run, "Run ${shell.config ?: ""}", enabled = shell.mayRun) {
            shell.starting = shell.config
            shell.show(Tool.RUN)
        }
    }
    IconButton(R.drawable.debug, "Debug") { shell.show(Tool.DEBUG) }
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
        LazyRow(Modifier.fillMaxWidth(), state) {
            items(shell.files, key = { it.path }) { file -> EditorTab(shell, file) }
        }
        HorizontalDivider()
    }
}

@Composable
private fun EditorTab(shell: Shell, file: OpenFile) {
    val selected = shell.selected == file.path
    val modified = file.path in shell.modified
    val line = Theme.colours.tabUnderline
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
                .selectable(selected, role = Role.Tab) { shell.selected = file.path }
                .testTag("tab ${file.path}")
                .semantics { contentDescription = if (modified) "${file.name}, modified" else file.name }
                .padding(start = 12.dp),
            Arrangement.spacedBy(6.dp),
            Alignment.CenterVertically,
        ) {
            Icon(fileIcon(file.name), size = 16.dp)
            Text(file.name, Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.bodyMedium)
            if (modified) Box(Modifier.size(7.dp).background(Theme.colours.accent, CircleShape))
        }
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

/** The tool windows' bar at the bottom, in place of the desktop's side stripes. */
@Composable
internal fun ToolBar(shell: Shell) {
    Row(
        Modifier.fillMaxWidth().background(Theme.colours.window).padding(horizontal = 4.dp, vertical = 2.dp),
        Arrangement.spacedBy(2.dp),
    ) {
        for (tool in shell.tools) {
            val open = shell.tool == tool
            Column(
                Modifier.weight(1f)
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(Tokens.radiusControl))
                    .then(if (open) Modifier.background(Theme.colours.selection) else Modifier)
                    .selectable(open, role = Role.Tab) { shell.toggle(tool) }
                    .testTag("tool ${tool.name.lowercase()}")
                    .padding(vertical = 4.dp),
                Arrangement.Center,
                Alignment.CenterHorizontally,
            ) {
                Icon(tool.icon, size = 20.dp)
                Text(
                    tool.title,
                    color = if (open) Theme.colours.text else Theme.colours.textMuted,
                    style = MaterialTheme.typography.labelSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** The status line: the host and its latency, the branch, the file's problems and encoding. */
@Composable
internal fun StatusBar(model: AppModel, shell: Shell) {
    var details by remember { mutableStateOf(false) }
    @Composable
    fun Item(text: String, modifier: Modifier = Modifier) =
        Text(
            text,
            modifier,
            color = Theme.colours.textMuted,
            style = MaterialTheme.typography.bodySmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    Row(
        Modifier.fillMaxWidth()
            .background(Theme.colours.window)
            .heightIn(min = Tokens.statusHeight)
            .padding(horizontal = 12.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        if (shell.project == null) {
            Item("On this phone")
        } else {
            // Android widens the touch area of a clickable to 48 dp by itself.
            Row(
                Modifier.weight(1f, fill = false)
                    .clickable(onClickLabel = "Show the connection") { details = true }
                    .testTag("status-host"),
                Arrangement.spacedBy(4.dp),
                Alignment.CenterVertically,
            ) {
                Icon(if (model.connected) R.drawable.lock else R.drawable.offline, size = 13.dp)
                Item(if (model.connected) shell.host else "${shell.host} not connected")
                model.latency?.let { if (model.connected) Item("$it ms") }
            }
        }
        shell.branch?.let { Item(it, Modifier.weight(1f, fill = false)) }
        Spacer(Modifier.weight(0.01f))
        shell.selected?.let { path ->
            val problems = shell.problems[path] ?: 0
            if (problems > 0) {
                Row(
                    Modifier.clearAndSetSemantics { contentDescription = "$problems problems" },
                    Arrangement.spacedBy(4.dp),
                    Alignment.CenterVertically,
                ) {
                    Icon(R.drawable.problem_warning, size = 13.dp)
                    Item("$problems")
                }
            }
            if (!isDatabaseName(path)) Item("UTF-8")
        }
    }
    if (details) ConnectionDialog(model, shell) { details = false }
}

/** The connection behind the status line. */
@Composable
private fun ConnectionDialog(model: AppModel, shell: Shell, onClose: () -> Unit) {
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
