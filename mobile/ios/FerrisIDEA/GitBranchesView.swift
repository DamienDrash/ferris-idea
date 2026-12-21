import SwiftUI

/// Branches, fetch, pull and push (SPEC-0326 v5 behaviours 32, 33 and 39).
struct BranchesSection: View {
    @EnvironmentObject private var model: AppModel
    let project: RemoteProject
    var changed: () async -> Void
    @State private var branches: GitBranches?
    @State private var newBranch = ""
    @State private var deleting: String?
    @State private var result: String?

    var body: some View {
        let rights = project.rights()
        let write = rights.contains("vcs-write")
        Section("Branches") {
            if let branches {
                ForEach(branches.branches, id: \.name) { b in
                    HStack {
                        Icon("branch")
                        Text(b.name).font(Theme.mono(.body)).bold(b.current)
                        if b.current { Text("current").font(.caption) }
                        if b.remote { Text("remote").font(.caption) }
                        Spacer()
                        Text(b.target).font(Theme.mono(.caption))
                    }
                    .swipeActions {
                        if write && !b.current {
                            Button("Switch") { Task { await act { try project.checkout(name: b.name) } } }
                        }
                        if write && !b.current && !b.remote {
                            Button("Delete", role: .destructive) { deleting = b.name }
                        }
                    }
                }
            }
            if write {
                HStack {
                    TextField("New branch", text: $newBranch)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    Button("Create") {
                        let name = newBranch
                        Task {
                            await act { try project.createBranch(name: name) }
                            newBranch = ""
                        }
                    }
                    .disabled(newBranch.isEmpty)
                }
            }
            HStack {
                Button("Fetch") { Task { await report { try project.fetch() } } }.disabled(!write)
                Spacer()
                Button("Pull") { Task { await report { try project.pull(rebase: false) } } }
                    .disabled(!write)
                Spacer()
                Button("Push") { Task { await report { try project.push() } } }
                    .disabled(!rights.contains("push"))
            }
            .buttonStyle(.borderless)
            if let result { Text(result).font(Theme.mono(.caption)) }
        }
        .task { await load() }
        .confirmationDialog(
            "Delete branch \(deleting ?? "")?",
            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
            titleVisibility: .visible
        ) {
            Button("Delete", role: .destructive) {
                let name = deleting ?? ""
                Task { await report { try project.deleteBranch(name: name) } }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    func load() async {
        let project = self.project
        branches = await model.run { try project.gitBranches() }
    }

    private func act(_ work: @escaping @Sendable () throws -> Void) async {
        if await model.run(work) != nil { result = nil }
        await load()
        await changed()
    }

    private func report(_ work: @escaping @Sendable () throws -> GitOutcome) async {
        if let o = await model.run(work) {
            result = (o.ok ? "" : "Not done. ") + (o.output.isEmpty ? "Done." : o.output)
            if !o.conflicts.isEmpty { result! += "\nConflicts: \(o.conflicts.joined(separator: ", "))" }
        }
        await load()
        await changed()
    }
}
