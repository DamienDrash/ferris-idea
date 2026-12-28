//! The backend half of the session protocol, the heart of `ferris-idea serve` (`ADR-0026`,
//! `SPEC-0317`, M10.3): one workspace, its documents, sessions that survive a broken connection
//! for the reattach period, rights per session, the numbered event stream, file watching, the
//! audit log and the reattach socket.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use ferris_idea_editor::documents::DocumentRegistry;
use serde_json::{Value, json};

use crate::docs::{DiskEvent, DocInfo, DocStore, EditOutcome};
use crate::events::EventLog;
use crate::frame::{Frame, FrameKind, read_frame};
use crate::hello::{
    CAPABILITIES, MINOR, PROTOCOL, Token, choose_major, random_id, supported_majors,
};
use crate::ot::Op;
use crate::rpc::{ErrorCode, Message, RpcError};
use crate::transport::{CancelToken, Credits, Outbox, Priority, Stop, Transport};

mod mirrored;

pub use mirrored::Proposed;

/// What a session may do (`ADR-0025` §4). An SSH session has all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Right {
    /// Read projects, files, documents.
    View,
    /// Change documents, save, change files.
    Edit,
    /// Run configurations and terminals.
    Run,
    /// Debug sessions.
    Debug,
    /// Commit, branch, merge.
    VcsWrite,
    /// Push to remotes.
    Push,
    /// Port forwarding.
    Ports,
    /// Start and steer agent tasks.
    Agents,
    /// Operate the window through the UI driver (`ADR-0027`; `SPEC-0324` v10 behaviour 8b). It
    /// implies nothing else: every effect of an action needs its own right as well.
    Ui,
}

impl Right {
    /// Every right.
    pub const ALL: [Right; 9] = [
        Self::View,
        Self::Edit,
        Self::Run,
        Self::Debug,
        Self::VcsWrite,
        Self::Push,
        Self::Ports,
        Self::Agents,
        Self::Ui,
    ];

    /// Its name on the wire.
    pub fn name(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Edit => "edit",
            Self::Run => "run",
            Self::Debug => "debug",
            Self::VcsWrite => "vcs-write",
            Self::Push => "push",
            Self::Ports => "ports",
            Self::Agents => "agents",
            Self::Ui => "ui",
        }
    }
}

/// What still answers while a project is held back ([`Backend::hold_back`]): neither reads the project.
pub const WHILE_HELD: [&str; 2] = ["workspace.list", "container.status"];

/// The right a built-in method needs (`SPEC-0317` v2 detail 8).
pub fn right_for(method: &str) -> Option<Right> {
    match method {
        "fs.list" | "fs.stat" | "fs.read" | "fs.watch" | "doc.open" | "doc.snapshot"
        | "doc.changes" | "doc.close" | "event.subscribe" | "device.whoami" | "notice.list" => {
            Some(Right::View)
        }
        "doc.edit" | "doc.save" | "fs.write" | "fs.create" | "fs.rename" | "fs.delete" => {
            Some(Right::Edit)
        }
        _ => None,
    }
}

/// The method family of the UI driver (`SPEC-0319` behaviour 31): reserved for the process that
/// owns the window (paired devices with the grant `ui`, `SPEC-0324` v10 behaviour 8b). Only a
/// backend in that process ([`BackendConfig::window_ui`]) binds it; any other refuses `ui.*` with
/// `denied`, as a host never operates a window (`ADR-0025` T5).
pub const RESERVED_UI_FAMILY: &str = "ui";

/// How the peer name of a person signed in on the server starts (`SPEC-0385` behaviour 23); no
/// device, SSH user or link has such a name.
pub(crate) const SIGNED_IN: &str = "person:";

/// What a signed-in person needs for the rights of the step-up (`SPEC-0385` behaviours 24, 29).
pub(crate) const NEEDS_PASSKEY: &str = "this needs all of: a sign-in with a passkey in the last 12 \
     hours, a role in the project's room that allows it (Runner is given to one sign-in and ends \
     with it; an admin allows commands for each sign-in with their passkey), and the server's \
     --wss-rights";

/// Whether `method` belongs to the reserved `ui` family.
pub fn is_ui_method(method: &str) -> bool {
    method
        .strip_prefix(RESERVED_UI_FAMILY)
        .is_some_and(|rest| rest.starts_with('.'))
}

/// Methods written to the audit log (`SPEC-0317` behaviour 19).
fn audited(method: &str) -> bool {
    is_ui_method(method)
        || matches!(
            method,
            "session.hello"
                | "session.resume"
                | "session.bye"
                | "doc.save"
                | "fs.write"
                | "fs.create"
                | "fs.rename"
                | "fs.delete"
        )
}

/// What a paired device's request adds to the audit log (`SPEC-0324` behaviour 10): everything
/// except the keepalives; `doc.edit` is coalesced by the caller.
fn audited_for_device(method: &str) -> bool {
    !matches!(method, "session.ping" | "session.ack" | "$/cancel")
}

/// How long `doc.edit` of one document and session stays out of the log after a line.
const EDIT_AUDIT_EVERY: Duration = Duration::from_secs(10);
/// How long the end of a connection waits for its last answer to be written after `session.bye`.
const BYE_WRITTEN: Duration = Duration::from_secs(5);
/// Notices the backend keeps (`SPEC-0324` behaviour 13).
const NOTICES: usize = 200;

/// How the backend runs.
#[derive(Clone)]
pub struct BackendConfig {
    /// Version and build reported in `session.hello`.
    pub build: String,
    /// The only folder this backend serves (`serve <folder>`), if fixed.
    pub folder: Option<PathBuf>,
    /// Rights of every session (an SSH session: all).
    pub rights: Vec<Right>,
    /// How long a broken session waits for reattachment (`ADR-0025` §8: 10 minutes).
    pub reattach: Duration,
    /// The first message must arrive within this time (10 s).
    pub hello_timeout: Duration,
    /// A connection without any frame for this long is a break (45 s).
    pub idle_timeout: Duration,
    /// Folder for `remote/audit.jsonl` (`None`: no audit log).
    pub state_dir: Option<PathBuf>,
    /// The server's sealed audit log (`SPEC-0385` behaviour 52): when set, every audit line goes
    /// there and none to `remote/audit.jsonl`; a device's own audit folder keeps its lines too.
    pub audit: Option<std::sync::Arc<dyn crate::audit_sink::AuditSink>>,
    /// Keeps the files of the project's room (`SPEC-0323` v25 behaviour 27); `None`: plain files.
    pub rooms: Option<Arc<dyn crate::room::keep::RoomKeeper>>,
    /// Folder of reattach sockets (`None`: no socket, e.g. in process).
    pub run_dir: Option<PathBuf>,
    /// The peer as written to the audit log (`ssh:<user>@<window host>`).
    pub peer: String,
    /// Where documents are mirrored for agents (`SPEC-0220`).
    pub registry: DocumentRegistry,
    /// Notifications kept per session (entries, bytes).
    pub ring: (usize, usize),
    /// File watching interval (coalescing window, 100 ms).
    pub watch_interval: Duration,
    /// The watcher rests at least this many times as long as its last look took, so a large folder
    /// does not keep a processor busy (0: only [`BackendConfig::watch_interval`]).
    pub watch_rest: u32,
    /// The workspace's id within a workspace set (`SPEC-0364` behaviour 2): answered in
    /// `session.hello` and written to the audit log; `None` outside a set.
    pub workspace: Option<String>,
    /// Whether this backend runs in the process that owns the window, so that the `ui` family may
    /// be bound for its paired devices (`SPEC-0324` v10 behaviour 8b). Only the window's own
    /// `local://` backend sets it; a host's backend never does.
    pub window_ui: bool,
}

impl Default for BackendConfig {
    fn default() -> Self {
        Self {
            build: format!("ferris-idea {}", env!("CARGO_PKG_VERSION")),
            folder: None,
            rights: Right::ALL.to_vec(),
            reattach: Duration::from_secs(600),
            hello_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(45),
            state_dir: None,
            audit: None,
            rooms: None,
            run_dir: None,
            peer: "local".into(),
            registry: DocumentRegistry::default(),
            ring: (crate::events::RING_ENTRIES, crate::events::RING_BYTES),
            watch_interval: Duration::from_millis(100),
            watch_rest: 0,
            workspace: None,
            window_ui: false,
        }
    }
}

/// Who is on a connection that is not the user themself (`SPEC-0321` behaviour 18): a paired
/// device with its own rights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// The name for the audit log (`device:<fingerprint>:<name>`).
    pub name: String,
    /// The device's rights.
    pub rights: Vec<Right>,
}

/// The sign-in a connection came with (`SPEC-0323` v26 behaviour 102): one session of a person signed
/// in on the server, not their account. Its `id` is what the server keeps of the session, never the
/// cookie, and is not shown or logged.
#[derive(Clone)]
pub struct SignIn {
    id: Arc<str>,
    live: Arc<dyn Fn() -> bool + Send + Sync>,
    release: Option<Arc<dyn SignInRelease>>,
}

/// Checks a passkey of the person of one sign-in, so that an admin may run commands in it (`SPEC-0323`
/// v27 behaviour 104). Both are called without a lock of the room.
pub trait SignInRelease: Send + Sync {
    /// The options for the browser, bound to this sign-in and `room`.
    fn challenge(&self, room: &str) -> Result<Value, RpcError>;
    /// Checks and uses up the browser's `answer` to them; the name of the passkey for the audit log.
    fn check(&self, room: &str, answer: &Value) -> Result<String, RpcError>;
}

impl SignIn {
    /// The sign-in `id`; `live` answers whether it still holds and must not call the backend.
    pub fn new(id: &str, live: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self {
            id: id.into(),
            live: Arc::new(live),
            release: None,
        }
    }

    /// The sign-in with `release` to check its person's passkey.
    pub fn with_release(mut self, release: Arc<dyn SignInRelease>) -> Self {
        self.release = Some(release);
        self
    }

    pub(crate) fn release(&self) -> Option<Arc<dyn SignInRelease>> {
        self.release.clone()
    }

    /// Whether it still holds.
    pub fn live(&self) -> bool {
        (self.live)()
    }
}

impl PartialEq for SignIn {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl std::fmt::Debug for SignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignIn")
    }
}

/// What a registered handler gets.
pub struct Call {
    /// The request's parameters.
    pub params: Value,
    /// Set by `$/cancel` or the deadline; long handlers check it.
    pub cancel: CancelToken,
    /// The calling session's client id.
    pub client: String,
    /// The project root.
    pub root: PathBuf,
    /// The calling session: notifications, streams, cleanup when it ends (`SPEC-0318`).
    pub session: SessionHandle,
    /// The calling session's rights (a method may need more for some of its options).
    pub rights: Vec<Right>,
    /// Whether the caller is a paired device or another peer, not the backend's own user
    /// (`SPEC-0324` v8 behaviour 9a).
    pub device: bool,
    /// Who the caller is for the audit log (`device:<fingerprint>:<name>` for a device); the host's
    /// MCP tools take a device's agents as its own (`SPEC-0324` v9 behaviour 9b).
    pub peer: String,
    /// The capability a handler ran, set by the handler; the audit line names it (`SPEC-0324` v8
    /// behaviour 10).
    pub capability: std::sync::OnceLock<String>,
}

/// A handler of a method family bound later (`lsp`, `term`, …).
pub type Handler = Arc<dyn Fn(&Call) -> Result<Value, RpcError> + Send + Sync>;

/// What arrives on a stream the window writes to (terminal input, a forwarded connection).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamIn {
    /// Bytes from the window.
    Data(Vec<u8>),
    /// The window closed the stream, with its reason.
    Closed(String),
}

/// Receives what the window writes to one stream; it runs on the connection's reading thread, so
/// it must not block for long (the credit goes back once it returns).
pub type StreamSink = Arc<dyn Fn(StreamIn) + Send + Sync>;

struct Registered {
    right: Right,
    handler: Handler,
    audit: bool,
}

#[derive(Clone)]
struct Link {
    generation: u64,
    out: Arc<Outbox>,
    credits: Arc<Credits>,
    closer: Arc<dyn Fn() + Send + Sync>,
}

impl Link {
    fn send(&self, text: String, priority: Priority) {
        if let Ok(bytes) = Frame::message(text).encode() {
            self.out.push(bytes, priority);
        }
    }

    fn reply(&self, id: Value, result: Result<Value, RpcError>) {
        let text = Message::Response {
            id: id.clone(),
            result,
        }
        .to_text();
        match Frame::message(text).encode() {
            Ok(bytes) => {
                self.out.push(bytes, Priority::Interactive);
            }
            Err(_) => {
                let e = RpcError::new(ErrorCode::TooLarge, "the answer is larger than 1 MiB")
                    .hint("ask for less (a sub-folder, a stream)");
                self.send(
                    Message::Response { id, result: Err(e) }.to_text(),
                    Priority::Interactive,
                );
            }
        }
    }

    fn drop_now(&self) {
        self.out.close();
        (self.closer)();
    }
}

struct Session {
    token: Token,
    client: String,
    rights: Vec<Right>,
    /// The paired device of this session; `None` for the user themself.
    peer: Option<String>,
    /// The sign-in that opened it, for a person signed in on the server.
    sign_in: Option<SignIn>,
    events: EventLog,
    link: Option<Link>,
    detached: Option<Instant>,
    wrong_tokens: u32,
    watch: Option<Vec<String>>,
    socket: Option<(PathBuf, Arc<AtomicBool>)>,
    on_end: Vec<Box<dyn FnOnce() + Send>>,
    on_narrow: Vec<Arc<dyn Fn() + Send + Sync>>,
    /// The most the session may hold until it ends, once its role in a room narrowed it
    /// (`SPEC-0323` behaviour 14).
    limit: Option<Vec<Right>>,
}

struct Workspace {
    root: PathBuf,
    store: DocStore,
    _watch: Option<crate::watch::WatchHandle>,
}

