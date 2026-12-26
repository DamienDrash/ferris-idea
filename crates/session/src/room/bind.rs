//! The `room.*` methods of `ferris-idea serve` (`SPEC-0323` behaviour 28), the session gate and the
//! pump that carries everything a room sends out, outside the locks.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::access::{self, Admission, Audience, Kind, Member, Person, Role, person_of};
use super::keep::{PlainKeeper, RoomFiles, RoomKeeper};
use super::{
    Body, Handle, Meta, Out, Participant, Room, dir_of, invalid, load, load_meta, not_granted,
};
use crate::backend::{
    Backend, Call, OpenRoom, Right, RoomLink, RoomSeat, SIGNED_IN, SessionHandle,
};
use crate::docs::{SetChange, StoreRecord, StoreSink};
use crate::hello::hex;
use crate::ot::{TextOp, text_hash};
use crate::reattach::private_dir;
use crate::rpc::{ErrorCode, RpcError};

#[path = "comments.rs"]
mod comments;
#[path = "release.rs"]
mod release;

/// The clock of a room: Unix milliseconds.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The most text in one comment.
const MAX_COMMENT: usize = 16 << 10;
/// The most comments a room keeps.
const MAX_COMMENTS: usize = 10_000;
/// The most entries one history answer returns.
const MAX_LIST: usize = 1000;
/// The most text both sides of one `room.diff` answer carry together, so the answer stays below
/// the session's 1 MiB (`SPEC-0323` v9 behaviour 63).
const MAX_DIFF_TEXT: usize = 448 << 10;
/// The most files one `room.restore` brings back (`SPEC-0323` v9 behaviour 64).
const MAX_RESTORE_DOCS: usize = 200;
/// How often modified documents are saved (`SPEC-0323` behaviour 6).
const SAVE_MS: u64 = 1000;
/// Presence updates per second and session (`SPEC-0323` behaviour 21).
const PRESENCE_PER_SECOND: u32 = 30;

/// The limits of a room.
#[derive(Clone)]
pub struct RoomConfig {
    /// The clock.
    pub now: Clock,
    /// How long a lost participant is shown as away.
    pub away_limit_ms: u64,
    /// How long the journal keeps entries.
    pub retention_ms: u64,
    /// The most journal entries.
    pub max_entries: usize,
    /// How often the pump looks after links, away states and saving.
    pub tick: Duration,
    /// Saves modified documents every tick (`SPEC-0323` behaviour 6); off only for tests that
    /// need unsaved edits to stay unsaved.
    pub autosave: bool,
}

impl Default for RoomConfig {
    fn default() -> Self {
        Self {
            now: Arc::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64)
            }),
            away_limit_ms: 60_000,
            retention_ms: 30 * 24 * access::HOUR_MS,
            max_entries: 200_000,
            tick: Duration::from_millis(200),
            autosave: true,
        }
    }
}

#[derive(Default)]
struct Inner {
    room: Option<Room>,
    files: Option<Arc<dyn RoomFiles>>,
}

/// The rooms of a backend (one per project folder; a backend serves one project).
pub struct Rooms {
    cfg: RoomConfig,
    state_dir: Option<std::path::PathBuf>,
    keeper: Arc<dyn RoomKeeper>,
    /// The room of a window's own backend: made by the window alone (`SPEC-0323` behaviour 107).
    window: bool,
    /// The name the window's person has in the room.
    owner: Mutex<Option<String>>,
    inner: Mutex<Inner>,
    wake: Condvar,
    /// One flush at a time, so nothing written can overtake something queued earlier.
    flushing: Mutex<()>,
    /// The generation of the metadata last written to `room.json`; held while writing it, by the
    /// pump and by a removal, which does not wait for the pump (`SPEC-0323` behaviour 16).
    meta_written: Mutex<u64>,
    /// The last failed write that was said, so a full disk does not say it at every edit.
    said: Mutex<String>,
    /// When modified documents were last saved.
    saved: AtomicU64,
}

fn random<const N: usize>() -> Result<[u8; N], RpcError> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b)
        .map_err(|e| RpcError::new(ErrorCode::Internal, format!("no random numbers: {e}")))?;
    Ok(b)
}

fn unreadable(e: std::io::Error) -> RpcError {
    crate::backend::log(&format!("the project's room cannot be opened: {e}"));
    RpcError::new(
        ErrorCode::Unavailable,
        "this project's room cannot be opened, so nobody is let into the project; nothing was changed",
    )
    .hint("the server's log says which file or key is the reason")
}

pub(super) fn no_room() -> RpcError {
    RpcError::new(ErrorCode::NotFound, "this project has no room")
        .hint("create it with room.create")
}

fn str_of<'a>(params: &'a Value, name: &str) -> Result<&'a str, RpcError> {
    params[name]
        .as_str()
        .ok_or_else(|| RpcError::new(ErrorCode::Invalid, format!("`{name}` is missing")))
}

fn backend_of(call: &Call) -> Result<Backend, RpcError> {
    call.session
        .backend_now()
        .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "the backend has stopped"))
}

/// The secret of a link given as `ferris-idea://room/<id>#<secret>` or bare.
fn secret_of(link: &str) -> &str {
    link.rsplit_once('#').map_or(link, |(_, s)| s)
}

