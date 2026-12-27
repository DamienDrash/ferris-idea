import SwiftUI
import UIKit

/// What this app knows of the glass its window lies on, in points of the window.
struct Glass: Equatable {
    var size: CGSize
    /// The safe area without the keyboard.
    var safe: UIEdgeInsets
    /// How the interface stands: it tells the side of the island.
    var orientation: UIInterfaceOrientation = .portrait
    /// The window covers the whole screen, so its corners are the glass's.
    var fills = true
    var pad = false
    /// What the keyboard covers from the lower edge.
    var keyboard: CGFloat = 0
    var textScale = 1.0
}

/// The island or notch of a phone and the radius of its corners, by the depth of the inset beside it
/// (SPEC-0382 behaviour 50). iOS has no public interface for either, and no private one is used.
struct CutOut: Equatable {
    /// The inset on the side of the cut-out.
    let inset: CGFloat
    /// From the glass's edge to the cut-out, its depth, and its length along the edge.
    let edge: CGFloat
    let depth: CGFloat
    let length: CGFloat
    let radius: CGFloat

    /// Rectangles no smaller than the real ones.
    static let table = [
        CutOut(inset: 44, edge: 0, depth: 34, length: 230, radius: 40),  // X, XS, 11 Pro
        CutOut(inset: 47, edge: 0, depth: 34, length: 230, radius: 54),  // 12 to 14, 16e, 17e
        CutOut(inset: 48, edge: 0, depth: 34, length: 230, radius: 42),  // XR, 11
        CutOut(inset: 50, edge: 0, depth: 36, length: 230, radius: 45),  // 12 mini, 13 mini
        CutOut(inset: 59, edge: 11, depth: 37, length: 125, radius: 55),  // 14 Pro to 16
        CutOut(inset: 62, edge: 14, depth: 37, length: 125, radius: 62),  // 16 Pro, 17
        CutOut(inset: 68, edge: 20, depth: 37, length: 125, radius: 62),  // Air
    ]

    /// `nil` for a phone with a home button, whose status bar is all there is at its edge. A depth the
    /// table does not know gets the widest rectangle, as deep as the inset, and the largest radius.
    static func of(inset: CGFloat) -> CutOut? {
        guard inset >= 40 else { return nil }
        return table.first { abs($0.inset - inset) < 0.5 }
            ?? CutOut(inset: inset, edge: 0, depth: inset, length: 230, radius: table.map(\.radius).max() ?? 0)
    }
}

/// The window as the core wants it (behaviour 50).
func frameWindow(_ glass: Glass) -> FrameWindow {
    let (width, height, safe) = (glass.size.width, glass.size.height, glass.safe)
    var (cutout, radius): (FrameRect?, CGFloat) = (nil, 0)
    if glass.fills, glass.pad {
        // The largest radius of an iPad without a home button.
        radius = safe.bottom > 0 ? 30 : 0
    } else if glass.fills {
        let landscape = glass.orientation.isLandscape
        if let cut = CutOut.of(inset: landscape ? max(safe.left, safe.right) : safe.top) {
            radius = cut.radius
            // `landscapeLeft`: the lower end of the phone is at the left, so the island is at the right.
            let x = glass.orientation == .landscapeLeft ? width - cut.edge - cut.depth : cut.edge
            cutout =
                landscape
                ? FrameRect(x: x, y: (height - cut.length) / 2, width: cut.depth, height: cut.length)
                : FrameRect(x: (width - cut.length) / 2, y: cut.edge, width: cut.length, height: cut.depth)
        }
    }
    // The home indicator, also while it hides itself.
    let bar = min(width * 0.36, 250)
    let indicator =
        safe.bottom > 0 ? FrameRect(x: (width - bar) / 2, y: height - 14, width: bar, height: 6) : nil
    return FrameWindow(
        platform: .ios, width: width, height: height,
        safe: FrameInsets(left: safe.left, top: safe.top, right: safe.right, bottom: safe.bottom),
        cutout: cutout, cornerRadius: radius, indicator: indicator, keyboardHeight: glass.keyboard,
        finger: true, textScale: glass.textScale)
}

/// The controls whose action this app has (behaviour 16). The list depends only on where the project
/// lies, so it stays the same while it is open: a right this device lacks puts a lock on its control.
func wiredControls(lite: Bool) -> [FrameControl] {
    let both: [FrameControl] = [
        .projectName, .tabs, .connection, .position, .stateCell, .more, .keyboard, .undo, .redo, .search,
        .hideKeyboard, .caretLeft, .caretRight, .toolProject, .toolCommit, .toolFind, .toolRun,
    ]
    if lite { return both }
    return both + [
        .branch, .run, .configuration, .debug, .stop, .escape, .tab, .toolAgents, .toolTerminal, .toolDebug,
        .moreTools,
    ]
}

/// The tool window behind a control of the bars.
func toolOf(_ control: FrameControl) -> Tool? {
    switch control {
    case .toolProject: .project
    case .toolCommit: .commit
    case .toolAgents: .agents
    case .toolTerminal: .terminal
    case .toolRun: .run
    case .toolDebug: .debug
    case .toolFind: .search
    default: nil
    }
}

extension FrameRect {
    var right: Double { x + width }
    var bottom: Double { y + height }
}

/// What a bar's controls leave of it: the place of chips and code keys.
func rest(of area: FrameRect, controls: [FrameRect]) -> FrameRect {
    // The turned phone's strip is upright: its one control stands in its lowest row.
    if let first = controls.first, area.height > 1.5 * first.height {
        return FrameRect(x: area.x, y: area.y, width: area.width, height: area.height - first.height)
    }
    let middle = area.x + area.width / 2
    let left = controls.filter { $0.x < middle }.map(\.right).max() ?? area.x
    let right = controls.filter { $0.x >= middle }.map(\.x).min() ?? area.right
    return FrameRect(x: left, y: area.y, width: max(0, right - left), height: area.height)
}

/// The core's frame with the places a tablet's dock takes from it.
struct Placed: Equatable {
    let window: FrameWindow
    let frame: ShellFrame
    let tool: FrameRect?
    let code: FrameRect?
    let bars: [BarPlace]

    init(_ window: FrameWindow, _ work: FrameWork) {
        self.window = window
        frame = shellFrame(window: window, work: work)
        let dock = work.tool.flatMap { [frame] in toolDock(frame: frame, size: $0) }
        tool = dock?.tool ?? frame.tool
        code = dock == nil ? frame.code : dock?.code
        bars = frame.bars.compactMap { bar in
            guard let dock, bar.bar == .tabRow else { return bar }
            guard let tabs = dock.tabs else { return nil }
            return BarPlace(
                bar: bar.bar, area: tabs,
                controls: bar.controls.map { ControlPlace(control: $0.control, touch: tabs, mark: $0.mark) })
        }
    }

    /// What the state cell takes from the end of the open tool window's title row.
    var titleEnd: Double {
        guard let tool, let top = frame.bars.first(where: { $0.bar == .topRow }), top.area.x < tool.right else { return 0 }
        return tool.right - top.area.x
    }
}

extension FrameRect {
    var cg: CGRect { CGRect(x: x, y: y, width: width, height: height) }
}

extension View {
    /// Puts a part exactly where the frame has it. The parts stand in one `ZStack` as large as the window.
    func at(_ r: FrameRect) -> some View {
        frame(width: max(0, r.width), height: max(0, r.height)).position(x: r.x + r.width / 2, y: r.y + r.height / 2)
    }
}
