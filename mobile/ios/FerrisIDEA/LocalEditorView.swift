import SwiftUI

/// A file of a local project in an editor: undo, save with the conflict question, find and
/// replace, and the file's local history (SPEC-0326 v8 behaviour 57).
struct LocalEditorView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @Environment(\.scenePhase) private var phase
    let project: LocalProject
    let file: OpenFile
    private var path: String { file.path }
    @State private var editor: LocalEditor?
    @StateObject private var typed = TypedText()
    @State private var other: String?
    @State private var pause: Task<Void, Never>?
    @State private var modified = false
    @State private var conflict = false
    @State private var finding = false
    @State private var history = false

    var body: some View {
        VStack(spacing: 0) {
            EditorBar(file: file) { actions }
            if editor != nil {
                TextEditor(text: $typed.text)
                    .font(Theme.mono(.body))
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .accessibilityIdentifier("editor")
                    .foregroundStyle(Theme.editorText)
                    .scrollContentBackground(.hidden)
                    .background(Theme.editorBackground)
                    .editorFocus()
                    .onChange(of: typed.text) {
                        guard typed.pending else { return }
                        modified = true
                        pause?.cancel()
                        pause = Task {
                            try? await Task.sleep(for: .milliseconds(300))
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
        .safeAreaInset(edge: .top) {
            if let error = model.error {
                Text(error).foregroundStyle(Theme.error).font(.footnote).padding(.horizontal)
            }
        }
        .confirmationDialog(
            "\(path) changed on the phone", isPresented: $conflict, titleVisibility: .visible
        ) {
            Button("Overwrite", role: .destructive) { Task { await save(overwrite: true) } }
            Button("Reload") { Task { await reload() } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Another app changed or removed the file since it was opened.")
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
            Button("Discard", role: .destructive) { shell.close(path) }
            Button("Cancel", role: .cancel) {}
        }
        .sheet(isPresented: $finding) {
            if let editor {
                FindReplaceSheet(editor: editor) { now in
                    typed.show(now)
                    await refreshModified()
                }
            }
        }
        .sheet(isPresented: $history) {
            LocalHistorySheet(project: project, path: path) { id in
                guard let editor else { return }
                await flush()
                if let now = await model.run({ try editor.restore(id: id) }) {
                    typed.show(now)
                    modified = true
                }
            }
        }
        .task { await open() }
        .onDisappear { pause?.cancel() }
    }

    @ViewBuilder private var actions: some View {
        if editor != nil {
            Button("Undo") { Task { await step(undo: true) } }
            Button("Redo") { Task { await step(undo: false) } }
            Button("Save") { Task { await save(overwrite: false) } }
            Menu {
                Button("Find and replace") { finding = true }
                Button("Local history") { history = true }
            } label: {
                Icon("more", size: 20)
            }
            .accessibilityLabel("More")
        }
    }

    private func refreshModified() async {
        guard let editor else { return }
        modified = await Task.detached { editor.isModified() }.value
    }

    private func open() async {
        let (project, path) = (self.project, self.path)
        do {
            let opened = try await Task.detached { try project.openEditor(path: path) }.value
            let shown = await Task.detached { opened.text() }.value
            editor = opened
            typed.show(shown)
        } catch MobileError.NotText {
            let file = await model.run { try project.readFile(path: path) }
            other = file.map { "This file is not text (\($0.size) bytes)." }
        } catch {
            model.error = describe(error)
        }
    }

    /// Hands what was typed since the last time to the core, as one undo step.
    @discardableResult
    private func flush() async -> Bool {
        guard let editor else { return false }
        return await typed.flush { _, now in
            await model.run(quiet: true) { try editor.setText(text: now) }
        }
    }

    private func step(undo: Bool) async {
        pause?.cancel()
        guard await flush(), let editor else { return }
        if let now = await Task.detached(operation: { undo ? editor.undo() : editor.redo() }).value
        {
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
            // Something may have been typed while the file was written.
            modified = typed.pending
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
        if let now = await model.run({ try editor.reload() }) { typed.show(now) }
        await refreshModified()
    }
}

/// Find in the editor's text and replace every match as one undo step, unsaved (v7 b. 50).
struct FindReplaceSheet: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let editor: LocalEditor
    let replaced: (String) async -> Void
    @State private var query = ""
    @State private var replacement = ""
    @State private var matchCase = false
    @State private var matches: [SearchMatch] = []

    var body: some View {
        NavigationStack {
            PanelList {
                TextField("Find", text: $query)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                TextField("Replace with", text: $replacement)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                Toggle("Match case", isOn: $matchCase)
                Section("\(matches.count) matches") {
                    ForEach(Array(matches.prefix(100).enumerated()), id: \.offset) { _, m in
                        Text("\(m.line):\(m.column)  \(m.text)").font(Theme.mono(.caption))
                            .lineLimit(1)
                    }
                }
            }
            .navigationTitle("Find and replace")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Done") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Replace all") { Task { await replaceAll() } }
                        .disabled(matches.isEmpty)
                }
            }
            .task(id: "\(query)\u{0}\(matchCase)") { await find() }
        }
    }

    private func find() async {
        let (editor, query, matchCase) = (editor, query, matchCase)
        matches = await Task.detached { editor.find(query: query, caseSensitive: matchCase) }.value
    }

    private func replaceAll() async {
        let (editor, query, with, matchCase) = (editor, query, replacement, matchCase)
        guard
            await model.run({
                try editor.replaceAll(query: query, replacement: with, caseSensitive: matchCase)
            }) != nil
        else { return }
        await replaced(await Task.detached { editor.text() }.value)
        dismiss()
    }
}

/// The kept versions of a file, newest first; one is shown in the editor to be saved (b. 44).
struct LocalHistorySheet: View {
    @Environment(\.dismiss) private var dismiss
    let project: LocalProject
    let path: String
    let restore: (UInt64) async -> Void
    @State private var versions: [HistoryEntry] = []

    var body: some View {
        NavigationStack {
            PanelList {
                if versions.isEmpty { Text("No kept versions of \(path) yet") }
                ForEach(versions, id: \.id) { v in
                    Button {
                        Task {
                            await restore(v.id)
                            dismiss()
                        }
                    } label: {
                        VStack(alignment: .leading) {
                            Text(
                                Date(timeIntervalSince1970: Double(v.timeMs) / 1000),
                                format: .dateTime)
                            Text("\(reason(v.reason)), \(v.size) bytes").font(.caption)
                        }
                    }
                }
            }
            .navigationTitle("Local history")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Done") { dismiss() } }
            }
            .task {
                let (project, path) = (project, path)
                versions = await Task.detached { project.localHistory(path: path) }.value
            }
        }
    }

    private func reason(_ r: HistoryReason) -> String {
        switch r {
        case .save: "Before a save"
        case .delete: "Before a delete"
        case .replace: "Before a replace"
        }
    }
}
