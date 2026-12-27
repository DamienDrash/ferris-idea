import SwiftUI
import UIKit

/// The app's state. Calls into the core block, so they run off the main thread.
@MainActor
final class AppModel: ObservableObject {
    enum Screen {
        case pair
        case digits(PairingInProgress)
        case project(RemoteProject)
        /// A project on the phone itself, with its name (SPEC-0326 v8 behaviour 54).
        case local(LocalProject, String)
    }

    @Published var screen: Screen = .pair
    @Published var busy = false
    @Published var error: String?
    @Published var notice: String?
    @Published var hosts: [PairedHostInfo] = []
    @Published var phoneProjects: [String] = []
    /// The host answered the last call; the status line shows a lock or the lost connection.
    @Published var connected = true
    /// How long the host's last call took, in milliseconds (SPEC-0382 behaviour 5).
    @Published var latency: Int?
    /// Counts the times the host was reached again; what an order's end was is asked then.
    @Published private(set) var reconnects = 0

    /// The host refused this device at the last attempt; connecting again by itself is no use.
    private(set) var refused = false

    /// A new connection can help only when a project's connection is gone (SPEC-0326 behaviour 83).
    var offersReconnect: Bool {
        if case .project = screen { !connected } else { false }
    }

    func shows(_ project: RemoteProject) -> Bool {
        if case .project(let now) = screen { now === project } else { false }
    }

    let core = MobileCore(vault: KeychainVault(), deviceName: UIDevice.current.name)

    func refreshHosts() {
        hosts = (try? core.hosts()) ?? []
    }

    /// Calls in flight that show the spinner; `busy` is true while one has run for a moment.
    private var running = 0

    /// Runs `work` off the main thread; a failure is shown and `nil` returned. The spinner shows
    /// only when a call takes longer than 0.4 s, and never for a `quiet` one (the editor handing
    /// over what was typed), so typing does not flash it over the text (hand test 225).
    func run<T: Sendable>(quiet: Bool = false, _ work: @escaping @Sendable () throws -> T) async -> T? {
        error = nil
        if !quiet {
            running += 1
            let spinner = Task { [weak self] in
                try? await Task.sleep(for: .milliseconds(400))
                if !Task.isCancelled, let self, self.running > 0 { self.busy = true }
            }
            defer {
                spinner.cancel()
                running -= 1
                if running == 0 { busy = false }
            }
            return await perform(work)
        }
        return await perform(work)
    }

    private func perform<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async -> T? {
        let start = ContinuousClock.now
        do {
            let value = try await Task.detached(priority: .userInitiated, operation: work).value
            if case .project = screen {
                latency = Int((ContinuousClock.now - start) / .milliseconds(1))
                connected = true
                refused = false
            }
            return value
        } catch {
            switch error {
            case MobileError.Disconnected: connected = false
            case MobileError.Refused, MobileError.ChangedKey, MobileError.NotPaired:
                connected = false
                refused = true
            // The host's own words: it was reached.
            case MobileError.Remote, MobileError.NotGranted: connected = true
            default: break
            }
            self.error = describe(error)
            return nil
        }
    }

    func begin(address: String, secret: String) async {
        let core = self.core
        let isLink = secret.hasPrefix("ferris-idea-pair://") || address.hasPrefix("ferris-idea-pair://")
        let link = secret.hasPrefix("ferris-idea-pair://") ? secret : address
        guard
            let pairing = await run({
                isLink
                    ? try core.beginPairingLink(link: link)
                    : try core.beginPairing(address: address, code: secret)
            })
        else { return }
        screen = .digits(pairing)
    }

    /// A scanned QR code: only a pairing link starts pairing (SPEC-0326 v4 behaviour 25).
    func scanned(_ text: String) async -> Bool {
        guard let link = pairingLinkFromScan(text: text) else { return false }
        await begin(address: link, secret: "")
        return true
    }

    func confirm(_ pairing: PairingInProgress) async {
        guard await run({ try pairing.confirm() }) != nil else {
            screen = .pair
            return
        }
        refreshHosts()
        await open(address: pairing.address())
        // The host was lost before the project opened: the digits are confirmed, and the start page says why.
        if case .digits = screen { screen = .pair }
    }

    func decline(_ pairing: PairingInProgress) {
        pairing.decline()
        screen = .pair
    }

    /// Opens the folder the host serves; nothing to type (v4 behaviour 14).
    func open(address: String) async {
        let core = self.core
        guard let project = await run({ try core.openProject(address: address, folder: "") })
        else { return }
        refreshHosts()
        connected = true
        screen = .project(project)
    }

    func forget(_ address: String) async {
        let core = self.core
        _ = await run { try core.forgetHost(address: address) }
        refreshHosts()
    }

    /// Back in the foreground, or after a lost connection (v4 behaviour 15).
    func reconnect() async {
        guard case .project(let project) = screen else { return }
        guard let done = await run({ try project.reconnect() }) else { return }
        connected = true
        reconnects += 1
        switch done {
        case .alive, .resumed: break
        case .reopened(_, let kept):
            notice =
                kept.isEmpty
                ? "The host had ended the session; it was opened again."
                : "Changed on the host while you were away: \(kept.joined(separator: ", "))"
        }
    }

    func close(_ project: RemoteProject) {
        Task.detached { project.disconnect() }
        screen = .pair
        refreshHosts()
    }
}

/// The core's own message: every core error is a case carrying exactly one text.
func describe(_ error: Error) -> String {
    guard error is MobileError || error is VaultError,
        let payload = Mirror(reflecting: error).children.first?.value
    else { return error.localizedDescription }
    if let text = payload as? String { return text }
    return Mirror(reflecting: payload).children.first?.value as? String
        ?? error.localizedDescription
}
