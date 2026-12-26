//! The address of a remote and what belongs to its host (`SPEC-0326` v15 behaviours 88 and 90).

use zeroize::Zeroizing;

use crate::{MobileCore, MobileError, SecretVault};

/// Characters an address has at most.
const ADDRESS_MAX: usize = 2000;
/// Characters of a server's text a message shows.
const SERVER_TEXT_MAX: usize = 500;

/// A checked `https://host[:port]/path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Address {
    /// As it stands in the address, in small letters; an IPv6 address without its brackets.
    pub host: String,
    pub port: u16,
    /// With its leading `/`, without one at the end.
    pub path: String,
}

impl Address {
    /// Checks `text` (behaviour 88). A message never repeats an address that holds a password.
    pub fn parse(text: &str) -> Result<Self, MobileError> {
        let text = text.trim();
        let refused = |why: &str| Err(MobileError::Git(format!("{text}: {why}")));
        if text.is_empty() {
            return Err(MobileError::Git(
                "a remote needs an address, such as https://example.com/project.git".to_owned(),
            ));
        }
        let rest = strip_https(text);
        let authority = rest.unwrap_or(text).split(['/', '?', '#']).next();
        if text.contains("://") && authority_of(text).contains('@')
            || rest.is_some() && authority.is_some_and(|a| a.contains('@'))
        {
            return Err(MobileError::Git(
                "leave the user name and the password or token out of the address; the app asks \
                 for them and keeps them in the phone's key store"
                    .to_owned(),
            ));
        }
        if text.len() > ADDRESS_MAX {
            return Err(MobileError::Git("the address is too long".to_owned()));
        }
        if !text.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(MobileError::Git(
                "the address may only have ASCII letters, digits and signs, and no spaces; write \
                 other letters of a path as %-codes and of a host in its xn-- form"
                    .to_owned(),
            ));
        }
        let Some(rest) = rest else {
            return refused("only addresses that begin with https:// are used");
        };
        if rest.contains(['?', '#', '\\', '"', '<', '>']) {
            return refused("an address of a repository has no ?, #, \\, quotes or brackets");
        }
        let (authority, path) = match rest.split_once('/') {
            Some((a, p)) => (a, p.trim_end_matches('/')),
            None => (rest, ""),
        };
        if path.is_empty() {
            return refused("the path of the repository is missing after the host");
        }
        let (host, port) = match authority.strip_prefix('[') {
            Some(v6) => match v6.split_once(']') {
                Some((host, "")) => (host, None),
                Some((host, port)) => match port.strip_prefix(':') {
                    Some(port) => (host, Some(port)),
                    None => return refused("not a host name"),
                },
                None => return refused("not a host name"),
            },
            None => match authority.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            },
        };
        let host_ok = if authority.starts_with('[') {
            host.parse::<std::net::Ipv6Addr>().is_ok()
        } else {
            !host.is_empty()
                && !host.starts_with(['-', '.'])
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        };
        if !host_ok {
            return refused("not a host name");
        }
        let port = match port {
            None => 443,
            Some(p) => match p.parse::<u16>() {
                Ok(n) if n != 0 && p.bytes().all(|b| b.is_ascii_digit()) => n,
                _ => return refused("the port must be a number from 1 to 65535"),
            },
        };
        Ok(Self {
            host: host.to_ascii_lowercase(),
            port,
            path: format!("/{path}"),
        })
    }

    /// `host`, or `host:port` for another port than 443.
    pub fn authority(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == 443 {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }

    /// The address as it is written into the repository's configuration.
    pub fn text(&self) -> String {
        format!("https://{}{}", self.authority(), self.path)
    }

    /// Whom a credential belongs to.
    fn owner(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// The name of the credential in the platform's store. The Android app's takes 64 small
    /// letters, digits and dashes, a host has up to 253 signs: so it is a checksum of the host and
    /// port, and the value holds both.
    fn vault_name(&self) -> Result<String, MobileError> {
        let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
        hasher.update(self.owner().as_bytes());
        let sum = hasher
            .try_finalize()
            .map_err(|e| MobileError::Git(e.to_string()))?;
        Ok(format!("git-{sum}"))
    }
}

fn strip_https(text: &str) -> Option<&str> {
    text.split_at_checked(8)
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("https://"))
        .map(|(_, rest)| rest)
}

