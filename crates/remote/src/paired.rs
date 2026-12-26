//! A folder on a paired host as a remote project (`SPEC-0321` behaviours 13–23): a session over the
//! encrypted paired channel to a running `ferris-idea serve --pair`. A broken channel is resumed
//! with a new handshake; a restarted backend means a new session with the documents reconciled.
//! A path `…@relay?k=…&h=…` goes through a self-hosted relay (`SPEC-0324` v5 behaviour 7f).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_pairing::relay::{RelayRoute, dial};
use ferris_idea_pairing::{
    ChildPipe, Identity, KeyError, PairError, PairLink, PendingPairing, Side, Store, connect_known,
    connect_known_on, default_device_name, fingerprint, start_pairing, start_pairing_on,
    start_pairing_with_link,
};
use ferris_idea_session::{ClientSession, ErrorCode, Reconnected, Recovery};
use serde_json::{Value, json};

use crate::project::Unsaved;
use crate::ssh::RemoteError;
use crate::{SshCommand, SshPurpose};

static SSH_EXTRA: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Extra `ssh` arguments for the SSH path (a private `-F` for tests); never read from outside.
pub fn set_ssh_extra(extra: Vec<String>) {
    *SSH_EXTRA.lock().unwrap_or_else(|e| e.into_inner()) = extra;
}

/// The SSH tunnel of a path `<alias>[:<port>]@ssh`: alias and port.
fn ssh_path(address: &str) -> Option<(&str, u16)> {
    let bare = address.strip_suffix("@ssh")?;
    let (alias, port) = bare.rsplit_once(':')?;
    Some((alias, port.parse().ok()?))
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let mut key = [0u8; 32];
    if text.len() != 64 {
        return None;
    }
    for (byte, pair) in key.iter_mut().zip(text.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(key)
}

/// The relay and the host's key of a path `<relay>:<port>@relay?k=<hex>&h=<hex>`, as
/// [`crate::HostSpec::parse`] stores it (`SPEC-0324` v5 behaviour 7f).
pub fn relay_path(address: &str) -> Option<(RelayRoute, [u8; 32])> {
    let (relay, query) = address.split_once("@relay?")?;
    let (k, h) = query.strip_prefix("k=")?.split_once("&h=")?;
    let route = RelayRoute {
        address: relay.to_owned(),
        key: unhex(k)?,
    };
    Some((route, unhex(h)?))
}

/// A relay path's `h` must be the key pinned for it: a path never changes whom it reaches.
fn relay_pin(address: &str, store: &Store, host: &[u8; 32]) -> Result<[u8; 32], RemoteError> {
    let pinned = store
        .host_key(address)
        .map_err(key_error)?
        .ok_or_else(|| pair_error(PairError::NotPaired(address.to_owned())))?;
    if pinned != *host {
        return Err(RemoteError::Failed(format!(
            "the relay path names the host key {} but {} is pinned for it; refused",
            fingerprint(host),
            fingerprint(&pinned)
        )));
    }
    Ok(pinned)
}

/// The `ssh -W` command of an SSH path, with all the rules of [`SshCommand`] (`SPEC-0324`
/// behaviour 6). The listener on the far side stays on its loopback address.
fn ssh_line(alias: &str, port: u16) -> Result<crate::SshLine, RemoteError> {
    let extra = SSH_EXTRA.lock().unwrap_or_else(|e| e.into_inner()).clone();
    SshCommand::new(SshPurpose::Tunnel)
        .args(["-W".to_owned(), format!("127.0.0.1:{port}")])
        .extra(&extra)
        .build(alias)
}

/// A pipe through `ssh -W` and what `ssh` said on standard error.
pub struct SshPipe {
    /// The byte pipe.
    pub pipe: ChildPipe,
    /// The diagnostics `ssh` printed, for a refusal that happened before the handshake.
    pub said: Arc<Mutex<String>>,
}

/// A byte pipe to the listener of an SSH path.
pub fn ssh_pipe(alias: &str, port: u16) -> Result<SshPipe, RemoteError> {
    let line = ssh_line(alias, port)?;
    let mut child = line
        .command()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| RemoteError::Failed(format!("{alias}: cannot start ssh: {e}")))?;
    let said = Arc::new(Mutex::new(String::new()));
    if let Some(mut stderr) = child.stderr.take() {
        let said = Arc::clone(&said);
        std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            while let Ok(n) = std::io::Read::read(&mut stderr, &mut buf) {
                if n == 0 {
                    return;
                }
                let mut text = said.lock().unwrap_or_else(|e| e.into_inner());
                if text.len() < 4096 {
                    text.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
            }
        });
    }
    let pipe = ChildPipe::new(child)
        .ok_or_else(|| RemoteError::Failed(format!("{alias}: ssh gave no pipes")))?;
    Ok(SshPipe { pipe, said })
}

