package dev.ferrisidea.mobile

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.AgentChanges
import uniffi.ferris_idea_mobile.AgentEntry
import uniffi.ferris_idea_mobile.AgentInfo
import uniffi.ferris_idea_mobile.AgentKind
import uniffi.ferris_idea_mobile.AgentOverview
import uniffi.ferris_idea_mobile.AgentRequest
import uniffi.ferris_idea_mobile.AgentState
import uniffi.ferris_idea_mobile.AgentView
import uniffi.ferris_idea_mobile.MobileException
import uniffi.ferris_idea_mobile.OrderFate
import uniffi.ferris_idea_mobile.OrderOutcome
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.UnclearOrder

internal const val NOT_SENT = "Not connected. Nothing was sent."

/** The core's calls about agents (SPEC-0326 behaviours 70 to 74). Each blocks. */
internal interface AgentCalls {
    fun agents(): AgentOverview

    fun agent(id: String, since: ULong): AgentView

    fun startAgent(kind: String, task: String): OrderOutcome

    fun tellAgent(id: String, text: String): OrderOutcome

    fun answerRequest(id: String, request: ULong, seen: String, approve: Boolean): OrderOutcome

    fun stopAgent(id: String): OrderOutcome

    fun agentChanges(id: String, turn: ULong?): AgentChanges

    fun unclearOrders(): List<UnclearOrder>

    fun checkOrder(key: String): OrderFate
}

internal class HostAgents(private val p: RemoteProject) : AgentCalls {
    override fun agents() = p.agents()

    override fun agent(id: String, since: ULong) = p.agent(id, since)

    override fun startAgent(kind: String, task: String) = p.startAgent(kind, task)

    override fun tellAgent(id: String, text: String) = p.tellAgent(id, text)

    override fun answerRequest(id: String, request: ULong, seen: String, approve: Boolean) =
        p.answerRequest(id, request, seen, approve)

    override fun stopAgent(id: String) = p.stopAgent(id)

    override fun agentChanges(id: String, turn: ULong?) = p.agentChanges(id, turn)

    override fun unclearOrders() = p.unclearOrders()

    override fun checkOrder(key: String) = p.checkOrder(key)
}

internal enum class AgentPage { LIST, NEW, AGENT, CHANGES }

/** Why no request is shown although one waits, or why the one shown went away. */
internal enum class Gate(val text: String, val waits: Boolean = true) {
    ARRIVED("A request waits for you."),
    CHANGED("The request changed. Look at it again."),
    GONE("The request no longer waits: it was answered elsewhere, or the agent went on.", false),
}

/** An agent this phone opened: what it wrote, the request on screen and the text for it. */
internal class OpenAgent(val id: String, name: String) {
    var name by mutableStateOf(name)
    var state by mutableStateOf<AgentState?>(null)
        private set

    var detail by mutableStateOf("")
        private set

    val entries = mutableStateListOf<AgentEntry>()

    /** The text for the agent; it stays until the host has it. */
    var draft by mutableStateOf("")
    var changes by mutableStateOf<AgentChanges?>(null)

    /** The request on screen. An answer names this one; nothing replaces it under the finger. */
    var card by mutableStateOf<AgentRequest?>(null)
        private set

    var gate by mutableStateOf<Gate?>(null)
        private set

    var waiting by mutableStateOf<List<AgentRequest>>(emptyList())
        private set

    /** The number of the request that changed: the one to look at again. */
    private var changed: ULong? = null

    /** The request this phone answers: its end is no surprise. */
    var answering: AgentRequest? = null
    private var arriving = true
    private var last: ULong = 0uL

    /** The newest entry is read again: a message grows under its number while it streams. */
    val since: ULong
        get() = if (last == 0uL) 0uL else last - 1uL

    /** The agent comes on screen: its request is shown at once. */
    fun arrive() {
        card = null
        gate = null
        arriving = true
    }

    fun take(view: AgentView) {
        state = view.state
        detail = view.detail
        for (e in view.entries) {
            val at = entries.indexOfLast { it.seq == e.seq }
            when {
                at < 0 -> entries.add(e)
                entries[at] != e -> entries[at] = e
            }
        }
        if (entries.size > KEPT) entries.removeRange(0, entries.size - KEPT)
        last = maxOf(last, view.nextSince)
        waiting = view.requests
        val shown = card
        when {
            // Every part of it must be the same, not only its number.
            shown != null && shown in waiting -> {}
            shown != null -> {
                card = null
                changed = waiting.firstOrNull { it.request == shown.request }?.request
                gate =
                    when {
                        changed != null -> Gate.CHANGED
                        waiting.isEmpty() -> if (shown == answering) null else Gate.GONE
                        else -> Gate.ARRIVED
                    }
            }
            waiting.isEmpty() -> if (gate?.waits == true) gate = null
            arriving -> look()
            gate?.waits != true -> gate = Gate.ARRIVED
        }
        arriving = false
    }