fn authority_of(text: &str) -> &str {
    text.split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(rest))
        .unwrap_or_default()
}

/// A user name and a token, wiped when dropped.
pub(crate) struct Credential {
    user: Zeroizing<String>,
    token: Zeroizing<String>,
    basic: Zeroizing<String>,
}

impl Credential {
    fn new(user: &str, token: &str) -> Self {
        let pair = Zeroizing::new(format!("{user}:{token}"));
        Self {
            user: Zeroizing::new(user.to_owned()),
            token: Zeroizing::new(token.to_owned()),
            basic: Zeroizing::new(base64(pair.as_bytes())),
        }
    }

    /// The credential stored for the host of `address`, if there is one.
    pub fn load(vault: &dyn SecretVault, address: &Address) -> Result<Option<Self>, MobileError> {
        let Some(stored) = vault.load(address.vault_name()?)? else {
            return Ok(None);
        };
        let stored = Zeroizing::new(stored);
        let text = std::str::from_utf8(&stored).ok();
        let mut lines = text.unwrap_or_default().splitn(3, '\n');
        match (lines.next(), lines.next(), lines.next()) {
            (Some(owner), Some(user), Some(token)) if owner == address.owner() => {
                Ok(Some(Self::new(user, token)))
            }
            _ => Err(MobileError::Vault(format!(
                "the sign-in for {} is damaged; forget it and sign in again",
                address.authority()
            ))),
        }
    }

    /// The value of the `Authorization` header.
    pub fn header(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("Basic {}", self.basic.as_str()))
    }
}

