import SwiftUI
import UIKit

/// The app's state. Calls into the core block, so they run off the main thread.
@MainActor
final class AppModel: ObservableObject {
    enum Screen {
        case pair
        case digits(PairingInProgress)
        case project(RemoteProject)
    }

    @Published var screen: Screen = .pair
    @Published var busy = false
    @Published var error: String?
    @Published var notice: String?
    @Published var hosts: [PairedHostInfo] = []

    let core = MobileCore(vault: KeychainVault(), deviceName: UIDevice.current.name)

    func refreshHosts() {
        hosts = (try? core.hosts()) ?? []
    }

    /// Runs `work` off the main thread; a failure is shown and `nil` returned.
    func run<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async -> T? {
        busy = true
        error = nil
        defer { busy = false }
        do {
            return try await Task.detached(priority: .userInitiated, operation: work).value
        } catch {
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
