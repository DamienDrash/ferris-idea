package dev.ferrisidea.mobile

import android.app.Application
import android.os.Build
import android.provider.Settings
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import uniffi.ferris_idea_mobile.LocalProject
import uniffi.ferris_idea_mobile.MobileCore
import uniffi.ferris_idea_mobile.PairedHostInfo
import uniffi.ferris_idea_mobile.PairingInProgress
import uniffi.ferris_idea_mobile.Reconnection
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.VaultException
import uniffi.ferris_idea_mobile.createLocalProject
import uniffi.ferris_idea_mobile.localProjectNameProblem
import uniffi.ferris_idea_mobile.localProjects
import uniffi.ferris_idea_mobile.openNamedLocalProject
import uniffi.ferris_idea_mobile.pairingLinkFromScan

/** What the app shows (SPEC-0326 behaviours 9 and 24). */
sealed interface Screen {
    data object Pair : Screen

    data object Scan : Screen

    data class Digits(val pairing: PairingInProgress) : Screen

    /**
     * A project; `tab` is Files, Search, Run, Git, Shell (the terminal) or Debug; `folders` is the path from the project's root
     * to the folder shown, `file` an open file. `name` is read once: the project's calls lock its
     * session while a request runs.
     */
    data class Files(
        val project: RemoteProject,
        val name: String,
        val tab: Tab = Tab.FILES,
        val folders: List<String> = listOf("."),
        val file: String? = null,
        val line: UInt? = null,
    ) : Screen

    /**
     * A project on the phone itself (SPEC-0326 v9 behaviour 59): `folders` from its root (`""`) to
     * the folder shown, `file` an open file.
     */
    data class Local(
        val project: LocalProject,
        val name: String,
        val tab: LocalTab = LocalTab.FILES,
        val folders: List<String> = listOf(""),
        val file: String? = null,
        val line: UInt? = null,
    ) : Screen
}

enum class LocalTab(val label: String) {
    FILES("Files"),
    SEARCH("Search"),
    RUN("Run"),
}

enum class Tab(val label: String) {
    FILES("Files"),
    SEARCH("Search"),
    RUN("Run"),
    GIT("Git"),
    TERMINAL("Shell"),
    DEBUG("Debug"),
}

/** The app's state. Calls into the core block, so they run on the IO dispatcher. */
class AppModel(application: Application) : AndroidViewModel(application) {
    var screen by mutableStateOf<Screen>(Screen.Pair)
    var busy by mutableStateOf(false)
        private set

    var error by mutableStateOf<String?>(null)
    var hosts by mutableStateOf<List<PairedHostInfo>>(emptyList())
        private set

    var notice by mutableStateOf<String?>(null)

    /** The projects on the phone (v9 behaviour 59). */
    var phoneProjects by mutableStateOf<List<String>>(emptyList())
        private set

    /** Below the app's files folder, which the backup rules exclude (behaviour 12). */
    private val projectsFolder = File(application.filesDir, "Projects").path

    /** Beside the projects, never in one (behaviour 41). */
    private val historyFolder = File(application.filesDir, "LocalHistory").path

    /** The open editor asks before it is left with unsaved changes (v4 behaviour 26). */
    var leaveEditor: (() -> Boolean)? = null

    /** The open editor hands what was typed to the core, without waiting for a pause in typing. */
    var handOver: (suspend () -> Boolean)? = null

    val vault = KeystoreVault(application)
    val core: MobileCore = MobileCore(vault, deviceName(application))

    /** The paired hosts; a vault that cannot be read is shown, not taken for "none paired". */
    suspend fun refreshHosts() {
        withContext(Dispatchers.IO) { runCatching { core.hosts() } }
            .onSuccess { hosts = it }
            .onFailure { e ->
                hosts = emptyList()
                error = if (e is Exception) describe(e) else e.toString()
            }
    }

    /** Runs `work` off the main thread; a failure is shown and `null` returned. */
    suspend fun <T> run(work: () -> T): T? {
        busy = true
        error = null
        return try {
            withContext(Dispatchers.IO) { work() }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = describe(e)
            null
        } finally {
            busy = false
        }
    }

    suspend fun begin(address: String, secret: String) {
        val link =
            when {
                secret.startsWith(LINK) -> secret
                address.startsWith(LINK) -> address
                else -> null
            }
        val pairing =
            run {
                if (link != null) core.beginPairingLink(link)
                else core.beginPairing(address, secret)
            } ?: return
        screen = Screen.Digits(pairing)
    }

