import SwiftUI

/// The host's notices, newest first, read again every few seconds while shown (SPEC-0326 v10
/// behaviour 64).
struct NoticesView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let project: RemoteProject
    @State private var notices: [HostNotice] = []

    var body: some View {
        NavigationStack {
            PanelList {
                ErrorRow()
                if notices.isEmpty { Text("No notices from the host") }
                ForEach(notices.reversed(), id: \.seq) { n in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(n.title)
                        if let detail = n.detail { Text(detail).font(.caption) }
                        Text(
                            "\(n.kind) · "
                                + Date(timeIntervalSince1970: Double(n.timeMs) / 1000)
                                .formatted(date: .omitted, time: .shortened)
                        )
                        .font(.caption2).foregroundStyle(Theme.textMuted)
                    }
                }
            }
            .navigationTitle("Notices")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
            }
            .refreshable { await load() }
            .task {
                while !Task.isCancelled {
                    await load()
                    try? await Task.sleep(for: .seconds(5))
                }
            }
        }
    }

    private func load() async {
        let (project, since) = (project, notices.last?.seq ?? 0)
        guard let newer = try? await Task.detached(operation: { try project.notices(since: since) })
            .value
        else { return }
        notices = Array((notices + newer).suffix(200))
    }
}

/// The problems of the open file as the host sees it (v10 behaviour 64).
struct ProblemsView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let editor: RemoteEditor
    @State private var problems: Problems?

    var body: some View {
        NavigationStack {
            PanelList {
                ErrorRow()
                if let problems {
                    if problems.items.isEmpty { Text("No problems") }
                    ForEach(Array(problems.items.enumerated()), id: \.offset) { _, p in
                        HStack(alignment: .firstTextBaseline) {
                            Icon(icon(p.severity)).accessibilityHidden(false).accessibilityLabel(said(p.severity))
                            VStack(alignment: .leading) {
                                Text(p.message)
                                Text("Line \(p.line), column \(p.column) · \(p.source)")
                                    .font(.caption).foregroundStyle(Theme.textMuted)
                            }
                        }
                    }
                    if let server = problems.server {
                        Text("No language server: \(server)").font(.caption)
                    }
                }
            }
            .navigationTitle("Problems")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
            }
            .refreshable { await load() }
            .task { await load() }
        }
    }

    private func load() async {
        let editor = self.editor
        problems = await model.run { try editor.problems() } ?? problems
    }

    private func icon(_ s: ProblemSeverity) -> String {
        switch s {
        case .error: "problem.error"
        case .warning: "problem.warning"
        case .weak: "problem.info"
        }
    }

    private func said(_ s: ProblemSeverity) -> String {
        switch s {
        case .error: "error"
        case .warning: "warning"
        case .weak: "weak warning"
        }
    }
}
