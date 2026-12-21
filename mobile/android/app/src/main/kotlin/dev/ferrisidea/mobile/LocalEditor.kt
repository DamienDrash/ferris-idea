package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardCapitalization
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
internal fun LocalEditorScreen(model: AppModel, project: LocalProject, path: String, line: UInt?) {
    val scope = rememberCoroutineScope()
    var editor by remember(project, path) { mutableStateOf<LocalEditor?>(null) }
    var text by remember(project, path) { mutableStateOf("") }
    var sent by remember(project, path) { mutableStateOf("") }
    var other by remember(project, path) { mutableStateOf<String?>(null) }
    var modified by remember(project, path) { mutableStateOf(false) }
    var conflict by remember(project, path) { mutableStateOf(false) }
    var leaving by remember(project, path) { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    var finding by remember { mutableStateOf(false) }
    var history by remember { mutableStateOf(false) }

    fun show(now: String) {
        sent = now
        text = now
    }

    suspend fun flush() {
        val e = editor ?: return
        if (text == sent) return
        val typed = text
        sent = typed
        model.run { e.setText(typed) }
    }

    suspend fun refreshModified() {
        val e = editor ?: return
        modified = withContext(Dispatchers.IO) { e.isModified() }
    }

    suspend fun save(overwrite: Boolean): Boolean {
        flush()
        val e = editor ?: return false
        when (model.run { e.save(overwrite) }) {
            SaveOutcome.SAVED -> {
                modified = false
                return true
            }
            SaveOutcome.CONFLICT -> conflict = true
            null -> {}
        }
        return false
    }

    suspend fun step(undo: Boolean) {
        flush()
        val e = editor ?: return
        withContext(Dispatchers.IO) { if (undo) e.undo() else e.redo() }?.let(::show)
        refreshModified()
    }

    LaunchedEffect(project, path) {
        try {
            val opened = openLocalEditor(project, path)
            val shown = withContext(Dispatchers.IO) { opened.text() }
            editor = opened
            show(shown)
        } catch (e: MobileException.NotText) {
            other = model.run { project.readFile(path) }?.let { "This file is not text (${it.size} bytes)." }
        } catch (e: MobileException) {
            model.error = describe(e)
        }
    }
    LaunchedEffect(text) {
        if (text == sent || editor == null) return@LaunchedEffect
        modified = true
        delay(300)
        flush()
    }
    DisposableEffect(project, path) {
        model.leaveEditor = { if (modified) { leaving = true; false } else true }
        onDispose {
            model.leaveEditor = null
            editor?.close()
        }
    }

    Column(Modifier.fillMaxSize()) {
        Title(if (line != null) "$path:$line" else path) {
            if (editor != null) {
                Row {
                    TextButton(onClick = { scope.launch { step(true) } }) { Text("Undo") }
                    TextButton(onClick = { scope.launch { step(false) } }) { Text("Redo") }
                    TextButton(onClick = { scope.launch { save(false) } }, Modifier.testTag("save")) {
                        Text("Save")
                    }
                    TextButton(onClick = { menu = true }) { Text("⋮") }
                    DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                        DropdownMenuItem(text = { Text("Find and replace") }, onClick = { menu = false; finding = true })
                        DropdownMenuItem(text = { Text("Local history") }, onClick = { menu = false; history = true })
                    }
                }
            }
        }
        ErrorText(model)
        if (editor != null) {
            OutlinedTextField(
                text,
                { text = it },
                textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                keyboardOptions =
                    KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false),
                modifier = Modifier.fillMaxSize().padding(8.dp).testTag("editor"),
            )
        } else {
            Text(other ?: "", fontFamily = FontFamily.Monospace, modifier = Modifier.padding(16.dp))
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
                                model.run { e.reload() }?.let(::show)
                                refreshModified()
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
    val e = editor
    if (finding && e != null) {
        FindReplaceDialog(model, e, onClose = { finding = false }) {
            show(withContext(Dispatchers.IO) { e.text() })
            refreshModified()
        }
    }
    if (history && e != null) {
        LocalHistoryDialog(project, path, onClose = { history = false }) { id ->
            flush()
            model.run { e.restore(id) }?.let {
                show(it)
                modified = true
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
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(matchCase, { matchCase = it })
                    Text("Match case")
                }
                Text("${matches.size} matches", style = MaterialTheme.typography.titleSmall)
                LazyColumn(Modifier.heightIn(max = 200.dp)) {
                    items(matches.take(100)) { m ->
                        Text("${m.line}:${m.column}  ${m.text}", fontFamily = FontFamily.Monospace, maxLines = 1)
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
