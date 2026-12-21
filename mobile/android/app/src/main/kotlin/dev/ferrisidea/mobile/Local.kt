package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.EntryKind
import uniffi.ferris_idea_mobile.FoundFiles
import uniffi.ferris_idea_mobile.LocalProject
import uniffi.ferris_idea_mobile.isDatabaseName
import uniffi.ferris_idea_mobile.RemoteEntry
import uniffi.ferris_idea_mobile.SearchResult

/** "On this phone" on the start screen: the local projects and a new one (SPEC-0326 v9 b. 59). */
@Composable
internal fun LocalProjectsSection(model: AppModel) {
    val scope = rememberCoroutineScope()
    var name by rememberSaveable { mutableStateOf("") }
    // Read again each time the start screen shows: another app or a backup restore may have
    // changed the folder.
    LaunchedEffect(Unit) { model.refreshLocal() }
    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("On this phone", style = MaterialTheme.typography.titleMedium)
        for (project in model.phoneProjects) {
            Text(
                project,
                Modifier.fillMaxWidth()
                    .clickable(enabled = !model.busy) { scope.launch { model.openLocal(project) } }
                    .padding(vertical = 10.dp)
                    .testTag("local-$project"),
            )
            HorizontalDivider()
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(
                name,
                { name = it },
                label = { Text("New project") },
                singleLine = true,
                enabled = !model.busy,
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
                modifier = Modifier.weight(1f).testTag("new-local-project"),
            )
            TextButton(
                onClick = { scope.launch { if (model.createLocal(name)) name = "" } },
                enabled = name.isNotEmpty() && !model.busy,
            ) {
                Text("Create")
            }
        }
    }
}

/** A project on the phone: Files, Search and Run (v9 behaviour 60). */
@Composable
internal fun LocalProjectScreen(model: AppModel, s: Screen.Local) {
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f)) {
            when {
                s.file != null && isDatabaseName(s.file) -> LocalDatabaseScreen(model, s.project, s.file)
                s.file != null -> LocalEditorScreen(model, s.project, s.file, s.line)
                s.tab == LocalTab.FILES -> LocalFolderScreen(model, s)
                s.tab == LocalTab.SEARCH -> LocalSearchScreen(model, s)
                else -> LocalRunScreen(model)
            }
        }
        if (s.file == null) {
            NavigationBar {
                for (tab in LocalTab.entries) {
                    NavigationBarItem(
                        selected = s.tab == tab,
                        onClick = { model.screen = s.copy(tab = tab, folders = listOf("")) },
                        icon = {},
                        label = { Text(tab.label) },
                        modifier = Modifier.testTag("local-tab-${tab.name.lowercase()}"),
                    )
                }
            }
        }
    }
}

private sealed interface Ask {
    data object NewFile : Ask

    data object NewFolder : Ask

    data object NewDatabase : Ask

    data class Rename(val entry: RemoteEntry) : Ask

    data class Copy(val entry: RemoteEntry) : Ask
}

