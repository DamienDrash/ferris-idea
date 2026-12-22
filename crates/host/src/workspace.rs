//! The server's forwarder into the project's workspace (`SPEC-0386` v3.1 behaviours 46, 58–63; M18.7
//! step 9). The `selfhost` server binds none of `SPEC-0318`'s own families: for each method of the
//! table it binds a forwarder that checks the call in the server and only then passes it to the
//! inner backend in the workspace, over one inner session per person's session. While no
//! workspace runs, a method answers `unavailable` with [`STOPPED`], starts one, or (search) runs
//! on the server's saved and unsaved text. Nothing here starts a program or reads a project file
//! with a program, and there is no fallback that would.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_session::backend::SessionHandle;
use ferris_idea_session::{
    Backend, Call, Connection, ErrorCode, Handler, Inbound, Right, RpcError,
};
use serde_json::Value;

use Param::{Object as O, Path as P, Value as V};
use Right::{Agents, Debug, Ports, Push, Run, VcsWrite, View};
use Route::{Search, Starts, Stopped, Trust};

/// Where a method of the table goes while no workspace runs (behaviour 61).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The server's own search (saved and unsaved text) while none runs.
    Search,
    /// `unavailable` with [`STOPPED`] while none runs; it starts none.
    Stopped,
    /// Starts the workspace (behaviour 51), then goes in.
    Starts,
    /// Refused with `invalid`: the workspace is the boundary, not a trust list.
    Trust,
}

/// What a parameter of a forwarded method carries (behaviours 61, 62, v3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Param {
    /// A value with no project path in it.
    Value,
    /// A project-relative path, or a list of them.
    Path,
    /// An object, or a list of objects, with only these keys.
    Object(Params),
}

/// The parameters a method takes, by name. Any other key is refused.
pub type Params = &'static [(&'static str, Param)];

/// A document of `SPEC-0318` behaviour 3. A `file:` URI is not taken: the server's project folder
/// is not the workspace's.
const DOC: Params = &[("doc", P), ("path", P), ("revision", V)];
/// A position in a document.
const AT: Params = &[
    ("doc", P),
    ("path", P),
    ("revision", V),
    ("line", V),
    ("character", V),
];
/// The line a run marker stands for.
const CONTEXT: Params = &[("doc", P), ("path", P), ("line", V)];
/// The process a debugger attaches to.
const TARGET: Params = &[
    ("kind", V),
    ("pid", V),
    ("host", V),
    ("port", V),
    ("container", V),
    ("pod", V),
    ("namespace", V),
    ("context", V),
];

