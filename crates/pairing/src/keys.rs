//! Where the keys live (`ADR-0025` §3, §3a; `SPEC-0321` behaviour 20): the system keychain on
//! macOS and Windows, the Secret Service on Linux when a session bus exists, a checked key file
//! otherwise. The device and host lists hold metadata and public keys only.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::noise::{Identity, fingerprint};

/// Exit status of a refused start (`EX_CONFIG`).
pub const EXIT_REFUSED: u8 = 78;

/// A refused key store; the message names the path, the finding and what to do, never a key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct KeyError(pub String);

/// Which side of a paired channel a store belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// `ferris-idea serve --pair`.
    Serve,
    /// The window.
    Window,
}

impl Side {
    fn key_name(self) -> &'static str {
        match self {
            Self::Serve => "serve-key",
            Self::Window => "window-key",
        }
    }
    fn list_name(self) -> &'static str {
        match self {
            Self::Serve => "paired-keys.toml",
            Self::Window => "paired-hosts.toml",
        }
    }
}

/// A paired device, as the serving side knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Name the device gave.
    pub name: String,
    /// Fingerprint of its key.
    pub fingerprint: String,
    /// Public key as hex (absent in the list when the keychain holds it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub public: String,
    /// Its rights.
    pub rights: Vec<String>,
    /// Unix time of pairing.
    pub paired_on: u64,
    /// The workspaces it may open, each a canonical folder with its rights (`SPEC-0364`
    /// behaviour 11); absent for a device paired before grants existed (behaviour 12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Vec<WorkspaceGrant>>,
}

/// A device's grant for one workspace (`SPEC-0364` behaviour 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceGrant {
    /// The canonical folder.
    pub folder: String,
    /// The rights there (`view` always among them).
    pub rights: Vec<String>,
}

/// A paired host, as the window knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedHost {
    /// Address as typed (`host:port`).
    pub address: String,
    /// Fingerprint of its key.
    pub fingerprint: String,
    /// Public key as hex (absent in the list when the keychain holds it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub public: String,
    /// Unix time of pairing.
    pub paired_on: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
struct List {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    format: u32,
    #[serde(default)]
    devices: Vec<Device>,
    #[serde(default)]
    hosts: Vec<PairedHost>,
    #[serde(default)]
    revoked: BTreeSet<String>,
    /// Remote access was switched off (`SPEC-0324` behaviour 11).
    #[serde(default)]
    access_off: bool,
}

const LIST_KIND: &str = "remote-paired-keys";
const KEY_KIND: &str = "remote-serve-key";
const FORMAT: u32 = 1;
const KEYCHAIN_SERVICE: &str = "ferris-idea-remote";

/// The keychain service older versions used under the product's former name (`SPEC-0356`
/// behaviour 11).
const FORMER_KEYCHAIN_SERVICE: &str = "idecraft-remote"; // rebrand:keep

/// The `application` attribute of the Secret Service items (Linux), today's and former.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const APPLICATION: &str = "ferris-idea";
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const FORMER_APPLICATION: &str = "idecraft"; // rebrand:keep

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// The file of the devices' last connections (`SPEC-0376` behaviour 11).
const SEEN_FILE: &str = "last-seen.toml";

/// The body of [`SEEN_FILE`].
#[derive(Serialize, Deserialize, Default)]
struct Seen {
    seen: std::collections::BTreeMap<String, u64>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A keychain service holding named secrets (`ADR-0025` §3): the system keychain on macOS and
/// Windows, the Secret Service on Linux. A caller with its own keychain (and tests) can bring one
/// through [`Store::open_with`].
pub trait SecretStore: Send + Sync {
    /// The secret called `name`, if there is one. A keychain that cannot be read is an error,
    /// never "no secret".
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError>;
    /// Stores `bytes` as `name`, replacing an older secret of that name.
    fn set(&self, name: &str, bytes: &[u8]) -> Result<(), KeyError>;
    /// Removes `name`; a missing one is not an error.
    fn delete(&self, name: &str) -> Result<(), KeyError>;
    /// Where the start line says the key is stored.
    fn describe(&self) -> String;
}

/// A store that still finds the secrets older versions kept under the product's former keychain
/// service (`SPEC-0356` behaviour 11): `current` is read first; a secret found only in `former` is
/// copied to `current`, and removed from `former` only after the copy reads back the same bytes.
/// Writing goes to `current` (a former copy is removed once the write reads back), removing
/// clears both. No secret is ever logged or put into an error.
pub struct RenamedSecrets {
    current: Box<dyn SecretStore>,
    former: Box<dyn SecretStore>,
}

impl RenamedSecrets {
    /// `current` over `former`.
    pub fn new(current: Box<dyn SecretStore>, former: Box<dyn SecretStore>) -> Self {
        Self { current, former }
    }

    fn holds(&self, name: &str, bytes: &[u8]) -> bool {
        matches!(self.current.get(name), Ok(Some(found)) if found.as_slice() == bytes)
    }
}

impl SecretStore for RenamedSecrets {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError> {
        if let Some(secret) = self.current.get(name)? {
            return Ok(Some(secret));
        }
        let Some(secret) = self.former.get(name)? else {
            return Ok(None);
        };
        if self.current.set(name, &secret).is_ok() && self.holds(name, &secret) {
            let _ = self.former.delete(name);
        }
        Ok(Some(secret))
    }

    fn set(&self, name: &str, bytes: &[u8]) -> Result<(), KeyError> {
        self.current.set(name, bytes)?;
        if self.holds(name, bytes) {
            let _ = self.former.delete(name);
        }
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), KeyError> {
        self.current.delete(name)?;
        self.former.delete(name)
    }

    fn describe(&self) -> String {
        self.current.describe()
    }
}

/// `current` over the store `former` gives for the product's former name; `current` alone while
/// the names are the same.
fn with_former(
    current: Box<dyn SecretStore>,
    former: impl FnOnce() -> Result<Box<dyn SecretStore>, KeyError>,
) -> Result<Box<dyn SecretStore>, KeyError> {
    if FORMER_KEYCHAIN_SERVICE == KEYCHAIN_SERVICE && FORMER_APPLICATION == APPLICATION {
        Ok(current)
    } else {
        Ok(Box::new(RenamedSecrets::new(current, former()?)))
    }
}

/// The system keychain through `keyring` (macOS, Windows), under `service`.
struct SystemKeychain {
    service: &'static str,
}

impl SystemKeychain {
    /// Today's service, finding the secrets of the former one.
    fn renamed() -> Result<Box<dyn SecretStore>, KeyError> {
        with_former(
            Box::new(Self {
                service: KEYCHAIN_SERVICE,
            }),
            || {
                Ok(Box::new(Self {
                    service: FORMER_KEYCHAIN_SERVICE,
                }))
            },
        )
    }

    fn entry(&self, name: &str) -> Result<keyring::Entry, KeyError> {
        keyring::Entry::new(self.service, name)
            .map_err(|e| KeyError(format!("the system keychain is not available: {e}")))
    }
}

impl SecretStore for SystemKeychain {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError> {
        match self.entry(name)?.get_secret() {
            Ok(v) => Ok(Some(Zeroizing::new(v))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(KeyError(format!(
                "ferris-idea: refusing to start: the system keychain cannot be read ({e}); unlock it \
                 and try again"
            ))),
        }
    }

    fn set(&self, name: &str, bytes: &[u8]) -> Result<(), KeyError> {
        self.entry(name)?
            .set_secret(bytes)
            .map_err(|e| KeyError(format!("the system keychain refused the key: {e}")))
    }

    fn delete(&self, name: &str) -> Result<(), KeyError> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(KeyError(format!("the system keychain refused: {e}"))),
        }
    }

    fn describe(&self) -> String {
        "key stored in the system keychain".into()
    }
}

/// Where a private key is held.
enum Backing {
    /// The checked file store; the text says why it is used.
    File(&'static str),
    Secrets(Box<dyn SecretStore>),
}

/// How long a revocation waits for its line in the audit log before it goes on.
const LOG_WAIT: std::time::Duration = std::time::Duration::from_millis(250);
/// How long whoever revoked then waits for the line; longer than the wait for the log's lock.
const LOG_LIMIT: std::time::Duration = std::time::Duration::from_secs(4);
/// How long a change that only gives rights waits for its line; without it, it does not happen.
const GIVE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// What a store of guests keeps instead of files (`SPEC-0323` v29 behaviour 109).
struct Memory {
    /// The texts of the files a store on the disk has, by path.
    texts: Mutex<HashMap<PathBuf, String>>,
    /// One change at a time.
    changing: Mutex<()>,
    /// The computer's own store: its switch turns remote access off here too.
    switch: Box<Store>,
}

impl Memory {
    fn texts(&self) -> MutexGuard<'_, HashMap<PathBuf, String>> {
        self.texts.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Secrets that end with the process.
#[derive(Default)]
struct MemorySecrets(Mutex<HashMap<String, Zeroizing<Vec<u8>>>>);

impl MemorySecrets {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Zeroizing<Vec<u8>>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SecretStore for MemorySecrets {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError> {
        Ok(self.all().get(name).cloned())
    }

