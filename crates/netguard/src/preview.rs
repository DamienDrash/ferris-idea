//! Preview hosts on their own domain per workspace and port, and who may see a port
//! (`SPEC-0387` behaviours 8–11).

use std::collections::BTreeSet;
use std::fmt;
use std::net::IpAddr;

use ring::rand::{SecureRandom, SystemRandom};
use serde::Serialize;

/// Shortest and longest workspace id (behaviour 9).
pub const WORKSPACE_ID_LEN: std::ops::RangeInclusive<usize> = 8..=40;

/// Why a name was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct NameError(pub String);

fn refuse<T>(message: impl Into<String>) -> Result<T, NameError> {
    Err(NameError(message.into()))
}

/// A workspace id: 8 to 40 characters `[a-z0-9]`, random, never derived from a person's name
/// (behaviour 9).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct WorkspaceId(String);

impl WorkspaceId {
    /// Checks an id.
    pub fn new(id: &str) -> Result<Self, NameError> {
        if !WORKSPACE_ID_LEN.contains(&id.len()) {
            return refuse("a workspace id has 8 to 40 characters");
        }
        if !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        {
            return refuse("a workspace id has only `a`–`z` and `0`–`9`");
        }
        Ok(Self(id.to_string()))
    }

    /// A new random id of 26 characters (130 bits).
    pub fn random() -> Self {
        const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
        let mut bytes = [0u8; 26];
        SystemRandom::new()
            .fill(&mut bytes)
            .expect("the system's random source");
        Self(
            bytes
                .iter()
                .map(|b| ALPHABET[usize::from(b & 31)] as char)
                .collect(),
        )
    }

    /// The id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A preview: a workspace and one of its ports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Preview {
    /// The workspace.
    pub workspace: WorkspaceId,
    /// The port in the workspace.
    pub port: u16,
}

/// The preview domain: a site of its own beside the IDE's (behaviour 10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewDomain(String);

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 253
        && name.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// The last two labels of a name: without the public suffix list, the closest the check can come
/// to the registrable domain (`SPEC-0387` Q1).
fn last_two(name: &str) -> Vec<&str> {
    name.rsplit('.').take(2).collect()
}

/// Whether `a` is `b` or a name below it.
fn at_or_below(a: &str, b: &str) -> bool {
    a == b || a.strip_suffix(b).is_some_and(|rest| rest.ends_with('.'))
}

impl PreviewDomain {
    /// Checks `domain` against the IDE's host `ide_host` (the host of the server's origin, without
    /// port). Both are compared in lower case without a trailing dot.
    pub fn new(domain: &str, ide_host: &str) -> Result<Self, NameError> {
        let domain = domain.trim_end_matches('.').to_ascii_lowercase();
        let ide = ide_host.trim_end_matches('.').to_ascii_lowercase();
        if domain.parse::<IpAddr>().is_ok() {
            return refuse("the preview domain is a name, not an address");
        }
        if !valid_name(&domain) {
            return refuse("the preview domain is a lower-case DNS name");
        }
        if domain.split('.').count() < 2 {
            return refuse("the preview domain has at least two labels");
        }
        if at_or_below(&domain, "localhost") {
            return refuse("the preview domain is not localhost or below it");
        }
        if at_or_below(&domain, &ide)
            || at_or_below(&ide, &domain)
            || last_two(&domain) == last_two(&ide)
        {
            return refuse(
                "the preview domain must be a separate registrable domain from the IDE's host \
                 (not the same, above, below, or sharing its last two labels), so their cookies stay apart",
            );
        }
        Ok(Self(domain))
    }

    /// The domain.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The host of a preview: `p<port>-<workspace id>.<domain>` (behaviour 9).
    pub fn host(&self, preview: &Preview) -> String {
        format!("p{}-{}.{}", preview.port, preview.workspace, self.0)
    }

    /// The preview a `Host` value names, if any: ignoring case, a trailing dot and the port
    /// `:443`; one label below the domain, port 1–65535 without leading zeros, a valid id.
    pub fn parse(&self, host: &str) -> Option<Preview> {
        let host = host.strip_suffix(":443").unwrap_or(host);
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        let label = host.strip_suffix(&self.0)?.strip_suffix('.')?;
        let (port, id) = label.strip_prefix('p')?.split_once('-')?;
        if port.starts_with('0') || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let port: u16 = port.parse().ok().filter(|p| *p != 0)?;
        let workspace = WorkspaceId::new(id).ok()?;
        Some(Preview { workspace, port })
    }
}

/// Who may see a port (behaviour 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    /// Only the workspace's owner.
    #[default]
    Private,
    /// Every person with a role in the workspace's project room.
    Room,
    /// Anyone, without sign-in; only for verified accounts.
    Public,
}