    /** Shows the request that waits, the changed one first. */
    fun look() {
        card = waiting.firstOrNull { it.request == changed } ?: waiting.firstOrNull()
        changed = null
        gate = null
    }

    fun dismissGate() {
        if (gate?.waits == false) gate = null
    }

    /** The request on screen was answered. */
    fun answered(request: AgentRequest) {
        waiting = waiting.filter { it.request != request.request }
        if (card == request) card = null
    }

    private companion object {
        const val KEPT = 2000
    }
}

/** An order whose outcome was not known, and what the host said since. */
internal data class OrderNote(val key: String, val agent: String, val what: String, val fate: OrderFate? = null) {
    /** The host did not say yet; no other order for the same agent leaves the phone. */
    val open: Boolean
        get() = fate == null || fate is OrderFate.Running
}

/**
 * The Agents tool window's state (SPEC-0326 behaviours 70 to 75), used from the main thread only.
 * It sends nothing by itself: an order leaves once per tap, and an unclear one is only asked for.
 */
internal class AgentBoard(private val host: AgentCalls, private val io: CoroutineDispatcher = Dispatchers.IO) {
    var page by mutableStateOf(AgentPage.LIST)
        private set

    var overview by mutableStateOf<AgentOverview?>(null)
        private set

    var opened by mutableStateOf<OpenAgent?>(null)
        private set

    /** The last look at the host failed. */
    var problem by mutableStateOf<String?>(null)
        private set

    var offline by mutableStateOf(false)
        private set

    /** The last order was refused, or did only a part. */
    var refusal by mutableStateOf<String?>(null)

    val notes = mutableStateListOf<OrderNote>()

    /** The task for a new agent and the kind chosen for it. */
    var task by mutableStateOf("")
    var kind by mutableStateOf<AgentKind?>(null)

    /** The agents, and the kinds to start, with an order under way. */
    private var busy by mutableStateOf(emptySet<String>())
    private val known = mutableMapOf<String, OpenAgent>()

    /** The text each unclear order carried. */
    private val sent = mutableMapOf<String, String>()
    private val reading = Mutex()

    fun busy(id: String) = id in busy

    /** An order for `id` may leave now. */
    fun free(id: String) = id !in busy && notes.none { it.agent == id && it.open }

    fun open(info: AgentInfo) = open(info.id, info.name)

    private fun open(id: String, name: String): OpenAgent {
        val agent = known.getOrPut(id) { OpenAgent(id, name) }
        agent.name = name
        agent.arrive()
        opened = agent
        refusal = null
        page = AgentPage.AGENT
        return agent
    }

    fun newTask() {
        refusal = null
        val kinds = overview?.kinds.orEmpty()
        kind = kinds.firstOrNull { it.id == kind?.id } ?: kinds.firstOrNull()
        page = AgentPage.NEW
    }

    fun showChanges() {
        page = AgentPage.CHANGES
    }

    /** One step back; `false` on the list. */
    fun back(): Boolean {
        refusal = null
        page =
            when (page) {
                AgentPage.LIST -> return false
                AgentPage.CHANGES -> AgentPage.AGENT
                else -> AgentPage.LIST
            }
        return true
    }

    /** Looks at the host again and again, until cancelled: only while the window is seen. */
    suspend fun watch() {
        while (true) {
            look()
            delay(if (page == AgentPage.LIST || page == AgentPage.NEW) 5000 else 2000)
        }
    }

    /** Which agents work, for the state cell while the tool window is hidden (SPEC-0382 behaviour 20). */
    suspend fun count() {
        quietly { agents() }?.let { overview = it }
    }

    /** One look at what the page shows, and at the orders whose outcome is unclear. */
    suspend fun look() {
        asking {
            val agent = opened
            if (page == AgentPage.LIST || page == AgentPage.NEW || agent == null) {
                overview = call { agents() }
            } else {
                read(agent)
            }
            for (o in call { unclearOrders() }) note(o)
            for (n in notes.filter { it.open }) ask(n)
        }
    }

    private suspend fun read(agent: OpenAgent) =
        reading.withLock {
            do {
                val view = call { agent(agent.id, agent.since) }
                val before = agent.since
                agent.take(view)
            } while (view.more && agent.since > before)
        }