    fn set(&self, name: &str, bytes: &[u8]) -> Result<(), KeyError> {
        let bytes = Zeroizing::new(bytes.to_vec());
        self.all().insert(name.to_owned(), bytes);
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), KeyError> {
        self.all().remove(name);
        Ok(())
    }

    fn describe(&self) -> String {
        "key kept in memory until the sharing ends".into()
    }
}

/// Held while a list changes.
enum Held<'a> {
    File(#[allow(dead_code)] ferris_idea_core::file_lock::Held),
    Memory(#[allow(dead_code)] MutexGuard<'a, ()>),
}

/// The keys of one side, and its list of paired peers.
pub struct Store {
    side: Side,
    dir: PathBuf,
    backing: Backing,
    /// The folder and list are checked and written like the file store's (`ADR-0025` §3a).
    #[cfg_attr(not(unix), allow(dead_code))]
    checked: bool,
    /// Nothing of the store is on the disk.
    memory: Option<Memory>,
}

/// Whether this machine must use the system keychain (`ADR-0025` §3a).
pub fn keychain_required() -> bool {
    cfg!(any(target_os = "macos", windows))
}

/// Debug builds on macOS and Linux keep keys in the file store, however they are started, so a
/// test never reaches the keychain or Secret Service of the person running it: the test suites
/// start real backends and windows through [`Store::open`]. On macOS every rebuilt program also
/// has a new ad-hoc signature, so the keychain would ask for the password each time. Release
/// builds always use the keychain or Secret Service (`ADR-0025` §3a). The Secret Service code is
/// tested against a private session bus through [`Store::open_secret_service`].
const DEBUG_BUILD_KEEPS_KEYS_IN_FILES: bool = cfg!(all(
    debug_assertions,
    any(target_os = "macos", target_os = "linux")
));

const BECAUSE_NO_KEYCHAIN: &str = "no keychain on this host";
const BECAUSE_CHOSEN: &str = "file store chosen with --key-file or FERRIS_IDEA_KEY_FILE";
const BECAUSE_KEPT: &str = "kept from before; delete it and pair again to move to the keychain";
const BECAUSE_ONLY_READ: &str = "only the list is read, no key";
const BECAUSE_DEBUG: &str = "debug build: never the system keychain";

/// Whether a session bus exists, so a keychain service might (`SPEC-0321` behaviour 20).
pub fn has_session_bus() -> bool {
    std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
}

/// The paired devices as the list in `dir` names them, for a page that only shows them
/// (`SPEC-0388` behaviour 62a): no key store is opened, so neither the keychain nor the Secret
/// Service is asked, and nothing is made or written. The list is read as [`Store::open`] reads it.
pub fn listed_devices(dir: &Path) -> Result<Vec<Device>, KeyError> {
    Store {
        side: Side::Serve,
        dir: dir.to_path_buf(),
        backing: Backing::File(BECAUSE_ONLY_READ),
        checked: !keychain_required(),
        memory: None,
    }
    .devices()
}

/// One look of the running listener at the list ([`Store::look`]).
pub(crate) struct Look {
    pub access_off: bool,
    pub devices: Vec<Device>,
    pub revoked: BTreeSet<String>,
}

impl Store {
    /// The store of `side` in `dir` (normally `<settings>/remote`): the system keychain on macOS
    /// and Windows; on Linux with a session bus the Secret Service; else the checked file store.
    /// `allow_file` is the user's explicit choice of the file store on a machine with a session
    /// bus. A key file that already exists is kept, so the host keeps its identity. Every check
    /// runs here, before anything listens; a Secret Service that cannot be reached or is locked
    /// refuses the start instead of falling back to a file.
    pub fn open(side: Side, dir: &Path, allow_file: bool) -> Result<Self, KeyError> {
        if DEBUG_BUILD_KEEPS_KEYS_IN_FILES {
            return Self::open_file_because(side, dir, BECAUSE_DEBUG);
        }
        if keychain_required() {
            return Self::open_with(side, dir, SystemKeychain::renamed()?);
        }
        if !has_session_bus() {
            return Self::open_file_because(side, dir, BECAUSE_NO_KEYCHAIN);
        }
        if allow_file {
            return Self::open_file_because(side, dir, BECAUSE_CHOSEN);
        }
        if std::fs::symlink_metadata(dir.join(side.key_name())).is_ok() {
            // Checked like any key file; a link or open mode still refuses the start.
            return Self::open_file_because(side, dir, BECAUSE_KEPT);
        }
        Self::open_secret_service(side, dir)
    }

    /// The Secret Service on the session bus (`SPEC-0321` behaviour 20), over an encrypted
    /// Secret Service session only. Refused when the bus or the service cannot be reached or the
    /// default keyring is locked.
    #[cfg(target_os = "linux")]
    pub fn open_secret_service(side: Side, dir: &Path) -> Result<Self, KeyError> {
        let key_file = dir.join(side.key_name());
        let connect = |application, service| {
            secret_service::SecretService::connect(&key_file, application, service)
                .map(|s| Box::new(s) as Box<dyn SecretStore>)
        };
        let secrets = with_former(connect(APPLICATION, KEYCHAIN_SERVICE)?, || {
            connect(FORMER_APPLICATION, FORMER_KEYCHAIN_SERVICE)
        })?;
        Self::open_with_checked_dir(side, dir, secrets)
    }

    /// This build has no Secret Service support (only Linux has it).
    #[cfg(not(target_os = "linux"))]
    pub fn open_secret_service(side: Side, dir: &Path) -> Result<Self, KeyError> {
        Err(KeyError(format!(
            "ferris-idea: refusing to start: this machine has a session bus, so a keychain may \
             exist, but this build has no Secret Service support. Run `ferris-idea serve` with \
             --key-file (the window: FERRIS_IDEA_KEY_FILE=1) to keep the key in the file {} \
             (mode 0600) instead.",
            dir.join(side.key_name()).display()
        )))
    }

    /// A store whose private key and pins live in `secrets`; the list of peers stays in `dir`.
    pub fn open_with(
        side: Side,
        dir: &Path,
        secrets: Box<dyn SecretStore>,
    ) -> Result<Self, KeyError> {
        std::fs::create_dir_all(dir).map_err(|e| KeyError(format!("{}: {e}", dir.display())))?;
        Ok(Self {
            side,
            dir: dir.to_path_buf(),
            backing: Backing::Secrets(secrets),
            checked: false,
            memory: None,
        })
    }

    /// As [`Self::open_with`], with the folder created 0700 and checked like the file store's:
    /// the list holds the rights.
    #[cfg(target_os = "linux")]
    fn open_with_checked_dir(
        side: Side,
        dir: &Path,
        secrets: Box<dyn SecretStore>,
    ) -> Result<Self, KeyError> {
        unix_files::prepare_dir(dir)?;
        unix_files::check_if_present(&dir.join(side.list_name()), 0)?;
        Ok(Self {
            side,
            dir: dir.to_path_buf(),
            backing: Backing::Secrets(secrets),
            checked: true,
            memory: None,
        })
    }

    /// A new, empty store for the guests of one sharing (`SPEC-0323` v29 behaviour 109): a key pair of
    /// its own and a list, both in memory only and gone with the store. `own` is the computer's own
    /// store: its log takes the lines, and switching remote access off there ends the sharing too.
    pub fn for_guests(own: Store) -> Self {
        Self {
            side: own.side,
            dir: own.dir.clone(),
            backing: Backing::Secrets(Box::<MemorySecrets>::default()),
            checked: false,
            memory: Some(Memory {
                texts: Mutex::default(),
                changing: Mutex::default(),
                switch: Box::new(own),
            }),
        }
    }

    /// Takes a guest off the list without a revocation: its key opens nothing any more, and a new code
    /// may let the device in again. `false` when it was not on the list. Its sessions are the caller's.
    pub fn forget_device(&self, fp: &str) -> Result<bool, KeyError> {
        let known = self.update(|list| {
            let before = list.devices.len();
            list.devices.retain(|d| d.fingerprint != fp);
            Ok(list.devices.len() < before)
        })?;
        if let Some(secrets) = self.secrets() {
            secrets.delete(&Self::pin_name(fp))?;
        }
        Ok(known)
    }

    /// The checked file store (`ADR-0025` §3a), for hosts without a keychain and for tests.
    pub fn open_file(side: Side, dir: &Path) -> Result<Self, KeyError> {
        Self::open_file_because(side, dir, BECAUSE_NO_KEYCHAIN)
    }

    #[cfg(unix)]
    fn open_file_because(side: Side, dir: &Path, why: &'static str) -> Result<Self, KeyError> {
        unix_files::prepare_dir(dir)?;
        unix_files::check_if_present(&dir.join(side.key_name()), 32)?;
        unix_files::check_if_present(&dir.join(side.list_name()), 0)?;
        Ok(Self {
            side,
            dir: dir.to_path_buf(),
            backing: Backing::File(why),
            checked: true,
            memory: None,
        })
    }

    /// The file store is not offered on this system (`ADR-0025` §3a).
    #[cfg(not(unix))]
    fn open_file_because(_side: Side, dir: &Path, _why: &'static str) -> Result<Self, KeyError> {
        Err(KeyError(format!(
            "{}: the file store is only offered on Unix systems",
            dir.display()
        )))
    }

    /// Where the list lives.
    pub fn list_path(&self) -> PathBuf {
        self.dir.join(self.side.list_name())
    }

    /// A line for the start message: where the key is stored.
    pub fn describe(&self) -> String {
        match &self.backing {
            Backing::File(why) => format!(
                "key stored in file {} ({why})",
                self.dir.join(self.side.key_name()).display()
            ),
            Backing::Secrets(s) => s.describe(),
        }
    }

    /// The keychain service, unless the file store is used.
    fn secrets(&self) -> Option<&dyn SecretStore> {
        match &self.backing {
            Backing::File(_) => None,
            Backing::Secrets(s) => Some(s.as_ref()),
        }
    }

    /// The installation's static key, created on first use.
    pub fn identity(&self) -> Result<Identity, KeyError> {
        if let Some(id) = self.stored_identity()? {
            return Ok(id);
        }
        // Two processes starting for the first time agree on one key: the second finds it.
        let _held = self.lock(&self.dir.join(self.side.key_name()))?;
        if let Some(id) = self.stored_identity()? {
            return Ok(id);
        }
        self.new_identity()
    }

    /// The installation's static key, when there is one.
    fn stored_identity(&self) -> Result<Option<Identity>, KeyError> {
        let Some(secrets) = self.secrets() else {
            return self.file_identity();
        };
        let name = self.side.key_name();
        if let Some(v) = secrets.get(name)? {
            if v.len() == 64 {
                return Identity::from_bytes(&v[..32], &v[32..])
                    .map(Some)
                    .ok_or_else(|| KeyError("the key in the system keychain is damaged".into()));
            }
            return Err(KeyError(
                "the key in the system keychain has the wrong length".into(),
            ));
        }
        Ok(None)
    }

    /// Makes and stores the static key.
    fn new_identity(&self) -> Result<Identity, KeyError> {
        let id =
            Identity::generate().map_err(|e| KeyError(format!("no key could be made: {e}")))?;
        let Some(secrets) = self.secrets() else {
            self.create_key_file(&id)?;
            return Ok(id);
        };
        let mut blob = Zeroizing::new(Vec::with_capacity(64));
        blob.extend_from_slice(&id.public);
        blob.extend_from_slice(id.private.as_ref());
        secrets.set(self.side.key_name(), &blob)?;
        Ok(id)
    }

    #[cfg(unix)]
    fn file_identity(&self) -> Result<Option<Identity>, KeyError> {
        let path = self.dir.join(self.side.key_name());
        if let Some(text) = unix_files::read_checked(&path, 32)? {
            let text = Zeroizing::new(text);
            let parsed: toml::Value = toml::from_str(&text).map_err(|_| {
                KeyError(format!(
                    "ferris-idea: refusing to start: the key file {} is damaged; delete it to create \
                     a new key (paired devices must pair again).",
                    path.display()
                ))
            })?;
            let bad = || {
                KeyError(format!(
                    "ferris-idea: refusing to start: the key file {} has the wrong kind or length; \
                     delete it to create a new key (paired devices must pair again).",
                    path.display()
                ))
            };
            if parsed.get("kind").and_then(toml::Value::as_str) != Some(KEY_KIND) {
                return Err(bad());
            }
            let private = parsed
                .get("key")
                .and_then(toml::Value::as_str)
                .and_then(unhex32)
                .ok_or_else(bad)?;
            let public = parsed
                .get("public")
                .and_then(toml::Value::as_str)
                .and_then(unhex32)
                .ok_or_else(bad)?;
            return Identity::from_bytes(&public, &private)
                .map(Some)
                .ok_or_else(bad);
        }
        Ok(None)
    }

    #[cfg(unix)]
    fn create_key_file(&self, id: &Identity) -> Result<(), KeyError> {
        let body = Zeroizing::new(format!(
            "kind = \"{KEY_KIND}\"\nformat = {FORMAT}\npublic = \"{}\"\nkey = \"{}\"\n",
            hex(&id.public),
            hex(id.private.as_ref())
        ));
        unix_files::write_private(&self.dir.join(self.side.key_name()), body.as_bytes())
    }

    #[cfg(not(unix))]
    fn file_identity(&self) -> Result<Option<Identity>, KeyError> {
        Err(KeyError("the file store is only offered on Unix".into()))
    }

    #[cfg(not(unix))]
    fn create_key_file(&self, _id: &Identity) -> Result<(), KeyError> {
        Err(KeyError("the file store is only offered on Unix".into()))
    }

    /// The lock for a change of `file`, one of this store's.
    fn lock(&self, file: &Path) -> Result<Held<'_>, KeyError> {
        if let Some(m) = &self.memory {
            let held = m.changing.lock().unwrap_or_else(|e| e.into_inner());
            return Ok(Held::Memory(held));
        }
        (ferris_idea_core::file_lock::beside(file).map(Held::File)).map_err(KeyError)
    }

    /// The text of `path`, checked like the key file where the store is; `None` only when there
    /// is no such file. Any other failure is an error, never an empty list.
    fn read_text(&self, path: &Path) -> Result<Option<String>, KeyError> {
        if let Some(m) = &self.memory {
            return Ok(m.texts().get(path).cloned());
        }
        #[cfg(unix)]
        if self.checked {
            return unix_files::read_checked(path, 0);
        }
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(KeyError(format!("{}: {e}", path.display()))),
        }
    }

