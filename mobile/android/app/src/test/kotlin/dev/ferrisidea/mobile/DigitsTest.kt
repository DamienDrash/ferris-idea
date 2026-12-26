package dev.ferrisidea.mobile

import org.junit.Assert.assertEquals
import org.junit.Test

/** The pairing's digits for a screen reader (SPEC-0378, hand test 226). */
class DigitsTest {
    @Test
    fun aScreenReaderSaysTheDigitsOneByOne() = assertEquals("0, 4, 2, 1, 1, 7", oneByOne("042117"))
}
