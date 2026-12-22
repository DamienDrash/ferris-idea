import SwiftUI
import UIKit

/// A key of the bar above the keyboard (SPEC-0382 behaviour 13).
enum EditorKey: Hashable {
    case escape, tab, control, left, right, up, down, actions
    case text(String, back: Int)

    var label: String {
        switch self {
        case .escape: "Esc"
        case .tab: "Tab"
        case .control: "Ctrl"
        case .left: "←"
        case .right: "→"
        case .up: "↑"
        case .down: "↓"
        case .actions: "⌥⏎"
        case .text(let s, _): s
        }
    }

    var spoken: String {
        switch self {
        case .escape: "Escape, hides the keyboard"
        case .tab: "Tab"
        case .control: "Control, for the next key"
        case .left: "Left"
        case .right: "Right"
        case .up: "Up"
        case .down: "Down"
        case .actions: "Actions"
        case .text(let s, _): s
        }
    }

    static let all: [EditorKey] = [
        .escape, .tab, .control, .left, .right, .up, .down,
        .text("{}", back: 1), .text("()", back: 1), .text("[]", back: 1),
        .text(";", back: 0), .text("/", back: 0), .text("\"", back: 0), .actions,
    ]
}

/// The keys over the keyboard: Esc, Tab, a sticky Ctrl, the arrows, brackets and a few signs;
/// a swipe along the bar moves the caret, so the bar does not scroll: its keys stand in two rows,
/// each a finger high. ⌥⏎ waits for P3's actions.
struct KeyBar: View {
    static let height: CGFloat = 92
    @ObservedObject var state: KeyBarState
    let press: (EditorKey) -> Void
    /// Moves the caret by characters, negative to the left.
    let slide: (Int) -> Void
    @State private var slid: CGFloat = 0

    var body: some View {
        VStack(spacing: 4) {
            row(EditorKey.all.prefix(7))
            row(EditorKey.all.suffix(7))
        }
        .padding(.horizontal, 6)
        .frame(height: Self.height)
        .background(Theme.window)
        .overlay(alignment: .top) { Theme.border.frame(height: 1) }
        .dynamicTypeSize(barSizes)
        .highPriorityGesture(
            DragGesture(minimumDistance: 12)
                .onChanged { drag in
                    let steps = Int((drag.translation.width - slid) / 10)
                    if steps != 0 {
                        slide(steps)
                        slid += CGFloat(steps) * 10
                    }
                }
                .onEnded { _ in slid = 0 })
    }

    private func row(_ keys: ArraySlice<EditorKey>) -> some View {
        HStack(spacing: 4) {
            ForEach(keys, id: \.self) { key in
                Button { press(key) } label: {
                    Text(key.label)
                        .font(Theme.mono(.footnote))
                        .foregroundStyle(key == .actions ? Theme.textMuted : Theme.text)
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .background(
                            key == .control && state.control ? Theme.selection : Theme.island,
                            in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
                }
                .buttonStyle(.plain)
                .disabled(key == .actions)
                .accessibilityLabel(key.spoken)
                .accessibilityAddTraits(key == .control && state.control ? .isSelected : [])
                .accessibilityIdentifier("key \(key.label)")
            }
        }
    }
}

/// Whether Ctrl waits for its key.
@MainActor
final class KeyBarState: ObservableObject {
    @Published var control = false
}

extension CodeTextView {
    /// The bar as the keyboard's accessory; hidden while a hardware keyboard is used, which shows
    /// no software keyboard above the accessory.
    func installKeyBar(command: @escaping (Character) -> Void) {
        let state = KeyBarState()
        controlState = state
        self.command = command
        let bar = UIHostingController(
            rootView: KeyBar(state: state, press: { [weak self] in self?.press($0) }, slide: { [weak self] in self?.slide($0) }))
        bar.view.frame = CGRect(x: 0, y: 0, width: 320, height: KeyBar.height)
        bar.view.autoresizingMask = .flexibleWidth
        keyBar = bar
        inputAccessoryView = bar.view
        NotificationCenter.default.addObserver(
            self, selector: #selector(keyboardFrame(_:)), name: UIResponder.keyboardWillShowNotification, object: nil)
    }

    @objc private func keyboardFrame(_ note: Notification) {
        guard isFirstResponder, let end = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect,
            let screen = window?.windowScene?.screen
        else { return }
        // Only the accessory (and the home indicator) under the text: a hardware keyboard.
        let hardware = screen.bounds.height - end.minY <= KeyBar.height + 60
        let bar = hardware ? nil : keyBar?.view
        if inputAccessoryView !== bar {
            inputAccessoryView = bar
            reloadInputViews()
        }
    }

    func press(_ key: EditorKey) {
        switch key {
        case .escape: resignFirstResponder()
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
        case .actions: break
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