impl Rooms {
    pub(super) fn now(&self) -> u64 {
        (self.cfg.now)()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sink(self: &Handle) -> StoreSink {
        let me = Arc::clone(self);
        Arc::new(move |record: StoreRecord| {
            let now = me.now();
            let mut inner = me.lock();
            if let Some(room) = inner.room.as_mut() {
                room.absorb(record, now);
            }
            drop(inner);
            me.wake.notify_all();
        })
    }

    pub(super) fn with<T>(
        &self,
        f: impl FnOnce(&mut Room) -> Result<T, RpcError>,
    ) -> Result<T, RpcError> {
        let mut inner = self.lock();
        let room = inner.room.as_mut().ok_or_else(no_room)?;
        let out = f(room);
        drop(inner);
        self.wake.notify_all();
        out
    }

    /// Carries everything queued out of the room now (the pump does this all the time; tests and
    /// a shutdown can force it).
    pub fn flush(&self, backend: &Backend) {
        let _one = self.flushing.lock().unwrap_or_else(|e| e.into_inner());
        let (mut out, files) = {
            let mut inner = self.lock();
            let out = inner
                .room
                .as_mut()
                .map(|r| std::mem::take(&mut r.out))
                .unwrap_or_default();
            (out, inner.files.clone())
        };
        let ends: Vec<(String, &'static str)> = out
            .iter()
            .filter_map(|o| match o {
                Out::End(sid, why) => Some((sid.clone(), *why)),
                _ => None,
            })
            .collect();
        // Entries that follow each other are one write.
        let mut lines = Vec::new();
        let mut rest = out.drain(..).peekable();
        while let Some(o) = rest.next() {
            match o {
                Out::Notify(s, method, params) => s.notify(method, params),
                Out::End(..) => {}
                Out::Journal(line) => {
                    lines.push(line);
                    if matches!(rest.peek(), Some(Out::Journal(_))) {
                        continue;
                    }
                    let lines = std::mem::take(&mut lines);
                    if let Some(f) = &files {
                        self.say("the journal", f.append(&lines));
                    }
                }
                Out::Meta(generation, text) => {
                    if let Some(f) = &files {
                        self.say("room.json", self.write_meta(&**f, generation, &text));
                    }
                }
                Out::Rewrite(lines) => {
                    if let Some(f) = &files {
                        self.say("the journal", f.rewrite(&lines));
                    }
                }
            }
        }
        for (sid, why) in ends {
            backend.end_session_now(&sid, why);
        }
    }

    /// Says on standard error that a write of the room's failed, once until another one does.
    fn say(&self, what: &str, done: std::io::Result<()>) {
        let mut said = self.said.lock().unwrap_or_else(|e| e.into_inner());
        match done.map_err(|e| format!("{what} of the room is not written: {e}")) {
            Ok(()) => {}
            Err(e) if *said == e => {}
            Err(e) => {
                crate::backend::log(&e);
                *said = e;
            }
        }
    }

    /// The files of the room of `root`. Why they cannot be opened stands in the server's log; a
    /// session, which may be a guest's, learns that they cannot (`SPEC-0323` v25 behaviour 103).
    fn files_of(&self, state: &Path, root: &Path) -> Result<Arc<dyn RoomFiles>, RpcError> {
        self.keeper.open(&dir_of(state, root)).map_err(unreadable)
    }

    /// Writes the metadata of `generation` to `room.json` and syncs it, unless a newer one is
    /// there already.
    fn write_meta(
        &self,
        files: &dyn RoomFiles,
        generation: u64,
        text: &str,
    ) -> std::io::Result<()> {
        let mut last = self.meta_written.lock().unwrap_or_else(|e| e.into_inner());
        if generation <= *last {
            return Ok(());
        }
        files.set_meta(text)?;
        *last = generation;
        Ok(())
    }

    /// Holds the pump's flush lock until the guard drops, so a test can show what does not wait
    /// for the pump.
    #[doc(hidden)]
    pub fn hold_flush(&self) -> MutexGuard<'_, ()> {
        self.flushing.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Looks after expired links, lost participants and retention once.
    pub fn tick(&self, backend: &Backend) {
        let now = self.now();
        let handles: Vec<(String, SessionHandle)> = {
            let inner = self.lock();
            let Some(room) = &inner.room else {
                return;
            };
            room.participants
                .iter()
                .map(|(sid, p)| (sid.clone(), p.session.clone()))
                .collect()
        };
        let states: Vec<(String, bool, bool)> = handles
            .into_iter()
            .map(|(sid, h)| {
                let (alive, connected) = (h.alive(), h.connected());
                (sid, alive, connected)
            })
            .collect();
        {
            let mut inner = self.lock();
            let Some(room) = inner.room.as_mut() else {
                return;
            };
            for (sid, alive, connected) in states {
                if !alive {
                    room.leave(&sid);
                    continue;
                }
                let Some(p) = room.participants.get_mut(&sid) else {
                    continue;
                };
                let (was_gone, was_away) = (p.gone, p.away_since.is_some());
                if connected {
                    p.away_since = None;
                    p.gone = false;
                } else {
                    let since = *p.away_since.get_or_insert(now);
                    if now.saturating_sub(since) >= self.cfg.away_limit_ms {
                        p.gone = true;
                    }
                }
                let (gone, away) = (p.gone, p.away_since.is_some());
                // The others learn every change of state (`SPEC-0323` v4 behaviours 10, 21).
                if gone && !was_gone {
                    let p = p.clone();
                    room.announce_left(&p, Some(&sid));
                } else if (was_gone && !gone) || away != was_away {
                    let method = if was_gone {
                        "room.joined"
                    } else {
                        "room.presence"
                    };
                    if let Some((view, public)) = room.views(&sid) {
                        room.announce(method, &view, &public, Some(&sid));
                    }
                }
            }
            let ended: Vec<String> = room
                .participants
                .iter()
                .filter(|(_, p)| {
                    p.link
                        .as_ref()
                        .is_some_and(|l| !room.meta.access.link_live(l, now))
                        || p.expires.is_some_and(|e| now >= e)
                })
                .map(|(sid, _)| sid.clone())
                .collect();
            for sid in ended {
                room.leave(&sid);
                room.out.push(Out::End(sid, "link ended"));
            }
            // What a sign-in started ends with it, and nothing waits for its return (v26 behaviour
            // 102).
            let signed_out: Vec<String> = room
                .participants
                .iter()
                .filter(|(_, p)| p.sign_in.as_ref().is_some_and(|s| !s.live()))
                .map(|(sid, _)| sid.clone())
                .collect();
            for sid in signed_out {
                room.leave(&sid);
                room.out.push(Out::End(sid, "signed out"));
            }
            room.meta.access.drop_ended_sign_ins();
            room.prune(now, self.cfg.retention_ms);
        }
        if self.cfg.autosave && now.saturating_sub(self.saved.load(Ordering::Relaxed)) >= SAVE_MS {
            self.saved.store(now, Ordering::Relaxed);
            backend.autosave_room();
        }
        self.flush(backend);
    }

    fn make(self: &Handle, root: &Path) -> Result<Arc<dyn RoomFiles>, RpcError> {
        if self.window {
            return self.keeper.open(root).map_err(unreadable);
        }
        let state = self
            .state_dir
            .as_ref()
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no state folder for a room"))?;
        let dir = |p: &Path| {
            private_dir(p)
                .map_err(|e| RpcError::new(ErrorCode::Internal, format!("room folder: {e:?}")))
        };
        dir(state)?;
        dir(&state.join("rooms"))?;
        self.files_of(state, root)
    }

    /// Makes the project's room with `person` as its admin.
    pub(super) fn begin(
        self: &Handle,
        backend: &Backend,
        root: &Path,
        name: &str,
        person: &Person,
    ) -> Result<(), RpcError> {
        let now = self.now();
        let id = hex(&random::<16>()?);
        let files = self.make(root)?;
        {
            let mut inner = self.lock();
            // One that appeared since the project was opened is not written over either.
            if inner.room.is_some() || files.meta().map_err(unreadable)?.is_some() {
                return Err(RpcError::new(
                    ErrorCode::Conflict,
                    "this project already has a room",
                ));
            }
            let mut access = access::Access::default();
            access.members.insert(
                person.id.clone(),
                access::Member {
                    name: person.name.clone(),
                    role: Role::Admin,
                    since: now,
                    chosen: true,
                },
            );
            let meta = Meta {
                id,
                name: name.to_owned(),
                created: now,
                next_seq: 0,
                next_group: 0,
                next_comment: 0,
                access,
                comments: Vec::new(),
            };
            let room = Room::new(meta, Default::default(), self.cfg.max_entries);
            // A room that is not on the disk would be gone with the next start.
            if let Some((generation, text)) = room.meta_snapshot() {
                self.write_meta(&*files, generation, &text).map_err(|e| {
                    RpcError::new(ErrorCode::Internal, format!("no room made: {e}"))
                })?;
            }
            inner.room = Some(room);
            inner.files = Some(Arc::clone(&files));
        }
        backend.enter_room((self.sink(), files));
        Ok(())
    }

    /// Whether there is a room now.
    pub(super) fn has_room(&self) -> bool {
        self.lock().room.is_some()
    }

    /// The name of the window's person (`SPEC-0323` behaviour 107).
    pub(super) fn name_owner(&self, name: &str) {
        *self.owner.lock().unwrap_or_else(|e| e.into_inner()) = Some(name.to_owned());
    }

    /// Drops the room and what waits to go out of it (`SPEC-0323` behaviour 112).
    pub(super) fn forget(&self) {
        let _one = self.flushing.lock().unwrap_or_else(|e| e.into_inner());
        *self.lock() = Inner::default();
        *self.meta_written.lock().unwrap_or_else(|e| e.into_inner()) = 0;
    }

    fn admit(
        self: &Handle,
        backend: &Backend,
        session: &SessionHandle,
        token: Option<&str>,
        rights: &[Right],
        peer: &str,
    ) -> Result<Admission, RpcError> {
        let mut person = person_of(peer);
        if self.window && peer == backend.config().peer {
            let owner = self.owner.lock().unwrap_or_else(|e| e.into_inner());
            person.name = owner.clone().unwrap_or(person.name);
        }
        let now = self.now();
        let bytes = random::<8>()?;
        let sign_in = backend.session_sign_in(session.id());
        if sign_in.as_ref().is_some_and(|s| !s.live()) {
            return Err(not_granted("signed out").hint("sign in again"));
        }
        let (admission, narrowed) = self.with(|room| {
            let access = &mut room.meta.access;
            // Two devices may carry one name; the second is told apart by its key.
            let taken = |(id, m): (&String, &Member)| *id != person.id && m.name == person.name;
            if person.kind == Kind::Device && access.members.iter().any(taken) {
                let key = person.id.trim_start_matches("device:");
                person.name = format!(
                    "{} ({})",
                    person.name,
                    key.chars().take(4).collect::<String>()
                );
            }
            let admission = access.join(&person, token, rights, now, Room::guest_person(bytes))?;
            let admission = access.with_sign_in(admission, sign_in.as_ref(), rights);
            room.enter(session.clone(), &admission, rights, sign_in);
            room.save_meta();
            let here = room.participants.get(session.id());
            Ok((admission, here.map_or_else(Vec::new, Participant::rights)))
        })?;
        self.out_if_ended(session);
        backend.narrow_session(session.id(), &narrowed);
        Ok(admission)
    }

    /// Takes a session that said goodbye while it was entering out of the room again.
    fn out_if_ended(&self, session: &SessionHandle) {
        if !session.alive() {
            self.left(session.id());
        }
    }

    fn left(&self, sid: &str) {
        let _ = self.with(|room| {
            room.leave(sid);
            Ok(())
        });
    }
}

impl RoomLink for Handle {
    fn open_room(&self, root: &Path) -> Result<Option<OpenRoom>, RpcError> {
        if self.window {
            return Ok(None);
        }
        let Some(state) = self.state_dir.as_ref() else {
            return Ok(None);
        };
        let files = self.files_of(state, root)?;
        let (keep, most, now) = (self.cfg.retention_ms, self.cfg.max_entries, self.now());
        let Some(room) = load(&*files, keep, most, now).map_err(unreadable)? else {
            return Ok(None);
        };
        let mut inner = self.lock();
        inner.room = Some(room);
        inner.files = Some(Arc::clone(&files));
        drop(inner);
        Ok(Some((self.sink(), files)))
    }

    fn exists(&self) -> bool {
        self.lock().room.is_some()
    }

    fn guest_sessions(&self) -> Vec<String> {
        self.lock().room.as_ref().map_or_else(Vec::new, |room| {
            room.participants
                .keys()
                .filter(|sid| room.is_guest(sid))
                .cloned()
                .collect()
        })
    }

    fn seat(&self, sid: &str) -> Option<RoomSeat> {
        let inner = self.lock();
        let room = inner.room.as_ref()?;
        let p = room.participants.get(sid)?;
        Some(RoomSeat {
            name: p.person.name.clone(),
            client: p.session.client().to_owned(),
            guest: p.is_guest(),
        })
    }

    fn member_may(&self, person: &str, right: Right) -> bool {
        let inner = self.lock();
        let room = inner.room.as_ref();
        room.is_some_and(|room| room.meta.access.rights_now(person).contains(&right))
    }

    fn while_granted(&self, sid: &str, right: Right, act: &mut dyn FnMut()) -> bool {
        let inner = self.lock();
        let granted = inner
            .room
            .as_ref()
            .and_then(|room| room.participants.get(sid))
            .is_some_and(|p| !p.is_guest() && p.rights().contains(&right));
        if granted {
            act();
        }
        granted
    }

    fn notify_members(&self, method: &'static str, params: Value, except: &str) {
        let _ = self.with(|room| {
            room.notify_members(method, &params, except);
            Ok(())
        });
    }

    fn anonymous_link_live(&self, root: &Path, link: &str) -> bool {
        let token = secret_of(link);
        let now = self.now();
        if let Some(room) = self.lock().room.as_ref() {
            return room.meta.access.anonymous_link_live(token, now);
        }
        // The room is loaded by the first session; the credential is checked before that.
        let Some(state) = self.state_dir.as_ref() else {
            return false;
        };
        // Only the links are needed, not the history: whoever knocks has shown nothing yet.
        self.files_of(state, root)
            .ok()
            .and_then(|files| load_meta(&*files).map_err(unreadable).ok().flatten())
            .is_some_and(|meta| meta.access.anonymous_link_live(token, now))
    }

    fn gate(
        &self,
        backend: &Backend,
        session: &SessionHandle,
        peer: &str,
        method: &str,
    ) -> Result<(), RpcError> {
        let (exists, joined, guest) = {
            let inner = self.lock();
            match &inner.room {
                Some(r) => (
                    true,
                    r.participants.contains_key(session.id()),
                    r.is_guest(session.id()),
                ),
                None => (false, false, false),
            }
        };
        // The host's notices name devices and runs (`SPEC-0323` behaviour 21a).
        if guest && method == "notice.list" {
            return Err(not_granted(
                "a guest of the room gets no notices of the host",
            ));
        }
        // Ports name the members' processes (`SPEC-0323` v15 behaviour 81).
        if guest && method.starts_with("port.") {
            return Err(not_granted("a guest of the room sees no ports of the host"));
        }
        if !exists || joined || method.starts_with("session.") || method == "room.join" {
            return Ok(());
        }
        let rights = backend.session_rights(session.id());
        self.admit(backend, session, None, &rights, peer)
            .map(|_| ())
            .map_err(|e| {
                not_granted(format!("this project has a room: {}", e.message))
                    .hint("join it with a link from an admin (room.join)")
            })
    }

    fn left(&self, sid: &str) {
        Rooms::left(self, sid);
    }

    fn next_group(&self) -> u64 {
        self.with(|room| Ok(room.next_group())).unwrap_or(0)
    }
}

fn parse_role(v: &Value) -> Result<Option<Role>, RpcError> {
    match v.as_str() {
        None => Ok(None),
        Some(name) => Role::parse(name)
            .map(Some)
            .ok_or_else(|| RpcError::new(ErrorCode::Invalid, format!("there is no role {name}"))),
    }
}

/// Takes every session of `id` and of its agents out of the room and names them.
pub(super) fn leave_sessions_of(room: &mut Room, id: &str) -> Vec<String> {
    let sids: Vec<String> = room
        .participants
        .iter()
        .filter(|(_, p)| p.person.id == id || p.person.id.ends_with(&format!(">{id}")))
        .map(|(sid, _)| sid.clone())
        .collect();
    for sid in &sids {
        room.leave(sid);
    }
    sids
}

/// Registers the family, attaches the room to `backend`, starts the pump and loads an existing
/// room once the backend's project is known.
pub fn bind(backend: &Backend, cfg: RoomConfig) -> Handle {
    bind_as(backend, cfg, None)
}

/// [`bind`], or with `window` the room of a window's backend, whose files that keeper holds.
pub(super) fn bind_as(
    backend: &Backend,
    cfg: RoomConfig,
    window: Option<Arc<dyn RoomKeeper>>,
) -> Handle {
    let rooms: Handle = Arc::new(Rooms {
        cfg,
        state_dir: backend.config().state_dir.clone(),
        window: window.is_some(),
        owner: Mutex::default(),
        keeper: (window.or_else(|| backend.config().rooms.clone()))
            .unwrap_or_else(|| Arc::new(PlainKeeper)),
        said: Mutex::default(),
        inner: Mutex::new(Inner::default()),
        wake: Condvar::new(),
        flushing: Mutex::new(()),
        meta_written: Mutex::new(0),
        saved: AtomicU64::new(0),
    });
    backend.attach_room(Arc::new(Arc::clone(&rooms)));
    register(backend, &rooms);
    let (weak, pump) = (backend.downgrade(), Arc::clone(&rooms));
    std::thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            {
                let inner = pump.lock();
                let _ = pump.wake.wait_timeout(inner, pump.cfg.tick);
            }
            let Some(backend) = weak.upgrade() else {
                return;
            };
            pump.flush(&backend);
            if last.elapsed() >= pump.cfg.tick {
                last = Instant::now();
                pump.tick(&backend);
            }
        }
    });
    rooms
}

