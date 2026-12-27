package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.GitStatus
import uniffi.ferris_idea_mobile.MobileException
import uniffi.ferris_idea_mobile.ProblemSeverity
import uniffi.ferris_idea_mobile.TestReport
import uniffi.ferris_idea_mobile.RemoteEditor
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.SaveOutcome
import uniffi.ferris_idea_mobile.SearchResult

/** The entry of a file's menu that lists its problems. */
internal const val PROBLEMS = "Problems"

/** A host file in an editor (SPEC-0326 v4 behaviours 16 to 18, 26). */
@Composable
internal fun EditorScreen(model: AppModel, shell: Shell, project: RemoteProject, file: OpenFile) {
    val path = file.path
    val scope = rememberCoroutineScope()
    var editor by remember(project, path) { mutableStateOf<RemoteEditor?>(null) }
    var readOnly by remember(project, path) { mutableStateOf(true) }
    val typed =
        remember(project, path) {
            // The core returns the text merged with what others wrote meanwhile.
            TypedText { base, now -> editor?.let { e -> model.run(quiet = true) { e.typeText(base, now) } } }
        }
    var other by remember(project, path) { mutableStateOf<String?>(null) }
    var conflict by remember(project, path) { mutableStateOf(false) }
    var showingProblems by remember(project, path) { mutableStateOf(false) }

    suspend fun save(overwrite: Boolean): Boolean {
        if (!typed.flush()) return false
        val e = editor ?: return false
        when (model.run { e.save(overwrite) }) {
            SaveOutcome.SAVED -> {
                if (overwrite) model.run { e.text() }?.let { if (!typed.pending) typed.show(it) }
                // Something may have been typed while the file was written.
                shell.mark(path, typed.pending)
                return true
            }
            SaveOutcome.CONFLICT -> conflict = true
            null -> {}
        }
        return false
    }

    suspend fun step(undo: Boolean) {
        if (!typed.flush()) return
        val e = editor ?: return
        model.run { if (undo) e.undo() else e.redo() }?.let(typed::show)
        model.run { e.isModified() }?.let { shell.mark(path, it) }
    }

    LaunchedEffect(project, path) {
        try {
            val opened = withContext(Dispatchers.IO) { project.openEditor(path) }
            val shown = withContext(Dispatchers.IO) { opened.text() }
            readOnly = opened.isReadOnly()
            editor = opened
            typed.show(shown)
            if (withContext(Dispatchers.IO) { opened.hasLocalVersion() }) {
                shell.mark(path, true)
                conflict = true
            }
        } catch (e: MobileException.NotText) {
            other = model.run { project.readFile(path) }?.let { "This file is not text (${it.size} bytes)." }
        } catch (e: MobileException) {
            model.error = describe(e)
        }
    }
    // The status line's count: after opening and after each save.
    LaunchedEffect(editor, path in shell.modified) {
        val e = editor ?: return@LaunchedEffect
        withContext(Dispatchers.IO) { runCatching { e.problems() } }
            .onSuccess { found -> shell.problems[path] = found.items.count { it.severity != ProblemSeverity.WEAK } }
    }
    LaunchedEffect(typed.text) {
        if (!typed.pending || editor == null) return@LaunchedEffect
        delay(500)
        typed.flush()
    }
    DisposableEffect(project, path) {
        model.handOver[path] = { typed.flush() }
        onDispose {
            model.handOver.remove(path)
            shell.actions.remove(path)
            val closing = editor
            editor = null  // a handover on its way ends without a call to the closed editor
            closing?.let { e -> Thread { runCatching { e.closeDocument(); e.close() } }.start() }
        }
    }

    val code = remember(project, path) { CodeHandle() }
    // The bars, the tab's menu and More act on the open file through these.
    SideEffect {
        val open = editor
        shell.actions[path] =
            FileActions(
                step = if (open == null || readOnly) null else { undo -> scope.launch { step(undo) } },
                more =
                    if (open == null) emptyList()
                    else listOfNotNull(
                            ("Save" to { scope.launch { save(false) }; Unit }).takeIf { !readOnly },
                            PROBLEMS to { showingProblems = true },
                        ),
                code = code,
            )
    }

    Column(Modifier.fillMaxSize()) {
        if (editor != null && !readOnly) {
            CodeEditor(
                path,
                typed.text,
                {
                    typed.text = it
                    // At once, not after a pause: closing the tab right after the last key asks.
                    if (typed.pending) shell.mark(path, true)
                },
                Modifier.fillMaxSize(),
                code,
            ) { shell.carets[path] = it }
        } else if (editor != null) {
            CodeEditor(path, typed.text, null, Modifier.fillMaxSize(), code) { shell.carets[path] = it }
        } else {
            SelectionContainer {
                Text(
                    other ?: "",
                    fontFamily = Mono,
                    style = MaterialTheme.typography.bodySmall,
                    modifier =
                        Modifier.fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .horizontalScroll(rememberScrollState())
                            .padding(16.dp)
                            .testTag("file-text"),
                )
            }
        }
    }
    editor?.let { e -> if (showingProblems) ProblemsDialog(model, e) { showingProblems = false } }
    if (conflict) {
        AlertDialog(
            onDismissRequest = { conflict = false },
            title = { Text("$path changed on the host") },
            confirmButton = {
                TextButton(onClick = { conflict = false; scope.launch { save(true) } }) { Text("Overwrite") }
            },
            dismissButton = {
                Row {
                    TextButton(
                        onClick = {
                            conflict = false
                            scope.launch {
                                val e = editor ?: return@launch
                                model.run { e.reload() }?.let {
                                    typed.show(it.text)
                                    if (it.othersUnsaved) {
                                        model.notice = "Another window has unsaved changes in $path; they stay."
                                    }
                                }
                                model.run { e.isModified() }?.let { shell.mark(path, it) }
                            }
                        }
                    ) { Text("Reload") }
                    TextButton(onClick = { conflict = false }) { Text("Cancel") }
                }
            },
        )
    }
    if (shell.closing == path) {
        UnsavedDialog(shell, path) { scope.launch { if (save(false) && path !in shell.modified) shell.close(path) } }
    }
}

