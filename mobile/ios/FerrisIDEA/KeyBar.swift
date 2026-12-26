import SwiftUI
import UIKit

/// A key above the keyboard (SPEC-0382 behaviour 13).
enum EditorKey: Hashable {
    case tab, control, left, right, up, down
    case text(String, back: Int)

    var label: String {
        switch self {
        case .tab: "Tab"
        case .control: "Ctrl"
        case .left: "←"
        case .right: "→"
        case .up: "↑"
        case .down: "↓"
        case .text(let s, _): s
        }
    }

    /// The first eight are the turned phone's.
    static let all: [EditorKey] = [
        .tab, .text("()", back: 1), .text(":", back: 0), .text("=", back: 0),
        .control, .text("[]", back: 1), .text("{}", back: 1), .text("\"\"", back: 1),
        .left, .right, .up, .down, .text("'", back: 0), .text("_", back: 0), .text(".", back: 0), .text(",", back: 0),
        .text("<", back: 0), .text(">", back: 0), .text("/", back: 0), .text(";", back: 0), .text("#", back: 0),
    ]
}

let terminalKeys: [(key: TerminalKey, label: String)] = [
    (.interrupt, "^C"), (.up, "↑"), (.down, "↓"), (.left, "←"), (.right, "→"), (.endOfInput, "^D"), (.tab, "Tab"),
    (.escape, "Esc"),
]

/// What VoiceOver says instead of a sign it would skip.
private let spokenKeys = [
    "Ctrl": "Control, for the next key", "Esc": "Escape", "()": "Parentheses", "[]": "Brackets", "{}": "Braces",
    "\"\"": "Quotes", ":": "Colon", "=": "Equals", "'": "Apostrophe", "_": "Underscore", ".": "Full stop",
    ",": "Comma", "<": "Less than", ">": "Greater than", "/": "Slash", ";": "Semicolon", "#": "Number sign",
    "^C": "Control C", "^D": "Control D", "↑": "Up", "↓": "Down", "←": "Left", "→": "Right",
]

/// The keys above the keyboard: those of code, or the terminal's. In one row to swipe through; on a turned
/// phone eight of them in two rows beside the code (behaviours 25 and 51).
struct KeyRow: View {
    @EnvironmentObject private var shell: Shell
    let turned: Bool
    let focus: FrameFocus

    var body: some View {
        if turned {
            Grid(horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach([0, 4], id: \.self) { start in
                    GridRow { ForEach(keys.dropFirst(start).prefix(4), id: \.label) { KeyCap(key: $0, latch: shell.keys) } }
                }
            }
        } else {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 0) {
                    ForEach(keys, id: \.label) { KeyCap(key: $0, latch: shell.keys).frame(width: 46) }
                }
                .frame(maxHeight: .infinity)
            }
        }
    }

    private var keys: [KeyCap.Key] {
        switch focus {
        case .code: EditorKey.all.map { key in KeyCap.Key(label: key.label) { [latch = shell.keys] in Self.press(key, latch) } }
        case .terminal:
            shell.terminalKey.map { press in terminalKeys.map { key, label in KeyCap.Key(label: label) { press(key) } } } ?? []
        case .toolField: []
        }
    }

    /// The key goes where the keyboard's go: into the code, or into the find bar's field.
    private static func press(_ key: EditorKey, _ latch: KeyBarState) {
        let at = UIResponder.current
        switch key {
        case .control: latch.control.toggle()
        case .left where !(at is CodeTextView): UIResponder.moveCaret(-1)
        case .right where !(at is CodeTextView): UIResponder.moveCaret(1)
        case .text(let s, let back) where !(at is CodeTextView):
            (at as? UIKeyInput)?.insertText(s)
            if back > 0 { UIResponder.moveCaret(-back) }
        default: (at as? CodeTextView)?.press(key)
        }
    }
}

private struct KeyCap: View {
    struct Key {
        let label: String
        let press: () -> Void
    }

    let key: Key
    @ObservedObject var latch: KeyBarState

    var body: some View {
        let on = key.label == "Ctrl" && latch.control
        Button(action: key.press) {
            Text(key.label).font(Theme.mono(.footnote)).foregroundStyle(Theme.text).lineLimit(1).fixedSize()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(on ? Theme.selection : .clear, in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(spokenKeys[key.label] ?? key.label)
        .accessibilityAddTraits(on ? .isSelected : [])
        .accessibilityIdentifier("key \(key.label)")
    }
}

/// Whether Ctrl waits for its key.
@MainActor
final class KeyBarState: ObservableObject {
    @Published var control = false
}

/// An open file's text, for the keys that act on it from outside.
@MainActor
final class CodeHandle {
    weak var view: CodeTextView?
    func type() { _ = view?.becomeFirstResponder() }
}

extension CodeTextView {
    func press(_ key: EditorKey) {
        switch key {
        // A file indented with tabs gets one, any other four spaces.
        case .tab: insertText(textStorage.mutableString.contains("\n\t") ? "\t" : "    ")
        case .control: controlState?.control.toggle()
        case .left: slide(-1)
        case .right: slide(1)
        case .up, .down:
            if let at = selectedTextRange?.end,
                let to = position(from: at, in: key == .up ? .up : .down, offset: 1)
            {
                selectedTextRange = textRange(from: to, to: to)
            }
        case .text(let s, let back):
            insertText(s)
            if back > 0, let at = selectedTextRange?.start, let to = position(from: at, offset: -back) {
                selectedTextRange = textRange(from: to, to: to)
            }
        }
    }

    func slide(_ by: Int) {
        guard let at = selectedTextRange?.start, let to = position(from: at, offset: by) else { return }
        selectedTextRange = textRange(from: to, to: to)
    }
}