fn register(backend: &Backend, rooms: &Handle) {
    type F = fn(&Handle, &Backend, &Call) -> Result<Value, RpcError>;
    let reg = |name: &str, audited: bool, f: F| {
        let r = Arc::clone(rooms);
        let h = Arc::new(move |call: &Call| {
            let b = backend_of(call)?;
            f(&r, &b, call)
        });
        if audited {
            backend.register_audited("room", name, Right::View, h);
        } else {
            backend.register("room", name, Right::View, h);
        }
    };
    reg("room.create", true, create);
    reg("room.status", false, status);
    reg("room.join", true, join);
    reg("room.leave", false, leave);
    reg("room.share", true, share);
    reg("room.links", false, links);
    reg("room.revoke_link", true, revoke_link);
    reg("room.set_role", true, set_role);
    reg("room.remove", true, remove);
    reg("room.release_challenge", false, release::challenge);
    reg("room.release", true, release::release);
    reg("room.apply", true, apply);
    reg("room.undo", true, |r, b, c| undo(r, b, c, false));
    reg("room.redo", true, |r, b, c| undo(r, b, c, true));
    reg("room.since", false, since);
    reg("room.history", false, history);
    reg("room.version", true, version);
    reg("room.restore", true, restore);
    reg("room.diff", false, diff);
    reg("room.presence", false, presence);
    reg("room.comment", true, comments::comment);
    reg("room.comments", false, comments::comments);
    reg("room.resolve_comment", true, comments::resolve_comment);
    reg("room.delete_comment", true, comments::delete_comment);
}

