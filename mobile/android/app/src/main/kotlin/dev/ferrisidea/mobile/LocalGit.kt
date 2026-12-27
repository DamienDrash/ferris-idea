package dev.ferrisidea.mobile

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.GitOutcome
import uniffi.ferris_idea_mobile.GitTransfer
import uniffi.ferris_idea_mobile.LocalGit
import uniffi.ferris_idea_mobile.LocalGitStatus

internal fun head(s: LocalGitStatus): String = buildString {
    append(s.branch ?: "No branch (detached)")
    s.ahead?.let { if (it > 0u) append(", $it to push") }
    s.behind?.let { if (it > 0u) append(", $it to pull") }
}

/** Git of a project on the phone: the branch, the changes, commit, fetch, pull and push (behaviour 97). */
@Composable
internal fun LocalGitScreen(model: AppModel, s: Screen.Local) {
    val scope = rememberCoroutineScope()
    val shell = s.shell
    val work = remember(s.project) { GitWork() }
    var status by remember(s.project) { mutableStateOf<LocalGitStatus?>(null) }
    var repository by remember(s.project) { mutableStateOf(true) }
    var signedIn by remember(s.project) { mutableStateOf(false) }
    var chosen by remember(s.project) { mutableStateOf(emptySet<String>()) }
    var message by rememberSaveable(s.name) { mutableStateOf("") }
    // Only who writes the commits, so they need no vault.
    val settings = LocalContext.current.getSharedPreferences("git", Context.MODE_PRIVATE)
    var name by remember { mutableStateOf(settings.getString("name", "") ?: "") }
    var email by remember { mutableStateOf(settings.getString("email", "") ?: "") }
    var again by remember { mutableStateOf<() -> Unit>({}) }
    val busy = work.transfer != null

    fun git(): LocalGit = model.core.localGit(s.project, SystemTrust())
    suspend fun load() {
        try {
            withContext(Dispatchers.IO) {
                val now = if (s.project.hasRepository()) git().use { it.status() } else null
                val stored = now?.remote?.let(model.core::hasGitCredential) ?: false
                Triple(now, now != null, stored)
            }.let { (now, there, stored) ->
                status = now
                repository = there
                signedIn = stored
            }
            chosen = chosen intersect status?.files.orEmpty().map { it.path }.toSet()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            work.fail(e)
        }
    }
    fun transfer(operation: (LocalGit, GitTransfer) -> GitOutcome) {
        again = { transfer(operation) }
        scope.launch {
            work.run { handle -> git().use { operation(it, handle).output } }
            // A pull may have written them, also one that was cut off (behaviour 43).
            shell.diskChanges++
            load()
        }
    }
    val shown = shell.tool == Tool.COMMIT
    LaunchedEffect(s.project, shown) { if (shown) load() }

    ToolPage("Commit") {
        Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val now = status
            if (now == null && !repository) {
                Text("This project has no Git repository. Clone one on the start page.")
            }
            if (now != null) {
                Text(head(now), Modifier.testTag("git-branch"))
                if (now.files.isEmpty()) Text("No changes")
                for (f in now.files) {
                    CheckRow(
                        listOfNotNull(f.path, f.unstaged).joinToString("  "),
                        f.path in chosen,
                        { on -> chosen = if (on) chosen + f.path else chosen - f.path },
                        Modifier.fillMaxWidth(),
                    )
                }
                if (now.files.isNotEmpty()) {
                    @Composable
                    fun field(value: String, label: String, tag: String, set: (String) -> Unit) =
                        OutlinedTextField(
                            value,
                            set,
                            label = { Text(label) },
                            singleLine = tag != "git-message",
                            modifier = Modifier.fillMaxWidth().let { if (tag == "git-message") it.tabMoves() else it }.testTag(tag),
                        )
                    field(message, "Commit message", "git-message") { message = it }
                    field(name, "Your name", "git-name") { name = it }
                    field(email, "Your e-mail address", "git-email") { email = it }
                    Button(
                        onClick = {
                            settings.edit().putString("name", name).putString("email", email).apply()
                            val (text, paths) = message to chosen.sorted()
                            scope.launch {
                                val done = work.run { "Committed ${git().use { it.commit(text, paths, name, email) }}." }
                                if (done) message = ""
                                load()
                            }
                        },
                        modifier = Modifier.testTag("git-commit"),
                        enabled =
                            chosen.isNotEmpty() && message.isNotBlank() && name.isNotBlank() && email.isNotBlank() && !busy,
                    ) { Text("Commit") }
                }
                if (now.remote != null) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { transfer { g, t -> g.fetch(t) } }, enabled = !busy) { Text("Fetch") }
                        OutlinedButton(onClick = { transfer { g, t -> g.pull(t) } }, enabled = !busy) { Text("Pull") }
                        OutlinedButton(onClick = { transfer { g, t -> g.push(t) } }, enabled = !busy) { Text("Push") }
                    }
                }
            }
            GitWorkRows(work)
            val remote = now?.remote
            if (remote != null && signedIn) {
                TextButton(
                    enabled = !busy,
                    onClick = {
                        scope.launch {
                            model.run { model.core.forgetGitCredential(remote) }
                            load()
                        }
                    },
                ) { Text("Forget the token of this host", color = MaterialTheme.colorScheme.error) }
            }
        }
    }
    GitSignInDialog(model, work, status?.remote ?: "", again)
}

/** Runs `work` each time files may have changed on storage behind an open editor (behaviour 43). */
@Composable
internal fun FollowStorage(shell: Shell, work: suspend () -> Unit) {
    val seen = remember { shell.diskChanges }
    LaunchedEffect(shell.diskChanges) { if (shell.diskChanges != seen) work() }
}
