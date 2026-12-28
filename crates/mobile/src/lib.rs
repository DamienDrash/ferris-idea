//! The shared core of the Ferris IDEA mobile apps (`ADR-0029`, `SPEC-0326`): pair with a machine
//! running `ferris-idea serve --pair`, then work on its project: list, read, edit and save files,
//! and resume after the app was suspended (v4). Without a host, the local mode (v6, `local`) works on
//! a project folder on the phone itself: files, editing with undo, search and a local history.
//!
//! The channel and the session are the desktop's (`ferris-idea-pairing`, `ferris-idea-session`); only
//! the storage differs. Keys and pins never touch a file here: they go through [`SecretVault`],
//! which the app implements with the platform keychain.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ferris_idea_pairing::{
    Identity, PairError, PendingPairing, connect_pinned, fingerprint, parse_link, start_pairing,
    start_pairing_with_link,
};

/// Sets the stream limits of v4 behaviour 22 on the session's connection.
fn limit_streams(session: &ClientSession) {
    if let Some(c) = session.connection() {
        c.limit_streams(MAX_FILE_BYTES as usize, MAX_BUFFERED_BYTES as usize);
    }
}
use ferris_idea_session::{ClientSession, ErrorCode, Reconnected, RpcError, Transport};
use serde::{Deserialize, Serialize};
use serde_json::json;
use zeroize::Zeroizing;

mod agents;
mod debug;
mod editor;
mod find;
mod frame;
mod git;
mod highlight;
mod history;
mod local;
mod local_db;
mod local_editor;
mod local_git;
mod local_ops;
mod local_projects;
mod markdown;
mod markdown_image;
mod marks;
mod notices;
mod running;
mod terminal;
mod tests_report;
mod work;

pub use agents::{
    AgentChanges, AgentEdit, AgentEntry, AgentFileChange, AgentInfo, AgentKind, AgentOverview,
    AgentRequest, AgentState, AgentView, OrderFate, OrderOutcome, UnclearOrder,
};
pub use debug::{
    Breakpoint, BreakpointState, DebugState, DebugUpdate, RemoteDebug, Scope, StackFrame, Variable,
};
pub use editor::{ReloadOutcome, RemoteEditor, SaveOutcome};
pub use find::{
    FIND_MATCHES_MAX, FindOptions, FindResult, TextMatch, find_in_text, replace_in_text,
};
pub use frame::{
    BarPlace, ControlPlace, FrameBar, FrameControl, FrameFocus, FrameInsets, FramePlatform,
    FrameRect, FrameWindow, FrameWork, ShellFrame, SizeClass, StripRest, ToolDock, ToolSize,
    shell_frame, size_class, tool_dock,
};
pub use git::{GitBranch, GitBranches, GitOutcome};
pub use highlight::{HIGHLIGHT_MAX_BYTES, HighlightKind, HighlightRun, Highlighter};
pub use history::{HISTORY_BYTES, HISTORY_VERSIONS, HistoryEntry, HistoryReason};
pub use local::{LOCAL_SEARCH_FILES, LOCAL_SEARCH_MATCHES, LocalProject, open_local_project};
pub use local_db::{
    DbColumn, DbTable, LocalDatabase, SQL_CELL_MAX, SQL_ROWS_MAX, SQL_SECONDS, SqlResult,
    is_database_name,
};
pub use local_editor::LocalEditor;
pub use local_git::{
    CertificateCheck, CertificateError, GitPhase, GitProgress, GitTransfer, LocalGit,
    LocalGitStatus, git_address_problem,
};
pub use local_ops::{FIND_FILES_RESULTS, FoundFiles, REPLACE_FILES, ReplaceOutcome};
pub use local_projects::{
    PROJECT_NAME_MAX, create_local_project, local_project_name_problem, local_projects,
    open_named_local_project,
};
pub use markdown::{
    MarkdownAlign, MarkdownBlock, MarkdownBlockContent, MarkdownLink, MarkdownPreview, MarkdownRow,
    MarkdownSpan, MarkdownStyle, MarkdownText,
};
pub use markdown_image::{MARKDOWN_IMAGE_MAX_BYTES, MARKDOWN_IMAGE_MAX_PIXELS};
pub use marks::{ProblemMark, problem_marks};
pub use notices::{HostNotice, NOTICES_MAX, PROBLEMS_MAX, Problem, ProblemSeverity, Problems};
pub use running::{RunningKind, RunningWork};
pub use terminal::{MAX_TERMINAL_TEXT, PlainText, RemoteTerminal, TerminalKey, TerminalOutput};
pub use tests_report::{TestCounts, TestReport, TestResult, TestStatus};
pub use work::{
    GitFile, GitStatus, RemoteRun, RunConfigurations, RunOutput, SearchFile, SearchMatch,
    SearchResult,
};