/// The table of behaviour 61 for `SPEC-0318`'s methods: method, right, audited, route, and the
/// parameters it takes (v3.1). A method that is not here is refused, so a new one is refused until
/// it is added (a test compares).
pub const TABLE: &[(&str, Right, bool, Route, Params)] = &[
    ("dap.adapters", Debug, false, Stopped, &[]),
    (
        "dap.plan",
        Debug,
        false,
        Stopped,
        &[("name", V), ("context", O(CONTEXT))],
    ),
    ("dap.processes", Debug, false, Stopped, &[]),
    (
        "dap.start",
        Debug,
        true,
        Starts,
        &[
            ("adapter", V),
            ("mode", V),
            ("prepare", V),
            ("main_class", V),
            ("attach", O(TARGET)),
        ],
    ),
    ("dap.connect", Debug, false, Stopped, &[("session", V)]),
    (
        "dap.attach",
        Debug,
        false,
        Starts,
        &[("session", V), ("from", V)],
    ),
    (
        "dap.host",
        Debug,
        true,
        Stopped,
        &[("session", V), ("action", V), ("value", V)],
    ),
    ("dap.stop", Debug, true, Stopped, &[("session", V)]),
    (
        "dap.share",
        Debug,
        true,
        Stopped,
        &[("session", V), ("mode", V)],
    ),
    ("dap.list", View, false, Stopped, &[]),
    (
        "dap.watch",
        View,
        false,
        Stopped,
        &[("session", V), ("from", V)],
    ),
    (
        "dap.request",
        Debug,
        true,
        Stopped,
        &[("session", V), ("command", V), ("arguments", V)],
    ),
    ("git.status", View, false, Stopped, &[]),
    ("git.base", View, false, Stopped, &[("path", P)]),
    ("git.diff", View, false, Stopped, &[("path", P)]),
    (
        "git.log",
        View,
        false,
        Stopped,
        &[("limit", V), ("branch", V)],
    ),
    (
        "git.commits_touching",
        View,
        false,
        Stopped,
        &[("ids", V), ("paths", P)],
    ),
    ("git.show", View, false, Stopped, &[("id", V)]),
    ("git.branches", View, false, Stopped, &[]),
    (
        "git.commit",
        VcsWrite,
        true,
        Stopped,
        &[("message", V), ("paths", P), ("amend", V), ("dry_run", V)],
    ),
    (
        "git.create_branch",
        VcsWrite,
        true,
        Stopped,
        &[("name", V), ("start", V)],
    ),
    (
        "git.checkout",
        VcsWrite,
        true,
        Stopped,
        &[("name", V), ("create", V)],
    ),
    ("git.merge", VcsWrite, true, Stopped, &[("source", V)]),
    (
        "git.rebase_onto",
        VcsWrite,
        true,
        Stopped,
        &[("onto", V), ("branch", V)],
    ),
    (
        "git.rename_branch",
        VcsWrite,
        true,
        Stopped,
        &[("old", V), ("new", V)],
    ),
    ("git.delete_branch", VcsWrite, true, Stopped, &[("name", V)]),
    ("git.fetch", VcsWrite, true, Stopped, &[("remote", V)]),
    (
        "git.pull",
        VcsWrite,
        true,
        Stopped,
        &[("dry_run", V), ("rebase", V)],
    ),
    ("git.reset_upstream", VcsWrite, true, Stopped, &[]),
    (
        "git.outgoing",
        View,
        false,
        Stopped,
        &[("branch", V), ("up_to", V)],
    ),
    (
        "git.push",
        Push,
        true,
        Stopped,
        &[
            ("target", V),
            ("set_upstream", V),
            ("tags", V),
            ("force_with_lease", V),
            ("branch", V),
            ("up_to", V),
        ],
    ),
    (
        "git.rollback",
        VcsWrite,
        true,
        Stopped,
        &[("paths", P), ("delete_added", V), ("dry_run", V)],
    ),
    ("git.stashes", View, false, Stopped, &[]),
    ("git.stash_files", View, false, Stopped, &[("index", V)]),
    (
        "git.stash_push",
        VcsWrite,
        true,
        Stopped,
        &[("message", V), ("include_untracked", V), ("keep_index", V)],
    ),
    (
        "git.stash_apply",
        VcsWrite,
        true,
        Stopped,
        &[("index", V), ("pop", V)],
    ),
    ("git.stash_drop", VcsWrite, true, Stopped, &[("index", V)]),
    (
        "git.commit_action",
        VcsWrite,
        true,
        Stopped,
        &[
            ("id", V),
            ("name", V),
            ("action", V),
            ("mode", V),
            ("message", V),
        ],
    ),
    ("git.patch", View, false, Stopped, &[("id", V)]),
    (
        "git.commit_diff",
        View,
        false,
        Stopped,
        &[("id", V), ("path", P)],
    ),
    (
        "git.fixup_message",
        View,
        false,
        Stopped,
        &[("id", V), ("squash", V)],
    ),
    ("git.files_at", View, false, Stopped, &[("id", V)]),
    (
        "git.text_at",
        View,
        false,
        Stopped,
        &[("id", V), ("path", P)],
    ),
    ("git.worktree_changes", View, false, Stopped, &[("id", V)]),
    ("git.worktree_text", View, false, Stopped, &[("path", P)]),
    ("git.rebase_todo", View, false, Stopped, &[("onto", V)]),
    (
        "git.rebase",
        VcsWrite,
        true,
        Stopped,
        &[("onto", V), ("entries", V)],
    ),
    ("lsp.status", View, false, Stopped, &[]),
    ("lsp.diagnostics", View, false, Stopped, DOC),
    ("lsp.inspect", View, false, Stopped, DOC),
    (
        "lsp.complete",
        View,
        false,
        Stopped,
        &[
            ("doc", P),
            ("path", P),
            ("revision", V),
            ("line", V),
            ("character", V),
            ("limit", V),
        ],
    ),
    ("lsp.highlights", View, false, Stopped, AT),
    ("lsp.hover", View, false, Stopped, AT),
    ("lsp.signature", View, false, Stopped, AT),
    (
        "lsp.locations",
        View,
        false,
        Stopped,
        &[
            ("doc", P),
            ("path", P),
            ("revision", V),
            ("line", V),
            ("character", V),
            ("kind", V),
        ],
    ),
    ("lsp.symbols", View, false, Stopped, DOC),
    ("lsp.semantic", View, false, Stopped, DOC),
    (
        "lsp.code_actions",
        View,
        false,
        Stopped,
        &[("doc", P), ("path", P), ("revision", V), ("range", V)],
    ),
    (
        "lsp.apply_action",
        View,
        true,
        Stopped,
        &[
            ("doc", P),
            ("path", P),
            ("revision", V),
            ("range", V),
            ("title", V),
            ("apply", V),
        ],
    ),
    (
        "lsp.rename",
        View,
        true,
        Stopped,
        &[
            ("doc", P),
            ("path", P),
            ("revision", V),
            ("line", V),
            ("character", V),
            ("new_name", V),
            ("apply", V),
        ],
    ),
    ("mcp.tools", Agents, false, Stopped, &[]),
    (
        "capabilities.list",
        Agents,
        false,
        Stopped,
        &[("id", V), ("domain", V), ("schemas", V)],
    ),
    (
        "mcp.call",
        Agents,
        true,
        Starts,
        &[("tool", V), ("arguments", V)],
    ),
    (
        "capabilities.call",
        Agents,
        true,
        Starts,
        &[("id", V), ("arguments", V)],
    ),
    // For paired devices only (`SPEC-0324` behaviours 9c, 9d): the host inside refuses a person's
    // session, and none of them starts a workspace.
    (
        "agent.changes",
        Agents,
        true,
        Stopped,
        &[("id", V), ("turn", V)],
    ),
    (
        "agent.answer",
        Agents,
        true,
        Stopped,
        &[
            ("id", V),
            ("seen", V),
            ("request", V),
            ("approve", V),
            ("once", V),
        ],
    ),
    ("agent.order", Agents, false, Stopped, &[("once", V)]),
    ("port.list", View, false, Stopped, &[]),
    (
        "port.forward",
        Ports,
        true,
        Stopped,
        &[("port", V), ("target_host", V), ("confirm", V)],
    ),
    ("port.connect", Ports, false, Stopped, &[("forward", V)]),
    ("port.close", Ports, true, Stopped, &[("forward", V)]),
    ("run.configs", View, false, Stopped, &[]),
    ("run.trust", Run, true, Trust, &[]),
    (
        "run.start",
        Run,
        true,
        Starts,
        &[("name", V), ("context", O(CONTEXT))],
    ),
    ("run.stop", Run, true, Stopped, &[("run", V)]),
    (
        "run.attach",
        View,
        false,
        Stopped,
        &[("run", V), ("stdout_from", V), ("stderr_from", V)],
    ),
    ("run.list", View, false, Stopped, &[]),
    (
        "search.text",
        View,
        false,
        Search,
        &[
            ("query", V),
            ("regex", V),
            ("case_sensitive", V),
            ("whole_words", V),
            ("max", V),
            ("mask", V),
            ("include_non_project", V),
            ("context", V),
            ("files", P),
            ("folder", P),
        ],
    ),
    (
        "search.excerpt",
        View,
        false,
        Search,
        &[("path", P), ("line", V), ("context", V)],
    ),
    (
        "search.files",
        View,
        false,
        Search,
        &[
            ("query", V),
            ("limit", V),
            ("recent", P),
            ("include_non_project", V),
        ],
    ),
    (
        "search.everywhere",
        View,
        false,
        Search,
        &[
            ("query", V),
            ("limit", V),
            ("categories", V),
            ("recent", P),
            ("include_non_project", V),
        ],
    ),
    (
        "term.open",
        Run,
        true,
        Starts,
        &[("cwd", P), ("cols", V), ("rows", V), ("env", V)],
    ),
    (
        "term.attach",
        View,
        false,
        Stopped,
        &[("term", V), ("from", V)],
    ),
    (
        "term.share",
        Run,
        true,
        Stopped,
        &[("term", V), ("mode", V)],
    ),
    (
        "term.resize",
        Run,
        false,
        Stopped,
        &[("term", V), ("cols", V), ("rows", V)],
    ),
    ("term.close", Run, true, Stopped, &[("term", V)]),
    ("term.list", View, false, Stopped, &[]),
];

