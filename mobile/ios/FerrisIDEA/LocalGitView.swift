import SwiftUI

/// Git of a project on the phone: the branch, the changes, commit, fetch, pull and push (behaviour 97).
struct LocalGitView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    let project: LocalProject
    @StateObject private var work = GitWork()
    @State private var status: LocalGitStatus?
    @State private var repository = true
    @State private var signedIn = false
    @State private var chosen: Set<String> = []
    @State private var message = ""
    /// What is done again after signing in.
    @State private var again: (() -> Void)?
    @FocusState private var typing: Bool
    @AppStorage("git-name") private var name = ""
    @AppStorage("git-email") private var email = ""

    var body: some View {
        PanelList {
            if let status {
                Section {
                    if status.files.isEmpty { Text("No changes").foregroundStyle(Theme.textMuted) }
                    ForEach(status.files, id: \.path) { file in row(file) }
                } header: {
                    Text(Self.head(status)).textCase(nil).accessibilityIdentifier("git-branch")
                }
                if !status.files.isEmpty { commitSection }
                if status.remote != nil { remoteSection }
            } else if !repository {
                Text("This project has no Git repository. Clone one on the start page.")
                    .foregroundStyle(Theme.textMuted)
            }
            GitWorkRows(work: work)
        }
        .toolPage("Commit")
        .refreshable { await load() }
        .whenShown(.commit) { await load() }
        .modifier(GitSignIn(work: work, address: status?.remote ?? "") { again?() })
    }

    private var remoteSection: some View {
        Section {
            HStack {
                Button("Fetch") { transfer { try $0.fetch(transfer: $1) } }
                Spacer()
                Button("Pull") { transfer { try $0.pull(transfer: $1) } }
                Spacer()
                Button("Push") { transfer { try $0.push(transfer: $1) } }
            }
            .buttonStyle(.borderless)
            .disabled(work.transfer != nil)
            if signedIn {
                Button("Forget the token of this host", role: .destructive) { forget() }
                    .disabled(work.transfer != nil)
            }
        }
    }

    private var commitSection: some View {
        Section {
            TextField("Commit message", text: $message, axis: .vertical)
                .focused($typing)
                .accessibilityIdentifier("git-message")
            TextField("Your name", text: $name)
                .focused($typing)
                .textContentType(.name)
                .autocorrectionDisabled()
                .accessibilityIdentifier("git-name")
            TextField("Your e-mail address", text: $email)
                .focused($typing)
                .textContentType(.emailAddress)
                .keyboardType(.emailAddress)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityIdentifier("git-email")
            Button("Commit") { commit() }
                .accessibilityIdentifier("git-commit")
                .disabled(
                    chosen.isEmpty || message.isEmpty || name.isEmpty || email.isEmpty
                        || work.transfer != nil)
        }
    }

    static func head(_ s: LocalGitStatus) -> String {
        var text = s.branch ?? "No branch (detached)"
        if let ahead = s.ahead, ahead > 0 { text += ", \(ahead) to push" }
        if let behind = s.behind, behind > 0 { text += ", \(behind) to pull" }
        return text
    }

    private func row(_ file: GitFile) -> some View {
        let on = chosen.contains(file.path)
        return Button {
            if on { chosen.remove(file.path) } else { chosen.insert(file.path) }
        } label: {
            HStack {
                Image(systemName: on ? "checkmark.square" : "square")
                    // The row says whether it is selected.
                    .accessibilityHidden(true)
                Text(file.path).font(Theme.mono(.body))
                Spacer()
                Text(file.unstaged ?? "").font(.caption).foregroundStyle(Theme.textMuted)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("git-file-" + file.path)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func load() async {
        let (core, project) = (model.core, project)
        do {
            let now = try await Task.detached {
                guard project.hasRepository() else { return (nil as LocalGitStatus?, false) }
                let now = try core.localGit(project: project, check: SystemTrust()).status()
                return (now, try now.remote.map { try core.hasGitCredential(address: $0) } ?? false)
            }.value
            (status, signedIn) = now
            repository = status != nil
            chosen.formIntersection(status?.files.map(\.path) ?? [])
        } catch { work.fail(error) }
    }

    private func commit() {
        let (core, project, paths) = (model.core, project, chosen.sorted())
        let (message, name, email) = (message, name, email)
        // The keyboard would cover the result.
        typing = false
        Task {
            let done = await work.run { _ in
                let id = try core.localGit(project: project, check: SystemTrust())
                    .commit(message: message, paths: paths, name: name, email: email)
                return "Committed \(id)."
            }
            if done { self.message = "" }
            await load()
        }
    }

    private func forget() {
        guard let address = status?.remote else { return }
        do { try model.core.forgetGitCredential(address: address) } catch { work.fail(error) }
        Task { await load() }
    }

    private func transfer(
        _ operation: @escaping @Sendable (LocalGit, GitTransfer) throws -> GitOutcome
    ) {
        again = { transfer(operation) }
        let (core, project) = (model.core, project)
        Task {
            _ = await work.run { handle in
                try operation(core.localGit(project: project, check: SystemTrust()), handle).output
            }
            // A pull may have written them, also one that was cut off; a file with unsaved changes
            // is a conflict when it is saved (behaviour 43).
            shell.changedOnDisk(shell.files.map(\.path).filter { !shell.modified.contains($0) })
            await load()
        }
    }
}