uniffi::setup_scaffolding!();

/// The largest file the app opens; a larger one is refused before it is read.
pub const MAX_FILE_BYTES: u64 = 8 << 20;
/// A file that does not arrive in this time ends the read.
const STREAM_LIMIT: Duration = Duration::from_secs(60);
/// What all streams of a connection may buffer together (`SPEC-0326` v4 behaviour 22).
pub const MAX_BUFFERED_BYTES: u64 = 2 * MAX_FILE_BYTES;
/// How long `reconnect` waits for the answer to a ping before it takes the connection as gone.
const PING_LIMIT: Duration = Duration::from_secs(5);
const IDENTITY: &str = "identity";
const PINS: &str = "pins";

/// Why the keychain refused. Never carries a secret.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum VaultError {
    /// The platform store failed.
    #[error("{reason}")]
    Failed {
        /// A status code or short description.
        reason: String,
    },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for VaultError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed { reason: e.reason }
    }
}

/// The platform's store for this device's key and its pins, implemented by the app: the iOS
/// Keychain, on Android the Keystore. Values must stay on this device and out of backups.
#[uniffi::export(with_foreign)]
pub trait SecretVault: Send + Sync {
    /// The value called `name`, if there is one.
    fn load(&self, name: String) -> Result<Option<Vec<u8>>, VaultError>;
    /// Stores `value` under `name`, replacing an older one.
    fn save(&self, name: String, value: Vec<u8>) -> Result<(), VaultError>;
    /// Removes `name`; removing nothing is not an error.
    fn delete(&self, name: String) -> Result<(), VaultError>;
}

/// What can go wrong; every message says what to do.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MobileError {
    /// The keychain refused or holds something unreadable.
    #[error("the device's key store: {0}")]
    Vault(String),
    /// The address cannot be used.
    #[error("{0}")]
    Address(String),
    /// Already paired with this address.
    #[error("{0} is already paired; forget it first to pair again")]
    AlreadyPaired(String),
    /// Not paired with this address.
    #[error("{0}: not paired yet; pair with this host first")]
    NotPaired(String),
    /// Pairing or connecting failed.
    #[error("{0}")]
    Pairing(String),
    /// The host's key differs from the pinned one.
    #[error("{0}")]
    ChangedKey(String),
    /// The other side declined.
    #[error("the pairing was declined; nothing was stored")]
    Declined,
    /// This pairing has already been confirmed or declined.
    #[error("this pairing is already finished")]
    Finished,
    /// The host answered with an error.
    #[error("{0}")]
    Remote(String),
    /// The connection is gone.
    #[error("the connection to the host is lost: {0}. Open the project again.")]
    Disconnected(String),
    /// The host proved its key and then ended the connection before its first answer.
    #[error(
        "{0} ended the connection as soon as this device named itself: its access was probably \
         withdrawn there. If so, forget the host and pair again; if not, try once more."
    )]
    Refused(String),
    /// Only regular files can be opened.
    #[error("{0} is not a regular file")]
    NotAFile(String),
    /// The file is over [`MAX_FILE_BYTES`].
    #[error("{path} has {size} bytes; the app opens files up to {MAX_FILE_BYTES} bytes")]
    TooLarge {
        /// Path in the project.
        path: String,
        /// Its size.
        size: u64,
    },
    /// The file is not UTF-8 text, so it cannot be edited.
    #[error("{0} is not text; the app edits UTF-8 text files only")]
    NotText(String),
    /// This device has no right to do this on the host.
    #[error("{0}")]
    NotGranted(String),
    /// The editor is read-only: the host granted no `edit`.
    #[error("{0} is read-only: the host did not grant this device `edit`")]
    ReadOnly(String),
    /// The file has a version from before a reconnection that differs from the host's.
    #[error(
        "{0} changed on the host while the app was away; overwrite the host's version or reload it"
    )]
    Unresolved(String),
    /// Another client changed the document, so the undo history was cleared.
    #[error("{0} was changed by someone else; the undo history was cleared")]
    HistoryCleared(String),
    /// The local mode refused a path or the phone's storage failed (`SPEC-0326` v6).
    #[error("{0}")]
    Local(String),
    /// Git in the local mode refused or failed (`SPEC-0326` v15).
    #[error("{0}")]
    Git(String),
    /// The remote asks for a user name and a token, or refused the stored ones; the app asks for
    /// them and repeats the operation (`SPEC-0326` v15 behaviour 90).
    #[error("{0}")]
    GitSignIn(String),
}