/// The reason of `unavailable` while no workspace runs.
pub const STOPPED: &str = "workspace-stopped";
/// The largest parameters a forwarded request may carry (behaviour 62).
pub const MAX_PARAMS: usize = 1 << 20;
/// How many requests of one session may wait in the workspace at once (behaviour 62).
pub const MAX_WAITING: usize = 64;
/// What a session may get from inside unasked in a minute before its inner session ends as a
/// crash (behaviour 64).
pub const MAX_DROPPED: usize = 100;
/// Bytes one stream from inside may hold in the server before it is read, and all streams of one
/// inner session together. The session protocol's client gives credit back as data arrives, so
/// these bound what a flood can fill: past either, the stream ends as too large and gets no more
/// credit, and the flood waits inside (behaviour 64).
pub const STREAM_BUFFER: usize = 4 << 20;
const STREAMS_BUFFER: usize = 32 << 20;
/// The parameters that name a run, terminal or debug session (behaviour 62).
const IDS: [&str; 3] = ["run", "term", "session"];
/// The methods whose answers give a session the ids it may name: what it opened, and what is
/// shared with it (the inner session lists only those).
const GIVES_IDS: [&str; 7] = [
    "run.start",
    "run.list",
    "term.open",
    "term.list",
    "dap.start",
    "dap.connect",
    "dap.list",
];
/// The methods whose answers name what the session opened itself: the room's events about it
/// name it as theirs.
const OPENS: [&str; 3] = ["run.start", "term.open", "dap.start"];
/// The events from inside that go to the session they belong to (behaviour 64).
const EVENTS: [&str; 6] = ["lsp.", "git.changed", "run.event", "term.", "dap.", "port."];
/// The room's events from inside: to the room's members, never to guests (behaviour 64).
const ROOM_EVENTS: [&str; 3] = ["room.run", "room.term", "room.debug"];
/// The keys of an answer that name a stream from inside (`SPEC-0318`).
const STREAMS: [&str; 3] = ["stream", "stdout", "stderr"];
/// The keys of an answer, at its top level or in the objects of its lists, that carry a path of
/// the workspace: an absolute one beneath the workspace's project folder becomes the server's
/// project path, a relative one stays, anything else refuses the answer. The interpreter of
/// `dap.plan` is a program of the workspace's image, not a file of the project, and stays text.
const ANSWER_PATHS: &[(&str, &[&str])] = &[
    ("dap.adapters", &["root"]),
    ("dap.plan", &["root", "cwd", "program"]),
    ("run.configs", &["cwd"]),
    ("term.list", &["cwd"]),
    ("term.open", &["cwd"]),
];
/// Input chunks queued per forwarded stream; when the workspace does not take them, the stream
/// ends instead of holding the window's connection (`ADR-0026` §9).
const INPUT_QUEUE: usize = 256;
/// How often a stream, an inner session and a person's rights are looked at: a lost right ends
/// the inner session well within behaviour 60's second.
const TICK: Duration = Duration::from_millis(200);
/// How long a forwarded request may take before it answers `deadline_exceeded`.
const LIMIT: Duration = Duration::from_secs(600);

