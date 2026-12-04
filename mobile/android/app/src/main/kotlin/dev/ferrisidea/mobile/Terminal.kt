package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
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

private val KEYS =
    listOf(
        TerminalKey.TAB to "Tab",
        TerminalKey.INTERRUPT to "^C",
        TerminalKey.END_OF_INPUT to "^D",
        TerminalKey.ESCAPE to "Esc",
        TerminalKey.UP to "↑",
        TerminalKey.DOWN to "↓",
        TerminalKey.LEFT to "←",
        TerminalKey.RIGHT to "→",
    )

/** A shell on the host (SPEC-0326 v5 behaviours 29, 30 and 39). */
@Composable
internal fun TerminalScreen(model: AppModel, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    var terminal by remember(project) { mutableStateOf<RemoteTerminal?>(null) }
    var text by remember(project) { mutableStateOf("") }
    var line by remember(project) { mutableStateOf("") }
    var ended by remember(project) { mutableStateOf<String?>(null) }
    var mayRun by remember(project) { mutableStateOf(false) }
    LaunchedEffect(project) { mayRun = withContext(Dispatchers.IO) { project.rights().contains("run") } }
    // Reads until the shell ends; a lost connection reconnects and goes on (behaviour 30).
    LaunchedEffect(terminal) {
        val t = terminal ?: return@LaunchedEffect
        while (true) {
            try {
                val out = withContext(Dispatchers.IO) { t.read(500u) }
                out.text?.let { text = it }
                if (out.ended) {
                    ended = out.reason ?: out.exitCode?.let { "The shell exited with $it." } ?: "The shell ended."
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
        ErrorText(model)
        val t = terminal
        if (t == null) {
            TextButton(
                enabled = mayRun && !model.busy,
                onClick = {
                    scope.launch {
                        terminal = model.run { project.openTerminal(60u, 40u) }
                        text = ""
                        ended = null
                    }
                },
                modifier = Modifier.testTag("terminal-open"),
            ) { Text("Open a terminal on the host") }
            if (!mayRun) Text("The host did not grant this device `run`.", Modifier.padding(16.dp))
            return@Column
        }
        val scroll = rememberScrollState()
        LaunchedEffect(text) { scroll.scrollTo(scroll.maxValue) }
        SelectionContainer(Modifier.weight(1f)) {
            Text(
                text,
                fontFamily = FontFamily.Monospace,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.fillMaxSize().verticalScroll(scroll).padding(8.dp).testTag("terminal-text"),
            )
        }
        ended?.let { Text(it, Modifier.padding(8.dp)) }
        Row(Modifier.horizontalScroll(rememberScrollState())) {
            for ((key, label) in KEYS) {
                TextButton(onClick = { scope.launch { model.run { t.key(key) } } }) { Text(label) }
            }
            TextButton(onClick = { scope.launch { model.run { t.closeShell() } } }) { Text("Close") }
        }
        OutlinedTextField(
            value = line,
            onValueChange = { line = it },
            enabled = ended == null,
            singleLine = true,
            label = { Text("Command") },
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
            keyboardOptions =
                KeyboardOptions(
                    capitalization = KeyboardCapitalization.None,
                    autoCorrectEnabled = false,
                    imeAction = ImeAction.Send,
                ),
            keyboardActions =
                KeyboardActions(onSend = {
                    val typed = line
                    line = ""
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
            Text("$mark ${t.name}", fontFamily = FontFamily.Monospace)
            if (t.suite.isNotEmpty()) Text(t.suite, style = MaterialTheme.typography.bodySmall)
            if (open) {
                t.message?.let {
                    Text(it, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
    if (report.truncated) Text("Only the first 2000 tests are listed.", Modifier.padding(16.dp))
}
