package dev.ferrisidea.mobile

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.ferris_idea_mobile.RunOutput

class RunFollowTest {
    private fun out(text: String = "", finished: Boolean = false, lost: Boolean = false) =
        RunOutput(text, "", finished, if (finished) 0 else null, lost)

    /** SPEC-0326 AK-76: a broken connection ends neither the run nor its view. */
    @Test
    fun aLostConnectionIsConnectedAgainAndTheRunGoesOn() = runBlocking {
        val answers =
            ArrayDeque(
                listOf(out("1\n"), out("2\n", lost = true), out(lost = true), out("3\n"), out("4\n", finished = true))
            )
        var text = ""
        val states = mutableListOf<String>()
        val pauses = mutableListOf<Long>()
        val end = followRun({ answers.removeFirst() }, { pauses += it }) { more, state ->
            text += more
            states += state
        }
        assertEquals("1\n2\n3\n4\n", text)
        assertEquals(listOf("running", RUN_LOST, RUN_LOST, "running", "exited with 0"), states)
        assertEquals(listOf(1L, 2L), pauses)
        assertEquals("exited with 0", end)
    }

    @Test
    fun oneFileIsCountedAsOne() {
        assertEquals("1 file has unsaved changes", unsavedChanges(1))
        assertEquals("2 files have unsaved changes", unsavedChanges(2))
    }
}
