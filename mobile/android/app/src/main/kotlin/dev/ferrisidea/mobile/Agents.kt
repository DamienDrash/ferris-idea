package dev.ferrisidea.mobile

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.AgentInfo
import uniffi.ferris_idea_mobile.AgentState
import uniffi.ferris_idea_mobile.OrderFate

/** A state in words and as the desktop's icon; never by colour alone. */
internal val AgentState.words: String
    get() =
        when (this) {
            AgentState.WAITS_FOR_YOU -> "Waits for you"
            AgentState.DONE_UNSEEN -> "Done, not looked at yet"
            AgentState.FAILED -> "Failed"
            AgentState.WORKING -> "Working"
            AgentState.READY -> "Ready"
            AgentState.ENDED -> "Ended"
        }

@get:DrawableRes
internal val AgentState.icon: Int
    get() =
        when (this) {
            AgentState.WAITS_FOR_YOU -> R.drawable.agent_waits
            AgentState.DONE_UNSEEN -> R.drawable.agent_done
            AgentState.FAILED -> R.drawable.agent_failed
            AgentState.WORKING -> R.drawable.agent_working
            AgentState.READY -> R.drawable.agent_ready
            AgentState.ENDED -> R.drawable.agent_ended
        }

internal val AgentState.colour: Color
    @Composable
    get() =
        when (this) {
            AgentState.WAITS_FOR_YOU -> Theme.colours.warning
            AgentState.DONE_UNSEEN -> Theme.colours.success
            AgentState.FAILED -> Theme.colours.error
            else -> Theme.colours.textMuted
        }

internal val OrderNote.words: String
    get() =
        when (val f = fate) {
            null -> "Not known whether this arrived: $what"
            is OrderFate.Done -> "It arrived."
            is OrderFate.Refused -> f.reason
            is OrderFate.Running -> "Still running."
            is OrderFate.NeverArrived -> "It did not arrive and will not run. Send it again?"
            is OrderFate.Unknown -> "The host was started again. Look at the agent."
        }

/**
 * The Agents tool window (SPEC-0326 behaviours 70 to 75). Everything an agent wrote is shown as
 * plain text: no Markdown, no links.
 */
@Composable
internal fun AgentsScreen(model: AppModel, shell: Shell, board: AgentBoard) {
    val shown = shell.tool == Tool.AGENTS
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(shown, board.page, board.opened) {
        if (shown) lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { board.watch() }
    }
    // An order goes on when its page is left; the model outlives it.
    val orders = model.viewModelScope
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val most = minOf(160.dp, maxHeight * 0.3f)
        Column(Modifier.fillMaxSize()) {
            when (board.page) {
                AgentPage.LIST ->
                    Title("Agents") {
                        val may = board.overview?.let { it.mayOrder && it.kinds.isNotEmpty() } == true
                        IconButton(R.drawable.add, "New task", Modifier.testTag("agent-new"), may) { board.newTask() }
                    }
                AgentPage.NEW -> Title("New task")
                AgentPage.AGENT, AgentPage.CHANGES -> board.opened?.let { AgentTitle(orders, board, it) }
            }
            AgentProblems(model, orders, board, Modifier.heightIn(max = most))
            when (board.page) {
                AgentPage.LIST -> AgentList(board)
                AgentPage.NEW -> NewTask(orders, board)
                AgentPage.AGENT -> board.opened?.let { AgentPageView(orders, board, it) }
                AgentPage.CHANGES -> board.opened?.let { ChangesPage(orders, board, it) }
            }
        }
    }
}

/** What went wrong, and every order whose outcome was unclear with what the host said since. */
@Composable
private fun AgentProblems(model: AppModel, orders: CoroutineScope, board: AgentBoard, modifier: Modifier) {
    // A host may explain itself at length; the page below keeps its room.
    Column(modifier.verticalScroll(rememberScrollState())) {
        @Composable
        fun Reconnect() =
            TextButton(onClick = { orders.launch { model.reconnect(); board.look() } }) { Text("Reconnect") }
        // What the last order says about the connection says it for the window too.
        val said = board.offline && board.refusal == NOT_SENT
        board.problem?.takeIf { !said }?.let { text ->
            Banner(text, R.drawable.problem_error) { if (board.offline) Reconnect() }
        }
        board.refusal?.let { text ->
            Banner(text, R.drawable.problem_error) {
                if (said) Reconnect() else IconButton(R.drawable.close, "Dismiss") { board.refusal = null }
            }
        }
        for (note in board.notes) {
            Banner(note.words, if (note.open) R.drawable.problem_warning else R.drawable.problem_info) {
                if (note.open) TextButton(onClick = { orders.launch { board.check(note) } }) { Text("Check") }
                else IconButton(R.drawable.close, "Dismiss") { board.dismiss(note) }
            }
        }
    }
}