/// The route of `method`; `None` for every method the table does not name.
pub fn route(method: &str) -> Option<Route> {
    TABLE.iter().find(|row| row.0 == method).map(|row| row.3)
}

/// The parameters `method` takes; `None` for every method the table does not name.
pub fn params(method: &str) -> Option<Params> {
    TABLE.iter().find(|row| row.0 == method).map(|row| row.4)
}

/// A person's session as the inner backend gets it in its hello (behaviour 60).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InnerSession {
    /// The outer session's id; the server turns it into the opaque seat.
    pub session: String,
    /// The session's rights now, repeated inside as a second check that nothing relies on.
    pub rights: Vec<Right>,
    /// Whether the person has a seat in the project room.
    pub seat: bool,
}

/// The project's workspace as the forwarder needs it; the server implements it with the engine.
pub trait Workspace: Send + Sync {
    /// Whether the workspace runs now.
    fn running(&self) -> bool;
    /// Starts it for `call` (behaviour 51); its refusal is the call's answer.
    fn start(&self, call: &Call) -> Result<(), RpcError>;
    /// Opens the inner session of `session` after its hello: the connection and what comes from
    /// inside without being asked.
    fn attach(
        &self,
        session: &InnerSession,
    ) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError>;
    /// The project folder as the inner backend sees it: an absolute path of the container.
    fn root(&self) -> String;
}

/// Binds the forwarder of every method of [`TABLE`] into the server's `backend`.
pub fn bind_forwarder(backend: &Backend, workspace: Arc<dyn Workspace>) {
    let local: HashMap<String, Handler> = captured(|| crate::search::bind(backend))
        .into_iter()
        .map(|c| (c.method, c.handler))
        .collect();
    let forwarder = Arc::new(Forwarder {
        workspace,
        inner: Arc::default(),
        openings: Arc::default(),
        waiting: Mutex::default(),
    });
    for &(method, right, audit, route, known) in TABLE {
        let family = method.split_once('.').map_or(method, |(f, _)| f);
        let f = Arc::clone(&forwarder);
        let local = local.get(method).cloned();
        let h: Handler = Arc::new(move |call| f.call(call, method, route, known, local.as_ref()));
        if audit {
            backend.register_audited(family, method, right, h);
        } else {
            backend.register(family, method, right, h);
        }
    }
}

/// The inner session of each outer one, by the outer session's id.
type Sessions = Arc<Mutex<HashMap<String, Arc<Inner>>>>;

/// A lock per outer session that is held while its inner session opens: one opening per session,
/// and no other session waits for it (behaviour 60, v3.2).
type Openings = Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>;

/// One person's session inside the workspace.
struct Inner {
    conn: Connection,
    hello: InnerSession,
    /// The ids this session may name, and among them those it opened itself.
    ids: Ids,
    own: Ids,
    /// When something from inside was dropped, over the last minute.
    dropped: Mutex<VecDeque<Instant>>,
}

impl Inner {
    /// Counts one thing dropped; more than [`MAX_DROPPED`] in a minute end the inner session.
    fn drop_one(&self) {
        let now = Instant::now();
        let mut dropped = lock(&self.dropped);
        dropped.push_back(now);
        while dropped
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
        {
            dropped.pop_front();
        }
        if dropped.len() > MAX_DROPPED {
            self.conn.close();
        }
    }
}

struct Forwarder {
    workspace: Arc<dyn Workspace>,
    /// The inner session of each outer one, opened at its first forwarded request; it goes when
    /// the outer session ends or loses what its hello said.
    inner: Sessions,
    openings: Openings,
    /// Requests of each session waiting in the workspace.
    waiting: Mutex<HashMap<String, usize>>,
}

impl Forwarder {
    /// Behaviour 62's checks in its order (the backend checked the session and the right), then
    /// the workspace's state, then the request goes in; the answer's paths and streams are the
    /// server's when it comes back.
    fn call(
        &self,
        call: &Call,
        method: &str,
        route: Route,
        known: Params,
        local: Option<&Handler>,
    ) -> Result<Value, RpcError> {
        let b = crate::backend_of(call)?;
        let sid = call.session.id();
        if b.room_seat(sid).is_some_and(|s| s.guest) {
            return Err(RpcError::new(
                ErrorCode::NotGranted,
                "a guest of the room gets files, documents and the room only",
            ));
        }
        check_params(method, &call.params, known)?;
        if route == Trust {
            return Err(crate::invalid(
                "the workspace is the boundary, not a trust list",
            ));
        }
        let _slot = self.slot(sid)?;
        if !self.workspace.running() {
            match (route, local) {
                (Search, Some(h)) => return h(call),
                (Starts, _) => self.workspace.start(call)?,
                _ => return Err(RpcError::new(ErrorCode::Unavailable, STOPPED)),
            }
        }
        let inner = self.inner(&b, &call.session, sid)?;
        named_ids(method, &call.params, &inner.ids)?;
        let mut answer = inner.conn.call(method, call.params.clone(), LIMIT)?;
        if let Err(e) = answer_paths(method, &mut answer, &self.workspace.root(), call) {
            for (_, n) in streams_of(&answer) {
                inner.conn.close_stream(n, "refused");
            }
            inner.drop_one();
            return Err(e);
        }
        if GIVES_IDS.contains(&method) {
            learn(&answer, &inner.ids);
        }
        if OPENS.contains(&method) {
            learn(&answer, &inner.own);
        }
        join_streams(call, method, &inner, &mut answer)?;
        Ok(answer)
    }

