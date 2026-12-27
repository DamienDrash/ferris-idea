package dev.ferrisidea.mobile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ferris_idea_mobile.FrameControl
import uniffi.ferris_idea_mobile.FrameInsets
import uniffi.ferris_idea_mobile.FrameRect

/** What the app hands to the core's layout, and which controls it has (SPEC-0382 behaviours 16, 50). */
class FrameTest {
    private val none = FrameInsets(0.0, 0.0, 0.0, 0.0)

    private fun window(
        width: Double = 915.0,
        height: Double = 412.0,
        bars: FrameInsets = none,
        buttons: FrameInsets = none,
        cutouts: List<FrameRect> = emptyList(),
        keyboard: Double = 0.0,
    ) = frameWindow(width, height, bars, buttons, cutouts, 40.0, keyboard, true, 1.0)

    @Test
    fun withGesturesTheWindowRunsToTheGlass() {
        val hole = FrameRect(0.0, 190.0, 32.0, 32.0)
        val w = window(bars = FrameInsets(32.0, 24.0, 0.0, 24.0), cutouts = listOf(FrameRect(0.0, 0.0, 0.0, 0.0), hole))
        assertEquals(915.0 to 412.0, w.width to w.height)
        assertEquals(FrameInsets(32.0, 24.0, 0.0, 24.0), w.safe)
        assertEquals(hole, w.cutout)
        assertEquals(40.0, w.cornerRadius, 0.0)
        assertEquals("the gesture handle", FrameRect(397.5, 388.0, 120.0, 24.0), w.indicator)
    }

    @Test
    fun nothingLiesUnderNavigationButtons() {
        // Buttons at the left of a turned phone, its cut-out at the right.
        val w =
            window(
                bars = FrameInsets(48.0, 24.0, 32.0, 0.0),
                buttons = FrameInsets(48.0, 0.0, 0.0, 0.0),
                cutouts = listOf(FrameRect(883.0, 190.0, 32.0, 32.0)),
            )
        assertEquals(867.0, w.width, 0.0)
        assertEquals(FrameInsets(0.0, 24.0, 32.0, 0.0), w.safe)
        assertEquals("as the narrower window sees it", 835.0, w.cutout!!.x, 0.0)
        assertEquals("the corners belong to the buttons", 0.0, w.cornerRadius, 0.0)
        assertNull(w.indicator)
        val upright = window(412.0, 915.0, FrameInsets(0.0, 24.0, 0.0, 48.0), FrameInsets(0.0, 0.0, 0.0, 48.0), keyboard = 300.0)
        assertEquals(867.0, upright.height, 0.0)
        assertEquals(0.0, upright.safe.bottom, 0.0)
        assertEquals("the keyboard counts from the window's edge", 252.0, upright.keyboardHeight, 0.0)
    }

    @Test
    fun onlyWhatHasAnActionIsOffered() {
        val phone = wired(lite = true)
        assertFalse(phone.any { it in listOf(FrameControl.RUN, FrameControl.STOP, FrameControl.BRANCH, FrameControl.TOOL_TERMINAL) })
        for (control in FrameControl.entries.filter { it.name.startsWith("TOOL_") && it in wired(lite = false) }) {
            assertNotNull("$control opens a tool window", toolOf(control))
        }
        assertEquals("each once", phone.size, phone.toSet().size)
        assertEquals(
            "a project on the phone has the tool windows that work without a host, Commit among them",
            setOf(Tool.PROJECT, Tool.SEARCH, Tool.RUN, Tool.COMMIT),
            phone.mapNotNull(::toolOf).toSet(),
        )
        // The state cell and the way out of the keyboard are never missing.
        for (lite in listOf(true, false)) {
            assertTrue(wired(lite).containsAll(listOf(FrameControl.STATE_CELL, FrameControl.HIDE_KEYBOARD, FrameControl.MORE)))
        }
    }

    @Test
    fun chipsAndKeysFillWhatTheControlsLeave() {
        val bar = FrameRect(0.0, 700.0, 412.0, 48.0)
        val hide = FrameRect(0.0, 700.0, 48.0, 48.0)
        val cell = FrameRect(316.0, 700.0, 96.0, 48.0)
        assertEquals(FrameRect(48.0, 700.0, 364.0, 48.0), rest(bar, listOf(hide)))
        assertEquals(FrameRect(0.0, 700.0, 316.0, 48.0), rest(bar, listOf(cell)))
        assertEquals(bar, rest(bar, emptyList()))
        val upright = FrameRect(600.0, 0.0, 192.0, 96.0)
        assertEquals(FrameRect(600.0, 0.0, 192.0, 48.0), rest(upright, listOf(FrameRect(744.0, 48.0, 48.0, 48.0))))
    }
}