/// A failure on an SSH path, named after what `ssh` said when it said anything: a refused login
/// must not read like a changed host key.
fn ssh_failed(alias: &str, said: &Mutex<String>, e: PairError) -> RemoteError {
    std::thread::sleep(Duration::from_millis(100));
    let text = said.lock().unwrap_or_else(|e| e.into_inner());
    let text = text.trim();
    if text.is_empty() || matches!(e, PairError::Declined) {
        pair_error(e)
    } else {
        RemoteError::Failed(format!("{alias}: ssh: {text}"))
    }
}

/// Connects to the key pinned for `address`, over the path its string names.
fn connect_path(
    address: &str,
    store: &Store,
    identity: &Identity,
    device: &str,
) -> Result<ferris_idea_session::Transport, RemoteError> {
    if let Some((route, host)) = relay_path(address) {
        let pinned = relay_pin(address, store, &host)?;
        let pipe = dial(&route, identity, &host).map_err(|e| RemoteError::Failed(e.to_string()))?;
        return connect_known_on(pipe, address, &pinned, identity, device).map_err(pair_error);
    }
    let Some((alias, port)) = ssh_path(address) else {
        return connect_known(address, store, identity, device).map_err(pair_error);
    };
    let pinned = store
        .host_key(address)
        .map_err(key_error)?
        .ok_or_else(|| pair_error(PairError::NotPaired(address.to_owned())))?;
    let SshPipe { pipe, said } = ssh_pipe(alias, port)?;
    connect_known_on(pipe, address, &pinned, identity, device)
        .map_err(|e| ssh_failed(alias, &said, e))
}

/// The store of this window's paired hosts.
fn window_list() -> Result<Store, RemoteError> {
    let dir = ferris_idea_core::user_config_dir()
        .ok_or_else(|| RemoteError::Failed("no settings folder for paired hosts".into()))?
        .join("remote");
    Store::open(
        Side::Window,
        &dir,
        ferris_idea_core::product_var_os("FERRIS_IDEA_KEY_FILE").is_some(),
    )
    .map_err(key_error)
}

/// The store and this window's key, which is created on first use.
fn window_store() -> Result<(Store, Identity), RemoteError> {
    let store = window_list()?;
    let identity = store.identity().map_err(key_error)?;
    Ok((store, identity))
}

fn key_error(e: KeyError) -> RemoteError {
    RemoteError::Failed(e.0)
}

fn pair_error(e: PairError) -> RemoteError {
    RemoteError::Failed(e.to_string())
}

/// Whether this window is paired with `address`.
pub fn is_paired(address: &str) -> Result<bool, RemoteError> {
    let store = window_list()?;
    Ok(store.host_key(address).map_err(key_error)?.is_some())
}

/// The key this device pinned for `address`, if it is paired with it.
pub fn pinned_key(address: &str) -> Result<Option<[u8; 32]>, RemoteError> {
    window_list()?.host_key(address).map_err(key_error)
}

/// The first paired path to the host whose key has the hash `key` (`SPEC-0323` behaviour 84).
pub fn path_to(key: &str) -> Result<Option<String>, RemoteError> {
    crate::room_paired::paired_address(&window_list()?, key)
}

/// The paired hosts for `remote_hosts_paired` (never a key).
pub fn paired_hosts() -> Result<Vec<Value>, RemoteError> {
    let store = window_list()?;
    Ok(store
        .hosts()
        .map_err(key_error)?
        .iter()
        .map(|h| json!({"address": h.address, "fingerprint": h.fingerprint, "paired_on": h.paired_on}))
        .collect())
}