#[derive(Default)]
struct State {
    ws: Option<Workspace>,
    sessions: HashMap<String, Session>,
    by_client: HashMap<String, String>,
    next_client: u64,
    generation: u64,
    ever: bool,
}

impl State {
    /// Looks at the files of the open documents among `paths` and tells who has them open.
    fn look_at_disk(&mut self, paths: &[String]) {
        let mut disk = Vec::new();
        if let Some(ws) = self.ws.as_mut() {
            for path in paths {
                if let Some(doc) = ws.store.id_of(path)
                    && let Some(ev) = ws.store.disk_check(&doc)
                {
                    disk.push((ws.store.clients(&doc), ev));
                }
            }
        }
        for (clients, ev) in disk {
            for c in clients {
                match &ev {
                    DiskEvent::Reloaded {
                        doc,
                        revision,
                        ops,
                        hash,
                    } => self.notify_client(
                        &c,
                        "doc.changed",
                        json!({"doc": doc, "revision": revision, "ops": ops, "author": "disk", "hash": hash}),
                    ),
                    DiskEvent::Changed { doc, deleted } => self.notify_client(
                        &c,
                        "doc.disk_changed",
                        json!({"doc": doc, "deleted": deleted}),
                    ),
                }
            }
        }
    }

    fn notify(&mut self, sid: &str, method: &str, params: Value, priority: Priority) {
        if let Some(s) = self.sessions.get_mut(sid) {
            let (_, text) = s.events.push(method, params);
            if let Some(link) = &s.link {
                link.send(text, priority);
            }
        }
    }

    fn notify_client(&mut self, client: &str, method: &str, params: Value) {
        if let Some(sid) = self.by_client.get(client).cloned() {
            self.notify(&sid, method, params, Priority::Interactive);
        }
    }
}

/// The thread that waits for the next end of a session. It sleeps in between (`SPEC-0386` behaviour 69)
/// and is woken when the backend goes, to go too.
struct Reaper(std::thread::Thread);

impl Drop for Reaper {
    fn drop(&mut self) {
        self.0.unpark();
    }
}

struct Shared {
    config: BackendConfig,
    state: Mutex<State>,
    idle: Condvar,
    /// Ends the sessions nobody came back to; woken when one loses its connection.
    reaper: std::sync::OnceLock<Reaper>,
    handlers: Mutex<HashMap<String, Registered>>,
    families: Mutex<BTreeSet<String>>,
    /// The only bound methods that answer, and why the others do not ([`Backend::allow_only`]).
    only: std::sync::OnceLock<(&'static [&'static str], &'static str)>,
    /// What a repository's settings name as its own ([`Backend::guard_git`]).
    git_places: std::sync::OnceLock<crate::gitfiles::Places>,
    /// Why nothing of the project is served yet ([`Backend::hold_back`]).
    held_back: Mutex<Option<String>>,
    next_stream: AtomicU32,
    inputs_seen: std::sync::atomic::AtomicU64,
    retired: std::sync::atomic::AtomicBool,
    inputs: Mutex<HashMap<u32, (String, StreamSink)>>,
    room: std::sync::OnceLock<Arc<dyn RoomLink>>,
    /// The last audit line of `doc.edit` per session and document (`SPEC-0324` behaviour 10).
    edit_audit: Mutex<HashMap<(String, String), Instant>>,
    /// The newest notices, oldest first (`SPEC-0324` behaviour 13).
    notices: Mutex<std::collections::VecDeque<Value>>,
    next_notice: std::sync::atomic::AtomicU64,
    /// Called with every batch of the workspace watcher (`SPEC-0042` v11 behaviour 20).
    disk_listeners: Mutex<Vec<DiskListener>>,
    /// Called when the project's room has ended ([`Backend::on_room_end`]).
    room_end: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
    /// Where the lines of device sessions go when they differ from the state folder: the window's
    /// backend writes them to the log `serve --pair` keeps (`SPEC-0376` behaviour 4).
    device_audit: Mutex<Option<PathBuf>>,
    /// The documents this backend takes from its server (`SPEC-0386` behaviour 65).
    mirrored: mirrored::Inside,
}

/// Gets the workspace root and the changes of one watcher batch.
pub type DiskListener = Box<dyn Fn(&Path, &[ferris_idea_core::FileChange]) + Send + Sync>;

/// What an opened room hands the document store: who hears every change, and the room's files.
pub type OpenRoom = (
    crate::docs::StoreSink,
    Arc<dyn crate::room::keep::RoomFiles>,
);

/// What a project room adds to a backend (`SPEC-0323`).
pub trait RoomLink: Send + Sync {
    /// A workspace opened; the sink and the room's files when that project already has a room, and
    /// an error when it has one that cannot be opened (`SPEC-0323` v25 behaviour 103). Called with
    /// the backend's state locked.
    fn open_room(&self, _root: &Path) -> Result<Option<OpenRoom>, RpcError> {
        Ok(None)
    }
    /// What [`RoomLink::open_room`] was before v25; nothing asks it any more.
    fn workspace(&self, _root: &Path) -> Option<(crate::docs::StoreSink, PathBuf)> {
        None
    }
    /// Whether the opened workspace has a room now.
    fn exists(&self) -> bool;
    /// Decides whether `session` may call `method` while a room exists; joins a known member.
    fn gate(
        &self,
        backend: &Backend,
        session: &SessionHandle,
        peer: &str,
        method: &str,
    ) -> Result<(), RpcError>;
    /// The session `sid` says goodbye: it is out of the room when this returns (`SPEC-0323` v26
    /// behaviour 10). Called with the backend's state locked.
    fn left(&self, _sid: &str) {}
    /// A new undo group.
    fn next_group(&self) -> u64;
    /// Whether `link` is an anonymous link of the room of `root` that works now (`SPEC-0325`
    /// behaviour 13), whether or not that room is already loaded.
    fn anonymous_link_live(&self, root: &Path, link: &str) -> bool;
    /// The sessions that are guests of the room; they get no host notices (`SPEC-0323`
    /// behaviour 21a).
    fn guest_sessions(&self) -> Vec<String> {
        Vec::new()
    }
    /// The session `sid` as the room's members see it; `None` without a room or when the session
    /// is not in it (`SPEC-0323` v11 behaviours 68–71).
    fn seat(&self, _sid: &str) -> Option<RoomSeat> {
        None
    }
    /// Whether `person` is a member of the room who may use `right`, in it now or not.
    fn member_may(&self, _person: &str, _right: Right) -> bool {
        false
    }
    /// Runs `act` while the session `sid` is a member of the room whose role grants `right`, and
    /// says whether it ran. No change of roles and no removal comes between the check and `act`,
    /// which therefore must not wait for anything (`SPEC-0323` v23 behaviour 99).
    fn while_granted(&self, _sid: &str, _right: Right, _act: &mut dyn FnMut()) -> bool {
        false
    }
    /// Sends `method` to every member of the room but `except`, never to guests (`SPEC-0323` v11
    /// behaviour 73).
    fn notify_members(&self, _method: &'static str, _params: Value, _except: &str) {}
}

/// A session's place in the project room (`SPEC-0323` v11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomSeat {
    /// The person's name as members see it.
    pub name: String,
    /// The session's client number.
    pub client: String,
    /// Whether it is a guest (sees no one's runs or terminals).
    pub guest: bool,
}

/// The backend: cheap to clone, shared by every connection.
#[derive(Clone)]
pub struct Backend(Arc<Shared>);

/// A backend reference that does not keep it alive (threads that follow it).
#[derive(Clone)]
pub struct WeakBackend(Weak<Shared>);