/** A folder: new, rename, copy and delete; at the top, finding a file by name (v9 b. 60). */
@Composable
private fun LocalFolderScreen(model: AppModel, s: Screen.Local) {
    val scope = rememberCoroutineScope()
    val path = s.folders.last()
    var entries by remember(s.project, path) { mutableStateOf<List<RemoteEntry>>(emptyList()) }
    var reloads by remember { mutableIntStateOf(0) }
    var query by remember(s.project) { mutableStateOf("") }
    var found by remember(s.project) { mutableStateOf<FoundFiles?>(null) }
    var ask by remember { mutableStateOf<Ask?>(null) }
    var answer by remember { mutableStateOf("") }
    var deleting by remember { mutableStateOf<RemoteEntry?>(null) }
    var menu by remember { mutableStateOf<String?>(null) }
    var adding by remember { mutableStateOf(false) }

    LaunchedEffect(s.project, path, reloads) {
        model.run { s.project.list(path) }?.let { entries = it }
    }
    LaunchedEffect(query) {
        found = if (query.isEmpty()) null else withContext(Dispatchers.IO) { s.project.findFiles(query) }
    }
    fun child(name: String) = if (path.isEmpty()) name else "$path/$name"
    fun start(what: Ask) {
        answer =
            when (what) {
                is Ask.Rename -> what.entry.name
                is Ask.Copy -> "Copy of ${what.entry.name}"
                else -> ""
            }
        ask = what
    }

    Column(Modifier.fillMaxSize()) {
        Title(if (path.isEmpty()) s.name else path) {
            Row {
                Box {
                    TextButton(onClick = { adding = true }, Modifier.testTag("local-new")) { Text("New") }
                    DropdownMenu(expanded = adding, onDismissRequest = { adding = false }) {
                        DropdownMenuItem(text = { Text("New file") }, onClick = { adding = false; start(Ask.NewFile) })
                        DropdownMenuItem(text = { Text("New folder") }, onClick = { adding = false; start(Ask.NewFolder) })
                        DropdownMenuItem(
                            text = { Text("New database") },
                            onClick = { adding = false; start(Ask.NewDatabase) },
                        )
                    }
                }
                if (path.isEmpty()) TextButton(onClick = { model.closeLocal() }) { Text("Close") }
            }
        }
        ErrorText(model)
        if (path.isEmpty()) {
            OutlinedTextField(
                query,
                { query = it },
                label = { Text("Find a file by name") },
                singleLine = true,
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).testTag("find-file"),
            )
        }
        val shown = found
        LazyColumn(Modifier.fillMaxSize().testTag("local-entries")) {
            if (shown != null && query.isNotEmpty()) {
                items(shown.files, key = { it.path }) { file ->
                    Text(
                        file.path,
                        Modifier.fillMaxWidth()
                            .clickable { model.screen = s.copy(file = file.path) }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                    )
                    HorizontalDivider()
                }
                if (shown.truncated) item { Text("Stopped after 20,000 files", Modifier.padding(16.dp)) }
            } else {
                items(entries, key = { it.path }) { entry ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        val open: (() -> Unit)? =
                            when (entry.kind) {
                                EntryKind.DIRECTORY -> { -> model.screen = s.copy(folders = s.folders + entry.path) }
                                EntryKind.FILE -> { -> model.screen = s.copy(file = entry.path) }
                                EntryKind.LINK -> null
                            }
                        Text(
                            when (entry.kind) {
                                EntryKind.DIRECTORY -> entry.name + "/"
                                EntryKind.FILE -> entry.name
                                EntryKind.LINK -> "${entry.name} (link, not followed)"
                            },
                            modifier =
                                Modifier.weight(1f)
                                    .let { m -> if (open != null) m.clickable(enabled = !model.busy, onClick = open) else m }
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                        )
                        Box {
                            TextButton(onClick = { menu = entry.path }) { Text("⋮") }
                            DropdownMenu(expanded = menu == entry.path, onDismissRequest = { menu = null }) {
                                DropdownMenuItem(text = { Text("Rename") }, onClick = { menu = null; start(Ask.Rename(entry)) })
                                if (entry.kind == EntryKind.FILE) {
                                    DropdownMenuItem(text = { Text("Copy") }, onClick = { menu = null; start(Ask.Copy(entry)) })
                                }
                                DropdownMenuItem(text = { Text("Delete") }, onClick = { menu = null; deleting = entry })
                            }
                        }
                    }
                    HorizontalDivider()
                }
            }
        }
    }

    ask?.let { what ->
        AlertDialog(
            onDismissRequest = { ask = null },
            title = {
                Text(
                    when (what) {
                        Ask.NewFile -> "New file"
                        Ask.NewFolder -> "New folder"
                        Ask.NewDatabase -> "New database"
                        is Ask.Rename -> "Rename ${what.entry.name}"
                        is Ask.Copy -> "Copy ${what.entry.name} as"
                    }
                )
            },
            text = {
                OutlinedTextField(
                    answer,
                    { answer = it },
                    label = { Text("Name") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = answer.isNotEmpty(),
                    onClick = {
                        // The dialog's values are taken before it closes (the iOS fix of 2026-12-16).
                        val typed = answer
                        ask = null
                        val target = child(typed)
                        scope.launch {
                            model.run {
                                when (what) {
                                    Ask.NewFile -> s.project.createFile(target)
                                    Ask.NewFolder -> s.project.createFolder(target)
                                    Ask.NewDatabase ->
                                        s.project.createDatabase(if (isDatabaseName(typed)) target else "$target.db")
                                    is Ask.Rename -> s.project.rename(what.entry.path, target)
                                    is Ask.Copy -> s.project.copyFile(what.entry.path, target)
                                }
                            }
                            reloads++
                        }
                    },
                ) {
                    Text("OK")
                }
            },
            dismissButton = { TextButton(onClick = { ask = null }) { Text("Cancel") } },
        )
    }
    deleting?.let { entry ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text("Delete ${entry.name}?") },
            text = { Text("Every file deleted stays in the local history.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        deleting = null
                        scope.launch {
                            model.run {
                                if (entry.kind == EntryKind.DIRECTORY) s.project.deleteFolder(entry.path)
                                else s.project.delete(entry.path)
                            }
                            reloads++
                        }
                    }
                ) {
                    Text("Delete", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = { deleting = null }) { Text("Cancel") } },
        )
    }
}