fn peer_of(backend: &Backend, call: &Call) -> String {
    backend.session_peer(call.session.id())
}

fn create(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    if rooms.window {
        return Err(not_granted(super::window::ONLY_THE_WINDOW));
    }
    let peer = peer_of(backend, call);
    let person = person_of(&peer);
    if Role::cap(&call.rights) != Some(Role::Admin) {
        return Err(not_granted(
            "creating a room needs a session with every right (the owner's)",
        ));
    }
    let name = call.params["name"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            call.root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "project".into());
    rooms.begin(backend, &call.root, &name, &person)?;
    rooms.admit(backend, &call.session, None, &call.rights, &peer)?;
    rooms.flush(backend);
    status(rooms, backend, call)
}

/// `room.status` for a participant: only an admin sees the list of members.
fn status(rooms: &Handle, b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let mut status = rooms.with(|room| Ok(visible_status(b, room, call.session.id())))?;
    if let Some(files) = &rooms.lock().files {
        status["at_rest"] = json!(match (files.in_memory(), files.sealed()) {
            (true, _) => "memory",
            (_, true) => "sealed",
            _ => "plain",
        });
    }
    Ok(status)
}

fn visible_status(backend: &Backend, room: &Room, sid: &str) -> Value {
    let mut status = room.status_for(sid);
    // v32 behaviour 104: where nobody runs anything, a release is not offered.
    if backend.is_limited() && status.get("release").is_some() {
        status["release"] = json!(false);
    }
    status
}

