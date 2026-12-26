import Combine
import SwiftUI

/// The tool windows of the bar at the bottom (SPEC-0382 behaviour 5).
enum Tool: String, CaseIterable, Identifiable {
    case project, search, run, commit, terminal, agents, debug

    var id: String { rawValue }
    var title: String { rawValue.capitalized }
    var icon: String { "tw." + rawValue }
}

/// How the open tool window stands, as the core placed it.
struct ToolPlace: Equatable {
    /// The window is that of a phone upright.
    var upright = true
    /// It has the code's place.
    var covers = false
    /// It has a title row, clear of the state cell by `titleEnd`.
    var titled = true
    var titleEnd = 0.0
    var row = 44.0
    var typing = false
    /// Undo has a place in the bars; a tablet's have none while nothing is typed.
    var undo = true
}

struct OpenFile: Identifiable, Equatable {
    let path: String
    var line: UInt32?

    var id: String { path }
    var name: String { (path as NSString).lastPathComponent }
}

/// Something that runs, the tool window that shows it, since when, and how to stop it (SPEC-0382 behaviour 20).
struct Running {
    let name: String
    let tool: Tool
    /// The host's name for it.
    var id: String?
    var since: Date?
    /// Who of the project's room started it; `nil` for this device's own.
    var by: String?
    var stop: (@Sendable () throws -> Void)?
    /// The Stop key of the bars ends it without asking: a run or debug session of this device.
    var byKey: Bool { stop != nil && by == nil && tool != .terminal }
}

extension Running {
    /// One the host listed, with Stop only where the host says that this device may end it.
    init(_ one: RunningWork, project: RemoteProject?, now: Date = .now) {
        let (kind, id) = (one.kind, one.id)
        let tool: Tool = switch kind {
        case .run: .run
        case .debug: .debug
        case .terminal: .terminal
        }
        self.init(
            name: tool == .terminal ? (one.name as NSString).lastPathComponent : one.name, tool: tool, id: id,
            since: one.seconds.map { now.addingTimeInterval(-Double($0)) },
            by: one.own ? nil : (one.by ?? "someone else"))
        if one.canStop { stop = { try project?.stopRunning(kind: kind, id: id) } }
    }
}

/// What the bars can ask of an open file's editor.
struct FileActions {
    /// Undo, or redo with `false`; `nil` for a file that cannot be changed.
    var step: ((_ undo: Bool) -> Void)?
    /// The entries of the file's menu.
    var more: [(name: String, act: () -> Void)] = []
    /// Puts the caret into the text and shows the keyboard.
    var type: (() -> Void)?
}

/// The entry of a file's menu that lists its problems.
let problemsEntry = "Problems"

/// What a project's screen shows: open files, the tool window, the branch and the run.
@MainActor
final class Shell: ObservableObject {
    /// `nil` for a project on the phone.
    let project: RemoteProject?
    let name: String
    let host: String
    let rights: Set<String>
    /// The agents of the project; they run on a host only.
    let agents: AgentDesk?

    @Published private(set) var tool: Tool?
    /// Tool windows opened so far: they stay alive while hidden, as a shell in Terminal must.
    @Published private(set) var used: Set<Tool> = []
    /// A phone upright: the open tool window has the whole height, not half of it.
    @Published private var full = true
    /// Turned or on a tablet: the open tool window has the code's place too.
    @Published private var wide = false
    /// How the tool windows stand now.
    @Published var place = ToolPlace()
    /// The width the open tool window was dragged to beside the code.
    @Published var toolWidth: Double?
    @Published var dragging = false
    @Published private(set) var files: [OpenFile] = []
    @Published var selected: String?
    @Published var modified: Set<String> = []
    /// A modified file whose tab was closed: its editor asks.
    @Published var closing: String?
    /// Leaving with unsaved changes was asked for: the shell asks.
    @Published var leaving: (() -> Void)?
    @Published var branches: GitBranches?
    @Published var configs: RunConfigurations?
    @Published var config: String?
    @Published var run: RemoteRun?
    /// The configuration the Run key asked to start, and the one to start once the present run ended.
    @Published var starting: String?
    var again: String?
    /// The run and the debug session of this device, for the state cell and Stop.
    @Published var runs: Running? { didSet { forget(oldValue) } }
    @Published var debugging: Running? { didSet { forget(oldValue) } }
    /// What the host listed last: also programs in terminals and what the project's room shares.
    @Published var listed: [Running] = []
    /// The agents at work.
    @Published private(set) var working: [Running] = []
    @Published var problems: [String: Int] = [:]
    /// Where the caret of each open file is, and what the bars can ask of its editor.
    @Published var carets: [String: Caret] = [:]
    @Published var actions: [String: FileActions] = [:]
    /// The keys of the terminal, while a shell is open.
    @Published var terminalKey: ((TerminalKey) -> Void)?
    /// Counts the times files changed on storage behind their editors (Replace all in Search).
    @Published private(set) var diskChanges = 0
    private(set) var changedPaths: Set<String> = []
    /// The connection's page was asked for in More.
    @Published var showsConnection = false
    /// Whether the key row's Ctrl waits for its key.
    let keys = KeyBarState()

