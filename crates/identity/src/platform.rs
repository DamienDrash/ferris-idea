//! The platform key store as key provider (`SPEC-0385` behaviour 40): the macOS Keychain and the
//! Windows Credential Manager through `keyring`, the Secret Service on Linux through `oo7`. Never
//! the Linux kernel keyring, which forgets its keys at a restart.
//!
//! Every state folder has its own keys (behaviour 40 v3): items are named
//! `<installation id>/<item>`, so a second server of the same account neither sees nor deletes
//! the keys and counters of the first. The id is random, no secret, and lies in the state folder:
//! a folder restored from a backup brings its id along and still meets the counters of behaviour 47.

use std::path::Path;

use data_encoding::HEXLOWER;
use keyring::credential::{Credential, CredentialBuilder};
use zeroize::Zeroizing;

use crate::keys::KeyProvider;
use crate::{IdentityError, eq_secret, io, private, random};

/// The service every item is stored under.
pub const SERVICE: &str = "ferris-idea-identity";
/// The file in `<state>/identity` with the installation id.
pub const INSTALLATION: &str = "installation";

/// The installation id of the identity folder `dir`, created with the first use. A folder that
/// holds data but no id is refused: its keys could not be found, and new ones would not open it.
pub fn installation(dir: &Path) -> Result<String, IdentityError> {
    let path = dir.join(INSTALLATION);
    if let Some(bytes) = private::read(&path).map_err(io)? {
        let id = String::from_utf8(bytes).unwrap_or_default();
        let id = id.trim_end();
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        if id.len() != 32 || !id.bytes().all(hex) {
            return Err(IdentityError::Corrupt(format!(
                "{} is damaged; restore it with the rest of the folder",
                path.display()
            )));
        }
        return Ok(id.to_owned());
    }
    private::create_dir_all(dir).map_err(io)?;
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let name = entry.map_err(io)?.file_name();
        // A name with a leading dot is a write that was cut short.
        if !name.to_string_lossy().starts_with('.') {
            return Err(IdentityError::Corrupt(format!(
                "{} is missing although the folder holds {}; restore it with the rest of the folder",
                path.display(),
                name.to_string_lossy()
            )));
        }
    }
    let id = HEXLOWER.encode(random::<16>()?.as_ref());
    private::replace(&path, id.as_bytes()).map_err(io)?;
    Ok(id)
}

/// The key store of one installation.
pub struct PlatformStore {
    items: Box<dyn KeyProvider>,
    installation: String,
}

impl PlatformStore {
    /// The platform's key store for the identity folder `dir`. An error when it cannot be reached
    /// or is locked; nothing falls back to a file. This is the person's real key store: the tests
    /// of this crate use [`Keychain`] over a fake, and the Secret Service on a private bus.
    pub fn open(dir: &Path) -> Result<Self, IdentityError> {
        Self::over(system()?, dir)
    }

    /// The store of the folder `dir` over `items`.
    pub(crate) fn over(items: Box<dyn KeyProvider>, dir: &Path) -> Result<Self, IdentityError> {
        Ok(Self {
            items,
            installation: installation(dir)?,
        })
    }

    fn account(&self, item: &str) -> String {
        format!("{}/{item}", self.installation)
    }
}

impl KeyProvider for PlatformStore {
    fn name(&self) -> String {
        self.items.name()
    }

    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        self.items.get(&self.account(item))
    }

    /// Stores the item and reads it back: a key the store silently lost would take everything
    /// sealed under it along.
    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        let account = self.account(item);
        self.items.put(&account, value)?;
        match self.items.get(&account)? {
            Some(found) if eq_secret(&found, value) => Ok(()),
            _ => Err(format!("{}: `{item}` was not stored", self.name())),
        }
    }

    fn delete(&self, item: &str) -> Result<(), String> {
        self.items.delete(&self.account(item))
    }
}

#[cfg(any(target_os = "macos", windows))]
fn system() -> Result<Box<dyn KeyProvider>, IdentityError> {
    Ok(Box::new(Keychain::new(
        keyring::default::default_credential_builder(),
    )))
}

#[cfg(target_os = "linux")]
fn system() -> Result<Box<dyn KeyProvider>, IdentityError> {
    secret_service::SecretService::connect()
        .map(|s| Box::new(s) as Box<dyn KeyProvider>)
        .map_err(IdentityError::KeyStore)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn system() -> Result<Box<dyn KeyProvider>, IdentityError> {
    Err(IdentityError::KeyStore(
        "this system has no key store Ferris IDEA can use".into(),
    ))
}

/// Items of [`SERVICE`] in a `keyring` store.
pub struct Keychain(Box<CredentialBuilder>);

impl Keychain {
    /// The store `builder` opens.
    pub fn new(builder: Box<CredentialBuilder>) -> Self {
        Self(builder)
    }

    fn entry(&self, account: &str) -> Result<Box<Credential>, String> {
        self.0
            .build(None, SERVICE, account)
            .map_err(|e| format!("the system key store is not available: {e}"))
    }
}

impl KeyProvider for Keychain {
    fn name(&self) -> String {
        "system key store".into()
    }

    fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        match self.entry(account)?.get_secret() {
            Ok(v) => Ok(Some(Zeroizing::new(v))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!(
                "the system key store cannot be read ({e}); unlock it and try again"
            )),
        }
    }

    fn put(&self, account: &str, value: &[u8]) -> Result<(), String> {
        self.entry(account)?
            .set_secret(value)
            .map_err(|e| format!("the system key store refused the item: {e}"))
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("the system key store refused: {e}")),
        }
    }
}

