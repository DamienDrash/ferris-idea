import SwiftUI

/// A shell on the host (SPEC-0326 v5 behaviours 29, 30 and 39): plain text, an input line and the
/// keys a phone keyboard lacks.
struct TerminalView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let project: RemoteProject
    @State private var terminal: RemoteTerminal?
    @State private var text = ""
    @State private var line = ""
    @State private var ended: String?
    @State private var reader: Task<Void, Never>?

    var body: some View {
        VStack(spacing: 0) {
            if terminal == nil {
                Spacer()
                openButton
                if !project.rights().contains("run") {
                    Text("The host did not grant this device `run`.").font(.footnote)
                }
                Spacer()
            } else {
                ScrollViewReader { scroller in
                    ScrollView {
                        Text(text)
                            .font(Theme.mono(.caption))
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(6)
                            .accessibilityIdentifier("terminal-text")
                        Color.clear.frame(height: 1).id("end")
                    }
                    .onChange(of: text) { _, _ in scroller.scrollTo("end", anchor: .bottom) }
                }
                if let ended {
                    // Its text stays; another one can follow.
                    Text(ended).font(.footnote).padding(4)
                    openButton.padding(6)
                } else {
                    // While typing the frame's key row has them, above the keyboard.
                    if !shell.place.typing {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack {
                                ForEach(terminalKeys, id: \.label) { key, label in
                                    Button(label) { Task { await send(key: key) } }
                                }
                                Button("Close the shell") { Task { await close() } }
                            }
                            .buttonStyle(PanelButton())
                            .padding(.horizontal, 6)
                        }
                    }
                    TextField("Command", text: $line)
                        .font(Theme.mono(.body))
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.send)
                        .onSubmit { Task { await submit() } }
                        .padding(6)
                        .accessibilityIdentifier("terminal-input")
                }
            }
        }
        .toolPage("Terminal")
        // The keys of the frame are this shell's while it lives.
        .onChange(of: terminal != nil && ended == nil, initial: true) { _, on in
            shell.terminalKey = on ? { key in Task { await send(key: key) } } : nil
        }
        .onDisappear { reader?.cancel() }
    }

    private var openButton: some View {
        Button("Open a terminal on the host") { Task { await open() } }
            .disabled(!project.rights().contains("run"))
    }

    private func open() async {
        let project = self.project
        guard let opened = await model.run({ try project.openTerminal(cols: 60, rows: 40) })
        else { return }
        terminal = opened
        ended = nil
        text = ""
        line = ""
        reader = Task { await follow(opened) }
    }

    /// Reads until the shell ends; a lost connection reconnects and goes on (behaviour 30).
    private func follow(_ terminal: RemoteTerminal) async {
        while !Task.isCancelled {
            do {
                let out = try await Task.detached { try terminal.read(waitMs: 500) }.value
                if let now = out.text { text = now }
                if out.ended {
                    ended = out.reason ?? out.exitCode.map { "The shell exited with \($0)." }
                        ?? "The shell ended."
                    return
                }
            } catch MobileError.Disconnected {
                await model.reconnect()
                try? await Task.sleep(for: .seconds(1))
            } catch {
                model.error = describe(error)
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }

    private func submit() async {
        guard let terminal else { return }
        let typed = line
        line = ""
        _ = await model.run { () throws -> Void in
            try terminal.write(text: typed)
            try terminal.key(key: .enter)
        }
    }

    private func send(key: TerminalKey) async {
        guard let terminal else { return }
        _ = await model.run { try terminal.key(key: key) }
    }

    private func close() async {
        guard let terminal else { return }
        _ = await model.run { try terminal.closeShell() }
    }
}

/// A finished test run's results, failed tests first (v5 behaviour 39).
struct TestReportView: View {
    let report: TestReport

    var body: some View {
        let c = report.counts
        Section(
            "Tests: \(c.passed) passed, \(c.failed) failed, \(c.errors) errors, \(c.skipped) skipped"
        ) {
            ForEach(Array(ordered.enumerated()), id: \.offset) { _, t in
                DisclosureGroup {
                    if let m = t.message {
                        Text(m).font(Theme.mono(.caption)).textSelection(.enabled)
                    }
                } label: {
                    HStack {
                        Icon(icon(t.status)).accessibilityHidden(false).accessibilityLabel(said(t.status))
                        VStack(alignment: .leading) {
                            Text(t.name).font(Theme.mono(.body)).lineLimit(2)
                            if !t.suite.isEmpty { Text(t.suite).font(.caption) }
                        }
                    }
                }
            }
            if report.truncated { Text("Only the first 2000 tests are listed.").font(.caption) }
        }
    }

    private var ordered: [TestResult] {
        let bad = report.tests.filter { $0.status == .failed || $0.status == .error }
        return bad + report.tests.filter { $0.status != .failed && $0.status != .error }
    }

    private func icon(_ s: TestStatus) -> String {
        switch s {
        case .passed: "test.passed"
        case .failed: "test.failed"
        case .error: "test.error"
        case .skipped: "test.ignored"
        }
    }

    private func said(_ s: TestStatus) -> String {
        switch s {
        case .passed: "passed"
        case .failed: "failed"
        case .error: "error"
        case .skipped: "skipped"
        }
    }
}