/** One sentence across the window with what can be done about it; TalkBack reads it when it comes. */
@Composable
internal fun Banner(text: String, @DrawableRes icon: Int, action: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 16.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Icon(icon, size = 16.dp)
        Text(
            text,
            Modifier.weight(1f).padding(vertical = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium,
        )
        action()
    }
    HorizontalDivider()
}

@Composable
private fun AgentList(board: AgentBoard) {
    val overview = board.overview ?: return
    LazyColumn(Modifier.fillMaxSize().testTag("agents")) {
        items(overview.problems) { Banner(it, R.drawable.problem_warning) }
        if (!overview.mayOrder) item { Hint(NO_ORDERS) }
        if (overview.kinds.isEmpty()) item { Hint("No agent is set up on the host. Add one in Ferris IDEA there.") }
        if (overview.agents.isEmpty()) item { Hint("No agents run in this project.") }
        items(overview.agents, key = { it.id }) { agent ->
            AgentRow(agent) { board.open(agent) }
            HorizontalDivider()
        }
    }
}

@Composable
internal fun Hint(text: String) =
    Text(text, Modifier.padding(horizontal = 16.dp, vertical = 12.dp), color = Theme.colours.textMuted)

@Composable
private fun AgentRow(agent: AgentInfo, open: () -> Unit) {
    val label = "${agent.name}, ${agent.state.words}, ${agent.sentence}"
    Row(
        Modifier.fillMaxWidth()
            .clickable(onClick = open)
            .clearAndSetSemantics {
                contentDescription = label
                role = Role.Button
                onClick { open(); true }
            }
            .padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Icon(agent.state.icon, Modifier.padding(top = 2.dp))
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Text(agent.name, Modifier.weight(1f), fontWeight = FontWeight.Bold)
                if (agent.waitingRequests > 0u) Badge(agent.waitingRequests.toString())
            }
            Text(agent.state.words, color = agent.state.colour, style = MaterialTheme.typography.bodyMedium)
            agent.title?.let { Text(it, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            if (agent.sentence.isNotEmpty() && agent.sentence != agent.state.words) Muted(agent.sentence)
            agent.lastMessage?.let { Muted(it, 2) }
        }
    }
}

@Composable
internal fun Muted(text: String, lines: Int = Int.MAX_VALUE) =
    Text(
        text,
        color = Theme.colours.textMuted,
        style = MaterialTheme.typography.bodySmall,
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
    )

@Composable
private fun Badge(text: String) =
    Box(
        Modifier.background(Theme.colours.accent, RoundedCornerShape(Tokens.radiusControl)).padding(horizontal = 7.dp, vertical = 1.dp)
    ) {
        Text(text, color = Theme.colours.onAccent, style = MaterialTheme.typography.labelMedium)
    }

/** The kind of agent and its task. */
@Composable
private fun NewTask(orders: CoroutineScope, board: AgentBoard) {
    val kind = board.kind
    val free = kind != null && board.free(kind.id)
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 16.dp),
    ) {
        for (k in board.overview?.kinds.orEmpty()) {
            Row(
                Modifier.fillMaxWidth()
                    .selectable(k.id == kind?.id, enabled = free || kind == null, role = Role.RadioButton) { board.kind = k }
                    .heightIn(min = 48.dp)
                    .padding(horizontal = 16.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                RadioButton(k.id == kind?.id, null)
                Text(k.name)
            }
        }
        OutlinedTextField(
            board.task,
            { board.task = it },
            label = { Text("Task") },
            minLines = 2,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).tabMoves().testTag("agent-task"),
        )
        Row(
            Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Button(
                onClick = { orders.launch { board.start() } },
                Modifier.testTag("agent-start"),
                enabled = free && board.task.isNotBlank() && board.overview?.mayOrder == true,
            ) { Text("Start") }
            if (kind != null && board.busy(kind.id)) Muted("The agent starts…")
        }
    }
}

internal const val NO_ORDERS = "This device may not give agents tasks: it needs the right run."