/** Search in the saved files and replace in the files found (v9 behaviour 60). */
@Composable
private fun LocalSearchScreen(model: AppModel, s: Screen.Local) {
    val scope = rememberCoroutineScope()
    var query by rememberSaveable { mutableStateOf("") }
    var matchCase by rememberSaveable { mutableStateOf(false) }
    var result by remember { mutableStateOf<SearchResult?>(null) }
    var replacement by rememberSaveable { mutableStateOf("") }
    var confirming by remember { mutableStateOf(false) }
    var done by remember { mutableStateOf<String?>(null) }

    suspend fun search() {
        if (query.isEmpty()) return
        val (q, c) = query to matchCase
        result = withContext(Dispatchers.IO) { s.project.search(q, c) }
    }

    Column(Modifier.fillMaxSize()) {
        Title("Search")
        ErrorText(model)
        Column(Modifier.padding(horizontal = 16.dp)) {
            OutlinedTextField(
                query,
                { query = it },
                label = { Text("Text to find") },
                singleLine = true,
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
                modifier = Modifier.fillMaxWidth().testTag("local-query"),
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(matchCase, { matchCase = it })
                Text("Match case", Modifier.weight(1f))
                Button(onClick = { done = null; scope.launch { search() } }, enabled = query.isNotEmpty()) {
                    Text("Find")
                }
            }
            done?.let { Text(it) }
        }
        val r = result
        LazyColumn(Modifier.fillMaxSize()) {
            if (r != null) {
                item {
                    Text(
                        "${r.total} matches" + if (r.truncated) " (search was cut)" else "",
                        style = MaterialTheme.typography.titleSmall,
                        modifier = Modifier.padding(16.dp),
                    )
                }
                for (file in r.files) {
                    items(file.matches) { m ->
                        Column(
                            Modifier.fillMaxWidth()
                                .clickable { model.screen = s.copy(file = file.path, line = m.line) }
                                .padding(horizontal = 16.dp, vertical = 8.dp)
                        ) {
                            Text("${file.path}:${m.line}", style = MaterialTheme.typography.bodySmall)
                            Text(m.text.trim(), fontFamily = FontFamily.Monospace, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
                r.notSearched?.let { item { Text(it, Modifier.padding(16.dp), style = MaterialTheme.typography.bodySmall) } }
                if (r.files.isNotEmpty()) {
                    item {
                        Column(Modifier.padding(16.dp)) {
                            Text("Replace in these ${r.files.size} files", style = MaterialTheme.typography.titleSmall)
                            OutlinedTextField(
                                replacement,
                                { replacement = it },
                                label = { Text("Replace with") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Button(onClick = { confirming = true }) { Text("Replace all") }
                        }
                    }
                }
            }
        }
    }
    if (confirming) {
        val r = result
        AlertDialog(
            onDismissRequest = { confirming = false },
            title = { Text("Replace in ${r?.files?.size ?: 0} files?") },
            text = { Text("Each file's old content stays in the local history.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirming = false
                        val paths = r?.files?.map { it.path } ?: emptyList()
                        val (q, w, c) = Triple(query, replacement, matchCase)
                        scope.launch {
                            val outcome = model.run { s.project.replaceInFiles(paths, q, w, c) } ?: return@launch
                            search()
                            done = "Replaced ${outcome.replacements} in ${outcome.files} files"
                        }
                    }
                ) {
                    Text("Replace")
                }
            },
            dismissButton = { TextButton(onClick = { confirming = false }) { Text("Cancel") } },
        )
    }
}

/**
 * Running code on the phone is a later slice on Android (behaviour 48); until then the way to run
 * is a paired computer (v9 behaviour 60).
 */
@Composable
private fun LocalRunScreen(model: AppModel) {
    Column(Modifier.fillMaxSize()) {
        Title("Run")
        Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("This version of the app runs no code on the phone. Run, test and debug the project on a paired computer.")
            Button(onClick = { model.closeLocal() }) { Text("Choose a paired computer") }
        }
    }
}

/** Opens `project`'s local editor for the self-test and the editor screen alike. */
internal suspend fun openLocalEditor(project: LocalProject, path: String) =
    withContext(Dispatchers.IO) { project.openEditor(path) }
