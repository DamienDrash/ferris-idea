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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.GitStatus
import uniffi.ferris_idea_mobile.MobileException
import uniffi.ferris_idea_mobile.TestReport
import uniffi.ferris_idea_mobile.RemoteEditor
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.RemoteRun
import uniffi.ferris_idea_mobile.RunConfigurations
import uniffi.ferris_idea_mobile.SaveOutcome
import uniffi.ferris_idea_mobile.SearchResult

/** A host file in an editor (SPEC-0326 v4 behaviours 16 to 18, 26). */
@Composable
internal fun EditorScreen(model: AppModel, project: RemoteProject, path: String, line: UInt?) {
    val scope = rememberCoroutineScope()
    var editor by remember(project, path) { mutableStateOf<RemoteEditor?>(null) }
    var readOnly by remember(project, path) { mutableStateOf(true) }
    val typed =
        remember(project, path) {
            // The core returns the text merged with what others wrote meanwhile.
            TypedText { base, now -> editor?.let { e -> model.run { e.typeText(base, now) } } }
        }
    var other by remember(project, path) { mutableStateOf<String?>(null) }
    var modified by remember(project, path) { mutableStateOf(false) }
    var conflict by remember(project, path) { mutableStateOf(false) }
    var leaving by remember(project, path) { mutableStateOf(false) }
    var showingProblems by remember(project, path) { mutableStateOf(false) }

    suspend fun save(overwrite: Boolean): Boolean {
        if (!typed.flush()) return false
        val e = editor ?: return false
        when (model.run { e.save(overwrite) }) {
            SaveOutcome.SAVED -> {
                if (overwrite) model.run { e.text() }?.let { if (!typed.pending) typed.show(it) }
                // Something may have been typed while the file was written.
                modified = typed.pending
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
        modified = model.run { e.isModified() } ?: modified
    }

    LaunchedEffect(project, path) {
        try {
            val opened = withContext(Dispatchers.IO) { project.openEditor(path) }
            val shown = withContext(Dispatchers.IO) { opened.text() }
            readOnly = opened.isReadOnly()
            editor = opened
            typed.show(shown)
            if (withContext(Dispatchers.IO) { opened.hasLocalVersion() }) {
                modified = true
                conflict = true
            }
        } catch (e: MobileException.NotText) {
            other = model.run { project.readFile(path) }?.let { "This file is not text (${it.size} bytes)." }
        } catch (e: MobileException) {
            model.error = describe(e)
        }
    }
    LaunchedEffect(typed.text) {
        if (!typed.pending || editor == null) return@LaunchedEffect
        modified = true
        delay(500)
        typed.flush()
    }
    DisposableEffect(project, path) {
        model.handOver = { typed.flush() }
        model.leaveEditor = { if (modified || typed.pending) { leaving = true; false } else true }
        onDispose {
            model.leaveEditor = null
            model.handOver = null
            editor?.let { e -> Thread { runCatching { e.closeDocument(); e.close() } }.start() }
        }
    }

    Column(Modifier.fillMaxSize()) {
        Title(if (line != null) "$path:$line" else path) {
            Row {
                if (editor != null) {
                    TextButton(onClick = { showingProblems = true }) { Text("Problems") }
                }
                if (!readOnly) {
                    TextButton(onClick = { scope.launch { step(true) } }) { Text("Undo") }
                    TextButton(onClick = { scope.launch { step(false) } }) { Text("Redo") }
                    TextButton(onClick = { scope.launch { save(false) } }, Modifier.testTag("save")) {
                        Text("Save")
                    }
                }
            }
        }
        ErrorText(model)
        if (editor != null && !readOnly) {
            OutlinedTextField(
                typed.text,
                { typed.text = it },
                textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = Mono),
                keyboardOptions =
                    KeyboardOptions(
                        capitalization = KeyboardCapitalization.None,
                        autoCorrectEnabled = false,
                    ),
                modifier = Modifier.fillMaxSize().padding(8.dp).testTag("editor"),
            )
        } else {
            SelectionContainer {
                Text(
                    other ?: typed.text,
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
                                modified = model.run { e.isModified() } ?: modified
                            }
                        }
                    ) { Text("Reload") }
                    TextButton(onClick = { conflict = false }) { Text("Cancel") }
                }
            },
        )
    }
    if (leaving) {
        AlertDialog(
            onDismissRequest = { leaving = false },
            title = { Text("Unsaved changes") },
            confirmButton = {
                TextButton(
                    onClick = {
                        leaving = false
                        scope.launch {
                            if (save(false)) {
                                modified = false
                                model.back()
                            }
                        }
                    }
                ) { Text("Save") }
            },
            dismissButton = {
                Row {
                    TextButton(onClick = { leaving = false; modified = false; model.back() }) { Text("Discard") }
                    TextButton(onClick = { leaving = false }) { Text("Cancel") }
                }
            },
        )
    }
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
        ErrorText(model)
        Column(Modifier.padding(horizontal = 16.dp)) {
            OutlinedTextField(
                query,
                { query = it },
                label = { Text("Text to find") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth().testTag("query"),
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(regex, { regex = it })
                Text("Regex")
                Checkbox(matchCase, { matchCase = it })
                Text("Match case")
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
                                .clickable { model.screen = s.copy(file = file.path, line = m.line) }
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
internal fun RunScreen(model: AppModel, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    var configs by remember(project) { mutableStateOf<RunConfigurations?>(null) }
    var run by remember(project) { mutableStateOf<RemoteRun?>(null) }
    var output by remember(project) { mutableStateOf("") }
    var state by remember(project) { mutableStateOf("") }
    var report by remember(project) { mutableStateOf<TestReport?>(null) }
    var mayRun by remember(project) { mutableStateOf(false) }
    LaunchedEffect(project) {
        mayRun = withContext(Dispatchers.IO) { project.rights().contains("run") }
        configs = model.run { project.runConfigurations() }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Title("Run")
        ErrorText(model)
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
                        scope.launch {
                            val started = model.run { project.startRun(name) } ?: return@launch
                            run = started
                            output = ""
                            report = null
                            state = "running"
                            while (true) {
                                val now = model.run { started.output(500u) } ?: break
                                output = (output + now.stdout + now.stderr).takeLast(1 shl 20)
                                if (now.finished) {
                                    state = now.exitCode?.let { "exited with $it" } ?: "ended"
                                    break
                                }
                            }
                            if (state == "running") state = "lost; reconnect and look again"
                            // The report arrives right after the end of the output (v5 behaviour 31).
                            for (i in 0 until 10) {
                                if (state == "running") break
                                report = withContext(Dispatchers.IO) { started.testReport() }
                                if (report != null) break
                                delay(200)
                            }
                            run = null
                        }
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
internal fun GitScreen(model: AppModel, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    var status by remember(project) { mutableStateOf<GitStatus?>(null) }
    var message by remember(project) { mutableStateOf("") }
    var done by remember(project) { mutableStateOf<String?>(null) }
    var mayCommit by remember(project) { mutableStateOf(false) }
    LaunchedEffect(project) {
        mayCommit = withContext(Dispatchers.IO) { project.rights().contains("vcs-write") }
        status = model.run { project.gitStatus() }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Title("Git")
        ErrorText(model)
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
                    OutlinedTextField(message, { message = it }, label = { Text("Commit message") }, modifier = Modifier.fillMaxWidth())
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
        BranchesPanel(model, project) { status = model.run { project.gitStatus() } }
    }
}
