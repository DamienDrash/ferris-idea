//! The security sentences of an SSH connection in the window's language (`SPEC-0369` behaviours
//! 14, 33 and 34): a host key that is unknown or changed, the refusals for want of a post-quantum
//! key exchange, and why a device cannot be paired. Their messages are protected, so a language a
//! person imports never replaces them. The same holds for what a database tunnel says in words of
//! its own and for the notice of Git over SSH without that exchange. Only the words change here: the crate refuses as before, and
//! MCP and the log keep the English.

use ferris_idea_i18n::{Protected, protected};

use crate::crate_words::parts;

// not-shown-from: the sentences of the crate, compared; shown are the messages
const UNKNOWN_KEY: &str = "{}: the host key is not known yet. Connect once in a terminal (`{}`), check the fingerprint and accept it there";
const CHANGED_KEY: &str = "{}: the host key CHANGED since the last connection. Nothing was sent. Check with the host's owner before updating known_hosts";
const NO_PQ: &str = "{}: the host offers no post-quantum key exchange (OpenSSH 9.0 or later needed there, ML-KEM from 9.9). Ferris IDEA connects only with post-quantum protection (ADR-0025); nothing was sent";
const CLIENT_WITHOUT_PQ: &str = "the local ssh client offers no post-quantum key exchange; update OpenSSH ({}). Ferris IDEA does not fall back to a classical key exchange (ADR-0025)";
const HOP_NO_PQ: &str = "{}: the jump host {} offers no post-quantum key exchange (OpenSSH 9.0 or later needed there, ML-KEM from 9.9). Ferris IDEA holds every hop to post-quantum protection (ADR-0025); nothing was sent to {}";
const PROXY_COMMAND: &str = "{}: the SSH configuration runs its own ProxyCommand, which Ferris IDEA cannot hold to the post-quantum key exchange (ADR-0025); nothing was started. Use ProxyJump instead (Ferris IDEA protects every hop), or allow it in Settings > Version Control (ssh.allowOwnProxyCommand)";
const PAIR_LOCAL: &str = "Pair a device needs a local project opened through the in-process backend (Settings › Appearance & Behavior › System Settings); {} is not one";
const TUNNEL_NO_PQ: &str = "SSH host `{}` offers no post-quantum key exchange. Ferris IDEA opens SSH tunnels only with post-quantum protection (ADR-0025): update OpenSSH on the SSH host to 9.0 or later (ML-KEM from 9.9). Nothing was sent to the database.";
const TUNNEL_CLIENT_WITHOUT_PQ: &str = "The ssh client on this computer offers no post-quantum key exchange. Update OpenSSH here ({}); Ferris IDEA does not fall back to a classical key exchange (ADR-0025). Nothing was sent.";
const TUNNEL_PORT_TAKEN: &str =
    "{}: the local tunnel port was taken by another program; nothing was sent";
const CLASSIC_KEX: &str = "Git over SSH to {} used the classical key exchange {}, not a post-quantum one: Azure DevOps offers none (ADR-0025 exception, setting {}). Recorded traffic could be decrypted by a future quantum computer; use HTTPS with a token, or SSH once Azure DevOps offers a post-quantum key exchange";
/// How Git's refusal names the host when `ssh` did not report one.
const UNNAMED_PEER: &str = "the remote";
const NEEDS_HYBRID: &str = "OpenSSH 9.0 or later; ML-KEM from 9.9";
const NEEDS_ML_KEM: &str = "OpenSSH 9.9 or later (ML-KEM)";
// not-shown-to-here

/// `english` in the window's language, when it is one of the sentences above. Hosts, commands and
/// folders are passed on as they are.
pub(crate) fn said(english: &str) -> Option<String> {
    sentence(english).map(String::from)
}