/// Removes the pin of `address`; `false` when it was not paired.
pub fn forget_paired(address: &str) -> Result<bool, RemoteError> {
    let store = window_list()?;
    store.forget_host(address).map_err(key_error)
}

/// Runs the pairing with `address` up to the six digits the user has to compare.
pub fn begin_pairing(address: &str, code: &str) -> Result<PendingPairing, RemoteError> {
    let (_, identity) = window_store()?;
    let device = default_device_name();
    if let Some((route, host)) = relay_path(address) {
        let pipe =
            dial(&route, &identity, &host).map_err(|e| RemoteError::Failed(e.to_string()))?;
        return start_pairing_on(pipe, address, code, Some(&host), &identity, &device)
            .map_err(pair_error);
    }
    match ssh_path(address) {
        Some((alias, port)) => {
            let SshPipe { pipe, said } = ssh_pipe(alias, port)?;
            start_pairing_on(pipe, address, code, None, &identity, &device)
                .map_err(|e| ssh_failed(alias, &said, e))
        }
        None => start_pairing(address, code, &identity, &device).map_err(pair_error),
    }
}

/// Runs the pairing from a QR link (`SPEC-0324` behaviour 3), up to the digits.
pub fn begin_pairing_link(link: &PairLink) -> Result<PendingPairing, RemoteError> {
    let (_, identity) = window_store()?;
    start_pairing_with_link(link, &identity, &default_device_name()).map_err(pair_error)
}

/// Copies the pin of a paired host to another path (`SPEC-0324` behaviour 7).
pub fn add_path(address: &str, path: &str) -> Result<bool, RemoteError> {
    // The path must read as a host string; a bad one is refused before it is stored.
    let spec = crate::HostSpec::parse(&format!("paired://{path}"))?;
    let path = spec.label();
    let path = path.trim_start_matches("paired://");
    add_path_in(&window_list()?, address, path)
}

/// [`add_path`] on a given store: a relay path is added only for the host its `h` names.
fn add_path_in(store: &Store, address: &str, path: &str) -> Result<bool, RemoteError> {
    if let Some((_, host)) = relay_path(path) {
        match store.host_key(address).map_err(key_error)? {
            None => return Ok(false),
            Some(pinned) if pinned != host => {
                return Err(RemoteError::Failed(format!(
                    "the relay path names the host key {} but {address} is {}; not added",
                    fingerprint(&host),
                    fingerprint(&pinned)
                )));
            }
            Some(_) => {}
        }
    }
    store.add_path(address, path).map_err(key_error)
}

/// This device's public key as 64 hex digits and its fingerprint, for a relay's allow list
/// (`SPEC-0324` v5 behaviour 7f). The key is created on first use; the private key never leaves
/// the store.
pub fn device_key() -> Result<(String, String), RemoteError> {
    let (_, identity) = window_store()?;
    let hex = identity.public.iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex, fingerprint(&identity.public)))
}

/// The accepting side's store (paired devices).
fn serve_store() -> Result<(Store, PathBuf), RemoteError> {
    let state = ferris_idea_core::user_config_dir()
        .ok_or_else(|| RemoteError::Failed("no settings folder for paired devices".into()))?;
    let store = Store::open(
        Side::Serve,
        &state.join("remote"),
        ferris_idea_core::product_var_os("FERRIS_IDEA_KEY_FILE").is_some(),
    )
    .map_err(key_error)?;
    Ok((store, state))
}

/// The paired devices for `device_list` (never a key).
pub fn devices() -> Result<Vec<Value>, RemoteError> {
    let (store, _) = serve_store()?;
    Ok(store
        .devices()
        .map_err(key_error)?
        .iter()
        .map(|d| {
            json!({
                "name": d.name, "fingerprint": d.fingerprint, "rights": d.rights,
                "paired_on": d.paired_on,
            })
        })
        .collect())
}

/// Narrows a device's rights for `by`, which the audit log names; a widening is refused
/// (`SPEC-0324` behaviour 16). `view` stays.
pub fn device_restrict(
    fingerprint: &str,
    rights: &[String],
    by: &str,
) -> Result<Vec<String>, RemoteError> {
    restrict(&serve_store()?.0, fingerprint, rights, by)
}

