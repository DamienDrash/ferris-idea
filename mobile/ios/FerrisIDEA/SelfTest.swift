#if DEBUG
    import Foundation
    import Security

    /// The app's self-test (SPEC-0326 behaviours 9, 28 and 40): the path of a person through the same
    /// model, driven by `SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_*`. Debug builds only: a release build has
    /// no code that confirms digits by itself. `scripts/mobile-selftest.py` compares the digits with
    /// the host's, changes the file on the host when asked and checks what the app saved.
    @MainActor
    enum SelfTest {
        static func runIfAsked(_ model: AppModel) async {
            let env = ProcessInfo.processInfo.environment
            if let name = env["FERRIS_IDEA_SELFTEST_LOCAL"] {
                return await runLocal(model, name: name)
            }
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
            guard await terminalAndTests(model, project, say: say) else { return fail("v5") }
            let branch = env["FERRIS_IDEA_SELFTEST_BRANCH"] ?? "selftest-phone"
            guard await gitAndDebug(model, project, branch: branch, say: say) else {
                return fail("v5")
            }
            guard await noticesAndProblems(model, project, say: say) else { return fail("v10") }
            say("PASS")
        }

        /// v10 (behaviour 65): the host's notice of the push, and the problems of a file.
        static func noticesAndProblems(
            _ model: AppModel, _ project: RemoteProject, say: (String) -> Void
        ) async -> Bool {
            guard let notices = await model.run({ try project.notices(since: 0) }),
                let editor = await model.run({ try project.openEditor(path: "selftest_problems.py") }),
                let problems = await model.run({ try editor.problems() })
            else { return false }
            let push = notices.contains { $0.kind == "git" && $0.title == "Push finished" }
            let line = problems.items.first { $0.message.contains("except") }?.line ?? 0
            say("notices push=\(push) problems bare-except-line=\(line)")
            _ = await model.run { try editor.closeDocument() }
            return true
        }

        /// v5 (behaviour 40): a new branch pushed to the host's remote, and a Python program
        /// debugged to a breakpoint, a variable read, a step and its end.
        static func gitAndDebug(
            _ model: AppModel, _ project: RemoteProject, branch: String, say: (String) -> Void
        ) async -> Bool {
            func fail(_ step: String) -> Bool {
                say("FAIL \(step) \(model.error ?? "?")")
                return false
            }
            guard await model.run({ try project.createBranch(name: branch) }) != nil,
                let branches = await model.run({ try project.gitBranches() }),
                branches.branches.first(where: \.current)?.name == branch
            else { return fail("create branch") }
            guard let pushed = await model.run({ try project.push() }), pushed.ok else {
                return fail("push")
            }
            say("pushed branch=\(branch)")
            let marks = [Breakpoint(path: "selftest_debug.py", line: 2)]
            guard
                let debug = await model.run({
                    try project.startDebug(name: "selftest-debug", breakpoints: marks)
                })
            else { return fail("debug start") }
            var output = ""
            func settle() async -> DebugState? {
                for _ in 0..<60 {
                    guard let u = await model.run({ try debug.state(waitMs: 500) }) else {
                        return nil
                    }
                    output += u.output
                    switch u.state {
                    case .stopped, .ended: return u.state
                    default: continue
                    }
                }
                return nil
            }
            func value(_ frame: Int64, _ name: String) async -> String? {
                let scopes = await model.run { try debug.variables(frame: frame) } ?? []
                return scopes.flatMap(\.variables).first(where: { $0.name == name })?.value
            }
            guard case .stopped(_, _, _, let frames) = await settle(), let top = frames.first,
                top.path == "selftest_debug.py", top.line == 2
            else { return fail("breakpoint") }
            let a = await value(top.id, "a") ?? "-"
            guard await model.run({ try debug.stepOver() }) != nil,
                case .stopped(_, _, _, let next) = await settle(), let step = next.first
            else { return fail("step over") }
            let total = await value(step.id, "total") ?? "-"
            guard await model.run({ try debug.resume() }) != nil,
                case .ended(let code, _) = await settle()
            else { return fail("continue") }
            say(
                "debug stopped=\(top.line) a=\(a) stepped=\(step.line) total=\(total) "
                    + "exit=\(code.map(String.init) ?? "-") output=\(output.contains("debug result 5"))")
            return true
        }

        /// v5 (behaviour 40): a terminal on the host and a test run with its report.
        static func terminalAndTests(
            _ model: AppModel, _ project: RemoteProject, say: (String) -> Void
        ) async -> Bool {
            func fail(_ step: String) -> Bool {
                say("FAIL \(step) \(model.error ?? "?")")
                return false
            }
            guard let term = await model.run({ try project.openTerminal(cols: 80, rows: 24) })
            else { return fail("terminal") }
            guard
                await model.run({ () throws -> Void in
                    try term.write(text: "echo selftest-$((6*7))")
                    try term.key(key: .enter)
                }) != nil
            else { return fail("terminal write") }
            var shown = ""
            for _ in 0..<40 where !shown.contains("selftest-42") {
                if let out = await model.run({ try term.read(waitMs: 500) }), let t = out.text {
                    shown = t
                }
            }
            guard shown.contains("selftest-42") else { return fail("terminal output") }
            say("terminal output=selftest-42")
            guard await model.run({ try term.closeShell() }) != nil else {
                return fail("terminal close")
            }
            guard let configs = await model.run({ try project.runConfigurations() }),
                let name = configs.tests.first
            else { return fail("no test configuration") }
            guard let run = await model.run({ try project.startRun(name: name) }) else {
                return fail("test run")
            }
            var finished = false
            for _ in 0..<60 where !finished {
                finished = await model.run({ try run.output(waitMs: 500) })?.finished ?? false
            }
            guard finished else { return fail("test run did not end") }
            var report: TestReport?
            for _ in 0..<25 where report == nil {
                report = await Task.detached { run.testReport() }.value
                if report == nil { try? await Task.sleep(for: .milliseconds(200)) }
            }
            guard let report else { return fail("no test report") }
            let c = report.counts
            let failed = report.tests.filter { $0.status == .failed }.map(\.name)
            say(
                "tests \(name) passed=\(c.passed) failed=\(c.failed) skipped=\(c.skipped) "
                    + "failing=\(failed.joined(separator: ","))")
            return true
        }
    }
#endif