fn sentence(english: &str) -> Option<Protected> {
    // A host can stand behind the words of whoever passes the refusal on ("connection `x`: SSH
    // tunnel: me@box"); those are worded as any other sentence.
    let host = crate::crate_words::said;
    let needs = |needs: &str| match needs {
        NEEDS_HYBRID => protected!("ssh-refusal-needs-hybrid"),
        NEEDS_ML_KEM => protected!("ssh-refusal-needs-ml-kem"),
        other => Protected::english(other),
    };
    if let Some(v) = parts(UNKNOWN_KEY, english) {
        return Some(protected!(
            "ssh-refusal-unknown-key",
            host = &host(v[0]),
            command = v[1]
        ));
    }
    if let Some(v) = parts(CHANGED_KEY, english) {
        return Some(protected!("ssh-refusal-changed-key", host = &host(v[0])));
    }
    if let Some(v) = parts(NO_PQ, english) {
        let named = match v[0] {
            UNNAMED_PEER => String::from(protected!("ssh-refusal-the-remote")),
            other => host(other),
        };
        return Some(protected!("ssh-refusal-no-pq", host = &named));
    }
    if let Some(v) = parts(CLIENT_WITHOUT_PQ, english) {
        return Some(protected!(
            "ssh-refusal-client-without-pq",
            needs = &needs(v[0])
        ));
    }
    if let Some(v) = parts(HOP_NO_PQ, english) {
        // The host is named twice in the sentence.
        return Some(protected!(
            "ssh-refusal-hop-without-pq",
            host = &host(v[0]),
            hop = v[1]
        ));
    }
    if let Some(v) = parts(PROXY_COMMAND, english) {
        return Some(protected!("ssh-refusal-proxy-command", host = &host(v[0])));
    }
    if let Some(v) = parts(TUNNEL_NO_PQ, english) {
        return Some(protected!("ssh-refusal-tunnel-no-pq", host = v[0]));
    }
    if let Some(v) = parts(TUNNEL_CLIENT_WITHOUT_PQ, english) {
        return Some(protected!(
            "ssh-refusal-tunnel-client-without-pq",
            needs = &needs(v[0])
        ));
    }
    if let Some(v) = parts(TUNNEL_PORT_TAKEN, english) {
        return Some(protected!(
            "ssh-refusal-tunnel-port-taken",
            host = &host(v[0])
        ));
    }
    if let Some(v) = parts(CLASSIC_KEX, english) {
        return Some(protected!(
            "ssh-refusal-git-classic-kex",
            hosts = v[0],
            kex = v[1],
            setting = v[2]
        ));
    }
    parts(PAIR_LOCAL, english).map(|v| protected!("ssh-refusal-pair-not-local", project = v[0]))
}

#[cfg(test)]
mod tests {
    use ferris_idea_remote::RemoteError;
    use ferris_idea_remote::accept::AcceptError;

    use super::*;

    /// Each refusal the crate can give has its protected message, and in English the message is
    /// the sentence: nothing is said softer, and no value is lost.
    #[test]
    fn the_english_message_is_the_sentence() {
        let host = || "me@box".to_owned();
        let refusals = [
            RemoteError::HostKeyUnknown(host()),
            RemoteError::HostKeyChanged(host()),
            RemoteError::NoPqKex(host()),
            RemoteError::ClientWithoutPq(NEEDS_HYBRID.to_owned()),
            RemoteError::ClientWithoutPq(NEEDS_ML_KEM.to_owned()),
            RemoteError::HopNoPqKex("jump".to_owned(), host()),
            RemoteError::ProxyCommandRefused(host()),
            RemoteError::NoPqKex(UNNAMED_PEER.to_owned()),
        ];
        let pair = AcceptError::NotLocal("/p".to_owned()).to_string();
        for english in refusals.iter().map(ToString::to_string).chain([pair]) {
            assert_eq!(said(&english).as_deref(), Some(english.as_str()));
        }
        // What the database tunnel and Git say in words of their own.
        let tunnel = ferris_idea_database::Tunnel::explain;
        let notice = ferris_idea_remote::classic_kex_notice(
            &["ssh.dev.azure.com".to_owned()],
            &["diffie-hellman-group14-sha256".to_owned()],
        );
        for english in [
            tunnel(&RemoteError::NoPqKex("bastion".into())),
            tunnel(&RemoteError::ClientWithoutPq(NEEDS_HYBRID.to_owned())),
            "me@box: the local tunnel port was taken by another program; nothing was sent".into(),
            notice,
        ] {
            assert_eq!(said(&english).as_deref(), Some(english.as_str()));
        }
        assert_eq!(said("box: login refused"), None);
    }
}
