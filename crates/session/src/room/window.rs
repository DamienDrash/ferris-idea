//! The room of a project shared from its own window (`SPEC-0323` v29 behaviours 107 to 113): only the
//! window begins it, lets people in and ends it, and nothing of it reaches the disk.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use super::access::{Access, Member, Role, person_of};
use super::bind::{RoomConfig, Rooms, bind_as, leave_sessions_of, no_room};
use super::keep::{RoomFiles, RoomKeeper};
use super::{Handle, invalid};
use crate::backend::Backend;
use crate::rpc::RpcError;

/// The most content of deleted files the room of a window keeps (`SPEC-0323` behaviour 112).
pub const MAX_KEPT: usize = 64 << 20;

/// Why `room.create` is refused on a window's backend (behaviour 107).
pub(super) const ONLY_THE_WINDOW: &str =
    "a project of this computer is shared by the person at it, in the window's Share dialog";

/// The contents a room keeps while it lives, in memory. The journal is in the room itself.
#[derive(Default)]
struct MemoryFiles(Mutex<(HashMap<String, Vec<u8>>, usize)>);

impl MemoryFiles {
    fn lock(&self) -> MutexGuard<'_, (HashMap<String, Vec<u8>>, usize)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl RoomFiles for MemoryFiles {
    fn sealed(&self) -> bool {
        false
    }

    fn in_memory(&self) -> bool {
        true
    }

    fn meta(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }

    fn set_meta(&self, _text: &str) -> io::Result<()> {
        Ok(())
    }

    fn journal(&self, _each: &mut dyn FnMut(&[u8])) -> io::Result<()> {
        Ok(())
    }

    fn append(&self, _lines: &[String]) -> io::Result<()> {
        Ok(())
    }

    fn rewrite(&self, _lines: &[String]) -> io::Result<()> {
        Ok(())
    }

    fn keep(&self, id: &str, bytes: &[u8]) -> io::Result<()> {
        let mut kept = self.lock();
        if kept.0.contains_key(id) {
            return Ok(());
        }
        if kept.1.saturating_add(bytes.len()) > MAX_KEPT {
            return Err(io::Error::other(format!(
                "the shared project already keeps {} MiB of deleted files, so this one is not deleted; \
                 the person sharing it can delete it",
                MAX_KEPT >> 20
            )));
        }
        kept.1 += bytes.len();
        kept.0.insert(id.to_owned(), bytes.to_vec());
        Ok(())
    }

    fn kept(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.lock().0.get(id).cloned())
    }
}

/// New, empty files for every room.
struct MemoryKeeper;

impl RoomKeeper for MemoryKeeper {
    fn open(&self, _dir: &Path) -> io::Result<Arc<dyn RoomFiles>> {
        Ok(Arc::<MemoryFiles>::default())
    }
}

/// The room of a window's own backend. Cloning shares it; the backend keeps nothing of it but the
/// method names once it has ended.
#[derive(Clone)]
pub struct WindowRoom {
    rooms: Handle,
    backend: Backend,
}

impl WindowRoom {
    /// Binds the `room` family to the window's `backend`, without a room. Once per backend.
    pub fn bind(backend: &Backend, cfg: RoomConfig) -> Self {
        Self {
            rooms: bind_as(backend, cfg, Some(Arc::new(MemoryKeeper))),
            backend: backend.clone(),
        }
    }

    /// Whether the project has its room now.
    pub fn open(&self) -> bool {
        self.rooms.has_room()
    }

    /// Makes the room called `name`; the window's session is its admin, shown as `owner`
    /// (behaviour 107).
    pub fn begin(&self, name: &str, owner: &str) -> Result<(), RpcError> {
        let root = self
            .backend
            .served_folder()
            .ok_or_else(|| invalid("this window serves no folder"))?;
        let mut person = person_of(&self.backend.config().peer);
        person.name = owner.to_owned();
        self.rooms.name_owner(owner);
        self.rooms.begin(&self.backend, &root, name, &person)?;
        self.backend
            .device_event("room.begin", Some(name), "shared from the window");
        Ok(())
    }

    /// Gives `peer`, a device's name as its connection has it, a place with `role`: a new guest, or
    /// another role for one who is there, whose sessions end and come back with it (behaviours 108,
    /// 111). Nobody but the window is an admin.
    pub fn seat(&self, peer: &str, role: Role) -> Result<(), RpcError> {
        if role > Role::Runner {
            return Err(invalid("only the person sharing the project manages it"));
        }
        let person = person_of(peer);
        let since = self.rooms.now();
        let old = self.change(&person.id, "role changed", |access| {
            let old = access.role(&person.id);
            access.removed.remove(&person.id);
            access.members.insert(
                person.id.clone(),
                Member {
                    name: person.name.clone(),
                    role,
                    since,
                    chosen: true,
                },
            );
            Ok(old)
        })?;
        self.backend.device_event(
            "room.set_role",
            Some(&person.id),
            &format!("role {} -> {}", old.map_or("none", Role::name), role.name()),
        );
        Ok(())
    }

    /// Takes the person with `peer`'s name out; nothing but [`Self::seat`] lets them in again.
    pub fn unseat(&self, peer: &str) -> Result<(), RpcError> {
        let id = person_of(peer).id;
        self.change(&id, "removed", |access| access.remove(&id))?;
        self.backend.device_event("room.remove", Some(&id), "ok");
        Ok(())
    }

    fn change<T>(
        &self,
        id: &str,
        why: &str,
        change: impl FnOnce(&mut Access) -> Result<T, RpcError>,
    ) -> Result<T, RpcError> {
        if id == person_of(&self.backend.config().peer).id {
            return Err(invalid("the person sharing the project keeps their place"));
        }
        let (done, ended) = self.rooms.with(|room| {
            let done = change(&mut room.meta.access)?;
            Ok((done, leave_sessions_of(room, id)))
        })?;
        for sid in ended {
            self.backend.end_session_now(&sid, why);
        }
        Ok(done)
    }

    /// Ends the room (behaviour 112). Whoever is still connected goes first, then what they typed is
    /// saved, then the room is gone with its members, history and kept contents. The window's session
    /// and its documents stay.
    pub fn end(&self) -> Result<(), RpcError> {
        if !self.open() {
            return Err(no_room());
        }
        self.backend.end_other_sessions("sharing ended");
        self.backend.autosave_room();
        self.backend.leave_room();
        self.rooms.forget();
        self.backend.device_event("room.end", None, "sharing ended");
        Ok(())
    }

    /// The rooms, to flush them in a test.
    #[doc(hidden)]
    pub fn rooms(&self) -> &Rooms {
        &self.rooms
    }
}
