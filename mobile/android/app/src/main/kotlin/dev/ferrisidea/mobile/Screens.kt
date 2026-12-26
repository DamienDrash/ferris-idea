package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.EntryKind
import uniffi.ferris_idea_mobile.RemoteEntry

@Composable
fun App(model: AppModel) {
    val project = model.screen is Screen.Files || model.screen is Screen.Local
    // Behind the system bars: the colour of the header and of the status line.
    Surface(
        Modifier.fillMaxSize(),
        color = if (project) Theme.colours.window else Theme.colours.island,
        contentColor = Theme.colours.text,
    ) {
        // A project's screen runs to the glass: its frame keeps clear of bars, cut-out and keyboard.
        Box(if (project) Modifier.fillMaxSize() else Modifier.safeDrawingPadding().imePadding()) {
            when (val s = model.screen) {
                is Screen.Pair -> PairScreen(model)
                is Screen.Scan -> ScanScreen(model)
                is Screen.Digits -> DigitsScreen(model, s)
                is Screen.Files -> ProjectScreen(model, s)
                is Screen.Local -> LocalProjectScreen(model, s)
            }
            if (model.busy) {
                CircularProgressIndicator(Modifier.align(Alignment.Center))
            }
            model.notice?.let {
                AlertDialog(
                    onDismissRequest = { model.notice = null },
                    confirmButton = { TextButton(onClick = { model.notice = null }) { Text("OK") } },
                    text = { Text(it) },
                )
            }
        }
    }
}

@Composable
internal fun Title(text: String, action: (@Composable () -> Unit)? = null) {
    LocalShell.current?.let { return ToolWindowTitle(it, text, action) }
    Row(
        Modifier.fillMaxWidth().padding(16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(text, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
        action?.invoke()
    }
}

/** A tool window's page: its title row, with the way to hide it, stays while the rest scrolls. */
@Composable
internal fun ToolPage(title: String, content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.fillMaxSize()) {
        Title(title)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), content = content)
    }

@Composable
internal fun ErrorText(model: AppModel) {
    model.error?.let {
        Text(
            it,
            color = MaterialTheme.colorScheme.error,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp).testTag("error"),
        )
    }
}

@Composable
private fun PairScreen(model: AppModel) {
    val scope = rememberCoroutineScope()
    var address by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Title("Ferris IDEA")
        ErrorText(model)
        Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Pair with a computer", style = MaterialTheme.typography.titleMedium)
            Button(onClick = { model.screen = Screen.Scan }, enabled = !model.busy) {
                Text("Scan QR code")
            }
            OutlinedTextField(
                address,
                { address = it },
                label = { Text("host:port, or an ferris-idea-pair:// link") },
                singleLine = true,
                enabled = !model.busy,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, autoCorrectEnabled = false),
                modifier = Modifier.fillMaxWidth().testTag("address"),
            )
            OutlinedTextField(
                code,
                { code = it },
                label = { Text("Pairing code") },
                singleLine = true,
                enabled = !model.busy,
                keyboardOptions =
                    KeyboardOptions(
                        capitalization = KeyboardCapitalization.Characters,
                        autoCorrectEnabled = false,
                        keyboardType = KeyboardType.Password,
                    ),
                modifier = Modifier.fillMaxWidth().testTag("code"),
            )
            Button(
                onClick = { scope.launch { model.begin(address, code) } },
                enabled = address.isNotBlank() && !model.busy,
            ) {
                Text("Pair")
            }
        }
        LocalProjectsSection(model)
        if (model.hosts.isNotEmpty()) {
            Text(
                "Paired",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(16.dp),
            )
            for (host in model.hosts) {
                Row(
                    Modifier.fillMaxWidth()
                        .clickable(enabled = !model.busy) { scope.launch { model.open(host.address) } }
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(host.folder ?: host.address)
                        if (host.folder != null) {
                            Text(host.address, style = MaterialTheme.typography.bodySmall)
                        }
                        Text(
                            host.fingerprint,
                            fontFamily = Mono,
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    TextButton(
                        onClick = { scope.launch { model.forget(host.address) } },
                        enabled = !model.busy,
                    ) {
                        Text("Forget")
                    }
                }
                HorizontalDivider()
            }
        }
    }
}