impl WeakBackend {
    /// The backend, while it runs.
    pub fn upgrade(&self) -> Option<Backend> {
        self.0.upgrade().map(Backend)
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub(crate) fn log(line: &str) {
    // Standard error only: on stdio, standard output carries nothing but frames.
    eprintln!("ferris-idea serve: {line}");
}

struct ConnectionLink {
    peer: Option<Peer>,
    sign_in: Option<SignIn>,
    out: Arc<Outbox>,
    credits: Arc<Credits>,
    closer: Arc<dyn Fn() + Send + Sync>,
}

impl Backend {
    /// A backend with `config`; its reaper ends sessions whose reattach period passed.
    pub fn new(config: BackendConfig) -> Self {
        let shared = Arc::new(Shared {
            config,
            state: Mutex::new(State::default()),
            idle: Condvar::new(),
            reaper: std::sync::OnceLock::new(),
            handlers: Mutex::new(HashMap::new()),
            families: Mutex::new(BTreeSet::new()),
            only: std::sync::OnceLock::new(),
            git_places: std::sync::OnceLock::new(),
            held_back: Mutex::default(),
            next_stream: AtomicU32::new(2),
            inputs_seen: std::sync::atomic::AtomicU64::new(0),
            retired: std::sync::atomic::AtomicBool::new(false),
            inputs: Mutex::new(HashMap::new()),
            room: std::sync::OnceLock::new(),
            edit_audit: Mutex::new(HashMap::new()),
            notices: Mutex::new(std::collections::VecDeque::new()),
            next_notice: std::sync::atomic::AtomicU64::new(1),
            disk_listeners: Mutex::default(),
            room_end: Mutex::default(),
            device_audit: Mutex::default(),
            mirrored: mirrored::Inside::default(),
        });
        let weak: Weak<Shared> = Arc::downgrade(&shared);
        let reaper = std::thread::spawn(move || {
            while let Some(shared) = weak.upgrade() {
                // Alone, so that nothing holds the backend while this sleeps.
                let left = Self(shared).reap();
                match left {
                    Some(left) => std::thread::park_timeout(left),
                    None => std::thread::park(),
                }
            }
        });
        let _ = shared.reaper.set(Reaper(reaper.thread().clone()));
        Self(shared)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Connects the project room (`SPEC-0323`).
    pub fn attach_room(&self, link: Arc<dyn RoomLink>) {
        let _ = self.0.room.set(link);
    }

    /// Puts the open workspace into room mode.
    pub fn enter_room(&self, (sink, files): OpenRoom) {
        if let Some(ws) = self.state().ws.as_mut() {
            ws.store.enter_room(sink, files);
        }
    }

    /// Takes the open workspace out of room mode (`SPEC-0323` behaviour 112).
    pub(crate) fn leave_room(&self) {
        if let Some(ws) = self.state().ws.as_mut() {
            ws.store.leave_room();
        }
        let ends = (self.0.room_end.lock()).unwrap_or_else(|e| e.into_inner());
        ends.iter().for_each(|end| end());
    }

    /// Calls `end` whenever the project's room has ended, so that what was shared in it is not
    /// shared in the next one (`SPEC-0323` behaviour 112).
    pub fn on_room_end(&self, end: Box<dyn Fn() + Send + Sync>) {
        (self.0.room_end.lock())
            .unwrap_or_else(|e| e.into_inner())
            .push(end);
    }

    /// Ends every session but those of the backend's own peer, with `why` in the log.
    pub(crate) fn end_other_sessions(&self, why: &str) {
        let mut st = self.state();
        let others: Vec<String> = (st.sessions.iter())
            .filter(|(_, s)| s.peer.as_ref().is_some_and(|p| *p != self.0.config.peer))
            .map(|(id, _)| id.clone())
            .collect();
        for id in others {
            self.end_session(&mut st, &id, why);
        }
    }

    /// Who the session is, by the channel: the paired device, or the backend's peer.
    pub fn session_peer(&self, sid: &str) -> String {
        self.state()
            .sessions
            .get(sid)
            .and_then(|s| s.peer.clone())
            .unwrap_or_else(|| self.0.config.peer.clone())
    }

    /// The sign-in that opened the session, for a person signed in on the server.
    pub(crate) fn session_sign_in(&self, sid: &str) -> Option<SignIn> {
        self.state()
            .sessions
            .get(sid)
            .and_then(|s| s.sign_in.clone())
    }

    /// The session's rights now.
    pub fn session_rights(&self, sid: &str) -> Vec<Right> {
        let held = self
            .state()
            .sessions
            .get(sid)
            .map(|s| (s.peer.clone(), s.rights.clone()));
        held.map_or_else(Vec::new, |(peer, rights)| {
            self.rights_now(peer.as_deref(), rights, self.has_room())
        })
    }

    /// Whether the opened workspace has a project room now. Never called with the state locked.
    pub fn has_room(&self) -> bool {
        self.0.room.get().is_some_and(|r| r.exists())
    }

    /// What `peer` may do with `rights`: a person signed in on the server has a role only in a
    /// room, so without one they may look and nothing else (`SPEC-0385` behaviour 29).
    fn rights_now(&self, peer: Option<&str>, mut rights: Vec<Right>, room: bool) -> Vec<Right> {
        if !room && peer.is_some_and(|p| p.starts_with(SIGNED_IN)) {
            rights.retain(|r| *r == Right::View);
        }
        rights
    }

    /// Reduces the session's rights to those in `rights` (`SPEC-0323` behaviour 14). What was asked
    /// to follow by [`SessionHandle::on_narrow`] has followed when it returns.
    pub fn narrow_session(&self, sid: &str, rights: &[Right]) {
        let hooks = match self.state().sessions.get_mut(sid) {
            Some(s) => {
                s.rights.retain(|r| rights.contains(r));
                s.limit = Some(s.rights.clone());
                s.on_narrow.clone()
            }
            None => return,
        };
        hooks.iter().for_each(|h| h());
    }

    /// Ends one session at once (`SPEC-0323` behaviour 16).
    pub fn end_session_now(&self, sid: &str, why: &str) {
        let mut st = self.state();
        self.end_session(&mut st, sid, why);
    }

    /// Opens `path` for the room and returns it.
    pub fn open_for_room(&self, path: &str) -> Result<DocInfo, RpcError> {
        self.with_store(|s| s.open_for_room(path))
    }

    /// Applies a change set as one ordered step and tells the clients; returns the documents'
    /// new revisions (`SPEC-0323` behaviour 4).
    pub fn apply_room_set(
        &self,
        author: &str,
        group: u64,
        changes: &[crate::docs::SetChange],
    ) -> Result<Value, RpcError> {
        Self::apply_set_in(&mut self.state(), author, group, changes)
    }

    fn apply_set_in(
        st: &mut State,
        author: &str,
        group: u64,
        changes: &[crate::docs::SetChange],
    ) -> Result<Value, RpcError> {
        let ws = st
            .ws
            .as_mut()
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))?;
        let done = ws.store.apply_set(author, group, changes)?;
        let mut notes = Vec::new();
        for (old, new) in &done.moved {
            for c in ws.store.clients(new) {
                notes.push((c, "doc.renamed", json!({"doc": old, "to": new})));
            }
        }
        let mut documents = serde_json::Map::new();
        for (doc, o) in &done.edits {
            documents.insert(doc.clone(), json!({"revision": o.revision, "hash": o.hash}));
            if o.changed {
                for c in ws.store.clients(doc) {
                    notes.push((
                        c,
                        "doc.changed",
                        json!({"doc": doc, "revision": o.revision, "ops": o.ops, "author": author, "hash": o.hash}),
                    ));
                }
            }
        }
        for (c, method, params) in notes {
            st.notify_client(&c, method, params);
        }
        Ok(Value::Object(documents))
    }

    /// Saves the room's modified documents (`SPEC-0323` behaviour 6).
    pub fn autosave_room(&self) {
        let mut st = self.state();
        let saved = match st.ws.as_mut() {
            Some(ws) if ws.store.in_room() => ws
                .store
                .autosave()
                .into_iter()
                .map(|(doc, revision)| (ws.store.clients(&doc), doc, revision))
                .collect::<Vec<_>>(),
            _ => return,
        };
        for (clients, doc, revision) in saved {
            for c in clients {
                st.notify_client(&c, "doc.saved", json!({"doc": doc, "revision": revision}));
            }
        }
    }

    /// A file operation of a session in a project with a room, ordered like an edit.
    fn room_fs(&self, client: &str, method: &str, params: &Value) -> Result<Value, RpcError> {
        use crate::docs::SetChange;
        let text_of = |name: &str| {
            params[name]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| RpcError::new(ErrorCode::Invalid, format!("`{name}` is missing")))
        };
        let path = params["path"].as_str().unwrap_or_default().to_owned();
        let change = match method {
            "fs.write" => {
                let text = text_of("text")?;
                match self.open_for_room(&path) {
                    Ok(info) => SetChange::Edit {
                        path: info.doc,
                        base: Some(info.revision),
                        ops: crate::ot::TextOp::diff(&info.text, &text).to_ops(),
                    },
                    Err(e) if e.code == ErrorCode::NotFound => SetChange::Create {
                        path: path.clone(),
                        dir: false,
                        text: Some(text),
                        blob: None,
                    },
                    Err(e) => return Err(e),
                }
            }
            "fs.create" => SetChange::Create {
                path: path.clone(),
                dir: params["kind"].as_str() == Some("dir"),
                text: None,
                blob: None,
            },
            "fs.rename" => SetChange::Rename {
                from: text_of("from")?,
                to: text_of("to")?,
            },
            _ => {
                let root = self
                    .root()
                    .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))?;
                let meta =
                    <crate::beneath::Entry as crate::beneath::Wire>::find(&root, &path)?.stat();
                if meta.is_ok_and(|m| m.kind == "dir")
                    && params["recursive"].as_bool() != Some(true)
                {
                    return Err(RpcError::new(
                        ErrorCode::Invalid,
                        format!("{path} is a folder; pass recursive: true"),
                    ));
                }
                SetChange::Delete { path: path.clone() }
            }
        };
        let group = self
            .0
            .room
            .get()
            .map(|r| r.next_group())
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no room"))?;
        self.apply_room_set(client, group, std::slice::from_ref(&change))?;
        match change {
            SetChange::Rename { from, to } => Ok(json!({ "from": from, "to": to })),
            SetChange::Edit { path, .. }
            | SetChange::Create { path, .. }
            | SetChange::Delete { path } => Ok(json!({ "path": path })),
        }
    }

    /// Applies edits the host carries out for the person of `client` (a refactoring, a quick fix) as
    /// one change set of theirs: `edits` makes the operations of each document from its text now
    /// (`SPEC-0323` v26 behaviour 4). Answers the change's group, by which `room.undo` takes back
    /// exactly this one (v29 behaviour 115); `None` without a room.
    pub fn apply_for_person(
        &self,
        client: &str,
        docs: &[String],
        edits: impl Fn(usize, &str) -> Result<Vec<Op>, RpcError>,
    ) -> Result<Option<u64>, RpcError> {
        let Some(room) = self.0.room.get().filter(|_| self.in_room()) else {
            return Ok(None);
        };
        let mut set = Vec::with_capacity(docs.len());
        for (i, doc) in docs.iter().enumerate() {
            let info = self.open_for_room(doc)?;
            set.push(crate::docs::SetChange::Edit {
                ops: edits(i, &info.text)?,
                path: info.doc,
                base: Some(info.revision),
            });
        }
        let group = room.next_group();
        self.apply_room_set(client, group, &set)?;
        Ok(Some(group))
    }

    fn in_room(&self) -> bool {
        self.state().ws.as_ref().is_some_and(|w| w.store.in_room())
    }

    /// A reference that does not keep the backend alive.
    pub fn downgrade(&self) -> WeakBackend {
        WeakBackend(Arc::downgrade(&self.0))
    }

    /// The configuration.
    pub fn config(&self) -> &BackendConfig {
        &self.0.config
    }

    /// Binds `method` of capability `family` to `handler`, behind `right`. Handlers run on their
    /// own thread with a cancellation handle (`$/cancel`, `deadline_ms`).
    pub fn register(&self, family: &str, method: &str, right: Right, handler: Handler) {
        self.register_inner(family, method, right, false, handler);
    }

    /// [`Backend::register`] for a method that changes or runs something: each call is written
    /// to the audit log with its outcome (`ADR-0025` §4, `SPEC-0318` behaviour 6).
    pub fn register_audited(&self, family: &str, method: &str, right: Right, handler: Handler) {
        self.register_inner(family, method, right, true, handler);
    }

    fn register_inner(
        &self,
        family: &str,
        method: &str,
        right: Right,
        audit: bool,
        handler: Handler,
    ) {
        // The `ui` family is bound only in the process that owns the window, and only with the
        // right `ui` (SPEC-0319 behaviour 31, SPEC-0324 v10 behaviour 8b).
        if (family == RESERVED_UI_FAMILY || is_ui_method(method))
            && !(self.0.config.window_ui
                && family == RESERVED_UI_FAMILY
                && is_ui_method(method)
                && right == Right::Ui)
        {
            debug_assert!(false, "the `ui` family is reserved: {method}");
            return;
        }
        self.0
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                method.to_owned(),
                Registered {
                    right,
                    handler,
                    audit,
                },
            );
        self.0
            .families
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(family.to_owned());
    }

    /// From now on only `methods` of the bound methods answer; every other one, also one bound
    /// later, is `unavailable` with `reason` (`SPEC-0386` v3.6 behaviour 10b). The first call holds.
    pub fn allow_only(&self, methods: &'static [&'static str], reason: &'static str) {
        let _ = self.0.only.set((methods, reason));
    }

    /// Whether [`Backend::allow_only`] was called.
    pub fn is_limited(&self) -> bool {
        self.0.only.get().is_some()
    }

    /// Who may not run a program cannot change what `places` answers either, beside every `.git`
    /// (`SPEC-0386` v3.18 behaviour 63).
    pub fn guard_git(&self, places: crate::gitfiles::Places) {
        let _ = self.0.git_places.set(places);
    }

    /// Refuses `changes` that reach Git's own files when `rights` run no program, or nobody runs one
    /// here ([`Backend::allow_only`]): whoever later uses Git in the folder would run what they name.
    pub(crate) fn may_change(
        &self,
        rights: &[Right],
        changes: &[crate::docs::SetChange],
    ) -> Result<(), RpcError> {
        if !self.is_limited() && crate::gitfiles::RUNS.iter().any(|r| rights.contains(r)) {
            return Ok(());
        }
        let Some(root) = self.root() else {
            return Ok(());
        };
        crate::gitfiles::check_set(&root, changes, self.0.git_places.get())
    }

    /// [`Self::may_change`] for a request that names what it changes itself.
    fn may_change_by(&self, rights: &[Right], method: &str, p: &Value) -> Result<(), RpcError> {
        use crate::docs::SetChange;
        let named = |key: &str| p[key].as_str().unwrap_or_default().to_owned();
        let change = match method {
            "doc.edit" => SetChange::Edit {
                path: named("doc"),
                base: None,
                ops: Vec::new(),
            },
            "fs.write" | "fs.create" => SetChange::Create {
                path: named("path"),
                dir: false,
                text: None,
                blob: None,
            },
            "fs.rename" => SetChange::Rename {
                from: named("from"),
                to: named("to"),
            },
            "fs.delete" => SetChange::Delete {
                path: named("path"),
            },
            _ => return Ok(()),
        };
        self.may_change(rights, &[change])
    }

    /// From now on every request but those of the session itself and [`WHILE_HELD`] is `unavailable`
    /// with `why`; `None` serves the project again (`SPEC-0386` behaviour 71).
    pub fn hold_back(&self, why: Option<String>) {
        *self.0.held_back.lock().unwrap_or_else(|e| e.into_inner()) = why;
    }

    /// `handler`, or the refusal of [`Backend::allow_only`] in its place.
    fn allowed(&self, method: &str, handler: Handler) -> Handler {
        match self.0.only.get() {
            Some((methods, reason)) if !methods.contains(&method) => {
                let said = format!("{method} is not available: {reason}");
                Arc::new(move |_| Err(RpcError::new(ErrorCode::Unavailable, said.clone())))
            }
            _ => handler,
        }
    }

    /// Whether this backend runs in the process that owns the window and may bind the `ui`
    /// family for its paired devices (`SPEC-0324` v10 behaviour 8b).
    pub fn serves_window_ui(&self) -> bool {
        self.0.config.window_ui
    }

    /// The capabilities offered in `session.hello`.
    pub fn capabilities(&self) -> Vec<String> {
        let mut caps: Vec<String> = CAPABILITIES.iter().map(|c| (*c).to_owned()).collect();
        caps.extend(
            self.0
                .families
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .cloned(),
        );
        caps
    }

    /// The methods bound on this backend, sorted (the surface [`crate::hello::MINOR`] stands for).
    pub fn method_names(&self) -> Vec<String> {
        let handlers = self.0.handlers.lock().unwrap_or_else(|e| e.into_inner());
        let mut names: Vec<String> = handlers.keys().cloned().collect();
        names.sort();
        names
    }

    /// Live sessions (connected or waiting for reattachment).
    pub fn sessions(&self) -> usize {
        self.state().sessions.len()
    }

    /// The peers of the connected sessions whose peer starts with `prefix`, sorted and without
    /// repeats (`SPEC-0376` behaviour 10).
    pub fn connected_peers(&self, prefix: &str) -> Vec<String> {
        let peers: BTreeSet<String> = self
            .state()
            .sessions
            .values()
            .filter(|s| s.link.is_some())
            .filter_map(|s| s.peer.clone())
            .filter(|p| p.starts_with(prefix))
            .collect();
        peers.into_iter().collect()
    }

    /// Whether `person`, a peer without its name, may use `right` here now, connected or not. In a
    /// project with a room only a member whose role grants it (`SPEC-0323` behaviours 16, 99); without
    /// one a signed-in person only looks (`SPEC-0385` behaviour 29). Nor may anybody whose connected
    /// sessions have all lost the right.
    pub fn person_may(&self, person: &str, right: Right) -> bool {
        let placed = match self.0.room.get().filter(|r| r.exists()) {
            Some(room) => room.member_may(person, right),
            None => right == Right::View || !person.starts_with(SIGNED_IN),
        };
        let own = |p: &str| {
            p.strip_prefix(person)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
        };
        let state = self.state();
        let live = state.sessions.values().filter(|s| s.link.is_some());
        let mut held = live
            .filter(|s| s.peer.as_deref().is_some_and(own))
            .map(|s| s.rights.contains(&right))
            .peekable();
        placed && (held.peek().is_none() || held.any(|has| has))
    }

    /// Whether session `id` exists and is connected.
    pub fn connected(&self, id: &str) -> Option<bool> {
        self.state().sessions.get(id).map(|s| s.link.is_some())
    }

    /// Blocks until a session existed and none is left (bye, or reattach period over), or until
    /// `limit` passes; returns whether it became idle.
    pub fn wait_idle(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        let mut st = self.state();
        loop {
            if st.ever && st.sessions.is_empty() {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            st = self
                .0
                .idle
                .wait_timeout(st, (deadline - now).min(Duration::from_millis(500)))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    /// Writes the audit lines of device sessions to `<dir>/remote/audit.jsonl` instead of the state
    /// folder's (`SPEC-0376` behaviour 4).
    pub fn audit_devices_in(&self, dir: &Path) {
        *self
            .0
            .device_audit
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(dir.to_path_buf());
    }

    /// The audit log of device sessions: the folder of [`Self::audit_devices_in`], otherwise
    /// [`Self::audit_file`].
    pub fn device_audit_file(&self) -> Option<PathBuf> {
        self.device_audit_dir()
            .map(|d| d.join("remote/audit.jsonl"))
    }

    fn device_audit_dir(&self) -> Option<PathBuf> {
        self.0
            .device_audit
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .or_else(|| self.0.config.state_dir.clone())
    }

    /// The audit log file, when there is a state folder.
    pub fn audit_file(&self) -> Option<PathBuf> {
        self.0
            .config
            .state_dir
            .as_ref()
            .map(|d| d.join("remote/audit.jsonl"))
    }

    /// Whether `link` is an anonymous link of the fixed project's room that works now
    /// (`SPEC-0325` behaviour 13).
    pub fn anonymous_link_live(&self, link: &str) -> bool {
        match (self.0.room.get(), self.0.config.folder.as_ref()) {
            (Some(room), Some(folder)) => room.anonymous_link_live(folder, link),
            _ => false,
        }
    }

    /// The session `sid`'s place in the project room, if it has one (`SPEC-0323` v11).
    pub fn room_seat(&self, sid: &str) -> Option<RoomSeat> {
        self.0.room.get().and_then(|r| r.seat(sid))
    }

    /// Runs `act` while the session `sid` is a member of the room whose role grants `right`; `false`
    /// without running it otherwise. A change of role waits for `act`, which must not block
    /// (`SPEC-0323` v23 behaviour 99).
    pub fn while_granted(&self, sid: &str, right: Right, act: &mut dyn FnMut()) -> bool {
        self.0
            .room
            .get()
            .is_some_and(|r| r.while_granted(sid, right, act))
    }

    /// Sends `method` to the room's members but `except`, never to guests (`SPEC-0323` v11
    /// behaviour 73); nothing without a room.
    pub fn notify_room_members(&self, method: &'static str, params: Value, except: &str) {
        if let Some(r) = self.0.room.get() {
            r.notify_members(method, params, except);
        }
    }

    /// Writes one line to the audit log (method, target, outcome; never content).
    pub fn audit_event(&self, method: &str, target: Option<&str>, outcome: &str) {
        self.audit(method, target, outcome);
    }

    /// The same for something done to a device or a guest, such as letting one in: the line goes to the
    /// log of the devices' own lines ([`Self::device_audit_file`], `SPEC-0323` behaviour 109).
    pub fn device_event(&self, method: &str, target: Option<&str>, outcome: &str) {
        self.audit_to(self.device_audit_dir(), None, method, target, outcome, None);
    }

    /// Ends every session whose device name starts with `prefix` at once (revocation,
    /// `SPEC-0321` behaviour 19); nothing waits for a reattachment.
    pub fn end_sessions_of(&self, prefix: &str) {
        let mut st = self.state();
        let ids: Vec<String> = st
            .sessions
            .iter()
            .filter(|(_, s)| s.peer.as_deref().is_some_and(|p| p.starts_with(prefix)))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.end_session(&mut st, &id, "revoked");
        }
    }

    /// Ends the sessions of a device with `why` in the log (`SPEC-0324` behaviours 8, 11).
    pub fn end_sessions_why(&self, prefix: &str, why: &str) {
        let mut st = self.state();
        let ids: Vec<String> = st
            .sessions
            .iter()
            .filter(|(_, s)| s.peer.as_deref().is_some_and(|p| p.starts_with(prefix)))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.end_session(&mut st, &id, why);
        }
    }

    /// Gives the live sessions of a device new rights (`SPEC-0324` behaviour 8). A session that
    /// loses a right ends, so that no open stream keeps it; one that only gains rights keeps
    /// running and is told, but never holds more than its role in a room left it (`SPEC-0323`
    /// behaviours 13, 14). Answers whether any session ended.
    pub fn set_rights_of(&self, prefix: &str, rights: &[Right]) -> bool {
        let mut st = self.state();
        let peers: Vec<(String, bool, Vec<Right>)> = st
            .sessions
            .iter()
            .filter(|(_, s)| s.peer.as_deref().is_some_and(|p| p.starts_with(prefix)))
            .filter_map(|(id, s)| {
                let within = |r: &Right| s.limit.as_ref().is_none_or(|l| l.contains(r));
                let now: Vec<Right> = rights.iter().copied().filter(within).collect();
                let narrowed = s.rights.iter().any(|r| !now.contains(r));
                let changed = narrowed || now.iter().any(|r| !s.rights.contains(r));
                changed.then(|| (id.clone(), narrowed, now))
            })
            .collect();
        let mut ended = false;
        for (id, narrowed, now) in peers {
            if narrowed {
                self.end_session(&mut st, &id, "rights-reduced");
                ended = true;
            } else {
                let names: Vec<&str> = now.iter().map(|r| r.name()).collect();
                if let Some(session) = st.sessions.get_mut(&id) {
                    session.rights = now;
                }
                st.notify(
                    &id,
                    "device.rights",
                    json!({ "rights": names }),
                    Priority::Interactive,
                );
            }
        }
        ended
    }

    /// Posts a notice to every session and keeps it for `notice.list` (`SPEC-0324` behaviour 13).
    pub fn post_notice(&self, kind: &str, title: &str, detail: Option<&str>) {
        let seq = self.0.next_notice.fetch_add(1, Ordering::SeqCst);
        let notice = json!({
            "seq": seq, "time": now_ms(), "kind": kind, "title": title, "detail": detail,
        });
        if let Ok(mut notices) = self.0.notices.lock() {
            if notices.len() >= NOTICES {
                notices.pop_front();
            }
            notices.push_back(notice.clone());
        }
        // Guests of a room get no host notices; asked before the state lock is taken.
        let guests = self
            .0
            .room
            .get()
            .map(|r| r.guest_sessions())
            .unwrap_or_default();
        let mut st = self.state();
        let ids: Vec<String> = st
            .sessions
            .keys()
            .filter(|sid| !guests.contains(sid))
            .cloned()
            .collect();
        for sid in ids {
            st.notify(&sid, "notice.posted", notice.clone(), Priority::Bulk);
        }
    }

    /// The one folder this backend serves, when it was given one.
    pub fn served_folder(&self) -> Option<PathBuf> {
        self.0.config.folder.clone()
    }

    /// The workspace's root, once a session opened it.
    pub fn root(&self) -> Option<PathBuf> {
        self.state().ws.as_ref().map(|w| w.root.clone())
    }

    /// The current state of open document `doc`.
    pub fn document(&self, doc: &str) -> Option<DocInfo> {
        self.state().ws.as_ref()?.store.snapshot(doc).ok()
    }

    /// The open documents with their revisions.
    pub fn documents(&self) -> Vec<(String, u64)> {
        let st = self.state();
        let Some(ws) = st.ws.as_ref() else {
            return Vec::new();
        };
        ws.store
            .ids()
            .into_iter()
            .filter_map(|id| ws.store.snapshot(&id).ok().map(|d| (id, d.revision)))
            .collect()
    }

    /// Runs `act`, which changes files of the project, with the files whose text is not saved: until
    /// it returns no document is edited, saved, opened or closed. Then the open documents without
    /// unsaved text take what is on the disk, before anybody edits them again (`SPEC-0318` v14
    /// behaviour 50). `act` must not ask this backend for anything.
    pub fn between_edits<T>(
        &self,
        act: impl FnOnce(&BTreeSet<PathBuf>) -> T,
    ) -> Result<T, RpcError> {
        let mut st = self.state();
        let none = || RpcError::new(ErrorCode::Unavailable, "no workspace");
        let ws = st.ws.as_ref().ok_or_else(none)?;
        let (unsaved, saved) = (ws.store.unsaved_files(), ws.store.saved_ids());
        let done = act(&unsaved);
        st.look_at_disk(&saved);
        Ok(done)
    }

    /// Whether a session that holds one of `rights` now has `doc` open.
    pub fn open_with(&self, doc: &str, rights: &[Right]) -> bool {
        let sessions: Vec<String> = {
            let st = self.state();
            // In a workspace the server says it: nobody has the document open here.
            if let Some(programs) = st.ws.as_ref().and_then(|w| w.store.mirrored(doc)) {
                return programs;
            }
            let clients = st.ws.as_ref().map(|w| w.store.clients(doc));
            clients
                .unwrap_or_default()
                .iter()
                .filter_map(|c| st.by_client.get(c).cloned())
                .collect()
        };
        sessions.iter().any(|sid| {
            let held = self.session_rights(sid);
            held.iter().any(|r| rights.contains(r))
        })
    }

    /// Sends `method` to every session that has `doc` open (bulk priority: diagnostics).
    pub fn notify_doc(&self, doc: &str, method: &str, params: Value) {
        let mut st = self.state();
        // In a workspace nobody has it open: the server passes it to those who have it open there.
        if st
            .ws
            .as_ref()
            .is_some_and(|w| w.store.mirrored(doc).is_some())
        {
            let of = |s: &Session| s.rights.contains(&Right::View);
            let all = st.sessions.iter().filter(|(_, s)| of(s));
            for sid in all.map(|(sid, _)| sid.clone()).collect::<Vec<_>>() {
                st.notify(&sid, method, params.clone(), Priority::Bulk);
            }
            return;
        }
        let clients = st
            .ws
            .as_ref()
            .map(|w| w.store.clients(doc))
            .unwrap_or_default();
        for c in clients {
            if let Some(sid) = st.by_client.get(&c).cloned() {
                st.notify(&sid, method, params.clone(), Priority::Bulk);
            }
        }
    }

    /// Sends `method` to the sessions whose device name passes `pick` (`None`: the user's own
    /// session), as `workspace.changed` (`SPEC-0364` v2 behaviour 24).
    pub fn notify_where(&self, method: &str, params: Value, pick: impl Fn(Option<&str>) -> bool) {
        let mut st = self.state();
        let ids: Vec<String> = st
            .sessions
            .iter()
            .filter(|(_, s)| pick(s.peer.as_deref()))
            .map(|(id, _)| id.clone())
            .collect();
        for sid in ids {
            st.notify(&sid, method, params.clone(), Priority::Bulk);
        }
    }

    /// Whether [`Backend::retire`] was called: its folder is served no more.
    pub fn is_retired(&self) -> bool {
        self.0.retired.load(Ordering::Relaxed)
    }

    /// Sends `method` to every session with what `params` makes of its rights now; nothing where that
    /// is `None`, and never to a guest of the room.
    pub fn notify_by_rights(&self, method: &str, params: impl Fn(&[Right]) -> Option<Value>) {
        // Asked before the state lock is taken.
        let room = self.0.room.get();
        let guests = room.map(|r| r.guest_sessions()).unwrap_or_default();
        let ids: Vec<String> = self.state().sessions.keys().cloned().collect();
        for sid in ids.iter().filter(|sid| !guests.contains(sid)) {
            if let Some(params) = params(&self.session_rights(sid)) {
                self.state()
                    .notify(sid, method, params, Priority::Interactive);
            }
        }
    }

    /// How many allowed requests needed the right `edit` so far, which people send by typing: the
    /// input that a backend without programs of its own takes (`SPEC-0386` behaviour 69).
    pub fn inputs(&self) -> u64 {
        self.0.inputs_seen.load(Ordering::Relaxed)
    }

    /// Ends every session with `why` and lets go of the folder: its documents and its file
    /// watcher (a workspace removed from its set, `SPEC-0364` v2 behaviour 21).
    pub fn retire(&self, why: &str) {
        let mut st = self.state();
        let ids: Vec<String> = st.sessions.keys().cloned().collect();
        for id in ids {
            self.end_session(&mut st, &id, why);
        }
        st.ws = None;
        self.0.retired.store(true, Ordering::Relaxed);
    }

    /// Sends `method` to every session; `port.*` not to a room's guests, since ports name the
    /// members' processes (`SPEC-0323` v15 behaviour 81).
    pub fn broadcast(&self, method: &str, params: Value) {
        let guests = if method.starts_with("port.") {
            self.0
                .room
                .get()
                .map(|r| r.guest_sessions())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut st = self.state();
        let ids: Vec<String> = st
            .sessions
            .keys()
            .filter(|sid| !guests.contains(sid))
            .cloned()
            .collect();
        for sid in ids {
            st.notify(&sid, method, params.clone(), Priority::Bulk);
        }
    }

    /// Applies an agent's change of open documents through the store, all or nothing
    /// (`SPEC-0317` v13 details 3–5): every client receives `doc.changed` with author `agent`,
    /// and `doc.saved` for a document the store saved after it. Answers each document's revision
    /// and saved state, in the order of `edits`.
    pub fn agent_change(
        &self,
        edits: &[ferris_idea_editor::documents::DocumentEdit],
    ) -> Result<Vec<ferris_idea_editor::documents::DocumentEdited>, String> {
        let mut st = self.state();
        let ws = st.ws.as_mut().ok_or("no workspace")?;
        let applied = ws.store.agent_change(edits)?;
        let gaps = ws.store.take_history_gaps();
        let notes: Vec<(Vec<String>, &crate::docs::AgentApplied)> = applied
            .iter()
            .map(|a| (ws.store.clients(&a.doc), a))
            .collect();
        for (clients, a) in notes {
            for c in clients {
                if a.outcome.changed {
                    st.notify_client(
                        &c,
                        "doc.changed",
                        json!({"doc": a.doc, "revision": a.outcome.revision, "ops": a.outcome.ops,
                            "author": crate::docs::AGENT, "hash": a.outcome.hash}),
                    );
                }
                if a.saved {
                    st.notify_client(
                        &c,
                        "doc.saved",
                        json!({"doc": a.doc, "revision": a.edited.revision}),
                    );
                }
            }
        }
        drop(st);
        self.report_history_gaps(&gaps);
        Ok(applied.iter().map(|a| a.edited).collect())
    }

    /// Changes open document `doc` on the backend's own behalf (a rename or code action of a
    /// language server, `SPEC-0318` behaviour 12): `ops` refer to its current text; every client
    /// receives `doc.changed` with `author`.
    pub fn host_edit(&self, doc: &str, author: &str, ops: &[Op]) -> Result<EditOutcome, RpcError> {
        let mut st = self.state();
        let ws = st
            .ws
            .as_mut()
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))?;
        let o = ws.store.host_edit(doc, author, ops)?;
        let clients = ws.store.clients(doc);
        if o.changed {
            for c in clients {
                st.notify_client(
                    &c,
                    "doc.changed",
                    json!({"doc": doc, "revision": o.revision, "ops": o.ops, "author": author, "hash": o.hash}),
                );
            }
        }
        Ok(o)
    }

    fn audit(&self, method: &str, path: Option<&str>, outcome: &str) {
        self.audit_for(None, method, path, outcome);
    }

    /// Audits as the session `sid`, whose device (if any) is the peer.
    fn audit_session(&self, sid: &str, method: &str, path: Option<&str>, outcome: &str) {
        let peer = self.state().sessions.get(sid).and_then(|s| s.peer.clone());
        self.audit_for(peer.as_deref(), method, path, outcome);
    }

    fn audit_for(&self, peer: Option<&str>, method: &str, path: Option<&str>, outcome: &str) {
        self.audit_line(peer, method, path, outcome, None);
    }

    /// Before a request that needs more than `view` and goes to the server's log runs: its record, without
    /// which it does not run (`SPEC-0386` v3.18 behaviour 73). A plain log has only the line after it.
    fn asked(
        &self,
        peer: Option<&str>,
        method: &str,
        need: Option<Right>,
        path: Option<&str>,
    ) -> Result<(), RpcError> {
        if self.0.config.audit.is_none()
            || matches!(need, None | Some(Right::View))
            || self.audit_line(peer, method, path, "asked", None)
        {
            return Ok(());
        }
        Err(RpcError::new(
            ErrorCode::Unavailable,
            format!("{method} did not run: the server's audit log takes no record"),
        )
        .hint("the server's operator finds the reason in its output"))
    }

    /// Whether the server's log, if there is one, took the line.
    fn audit_line(
        &self,
        peer: Option<&str>,
        method: &str,
        path: Option<&str>,
        outcome: &str,
        capability: Option<&str>,
    ) -> bool {
        let dir = if peer.is_some_and(|p| p.starts_with("device:")) {
            self.device_audit_dir()
        } else {
            self.0.config.state_dir.clone()
        };
        self.audit_to(dir, peer, method, path, outcome, capability)
    }

    /// Writes a line to the server's sealed log, when it has one, and to the one in `dir`; a line that
    /// no device wrote is only in the sealed one then. False when the sealed log did not take it.
    fn audit_to(
        &self,
        dir: Option<PathBuf>,
        peer: Option<&str>,
        method: &str,
        path: Option<&str>,
        outcome: &str,
        capability: Option<&str>,
    ) -> bool {
        let mut taken = true;
        if let Some(sink) = &self.0.config.audit {
            taken = sink.record(&crate::audit_sink::AuditLine {
                peer: peer.unwrap_or(&self.0.config.peer),
                method,
                path,
                outcome,
                workspace: self.0.config.workspace.as_deref(),
                capability,
            });
            if !peer.is_some_and(|p| p.starts_with("device:")) {
                return taken;
            }
        }
        let Some(dir) = dir else {
            return taken;
        };
        let remote = dir.join("remote");
        if crate::reattach::private_dir(&dir).is_ok()
            && crate::reattach::private_dir(&remote).is_ok()
        {
            let mut line = json!({
                "time": now_ms(), "peer": peer.unwrap_or(&self.0.config.peer), "method": method,
                "path": path, "outcome": outcome,
            });
            if let Some(ws) = &self.0.config.workspace {
                line["workspace"] = json!(ws);
            }
            if let Some(c) = capability {
                line["capability"] = json!(c);
            }
            let line = line.to_string();
            if let Err(e) = crate::reattach::append_private(&remote.join("audit.jsonl"), &line) {
                log(&format!("audit log: {e}"));
            }
        }
        taken
    }

    /// Ends the sessions whose time to come back is over, and answers when the next one's is.
    fn reap(&self) -> Option<Duration> {
        let limit = self.0.config.reattach;
        let mut st = self.state();
        let expired: Vec<String> = st
            .sessions
            .iter()
            .filter(|(_, s)| s.detached.is_some_and(|t| t.elapsed() >= limit))
            .map(|(k, _)| k.clone())
            .collect();
        for sid in expired {
            log(&format!("session {sid}: reattach period over, ended"));
            self.end_session(&mut st, &sid, "expired");
        }
        let gone = st.sessions.values().filter_map(|s| s.detached);
        gone.map(|t| limit.saturating_sub(t.elapsed())).min()
    }

    fn end_session(&self, st: &mut State, sid: &str, why: &str) {
        let Some(mut s) = st.sessions.remove(sid) else {
            return;
        };
        // Recorded first: whoever sees the session end finds the reason in the audit already
        // (`SPEC-0324` behaviour 8; a narrowing's `rights-reduced` was written after the close).
        self.audit_for(s.peer.as_deref(), "session.end", None, why);
        // Terminals, runs and forwards of the session end with it; outside the lock, because
        // their cleanup may talk to the backend.
        let hooks = std::mem::take(&mut s.on_end);
        if !hooks.is_empty() {
            std::thread::spawn(move || hooks.into_iter().for_each(|h| h()));
        }
        if let Ok(mut inputs) = self.0.inputs.lock() {
            inputs.retain(|_, (owner, _)| owner != sid);
        }
        if let Ok(mut edits) = self.0.edit_audit.lock() {
            edits.retain(|(owner, _), _| owner != sid);
        }
        if let Some(link) = &s.link {
            link.credits.close();
        }
        st.by_client.remove(&s.client);
        if let Some(ws) = st.ws.as_mut() {
            ws.store.close_client(&s.client);
        }
        if let Some((path, stop)) = &s.socket {
            stop.store(true, Ordering::SeqCst);
            #[cfg(unix)]
            let _ = std::os::unix::net::UnixStream::connect(path);
            let _ = std::fs::remove_file(path);
        }
        if let Some(link) = &s.link {
            link.out.finish();
        }
        if st.sessions.is_empty() {
            self.0.idle.notify_all();
        }
    }

    /// Serves one connection until it ends: the first message is `session.hello` or
    /// `session.resume`; a session outlives its connection for the reattach period.
    pub fn serve(&self, transport: Transport) {
        self.serve_inner(transport, false, None, None, None);
    }

    /// Serves a connection whose first frame a workspace set already read to choose this
    /// workspace (`SPEC-0364` behaviour 4); `peer` is the paired device with its rights here.
    pub fn serve_opened(&self, transport: Transport, first: Frame, peer: Option<Peer>) {
        self.serve_inner(transport, false, peer, None, Some(first));
    }

    /// As [`Backend::serve_opened`], for a person whose connection came with `sign_in`: only the same
    /// sign-in resumes its sessions, and they end with it.
    pub(crate) fn serve_signed_in(
        &self,
        transport: Transport,
        first: Frame,
        peer: Option<Peer>,
        sign_in: Option<SignIn>,
    ) {
        self.serve_inner(transport, false, peer, sign_in, Some(first));
    }

    /// Whether session `id` lives in this backend (connected or waiting for reattachment).
    pub fn has_session(&self, id: &str) -> bool {
        self.state().sessions.contains_key(id)
    }

    /// Serves a connection of a paired device: its sessions have the device's rights and only
    /// that device can resume them (`SPEC-0321` behaviour 18).
    pub fn serve_as(&self, transport: Transport, peer: Peer) {
        self.serve_inner(transport, false, Some(peer), None, None);
    }

    fn serve_inner(
        &self,
        transport: Transport,
        resume_only: bool,
        peer: Option<Peer>,
        sign_in: Option<SignIn>,
        first: Option<Frame>,
    ) {
        let Transport {
            mut reader,
            writer,
            closer,
        } = transport;
        let out = Arc::new(Outbox::default());
        out.spawn_writer(writer, Arc::clone(&closer));
        let parts = ConnectionLink {
            peer,
            sign_in,
            out: Arc::clone(&out),
            credits: Arc::new(Credits::default()),
            closer: Arc::clone(&closer),
        };
        let started = Arc::new(AtomicBool::new(false));
        {
            let (started, out, closer) = (Arc::clone(&started), Arc::clone(&out), closer.clone());
            let limit = self.0.config.hello_timeout;
            std::thread::spawn(move || {
                let t0 = Instant::now();
                while t0.elapsed() < limit {
                    if started.load(Ordering::SeqCst) || out.is_closed() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if !started.load(Ordering::SeqCst) {
                    log(&format!(
                        "no session.hello within {} s; connection closed",
                        limit.as_secs()
                    ));
                    out.close();
                    closer();
                }
            });
        }
        let first = match first.map_or_else(|| read_frame(&mut reader), |f| Ok(Some(f))) {
            Ok(Some(f)) => f,
            Ok(None) => {
                out.close();
                return;
            }
            Err(e) => {
                log(&format!("connection closed: {e}"));
                out.close();
                closer();
                return;
            }
        };
        let opened = match first.text().map(Message::parse) {
            Some(Ok(Message::Request { id, method, params })) => match method.as_str() {
                "session.hello" if !resume_only => self.hello(id, &params, &parts),
                "session.resume" => self.resume(id, &params, &parts),
                other => Err(format!("first message {other:?} is not hello or resume")),
            },
            _ => Err("the first frame is not a request".into()),
        };
        let (sid, generation) = match opened {
            Ok(x) => x,
            Err(why) => {
                // A refusal is sent before the connection closes; anything else gets no answer.
                log(&format!("connection closed: {why}"));
                out.finish();
                return;
            }
        };
        started.store(true, Ordering::SeqCst);
        let last = Arc::new(Mutex::new(Instant::now()));
        // Dropped with the reader, however that ends.
        let (reading, over) = std::sync::mpsc::channel::<()>();
        {
            let (last, me) = (Arc::clone(&last), self.clone());
            let (sid, out, closer) = (sid.clone(), Arc::clone(&out), closer.clone());
            let limit = self.0.config.idle_timeout;
            std::thread::spawn(move || {
                loop {
                    // It wakes when the limit can be reached and not before: many short sleeps cost a
                    // workspace's sandbox more than all the rest (`SPEC-0386` behaviour 69).
                    let quiet = last.lock().map(|t| t.elapsed()).unwrap_or_default();
                    let end = over.recv_timeout(limit.saturating_sub(quiet));
                    if end != Err(RecvTimeoutError::Timeout) || out.is_closed() {
                        return;
                    }
                    let quiet = last.lock().map(|t| t.elapsed()).unwrap_or_default();
                    if quiet >= limit {
                        log(&format!(
                            "session {sid}: no traffic for {} s, treated as a break",
                            limit.as_secs()
                        ));
                        me.detach(&sid, generation);
                        out.close();
                        closer();
                        return;
                    }
                }
            });
        }
        let inflight: Arc<Mutex<HashMap<String, CancelToken>>> = Arc::default();
        loop {
            let frame = match read_frame(&mut reader) {
                Ok(Some(f)) => f,
                Ok(None) => break,
                Err(e) => {
                    log(&format!("session {sid}: connection closed: {e}"));
                    break;
                }
            };
            if let Ok(mut t) = last.lock() {
                *t = Instant::now();
            }
            match frame.kind {
                FrameKind::Message => {
                    let msg = match frame.text().map(Message::parse) {
                        Some(Ok(m)) => m,
                        _ => {
                            log(&format!(
                                "session {sid}: malformed message; connection closed"
                            ));
                            break;
                        }
                    };
                    let current = self.link_of(&sid, generation);
                    let Some(link) = current else {
                        break;
                    };
                    match msg {
                        Message::Request { id, method, params } => {
                            self.request(&sid, &link, id, &method, params, &inflight);
                            if method == "session.bye" {
                                drop(reading);
                                // Only then the reader goes: a window that still writes (credit for a
                                // stream) would meet a broken pipe and drop the answer unread.
                                out.wait_closed(BYE_WRITTEN);
                                return;
                            }
                        }
                        Message::Notification { method, params } => match method.as_str() {
                            "$/cancel" => {
                                if let Some(t) = inflight
                                    .lock()
                                    .ok()
                                    .and_then(|m| m.get(&params["id"].to_string()).cloned())
                                {
                                    t.stop(Stop::Cancelled);
                                }
                            }
                            "session.ack" => self.ack(&sid, &params),
                            _ => {}
                        },
                        Message::Response { .. } => {}
                    }
                }
                FrameKind::Credit => {
                    if let (Some(n), Some(link)) =
                        (frame.credit_bytes(), self.link_of(&sid, generation))
                    {
                        link.credits.grant(frame.stream, n);
                    }
                }
                FrameKind::Data | FrameKind::Close => self.stream_in(&sid, generation, frame),
            }
        }
        drop(reading);
        for t in inflight
            .lock()
            .map(|m| m.values().cloned().collect::<Vec<_>>())
            .unwrap_or_default()
        {
            t.stop(Stop::Cancelled);
        }
        self.detach(&sid, generation);
        out.close();
        closer();
    }

    /// Routes what the window wrote to one of the session's streams, and gives the credit back.
    fn stream_in(&self, sid: &str, generation: u64, frame: Frame) {
        let sink = self
            .0
            .inputs
            .lock()
            .ok()
            .and_then(|m| m.get(&frame.stream).cloned())
            .filter(|(owner, _)| owner == sid)
            .map(|(_, s)| s);
        let Some(sink) = sink else {
            log(&format!(
                "session {sid}: data on stream {} that takes no input; dropped",
                frame.stream
            ));
            return;
        };
        match frame.kind {
            FrameKind::Data => {
                let n = frame.payload.len() as u32;
                sink(StreamIn::Data(frame.payload));
                if let (Some(link), Ok(b)) = (
                    self.link_of(sid, generation),
                    Frame::credit(frame.stream, n).encode(),
                ) {
                    link.out.push(b, Priority::Interactive);
                }
            }
            _ => {
                let reason = serde_json::from_slice::<Value>(&frame.payload)
                    .ok()
                    .and_then(|v| v["reason"].as_str().map(str::to_owned))
                    .unwrap_or_default();
                if let Ok(mut m) = self.0.inputs.lock() {
                    m.remove(&frame.stream);
                }
                sink(StreamIn::Closed(reason));
            }
        }
    }

    fn link_of(&self, sid: &str, generation: u64) -> Option<Link> {
        self.state()
            .sessions
            .get(sid)
            .and_then(|s| s.link.clone())
            .filter(|l| l.generation == generation)
    }

    fn detach(&self, sid: &str, generation: u64) {
        let mut st = self.state();
        if let Some(s) = st.sessions.get_mut(sid)
            && s.link.as_ref().is_some_and(|l| l.generation == generation)
        {
            if let Some(l) = s.link.take() {
                l.credits.close();
            }
            s.detached = Some(Instant::now());
            if let Some(reaper) = self.0.reaper.get() {
                reaper.0.unpark();
            }
            log(&format!(
                "session {sid}: connection lost; waiting {} s for reattachment",
                self.0.config.reattach.as_secs()
            ));
        }
    }

    fn ack(&self, sid: &str, params: &Value) {
        if let Some(seq) = params["seq"].as_u64()
            && let Some(s) = self.state().sessions.get_mut(sid)
        {
            s.events.ack(seq);
        }
    }

    fn hello(
        &self,
        id: Value,
        params: &Value,
        parts: &ConnectionLink,
    ) -> Result<(String, u64), String> {
        let refuse = |e: RpcError| {
            let link = Link {
                generation: 0,
                out: Arc::clone(&parts.out),
                credits: Arc::clone(&parts.credits),
                closer: Arc::clone(&parts.closer),
            };
            // Recorded before the answer: whoever sees the refusal finds it in the audit already.
            self.audit_for(
                parts.peer.as_ref().map(|p| p.name.as_str()),
                "session.hello",
                params["project"].as_str(),
                e.code.as_str(),
            );
            link.reply(id.clone(), Err(e.clone()));
            Err(e.to_string())
        };
        if params["protocol"] != PROTOCOL {
            return refuse(RpcError::new(
                ErrorCode::UnsupportedVersion,
                format!("protocol {} is not {PROTOCOL}", params["protocol"]),
            ));
        }
        let offered: Vec<u32> = params["majors"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.as_u64())
                    .map(|m| m as u32)
                    .collect()
            })
            .unwrap_or_default();
        let major = match choose_major(&offered, &supported_majors()) {
            Ok(m) => m,
            Err(e) => return refuse(e),
        };
        // A paired device may leave `project` empty: it gets the one folder the backend serves
        // (`SPEC-0326` v4 behaviour 14). Everyone else names it.
        let fixed_for_peer = parts
            .peer
            .as_ref()
            .and(self.0.config.folder.as_ref())
            .map(|f| f.display().to_string());
        let project = match (params["project"].as_str(), fixed_for_peer) {
            (Some("") | None, Some(fixed)) => fixed,
            (Some(p), _) => p.to_owned(),
            (None, None) => {
                return refuse(RpcError::new(ErrorCode::Invalid, "`project` is missing"));
            }
        };
        let project = project.as_str();
        let root = match std::fs::canonicalize(project) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return refuse(RpcError::new(ErrorCode::Denied, format!("{project}: {e}")));
            }
            Err(e) => {
                return refuse(RpcError::new(
                    ErrorCode::NotFound,
                    format!("{project}: {e}"),
                ));
            }
        };
        if !root.is_dir() {
            return refuse(RpcError::new(
                ErrorCode::Invalid,
                format!("{project} is not a folder"),
            ));
        }
        if let Err(e) = std::fs::read_dir(&root) {
            return refuse(RpcError::new(ErrorCode::Denied, format!("{project}: {e}")));
        }
        // A device is bound to one project; it cannot name another one (`SPEC-0324` behaviour 2).
        if parts.peer.is_some() && self.0.config.folder.is_none() {
            return refuse(
                RpcError::new(
                    ErrorCode::Denied,
                    "a paired device needs a backend with a fixed folder",
                )
                .hint("start it as `ferris-idea serve --pair <folder>`"),
            );
        }
        if let Some(fixed) = &self.0.config.folder
            && std::fs::canonicalize(fixed).ok().as_deref() != Some(root.as_path())
        {
            return refuse(RpcError::new(
                ErrorCode::Invalid,
                format!("this backend serves {}, not {project}", fixed.display()),
            ));
        }
        let mut has_room = self.has_room();
        let mut st = self.state();
        if let Some(ws) = &st.ws
            && ws.root != root
        {
            let other = ws.root.display().to_string();
            drop(st);
            return refuse(RpcError::new(
                ErrorCode::Invalid,
                format!("this backend already serves {other}"),
            ));
        }
        if st.ws.is_none() {
            let mut store = DocStore::new(root.clone(), self.0.config.registry.clone());
            // Without its room the project would be open to more than the room's roles allow.
            match self.0.room.get().map_or(Ok(None), |r| r.open_room(&root)) {
                Ok(Some((sink, files))) => {
                    has_room = true;
                    store.enter_room(sink, files);
                }
                Ok(None) => {}
                Err(e) => {
                    drop(st);
                    return refuse(e);
                }
            }
            st.ws = Some(Workspace {
                root: root.clone(),
                store,
                _watch: self.start_watch(&root),
            });
        }
        let sid = random_id();
        st.next_client += 1;
        st.generation += 1;
        let client = format!("c{}", st.next_client);
        let token = Token::random();
        let link = Link {
            generation: st.generation,
            out: Arc::clone(&parts.out),
            credits: Arc::clone(&parts.credits),
            closer: Arc::clone(&parts.closer),
        };
        let socket = self.listen(&sid);
        let rights = parts
            .peer
            .as_ref()
            .map_or_else(|| self.0.config.rights.clone(), |p| p.rights.clone());
        let peer_name = parts.peer.as_ref().map(|p| p.name.clone());
        let now = self.rights_now(peer_name.as_deref(), rights.clone(), has_room);
        let result = json!({
            "protocol": PROTOCOL,
            "major": major,
            "minor": MINOR,
            "build": self.0.config.build,
            "session": sid,
            "token": token.expose(),
            "client": client,
            "rights": now.iter().map(|r| r.name()).collect::<Vec<_>>(),
            "capabilities": self.capabilities(),
            "root": root.display().to_string(),
            "name": root.file_name().map(|n| n.to_string_lossy().into_owned()),
            "platform": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            "reattach_seconds": self.0.config.reattach.as_secs(),
            "socket": socket.is_some(),
            "workspace": self.0.config.workspace,
        });
        let (ring_entries, ring_bytes) = self.0.config.ring;
        st.sessions.insert(
            sid.clone(),
            Session {
                token,
                client: client.clone(),
                rights,
                peer: peer_name.clone(),
                sign_in: parts.sign_in.clone(),
                events: EventLog::with_limits(ring_entries, ring_bytes),
                link: Some(link.clone()),
                detached: None,
                wrong_tokens: 0,
                watch: None,
                socket,
                on_end: Vec::new(),
                on_narrow: Vec::new(),
                limit: None,
            },
        );
        st.by_client.insert(client, sid.clone());
        st.ever = true;
        self.audit_for(peer_name.as_deref(), "session.hello", Some(project), "ok");
        link.reply(id, Ok(result));
        drop(st);
        Ok((sid, link.generation))
    }

    fn resume(
        &self,
        id: Value,
        params: &Value,
        parts: &ConnectionLink,
    ) -> Result<(String, u64), String> {
        let temp = Link {
            generation: 0,
            out: Arc::clone(&parts.out),
            credits: Arc::clone(&parts.credits),
            closer: Arc::clone(&parts.closer),
        };
        let sid = params["session"].as_str().unwrap_or_default().to_owned();
        let token = params["token"].as_str().and_then(Token::parse);
        let last_seq = params["last_seq"].as_u64().unwrap_or(0);
        let peer_name = parts.peer.as_ref().map(|p| p.name.clone());
        let mut st = self.state();
        let Some(s) = st.sessions.get_mut(&sid) else {
            drop(st);
            let e = RpcError::new(ErrorCode::NotFound, "the session ended or is unknown")
                .hint("start a new backend; unsaved text stays in the window");
            self.audit("session.resume", None, "not_found");
            temp.reply(id, Err(e));
            return Err("resume of an unknown session".into());
        };
        // Another device cannot take a session over, even with its token, nor can another sign-in of
        // the same person (`SPEC-0323` v26 behaviour 102).
        if s.peer != peer_name || s.sign_in != parts.sign_in {
            drop(st);
            self.audit_for(peer_name.as_deref(), "session.resume", None, "denied");
            temp.reply(
                id,
                Err(RpcError::new(
                    ErrorCode::Denied,
                    "this session belongs to another device",
                )),
            );
            return Err("resume by another device".into());
        }
        if !token.as_ref().is_some_and(|t| s.token.matches(t)) {
            s.wrong_tokens += 1;
            let ended = s.wrong_tokens >= 3;
            if ended {
                self.end_session(&mut st, &sid, "three wrong resume tokens");
            }
            drop(st);
            let e = RpcError::new(ErrorCode::Denied, "wrong resume token").hint(if ended {
                "the session was ended after three wrong tokens"
            } else {
                "only the window that opened the session can resume it"
            });
            self.audit("session.resume", None, "denied");
            temp.reply(id, Err(e));
            return Err("wrong resume token".into());
        }
        st.generation += 1;
        let generation = st.generation;
        let Some(s) = st.sessions.get_mut(&sid) else {
            return Err("session gone".into());
        };
        if let Some(old) = s.link.take() {
            old.credits.close();
            old.drop_now();
        }
        let link = Link { generation, ..temp };
        s.link = Some(link.clone());
        s.detached = None;
        s.wrong_tokens = 0;
        self.audit_for(peer_name.as_deref(), "session.resume", None, "ok");
        let replay = s.events.since(last_seq);
        let resync = replay.is_err();
        link.reply(
            id,
            Ok(json!({
                "resumed": true, "client": s.client, "last_seq": s.events.last(), "resync": resync,
            })),
        );
        match replay {
            Ok(texts) => {
                for t in texts {
                    link.send(t, Priority::Interactive);
                }
            }
            Err(_) => st.notify(&sid, "session.resync", json!({}), Priority::Interactive),
        }
        drop(st);
        Ok((sid, generation))
    }

    #[cfg(unix)]
    fn listen(&self, sid: &str) -> Option<(PathBuf, Arc<AtomicBool>)> {
        use std::os::unix::fs::PermissionsExt;
        let dir = self.0.config.run_dir.as_ref()?;
        let dir = match crate::reattach::private_dir(dir) {
            Ok(d) => d,
            Err(e) => {
                log(&format!("no reattach socket: {e}"));
                return None;
            }
        };
        let path = crate::reattach::socket_path(&dir, sid);
        let _ = std::fs::remove_file(&path);
        // The socket appears under its name only when it is 0600 and listening: bound under a
        // name no client looks for, made private, then renamed into place, as the control socket
        // of `serve` does. Before, a client could meet the socket between bind and chmod.
        let fresh = dir.join(format!(".{sid}.new"));
        let _ = std::fs::remove_file(&fresh);
        let listener = match std::os::unix::net::UnixListener::bind(&fresh).and_then(|l| {
            std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o600))?;
            std::fs::rename(&fresh, &path)?;
            Ok(l)
        }) {
            Ok(l) => l,
            Err(e) => {
                let _ = std::fs::remove_file(&fresh);
                log(&format!("no reattach socket {}: {e}", path.display()));
                return None;
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, me) = (Arc::clone(&stop), self.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if flag.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else {
                    continue;
                };
                let own = crate::reattach::own_uid();
                let peer = crate::reattach::peer_uid(&stream).unwrap_or(u32::MAX);
                if let Err(e) = crate::reattach::check_peer(peer, own) {
                    log(&format!("reattach socket: {e}"));
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    continue;
                }
                let Ok(reader) = stream.try_clone() else {
                    continue;
                };
                let Ok(closing) = stream.try_clone() else {
                    continue;
                };
                let me = me.clone();
                std::thread::spawn(move || {
                    me.serve_inner(
                        Transport {
                            reader: Box::new(reader),
                            writer: Box::new(stream),
                            closer: Arc::new(move || {
                                let _ = closing.shutdown(std::net::Shutdown::Both);
                            }),
                        },
                        true,
                        None,
                        None,
                        None,
                    );
                });
            }
        });
        Some((path, stop))
    }

    #[cfg(not(unix))]
    fn listen(&self, _sid: &str) -> Option<(PathBuf, Arc<AtomicBool>)> {
        None
    }

    /// The reattach socket of session `id`, if it has one.
    pub fn socket_of(&self, id: &str) -> Option<PathBuf> {
        self.state()
            .sessions
            .get(id)
            .and_then(|s| s.socket.as_ref().map(|(p, _)| p.clone()))
    }

    /// Calls `listener` with every batch of changes the workspace watcher finds, on the watcher's
    /// thread, before the sessions hear of them (`SPEC-0042` v11 behaviour 20: the host's language
    /// servers learn of files changed on disk without a second watcher).
    pub fn on_disk_changes(&self, listener: DiskListener) {
        if let Ok(mut listeners) = self.0.disk_listeners.lock() {
            listeners.push(listener);
        }
    }

    fn start_watch(&self, root: &Path) -> Option<crate::watch::WatchHandle> {
        // The one file of `.ferris-idea/` a room shares (`SPEC-0323` behaviour 76); the rest of
        // that folder holds settings and local state and is never looked at.
        let shared = vec![PathBuf::from(crate::room::TEAM_MEMORY_FILE)];
        let (handle, rx) = crate::watch::watch(
            root,
            self.0.config.watch_interval,
            self.0.config.watch_rest,
            shared,
        )
        .ok()?;
        let weak = Arc::downgrade(&self.0);
        let root = root.to_path_buf();
        std::thread::spawn(move || {
            while let Ok(changes) = rx.recv() {
                let Some(shared) = weak.upgrade() else {
                    break;
                };
                if let Ok(listeners) = shared.disk_listeners.lock() {
                    for listener in listeners.iter() {
                        listener(&root, &changes);
                    }
                }
                Backend(shared).file_changes(&root, &changes);
            }
        });
        Some(handle)
    }

    fn file_changes(&self, root: &Path, changes: &[ferris_idea_core::FileChange]) {
        use ferris_idea_core::FileChange as C;
        let rel = |p: &Path| crate::paths::relative(root, &root.join(p));
        let mut events = Vec::new();
        let mut touched = Vec::new();
        for c in changes {
            let (kind, path, from) = match c {
                C::Created(p) => ("created", rel(p), None),
                C::Modified(p) => ("changed", rel(p), None),
                C::Deleted(p) => ("deleted", rel(p), None),
                C::Renamed { from, to } => ("renamed", rel(to), rel(from)),
            };
            let Some(path) = path else {
                continue;
            };
            touched.push(path.clone());
            if let Some(f) = &from {
                touched.push(f.clone());
            }
            let mut e = json!({ "kind": kind, "path": path });
            if let Some(f) = from {
                e["from"] = json!(f);
            }
            events.push(e);
        }
        let mut st = self.state();
        if let Some(ws) = st.ws.as_mut()
            && ws.store.in_room()
        {
            for e in &events {
                let path = e["path"].as_str().unwrap_or_default();
                if ws.store.id_of(path).is_some() && e["kind"] == "changed" {
                    continue;
                }
                let kind = match e["kind"].as_str() {
                    Some("created") => "created",
                    Some("deleted") => "deleted",
                    Some("renamed") => "renamed",
                    _ => "changed",
                };
                ws.store.note_external(kind, path, e["from"].as_str());
            }
        }
        st.look_at_disk(&touched);
        let watchers: Vec<(String, Vec<String>)> = st
            .sessions
            .iter()
            .filter_map(|(k, s)| s.watch.clone().map(|ex| (k.clone(), ex)))
            .collect();
        for (sid, exclude) in watchers {
            let mine: Vec<Value> = events
                .iter()
                .filter(|e| {
                    let p = e["path"].as_str().unwrap_or_default();
                    !exclude
                        .iter()
                        .any(|x| p == x || p.starts_with(&format!("{x}/")))
                })
                .cloned()
                .collect();
            if !mine.is_empty() {
                st.notify(
                    &sid,
                    "fs.changed",
                    json!({ "events": mine }),
                    Priority::Bulk,
                );
            }
        }
    }

    fn stream_bytes(&self, link: &Link, bytes: Vec<u8>) -> u32 {
        let id = self.0.next_stream.fetch_add(2, Ordering::SeqCst);
        link.credits.open(id);
        let link = link.clone();
        std::thread::spawn(move || {
            let mut sent = 0;
            while sent < bytes.len() {
                let want = (bytes.len() - sent).min(64 << 10);
                let n = link.credits.take(id, want, Duration::from_secs(45));
                if n == 0 {
                    if let Ok(b) = Frame::close(id, "stalled").encode() {
                        link.out.push(b, Priority::Bulk);
                    }
                    link.credits.remove(id);
                    return;
                }
                if let Ok(b) = Frame::data(id, bytes[sent..sent + n].to_vec()).encode() {
                    link.out.push(b, Priority::Bulk);
                }
                sent += n;
            }
            if let Ok(b) = Frame::close(id, "done").encode() {
                link.out.push(b, Priority::Bulk);
            }
            link.credits.remove(id);
        });
        id
    }

    fn request(
        &self,
        sid: &str,
        link: &Link,
        id: Value,
        method: &str,
        params: Value,
        inflight: &Arc<Mutex<HashMap<String, CancelToken>>>,
    ) {
        let held_back = self.0.held_back.lock();
        let held_back = held_back.unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(why) = held_back
            && !method.starts_with("session.")
            && !WHILE_HELD.contains(&method)
        {
            link.reply(id, Err(RpcError::new(ErrorCode::Unavailable, why)));
            return;
        }
        let registered = self.0.handlers.lock().ok().and_then(|h| {
            h.get(method)
                .map(|r| (r.right, Arc::clone(&r.handler), r.audit))
        });
        let need = right_for(method).or(registered.as_ref().map(|r| r.0));
        // Asked before the gate: a room made in between then still finds the lesser rights here.
        let has_room = self.has_room();
        if let Some(room) = self.0.room.get()
            && let Some(handle) = self.handle_of(sid)
        {
            let peer = self.session_peer(sid);
            if let Err(e) = room.gate(self, &handle, &peer, method) {
                self.audit_session(sid, method, params["path"].as_str(), "not_granted");
                link.reply(id, Err(e));
                return;
            }
        }
        let (client, peer, rights) = match self.state().sessions.get(sid) {
            Some(s) => (s.client.clone(), s.peer.clone(), s.rights.clone()),
            None => return,
        };
        let held = rights.len();
        let rights = self.rights_now(peer.as_deref(), rights, has_room);
        let hint = if rights.len() < held {
            "this project has no room, so a signed-in person may only look; ask the server's owner \
             to make a room and share it"
        } else if peer.as_deref().is_some_and(|p| p.starts_with(SIGNED_IN))
            && matches!(
                need,
                Some(Right::Run | Right::Debug | Right::Agents | Right::Ports)
            )
        {
            NEEDS_PASSKEY
        } else {
            "this session was opened without that right"
        };
        if let Some(right) = need
            && !rights.contains(&right)
        {
            self.audit_session(sid, method, params["path"].as_str(), "not_granted");
            link.reply(
                id,
                Err(RpcError::new(
                    ErrorCode::NotGranted,
                    format!("not granted: {method} needs the right `{}`", right.name()),
                )
                .hint(hint)),
            );
            return;
        }
        if let Err(e) = self.may_change_by(&rights, method, &params) {
            let path = ["path", "doc", "from"]
                .iter()
                .find_map(|k| params[*k].as_str());
            self.audit_session(sid, method, path, "not_granted");
            link.reply(id, Err(e));
            return;
        }
        if need == Some(Right::Edit) {
            self.0.inputs_seen.fetch_add(1, Ordering::Relaxed);
        }
        let path_of = |p: &Value| {
            p["path"]
                .as_str()
                .or(p["doc"].as_str())
                .or(p["from"].as_str())
                .map(str::to_owned)
        };
        if (audited(method) && right_for(method).is_some())
            || (method != "doc.edit" && peer.is_some() && right_for(method) == Some(Right::Edit))
        {
            let asked = self.asked(peer.as_deref(), method, need, path_of(&params).as_deref());
            if let Err(e) = asked {
                link.reply(id, Err(e));
                return;
            }
        }
        let result = match method {
            "session.ping" => Ok(json!({ "time_ms": now_ms() })),
            "session.ack" => {
                self.ack(sid, &params);
                Ok(json!({}))
            }
            "session.bye" => {
                let mut st = self.state();
                let unsaved = st
                    .ws
                    .as_ref()
                    .map(|w| w.store.unsaved(&client))
                    .unwrap_or_default();
                self.audit("session.bye", None, "ok");
                // Before the answer: whoever acts on it no longer finds the session in the room.
                if let Some(room) = self.0.room.get() {
                    room.left(sid);
                }
                link.reply(id, Ok(json!({ "unsaved": unsaved })));
                self.end_session(&mut st, sid, "bye");
                return;
            }
            "session.hello" | "session.resume" => Err(RpcError::new(
                ErrorCode::Invalid,
                "this connection already has a session",
            )),
            "doc.open" => self.doc_open(link, &client, &params),
            "doc.edit" => {
                let logs = self.device_logs(sid, method, &params);
                let asked = if logs {
                    self.asked(peer.as_deref(), method, need, path_of(&params).as_deref())
                } else {
                    Ok(())
                };
                if let Err(e) = asked {
                    // The next one asks again.
                    if let Ok(mut map) = self.0.edit_audit.lock() {
                        map.retain(|(owner, _), _| owner != sid);
                    }
                    link.reply(id, Err(e));
                    return;
                }
                // Answer and notifications go out under the lock, so every client sees one order.
                self.doc_edit(sid, link, id, &client, &params);
                if logs {
                    self.audit_session(sid, method, path_of(&params).as_deref(), "ok");
                }
                return;
            }
            "doc.save" => self.doc_save(&client, &params),
            "doc.snapshot" => self.with_store(|s| {
                s.snapshot(params["doc"].as_str().unwrap_or_default())
                    .map(|d| d.to_json())
            }),
            "doc.changes" => self.with_store(|s| {
                s.changes(
                    params["doc"].as_str().unwrap_or_default(),
                    params["since"].as_u64().unwrap_or(0),
                )
            }),
            "doc.close" => self.with_store(|s| {
                s.close(params["doc"].as_str().unwrap_or_default(), &client);
                Ok(json!({}))
            }),
            "fs.list" => self.with_root(|r| crate::fsops::list(r, &params)),
            "fs.stat" => self.with_root(|r| crate::fsops::stat(r, &params)),
            "fs.read" => {
                self.with_root(|r| crate::fsops::read(r, &params))
                    .map(|(mut v, bytes)| {
                        if let Some(b) = bytes {
                            v["stream"] = json!(self.stream_bytes(link, b));
                        }
                        v
                    })
            }
            "fs.write" | "fs.create" | "fs.rename" | "fs.delete" if self.in_room() => {
                self.room_fs(&client, method, &params)
            }
            "fs.write" => self.with_root(|r| crate::fsops::write(r, &params)),
            "fs.create" => self.with_root(|r| crate::fsops::create(r, &params)),
            "fs.rename" => self.fs_rename(&params),
            "fs.delete" => self.with_root(|r| crate::fsops::delete(r, &params)),
            "fs.watch" => {
                let exclude: Vec<String> = params["exclude"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str())
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let bad = exclude
                    .iter()
                    .find_map(|x| crate::paths::check_relative(x).err());
                match bad {
                    Some(e) => Err(e),
                    None => {
                        if let Some(s) = self.state().sessions.get_mut(sid) {
                            s.watch = Some(exclude);
                        }
                        Ok(
                            json!({ "watching": true, "coalesce_ms": self.0.config.watch_interval.as_millis() as u64 }),
                        )
                    }
                }
            }
            "event.subscribe" => Ok(json!({ "kinds": [] })),
            "device.whoami" => Ok(self.whoami(sid, &rights)),
            "notice.list" => Ok(self.notice_list(params["since"].as_u64().unwrap_or(0))),
            _ => match registered {
                Some((_, handler, audit)) => {
                    let handler = self.allowed(method, handler);
                    let audit = (audit || (peer.is_some() && audited_for_device(method)))
                        .then(|| method.to_owned());
                    self.spawn_handler(
                        sid,
                        link,
                        id,
                        (&client, peer, &rights),
                        params,
                        (handler, audit, need),
                        inflight,
                    );
                    return;
                }
                None if is_ui_method(method) => Err(RpcError::new(
                    ErrorCode::Denied,
                    format!("denied: {method}: a host never operates the window"),
                )
                .hint("the `ui` family is served only by the process that owns the window (SPEC-0319 behaviour 31)")),
                None => Err(RpcError::method_not_found(method)),
            },
        };
        if audited(method) || self.device_logs(sid, method, &params) {
            let outcome = match &result {
                Ok(_) => "ok",
                Err(e) => e.code.as_str(),
            };
            self.audit_session(sid, method, path_of(&params).as_deref(), outcome);
        }
        link.reply(id, result);
    }

    fn is_device_session(&self, sid: &str) -> bool {
        self.state()
            .sessions
            .get(sid)
            .is_some_and(|s| s.peer.is_some())
    }

    /// Whether this request of a device goes to the log; `doc.edit` once per 10 s and document
    /// (`SPEC-0324` behaviour 10).
    fn device_logs(&self, sid: &str, method: &str, params: &Value) -> bool {
        if !self.is_device_session(sid) || !audited_for_device(method) {
            return false;
        }
        if method != "doc.edit" {
            return true;
        }
        let Ok(mut map) = self.0.edit_audit.lock() else {
            return true;
        };
        let key = (
            sid.to_owned(),
            params["doc"].as_str().unwrap_or_default().to_owned(),
        );
        let due = map
            .get(&key)
            .is_none_or(|t| t.elapsed() >= EDIT_AUDIT_EVERY);
        if due {
            map.insert(key, Instant::now());
        }
        due
    }

    fn whoami(&self, sid: &str, rights: &[Right]) -> Value {
        let peer = self.session_peer(sid);
        let names: Vec<&str> = rights.iter().map(|r| r.name()).collect();
        let parts: Vec<&str> = peer.splitn(3, ':').collect();
        match parts.as_slice() {
            ["device", fp, name] => json!({"name": name, "fingerprint": fp, "rights": names}),
            _ => json!({"name": peer, "fingerprint": null, "rights": names}),
        }
    }

    fn notice_list(&self, since: u64) -> Value {
        let notices: Vec<Value> = self
            .0
            .notices
            .lock()
            .map(|n| {
                n.iter()
                    .filter(|v| v["seq"].as_u64().unwrap_or(0) > since)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        json!({ "notices": notices })
    }

    fn with_store<T>(
        &self,
        f: impl FnOnce(&mut DocStore) -> Result<T, RpcError>,
    ) -> Result<T, RpcError> {
        let mut st = self.state();
        match st.ws.as_mut() {
            Some(ws) => f(&mut ws.store),
            None => Err(RpcError::new(ErrorCode::Unavailable, "no workspace")),
        }
    }

    fn with_root<T>(&self, f: impl FnOnce(&Path) -> Result<T, RpcError>) -> Result<T, RpcError> {
        let root = self.state().ws.as_ref().map(|w| w.root.clone());
        match root {
            Some(r) => f(&r),
            None => Err(RpcError::new(ErrorCode::Unavailable, "no workspace")),
        }
    }

    fn doc_open(&self, link: &Link, client: &str, params: &Value) -> Result<Value, RpcError> {
        let path = params["path"]
            .as_str()
            .ok_or_else(|| RpcError::new(ErrorCode::Invalid, "`path` is missing"))?;
        let info = self.with_store(|s| s.open(path, client))?;
        let mut v = info.to_json();
        if info.text.len() > crate::fsops::INLINE_LIMIT {
            v["text"] = Value::Null;
            v["bytes"] = json!(info.text.len());
            v["stream"] = json!(self.stream_bytes(link, info.text.into_bytes()));
        }
        Ok(v)
    }

    fn doc_edit(&self, sid: &str, link: &Link, id: Value, client: &str, params: &Value) {
        let doc = params["doc"].as_str().unwrap_or_default().to_owned();
        let base = params["base"].as_u64().unwrap_or(0);
        let cseq = params["cseq"].as_u64().unwrap_or(0);
        let ops: Result<Vec<Op>, _> = serde_json::from_value(params["ops"].clone());
        let Ok(ops) = ops else {
            link.reply(
                id,
                Err(RpcError::new(
                    ErrorCode::Invalid,
                    "`ops` are not edit ranges",
                )),
            );
            return;
        };
        let mut st = self.state();
        let doc = st
            .ws
            .as_ref()
            .map_or_else(|| doc.clone(), |w| w.store.canonical(&doc));
        let outcome = match st.ws.as_mut() {
            Some(ws) => ws
                .store
                .edit(&doc, base, client, cseq, &ops)
                .map(|o| (o, ws.store.clients(&doc))),
            None => Err(RpcError::new(ErrorCode::Unavailable, "no workspace")),
        };
        match outcome {
            Ok((o, clients)) => {
                if !o.duplicate {
                    if o.changed {
                        for c in clients.iter().filter(|c| c.as_str() != client) {
                            st.notify_client(
                                c,
                                "doc.changed",
                                json!({"doc": doc, "revision": o.revision, "ops": o.ops, "author": client, "hash": o.hash}),
                            );
                        }
                    }
                    st.notify(
                        sid,
                        "doc.acked",
                        json!({"doc": doc, "cseq": cseq, "revision": o.revision, "hash": o.hash}),
                        Priority::Interactive,
                    );
                }
                link.reply(
                    id,
                    Ok(json!({"revision": o.revision, "hash": o.hash, "duplicate": o.duplicate})),
                );
            }
            Err(e) => link.reply(id, Err(e)),
        }
    }

    /// `fs.rename` without a room: the open documents move with their files, and their clients
    /// are told (`SPEC-0317` v26 detail 29).
    fn fs_rename(&self, params: &Value) -> Result<Value, RpcError> {
        let mut st = self.state();
        let ws = st
            .ws
            .as_mut()
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))?;
        let (answer, moved) = ws.store.rename(params)?;
        let told: Vec<_> = moved
            .into_iter()
            .map(|(old, new)| (ws.store.clients(&new), old, new))
            .collect();
        for (clients, old, new) in told {
            for c in clients {
                st.notify_client(&c, "doc.renamed", json!({"doc": old, "to": new}));
            }
        }
        Ok(answer)
    }

    fn doc_save(&self, client: &str, params: &Value) -> Result<Value, RpcError> {
        let doc = params["doc"].as_str().unwrap_or_default().to_owned();
        let revision = params["revision"].as_u64().unwrap_or(0);
        let overwrite = params["overwrite"].as_bool() == Some(true);
        let mut st = self.state();
        let ws = st
            .ws
            .as_mut()
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))?;
        // By the name it has now: it may have moved since the client asked.
        let doc = ws.store.canonical(&doc);
        let over = params["over"].as_str();
        let saved = ws.store.save_over(&doc, revision, overwrite, over)?;
        let gaps = ws.store.take_history_gaps();
        let others: Vec<String> = ws
            .store
            .clients(&doc)
            .into_iter()
            .filter(|c| c != client)
            .collect();
        for c in others {
            st.notify_client(&c, "doc.saved", json!({"doc": doc, "revision": saved}));
        }
        drop(st);
        self.report_history_gaps(&gaps);
        Ok(json!({ "doc": doc, "revision": saved, "saved": true, "history_gap": gaps.first() }))
    }

    /// A save that is missing in the local history is said, never passed over (`SPEC-0317`
    /// behaviour 18b).
    fn report_history_gaps(&self, gaps: &[String]) {
        for gap in gaps {
            self.post_notice("history", "Not in the local history", Some(gap));
        }
    }

    fn handle_of(&self, sid: &str) -> Option<SessionHandle> {
        let client = self.state().sessions.get(sid)?.client.clone();
        Some(SessionHandle {
            shared: Arc::downgrade(&self.0),
            sid: sid.to_owned(),
            client,
        })
    }

    /// Runs a registered handler for the caller the request was authorised for: `peer` is not
    /// looked up again, since a revocation in between would make a device the user themself.
    #[allow(clippy::too_many_arguments)]
    fn spawn_handler(
        &self,
        sid: &str,
        link: &Link,
        id: Value,
        (client, peer, rights): (&str, Option<String>, &[Right]),
        params: Value,
        (handler, audit, need): (Handler, Option<String>, Option<Right>),
        inflight: &Arc<Mutex<HashMap<String, CancelToken>>>,
    ) {
        let token = CancelToken::default();
        let key = id.to_string();
        if let Ok(mut m) = inflight.lock() {
            m.insert(key.clone(), token.clone());
        }
        if let Some(ms) = params["deadline_ms"].as_u64() {
            let t = token.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                t.stop(Stop::Deadline);
            });
        }
        let root = self
            .state()
            .ws
            .as_ref()
            .map(|w| w.root.clone())
            .unwrap_or_default();
        let call = Call {
            params,
            cancel: token.clone(),
            client: client.to_owned(),
            root,
            session: SessionHandle {
                shared: Arc::downgrade(&self.0),
                sid: sid.to_owned(),
                client: client.to_owned(),
            },
            rights: rights.to_vec(),
            device: peer.is_some(),
            peer: peer.clone().unwrap_or_else(|| self.0.config.peer.clone()),
            capability: std::sync::OnceLock::new(),
        };
        let (link, inflight, me) = (link.clone(), Arc::clone(inflight), self.clone());
        std::thread::spawn(move || {
            let target = [
                "path", "doc", "name", "term", "run", "forward", "tool", "adapter", "session",
                "person",
            ]
            .iter()
            .find_map(|k| match &call.params[*k] {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            });
            let asked = audit.as_ref().map_or(Ok(()), |method| {
                me.asked(peer.as_deref(), method, need, target.as_deref())
            });
            let result = asked.and_then(|()| handler(&call));
            if let Some(method) = audit {
                let outcome = match &result {
                    Ok(_) => "ok",
                    Err(e) => e.code.as_str(),
                };
                me.audit_line(
                    peer.as_deref(),
                    &method,
                    target.as_deref(),
                    outcome,
                    call.capability.get().map(String::as_str),
                );
            }
            let result = match token.stopped() {
                Some(Stop::Cancelled) => Err(RpcError::new(ErrorCode::Cancelled, "cancelled")),
                Some(Stop::Deadline) => Err(RpcError::new(
                    ErrorCode::DeadlineExceeded,
                    "the request's deadline passed",
                )),
                None => result,
            };
            if let Ok(mut m) = inflight.lock() {
                m.remove(&key);
            }
            link.reply(id, result);
        });
    }
}