impl From<VaultError> for MobileError {
    fn from(e: VaultError) -> Self {
        Self::Vault(e.to_string())
    }
}

impl From<PairError> for MobileError {
    fn from(e: PairError) -> Self {
        match e {
            // Before a channel stands nobody has proved to be the host, so what is said is what may
            // be, not that the access was withdrawn.
            PairError::ChangedKey(a) => Self::ChangedKey(format!(
                "{a} refuses this device: its access was withdrawn there, or the host's key \
                 changed. If you withdrew it or set the host up again, forget the host here and \
                 pair again; otherwise treat it as an attack."
            )),
            PairError::WrongKey(_) => Self::ChangedKey(e.to_string()),
            PairError::NotPaired(a) => Self::NotPaired(a),
            PairError::Declined => Self::Declined,
            other => Self::Pairing(other.to_string()),
        }
    }
}

impl From<RpcError> for MobileError {
    fn from(e: RpcError) -> Self {
        match e.code {
            // The host answers `unavailable` too, for a missing tool: then the connection works.
            ErrorCode::Unavailable if !e.answered => Self::Disconnected(e.message),
            // Written for the person who reads it (`SPEC-0321` behaviour 5a).
            ErrorCode::Unavailable | ErrorCode::UnsupportedVersion => Self::Remote(e.message),
            ErrorCode::NotGranted | ErrorCode::Denied => {
                Self::NotGranted(format!("{}: {}", e.code.as_str(), e.message))
            }
            _ => Self::Remote(format!("{}: {}", e.code.as_str(), e.message)),
        }
    }
}

/// What the first request on a new channel failed with. A host says nothing to a device whose key it
/// does not know (`SPEC-0321` behaviour 19), so the app concludes it (v14 behaviour 84).
fn first_answer(address: &str, e: RpcError) -> MobileError {
    let timed_out = e.message.starts_with("no answer");
    if e.code == ErrorCode::Unavailable && !e.answered && !timed_out {
        return MobileError::Refused(address.to_owned());
    }
    e.into()
}

/// A host this device is paired with. Never carries a key.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PairedHostInfo {
    /// `host:port`.
    pub address: String,
    /// The fingerprint of its key.
    pub fingerprint: String,
    /// The folder it served when the app last connected (v4); `None` before the first time.
    pub folder: Option<String>,
}

/// How [`RemoteProject::reconnect`] ended (`SPEC-0326` v4 behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum Reconnection {
    /// The connection was alive; nothing was done.
    Alive,
    /// The same session was resumed; missed events were replayed.
    Resumed {
        /// Edits sent again.
        resent: u32,
        /// The host's replay was gone, so open documents were read again.
        resync: bool,
    },
    /// The host no longer had the session: a new one was opened.
    Reopened {
        /// Files whose edits went to the new session.
        followed: Vec<String>,
        /// Files changed on the host meanwhile: the phone's text stays as a local version.
        kept: Vec<String>,
    },
}

/// What an entry of a folder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EntryKind {
    /// A folder.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link.
    Link,
}

/// One entry of a folder.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RemoteEntry {
    /// File name.
    pub name: String,
    /// Path relative to the project.
    pub path: String,
    /// What it is.
    pub kind: EntryKind,
    /// Size in bytes.
    pub size: u64,
}