/// Who owns a published port and who is in its room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audience {
    /// The workspace's owner.
    pub owner: String,
    /// The people with a role in the project room.
    pub room: BTreeSet<String>,
}

impl Visibility {
    /// Checks a visibility for publishing: `public` only when the organisation allows public URLs
    /// and the publishing account is verified (SPEC-0386 behaviour 18).
    pub fn publish(self, public_allowed_for_account: bool) -> Result<Self, NameError> {
        if self == Self::Public && !public_allowed_for_account {
            return refuse(
                "public_url: a public preview needs organisation.public_urls = \"verified\" and a verified account",
            );
        }
        Ok(self)
    }

    /// Whether `person` (`None`: not signed in) may see a port with this visibility.
    pub fn admits(self, audience: &Audience, person: Option<&str>) -> bool {
        match (self, person) {
            (Self::Public, _) => true,
            (_, None) => false,
            (Self::Private, Some(p)) => p == audience.owner,
            (Self::Room, Some(p)) => p == audience.owner || audience.room.contains(p),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain() -> PreviewDomain {
        PreviewDomain::new("Preview.Example.NET.", "ide.example.org").unwrap()
    }

    /// SPEC-0387 AK-4: hosts are built and parsed; anything else is no preview.
    #[test]
    fn preview_hosts_are_built_and_parsed() {
        let d = domain();
        assert_eq!(d.as_str(), "preview.example.net");
        let p = Preview {
            workspace: WorkspaceId::new("k3x9q2m7ab").unwrap(),
            port: 3000,
        };
        let host = d.host(&p);
        assert_eq!(host, "p3000-k3x9q2m7ab.preview.example.net");
        assert_eq!(d.parse(&host), Some(p.clone()));
        assert_eq!(
            d.parse("P3000-K3X9Q2M7AB.preview.example.net.:443"),
            Some(p)
        );
        let random = WorkspaceId::random();
        assert_eq!(random.as_str().len(), 26);
        assert!(WorkspaceId::new(random.as_str()).is_ok());
        assert_ne!(random, WorkspaceId::random());
        for bad in [
            "p03000-k3x9q2m7ab.preview.example.net",
            "p0-k3x9q2m7ab.preview.example.net",
            "p65536-k3x9q2m7ab.preview.example.net",
            "p3000-short.preview.example.net",
            "p3000-k3x9_q2m7ab.preview.example.net",
            "x.p3000-k3x9q2m7ab.preview.example.net",
            "p3000-k3x9q2m7ab.preview.example.net:8443",
            "p3000-k3x9q2m7ab.other.example.net",
            "p3000-k3x9q2m7abpreview.example.net",
            "3000-k3x9q2m7ab.preview.example.net",
            "preview.example.net",
        ] {
            assert_eq!(d.parse(bad), None, "{bad}");
        }
        assert!(WorkspaceId::new(&"a".repeat(41)).is_err());
        assert!(WorkspaceId::new("ABCDEFGH").is_err());
    }

    /// SPEC-0387 AK-4: the preview domain is a site of its own.
    #[test]
    fn the_preview_domain_is_apart_from_the_ide() {
        for (bad, ide) in [
            ("ide.example.org", "ide.example.org"),
            ("p.ide.example.org", "ide.example.org"),
            ("example.org", "ide.example.org"),
            ("192.0.2.1", "ide.example.org"),
            ("localhost", "ide.example.org"),
            ("app.localhost", "ide.example.org"),
            ("com", "ide.example.org"),
            ("bad_name.example.net", "ide.example.org"),
            ("*.example.net", "ide.example.org"),
            ("idepreview.example.org", "ide.example.org"),
        ] {
            assert!(PreviewDomain::new(bad, ide).is_err(), "{bad} beside {ide}");
        }
        assert!(PreviewDomain::new("ferris-preview.net", "ide.example.org").is_ok());
    }

    /// SPEC-0387 AK-5 (visibility): who passes, and public only for verified accounts.
    #[test]
    fn visibility_decides_who_passes() {
        let a = Audience {
            owner: "ana".into(),
            room: ["ben".to_string()].into(),
        };
        assert!(Visibility::Private.admits(&a, Some("ana")));
        assert!(!Visibility::Private.admits(&a, Some("ben")));
        assert!(!Visibility::Private.admits(&a, None));
        assert!(Visibility::Room.admits(&a, Some("ben")));
        assert!(!Visibility::Room.admits(&a, Some("eve")));
        assert!(!Visibility::Room.admits(&a, None));
        assert!(Visibility::Public.admits(&a, None));
        assert_eq!(Visibility::default(), Visibility::Private);
        let refused = Visibility::Public.publish(false).unwrap_err();
        assert!(refused.0.starts_with("public_url:"), "{refused}");
        assert_eq!(Visibility::Public.publish(true), Ok(Visibility::Public));
        assert_eq!(Visibility::Room.publish(false), Ok(Visibility::Room));
    }
}
