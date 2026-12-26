package dev.ferrisidea.mobile

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.DbColumn
import uniffi.ferris_idea_mobile.DbTable
import uniffi.ferris_idea_mobile.LocalDatabase
import uniffi.ferris_idea_mobile.LocalProject
import uniffi.ferris_idea_mobile.SqlResult

/**
 * A database file of a local project: its tables and a SQL console, read-only until changes are
 * allowed (SPEC-0326 v11 behaviour 69).
 */
@Composable
internal fun LocalDatabaseScreen(model: AppModel, project: LocalProject, path: String) {
    val scope = rememberCoroutineScope()
    var writable by remember(project, path) { mutableStateOf(false) }
    var database by remember(project, path) { mutableStateOf<LocalDatabase?>(null) }
    var tables by remember(project, path) { mutableStateOf<List<DbTable>>(emptyList()) }
    var open by remember(project, path) { mutableStateOf<String?>(null) }
    var sql by remember(project, path) { mutableStateOf("") }
    var result by remember(project, path) { mutableStateOf<SqlResult?>(null) }
    var running by remember { mutableStateOf(false) }

    suspend fun loadTables() {
        database?.let { db -> model.run { db.tables() }?.let { tables = it } }
    }
    LaunchedEffect(project, path, writable) {
        val before = database
        database = model.run { project.openDatabase(path, writable) }
        before?.close()
        loadTables()
    }
    DisposableEffect(project, path) { onDispose { database?.close() } }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        EditorBar(OpenFile(path))
        // One control: TalkBack says the switch with its text (hand test 226), and all of it takes the tap.
        Row(
            Modifier.fillMaxWidth()
                .toggleable(writable, role = Role.Switch, onValueChange = { writable = it })
                .padding(horizontal = 16.dp)
                .testTag("db-writable"),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("Allow changes")
                Text(
                    if (writable) "Statements change the file as they run." else "Read-only: nothing changes the file.",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Switch(writable, null)
        }
        Text("Tables", Modifier.padding(16.dp, 16.dp, 16.dp, 4.dp), style = MaterialTheme.typography.titleSmall)
        if (tables.isEmpty()) Text("No tables", Modifier.padding(horizontal = 16.dp))
        for (table in tables) {
            TextButton(onClick = { open = if (open == table.name) null else table.name }) {
                Text(if (table.view) "${table.name} (view)" else table.name)
            }
            if (open == table.name) {
                Column(Modifier.padding(start = 32.dp, end = 16.dp)) {
                    for (c in table.columns) {
                        Row {
                            Text(c.name, Modifier.weight(1f))
                            Text(describe(c), style = MaterialTheme.typography.bodySmall)
                        }
                    }
                    TextButton(onClick = { sql = "SELECT * FROM \"${table.name}\" LIMIT 100" }) {
                        Text("Select the first rows")
                    }
                }
            }
        }
        Text("Console", Modifier.padding(16.dp, 16.dp, 16.dp, 4.dp), style = MaterialTheme.typography.titleSmall)
        OutlinedTextField(
            sql,
            { sql = it },
            label = { Text("SQL") },
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = Mono),
            keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
            modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp).padding(horizontal = 16.dp).tabMoves().testTag("db-sql"),
        )
        Row(Modifier.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (running) {
                OutlinedButton(onClick = { database?.cancel() }) { Text("Cancel") }
            } else {
                Button(
                    enabled = sql.isNotEmpty() && database != null,
                    onClick = {
                        val db = database ?: return@Button
                        val text = sql
                        running = true
                        scope.launch {
                            result = model.run { db.run(text) }
                            running = false
                            loadTables()
                        }
                    },
                    modifier = Modifier.testTag("db-run"),
                ) {
                    Text("Run")
                }
            }
        }
        result?.let { ResultTable(it) }
    }
}

private fun describe(c: DbColumn): String =
    buildList {
        add(c.declaredType.ifEmpty { "any" })
        if (c.primaryKey > 0u) add("primary key")
        if (c.notNull) add("not null")
    }.joinToString(", ")

@Composable
private fun ResultTable(result: SqlResult) {
    Column(Modifier.padding(horizontal = 16.dp)) {
        if (result.columns.isNotEmpty()) {
            Column(Modifier.horizontalScroll(rememberScrollState())) {
                val mono = MaterialTheme.typography.bodySmall.copy(fontFamily = Mono)
                Row {
                    for (c in result.columns) Text(c, Modifier.width(140.dp), style = mono, fontWeight = FontWeight.Bold)
                }
                for (row in result.rows) {
                    Row {
                        for (v in row) {
                            Text(
                                v ?: "NULL",
                                Modifier.width(140.dp).padding(vertical = 2.dp),
                                style = mono,
                                maxLines = 3,
                                color = if (v == null) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                            )
                        }
                    }
                }
            }
        }
        val parts = buildList {
            add("${result.statements} statement${if (result.statements == 1u) "" else "s"}")
            if (result.columns.isNotEmpty()) {
                add("${result.rows.size} row${if (result.rows.size == 1) "" else "s"}" + if (result.truncated) ", more not shown" else "")
            }
            if (result.changes > 0uL) add("${result.changes} changed")
        }
        Text(parts.joinToString(" · "), Modifier.padding(vertical = 8.dp), style = MaterialTheme.typography.bodySmall)
    }
}
