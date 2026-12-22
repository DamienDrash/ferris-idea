package dev.ferrisidea.mobile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The project screen's state (SPEC-0382 behaviours 5 and 9). */
class ShellTest {
    private val shell = Shell(null, "demo")

    private fun paths() = shell.files.map { it.path }

    @Test
    fun aFileOpensInATabOnceAndLowersAFullToolWindow() {
        assertEquals(Tool.PROJECT, shell.tool)
        shell.open("a.py")
        assertNull("a full-height tool window gives way", shell.tool)
        shell.show(Tool.SEARCH)
        shell.open("b.py", 3u)
        assertEquals("a half-height one stays", Tool.SEARCH, shell.tool)
        shell.open("a.py", 7u)
        assertEquals(listOf("a.py", "b.py"), paths())
        assertEquals("a.py", shell.selected)
        assertEquals(7u, shell.files[0].line)
    }

    @Test
    fun closingAModifiedTabAsksFirst() {
        shell.open("a.py")
        shell.open("b.py")
        shell.mark("a.py", true)
        shell.askClose("a.py")
        assertEquals("a.py", shell.closing)
        assertEquals("a.py", shell.selected)
        assertEquals(2, shell.files.size)
        shell.close("a.py")
        assertNull(shell.closing)
        assertEquals("the neighbour is selected", "b.py", shell.selected)
        shell.askClose("b.py")
        assertNull(shell.selected)
        assertTrue(shell.files.isEmpty() && shell.modified.isEmpty())
    }

    @Test
    fun leavingWithUnsavedChangesAsks() {
        var left = 0
        shell.open("a.py")
        shell.mark("a.py", true)
        shell.leave { left++ }
        assertEquals(0, left)
        shell.leaving!!.invoke()
        assertEquals(1, left)
        shell.leaving = null
        shell.mark("a.py", false)
        shell.leave { left++ }
        assertEquals(2, left)
        assertNull(shell.leaving)
    }

    @Test
    fun aToolWindowStaysAliveWhileHidden() {
        shell.toggle(Tool.SEARCH)
        assertEquals(Tool.SEARCH, shell.tool)
        shell.toggle(Tool.SEARCH)
        assertNull(shell.tool)
        assertTrue(Tool.SEARCH in shell.used && Tool.PROJECT in shell.used)
        assertFalse(Tool.RUN in shell.used)
    }

    @Test
    fun backGoesUpTheFoldersThenLeaves() {
        assertFalse("at the root back leaves", shell.back())
        shell.folders = listOf("", "src")
        assertTrue(shell.back())
        assertEquals(listOf(""), shell.folders)
        shell.show(Tool.SEARCH)
        assertTrue(shell.back())
        assertEquals(Tool.PROJECT, shell.tool)
        shell.open("a.py")
        assertTrue(shell.back())
        assertEquals(Tool.PROJECT, shell.tool)
        assertFalse("also with an open file", shell.back())
    }

    @Test
    fun aFileHasTheDesktopsIcon() {
        assertEquals(R.drawable.file_python, fileIcon("src/Main.PY"))
        assertEquals(FileIcons.other, fileIcon("no-such-type.zzz"))
        assertTrue(fileIcon(".gitignore") != FileIcons.other)
    }
}
