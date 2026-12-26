import SwiftUI

/// Signing in to a Git host: a user name and a token, kept in the Keychain by the core (SPEC-0326
/// v15 behaviour 90). The token leaves this view only into the core.
struct GitSignInSheet: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let address: String
    /// The core's words, which name the host.
    let why: String
    var done: () -> Void
    @State private var user = ""
    @State private var token = ""
    @State private var problem: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text(why)
                    // No content type: the system must not offer to keep the token elsewhere.
                    TextField("User name", text: $user)
                        .accessibilityIdentifier("git-user")
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    SecureField("Token", text: $token)
                        .accessibilityIdentifier("git-token")
                } footer: {
                    Text("Kept in this iPhone's Keychain and sent only to this host.")
                }
                if let problem { Text(problem).foregroundStyle(Theme.error) }
            }
            .navigationTitle("Sign in")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Sign in") { save() }.disabled(user.isEmpty || token.isEmpty)
                }
            }
        }
    }

    private func save() {
        let typed = token
        token = ""
        do {
            try model.core.saveGitCredential(address: address, user: user, token: typed)
            done()
            dismiss()
        } catch { problem = describe(error) }
    }
}

/// One Git operation with its progress and Cancel (behaviours 91 and 97).
@MainActor
final class GitWork: ObservableObject {
    @Published private(set) var transfer: GitTransfer?
    @Published private(set) var progress: GitProgress?
    @Published var result: String?
    @Published var failed = false
    @Published var signIn: String?

    func fail(_ error: Error) {
        failed = true
        result = describe(error)
    }

    /// Runs `work`; true when it was done. A host that asks who is there sets `signIn`.
    func run(_ work: @escaping @Sendable (GitTransfer) throws -> String) async -> Bool {
        guard transfer == nil else { return false }
        let transfer = GitTransfer()
        self.transfer = transfer
        result = nil
        failed = false
        let ticks = Task { [weak self] in
            while !Task.isCancelled {
                self?.progress = transfer.progress()
                try? await Task.sleep(for: .milliseconds(300))
            }
        }
        defer {
            ticks.cancel()
            self.transfer = nil
            progress = nil
        }
        do {
            result = try await Task.detached { try work(transfer) }.value
            return true
        } catch MobileError.GitSignIn(let why) {
            signIn = why
        } catch { fail(error) }
        return false
    }
}

/// What runs now, and how the last operation ended.
struct GitWorkRows: View {
    @ObservedObject var work: GitWork

    var body: some View {
        if let progress = work.progress {
            HStack {
                ProgressView()
                Text(Self.words(progress)).font(.caption)
                Spacer()
                Button("Cancel") { work.transfer?.cancel() }.buttonStyle(.borderless)
            }
        }
        if let result = work.result {
            Text(result).foregroundStyle(work.failed ? Theme.error : Theme.text)
                .accessibilityIdentifier("git-result")
        }
    }

    static func words(_ p: GitProgress) -> String {
        let size = { (n: UInt64) in Int64(clamping: n).formatted(.byteCount(style: .file)) }
        return switch p.phase {
        case .connecting: "Connecting"
        case .receiving: "Receiving, \(size(p.received))"
        case .checking: "Checking what arrived"
        case .writing: "Writing files"
        case .sending: "Sending, \(size(p.sent))"
        }
    }
}

/// Clone on the start screen (behaviour 92).
struct CloneSheet: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @StateObject private var work = GitWork()
    @State private var address = ""
    @State private var name = ""

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("https://example.com/project.git", text: $address)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .accessibilityIdentifier("clone-address")
                    TextField("Project name", text: $name)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .accessibilityIdentifier("clone-name")
                }
                GitWorkRows(work: work)
            }
            .navigationTitle("Clone")
            .interactiveDismissDisabled(work.transfer != nil)
            .onChange(of: address) { old, now in
                if name.isEmpty || name == Self.suggested(old) { name = Self.suggested(now) }
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { dismiss() }.disabled(work.transfer != nil)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Clone") { clone() }
                        .disabled(address.isEmpty || name.isEmpty || work.transfer != nil)
                }
            }
            .modifier(GitSignIn(work: work, address: address, again: clone))
        }
    }

    static func suggested(_ address: String) -> String {
        let last = address.split(separator: "/").last.map(String.init) ?? ""
        return last.hasSuffix(".git") ? String(last.dropLast(4)) : last
    }

    private func clone() {
        let (core, projects, name, address) = (model.core, AppModel.projectsFolder, name, address)
        Task {
            let cloned = await work.run { transfer in
                try core.cloneLocalProject(
                    projects: projects, name: name, address: address, check: SystemTrust(),
                    transfer: transfer)
                return "Cloned."
            }
            guard cloned else { return }
            await model.refreshLocal()
            dismiss()
            await model.openLocal(name)
        }
    }
}

/// Asks for the token when a host wants to know who is there, and does the operation again.
struct GitSignIn: ViewModifier {
    @ObservedObject var work: GitWork
    let address: String
    let again: () -> Void
    @State private var saved = false

    private struct Words: Identifiable {
        let id: String
    }

    func body(content: Content) -> some View {
        content.sheet(
            item: Binding(get: { work.signIn.map(Words.init) }, set: { _ in work.signIn = nil }),
            onDismiss: {
                // Only now: a host that refuses at once asks with a new sheet.
                if saved { again() }
                saved = false
            }
        ) {
            GitSignInSheet(address: address, why: $0.id) { saved = true }
        }
    }
}
