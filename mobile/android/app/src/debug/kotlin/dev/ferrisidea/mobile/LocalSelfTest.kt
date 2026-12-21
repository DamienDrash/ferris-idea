package dev.ferrisidea.mobile

import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.HistoryReason
import uniffi.ferris_idea_mobile.LocalProject
import uniffi.ferris_idea_mobile.SaveOutcome

/**
 * The local mode's self-test (SPEC-0326 v9 behaviour 61, v11 behaviour 69): a person's path through a project on the
 * phone, without any host. `scripts/mobile-selftest.py --local --android` reads its SELFTEST lines
 * and checks the files in the app's storage. Debug builds only.
 */
object LocalSelfTest {
    suspend fun run(model: AppModel, name: String, say: (String) -> Unit) {
        fun fail(step: String) = say("FAIL $step ${model.error ?: "?"}")
        if (!model.createLocal(name)) return fail("create project")
        val project = (model.screen as? Screen.Local)?.project ?: return fail("create project")
        say("local project=$name listed=${name in model.phoneProjects}")
        val file = "src/notes.md"
        model.run { project.createFolder("src") } ?: return fail("create folder")
        model.run { project.createFile(file) } ?: return fail("create file")
        val editor = model.run { project.openEditor(file) } ?: return fail("open editor")
        val first = "hello phone\nHello again\n"
        model.run { editor.setText(first) } ?: return fail("edit")
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save")
        val replaced = model.run { editor.replaceAll("hello", "bye", false) } ?: return fail("replace")
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save replaced")
        say("replaced=$replaced text=${editor.text().replace("\n", "|")}")

        // The version a save replaced comes back as an unsaved, undoable step (behaviour 44).
        val versions = withContext(Dispatchers.IO) { project.localHistory(file) }
        val kept = versions.firstOrNull { it.reason == HistoryReason.SAVE && it.size > 0uL }
            ?: return fail("no kept version")
        val restored = model.run { editor.restore(kept.id) }
        if (restored != first || !editor.isModified() || editor.undo() == null || editor.redo() != first) {
            return fail("restore")
        }
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save restored")
        say("history versions=${versions.size} restored=true")

        // Another app changes the file: the save is a conflict, reload shows its text.
        withContext(Dispatchers.IO) { File(project.root(), file).writeText("changed by another app\n") }
        model.run { editor.setText(first + "mine\n") } ?: return fail("edit")
        if (model.run { editor.save(false) } != SaveOutcome.CONFLICT) return fail("conflict expected")
        if (model.run { editor.reload() } != "changed by another app\n") return fail("reload")
        say("conflict reported, reloaded")
        model.run { editor.setText(first) } ?: return fail("edit")
        if (model.run { editor.save(false) } != SaveOutcome.SAVED) return fail("save after reload")
        editor.close()

        val found = withContext(Dispatchers.IO) { project.search("PHONE", false) }
        val named = withContext(Dispatchers.IO) { project.findFiles("notes") }.files.firstOrNull()?.path ?: "-"
        say("search matches=${found.total} find-files=$named")
        model.run { project.copyFile(file, "src/copy.md") } ?: return fail("copy")
        model.run { project.rename("src/copy.md", "copy.md") } ?: return fail("rename")
        val outcome = model.run { project.replaceInFiles(listOf("copy.md"), "phone", "Android", true) }
            ?: return fail("replace in files")
        say("replace-in-files files=${outcome.files} replacements=${outcome.replacements}")
        model.run { project.deleteFolder("src") } ?: return fail("delete folder")
        val top = model.run { project.list("") } ?: return fail("list")
        val deleted = withContext(Dispatchers.IO) { project.localHistory(file) }.firstOrNull()?.reason ==
            HistoryReason.DELETE
        say("after delete entries=${top.joinToString(",") { it.name }} kept-deleted=$deleted")
        if (!database(model, project, say)) return fail("database")
        say("PASS")
    }

    /** v11 (behaviour 69): a database made in the project, changed only once allowed. */
    private suspend fun database(model: AppModel, project: LocalProject, say: (String) -> Unit): Boolean {
        model.run { project.createDatabase("data.db") } ?: return false
        val ro = model.run { project.openDatabase("data.db", false) } ?: return false
        val refused = runCatching { withContext(Dispatchers.IO) { ro.run("CREATE TABLE t (x)") } }.isFailure
        val rw = model.run { project.openDatabase("data.db", true) } ?: return false
        model.run {
            rw.run("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT); INSERT INTO notes (body) VALUES ('from the phone')")
        } ?: return false
        val read = model.run { ro.run("SELECT body FROM notes") } ?: return false
        val tables = model.run { rw.tables() } ?: return false
        say(
            "database read-only-refused=$refused tables=${tables.joinToString(",") { it.name }} " +
                "body=${read.rows.firstOrNull()?.firstOrNull() ?: "-"}"
        )
        ro.close()
        rw.close()
        return true
    }
}