    /// The list as it counts: the file with the revocations and the switch-off recorded beside it
    /// ([`Self::revoked_path`], [`Self::off_path`]), which hold whatever the file says.
    fn load(&self) -> Result<List, KeyError> {
        self.with_records(self.load_file()?)
    }

    fn with_records(&self, mut list: List) -> Result<List, KeyError> {
        list.revoked.extend(self.recorded_revoked()?);
        let revoked = &list.revoked;
        list.devices.retain(|d| !revoked.contains(&d.fingerprint));
        list.access_off |= match &self.memory {
            Some(m) => m.switch.access_off()?,
            None => self.read_text(&self.off_path())?.is_some(),
        };
        Ok(list)
    }

    /// The list file alone.
    fn load_file(&self) -> Result<List, KeyError> {
        let path = self.list_path();
        let Some(text) = self.read_text(&path)? else {
            return Ok(List {
                kind: LIST_KIND.into(),
                format: FORMAT,
                ..List::default()
            });
        };
        let list: List = toml::from_str(&text).map_err(|e| {
            KeyError(format!(
                "ferris-idea: refusing to start: {} is damaged: {e}",
                path.display()
            ))
        })?;
        if list.kind != LIST_KIND {
            return Err(KeyError(format!(
                "ferris-idea: refusing to start: {} is not a list of paired keys",
                path.display()
            )));
        }
        Ok(list)
    }

    /// Changes the list: read afresh, changed and written under the lock between processes, so
    /// that no process writes back what another one took away (`SPEC-0321` v13 behaviour 19).
    /// Every change goes through here. Without the lock or a readable list nothing is changed.
    /// `change` calls no keychain: it may wait for a person, and the lock with it.
    fn update<T>(
        &self,
        change: impl FnOnce(&mut List) -> Result<T, KeyError>,
    ) -> Result<T, KeyError> {
        let _held = self.lock(&self.list_path()).map_err(|KeyError(e)| {
            KeyError(format!(
                "nothing was changed: {e}. Revoking a device and switching remote access off work \
                 all the same."
            ))
        })?;
        let file = self.load_file()?;
        let mut list = self.with_records(file.clone())?;
        let out = change(&mut list)?;
        if list != file {
            self.save(&list)?;
        }
        Ok(out)
    }

