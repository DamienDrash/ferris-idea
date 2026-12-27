import SwiftUI

/// Other projects, and the way out of this one.
struct ProjectEntries: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell

    var body: some View {
        ForEach(model.hosts.filter { $0.address != shell.project?.address() }, id: \.address) { host in
            Button("\(host.folder ?? host.address) on \(host.address)") {
                shell.leave { close(); Task { await model.open(address: host.address) } }
            }
        }
        ForEach(model.phoneProjects.filter { shell.project != nil || $0 != shell.name }, id: \.self) { name in
            Button("\(name) on this iPhone") { shell.leave { close(); Task { _ = await model.openLocal(name) } } }
        }
        Divider()
        Button("Close project") { shell.leave(close) }
    }

    private func close() {
        if let project = shell.project { model.close(project) } else { model.closeLocal() }
    }
}

struct BranchEntries: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell

    var body: some View {
        ForEach(shell.branches?.branches ?? [], id: \.name) { b in
            Button(b.current ? "✓ \(b.name)" : b.name) { Task { await check(out: b.name) } }
                .disabled(b.current || !shell.rights.contains("vcs-write"))
        }
        Divider()
        Button("Commit, fetch, pull and push…") { shell.show(.commit) }
    }

    private func check(out name: String) async {
        guard let project = shell.project else { return }
        _ = await model.run { try project.checkout(name: name) }
        await shell.load()
    }
}

/// The configurations, the chosen one marked, and Debug (behaviour 21).
struct RunEntries: View {
    @EnvironmentObject private var shell: Shell

    var body: some View {
        ForEach(shell.configs?.names ?? [], id: \.self) { name in
            Button(name == shell.config ? "✓ \(name)" : name) { shell.config = name }
        }
        Button { shell.show(.debug) } label: { Label("Debug…", image: "debug") }
    }
}

/// What can be done with an open file: in the menu of its tab and in More, as "This file".
struct FileEntries: View {
    @EnvironmentObject private var shell: Shell
    let path: String

    var body: some View {
        let actions = shell.actions[path]
        ForEach(actions?.more ?? [], id: \.name) { entry in Button(entry.name, action: entry.act) }
        if let step = actions?.step {
            if !shell.place.undo { Button("Undo") { step(true) } }
            Button("Redo") { step(false) }
        }
        Button("Close \((path as NSString).lastPathComponent)") { shell.askClose(path) }
    }
}

/// Everything that has no place of its own in this frame.
struct MoreEntries: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let frame: ShellFrame

    var body: some View {
        if shell.project != nil, !frame.bars.flatMap(\.controls).contains(where: { $0.control == .configuration }) {
            Section { RunEntries() }
        }
        if let path = shell.selected { Section("This file") { FileEntries(path: path) } }
        Section {
            if shell.project != nil { Button("Connection") { shell.showsConnection = true } }
            Button("Close project") {
                shell.leave { if let project = shell.project { model.close(project) } else { model.closeLocal() } }
            }
        }
    }
}