/** The digits as TalkBack is to say them: one after the other, not as one number (hand test 226). */
internal fun oneByOne(digits: String) = digits.toList().joinToString(", ")

@Composable
private fun DigitsScreen(model: AppModel, s: Screen.Digits) {
    val scope = rememberCoroutineScope()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Title("Check the digits")
        ErrorText(model)
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Compare with the computer", style = MaterialTheme.typography.titleMedium)
            Text(
                s.pairing.digits(),
                fontSize = 40.sp,
                fontFamily = Mono,
                modifier = Modifier.testTag("digits").semantics { contentDescription = oneByOne(s.pairing.digits()) },
            )
            Text(
                "Host key ${s.pairing.hostFingerprint()}",
                fontFamily = Mono,
                style = MaterialTheme.typography.bodySmall,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Button(
                    onClick = { model.confirm(s.pairing) },
                    enabled = !model.busy,
                ) {
                    Text("They match")
                }
                OutlinedButton(
                    onClick = { scope.launch { model.decline(s.pairing) } },
                    enabled = !model.busy,
                ) {
                    Text("They differ", color = MaterialTheme.colorScheme.error)
                }
            }
        }
    }
}

/** A project on the host with its editors and tool windows (v4 behaviour 24, v5 behaviour 39). */
@Composable
private fun ProjectScreen(model: AppModel, s: Screen.Files) =
    ProjectShell(model, s.shell, { EditorScreen(model, s.shell, s.project, it) }) { tool ->
        when (tool) {
            Tool.PROJECT -> FolderScreen(model, s)
            Tool.SEARCH -> SearchScreen(model, s)
            Tool.RUN -> RunScreen(model, s.shell, s.project)
            Tool.COMMIT -> GitScreen(model, s.shell, s.project)
            Tool.TERMINAL -> TerminalScreen(model, s.shell, s.project)
            Tool.AGENTS -> s.shell.agents?.let { AgentsScreen(model, s.shell, it) }
            Tool.DEBUG -> DebugScreen(model, s.shell, s.project)
        }
    }

@Composable
private fun FolderScreen(model: AppModel, s: Screen.Files) {
    val shell = s.shell
    val path = shell.folders.last()
    val shown = shell.tool == Tool.PROJECT
    var entries by remember(s.project, path) { mutableStateOf<List<RemoteEntry>>(emptyList()) }
    var showingNotices by remember { mutableStateOf(false) }
    LaunchedEffect(s.project, path, shown) {
        if (shown) model.run { s.project.list(path) }?.let { entries = it }
    }
    Column(Modifier.fillMaxSize()) {
        Title(if (path == ".") "Project" else path) {
            if (path == ".") {
                IconButton(R.drawable.tw_notifications, "Notices", Modifier.testTag("notices")) {
                    showingNotices = true
                }
            }
        }
        if (showingNotices) NoticesDialog(s.project) { showingNotices = false }
        LazyColumn(Modifier.fillMaxSize().testTag("entries")) {
            items(entries, key = { it.path }) { entry ->
                val (label, onClick) =
                    when (entry.kind) {
                        EntryKind.DIRECTORY ->
                            entry.name to { shell.folders += entry.path }
                        EntryKind.FILE -> entry.name to { shell.open(entry.path) }
                        EntryKind.LINK -> "${entry.name} (link)" to null
                    }
                EntryRow(
                    label,
                    Modifier.fillMaxWidth()
                        .let { m -> if (onClick != null) m.clickable(enabled = !model.busy, onClick = onClick) else m },
                    folder = entry.kind == EntryKind.DIRECTORY,
                    muted = onClick == null,
                )
                HorizontalDivider()
            }
        }
    }
}
