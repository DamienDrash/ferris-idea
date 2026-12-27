import SwiftUI

/// Debugging a run configuration on the host (SPEC-0326 v5 behaviours 34 to 37 and 39).
struct DebugView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let project: RemoteProject
    @State private var configs: RunConfigurations?
    @State private var file = ""
    @State private var lines = ""
    @State private var debug: RemoteDebug?
    @State private var state: DebugState?
    @State private var output = ""
    @State private var frame: Int64?
    @State private var scopes: [Scope] = []
    @State private var follower: Task<Void, Never>?

    var body: some View {
        PanelList {
            if debug == nil {
                Section("Breakpoints") {
                    TextField("File in the project, e.g. src/main.py", text: $file)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    TextField("Lines, e.g. 12, 30", text: $lines)
                        .keyboardType(.numbersAndPunctuation)
                }
                if let configs {
                    Section("Debug a configuration") {
                        ForEach(configs.names, id: \.self) { name in
                            Button(name) { Task { await start(name) } }
                                .disabled(!project.rights().contains("debug"))
                        }
                    }
                }
                if !project.rights().contains("debug") {
                    Text("The host did not grant this device `debug`.").font(.footnote)
                }
            }
            if let debug, let state {
                Section(title(state)) {
                    controls(debug, state)
                }
                if case .stopped(_, _, _, let frames) = state {
                    Section("Stack") {
                        ForEach(Array(frames.enumerated()), id: \.offset) { _, f in
                            Button {
                                Task { await show(frame: f.id) }
                            } label: {
                                VStack(alignment: .leading) {
                                    Text(f.name).font(Theme.mono(.body))
                                    Text("\(f.path ?? f.hostPath ?? "?"):\(f.line)").font(.caption)
                                }
                            }
                        }
                    }
                    ForEach(scopes, id: \.name) { scope in
                        Section(scope.name) {
                            ForEach(scope.variables, id: \.name) { v in
                                VariableRow(debug: debug, variable: v)
                            }
                        }
                    }
                }
            }
            if !output.isEmpty {
                Section("Output") {
                    Text(output).font(Theme.mono(.caption)).textSelection(.enabled)
                }
            }
        }
        .toolPage("Debug")
        .task {
            let project = self.project
            configs = await model.run { try project.runConfigurations() }
        }
        .onDisappear { follower?.cancel() }
    }

    private func title(_ s: DebugState) -> String {
        switch s {
        case .starting: "Starting"
        case .running: "Running"
        case .stopped(let reason, let text, _, _): "Stopped: \(text ?? reason)"
        case .ended(let code, let reason): reason ?? code.map { "Ended with \($0)" } ?? "Ended"
        }
    }

    @ViewBuilder
    private func controls(_ debug: RemoteDebug, _ s: DebugState) -> some View {
        let stopped = if case .stopped = s { true } else { false }
        let ended = if case .ended = s { true } else { false }
        HStack {
            Button("Continue") { Task { await act { try debug.resume() } } }.disabled(!stopped)
            Spacer()
            Button("Over") { Task { await act { try debug.stepOver() } } }.disabled(!stopped)
            Spacer()
            Button("Into") { Task { await act { try debug.stepInto() } } }.disabled(!stopped)
            Spacer()
            Button("Out") { Task { await act { try debug.stepOut() } } }.disabled(!stopped)
        }
        .buttonStyle(.borderless)
        HStack {
            Button("Pause") { Task { await act { try debug.pause() } } }
                .disabled(stopped || ended)
            Spacer()
            if ended {
                Button("Close") { close() }
            } else {
                Button("Stop", role: .destructive) { Task { await act { try debug.stop() } } }
            }
        }
        .buttonStyle(.borderless)
    }

    private func breakpoints() -> [Breakpoint] {
        let path = file.trimmingCharacters(in: .whitespaces)
        guard !path.isEmpty else { return [] }
        return lines.split(whereSeparator: { $0 == "," || $0 == " " })
            .compactMap { UInt32($0) }
            .map { Breakpoint(path: path, line: $0) }
    }

    private func start(_ name: String) async {
        let (project, marks) = (self.project, breakpoints())
        guard let started = await model.run({ try project.startDebug(name: name, breakpoints: marks) })
        else { return }
        debug = started
        shell.debugging = Running(name: name, tool: .debug, id: started.id(), since: .now) { try started.stop() }
        state = .starting
        output = ""
        scopes = []
        follower = Task { await follow(started) }
    }

    /// Follows the session; a lost connection reconnects and goes on (behaviour 37).
    private func follow(_ debug: RemoteDebug) async {
        while !Task.isCancelled {
            do {
                let u = try await Task.detached { try debug.state(waitMs: 500) }.value
                output += u.output
                if output.utf8.count > 1 << 20 { output = String(output.suffix(1 << 19)) }
                if u.state != state {
                    state = u.state
                    scopes = []
                    if case .stopped(_, _, _, let frames) = u.state, let top = frames.first {
                        await show(frame: top.id)
                    }
                }
                if case .ended = u.state {
                    shell.debugging = nil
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

    private func show(frame id: Int64) async {
        guard let debug else { return }
        frame = id
        scopes = await model.run { try debug.variables(frame: id) } ?? []
    }

    private func act(_ work: @escaping @Sendable () throws -> Void) async {
        _ = await model.run(work)
    }

    private func close() {
        follower?.cancel()
        shell.debugging = nil
        debug = nil
        state = nil
        scopes = []
    }
}

/// A variable; a structured one opens its members.
struct VariableRow: View {
    @EnvironmentObject private var model: AppModel
    let debug: RemoteDebug
    let variable: Variable
    @State private var members: [Variable]?

    var body: some View {
        if variable.reference > 0 {
            DisclosureGroup {
                ForEach(members ?? [], id: \.name) { m in
                    VariableRow(debug: debug, variable: m)
                }
            } label: {
                label
            }
            .task {
                let (debug, reference) = (self.debug, variable.reference)
                members = await model.run { try debug.children(reference: reference) }
            }
        } else {
            label
        }
    }

    private var label: some View {
        VStack(alignment: .leading) {
            HStack {
                Text(variable.name).font(Theme.mono(.body))
                if let t = variable.typeName { Text(t).font(.caption).foregroundStyle(Theme.textMuted) }
            }
            Text(variable.value).font(Theme.mono(.caption)).lineLimit(4).textSelection(.enabled)
        }
    }
}
