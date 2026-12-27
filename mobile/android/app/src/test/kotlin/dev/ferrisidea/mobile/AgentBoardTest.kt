package dev.ferrisidea.mobile

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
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
import uniffi.ferris_idea_mobile.UnclearOrder

/** The Agents tool window's state (SPEC-0326 behaviours 70 to 75) against a scripted core. */
class AgentBoardTest {
    private class Core : AgentCalls {
        val orders = mutableListOf<String>()
        var entries = listOf<AgentEntry>()
        var requests = listOf<AgentRequest>()
        var unclear = listOf<UnclearOrder>()
        var outcome: () -> OrderOutcome = { OrderOutcome.Done("a1") }
        var fate: OrderFate = OrderFate.Running
        var down = false
        var mayApprove = true
        val asked = mutableListOf<String>()

        private fun <T> up(value: T): T = if (down) throw MobileException.Disconnected("cut") else value

        private fun order(what: String): OrderOutcome {
            up(Unit)
            orders += what
            return outcome()
        }

        override fun agents() = up(AgentOverview(listOf(INFO), listOf(KIND), emptyList(), true, mayApprove))

        override fun agent(id: String, since: ULong) =
            up(
                AgentView(
                    AgentState.WORKING, "", entries.filter { it.seq > since },
                    entries.lastOrNull()?.seq ?: since, false, requests,
                )
            )

        override fun startAgent(kind: String, task: String) = order("start $kind $task")

        override fun tellAgent(id: String, text: String) = order("tell $id $text")

        override fun answerRequest(id: String, request: ULong, seen: String, approve: Boolean) =
            order("answer $request $seen $approve")

        override fun stopAgent(id: String) = order("stop $id")

        override fun agentChanges(id: String, turn: ULong?): AgentChanges = error("not used")

        override fun unclearOrders() = unclear

        override fun checkOrder(key: String): OrderFate {
            up(Unit)
            asked += key
            if (fate !is OrderFate.Running) unclear = emptyList()
            return fate
        }
    }

    private val core = Core()
    private val board = AgentBoard(core, Dispatchers.Unconfined)

    private fun request(number: Int, seen: String, command: String = "make test", complete: Boolean = true) =
        AgentRequest(number.toULong(), seen, "Run", "execute", command, null, emptyList(), complete)

    private suspend fun opened(): OpenAgent {
        board.look()
        board.open(board.overview!!.agents[0])
        board.look()
        return board.opened!!
    }

    @Test
    fun exactlyTheRequestOnScreenIsApproved() = runBlocking {
        core.requests = listOf(request(1, "m1"))
        val agent = opened()
        val shown = agent.card!!
        board.look()
        assertSame("a poll with the same request leaves the card alone", shown, agent.card)
        board.answer(agent, request(1, "m2"), true)
        assertEquals("a request that is not the one on screen", emptyList<String>(), core.orders)
        core.requests = emptyList()
        board.answer(agent, shown, true)
        assertEquals(listOf("answer 1 m1 true"), core.orders)
        assertNull(agent.card)
        assertNull("its end is no surprise", agent.gate)
    }

    @Test
    fun aChangedRequestNeedsANewLook() = runBlocking {
        core.requests = listOf(request(1, "m1"), request(2, "n1"))
        val agent = opened()
        val old = agent.card!!
        core.requests = listOf(request(2, "n1"), request(1, "m2", "rm -r build"))
        board.look()
        assertNull("the card closes", agent.card)
        assertEquals(Gate.CHANGED, agent.gate)
        board.answer(agent, old, true)
        assertEquals("a tap that was on its way approves nothing", emptyList<String>(), core.orders)
        board.look()
        assertNull("only the person opens the new one", agent.card)
        agent.look()
        assertEquals("rm -r build", agent.card!!.command)
        // The same mark with another content is another request too.
        core.requests = listOf(request(1, "m2", "rm -r /"))
        board.look()
        assertEquals(Gate.CHANGED, agent.gate)
        core.requests = emptyList()
        board.look()
        assertNull(agent.gate)
    }

    @Test
    fun aRequestThatComesOrGoesWhileTheAgentIsOpenIsSaid() = runBlocking {
        val agent = opened()
        core.requests = listOf(request(1, "m1"))
        board.look()
        assertNull("nothing appears under the finger", agent.card)
        assertEquals(Gate.ARRIVED, agent.gate)
        agent.look()
        // The next one does not take the place of the one just answered.
        core.requests = listOf(request(2, "n1"))
        board.answer(agent, agent.card!!, false)
        assertNull(agent.card)
        assertEquals(Gate.ARRIVED, agent.gate)
        agent.look()
        core.requests = emptyList()
        board.look()
        assertEquals(Gate.GONE, agent.gate)
        agent.dismissGate()
        // A poll may see the end of a request before its answer has come back.
        core.requests = listOf(request(3, "o1"))
        board.look()
        agent.look()
        core.outcome = {
            core.requests = emptyList()
            runBlocking { board.look() }
            OrderOutcome.Done("a1")
        }
        board.answer(agent, agent.card!!, true)
        assertNull(agent.card)
        assertNull(agent.gate)
    }