    fn save(&self, list: &List) -> Result<(), KeyError> {
        let mut body = list.clone();
        body.kind = LIST_KIND.into();
        body.format = FORMAT;
        let text = toml::to_string(&body).map_err(|e| KeyError(e.to_string()))?;
        // Synced before the rename and the folder after it: a device is reported as stored only
        // once a crash cannot lose it (`SPEC-0321` behaviour 17).
        self.write(&self.list_path(), &text)
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), KeyError> {
        if let Some(m) = &self.memory {
            m.texts().insert(path.to_path_buf(), text.to_owned());
            return Ok(());
        }
        write_private(path, text.as_bytes())
    }

    /// The record of revocations beside the list: one fingerprint per line, only ever appended to,
    /// so a revocation needs no lock and no process can take it back with an old list.
    fn revoked_path(&self) -> PathBuf {
        self.list_path().with_extension("revoked")
    }

    fn recorded_revoked(&self) -> Result<BTreeSet<String>, KeyError> {
        let text = self.read_text(&self.revoked_path())?.unwrap_or_default();
        Ok(text
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// The folder of the list, the records beside it and the audit log.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    fn record_revoked(&self, fp: &str) -> Result<(), KeyError> {
        if self.recorded_revoked()?.contains(fp) {
            return Ok(());
        }
        // The line break before it ends a line a crash left unfinished.
        self.append(&self.revoked_path(), &format!("\n{fp}\n"))
    }

    /// Exists while remote access was switched off and the list could not be changed to say so.
    fn off_path(&self) -> PathBuf {
        self.list_path().with_extension("off")
    }

    /// Appends `text` to the owner-only file `path` and syncs it.
    fn append(&self, path: &Path, text: &str) -> Result<(), KeyError> {
        use std::io::Write;
        if let Some(m) = &self.memory {
            m.texts()
                .entry(path.to_path_buf())
                .or_default()
                .push_str(text);
            return Ok(());
        }
        let mut options = std::fs::OpenOptions::new();
        ferris_idea_core::private_fs::open(path, options.append(true).create(true))
            .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
            .map_err(|e| KeyError(format!("{}: {e}", path.display())))?;
        #[cfg(unix)]
        if let Ok(d) = std::fs::File::open(&self.dir) {
            let _ = d.sync_all();
        }
        Ok(())
    }

    fn pin_name(fp: &str) -> String {
        format!("peer-{fp}")
    }

    fn store_public(&self, fp: &str, public: &[u8; 32]) -> Result<String, KeyError> {
        if let Some(secrets) = self.secrets() {
            secrets.set(&Self::pin_name(fp), public)?;
            return Ok(String::new());
        }
        Ok(hex(public))
    }

    /// The paired devices (serving side).
    pub fn devices(&self) -> Result<Vec<Device>, KeyError> {
        Ok(self.load()?.devices)
    }

    /// The devices, the revoked fingerprints and whether remote access is off, in one read, so
    /// that a look at the list sees one state of it.
    pub(crate) fn look(&self) -> Result<Look, KeyError> {
        let list = self.load()?;
        Ok(Look {
            access_off: list.access_off,
            devices: list.devices,
            revoked: list.revoked,
        })
    }

    /// Whether `fp` has been revoked.
    pub fn is_revoked(&self, fp: &str) -> Result<bool, KeyError> {
        Ok(self.load()?.revoked.contains(fp))
    }

    /// The revoked fingerprints.
    pub fn revoked(&self) -> Result<BTreeSet<String>, KeyError> {
        Ok(self.load()?.revoked)
    }

    /// The device with this static key, when paired and not revoked.
    pub fn device_for(&self, public: &[u8; 32]) -> Result<Option<Device>, KeyError> {
        let fp = fingerprint(public);
        let list = self.load()?;
        if list.revoked.contains(&fp) {
            return Ok(None);
        }
        let Some(d) = list.devices.iter().find(|d| d.fingerprint == fp) else {
            return Ok(None);
        };
        let stored = if let Some(secrets) = self.secrets() {
            secrets
                .get(&Self::pin_name(&fp))?
                .and_then(|v| <[u8; 32]>::try_from(v.as_slice()).ok())
        } else {
            unhex32(&d.public)
        };
        Ok((stored == Some(*public)).then(|| d.clone()))
    }

    /// Stores a device after both sides confirmed. A revoked key cannot be stored again.
    pub fn add_device(
        &self,
        public: &[u8; 32],
        name: &str,
        rights: &[String],
    ) -> Result<(), KeyError> {
        self.add_device_with(public, name, rights, None)
    }

    /// [`Self::add_device`] with the device's workspace grants (`SPEC-0364` behaviour 13).
    pub fn add_device_with(
        &self,
        public: &[u8; 32],
        name: &str,
        rights: &[String],
        workspaces: Option<Vec<WorkspaceGrant>>,
    ) -> Result<(), KeyError> {
        let fp = fingerprint(public);
        let refused = || KeyError(format!("device {fp} was revoked"));
        if self.is_revoked(&fp)? {
            return Err(refused());
        }
        let hexed = self.store_public(&fp, public)?;
        let added = self.update(|list| {
            // Again under the lock: it may have been revoked while it was pairing.
            if list.revoked.contains(&fp) {
                return Ok(false);
            }
            list.devices.retain(|d| d.fingerprint != fp);
            list.devices.push(Device {
                name: name.to_owned(),
                fingerprint: fp.clone(),
                public: hexed,
                rights: rights.to_vec(),
                paired_on: now(),
                workspaces,
            });
            Ok(true)
        })?;
        if !added {
            if let Some(secrets) = self.secrets() {
                let _ = secrets.delete(&Self::pin_name(&fp));
            }
            return Err(refused());
        }
        Ok(())
    }

    /// Revokes a device: its key is removed and its fingerprint is remembered. The revocation is
    /// recorded first, without the lock, and holds from then on: a process that hangs with the
    /// lock cannot keep the device connected (`SPEC-0321` v13 behaviour 19). The audit log says
    /// before that who revoked it (`by`), once; a log that hangs does not hold it up (v14).
    pub fn revoke(&self, fp: &str, by: &str) -> Result<bool, KeyError> {
        use crate::audit;
        let logged = (!self.is_revoked(fp).unwrap_or(false)).then(|| {
            let (tx, done) = std::sync::mpsc::channel();
            let (dir, fp, by) = (self.dir.clone(), fp.to_owned(), by.to_owned());
            std::thread::spawn(move || {
                let _ = tx.send(audit::record_revoked(&dir, &fp, &by).map_err(|e| e.to_string()));
            });
            (done.recv_timeout(LOG_WAIT), done)
        });
        let revoked = self.revoke_now(fp);
        let Some((first, done)) = logged else {
            return revoked;
        };
        let written = first
            .or_else(|_| done.recv_timeout(LOG_LIMIT))
            .unwrap_or_else(|_| Err("the log does not answer".to_owned()));
        if revoked.is_err() && !self.is_revoked(fp).unwrap_or(false) {
            let _ = audit::record_revoke_failed(&self.dir, fp, by);
        }
        let known = revoked?;
        written
            .map(|()| known)
            .map_err(|e| KeyError(format!("{fp} is revoked, but the log does not say so: {e}")))
    }

    fn revoke_now(&self, fp: &str) -> Result<bool, KeyError> {
        let listed = |l: &List| l.devices.iter().any(|d| d.fingerprint == fp);
        let known = self.load_file().is_ok_and(|l| listed(&l));
        let recorded = self.record_revoked(fp);
        let changed = self.update(|list| {
            list.devices.retain(|d| d.fingerprint != fp);
            list.revoked.insert(fp.to_owned());
            Ok(())
        });
        if changed.is_err() {
            recorded?;
        }
        if let Some(secrets) = self.secrets() {
            secrets.delete(&Self::pin_name(fp)).map_err(|e| {
                KeyError(format!(
                    "{fp} is revoked, but its key could not be removed: {e}"
                ))
            })?;
        }
        Ok(known)
    }

    /// Where the times of the devices' last connections are kept (`SPEC-0376` behaviour 11).
    fn seen_path(&self) -> PathBuf {
        self.dir.join(SEEN_FILE)
    }

    /// Records that the device `fp` connected now (`SPEC-0376` behaviour 11). The time goes to a
    /// file of its own beside the list, so a connection never rewrites the list of keys and
    /// rights: a narrowing or a revocation made at the same moment cannot be lost to it.
    pub fn mark_seen(&self, fp: &str) -> Result<(), KeyError> {
        static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let mut seen = self.last_seen();
        seen.insert(fp.to_owned(), now());
        let text = toml::to_string(&Seen { seen }).map_err(|e| KeyError(e.to_string()))?;
        self.write(&self.seen_path(), &text)
    }

    /// When each device last connected, as Unix time by fingerprint; empty when nothing was
    /// recorded or the file cannot be read (it only informs the device list).
    pub fn last_seen(&self) -> std::collections::BTreeMap<String, u64> {
        let text = match &self.memory {
            Some(m) => m.texts().get(&self.seen_path()).cloned(),
            None => std::fs::read_to_string(self.seen_path()).ok(),
        };
        text.and_then(|t| toml::from_str::<Seen>(&t).ok())
            .map(|s| s.seen)
            .unwrap_or_default()
    }

    /// Replaces a device's rights (`SPEC-0324` behaviour 8); `false` when it is not paired. For
    /// a full list a person states; a change of some rights is [`Self::change_rights`].
    pub fn set_rights(&self, fp: &str, rights: &[String], by: &str) -> Result<bool, KeyError> {
        self.change_rights(fp, by, |_| Ok(rights.to_vec()))
            .map(|kept| kept.is_some())
    }

    /// Changes a device's rights from those it has now, so that a right taken away meanwhile does
    /// not come back with an older view of the list; the new rights, or `None` when it is not
    /// paired. The audit log says before that who changed what (`by`), once; without that line
    /// rights are only taken away, never given, and the caller gets an error that says so
    /// (`SPEC-0321` v15 behaviour 19).
    pub fn change_rights(
        &self,
        fp: &str,
        by: &str,
        change: impl FnOnce(&[String]) -> Result<Vec<String>, KeyError>,
    ) -> Result<Option<Vec<String>>, KeyError> {
        use crate::audit::{RightsChange, RightsLine, record_rights_failed};
        let mut line = None;
        let done = self.update(|list| {
            let Some(d) = list.devices.iter_mut().find(|d| d.fingerprint == fp) else {
                return Ok(None);
            };
            let after = change(&d.rights)?;
            let mut c = RightsChange {
                fp: fp.to_owned(),
                by: by.to_owned(),
                before: d.rights.clone(),
                without_line: after.clone(),
                after,
            };
            c.without_line.retain(|r| c.before.contains(r));
            let takes = c.before.iter().any(|r| !c.after.contains(r));
            if takes || c.after != c.without_line {
                let writing = RightsLine::write(&self.dir, &c);
                let written = writing.within(if takes { LOG_WAIT } else { GIVE_WAIT });
                d.rights = match &written {
                    Some(Ok(())) => c.after.clone(),
                    _ if takes => c.without_line.clone(),
                    failed => {
                        let why = match failed {
                            Some(Err(e)) => e,
                            _ => "it does not answer",
                        };
                        return Err(KeyError(format!(
                            "{fp} was given no right, as the log cannot say so: {why}"
                        )));
                    }
                };
                line = Some((c, writing, written));
            }
            // The same rights in another order change nothing.
            Ok(Some(d.rights.clone()))
        });
        let Some((c, writing, written)) = line else {
            return done;
        };
        let written = written.unwrap_or_else(|| writing.later(LOG_LIMIT));
        let rights = match done {
            Ok(rights) => rights,
            Err(e) => {
                // It may hold although saving it reported a failure.
                let holds = |d: &Device| d.fingerprint == fp && d.rights != c.before;
                if written.is_ok() && !self.devices().is_ok_and(|l| l.iter().any(holds)) {
                    let _ = record_rights_failed(&self.dir, &c, &c.before);
                }
                return Err(e);
            }
        };
        let given = rights.as_ref() == Some(&c.after);
        match written {
            Ok(()) if given => Ok(rights),
            Ok(()) => Err(KeyError(format!(
                "{fp} lost the rights taken away but was given none, as the log answered too late; \
                 try again"
            ))),
            Err(e) => Err(KeyError(format!(
                "{fp} lost the rights taken away{}, but the log does not say so: {e}",
                if given { "" } else { " and was given none" }
            ))),
        }
    }

    /// Adds or replaces the device's grant for `folder` (`SPEC-0364` behaviour 14); `false` when
    /// it is not paired. A device paired before grants gets its first explicit grant.
    pub fn grant_workspace(
        &self,
        fp: &str,
        folder: &str,
        rights: &[String],
    ) -> Result<bool, KeyError> {
        self.update(|list| {
            let Some(d) = list.devices.iter_mut().find(|d| d.fingerprint == fp) else {
                return Ok(false);
            };
            let grants = d.workspaces.get_or_insert_with(Vec::new);
            grants.retain(|g| g.folder != folder);
            grants.push(WorkspaceGrant {
                folder: folder.to_owned(),
                rights: rights.to_vec(),
            });
            Ok(true)
        })
    }

    /// Removes the device's grant for `folder`; `false` when it had none.
    pub fn revoke_workspace(&self, fp: &str, folder: &str) -> Result<bool, KeyError> {
        self.update(|list| {
            let Some(d) = list.devices.iter_mut().find(|d| d.fingerprint == fp) else {
                return Ok(false);
            };
            let grants = d.workspaces.get_or_insert_with(Vec::new);
            let before = grants.len();
            grants.retain(|g| g.folder != folder);
            Ok(grants.len() < before)
        })
    }

    /// Whether remote access was switched off (`SPEC-0324` behaviour 11).
    pub fn access_off(&self) -> Result<bool, KeyError> {
        Ok(self.load()?.access_off)
    }

    /// Switches remote access off or on again. Off holds at once, also while another process
    /// hangs with the lock.
    pub fn set_access_off(&self, off: bool) -> Result<(), KeyError> {
        if let Some(m) = &self.memory {
            return m.switch.set_access_off(off);
        }
        if self.access_off()? == off {
            return Ok(());
        }
        let mark = self.off_path();
        let unmark = || match std::fs::remove_file(&mark) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(KeyError(format!("{}: {e}", mark.display())))
            }
            _ => Ok(()),
        };
        let marked = if off {
            self.append(&mark, "off\n")
        } else {
            Ok(())
        };
        let changed = self.update(|list| {
            list.access_off = off;
            Ok(())
        });
        match changed {
            Ok(()) if off => {
                // The list says it now; a mark left behind says the same.
                let _ = unmark();
                Ok(())
            }
            Ok(()) => unmark(),
            // Again: a process that changed the list meanwhile may have removed the mark.
            Err(_) if off => marked.and_then(|()| self.append(&mark, "off\n")),
            Err(e) => Err(e),
        }
    }

