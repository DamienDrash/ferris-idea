import SwiftUI

@main
struct FerrisIDEAApp: App {
    @StateObject private var model = AppModel()
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(model)
                .task {
                    model.refreshHosts()
                    #if DEBUG
                        await SelfTest.runIfAsked(model)
                    #endif
                }
                .onChange(of: phase) { _, now in
                    // Back from a suspension: resume where the app left off (SPEC-0326 v4 b. 15).
                    if now == .active { Task { await model.reconnect() } }
                }
        }
    }
}

struct ContentView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        Group {
            switch model.screen {
            case .pair: NavigationStack { PairView() }
            case .digits(let pairing): NavigationStack { DigitsView(pairing: pairing) }
            case .project(let project): ProjectView(project: project)
            }
        }
        .overlay { if model.busy { ProgressView() } }
        .alert(
            model.notice ?? "", isPresented: .constant(model.notice != nil),
            actions: { Button("OK") { model.notice = nil } })
    }
}

struct ErrorRow: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        if let error = model.error {
            Section {
                Text(error).foregroundStyle(.red)
                Button("Reconnect") { Task { await model.reconnect() } }
            }
        }
    }
}

struct PairView: View {
    @EnvironmentObject private var model: AppModel
    @State private var address = ""
    @State private var code = ""
    @State private var scanning = false

    var body: some View {
        Form {
            ErrorRow()
            Section("Pair with a computer") {
                Button("Scan QR code") { scanning = true }
                TextField("host:port, or an ferris-idea-pair:// link", text: $address)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                TextField("Pairing code", text: $code)
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled()
                Button("Pair") { Task { await model.begin(address: address, secret: code) } }
                    .disabled(address.isEmpty)
            }
            if !model.hosts.isEmpty {
                Section("Paired") {
                    ForEach(model.hosts, id: \.address) { host in
                        Button {
                            Task { await model.open(address: host.address) }
                        } label: {
                            VStack(alignment: .leading) {
                                Text(host.folder ?? host.address)
                                if host.folder != nil { Text(host.address).font(.caption) }
                                Text(host.fingerprint).font(.caption.monospaced())
                            }
                        }
                        .swipeActions {
                            Button("Forget", role: .destructive) {
                                Task { await model.forget(host.address) }
                            }
                        }
                    }
                }
            }
        }
        .disabled(model.busy)
        .navigationTitle("Ferris IDEA")
        .sheet(isPresented: $scanning) {
            ScannerSheet { text in
                Task {
                    if await model.scanned(text) { scanning = false }
                }
            }
        }
    }
}

struct DigitsView: View {
    @EnvironmentObject private var model: AppModel
    let pairing: PairingInProgress

    var body: some View {
        Form {
            ErrorRow()
            Section("Compare with the computer") {
                Text(pairing.digits())
                    .font(.largeTitle.monospacedDigit())
                    .accessibilityIdentifier("digits")
                Text("Host key \(pairing.hostFingerprint())").font(.caption.monospaced())
            }
            Section {
                Button("They match") { Task { await model.confirm(pairing) } }
                Button("They differ", role: .destructive) { model.decline(pairing) }
            }
        }
        .disabled(model.busy)
        .navigationTitle("Check the digits")
    }
}

/// A project: files, search, runs and Git (SPEC-0326 v4 behaviour 24).
struct ProjectView: View {
    @EnvironmentObject private var model: AppModel
    let project: RemoteProject

    var body: some View {
        TabView {
            NavigationStack { FolderView(project: project, path: ".") }
                .tabItem { Label("Files", systemImage: "folder") }
            NavigationStack { SearchView(project: project) }
                .tabItem { Label("Search", systemImage: "magnifyingglass") }
            NavigationStack { RunView(project: project) }
                .tabItem { Label("Run", systemImage: "play") }
            NavigationStack { GitView(project: project) }
                .tabItem { Label("Git", systemImage: "arrow.triangle.branch") }
            NavigationStack { TerminalView(project: project) }
                .tabItem { Label("Terminal", systemImage: "terminal") }
            NavigationStack { DebugView(project: project) }
                .tabItem { Label("Debug", systemImage: "ladybug") }
        }
    }
}

struct FolderView: View {
    @EnvironmentObject private var model: AppModel
    let project: RemoteProject
    let path: String
    @State private var entries: [RemoteEntry] = []

    var body: some View {
        List {
            ErrorRow()
            ForEach(entries, id: \.path) { entry in
                switch entry.kind {
                case .directory:
                    NavigationLink(entry.name + "/") {
                        FolderView(project: project, path: entry.path)
                    }
                case .file:
                    NavigationLink(entry.name) { EditorView(project: project, path: entry.path) }
                case .link:
                    Text(entry.name + " (link)").foregroundStyle(.secondary)
                }
            }
        }
        .navigationTitle(path == "." ? project.name() : path)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if path == "." {
                Button("Close") { model.close(project) }
            }
        }
        .refreshable { await load() }
        .task { await load() }
    }

    private func load() async {
        let project = self.project
        let path = self.path
        if let list = await model.run({ try project.list(path: path) }) {
            entries = list
        }
    }
}
