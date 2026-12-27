package dev.ferrisidea.mobile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** What the editor replaces when a text comes from the core (SPEC-0382 behaviour 11). */
class CodeEditorTest {
    private fun shown(old: String, new: String): String {
        val (from, to, text) = replacement(old, new) ?: return old
        return old.replaceRange(from, to, text)
    }

    @Test
    fun onlyWhatDiffersIsReplaced() {
        assertNull(replacement("same", "same"))
        assertEquals(Triple(2, 3, "X"), replacement("abcd", "abXd"))
        assertEquals("a line in the middle", Triple(4, 4, "two\n"), replacement("one\nsix", "one\ntwo\nsix"))
        assertEquals("a repeated letter is counted once", Triple(2, 3, ""), replacement("aaa", "aa"))
    }

    @Test
    fun theResultIsTheNewText() {
        val texts = listOf("", "a", "aa", "aba", "abab", "x\ny\n", "x\n\ny\n", "\uD83D\uDE00", "\uD83D\uDE01")
        for (old in texts) for (new in texts) assertEquals(new, shown(old, new))
    }

    /** The text after Tab or Shift+Tab; `[` and `]` are the ends of the selection, `|` is a caret. */
    private fun tab(marked: String, back: Boolean = false): String {
        val text = marked.replace("[", "").replace("]", "").replace("|", "")
        val from = marked.indexOfFirst { it == '[' || it == '|' }
        val to = if ('|' in marked) from else marked.indexOf(']') - 1
        val change = indented(text, from, to, back) ?: return marked
        val (a, b) = change.selection
        val new = text.replaceRange(change.from, change.to, change.text)
        return if (a == b) new.replaceRange(a, a, "|") else new.replaceRange(b, b, "]").replaceRange(a, a, "[")
    }

    @Test
    fun tabGoesToTheNextStepAndMovesSeveralLines() {
        assertEquals("    |a", tab("|a"))
        assertEquals("ab  |c", tab("ab|c"))
        assertEquals("within a line it replaces", "x   |z", tab("x[y]z"))
        assertEquals("[    a\n\n    b]\nc", tab("[a\n\nb]\nc"))
        assertEquals("the line after the selection stays", "[    a\n    b\n]c", tab("[a\nb\n]c"))
        assertEquals("a file with tabs gets a tab", "a\n\tb\t|", tab("a\n\tb|"))
        assertEquals("\t\t|a", tab("\t|a"))
    }

    @Test
    fun shiftTabTakesOneStepAway() {
        assertEquals("    a|b", tab("        a|b", back = true))
        assertEquals("what is there of a step", "|ab", tab("  |ab", back = true))
        assertEquals("|ab", tab("|    ab", back = true))
        assertEquals("[a\nb]\n    c", tab("[    a\n    b]\n    c", back = true))
        assertEquals("nothing to take", "a|b", tab("a|b", back = true))
        assertNull(indented("ab", 1, 1, true))
    }

    @Test
    fun everyLineHasItsNumber() {
        assertEquals(listOf(0), lineStarts("").toList())
        val starts = lineStarts("ab\n\ncd\n")
        assertEquals("the empty last line counts", listOf(0, 3, 4, 7), starts.toList())
        assertEquals(listOf(0, 0, 1, 2, 2, 3), listOf(0, 2, 3, 4, 6, 7).map { lineOf(starts, it) })
    }
}
