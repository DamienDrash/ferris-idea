//! The window accepts paired devices for its local project (`SPEC-0376`): the listener of
//! `serve --pair` on the backend in the window's own process, so a device works with the window's
//! unsaved buffers. The key store, the device list and the device audit log are those of
//! `serve --pair`; nothing listens until the person starts a pairing.

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

pub use ferris_idea_pairing::audit::{read_log, rights_in_words};
pub use ferris_idea_pairing::{Console, Device};
use ferris_idea_pairing::{
    KeyError, Limits, ListenError, ListenOptions, Running, Side, Store, Timing, listen,
};
use ferris_idea_session::Backend;

/// The reason in the audit log when the window's project closes (`SPEC-0376` behaviour 12).
pub const WINDOW_CLOSED: &str = "window-closed";
/// The reason when the person switches remote access off in the window (behaviour 11).
pub const ACCESS_OFF: &str = "access-off";

/// The address the window binds unless the person allows the network: loopback, a free port
/// (behaviour 3).
pub fn loopback() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 0))
}

/// What the person chose in the pairing dialog.
pub struct Access {
    /// The address to bind: [`loopback`], or one of this machine's addresses with
    /// `allow_network`.
    pub addr: SocketAddr,
    /// *Reachable from the network* was ticked (behaviour 3).
    pub allow_network: bool,
    /// Pair with a QR link instead of the short code (behaviour 5).
    pub qr: bool,
    /// The key store of `serve --pair` ([`store`]).
    pub store: Store,
    /// The folder whose `remote/audit.jsonl` takes the lines of device sessions: the one
    /// `serve --pair` writes (behaviour 4).
    pub audit_dir: PathBuf,
    /// Shows the code or the link, asks for the digits and the rights.
    pub console: Arc<dyn Console>,
}

/// Why the window does not accept devices.
#[derive(Debug, thiserror::Error)]
pub enum AcceptError {
    /// The project is not served by a backend in this process (behaviour 1).
    #[error(
        "Pair a device needs a local project opened through the in-process backend (Settings › \
         Appearance & Behavior › System Settings); {0} is not one"
    )]
    NotLocal(String),
    /// The window already accepts devices for this project (behaviour 2).
    #[error("this project already accepts devices on {0}")]
    AlreadyOn(SocketAddr),
    /// The project is shared with guests (`SPEC-0323` behaviour 107).
    #[error("this project is shared; stop sharing it before you pair a device of your own")]
    Shared,
    /// A wildcard or IPv4-mapped address (behaviour 3).
    #[error("{0} is not an address of this machine; pick one of its addresses")]
    NotAnAddress(SocketAddr),
    /// The listener could not start, for example because the port is in use (behaviours 3, 4).
    #[error(transparent)]
    Listen(#[from] ListenError),
}

/// The key store the window shares with `serve --pair`: `<config>/remote` (behaviour 4), in the
/// keychain unless `FERRIS_IDEA_KEY_FILE` chooses the file store, as for paired hosts.
pub fn store(config_dir: &Path) -> Result<Store, KeyError> {
    Store::open(
        Side::Serve,
        &config_dir.join("remote"),
        ferris_idea_core::product_var_os("FERRIS_IDEA_KEY_FILE").is_some(),
    )
}

/// The paired devices of [`store`] for a page that only shows them: their list is read, the key
/// store is not opened, so no keychain is asked.
pub fn listed_devices(config_dir: &Path) -> Result<Vec<Device>, KeyError> {
    ferris_idea_pairing::listed_devices(&config_dir.join("remote"))
}

/// Remote access of a window, as its status bar and device list show it (behaviours 10, 11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessState {
    /// The address the listener is bound to.
    pub addr: SocketAddr,
    /// Whether it is reachable from the network.
    pub network: bool,
    /// Whether a pairing window is open.
    pub pairing: bool,
    /// The connected devices, as `device:<fingerprint>:<name>`.
    pub devices: Vec<String>,
    /// The project is shared with guests (`SPEC-0323` v29); else these are the person's own devices.
    pub shared: bool,
}

/// The window's listener for one project; dropping it closes every device session with
/// [`WINDOW_CLOSED`] (behaviour 12).
pub struct WindowAccess(Arc<Shared>);