    /// One more waiting request of `sid`, refused beyond [`MAX_WAITING`].
    fn slot(&self, sid: &str) -> Result<Slot<'_>, RpcError> {
        let mut waiting = lock(&self.waiting);
        let n = waiting.entry(sid.to_owned()).or_default();
        if *n >= MAX_WAITING {
            return Err(RpcError::new(
                ErrorCode::Unavailable,
                format!("{MAX_WAITING} requests of this session are already waiting"),
            ));
        }
        *n += 1;
        Ok(Slot {
            waiting: &self.waiting,
            sid: sid.to_owned(),
        })
    }

    /// The inner session of `sid`, opened (again) when it has none that is alive and still has
    /// what its hello said; what the person gained since stays out of it until the next one.
    /// Only `sid`'s requests wait while its hello goes in. What comes from inside unasked is
    /// routed from there, and the inner session ends with the outer one.
    fn inner(
        &self,
        b: &Backend,
        session: &SessionHandle,
        sid: &str,
    ) -> Result<Arc<Inner>, RpcError> {
        let opening = Arc::clone(lock(&self.openings).entry(sid.to_owned()).or_default());
        let _one = lock(&opening);
        if let Some(i) = lock(&self.inner).get(sid) {
            // A right or seat gained since the hello never widens a running inner session.
            if i.conn.alive() && !lost(b, session, &i.hello) {
                return Ok(Arc::clone(i));
            }
            i.conn.close();
        }
        let hello = InnerSession {
            session: sid.to_owned(),
            rights: b.session_rights(sid),
            seat: b.room_seat(sid).is_some(),
        };
        let (conn, events) = self.workspace.attach(&hello)?;
        conn.limit_streams(STREAM_BUFFER, STREAMS_BUFFER);
        let me = Arc::new(Inner {
            conn,
            hello,
            ids: Ids::default(),
            own: Ids::default(),
            dropped: Mutex::default(),
        });
        let (to, i, all) = (session.clone(), Arc::clone(&me), Arc::clone(&self.inner));
        std::thread::spawn(move || route_inbox(&events, &to, &i, &all));
        lock(&self.inner).insert(sid.to_owned(), Arc::clone(&me));
        let (map, c, owner) = (Arc::clone(&self.inner), me.conn.clone(), sid.to_owned());
        let openings = Arc::clone(&self.openings);
        session.on_end(Box::new(move || {
            c.close();
            let mut map = lock(&map);
            if map.get(&owner).is_some_and(|e| !e.conn.alive()) {
                map.remove(&owner);
                lock(&openings).remove(&owner);
            }
        }));
        Ok(me)
    }
}

/// Whether `session` ended, or lost a right, its seat or more of the room than its inner
/// session's hello said (behaviour 60): then the inner session ends at once.
fn lost(b: &Backend, session: &SessionHandle, hello: &InnerSession) -> bool {
    let sid = session.id();
    let rights = b.session_rights(sid);
    let seat = b.room_seat(sid);
    !session.alive()
        || hello.rights.iter().any(|r| !rights.contains(r))
        || (hello.seat && seat.is_none())
        || seat.is_some_and(|s| s.guest)
}

/// The ids of runs, terminals and debug sessions one session may name, as `key\0id`.
type Ids = Arc<Mutex<HashSet<String>>>;

fn id_key(key: &str, id: &str) -> String {
    format!("{key}\0{id}")
}

/// Behaviour 62's last check: an id the request names is one this session opened or was shown.
fn named_ids(method: &str, params: &Value, ids: &Ids) -> Result<(), RpcError> {
    let known = lock(ids);
    for key in IDS {
        if let Some(id) = params.get(key).and_then(Value::as_str)
            && !known.contains(&id_key(key, id))
        {
            return Err(RpcError::new(
                ErrorCode::NotFound,
                format!("`{method}`: this session has no {key} {id:?}"),
            ));
        }
    }
    Ok(())
}

/// Takes the ids an answer of [`GIVES_IDS`] names, at its top level or in its lists.
fn learn(answer: &Value, ids: &Ids) {
    let Value::Object(map) = answer else {
        return;
    };
    let mut known = lock(ids);
    let mut take = |v: &Value| {
        for key in IDS {
            if let Some(id) = v.get(key).and_then(Value::as_str) {
                known.insert(id_key(key, id));
            }
        }
    };
    take(answer);
    map.values()
        .filter_map(Value::as_array)
        .flatten()
        .for_each(&mut take);
}

