package dev.ferrisidea.mobile

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * An editor's text on the screen and how much of it the core has. Used from the main thread only.
 *
 * `send` hands a text to the core, with the text it was typed on, and returns the text the core has
 * then, or `null` when it failed.
 * One call runs at a time, so an older text never arrives after a newer one, and a text counts as
 * handed over only once the core has it: a save that comes meanwhile waits for it.
 */
internal class TypedText(private val send: suspend (base: String, text: String) -> String?) {
    var text by mutableStateOf("")
    private var sent = ""
    private val sending = Mutex()

    /** The core does not have all of the text yet. */
    val pending: Boolean
        get() = text != sent

    /** Shows a text that came from the core. */
    fun show(now: String) {
        sent = now
        text = now
    }

    /** Hands over what was typed; `true` when the core has all of it. */
    suspend fun flush(): Boolean =
        sending.withLock {
            while (pending) {
                val typed = text
                // It ends even when the next key or the closing editor cancels the caller: the pause
                // after a key may take a text that is newer than its key.
                val now = withContext(NonCancellable) { send(sent, typed)?.also { sent = typed } } ?: return false
                if (now != typed && text == typed) show(now)
            }
            true
        }
}
