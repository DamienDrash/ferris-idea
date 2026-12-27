import SwiftUI

/// The local mode, Ferris IDEA Lite, on the iPhone (SPEC-0326 v8 behaviours 54 to 57): projects in
/// the app's own storage, no host and no connection. The iPhone app runs no code (v7 behaviour 48).
extension AppModel {
    /// The projects, one folder each, below the app's Documents.
    static var projectsFolder: String {
        URL.documentsDirectory.appending(path: "Projects", directoryHint: .isDirectory)
            .path(percentEncoded: false)
    }

    /// Their local histories, below Application Support, outside every project (behaviour 41).
    static var historyFolder: String {
        URL.applicationSupportDirectory.appending(path: "LocalHistory", directoryHint: .isDirectory)
            .path(percentEncoded: false)
    }

    func refreshLocal() async {
        let base = Self.projectsFolder
        phoneProjects = await run { try localProjects(projects: base) } ?? []
    }

    @discardableResult
    func createLocal(_ name: String) async -> Bool {
        if let problem = localProjectNameProblem(name: name) {
            error = problem
            return false
        }
        let base = Self.projectsFolder
        guard await run({ try createLocalProject(projects: base, name: name) }) != nil else {
            return false
        }
        await refreshLocal()
        return await openLocal(name)
    }

    @discardableResult
    func openLocal(_ name: String) async -> Bool {
        let (base, states) = (Self.projectsFolder, Self.historyFolder)
        guard
            let project = await run({
                try openNamedLocalProject(projects: base, states: states, name: name)
            })
        else { return false }
        screen = .local(project, name)
        return true
    }

    func closeLocal() {
        screen = .pair
        Task { await refreshLocal() }
    }
}

/// "On this iPhone" on the start screen: the local projects and a new one (behaviour 54).
struct LocalProjectsSection: View {
    @EnvironmentObject private var model: AppModel
    @State private var name = ""
    @State private var cloning = false

    var body: some View {
        Section("On this iPhone") {
            Button("Clone a repository") { cloning = true }
                .accessibilityIdentifier("clone")
                .sheet(isPresented: $cloning) { CloneSheet() }
            ForEach(model.phoneProjects, id: \.self) { project in
                Button {
                    Task { await model.openLocal(project) }
                } label: {
                    HStack(spacing: 8) { Icon("folder"); Text(project) }
                }
            }
            HStack {
                TextField("New project", text: $name)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .accessibilityIdentifier("new-local-project")
                Button("Create") {
                    Task {
                        if await model.createLocal(name) { name = "" }
                    }
                }
                .disabled(name.isEmpty)
            }
        }
    }
}

/// A project on the phone: files, search and the way to a paired computer for running (b. 55).
struct LocalProjectView: View {
    let project: LocalProject
    let name: String

    var body: some View {
        ShellView(shell: Shell(project: nil, name: name)) { file in
            if isDatabaseName(name: file.path) {
                LocalDatabaseView(project: project, path: file.path)
            } else {
                LocalEditorView(project: project, file: file)
            }
        } window: { tool in
            switch tool {
            case .search: LocalSearchView(project: project)
            case .run: LocalRunView()
            case .commit: LocalGitView(project: project)
            default: LocalFolderView(project: project, name: name, path: "")
            }
        }
        .id(ObjectIdentifier(project))
    }
}

/// A folder of a local project, with new, rename, copy and delete, and at the top finding a file
/// by name (behaviour 55).
struct LocalFolderView: View {
    enum Ask: Identifiable {
        case newFile, newFolder, newDatabase, rename(RemoteEntry), copy(RemoteEntry)
        var id: String {
            switch self {
            case .newFile: "file"
            case .newDatabase: "database"
            case .newFolder: "folder"
            case .rename(let e): "rename " + e.path
            case .copy(let e): "copy " + e.path
            }
        }
    }

    @EnvironmentObject private var model: AppModel
    let project: LocalProject
    let name: String
    let path: String
    @State private var entries: [RemoteEntry] = []
    @State private var query = ""
    @State private var found: FoundFiles?
    @State private var ask: Ask?
    @State private var answer = ""
    @State private var deleting: RemoteEntry?

    var body: some View {
        PanelList {
            HStack(spacing: 8) {
                Icon("search", size: 16)
                TextField("Find a file by name", text: $query)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                    .accessibilityIdentifier("find-file")
            }
            if let found, !query.isEmpty {
                ForEach(found.files, id: \.path) { file in
                    OpenRow(path: file.path) { EntryLabel(name: file.path) }
                }
                if found.truncated { Text("Stopped after 20,000 files").font(.caption) }
            } else {
                ForEach(entries, id: \.path) { entry in row(entry) }
            }
        }
        .onChange(of: query) { _, now in Task { await find(now) } }
        .toolPage(path.isEmpty ? "Project" : path) {
            Menu {
                Button("New file") { start(.newFile) }
                Button("New folder") { start(.newFolder) }
                Button("New database") { start(.newDatabase) }
            } label: {
                Icon("add").button()
            }
            .accessibilityLabel("New")
        }
        .alert(title, isPresented: asking) {
            TextField("Name", text: $answer)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                // Return submits: the first tap on OK can land while the keyboard slides away and
                // the alert moves (hand test 225).
                .submitLabel(.done)
                .onSubmit {
                    let (what, name) = (ask, answer)
                    ask = nil
                    Task { await finish(what, name) }
                }
            // SwiftUI clears `ask` through the binding while it dismisses the alert, before a Task
            // runs: the action takes the question and the name now.
            Button("OK") {
                let (what, name) = (ask, answer)
                Task { await finish(what, name) }
            }
            Button("Cancel", role: .cancel) { ask = nil }
        }
        .confirmationDialog(
            deleting.map { "Delete \($0.name)?" } ?? "", isPresented: isDeleting,
            titleVisibility: .visible
        ) {
            Button("Delete", role: .destructive) {
                let entry = deleting
                Task { await delete(entry) }
            }
            Button("Cancel", role: .cancel) { deleting = nil }
        } message: {
            Text("Every file deleted stays in the local history.")
        }
        .refreshable { await load() }
        .task { await load() }
    }

