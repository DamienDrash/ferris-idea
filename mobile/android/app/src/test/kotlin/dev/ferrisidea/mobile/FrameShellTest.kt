package dev.ferrisidea.mobile

import androidx.compose.runtime.snapshots.Snapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ferris_idea_mobile.FrameControl
import uniffi.ferris_idea_mobile.FrameFocus
import uniffi.ferris_idea_mobile.RunningKind
import uniffi.ferris_idea_mobile.RunningWork
import uniffi.ferris_idea_mobile.ToolSize

/** What the frame reads of a project's state, and what the bars offer (SPEC-0382 behaviours 16, 20, 21). */
class FrameShellTest {
    @Test
    fun aToolWindowKeepsItsWidthAndItsSizePerKindOfWindow() {
        val shell = Shell(null, "demo")
        fun tool() = frameWork(shell, FrameFocus.CODE).tool
        assertEquals("a phone upright opens it at full height", ToolSize.Whole, tool())
        shell.upright = false
        assertEquals("beside the code it opens beside it", ToolSize.Beside(null), tool())
        shell.toolWidth = 300.0
        shell.whole = true
        assertEquals(ToolSize.Whole, tool())
        shell.whole = false
        shell.upright = true
        shell.upright = false
        assertEquals("the width is there again after a turn", ToolSize.Beside(300.0), tool())
        shell.open("a.py")
        assertEquals("a tool window beside the code stays", Tool.PROJECT, shell.tool)
        shell.covered = true
        shell.open("b.py")
        assertNull("one in the code's place gives way", tool())
    }

    @Test
    fun theSizeButtonNoticesThatATurnUncoversTheCode() {
        val shell = Shell(null, "demo")
        val read = mutableListOf<Any>()
        Snapshot.observe(readObserver = { read += it }) { shell.covered }
        assertEquals("what is drawn from it is drawn again when it changes", 1, read.size)
    }

    @Test
    fun whatRunsIsCountedAndRunSaysWhyItCannot() {
        val shell = Shell(null, "demo")
        assertTrue(shell.running.isEmpty())
        shell.runs = Running("main", Tool.RUN, 1L) {}
        shell.debugging = Running("tests", Tool.DEBUG, 2L) {}
        assertEquals(listOf("main", "tests"), shell.running.map { it.name })
        assertTrue(frameWork(shell, FrameFocus.CODE).debugging)
        assertEquals("2 running, 1 problem", stateName(2, 1))
        assertEquals("Nothing runs, no problems", stateName(0, 0))
        assertTrue(shell.runRefusal!!.contains("the right “run”"))
    }

    @Test
    fun theCaretsPlaceCountsFromOne() {
        val text = "ab\ncd\n"
        assertEquals(listOf("1:1", "1:3", "2:1", "3:1"), listOf(0, 2, 3, 6).map { lineAndColumn(text, it) })
    }

    @Test
    fun aTurnedTerminalHasNoKeyTwice() {
        assertEquals(TERMINAL_KEYS, terminalKeys(listOf(FrameControl.HIDE_KEYBOARD)))
        val turned = terminalKeys(listOf(FrameControl.HIDE_KEYBOARD, FrameControl.ESCAPE, FrameControl.TAB)).map { it.second }
        assertEquals(listOf("^C", "↑", "↓", "←", "→", "^D"), turned)
    }

    @Test
    fun whatTheHostListsIsCountedOnceAndStoppedOnlyWhereItSaysSo() {
        fun work(kind: RunningKind, id: String, own: Boolean, stop: Boolean) =
            listed(RunningWork(kind, id, "/p/$id", own, if (own) null else "vera", if (kind == RunningKind.TERMINAL) null else 60uL, stop), null, 100_000L)
        val shell = Shell(null, "demo")
        shell.runs = Running("main", Tool.RUN, 1L, "r1") {}
        shell.listed =
            listOf(
                work(RunningKind.RUN, "r1", own = true, stop = true),
                work(RunningKind.RUN, "r2", own = false, stop = true),
                work(RunningKind.RUN, "r3", own = false, stop = false),
                work(RunningKind.TERMINAL, "t1", own = true, stop = true),
            )
        assertEquals("its own run counts once", listOf("r1", "r2", "r3", "t1"), shell.running.map { it.id })
        assertEquals("no Stop without the host's word", listOf(true, true, false, true), shell.running.map { it.stop != null })
        assertEquals("the key ends only this device's runs", listOf(true, false, false, false), shell.running.map { it.byKey })
        assertEquals("vera" to 40_000L, shell.running[1].by to shell.running[1].since)
        assertEquals("t1", shell.running[3].name)
        shell.runs = null
        assertEquals("an ended run is gone before the host is asked again", listOf("r2", "r3", "t1"), shell.running.map { it.id })
    }
}
