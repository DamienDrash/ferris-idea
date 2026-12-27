package dev.ferrisidea.mobile

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.AgentEntry
import uniffi.ferris_idea_mobile.AgentFileChange
import uniffi.ferris_idea_mobile.AgentRequest
import uniffi.ferris_idea_mobile.AgentState

/** Below this height a request has the window for itself (landscape, half height). */
private val ROOMY = 440.dp

/** The agent's name and state, back, Changes and Stop. */
@Composable
internal fun AgentTitle(orders: CoroutineScope, board: AgentBoard, agent: OpenAgent) {
    var stopping by remember(agent) { mutableStateOf(false) }
    val changes = board.page == AgentPage.CHANGES
    // Between the buttons a large text would be cut to a few letters.
    val large = LocalDensity.current.fontScale > 1.3f
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton(R.drawable.chevron_right, "Back", Modifier.scale(-1f, 1f)) { board.back() }
        Column(Modifier.weight(1f)) {
            Text(
                if (changes) "Changes of ${agent.name}" else agent.name,
                Modifier.semantics { heading() },
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (!large) StateLine(agent)
        }
        if (!changes) {
            TextButton(onClick = { board.showChanges() }, Modifier.testTag("agent-changes")) { Text("Changes") }
            val runs = agent.state != AgentState.ENDED && agent.state != AgentState.FAILED
            IconButton(
                R.drawable.stop,
                "Stop the agent",
                Modifier.testTag("agent-stop"),
                enabled = runs && board.overview?.mayOrder == true && board.free(agent.id),
            ) { stopping = true }
        }
        LocalShell.current?.let { WindowButtons(it) }
    }
    if (large) Box(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 4.dp)) { StateLine(agent) }
    HorizontalDivider()
    if (stopping) {
        AlertDialog(
            onDismissRequest = { stopping = false },
            title = { Text("Stop ${agent.name}?") },
            text = { Text("It ends what it is doing. Its changes so far stay.") },
            confirmButton = {
                TextButton(onClick = { stopping = false; orders.launch { board.stop(agent) } }) {
                    Text("Stop", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = { stopping = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun StateLine(agent: OpenAgent) {
    val state = agent.state ?: return
    Row(Modifier, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        Icon(state.icon, size = 13.dp)
        Text(state.words, color = state.colour, style = MaterialTheme.typography.bodySmall)
    }
}

/** The request that waits on top, the transcript, and the field for a task or a reply. */
@Composable
internal fun AgentPageView(orders: CoroutineScope, board: AgentBoard, agent: OpenAgent) =
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val roomy = maxHeight >= ROOMY
        val most = maxHeight * 0.6f
        val card = agent.card
        Column(Modifier.fillMaxSize()) {
            agent.gate?.let { gate ->
                Banner(gate.text, if (gate.waits) R.drawable.agent_waits else R.drawable.problem_info) {
                    if (gate.waits) {
                        TextButton(onClick = { agent.look() }, Modifier.testTag("request-look")) { Text("Look at it") }
                    } else {
                        IconButton(R.drawable.close, "Dismiss") { agent.dismissGate() }
                    }
                }
            }
            if (card != null) {
                key(card.request, card.seen) {
                    RequestCard(orders, board, agent, card, if (roomy) Modifier.heightIn(max = most) else Modifier.weight(1f))
                }
            }
            if (card == null || roomy) {
                Transcript(agent, Modifier.weight(1f))
                ReplyField(orders, board, agent)
            }
        }
    }

/** A request, whole: it can be approved after its end was on screen, and only as shown here. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RequestCard(orders: CoroutineScope, board: AgentBoard, agent: OpenAgent, request: AgentRequest, modifier: Modifier) {
    val list = rememberLazyListState()
    var read by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        snapshotFlow { list.layoutInfo.totalItemsCount > 0 && !list.canScrollForward }.first { it }
        read = true
    }
    val mayApprove = board.overview?.mayApprove == true
    val free = board.free(agent.id)
    val shape = RoundedCornerShape(Tokens.radiusPopup)
    Column(
        modifier.fillMaxWidth()
            .padding(8.dp)
            .background(Theme.colours.island, shape)
            .border(1.dp, Theme.colours.border, shape)
            .testTag("request")
    ) {
        LazyColumn(Modifier.weight(1f, fill = false).fillMaxWidth().padding(horizontal = 12.dp), list) {
            item {
                Text(
                    request.title,
                    Modifier.padding(top = 10.dp).semantics { heading() },
                    fontWeight = FontWeight.Bold,
                )
            }
            item { Muted(request.kind + if (agent.waiting.size > 1) " · ${agent.waiting.size} requests wait" else "") }
            request.command?.let { labelled("Command", it) }
            request.folder?.let { labelled("Folder", it) }
            for (edit in request.edits) {
                labelled("File", edit.path)
                val old = edit.oldText
                if (old == null) item { Muted("A new file") } else labelled("Old", old)
                labelled("New", edit.newText)
            }
        }
        Column(Modifier.padding(horizontal = 12.dp)) {
            when {
                !mayApprove -> Muted("This device may not approve: it needs the rights edit and run.")
                !request.complete ->
                    Muted("Not shown in full here. Approve it in the Ferris IDEA window, or refuse it.")
                !read -> Muted("Scroll to its end to approve it.")
            }
            FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp, Alignment.End)) {
                OutlinedButton(
                    onClick = { orders.launch { board.answer(agent, request, false) } },
                    Modifier.heightIn(min = 48.dp).testTag("request-refuse"),
                    enabled = free,
                ) { Text("Refuse", color = if (free) Theme.colours.error else Theme.colours.textMuted) }
                Button(
                    onClick = { orders.launch { board.answer(agent, request, true) } },
                    Modifier.heightIn(min = 48.dp).testTag("request-approve"),
                    enabled = free && mayApprove && request.complete && read,
                ) { Text("Approve") }
            }
        }
    }
}

/** A part of a request in the code font: all of it, wrapped, so nothing hides at a line's end. */
private fun LazyListScope.labelled(label: String, text: String) {
    item { Column(Modifier.padding(top = 8.dp)) { Muted(label) } }
    items(text.split('\n').chunked(40)) { Code(it.joinToString("\n")) }
}

@Composable
private fun Code(text: String) =
    Text(
        text,
        Modifier.fillMaxWidth().background(Theme.colours.editorBackground).padding(horizontal = 8.dp),
        color = Theme.colours.editorText,
        fontFamily = Mono,
        style = MaterialTheme.typography.bodySmall,
    )

private fun who(entry: AgentEntry, agent: String) =
    when (entry.kind) {
        "prompt" -> "You"
        "message" -> agent
        "thought" -> "Thinks"
        "tool_call" -> "Tool"
        "permission" -> "Asks"
        "answer" -> "Answer"
        "refused" -> "Refused"
        else -> entry.kind.replace('_', ' ')
    }

@Composable
private fun Transcript(agent: OpenAgent, modifier: Modifier) {
    val list = rememberLazyListState()
    // New text is followed only from the end, so that reading further up is not disturbed.
    var follow by remember(agent) { mutableStateOf(true) }
    LaunchedEffect(agent) {
        snapshotFlow { list.isScrollInProgress to list.canScrollForward }.collect { (moving, more) ->
            if (moving) follow = !more else if (!more) follow = true
        }
    }
    val entries = agent.entries
    LaunchedEffect(agent, entries.size, entries.lastOrNull()) {
        if (follow && entries.isNotEmpty()) list.scrollToItem(entries.size - 1, Int.MAX_VALUE / 2)
    }
    Box(modifier) {
        SelectionContainer {
            LazyColumn(Modifier.fillMaxSize().testTag("transcript"), list) {
                items(entries, key = { it.seq.toLong() }) { e ->
                    val prompt = e.kind == "prompt"
                    Column(
                        Modifier.fillMaxWidth()
                            .then(if (prompt) Modifier.background(Theme.colours.selectionInactive) else Modifier)
                            .padding(horizontal = 16.dp, vertical = 8.dp)
                    ) {
                        Muted(who(e, agent.name))
                        when (e.kind) {
                            "tool_call" -> Text(e.text, fontFamily = Mono, style = MaterialTheme.typography.bodySmall)
                            // What is said stands out from what the host notes about it.
                            "prompt", "message", "answer", "refused" -> Text(e.text)
                            else -> Muted(e.text)
                        }
                    }
                }
                if (entries.isEmpty()) item { Hint(agent.detail.ifEmpty { "Nothing yet." }) }
            }
        }
    }
}

@Composable
private fun ReplyField(orders: CoroutineScope, board: AgentBoard, agent: OpenAgent) {
    val may = board.overview?.mayOrder == true
    val ended = agent.state == AgentState.ENDED || agent.state == AgentState.FAILED
    HorizontalDivider()
    if (!may) return Hint(NO_ORDERS)
    Row(
        Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, bottom = 8.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.Bottom,
    ) {
        OutlinedTextField(
            agent.draft,
            { agent.draft = it },
            Modifier.weight(1f).tabMoves().testTag("agent-text"),
            enabled = !ended,
            label = { Text(if (ended) "The agent has ended" else "Task or reply") },
            maxLines = 4,
        )
        Button(
            onClick = { orders.launch { board.send(agent) } },
            Modifier.heightIn(min = 48.dp).padding(bottom = 4.dp).testTag("agent-send"),
            enabled = !ended && agent.draft.isNotBlank() && board.free(agent.id),
        ) { Text("Send") }
    }
}

/** What a turn changed: the files, and a tapped file's own diff under its name (behaviour 74). */
@Composable
internal fun ChangesPage(orders: CoroutineScope, board: AgentBoard, agent: OpenAgent) {
    var shown by remember(agent) { mutableStateOf(emptySet<String>()) }
    var picking by remember { mutableStateOf(false) }
    LaunchedEffect(agent) { board.readChanges(null) }
    val changes = agent.changes ?: return
    LazyColumn(Modifier.fillMaxSize().testTag("changes")) {
        item {
            Row(
                Modifier.fillMaxWidth()
                    .clickable(onClickLabel = "Choose a turn") { picking = true }
                    .heightIn(min = 48.dp)
                    .padding(horizontal = 16.dp),
                Arrangement.spacedBy(4.dp),
                Alignment.CenterVertically,
            ) {
                Text("Turn ${changes.turn}")
                Icon(R.drawable.chevron_down, size = 14.dp)
                DropdownMenu(picking, { picking = false }) {
                    for (turn in changes.turns.sortedDescending()) {
                        DropdownMenuItem(
                            { Text(if (turn == changes.turn) "✓ Turn $turn" else "Turn $turn") },
                            { picking = false; orders.launch { board.readChanges(turn) } },
                        )
                    }
                }
            }
            HorizontalDivider()
        }
        if (changes.files.isEmpty()) item { Hint("This turn changed no files.") }
        if (changes.truncated) item { Hint("Not every changed file is listed.") }
        for (file in changes.files) {
            val open = file.path in shown
            item(key = file.path) {
                FileRow(file, open) { shown = if (open) shown - file.path else shown + file.path }
            }
            if (open) {
                val diff = file.diff
                if (diff == null) item { Hint("No text diff for this file") } else {
                    val lines = diff.trimEnd('\n').split('\n')
                    val head = lines.indexOfFirst { it.startsWith("@@") }
                    itemsIndexed(lines) { at, line -> DiffLine(line, at < head) }
                }
            }
            item { HorizontalDivider() }
        }
    }
}

@Composable
private fun FileRow(file: AgentFileChange, open: Boolean, toggle: () -> Unit) {
    val label = "${file.path}, ${file.kind}, ${file.added} lines added, ${file.removed} removed"
    Row(
        Modifier.fillMaxWidth()
            .clickable(onClickLabel = if (open) "Hide the diff" else "Show the diff", onClick = toggle)
            .clearAndSetSemantics {
                contentDescription = label
                role = Role.Button
                onClick(if (open) "Hide the diff" else "Show the diff") { toggle(); true }
                stateDescription = if (open) "Diff shown" else "Diff hidden"
            }
            .heightIn(min = 48.dp)
            .padding(horizontal = 16.dp, vertical = 6.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Icon(if (open) R.drawable.chevron_down else R.drawable.chevron_right, size = 14.dp)
        Icon(fileIcon(file.path))
        Column(Modifier.weight(1f)) {
            Text(file.path, fontFamily = Mono, style = MaterialTheme.typography.bodyMedium)
            Muted(file.kind)
        }
        Text("+${file.added}", color = Theme.colours.success, style = MaterialTheme.typography.bodySmall)
        Text("-${file.removed}", color = Theme.colours.error, style = MaterialTheme.typography.bodySmall)
    }
}

/** A line of a diff; its first character says what the colour says. */
@Composable
private fun DiffLine(line: String, head: Boolean) =
    Text(
        // A line of a packed file would stall the screen; nothing is approved from here.
        if (line.length > LINE_MAX) line.take(LINE_MAX) + " … (cut)" else line,
        Modifier.fillMaxWidth().background(Theme.colours.editorBackground).padding(horizontal = 16.dp),
        color =
            when {
                head || line.startsWith("@@") -> Theme.colours.textMuted
                line.startsWith("+") -> Theme.colours.success
                line.startsWith("-") -> Theme.colours.error
                else -> Theme.colours.editorText
            },
        fontFamily = Mono,
        style = MaterialTheme.typography.bodySmall,
    )

private const val LINE_MAX = 4000