/**
 * Closing a tab with unsaved changes asks first (v4 behaviour 26). `save` starts in the editor's
 * scope: one of the dialog's own would end with the dialog, before anything is saved.
 */
@Composable
internal fun UnsavedDialog(shell: Shell, path: String, save: () -> Unit) {
    AlertDialog(
        onDismissRequest = { shell.closing = null },
        title = { Text("${path.substringAfterLast('/')} has unsaved changes") },
        confirmButton = {
            TextButton(onClick = { shell.closing = null; save() }) { Text("Save") }
        },
        dismissButton = {
            Row {
                TextButton(onClick = { shell.close(path) }) {
                    Text("Discard", color = MaterialTheme.colorScheme.error)
                }
                TextButton(onClick = { shell.closing = null }) { Text("Cancel") }
            }
        },
    )
}

/** Search in the host's files (v4 behaviour 19). */
@Composable
internal fun SearchScreen(model: AppModel, s: Screen.Files) {
    val scope = rememberCoroutineScope()
    var query by remember(s.project) { mutableStateOf("") }
    var regex by remember(s.project) { mutableStateOf(false) }
    var matchCase by remember(s.project) { mutableStateOf(false) }
    var result by remember(s.project) { mutableStateOf<SearchResult?>(null) }
    Column(Modifier.fillMaxSize()) {
        Title("Search")
        Column(Modifier.padding(horizontal = 16.dp)) {
            OutlinedTextField(
                query,
                { query = it },
                label = { Text("Text to find") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth().testTag("query"),
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                CheckRow("Regex", regex, { regex = it })
                CheckRow("Match case", matchCase, { matchCase = it })
                Button(
                    onClick = { scope.launch { result = model.run { s.project.search(query, regex, matchCase) } } },
                    enabled = query.isNotEmpty() && !model.busy,
                ) { Text("Find") }
            }
        }
        result?.let { r ->
            Text(
                "${r.total} matches" + if (r.truncated) " (first 500)" else "",
                modifier = Modifier.padding(16.dp),
            )
            LazyColumn(Modifier.fillMaxSize()) {
                for (file in r.files) {
                    items(file.matches) { m ->
                        Column(
                            Modifier.fillMaxWidth()
                                .clickable { s.shell.open(file.path, m.line) }
                                .padding(horizontal = 16.dp, vertical = 8.dp)
                        ) {
                            Text("${file.path}:${m.line}", style = MaterialTheme.typography.bodySmall)
                            Text(m.text.trim(), fontFamily = Mono, maxLines = 2)
                        }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

/** The host's run configurations and one run's output (v4 behaviour 20). */
@Composable
internal fun RunScreen(model: AppModel, shell: Shell, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    val configs = shell.configs
    val run = shell.run
    var output by remember(project) { mutableStateOf("") }
    var state by remember(project) { mutableStateOf("") }
    var report by remember(project) { mutableStateOf<TestReport?>(null) }
    val mayRun = "run" in shell.rights
    LaunchedEffect(project) { model.run { project.runConfigurations() }?.let { shell.configs = it } }

    suspend fun start(name: String) {
        val started = model.run { project.startRun(name) } ?: return
        shell.run = started
        shell.runs = Running(name, Tool.RUN, System.currentTimeMillis(), started.id()) { started.stop() }
        output = ""
        report = null
        state = "running"
        state =
            followRun(
                read = { withContext(Dispatchers.IO) { started.output(500u) } },
                reconnect = { pause ->
                    model.reconnect()
                    if (!model.connected) delay(pause * 1000)
                },
            ) { text, now ->
                output = (output + text).takeLast(1 shl 20)
                state = now
            }
        // The report arrives right after the end of the output (v5 behaviour 31).
        for (i in 0 until 10) {
            report = withContext(Dispatchers.IO) { started.testReport() }
            if (report != null) break
            delay(200)
        }
        shell.run = null
        shell.runs = null
        shell.again?.let { shell.starting = it }
        shell.again = null
    }
    // The Run key; in `scope`, since clearing the wish ends this effect.
    LaunchedEffect(shell.starting) {
        val name = shell.starting ?: return@LaunchedEffect
        shell.starting = null
        scope.launch { start(name) }
    }
    ToolPage("Run") {
        configs?.let { c ->
            if (!c.trusted) {
                Text(
                    "The host does not trust this project, so it runs none of its code. Trust it on the computer.",
                    modifier = Modifier.padding(16.dp),
                )
            }
            for (name in c.names) {
                TextButton(
                    enabled = mayRun && run == null && !model.busy,
                    onClick = {
                        scope.launch { start(name) }
                    },
                ) { Text(if (name in c.tests) "✓ $name (tests)" else name) }
            }
        }
        if (output.isNotEmpty() || run != null) {
            Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(state, Modifier.weight(1f))
                run?.let { r -> TextButton(onClick = { scope.launch { model.run { r.stop() } } }) { Text("Stop") } }
            }
            report?.let { TestReportList(it) }
            SelectionContainer {
                Text(
                    output,
                    fontFamily = Mono,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.fillMaxWidth().padding(16.dp),
                )
            }
        }
    }
}

/** Changed files and a commit (v4 behaviour 21), branches, fetch, pull and push (v5). */
@Composable
internal fun GitScreen(model: AppModel, shell: Shell, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    var status by remember(project) { mutableStateOf<GitStatus?>(null) }
    var message by remember(project) { mutableStateOf("") }
    var done by remember(project) { mutableStateOf<String?>(null) }
    val mayCommit = "vcs-write" in shell.rights
    val shown = shell.tool == Tool.COMMIT
    LaunchedEffect(project, shown) { if (shown) status = model.run { project.gitStatus() } }
    ToolPage("Commit") {
        status?.let { st ->
            Text("Branch ${st.branch ?: "(detached)"}", modifier = Modifier.padding(16.dp))
            if (st.files.isEmpty()) Text("No changes", modifier = Modifier.padding(horizontal = 16.dp))
            for (f in st.files) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)) {
                    Text(f.path, fontFamily = Mono, modifier = Modifier.weight(1f))
                    Text(listOfNotNull(f.staged, f.unstaged).joinToString(" / "))
                }
            }
            if (st.files.isNotEmpty() && mayCommit) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(message, { message = it }, label = { Text("Commit message") }, modifier = Modifier.fillMaxWidth().tabMoves())
                    Button(
                        onClick = {
                            scope.launch {
                                model.run { project.commit(message, emptyList()) }?.let {
                                    done = it
                                    message = ""
                                    status = model.run { project.gitStatus() }
                                }
                            }
                        },
                        enabled = message.isNotBlank() && !model.busy,
                    ) { Text("Commit all changes") }
                }
            }
        }
        done?.let { Text("Committed $it", modifier = Modifier.padding(16.dp)) }
        BranchesPanel(model, project) {
            status = model.run { project.gitStatus() }
            shell.load()
        }
    }
}