    @Test
    fun aRequestNotShownInFullOrWithoutTheRightIsOnlyRefused() = runBlocking {
        core.requests = listOf(request(1, "m1", complete = false))
        val agent = opened()
        board.answer(agent, agent.card!!, true)
        core.mayApprove = false
        core.requests = listOf(request(1, "m1"))
        board.back()
        val again = opened()
        board.answer(again, again.card!!, true)
        assertEquals(emptyList<String>(), core.orders)
        board.answer(again, again.card!!, false)
        assertEquals(listOf("answer 1 m1 false"), core.orders)
    }

    @Test
    fun anUnclearOrderIsAskedForAndNeverSentAgain() = runBlocking {
        val agent = opened()
        agent.draft = "go on"
        core.outcome = {
            core.unclear = listOf(UnclearOrder("k1", "a1", "Tell the agent: go on"))
            core.down = true
            OrderOutcome.Unclear("k1")
        }
        board.send(agent)
        assertEquals("the text stays", "go on", agent.draft)
        assertEquals("Not known whether this arrived: Tell the agent: go on", board.notes.single().words)
        assertTrue(board.offline)
        board.send(agent)
        board.stop(agent)
        assertEquals("no other order leaves meanwhile", listOf("tell a1 go on"), core.orders)
        core.down = false
        board.look()
        assertEquals("the connection is back: asked at once", listOf("k1"), core.asked)
        assertEquals("Still running.", board.notes.single().words)
        assertFalse(board.free("a1"))
        core.fate = OrderFate.NeverArrived
        board.look()
        assertEquals("go on", agent.draft)
        assertTrue(board.free("a1"))
        board.look()
        assertEquals("settled: not asked again", 2, core.asked.size)
        assertEquals("nothing is sent by itself", 1, core.orders.size)
    }

    @Test
    fun anUnclearOrderThatArrivedClearsItsText() = runBlocking {
        val agent = opened()
        agent.draft = "go on"
        core.outcome = {
            core.unclear = listOf(UnclearOrder("k1", "a1", "Tell the agent: go on"))
            OrderOutcome.Unclear("k1")
        }
        core.fate = OrderFate.Done
        board.send(agent)
        assertEquals("", agent.draft)
        assertEquals("It arrived.", board.notes.single().words)
        board.dismiss(board.notes.single())
        assertTrue(board.notes.isEmpty())
    }

    @Test
    fun withoutAConnectionNothingIsSentAndTheTextStays() = runBlocking {
        val agent = opened()
        agent.draft = "go on"
        core.down = true
        board.send(agent)
        assertEquals("Not connected. Nothing was sent.", board.refusal)
        assertEquals("go on", agent.draft)
        assertTrue(board.offline)
        assertTrue(core.orders.isEmpty())
    }

    @Test
    fun aSecondTapWhileAnOrderRunsSendsNothing() = runBlocking {
        val agent = opened()
        agent.draft = "go on"
        val gate = CompletableDeferred<Unit>()
        core.outcome = {
            runBlocking { gate.await() }
            OrderOutcome.Done("a1")
        }
        val slow = AgentBoard(core, Dispatchers.IO)
        slow.look()
        slow.open(slow.overview!!.agents[0])
        slow.opened!!.draft = "go on"
        val first = async { slow.send(slow.opened!!) }
        while (!slow.busy("a1")) yield()
        slow.send(slow.opened!!)
        gate.complete(Unit)
        first.await()
        assertEquals(listOf("tell a1 go on"), core.orders)
        assertEquals("", slow.opened!!.draft)
    }

    @Test
    fun aStartWithoutItsTaskLeavesTheTaskWithTheAgent() = runBlocking {
        board.look()
        board.newTask()
        board.task = "fix it"
        core.outcome = { OrderOutcome.StartedWithoutTask("a1", "busy") }
        board.start()
        assertEquals("The agent runs, but did not get its task: busy", board.refusal)
        assertEquals("fix it", board.opened!!.draft)
        assertEquals(AgentPage.AGENT, board.page)
        // Only the task is unclear, the agent is there: giving it again starts no second one.
        board.back()
        board.newTask()
        board.task = "fix that"
        core.outcome = {
            core.unclear = listOf(UnclearOrder("k2", "a2", "Tell the agent: fix that"))
            OrderOutcome.Unclear("k2")
        }
        board.start()
        assertEquals("a2", board.opened!!.id)
        assertEquals("fix that", board.opened!!.draft)
        assertEquals("", board.task)
    }

    @Test
    fun aMessageThatGrowsIsShownWhole() = runBlocking {
        core.entries = listOf(AgentEntry(1uL, "prompt", "go"), AgentEntry(2uL, "message", "Al"))
        val agent = opened()
        core.entries = listOf(core.entries[0], AgentEntry(2uL, "message", "All done"), AgentEntry(3uL, "tool_call", "x"))
        board.look()
        board.look()
        assertEquals(listOf("go", "All done", "x"), agent.entries.map { it.text })
    }

    @Test
    fun backGoesFromTheChangesToTheAgentToTheList() = runBlocking {
        opened()
        board.showChanges()
        assertTrue(board.back())
        assertEquals(AgentPage.AGENT, board.page)
        assertTrue(board.back())
        assertEquals(AgentPage.LIST, board.page)
        assertFalse(board.back())
    }

    private companion object {
        val KIND = AgentKind("claude", "Claude Code")
        val INFO = AgentInfo("a1", "Claude Code", null, AgentState.WORKING, "Working", null, 0u)
    }
}