    init(project: RemoteProject?, name: String) {
        self.project = project
        self.name = name
        let address = project?.address() ?? ""
        host = address.range(of: ":", options: .backwards).map { String(address[..<$0.lowerBound]) } ?? address
        rights = Set(project?.rights() ?? [])
        agents = project.map { AgentDesk(project: $0) }
        agents?.$overview.map { overview in
            (overview?.agents ?? []).filter { $0.state == .working }.map { Running(name: $0.name, tool: .agents) }
        }.assign(to: &$working)
        show(.project)
    }

    var branch: String? {
        guard let branches else { return nil }
        return branches.branches.first { $0.current && !$0.remote }?.name ?? "(detached)"
    }

    /// What runs (behaviour 20): this device's run and debug session, known at once, then what else the host listed,
    /// then the agents at work.
    var running: [Running] {
        let known = [runs, debugging].compactMap { $0 }
        return known + listed.filter { one in !(known + ended).contains { $0.tool == one.tool && $0.id == one.id } } + working
    }

    /// What ended here: an answer of the host that is still under way may name it once more.
    private var ended: [Running] = []

    private func forget(_ old: Running?) {
        if let old, ![runs?.id, debugging?.id].contains(old.id) { ended.append(old) }
    }

    /// Asks the host what runs. Without an answer nothing is claimed to run.
    func countRunning() async {
        guard let project else { return }
        let all = await Task.detached { try? project.running() }.value ?? []
        listed = all.map { Running($0, project: project) }
    }

    /// Why the chosen configuration cannot start; `nil` when it can.
    var runRefusal: String? {
        if !rights.contains("run") {
            return "This device may not run anything: it needs the right “run”, which is given on the computer."
        }
        if configs?.trusted == false {
            return "The host does not trust this project, so it runs none of its code. Trust it on the computer."
        }
        return config == nil ? "The project has no run configuration. Add one on the computer." : nil
    }

    /// The Run key: starts the chosen configuration.
    func start() {
        starting = config
        show(.run)
    }

    /// The open tool window's size, kept for a phone upright and for every other window.
    var whole: Bool {
        get { place.upright ? full : wide }
        set { if place.upright { full = newValue } else { wide = newValue } }
    }

    /// What is open, for the core's layout.
    func work(_ focus: FrameFocus) -> FrameWork {
        FrameWork(
            focus: focus, tool: tool.map { _ in whole ? .whole : .beside(width: toolWidth) }, stripOffers: false,
            debugging: debugging != nil, lite: project == nil, wired: wiredControls(lite: project == nil))
    }

    func show(_ tool: Tool) {
        used.insert(tool)
        self.tool = tool
    }

    /// The button in the bar: opens the tool window, or closes the open one.
    func toggle(_ tool: Tool) {
        if self.tool == tool { hide() } else { show(tool) }
    }

    func hide() { tool = nil }

    /// Opens a file in a tab, or selects its tab. A tool window in the code's place gives way.
    func open(_ path: String, line: UInt32? = nil) {
        if let i = files.firstIndex(where: { $0.path == path }) {
            files[i].line = line
        } else {
            files.append(OpenFile(path: path, line: line))
        }
        selected = path
        if whole || place.covers { tool = nil }
        full = false
        wide = false
    }