/// The session a handler serves: notifications to it, streams on its connection, and cleanup when
/// it ends (`SPEC-0318`: terminals, runs and forwards live as long as their session).
#[derive(Clone)]
pub struct SessionHandle {
    shared: Weak<Shared>,
    sid: String,
    client: String,
}

impl SessionHandle {
    fn backend(&self) -> Option<Backend> {
        self.shared.upgrade().map(Backend)
    }

    /// The session id.
    pub fn id(&self) -> &str {
        &self.sid
    }

    /// The session's client id.
    pub fn client(&self) -> &str {
        &self.client
    }

    /// The backend serving the session, while it runs.
    pub fn backend_now(&self) -> Option<Backend> {
        self.backend()
    }

    /// Whether the session still exists (connected or waiting for reattachment).
    pub fn alive(&self) -> bool {
        self.backend()
            .is_some_and(|b| b.state().sessions.contains_key(&self.sid))
    }

    /// Whether the session has a connection now.
    pub fn connected(&self) -> bool {
        self.backend()
            .and_then(|b| b.connected(&self.sid))
            .unwrap_or(false)
    }

    /// Sends a numbered notification to the session (kept for replay after a break).
    pub fn notify(&self, method: &str, params: Value) {
        if let Some(b) = self.backend() {
            b.state()
                .notify(&self.sid, method, params, Priority::Interactive);
        }
    }

