//! The functions of a remote project that run on the host (`SPEC-0318`, M6.12 step 4): the
//! session families `lsp`, `search`, `git`, `term`, `run`, `port`, `dap` and `mcp`, bound into a
//! [`Backend`] of `ferris-idea serve` (over SSH or in process).
//!
//! Every path on the wire is relative to the project folder (behaviour 3); host paths outside it
//! never leave the host, and paths or URIs from the window that leave it are refused before any
//! server, shell or Git sees them (`ADR-0025` T5, SEC-14). Nothing here opens a TCP listener:
//! language servers and debug adapters talk over standard input and output, forwarded targets are
//! reached by connecting on the host (`ADR-0025` §6, SEC-7).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_session::{Backend, Call, ErrorCode, Handler, Right, RpcError};
use serde_json::Value;

pub mod agent_outside;
pub mod agent_way;
mod agents;
pub mod dap;
mod device_runs;
pub mod git;
mod git_journal;
pub mod git_ops;
pub mod lsp;
pub mod mcp;
pub mod mirror;
pub mod paths;
pub mod port;
mod ring;
pub mod run;
pub mod search;
pub mod term;
pub mod workspace;

pub use mcp::{McpBridge, agent_rights_of, device_grants};

/// How the host functions run.
#[derive(Clone)]
pub struct HostOptions {
    /// Further debug adapters by id with their command (tests; `dap.start` takes only known ids).
    pub extra_adapters: Vec<(String, Vec<String>)>,
    /// Further TCP adapters with the argument shape of `dlv dap` (tests).
    pub extra_tcp_adapters: Vec<(String, Vec<String>)>,
    /// The `docker` program for container targets (default: `docker`, then `podman`; tests).
    pub docker_program: Option<String>,
    /// The `kubectl` program for pod targets (default: `kubectl`; tests).
    pub kubectl_program: Option<String>,
    /// How often listening ports and Git state are checked (1 s).
    pub poll: Duration,
    /// After such a look at least this many times its length passes, and while no document is open
    /// the language servers' copies are looked at no more often than that (0: always the same).
    pub rest: u32,
    /// Runs the host's MCP tools for `mcp.*` (`ferris-idea serve` passes Ferris IDEA's MCP server).
    pub mcp: Option<Arc<dyn McpBridge>>,
    /// The MCP server of the window this backend runs in, for the `ui` family of its paired
    /// devices (`SPEC-0324` v10 behaviour 8b). Only the window's own `local://` backend gets it;
    /// a backend without [`ferris_idea_session::BackendConfig::window_ui`] ignores it.
    pub window_ui: Option<Arc<dyn McpBridge>>,
    /// Start the language server pool and follow the documents (off in tests without servers).
    pub language_servers: bool,
    /// The shell of `term.open` (default on Unix: `$SHELL` of the host account, else `/bin/sh`; on
    /// Windows: PowerShell 7, else Windows PowerShell, else `%ComSpec%`; `SPEC-0318` behaviour 17a).
    pub shell: Option<String>,
    /// The host's trust list that `run.trust` adds to (default: the settings folder's).
    pub trust_file: Option<PathBuf>,
    /// How long a debug adapter outlives the connection of its session (`SPEC-0322` v9
    /// behaviour 8): the window's link waits that long for the session to come back (5 min).
    pub debug_hold: Duration,
    /// Closing a terminal also ends the jobs its shell put in the background, `nohup` or not
    /// (Linux; a workspace's backend, `SPEC-0386` behaviour 60). Off, they stay, as on any host.
    pub end_jobs: bool,
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            extra_adapters: Vec::new(),
            extra_tcp_adapters: Vec::new(),
            docker_program: None,
            kubectl_program: None,
            poll: Duration::from_secs(1),
            rest: 0,
            mcp: None,
            window_ui: None,
            language_servers: true,
            shell: None,
            trust_file: None,
            debug_hold: Duration::from_secs(300),
            end_jobs: false,
        }
    }
}

/// Binds every family of `SPEC-0318` into `backend`.
pub fn bind(backend: &Backend, options: HostOptions) {
    lsp::bind(backend, &options);
    search::bind(backend);
    git::bind(backend, &options);
    backend.guard_git(Box::new(ferris_idea_vcs::own_places));
    git_ops::bind(backend);
    git_journal::bind(backend);
    term::bind(backend, &options);
    run::bind(backend, &options);
    port::bind(backend, &options);
    dap::bind(backend, &options);
    mcp::bind(backend, &options);
    mcp::bind_window_ui(backend, &options);
}

/// The rights that run something by themselves: programs, debug adapters, agents. Only a session with
/// one of them starts a language server or reads a repository with the programs it names; `vcs-write`
/// and `push` start `git` for their own methods only (`SPEC-0318` v13 behaviour 48).
pub(crate) const PROGRAM_RIGHTS: [Right; 3] = ferris_idea_session::gitfiles::RUNS;

/// Whether the call may start a program: the session's rights say so, and the server is not one
/// that starts none ([`bind_without_programs`]).
pub(crate) fn may_start_programs(call: &Call) -> bool {
    call.rights.iter().any(|r| PROGRAM_RIGHTS.contains(r))
        && call.session.backend_now().is_some_and(|b| !b.is_limited())
}

