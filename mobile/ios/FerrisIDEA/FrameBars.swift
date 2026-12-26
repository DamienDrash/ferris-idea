import SwiftUI
import UIKit

/// One bar of the frame: its background, and what fills the rest of strip and key row (SPEC-0382
/// behaviours 18 to 21, 50 and 51). Its controls are drawn by `ControlView`.
struct FrameBarView: View {
    let frame: ShellFrame
    let bar: BarPlace
    let focus: FrameFocus

    var body: some View {
        let reads = bar.bar == .tabRow || bar.bar == .topRow
        let rest = rest(of: bar.area, controls: bar.controls.map(\.touch))
        ZStack {
            (reads ? Theme.island : Theme.window).at(bar.area)
            switch bar.bar {
            case .strip: StripAtRest(frame: frame, area: rest)
            case .keyRow: KeyRow(turned: frame.class == .short, focus: focus).at(rest)
            default: EmptyView()
            }
        }
        .dynamicTypeSize(barSizes)
    }
}

/// A control at its place: `touch` takes the tap, the icon stands on `mark`, clear of the round corners.
struct ControlView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let frame: ShellFrame
    let place: ControlPlace
    @State private var again = false

    private var file: FileActions? { shell.selected.flatMap { shell.actions[$0] } }

    var body: some View {
        control.buttonStyle(.plain).dynamicTypeSize(barSizes).at(place.touch)
    }

    @ViewBuilder private var control: some View {
        switch place.control {
        case .projectName:
            menu("Project \(shell.name)", id: "project-widget", text: shell.name, bold: true) { ProjectMark() } entries: {
                ProjectEntries()
            }
        case .branch:
            menu(
                shell.branch.map { "Branch \($0)" } ?? "No Git branch", id: "branch-widget", text: shell.branch ?? "No Git",
                enabled: shell.branch != nil
            ) { Icon("branch", size: 20) } entries: { BranchEntries() }
        case .tabs: if !shell.files.isEmpty { EditorTabs() }
        case .connection: ConnectionMark(width: place.touch.width)
        case .position: PositionMark()
        case .stateCell: StateCell(narrow: place.touch.width < 1.5 * frame.row)
        case .more: menu("More", id: "more") { Icon("more", size: 20) } entries: { MoreEntries(frame: frame) }
        case .keyboard: key("Keyboard", enabled: file?.type != nil, act: shell.type) { Glyph.keyboard }
        case .undo: key("Undo", enabled: file?.step != nil) { file?.step?(true) } icon: { Glyph.undo }
        case .redo: key("Redo", enabled: file?.step != nil) { file?.step?(false) } icon: { Glyph.redo }
        case .search: key("Search in files", text: "Search in files") { shell.show(.search) } icon: { Icon("search", size: 20) }
        case .run: runKey
        case .configuration:
            menu("Run configuration \(shell.config ?? "none")", id: "configuration", text: shell.config) {
                Icon("settings", size: 20)
            } entries: { RunEntries() }
        case .debug: key("Debug") { shell.show(.debug) } icon: { Icon("debug", size: 20) }
        case .stop: stopKey
        case .hideKeyboard: key("Hide keyboard", id: "hide-keyboard", act: UIResponder.hideKeyboard) { Glyph.hideKeyboard }
        case .escape: key("Esc", enabled: shell.terminalKey != nil) { shell.terminalKey?(.escape) } icon: { KeyText("Esc") }
        case .tab: key("Tab", enabled: shell.terminalKey != nil) { shell.terminalKey?(.tab) } icon: { KeyText("Tab") }
        case .caretLeft: key("Caret left") { UIResponder.moveCaret(-1) } icon: { KeyText("←") }
        case .caretRight: key("Caret right") { UIResponder.moveCaret(1) } icon: { KeyText("→") }
        case .moreTools:
            menu("More tool windows", id: "more-tools") { Glyph.dots } entries: {
                let shown = frame.bars.flatMap(\.controls).compactMap { toolOf($0.control) }
                ForEach(Tool.allCases.filter { !shown.contains($0) }) { tool in
                    Button { shell.show(tool) } label: { Label(tool.title, image: tool.icon) }
                }
            }
        default: if let tool = toolOf(place.control) { toolKey(tool) }
        }
    }

    private func toolKey(_ tool: Tool) -> some View {
        let (open, runs) = (shell.tool == tool, shell.running.contains { $0.tool == tool })
        return key(runs ? "\(tool.title), something runs" : tool.title, id: "tool \(tool.rawValue)", open: open) {
            shell.toggle(tool)
        } icon: {
            Icon(tool.icon, size: 20).overlay(alignment: .topTrailing) {
                if runs { Circle().fill(Theme.success).frame(width: 6, height: 6) }
            }
        }
        .accessibilityAddTraits(open ? .isSelected : [])
        .accessibilityShowsLargeContentViewer { Label(tool.title, image: tool.icon) }
    }

    /// Run stays Run while its configuration runs: another start asks first, as the desktop does.
    private var runKey: some View {
        let refusal = shell.runRefusal
        return key("Run \(shell.config ?? "")".trimmingCharacters(in: .whitespaces), id: "run", locked: refusal != nil) {
            if let refusal { model.notice = refusal } else if shell.runs != nil { again = true } else { shell.start() }
        } icon: { Icon("run", size: 20) }
        .confirmationDialog("\(shell.runs?.name ?? "") is still running", isPresented: $again, titleVisibility: .visible) {
            Button("Stop and run again", role: .destructive) {
                // It may have ended while the question stood.
                guard let present = shell.runs else { return shell.start() }
                shell.again = shell.config
                Task { if await model.run({ try present.stop?() }) == nil { shell.again = nil } }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    @ViewBuilder private var stopKey: some View {
        let stops = shell.running.filter(\.byKey)
        if stops.count > 1 {
            menu("Stop", id: "stop") { Icon("stop", size: 20) } entries: {
                ForEach(Array(stops.enumerated()), id: \.offset) { _, one in Button("Stop \(one.name)") { stop(one) } }
            }
        } else {
            key("Stop", id: "stop", enabled: !stops.isEmpty) { stops.first.map(stop) } icon: { Icon("stop", size: 20) }
        }
    }

    private func stop(_ one: Running) { Task { _ = await model.run { try one.stop?() } } }

    // ---- the shapes of a control

    private func key<I: View>(
        _ label: String, id: String? = nil, text: String? = nil, open: Bool = false, enabled: Bool = true,
        locked: Bool = false, act: @escaping () -> Void, @ViewBuilder icon: () -> I
    ) -> some View {
        Button(action: act) { face(text: text, open: open, enabled: enabled, locked: locked, icon: icon) }
            .disabled(!enabled)
            .accessibilityLabel(locked ? "\(label), not available" : label)
            .accessibilityIdentifier(id ?? label)
    }

    private func menu<I: View, E: View>(
        _ label: String, id: String, text: String? = nil, bold: Bool = false, enabled: Bool = true,
        @ViewBuilder icon: () -> I, @ViewBuilder entries: () -> E
    ) -> some View {
        Menu(content: entries) { face(text: text, bold: bold, enabled: enabled, icon: icon) }
            .menuOrder(.fixed)
            .disabled(!enabled)
            .accessibilityLabel(label)
            .accessibilityIdentifier(id)
    }

    /// The icon on its mark, and beside it `text` where the control is wide.
    private func face<I: View>(
        text: String?, bold: Bool = false, open: Bool = false, enabled: Bool, locked: Bool = false, @ViewBuilder icon: () -> I
    ) -> some View {
        let (touch, mark) = (place.touch, place.mark)
        let (x, y) = (mark.x - touch.x + mark.width / 2, mark.y - touch.y + mark.height / 2)
        return ZStack {
            if open {
                RoundedRectangle(cornerRadius: Tokens.radiusControl).fill(Theme.selection)
                    .frame(width: 34, height: 34).position(x: x, y: y)
            }
            icon()
                .frame(width: mark.width, height: mark.height)
                .overlay(alignment: .bottomTrailing) { if locked { Icon("lock", size: 10) } }
                .opacity(enabled ? 1 : 0.4)
                .position(x: x, y: y)
            if let text, touch.width >= 1.5 * touch.height {
                Text(text).font(.subheadline).fontWeight(bold ? .bold : nil).lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.leading, x + mark.width / 2 + 8).padding(.trailing, 8)
            }
        }
        .foregroundStyle(Theme.text)
        .frame(width: touch.width, height: touch.height)
        .contentShape(Rectangle())
    }
}

/// Signs a phone needs and the desktop has no icon for: drawn here, in the line width of its icons.
struct Glyph: View {
    let width: CGFloat
    let draw: (inout Path) -> Void

    static let undo = Glyph(width: 1.3) { $0.arrow(mirrored: false) }
    static let redo = Glyph(width: 1.3) { $0.arrow(mirrored: true) }
    static let keyboard = Glyph(width: 1.3) { $0.keys(CGRect(x: 2.5, y: 5, width: 15, height: 10)) }
    static let hideKeyboard = Glyph(width: 1.3) {
        $0.keys(CGRect(x: 2.5, y: 2.5, width: 15, height: 9))
        $0.lines([(7, 15), (10, 18), (13, 15)])
    }
    static let dots = Glyph(width: 2.2) { for x in [4.0, 10, 16] { $0.lines([(x, 10), (x + 0.01, 10)]) } }

    var body: some View {
        Path(draw)
            .stroke(Theme.text, style: StrokeStyle(lineWidth: width, lineCap: .round, lineJoin: .round))
            .frame(width: 20, height: 20).accessibilityHidden(true)
    }
}

extension Path {
    fileprivate mutating func lines(_ points: [(Double, Double)]) {
        addLines(points.map { CGPoint(x: $0.0, y: $0.1) })
    }

    fileprivate mutating func arrow(mirrored: Bool) {
        var path = Path()
        path.lines([(7, 3.5), (3.5, 7), (7, 10.5)])
        path.lines([(3.5, 7), (12, 7)])
        path.addArc(center: CGPoint(x: 12, y: 11.5), radius: 4.5, startAngle: .degrees(-90), endAngle: .degrees(90), clockwise: false)
        path.addLine(to: CGPoint(x: 8, y: 16))
        addPath(path, transform: mirrored ? CGAffineTransform(a: -1, b: 0, c: 0, d: 1, tx: 20, ty: 0) : .identity)
    }

    fileprivate mutating func keys(_ box: CGRect) {
        addRect(box)
        for x in [5.5, 8.5, 11.5, 14] { lines([(x, box.minY + 3), (x + 0.5, box.minY + 3)]) }
        lines([(6.5, box.maxY - 3), (13.5, box.maxY - 3)])
    }
}

private struct KeyText: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Text(text).font(Theme.mono(.footnote)).fixedSize() }
}