    /// Copies the pin of `address` to `path`; `false` when `address` is not paired. The next
    /// handshake proves the key (`SPEC-0324` behaviour 7).
    pub fn add_path(&self, address: &str, path: &str) -> Result<bool, KeyError> {
        self.update(|list| {
            let Some(h) = list.hosts.iter().find(|h| h.address == address).cloned() else {
                return Ok(false);
            };
            list.hosts.retain(|x| x.address != path);
            list.hosts.push(PairedHost {
                address: path.to_owned(),
                ..h
            });
            Ok(true)
        })
    }

    /// The paired hosts (window side).
    pub fn hosts(&self) -> Result<Vec<PairedHost>, KeyError> {
        Ok(self.load()?.hosts)
    }

    /// The pinned key of `address`.
    pub fn host_key(&self, address: &str) -> Result<Option<[u8; 32]>, KeyError> {
        let list = self.load()?;
        let Some(h) = list.hosts.iter().find(|h| h.address == address) else {
            return Ok(None);
        };
        if let Some(secrets) = self.secrets() {
            return Ok(secrets
                .get(&Self::pin_name(&h.fingerprint))?
                .and_then(|v| <[u8; 32]>::try_from(v.as_slice()).ok()));
        }
        Ok(unhex32(&h.public))
    }

    /// Pins `public` for `address` after both sides confirmed.
    pub fn add_host(&self, address: &str, public: &[u8; 32]) -> Result<(), KeyError> {
        let fp = fingerprint(public);
        let hexed = self.store_public(&fp, public)?;
        self.update(|list| {
            list.hosts.retain(|h| h.address != address);
            list.hosts.push(PairedHost {
                address: address.to_owned(),
                fingerprint: fp,
                public: hexed,
                paired_on: now(),
            });
            Ok(())
        })
    }

