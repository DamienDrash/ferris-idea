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
import uniffi.ferris_idea_mobile.SaveOutcome

/**
 * The app's self-test (SPEC-0326 behaviours 9, 10 and 28): the path of a person through the same model,
 * driven by intent extras from `scripts/mobile-selftest.py`. Debug builds only: the release source
 * set has a stub with no code that confirms digits by itself.
 */
object SelfTest {
    class Request(val address: String, val code: String, val file: String, val search: String)

    private const val TAG = "FerrisIDEASelfTest"

    fun request(intent: Intent?): Request? {
        val extras = intent?.extras ?: return null
        return Request(
            extras.getString("selftest_address") ?: return null,
            extras.getString("selftest_code") ?: return null,
            extras.getString("selftest_file") ?: return null,
            extras.getString("selftest_search") ?: "hello",
        )
    }

    private fun say(line: String) {
        Log.i(TAG, "SELFTEST $line")
    }

    suspend fun run(model: AppModel, request: Request, context: Context) {
        fun fail(step: String) = say("FAIL $step ${model.error ?: "?"}")
        model.begin(request.address, request.code)
        val pairing = (model.screen as? Screen.Digits)?.pairing ?: return fail("pair")
        say("digits=${pairing.digits()} host=${pairing.hostFingerprint()}")
        model.confirm(pairing)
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
        // Leave the file on screen for the screenshot.
        model.screen = files.copy(file = request.file)
        say("PASS")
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