private struct ProjectMark: View {
    @EnvironmentObject private var shell: Shell

    var body: some View {
        Text(shell.name.prefix(1).uppercased())
            .font(.footnote.bold()).foregroundStyle(Theme.onAccent)
            .dynamicTypeSize(...DynamicTypeSize.large)
            .frame(width: 20, height: 20)
            .background(Theme.accent, in: RoundedRectangle(cornerRadius: Tokens.radiusSelection))
    }
}

/// The connection's mark, the host where there is room, and its latency; a tap tells more.
struct ConnectionMark: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let width: Double
    @State private var details = false

    var body: some View {
        let remote = shell.project != nil
        let state = !remote ? "On this iPhone" : model.connected ? "Connected to \(shell.host)" : "\(shell.host) not connected"
        let latency = remote && model.connected ? model.latency : nil
        Button { details = true } label: {
            HStack(spacing: 6) {
                if remote { Icon(model.connected ? "lock" : "offline", size: 13) }
                if width >= 120 { Text(remote ? shell.host : state) }
                if remote { Text(model.connected ? latency.map { "\($0) ms" } ?? "" : "Offline").layoutPriority(1) }
            }
            .font(.caption).foregroundStyle(Theme.textMuted).lineLimit(1)
            .padding(.horizontal, 10)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!remote)
        .accessibilityLabel([state, latency.map { "\($0) milliseconds" }].compactMap { $0 }.joined(separator: ", "))
        .accessibilityHint("Shows the connection")
        .accessibilityIdentifier("status-host")
        .sheet(isPresented: $details) { ConnectionView() }
    }
}

