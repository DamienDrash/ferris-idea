import SwiftUI
import UIKit

/// A bar's text grows to the first accessibility size; beyond it, pressing a button long shows it
/// large, as in the system's own bars.
let barSizes = ...DynamicTypeSize.accessibility1

/// The header: project, branch and run widgets, as at the top of the desktop's window.
struct ShellHeader: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @State private var leaving: (() -> Void)?

    var body: some View {
        HStack(spacing: 4) {
            projectWidget
            if shell.branch != nil { branchWidget }
            Spacer(minLength: 0)
            if shell.project != nil { runWidget }
        }
        .font(.subheadline)
        .lineLimit(1)
        .padding(.horizontal, 8)
        .frame(minHeight: max(Tokens.headerHeight, 44))
        .dynamicTypeSize(barSizes)
        .background(Theme.window)
        .confirmationDialog(
            "\(shell.modified.count) files have unsaved changes",
            isPresented: Binding(get: { leaving != nil }, set: { if !$0 { leaving = nil } }),
            titleVisibility: .visible
        ) {
            Button("Discard and leave", role: .destructive) { [leaving] in leaving?() }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var projectWidget: some View {
        Menu {
            ForEach(model.hosts.filter { $0.address != shell.project?.address() }, id: \.address) { host in
                Button("\(host.folder ?? host.address) on \(host.address)") {
                    leave { close(); Task { await model.open(address: host.address) } }
                }
            }
            ForEach(model.phoneProjects.filter { shell.project != nil || $0 != shell.name }, id: \.self) { name in
                Button("\(name) on this iPhone") { leave { close(); Task { _ = await model.openLocal(name) } } }
            }
            Divider()
            Button("Close project") { leave(close) }
        } label: {
            HStack(spacing: 6) {
                Text(shell.name.prefix(1).uppercased())
                    .font(.footnote.bold())
                    .foregroundStyle(Theme.onAccent)
                    .frame(width: 24, height: 24)
                    .background(Theme.accent, in: RoundedRectangle(cornerRadius: Tokens.radiusSelection))
                    .accessibilityHidden(true)
                Text(shell.name).bold()
                Icon("chevron.down", size: 14)
            }
            .widget()
        }
        .accessibilityLabel("Project \(shell.name)")
        .accessibilityIdentifier("project-widget")
        .layoutPriority(1)
    }

    private var branchWidget: some View {
        Menu {
            ForEach(shell.branches?.branches ?? [], id: \.name) { b in
                Button(b.current ? "✓ \(b.name)" : b.name) { Task { await check(out: b.name) } }
                    .disabled(b.current || !shell.rights.contains("vcs-write"))
            }
            Divider()
            Button("Commit, fetch, pull and push…") { shell.show(.commit) }
        } label: {
            HStack(spacing: 4) {
                Icon("branch", size: 16)
                Text(shell.branch ?? "")
                Icon("chevron.down", size: 14)
            }
            .widget()
        }
        .accessibilityLabel("Branch \(shell.branch ?? "")")
    }

    @ViewBuilder private var runWidget: some View {
        if let configs = shell.configs, !configs.names.isEmpty {
            Menu {
                ForEach(configs.names, id: \.self) { name in
                    Button(name == shell.config ? "✓ \(name)" : name) { shell.config = name }
                }
            } label: {
                HStack(spacing: 4) {
                    Text(shell.config ?? "")
                    Icon("chevron.down", size: 14)
                }
                .widget()
            }
            .accessibilityLabel("Run configuration \(shell.config ?? "")")
        }
        if let run = shell.run {
            Button { Task { _ = await model.run { try run.stop() } } } label: { Icon("stop").button() }
                .accessibilityLabel("Stop \(run.name())")
        } else {
            Button {
                shell.starting = shell.config
                shell.show(.run)
            } label: {
                Icon("run").button()
            }
            .accessibilityLabel("Run \(shell.config ?? "")")
            .disabled(!shell.mayRun)
            .opacity(shell.mayRun ? 1 : 0.4)
        }
        Button { shell.show(.debug) } label: { Icon("debug").button() }
            .accessibilityLabel("Debug")
    }

    private func leave(_ go: @escaping () -> Void) {
        if shell.modified.isEmpty { go() } else { leaving = go }
    }

    private func close() {
        if let project = shell.project { model.close(project) } else { model.closeLocal() }
    }

    private func check(out name: String) async {
        guard let project = shell.project else { return }
        _ = await model.run { try project.checkout(name: name) }
        await shell.load()
    }
}

/// The open files; a modified one has a dot, the selected one the desktop's underline.
struct EditorTabs: View {
    @EnvironmentObject private var shell: Shell

    var body: some View {
        ScrollViewReader { scroller in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 0) {
                    ForEach(shell.files) { tab($0).id($0.id) }
                }
            }
            .onChange(of: shell.selected) { _, now in withAnimation { scroller.scrollTo(now) } }
        }
        .dynamicTypeSize(barSizes)
        .background(Theme.island)
        .overlay(alignment: .bottom) { Theme.border.frame(height: 1) }
    }

    private func tab(_ file: OpenFile) -> some View {
        let selected = shell.selected == file.path
        let modified = shell.modified.contains(file.path)
        return HStack(spacing: 0) {
            Button { shell.selected = file.path } label: {
                HStack(spacing: 6) {
                    Icon(Icon.of(file: file.name), size: 16)
                    Text(file.name).font(.subheadline)
                    if modified { Circle().fill(Theme.accent).frame(width: 7, height: 7) }
                }
                .padding(.leading, 12)
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .accessibilityLabel(modified ? "\(file.name), modified" : file.name)
            .accessibilityAddTraits(selected ? .isSelected : [])
            .accessibilityIdentifier("tab \(file.path)")
            Button { shell.askClose(file.path) } label: { Icon("close", size: 16).button() }
                .accessibilityLabel("Close \(file.name)")
        }
        .buttonStyle(.plain)
        .background(selected ? Theme.tabSelected : .clear)
        .overlay(alignment: .bottom) {
            if selected { Theme.tabUnderline.frame(height: Tokens.tabUnderlineHeight) }
        }
    }
}