    suspend fun confirm(pairing: PairingInProgress) {
        if (run { pairing.confirm() } == null) {
            pairing.close()
            screen = Screen.Pair
            return
        }
        refreshHosts()
        val address = pairing.address()
        // Off the digits first: the screen reads them, and a closed pairing has none.
        screen = Screen.Pair
        pairing.close()
        open(address)
    }

    /** A scanned QR code: only a pairing link starts pairing (v4 behaviour 27). */
    suspend fun scanned(text: String): Boolean {
        val link = pairingLinkFromScan(text) ?: return false
        screen = Screen.Pair
        begin(link, "")
        return true
    }

    suspend fun decline(pairing: PairingInProgress) {
        withContext(Dispatchers.IO) {
            pairing.decline()
            pairing.close()
        }
        screen = Screen.Pair
    }

    /** Opens the folder the host serves; nothing to type (v4 behaviour 14). */
    suspend fun open(address: String) {
        val project = run { core.openProject(address, "") } ?: return
        screen = Screen.Files(project, withContext(Dispatchers.IO) { project.name() })
        refreshHosts()
    }

    /** Back in the foreground, or after a lost connection (v4 behaviour 15). */
    suspend fun reconnect() {
        val project = (screen as? Screen.Files)?.project ?: return
        when (val done = run { project.reconnect() }) {
            is Reconnection.Reopened ->
                notice =
                    if (done.kept.isEmpty()) "The host had ended the session; it was opened again."
                    else "Changed on the host while you were away: ${done.kept.joinToString(", ")}"
            else -> {}
        }
    }

    suspend fun refreshLocal() {
        phoneProjects = run { localProjects(projectsFolder) } ?: emptyList()
    }

    suspend fun createLocal(name: String): Boolean {
        localProjectNameProblem(name)?.let {
            error = it
            return false
        }
        run { createLocalProject(projectsFolder, name) } ?: return false
        refreshLocal()
        return openLocal(name)
    }

    suspend fun openLocal(name: String): Boolean {
        val project = run { openNamedLocalProject(projectsFolder, historyFolder, name) } ?: return false
        screen = Screen.Local(project, name)
        return true
    }

    fun closeLocal() {
        val s = screen as? Screen.Local ?: return
        screen = Screen.Pair
        s.project.close()
    }

    suspend fun forget(address: String) {
        run { core.forgetHost(address) }
        refreshHosts()
    }

    suspend fun close(project: RemoteProject) {
        screen = Screen.Pair
        withContext(Dispatchers.IO) {
            project.disconnect()
            project.close()
        }
        refreshHosts()
    }

    /** One step back; `false` when there is nothing to go back to. */
    fun back(): Boolean {
        when (val s = screen) {
            is Screen.Pair -> return false
            is Screen.Digits -> {
                screen = Screen.Pair
                Thread { s.pairing.decline(); s.pairing.close() }.start()
            }
            is Screen.Scan -> screen = Screen.Pair
            is Screen.Files ->
                when {
                    s.file != null -> {
                        if (leaveEditor?.invoke() == false) return true
                        screen = s.copy(file = null, line = null)
                    }
                    s.tab != Tab.FILES -> screen = s.copy(tab = Tab.FILES)
                    s.folders.size > 1 -> screen = s.copy(folders = s.folders.dropLast(1))
                    else -> {
                        screen = Screen.Pair
                        Thread { s.project.disconnect(); s.project.close() }.start()
                    }
                }
            is Screen.Local ->
                when {
                    s.file != null -> {
                        if (leaveEditor?.invoke() == false) return true
                        screen = s.copy(file = null, line = null)
                    }
                    s.tab != LocalTab.FILES -> screen = s.copy(tab = LocalTab.FILES)
                    s.folders.size > 1 -> screen = s.copy(folders = s.folders.dropLast(1))
                    else -> closeLocal()
                }
        }
        error = null
        return true
    }

    override fun onCleared() {
        core.close()
    }

    companion object {
        private const val LINK = "ferris-idea-pair://"

        private fun deviceName(app: Application): String =
            Settings.Global.getString(app.contentResolver, Settings.Global.DEVICE_NAME)
                ?: Build.MODEL
    }
}

/** The core's own message; a vault failure carries only its reason, never a value. */
fun describe(e: Exception): String =
    when (e) {
        is VaultException.Failed -> e.reason
        else -> e.message ?: e.javaClass.simpleName
    }