    /// Removes the pin of `address`.
    pub fn forget_host(&self, address: &str) -> Result<bool, KeyError> {
        let gone = self.update(|list| {
            let at = list.hosts.iter().position(|h| h.address == address);
            Ok(at.map(|at| list.hosts.remove(at)))
        })?;
        if let (Some(h), Some(secrets)) = (&gone, self.secrets()) {
            secrets.delete(&Self::pin_name(&h.fingerprint))?;
        }
        Ok(gone.is_some())
    }
}

/// Replaces the file `path` with an owner-only one holding `bytes`, whole or not at all.
#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), KeyError> {
    unix_files::write_private(path, bytes)
}

/// Who may connect is decided by these files: only the user may change them.
#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), KeyError> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    ferris_idea_core::private_fs::create_new(&tmp)
        .and_then(|mut f| std::io::Write::write_all(&mut f, bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            KeyError(format!("{}: {e}", path.display()))
        })
}

#[cfg(target_os = "linux")]
mod secret_service {
    //! The Secret Service (freedesktop.org) on the session bus, through `oo7` over `zbus` in pure
    //! Rust (`SPEC-0321` behaviour 20). Only an encrypted Secret Service session is used, only the
    //! default collection. A locked keyring is asked to open; when that takes a prompt nobody may
    //! be there to answer, the start is refused instead of showing it.

    use std::collections::HashMap;
    use std::path::Path;

    use futures_lite::future::block_on;
    use oo7::dbus::{Collection, Item, Service};
    use oo7::zbus::{Connection, wire::OwnedObjectPath};
    use zeroize::Zeroizing;

    use super::{KeyError, SecretStore};

    pub struct SecretService {
        // Keeps the D-Bus connection and the encrypted session open for the collection.
        _service: Service,
        bus: Connection,
        collection: Collection,
        application: &'static str,
        service: &'static str,
    }

    fn refused(what: &str, key_file: &Path) -> KeyError {
        KeyError(format!(
            "ferris-idea: refusing to start: this machine has a session bus, but {what}. Unlock or \
             start the keyring (for example by logging in to the desktop) and try again, or run \
             `ferris-idea serve` with --key-file (the window: FERRIS_IDEA_KEY_FILE=1) to keep the key \
             in the file {} (mode 0600) instead.",
            key_file.display()
        ))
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

    fn locked() -> KeyError {
        KeyError(
            "ferris-idea: the default keyring of the Secret Service is locked; unlock it and try \
             again"
                .into(),
        )
    }

    impl SecretService {
        /// An error while the keyring is locked and does not open by itself.
        async fn ready(&self) -> Result<(), KeyError> {
            if opened(&self.bus, &self.collection).await.map_err(failed)? {
                Ok(())
            } else {
                Err(locked())
            }
        }

        fn attributes<'a>(&self, name: &'a str) -> HashMap<&'a str, &'a str> {
            HashMap::from([
                ("application", self.application),
                ("service", self.service),
                ("name", name),
            ])
        }

        /// The entries named `name`. An empty answer counts only from an open keyring: KeePassXC
        /// answers a search in a database locked since the start with an empty list, and
        /// "not there" would let a new key replace the paired one.
        async fn search(&self, name: &str) -> Result<Vec<Item>, KeyError> {
            self.ready().await?;
            let items = self
                .collection
                .search_items(&self.attributes(name))
                .await
                .map_err(failed)?;
            if items.is_empty() && self.collection.is_locked().await.map_err(failed)? {
                return Err(locked());
            }
            Ok(items)
        }

        /// Connects and checks the default collection; `key_file` is named in a refusal. Items
        /// carry `application` and `service` as attributes.
        pub fn connect(
            key_file: &Path,
            application: &'static str,
            service: &'static str,
        ) -> Result<Self, KeyError> {
            block_on(async {
                let unreachable = |e: oo7::dbus::Error| {
                    refused(
                        &format!(
                            "no Secret Service could be reached over an encrypted session ({e})"
                        ),
                        key_file,
                    )
                };
                let bus = session_bus().await.map_err(unreachable)?;
                let secret_service = Service::encrypted_with_connection(&bus)
                    .await
                    .map_err(unreachable)?;
                let collection = secret_service
                    .with_alias(Service::DEFAULT_COLLECTION)
                    .await
                    .map_err(|e| refused(&format!("the Secret Service failed ({e})"), key_file))?
                    .ok_or_else(|| {
                        refused("the Secret Service has no default keyring", key_file)
                    })?;
                let open = opened(&bus, &collection)
                    .await
                    .map_err(|e| refused(&format!("the Secret Service failed ({e})"), key_file))?;
                if !open {
                    return Err(refused(
                        "the default keyring of the Secret Service is locked",
                        key_file,
                    ));
                }
                Ok(Self {
                    _service: secret_service,
                    bus,
                    collection,
                    application,
                    service,
                })
            })
        }
    }

    fn failed(e: oo7::dbus::Error) -> KeyError {
        KeyError(format!(
            "ferris-idea: refusing to start: the Secret Service cannot be read ({e}); unlock the \
             keyring and try again"
        ))
    }

    impl SecretStore for SecretService {
        fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError> {
            block_on(async {
                let items = self.search(name).await?;
                let Some(item) = items.first() else {
                    return Ok(None);
                };
                let secret = item.secret().await.map_err(failed)?;
                Ok(Some(Zeroizing::new(secret.as_bytes().to_vec())))
            })
        }

        fn set(&self, name: &str, bytes: &[u8]) -> Result<(), KeyError> {
            block_on(async {
                self.ready().await?;
                self.collection
                    .create_item(
                        &format!("Ferris IDEA remote key ({name})"),
                        &self.attributes(name),
                        oo7::Secret::blob(bytes),
                        true,
                        None,
                    )
                    .await
                    .map(|_| ())
                    .map_err(|e| KeyError(format!("the Secret Service refused the key: {e}")))
            })
        }

        fn delete(&self, name: &str) -> Result<(), KeyError> {
            block_on(async {
                let items = self.search(name).await?;
                for item in items {
                    item.delete(None)
                        .await
                        .map_err(|e| KeyError(format!("the Secret Service refused: {e}")))?;
                }
                Ok(())
            })
        }

        fn describe(&self) -> String {
            "key stored in the Secret Service (default keyring)".into()
        }
    }
}