/// A file read from the project.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RemoteFile {
    /// Path relative to the project.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// The text; `None` when the file is not UTF-8.
    pub text: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Pins {
    hosts: BTreeMap<String, String>,
    /// The folder each host served last (not a secret; v4 behaviour 14).
    #[serde(default)]
    folders: BTreeMap<String, String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A stream ended for passing the size limit is reported as a file that is too large.
pub(crate) fn too_large(e: RpcError, path: &str) -> MobileError {
    if e.code == ErrorCode::TooLarge {
        MobileError::TooLarge {
            path: path.to_owned(),
            size: MAX_FILE_BYTES + 1,
        }
    } else {
        e.into()
    }
}

/// The pairing link in a scanned QR code, if it is one (v4 behaviours 25 and 27). Anything else
/// is ignored by the scanner.
#[uniffi::export]
pub fn pairing_link_from_scan(text: String) -> Option<String> {
    let text = text.trim();
    (text.starts_with("ferris-idea-pair://v1/") && parse_link(text).is_some())
        .then(|| text.to_owned())
}

/// The canonical `host:port` of a typed address. A phone has no `ssh`, so the SSH path of the
/// desktop is refused and named instead of being misread as a host name.
pub fn normalize_address(text: &str) -> Result<String, MobileError> {
    let bad = |why: &str| MobileError::Address(format!("{text}: {why}"));
    let bare = text.trim();
    let bare = bare.strip_prefix("paired://").unwrap_or(bare);
    if bare.ends_with("@ssh") {
        return Err(bad(
            "the app cannot use the SSH path; use host:port of a listener started with \
             --allow-network",
        ));
    }
    if bare.is_empty() {
        return Err(bad("enter host:port"));
    }
    let (host, port) = if let Some(rest) = bare.strip_prefix('[') {
        let (inner, after) = rest
            .split_once(']')
            .ok_or_else(|| bad("the closing ] is missing"))?;
        let port = match after.strip_prefix(':') {
            Some(p) => Some(p),
            None if after.is_empty() => None,
            None => return Err(bad("expected host:port")),
        };
        if inner.parse::<std::net::Ipv6Addr>().is_err() {
            return Err(bad("not an IPv6 address"));
        }
        (format!("[{inner}]"), port)
    } else {
        match bare.split_once(':') {
            Some((_, p)) if p.contains(':') => {
                return Err(bad("write an IPv6 address as [address]:port"));
            }
            Some((h, p)) => (h.to_owned(), Some(p)),
            None => (bare.to_owned(), None),
        }
    };
    let name_ok = host.starts_with('[')
        || (!host.is_empty()
            && !host.starts_with('-')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    if !name_ok {
        return Err(bad("not a host name"));
    }
    let port = match port {
        Some(p) => p
            .parse::<u16>()
            .ok()
            .filter(|p| *p != 0)
            .ok_or_else(|| bad("the port must be a number from 1 to 65535"))?,
        None => ferris_idea_pairing::DEFAULT_PORT,
    };
    Ok(format!("{host}:{port}"))
}

/// The app's entry point: one per process, with the platform's keychain behind it.
#[derive(uniffi::Object)]
pub struct MobileCore {
    vault: Arc<dyn SecretVault>,
    device: String,
    pins: Mutex<()>,
}

#[uniffi::export]
impl MobileCore {
    /// A core storing in `vault`; `device_name` is what the host shows for this phone.
    #[uniffi::constructor]
    pub fn new(vault: Arc<dyn SecretVault>, device_name: String) -> Arc<Self> {
        Arc::new(Self {
            vault,
            device: device_name,
            pins: Mutex::new(()),
        })
    }

    /// Pairs with the listener at `address` using its short `code`, up to the six digits.
    pub fn begin_pairing(
        self: Arc<Self>,
        address: String,
        code: String,
    ) -> Result<Arc<PairingInProgress>, MobileError> {
        let address = normalize_address(&address)?;
        self.refuse_if_paired(&address)?;
        let identity = self.identity()?;
        let pending = start_pairing(&address, code.trim(), &identity, &self.device)?;
        Ok(PairingInProgress::new(self, address, pending))
    }

    /// Pairs from an `ferris-idea-pair://` link; the host's key must equal the link's.
    pub fn begin_pairing_link(
        self: Arc<Self>,
        link: String,
    ) -> Result<Arc<PairingInProgress>, MobileError> {
        let parsed = parse_link(&link)
            .ok_or_else(|| MobileError::Address("this is not a pairing link".to_owned()))?;
        let address = normalize_address(&parsed.address)?;
        self.refuse_if_paired(&address)?;
        let identity = self.identity()?;
        let pending = start_pairing_with_link(&parsed, &identity, &self.device)?;
        Ok(PairingInProgress::new(self, address, pending))
    }

    /// The hosts this device is paired with.
    pub fn hosts(&self) -> Result<Vec<PairedHostInfo>, MobileError> {
        let _guard = lock(&self.pins);
        let pins = self.load_pins()?;
        Ok(pins
            .hosts
            .iter()
            .filter_map(|(address, key)| {
                Some(PairedHostInfo {
                    address: address.clone(),
                    fingerprint: fingerprint(&unhex32(key)?),
                    folder: pins.folders.get(address).cloned(),
                })
            })
            .collect())
    }

    /// Removes the pin of `address`; `false` when it was not paired.
    pub fn forget_host(&self, address: String) -> Result<bool, MobileError> {
        let address = normalize_address(&address)?;
        let _guard = lock(&self.pins);
        let mut pins = self.load_pins()?;
        let removed = pins.hosts.remove(&address).is_some();
        pins.folders.remove(&address);
        if removed {
            self.save_pins(&pins)?;
        }
        Ok(removed)
    }

    /// Opens the project of the paired host at `address`. `folder` may be empty: the host then
    /// opens the one folder it serves (v4 behaviour 14), which is remembered for the host list.
    pub fn open_project(
        self: Arc<Self>,
        address: String,
        folder: String,
    ) -> Result<Arc<RemoteProject>, MobileError> {
        let address = normalize_address(&address)?;
        // A pin exists only after the host said it stored this device with its rights
        // (`SPEC-0321` behaviour 17), so a refusal is reported at once, also right after pairing.
        let transport = self.channel(&address)?;
        let session = ClientSession::open(
            transport,
            folder.trim(),
            concat!("ferris-idea-mobile ", env!("CARGO_PKG_VERSION")),
            &format!("paired://{address}"),
            None,
        )
        .map_err(|e| first_answer(&address, e))?;
        limit_streams(&session);
        self.remember_folder(&address, &session.info.root)?;
        Ok(Arc::new(RemoteProject {
            core: self,
            address,
            session: Mutex::new(session),
            generation: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            reports: Mutex::new(Vec::new()),
            agent_memory: Mutex::default(),
        }))
    }
}

impl MobileCore {
    /// A new channel to the pinned key of `address`. The device's key is read from the vault each
    /// time; a project never keeps it (v4 behaviour 15).
    fn channel(&self, address: &str) -> Result<Transport, MobileError> {
        let pinned = {
            let _guard = lock(&self.pins);
            let pins = self.load_pins()?;
            let key = pins
                .hosts
                .get(address)
                .ok_or_else(|| MobileError::NotPaired(address.to_owned()))?;
            unhex32(key)
                .ok_or_else(|| MobileError::Vault(format!("the pin of {address} is damaged")))?
        };
        let identity = self.identity()?;
        Ok(connect_pinned(address, &pinned, &identity, &self.device)?)
    }

    fn remember_folder(&self, address: &str, root: &str) -> Result<(), MobileError> {
        let _guard = lock(&self.pins);
        let mut pins = self.load_pins()?;
        if !pins.hosts.contains_key(address)
            || pins.folders.get(address).map(String::as_str) == Some(root)
        {
            return Ok(());
        }
        pins.folders.insert(address.to_owned(), root.to_owned());
        self.save_pins(&pins)
    }

    /// This device's key, created on first use. A stored key that cannot be read is an error:
    /// replacing it silently would drop every pairing.
    fn identity(&self) -> Result<Identity, MobileError> {
        let _guard = lock(&self.pins);
        if let Some(stored) = self.vault.load(IDENTITY.to_owned())? {
            let stored = Zeroizing::new(stored);
            if stored.len() != 64 {
                return Err(MobileError::Vault(
                    "this device's key is damaged; reinstall the app and pair again".to_owned(),
                ));
            }
            return Identity::from_bytes(&stored[..32], &stored[32..])
                .ok_or_else(|| MobileError::Vault("this device's key is damaged".to_owned()));
        }
        let identity = Identity::generate().map_err(|e| MobileError::Vault(e.to_string()))?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(64));
        bytes.extend_from_slice(&identity.public);
        bytes.extend_from_slice(identity.private.as_ref());
        self.vault.save(IDENTITY.to_owned(), bytes.to_vec())?;
        Ok(identity)
    }

    pub(crate) fn vault(&self) -> &Arc<dyn SecretVault> {
        &self.vault
    }

    fn load_pins(&self) -> Result<Pins, MobileError> {
        match self.vault.load(PINS.to_owned())? {
            None => Ok(Pins::default()),
            Some(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| MobileError::Vault("the list of paired hosts is damaged".to_owned())),
        }
    }

    fn save_pins(&self, pins: &Pins) -> Result<(), MobileError> {
        let bytes = serde_json::to_vec(pins).map_err(|e| MobileError::Vault(e.to_string()))?;
        Ok(self.vault.save(PINS.to_owned(), bytes)?)
    }

    fn refuse_if_paired(&self, address: &str) -> Result<(), MobileError> {
        let _guard = lock(&self.pins);
        if self.load_pins()?.hosts.contains_key(address) {
            return Err(MobileError::AlreadyPaired(address.to_owned()));
        }
        Ok(())
    }

    fn pin(&self, address: &str, key: &[u8; 32]) -> Result<(), MobileError> {
        let _guard = lock(&self.pins);
        let mut pins = self.load_pins()?;
        pins.hosts.insert(address.to_owned(), hex(key));
        self.save_pins(&pins)?;
        Ok(())
    }
}

/// A pairing after its handshake: the digits are known, nothing is stored yet.
#[derive(uniffi::Object)]
pub struct PairingInProgress {
    core: Arc<MobileCore>,
    address: String,
    digits: String,
    host_fingerprint: String,
    pending: Mutex<Option<PendingPairing>>,
}

impl PairingInProgress {
    fn new(core: Arc<MobileCore>, address: String, pending: PendingPairing) -> Arc<Self> {
        Arc::new(Self {
            core,
            address,
            digits: pending.digits().to_owned(),
            host_fingerprint: pending.host_fingerprint(),
            pending: Mutex::new(Some(pending)),
        })
    }
}

#[uniffi::export]
impl PairingInProgress {
    /// The six digits to compare with the ones the host shows.
    pub fn digits(&self) -> String {
        self.digits.clone()
    }

    /// The fingerprint of the host's key.
    pub fn host_fingerprint(&self) -> String {
        self.host_fingerprint.clone()
    }

    /// The address that will be pinned.
    pub fn address(&self) -> String {
        self.address.clone()
    }

    /// The user compared the digits: waits for the host's confirmation, then pins its key.
    pub fn confirm(&self) -> Result<String, MobileError> {
        let pending = lock(&self.pending).take().ok_or(MobileError::Finished)?;
        let key = pending.confirm_for_pin()?;
        self.core.pin(&self.address, &key)?;
        Ok(fingerprint(&key))
    }

    /// The user declined: nothing is stored on either side.
    pub fn decline(&self) {
        if let Some(pending) = lock(&self.pending).take() {
            pending.decline();
        }
    }
}

/// An open project on a paired host. Calls block; the app makes them off the main thread.
#[derive(uniffi::Object)]
pub struct RemoteProject {
    core: Arc<MobileCore>,
    address: String,
    session: Mutex<ClientSession>,
    /// Counts the connections; a run attaches again after a change (v4 behaviour 20).
    pub(crate) generation: AtomicU64,
    /// Counts the host's sessions: after a new one, the ids of runs and terminals of the old one
    /// name nothing of this device's any more (v5 behaviour 30).
    pub(crate) epoch: AtomicU64,
    /// The test reports of the last runs, from the host's `run.event` (v5 behaviour 31).
    pub(crate) reports: Mutex<Vec<(String, serde_json::Value)>>,
    /// What this phone knows of the agents (v12).
    pub(crate) agent_memory: Mutex<agents::AgentMemory>,
}

/// Test reports kept per project.
const KEPT_REPORTS: usize = 16;

impl RemoteProject {
    /// The session after handling what arrived. Host notifications are dropped here, but for the
    /// test reports of runs (v5 behaviour 31): the app asks for state when it needs it, and an
    /// unread list would only grow.
    pub(crate) fn session(&self) -> MutexGuard<'_, ClientSession> {
        let mut s = lock(&self.session);
        s.pump(Duration::ZERO);
        for (method, params) in s.host_events.drain(..) {
            if method == "run.event"
                && params["kind"] == "tests"
                && let Some(run) = params["run"].as_str()
            {
                let mut reports = lock(&self.reports);
                reports.retain(|(r, _)| r != run);
                if reports.len() >= KEPT_REPORTS {
                    reports.remove(0);
                }
                reports.push((run.to_owned(), params["report"].clone()));
            }
        }
        s.tree_events.clear();
        s.log.clear();
        s
    }

    pub(crate) fn may(&self, right: &str) -> bool {
        lock(&self.session).info.rights.iter().any(|r| r == right)
    }
}

