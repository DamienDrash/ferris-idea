import SwiftUI

@main
struct FerrisIDEAApp: App {
    @StateObject private var model = AppModel()
    @Environment(\.scenePhase) private var phase

    init() { Theme.applyToBars() }

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(model)
                .task {
                    model.refreshHosts()
                    await model.refreshLocal()
                    #if DEBUG
                        AgentsDemo.openIfAsked(model)
                        ShellDemo.openIfAsked(model)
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
            case .local(let project, let name): LocalProjectView(project: project, name: name)
            }
        }
        .tint(Theme.accent)
        .foregroundStyle(Theme.text)
        .background(Theme.window.ignoresSafeArea())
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
                Text(error).foregroundStyle(Theme.error)
                if model.offersReconnect {
                    Button("Reconnect") { Task { await model.reconnect() } }
                }
            }
        }
    }
}

extension View {
    /// The title of a page before a project is open, in the theme's text colour: the system's large title
    /// kept the colour of the other appearance (hand test of 2026-12-22).
    fileprivate func startTitle(_ title: String) -> some View {
        navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    Text(title).font(.headline).foregroundStyle(Theme.text).accessibilityAddTraits(.isHeader)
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
        PanelList {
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
            LocalProjectsSection()
            if !model.hosts.isEmpty {
                Section("Paired") {
                    ForEach(model.hosts, id: \.address) { host in
                        Button {
                            Task { await model.open(address: host.address) }
                        } label: {
                            VStack(alignment: .leading) {
                                Text(host.folder ?? host.address)
                                if host.folder != nil { Text(host.address).font(.caption) }
                                Text(host.fingerprint).font(Theme.mono(.caption))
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
        .startTitle("Ferris IDEA")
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

    /// The digits as VoiceOver is to say them: one after the other, not as one number (hand test 226).
    static func oneByOne(_ digits: String) -> String { digits.map(String.init).joined(separator: ", ") }

    var body: some View {
        PanelList {
            ErrorRow()
            Section("Compare with the computer") {
                Text(pairing.digits())
                    .font(.largeTitle.monospacedDigit())
                    .accessibilityLabel(DigitsView.oneByOne(pairing.digits()))
                    .accessibilityIdentifier("digits")
                Text("Host key \(pairing.hostFingerprint())").font(Theme.mono(.caption))
            }
            Section {
                Button("They match") { Task { await model.confirm(pairing) } }
                Button("They differ", role: .destructive) { model.decline(pairing) }
            }
        }
        .disabled(model.busy)
        .startTitle("Check the digits")
    }
}

/// A project of a host: files, search, runs, Git, Terminal and Debug (SPEC-0326 v4 behaviour 24)
/// in the desktop's shell (SPEC-0382 behaviour 5).
struct ProjectView: View {
    let project: RemoteProject

    var body: some View {
        ShellView(shell: Shell(project: project, name: project.name())) { file in
            EditorView(project: project, file: file)
        } window: { tool in
            switch tool {
            case .project: FolderView(project: project, path: ".")
            case .search: SearchView(project: project)
            case .run: RunView(project: project)
            case .commit: GitView(project: project)
            case .terminal: TerminalView(project: project)
            case .agents: AgentsHost()
            case .debug: DebugView(project: project)
            }
        }
        .id(ObjectIdentifier(project))
    }
}

struct FolderView: View {
    @EnvironmentObject private var model: AppModel
    let project: RemoteProject
    let path: String
    @State private var entries: [RemoteEntry] = []
    @State private var showingNotices = false

    var body: some View {
        PanelList {
            ForEach(entries, id: \.path) { entry in
                switch entry.kind {
                case .directory:
                    NavigationLink {
                        FolderView(project: project, path: entry.path)
                    } label: {
                        EntryLabel(name: entry.name, folder: true)
                    }
                case .file:
                    OpenRow(path: entry.path) { EntryLabel(name: entry.name) }
                case .link:
                    Text(entry.name + " (link)").foregroundStyle(Theme.textMuted)
                }
            }
        }
        .toolPage(path == "." ? "Project" : path) {
            if path == "." {
                Button { showingNotices = true } label: { Icon("tw.notifications", size: 20).button() }
                    .accessibilityLabel("Notices")
            }
        }
        .sheet(isPresented: $showingNotices) { NoticesView(project: project) }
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
