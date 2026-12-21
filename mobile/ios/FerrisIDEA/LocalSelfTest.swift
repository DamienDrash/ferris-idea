#if DEBUG
    import Foundation

    /// The local mode's self-test (SPEC-0326 v8 behaviour 58): a person's path through a project on
    /// the phone, without any host. `scripts/mobile-selftest.py --local` reads the SELFTEST lines
    /// and checks the files in the app's container.
    extension SelfTest {
        static func runLocal(_ model: AppModel, name: String) async {
            func say(_ line: String) {
                print("SELFTEST \(line)")
                fflush(stdout)
            }
            func fail(_ step: String) { say("FAIL \(step) \(model.error ?? "?")") }
            guard await model.createLocal(name), case .local(let project, _) = model.screen else {
                return fail("create project")
            }
            say("local project=\(name) listed=\(model.phoneProjects.contains(name))")
            let file = "src/notes.md"
            guard await model.run({ try project.createFolder(path: "src") }) != nil,
                await model.run({ try project.createFile(path: file) }) != nil,
                let editor = await model.run({ try project.openEditor(path: file) })
            else { return fail("create file") }
            let first = "hello phone\nHello again\n"
            guard await model.run({ try editor.setText(text: first) }) != nil,
                await model.run({ try editor.save(overwrite: false) }) == .saved
            else { return fail("save") }
            guard
                let replaced = await model.run({
                    try editor.replaceAll(query: "hello", replacement: "bye", caseSensitive: false)
                }), await model.run({ try editor.save(overwrite: false) }) == .saved
            else { return fail("replace") }
            say("replaced=\(replaced) text=\(editor.text().replacingOccurrences(of: "\n", with: "|"))")

            // The version a save replaced comes back as an unsaved, undoable step (behaviour 44).
            let versions = project.localHistory(path: file)
            guard let kept = versions.first(where: { $0.reason == .save && $0.size > 0 }),
                let restored = await model.run({ try editor.restore(id: kept.id) }),
                restored == first, editor.isModified(), editor.undo() != nil,
                editor.redo() == first,
                await model.run({ try editor.save(overwrite: false) }) == .saved
            else { return fail("history") }
            say("history versions=\(versions.count) restored=true")

            // Another app changes the file: the save is a conflict, reload shows its text.
            let root = URL(fileURLWithPath: project.root())
            do {
                try "changed by another app\n".write(
                    to: root.appending(path: file), atomically: true, encoding: .utf8)
            } catch { return fail("change outside") }
            guard await model.run({ try editor.setText(text: first + "mine\n") }) != nil,
                await model.run({ try editor.save(overwrite: false) }) == .conflict,
                let now = await model.run({ try editor.reload() }),
                now == "changed by another app\n"
            else { return fail("conflict") }
            say("conflict reported, reloaded")
            guard await model.run({ try editor.setText(text: first) }) != nil,
                await model.run({ try editor.save(overwrite: false) }) == .saved
            else { return fail("save after reload") }

            let found = project.search(query: "PHONE", caseSensitive: false)
            let named = project.findFiles(query: "notes").files.first?.path ?? "-"
            say("search matches=\(found.total) find-files=\(named)")
            guard await model.run({ try project.copyFile(from: file, to: "src/copy.md") }) != nil,
                await model.run({ try project.rename(from: "src/copy.md", to: "copy.md") })
                    != nil,
                let outcome = await model.run({
                    try project.replaceInFiles(
                        paths: ["copy.md"], query: "phone", replacement: "iPhone",
                        caseSensitive: true)
                })
            else { return fail("copy, rename, replace in files") }
            say("replace-in-files files=\(outcome.files) replacements=\(outcome.replacements)")
            guard await model.run({ try project.deleteFolder(path: "src") }) != nil,
                let top = await model.run({ try project.list(path: "") })
            else { return fail("delete folder") }
            let deleted = project.localHistory(path: file).first?.reason == .delete
            say(
                "after delete entries=\(top.map(\.name).joined(separator: ",")) "
                    + "kept-deleted=\(deleted)")
            guard await database(model, project, say: say) else { return fail("database") }
            say("PASS")
        }

        /// v11 (behaviour 69): a database made in the project, changed only once allowed.
        static func database(
            _ model: AppModel, _ project: LocalProject, say: (String) -> Void
        ) async -> Bool {
            guard await model.run({ try project.createDatabase(path: "data.db") }) != nil,
                let ro = await model.run({ try project.openDatabase(path: "data.db", writable: false) })
            else { return false }
            let refused = (try? ro.run(sql: "CREATE TABLE t (x)")) == nil
            model.error = nil
            guard let rw = await model.run({ try project.openDatabase(path: "data.db", writable: true) }),
                await model.run({
                    try rw.run(sql: "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT); INSERT INTO notes (body) VALUES ('from the phone')")
                }) != nil,
                let read = await model.run({ try ro.run(sql: "SELECT body FROM notes") }),
                let tables = await model.run({ try rw.tables() })
            else { return false }
            say(
                "database read-only-refused=\(refused) tables=\(tables.map(\.name).joined(separator: ",")) "
                    + "body=\(read.rows.first?.first.flatMap { $0 } ?? "-")")
            return true
        }
    }
#endif