fn join(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let peer = peer_of(backend, call);
    let token = call.params["link"].as_str().map(secret_of);
    let joined = rooms.with(|room| Ok(room.participants.get(call.session.id()).cloned()))?;
    let admission = match (&joined, token) {
        (Some(p), None) => Admission {
            person: p.person.clone(),
            role: p.role,
            link: p.link.clone(),
            expires: p.expires,
        },
        // An admin's role is not measured by the rights withheld from this session.
        (Some(p), _) if p.withheld => {
            rooms.admit(backend, &call.session, token, &p.channel, &peer)?
        }
        _ => rooms.admit(backend, &call.session, token, &call.rights, &peer)?,
    };
    let result_role = if let Some(agent) = call.params["agent"].as_str() {
        // Shown to everyone in the room (`SPEC-0323` v15 behaviour 80).
        if agent.is_empty() || agent.len() > 64 || agent.chars().any(|c| c.is_control() || c == '>')
        {
            return Err(RpcError::new(ErrorCode::Invalid, "`agent` is not a name"));
        }
        if admission.person.kind == Kind::Guest {
            return Err(not_granted("a guest cannot bring an agent"));
        }
        let requested = parse_role(&call.params["role"])?;
        let owner = rooms.with(|room| {
            let here = room.participants.get(call.session.id());
            Ok(here.map_or(Role::Viewer, Participant::lends))
        })?;
        let role = access::agent_role(admission.role.min(owner), requested);
        let person = Person {
            id: format!("agent:{agent}>{}", admission.person.id),
            name: format!("{agent} ({})", admission.person.name),
            kind: Kind::Agent,
        };
        let now = rooms.now();
        rooms.with(|room| {
            let group = room.next_group();
            let actor = (person.id.clone(), person.name.clone());
            room.append(
                actor,
                group,
                Body::Version {
                    name: format!("before agent {agent}"),
                },
                now,
            );
            // An agent never holds more than the channel of the person it acts for.
            let here = room.participants.get(call.session.id());
            let (channel, sign_in) = here.map_or_else(
                || (call.rights.clone(), None),
                |p| (p.channel.clone(), p.sign_in.clone()),
            );
            room.leave(call.session.id());
            room.enter(
                call.session.clone(),
                &Admission {
                    person: person.clone(),
                    role,
                    link: admission.link.clone(),
                    expires: admission.expires,
                },
                &channel,
                sign_in,
            );
            Ok(())
        })?;
        rooms.out_if_ended(&call.session);
        backend.narrow_session(call.session.id(), &role.rights());
        role
    } else {
        admission.role
    };
    rooms.flush(backend);
    let mut out = rooms.with(|room| Ok(visible_status(backend, room, call.session.id())))?;
    out["role"] = json!(result_role.name());
    Ok(out)
}

fn leave(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    rooms.with(|room| {
        room.leave(call.session.id());
        Ok(())
    })?;
    backend.end_session_now(call.session.id(), "left the room");
    Ok(json!({ "left": true }))
}

fn share(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let now = rooms.now();
    let role = parse_role(&call.params["role"])?;
    let audience = match call.params["audience"].as_str() {
        None | Some("organisation") => None,
        Some("anonymous") => Some(Audience::Anonymous),
        Some(other) => {
            return Err(RpcError::new(
                ErrorCode::Invalid,
                format!("there is no audience {other}"),
            ));
        }
    };
    // A lifetime that is not a whole number is refused, never replaced by the default (v15).
    let ttl = match &call.params["ttl_seconds"] {
        Value::Null => None,
        v => Some(
            v.as_u64()
                .ok_or_else(|| invalid("`ttl_seconds` is a whole number of seconds"))?
                .saturating_mul(1000),
        ),
    };
    let bytes = random::<40>()?;
    rooms.with(|room| {
        let id = room.need(call.session.id(), Role::Admin)?.person.id.clone();
        let (link, token) = room
            .meta
            .access
            .share(role, audience, ttl, &id, now, bytes)?;
        room.save_meta();
        Ok(json!({
            "id": link.id,
            "role": link.role.name(),
            "audience": link.audience.name(),
            "expires": link.expires,
            "link": format!("ferris-idea://room/{}#{token}", room.meta.id),
        }))
    })
}

