import Foundation
import Security

/// Whether iOS trusts the certificate of a Git host (SPEC-0326 v15 behaviour 89): the system's own
/// check for TLS servers with its roots, its revocation data and the profiles of the device. Nothing
/// here lets a certificate through that the system refuses.
final class SystemTrust: CertificateCheck {
    func check(host: String, chain: [Data]) throws {
        let certificates = chain.compactMap { SecCertificateCreateWithData(nil, $0 as CFData) }
        guard !certificates.isEmpty, certificates.count == chain.count else {
            throw CertificateError.Refused(reason: "it cannot be read")
        }
        let policy = SecPolicyCreateSSL(true, host as CFString)
        var trust: SecTrust?
        let status = SecTrustCreateWithCertificates(certificates as CFArray, policy, &trust)
        guard status == errSecSuccess, let trust else {
            throw CertificateError.Refused(reason: "it cannot be checked (status \(status))")
        }
        var error: CFError?
        guard SecTrustEvaluateWithError(trust, &error) else {
            let reason = error.map { CFErrorCopyDescription($0) as String }
            throw CertificateError.Refused(reason: reason ?? "the system does not trust it")
        }
    }
}
