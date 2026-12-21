package dev.ferrisidea.mobile

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.HostNotice
import uniffi.ferris_idea_mobile.ProblemSeverity
import uniffi.ferris_idea_mobile.Problems
import uniffi.ferris_idea_mobile.RemoteEditor
import uniffi.ferris_idea_mobile.RemoteProject

/** The host's notices, newest first, read again every few seconds while shown (SPEC-0326 v10 b. 64). */
@Composable
internal fun NoticesDialog(project: RemoteProject, onClose: () -> Unit) {
    var notices by remember { mutableStateOf<List<HostNotice>>(emptyList()) }
    LaunchedEffect(project) {
        while (true) {
            val since = notices.lastOrNull()?.seq ?: 0uL
            runCatching { withContext(Dispatchers.IO) { project.notices(since) } }
                .onSuccess { newer -> notices = (notices + newer).takeLast(200) }
            delay(5000)
        }
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Notices") },
        text = {
            if (notices.isEmpty()) {
                Text("No notices from the host")
            } else {
                LazyColumn(Modifier.heightIn(max = 420.dp)) {
                    items(notices.reversed(), key = { it.seq.toString() }) { n ->
                        Column(Modifier.padding(vertical = 6.dp)) {
                            Text(n.title)
                            n.detail?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
                            Text(
                                "${n.kind} · ${DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(n.timeMs.toLong()))}",
                                style = MaterialTheme.typography.labelSmall,
                            )
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Done") } },
    )
}

/** The problems of the open file as the host sees it (v10 behaviour 64). */
@Composable
internal fun ProblemsDialog(model: AppModel, editor: RemoteEditor, onClose: () -> Unit) {
    var problems by remember { mutableStateOf<Problems?>(null) }
    LaunchedEffect(editor) { problems = model.run { editor.problems() } }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Problems") },
        text = {
            val p = problems
            Column {
                model.error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                if (p != null && p.items.isEmpty()) Text("No problems")
                if (p != null) {
                    LazyColumn(Modifier.heightIn(max = 380.dp)) {
                        items(p.items) { item ->
                            Column(Modifier.padding(vertical = 6.dp)) {
                                Text(
                                    when (item.severity) {
                                        ProblemSeverity.ERROR -> "Error"
                                        ProblemSeverity.WARNING -> "Warning"
                                        ProblemSeverity.WEAK -> "Hint"
                                    },
                                    color =
                                        when (item.severity) {
                                            ProblemSeverity.ERROR -> MaterialTheme.colorScheme.error
                                            ProblemSeverity.WARNING -> Color(0xFFB26A00)
                                            ProblemSeverity.WEAK -> MaterialTheme.colorScheme.onSurfaceVariant
                                        },
                                    style = MaterialTheme.typography.labelSmall,
                                )
                                Text(item.message)
                                Text(
                                    "Line ${item.line}, column ${item.column} · ${item.source}",
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                        }
                    }
                    p.server?.let {
                        Text("No language server: $it", style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Done") } },
    )
}
