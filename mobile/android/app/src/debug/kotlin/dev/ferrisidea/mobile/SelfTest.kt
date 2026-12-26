package dev.ferrisidea.mobile

import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.os.Build
import android.security.keystore.KeyInfo
import android.util.Log
import java.io.File
import java.security.KeyStore
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.Breakpoint
import uniffi.ferris_idea_mobile.DebugState
import uniffi.ferris_idea_mobile.RemoteProject
import uniffi.ferris_idea_mobile.SaveOutcome
import uniffi.ferris_idea_mobile.TerminalKey
import uniffi.ferris_idea_mobile.TestReport
import uniffi.ferris_idea_mobile.TestStatus

/**
 * The app's self-test (SPEC-0326 behaviours 9, 10, 28 and 40): the path of a person through the same model,
 * driven by intent extras from `scripts/mobile-selftest.py`. Debug builds only: the release source
 * set has a stub with no code that confirms digits by itself.
 */
object SelfTest {
    class Request(
        val address: String,
        val code: String,
        val file: String,
        val search: String,
        val branch: String,
        /** A local project's name: the local self-test, without a host (v9 behaviour 61). */
        val local: String? = null,
        /** A test Git server (v15.2): `scripts/mobile-git-selftest.py`. */
        val git: String? = null,
    )

    private const val TAG = "FerrisIDEASelfTest"

    fun request(intent: Intent?): Request? {
        val extras = intent?.extras ?: return null
        extras.getString("selftest_git")?.let { return Request("", "", "", "", "", git = it) }
        extras.getString("selftest_local")?.let { return Request("", "", "", "", "", local = it) }
        return Request(
            extras.getString("selftest_address") ?: return null,
            extras.getString("selftest_code") ?: return null,
            extras.getString("selftest_file") ?: return null,
            extras.getString("selftest_search") ?: "hello",
            extras.getString("selftest_branch") ?: "selftest-phone",
        )
    }

    private fun say(line: String) {
        Log.i(TAG, "SELFTEST $line")
    }

    suspend fun run(model: AppModel, request: Request, context: Context) {
        fun fail(step: String) = say("FAIL $step ${model.error ?: "?"}")
        request.git?.let { return LocalGitSelfTest.run(model, it, ::say) }
        request.local?.let { return LocalSelfTest.run(model, it, ::say) }
        model.begin(request.address, request.code)
        val pairing = (model.screen as? Screen.Digits)?.pairing ?: return fail("pair")
        say("digits=${pairing.digits()} host=${pairing.hostFingerprint()}")
        model.confirm(pairing).join()
        val files = model.screen as? Screen.Files ?: return fail("open")
        val project = files.project
        keystoreFacts(model, context).forEach(::say)
        say("paired address=${project.address()} folder=${model.hosts.firstOrNull()?.folder ?: "-"}")
        say("rights=${model.run { project.rights() }?.joinToString(",")}")
        val entries = model.run { project.list(".") } ?: return fail("list")
        say("entries=${entries.joinToString(",") { it.name }}")
        val content = model.run { project.readFile(request.file) } ?: return fail("read")
        say("read path=${content.path} size=${content.size}")
        val word = request.search
        val found = model.run { project.search(word, false, false) } ?: return fail("search")
        say("search $word matches=${found.total} files=${found.files.size}")

        // Edit and save (SPEC-0326 v4 behaviours 16, 17).
        val editor = model.run { project.openEditor(request.file) } ?: return fail("editor")
        val start = model.run { editor.text() } ?: return fail("editor text")
        val first = start + "edited from the phone\n"
        model.run { editor.setText(first) } ?: return fail("edit")
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save")
        say("saved first edit")

        // A change on the host meanwhile is a conflict; reload shows it.
        model.run { editor.setText(first + "not saved\n") } ?: return fail("second edit")
        say("change-host-file")
        var changed = false
        for (i in 0 until 60) {
            delay(500)
            changed = model.run { project.readFile(request.file) }?.text?.contains("changed on the host") == true
            if (changed) break
        }
        if (!changed) return fail("host change not seen")
        if (model.run { editor.save(false) } != SaveOutcome.CONFLICT) return fail("conflict expected")
        say("conflict reported")
        val reloaded = model.run { editor.reload() } ?: return fail("reload")
        if (!reloaded.text.contains("changed on the host")) return fail("reload text")
        model.run { editor.undo() } ?: return fail("undo")
        model.run { editor.redo() } ?: return fail("redo")
        say("reloaded, undo and redo")
        val second = reloaded.text + "after reload\n"
        model.run { editor.setText(second) } ?: return fail("edit after reload")
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save after reload")

        // A dropped connection resumes the same session (behaviour 15).
        withContext(Dispatchers.IO) { project.dropConnection() }
        model.run { editor.setText(second + "offline\n") } ?: return fail("offline edit")
        val again = model.run { project.reconnect() } ?: return fail("reconnect")
        say("reconnect=$again")
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save after resume")
        say("saved after resume")
        if (!terminalAndTests(model, project)) return
        if (!gitAndDebug(model, project, request.branch)) return
        if (!noticesAndProblems(model, project)) return fail("v10")
        // Leave the file on screen for the screenshot.
        files.shell.open(request.file)
        say("PASS")
    }