fn restrict(
    store: &Store,
    fingerprint: &str,
    rights: &[String],
    by: &str,
) -> Result<Vec<String>, RemoteError> {
    // Checked against the rights it has now: one taken away meanwhile must not come back.
    let kept = store.change_rights(fingerprint, by, |now| {
        if let Some(extra) = rights.iter().find(|r| !now.contains(r)) {
            return Err(KeyError(format!(
                "`{extra}` is not among this device's rights; only the user can widen them with \
                 `ferris-idea serve --rights`"
            )));
        }
        let mut kept: Vec<String> = vec!["view".to_owned()];
        kept.extend(rights.iter().filter(|r| *r != "view").cloned());
        Ok(kept)
    });
    kept.map_err(key_error)?
        .ok_or_else(|| RemoteError::Failed(format!("device {fingerprint} is not paired")))
}

/// Revokes a device for `by`, which the audit log names; a running listener closes its sessions
/// within a second.
pub fn device_revoke(fingerprint: &str, by: &str) -> Result<bool, RemoteError> {
    serve_store()?.0.revoke(fingerprint, by).map_err(key_error)
}

/// The newest audit lines, for one device or all (`SPEC-0324` behaviour 10).
pub fn device_log(fingerprint: Option<&str>, limit: usize) -> Result<Vec<Value>, RemoteError> {
    let (_, state) = serve_store()?;
    Ok(ferris_idea_pairing::audit::read_log(
        &state,
        fingerprint,
        limit,
    ))
}

/// Whether remote access is on, how many devices are paired, the relay attachment and the
/// listeners of this process's windows (`SPEC-0376` behaviour 13).
pub fn access_status() -> Result<Value, RemoteError> {
    let (store, state) = serve_store()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(json!({
        "access_off": store.access_off().map_err(key_error)?,
        "devices": store.devices().map_err(key_error)?.len(),
        "relay": relay_status_in(&state.join("remote"), now),
        // The listeners of this process's windows (`SPEC-0376` behaviour 13).
        "windows": crate::accept::window_listeners()
            .into_iter()
            .map(|w| json!({
                "address": w.addr.to_string(),
                "network": w.network,
                "pairing": w.pairing,
                "connected": w.devices,
                // The project is shared with guests (`SPEC-0323` behaviour 112).
                "shared": w.shared,
            }))
            .collect::<Vec<_>>(),
    }))
}

/// A status not rewritten for this long belongs to a process that ended (`SPEC-0324` v7 7i).
const RELAY_STALE_SECS: u64 = 15;

/// The relay attachment of a running `serve --pair` from its `relay-status.json` in `dir`
/// (`SPEC-0324` v7 behaviour 7i): `null` without one; only the known fields are passed on.
fn relay_status_in(dir: &std::path::Path, now: u64) -> Value {
    let Ok(text) = std::fs::read_to_string(dir.join("relay-status.json")) else {
        return Value::Null;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return json!({ "error": "relay-status.json is unreadable" });
    };
    let updated = v["updated"].as_u64().unwrap_or(0);
    json!({
        "relay": v["relay"].as_str(),
        "relay_key_fingerprint": v["relay_key_fingerprint"].as_str(),
        "waiting_hops": v["waiting_hops"].as_u64(),
        "joined": v["joined"].as_u64(),
        "last_error": v["last_error"].as_str(),
        "updated": updated,
        "stale": now.saturating_sub(updated) > RELAY_STALE_SECS,
    })
}

/// Switches remote access off: a running listener closes within a second (`SPEC-0324` 11).
pub fn access_off() -> Result<(), RemoteError> {
    serve_store()?.0.set_access_off(true).map_err(key_error)
}

/// The user confirmed the digits: pins the host's key.
pub fn finish_pairing(pending: PendingPairing) -> Result<String, RemoteError> {
    let store = window_list()?;
    pending.confirm(&store).map_err(pair_error)
}

/// An open project on a paired host.
pub struct PairedProject {
    address: String,
    label: String,
    folder: String,
    store: Mutex<Store>,
    identity: Identity,
    /// The window half of the session.
    pub session: ClientSession,
}

