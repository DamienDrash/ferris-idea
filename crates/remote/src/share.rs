//! Sharing a project of this computer from its window (`SPEC-0323` v29 behaviours 107 to 112): the room
//! of the window's backend and a listener for guests alone, which begin and end together.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ferris_idea_pairing::{Console, Store};
use ferris_idea_session::room::access::Role;
use ferris_idea_session::room::{RoomConfig, WindowRoom};
use ferris_idea_session::{Backend, Right};

use crate::accept::{Access, AccessState, WindowAccess};

/// Why the project is not shared, or a guest's place not changed.
#[derive(Debug, thiserror::Error)]
pub enum ShareError {
    /// Another machine serves the project.
    #[error("only a project of this computer is shared from its window; {0} is not one")]
    NotLocal(String),
    /// Nobody shares it now.
    #[error("this project is not shared")]
    NotShared,
    /// A device is being let in right now.
    #[error("somebody is being let in right now; finish that first")]
    Busy,
    /// The listener.
    #[error(transparent)]
    Accept(#[from] crate::accept::AcceptError),
    /// The room or the list of guests.
    #[error("{0}")]
    Failed(String),
}

fn failed(e: impl std::fmt::Display) -> ShareError {
    ShareError::Failed(e.to_string())
}

/// How often a sharing looks whether its listener was switched off elsewhere.
const LOOK: Duration = Duration::from_millis(50);

/// The name of the computer's account, which its person has in the room.
pub fn account_name() -> String {
    ["USER", "USERNAME"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Owner".into())
}

/// The role that `rights` stand for: the person chose a role, and the rights are its own. Anything else
/// gives less, never more, and nobody but the window is an admin.
fn role_for(rights: &[Right]) -> Role {
    Role::cap(rights).unwrap_or(Role::Viewer).min(Role::Runner)
}

fn names(role: Role) -> Vec<String> {
    let rights = role.rights();
    rights.iter().map(|r| r.name().to_owned()).collect()
}

/// The person's console for the listener. Whoever it lets in has a place in the room before the listener
/// stores the device, so a guest's first connection finds it (behaviour 108).
struct Door {
    person: Arc<dyn Console>,
    room: WindowRoom,
    /// The fingerprint whose digits matched; one device pairs at a time.
    matched: Mutex<Option<String>>,
}

impl Door {
    fn matched(&self) -> MutexGuard<'_, Option<String>> {
        self.matched.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Console for Door {
    fn show(&self, line: &str) {
        self.person.show(line);
    }

    fn confirm(&self, device: &str, fingerprint: &str, digits: &str) -> bool {
        *self.matched() = None;
        let same = self.person.confirm(device, fingerprint, digits);
        *self.matched() = same.then(|| fingerprint.to_owned());
        same
    }

    fn rights(&self, device: &str, offered: &[Right]) -> Vec<Right> {
        self.rights_or_cancel(device, offered).unwrap_or_default()
    }

    fn rights_or_cancel(&self, device: &str, offered: &[Right]) -> Option<Vec<Right>> {
        let fingerprint = self.matched().take()?;
        let chosen = self.person.rights_or_cancel(device, offered)?;
        let role = role_for(&chosen);
        if let Err(e) = (self.room).seat(&format!("device:{fingerprint}:{device}"), role) {
            self.person
                .show(&format!("{device} was not let in: {}", e.message));
            return None;
        }
        Some(role.rights())
    }

    fn pairing_link(&self, link: &str) {
        self.person.pairing_link(link);
    }

    fn address_held(&self, addr: SocketAddr) {
        self.person.address_held(addr);
    }
}

struct Both {
    access: WindowAccess,
    room: WindowRoom,
    /// Set while and after the room ends, so that it ends once and never a later sharing's.
    over: Mutex<bool>,
}

impl Both {
    /// The listener and the guests' sessions first, then the room (behaviour 112).
    fn end(&self, why: &str) {
        let mut over = self.over.lock().unwrap_or_else(|e| e.into_inner());
        if *over {
            return;
        }
        self.access.stop(why);
        let _ = self.room.end();
        *over = true;
    }
}

/// A project that is being shared; dropping it ends the sharing.
pub struct Sharing(Arc<Both>);

impl Sharing {
    /// Makes the room on `room` and lets guests in as `access` says, whose `store` is the computer's own:
    /// its log takes the lines and its switch ends the sharing, its devices do not get in (behaviours 107,
    /// 109). Without a listener there is no room either.
    pub fn start(
        backend: &Backend,
        room: &WindowRoom,
        name: &str,
        access: Access,
    ) -> Result<Self, ShareError> {
        room.begin(name, &account_name())
            .map_err(|e| failed(e.message))?;
        let door = Door {
            person: access.console,
            room: room.clone(),
            matched: Mutex::default(),
        };
        let access = Access {
            store: Store::for_guests(access.store),
            console: Arc::new(door),
            ..access
        };
        let access = match WindowAccess::start_shared(backend, access) {
            Ok(on) => on,
            Err(e) => {
                let _ = room.end();
                return Err(e.into());
            }
        };
        let both = Arc::new(Both {
            access,
            room: room.clone(),
            over: Mutex::new(false),
        });
        // `serve --access-off` and the tool `remote_access_off` end the listener by themselves.
        let watched = Arc::downgrade(&both);
        std::thread::spawn(move || {
            while let Some(both) = watched.upgrade() {
                if both.access.state().is_none() {
                    both.end(crate::accept::ACCESS_OFF);
                    return;
                }
                drop(both);
                std::thread::sleep(LOOK);
            }
        });
        Ok(Self(both))
    }

    /// The address guests connect to.
    pub fn addr(&self) -> SocketAddr {
        self.0.access.addr()
    }

    /// The listener's state; `None` once the sharing is over.
    pub fn state(&self) -> Option<AccessState> {
        self.0.access.state()
    }

    /// A new code, or link with `qr`, for one more guest (behaviour 108).
    pub fn invite(&self, qr: bool) -> Result<(), ShareError> {
        self.state().ok_or(ShareError::NotShared)?;
        match self.0.access.open_pairing(qr)? {
            true => Ok(()),
            false => Err(ShareError::Busy),
        }
    }

    /// Gives the guest `fingerprint` the role `role` and their device its rights (behaviour 111). The
    /// lesser of the two counts at every moment between.
    pub fn set_role(&self, fingerprint: &str, role: Role) -> Result<(), ShareError> {
        let store = self.0.access.guests();
        let device = (store.devices().map_err(failed)?.into_iter())
            .find(|d| d.fingerprint == fingerprint)
            .ok_or_else(|| failed("this guest is not here any more"))?;
        let role = role.min(Role::Runner);
        let peer = format!("device:{fingerprint}:{}", device.name);
        let seat = || self.0.room.seat(&peer, role).map_err(|e| failed(e.message));
        let give = || {
            store
                .set_rights(fingerprint, &names(role), "window")
                .map_err(failed)
        };
        if device.rights.len() > names(role).len() {
            seat()?;
            give()?;
        } else {
            give()?;
            seat()?;
        }
        Ok(())
    }

    /// Sends the guest `fingerprint` out; only a new code lets the device in again (behaviour 111).
    pub fn dismiss(&self, fingerprint: &str) -> Result<(), ShareError> {
        self.0
            .access
            .guests()
            .forget_device(fingerprint)
            .map_err(failed)?;
        let peer = format!("device:{fingerprint}");
        self.0.room.unseat(&peer).map_err(|e| failed(e.message))
    }

    /// Ends the sharing with `why` in the log (behaviour 112).
    pub fn stop(&self, why: &str) {
        self.0.end(why);
    }
}

impl Drop for Sharing {
    fn drop(&mut self) {
        self.0.end(crate::accept::WINDOW_CLOSED);
    }
}

/// Binds the room family to a window's backend, without a room.
pub(crate) fn window_room(backend: &Backend) -> WindowRoom {
    WindowRoom::bind(backend, RoomConfig::default())
}
