package dev.ferrisidea.mobile

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.GitPhase
import uniffi.ferris_idea_mobile.GitProgress
import uniffi.ferris_idea_mobile.GitTransfer
import uniffi.ferris_idea_mobile.MobileException

/** One Git operation of a project on the phone, how far it is and how it ended (SPEC-0326 v15 b. 91, 97). */
internal class GitWork {
    var transfer by mutableStateOf<GitTransfer?>(null)
        private set

    var progress by mutableStateOf<GitProgress?>(null)
        private set

    var result by mutableStateOf<String?>(null)
        private set

    var failed by mutableStateOf(false)
        private set

    /** The core's words when a host asks who is there. */
    var signIn by mutableStateOf<String?>(null)

    fun fail(e: Exception) {
        if (e is MobileException.GitSignIn) {
            signIn = describe(e)
            return
        }
        failed = true
        result = describe(e)
    }

    /** Runs `work` off the main thread; true when it was done. */
    suspend fun run(work: (GitTransfer) -> String): Boolean {
        if (transfer != null) return false
        val handle = GitTransfer()
        transfer = handle
        result = null
        failed = false
        return try {
            coroutineScope {
                val ticks = launch {
                    while (true) {
                        progress = handle.progress()
                        delay(300)
                    }
                }
                try {
                    result = withContext(Dispatchers.IO) { work(handle) }
                } finally {
                    ticks.cancel()
                }
            }
            true
        } catch (e: CancellationException) {
            // The screen is gone: nobody waits for the rest.
            handle.cancel()
            throw e
        } catch (e: Exception) {
            fail(e)
            false
        } finally {
            transfer = null
            progress = null
        }
    }
}

internal fun words(p: GitProgress): String =
    when (p.phase) {
        GitPhase.CONNECTING -> "Connecting"
        GitPhase.RECEIVING -> "Receiving, ${size(p.received)}"
        GitPhase.CHECKING -> "Checking what arrived"
        GitPhase.WRITING -> "Writing files"
        GitPhase.SENDING -> "Sending, ${size(p.sent)}"
    }

private fun size(bytes: ULong): String =
    if (bytes < 1_000_000uL) "${bytes / 1000uL} kB" else "${bytes / 1_000_000uL} MB"

/** The name a clone of `address` gets unless the person types another one. */
internal fun suggestedName(address: String): String =
    address.trimEnd('/').substringAfterLast('/').removeSuffix(".git")

/** What runs now, with Cancel, and how the last operation ended. */
@Composable
internal fun GitWorkRows(work: GitWork) {
    work.progress?.let {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(words(it), Modifier.weight(1f))
            TextButton(onClick = { work.transfer?.cancel() }) { Text("Cancel") }
        }
    }
    work.result?.let {
        Text(
            it,
            Modifier.testTag("git-result"),
            color = if (work.failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
        )
    }
}

/**
 * Signing in to a Git host (behaviour 90): the token goes from here only into the core, which keeps
 * it in the vault. No screenshot, recording or recent-apps preview shows this window, in a debug
 * build either.
 */
@Composable
internal fun GitSignInDialog(model: AppModel, work: GitWork, address: String, done: () -> Unit) {
    val why = work.signIn ?: return
    val scope = rememberCoroutineScope()
    // Not saveable: Android would write it to disk with the screen's state.
    var user by remember { mutableStateOf("") }
    var token by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    AlertDialog(
        onDismissRequest = { work.signIn = null },
        properties = DialogProperties(securePolicy = SecureFlagPolicy.SecureOn),
        title = { Text("Sign in") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(why)
                OutlinedTextField(
                    user,
                    { user = it },
                    label = { Text("User name") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
                    modifier = Modifier.testTag("git-user"),
                )
                OutlinedTextField(
                    token,
                    { token = it },
                    label = { Text("Token") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions =
                        KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password),
                    modifier = Modifier.testTag("git-token"),
                )
                Text(
                    "Kept encrypted on this phone and sent only to this host.",
                    style = MaterialTheme.typography.bodySmall,
                )
                problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            TextButton(
                enabled = user.isNotBlank() && token.isNotBlank(),
                onClick = {
                    val typed = token
                    token = ""
                    scope.launch {
                        try {
                            withContext(Dispatchers.IO) { model.core.saveGitCredential(address, user, typed) }
                            work.signIn = null
                            done()
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: Exception) {
                            problem = describe(e)
                        }
                    }
                },
            ) { Text("Sign in") }
        },
        dismissButton = { TextButton(onClick = { work.signIn = null }) { Text("Cancel") } },
    )
}

/** Clone on the start screen (behaviour 92). */
@Composable
internal fun CloneButton(model: AppModel) {
    var open by rememberSaveable { mutableStateOf(false) }
    TextButton(onClick = { open = true }, Modifier.testTag("clone")) { Text("Clone a repository") }
    if (open) CloneDialog(model) { open = false }
}

@Composable
private fun CloneDialog(model: AppModel, close: () -> Unit) {
    val scope = rememberCoroutineScope()
    val work = remember { GitWork() }
    var address by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    val busy = work.transfer != null
    fun clone() {
        scope.launch {
            val done = work.run { transfer ->
                model.core.cloneLocalProject(model.projectsFolder, name, address, SystemTrust(), transfer)
                "Cloned."
            }
            if (!done) return@launch
            // Last: it ends this dialog and its scope with it.
            model.refreshLocal()
            model.openLocal(name)
        }
    }
    AlertDialog(
        onDismissRequest = { if (!busy) close() },
        title = { Text("Clone") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    address,
                    {
                        if (name.isEmpty() || name == suggestedName(address)) name = suggestedName(it)
                        address = it
                    },
                    label = { Text("https://example.com/project.git") },
                    singleLine = true,
                    enabled = !busy,
                    keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri),
                    modifier = Modifier.testTag("clone-address"),
                )
                OutlinedTextField(
                    name,
                    { name = it },
                    label = { Text("Project name") },
                    singleLine = true,
                    enabled = !busy,
                    keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
                    modifier = Modifier.testTag("clone-name"),
                )
                GitWorkRows(work)
            }
        },
        confirmButton = {
            TextButton(onClick = ::clone, enabled = address.isNotEmpty() && name.isNotEmpty() && !busy) {
                Text("Clone")
            }
        },
        dismissButton = { TextButton(onClick = close, enabled = !busy) { Text("Close") } },
    )
    GitSignInDialog(model, work, address, ::clone)
}
