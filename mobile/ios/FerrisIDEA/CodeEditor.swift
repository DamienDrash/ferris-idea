import SwiftUI
import UIKit

/// Where the caret is, from 1, for the status line (SPEC-0382 v2 behaviour 5).
struct Caret: Equatable {
    let line: Int
    let column: Int
}

/// The editor's text: JetBrains Mono on the editor background, the gutter with line numbers, the
/// caret row, and the desktop scheme's colours from the core's highlighter (SPEC-0382 behaviours
/// 10, 11 and 15). A file over 1 MB is shown plain.
struct CodeEditor: UIViewRepresentable {
    @Binding var text: String
    let path: String
    var line: UInt32?
    var editable = true
    /// The find bar's matches, marked in the text; the current one selected (behaviour 12).
    var marks = FindMarks()
    /// The host's problems of the file (behaviour 14).
    var problems: [Problem] = []
    /// The text for the bars, and the key row's Ctrl.
    var handle: CodeHandle?
    var keys: KeyBarState?
    var caret: (Caret) -> Void = { _ in }
    /// A tap on a problem's icon in the gutter, with its line from 1.
    var problemTapped: (Int) -> Void = { _ in }
    /// A key typed after the key bar's Ctrl.
    var command: (Character) -> Void = { _ in }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> CodeTextView {
        let view = CodeTextView()
        view.delegate = context.coordinator
        view.isEditable = editable
        view.accessibilityIdentifier = editable ? "editor" : "file-text"
        view.text = text
        // A file opens at its start; UIKit puts the caret behind the text.
        view.selectedRange = NSRange(location: 0, length: 0)
        view.problems = problems
        view.problemTapped = { [weak coordinator = context.coordinator] in coordinator?.parent.problemTapped($0) }
        if editable {
            view.controlState = keys
            view.command = { [weak coordinator = context.coordinator] in coordinator?.parent.command($0) }
            view.followKeyboard()
        }
        context.coordinator.view = view
        handle?.view = view
        context.coordinator.textChanged()
        context.coordinator.jump(to: line)
        return view
    }

    func updateUIView(_ view: CodeTextView, context: Context) {
        context.coordinator.parent = self
        // Set only on a change: setting it again ends editing.
        if view.isEditable != editable { view.isEditable = editable }
        if view.text != text {
            // Undo, redo, reload or a replace: the new text, the caret kept where it can be.
            let at = view.selectedRange
            view.text = text
            view.selectedRange = NSRange(location: min(at.location, (text as NSString).length), length: 0)
            context.coordinator.textChanged()
            context.coordinator.marks = FindMarks()
            view.followCaret()
        }
        if view.problems != problems { view.problems = problems }
        if context.coordinator.line != line { context.coordinator.jump(to: line) }
        if context.coordinator.marks != marks {
            let reveal = marks.shown != context.coordinator.shown
            context.coordinator.marks = marks
            context.coordinator.shown = marks.shown
            view.mark(marks, reveal: reveal)
        }
    }

    @MainActor
    final class Coordinator: NSObject, UITextViewDelegate {
        var parent: CodeEditor
        weak var view: CodeTextView?
        private(set) var line: UInt32?
        private let highlighter: Highlighter
        /// Counts the texts; a result for an older one is dropped.
        private var version = 0
        private var running: Task<Void, Never>?
        private var again = false
        private var reported: Caret?
        var marks = FindMarks()
        var shown = 0

        init(_ parent: CodeEditor) {
            self.parent = parent
            highlighter = Highlighter(path: parent.path)
        }

        func textViewDidChange(_ textView: UITextView) {
            parent.text = textView.text
            textChanged()
            view?.followCaret()
        }

        func textViewDidChangeSelection(_ textView: UITextView) {
            guard let view else { return }
            view.caretMoved()
            report(view.caret)
            view.followCaret()
        }

        /// Told after the view update that moved it: the status line is SwiftUI state.
        private func report(_ caret: Caret) {
            guard caret != reported else { return }
            reported = caret
            let tell = parent.caret
            DispatchQueue.main.async { tell(caret) }
        }

        func scrollViewDidScroll(_ scrollView: UIScrollView) {
            view?.setNeedsLayout()
            if let view, !view.colored(view.visibleRange) { highlight() }
        }

        func textChanged() {
            view?.textChanged()
            version += 1
            highlight()
            if let view { report(view.caret) }
        }

        /// The lines on screen first, a few screens around them with it (behaviour 15). One at a
        /// time, so an older text never reaches the highlighter after a newer one.
        private func highlight() {
            again = true
            guard running == nil else { return }
            running = Task { [weak self] in
                while let self, self.again {
                    self.again = false
                    await self.highlightOnce()
                }
                self?.running = nil
            }
        }

