#if DEBUG
    import Foundation
    import Security

    /// The app's self-test (SPEC-0326 behaviours 9 and 28): the path of a person through the same
    /// model, driven by `SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_*`. Debug builds only: a release build has
    /// no code that confirms digits by itself. `scripts/mobile-selftest.py` compares the digits with
    /// the host's, changes the file on the host when asked and checks what the app saved.
    @MainActor
    enum SelfTest {
        static func runIfAsked(_ model: AppModel) async {
            let env = ProcessInfo.processInfo.environment
            guard let address = env["FERRIS_IDEA_SELFTEST_ADDRESS"],
                let code = env["FERRIS_IDEA_SELFTEST_CODE"],
                let file = env["FERRIS_IDEA_SELFTEST_FILE"]
            else { return }
            func say(_ line: String) {
                print("SELFTEST \(line)")
                fflush(stdout)
            }
            func fail(_ step: String) { say("FAIL \(step) \(model.error ?? "?")") }
            await model.begin(address: address, secret: code)
            guard case .digits(let pairing) = model.screen else { return fail("pair") }
            say("digits=\(pairing.digits()) host=\(pairing.hostFingerprint())")
            await model.confirm(pairing)
            guard case .project(let project) = model.screen else { return fail("open") }
            let vault = KeychainVault()
            let expected = kSecAttrAccessibleWhenUnlockedThisDeviceOnly as String
            for item in ["identity", "pins"] {
                let actual = vault.accessibility(of: item)
                say("keychain \(item) accessible=\(actual) expected=\(expected)")
            }
            say("paired address=\(project.address()) folder=\(model.hosts.first?.folder ?? "-")")
            say("rights=\(project.rights().joined(separator: ","))")
            guard let entries = await model.run({ try project.list(path: ".") }) else {
                return fail("list")
            }
            say("entries=\(entries.map(\.name).joined(separator: ","))")
            guard let content = await model.run({ try project.readFile(path: file) }) else {
                return fail("read")
            }
            say("read path=\(content.path) size=\(content.size)")
            let word = env["FERRIS_IDEA_SELFTEST_SEARCH"] ?? "hello"
            guard
                let found = await model.run({
                    try project.search(query: word, regex: false, caseSensitive: false)
                })
            else { return fail("search") }
            say("search \(word) matches=\(found.total) files=\(found.files.count)")

            // Edit and save (behaviours 16, 17).
            guard let editor = await model.run({ try project.openEditor(path: file) }),
                let start = await model.run({ try editor.text() })
            else { return fail("editor") }
            let first = start + "edited from the phone\n"
            guard await model.run({ try editor.setText(text: first) }) != nil,
                await model.run({ try editor.save(overwrite: false) }) == .saved
            else { return fail("save") }
            say("saved first edit")

            // A change on the host meanwhile is a conflict; reload shows it (behaviour 17).
            guard await model.run({ try editor.setText(text: first + "not saved\n") }) != nil
            else { return fail("second edit") }
            say("change-host-file")
            var changed = false
            for _ in 0..<60 where !changed {
                try? await Task.sleep(for: .milliseconds(500))
                let now = await model.run { try project.readFile(path: file) }
                changed = now?.text?.contains("changed on the host") == true
            }
            guard changed else { return fail("host change not seen") }
            guard await model.run({ try editor.save(overwrite: false) }) == .conflict else {
                return fail("conflict expected")
            }
            say("conflict reported")
            guard let reloaded = await model.run({ try editor.reload() }),
                reloaded.text.contains("changed on the host")
            else { return fail("reload") }
            guard await model.run({ try editor.undo() }) != nil,
                await model.run({ try editor.redo() }) != nil
            else { return fail("undo") }
            say("reloaded, undo and redo")
            let second = reloaded.text + "after reload\n"
            guard await model.run({ try editor.setText(text: second) }) != nil,
                await model.run({ try editor.save(overwrite: false) }) == .saved
            else { return fail("save after reload") }

            // A dropped connection resumes the same session (behaviour 15).
            project.dropConnection()
            guard await model.run({ try editor.setText(text: second + "offline\n") }) != nil
            else { return fail("offline edit") }
            guard let again = await model.run({ try project.reconnect() }) else {
                return fail("reconnect")
            }
            say("reconnect=\(again)")
            guard await model.run({ try editor.save(overwrite: false) }) == .saved else {
                return fail("save after resume")
            }
            say("saved after resume")
            say("PASS")
        }
    }
#endif