impl PairedProject {
    /// Opens `folder` on the paired host at `address`.
    pub fn open(
        address: &str,
        folder: &str,
        recovery: Option<PathBuf>,
    ) -> Result<Self, RemoteError> {
        let (store, identity) = window_store()?;
        Self::open_with(address, folder, recovery, store, identity)
    }

    /// As [`Self::open`] with a given store (tests).
    pub fn open_with(
        address: &str,
        folder: &str,
        recovery: Option<PathBuf>,
        store: Store,
        identity: Identity,
    ) -> Result<Self, RemoteError> {
        let label = format!("paired://{address}");
        let transport = connect_path(address, &store, &identity, &default_device_name())?;
        let recovery = recovery.map(|dir| Recovery {
            dir,
            host: label.clone(),
            folder: folder.to_owned(),
        });
        let session = ClientSession::open(
            transport,
            folder,
            &format!("ferris-idea {}", env!("CARGO_PKG_VERSION")),
            &label,
            recovery,
        )
        .map_err(|e| RemoteError::Failed(format!("{label}: {}: {}", e.code.as_str(), e.message)))?;
        Ok(Self {
            address: address.to_owned(),
            label,
            folder: folder.to_owned(),
            store: Mutex::new(store),
            identity,
            session,
        })
    }

    /// Host label.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Project folder.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Breaks the channel as a network failure would.
    pub fn break_connection(&mut self) {
        self.session.drop_connection();
        self.session.pump(Duration::from_millis(100));
    }

    /// Resumes through a new handshake; a backend that is gone gets a new session.
    pub fn reconnect(&mut self) -> Result<Reconnected, RemoteError> {
        let device = default_device_name();
        let transport = {
            let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
            connect_path(&self.address, &store, &self.identity, &device)?
        };
        match self.session.resume(transport) {
            Ok(r) => return Ok(r),
            Err(e)
                if matches!(
                    e.code,
                    ErrorCode::NotFound | ErrorCode::Denied | ErrorCode::Unavailable
                ) => {}
            Err(e) => {
                return Err(RemoteError::Failed(format!(
                    "{}: {}: {}",
                    self.label,
                    e.code.as_str(),
                    e.message
                )));
            }
        }
        let transport = {
            let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
            connect_path(&self.address, &store, &self.identity, &device)?
        };
        self.session
            .replace_backend(transport)
            .map_err(|e| RemoteError::Failed(format!("{}: {}", self.label, e.message)))
    }

    /// Closes the project.
    pub fn close(&mut self, unsaved: Unsaved) -> Result<Vec<String>, RemoteError> {
        let open: Vec<String> = self
            .session
            .docs()
            .filter(|d| d.modified || d.pending() > 0)
            .map(|d| d.doc.clone())
            .collect();
        match unsaved {
            Unsaved::Refuse if !open.is_empty() => {
                return Err(RemoteError::Failed(format!(
                    "{} unsaved: {}; nothing was closed",
                    open.len(),
                    open.join(", ")
                )));
            }
            Unsaved::Save => {
                for doc in &open {
                    self.session
                        .save(doc, false)
                        .map_err(|e| RemoteError::Failed(e.to_string()))?;
                }
            }
            _ => {}
        }
        let _ = self.session.bye();
        Ok(open)
    }

