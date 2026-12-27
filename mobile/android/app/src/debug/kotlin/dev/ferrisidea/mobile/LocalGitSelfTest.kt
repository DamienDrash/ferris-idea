package dev.ferrisidea.mobile

import android.util.Base64
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.ferris_idea_mobile.CertificateException
import uniffi.ferris_idea_mobile.GitTransfer
import uniffi.ferris_idea_mobile.LocalGit
import uniffi.ferris_idea_mobile.MobileException

/**
 * Git of a project on the phone against a test server over TLS (SPEC-0326 v15.2 AK-93, AK-94): what
 * the system says about certificates, the token in the Keystore's vault, and clone, commit, push,
 * fetch and pull. `scripts/mobile-git-selftest.py` starts the server, has the emulator trust its
 * authority and reads the SELFTEST lines. Debug builds only.
 */
object LocalGitSelfTest {
    /** `given`: the server's `server.json`, in Base64. */
    suspend fun run(model: AppModel, given: String, say: (String) -> Unit) {
        val server = JSONObject(String(Base64.decode(given, Base64.DEFAULT)))
        val (url, user, token) = listOf("url", "user", "token").map(server::getString)
        fun fail(step: String) = say("FAIL $step ${model.error ?: "?"}")

        // The platform's check alone.
        val chains = server.getJSONObject("chains")
        fun chain(name: String) = Base64.decode(chains.getString(name), Base64.DEFAULT)
        suspend fun trusted(host: String, vararg chain: ByteArray) =
            withContext(Dispatchers.IO) {
                try {
                    SystemTrust().check(host, chain.toList())
                    true
                } catch (_: CertificateException) {
                    false
                }
            }
        say(
            "certificates trusted=${trusted("localhost", chain("trusted"))}" +
                " other-host=${trusted("example.com", chain("trusted"))}" +
                " unknown-authority=${trusted("localhost", chain("untrusted"))}" +
                " expired=${trusted("localhost", chain("expired"))}" +
                " rubbish=${trusted("localhost", "rubbish".toByteArray())}" +
                " none=${trusted("localhost")}"
        )

        val name = "git${System.currentTimeMillis()}"
        /** `null` when it worked, else the core's words. */
        suspend fun clone(address: String): String? =
            withContext(Dispatchers.IO) {
                try {
                    model.core.cloneLocalProject(model.projectsFolder, name, address, SystemTrust(), GitTransfer())
                    null
                } catch (e: MobileException.GitSignIn) {
                    "sign-in: ${describe(e)}"
                } catch (e: MobileException) {
                    describe(e)
                }
            }
        for (key in listOf("untrusted", "expired")) say("clone $key: ${clone(server.getString(key))}")
        model.run { model.core.forgetGitCredential(url) } ?: return fail("forget")
        say("clone without a token: ${clone(url)}")
        model.run { model.core.saveGitCredential(url, user, "wrong") } ?: return fail("save wrong")
        say("clone with a wrong token: ${clone(url)}")
        model.run { model.core.saveGitCredential(url, user, token) } ?: return fail("save")
        clone(url)?.let { return say("FAIL clone $it") }
        if (!model.openLocal(name)) return fail("open")
        val project = (model.screen as? Screen.Local)?.project ?: return fail("open")
        say("cloned entries=${model.run { project.list("") }?.joinToString(",") { it.name }}")

        suspend fun <T> git(work: (LocalGit) -> T): T? =
            model.run { model.core.localGit(project, SystemTrust()).use(work) }
        model.run { project.createFile("phone.txt") } ?: return fail("create")
        val changed = git { it.status() } ?: return fail("status")
        say("status ${head(changed)} files=${changed.files.joinToString(",") { "${it.path} ${it.unstaged}" }}")
        git { it.commit("from the phone", listOf("phone.txt"), "Ada", "ada@example.invalid") } ?: return fail("commit")
        say("committed ${head(git { it.status() } ?: return fail("status"))}")
        say("push: ${(git { it.push(GitTransfer()) } ?: return fail("push")).output}")

        say("server-commit")
        var now = git { it.status() } ?: return fail("status")
        for (i in 0 until 60) {
            git { it.fetch(GitTransfer()) } ?: return fail("fetch")
            now = git { it.status() } ?: return fail("status")
            if ((now.behind ?: 0u) > 0u) break
            delay(500)
        }
        say("fetched ${head(now)}")
        say("pull: ${(git { it.pull(GitTransfer()) } ?: return fail("pull")).output}")
        say("pulled ${head(git { it.status() } ?: return fail("status"))}" +
            " file=${File(project.root(), "from-server.txt").exists()}")

        say("server-decline")
        delay(4000)
        git { it.commit("declined", listOf("again.txt".also { p -> project.createFile(p) }), "Ada", "ada@example.invalid") }
            ?: return fail("second commit")
        git { it.push(GitTransfer()) }
        say("declined: ${model.error}")
        model.error = null
        (model.screen as? Screen.Local)?.shell?.show(Tool.COMMIT)
        say("stored ${model.run { model.core.hasGitCredential(url) }}")
        // The script looks for the token in the app's files before it is forgotten.
        say("look")
        delay(12_000)
        model.run { model.core.forgetGitCredential(url) } ?: return fail("forget")
        say("stored ${model.run { model.core.hasGitCredential(url) }}")
        say("PASS")
    }
}
