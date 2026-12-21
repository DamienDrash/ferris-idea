//! What the read-only systemd credential provider cannot keep itself (`SPEC-0385` behaviour 40):
//! the write counters and the audit anchor, in one file sealed like a protected file under the
//! current KEK in the unit's `$STATE_DIRECTORY`. Never in the server's own state folder, so that
//! folder restored alone from a backup is still found to be older.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use data_encoding::HEXLOWER;
use zeroize::Zeroizing;

use crate::keys::KeyProvider;
use crate::{IdentityError, KeyRing, at_rest};

/// The environment variable systemd sets for `StateDirectory=`.
pub const ENV: &str = "STATE_DIRECTORY";
/// The file's name.
pub const FILE: &str = "ferris-idea-identity.state";
const KIND: &str = "key-provider-state";

/// Items in the sealed file.
pub struct UnitState {
    path: PathBuf,
    keys: KeyRing,
    write: Mutex<()>,
}

fn refuse(what: String) -> IdentityError {
    IdentityError::KeyStore(format!("systemd credential: {what}"))
}

impl UnitState {
    /// The file in `unit` (the unit's state directory) for the server with the state folder
    /// `server`, sealed under the KEKs of `keys`.
    pub fn open(unit: &Path, server: &Path, keys: KeyRing) -> Result<Self, IdentityError> {
        let real = unit
            .canonicalize()
            .map_err(|e| refuse(format!("`{ENV}` {}: {e}", unit.display())))?;
        // A state folder that does not exist yet cannot contain the unit's.
        let server = server.canonicalize().unwrap_or_else(|_| server.to_owned());
        if real.starts_with(&server) {
            return Err(refuse(format!(
                "`{ENV}` {} lies in the server's state folder {}; a backup of that folder would \
                 bring old counters along. Give the unit a `StateDirectory=` of its own",
                real.display(),
                server.display()
            )));
        }
        let s = Self {
            path: real.join(FILE),
            keys,
            write: Mutex::new(()),
        };
        // Under the newest key from now on: the administrator may remove the older one next.
        if let Some(bytes) = crate::private::read(&s.path).map_err(crate::io)? {
            let (current, _) = s.keys.current()?;
            if at_rest::split(&bytes)?.0.kek != current {
                let fresh = at_rest::rewrap(&s.keys, &bytes)?;
                crate::private::replace(&s.path, &fresh).map_err(crate::io)?;
            }
        }
        s.load()?;
        Ok(s)
    }

    fn load(&self) -> Result<BTreeMap<String, String>, IdentityError> {
        match at_rest::read(&self.keys, &self.path, KIND, false)? {
            None => Ok(BTreeMap::new()),
            Some(b) => serde_json::from_slice(&b)
                .map_err(|_| IdentityError::Corrupt(format!("{} is damaged", self.path.display()))),
        }
    }

    fn change(&self, f: impl FnOnce(&mut BTreeMap<String, String>)) -> Result<(), String> {
        let _one = self.write.lock().unwrap_or_else(|e| e.into_inner());
        let mut items = self.load().map_err(|e| e.to_string())?;
        f(&mut items);
        let text = serde_json::to_vec(&items).map_err(|e| e.to_string())?;
        at_rest::write(&self.keys, &self.path, KIND, false, &text).map_err(|e| e.to_string())
    }
}

impl KeyProvider for UnitState {
    fn name(&self) -> String {
        format!("sealed file in `{ENV}`")
    }

    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        let items = self.load().map_err(|e| e.to_string())?;
        items
            .get(item)
            .map(|v| HEXLOWER.decode(v.as_bytes()).map(Zeroizing::new))
            .transpose()
            .map_err(|_| format!("{} is damaged", self.path.display()))
    }

    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        self.change(|items| {
            items.insert(item.to_owned(), HEXLOWER.encode(value));
        })
    }

    fn delete(&self, item: &str) -> Result<(), String> {
        self.change(|items| {
            items.remove(item);
        })
    }
}
