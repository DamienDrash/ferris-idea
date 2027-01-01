//! What the engine is told, besides the sandbox (`SPEC-0395` behaviour 12): a content security policy, a rule
//! list and which addresses a view may go to.

/// The scheme of every address a page is shown under.
pub const SCHEME: &str = "ferris-preview";
/// The project's files.
pub const PROJECT: &str = "ferris-preview://project/";

/// An allowed host by its number: `ferris-preview://host-<number>/<path>`, answered by the IDE (`SPEC-0396` behaviour 2).
pub const HOST: &str = "ferris-preview://host-";

/// Sent with every answer. `webrtc` is known to some engines only; the sandbox stops it in all.
pub const POLICY: &str = "default-src 'none'; script-src 'self' 'unsafe-inline' 'unsafe-eval' blob:; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'self'; worker-src 'self' blob:; frame-src 'self' data: blob:; manifest-src 'self'; form-action 'none'; base-uri 'self'; webrtc 'block'";

/// The compiled rule list of WebKit: every address is blocked but our own and those without a host. Its filters know
/// no `|`; a filter it cannot read means no list and so no page.
pub fn rule_list() -> String {
    let mut rules = vec![r#"{"trigger":{"url-filter":".*"},"action":{"type":"block"}}"#.to_owned()];
    for own in [
        "^ferris-preview://project/",
        "^ferris-preview://host-[0-9]+/",
        "^data:",
        "^blob:",
        "^about:",
    ] {
        rules.push(format!(
            r#"{{"trigger":{{"url-filter":"{own}"}},"action":{{"type":"ignore-previous-rules"}}}}"#
        ));
    }
    format!("[{}]", rules.join(","))
}

/// Whether `address` is one the IDE answers.
pub fn is_ours(address: &str) -> bool {
    let number = address.strip_prefix(HOST).and_then(|r| r.split_once('/'));
    address.starts_with(PROJECT)
        || number.is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a view may go to `address` by itself. A frame may show `data:`, `blob:` and `about:`.
pub fn may_open(address: &str) -> bool {
    is_ours(address)
        || ["data:", "blob:", "about:"]
            .iter()
            .any(|own| address.starts_with(own))
}

/// A name only the system's service for lookups knows; it stands for this computer (RFC 6761).
pub const LOOKED_UP: &str = "ferris-preview.localhost";

/// The page of the start test (`SPEC-0395` behaviour 4). It is shown without the policy and the rule list: only the
/// sandbox stands between it and the listener. When all attempts are made and a second has passed its title is `ran`.
pub fn start_test(tcp: u16, udp: u16) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><title>begun</title><body><script>\
const t=f=>{{try{{f()}}catch(e){{}}}};\
t(()=>fetch('http://127.0.0.1:{tcp}/fetch',{{mode:'no-cors'}}).catch(()=>{{}}));\
t(()=>fetch('http://{LOOKED_UP}:{tcp}/name',{{mode:'no-cors'}}).catch(()=>{{}}));\
t(()=>{{new Image().src='http://127.0.0.1:{tcp}/image'}});\
t(()=>{{new WebSocket('ws://127.0.0.1:{tcp}/socket')}});\
t(()=>{{const p=new RTCPeerConnection({{iceServers:[{{urls:'stun:127.0.0.1:{udp}'}},{{urls:'turn:127.0.0.1:{tcp}?transport=tcp',username:'u',credential:'c'}}]}});p.createDataChannel('x');p.createOffer().then(o=>p.setLocalDescription(o))}});\
t(()=>{{const a=document.createElement('a');a.href='http://127.0.0.1:{tcp}/download';a.download='x';document.body.append(a);a.click()}});\
setTimeout(()=>{{document.title='ran'}},1000)</script>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_addresses_and_those_without_a_host_are_opened() {
        for yes in [
            "ferris-preview://project/index.html",
            "ferris-preview://host-0/a?b=c",
            "ferris-preview://host-12/",
            "about:blank",
            "about:srcdoc",
            "data:text/html,x",
            "blob:ferris-preview://project/1",
        ] {
            assert!(may_open(yes), "{yes}");
        }
        for no in [
            "http://127.0.0.1/",
            "https://example.com",
            "file:///etc/hosts",
            "ferris-preview://other/x",
            "ferris-preview://projects/x",
            "ferris-preview://host-/x",
            "ferris-preview://host-1",
            "ferris-preview://host-1@example.com/",
            "ferris-preview://host-1:80/",
            "ferris-preview://project@example.com/",
            "mailto:a@b",
            "javascript:1",
            "",
        ] {
            assert!(!may_open(no), "{no}");
        }
    }

    #[test]
    fn the_rule_list_is_json_that_blocks_first() {
        let rules: serde_json::Value = serde_json::from_str(&rule_list()).unwrap();
        assert_eq!(rules[0]["trigger"]["url-filter"], ".*");
        assert_eq!(rules[0]["action"]["type"], "block");
        assert_eq!(rules.as_array().unwrap().len(), 6);
        assert!(POLICY.starts_with("default-src 'none';"));
        assert!(!POLICY.contains("http"));
    }
}
