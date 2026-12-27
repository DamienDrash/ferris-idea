package dev.ferrisidea.mobile

import kotlinx.coroutines.CancellationException
import uniffi.ferris_idea_mobile.RunOutput

/** What the Run tool window says of a run whose connection broke (SPEC-0326 behaviour 82). */
internal const val RUN_LOST = "running on the host; connecting again…"

/**
 * Follows a run to its end and returns how it ended. Without a connection it goes on on the host, so
 * its output is asked for again after each `reconnect`, which gets the seconds to wait after it, more
 * each time; `show` gets the new text and the state.
 */
internal suspend fun followRun(
    read: suspend () -> RunOutput,
    reconnect: suspend (pause: Long) -> Unit,
    show: (text: String, state: String) -> Unit,
): String {
    var pause = 1L
    while (true) {
        val now =
            try {
                read()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                return "cannot be followed: ${describe(e)}"
            }
        val end = if (now.finished) now.exitCode?.let { "exited with $it" } ?: "ended" else null
        show(now.stdout + now.stderr, end ?: if (now.lost) RUN_LOST else "running")
        if (end != null) return end
        if (now.lost) {
            reconnect(pause)
            pause = minOf(pause * 2, 16)
        } else {
            pause = 1
        }
    }
}
