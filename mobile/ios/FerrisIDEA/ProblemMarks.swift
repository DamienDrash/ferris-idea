import UIKit

/// The host's problems in the editor (SPEC-0382 behaviours 10 and 14): a wavy line under each
/// problem's word in `error` or `warning`, and the worst problem's icon in the gutter.
extension CodeTextView {
    /// The marks again, after the problems or the text changed.
    func markProblems() {
        wavyLines.marks = problems.isEmpty ? [] : problemMarks(text: text ?? "", problems: problems)
        worstByLine = [:]
        for m in wavyLines.marks {
            let line = Int(m.line) - 1
            if worstByLine[line] != .error { worstByLine[line] = m.severity }
        }
    }

    static func colour(_ severity: ProblemSeverity) -> UIColor {
        severity == .error ? Theme.uiToken(\.error) : Theme.uiToken(\.warning)
    }
}

/// Draws the wavy lines of the problems on screen; takes no touch.
final class ProblemMarksView: UIView {
    weak var text: CodeTextView?
    var marks: [ProblemMark] = [] { didSet { setNeedsDisplay() } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        isUserInteractionEnabled = false
        isAccessibilityElement = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override func draw(_ rect: CGRect) {
        guard let view = text, let context = UIGraphicsGetCurrentContext() else { return }
        let visible = view.visibleRange
        let length = view.textStorage.length
        for m in marks {
            let r = NSRange(location: Int(m.range.start), length: Int(m.range.length))
            guard r.location + r.length <= length, NSIntersectionRange(r, visible).length > 0 else { continue }
            let glyphs = view.layoutManager.glyphRange(forCharacterRange: r, actualCharacterRange: nil)
            view.layoutManager.enumerateEnclosingRects(
                forGlyphRange: glyphs, withinSelectedGlyphRange: NSRange(location: NSNotFound, length: 0),
                in: view.textContainer
            ) { box, _ in
                let y = box.maxY + view.textContainerInset.top - view.bounds.minY - 1.5
                let x0 = box.minX + view.textContainerInset.left
                let path = UIBezierPath()
                path.move(to: CGPoint(x: x0, y: y))
                var x = x0
                var up = true
                while x < x0 + box.width {
                    x += 2
                    path.addLine(to: CGPoint(x: x, y: y + (up ? -1.5 : 1.5)))
                    up.toggle()
                }
                context.setStrokeColor(CodeTextView.colour(m.severity).cgColor)
                context.setLineWidth(1)
                context.addPath(path.cgPath)
                context.strokePath()
            }
        }
    }
}
