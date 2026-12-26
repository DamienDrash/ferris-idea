import UIKit

/// The caret stays in sight while typing (SPEC-0326 behaviour 86).
extension CodeTextView {
    /// Every change of the keyboard's height counts, also when only the key bar over it comes or goes.
    func followKeyboard() {
        for name in [UIResponder.keyboardWillChangeFrameNotification, UIResponder.keyboardDidChangeFrameNotification] {
            NotificationCenter.default.addObserver(self, selector: #selector(keyboardMoved(_:)), name: name, object: nil)
        }
    }

    @objc private func keyboardMoved(_ note: Notification) {
        guard let end = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
        keyboard = end
        setNeedsLayout()
    }

    /// How much of the text's lower end the keyboard and its bar cover. Nothing when SwiftUI has made
    /// the view smaller already.
    var coveredBelow: CGFloat {
        guard isFirstResponder, let window, !keyboard.isNull, keyboard.height > 0 else { return 0 }
        let keys = window.convert(keyboard, from: window.screen.coordinateSpace)
        return max(0, min(bounds.height, convert(bounds, to: window).maxY - keys.minY))
    }

    /// Scrolls just as far as the caret's line needs to be in sight; a selection stays where it is.
    func followCaret() {
        guard isFirstResponder, bounds.height > 0, selectedRange.length == 0, let at = selectedTextRange?.end else { return }
        let caret = caretRect(for: at)
        guard !caret.isNull, !caret.isInfinite else { return }
        let (top, bottom) = (bounds.minY + adjustedContentInset.top, bounds.maxY - adjustedContentInset.bottom)
        var y = contentOffset.y
        if caret.maxY + 8 > bottom {
            y += caret.maxY + 8 - bottom
        } else if caret.minY < top {
            y -= min(top - caret.minY, y + adjustedContentInset.top)
        }
        if y != contentOffset.y { setContentOffset(CGPoint(x: contentOffset.x, y: y), animated: false) }
    }
}

#if DEBUG
    /// Where the caret is on the screen, for `CaretUITests`: a UI test sees no caret.
    extension CodeTextView {
        static let tellsCaret = ProcessInfo.processInfo.environment["FERRIS_IDEA_UITEST_CARET"] != nil

        var caretOnScreen: String? {
            guard Self.tellsCaret, let window, let at = selectedTextRange?.end else { return nil }
            return "\(Int(convert(caretRect(for: at), to: window).maxY))"
        }
    }
#endif
