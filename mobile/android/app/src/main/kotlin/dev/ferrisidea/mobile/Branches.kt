package dev.ferrisidea.mobile

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.GitBranches
import uniffi.ferris_idea_mobile.GitOutcome
import uniffi.ferris_idea_mobile.RemoteProject

/** Branches, fetch, pull and push (SPEC-0326 v5 behaviours 32, 33 and 39). */
@Composable
internal fun BranchesPanel(model: AppModel, project: RemoteProject, changed: suspend () -> Unit) {
    val scope = rememberCoroutineScope()
    var branches by remember(project) { mutableStateOf<GitBranches?>(null) }
    var rights by remember(project) { mutableStateOf<List<String>>(emptyList()) }
    var newBranch by remember(project) { mutableStateOf("") }
    var deleting by remember(project) { mutableStateOf<String?>(null) }
    var result by remember(project) { mutableStateOf<String?>(null) }
    suspend fun load() {
        branches = model.run { project.gitBranches() }
        changed()
    }
    suspend fun report(work: () -> GitOutcome) {
        model.run(work)?.let { o ->
            var text = (if (o.ok) "" else "Not done. ") + o.output.ifEmpty { "Done." }
            if (o.conflicts.isNotEmpty()) text += "\nConflicts: ${o.conflicts.joinToString(", ")}"
            result = text
        }
        load()
    }
    LaunchedEffect(project) {
        rights = withContext(Dispatchers.IO) { project.rights() }
        branches = model.run { project.gitBranches() }
    }
    val write = "vcs-write" in rights
    Text("Branches", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(16.dp))
    branches?.branches?.forEach { b ->
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
            Text(
                (if (b.current) "✓ " else "  ") + b.name,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier.weight(1f),
            )
            if (write && !b.current) {
                TextButton(onClick = { scope.launch { model.run { project.checkout(b.name) }; load() } }) {
                    Text("Switch")
                }
            }
            if (write && !b.current && !b.remote) {
                TextButton(onClick = { deleting = b.name }) { Text("Delete") }
            }
        }
    }
    if (write) {
        Row(Modifier.padding(horizontal = 16.dp)) {
            OutlinedTextField(
                value = newBranch,
                onValueChange = { newBranch = it },
                singleLine = true,
                label = { Text("New branch") },
                keyboardOptions =
                    KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false),
                modifier = Modifier.weight(1f),
            )
            TextButton(
                enabled = newBranch.isNotBlank(),
                onClick = {
                    val name = newBranch
                    scope.launch {
                        model.run { project.createBranch(name) }
                        newBranch = ""
                        load()
                    }
                },
            ) { Text("Create") }
        }
    }
    Row(Modifier.padding(horizontal = 8.dp)) {
        TextButton(enabled = write, onClick = { scope.launch { report { project.fetch() } } }) { Text("Fetch") }
        TextButton(enabled = write, onClick = { scope.launch { report { project.pull(false) } } }) { Text("Pull") }
        TextButton(enabled = "push" in rights, onClick = { scope.launch { report { project.push() } } }) {
            Text("Push")
        }
    }
    result?.let { Text(it, fontFamily = FontFamily.Monospace, modifier = Modifier.padding(16.dp)) }
    deleting?.let { name ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text("Delete branch $name?") },
            confirmButton = {
                TextButton(onClick = {
                    deleting = null
                    scope.launch { report { project.deleteBranch(name) } }
                }) { Text("Delete") }
            },
            dismissButton = { TextButton(onClick = { deleting = null }) { Text("Cancel") } },
        )
    }
}