    /// [`SessionHandle::notify`] behind interactive traffic (diagnostics, progress).
    pub fn notify_bulk(&self, method: &str, params: Value) {
        if let Some(b) = self.backend() {
            b.state().notify(&self.sid, method, params, Priority::Bulk);
        }
    }

    /// Posts a notice to every session of the backend (`SPEC-0324` behaviour 13).
    pub fn post_notice(&self, kind: &str, title: &str, detail: Option<&str>) {
        if let Some(b) = self.backend() {
            b.post_notice(kind, title, detail);
        }
    }

    /// A new stream on the session's current connection; `None` while it is disconnected.
    pub fn open_stream(&self) -> Option<StreamOut> {
        let b = self.backend()?;
        let link = b.state().sessions.get(&self.sid)?.link.clone()?;
        let id = b.0.next_stream.fetch_add(2, Ordering::SeqCst);
        link.credits.open(id);
        Some(StreamOut { id, link })
    }

    /// Routes what the window writes to `stream` to `sink` (terminal input, a forwarded
    /// connection's bytes). Data on a stream without a sink is dropped.
    pub fn on_input(&self, stream: u32, sink: StreamSink) {
        if let Some(b) = self.backend()
            && let Ok(mut m) = b.0.inputs.lock()
        {
            m.insert(stream, (self.sid.clone(), sink));
        }
    }

