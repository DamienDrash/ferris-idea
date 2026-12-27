import SwiftUI

/// A database file of a local project: its tables and a SQL console, read-only until changes are
/// allowed (SPEC-0326 v11 behaviour 69).
struct LocalDatabaseView: View {
    @EnvironmentObject private var model: AppModel
    let project: LocalProject
    let path: String
    @State private var database: LocalDatabase?
    @State private var writable = false
    @State private var tables: [DbTable] = []
    @State private var sql = ""
    @State private var result: SqlResult?
    @State private var running = false
    @FocusState private var typing: Bool

    var body: some View {
        PanelList {
            Section {
                Toggle("Allow changes", isOn: $writable)
                    .onChange(of: writable) { _, _ in Task { await open() } }
            } footer: {
                Text(writable ? "Statements change the file as they run." : "Read-only: nothing changes the file.")
            }
            Section("Tables") {
                if tables.isEmpty { Text("No tables").foregroundStyle(Theme.textMuted) }
                ForEach(tables, id: \.name) { table in
                    DisclosureGroup(table.view ? "\(table.name) (view)" : table.name) {
                        ForEach(table.columns, id: \.name) { c in
                            HStack {
                                Text(c.name)
                                Spacer()
                                Text(describe(c)).font(.caption).foregroundStyle(Theme.textMuted)
                            }
                        }
                        Button("Select the first rows") { sql = "SELECT * FROM \"\(table.name)\" LIMIT 100" }
                    }
                }
            }
            Section {
                TextEditor(text: $sql)
                    .font(Theme.mono(.body))
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .foregroundStyle(Theme.editorText)
                    .scrollContentBackground(.hidden)
                    .background(Theme.editorBackground)
                    .frame(minHeight: 100)
                    .focused($typing)
                    .accessibilityIdentifier("console")
            } header: {
                // Over the text, so that Run stays in sight above the keyboard.
                HStack {
                    Text("Console")
                    Spacer()
                    Group {
                        if running {
                            Button("Cancel", role: .destructive) { database?.cancel() }
                        } else {
                            Button("Run") { Task { await run() } }.disabled(sql.isEmpty || database == nil)
                                .accessibilityIdentifier("run-sql")
                        }
                    }
                    .buttonStyle(PanelButton())
                }
            }
            if let result { ResultSection(result: result) }
        }
        .navigationBarTitleDisplayMode(.inline)
        .task { await open() }
    }

    private func describe(_ c: DbColumn) -> String {
        var parts = [c.declaredType.isEmpty ? "any" : c.declaredType]
        if c.primaryKey > 0 { parts.append("primary key") }
        if c.notNull { parts.append("not null") }
        return parts.joined(separator: ", ")
    }

    private func open() async {
        let (project, path, writable) = (self.project, self.path, self.writable)
        database = await model.run { try project.openDatabase(path: path, writable: writable) }
        await loadTables()
    }

    private func loadTables() async {
        guard let database else { return }
        tables = await model.run { try database.tables() } ?? []
    }

    private func run() async {
        guard let database else { return }
        // The keyboard would cover the result (hand test 225).
        typing = false
        running = true
        let text = sql
        result = await model.run { try database.run(sql: text) }
        running = false
        await loadTables()
    }
}

private struct ResultSection: View {
    let result: SqlResult

    var body: some View {
        Section {
            if !result.columns.isEmpty {
                ScrollView(.horizontal) {
                    Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 6) {
                        GridRow {
                            ForEach(result.columns.indices, id: \.self) { i in
                                Text(result.columns[i]).bold()
                            }
                        }
                        ForEach(result.rows.indices, id: \.self) { r in
                            GridRow {
                                ForEach(result.rows[r].indices, id: \.self) { i in
                                    if let v = result.rows[r][i] {
                                        Text(v).lineLimit(3)
                                    } else {
                                        Text("NULL").foregroundStyle(Theme.textMuted)
                                    }
                                }
                            }
                        }
                    }
                    .font(Theme.mono(.footnote))
                }
            }
        } header: {
            HStack {
                Text("Result")
                Spacer()
                Text(summary).font(.caption)
            }
        }
    }

    private var summary: String {
        var parts = ["\(result.statements) statement\(result.statements == 1 ? "" : "s")"]
        if !result.columns.isEmpty {
            parts.append("\(result.rows.count) row\(result.rows.count == 1 ? "" : "s")" + (result.truncated ? ", more not shown" : ""))
        }
        if result.changes > 0 { parts.append("\(result.changes) changed") }
        return parts.joined(separator: " · ")
    }
}
