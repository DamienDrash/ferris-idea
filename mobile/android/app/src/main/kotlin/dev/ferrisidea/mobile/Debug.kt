package dev.ferrisidea.mobile

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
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
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.Breakpoint
import uniffi.ferris_idea_mobile.DebugState
import uniffi.ferris_idea_mobile.MobileException
import uniffi.ferris_idea_mobile.RemoteDebug
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.RunConfigurations
import uniffi.ferris_idea_mobile.Scope
import uniffi.ferris_idea_mobile.Variable

/** Debugging a run configuration on the host (SPEC-0326 v5 behaviours 34 to 37 and 39). */
@Composable
internal fun DebugScreen(model: AppModel, shell: Shell, project: RemoteProject) {
    val scope = rememberCoroutineScope()
    var configs by remember(project) { mutableStateOf<RunConfigurations?>(null) }
    var mayDebug by remember(project) { mutableStateOf(false) }
    var file by remember(project) { mutableStateOf("") }
    var lines by remember(project) { mutableStateOf("") }
    var debug by remember(project) { mutableStateOf<RemoteDebug?>(null) }
    var state by remember(project) { mutableStateOf<DebugState?>(null) }
    var output by remember(project) { mutableStateOf("") }
    var scopes by remember(project) { mutableStateOf<List<Scope>>(emptyList()) }
    LaunchedEffect(project) {
        mayDebug = withContext(Dispatchers.IO) { project.rights().contains("debug") }
        configs = model.run { project.runConfigurations() }
    }
    suspend fun show(frame: Long) {
        val d = debug ?: return
        scopes = model.run { d.variables(frame) } ?: emptyList()
    }
    // Follows the session; a lost connection reconnects and goes on (behaviour 37).
    LaunchedEffect(debug) {
        val d = debug ?: return@LaunchedEffect
        while (true) {
            try {
                val u = withContext(Dispatchers.IO) { d.state(500u) }
                output = (output + u.output).takeLast(1 shl 20)
                if (u.state != state) {
                    state = u.state
                    scopes = emptyList()
                    (u.state as? DebugState.Stopped)?.frames?.firstOrNull()?.let { show(it.id) }
                }
                if (u.state is DebugState.Ended) {
                    shell.debugging = null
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
    ToolPage("Debug") {
        val d = debug
        if (d == null) {
            OutlinedTextField(
                value = file,
                onValueChange = { file = it },
                singleLine = true,
                label = { Text("File in the project, e.g. src/main.py") },
                keyboardOptions =
                    KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false),
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            )
            OutlinedTextField(
                value = lines,
                onValueChange = { lines = it },
                singleLine = true,
                label = { Text("Breakpoint lines, e.g. 12, 30") },
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            )
            if (!mayDebug) Text("The host did not grant this device `debug`.", Modifier.padding(16.dp))
            configs?.names?.forEach { name ->
                TextButton(
                    enabled = mayDebug && !model.busy,
                    onClick = {
                        val marks =
                            if (file.isBlank()) emptyList()
                            else lines.split(',', ' ').mapNotNull { it.trim().toUIntOrNull() }
                                .map { Breakpoint(file.trim(), it) }
                        scope.launch {
                            val started = model.run { project.startDebug(name, marks) } ?: return@launch
                            output = ""
                            scopes = emptyList()
                            state = DebugState.Starting
                            debug = started
                            shell.debugging = Running(name, Tool.DEBUG, System.currentTimeMillis(), started.id()) { started.stop() }
                        }
                    },
                ) { Text("Debug $name") }
            }
            return@ToolPage
        }
        val s = state
        val stopped = s is DebugState.Stopped
        val ended = s is DebugState.Ended
        Text(
            when (s) {
                is DebugState.Stopped -> "Stopped: ${s.text ?: s.reason}"
                is DebugState.Ended -> s.reason ?: s.exitCode?.let { "Ended with $it" } ?: "Ended"
                DebugState.Running -> "Running"
                else -> "Starting"
            },
            style = MaterialTheme.typography.titleSmall,
            modifier = Modifier.padding(16.dp).testTag("debug-state"),
        )
        Row(Modifier.padding(horizontal = 8.dp)) {
            TextButton(enabled = stopped, onClick = { scope.launch { model.run { d.resume() } } }) { Text("Continue") }
            TextButton(enabled = stopped, onClick = { scope.launch { model.run { d.stepOver() } } }) { Text("Over") }
            TextButton(enabled = stopped, onClick = { scope.launch { model.run { d.stepInto() } } }) { Text("Into") }
            TextButton(enabled = stopped, onClick = { scope.launch { model.run { d.stepOut() } } }) { Text("Out") }
        }
        Row(Modifier.padding(horizontal = 8.dp)) {
            TextButton(enabled = !stopped && !ended, onClick = { scope.launch { model.run { d.pause() } } }) {
                Text("Pause")
            }
            if (ended) {
                TextButton(onClick = { debug = null; state = null }) { Text("Close") }
            } else {
                TextButton(onClick = { scope.launch { model.run { d.stop() } } }) { Text("Stop") }
            }
        }
        if (s is DebugState.Stopped) {
            Text("Stack", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(16.dp))
            for (f in s.frames) {
                Column(Modifier.fillMaxWidth().clickable { scope.launch { show(f.id) } }.padding(horizontal = 16.dp, vertical = 4.dp)) {
                    Text(f.name, fontFamily = Mono)
                    Text("${f.path ?: f.hostPath ?: "?"}:${f.line}", style = MaterialTheme.typography.bodySmall)
                }
            }
            for (sc in scopes) {
                Text(sc.name, style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(16.dp))
                for (v in sc.variables) VariableItem(model, d, v, 0)
            }
        }
        if (output.isNotEmpty()) {
            Text("Output", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(16.dp))
            Text(output, fontFamily = Mono, style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(horizontal = 16.dp))
        }
    }
}

@Composable
private fun VariableItem(model: AppModel, debug: RemoteDebug, v: Variable, depth: Int) {
    val scope = rememberCoroutineScope()
    var members by remember(v) { mutableStateOf<List<Variable>?>(null) }
    Column(
        Modifier.fillMaxWidth()
            .clickable(enabled = v.reference > 0) {
                if (members != null) members = null
                else scope.launch { members = model.run { debug.children(v.reference) } ?: emptyList() }
            }
            .padding(start = (16 + depth * 12).dp, end = 16.dp, top = 2.dp, bottom = 2.dp),
    ) {
        Text(
            (if (v.reference > 0) (if (members == null) "▸ " else "▾ ") else "") + v.name +
                (v.typeName?.let { "  $it" } ?: ""),
            fontFamily = Mono,
        )
        Text(v.value, fontFamily = Mono, style = MaterialTheme.typography.bodySmall, maxLines = 4)
    }
    members?.forEach { VariableItem(model, debug, it, depth + 1) }
}