    /// A tab's cross: a modified file is asked about first.
    func askClose(_ path: String) {
        selected = path
        if modified.contains(path) { closing = path } else { close(path) }
    }

    /// The tab after the selected one, or before it.
    func step(tab by: Int) {
        guard let at = files.firstIndex(where: { $0.path == selected }) else { return }
        selected = files[(at + by + files.count) % files.count].path
    }

    /// Leaves the project, after a question when files have unsaved changes.
    func leave(_ go: @escaping () -> Void) {
        if modified.isEmpty { go() } else { leaving = go }
    }

    /// The Keyboard key: the caret goes into the open file's text.
    func type() {
        guard let path = selected, let type = actions[path]?.type else { return }
        if place.covers { hide() }
        // Once the text is on the glass again: a hidden view takes no keyboard.
        DispatchQueue.main.async(execute: type)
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
        actions[path] = nil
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

/// A project's screen (SPEC-0382 behaviours 16 to 21, 50 and 51). The core says where every bar, control,
/// tool window and the code stand; this draws them there, in one tree for all size classes, so that a turn
/// keeps files, carets, typed text and shells.
struct ShellView<Editor: View, Window: View>: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dynamicTypeSize) private var typeSize
    @StateObject private var shell: Shell
    @StateObject private var watch = GlassWatch()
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
        GeometryReader { area in
            let placed = watch.placed(glass(area), shell.work(watch.focus), dragging: shell.dragging)
            parts(placed)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .ignoresSafeArea()
                .statusBarHidden(placed.frame.hidesStatusBar)
                .persistentSystemOverlays(placed.frame.class == .short ? .hidden : .automatic)
                .onChange(of: toolPlace(placed), initial: true) { _, now in shell.place = now }
        }
        .ignoresSafeArea(.keyboard)
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidShowNotification)) { _ in
            UIResponder.showField()
        }
        .background(Theme.window.ignoresSafeArea())
        .background(GlassProbe(watch: watch))
        .background(ShellKeys())
        .dynamicTypeSize(...DynamicTypeSize.accessibility5)
        .environmentObject(shell)
        .sheet(isPresented: $shell.showsConnection) { ConnectionView().environmentObject(shell) }
        .task { await shell.load() }
        .task { await followAgents() }
        // Another tool window: something may have been started or ended in the last one.
        .task(id: shell.tool) { await followRunning() }
        .confirmationDialog(
            unsavedChanges(shell.modified.count),
            isPresented: Binding { shell.leaving != nil } set: { if !$0 { shell.leaving = nil } },
            titleVisibility: .visible
        ) {
            Button(shell.project == nil ? "Discard and leave" : "Leave without saving", role: .destructive) {
                [leaving = shell.leaving] in leaving?()
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            if shell.project != nil { Text(sharedTextNote) }
        }
    }

    private func parts(_ placed: Placed) -> some View {
        ZStack {
            Theme.window
            ForEach(placed.bars, id: \.bar) { FrameBarView(frame: placed.frame, bar: $0, focus: watch.focus) }
            code(placed)
            windows(placed)
            ForEach(placed.bars.flatMap(\.controls), id: \.control) { ControlView(frame: placed.frame, place: $0) }
            if let clock = placed.frame.clock { ClockView().at(clock) }
            if let area = placed.code ?? placed.tool { ShellError().at(area) }
        }
    }

    /// Every open file keeps its editor: its text, its undo steps and its place.
    private func code(_ placed: Placed) -> some View {
        KeptPlace(area: placed.code) {
            if shell.files.isEmpty {
                Text("Open a file from Project or Search").foregroundStyle(Theme.textMuted)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            ForEach(shell.files) { file in
                Coverable(zone: .editor) { editor(file) }.shown(shell.selected == file.path)
            }
        }
    }

    /// The tool windows opened so far; the hidden ones keep their state.
    private func windows(_ placed: Placed) -> some View {
        KeptPlace(area: placed.tool) {
            ForEach(Tool.allCases.filter(shell.used.contains)) { tool in
                Coverable(zone: .tool(tool)) { NavigationStack { window(tool) } }.shown(shell.tool == tool)
            }
        }
    }

    private func glass(_ area: GeometryProxy) -> Glass {
        let safe = area.safeAreaInsets
        return Glass(
            size: CGSize(
                width: area.size.width + safe.leading + safe.trailing, height: area.size.height + safe.top + safe.bottom),
            safe: UIEdgeInsets(top: safe.top, left: safe.leading, bottom: safe.bottom, right: safe.trailing),
            orientation: watch.orientation, fills: watch.fills, pad: UIDevice.current.userInterfaceIdiom == .pad,
            keyboard: watch.keyboard, textScale: min(typeSize, .accessibility1).scale)
    }

    private func toolPlace(_ placed: Placed) -> ToolPlace {
        let frame = placed.frame
        return ToolPlace(
            upright: frame.class == .compact, covers: placed.code == nil,
            titled: frame.toolTitle || frame.class == .medium || frame.class == .expanded,
            titleEnd: placed.titleEnd, row: frame.row, typing: watch.keyboard > 0,
            undo: placed.bars.flatMap(\.controls).contains { $0.control == .undo })
    }

    private func followRunning() async {
        while !Task.isCancelled {
            if model.connected { await shell.countRunning() }
            try? await Task.sleep(for: .seconds(15))
        }
    }

    /// The agents at work are counted while their own page is closed; open, it reads the list itself.
    private func followAgents() async {
        guard let agents = shell.agents, shell.rights.contains("agents") else { return }
        while !Task.isCancelled {
            if shell.tool != .agents, model.connected { await agents.refresh() }
            try? await Task.sleep(for: .seconds(15))
        }
    }
}