    @ViewBuilder private func row(_ entry: RemoteEntry) -> some View {
        Group {
            switch entry.kind {
            case .directory:
                NavigationLink {
                    LocalFolderView(project: project, name: name, path: entry.path)
                } label: {
                    EntryLabel(name: entry.name, folder: true)
                }
            case .file:
                OpenRow(path: entry.path) { EntryLabel(name: entry.name) }
            case .link:
                Text(entry.name + " (link, not followed)").foregroundStyle(Theme.textMuted)
            }
        }
        .swipeActions {
            Button("Delete", role: .destructive) { deleting = entry }
            Button("Rename") { start(.rename(entry)) }
            if entry.kind == .file { Button("Copy") { start(.copy(entry)) } }
        }
    }

    private var title: String {
        switch ask {
        case .newFile: "New file"
        case .newFolder: "New folder"
        case .newDatabase: "New database"
        case .rename(let e): "Rename \(e.name)"
        case .copy(let e): "Copy \(e.name) as"
        case nil: ""
        }
    }

    private var asking: Binding<Bool> {
        Binding(get: { ask != nil }, set: { if !$0 { ask = nil } })
    }

    private var isDeleting: Binding<Bool> {
        Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } })
    }

    private func start(_ what: Ask) {
        switch what {
        case .rename(let e): answer = e.name
        case .copy(let e): answer = "Copy of " + e.name
        default: answer = ""
        }
        ask = what
    }

    private func child(_ name: String) -> String { path.isEmpty ? name : path + "/" + name }

    private func finish(_ what: Ask?, _ answer: String) async {
        guard let what, !answer.isEmpty else { return }
        ask = nil
        let (project, target) = (self.project, child(answer))
        switch what {
        case .newFile: _ = await model.run { try project.createFile(path: target) }
        case .newFolder: _ = await model.run { try project.createFolder(path: target) }
        case .newDatabase:
            let file = isDatabaseName(name: answer) ? target : target + ".db"
            _ = await model.run { try project.createDatabase(path: file) }
        case .rename(let e): _ = await model.run { try project.rename(from: e.path, to: target) }
        case .copy(let e): _ = await model.run { try project.copyFile(from: e.path, to: target) }
        }
        await load()
    }

    private func delete(_ entry: RemoteEntry?) async {
        guard let entry else { return }
        deleting = nil
        let project = self.project
        _ = await model.run {
            entry.kind == .directory
                ? try project.deleteFolder(path: entry.path) : try project.delete(path: entry.path)
        }
        await load()
    }

    private func load() async {
        let (project, path) = (self.project, self.path)
        if let list = await model.run({ try project.list(path: path) }) { entries = list }
    }

    private func find(_ text: String) async {
        let project = self.project
        found = text.isEmpty ? nil : await Task.detached { project.findFiles(query: text) }.value
    }
}

/// Search in the project's saved files and replace in the files found (behaviour 56).
struct LocalSearchView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let project: LocalProject
    @State private var query = ""
    @State private var matchCase = false
    @State private var result: SearchResult?
    @State private var replacement = ""
    @State private var confirming = false
    @State private var done: String?

    var body: some View {
        PanelList {
            Section {
                TextField("Text to find", text: $query)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .onSubmit { Task { await search() } }
                Toggle("Match case", isOn: $matchCase)
            }
            if let done { Text(done) }
            if let result {
                Section("\(result.total) matches\(result.truncated ? " (search was cut)" : "")") {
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
                if !result.files.isEmpty {
                    Section("Replace in these \(result.files.count) files") {
                        // In one row, so that both stand above the keyboard.
                        HStack {
                            TextField("Replace with", text: $replacement)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                            Button("Replace all") { confirming = true }.buttonStyle(PanelButton())
                        }
                    }
                }
            }
        }
        .toolPage("Search")
        .confirmationDialog(
            "Replace in \(result?.files.count ?? 0) files?", isPresented: $confirming,
            titleVisibility: .visible
        ) {
            Button("Replace") { Task { await replace() } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Each file's old content stays in the local history.")
        }
    }

    private func search() async {
        let (project, query, matchCase) = (self.project, self.query, self.matchCase)
        guard !query.isEmpty else { return }
        done = nil
        result = await Task.detached { project.search(query: query, caseSensitive: matchCase) }
            .value
    }

    private func replace() async {
        guard let result else { return }
        let (project, query, with, matchCase) = (project, query, replacement, matchCase)
        let paths = result.files.map(\.path)
        guard
            let outcome = await model.run({
                try project.replaceInFiles(
                    paths: paths, query: query, replacement: with, caseSensitive: matchCase)
            })
        else { return }
        // Open editors of these files show what was written.
        shell.changedOnDisk(paths)
        await search()
        done = "Replaced \(outcome.replacements) in \(outcome.files) files"
    }
}

/// Running on the iPhone goes through a paired computer (v7 behaviour 48, v8 behaviour 55).
struct LocalRunView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        PanelList {
            Text(
                "The iPhone app runs no code. Run, test and debug the project on a paired computer."
            )
            Button("Choose a paired computer") { model.closeLocal() }
        }
        .toolPage("Run")
    }
}