/// The paths of [`ANSWER_PATHS`] in `answer`, made the server's; an answer naming another path
/// of the container is refused.
fn answer_paths(
    method: &str,
    answer: &mut Value,
    inside: &str,
    call: &Call,
) -> Result<(), RpcError> {
    let Some(&(_, keys)) = ANSWER_PATHS.iter().find(|r| r.0 == method) else {
        return Ok(());
    };
    let fix = |v: &mut Value| {
        keys.iter().try_for_each(|key| match v.get_mut(*key) {
            Some(p) => project_path(p, inside, &call.root).map_err(|_| {
                RpcError::new(
                    ErrorCode::Internal,
                    format!("the workspace answered `{method}` with a `{key}` outside the project"),
                )
            }),
            None => Ok(()),
        })
    };
    fix(answer)?;
    if let Value::Object(map) = answer {
        for item in map.values_mut().filter_map(Value::as_array_mut).flatten() {
            fix(item)?;
        }
    }
    Ok(())
}

/// One path of the container as the server's: beneath the workspace's project folder `inside`
/// it becomes the same place beneath `outside`; a relative one stays when it stays inside.
fn project_path(v: &mut Value, inside: &str, outside: &std::path::Path) -> Result<(), RpcError> {
    let s = match v {
        Value::Null => return Ok(()),
        Value::String(s) => s,
        _ => return Err(crate::invalid("a path is a string")),
    };
    if !s.starts_with('/') {
        ferris_idea_session::paths::check_relative(s)?;
        return Ok(());
    }
    let inside = inside.trim_end_matches('/');
    let rest = match s.strip_prefix(inside) {
        Some(r) if !inside.is_empty() && (r.is_empty() || r.starts_with('/')) => {
            r.trim_start_matches('/')
        }
        _ => return Err(crate::invalid("outside the workspace's project folder")),
    };
    let mapped = match rest {
        "" => outside.to_path_buf(),
        r => outside.join(ferris_idea_session::paths::check_relative(r)?),
    };
    *s = mapped.display().to_string();
    Ok(())
}

/// The streams an answer names: its key and the inner stream's number.
fn streams_of(answer: &Value) -> Vec<(&'static str, u32)> {
    STREAMS
        .iter()
        .filter_map(|k| {
            let n = answer.get(*k)?.as_u64()?;
            Some((*k, u32::try_from(n).ok()?))
        })
        .collect()
}

/// Each stream the answer names becomes one of the person's session, pumped from inside with
/// credit; what the window writes goes in while the session holds the family's right.
fn join_streams(
    call: &Call,
    method: &str,
    inner: &Arc<Inner>,
    answer: &mut Value,
) -> Result<(), RpcError> {
    let input = match method.split_once('.').map_or(method, |(f, _)| f) {
        "term" => Some(Run),
        "dap" => Some(Debug),
        "port" => Some(Ports),
        _ => None,
    };
    let streams = streams_of(answer);
    for (i, &(key, n)) in streams.iter().enumerate() {
        let Some(out) = call.session.open_stream() else {
            for &(_, n) in &streams[i..] {
                inner.conn.close_stream(n, "no connection");
            }
            return Err(RpcError::new(
                ErrorCode::Unavailable,
                "the session has no connection now",
            ));
        };
        answer[key] = Value::from(out.id());
        pump(&call.session, input, Arc::clone(inner), n, out);
    }
    Ok(())
}

