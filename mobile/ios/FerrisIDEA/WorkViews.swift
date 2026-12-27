import SwiftUI

/// A file of the host in an editor tab (SPEC-0326 v4 behaviours 16 to 18, 24; SPEC-0382
/// behaviour 5).
struct EditorView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @Environment(\.scenePhase) private var phase
    let project: RemoteProject
    let file: OpenFile
    private var path: String { file.path }
    @State private var editor: RemoteEditor?
    @StateObject private var typed = TypedText()
    @State private var other: String?
    @State private var pause: Task<Void, Never>?
    @State private var modified = false
    @State private var conflict = false
    @State private var handle = CodeHandle()
    @State private var showingProblems = false
    @State private var finding = false
    @State private var marks = FindMarks()
    @State private var problems: [Problem] = []
    /// The line whose problems a tap in the gutter shows.
    @State private var problemLine: Int?

    var body: some View {
        VStack(spacing: 0) {
            LargeFileNote(text: typed.text)
            if finding, let editor {
                FindBar(text: typed.text, marks: $marks, editable: !editor.isReadOnly(), apply: replaced) {
                    finding = false
                }
            }
            if let editor {
                CodeEditor(
                    text: $typed.text, path: path, line: file.line, editable: !editor.isReadOnly(), marks: marks,
                    problems: problems, handle: handle, keys: shell.keys, caret: { shell.carets[path] = $0 },
                    problemTapped: { problemLine = $0 }, command: command
                )
                .onChange(of: typed.text) {
                    guard typed.pending else { return }
                    modified = true
                    pause?.cancel()
                    pause = Task {
                        try? await Task.sleep(for: .milliseconds(500))
                        if !Task.isCancelled { await flush() }
                    }
                }
            } else {
                ScrollView {
                    Text(other ?? "")
                        .font(Theme.mono(.body))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding()
                }
            }
        }
        .background(Theme.editorBackground)
        // Off the screen the app may be suspended: hand over what was typed before that.
        .onChange(of: phase) { _, now in if now == .background { Task { await flush() } } }
        .onChange(of: modified) { _, now in shell.mark(path, modified: now) }
        .sheet(isPresented: $showingProblems) {
            if let editor { ProblemsView(editor: editor) }
        }
        .onChange(of: editor.map { $0.isReadOnly() }, initial: true) { _, readOnly in offer(readOnly) }
        .confirmationDialog(
            "\(path) changed on the host", isPresented: $conflict, titleVisibility: .visible
        ) {
            Button("Overwrite", role: .destructive) { Task { await save(overwrite: true) } }
            Button("Reload") { Task { await reload() } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog(
            "Unsaved changes in \(file.name)", isPresented: shell.closing(path),
            titleVisibility: .visible
        ) {
            Button("Save") {
                Task {
                    if await save(overwrite: false) { shell.close(path) }
                }
            }
            Button("Close without saving", role: .destructive) { shell.close(path) }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(sharedTextNote)
        }
        .alert(
            problemLine.map { "Line \($0)" } ?? "", isPresented: Binding { problemLine != nil } set: { if !$0 { problemLine = nil } }
        ) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(problems.filter { Int($0.line) == problemLine && $0.severity != .weak }.map(\.message).joined(separator: "\n"))
        }
        .task {
            await open()
            // The problems again every few seconds while the file is open (behaviour 14).
            while !Task.isCancelled {
                if shell.selected == path || shell.problems[path] == nil { await countProblems() }
                try? await Task.sleep(for: .seconds(10))
            }
        }
        .onDisappear {
            pause?.cancel()
            if let editor { Task.detached { try? editor.closeDocument() } }
        }
    }

    /// The bars, the tab's menu and More act on the open file through these. `nil`: it is not open yet.
    private func offer(_ readOnly: Bool?) {
        guard let readOnly else { return }
        var more: [(name: String, act: () -> Void)] = readOnly ? [] : [("Save", { Task { await save(overwrite: false) } })]
        more += [("Find and replace", { finding.toggle() }), (problemsEntry, { showingProblems = true })]
        shell.actions[path] = FileActions(
            step: readOnly ? nil : { undo in Task { await step(undo: undo) } }, more: more,
            type: readOnly ? nil : { [handle] in handle.type() })
    }

    /// The problems of the file for the status line (behaviour 5).
    private func countProblems() async {
        guard let editor else { return }
        let found = try? await Task.detached { try editor.problems() }.value
        // A file over 1 MB gets no marks (behaviour 15); the count stays.
        problems = typed.text.utf8.count > 1 << 20 ? [] : found?.items ?? problems
        shell.problems[path] = found?.items.filter { $0.severity != .weak }.count
    }

    /// Ctrl and a letter from the key bar, as in the desktop keymap (behaviour 13).
    private func command(_ key: Character) {
        switch key {
        case "z": Task { await step(undo: true) }
        case "y": Task { await step(undo: false) }
        case "s": Task { await save(overwrite: false) }
        case "f": finding = true
        default: break
        }
    }

    /// A replace of the find bar, as one undo step.
    private func replaced(_ now: String) {
        let from = typed.text
        pause?.cancel()
        Task {
            // What was typed before stays a step of its own.
            guard await flush(), typed.text == from else { return }
            typed.text = now
            modified = true
            await flush()
        }
    }

    private func refreshModified() async {
        guard let editor else { return }
        modified = await model.run({ try editor.isModified() }) ?? modified
    }

    private func open() async {
        let project = self.project
        let path = self.path
        do {
            let opened = try await Task.detached { try project.openEditor(path: path) }.value
            let shown = try await Task.detached { try opened.text() }.value
            editor = opened
            typed.show(shown)
            if (try? await Task.detached { try opened.hasLocalVersion() }.value) == true {
                modified = true
                conflict = true
            }
        } catch MobileError.NotText {
            let file = await model.run { try project.readFile(path: path) }
            other = file.map { "This file is not text (\($0.size) bytes)." }
        } catch {
            model.error = describe(error)
        }
    }

    /// Sends what was typed since the last time; another client's change stays in the text.
    @discardableResult
    private func flush() async -> Bool {
        guard let editor else { return false }
        return await typed.flush { base, now in
            await model.run({ try editor.typeText(base: base, text: now) })
        }
    }

    private func step(undo: Bool) async {
        guard await flush(), let editor else { return }
        if let now = await model.run({ try undo ? editor.undo() : editor.redo() }), let now {
            typed.show(now)
        }
        await refreshModified()
    }

    @discardableResult
    private func save(overwrite: Bool) async -> Bool {
        pause?.cancel()
        guard await flush(), let editor else { return false }
        switch await model.run({ try editor.save(overwrite: overwrite) }) {
        case .saved:
            if overwrite, let now = await model.run({ try editor.text() }), !typed.pending {
                typed.show(now)
            }
            // Something may have been typed while the file was written.
            modified = typed.pending
            await countProblems()
            return true
        case .conflict:
            conflict = true
        case nil:
            break
        }
        return false
    }

    private func reload() async {
        guard let editor else { return }
        if let outcome = await model.run({ try editor.reload() }) {
            typed.show(outcome.text)
            if outcome.othersUnsaved {
                model.notice = "Another window has unsaved changes in \(path); they stay."
            }
        }
        await refreshModified()
    }
}

