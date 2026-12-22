//! Room links to a paired host, and joining a room over the paired channel (`SPEC-0323` v17
//! behaviours 83–86). The link names the host by the SHA-256 of its pairing key and carries no
//! address: the joiner reaches the host only by a path it paired before, and a link never pairs or
//! pins a key.
//!
//! `ferris-idea://room/<room>?pair=<key>&path=<folder>&role=<role>&expires=<end>#<secret>`

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_pairing::{Identity, Store};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::paired::PairedProject;
use crate::room_link::{LinkError, MAX_LINK, PREFIX, bad, decode, encode, hex_of, mask};
use crate::ssh::RemoteError;

/// The roles a link may hand out: never `admin` (behaviour 78).
const ROLES: [&str; 4] = ["viewer", "commenter", "editor", "runner"];

/// How long `room.join` may take over the channel.
const JOIN: Duration = Duration::from_secs(30);

/// A room link to a paired host, read.
#[derive(Clone, PartialEq, Eq)]
pub struct PairedRoomLink {
    /// The room's id (hex).
    pub room: String,
    /// SHA-256 of the host's pairing key, 64 lowercase hex digits.
    pub key: String,
    /// The project folder on the host (absolute).
    pub folder: String,
    /// The role it hands out.
    pub role: String,
    /// Its end in Unix seconds, if any.
    pub expires: Option<u64>,
    /// The bearer secret (64 hex digits); never printed.
    secret: String,
}

impl fmt::Debug for PairedRoomLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairedRoomLink")
            .field("room", &self.room)
            .field("key", &self.key)
            .field("folder", &self.folder)
            .field("role", &self.role)
            .field("expires", &self.expires)
            .field("secret", &mask(&self.secret))
            .finish()
    }
}

/// The SHA-256 of a pairing key as a link names it (behaviour 83).
pub fn key_hash(public: &[u8; 32]) -> String {
    Sha256::digest(public)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl PairedRoomLink {
    /// Whether `text` names a paired host, so that it is read as such a link and not as one to an
    /// SSH host.
    pub fn is_one(text: &str) -> bool {
        let query = text.split('#').next().unwrap_or_default();
        query
            .split_once('?')
            .is_some_and(|(_, q)| q.split('&').any(|p| p.starts_with("pair=")))
    }

    /// Reads `text` (behaviour 83); a link whose end is before `now` (Unix seconds) is expired.
    pub fn parse(text: &str, now: u64) -> Result<Self, LinkError> {
        let text = text.trim();
        if text.len() > MAX_LINK {
            return Err(bad(format!("it is longer than {MAX_LINK} characters")));
        }
        let rest = text
            .strip_prefix(PREFIX)
            .ok_or_else(|| bad("it does not start with ferris-idea://room/"))?;
        let (rest, secret) = rest
            .split_once('#')
            .ok_or_else(|| bad("the secret after # is missing"))?;
        if !hex_of(secret, 64, 64) {
            return Err(bad("the secret is not 64 hex digits"));
        }
        let (room, query) = rest.split_once('?').unwrap_or((rest, ""));
        if !hex_of(room, 1, 64) {
            return Err(bad("the room id is not 1 to 64 hex digits"));
        }
        let (mut key, mut folder, mut role, mut expires) = (None, None, None, None);
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let slot = match name {
                "pair" => &mut key,
                "path" => &mut folder,
                "role" => &mut role,
                "expires" => &mut expires,
                "host" | "port" | "fp" => {
                    return Err(bad(format!(
                        "it names a paired host and an SSH host (`{name}`) at once"
                    )));
                }
                _ => {
                    return Err(bad(format!(
                        "it has a part `{}` this Ferris IDEA does not know (made by a newer Ferris IDEA?)",
                        name.chars().take(32).collect::<String>()
                    )));
                }
            };
            if slot.is_some() {
                return Err(bad(format!("`{name}` is given twice")));
            }
            *slot = Some(decode(value, name)?);
        }
        let key = key
            .ok_or_else(|| bad("the paired host's key is missing"))?
            .to_ascii_lowercase();
        if !hex_of(&key, 64, 64) {
            return Err(bad("the paired host's key is not 64 hex digits"));
        }
        let folder = folder.ok_or_else(|| bad("the project folder is missing"))?;
        if !crate::bootstrap::absolute_folder(&folder) || folder.chars().any(char::is_control) {
            return Err(bad(
                "the project folder is not an absolute path without control characters",
            ));
        }
        let role = role.unwrap_or_else(|| "viewer".to_owned());
        if !ROLES.contains(&role.as_str()) {
            return Err(bad(
                "the role is not one of viewer, commenter, editor, runner (no link makes an admin)",
            ));
        }
        let expires = match expires {
            None => None,
            Some(e) => Some(
                e.parse::<u64>()
                    .map_err(|_| bad("the end is not a number of seconds"))?,
            ),
        };
        if let Some(end) = expires
            && end <= now
        {
            return Err(LinkError::Expired(end));
        }
        Ok(Self {
            room: room.to_owned(),
            key,
            folder,
            role,
            expires,
            secret: secret.to_owned(),
        })
    }

    /// The whole link, secret included: only for `room.join` and the sharer's Copy.
    pub fn text(&self) -> String {
        let mut q = format!(
            "pair={}&path={}&role={}",
            self.key,
            encode(&self.folder),
            encode(&self.role)
        );
        if let Some(e) = self.expires {
            q.push_str(&format!("&expires={e}"));
        }
        format!("{PREFIX}{}?{q}#{}", self.room, self.secret)
    }

    /// The link with the secret masked (behaviour 47).
    pub fn masked(&self) -> String {
        let full = self.text();
        let cut = full.rfind('#').unwrap_or(full.len());
        format!("{}#{}", &full[..cut], mask(&self.secret))
    }

    /// The link from the backend's short one (`ferris-idea://room/<id>#<secret>`) and the key the
    /// sharer's window pinned for the host; `None` when a part is unusable.
    pub fn compose(
        short: &str,
        host_key: &[u8; 32],
        folder: &str,
        role: &str,
        expires: Option<u64>,
    ) -> Option<Self> {
        let (room, secret) = short.strip_prefix(PREFIX)?.split_once('#')?;
        let link = Self {
            room: room.to_owned(),
            key: key_hash(host_key),
            folder: folder.to_owned(),
            role: role.to_owned(),
            expires,
            secret: secret.to_owned(),
        };
        // Whatever is composed must read back the same (never a link the joiner refuses).
        (Self::parse(&link.text(), 0).ok()? == link).then_some(link)
    }
}