extension UIResponder {
    /// The bars and the keyboard have taken the lower part of a list: the field that is typed in comes
    /// back into sight. The code's own text follows its caret itself.
    @MainActor fileprivate static func showField() {
        guard let field = current as? UIView, field.frameZone != nil, !(field is CodeTextView) else { return }
        var at = field.superview
        while let view = at, !(view is UIScrollView) { at = view.superview }
        guard let list = at as? UIScrollView else { return }
        list.scrollRectToVisible(field.convert(field.bounds, to: list).insetBy(dx: 0, dy: -16), animated: true)
    }
}

extension DynamicTypeSize {
    /// How much larger than by default the text of this size is.
    fileprivate var scale: Double {
        let traits = UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory(self))
        return UIFontMetrics(forTextStyle: .body).scaledValue(for: 17, compatibleWith: traits) / 17
    }
}

/// A place of the frame that keeps its size and what is in it while the frame has none for it.
private struct KeptPlace<Content: View>: View {
    let area: FrameRect?
    @ViewBuilder let content: () -> Content
    @State private var kept = FrameRect(x: 0, y: 0, width: 320, height: 480)

    var body: some View {
        ZStack { content() }
            .background(Theme.island)
            .clipped()
            .at(area ?? kept)
            .shown(area != nil)
            .onChange(of: area, initial: true) { _, now in if let now { kept = now } }
    }
}

extension View {
    /// Hidden, the view keeps its state but takes no touch and is not read out.
    fileprivate func shown(_ on: Bool) -> some View {
        opacity(on ? 1 : 0).allowsHitTesting(on).covered(!on)
    }

    /// Runs `load` each time the tool window opens.
    func whenShown(_ tool: Tool, _ load: @escaping () async -> Void) -> some View {
        modifier(WhenShown(tool: tool, load: load))
    }
}

/// The last failure, once for the whole project screen, at the lower edge of what is read.
private struct ShellError: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            Spacer(minLength: 0).allowsHitTesting(false)
            if let error = model.error {
                HStack(spacing: 0) {
                    Text(error).font(.footnote).foregroundStyle(Theme.error)
                        .padding(.horizontal, 16).padding(.vertical, 8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityIdentifier("error")
                    if model.offersReconnect {
                        Button { Task { await model.reconnect() } } label: {
                            Text("Reconnect").padding(.horizontal, 8).frame(minHeight: 44).contentShape(Rectangle())
                        }
                    }
                    Button { model.error = nil } label: { Icon("close", size: 16).button() }.accessibilityLabel("Dismiss")
                }
                .buttonStyle(.plain)
                .background(Theme.popup)
                .overlay(alignment: .top) { Theme.border.frame(height: 1) }
                .dynamicTypeSize(barSizes)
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
