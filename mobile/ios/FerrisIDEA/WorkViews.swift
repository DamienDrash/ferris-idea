import SwiftUI

/// A file of the host in an editor (SPEC-0326 v4 behaviours 16 to 18, 24).
struct EditorView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let project: RemoteProject
    let path: String
    var line: UInt32?
    @State private var editor: RemoteEditor?
    @State private var text = ""
    @State private var sent = ""
    @State private var other: String?
    @State private var pause: Task<Void, Never>?
    @State private var modified = false
    @State private var conflict = false
    @State private var leaving = false

    var body: some View {
        Group {
            if let editor, !editor.isReadOnly() {
                TextEditor(text: $text)
                    .font(.body.monospaced())
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .accessibilityIdentifier("editor")
                    .onChange(of: text) { _, now in
                        guard now != sent else { return }
                        modified = true
                        pause?.cancel()
                        pause = Task {
                            try? await Task.sleep(for: .milliseconds(500))
                            if !Task.isCancelled { await flush() }
                        }
                    }
            } else {
                ScrollView {
                    Text(other ?? text)
                        .font(.body.monospaced())
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding()
                        .accessibilityIdentifier("file-text")
                }
            }
        }
        .navigationTitle(line.map { "\(path):\($0)" } ?? path)
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(modified)
        .toolbar {
            if modified {
                ToolbarItem(placement: .topBarLeading) { Button("Back") { leaving = true } }
            }
            if let editor, !editor.isReadOnly() {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button { Task { await step(undo: true) } } label: {
                        Image(systemName: "arrow.uturn.backward")
                    }
                    .accessibilityLabel("Undo")
                    Button { Task { await step(undo: false) } } label: {
                        Image(systemName: "arrow.uturn.forward")
                    }
                    .accessibilityLabel("Redo")
                    Button("Save") { Task { await save(overwrite: false) } }
                }
            }
        }
        .safeAreaInset(edge: .top) {
            if let error = model.error {
                Text(error).foregroundStyle(.red).font(.footnote).padding(.horizontal)
            }
        }
        .confirmationDialog(
            "\(path) changed on the host", isPresented: $conflict, titleVisibility: .visible
        ) {
            Button("Overwrite", role: .destructive) { Task { await save(overwrite: true) } }
            Button("Reload") { Task { await reload() } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog("Unsaved changes", isPresented: $leaving, titleVisibility: .visible) {
            Button("Save") {
                Task {
                    if await save(overwrite: false) { dismiss() }
                }
            }
            Button("Discard", role: .destructive) { dismiss() }
            Button("Cancel", role: .cancel) {}
        }
        .task { await open() }
        .onDisappear {
            pause?.cancel()
            if let editor { Task.detached { try? editor.closeDocument() } }
        }
    }

    private func show(_ now: String) {
        sent = now
        text = now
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
            show(shown)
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
    private func flush() async {
        guard let editor, text != sent else { return }
        let typed = text
        sent = typed
        if let merged = await model.run({ try editor.setText(text: typed) }), merged != typed,
            text == typed
        {
            show(merged)
        }
    }

    private func step(undo: Bool) async {
        await flush()
        guard let editor else { return }
        if let now = await model.run({ try undo ? editor.undo() : editor.redo() }), let now {
            show(now)
        }
        await refreshModified()
    }

    @discardableResult
    private func save(overwrite: Bool) async -> Bool {
        pause?.cancel()
        await flush()
        guard let editor else { return false }
        switch await model.run({ try editor.save(overwrite: overwrite) }) {
        case .saved:
            if overwrite, let now = await model.run({ try editor.text() }) { show(now) }
            modified = false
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
            show(outcome.text)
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
        List {
            ErrorRow()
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
                            NavigationLink {
                                EditorView(project: project, path: file.path, line: m.line)
                            } label: {
                                VStack(alignment: .leading) {
                                    Text("\(file.path):\(m.line)").font(.caption)
                                    Text(m.text.trimmingCharacters(in: .whitespaces))
                                        .font(.body.monospaced()).lineLimit(2)
                                }
                            }
                        }
                    }
                }
                if let note = result.notSearched { Text(note).font(.caption) }
            }
        }
        .navigationTitle("Search")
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
    let project: RemoteProject
    @State private var configs: RunConfigurations?
    @State private var run: RemoteRun?
    @State private var output = ""
    @State private var state = ""
    @State private var finished = ""
    @State private var report: TestReport?

    var body: some View {
        List {
            ErrorRow()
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
                            Label(
                                name,
                                systemImage: configs.tests.contains(name) ? "checklist" : "play")
                        }
                        .disabled(!project.rights().contains("run") || run != nil)
                    }
                }
            }
            if let run {
                Section("\(run.name()) \(state)") {
                    Text(output).font(.caption.monospaced()).textSelection(.enabled)
                    Button("Stop", role: .destructive) {
                        Task { _ = await model.run({ try run.stop() }) }
                    }
                }
            }
            if let report { TestReportView(report: report) }
            if !finished.isEmpty {
                Section(state) {
                    Text(finished).font(.caption.monospaced()).textSelection(.enabled)
                }
            }
        }
        .navigationTitle("Run")
        .refreshable { await load() }
        .task { await load() }
    }

    private func load() async {
        let project = self.project
        configs = await model.run { try project.runConfigurations() }
    }

    private func start(_ name: String) async {
        let project = self.project
        guard let started = await model.run({ try project.startRun(name: name) }) else { return }
        run = started
        output = ""
        finished = ""
        report = nil
        state = "running"
        while let now = try? await Task.detached(operation: { try started.output(waitMs: 500) })
            .value
        {
            output += now.stdout + now.stderr
            if output.utf8.count > 1 << 20 { output = String(output.suffix(1 << 19)) }
            if now.finished {
                state = now.exitCode.map { "exited with \($0)" } ?? "ended"
                break
            }
            if Task.isCancelled { break }
        }
        // The report arrives right after the end of the output (v5 behaviour 31).
        for _ in 0..<10 where report == nil && state != "running" {
            report = await Task.detached { started.testReport() }.value
            if report == nil { try? await Task.sleep(for: .milliseconds(200)) }
        }
        finished = output
        run = nil
        if state == "running" { state = "lost; reconnect and look again" }
    }
}

/// Changed files and a commit (v4 behaviour 21), branches, fetch, pull and push (v5).
struct GitView: View {
    @EnvironmentObject private var model: AppModel
    let project: RemoteProject
    @State private var status: GitStatus?
    @State private var message = ""
    @State private var done: String?

    var body: some View {
        List {
            ErrorRow()
            if let status {
                Section("Branch \(status.branch ?? "(detached)")") {
                    if status.files.isEmpty { Text("No changes") }
                    ForEach(status.files, id: \.path) { f in
                        HStack {
                            Text(f.path).font(.body.monospaced())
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
            BranchesSection(project: project) { await load() }
        }
        .navigationTitle("Git")
        .refreshable { await load() }
        .task { await load() }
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
