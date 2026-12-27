package dev.ferrisidea.mobile

import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.font.FontWeight
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ferris_idea_mobile.MarkdownLink
import uniffi.ferris_idea_mobile.MarkdownSpan
import uniffi.ferris_idea_mobile.MarkdownStyle
import uniffi.ferris_idea_mobile.MarkdownText

/** What the Markdown preview draws and asks (SPEC-0326 behaviours 79 and 81). */
class MarkdownPageTest {
    private val web = MarkdownLink.Outside("https://example.org/a", "example.org", false)

    @Test
    fun aLinkCallsTheAppAndHoldsNoAddress() {
        val text =
            MarkdownText(
                "😀 web",
                listOf(MarkdownSpan(3u, 3u, MarkdownStyle.Link(web)), MarkdownSpan(3u, 3u, MarkdownStyle.Bold)),
            )
        var followed: MarkdownLink? = null
        val shown = styled(text, Tokens.dark) { followed = it }
        val link = shown.getLinkAnnotations(0, shown.length).single()
        assertEquals("web", shown.text.substring(link.start, link.end))
        val target = link.item
        assertTrue(target is LinkAnnotation.Clickable)
        target.linkInteractionListener!!.onClick(target)
        assertEquals(web, followed)
        assertTrue(shown.spanStyles.any { it.item.fontWeight == FontWeight.Bold && it.start == 3 })
    }

    @Test
    fun theQuestionHasTheWholeAddressAndPointsOutAnUnusualHost() {
        assertEquals("Host: example.org\nhttps://example.org/a", addressText(web))
        val odd = addressText(MarkdownLink.Outside("https://exаmple.org/", "exаmple.org", true))
        assertTrue(odd.contains("look like another") && odd.endsWith("https://exаmple.org/"))
        assertEquals("why\njavascript:x", addressText(MarkdownLink.Refused("javascript:x", "why")))
    }

    @Test
    fun onlyMarkdownFilesHaveAPreview() {
        assertTrue(hasPreview("docs/README.MD") && hasPreview("a.markdown"))
        assertFalse(hasPreview("md") || hasPreview("a.txt"))
    }
}
