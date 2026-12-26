package dev.ferrisidea.mobile

import androidx.annotation.DrawableRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.AgentState
import uniffi.ferris_idea_mobile.GitBranches
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.RemoteRun
import uniffi.ferris_idea_mobile.RunConfigurations
import uniffi.ferris_idea_mobile.RunningKind
import uniffi.ferris_idea_mobile.RunningWork
import uniffi.ferris_idea_mobile.TerminalKey

/** The tool windows (SPEC-0382 behaviours 5 and 51). */
internal enum class Tool(val title: String, @DrawableRes val icon: Int) {
    PROJECT("Project", R.drawable.tw_project),
    SEARCH("Search", R.drawable.tw_search),
    RUN("Run", R.drawable.tw_run),
    COMMIT("Commit", R.drawable.tw_commit),
    TERMINAL("Terminal", R.drawable.tw_terminal),
    AGENTS("Agents", R.drawable.tw_agents),
    DEBUG("Debug", R.drawable.tw_debug),
}

/** Something that runs, the tool window that shows it, since when, and how to stop it (behaviour 20). */
internal data class Running(
    val name: String,
    val tool: Tool,
    val since: Long?,
    /** The host's name for it. */
    val id: String? = null,
    /** Who of the project's room started it; `null` for this device's own. */
    val by: String? = null,
    val stop: (() -> Unit)?,
) {
    /** The Stop key of the bars ends it without asking: a run or debug session of this device. */
    val byKey: Boolean
        get() = stop != null && by == null && tool != Tool.TERMINAL

    fun same(other: Running) = tool == other.tool && id == other.id
}

/** One the host listed, with Stop only where the host says that this device may end it. */
internal fun listed(one: RunningWork, project: RemoteProject?, now: Long = System.currentTimeMillis(), folder: String = "."): Running {
    val tool =
        when (one.kind) {
            RunningKind.RUN -> Tool.RUN
            RunningKind.DEBUG -> Tool.DEBUG
            RunningKind.TERMINAL -> Tool.TERMINAL
        }
    return Running(
        if (tool != Tool.TERMINAL) one.name else if (one.name == ".") folder else one.name.substringAfterLast('/'),
        tool,
        one.seconds?.let { now - it.toLong() * 1000 },
        one.id,
        if (one.own) null else one.by ?: "someone else",
        if (one.canStop) ({ project?.stopRunning(one.kind, one.id) }) else null,
    )
}

/** What the bars can ask of an open file's editor. The names in `more` are the entries of its menu. */
internal class FileActions(
    val step: ((undo: Boolean) -> Unit)?,
    val more: List<Pair<String, () -> Unit>>,
    val code: CodeHandle,
)

internal data class OpenFile(val path: String, val line: UInt? = null) {
    val name: String
        get() = path.substringAfterLast('/')
}