struct Shared {
    running: Running,
    backend: Backend,
    network: bool,
    shared: bool,
}

/// The listeners of this process's windows, for `remote_access_status` (behaviour 13).
static LISTENERS: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

/// The state of every window listener of this process that accepts devices (behaviour 13).
pub fn window_listeners() -> Vec<AccessState> {
    let mut all = LISTENERS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|w| w.strong_count() > 0);
    all.iter()
        .filter_map(Weak::upgrade)
        .filter_map(|s| s.state())
        .collect()
}

impl Shared {
    fn state(&self) -> Option<AccessState> {
        if self.running.stopped() {
            return None;
        }
        Some(AccessState {
            addr: self.running.addr,
            network: self.network,
            pairing: self.running.pairing_open(),
            devices: self.backend.connected_peers("device:"),
            shared: self.shared,
        })
    }
}

impl WindowAccess {
    /// Starts accepting devices on `backend` (behaviours 2–8).
    pub fn start(backend: &Backend, access: Access) -> Result<Self, AcceptError> {
        Self::start_as(backend, access, false)
    }

    /// The same for the guests of a shared project, whose list `access.store` is (`SPEC-0323` behaviour
    /// 109).
    pub(crate) fn start_shared(backend: &Backend, access: Access) -> Result<Self, AcceptError> {
        Self::start_as(backend, access, true)
    }

    fn start_as(backend: &Backend, access: Access, shared: bool) -> Result<Self, AcceptError> {
        if is_wildcard(&access.addr) {
            return Err(AcceptError::NotAnAddress(access.addr));
        }
        backend.audit_devices_in(&access.audit_dir);
        let running = listen(
            ListenOptions {
                addr: access.addr,
                allow_network: access.allow_network,
                // The person asked for a pairing: the window opens even with devices paired.
                new_device: true,
                qr: access.qr,
                timing: Timing::default(),
                limits: Limits::default(),
            },
            access.store,
            backend.clone(),
            access.console,
        )?;
        let shared = Arc::new(Shared {
            running,
            backend: backend.clone(),
            network: access.allow_network,
            shared,
        });
        LISTENERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Arc::downgrade(&shared));
        Ok(Self(shared))
    }

    /// The address the listener is bound to.
    pub fn addr(&self) -> SocketAddr {
        self.0.running.addr
    }

    /// The state for the status bar and the device list; `None` once the listener has ended,
    /// for example after `serve --access-off` on the shared store.
    pub fn state(&self) -> Option<AccessState> {
        self.0.state()
    }

    /// A new pairing window on the same address; `false` while a device is being paired.
    pub(crate) fn open_pairing(&self, qr: bool) -> Result<bool, AcceptError> {
        Ok(self.0.running.open_pairing(qr)?)
    }

    /// The list of devices this listener lets in.
    pub(crate) fn guests(&self) -> &Store {
        self.0.running.store()
    }

    /// Stops the listener and ends every device session within a second, with `why` in the
    /// audit log.
    pub fn stop(&self, why: &str) {
        self.0.running.stop_because(why);
    }
}

impl Drop for WindowAccess {
    fn drop(&mut self) {
        self.0.running.stop_because(WINDOW_CLOSED);
    }
}

/// The modules of the QR symbol of a pairing link, row by row (`true` dark), with its width; the
/// window draws them itself (`SPEC-0376` behaviour 5).
pub fn qr_modules(link: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcode::QrCode::new(link.as_bytes()).ok()?;
    let width = code.width();
    let dark = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Some((width, dark))
}

fn is_wildcard(addr: &SocketAddr) -> bool {
    match addr.ip() {
        IpAddr::V4(ip) => ip.is_unspecified(),
        IpAddr::V6(ip) => ip.is_unspecified() || ip.to_ipv4_mapped().is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_and_mapped_addresses_are_not_addresses_of_this_machine() {
        for a in ["0.0.0.0:1", "[::]:1", "[::ffff:127.0.0.1]:1"] {
            assert!(is_wildcard(&a.parse().unwrap()), "{a}");
        }
        for a in ["127.0.0.1:0", "[::1]:0", "192.168.1.2:47100"] {
            assert!(!is_wildcard(&a.parse().unwrap()), "{a}");
        }
        assert!(loopback().ip().is_loopback());
    }
}
