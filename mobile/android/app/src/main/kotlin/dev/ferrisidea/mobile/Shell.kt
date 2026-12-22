package dev.ferrisidea.mobile

import androidx.annotation.DrawableRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.GitBranches
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.RemoteRun
import uniffi.ferris_idea_mobile.RunConfigurations

/** The tool windows of the bar at the bottom (SPEC-0382 behaviour 5). */
internal enum class Tool(val title: String, @DrawableRes val icon: Int) {
    PROJECT("Project", R.drawable.tw_project),
    SEARCH("Search", R.drawable.tw_search),
    RUN("Run", R.drawable.tw_run),
    COMMIT("Commit", R.drawable.tw_commit),
    TERMINAL("Terminal", R.drawable.tw_terminal),
    DEBUG("Debug", R.drawable.tw_debug),
}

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

    internal var tool by mutableStateOf<Tool?>(Tool.PROJECT)
        private set

    /** Tool windows opened so far: they stay alive while hidden, as a shell in Terminal must. */
    internal var used by mutableStateOf(setOf(Tool.PROJECT))
        private set

    internal var full by mutableStateOf(true)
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

    /** The configuration the header asked Run to start. */
    internal var starting by mutableStateOf<String?>(null)
    internal val problems = mutableStateMapOf<String, Int>()

    /** Leaving with unsaved changes was asked for: the header asks. */
    internal var leaving by mutableStateOf<(() -> Unit)?>(null)

    internal val tools: List<Tool>
        get() =
            if (project == null) listOf(Tool.PROJECT, Tool.SEARCH, Tool.RUN)
            else Tool.entries.filter { it != Tool.DEBUG || it in used }

    internal val branch: String?
        get() = branches?.let { b -> b.branches.firstOrNull { it.current && !it.remote }?.name ?: "(detached)" }

    internal val mayRun: Boolean
        get() = "run" in rights && configs?.trusted == true && config != null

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
        if (full) tool = null
        full = false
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