#[cfg(unix)]
pub(crate) mod unix_files {
    //! The file store's checks: open without following links, `fstat` on the open descriptor, no
    //! repairs (`ADR-0025` §3a).

    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt};
    use std::path::{Path, PathBuf};

    use super::KeyError;

    fn own_uid() -> u32 {
        nix::unistd::geteuid().as_raw()
    }

    fn refuse(what: String) -> KeyError {
        KeyError(format!("ferris-idea serve: refusing to start: {what}"))
    }

    fn describe_kind(meta: &std::fs::Metadata) -> &'static str {
        let t = meta.file_type();
        if t.is_dir() {
            "a folder"
        } else if t.is_symlink() {
            "a symbolic link"
        } else if t.is_fifo() {
            "a pipe"
        } else if t.is_socket() {
            "a socket"
        } else {
            "not a regular file"
        }
    }

    /// Creates the folder (0700) when missing, otherwise checks it; checks the parents up to the
    /// home folder (`StrictModes`).
    pub fn prepare_dir(dir: &Path) -> Result<(), KeyError> {
        match std::fs::symlink_metadata(dir) {
            Err(_) => {
                if let Some(parent) = dir.parent() {
                    std::fs::DirBuilder::new()
                        .recursive(true)
                        .mode(0o700)
                        .create(parent)
                        .map_err(|e| KeyError(format!("{}: {e}", parent.display())))?;
                }
                std::fs::DirBuilder::new()
                    .mode(0o700)
                    .create(dir)
                    .map_err(|e| KeyError(format!("{}: {e}", dir.display())))?;
            }
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(refuse(format!(
                        "the folder {} is a symbolic link; refusing to follow it.",
                        dir.display()
                    )));
                }
                if !meta.is_dir() {
                    return Err(refuse(format!("{} is not a folder.", dir.display())));
                }
            }
        }
        let f = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
            .open(dir)
            .map_err(|e| refuse(format!("the folder {}: {e}", dir.display())))?;
        let meta = f
            .metadata()
            .map_err(|e| refuse(format!("the folder {}: {e}", dir.display())))?;
        if meta.uid() != own_uid() {
            return Err(refuse(format!(
                "the folder {} is owned by uid {}, not by you (uid {}). Check where it came from.",
                dir.display(),
                meta.uid(),
                own_uid()
            )));
        }
        if meta.mode() & 0o077 != 0 {
            return Err(refuse(format!(
                "the folder {} can be read or written by group or others (mode {:04o}); run: chmod 700 {}",
                dir.display(),
                meta.mode() & 0o777,
                dir.display()
            )));
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        for parent in dir.ancestors().skip(1) {
            if Some(parent) == home.as_deref() || parent == Path::new("/") {
                break;
            }
            let Ok(m) = std::fs::metadata(parent) else {
                continue;
            };
            if m.mode() & 0o022 != 0 && m.mode() & 0o1000 == 0 {
                return Err(refuse(format!(
                    "the folder {} can be written by group or others (mode {:04o}), so the key \
                     folder could be replaced; run: chmod go-w {}",
                    parent.display(),
                    m.mode() & 0o777,
                    parent.display()
                )));
            }
        }
        Ok(())
    }

    fn open_checked(path: &Path, min_len: u64) -> Result<Option<File>, KeyError> {
        let file = match File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.raw_os_error() == Some(libc::ELOOP) => {
                return Err(refuse(format!(
                    "the key file {} is a symbolic link; refusing to follow it.",
                    path.display()
                )));
            }
            Err(e) => {
                return Err(refuse(format!("the key file {}: {e}", path.display())));
            }
        };
        let meta = file
            .metadata()
            .map_err(|e| refuse(format!("the key file {}: {e}", path.display())))?;
        if !meta.is_file() {
            return Err(refuse(format!(
                "the key file {} is {}; refusing to use it.",
                path.display(),
                describe_kind(&meta)
            )));
        }
        if meta.uid() != own_uid() {
            return Err(refuse(format!(
                "the key file {} is owned by uid {}, not by you (uid {}). Check where it came \
                 from; delete it to create a new key (paired devices must pair again).",
                path.display(),
                meta.uid(),
                own_uid()
            )));
        }
        if meta.mode() & 0o077 != 0 {
            return Err(refuse(format!(
                "the key file {} can be read by group or others (mode {:04o}). If someone else \
                 may have read it, delete it and pair your devices again; otherwise run: chmod \
                 600 {}",
                path.display(),
                meta.mode() & 0o777,
                path.display()
            )));
        }
        if meta.len() < min_len {
            return Err(refuse(format!(
                "the key file {} has the wrong length; delete it to create a new key (paired \
                 devices must pair again).",
                path.display()
            )));
        }
        Ok(Some(file))
    }

    pub fn check_if_present(path: &Path, min_len: u64) -> Result<(), KeyError> {
        open_checked(path, min_len).map(|_| ())
    }

    pub fn read_checked(path: &Path, min_len: u64) -> Result<Option<String>, KeyError> {
        let Some(mut file) = open_checked(path, min_len)? else {
            return Ok(None);
        };
        let mut text = String::new();
        file.read_to_string(&mut text)
            .map_err(|e| refuse(format!("the key file {}: {e}", path.display())))?;
        Ok(Some(text))
    }

    /// Writes `path` whole or not at all, mode 0600, synced; callers take turns.
    pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), KeyError> {
        let parent = path.parent().unwrap_or(Path::new("."));
        let tmp = parent.join(format!(
            ".{}.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("ferris-idea"),
            std::process::id()
        ));
        // Left by a process that ended in between and had the same number.
        let _ = std::fs::remove_file(&tmp);
        let mut f = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&tmp)
            .map_err(|e| KeyError(format!("{}: {e}", tmp.display())))?;
        let done = f
            .write_all(bytes)
            .and_then(|()| f.sync_all())
            .and_then(|()| std::fs::rename(&tmp, path));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done.map_err(|e| KeyError(format!("{}: {e}", path.display())))?;
        if let Ok(d) = File::open(parent) {
            let _ = d.sync_all();
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn root() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("remote");
        std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        (t, dir)
    }

    /// SPEC-0376 behaviour 11: a connection's time goes to its own private file, never into the
    /// list, so a revocation made at the same time stays.
    #[test]
    fn the_last_connection_is_kept_beside_the_list() {
        let (_t, dir) = root();
        let store = Store::open(Side::Serve, &dir, false).unwrap();
        store.identity().unwrap();
        store
            .add_device(&[9; 32], "phone", &["view".into()])
            .unwrap();
        let fp = fingerprint(&[9; 32]);
        assert!(store.last_seen().is_empty());
        let list = std::fs::read(store.list_path()).unwrap();
        store.mark_seen(&fp).unwrap();
        assert_eq!(std::fs::read(store.list_path()).unwrap(), list);
        let seen = store.last_seen()[&fp];
        assert!(now().saturating_sub(seen) < 5);
        let mode = std::fs::metadata(dir.join(SEEN_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        store.revoke(&fp, "test").unwrap();
        store.mark_seen(&fp).unwrap();
        assert!(store.devices().unwrap().is_empty());
        assert!(store.revoked().unwrap().contains(&fp));
    }

    /// Pairing tests run real backends; none of them may reach the login keychain or the Secret
    /// Service of the person running them, with or without a session bus.
    #[test]
    fn test_runs_never_use_the_login_keychain() {
        let (_t, dir) = root();
        let store = Store::open(Side::Serve, &dir, false).unwrap();
        assert!(store.describe().contains("file"), "{}", store.describe());
        assert!(
            store.describe().contains("debug build"),
            "{}",
            store.describe()
        );
        let window = Store::open(Side::Window, &dir, false).unwrap();
        assert!(window.describe().contains("file"), "{}", window.describe());
    }

    fn mode(p: &Path) -> u32 {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(p).unwrap().mode() & 0o777
    }

    #[test]
    fn a_new_key_is_private_whatever_the_umask() {
        let (_t, dir) = root();
        let old = nix::sys::stat::umask(nix::sys::stat::Mode::empty());
        let store = Store::open_file(Side::Serve, &dir).unwrap();
        let id = store.identity().unwrap();
        nix::sys::stat::umask(old);
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join("serve-key")), 0o600);
        let text = std::fs::read_to_string(dir.join("serve-key")).unwrap();
        assert!(text.contains(&hex(id.private.as_ref())));
        assert!(text.contains("kind = \"remote-serve-key\""));
        // The same identity on the next start.
        let again = Store::open_file(Side::Serve, &dir)
            .unwrap()
            .identity()
            .unwrap();
        assert_eq!(again.public, id.public);
    }

    fn refused(dir: &Path) -> String {
        Store::open_file(Side::Serve, dir).err().expect("refused").0
    }

    #[test]
    fn sec16_open_rights_on_the_key_file_refuse_the_start() {
        for m in [0o640, 0o604, 0o644] {
            let (_t, dir) = root();
            Store::open_file(Side::Serve, &dir)
                .unwrap()
                .identity()
                .unwrap();
            let key = dir.join("serve-key");
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(m)).unwrap();
            let msg = refused(&dir);
            assert!(msg.contains("serve-key"), "{msg}");
            assert!(msg.contains("group or others"), "{msg}");
            assert!(!msg.contains("key = "), "{msg}");
            // Nothing is repaired.
            assert_eq!(mode(&key), m);
        }
    }

    #[test]
    fn sec16_the_paired_list_and_links_and_kinds_are_checked() {
        let (_t, dir) = root();
        let store = Store::open_file(Side::Serve, &dir).unwrap();
        store.identity().unwrap();
        store
            .add_device(&[9; 32], "phone", &["view".into()])
            .unwrap();
        let list = dir.join("paired-keys.toml");
        assert_eq!(mode(&list), 0o600);
        std::fs::set_permissions(&list, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(refused(&dir).contains("paired-keys.toml"));
        std::fs::set_permissions(&list, std::fs::Permissions::from_mode(0o600)).unwrap();

        // A symbolic link to a 0600 file.
        let key = dir.join("serve-key");
        let real = dir.join("real");
        std::fs::rename(&key, &real).unwrap();
        symlink(&real, &key).unwrap();
        assert!(refused(&dir).contains("symbolic link"));
        std::fs::remove_file(&key).unwrap();
        // Not a regular file.
        std::fs::create_dir(&key).unwrap();
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(refused(&dir).contains("a folder"));
    }

    #[test]
    fn sec16_folders_are_checked() {
        for m in [0o750, 0o755] {
            let (_t, dir) = root();
            Store::open_file(Side::Serve, &dir)
                .unwrap()
                .identity()
                .unwrap();
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
            assert!(refused(&dir).contains("chmod 700"));
            assert_eq!(mode(&dir), m);
        }
        // A parent folder writable by others.
        let (t, dir) = root();
        Store::open_file(Side::Serve, &dir).unwrap();
        std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(refused(&dir).contains("written by group or others"));
    }

    #[test]
    fn sec16_a_key_of_the_wrong_length_is_refused() {
        let (_t, dir) = root();
        let store = Store::open_file(Side::Serve, &dir).unwrap();
        store.identity().unwrap();
        let key = dir.join("serve-key");
        std::fs::write(
            &key,
            "kind = \"remote-serve-key\"\nformat = 1\nkey = \"ab12cd34ef56ab12\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
        let again = Store::open_file(Side::Serve, &dir).unwrap();
        let msg = again.identity().unwrap_err().0;
        assert!(msg.contains("wrong kind or length"), "{msg}");
        // Longer than a temporary folder's random name, so the path in the message cannot hold it
        // by chance (a two-letter value failed once in a few hundred runs).
        assert!(!msg.contains("ab12cd34ef56ab12"), "{msg}");
    }

    #[test]
    fn sec3_a_revoked_device_stays_out_and_cannot_be_added_back() {
        let (_t, dir) = root();
        let store = Store::open_file(Side::Serve, &dir).unwrap();
        let public = [7u8; 32];
        store
            .add_device(&public, "phone", &["view".into()])
            .unwrap();
        assert!(store.device_for(&public).unwrap().is_some());
        assert!(store.revoke(&fingerprint(&public), "test").unwrap());
        assert!(store.device_for(&public).unwrap().is_none());
        assert!(store.add_device(&public, "phone", &[]).is_err());
        assert!(store.is_revoked(&fingerprint(&public)).unwrap());
    }

    #[test]
    fn hosts_are_pinned_and_forgotten() {
        let (_t, dir) = root();
        let store = Store::open_file(Side::Window, &dir).unwrap();
        store.add_host("host:47100", &[3; 32]).unwrap();
        assert_eq!(store.host_key("host:47100").unwrap(), Some([3; 32]));
        assert_eq!(store.host_key("other:1").unwrap(), None);
        assert_eq!(store.hosts().unwrap().len(), 1);
        assert!(store.forget_host("host:47100").unwrap());
        assert_eq!(store.host_key("host:47100").unwrap(), None);
    }

    #[test]
    fn sec10_the_list_holds_no_private_key() {
        let (_t, dir) = root();
        let store = Store::open_file(Side::Serve, &dir).unwrap();
        let id = store.identity().unwrap();
        store
            .add_device(&[1; 32], "phone", &["view".into()])
            .unwrap();
        let list = std::fs::read_to_string(dir.join("paired-keys.toml")).unwrap();
        assert!(!list.contains(&hex(id.private.as_ref())));
        assert!(!list.contains("key = "), "{list}");
    }

    /// A keychain in memory, standing in for the Secret Service or the system keychain.
    #[derive(Clone, Default)]
    struct Memory {
        items: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
        broken: bool,
    }

    impl SecretStore for Memory {
        fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError> {
            if self.broken {
                return Err(KeyError("the keyring is locked".into()));
            }
            Ok(self
                .items
                .lock()
                .unwrap()
                .get(name)
                .map(|v| Zeroizing::new(v.clone())))
        }
        fn set(&self, name: &str, bytes: &[u8]) -> Result<(), KeyError> {
            if self.broken {
                return Err(KeyError("the keyring is locked".into()));
            }
            self.items
                .lock()
                .unwrap()
                .insert(name.to_owned(), bytes.to_vec());
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), KeyError> {
            self.items.lock().unwrap().remove(name);
            Ok(())
        }
        fn describe(&self) -> String {
            "key stored in memory".into()
        }
    }

    /// SPEC-0388 behaviour 62a: a page shows the paired devices without the key store: nothing asks
    /// the keychain, which would answer here with an error, and nothing is made.
    #[test]
    fn the_list_of_devices_is_read_without_the_key_store() {
        let (_t, dir) = root();
        assert_eq!(listed_devices(&dir.join("none")).unwrap(), []);
        assert!(!dir.join("none").exists());
        let open = |broken| {
            let secrets = Memory {
                broken,
                ..Memory::default()
            };
            Store::open_with(Side::Serve, &dir, Box::new(secrets)).unwrap()
        };
        let (phone, old) = ([1; 32], [2; 32]);
        for (key, name) in [(&phone, "phone"), (&old, "old")] {
            open(false).add_device(key, name, &["view".into()]).unwrap();
        }
        assert!(open(true).identity().is_err(), "the keychain is locked");
        open(false).revoke(&fingerprint(&old), "test").unwrap();
        let all = listed_devices(&dir).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].name.as_str(), all[0].rights.len()), ("phone", 1));
        std::fs::write(dir.join("paired-keys.toml"), "no list").unwrap();
        assert!(listed_devices(&dir).is_err());
    }

    /// SPEC-0356 AK-12 (behaviour 11): the remote key kept under the product's former keychain
    /// service is found, copied to today's and removed from the former only after the copy reads
    /// back; a failed copy keeps it; a host keeps its identity across the rename.
    #[test]
    fn a_key_under_the_former_service_moves_after_a_verified_copy() {
        let today = Memory::default();
        let former = Memory::default();
        former.set("serve-key", &[7; 32]).unwrap();
        let store = RenamedSecrets::new(Box::new(today.clone()), Box::new(former.clone()));
        assert_eq!(
            store.get("serve-key").unwrap().unwrap().as_slice(),
            &[7; 32]
        );
        assert_eq!(
            today.get("serve-key").unwrap().unwrap().as_slice(),
            &[7; 32]
        );
        assert!(former.get("serve-key").unwrap().is_none());
        assert_eq!(store.describe(), "key stored in memory");

        // A copy that cannot be written keeps the former key and still gives it.
        former.set("pins", &[1, 2]).unwrap();
        let locked = Memory {
            broken: true,
            ..Memory::default()
        };
        let store = RenamedSecrets::new(Box::new(locked), Box::new(former.clone()));
        assert!(
            store.get("pins").is_err(),
            "a locked keychain is an error, never no key"
        );
        assert_eq!(former.get("pins").unwrap().unwrap().as_slice(), &[1, 2]);

        // Writing and removing cover both names.
        let store = RenamedSecrets::new(Box::new(today.clone()), Box::new(former.clone()));
        store.set("pins", &[3]).unwrap();
        assert!(former.get("pins").unwrap().is_none());
        former.set("pins", &[4]).unwrap();
        store.delete("pins").unwrap();
        assert!(today.get("pins").unwrap().is_none() && former.get("pins").unwrap().is_none());

        // The identity of a store over the renamed keychain is the one kept before.
        let (_t, dir) = root();
        let old = Memory::default();
        let first = Store::open_with(Side::Serve, &dir, Box::new(old.clone()))
            .unwrap()
            .identity()
            .unwrap();
        let renamed = RenamedSecrets::new(Box::new(Memory::default()), Box::new(old));
        let again = Store::open_with(Side::Serve, &dir, Box::new(renamed))
            .unwrap()
            .identity()
            .unwrap();
        assert_eq!(first.public, again.public);
    }

    #[test]
    fn a_keychain_store_keeps_keys_and_pins_out_of_files() {
        let (_t, dir) = root();
        let memory = Memory::default();
        let store = Store::open_with(Side::Serve, &dir, Box::new(memory.clone())).unwrap();
        let id = store.identity().unwrap();
        let again = Store::open_with(Side::Serve, &dir, Box::new(memory.clone())).unwrap();
        assert_eq!(again.identity().unwrap().public, id.public);
        assert!(!dir.join("serve-key").exists());

        let phone = [5u8; 32];
        store.add_device(&phone, "phone", &["view".into()]).unwrap();
        let fp = fingerprint(&phone);
        assert!(
            memory
                .items
                .lock()
                .unwrap()
                .contains_key(&format!("peer-{fp}"))
        );
        let list = std::fs::read_to_string(dir.join("paired-keys.toml")).unwrap();
        assert!(!list.contains(&hex(&phone)), "{list}");
        assert!(!list.contains(&hex(id.private.as_ref())), "{list}");
        assert!(store.device_for(&phone).unwrap().is_some());

        // A pin changed in the keychain no longer matches.
        memory
            .items
            .lock()
            .unwrap()
            .insert(format!("peer-{fp}"), vec![6; 32]);
        assert!(store.device_for(&phone).unwrap().is_none());

        assert!(store.revoke(&fp, "test").unwrap());
        assert!(
            !memory
                .items
                .lock()
                .unwrap()
                .contains_key(&format!("peer-{fp}"))
        );
    }

    #[test]
    fn a_keychain_that_cannot_be_read_is_an_error_not_an_empty_one() {
        let (_t, dir) = root();
        let broken = Memory {
            broken: true,
            ..Memory::default()
        };
        let store = Store::open_with(Side::Serve, &dir, Box::new(broken)).unwrap();
        // No new key replaces one that cannot be read.
        assert!(store.identity().is_err());
        assert!(!dir.join("serve-key").exists());
    }
}