/// Line and column of the caret.
struct PositionMark: View {
    @EnvironmentObject private var shell: Shell

    var body: some View {
        if let path = shell.selected, let caret = shell.carets[path] {
            Text("\(caret.line):\(caret.column)")
                .font(.caption).foregroundStyle(Theme.textMuted).lineLimit(1)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityLabel("Line \(caret.line), column \(caret.column)")
                .accessibilityIdentifier("status-caret")
        }
    }
}

/// The strip with nothing to offer: the connection and the caret's place, or the file's path.
private struct StripAtRest: View {
    @EnvironmentObject private var shell: Shell
    let frame: ShellFrame
    let area: FrameRect

    var body: some View {
        let height = min(area.height, frame.row)
        switch frame.stripRest {
        case .absent: EmptyView()
        case .connectionAndPosition:
            let place = min(72, area.width / 2)
            ConnectionMark(width: area.width - place)
                .at(FrameRect(x: area.x, y: area.y, width: area.width - place, height: height))
            PositionMark().at(FrameRect(x: area.right - place, y: area.y, width: place, height: height))
        case .pathAndScope:
            if let path = shell.selected {
                Text(path).font(.caption).foregroundStyle(Theme.textMuted).lineLimit(1).truncationMode(.head)
                    .padding(.horizontal, 12)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                    .at(FrameRect(x: area.x, y: area.y, width: area.width, height: height))
            }
        }
    }
}