    /// Stops routing input of `stream`.
    pub fn drop_input(&self, stream: u32) {
        if let Some(b) = self.backend()
            && let Ok(mut m) = b.0.inputs.lock()
        {
            m.remove(&stream);
        }
    }

    /// Runs `hook` each time [`Backend::narrow_session`] reduced the session's rights, before that
    /// returns: whatever a lost right must end does not wait for anybody to look. It must not block.
    pub fn on_narrow(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        if let Some(b) = self.backend()
            && let Some(s) = b.state().sessions.get_mut(&self.sid)
        {
            s.on_narrow.push(hook);
        }
    }

    /// Runs `hook` when the session ends (bye, reattach period over); at once when it has
    /// ended already.
    pub fn on_end(&self, hook: Box<dyn FnOnce() + Send>) {
        let Some(b) = self.backend() else {
            hook();
            return;
        };
        let mut st = b.state();
        match st.sessions.get_mut(&self.sid) {
            Some(s) => s.on_end.push(hook),
            None => {
                drop(st);
                hook();
            }
        }
    }

    /// Writes one line to the audit log.
    pub fn audit(&self, method: &str, target: Option<&str>, outcome: &str) {
        if let Some(b) = self.backend() {
            b.audit_session(self.id(), method, target, outcome);
        }
    }
}