/** What a project's screen shows: open files, the tool window, the branch and the run. */
class Shell(
    /** `null` for a project on the phone. */
    internal val project: RemoteProject?,
    val name: String,
    internal val address: String = "",
    internal val rights: Set<String> = emptySet(),
) {
    internal val host = address.substringBeforeLast(':')

    /** The agents of the project; they run on a host only. */
    internal val agents = project?.let { AgentBoard(HostAgents(it)) }

    internal var tool by mutableStateOf<Tool?>(Tool.PROJECT)
        private set

    /** Tool windows opened so far: they stay alive while hidden, as a shell in Terminal must. */
    internal var used by mutableStateOf(setOf(Tool.PROJECT))
        private set

    /** A phone upright: the open tool window has the whole height, not half of it. */
    internal var full by mutableStateOf(true)

    /** Turned, on a foldable or a tablet: the open tool window has the code's place too. */
    private var wide by mutableStateOf(false)

    /** The window is that of a phone upright, and the open tool window leaves no code. */
    internal var upright by mutableStateOf(true)
    internal var covered by mutableStateOf(false)

    /** The window is a turned phone: no row of the screen to spare. */
    internal var short by mutableStateOf(false)

    /** The width the open tool window was dragged to beside the code, in dp. */
    internal var toolWidth by mutableStateOf<Double?>(null)
    internal var dragging by mutableStateOf(false)

    /** The keyboard is open; the tool window has a title row, clear of the state cell by `titleEnd` dp. */
    internal var typing by mutableStateOf(false)
    internal var titled by mutableStateOf(true)
    internal var titleEnd by mutableStateOf(0.0)

    internal var whole: Boolean
        get() = if (upright) full else wide
        set(on) = if (upright) full = on else wide = on

    /** What the bars can ask of each open editor, and where its caret is. */
    internal val actions = mutableStateMapOf<String, FileActions>()
    internal val carets = mutableStateMapOf<String, String>()

    /** The keys of the terminal, while a shell is open. */
    internal var terminalKey by mutableStateOf<((TerminalKey) -> Unit)?>(null)
    internal val files = mutableStateListOf<OpenFile>()
    internal var selected by mutableStateOf<String?>(null)
    internal var modified by mutableStateOf(emptySet<String>())
        private set

    /** A modified file whose tab was closed: its editor asks. */
    internal var closing by mutableStateOf<String?>(null)

    /** The way from the project's root to the folder Project shows. */
    internal var folders by mutableStateOf(listOf(if (project == null) "" else "."))
    internal var branches by mutableStateOf<GitBranches?>(null)
    internal var configs by mutableStateOf<RunConfigurations?>(null)
    internal var config by mutableStateOf<String?>(null)
    internal var run by mutableStateOf<RemoteRun?>(null)

    /** The configuration the Run key asked to start, and the one to start once the present run ended. */
    internal var starting by mutableStateOf<String?>(null)
    internal var again: String? = null

    /** The run and the debug session of this device, for the state cell and Stop. */
    private var ownRun by mutableStateOf<Running?>(null)
    private var ownDebug by mutableStateOf<Running?>(null)
    internal var runs: Running?
        get() = ownRun
        set(now) {
            ownRun?.takeIf { now == null || !it.same(now) }?.let { ended += it }
            ownRun = now
        }

    internal var debugging: Running?
        get() = ownDebug
        set(now) {
            ownDebug?.takeIf { now == null || !it.same(now) }?.let { ended += it }
            ownDebug = now
        }

    /** What ended here: an answer of the host that is still under way may name it once more. */
    private val ended = mutableListOf<Running>()

    /** What the host listed last: also programs in terminals and what the project's room shares. */
    internal var listed by mutableStateOf(emptyList<Running>())

    /** Asks the host what runs. Without an answer nothing is claimed to run. */
    internal suspend fun countRunning() {
        val project = project ?: return
        val all = withContext(Dispatchers.IO) { runCatching { project.running() }.getOrDefault(emptyList()) }
        listed = all.map { listed(it, project, folder = name) }
    }

    internal val problems = mutableStateMapOf<String, Int>()

    /** Counts the times files may have changed on storage behind their editors. */
    internal var diskChanges by mutableIntStateOf(0)

    /** Leaving with unsaved changes was asked for: the header asks. */
    internal var leaving by mutableStateOf<(() -> Unit)?>(null)

    /** What runs (SPEC-0382 behaviour 20), known at once for this device's run and debug session, then what else the host listed, then the agents at work. */
    internal val running: List<Running>
        get() =
            listOfNotNull(runs, debugging).let { known -> known + listed.filter { one -> (known + ended).none(one::same) } } +
                agents?.overview?.agents.orEmpty()
                    .filter { it.state == AgentState.WORKING }
                    .map { Running(it.name, Tool.AGENTS, null, stop = null) }

    internal val branch: String?
        get() = branches?.let { b -> b.branches.firstOrNull { it.current && !it.remote }?.name ?: "(detached)" }

    /** Why the chosen configuration cannot start; `null` when it can. */
    internal val runRefusal: String?
        get() =
            when {
                "run" !in rights ->
                    "This device may not run anything: it needs the right “run”, which is given on the computer."
                configs?.trusted == false ->
                    "The host does not trust this project, so it runs none of its code. Trust it on the computer."
                config == null -> "The project has no run configuration. Add one on the computer."
                else -> null
            }

    /** The Run key: starts the chosen configuration, after the present run if `again`. */
    internal fun start() {
        starting = config
        show(Tool.RUN)
    }

    internal fun show(tool: Tool) {
        used = used + tool
        this.tool = tool
    }

    /** The button in the bar: opens the tool window, or closes the open one. */
    internal fun toggle(tool: Tool) = if (this.tool == tool) hide() else show(tool)

    internal fun hide() {
        tool = null
    }

    /** Opens a file in a tab, or selects its tab. A tool window at full height gives way. */
    internal fun open(path: String, line: UInt? = null) {
        val at = files.indexOfFirst { it.path == path }
        if (at < 0) files.add(OpenFile(path, line)) else files[at] = OpenFile(path, line)
        selected = path
        if (whole || covered) tool = null
        full = false
        wide = false
    }

    /** A tab's cross: a modified file is asked about first. */
    internal fun askClose(path: String) {
        selected = path
        if (path in modified) closing = path else close(path)
    }

    internal fun mark(path: String, modified: Boolean) {
        this.modified = if (modified) this.modified + path else this.modified - path
    }

    internal fun close(path: String) {
        val at = files.indexOfFirst { it.path == path }
        if (at < 0) return
        files.removeAt(at)
        modified = modified - path
        problems.remove(path)
        carets.remove(path)
        if (closing == path) closing = null
        if (selected == path) selected = files.getOrNull(minOf(at, files.size - 1))?.path
    }

    /** Leaves the project, after a question when files have unsaved changes. */
    internal fun leave(go: () -> Unit) {
        if (modified.isEmpty()) go() else leaving = go
    }

    /** One step of the back gesture: up the folders, else to Project; `false` at its root. */
    internal fun back(): Boolean {
        when {
            tool == Tool.AGENTS && agents?.back() == true -> {}
            tool != Tool.PROJECT -> show(Tool.PROJECT)
            folders.size > 1 -> folders = folders.dropLast(1)
            else -> return false
        }
        return true
    }

    /** Branches and run configurations for the header; a folder without Git has no branch widget. */
    internal suspend fun load() {
        val project = project ?: return
        withContext(Dispatchers.IO) { runCatching { project.gitBranches() } }.onSuccess { branches = it }
        withContext(Dispatchers.IO) { runCatching { project.runConfigurations() } }.onSuccess { configs = it }
        if (config == null) config = configs?.names?.firstOrNull()
    }
}