fn links(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let now = rooms.now();
    rooms.with(|room| {
        room.need(call.session.id(), Role::Admin)?;
        Ok(json!({ "links": room.links_json(now) }))
    })
}

fn revoke_link(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let id = str_of(&call.params, "id")?;
    let done = rooms.with(|room| {
        room.need(call.session.id(), Role::Admin)?;
        let found = room.meta.access.revoke(id);
        room.save_meta();
        Ok(found)
    })?;
    rooms.tick(backend);
    Ok(json!({ "revoked": done }))
}

/// Changes the member `target` as an admin asked: on disk before it is final, in a write of its own
/// that does not wait for the pump's flush; the person's sessions, and those of their agents, are
/// out of the room when the lock is released and ended when this returns. A change that cannot be
/// saved is refused with `kept` and changes nothing, so a restart never brings back what an admin
/// took. `change` returns `None` when there is nothing to change.
fn change_member(
    rooms: &Handle,
    backend: &Backend,
    call: &Call,
    target: &str,
    why: &str,
    kept: &str,
    change: impl FnOnce(&mut Room) -> Result<Option<String>, RpcError>,
) -> Result<(), RpcError> {
    let ended = {
        let mut inner = rooms.lock();
        let files = inner.files.clone();
        let room = inner.room.as_mut().ok_or_else(no_room)?;
        room.need(call.session.id(), Role::Admin)?;
        let before = room.meta.access.clone();
        let Some(audit) = change(room)? else {
            return Ok(());
        };
        let saved = match (room.meta_snapshot(), files) {
            (None, _) => Err("the room's data could not be serialised".to_owned()),
            (Some((generation, text)), Some(files)) => {
                match rooms.write_meta(&*files, generation, &text) {
                    // Where private files are not supported the room keeps nothing on disk at
                    // all, so a restart has no member to bring back.
                    Err(e) if e.kind() == std::io::ErrorKind::Unsupported => Ok(()),
                    other => other.map_err(|e| e.to_string()),
                }
            }
            // A backend without a state folder keeps its room only in memory.
            (Some(_), None) => Ok(()),
        };
        if let Err(e) = saved {
            room.meta.access = before;
            return Err(RpcError::new(ErrorCode::Internal, format!("{kept}: {e}")));
        }
        let _ = call.capability.set(audit);
        leave_sessions_of(room, target)
    };
    rooms.wake.notify_all();
    for sid in ended {
        backend.end_session_now(&sid, why);
    }
    Ok(())
}

/// `SPEC-0323` v23 behaviours 97 to 100.
fn set_role(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let target = str_of(&call.params, "person")?;
    let role = parse_role(&call.params["role"])?
        .ok_or_else(|| RpcError::new(ErrorCode::Invalid, "`role` is missing"))?;
    let kept = format!("the change could not be saved, so {target} keeps the role");
    change_member(
        rooms,
        backend,
        call,
        target,
        "role changed",
        &kept,
        |room| {
            let old = room
                .meta
                .access
                .role_now(target)
                .ok_or_else(|| invalid(format!("{target} is not a member")))?;
            let account = target.starts_with(SIGNED_IN);
            let by = room.participant(call.session.id())?;
            if account && role == Role::Runner && by.person.id == target {
                return Err(not_granted("nobody gives runner to their own account").hint(
                    "an admin allows commands for this sign-in with their passkey (room.release)",
                ));
            }
            let mut here = room
                .participants
                .values()
                .filter(|p| p.person.id == target)
                .peekable();
            if role >= Role::Runner {
                if here.peek().is_none() {
                    return Err(invalid(format!(
                        "{target} is not in the room now; {} is given only to a person who is here",
                        role.name()
                    )));
                }
                let missing: Vec<&str> = role
                    .rights()
                    .into_iter()
                    .filter(|r| here.clone().any(|p| !p.channel.contains(r)))
                    .map(Right::name)
                    .collect();
                if !missing.is_empty() {
                    return Err(not_granted(format!(
                        "{target} connects without the rights {} that {} needs",
                        missing.join(", "),
                        role.name()
                    ))
                    .hint(if account {
                        crate::backend::NEEDS_PASSKEY
                    } else {
                        "give the device these rights on the host first"
                    }));
                }
            }
            let sign_in = here.peek().and_then(|p| p.sign_in.clone());
            let one = here.clone().all(|p| p.sign_in == sign_in);
            if old == role && here.all(|p| p.role == role) {
                return Ok(None);
            }
            let changed = format!("role {} -> {}", old.name(), role.name());
            if !(account && role == Role::Runner) {
                room.meta.access.set_role(target, role)?;
                return Ok(Some(changed));
            }
            // v26 behaviour 102: to one sign-in, and which one is never guessed.
            let sign_in = sign_in.filter(|s| one && s.live()).ok_or_else(|| {
                invalid(format!(
                    "{target} is here with more than one sign-in, or with one that is over; runner is given to a single sign-in"
                ))
                .hint("ask them to close their other windows and devices, then try again")
            })?;
            room.meta.access.lend_runner(target, sign_in)?;
            Ok(Some(format!("{changed} for one sign-in")))
        },
    )?;
    Ok(json!({ "person": target, "role": role.name() }))
}

/// Behaviour 16: the person's sessions end and no link brings them back.
fn remove(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let target = str_of(&call.params, "person")?;
    let kept = format!("the removal could not be saved, so {target} stays a member");
    change_member(rooms, backend, call, target, "removed", &kept, |room| {
        let old = room.meta.access.role_now(target).map_or("none", Role::name);
        room.meta.access.remove(target)?;
        Ok(Some(format!("role {old} -> removed")))
    })?;
    Ok(json!({ "removed": target }))
}