/// A stream from the backend to the window on one connection (`ADR-0026` §9): data waits for the
/// window's credit, so a window that stops reading stops the producer instead of filling memory.
pub struct StreamOut {
    id: u32,
    link: Link,
}

impl StreamOut {
    /// The stream id.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Whether the connection carrying it is still open.
    pub fn is_open(&self) -> bool {
        !self.link.out.is_closed()
    }

    /// Sends `bytes`, waiting for credit; `false` when the connection is gone or the window gave
    /// no credit for 45 s (the stream is then dead; the producer keeps its output for `attach`).
    pub fn write(&self, bytes: &[u8]) -> bool {
        let mut sent = 0;
        while sent < bytes.len() {
            if self.link.out.is_closed() {
                return false;
            }
            let want = (bytes.len() - sent).min(64 << 10);
            let n = self
                .link
                .credits
                .take(self.id, want, Duration::from_secs(45));
            if n == 0 {
                return false;
            }
            match Frame::data(self.id, bytes[sent..sent + n].to_vec()).encode() {
                Ok(b) => {
                    if !self.link.out.push(b, Priority::Bulk) {
                        return false;
                    }
                }
                Err(_) => return false,
            }
            sent += n;
        }
        true
    }

    /// Ends the stream with `reason` (`done` for a normal end); only the first end counts. A
    /// [`StreamOut::write`] that waits for credit on another thread stops at once.
    pub fn close(&self, reason: &str) {
        if self.link.credits.remove(self.id)
            && let Ok(b) = Frame::close(self.id, reason).encode()
        {
            self.link.out.push(b, Priority::Bulk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(30);

    struct Peers(std::sync::mpsc::Sender<String>);

    impl crate::audit_sink::AuditSink for Peers {
        fn record(&self, line: &crate::audit_sink::AuditLine<'_>) -> bool {
            self.0.send(line.peer.to_owned()).is_ok()
        }
    }

    /// SPEC-0376 AK-12: a device whose session is revoked after its request was authorised stays
    /// that device for the handler and the log, never the user at the computer.
    #[test]
    fn a_revoked_devices_request_never_passes_for_the_user() {
        let dir = std::env::temp_dir().join(format!("revoked-call-{}", std::process::id()));
        let (logged, log) = std::sync::mpsc::channel();
        let b = Backend::new(BackendConfig {
            state_dir: Some(dir.clone()),
            audit: Some(Arc::new(Peers(logged))),
            ..BackendConfig::default()
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let handler: Handler = Arc::new(move |c: &Call| {
            let _ = tx.send((c.device, c.peer.clone()));
            Ok(json!({}))
        });
        let link = Link {
            generation: 0,
            out: Arc::new(Outbox::default()),
            credits: Arc::new(Credits::default()),
            closer: Arc::new(|| {}),
        };
        let inflight = Arc::default();
        let who = |peer: Option<&str>| {
            // No session of this id is left, as after `end_sessions_of`.
            b.spawn_handler(
                "ended",
                &link,
                json!(1),
                ("c", peer.map(str::to_owned), &[Right::Run]),
                json!({}),
                (
                    Arc::clone(&handler),
                    Some("run.stop".to_owned()),
                    Some(Right::Run),
                ),
                &inflight,
            );
            let (device, peer) = rx.recv_timeout(LIMIT).unwrap();
            for line in ["asked", "the outcome"] {
                let logged = log.recv_timeout(LIMIT).unwrap();
                assert_eq!(logged, peer, "the log says the same: {line}");
            }
            (device, peer)
        };
        assert_eq!(
            who(Some("device:aa11:phone")),
            (true, "device:aa11:phone".to_owned())
        );
        assert_eq!(who(None), (false, "local".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