#[uniffi::export]
impl RemoteProject {
    /// The project's folder on the host.
    pub fn root(&self) -> String {
        lock(&self.session).info.root.clone()
    }

    /// The rights the host granted this device.
    pub fn rights(&self) -> Vec<String> {
        lock(&self.session).info.rights.clone()
    }

    /// The entries of a folder, folders first; `.` is the project itself.
    pub fn list(&self, path: String) -> Result<Vec<RemoteEntry>, MobileError> {
        let mut session = self.session();
        let entries = session.list(&path)?;
        Ok(entries
            .iter()
            .map(|e| RemoteEntry {
                name: e["name"].as_str().unwrap_or_default().to_owned(),
                path: e["path"].as_str().unwrap_or_default().to_owned(),
                kind: match e["kind"].as_str() {
                    Some("dir") => EntryKind::Directory,
                    Some("link") => EntryKind::Link,
                    _ => EntryKind::File,
                },
                size: e["size"].as_u64().unwrap_or(0),
            })
            .collect())
    }

    /// The project folder's name.
    pub fn name(&self) -> String {
        let root = self.root();
        root.rsplit(['/', '\\'])
            .find(|p| !p.is_empty())
            .unwrap_or(&root)
            .to_owned()
    }

    /// The host's address.
    pub fn address(&self) -> String {
        self.address.clone()
    }