        private func highlightOnce() async {
            guard let view else { return }
            let (text, at, ours, h) = (view.text ?? "", view.visibleRange, version, highlighter)
            let span = max(at.length, 2000)
            let from = max(0, at.location - span)
            let to = min(view.textStorage.length, at.location + at.length + span)
            let runs = await Task.detached {
                h.update(text: text) ? h.runs(start: UInt32(from), end: UInt32(to)) : []
            }.value
            // An input method's unfinished text is left alone; its end is a change of its own.
            guard ours == version, view.markedTextRange == nil else { return }
            view.paint(runs, in: NSRange(location: from, length: to - from))
        }

        func jump(to line: UInt32?) {
            self.line = line
            guard let line, let view else { return }
            view.place(line: Int(line))
        }
    }
}

/// The text view under [`CodeEditor`]: TextKit 1, so line fragments can be read for the gutter.
final class CodeTextView: UITextView {
    private let gutter = GutterView()
    private let caretRow = UIView()
    let wavyLines = ProblemMarksView()
    var problems: [Problem] = [] {
        didSet {
            markProblems()
            gutter.setNeedsDisplay()
        }
    }
    /// The worst problem of each line, from 0.
    var worstByLine: [Int: ProblemSeverity] = [:]
    var problemTapped: ((Int) -> Void)?
    var controlState: KeyBarState?
    var command: ((Character) -> Void)?
    /// The UTF-16 offset where each line starts.
    private(set) var lineStarts = [0]
    private var paintedRange = NSRange(location: 0, length: 0)
    /// A line to show once the view has its size.
    private var wanted: Int?
    /// The keyboard with the key bar, in the screen's coordinates.
    var keyboard = CGRect.null
    /// How high the text was at the last layout; a change of it moves the text to the caret.
    private var room: CGFloat = 0
    /// TextKit 1 does not keep the storage alive itself.
    private let storage = NSTextStorage()
    private(set) var caret = Caret(line: 1, column: 1)

    static let iconSize: CGFloat = 14

    /// JetBrains Mono at the size the phone's text size asks for now.
    static var font: UIFont {
        UIFontMetrics(forTextStyle: .body).scaledFont(
            for: UIFont(name: "JetBrainsMono-Regular", size: 17)
                ?? .monospacedSystemFont(ofSize: 17, weight: .regular))
    }