/// The first paired path whose pinned key has the hash `key` (behaviour 84); `None` when this
/// device is not paired with that host. Nothing is added or changed.
pub fn paired_address(store: &Store, key: &str) -> Result<Option<String>, RemoteError> {
    let failed = |e: ferris_idea_pairing::KeyError| RemoteError::Failed(e.0);
    for host in store.hosts().map_err(failed)? {
        if let Some(public) = store.host_key(&host.address).map_err(failed)?
            && key_hash(&public) == key
        {
            return Ok(Some(host.address));
        }
    }
    Ok(None)
}

/// Opens the link's folder on the paired host with this device's key and joins its room
/// (behaviour 86); returns the project and the room's answer. A room other than the link's is
/// left at once and refused.
pub fn join_paired(
    link: &PairedRoomLink,
    store: Store,
    identity: Identity,
    recovery: Option<PathBuf>,
) -> Result<(PairedProject, Value), RemoteError> {
    let address = paired_address(&store, &link.key)?.ok_or_else(|| {
        RemoteError::Failed(
            "this device is not paired with the room's host; pair it first (the host's owner \
             shows a code), then join with the link"
                .to_owned(),
        )
    })?;
    let project = PairedProject::open_with(&address, &link.folder, recovery, store, identity)?;
    let answer = project
        .session
        .call_within("room.join", json!({ "link": link.text() }), JOIN)
        .map_err(|e| RemoteError::Failed(format!("{}: {}", e.code.as_str(), e.message)))?;
    if answer["id"].as_str() != Some(link.room.as_str()) {
        let _ = project.session.call_within("room.leave", json!({}), JOIN);
        return Err(RemoteError::Failed(
            "the project on the host is in another room than the link's; refused".to_owned(),
        ));
    }
    Ok((project, answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn key() -> String {
        key_hash(&[7u8; 32])
    }

    fn link(query: &str) -> String {
        format!("ferris-idea://room/ab12?{query}#{SECRET}")
    }

    /// SPEC-0323 v17 AK-55.
    #[test]
    fn a_paired_link_reads_strictly_and_hides_its_secret() {
        let text = link(&format!(
            "pair={}&path=/srv/a%20b&role=runner&expires=2000",
            key()
        ));
        let l = PairedRoomLink::parse(&text, 1000).unwrap();
        assert_eq!(
            (l.room.as_str(), l.key.as_str(), l.folder.as_str()),
            ("ab12", key().as_str(), "/srv/a b")
        );
        assert_eq!((l.role.as_str(), l.expires), ("runner", Some(2000)));
        assert_eq!(l.text(), text);
        assert_eq!(PairedRoomLink::parse(&l.text(), 1000).unwrap(), l);
        let upper = link(&format!("pair={}&path=/s", key().to_uppercase()));
        assert_eq!(PairedRoomLink::parse(&upper, 0).unwrap().key, key());

        let k = key();
        for (query, part) in [
            ("pair=abc&path=/s".to_owned(), "64 hex"),
            (format!("pair={k}&host=h&path=/s"), "at once"),
            (format!("pair={k}&fp=SHA256:x&path=/s"), "at once"),
            ("path=/s".to_owned(), "key is missing"),
            (format!("pair={k}"), "folder is missing"),
            (format!("pair={k}&path=rel"), "absolute"),
            (format!("pair={k}&path=/s&zz=1"), "does not know"),
            (format!("pair={k}&pair={k}&path=/s"), "twice"),
            (
                format!("pair={k}&path=/s&role=admin"),
                "no link makes an admin",
            ),
            (format!("pair={k}&path=/s&expires=soon"), "number"),
        ] {
            let e = PairedRoomLink::parse(&link(&query), 0).unwrap_err();
            let said = e.to_string();
            assert!(said.contains(part), "{query}: {said}");
            assert!(!said.contains(SECRET), "{said}");
        }
        assert!(
            PairedRoomLink::parse(&format!("ferris-idea://room/ab12?pair={k}&path=/s#12"), 0)
                .is_err()
        );
        assert_eq!(
            PairedRoomLink::parse(&text, 2000),
            Err(LinkError::Expired(2000))
        );

        assert!(!format!("{l:?}").contains(SECRET));
        assert!(l.masked().ends_with("#••••cdef") && !l.masked().contains(SECRET));

        let short = format!("ferris-idea://room/ab12#{SECRET}");
        let c = PairedRoomLink::compose(&short, &[7u8; 32], "/srv/a b", "runner", Some(2000));
        assert_eq!(c.unwrap(), l);
        assert!(PairedRoomLink::compose(&short, &[7u8; 32], "rel", "viewer", None).is_none());
        assert!(PairedRoomLink::compose(&short, &[7u8; 32], "/s", "admin", None).is_none());
    }
}