/// The path and the actions above an editor's text.
struct EditorBar<Actions: View>: View {
    @EnvironmentObject private var shell: Shell
    let file: OpenFile
    @ViewBuilder let actions: () -> Actions

    var body: some View {
        HStack(spacing: 0) {
            Text(file.line.map { "\(file.path):\($0)" } ?? file.path)
                .font(.caption).foregroundStyle(Theme.textMuted)
                .lineLimit(1).truncationMode(.head)
            Spacer(minLength: 8)
            Group {
                actions()
                // The bars come back once the keyboard is gone.
                if shell.typing {
                    Button {
                        UIApplication.shared.sendAction(
                            #selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
                    } label: {
                        Icon("down", size: 20)
                    }
                    .accessibilityLabel("Hide keyboard")
                }
            }
                .font(.subheadline)
                .frame(minWidth: 44, minHeight: 44)
        }
        .padding(.horizontal, 12)
        .dynamicTypeSize(barSizes)
        .background(Theme.island)
    }
}

/// The tool windows' bar at the bottom, in place of the desktop's side stripes.
struct ToolBar: View {
    @EnvironmentObject private var shell: Shell

    var body: some View {
        HStack(spacing: 2) {
            ForEach(shell.tools) { tool in
                let open = shell.tool == tool
                Button { shell.toggle(tool) } label: {
                    VStack(spacing: 2) {
                        Icon(tool.icon, size: 20)
                        Text(tool.title).font(.caption2).lineLimit(1).minimumScaleFactor(0.7)
                    }
                    .foregroundStyle(open ? Theme.text : Theme.textMuted)
                    .frame(maxWidth: .infinity, minHeight: 46)
                    .background(
                        open ? Theme.selection : .clear,
                        in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(open ? .isSelected : [])
                .accessibilityIdentifier("tool \(tool.rawValue)")
                .accessibilityShowsLargeContentViewer {
                    Image(tool.icon)
                    Text(tool.title)
                }
            }
        }
        .padding(.horizontal, 4)
        .padding(.vertical, 2)
        .dynamicTypeSize(barSizes)
        .background(Theme.window)
    }
}

/// The status line: the host and its latency, the branch, the file's problems and encoding.
struct StatusBar: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @State private var details = false

    var body: some View {
        HStack(spacing: 10) {
            if shell.project == nil {
                Text("On this iPhone")
            } else {
                Button { details = true } label: {
                    HStack(spacing: 4) {
                        Icon(model.connected ? "lock" : "offline", size: 13)
                        Text(model.connected ? shell.host : "\(shell.host) not connected")
                        if model.connected, let ms = model.latency { Text("\(ms) ms") }
                    }
                    // The line is lower than a finger: the touch area reaches below it.
                    .frame(height: Tokens.statusHeight)
                    .padding(.bottom, 18).contentShape(Rectangle()).padding(.bottom, -18)
                }
                .buttonStyle(.plain)
                .accessibilityHint("Shows the connection")
                .accessibilityIdentifier("status-host")
            }
            if let branch = shell.branch { Text(branch) }
            Spacer(minLength: 0)
            if let path = shell.selected {
                if let n = shell.problems[path], n > 0 {
                    Icon("problem.warning", size: 13)
                    Text("\(n)").accessibilityLabel("\(n) problems")
                }
                if let caret = shell.carets[path] {
                    Text("\(caret.line):\(caret.column)")
                        .accessibilityLabel("Line \(caret.line), column \(caret.column)")
                        .accessibilityIdentifier("status-caret")
                }
                if !isDatabaseName(name: path) { Text("UTF-8") }
            }
        }
        .font(.caption)
        .foregroundStyle(Theme.textMuted)
        .lineLimit(1)
        .padding(.horizontal, 12)
        .frame(minHeight: Tokens.statusHeight)
        .dynamicTypeSize(barSizes)
        .background(Theme.window)
        .sheet(isPresented: $details) { ConnectionView() }
    }
}

/// The connection behind the status line.
private struct ConnectionView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            PanelList {
                ErrorRow()
                if let project = shell.project {
                    LabeledContent("Host", value: project.address())
                    if let host = model.hosts.first(where: { $0.address == project.address() }) {
                        LabeledContent("Host key") { Text(host.fingerprint).font(Theme.mono(.caption)) }
                    }
                    LabeledContent("State", value: model.connected ? "Connected, encrypted" : "Not connected")
                    LabeledContent("This device may", value: shell.rights.sorted().joined(separator: ", "))
                    Button("Reconnect") { Task { await model.reconnect() } }
                }
            }
            .navigationTitle("Connection")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
    }
}

extension View {
    /// A widget of the header: at least a finger high.
    fileprivate func widget() -> some View {
        foregroundStyle(Theme.text).padding(.horizontal, 4).frame(minHeight: 44).contentShape(Rectangle())
    }

    /// An icon as a button: 44 points each way.
    func button() -> some View { frame(width: 44, height: 44).contentShape(Rectangle()) }
}
