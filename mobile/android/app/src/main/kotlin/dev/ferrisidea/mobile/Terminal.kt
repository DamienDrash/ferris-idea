package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.MobileException
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.RemoteTerminal
import uniffi.ferris_idea_mobile.TerminalKey
import uniffi.ferris_idea_mobile.TestReport
import uniffi.ferris_idea_mobile.TestStatus

/** The project's shell on the host: its text stays after it has ended, and another one can follow. */
internal class HostShell<T : Any> {
    var terminal by mutableStateOf<T?>(null)
        private set

    var text by mutableStateOf("")
    var line by mutableStateOf("")

    /** How the shell ended; `null` while it runs. */
    var ended by mutableStateOf<String?>(null)

    /** No shell runs here, so one can be opened. */
    val free: Boolean
        get() = terminal == null || ended != null

    /** Shows the shell just opened; without one (`null`: the host refused) all stays as it is. */
    fun opened(new: T?) {
        terminal = new ?: return
        text = ""
        line = ""
        ended = null
    }
}

/** A shell on the host (SPEC-0326 v5 behaviours 29, 30 and 39). */
@Composable
internal fun TerminalScreen(model: AppModel, shell: Shell, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    val host = remember(project) { HostShell<RemoteTerminal>() }
    val ended = host.ended
    var mayRun by remember(project) { mutableStateOf(false) }
    LaunchedEffect(project) { mayRun = withContext(Dispatchers.IO) { project.rights().contains("run") } }
    // Reads until the shell ends; a lost connection reconnects and goes on (behaviour 30).
    LaunchedEffect(host.terminal) {
        val t = host.terminal ?: return@LaunchedEffect
        while (true) {
            try {
                val out = withContext(Dispatchers.IO) { t.read(500u) }
                out.text?.let { host.text = it }
                if (out.ended) {
                    host.ended = out.reason ?: out.exitCode?.let { "The shell exited with $it." } ?: "The shell ended."
                    break
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: MobileException.Disconnected) {
                model.reconnect()
                delay(1000)
            } catch (e: Exception) {
                model.error = describe(e)
                delay(1000)
            }
        }
    }
    Column(Modifier.fillMaxSize()) {
        Title("Terminal")
        val t = host.terminal
        val open: @Composable () -> Unit = {
            TextButton(
                enabled = mayRun && !model.busy,
                onClick = { scope.launch { host.opened(model.run { project.openTerminal(60u, 40u) }) } },
                modifier = Modifier.testTag("terminal-open"),
            ) { Text("Open a terminal on the host") }
        }
        if (t == null) {
            open()
            if (!mayRun) Text("The host did not grant this device `run`.", Modifier.padding(16.dp))
            return@Column
        }
        val scroll = rememberScrollState()
        LaunchedEffect(host.text) { scroll.scrollTo(scroll.maxValue) }
        // SelectionContainer does not hand a weight on: without the box it takes the whole window and the
        // keys and the field below lie outside it.
        Box(Modifier.weight(1f)) {
            SelectionContainer {
                Text(
                    host.text,
                    fontFamily = Mono,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.fillMaxSize().verticalScroll(scroll).padding(8.dp).testTag("terminal-text"),
                )
            }
        }
        ended?.let { Text(it, Modifier.padding(8.dp)) }
        val press = { key: TerminalKey -> scope.launch { model.run { t.key(key) } }; Unit }
        DisposableEffect(t, ended) {
            shell.terminalKey = press.takeIf { ended == null }
            onDispose { shell.terminalKey = null }
        }
        if (host.free) return@Column open()
        // While typing the frame's key row has them, above the keyboard.
        if (!shell.typing) Row(Modifier.horizontalScroll(rememberScrollState())) {
            for ((key, label) in TERMINAL_KEYS) {
                TextButton(onClick = { press(key) }) { Text(label) }
            }
            TextButton(onClick = { scope.launch { model.run { t.closeShell() } } }) { Text("Close") }
        }
        OutlinedTextField(
            value = host.line,
            onValueChange = { host.line = it },
            singleLine = true,
            label = { Text("Command") },
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = Mono),
            keyboardOptions =
                KeyboardOptions(
                    capitalization = KeyboardCapitalization.None,
                    autoCorrectEnabled = false,
                    imeAction = ImeAction.Send,
                ),
            keyboardActions =
                KeyboardActions(onSend = {
                    val typed = host.line
                    host.line = ""
                    scope.launch {
                        model.run {
                            t.write(typed)
                            t.key(TerminalKey.ENTER)
                        }
                    }
                }),
            modifier = Modifier.fillMaxWidth().padding(8.dp).testTag("terminal-input"),
        )
    }
}

/** A finished test run's results, failed tests first (v5 behaviour 39). */
@Composable
internal fun TestReportList(report: TestReport) {
    val c = report.counts
    Text(
        "Tests: ${c.passed} passed, ${c.failed} failed, ${c.errors} errors, ${c.skipped} skipped",
        style = MaterialTheme.typography.titleSmall,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
    )
    val bad = report.tests.filter { it.status == TestStatus.FAILED || it.status == TestStatus.ERROR }
    val ordered = bad + report.tests.filter { it.status != TestStatus.FAILED && it.status != TestStatus.ERROR }
    for (t in ordered) {
        var open by remember(t) { mutableStateOf(false) }
        Column(Modifier.fillMaxWidth().clickable { open = !open }.padding(horizontal = 16.dp, vertical = 4.dp)) {
            val mark =
                when (t.status) {
                    TestStatus.PASSED -> "✓"
                    TestStatus.FAILED -> "✗"
                    TestStatus.ERROR -> "!"
                    TestStatus.SKIPPED -> "–"
                }
            Text("$mark ${t.name}", fontFamily = Mono)
            if (t.suite.isNotEmpty()) Text(t.suite, style = MaterialTheme.typography.bodySmall)
            if (open) {
                t.message?.let {
                    Text(it, fontFamily = Mono, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
    if (report.truncated) Text("Only the first 2000 tests are listed.", Modifier.padding(16.dp))
}
