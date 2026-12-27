import Security
import XCTest

@testable import FerrisIDEA

/// Git of a project on the phone: what the views say, the system's certificate check and the
/// Keychain (SPEC-0326 v15 behaviours 89, 90 and 97).
///
/// The tests against a server need `scripts/mobile-git-server.py` and its certificate authority on
/// this throwaway simulator; `TEST_RUNNER_FERRIS_IDEA_GIT_SERVER` names its `server.json`. Without
/// it they are skipped, never passed.
final class LocalGitTests: XCTestCase {
    private func server() throws -> [String: Any] {
        guard let path = ProcessInfo.processInfo.environment["FERRIS_IDEA_GIT_SERVER"] else {
            throw XCTSkip("no test Git server")
        }
        let data = try Data(contentsOf: URL(fileURLWithPath: path))
        return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }

    /// Why the system refuses `chain` for `host`, `nil` when it trusts it.
    private func refusal(_ host: String, _ chain: [Data]) -> String? {
        do {
            try SystemTrust().check(host: host, chain: chain)
            return nil
        } catch CertificateError.Refused(let reason) { return reason } catch { return "\(error)" }
    }

    func testAChainThatCannotBeReadIsRefused() {
        XCTAssertNotNil(refusal("localhost", []))
        XCTAssertNotNil(refusal("localhost", [Data("no certificate".utf8)]))
    }

    /// AK-93: the simulator trusts the test's authority, so one chain passes; an unknown
    /// authority, an old certificate, another host and a chain with rubbish in it do not.
    func testOnlyWhatTheSystemTrustsPasses() throws {
        let chains = try XCTUnwrap(server()["chains"] as? [String: String])
        let chain = { (name: String) in [try XCTUnwrap(Data(base64Encoded: chains[name] ?? ""))] }
        XCTAssertNil(refusal("localhost", try chain("trusted")))
        XCTAssertNotNil(refusal("example.com", try chain("trusted")))
        XCTAssertNotNil(refusal("localhost", try chain("untrusted")))
        XCTAssertNotNil(refusal("localhost", try chain("expired")))
        XCTAssertNotNil(refusal("localhost", try chain("trusted") + [Data("rubbish".utf8)]))
    }

    /// What the Keychain holds for Git hosts: the accounts and their accessibility.
    private func stored() -> [String: String] {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "dev.ferrisidea.mobile",
            kSecAttrSynchronizable as String: kSecAttrSynchronizableAny,
            kSecMatchLimit as String: kSecMatchLimitAll,
            kSecReturnAttributes as String: true,
        ]
        var out: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &out) == errSecSuccess else { return [:] }
        var found: [String: String] = [:]
        for item in out as? [[String: Any]] ?? [] {
            let account = item[kSecAttrAccount as String] as? String ?? ""
            XCTAssertNotEqual(item[kSecAttrSynchronizable as String] as? Bool, true, account)
            if account.hasPrefix("git-") {
                found[account] = item[kSecAttrAccessible as String] as? String
            }
        }
        return found
    }

    /// AK-94: a sign-in is one item of the real Keychain, only for this unlocked device; it is in
    /// no file of the app, and forgetting removes it.
    func testATokenIsOnlyInTheKeychain() throws {
        let core = MobileCore(vault: KeychainVault(), deviceName: "test")
        let address = "https://keychain-\(UUID().uuidString.lowercased()).invalid/a.git"
        let token = "token-\(UUID().uuidString)"
        let before = Set(stored().keys)
        XCTAssertFalse(try core.hasGitCredential(address: address))
        try core.saveGitCredential(address: address, user: "ada", token: token)
        XCTAssertTrue(try core.hasGitCredential(address: address))
        XCTAssertFalse(try core.hasGitCredential(address: "https://keychain.invalid:444/a.git"))
        let new = stored().filter { !before.contains($0.key) }
        XCTAssertEqual(Array(new.values), [kSecAttrAccessibleWhenUnlockedThisDeviceOnly as String])
        // A second one for the same host replaces it.
        try core.saveGitCredential(address: address, user: "ada", token: token)
        XCTAssertEqual(stored().count, before.count + 1)

        UserDefaults.standard.synchronize()
        let home = URL(fileURLWithPath: NSHomeDirectory())
        let files = FileManager.default.enumerator(at: home, includingPropertiesForKeys: nil)
        var read = 0
        for case let file as URL in try XCTUnwrap(files) {
            guard let data = try? Data(contentsOf: file) else { continue }
            read += 1
            XCTAssertNil(data.range(of: Data(token.utf8)), file.lastPathComponent)
        }
        XCTAssertGreaterThan(read, 0)

        try core.forgetGitCredential(address: address)
        XCTAssertFalse(try core.hasGitCredential(address: address))
        XCTAssertEqual(Set(stored().keys), before)
    }

    @MainActor
    func testAnOperationSaysHowItEnded() async {
        let work = GitWork()
        let done = await work.run { _ in "Nothing new." }
        XCTAssertTrue(done)
        XCTAssertEqual(work.result, "Nothing new.")
        XCTAssertFalse(work.failed)

        let refused = await work.run { _ in throw MobileError.Git(message: "not today") }
        XCTAssertFalse(refused)
        XCTAssertEqual(work.result, "not today")
        XCTAssertTrue(work.failed)

        let asked = await work.run { _ in throw MobileError.GitSignIn(message: "who are you") }
        XCTAssertFalse(asked)
        XCTAssertEqual(work.signIn, "who are you")
        XCTAssertNil(work.result)
        XCTAssertNil(work.transfer)
    }

    func testTheProposedName() {
        XCTAssertEqual(CloneSheet.suggested("https://example.com/a/demo.git"), "demo")
        XCTAssertEqual(CloneSheet.suggested("https://example.com/a/demo/"), "demo")
        XCTAssertEqual(CloneSheet.suggested(""), "")
    }

    @MainActor
    func testTheHead() {
        var status = LocalGitStatus(
            branch: "main", commit: nil, files: [], remote: nil, ahead: 2, behind: 1)
        XCTAssertEqual(LocalGitView.head(status), "main, 2 to push, 1 to pull")
        (status.branch, status.ahead, status.behind) = (nil, 0, nil)
        XCTAssertEqual(LocalGitView.head(status), "No branch (detached)")
    }
}