    suspend fun readChanges(turn: ULong?) {
        val agent = opened ?: return
        asking { agent.changes = call { agentChanges(agent.id, turn) } }
    }

    /** Asks what became of an unclear order. */
    suspend fun check(note: OrderNote) {
        asking { ask(note) }
    }

    fun dismiss(note: OrderNote) {
        if (!note.open) notes.removeAll { it.key == note.key }
    }

    private fun note(o: UnclearOrder) {
        if (notes.none { it.key == o.key }) notes.add(OrderNote(o.key, o.agent, o.what))
    }

    private suspend fun ask(note: OrderNote) {
        val fate = call { checkOrder(note.key) }
        val at = notes.indexOfFirst { it.key == note.key && it.open }
        if (at < 0) return
        notes[at] = notes[at].copy(fate = fate)
        if (fate is OrderFate.Running) return
        val text = sent.remove(note.key)
        // A start that arrived ran without its task, so the task stays in its field.
        val agent = known[note.agent]
        if (fate is OrderFate.Done && agent != null && text != null && agent.draft == text) agent.draft = ""
    }

    suspend fun send(agent: OpenAgent) {
        val text = agent.draft
        if (text.isBlank() || overview?.mayOrder != true) return
        when (val o = order(agent.id) { tellAgent(agent.id, text) }) {
            is OrderOutcome.Done -> if (agent.draft == text) agent.draft = ""
            is OrderOutcome.Unclear -> sent[o.key] = text
            else -> {}
        }
        look()
    }

    /** Answers `request`, the very one on screen; anything else is left alone. */
    suspend fun answer(agent: OpenAgent, request: AgentRequest, approve: Boolean) {
        if (agent.card !== request) return
        if (approve && (overview?.mayApprove != true || !request.complete)) return
        if (!free(agent.id)) return
        agent.answering = request
        val o = order(agent.id) { answerRequest(agent.id, request.request, request.seen, approve) }
        if (o is OrderOutcome.Done) agent.answered(request)
        if (o == null) agent.answering = null
        look()
    }

    suspend fun stop(agent: OpenAgent) {
        if (overview?.mayOrder != true) return
        order(agent.id) { stopAgent(agent.id) }
        look()
    }

    suspend fun start() {
        val kind = kind ?: return
        val text = task
        if (text.isBlank() || overview?.mayOrder != true) return
        when (val o = order(kind.id) { startAgent(kind.id, text) }) {
            is OrderOutcome.Done -> {
                if (task == text) task = ""
                if (page == AgentPage.NEW) if (o.agent.isEmpty()) back() else open(o.agent, kind.name)
            }
            is OrderOutcome.StartedWithoutTask -> {
                runs(o.agent, kind.name, text)
                refusal = "The agent runs, but did not get its task: ${o.reason}"
            }
            is OrderOutcome.Unclear -> {
                val key = o.key
                val unclear = quietly { unclearOrders() }?.firstOrNull { it.key == key }
                // The agent is there and only its task is unclear: the text belongs to it now, so
                // that giving it again starts no second agent.
                if (unclear != null && unclear.agent != kind.id) runs(unclear.agent, kind.name, text)
                sent[key] = text
            }
            null -> {}
        }
        look()
    }

    private fun runs(id: String, name: String, text: String) {
        val agent = open(id, name)
        agent.draft = text
        if (task == text) task = ""
    }

    /** Sends one order; `null` when none left or the host refused it, and `refusal` says why. */
    private suspend fun order(id: String, work: AgentCalls.() -> OrderOutcome): OrderOutcome? {
        if (!free(id)) return null
        busy = busy + id
        refusal = null
        try {
            val o = call(work)
            if (o is OrderOutcome.Unclear) quietly { unclearOrders() }?.forEach(::note)
            return o
        } catch (e: MobileException) {
            refusal = if (e is MobileException.Disconnected) NOT_SENT else describe(e)
            return null
        } finally {
            busy = busy - id
        }
    }

    private suspend fun <T> call(work: AgentCalls.() -> T): T = withContext(io) { host.work() }

    private suspend fun <T> quietly(work: AgentCalls.() -> T): T? =
        try {
            call(work)
        } catch (_: MobileException) {
            null
        }

    private suspend fun asking(work: suspend () -> Unit) {
        try {
            work()
            problem = null
            offline = false
        } catch (e: MobileException) {
            offline = e is MobileException.Disconnected
            problem = if (offline) "Not connected." else describe(e)
        }
    }
}