/// Search in the host's files (v4 behaviour 19).
struct SearchView: View {
    @EnvironmentObject private var model: AppModel
    let project: RemoteProject
    @State private var query = ""
    @State private var regex = false
    @State private var matchCase = false
    @State private var result: SearchResult?

    var body: some View {
        PanelList {
            Section {
                TextField("Text to find", text: $query)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .onSubmit { Task { await search() } }
                Toggle("Regular expression", isOn: $regex)
                Toggle("Match case", isOn: $matchCase)
            }
            if let result {
                Section(
                    "\(result.total) matches\(result.truncated ? " (first 500)" : "")"
                ) {
                    ForEach(result.files, id: \.path) { file in
                        ForEach(Array(file.matches.enumerated()), id: \.offset) { _, m in
                            OpenRow(path: file.path, line: m.line) {
                                VStack(alignment: .leading) {
                                    Text("\(file.path):\(m.line)").font(.caption)
                                    Text(m.text.trimmingCharacters(in: .whitespaces))
                                        .font(Theme.mono(.body)).lineLimit(2)
                                }
                            }
                        }
                    }
                }
                if let note = result.notSearched { Text(note).font(.caption) }
            }
        }
        .toolPage("Search")
    }

    private func search() async {
        let (project, query, regex, matchCase) = (self.project, self.query, self.regex, self.matchCase)
        guard !query.isEmpty else { return }
        result = await model.run {
            try project.search(query: query, regex: regex, caseSensitive: matchCase)
        }
    }
}

