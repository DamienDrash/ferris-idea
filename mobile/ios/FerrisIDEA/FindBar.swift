import SwiftUI

/// What the find bar marks in the editor: every match, and the current one.
struct FindMarks: Equatable {
    var matches: [TextMatch] = []
    var current: Int?
    /// Grows when the current match is to be selected and shown.
    var shown = 0
}

/// Find and replace in the open file, as a bar over the editor like the desktop's (SPEC-0382
/// behaviour 12): match case, whole words, regular expression; the matches marked and counted;
/// replace one or all, each as one undo step.
struct FindBar: View {
    let text: String
    @Binding var marks: FindMarks
    let editable: Bool
    /// Takes the replaced text as one undo step.
    let apply: (String) -> Void
    let close: () -> Void
    @State private var query = ""
    @State private var replacement = ""
    @State private var options = FindOptions(matchCase: false, wholeWords: false, regex: false)
    @State private var replacing = false
    @State private var found = FindResult(matches: [], truncated: false, problem: nil)
    /// What the matches on show were searched with.
    @State private var searched: String?
    @State private var replaced = false
    @FocusState private var focus: Bool

    var body: some View {
        VStack(spacing: 6) {
            HStack(spacing: 6) {
                Icon("search", size: 16)
                TextField("Find", text: $query)
                    .focused($focus)
                    .accessibilityIdentifier("find-query")
                    .onSubmit { step(1) }
                Text(count).font(.caption).foregroundStyle(found.problem == nil ? Theme.textMuted : Theme.error)
                    .accessibilityIdentifier("find-count")
                Button { step(-1) } label: { Icon("up", size: 16).button() }
                    .accessibilityLabel("Previous match")
                Button { step(1) } label: { Icon("down", size: 16).button() }
                    .accessibilityLabel("Next match")
                Button(action: close) { Icon("close", size: 16).button() }
                    .accessibilityLabel("Close find")
            }
            HStack(spacing: 4) {
                toggle("Cc", "Match case", \.matchCase)
                toggle("W", "Whole words", \.wholeWords)
                toggle(".*", "Regular expression", \.regex)
                Spacer(minLength: 4)
                if editable {
                    Button(replacing ? "Hide replace" : "Replace") { replacing.toggle() }
                        .font(.subheadline).frame(minHeight: 44)
                }
            }
            if replacing && editable {
                HStack(spacing: 6) {
                    TextField("Replace with", text: $replacement)
                        .accessibilityIdentifier("find-replacement")
                    Button("Replace") { replace(all: false) }.disabled(marks.current == nil)
                    Button("All") { replace(all: true) }.disabled(found.matches.isEmpty)
                        .accessibilityLabel("Replace all")
                }
                .font(.subheadline).frame(minHeight: 44)
            }
        }
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .font(Theme.mono(.body))
        .foregroundStyle(Theme.text)
        .buttonStyle(.plain)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .dynamicTypeSize(barSizes)
        .background(Theme.island)
        .overlay(alignment: .bottom) { Theme.border.frame(height: 1) }
        .onAppear { focus = true }
        .task(id: "\(query)\u{0}\(options.matchCase)\(options.wholeWords)\(options.regex)\u{0}\(text)") { await find() }
        .onDisappear { marks = FindMarks() }
    }

    private var count: String {
        if found.problem != nil { return "Bad pattern" }
        if query.isEmpty { return "" }
        if found.matches.isEmpty { return "0 results" }
        let total = "\(found.matches.count)\(found.truncated ? "+" : "")"
        return marks.current.map { "\($0 + 1)/\(total)" } ?? total
    }

    private func toggle(_ label: String, _ name: String, _ key: WritableKeyPath<FindOptions, Bool>) -> some View {
        let on = options[keyPath: key]
        return Button { options[keyPath: key].toggle() } label: {
            Text(label).font(Theme.mono(.footnote))
                .frame(minWidth: 44, minHeight: 44)
                .background(on ? Theme.selection : .clear, in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
        }
        .accessibilityLabel(name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func find() async {
        let (text, query, options) = (text, query, options)
        let now = await Task.detached { findInText(text: text, query: query, options: options) }.value
        guard !Task.isCancelled else { return }
        found = now
        // A new search or a replace shows its match; typing in the text only moves the marks.
        let asked = "\(options)\u{0}\(query)"
        let show = searched != asked
        searched = asked
        let keep = show && !replaced ? nil : marks.current.flatMap { $0 < now.matches.count ? $0 : nil }
        replaced = false
        marks = FindMarks(
            matches: now.matches, current: keep ?? (now.matches.isEmpty ? nil : 0), shown: marks.shown + (show ? 1 : 0))
    }

    private func step(_ by: Int) {
        let n = marks.matches.count
        guard n > 0 else { return }
        marks.shown += 1
        marks.current = ((marks.current ?? (by > 0 ? -1 : 0)) + by + n) % n
    }

    private func replace(all: Bool) {
        let only = all ? nil : marks.current.map { marks.matches[$0].start }
        if let now = replaceInText(text: text, query: query, replacement: replacement, options: options, only: only) {
            // The next match is shown.
            replaced = true
            searched = nil
            apply(now)
        }
    }
}