    /** v10 (behaviour 65): the host's notice of the push, and the problems of a file. */
    private suspend fun noticesAndProblems(model: AppModel, project: RemoteProject): Boolean {
        val notices = model.run { project.notices(0uL) } ?: return false
        val editor = model.run { project.openEditor("selftest_problems.py") } ?: return false
        val problems = model.run { editor.problems() } ?: return false
        val push = notices.any { it.kind == "git" && it.title == "Push finished" }
        val line = problems.items.firstOrNull { "except" in it.message }?.line ?: 0u
        say("notices push=$push problems bare-except-line=$line")
        model.run { editor.closeDocument() }
        editor.close()
        return true
    }

    /** v5 (behaviour 40): a terminal on the host and a test run with its report. */
    private suspend fun terminalAndTests(model: AppModel, project: RemoteProject): Boolean {
        fun fail(step: String): Boolean {
            say("FAIL $step ${model.error ?: "?"}")
            return false
        }
        val term = model.run { project.openTerminal(80u, 24u) } ?: return fail("terminal")
        model.run {
            term.write("echo selftest-\$((6*7))")
            term.key(TerminalKey.ENTER)
        } ?: return fail("terminal write")
        var shown = ""
        for (i in 0 until 40) {
            model.run { term.read(500u) }?.text?.let { shown = it }
            if (shown.contains("selftest-42")) break
        }
        if (!shown.contains("selftest-42")) return fail("terminal output")
        say("terminal output=selftest-42")
        model.run { term.closeShell() } ?: return fail("terminal close")
        val configs = model.run { project.runConfigurations() } ?: return fail("run configurations")
        val name = configs.tests.firstOrNull() ?: return fail("no test configuration")
        val run = model.run { project.startRun(name) } ?: return fail("test run")
        var finished = false
        for (i in 0 until 60) {
            finished = model.run { run.output(500u) }?.finished ?: false
            if (finished) break
        }
        if (!finished) return fail("test run did not end")
        var report: TestReport? = null
        for (i in 0 until 25) {
            report = withContext(Dispatchers.IO) { run.testReport() }
            if (report != null) break
            delay(200)
        }
        val r = report ?: return fail("no test report")
        val c = r.counts
        val failing = r.tests.filter { it.status == TestStatus.FAILED }.joinToString(",") { it.name }
        say("tests $name passed=${c.passed} failed=${c.failed} skipped=${c.skipped} failing=$failing")
        return true
    }