/// The host's run configurations, one run's output and a test run's results (v4 behaviour 20,
/// v5 behaviour 31).
struct RunView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let project: RemoteProject
    private var configs: RunConfigurations? { shell.configs }
    private var run: RemoteRun? { shell.run }
    @State private var output = ""
    @State private var state = ""
    @State private var finished = ""
    @State private var report: TestReport?

    var body: some View {
        PanelList {
            if let configs {
                if !configs.trusted {
                    Text("The host does not trust this project, so it runs none of its code. Trust it on the computer.")
                        .font(.footnote)
                }
                Section("Configurations") {
                    ForEach(configs.names, id: \.self) { name in
                        Button {
                            Task { await start(name) }
                        } label: {
                            HStack(spacing: 8) {
                                Icon("run")
                                Text(name)
                                if configs.tests.contains(name) { Text("tests").font(.caption) }
                            }
                        }
                        .disabled(!shell.rights.contains("run") || run != nil)
                    }
                }
            }
            if let run {
                Section("\(run.name()) \(state)") {
                    Text(output).font(Theme.mono(.caption)).textSelection(.enabled)
                    Button("Stop", role: .destructive) {
                        Task { _ = await model.run({ try run.stop() }) }
                    }
                }
            }
            if let report { TestReportView(report: report) }
            if !finished.isEmpty {
                Section(state) {
                    Text(finished).font(Theme.mono(.caption)).textSelection(.enabled)
                }
            }
        }
        .toolPage("Run")
        .refreshable { await load() }
        .whenShown(.run) { await load() }
        // The Run key (behaviour 21).
        .onChange(of: shell.starting, initial: true) { _, name in
            guard let name, run == nil else { return }
            shell.starting = nil
            Task { await start(name) }
        }
    }

    private func load() async {
        let project = self.project
        shell.configs = await model.run { try project.runConfigurations() } ?? shell.configs
    }

    private func start(_ name: String) async {
        let project = self.project
        guard let started = await model.run({ try project.startRun(name: name) }) else { return }
        shell.run = started
        shell.runs = Running(name: name, tool: .run, id: started.id(), since: .now) { try started.stop() }
        output = ""
        finished = ""
        report = nil
        state = "running"
        state = await followRun {
            try await Task.detached { try started.output(waitMs: 500) }.value
        } reconnect: { pause in
            guard model.shows(project) else { return false }
            model.connected = false
            await model.reconnect()
            // The host ends the runs of a device whose access it withdrew: nothing to wait for.
            if model.refused { return false }
            if !model.connected { try? await Task.sleep(for: .seconds(pause)) }
            return model.shows(project)
        } show: { text, now in
            output += text
            if output.utf8.count > 1 << 20 { output = String(output.suffix(1 << 19)) }
            state = now
        }
        // The report arrives right after the end of the output (v5 behaviour 31).
        for _ in 0..<10 where report == nil {
            report = await Task.detached { started.testReport() }.value
            if report == nil { try? await Task.sleep(for: .milliseconds(200)) }
        }
        finished = output
        shell.run = nil
        shell.runs = nil
        // Asked for while this one ran (behaviour 21).
        shell.starting = shell.again
        shell.again = nil
    }
}

/// Changed files and a commit (v4 behaviour 21), branches, fetch, pull and push (v5).
struct GitView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let project: RemoteProject
    @State private var status: GitStatus?
    @State private var message = ""
    @State private var done: String?

    var body: some View {
        PanelList {
            if let status {
                Section("Branch \(status.branch ?? "(detached)")") {
                    if status.files.isEmpty { Text("No changes") }
                    ForEach(status.files, id: \.path) { f in
                        HStack {
                            Text(f.path).font(Theme.mono(.body))
                            Spacer()
                            Text([f.staged, f.unstaged].compactMap { $0 }.joined(separator: " / "))
                                .font(.caption)
                        }
                    }
                }
                if !status.files.isEmpty && project.rights().contains("vcs-write") {
                    Section("Commit all changes") {
                        TextField("Message", text: $message, axis: .vertical)
                        Button("Commit") { Task { await commit() } }.disabled(message.isEmpty)
                    }
                }
            }
            if let done { Text("Committed \(done)") }
            BranchesSection(project: project) {
                await load()
                await shell.load()
            }
        }
        .toolPage("Commit")
        .refreshable { await load() }
        .whenShown(.commit) { await load() }
    }

    private func load() async {
        let project = self.project
        status = await model.run { try project.gitStatus() }
    }

    private func commit() async {
        let (project, message) = (self.project, self.message)
        if let id = await model.run({ try project.commit(message: message, paths: []) }) {
            done = id
            self.message = ""
            await load()
        }
    }
}