/// A server's text as a message may show it: without the credential, without control characters,
/// not longer than a few lines (behaviour 90).
pub(crate) fn server_text(text: &str, credential: Option<&Credential>) -> String {
    let mut text = text.to_owned();
    if let Some(c) = credential {
        for secret in [&c.token, &c.basic] {
            if !secret.is_empty() {
                text = text.replace(secret.as_str(), "…");
            }
        }
        // A server that repeats `user:token` in another form still shows no part of the pair.
        if c.user.len() > 3 {
            text = text.replace(&format!("{}:", c.user.as_str()), "…:");
        }
    }
    let mut out = String::new();
    for word in text
        .split(|c: char| c.is_whitespace() || is_hidden(c))
        .filter(|w| !w.is_empty())
    {
        if out.chars().count() + word.chars().count() >= SERVER_TEXT_MAX {
            out.push_str(" …");
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Control characters and those that change the direction of text or cannot be seen.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

pub(super) fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    // The full length at once: growing would leave copies of the secret behind.
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let n = (0..3).fold(0u32, |n, i| {
            n << 8 | u32::from(part.get(i).copied().unwrap_or(0))
        });
        for i in 0..4 {
            if i <= part.len() {
                out.push(char::from(SIGNS[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Why `address` cannot be the address of a repository, or `None` when it can (behaviour 88).
#[uniffi::export]
pub fn git_address_problem(address: String) -> Option<String> {
    Address::parse(&address).err().map(|e| e.to_string())
}

#[uniffi::export]
impl MobileCore {
    /// Stores the user name and the token for the host of `address` in the platform's store,
    /// replacing older ones (behaviour 90). Nothing gives them back.
    pub fn save_git_credential(
        &self,
        address: String,
        user: String,
        token: String,
    ) -> Result<(), MobileError> {
        let (user, token) = (Zeroizing::new(user), Zeroizing::new(token));
        let address = Address::parse(&address)?;
        let (user, token) = (user.trim(), token.trim());
        let refused = |why: &str| Err(MobileError::Git(why.to_owned()));
        if user.is_empty() || token.is_empty() {
            return refused("signing in needs a user name and a token");
        }
        if user.contains(':') || user.chars().chain(token.chars()).any(char::is_control) {
            return refused(
                "a user name has no colon, and neither it nor a token has control characters",
            );
        }
        if user.len() + token.len() > 4096 {
            return refused("the user name or the token is too long");
        }
        let owner = address.owner();
        let mut value = Vec::with_capacity(owner.len() + user.len() + token.len() + 2);
        value.extend_from_slice(owner.as_bytes());
        value.push(b'\n');
        value.extend_from_slice(user.as_bytes());
        value.push(b'\n');
        value.extend_from_slice(token.as_bytes());
        Ok(self.vault().save(address.vault_name()?, value)?)
    }

    /// Whether a sign-in is stored for the host of `address`.
    pub fn has_git_credential(&self, address: String) -> Result<bool, MobileError> {
        let address = Address::parse(&address)?;
        let stored = self.vault().load(address.vault_name()?)?;
        Ok(stored.map(Zeroizing::new).is_some())
    }

    /// Removes the sign-in for the host of `address`.
    pub fn forget_git_credential(&self, address: String) -> Result<(), MobileError> {
        let address = Address::parse(&address)?;
        Ok(self.vault().delete(address.vault_name()?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ak81_only_plain_https_addresses_pass() {
        for (text, host, port, path) in [
            (
                "https://Example.com/a/b.git",
                "example.com",
                443,
                "/a/b.git",
            ),
            ("HTTPS://h:8443/r/", "h", 8443, "/r"),
            ("https://[::1]:9/r", "::1", 9, "/r"),
            ("  https://127.0.0.1/r ", "127.0.0.1", 443, "/r"),
        ] {
            let a = Address::parse(text).unwrap();
            assert_eq!(
                (a.host.as_str(), a.port, a.path.as_str()),
                (host, port, path)
            );
            assert_eq!(Address::parse(&a.text()).unwrap(), a);
        }
        for text in [
            "",
            "http://example.com/a",
            "git://example.com/a",
            "ssh://example.com/a",
            "git@example.com:a/b.git",
            "file:///etc/passwd",
            "/srv/a",
            "ext::sh -c id",
            "https://",
            "https:///a",
            "https://example.com",
            "https://example.com/",
            "https://example.com:0/a",
            "https://example.com:+5/a",
            "https://example.com:99999/a",
            "https://-x/a",
            "https://[::1/a",
            "https://[::1]x/a",
            "https://a_b/a",
            "https://example.com/a?b",
            "https://example.com/a#b",
            "https://example.com/a\\b",
            "https://example.com/a b",
            "https://example.com/a\r\nHost: x",
            "https://exämple.com/a",
        ] {
            assert!(Address::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn ak81_an_address_with_a_password_is_not_repeated() {
        for text in [
            "https://me:s3cret@example.com/a",
            "https://s3cret@example.com/a",
            "HTTPS://me:s3cret@example.com",
            "http://me:s3cret@example.com/a",
            "ssh://me:s3cret@example.com/ä",
            "https://me:s3cret@example.com/a b",
        ] {
            let message = Address::parse(text).unwrap_err().to_string();
            assert!(!message.contains("s3cret"), "{message}");
        }
    }

    #[test]
    fn base64_matches_rfc_4648() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
    }

    #[test]
    fn ak84_a_servers_text_shows_no_token() {
        let c = Credential::new("someone", "s3cret");
        let coded = base64(b"someone:s3cret");
        let shown = server_text(
            &format!("no\u{1b}[31m s3cret\n{coded} someone:x\u{202e}y"),
            Some(&c),
        );
        assert_eq!(shown, "no [31m … … …:x y");
        assert!(server_text(&"word ".repeat(1000), None).chars().count() <= 502);
    }
}
