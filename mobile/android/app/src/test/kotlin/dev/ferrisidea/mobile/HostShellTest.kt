package dev.ferrisidea.mobile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ferris_idea_mobile.RunningKind
import uniffi.ferris_idea_mobile.RunningWork

/** The terminal's shell on the host, from one to the next (SPEC-0326 behaviours 29 and 39). */
class HostShellTest {
    private val host = HostShell<String>()

    @Test
    fun afterAShellHasEndedAnotherOneCanBeOpened() {
        assertTrue(host.free)
        host.opened("first")
        assertFalse("one shell at a time", host.free)
        host.text = "% exit"
        host.ended = "The shell exited with 0."
        assertTrue("the last one has ended", host.free)
        assertEquals("its text can still be read", "% exit", host.text)
        host.line = "left over"
        host.opened("second")
        assertEquals("second", host.terminal)
        assertFalse(host.free)
        assertNull("the new one runs", host.ended)
        assertEquals("nothing of the old one is left", "" to "", host.text to host.line)
    }

    @Test
    fun aRefusedShellLeavesTheOldTextInSight() {
        host.opened("first")
        host.text = "% exit"
        host.ended = "The shell ended."
        host.opened(null)
        assertEquals("first", host.terminal)
        assertEquals("% exit", host.text)
        assertTrue("it can be tried again", host.free)
    }

    @Test
    fun aTerminalInTheProjectsFolderHasTheFoldersName() {
        fun name(cwd: String) = listed(RunningWork(RunningKind.TERMINAL, "t1", cwd, true, null, null, true), null, 0L, "demo").name
        assertEquals("demo", name("."))
        assertEquals("src", name("app/src"))
    }
}