#[cfg(target_os = "linux")]
mod secret_service {
    //! The Secret Service on the session bus, as the paired channel uses it (`SPEC-0321`
    //! behaviour 20): an encrypted session and the default collection. A locked keyring is asked to
    //! open; when that takes a prompt nobody may answer, it is refused instead of showing it.

    use std::collections::HashMap;

    use futures_lite::future::block_on;
    use oo7::dbus::{Collection, Item, Service};
    use oo7::zbus::{Connection, wire::OwnedObjectPath};
    use zeroize::Zeroizing;

    use super::SERVICE;
    use crate::keys::KeyProvider;

    pub struct SecretService {
        // Keeps the connection and the encrypted session open for the collection.
        _service: Service,
        bus: Connection,
        collection: Collection,
    }

    const LOCKED: &str =
        "the default keyring of the Secret Service is locked; unlock it and try again";

    fn attributes(account: &str) -> HashMap<&str, &str> {
        HashMap::from([
            ("application", "ferris-idea"),
            ("service", SERVICE),
            ("name", account),
        ])
    }

    fn failed(e: oo7::dbus::Error) -> String {
        format!("the Secret Service cannot be used ({e}); unlock the keyring and try again")
    }

    /// Whether the default keyring is open. A locked one is asked to open first (`SPEC-0321` v17):
    /// a service that needs nobody for it does so at once. It may
    /// answer with a prompt instead; that is never run, so nobody is asked for the password.
    /// `Collection::unlock` would run it, hence the call itself. A failed call changes nothing:
    /// the keyring's own word decides.
    async fn opened(bus: &Connection, keyring: &Collection) -> Result<bool, oo7::dbus::Error> {
        if !keyring.is_locked().await? {
            return Ok(true);
        }
        let name = Some("org.freedesktop.secrets");
        if let Ok(answer) = bus
            .call_method(
                name,
                "/org/freedesktop/secrets",
                Some("org.freedesktop.Secret.Service"),
                "Unlock",
                &vec![keyring.path()],
            )
            .await
            && let Ok((_, prompt)) = answer
                .body()
                .deserialize::<(Vec<OwnedObjectPath>, OwnedObjectPath)>()
            && prompt.as_str() != "/"
        {
            let interface = Some("org.freedesktop.Secret.Prompt");
            let _ = bus
                .call_method(name, prompt.as_str(), interface, "Dismiss", &())
                .await;
        }
        Ok(!keyring.is_locked().await?)
    }

    /// The session bus with the time limit `Service::encrypted` sets.
    async fn session_bus() -> Result<Connection, oo7::dbus::Error> {
        Ok(oo7::zbus::connection::Builder::session()
            .method_timeout(std::time::Duration::from_secs(30))
            .build()
            .await?)
    }

    impl SecretService {
        /// An error while the keyring is locked and does not open by itself.
        async fn ready(&self) -> Result<(), String> {
            if opened(&self.bus, &self.collection).await.map_err(failed)? {
                Ok(())
            } else {
                Err(LOCKED.into())
            }
        }

        /// The entries of `account`. An empty answer counts only from an open keyring: KeePassXC
        /// answers a search in a database locked since the start with an empty list, and
        /// "not there" would let a new key replace the old one.
        async fn search(&self, account: &str) -> Result<Vec<Item>, String> {
            self.ready().await?;
            let items = self
                .collection
                .search_items(&attributes(account))
                .await
                .map_err(failed)?;
            if items.is_empty() && self.collection.is_locked().await.map_err(failed)? {
                return Err(LOCKED.into());
            }
            Ok(items)
        }

        pub fn connect() -> Result<Self, String> {
            block_on(async {
                let unreachable = |e: oo7::dbus::Error| {
                    format!("no Secret Service could be reached over an encrypted session ({e})")
                };
                let bus = session_bus().await.map_err(unreachable)?;
                let service = Service::encrypted_with_connection(&bus)
                    .await
                    .map_err(unreachable)?;
                let collection = service
                    .with_alias(Service::DEFAULT_COLLECTION)
                    .await
                    .map_err(failed)?
                    .ok_or("the Secret Service has no default keyring")?;
                let store = Self {
                    _service: service,
                    bus,
                    collection,
                };
                store.ready().await?;
                Ok(store)
            })
        }
    }

    impl KeyProvider for SecretService {
        fn name(&self) -> String {
            "Secret Service".into()
        }

        fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
            block_on(async {
                let items = self.search(account).await?;
                let Some(item) = items.first() else {
                    return Ok(None);
                };
                let secret = item.secret().await.map_err(failed)?;
                Ok(Some(Zeroizing::new(secret.as_bytes().to_vec())))
            })
        }

        fn put(&self, account: &str, value: &[u8]) -> Result<(), String> {
            block_on(async {
                self.ready().await?;
                self.collection
                    .create_item(
                        "Ferris IDEA identity key",
                        &attributes(account),
                        oo7::Secret::blob(value),
                        true,
                        None,
                    )
                    .await
                    .map(|_| ())
                    .map_err(failed)
            })
        }

        fn delete(&self, account: &str) -> Result<(), String> {
            block_on(async {
                let items = self.search(account).await?;
                for item in items {
                    item.delete(None).await.map_err(failed)?;
                }
                Ok(())
            })
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod keyring_stand_in;
#[cfg(all(test, target_os = "linux"))]
mod locked_tests;
#[cfg(test)]
mod tests;
