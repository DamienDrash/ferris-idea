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
    @State private var handle = CodeHandle()
    @State private var finding = false
    @State private var marks = FindMarks()
    @State private var history = false
    @State private var preview = false

    var body: some View {
        VStack(spacing: 0) {
            LargeFileNote(text: typed.text)
            if finding, editor != nil {
                FindBar(text: typed.text, marks: $marks, editable: true, apply: replaced) { finding = false }
            }
            if editor != nil {
                CodeEditor(
                    text: $typed.text, path: path, line: file.line, marks: marks, handle: handle, keys: shell.keys,
                    caret: { shell.carets[path] = $0 }, command: command
                )
                .markdownPreview($preview, finding: $finding, project: project, file: file, text: typed.text)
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
        .onChange(of: shell.diskChanges) {
            if shell.changedPaths.contains(path) { Task { await diskChanged() } }
        }
        .onChange(of: [editor != nil, preview], initial: true) { offer() }
        .confirmationDialog(
            "\(path) changed on the phone", isPresented: $conflict, titleVisibility: .visible
        ) {
            Button("Overwrite", role: .destructive) { Task { await save(overwrite: true) } }
            Button("Reload") { Task { await reload() } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("The file was changed or removed since it was opened.")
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

    /// The bars, the tab's menu and More act on the open file through these.
    private func offer() {
        guard editor != nil else { return }
        var more: [(name: String, act: () -> Void)] = [("Save", { Task { await save(overwrite: false) } })]
        if offersMarkdownPreview(path) { more.append((preview ? "Edit" : "Preview", { preview.toggle() })) }
        more += [("Find and replace", { finding.toggle() }), ("Local history", { history = true })]
        shell.actions[path] = FileActions(
            step: { undo in Task { await step(undo: undo) } }, more: more,
            type: {
                preview = false
                DispatchQueue.main.async { handle.type() }
            })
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

    /// The file was written behind the editor: shown again, or, with unsaved changes, asked.
    private func diskChanged() async {
        pause?.cancel()
        await flush()
        await refreshModified()
        if modified || typed.pending { conflict = true } else { await reload(keepTyped: true) }
    }

    /// `keepTyped`: nobody asked, so what was typed meanwhile stays.
    private func reload(keepTyped: Bool = false) async {
        guard let editor else { return }
        if let now = await model.run({ try editor.reload() }), !(keepTyped && typed.pending) {
            typed.show(now)
        }
        await refreshModified()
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
