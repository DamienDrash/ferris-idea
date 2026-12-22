import SwiftUI

/// The tool windows of the bar at the bottom (SPEC-0382 behaviour 5).
enum Tool: String, CaseIterable, Identifiable {
    case project, search, run, commit, terminal, debug

    var id: String { rawValue }
    var title: String { rawValue.capitalized }
    var icon: String { "tw." + rawValue }
}

struct OpenFile: Identifiable, Equatable {
    let path: String
    var line: UInt32?

    var id: String { path }
    var name: String { (path as NSString).lastPathComponent }
}

/// What a project's screen shows: open files, the tool window, the branch and the run.
@MainActor
final class Shell: ObservableObject {
    /// `nil` for a project on the phone.
    let project: RemoteProject?
    let name: String
    let host: String
    let rights: Set<String>

    @Published private(set) var tool: Tool?
    /// Tool windows opened so far: they stay alive while hidden, as a shell in Terminal must.
    @Published private(set) var used: Set<Tool> = []
    @Published var full = true
    @Published private(set) var files: [OpenFile] = []
    @Published var selected: String?
    @Published var modified: Set<String> = []
    /// A modified file whose tab was closed: its editor asks.
    @Published var closing: String?
    @Published var branches: GitBranches?
    @Published var configs: RunConfigurations?
    @Published var config: String?
    @Published var run: RemoteRun?
    /// The configuration the header asked Run to start.
    @Published var starting: String?
    @Published var problems: [String: Int] = [:]
    /// Where the caret of each open file is (behaviour 5, v2: with P1's editor).
    @Published var carets: [String: Caret] = [:]
    /// Counts the times files changed on storage behind their editors (Replace all in Search).
    @Published private(set) var diskChanges = 0
    private(set) var changedPaths: Set<String> = []
    /// The keyboard is up: the bars give way to it.
    @Published var typing = false

    init(project: RemoteProject?, name: String) {
        self.project = project
        self.name = name
        let address = project?.address() ?? ""
        host = address.range(of: ":", options: .backwards).map { String(address[..<$0.lowerBound]) } ?? address
        rights = Set(project?.rights() ?? [])
        show(.project)
    }

    var tools: [Tool] {
        guard project != nil else { return [.project, .search, .run] }
        return Tool.allCases.filter { $0 != .debug || used.contains(.debug) }
    }

    var branch: String? {
        guard let branches else { return nil }
        return branches.branches.first { $0.current && !$0.remote }?.name ?? "(detached)"
    }

    var mayRun: Bool { rights.contains("run") && configs?.trusted == true && config != nil }

    func show(_ tool: Tool) {
        used.insert(tool)
        self.tool = tool
    }

    /// The button in the bar: opens the tool window, or closes the open one.
    func toggle(_ tool: Tool) {
        if self.tool == tool { hide() } else { show(tool) }
    }

    func hide() { tool = nil }

    /// Opens a file in a tab, or selects its tab. A tool window at full height gives way.
    func open(_ path: String, line: UInt32? = nil) {
        if let i = files.firstIndex(where: { $0.path == path }) {
            files[i].line = line
        } else {
            files.append(OpenFile(path: path, line: line))
        }
        selected = path
        if full { tool = nil }
        full = false
    }

    /// A tab's cross: a modified file is asked about first.
    func askClose(_ path: String) {
        selected = path
        if modified.contains(path) { closing = path } else { close(path) }
    }

    /// Files written behind their editors: an open editor shows the new text (SPEC-0382 P1).
    func changedOnDisk(_ paths: [String]) {
        changedPaths = Set(paths)
        diskChanges += 1
    }

    func mark(_ path: String, modified now: Bool) {
        if now { modified.insert(path) } else { modified.remove(path) }
    }

    /// Whether the editor of `path` asks about its unsaved changes.
    func closing(_ path: String) -> Binding<Bool> {
        Binding { self.closing == path } set: { if !$0, self.closing == path { self.closing = nil } }
    }

    func close(_ path: String) {
        guard let i = files.firstIndex(where: { $0.path == path }) else { return }
        files.remove(at: i)
        modified.remove(path)
        problems[path] = nil
        carets[path] = nil
        if closing == path { closing = nil }
        if selected == path { selected = files.isEmpty ? nil : files[min(i, files.count - 1)].path }
    }

