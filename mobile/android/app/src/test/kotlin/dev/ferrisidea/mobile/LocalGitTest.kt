package dev.ferrisidea.mobile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ferris_idea_mobile.GitPhase
import uniffi.ferris_idea_mobile.GitProgress
import uniffi.ferris_idea_mobile.LocalGitStatus
import uniffi.ferris_idea_mobile.MobileException

/** What the Git screen of a local project says (SPEC-0326 v15.2 behaviour 97). */
class LocalGitTest {
    @Test
    fun theHeadNamesTheBranchAndWhatIsToSend() {
        val status = LocalGitStatus("main", null, emptyList(), null, 2u, 1u)
        assertEquals("main, 2 to push, 1 to pull", head(status))
        assertEquals("main", head(status.copy(ahead = 0u, behind = null)))
        assertEquals("No branch (detached)", head(status.copy(branch = null, ahead = null, behind = null)))
    }

    @Test
    fun aCloneIsNamedLikeItsRepository() {
        assertEquals("demo", suggestedName("https://example.com/a/demo.git"))
        assertEquals("demo", suggestedName("https://example.com/a/demo/"))
        assertEquals("", suggestedName(""))
    }

    @Test
    fun theProgressNamesThePhaseAndTheBytes() {
        assertEquals("Receiving, 12 kB", words(GitProgress(GitPhase.RECEIVING, 12_345uL, 0uL)))
        assertEquals("Sending, 3 MB", words(GitProgress(GitPhase.SENDING, 0uL, 3_400_000uL)))
        assertEquals("Checking what arrived", words(GitProgress(GitPhase.CHECKING, 1uL, 0uL)))
    }

    @Test
    fun aHostThatAsksWhoIsThereIsNoFailure() {
        val work = GitWork()
        work.fail(MobileException.GitSignIn("who are you"))
        assertTrue(work.signIn!!.contains("who are you"))
        assertEquals(null, work.result)
        assertEquals(false, work.failed)
        work.fail(MobileException.Git("not today"))
        assertTrue(work.result!!.contains("not today"))
        assertTrue(work.failed)
    }
}
