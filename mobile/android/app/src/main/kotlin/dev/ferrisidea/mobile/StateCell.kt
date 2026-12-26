package dev.ferrisidea.mobile

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.provider.Settings
import android.text.format.DateFormat
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.util.Date
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.ferris_idea_mobile.ControlPlace
import uniffi.ferris_idea_mobile.FrameRect

/** What the state cell says to TalkBack: what runs, then the problems of the open file. */
internal fun stateName(running: Int, problems: Int): String =
    listOf(
            if (running == 0) "Nothing runs" else "$running running",
            when (problems) {
                0 -> "no problems"
                1 -> "1 problem"
                else -> "$problems problems"
            },
        )
        .joinToString(", ")

/**
 * What runs and the open file's problems, always on screen in the same place and width (SPEC-0382
 * behaviour 20). One finger wide it shows the more urgent of the two: the problems.
 */
@Composable
internal fun StateCell(model: AppModel, shell: Shell, place: ControlPlace, row: Double) {
    var open by remember { mutableStateOf(false) }
    val running = shell.running.size
    val problems = shell.problems[shell.selected] ?: 0
    val narrow = place.touch.width < 1.5 * row
    Key(place, stateName(running, problems), {}, tag = "state") { open = true }
    Row(
        Modifier.at(place.touch).clearAndSetSemantics {},
        Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        if (running > 0 && !(narrow && problems > 0)) {
            if (moves()) CircularProgressIndicator(Modifier.size(12.dp), color = Theme.colours.success, strokeWidth = 2.dp)
            else if (!narrow) Text("runs", style = MaterialTheme.typography.bodySmall)
            Text("$running", style = MaterialTheme.typography.bodySmall, maxLines = 1)
        }
        if (problems > 0 || running == 0 || !narrow) {
            Icon(if (problems > 0) R.drawable.problem_warning else R.drawable.test_passed, size = 14.dp)
            if (problems > 0) Text("$problems", style = MaterialTheme.typography.bodySmall, maxLines = 1)
        }
    }
    if (open) StateSheet(model, shell) { open = false }
}

/** The person has not switched off animations. */
@Composable
private fun moves(): Boolean {
    val resolver = LocalContext.current.contentResolver
    return remember { Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0f }
}

/** What runs, each with its way there and Stop, then the problems. */
@Composable
private fun StateSheet(model: AppModel, shell: Shell, close: () -> Unit) {
    val scope = rememberCoroutineScope()
    val problems = shell.problems[shell.selected] ?: 0
    LaunchedEffect(shell) {
        while (true) {
            shell.countRunning()
            delay(2_000)
        }
    }
    AlertDialog(
        onDismissRequest = close,
        title = { Text("What runs") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                val running = shell.running
                if (running.isEmpty()) Text("Nothing runs here, and no agent works.")
                for (r in running) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(r.name)
                            val since = r.since?.let { ", since ${DateFormat.getTimeFormat(LocalContext.current).format(Date(it))}" }
                            Text(r.tool.title + r.by?.let { ", by $it" }.orEmpty() + since.orEmpty(), color = Theme.colours.textMuted, style = MaterialTheme.typography.bodySmall)
                        }
                        // A terminal ends with its shell, not only the program in it.
                        val word = if (r.tool == Tool.TERMINAL) "Close" else "Stop"
                        r.stop?.let { stop ->
                            TextButton(
                                { scope.launch { model.run { stop() } } },
                                Modifier.semantics { contentDescription = "$word ${r.name}" },
                            ) { Text(word) }
                        }
                        // The tool windows show this device's own work.
                        if (r.by == null) {
                            TextButton(
                                { close(); shell.show(r.tool) },
                                Modifier.semantics { contentDescription = "Show ${r.name}" },
                            ) { Text("Show") }
                        }
                    }
                }
                shell.selected?.let { path ->
                    Text("Problems", style = MaterialTheme.typography.titleSmall)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("${path.substringAfterLast('/')}: ${if (problems == 0) "none" else "$problems"}", Modifier.weight(1f))
                        shell.actions[path]?.more?.firstOrNull { it.first == PROBLEMS }?.let { (_, show) ->
                            TextButton({ close(); show() }) { Text("Show") }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(close) { Text("Done") } },
    )
}

/** Time and battery, in the turned phone's free rail: the system shows neither there (behaviour 51). */
@Composable
internal fun Clock(area: FrameRect) {
    val context = LocalContext.current
    var now by remember { mutableStateOf(DateFormat.getTimeFormat(context).format(Date())) }
    var battery by remember { mutableStateOf<Int?>(null) }
    DisposableEffect(context) {
        val receiver =
            object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent) {
                    now = DateFormat.getTimeFormat(context).format(Date())
                    val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
                    val most = intent.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
                    if (level >= 0 && most > 0) battery = level * 100 / most
                }
            }
        val events = IntentFilter(Intent.ACTION_BATTERY_CHANGED)
        for (tick in listOf(Intent.ACTION_TIME_TICK, Intent.ACTION_TIME_CHANGED, Intent.ACTION_TIMEZONE_CHANGED)) events.addAction(tick)
        context.registerReceiver(receiver, events)
        onDispose { context.unregisterReceiver(receiver) }
    }
    Column(Modifier.at(area), Arrangement.Center, Alignment.CenterHorizontally) {
        val small = MaterialTheme.typography.labelSmall
        Text(now.substringBefore(' '), color = Theme.colours.textMuted, style = small, maxLines = 1, softWrap = false)
        battery?.let { Text("$it %", color = Theme.colours.textMuted, style = small, maxLines = 1, softWrap = false) }
    }
}