    /// Branches and run configurations for the header; a folder without Git has no branch widget.
    func load() async {
        guard let project else { return }
        branches = try? await Task.detached { try project.gitBranches() }.value
        configs = try? await Task.detached { try project.runConfigurations() }.value
        if config == nil { config = configs?.names.first }
    }
}

/// A project's screen, arranged like the desktop's New UI: header, editor tabs, the tool window
/// docked at the bottom, its bar and the status line (SPEC-0382 behaviour 5).
struct ShellView<Editor: View, Window: View>: View {
    @EnvironmentObject private var model: AppModel
    @StateObject private var shell: Shell
    private let editor: (OpenFile) -> Editor
    private let window: (Tool) -> Window

    init(
        shell: @autoclosure @escaping () -> Shell, @ViewBuilder editor: @escaping (OpenFile) -> Editor,
        @ViewBuilder window: @escaping (Tool) -> Window
    ) {
        _shell = StateObject(wrappedValue: shell())
        self.editor = editor
        self.window = window
    }

    var body: some View {
        VStack(spacing: 0) {
            ShellHeader()
            GeometryReader { area in
                let half = area.size.height * 0.55
                let shown = shell.full || shell.typing ? area.size.height : half
                ZStack(alignment: .top) {
                    editors
                        .frame(height: shell.tool == nil || shell.typing ? area.size.height : area.size.height - half)
                        .accessibilityHidden(shell.tool != nil && shown == area.size.height)
                    windows(height: shown)
                        .frame(maxHeight: .infinity, alignment: .bottom)
                }
            }
            // The keyboard takes their room.
            if !shell.typing {
                ToolBar()
                StatusBar()
            }
        }
        .background(Theme.window.ignoresSafeArea())
        .environmentObject(shell)
        .task { await shell.load() }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
            shell.typing = true
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
            shell.typing = false
        }
    }

    private var editors: some View {
        VStack(spacing: 0) {
            if shell.files.isEmpty {
                Text("Open a file from Project or Search")
                    .foregroundStyle(Theme.textMuted)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                EditorTabs()
                // Every open file keeps its editor: its text, its undo steps and its place.
                ZStack {
                    ForEach(shell.files) { file in
                        editor(file).shown(shell.selected == file.path)
                    }
                }
            }
        }
        .background(Theme.island)
    }

    private func windows(height: CGFloat) -> some View {
        ZStack {
            ForEach(Tool.allCases.filter(shell.used.contains)) { tool in
                NavigationStack { window(tool).toolWindowButtons() }
                    .shown(shell.tool == tool)
            }
        }
        .frame(height: height)
        .overlay(alignment: .top) { Theme.border.frame(height: 1) }
        .shown(shell.tool != nil)
    }
}

extension View {
    /// Hidden, the view keeps its state but takes no touch and is not read out.
    fileprivate func shown(_ on: Bool) -> some View {
        opacity(on ? 1 : 0).allowsHitTesting(on).accessibilityHidden(!on)
    }

    /// The height and hide buttons of a tool window's header.
    fileprivate func toolWindowButtons() -> some View { modifier(ToolWindowButtons()) }

    /// Runs `load` each time the tool window opens.
    func whenShown(_ tool: Tool, _ load: @escaping () async -> Void) -> some View {
        modifier(WhenShown(tool: tool, load: load))
    }
}

private struct ToolWindowButtons: ViewModifier {
    @EnvironmentObject private var shell: Shell

    func body(content: Content) -> some View {
        content
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button { shell.full.toggle() } label: { Icon(shell.full ? "down" : "up") }
                        .accessibilityLabel(shell.full ? "Half height" : "Full height")
                    Button { shell.hide() } label: { Icon("hide") }
                        .accessibilityLabel("Hide tool window")
                }
            }
    }
}

private struct WhenShown: ViewModifier {
    @EnvironmentObject private var shell: Shell
    let tool: Tool
    let load: () async -> Void

    func body(content: Content) -> some View {
        content.task(id: shell.tool == tool) { if shell.tool == tool { await load() } }
    }
}

/// A row of Project or Search that opens a file in a tab.
struct OpenRow<Label: View>: View {
    @EnvironmentObject private var shell: Shell
    let path: String
    var line: UInt32?
    @ViewBuilder let label: () -> Label

    var body: some View {
        Button { shell.open(path, line: line) } label: {
            label().frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