    /**
     * v5 (behaviour 40): a new branch pushed to the host's remote, and a Python program debugged to
     * a breakpoint, a variable read, a step and its end.
     */
    private suspend fun gitAndDebug(model: AppModel, project: RemoteProject, branch: String): Boolean {
        fun fail(step: String): Boolean {
            say("FAIL $step ${model.error ?: "?"}")
            return false
        }
        model.run { project.createBranch(branch) } ?: return fail("create branch")
        val branches = model.run { project.gitBranches() } ?: return fail("branches")
        if (branches.branches.firstOrNull { it.current }?.name != branch) return fail("switched")
        val pushed = model.run { project.push() } ?: return fail("push")
        if (!pushed.ok) return fail("push: ${pushed.output}")
        say("pushed branch=$branch")
        val debug =
            model.run { project.startDebug("selftest-debug", listOf(Breakpoint("selftest_debug.py", 2u))) }
                ?: return fail("debug start")
        var output = ""
        suspend fun settle(): DebugState? {
            repeat(60) {
                val u = model.run { debug.state(500u) } ?: return null
                output += u.output
                if (u.state is DebugState.Stopped || u.state is DebugState.Ended) return u.state
            }
            return null
        }
        suspend fun value(frame: Long, name: String): String? =
            model.run { debug.variables(frame) }?.flatMap { it.variables }?.firstOrNull { it.name == name }?.value
        val stop = settle() as? DebugState.Stopped ?: return fail("breakpoint")
        val top = stop.frames.firstOrNull() ?: return fail("no frames")
        if (top.path != "selftest_debug.py" || top.line != 2u) return fail("breakpoint at ${top.path}:${top.line}")
        val a = value(top.id, "a") ?: "-"
        model.run { debug.stepOver() } ?: return fail("step over")
        val next = (settle() as? DebugState.Stopped)?.frames?.firstOrNull() ?: return fail("after step")
        val total = value(next.id, "total") ?: "-"
        model.run { debug.resume() } ?: return fail("continue")
        val end = settle() as? DebugState.Ended ?: return fail("end")
        say(
            "debug stopped=${top.line} a=$a stepped=${next.line} total=$total exit=${end.exitCode ?: "-"} " +
                "output=${output.contains("debug result 5")}",
        )
        return true
    }

    /** What the Keystore and the vault folder really hold; never a value. */
    private fun keystoreFacts(model: AppModel, context: Context): List<String> {
        val out = mutableListOf<String>()
        val key = KeyStore.getInstance(KeystoreVault.KEYSTORE).apply { load(null) }
            .getKey(KeystoreVault.ALIAS, null) as SecretKey?
        if (key == null) {
            out += "keystore key=missing"
        } else {
            val info =
                SecretKeyFactory.getInstance(key.algorithm, KeystoreVault.KEYSTORE)
                    .getKeySpec(key, KeyInfo::class.java) as KeyInfo
            val level =
                if (Build.VERSION.SDK_INT >= 31) {
                    when (info.securityLevel) {
                        0 -> "software"
                        1 -> "trusted_environment"
                        2 -> "strongbox"
                        else -> "unknown_or_${info.securityLevel}"
                    }
                } else if (@Suppress("DEPRECATION") info.isInsideSecureHardware) "secure_hardware"
                else "software"
            out +=
                "keystore key=${key.algorithm}-${info.keySize} level=$level " +
                    "modes=${info.blockModes.joinToString("+")} " +
                    "paddings=${info.encryptionPaddings.joinToString("+")} purposes=${info.purposes} " +
                    "user_auth=${info.isUserAuthenticationRequired} exportable=${key.encoded != null}"
        }
        val folder = File(context.noBackupFilesDir, "vault")
        for (name in listOf("identity", "pins")) {
            val file = File(folder, "$name.bin")
            val stored = runCatching { model.vault.load(name) }.getOrNull()
            val raw = if (file.exists()) file.readBytes() else ByteArray(0)
            val plain = stored != null && stored.isNotEmpty() && contains(raw, stored)
            stored?.fill(0)
            out += "vault $name file_bytes=${raw.size} value_bytes=${stored?.size} plaintext_on_disk=$plain"
        }
        val backup = context.applicationInfo.flags and ApplicationInfo.FLAG_ALLOW_BACKUP != 0
        out += "vault folder=noBackupFilesDir allow_backup=$backup " +
            "prefs=${File(context.dataDir, "shared_prefs").list()?.size ?: 0}"
        return out
    }

    private fun contains(haystack: ByteArray, needle: ByteArray): Boolean {
        if (needle.size > haystack.size) return false
        outer@ for (i in 0..haystack.size - needle.size) {
            for (j in needle.indices) if (haystack[i + j] != needle[j]) continue@outer
            return true
        }
        return false
    }
}