    init() {
        // TextKit 1 from the start, whose line fragments the gutter reads.
        let layout = NSLayoutManager()
        layout.allowsNonContiguousLayout = true
        storage.addLayoutManager(layout)
        let container = NSTextContainer(size: CGSize(width: 0, height: CGFloat.greatestFiniteMagnitude))
        container.widthTracksTextView = true
        layout.addTextContainer(container)
        super.init(frame: .zero, textContainer: container)
        font = Self.font
        adjustsFontForContentSizeCategory = true
        textColor = Theme.uiToken(\.editorText)
        backgroundColor = Theme.uiToken(\.editorBackground)
        tintColor = Theme.uiToken(\.accent)
        autocorrectionType = .no
        autocapitalizationType = .none
        smartQuotesType = .no
        smartDashesType = .no
        spellCheckingType = .no
        // The frame has a key for it; a tablet's bar of suggestions would lie over the frame.
        keyboardDismissMode = .none
        inputAssistantItem.leadingBarButtonGroups = []
        inputAssistantItem.trailingBarButtonGroups = []
        alwaysBounceVertical = true
        caretRow.backgroundColor = Theme.uiToken(\.caretRow)
        caretRow.isUserInteractionEnabled = false
        insertSubview(caretRow, at: 0)
        gutter.text = self
        addSubview(gutter)
        wavyLines.text = self
        addSubview(wavyLines)
        registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) { (view: CodeTextView, _) in
            view.font = Self.font
            view.textChanged()
            view.delegate?.scrollViewDidScroll?(view)
        }
        gutter.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tappedGutter(_:))))
    }

    @objc private func tappedGutter(_ tap: UITapGestureRecognizer) {
        if let line = problemLine(atY: tap.location(in: self).y) { problemTapped?(line + 1) }
    }

    /// The line, from 0, at a height of the text, when it has a problem.
    func problemLine(atY y: CGFloat) -> Int? {
        guard !problems.isEmpty, textStorage.length > 0 else { return nil }
        let glyph = layoutManager.glyphIndex(for: CGPoint(x: 0, y: y - textContainerInset.top), in: textContainer)
        let line = lineIndex(of: layoutManager.characterIndexForGlyph(at: glyph))
        return worstByLine[line] == nil ? nil : line
    }

    /// A latched Ctrl takes the next letter as a command of the desktop keymap (behaviour 13).
    override func insertText(_ text: String) {
        if let state = controlState, state.control, text.count == 1, let c = text.lowercased().first {
            state.control = false
            command?(c)
            return
        }
        super.insertText(text)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    var visibleRange: NSRange {
        let glyphs = layoutManager.glyphRange(forBoundingRect: bounds, in: textContainer)
        return layoutManager.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
    }

    func colored(_ range: NSRange) -> Bool { NSIntersectionRange(range, paintedRange) == range }

    /// The line, from 0, of a UTF-16 offset.
    func lineIndex(of offset: Int) -> Int {
        var (low, high) = (0, lineStarts.count - 1)
        while low < high {
            let mid = (low + high + 1) / 2
            if lineStarts[mid] <= offset { low = mid } else { high = mid - 1 }
        }
        return low
    }

    func textChanged() {
        let ns = (text ?? "") as NSString
        var starts = [0]
        ns.enumerateSubstrings(in: NSRange(location: 0, length: ns.length), options: [.byLines, .substringNotRequired]) {
            _, _, enclosing, _ in
            let next = enclosing.location + enclosing.length
            if next > starts.last! { starts.append(next) }
        }
        // A last line without a line break is no extra line.
        if starts.count > 1, starts.last == ns.length, !(ns.length > 0 && "\n\r".contains(ns.substring(from: ns.length - 1))) {
            starts.removeLast()
        }
        lineStarts = starts
        markProblems()
        paintedRange = NSRange(location: 0, length: 0)
        let digits = CGFloat(max(2, String(starts.count).count))
        // Room for the line number and, at its left, a problem's icon.
        let width = ceil(digits * ("0" as NSString).size(withAttributes: [.font: Self.font]).width) + 20 + Self.iconSize
        textContainerInset = UIEdgeInsets(top: 8, left: width + 6, bottom: 8, right: 8)
        gutter.width = width
        caretMoved()
        setNeedsLayout()
    }

    func caretMoved() {
        let at = selectedRange.location
        let index = lineIndex(of: at)
        let start = lineStarts[index]
        let ns = textStorage.mutableString
        // Characters as the host and the core count them.
        let column = ns.substring(with: NSRange(location: start, length: max(0, min(at, ns.length) - start)))
            .unicodeScalars.count
        caret = Caret(line: index + 1, column: column + 1)
        setNeedsLayout()
    }

    /// Puts the caret at the start of a line, from 1, and shows it.
    func place(line: Int) {
        guard bounds.height > 0 else {
            wanted = line
            return
        }
        wanted = nil
        let start = lineStarts[min(max(line - 1, 0), lineStarts.count - 1)]
        layoutManager.ensureLayout(forCharacterRange: NSRange(location: 0, length: start))
        selectedRange = NSRange(location: start, length: 0)
        scrollRangeToVisible(selectedRange)
    }

    /// Colours `range` with the runs; whatever has no run is plain editor text.
    func paint(_ runs: [HighlightRun], in range: NSRange) {
        let length = textStorage.length
        let range = NSIntersectionRange(range, NSRange(location: 0, length: length))
        textStorage.beginEditing()
        textStorage.addAttribute(.foregroundColor, value: Theme.uiToken(\.editorText), range: range)
        for run in runs {
            let r = NSRange(location: Int(run.start), length: Int(run.length))
            guard r.location + r.length <= length else { continue }
            textStorage.addAttribute(.foregroundColor, value: Self.colour(run.kind), range: r)
        }
        textStorage.endEditing()
        paintedRange = range
        typingAttributes = [.font: Self.font, .foregroundColor: Theme.uiToken(\.editorText)]
    }

    /// Marks the matches; selects and shows the current one when the find bar asks for it, not
    /// while the text is typed in.
    func mark(_ marks: FindMarks, reveal: Bool) {
        let length = textStorage.length
        textStorage.removeAttribute(.backgroundColor, range: NSRange(location: 0, length: length))
        // The current one stands out also while the find field has the focus and hides the selection.
        let plain = Theme.uiToken(\.editorSelection).withAlphaComponent(0.45)
        for (i, m) in marks.matches.enumerated() where Int(m.start + m.length) <= length {
            textStorage.addAttribute(
                .backgroundColor, value: i == marks.current ? Theme.uiToken(\.editorSelection) : plain,
                range: NSRange(location: Int(m.start), length: Int(m.length)))
        }
        if reveal, let i = marks.current, i < marks.matches.count {
            let m = marks.matches[i]
            selectedRange = NSRange(location: Int(m.start), length: Int(m.length))
            scrollRangeToVisible(selectedRange)
        }
    }

    static func colour(_ kind: HighlightKind) -> UIColor {
        switch kind {
        case .keyword: Theme.uiToken(\.keyword)
        case .string: Theme.uiToken(\.string)
        case .number: Theme.uiToken(\.number)
        case .comment: Theme.uiToken(\.comment)
        case .function: Theme.uiToken(\.function)
        case .type: Theme.uiToken(\.type)
        case .metadata: Theme.uiToken(\.metadata)
        case .escape: Theme.uiToken(\.escape)
        }
    }

    /// The rect of the caret's whole line, wrapped parts included, in the view's coordinates.
    func rect(ofLine index: Int) -> CGRect {
        let length = textStorage.length
        let start = lineStarts[index]
        let end = index + 1 < lineStarts.count ? lineStarts[index + 1] : length
        var rect: CGRect
        if start >= length, length > 0 {
            rect = layoutManager.extraLineFragmentRect
            if rect.isEmpty {
                let last = layoutManager.lineFragmentRect(forGlyphAt: max(0, layoutManager.numberOfGlyphs - 1), effectiveRange: nil)
                rect = last.offsetBy(dx: 0, dy: last.height)
            }
        } else if length == 0 {
            rect = CGRect(x: 0, y: 0, width: 0, height: Self.font.lineHeight)
        } else {
            let glyphs = layoutManager.glyphRange(forCharacterRange: NSRange(location: start, length: max(1, end - start)), actualCharacterRange: nil)
            rect = layoutManager.boundingRect(forGlyphRange: glyphs, in: textContainer)
        }
        return CGRect(x: 0, y: rect.minY + textContainerInset.top, width: 0, height: rect.height)
    }

    #if DEBUG
        override var accessibilityLabel: String? {
            get { caretOnScreen ?? super.accessibilityLabel }
            set { super.accessibilityLabel = newValue }
        }
    #endif

    /// Leaves room for the keyboard; when that or the view's own height changed, the caret comes back into sight.
    private func makeRoom() {
        let below = coveredBelow
        if contentInset.bottom != below {
            contentInset.bottom = below
            verticalScrollIndicatorInsets.bottom = below
        }
        let now = bounds.height - below
        guard now != room else { return }
        room = now
        followCaret()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if let wanted, bounds.height > 0 { place(line: wanted) }
        makeRoom()
        let row = rect(ofLine: caret.line - 1)
        caretRow.frame = CGRect(x: bounds.minX, y: row.minY, width: bounds.width, height: row.height)
        sendSubviewToBack(caretRow)
        gutter.frame = CGRect(x: bounds.minX, y: bounds.minY, width: gutter.width, height: bounds.height)
        bringSubviewToFront(gutter)
        gutter.setNeedsDisplay()
        wavyLines.frame = bounds
        wavyLines.setNeedsDisplay()
    }
}

