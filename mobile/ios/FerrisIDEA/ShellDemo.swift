#if DEBUG
    import Foundation

    /// A host that exists only in this process, for the UI tests of the frame: long names of the project,
    /// the branch and the run configuration, a file with a problem, a run that goes on until it is stopped.
    /// Debug builds only (`FERRIS_IDEA_UITEST_SHELL`; `read` there leaves out the right to run,
    /// `room` lists two runs of another member, of which one may be stopped, and a program in a terminal).
    final class ShellDemo: RemoteProject, @unchecked Sendable {
        @MainActor static func openIfAsked(_ model: AppModel) {
            guard ProcessInfo.processInfo.environment["FERRIS_IDEA_UITEST_SHELL"] != nil else { return }
            model.screen = .project(ShellDemo(noHandle: NoHandle()))
        }

        override func address() -> String { "studio.local:7443" }
        override func name() -> String { "warehouse-reports" }
        override func rights() -> [String] { [
                ProcessInfo.processInfo.environment["FERRIS_IDEA_UITEST_SHELL"] == "read" ? "read" : "run", "read", "edit",
            ] }
        override func list(path: String) throws -> [RemoteEntry] {
            path != "."
                ? []
                : [RemoteEntry(name: "src", path: "src", kind: .directory, size: 0)]
                    + ["import_orders.py", "README.md", "pyproject.toml"].map {
                        RemoteEntry(name: $0, path: $0, kind: .file, size: 900)
                    }
        }
        override func openEditor(path: String) throws -> RemoteEditor { DemoEditor(noHandle: RemoteEditor.NoHandle()) }
        override func startRun(name: String) throws -> RemoteRun { DemoRun(noHandle: RemoteRun.NoHandle()) }
        override func openTerminal(cols: UInt16, rows: UInt16) throws -> RemoteTerminal {
            DemoTerminal(noHandle: RemoteTerminal.NoHandle())
        }
        override func gitStatus() throws -> GitStatus { throw MobileError.Remote(message: "No Git in the demo") }
        override func gitBranches() throws -> GitBranches {
            GitBranches(
                branches: [GitBranch(name: "release-candidate", remote: false, current: true, target: "1a2b3c4")],
                detached: false)
        }
        override func runConfigurations() throws -> RunConfigurations {
            RunConfigurations(names: ["warehouse import"], tests: [], trusted: true, problems: [])
        }
        private let lock = NSLock()
        private var others = ProcessInfo.processInfo.environment["FERRIS_IDEA_UITEST_SHELL"] != "room" ? [] : [
            RunningWork(kind: .run, id: "r7", name: "nightly report", own: false, by: "Vera", seconds: 600, canStop: true),
            RunningWork(kind: .run, id: "r8", name: "price check", own: false, by: "Vera", seconds: 60, canStop: false),
            RunningWork(
                kind: .terminal, id: "t1", name: "/srv/warehouse-reports", own: true, by: nil, seconds: nil, canStop: true),
        ]
        override func running() throws -> [RunningWork] { lock.withLock { others } }
        override func stopRunning(kind: RunningKind, id: String) throws {
            lock.withLock { others.removeAll { $0.kind == kind && $0.id == id } }
        }
        override func disconnect() {}
        override func reconnect() throws -> Reconnection { .alive }
    }

    private final class DemoEditor: RemoteEditor, @unchecked Sendable {
        private static let start =
            "import csv\nfrom pathlib import Path\n\n\n"
            + (1...12).map {
                "def import_part_\($0)(path: Path) -> int:\n    # One row per order\n    with path.open() as file:\n"
                    + "        rows = list(csv.DictReader(file))\n    return len(rows)\n\n\n"
            }.joined()
        private let lock = NSLock()
        private var now = DemoEditor.start

        override func isReadOnly() -> Bool { false }
        override func text() throws -> String { lock.withLock { now } }
        override func hasLocalVersion() throws -> Bool { false }
        override func isModified() throws -> Bool { lock.withLock { now != Self.start } }
        override func typeText(base: String, text: String) throws -> String {
            lock.withLock { now = text }
            return text
        }
        override func undo() throws -> String? {
            lock.withLock { now = Self.start }
            return Self.start
        }
        override func problems() throws -> Problems {
            Problems(
                items: [Problem(severity: .warning, message: "Unused import", line: 2, column: 1, source: "ruff")], server: nil)
        }
        override func closeDocument() throws {}
    }

    private final class DemoRun: RemoteRun, @unchecked Sendable {
        private let ended = DispatchSemaphore(value: 0)
        private var said = false

        override func id() -> String { "r1" }
        override func name() -> String { "warehouse import" }
        override func output(waitMs: UInt32) throws -> RunOutput {
            if !said {
                said = true
                return RunOutput(stdout: "importing\n", stderr: "", finished: false, exitCode: nil, lost: false)
            }
            let done = ended.wait(timeout: .now() + .milliseconds(Int(waitMs))) == .success
            return RunOutput(stdout: "", stderr: "", finished: done, exitCode: done ? 0 : nil, lost: false)
        }
        override func testReport() -> TestReport? { nil }
        override func stop() throws { ended.signal() }
    }

    /// Repeats what is typed; `exit` ends it.
    private final class DemoTerminal: RemoteTerminal, @unchecked Sendable {
        private let lock = NSLock()
        private var (text, typed, ended) = ("$ ", "", false)

        override func read(waitMs: UInt32) throws -> TerminalOutput {
            Thread.sleep(forTimeInterval: 0.1)
            return lock.withLock { TerminalOutput(text: text, ended: ended, exitCode: ended ? 0 : nil, reason: nil) }
        }
        override func write(text: String) throws { lock.withLock { typed += text } }
        override func key(key: TerminalKey) throws {
            guard key == .enter else { return }
            lock.withLock {
                (text, ended) = (text + typed + "\n" + (typed == "exit" ? "" : "$ "), typed == "exit")
                typed = ""
            }
        }
        override func closeShell() throws { lock.withLock { ended = true } }
    }
#endif
