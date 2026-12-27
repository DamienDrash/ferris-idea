import SwiftUI

/// What an agent's turn changed, file by file (SPEC-0326 behaviour 74).
struct AgentChangesView: View {
    @ObservedObject var desk: AgentDesk
    let agent: String
    @State private var changes: AgentChanges?
    @State private var error: String?

    var body: some View {
        PanelList {
            if let error { Text(verbatim: error).foregroundStyle(Theme.error) }
            if let changes {
                if changes.turns.count > 1 {
                    Picker("Turn", selection: Binding(get: { changes.turn }, set: { turn in Task { await load(turn) } })) {
                        ForEach(changes.turns.sorted(by: >), id: \.self) { Text(verbatim: "Turn \($0)").tag($0) }
                    }
                } else if changes.turn > 0 {
                    Text(verbatim: "Turn \(changes.turn)").font(.footnote).foregroundStyle(Theme.textMuted)
                }
                if changes.files.isEmpty { Text("This turn changed no files.") }
                ForEach(changes.files, id: \.path) { file in
                    NavigationLink { AgentDiffView(file: file) } label: { FileRow(file: file) }
                }
                if changes.truncated { Text("Not every changed file is listed.").font(.footnote) }
            } else if error == nil {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .toolPage("Changes")
        .refreshable { await load(changes?.turn) }
        .task { if changes == nil { await load(nil) } }
    }

    private func load(_ turn: UInt64?) async {
        let agent = self.agent
        do {
            changes = try await desk.ask { try $0.agentChanges(id: agent, turn: turn) }
            error = nil
        } catch {
            self.error = AgentDesk.words(error, reading: true)
        }
    }
}

private struct FileRow: View {
    let file: AgentFileChange

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Icon(Icon.of(file: file.path)).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: file.path).font(Theme.mono(.footnote))
                HStack(spacing: 8) {
                    Text(verbatim: file.kind).foregroundStyle(Theme.textMuted)
                    if file.diff != nil {
                        Text(verbatim: "+\(file.added)").foregroundStyle(Theme.success)
                        Text(verbatim: "−\(file.removed)").foregroundStyle(Theme.error)
                    }
                }
                .font(.caption)
            }
        }
        .frame(minHeight: 44)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            Text(verbatim: "\(file.path), \(file.kind), \(file.added) lines added, \(file.removed) removed"))
    }
}

/// One file's diff; the signs stay, so the colours are not needed to read it.
private struct AgentDiffView: View {
    let file: AgentFileChange

    var body: some View {
        Group {
            if let diff = file.diff {
                let lines = DiffLine.lines(of: diff)
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(lines) { line in
                            Text(verbatim: line.text.isEmpty ? " " : line.text)
                                .font(Theme.mono(.caption))
                                .foregroundStyle(colour(line.kind))
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .accessibilityLabel(Text(verbatim: line.spoken))
                        }
                    }
                    .padding(12)
                }
            } else {
                Text("No text diff for this file").foregroundStyle(Theme.textMuted)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(Theme.island)
        .toolPage((file.path as NSString).lastPathComponent)
    }

    private func colour(_ kind: DiffLine.Kind) -> Color {
        switch kind {
        case .added: Theme.success
        case .removed: Theme.error
        case .head: Theme.textMuted
        case .same: Theme.text
        }
    }
}

/// A line of a unified diff.
struct DiffLine: Identifiable, Equatable {
    enum Kind { case added, removed, head, same }

    /// A line longer than this is cut on the phone, and says so: one of a megabyte cannot be laid out.
    static let longest = 2000

    let id: Int
    let kind: Kind
    let text: String

    var spoken: String {
        switch kind {
        case .added: "added: \(text.dropFirst())"
        case .removed: "removed: \(text.dropFirst())"
        case .head, .same: text
        }
    }

    static func lines(of diff: String) -> [DiffLine] {
        var hunk = false
        var lines = diff.split(separator: "\n", omittingEmptySubsequences: false)
        if lines.last?.isEmpty == true { lines.removeLast() }
        return lines.enumerated().map { i, line in
            if line.hasPrefix("@@") { hunk = true }
            // Before the first hunk `---` and `+++` name the files; inside one they are text.
            let kind: Kind =
                if !hunk || line.hasPrefix("@@") { .head } else if line.hasPrefix("+") { .added }
                else if line.hasPrefix("-") { .removed } else { .same }
            let text = line.count > longest ? line.prefix(longest) + "… (cut)" : line
            return DiffLine(id: i, kind: kind, text: String(text))
        }
    }
}
