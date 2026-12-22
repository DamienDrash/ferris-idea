package dev.ferrisidea.mobile

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What is typed reaches the core before a save, whole and in order. */
class TypedTextTest {
    /** The core's text, reached only when `gate` opens. */
    private var core = ""
    private var gate = CompletableDeferred(Unit)
    private val typed = TypedText { _, text ->
        gate.await()
        core = text
        text
    }

    @Test
    fun aSaveWaitsForTheTextOnItsWay() = runBlocking {
        gate = CompletableDeferred()
        typed.text = "print(1)"
        launch { typed.flush() }
        yield()
        var saved: String? = null
        val save = launch { if (typed.flush()) saved = core }
        yield()
        assertEquals("nothing is saved while the text is on its way", null, saved)
        gate.complete(Unit)
        save.join()
        assertEquals("print(1)", saved)
    }

    @Test
    fun anOlderTextNeverArrivesAfterANewerOne() = runBlocking {
        val first = CompletableDeferred<Unit>()
        gate = first
        typed.text = "print"
        val older = launch { typed.flush() }
        yield()
        gate = CompletableDeferred(Unit)
        typed.text = "print(1)"
        val newer = launch { typed.flush() }
        yield()
        first.complete(Unit)
        older.join()
        newer.join()
        assertEquals("print(1)", core)
        assertFalse(typed.pending)
    }

    /**
     * As traced on an emulator, where `print(` was saved while the screen showed `print(1)`: the
     * pause of the key before the last one ended, took the newest text, and was cancelled for the
     * last key before the core had begun.
     */
    @Test
    fun aPauseCancelledBeforeTheCoreBeginsLosesNothing() = runBlocking {
        val busy = CompletableDeferred<Unit>()
        gate = busy
        typed.text = "print(1)"
        val pauseOfTheKeyBefore = launch { typed.flush() }
        yield()
        pauseOfTheKeyBefore.cancel()
        launch { busy.complete(Unit) }
        assertTrue("the save has all of it", typed.flush())
        assertEquals("print(1)", core)
    }

    @Test
    fun aFailedCallIsNoHandover() = runBlocking {
        var works = false
        val failing = TypedText { _, text -> text.takeIf { works } }
        failing.text = "a"
        assertFalse(failing.flush())
        assertTrue(failing.pending)
        works = true
        assertTrue(failing.flush())
        assertFalse(failing.pending)
    }

    @Test
    fun aMergedTextIsShownUnlessTypingWentOn() = runBlocking {
        val merging = TypedText { _, text -> "$text # host" }
        merging.text = "a"
        assertTrue(merging.flush())
        assertEquals("a # host", merging.text)
        assertFalse(merging.pending)
    }

    @Test
    fun textTypedOnIsHandedOverOnTheTextItWasTypedOn() = runBlocking {
        val calls = mutableListOf<Pair<String, String>>()
        val slow = CompletableDeferred<Unit>()
        val merging = TypedText { base, text ->
            calls.add(base to text)
            if (calls.size == 1) slow.await()
            "X$text"
        }
        merging.text = "a"
        val flush = launch { merging.flush() }
        yield()
        merging.text = "ab"
        slow.complete(Unit)
        flush.join()
        assertEquals(listOf("" to "a", "a" to "ab"), calls)
        assertEquals("the other's change is shown in the end", "Xab", merging.text)
    }
}