    /// The state for agents and the status bar (never the resume token).
    pub fn describe(&mut self) -> Value {
        self.session.pump(Duration::ZERO);
        json!({
            "host": self.label,
            "folder": self.folder,
            "transport": "paired",
            "state": if self.session.connected() { "connected" } else { "disconnected" },
            "backend": {
                "version": self.session.info.build,
                "platform": self.session.info.platform,
                "session": self.session.info.session,
            },
            "pending_edits": self.session.pending_edits(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_relay_status_is_passed_on_known_fields_only_and_ages() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(relay_status_in(dir.path(), 100), Value::Null);
        let file = dir.path().join("relay-status.json");
        std::fs::write(
            &file,
            r#"{"relay":"r:47200","relay_key_fingerprint":"SHA256:x","waiting_hops":2,"joined":3,"last_error":null,"updated":100,"other":"kept out"}"#,
        )
        .unwrap();
        let fresh = relay_status_in(dir.path(), 115);
        assert_eq!(fresh["relay"], "r:47200");
        assert_eq!(
            (fresh["waiting_hops"].as_u64(), fresh["joined"].as_u64()),
            (Some(2), Some(3))
        );
        assert_eq!(fresh["stale"], false);
        assert!(fresh.get("other").is_none());
        assert_eq!(relay_status_in(dir.path(), 116)["stale"], true);
        std::fs::write(&file, "{").unwrap();
        assert!(relay_status_in(dir.path(), 116)["error"].is_string());
    }

    #[test]
    fn relay_paths_are_added_only_for_the_host_they_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let store = Store::open_file(Side::Window, &root.join("remote")).unwrap();
        let host = [3u8; 32];
        store.add_host("nas:47100", &host).unwrap();
        let path = |h: &str| format!("relay.example:47200@relay?k={}&h={h}", "0a".repeat(32));
        let (route, named) = relay_path(&path(&"03".repeat(32))).unwrap();
        assert_eq!(
            (route.address.as_str(), route.key, named),
            ("relay.example:47200", [10; 32], host)
        );
        assert_eq!(relay_path("nas:47100"), None);
        let other = add_path_in(&store, "nas:47100", &path(&"04".repeat(32))).unwrap_err();
        assert!(other.to_string().contains("not added"), "{other}");
        assert!(!add_path_in(&store, "gone:1", &path(&"03".repeat(32))).unwrap());
        assert!(add_path_in(&store, "nas:47100", &path(&"03".repeat(32))).unwrap());
        assert_eq!(store.host_key(&path(&"03".repeat(32))).unwrap(), Some(host));
    }

    #[test]
    fn ak9_restrict_only_narrows_and_keeps_view() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let store = Store::open_file(Side::Serve, &root.join("remote")).unwrap();
        let public = [5u8; 32];
        store
            .add_device(&public, "phone", &["view".into(), "edit".into()])
            .unwrap();
        let fp = ferris_idea_pairing::fingerprint(&public);
        let refused = restrict(&store, &fp, &["run".into()], "mcp:x").unwrap_err();
        assert!(refused.to_string().contains("only the user"), "{refused}");
        let kept = restrict(&store, &fp, &["edit".into()], "mcp:x").unwrap();
        assert_eq!(kept, ["view", "edit"]);
        let kept = restrict(&store, &fp, &[], "mcp:x").unwrap();
        assert_eq!(kept, ["view"]);
        assert_eq!(store.devices().unwrap()[0].rights, ["view"]);
        assert!(restrict(&store, "nope", &[], "mcp:x").is_err());
        // SPEC-0321 AK-39: one line, for the one change of the four calls.
        let log = ferris_idea_pairing::audit::read_log(&root, Some(&fp), 9);
        assert_eq!(log.len(), 1, "{log:?}");
        assert_eq!(log[0]["peer"], "mcp:x");
        assert_eq!(log[0]["before"], json!(["view", "edit"]));
        assert_eq!(log[0]["after"], json!(["view"]));
    }

    #[test]
    fn ak9_a_path_copies_the_pin() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let store = Store::open_file(Side::Window, &root.join("remote")).unwrap();
        store.add_host("h:1", &[3u8; 32]).unwrap();
        assert!(store.add_path("h:1", "h:1@ssh").unwrap());
        assert_eq!(store.host_key("h:1@ssh").unwrap(), Some([3u8; 32]));
        assert!(!store.add_path("nope:1", "x:1").unwrap());
    }

    #[test]
    fn ak4_ssh_path_strings_are_read() {
        assert_eq!(ssh_path("nas:47100@ssh"), Some(("nas", 47100)));
        assert_eq!(ssh_path("nas:47100"), None);
        assert_eq!(ssh_path("nas@ssh"), None);
    }

    #[test]
    fn ak4_ssh_path_builds_a_stdio_tunnel_through_ssh_command() {
        let Ok(line) = ssh_line("nas", 47100) else {
            // The client check needs a local `ssh` with post-quantum key exchange.
            return;
        };
        let argv = line.argv();
        let w = argv.iter().position(|a| a == "-W").unwrap();
        assert_eq!(argv[w + 1], "127.0.0.1:47100");
        assert_eq!(argv.last().unwrap(), "nas");
        assert!(!argv.iter().any(|a| a == "-L"), "no local port is opened");
    }
}
