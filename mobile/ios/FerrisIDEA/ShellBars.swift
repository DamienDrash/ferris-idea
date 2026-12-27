import SwiftUI
import UIKit

/// A bar's text grows to the first accessibility size; beyond it, pressing a button long shows it
/// large, as in the system's own bars.
let barSizes = ...DynamicTypeSize.accessibility1

/// What becomes of unsaved text of a host's file: its document is shared with the windows that have it open.
let sharedTextNote = "A window on the computer that has the file open keeps the unsaved text. Otherwise it is lost."

func unsavedChanges(_ files: Int) -> String {
    files == 1 ? "1 file has unsaved changes" : "\(files) files have unsaved changes"
}

/// The open files; a modified one has a dot, the selected one the desktop's underline.
struct EditorTabs: View {
    @EnvironmentObject private var shell: Shell

    var body: some View {
        ScrollViewReader { scroller in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 0) {
                    ForEach(shell.files) { tab($0).id($0.id) }
                }
            }
            .onChange(of: shell.selected) { _, now in withAnimation { scroller.scrollTo(now) } }
        }
        .frame(maxHeight: .infinity)
        .dynamicTypeSize(barSizes)
        .background(Theme.island)
        .overlay(alignment: .bottom) { Theme.border.frame(height: 1) }
    }

    private func tab(_ file: OpenFile) -> some View {
        let selected = shell.selected == file.path
        let modified = shell.modified.contains(file.path)
        return HStack(spacing: 0) {
            Group {
                // A tap on the selected tab opens the file's menu (behaviour 51); its arrow says so.
                if selected {
                    Menu { FileEntries(path: file.path) } label: { name(file, modified: modified, arrow: true) }
                        .menuOrder(.fixed)
                        .accessibilityHint("Shows what can be done with the file")
                } else {
                    Button { shell.selected = file.path } label: { name(file, modified: modified, arrow: false) }
                }
            }
            .accessibilityLabel(modified ? "\(file.name), modified" : file.name)
            .accessibilityAddTraits(selected ? .isSelected : [])
            .accessibilityIdentifier("tab \(file.path)")
            Button { shell.askClose(file.path) } label: { Icon("close", size: 16).button() }
                .accessibilityLabel("Close \(file.name)")
        }
        .buttonStyle(.plain)
        .background(selected ? Theme.tabSelected : .clear)
        .overlay(alignment: .bottom) {
            if selected { Theme.tabUnderline.frame(height: Tokens.tabUnderlineHeight) }
        }
    }

    private func name(_ file: OpenFile, modified: Bool, arrow: Bool) -> some View {
        HStack(spacing: 6) {
            Icon(Icon.of(file: file.name), size: 16)
            Text(file.name).font(.subheadline).foregroundStyle(Theme.text)
            if modified { Circle().fill(Theme.accent).frame(width: 7, height: 7) }
            if arrow { Icon("chevron.down", size: 14) }
        }
        .padding(.leading, 12)
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

/// The connection behind its mark in the bars.
struct ConnectionView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            PanelList {
                ErrorRow()
                if let project = shell.project {
                    LabeledContent("Host", value: project.address())
                    if let host = model.hosts.first(where: { $0.address == project.address() }) {
                        LabeledContent("Host key") { Text(host.fingerprint).font(Theme.mono(.caption)) }
                    }
                    LabeledContent("State", value: model.connected ? "Connected, encrypted" : "Not connected")
                    LabeledContent("This device may", value: shell.rights.sorted().joined(separator: ", "))
                    Button("Reconnect") { Task { await model.reconnect() } }
                }
            }
            .navigationTitle("Connection")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
    }
}

extension View {
    /// An icon as a button: 44 points each way.
    func button() -> some View { frame(width: 44, height: 44).contentShape(Rectangle()) }
}
