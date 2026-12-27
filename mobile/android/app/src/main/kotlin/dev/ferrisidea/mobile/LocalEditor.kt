package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.HistoryEntry
import uniffi.ferris_idea_mobile.HistoryReason
import uniffi.ferris_idea_mobile.LocalEditor
import uniffi.ferris_idea_mobile.LocalProject
import uniffi.ferris_idea_mobile.MobileException
import uniffi.ferris_idea_mobile.SaveOutcome
import uniffi.ferris_idea_mobile.SearchMatch

/**
 * A file of a local project in an editor: undo, save with the conflict question, find and replace,
 * and the file's local history (SPEC-0326 v9 behaviour 60, as v8 behaviour 57).
 */
@Composable
internal fun LocalEditorScreen(model: AppModel, shell: Shell, project: LocalProject, file: OpenFile) {
    val path = file.path
    val scope = rememberCoroutineScope()
    var editor by remember(project, path) { mutableStateOf<LocalEditor?>(null) }
    val typed =
        remember(project, path) {
            TypedText { _, now -> editor?.let { e -> model.run(quiet = true) { e.setText(now); now } } }
        }
    var other by remember(project, path) { mutableStateOf<String?>(null) }
    var conflict by remember(project, path) { mutableStateOf(false) }
    var finding by remember { mutableStateOf(false) }
    var history by remember { mutableStateOf(false) }
    var preview by remember(project, path) { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    val turn = {
        // The keyboard belongs to the text, which the preview covers.
        focus.clearFocus()
        preview = !preview
    }

    suspend fun refreshModified() {
        val e = editor ?: return
        shell.mark(path, withContext(Dispatchers.IO) { e.isModified() })
    }

    suspend fun save(overwrite: Boolean): Boolean {
        if (!typed.flush()) return false
        val e = editor ?: return false
        when (model.run { e.save(overwrite) }) {
            SaveOutcome.SAVED -> {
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
        withContext(Dispatchers.IO) { if (undo) e.undo() else e.redo() }?.let(typed::show)
        refreshModified()
    }

    LaunchedEffect(project, path) {
        try {
            val opened = openLocalEditor(project, path)
            val shown = withContext(Dispatchers.IO) { opened.text() }
            editor = opened
            typed.show(shown)
        } catch (e: MobileException.NotText) {
            other = model.run { project.readFile(path) }?.let { "This file is not text (${it.size} bytes)." }
        } catch (e: MobileException) {
            model.error = describe(e)
        }
    }
    LaunchedEffect(typed.text) {
        if (!typed.pending || editor == null) return@LaunchedEffect
        delay(300)
        typed.flush()
    }
    // With unsaved changes the save says that the file changed (behaviour 43).
    FollowStorage(shell) {
        val e = editor
        if (e != null && path !in shell.modified) model.run { e.reload() }?.let(typed::show)
    }
    DisposableEffect(project, path) {
        model.handOver[path] = { typed.flush() }
        onDispose {
            model.handOver.remove(path)
            shell.actions.remove(path)
            val closing = editor
            editor = null  // a handover on its way ends without a call to the closed editor
            closing?.close()
        }
    }

    val code = remember(project, path) { CodeHandle() }
    // The bars, the tab's menu and More act on the open file through these.
    SideEffect {
        val open = editor
        shell.actions[path] =
            FileActions(
                step = if (open == null) null else { undo -> scope.launch { step(undo) } },
                more =
                    if (open == null) emptyList()
                    else listOfNotNull(
                            ((if (preview) "Edit" else "Preview") to turn).takeIf { hasPreview(path) },
                            "Save" to { scope.launch { save(false) }; Unit },
                            "Find and replace" to { preview = false; finding = true },
                            "Local history" to { history = true },
                        ),
                code = code,
            )
    }

    // A search result or a link to a line wants the text.
    LaunchedEffect(file.line) { if (file.line != null) preview = false }

    Column(Modifier.fillMaxSize()) {
        // On a turned phone the menu of the tab has it: a row there costs a line of the text.
        if (editor != null && hasPreview(path) && !shell.short) {
            EditorBar(file) {
                TextButton(turn, Modifier.testTag("preview")) {
                    Icon(R.drawable.preview)
                    Text(if (preview) "Edit" else "Preview", Modifier.padding(start = 6.dp))
                }
            }
        }
        if (editor != null) Box(Modifier.fillMaxSize()) {
            Shown(!preview) {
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
            }
            if (preview) MarkdownPage(shell, project, path, typed.text)
        } else {
            Text(other ?: "", fontFamily = Mono, modifier = Modifier.padding(16.dp))
        }
    }

    if (conflict) {
        AlertDialog(
            onDismissRequest = { conflict = false },
            title = { Text("$path changed on the phone") },
            text = { Text("Another app changed or removed the file since it was opened.") },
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
                                model.run { e.reload() }?.let(typed::show)
                                refreshModified()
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
    val e = editor
    if (finding && e != null) {
        FindReplaceDialog(model, e, onClose = { finding = false }) {
            typed.show(withContext(Dispatchers.IO) { e.text() })
            refreshModified()
        }
    }
    if (history && e != null) {
        LocalHistoryDialog(project, path, onClose = { history = false }) { id ->
            if (typed.flush()) model.run { e.restore(id) }?.let {
                typed.show(it)
                shell.mark(path, true)
            }
        }
    }
}

/** Find in the editor's text and replace every match as one undo step, unsaved (v7 b. 50). */
@Composable
private fun FindReplaceDialog(
    model: AppModel,
    editor: LocalEditor,
    onClose: () -> Unit,
    replaced: suspend () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var query by remember { mutableStateOf("") }
    var replacement by remember { mutableStateOf("") }
    var matchCase by remember { mutableStateOf(false) }
    var matches by remember { mutableStateOf<List<SearchMatch>>(emptyList()) }
    LaunchedEffect(query, matchCase) {
        val (q, c) = query to matchCase
        matches = withContext(Dispatchers.IO) { editor.find(q, c) }
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Find and replace") },
        text = {
            Column {
                OutlinedTextField(query, { query = it }, label = { Text("Find") }, singleLine = true)
                OutlinedTextField(replacement, { replacement = it }, label = { Text("Replace with") }, singleLine = true)
                CheckRow("Match case", matchCase, { matchCase = it })
                Text("${matches.size} matches", style = MaterialTheme.typography.titleSmall)
                LazyColumn(Modifier.heightIn(max = 200.dp)) {
                    items(matches.take(100)) { m ->
                        Text("${m.line}:${m.column}  ${m.text}", fontFamily = Mono, maxLines = 1)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                enabled = matches.isNotEmpty(),
                onClick = {
                    val (q, w, c) = Triple(query, replacement, matchCase)
                    scope.launch {
                        if (model.run { editor.replaceAll(q, w, c) } != null) replaced()
                        onClose()
                    }
                },
            ) { Text("Replace all") }
        },
        dismissButton = { TextButton(onClick = onClose) { Text("Done") } },
    )
}

/** The kept versions of a file, newest first; one is shown in the editor to be saved (b. 44). */
@Composable
private fun LocalHistoryDialog(
    project: LocalProject,
    path: String,
    onClose: () -> Unit,
    restore: suspend (ULong) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var versions by remember { mutableStateOf<List<HistoryEntry>>(emptyList()) }
    LaunchedEffect(project, path) { versions = withContext(Dispatchers.IO) { project.localHistory(path) } }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Local history") },
        text = {
            if (versions.isEmpty()) {
                Text("No kept versions of $path yet")
            } else {
                LazyColumn(Modifier.heightIn(max = 360.dp)) {
                    items(versions, key = { it.id.toString() }) { v ->
                        Column(
                            Modifier.fillMaxWidth()
                                .clickable { scope.launch { restore(v.id); onClose() } }
                                .padding(vertical = 8.dp)
                        ) {
                            Text(DateFormat.getDateTimeInstance().format(Date(v.timeMs.toLong())))
                            Text("${reason(v.reason)}, ${v.size} bytes", style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Done") } },
    )
}

private fun reason(r: HistoryReason) =
    when (r) {
        HistoryReason.SAVE -> "Before a save"
        HistoryReason.DELETE -> "Before a delete"
        HistoryReason.REPLACE -> "Before a replace"
    }