/// The methods [`bind_without_programs`] leaves on: they read files, the repository (without the
/// programs it names) and the room, and start nothing. A method that is not listed is refused, so a
/// new one is off here until someone has checked it and added it. `room.release` is off for good: it
/// gives rights to run programs, which nobody has here (`SPEC-0323` v32 behaviour 104).
pub const WITHOUT_PROGRAMS: &[&str] = &[
    "dap.list",
    "git.base",
    "git.branches",
    "git.commit_diff",
    "git.commits_touching",
    "git.diff",
    "git.journal",
    "git.log",
    "git.show",
    "git.status",
    "git.text_at",
    "git.workspace",
    "git.worktree_text",
    "lsp.inspect",
    "port.list",
    "room.apply",
    "room.comment",
    "room.comments",
    "room.create",
    "room.delete_comment",
    "room.diff",
    "room.history",
    "room.join",
    "room.leave",
    "room.links",
    "room.presence",
    "room.redo",
    "room.remove",
    "room.resolve_comment",
    "room.restore",
    "room.revoke_link",
    "room.set_role",
    "room.share",
    "room.since",
    "room.status",
    "room.undo",
    "room.version",
    "run.configs",
    "run.list",
    "search.everywhere",
    "search.excerpt",
    "search.files",
    "search.text",
    "term.list",
    "workspace.list",
];

/// Binds the families for a server that holds the projects of several people and has no isolation
/// between a project's code and itself (`SPEC-0386` v3.6 behaviour 10b): nobody, whatever their
/// rights and whatever the host trusts, starts a program for a project. Reading stays.
pub fn bind_without_programs(backend: &Backend) {
    backend.allow_only(
        WITHOUT_PROGRAMS,
        "this server runs no programs for a project until each project has an isolated workspace",
    );
    bind(
        backend,
        HostOptions {
            // Else opening a document would start its language server.
            language_servers: false,
            ..HostOptions::default()
        },
    );
}

/// A handler from a closure.
pub(crate) fn handler(
    f: impl Fn(&Call) -> Result<Value, RpcError> + Send + Sync + 'static,
) -> Handler {
    Arc::new(f)
}

/// Registers `method` behind `right`; `audit` for methods that change or run something.
pub(crate) fn add(
    backend: &Backend,
    family: &str,
    method: &str,
    right: Right,
    audit: bool,
    f: impl Fn(&Call) -> Result<Value, RpcError> + Send + Sync + 'static,
) {
    let f = handler(f);
    if workspace::capture(family, method, right, audit, &f) {
        return;
    }
    if audit {
        backend.register_audited(family, method, right, f);
    } else {
        backend.register(family, method, right, f);
    }
}

/// `invalid` with `message`.
pub(crate) fn invalid(message: impl Into<String>) -> RpcError {
    RpcError::new(ErrorCode::Invalid, message)
}

/// `internal` with `message`.
pub(crate) fn internal(message: impl std::fmt::Display) -> RpcError {
    RpcError::new(ErrorCode::Internal, message.to_string())
}

/// A string parameter.
pub(crate) fn text<'a>(params: &'a Value, key: &str) -> Result<&'a str, RpcError> {
    params[key]
        .as_str()
        .ok_or_else(|| invalid(format!("`{key}` is missing")))
}

/// A number parameter.
pub(crate) fn number(params: &Value, key: &str) -> Result<u64, RpcError> {
    params[key]
        .as_u64()
        .ok_or_else(|| invalid(format!("`{key}` is missing or not a number")))
}

/// The backend a call came through.
pub(crate) fn backend_of(call: &Call) -> Result<Backend, RpcError> {
    call.session
        .backend_now()
        .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "the backend is ending"))
}

/// Whose a run or terminal of `owner` is for the caller (`SPEC-0323` v11 behaviours 68–71): the
/// caller's own, another room member's (with that member's place), or neither. A guest of the
/// room is told `not_granted`; output names paths, hosts and accounts.
pub(crate) enum Whose {
    Own,
    Member(ferris_idea_session::RoomSeat),
    /// A paired device's, asked for by the window it is paired with (`SPEC-0376` behaviour 9b).
    Device(device_runs::Device),
}

pub(crate) fn whose(call: &Call, owner: &str, what: &str, id: &str) -> Result<Whose, RpcError> {
    if owner == call.session.id() {
        return Ok(Whose::Own);
    }
    let b = backend_of(call)?;
    match b.room_seat(call.session.id()) {
        Some(me) if me.guest => Err(RpcError::new(
            ErrorCode::NotGranted,
            "a guest of the room sees no runs or terminals of others",
        )),
        Some(_) => b
            .room_seat(owner)
            .filter(|s| !s.guest)
            .map(Whose::Member)
            .ok_or_else(|| RpcError::new(ErrorCode::NotFound, format!("no {what} {id}"))),
        None => Err(RpcError::new(
            ErrorCode::NotFound,
            format!("no {what} {id}"),
        )),
    }
}

/// Whether the caller's session holds `right` now.
pub(crate) fn holds(call: &Call, right: Right) -> bool {
    call.session
        .backend_now()
        .is_some_and(|b| b.session_rights(call.session.id()).contains(&right))
}

/// Runs `future` on a runtime of its own (language questions are async).
pub(crate) fn block_on<F: std::future::Future>(future: F) -> Result<F::Output, RpcError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(internal)?;
    Ok(rt.block_on(future))
}

/// The host file of a relative path from the window (refused when it leaves the project).
pub(crate) fn resolve(root: &Path, rel: &str) -> Result<PathBuf, RpcError> {
    ferris_idea_session::paths::resolve(root, rel)
}