/// Moves inner stream `n` to `out` until either side ends it, the window stops reading, or the
/// inner session ends; a stream that never ends holds only this thread, never the window.
fn pump(
    session: &SessionHandle,
    input: Option<Right>,
    inner: Arc<Inner>,
    n: u32,
    out: ferris_idea_session::StreamOut,
) {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(INPUT_QUEUE);
    let (s, halt) = (session.clone(), Arc::clone(&stop));
    session.on_input(
        out.id(),
        Arc::new(move |i| match i {
            ferris_idea_session::StreamIn::Data(bytes) => {
                let allowed = input.is_some_and(|r| {
                    s.backend_now().is_some_and(|b| {
                        b.session_rights(s.id()).contains(&r)
                            && !b.room_seat(s.id()).is_some_and(|seat| seat.guest)
                    })
                });
                if allowed && let Err(mpsc::TrySendError::Full(_)) = tx.try_send(bytes) {
                    halt.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            ferris_idea_session::StreamIn::Closed(_) => {
                halt.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }),
    );
    let c = inner.conn.clone();
    std::thread::spawn(move || {
        c.open_sending(n);
        for bytes in rx {
            if c.send_data(n, &bytes, TICK * 5).is_err() {
                return;
            }
        }
    });
    let session = session.clone();
    std::thread::spawn(move || {
        let conn = &inner.conn;
        let ended = loop {
            if stop.load(std::sync::atomic::Ordering::SeqCst) || !out.is_open() {
                break None;
            }
            let (data, done) = conn.read_stream(n, TICK);
            if !data.is_empty() && !out.write(&data) {
                break None;
            }
            if done.is_some() {
                break done;
            }
        };
        match ended.as_deref() {
            Some("done") => out.close("done"),
            Some(_) => out.close("ended in the workspace"),
            None => {
                conn.close_stream(n, "closed");
                conn.drop_stream(n);
                out.close("closed");
            }
        }
        session.drop_input(out.id());
    });
}

/// Behaviour 64: an event from inside reaches its session when it is one of [`EVENTS`] and every
/// id it names is the session's, or it is one of the room's events for a member; anything else is
/// dropped and counted, and more than [`MAX_DROPPED`] in a minute end the inner session. The inner
/// session also ends at once when the person loses what its hello said (behaviour 60).
fn route_inbox(
    events: &mpsc::Receiver<Inbound>,
    to: &SessionHandle,
    me: &Arc<Inner>,
    all: &Sessions,
) {
    let mut looked = Instant::now();
    loop {
        let event = events.recv_timeout(TICK);
        if looked.elapsed() >= TICK || event.is_err() {
            looked = Instant::now();
            if to.backend_now().is_none_or(|b| lost(&b, to, &me.hello)) {
                me.conn.close();
                return;
            }
        }
        let event = match event {
            Ok(event) => event,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match event {
            Inbound::Notification { method, params } if belongs(&method, &params, &me.ids) => {
                to.notify(&method, params);
                continue;
            }
            Inbound::Notification { method, params } if ROOM_EVENTS.contains(&method.as_str()) => {
                if let Some(params) = room_event(params, to, me, all) {
                    to.notify(&method, params);
                    continue;
                }
            }
            Inbound::Closed(_) => return,
            _ => {}
        }
        me.drop_one();
        if !me.conn.alive() {
            return;
        }
    }
}

fn belongs(method: &str, params: &Value, ids: &Ids) -> bool {
    let listed = EVENTS
        .iter()
        .any(|e| method == *e || (e.ends_with('.') && method.starts_with(e)));
    let known = lock(ids);
    listed
        && IDS.iter().all(|key| match params.get(*key) {
            None => true,
            Some(Value::String(id)) => known.contains(&id_key(key, id)),
            Some(_) => false,
        })
}

/// A room's event for `to`: only when `to` is a member and no guest, and the event names one run,
/// terminal or debug session that another member's session opened. Who it is comes from the
/// server's seat of that session, never from inside; `to` may name the id from then on.
fn room_event(mut params: Value, to: &SessionHandle, me: &Inner, all: &Sessions) -> Option<Value> {
    let b = to.backend_now()?;
    b.room_seat(to.id()).filter(|s| !s.guest)?;
    let mut named = IDS
        .iter()
        .filter_map(|k| Some((*k, params.get(*k)?.as_str()?.to_owned())));
    let (key, id) = named.next()?;
    if named.next().is_some() {
        return None;
    }
    let owner = lock(all)
        .iter()
        .find(|(sid, i)| *sid != to.id() && lock(&i.own).contains(&id_key(key, &id)))
        .map(|(sid, _)| sid.clone())?;
    let seat = b.room_seat(&owner).filter(|s| !s.guest)?;
    let map = params.as_object_mut()?;
    map.insert("by".into(), Value::String(seat.name));
    map.insert("client".into(), Value::String(seat.client));
    lock(&me.ids).insert(id_key(key, &id));
    Some(params)
}

struct Slot<'a> {
    waiting: &'a Mutex<HashMap<String, usize>>,
    sid: String,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut waiting = lock(self.waiting);
        if let Some(n) = waiting.get_mut(&self.sid) {
            *n -= 1;
            if *n == 0 {
                waiting.remove(&self.sid);
            }
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Behaviour 62: an object (or none) of at most [`MAX_PARAMS`] whose keys `known` names, and whose
/// path parameters are relative (v3.1).
fn check_params(method: &str, params: &Value, known: Params) -> Result<(), RpcError> {
    if !(params.is_object() || params.is_null()) {
        return Err(crate::invalid("the parameters are not an object"));
    }
    if serde_json::to_vec(params).map_or(true, |v| v.len() > MAX_PARAMS) {
        return Err(RpcError::new(
            ErrorCode::TooLarge,
            "the parameters are larger than 1 MiB",
        ));
    }
    named(method, params, known)
}

/// Every key of the object `v` is one of `known`, checked by what it carries.
fn named(method: &str, v: &Value, known: Params) -> Result<(), RpcError> {
    let Value::Object(map) = v else {
        return Ok(());
    };
    map.iter().try_for_each(|(key, v)| {
        let Some(&(_, param)) = known.iter().find(|k| k.0 == key) else {
            return Err(
                crate::invalid(format!("`{method}` takes no parameter `{key}`"))
                    .hint("the server forwards only the parameters its table names"),
            );
        };
        match (param, v) {
            (V, _) | (_, Value::Null) => Ok(()),
            (P, v) => paths(v),
            (O(inner), Value::Object(_)) => named(method, v, inner),
            (O(inner), Value::Array(items)) if items.iter().all(Value::is_object) => {
                items.iter().try_for_each(|item| named(method, item, inner))
            }
            (O(_), _) => Err(crate::invalid(format!(
                "`{key}` of `{method}` is not an object"
            ))),
        }
    })
}

/// A relative path, or a list of them; anything else is refused.
fn paths(v: &Value) -> Result<(), RpcError> {
    match v {
        Value::String(s) => ferris_idea_session::paths::check_relative(s).map(drop),
        Value::Array(items) => items.iter().try_for_each(paths),
        _ => Err(crate::invalid("a path is a string relative to the project")),
    }
}

/// A registration captured instead of made.
pub(crate) struct Captured {
    pub(crate) method: String,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the table's test"))]
    pub(crate) right: Right,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the table's test"))]
    pub(crate) audit: bool,
    pub(crate) handler: Handler,
}

thread_local! {
    static CAPTURE: RefCell<Option<Vec<Captured>>> = const { RefCell::new(None) };
}

/// Records a registration while [`captured`] runs on this thread; `false` otherwise.
pub(crate) fn capture(
    _family: &str,
    method: &str,
    right: Right,
    audit: bool,
    handler: &Handler,
) -> bool {
    CAPTURE.with(|c| match c.borrow_mut().as_mut() {
        Some(list) => {
            list.push(Captured {
                method: method.to_owned(),
                right,
                audit,
                handler: Arc::clone(handler),
            });
            true
        }
        None => false,
    })
}

/// The registrations `bind` would make, without making them.
pub(crate) fn captured(bind: impl FnOnce()) -> Vec<Captured> {
    CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
    bind();
    CAPTURE.with(|c| c.borrow_mut().take()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_session::BackendConfig;

    /// `SPEC-0386` AK-23: the table names each method the host registers, with its right and
    /// audit, the capability tools included (v3.1); every other family is refused.
    #[test]
    fn the_table_names_each_method_the_host_registers() {
        let b = Backend::new(BackendConfig::default());
        struct NoTools;
        impl crate::McpBridge for NoTools {
            fn tools(&self, _root: &std::path::Path) -> Result<Value, String> {
                Ok(Value::Null)
            }
            fn call(&self, _: &std::path::Path, _: &str, _: Value) -> Result<Value, String> {
                Ok(Value::Null)
            }
        }
        let options = crate::HostOptions {
            language_servers: false,
            mcp: Some(Arc::new(NoTools)),
            ..crate::HostOptions::default()
        };
        let host: Vec<(String, Right, bool)> = captured(|| crate::bind(&b, options))
            .into_iter()
            .map(|c| (c.method, c.right, c.audit))
            .collect();
        let named: Vec<(String, Right, bool)> =
            TABLE.iter().map(|r| (r.0.to_owned(), r.1, r.2)).collect();
        let missing: Vec<_> = host.iter().filter(|h| !named.contains(h)).collect();
        let stale: Vec<_> = named.iter().filter(|n| !host.contains(n)).collect();
        assert!(
            missing.is_empty() && stale.is_empty(),
            "not in the table: {missing:?}; in the table only: {stale:?}"
        );
        assert_eq!(host.len(), named.len(), "a method is registered twice");
        let made = b.method_names();
        assert!(
            TABLE.iter().all(|r| !made.iter().any(|m| m == r.0)),
            "capturing registered something: {made:?}"
        );
        for m in [
            "ui.click",
            "fs.read",
            "doc.save",
            "container.start",
            "nope.nope",
        ] {
            assert_eq!(route(m), None, "{m}");
        }
    }

    /// AK-23, v3.1: parameters are an object within a mebibyte; a key the table does not name for
    /// the method is refused, and a parameter it marks as a path, at any depth it describes, must
    /// stay in the project.
    #[test]
    fn parameters_are_the_ones_the_table_names_with_relative_paths() {
        let check = |method: &str, v: Value| check_params(method, &v, params(method).unwrap());
        assert!(check("git.base", serde_json::json!({"path": "src/a.rs"})).is_ok());
        assert!(check("git.status", Value::Null).is_ok());
        let context = serde_json::json!({"context": {"doc": "src/a.rs", "line": 3}});
        assert!(check("run.start", context).is_ok());
        let files = serde_json::json!({"query": "x", "files": ["a", "b/c"], "folder": null});
        assert!(check("search.text", files).is_ok());
        for (method, bad) in [
            ("git.base", serde_json::json!([1])),
            ("git.base", serde_json::json!("x")),
            ("git.base", serde_json::json!({"path": "/etc/passwd"})),
            ("term.open", serde_json::json!({"cwd": "../other"})),
            ("git.commit", serde_json::json!({"paths": ["a", "/b"]})),
            ("git.commit", serde_json::json!({"paths": [1]})),
            ("lsp.hover", serde_json::json!({"doc": "a/../../b"})),
            (
                "run.start",
                serde_json::json!({"context": {"doc": "/etc/hosts"}}),
            ),
            ("run.start", serde_json::json!({"context": "a.rs"})),
            (
                "dap.start",
                serde_json::json!({"attach": {"kind": "pid", "cwd": "/"}}),
            ),
        ] {
            assert!(check(method, bad.clone()).is_err(), "{method} {bad}");
        }
        let big = serde_json::json!({ "query": "x".repeat(MAX_PARAMS) });
        assert_eq!(
            check("search.text", big).unwrap_err().code,
            ErrorCode::TooLarge
        );
    }

    /// The PO's decision for step 9: a key the table does not know is refused with a message that
    /// names it, even where it looks harmless or like a path.
    #[test]
    fn a_parameter_the_table_does_not_know_is_refused() {
        for (method, key) in [
            ("lsp.hover", "uri"),
            ("run.list", "path"),
            ("git.status", "nope"),
            ("term.open", "shell"),
            ("capabilities.list", "root"),
        ] {
            let mut v = serde_json::Map::new();
            v.insert(key.to_owned(), Value::String("x".into()));
            let e = check_params(method, &Value::Object(v), params(method).unwrap()).unwrap_err();
            assert_eq!(e.code, ErrorCode::Invalid, "{method}");
            assert!(
                e.message.contains(key) && e.message.contains(method),
                "{e:?}"
            );
        }
    }
}