fn apply(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let changes: Vec<SetChange> = serde_json::from_value(call.params["changes"].clone())
        .map_err(|e| RpcError::new(ErrorCode::Invalid, format!("`changes`: {e}")))?;
    if changes.is_empty() {
        return Err(RpcError::new(ErrorCode::Invalid, "`changes` is empty"));
    }
    let group = rooms.with(|room| {
        room.need(call.session.id(), Role::Editor)?;
        Ok(room.next_group())
    })?;
    backend.may_change(&call.rights, &changes)?;
    let revisions = backend.apply_room_set(&call.client, group, &changes)?;
    Ok(json!({ "group": group, "documents": revisions }))
}

/// Takes back the person's newest change, or with `group` exactly that one of theirs (`SPEC-0323`
/// behaviour 8, v29 behaviour 115).
fn undo(rooms: &Handle, backend: &Backend, call: &Call, redo: bool) -> Result<Value, RpcError> {
    let wanted = match &call.params["group"] {
        Value::Null => None,
        v => Some(v.as_u64().ok_or_else(|| {
            RpcError::new(ErrorCode::Invalid, "`group` is not the number of a change")
        })?),
    };
    let id = rooms.with(|room| {
        Ok(room
            .need(call.session.id(), Role::Editor)?
            .person
            .id
            .clone())
    })?;
    let Some(mut plan) = rooms.with(|room| room.plan_undo(&id, redo, wanted))? else {
        return Ok(json!({ "group": null, "changes": 0 }));
    };
    let count = plan.changes.len();
    let applied = rebase(backend, &mut plan.changes, &plan.stale).and_then(|()| match count {
        0 => Ok(Value::Null),
        _ => backend
            .may_change(&call.rights, &plan.changes)
            .and_then(|()| backend.apply_room_set(&call.client, plan.group, &plan.changes)),
    });
    if let Err(e) = applied {
        rooms.with(|room| {
            room.restore_step(&id, redo, &plan);
            Ok(())
        })?;
        return Err(e);
    }
    Ok(json!({ "group": plan.group, "undid": plan.step, "changes": count }))
}

/// Bases the edits of documents whose newest entry an earlier backend wrote on the revision they
/// have now, when their text is still the one that entry left; otherwise the document changed
/// while no backend was watching, and the undo is refused rather than guessed (`SPEC-0323` v16
/// behaviour 82).
fn rebase(
    backend: &Backend,
    changes: &mut [SetChange],
    stale: &[(String, String)],
) -> Result<(), RpcError> {
    for (doc, hash) in stale {
        let info = backend.open_for_room(doc)?;
        if text_hash(&ropey::Rope::from_str(&info.text)) != *hash {
            return Err(RpcError::new(
                ErrorCode::Conflict,
                format!(
                    "{doc} changed since its last change in the room; undo does not reach back \
                     across that gap"
                ),
            )
            .hint("try again; if it stays, the file changed while no backend was watching"));
        }
        for change in changes.iter_mut() {
            if let SetChange::Edit { path, base, .. } = change
                && path == doc
            {
                *base = Some(info.revision);
            }
        }
    }
    Ok(())
}

fn since(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let after = call.params["seq"].as_u64().unwrap_or(0);
    rooms.with(|room| {
        room.participant(call.session.id())?;
        let oldest = room.journal.front().map_or(0, |e| e.seq.saturating_sub(1));
        if after < oldest {
            return Err(RpcError::new(
                ErrorCode::StaleRevision,
                "those changes are no longer in the history",
            ));
        }
        Ok(room.entries_for(call.session.id(), after, None, usize::MAX, true))
    })
}

fn history(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let after = call.params["since"].as_u64().unwrap_or(0);
    let doc = call.params["doc"].as_str();
    let limit = call.params["limit"]
        .as_u64()
        .map_or(MAX_LIST, |n| (n as usize).min(MAX_LIST));
    rooms.with(|room| {
        room.participant(call.session.id())?;
        Ok(room.entries_for(call.session.id(), after, doc, limit, false))
    })
}

fn version(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let name = str_of(&call.params, "name")?.to_owned();
    let now = rooms.now();
    rooms.with(|room| {
        let p = room.need(call.session.id(), Role::Editor)?;
        let actor = (p.person.id.clone(), p.person.name.clone());
        let group = room.next_group();
        let seq = room.append(actor, group, Body::Version { name: name.clone() }, now);
        Ok(json!({ "seq": seq, "name": name }))
    })
}

/// The documents of a `room.restore`: `docs` (1 to [`MAX_RESTORE_DOCS`] paths, each once) or
/// `doc` (`SPEC-0323` v9 behaviour 64).
fn restore_docs(params: &Value) -> Result<Vec<String>, RpcError> {
    let Some(list) = params.get("docs").filter(|v| !v.is_null()) else {
        return Ok(vec![str_of(params, "doc")?.to_owned()]);
    };
    let list = list
        .as_array()
        .filter(|l| !l.is_empty() && l.len() <= MAX_RESTORE_DOCS)
        .ok_or_else(|| invalid(format!("`docs` is a list of 1 to {MAX_RESTORE_DOCS} paths")))?;
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    for d in list {
        let d = d
            .as_str()
            .ok_or_else(|| invalid("`docs` holds paths"))?
            .to_owned();
        if !out.contains(&d) {
            out.push(d);
        }
    }
    Ok(out)
}

/// What brings `doc` back to journal position `seq`; `None` when it already reads so.
fn restore_change(
    rooms: &Handle,
    backend: &Backend,
    doc: &str,
    seq: u64,
) -> Result<Option<SetChange>, RpcError> {
    match backend.open_for_room(doc) {
        Ok(info) => {
            let target = rooms.with(|room| room.text_at(doc, &info.text, seq))?;
            if target == info.text {
                return Ok(None);
            }
            Ok(Some(SetChange::Edit {
                path: info.doc,
                base: Some(info.revision),
                ops: TextOp::diff(&info.text, &target).to_ops(),
            }))
        }
        Err(e) if e.code == ErrorCode::NotFound => {
            let blob = rooms.with(|room| {
                Ok(room.journal.iter().rev().find_map(|e| match &e.body {
                    Body::File {
                        change, path, blob, ..
                    } if change == "deleted" && *path == doc => blob.clone(),
                    _ => None,
                }))
            })?;
            let blob = blob.ok_or_else(|| {
                RpcError::new(ErrorCode::NotFound, format!("{doc} is not in the history"))
            })?;
            Ok(Some(SetChange::Create {
                path: doc.to_owned(),
                dir: false,
                text: None,
                blob: Some(blob),
            }))
        }
        Err(e) => Err(e),
    }
}

