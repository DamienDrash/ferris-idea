import SwiftUI
import UIKit

/// The shortcuts of a hardware keyboard on the project's screen, as on the desktop (SPEC-0382 behaviour 47).
/// Holding ⌘ lists them. All other controls are reached with Full Keyboard Access.
@MainActor
struct ShellShortcut {
    let title: String
    let input: String
    let flags: UIKeyModifierFlags
    /// It comes before what the system does with the key.
    var first = true
    let act: (Shell) -> Void

    static let all: [ShellShortcut] = [
        tool("Project", "1", .command, .project),
        tool("Commit", "0", .command, .commit),
        tool("Run tool window", "4", .command, .run),
        tool("Debug tool window", "5", .command, .debug),
        tool("Terminal", UIKeyCommand.f12, .alternate, .terminal),
        ShellShortcut(title: "Search in files", input: "f", flags: [.command, .shift]) { $0.show(.search) },
        ShellShortcut(title: "Hide tool window", input: UIKeyCommand.inputEscape, flags: .shift) { $0.hide() },
        ShellShortcut(title: "Larger or smaller tool window", input: "'", flags: [.command, .shift]) { $0.whole.toggle() },
        ShellShortcut(title: "Run", input: "r", flags: .control) { if $0.runRefusal == nil, $0.runs == nil { $0.start() } },
        ShellShortcut(title: "Undo", input: "z", flags: .command) { $0.file?.step?(true) },
        ShellShortcut(title: "Redo", input: "z", flags: [.command, .shift]) { $0.file?.step?(false) },
        ShellShortcut(title: "Save", input: "s", flags: .command) { $0.entry("Save") },
        ShellShortcut(title: "Find in the file", input: "f", flags: .command) { $0.entry("Find and replace") },
        // In the text itself the system's ⌘↓ stays.
        ShellShortcut(title: "Edit the text", input: UIKeyCommand.inputDownArrow, flags: .command, first: false) { $0.type() },
        ShellShortcut(title: "Close the file", input: "w", flags: .command) { shell in shell.selected.map(shell.askClose) },
        ShellShortcut(title: "Next file", input: "]", flags: [.command, .shift]) { $0.step(tab: 1) },
        ShellShortcut(title: "Previous file", input: "[", flags: [.command, .shift]) { $0.step(tab: -1) },
    ]

    private static func tool(_ title: String, _ input: String, _ flags: UIKeyModifierFlags, _ tool: Tool) -> ShellShortcut {
        ShellShortcut(title: title, input: input, flags: flags) { shell in
            // A project on the phone has fewer.
            if wiredControls(lite: shell.project == nil).contains(where: { toolOf($0) == tool }) { shell.toggle(tool) }
        }
    }
}

extension Shell {
    fileprivate var file: FileActions? { selected.flatMap { actions[$0] } }
    fileprivate func entry(_ name: String) { file?.more.first { $0.name == name }?.act() }
}

/// Puts the shortcuts on the window's controller, which every part of the screen passes its keys to.
struct ShellKeys: UIViewRepresentable {
    @EnvironmentObject private var shell: Shell

    func makeUIView(context: Context) -> Holder {
        let view = Holder()
        view.shell = shell
        view.isUserInteractionEnabled = false
        return view
    }

    func updateUIView(_ view: Holder, context: Context) { view.shell = shell }

    static func dismantleUIView(_ view: Holder, coordinator: ()) { view.remove() }

    final class Holder: UIView {
        weak var shell: Shell?
        private weak var root: UIViewController?
        private var commands: [UIKeyCommand] = []

        override func didMoveToWindow() {
            super.didMoveToWindow()
            guard let root = window?.rootViewController, root !== self.root else { return }
            remove()
            self.root = root
            commands = ShellShortcut.all.enumerated().map { i, one in
                let command = UIKeyCommand(
                    title: one.title, action: #selector(UIViewController.shellShortcut(_:)), input: one.input,
                    modifierFlags: one.flags, propertyList: i)
                command.wantsPriorityOverSystemBehavior = one.first
                root.addKeyCommand(command)
                return command
            }
            UIViewController.shell = shell
        }

        func remove() {
            commands.forEach { root?.removeKeyCommand($0) }
            commands = []
        }
    }
}

extension UIViewController {
    @MainActor fileprivate static weak var shell: Shell?

    @MainActor @objc fileprivate func shellShortcut(_ command: UIKeyCommand) {
        // A question or a sheet over the project keeps its keys.
        guard presentedViewController == nil, let i = command.propertyList as? Int, let shell = Self.shell else { return }
        ShellShortcut.all[i].act(shell)
    }
}