/// Line numbers in `lineNumber`, the caret's in `editorText` (behaviour 10); drawn for the lines
/// on screen only.
final class GutterView: UIView {
    weak var text: CodeTextView?
    var width: CGFloat = 40

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        isAccessibilityElement = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    /// Only a problem's icon takes a touch; elsewhere it places the caret, as in the text.
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        guard super.point(inside: point, with: event), let view = text else { return false }
        return view.problemLine(atY: convert(point, to: view).y) != nil
    }

    override func draw(_ rect: CGRect) {
        guard let view = text else { return }
        let first = view.lineIndex(of: view.visibleRange.location)
        let style = NSMutableParagraphStyle()
        style.alignment = .right
        let font = CodeTextView.font.withSize(CodeTextView.font.pointSize * 0.85)
        var index = first
        while index < view.lineStarts.count {
            let row = view.rect(ofLine: index).offsetBy(dx: 0, dy: -view.bounds.minY)
            if row.minY > bounds.maxY { break }
            if let severity = view.worstByLine[index], let icon = UIImage(named: severity == .error ? "problem.error" : "problem.warning") {
                let size = CodeTextView.iconSize
                icon.draw(in: CGRect(x: 2, y: row.minY + (CodeTextView.font.lineHeight - size) / 2, width: size, height: size))
            }
            let colour = index + 1 == view.caret.line ? Theme.uiToken(\.editorText) : Theme.uiToken(\.lineNumber)
            let label = "\(index + 1)" as NSString
            let height = min(row.height, font.lineHeight)
            label.draw(
                in: CGRect(x: 0, y: row.minY + (CodeTextView.font.lineHeight - height) / 2, width: width - 10, height: height),
                withAttributes: [.font: font, .foregroundColor: colour, .paragraphStyle: style])
            index += 1
        }
    }
}

/// Says why a file over 1 MB is plain (behaviour 15).
struct LargeFileNote: View {
    let text: String

    var body: some View {
        if text.utf8.count > 1 << 20 {
            Text("Over 1 MB: shown without highlighting and problem marks")
                .font(.caption).foregroundStyle(Theme.textMuted)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 12).padding(.vertical, 4)
                .background(Theme.island)
        }
    }
}