/// `room.restore`: one file (`doc`) or several (`docs`, v9) back to a journal position, as one
/// change set: one group, one undo step, nothing changes when one of them cannot be restored.
fn restore(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let docs = restore_docs(&call.params)?;
    let seq = call.params["seq"]
        .as_u64()
        .ok_or_else(|| RpcError::new(ErrorCode::Invalid, "`seq` is missing"))?;
    let group = rooms.with(|room| {
        room.need(call.session.id(), Role::Editor)?;
        if seq > room.meta.next_seq {
            return Err(RpcError::new(
                ErrorCode::Invalid,
                "that point has not happened yet",
            ));
        }
        Ok(room.next_group())
    })?;
    let mut changes = Vec::with_capacity(docs.len());
    for doc in &docs {
        if let Some(change) = restore_change(rooms, backend, doc, seq)? {
            changes.push(change);
        }
    }
    if changes.is_empty() {
        return Ok(json!({ "group": null, "changes": 0 }));
    }
    backend.may_change(&call.rights, &changes)?;
    backend.apply_room_set(&call.client, group, &changes)?;
    Ok(json!({ "group": group, "changes": changes.len() }))
}

/// `room.diff` (`SPEC-0323` v9 behaviour 63): the text of `doc` after journal position `from`
/// and after `to`, walked back from its text now. Every participant may read it.
fn diff(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let doc = str_of(&call.params, "doc")?.to_owned();
    let position = |name: &str| {
        call.params[name]
            .as_u64()
            .ok_or_else(|| invalid(format!("`{name}` is a journal position")))
    };
    let (from, to) = (position("from")?, position("to")?);
    rooms.with(|room| {
        room.participant(call.session.id())?;
        if from > to {
            return Err(invalid("`from` comes after `to`"));
        }
        if to > room.meta.next_seq {
            return Err(invalid("that point has not happened yet"));
        }
        Ok(())
    })?;
    let info = backend.open_for_room(&doc)?;
    let (before, after) = rooms.with(|room| {
        Ok((
            room.text_at(&info.doc, &info.text, from)?,
            room.text_at(&info.doc, &info.text, to)?,
        ))
    })?;
    if before.len() + after.len() > MAX_DIFF_TEXT {
        return Err(RpcError::new(
            ErrorCode::TooLarge,
            format!(
                "{} is too large to compare here ({} KiB before and after)",
                info.doc,
                (before.len() + after.len()) >> 10
            ),
        ));
    }
    Ok(json!({ "doc": info.doc, "from": from, "to": to, "before": before, "after": after }))
}

/// The longest document path in a presence update.
const MAX_PRESENCE_DOC: usize = 4096;
/// The longest session or person a presence update may follow.
const MAX_PRESENCE_FOLLOWS: usize = 256;

/// The presence of `params` in its fixed shape (`SPEC-0323` v4 behaviour 21): a document path,
/// a caret, a selection of two positions and whom the person follows, each optional. Anything
/// else is refused, so nobody can pass large or nested data on to every participant.
fn presence_of(params: &Value) -> Result<Value, RpcError> {
    let text = |name: &str, max: usize| match &params[name] {
        Value::Null => Ok(Value::Null),
        Value::String(s) if s.len() <= max => Ok(Value::String(s.clone())),
        _ => Err(invalid(format!(
            "`{name}` is a text of at most {max} bytes"
        ))),
    };
    let position = |v: &Value, name: &str| match v {
        Value::Null => Ok(Value::Null),
        Value::Number(n) if n.as_u64().is_some() => Ok(v.clone()),
        _ => Err(invalid(format!("`{name}` is a position"))),
    };
    let selection = match &params["selection"] {
        Value::Null => Value::Null,
        Value::Array(a) if a.len() == 2 && a.iter().all(|v| v.as_u64().is_some()) => {
            params["selection"].clone()
        }
        _ => return Err(invalid("`selection` is two positions")),
    };
    let doc = text("doc", MAX_PRESENCE_DOC)?;
    if doc.as_str().is_some_and(|d| !inside_project(d)) {
        return Err(invalid(
            "`doc` is a relative path inside the project (no root, drive, `.`, `..`, \\ or control \
             character)",
        ));
    }
    Ok(json!({
        "doc": doc,
        "caret": position(&params["caret"], "caret")?,
        "selection": selection,
        "follows": text("follows", MAX_PRESENCE_FOLLOWS)?,
    }))
}

/// Whether a presence's `doc` is empty or a relative path that stays inside the project
/// (`SPEC-0323` v15 behaviour 79).
fn inside_project(doc: &str) -> bool {
    let b = doc.as_bytes();
    let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
    doc.is_empty()
        || (!drive
            && !doc.contains('\\')
            && !doc.chars().any(char::is_control)
            && doc
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != ".."))
}

fn presence(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let update = presence_of(&call.params)?;
    let now = rooms.now();
    rooms.with(|room| {
        let sid = call.session.id();
        {
            let p = room
                .participants
                .get_mut(sid)
                .ok_or_else(|| not_granted("not in this room"))?;
            let sec = now / 1000;
            if p.window.0 == sec {
                p.window.1 += 1;
            } else {
                p.window = (sec, 1);
            }
            if p.window.1 > PRESENCE_PER_SECOND {
                return Ok(json!({ "dropped": true }));
            }
            p.presence = update;
        }
        if let Some((view, public)) = room.views(sid) {
            room.announce("room.presence", &view, &public, Some(sid));
        }
        Ok(json!({ "dropped": false }))
    })
}
