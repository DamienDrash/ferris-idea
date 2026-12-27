//! Key-encryption keys and the key provider that holds them (`SPEC-0385` behaviours 40, 44, 47).
//! A provider stores named items: `kek-current` (the version in use), `kek-<n>` (32 random
//! bytes), `counter-<kind>` (the highest write counter seen) and the audit log's anchor.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use zeroize::Zeroizing;

use crate::IdentityError;

/// The store of the server's keys: the platform key store, a systemd credential, or memory in
/// tests. Implementations for the platform stores live where the platform crates are.
pub trait KeyProvider: Send + Sync {
    /// The provider's name for messages and `identity_status`.
    fn name(&self) -> String;
    /// The item, or `None` when there is none.
    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String>;
    /// Stores or replaces the item; a read-only provider refuses.
    fn put(&self, item: &str, value: &[u8]) -> Result<(), String>;
    /// Removes the item; removing a missing item is not an error.
    fn delete(&self, item: &str) -> Result<(), String>;
    /// Whether it makes new keys itself; the systemd credential provider waits for the
    /// administrator instead (behaviour 44).
    fn makes_keys(&self) -> bool {
        true
    }
}

/// A provider in memory: for tests only; its keys are gone with the process.
#[derive(Default)]
pub struct MemoryProvider(Mutex<BTreeMap<String, Zeroizing<Vec<u8>>>>);

impl MemoryProvider {
    /// The names of the items it holds, for tests.
    pub fn items(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect()
    }
}

impl KeyProvider for MemoryProvider {
    fn name(&self) -> String {
        "memory (tests)".into()
    }
    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(item)
            .cloned())
    }
    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(item.into(), Zeroizing::new(value.to_vec()));
        Ok(())
    }
    fn delete(&self, item: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(item);
        Ok(())
    }
}

/// A key-encryption key: 32 bytes, wiped when dropped.
pub type Kek = Zeroizing<[u8; 32]>;

/// The keys of one server over its provider.
#[derive(Clone)]
pub struct KeyRing {
    provider: Arc<dyn KeyProvider>,
}

fn store_err(e: String) -> IdentityError {
    IdentityError::KeyStore(e)
}

fn text_number(bytes: Option<Zeroizing<Vec<u8>>>) -> Result<Option<u64>, IdentityError> {
    match bytes {
        None => Ok(None),
        Some(b) => std::str::from_utf8(&b)
            .ok()
            .and_then(|t| t.parse().ok())
            .map(Some)
            .ok_or_else(|| IdentityError::KeyStore("a key store item is not a number".into())),
    }
}

impl KeyRing {
    /// The keys held by `provider`.
    pub fn new(provider: Arc<dyn KeyProvider>) -> Self {
        Self { provider }
    }

    /// The provider's name.
    pub fn provider_name(&self) -> String {
        self.provider.name()
    }

    /// The version in use, `None` before the first key exists.
    pub fn current_version(&self) -> Result<Option<u32>, IdentityError> {
        let v = text_number(self.provider.get("kek-current").map_err(store_err)?)?;
        v.map(|v| u32::try_from(v).map_err(|_| IdentityError::KeyStore("bad version".into())))
            .transpose()
    }

    /// The KEK of `version`.
    pub fn kek(&self, version: u32) -> Result<Kek, IdentityError> {
        let item = self
            .provider
            .get(&format!("kek-{version}"))
            .map_err(store_err)?
            .ok_or_else(|| {
                IdentityError::KeyStore(format!(
                    "key version {version} is missing from {}",
                    self.provider.name()
                ))
            })?;
        let key: [u8; 32] = item[..].try_into().map_err(|_| {
            IdentityError::KeyStore(format!("key version {version} has the wrong length"))
        })?;
        Ok(Zeroizing::new(key))
    }

    /// The version in use and its KEK; the first call creates version 1.
    pub fn current(&self) -> Result<(u32, Kek), IdentityError> {
        match self.current_version()? {
            Some(v) => Ok((v, self.kek(v)?)),
            None => {
                self.create(1)?;
                self.set_current(1)?;
                Ok((1, self.kek(1)?))
            }
        }
    }

    /// Creates the KEK of `version` unless it exists.
    pub(crate) fn create(&self, version: u32) -> Result<(), IdentityError> {
        let item = format!("kek-{version}");
        if self.provider.get(&item).map_err(store_err)?.is_some() {
            return Ok(());
        }
        let key = crate::random::<32>()?;
        self.provider.put(&item, key.as_ref()).map_err(store_err)
    }

    pub(crate) fn set_current(&self, version: u32) -> Result<(), IdentityError> {
        self.provider
            .put("kek-current", version.to_string().as_bytes())
            .map_err(store_err)
    }

    pub(crate) fn delete(&self, version: u32) -> Result<(), IdentityError> {
        self.provider
            .delete(&format!("kek-{version}"))
            .map_err(store_err)?;
        self.provider
            .delete(&format!("created-kek-{version}"))
            .map_err(store_err)
    }

    /// Whether the provider makes new keys itself.
    pub fn makes_keys(&self) -> bool {
        self.provider.makes_keys()
    }

    /// When the KEK of `version` was made, or first seen by this server (Unix seconds); the
    /// first call records `now`.
    pub fn created(&self, version: u32, now: u64) -> Result<u64, IdentityError> {
        let item = format!("created-kek-{version}");
        match text_number(self.provider.get(&item).map_err(store_err)?)? {
            Some(t) => Ok(t),
            None => {
                self.provider
                    .put(&item, now.to_string().as_bytes())
                    .map_err(store_err)?;
                Ok(now)
            }
        }
    }

    /// The highest write counter seen for `kind` (0 when none).
    pub(crate) fn counter(&self, kind: &str) -> Result<u64, IdentityError> {
        Ok(text_number(
            self.provider
                .get(&format!("counter-{kind}"))
                .map_err(store_err)?,
        )?
        .unwrap_or(0))
    }

    pub(crate) fn raise_counter(&self, kind: &str, to: u64) -> Result<(), IdentityError> {
        if to > self.counter(kind)? {
            self.provider
                .put(&format!("counter-{kind}"), to.to_string().as_bytes())
                .map_err(store_err)?;
        }
        Ok(())
    }

    /// A named item of the provider other than keys (the audit anchor).
    pub(crate) fn item(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, IdentityError> {
        self.provider.get(name).map_err(store_err)
    }

    pub(crate) fn put_item(&self, name: &str, value: &[u8]) -> Result<(), IdentityError> {
        self.provider.put(name, value).map_err(store_err)
    }

    pub(crate) fn delete_item(&self, name: &str) -> Result<(), IdentityError> {
        self.provider.delete(name).map_err(store_err)
    }
}