    /// Opens `path` for editing (v4 behaviours 16 to 18).
    pub fn open_editor(self: Arc<Self>, path: String) -> Result<Arc<RemoteEditor>, MobileError> {
        RemoteEditor::open(self, path)
    }

    /// After a suspension or a lost connection: resumes the session over a new channel, or opens
    /// a new one when the host no longer has it (v4 behaviour 15).
    pub fn reconnect(&self) -> Result<Reconnection, MobileError> {
        let mut s = lock(&self.session);
        if s.connected() && s.ping_within(PING_LIMIT).is_ok() {
            return Ok(Reconnection::Alive);
        }
        let resumed = s.resume(self.core.channel(&self.address)?);
        let done = match resumed {
            Err(e) if e.code == ErrorCode::NotFound => {
                s.replace_backend(self.core.channel(&self.address)?)
            }
            other => other,
        }
        .map_err(|e| first_answer(&self.address, e))?;
        limit_streams(&s);
        s.log.clear();
        if matches!(done, Reconnected::NewBackend { .. }) {
            self.epoch.fetch_add(1, Ordering::SeqCst);
            lock(&self.reports).clear();
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(match done {
            Reconnected::Resumed { resent, resync } => Reconnection::Resumed {
                resent: u32::try_from(resent).unwrap_or(u32::MAX),
                resync,
            },
            Reconnected::NewBackend { followed, kept } => Reconnection::Reopened { followed, kept },
        })
    }

    /// Breaks the connection without ending the session, as a suspension does (self-tests).
    pub fn drop_connection(&self) {
        lock(&self.session).drop_connection();
    }

    /// Reads one regular file of at most [`MAX_FILE_BYTES`].
    pub fn read_file(&self, path: String) -> Result<RemoteFile, MobileError> {
        let session = self.session();
        let stat = session.call("fs.stat", json!({ "path": path }))?;
        if stat["kind"].as_str() != Some("file") {
            return Err(MobileError::NotAFile(path));
        }
        let size = stat["size"].as_u64().unwrap_or(0);
        if size > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge { path, size });
        }
        let answer = session.call("fs.read", json!({ "path": path }))?;
        if let Some(text) = answer["text"].as_str() {
            return Ok(RemoteFile {
                path,
                size: text.len() as u64,
                text: Some(text.to_owned()),
            });
        }
        let stream = answer["stream"]
            .as_u64()
            .and_then(|s| u32::try_from(s).ok())
            .ok_or_else(|| MobileError::Remote("the host sent no file content".to_owned()))?;
        let connection = session
            .connection()
            .ok_or_else(|| MobileError::Disconnected("no connection".to_owned()))?;
        let bytes = connection
            .stream(stream, STREAM_LIMIT)
            .map_err(|e| too_large(e, &path))?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge {
                path,
                size: bytes.len() as u64,
            });
        }
        Ok(RemoteFile {
            path,
            size: bytes.len() as u64,
            text: String::from_utf8(bytes).ok(),
        })
    }

    /// Whether the connection is alive.
    pub fn is_connected(&self) -> bool {
        lock(&self.session).connected()
    }

    /// Ends the session on the host. Not `close`: in Kotlin that name belongs to `AutoCloseable`,
    /// which frees the object itself, and the bindings would not compile.
    pub fn disconnect(&self) {
        let _ = lock(&self.session).bye();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0321` behaviour 5a on the phone: an older host is named in a sentence, not by a code.
    #[test]
    fn an_older_host_is_refused_in_plain_words() {
        let old = ferris_idea_session::hello::check_backend_minor(Some(1), "ferris-idea 1.16.0");
        let shown = first_answer("nas:47100", old.unwrap_err()).to_string();
        assert!(
            shown.starts_with(
                "Ferris IDEA on the host (ferris-idea 1.16.0) is older than this app."
            ),
            "{shown}"
        );
    }

    #[test]
    fn addresses_are_normalized_and_bad_ones_named() {
        assert_eq!(normalize_address(" nas:9000 ").unwrap(), "nas:9000");
        assert_eq!(normalize_address("paired://nas").unwrap(), "nas:47100");
        assert_eq!(normalize_address("[::1]:9").unwrap(), "[::1]:9");
        assert_eq!(normalize_address("[::1]").unwrap(), "[::1]:47100");
        for bad in [
            "", "-x:1", "a b:1", "::1", "h:0", "h:99999", "[zz]:1", "[::1",
        ] {
            assert!(normalize_address(bad).is_err(), "{bad}");
        }
        let e = normalize_address("nas@ssh").unwrap_err().to_string();
        assert!(e.contains("cannot use the SSH path"), "{e}");
    }

    #[test]
    fn hex_round_trips_and_refuses_bad_input() {
        let key = [0xabu8; 32];
        assert_eq!(unhex32(&hex(&key)), Some(key));
        assert_eq!(unhex32("00"), None);
        assert_eq!(unhex32(&"g".repeat(64)), None);
    }

    #[test]
    fn only_pairing_links_are_taken_from_a_scan() {
        let key = "ab".repeat(32);
        let secret = "cd".repeat(32);
        let link = format!("ferris-idea-pair://v1/10.0.0.2:47100?k={key}&s={secret}");
        assert_eq!(
            pairing_link_from_scan(format!(" {link}\n")),
            Some(link.clone())
        );
        for other in [
            "https://example.com".to_owned(),
            "ferris-idea-pair://v1/broken".to_owned(),
            link.replace("v1", "v9"),
            String::new(),
        ] {
            assert_eq!(pairing_link_from_scan(other.clone()), None, "{other}");
        }
    }

    /// The exception to the workspace's `forbid(unsafe_code)` covers UniFFI's macros only.
    #[test]
    fn no_handwritten_unsafe_code() {
        let word = ["uns", "afe"].concat();
        let words = [" ", "(", "{"].map(|end| format!("{word}{end}"));
        let mut folders = vec![std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src"
        ))];
        let mut files = 0;
        while let Some(folder) = folders.pop() {
            for item in std::fs::read_dir(folder).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                files += 1;
                let code: String = std::fs::read_to_string(&path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .collect();
                for w in &words {
                    assert!(!code.contains(w.as_str()), "{}: {w}", path.display());
                }
            }
        }
        assert!(files > 20, "only {files} files were read");
    }
}
