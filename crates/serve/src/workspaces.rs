//! The workspaces of a self-hosted server on its engine (`SPEC-0386` behaviours 51–60, 69–74,
//! M18.7 step 12): who starts one, what is checked and recorded before anything is made, the start
//! itself in a thread of its own, the person's inner session, and every way it ends. The states and
//! limits are `operations::workspace`'s, the container is `containers`' and the calls that go in are
//! the forwarder's (`host::workspace`). No lock is held over a call to the engine.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak, mpsc};
use std::time::Duration;

use ferris_idea_containers::devcontainer::guard::Guard;
use ferris_idea_containers::devcontainer::private::{self, Network, Private};
use ferris_idea_containers::devcontainer::session::{self, Backend, Inner};
use ferris_idea_containers::devcontainer::up::{Isolation, Started, UpError, up_told};
use ferris_idea_containers::devcontainer::{Plan, Source, find_configs, plan, plan_of_image};
use ferris_idea_containers::{DockerHost, channel::End};
use ferris_idea_host::agent_way::{AgentCall, AgentWay};
use ferris_idea_host::workspace::{InnerSession, Workspace};
use ferris_idea_netguard::{SecretFiles, gateway::Egress};
use ferris_idea_operations::activity::SuspendReason;
use ferris_idea_operations::last_start::{LastStarts, Parts};
use ferris_idea_operations::month::unix_of;
use ferris_idea_operations::org::Role;
use ferris_idea_operations::selfhost::{self, SelfHostConfig};
use ferris_idea_operations::start_checks::{Checks, MIN_FREE_BYTES, Refusal, own_user};
use ferris_idea_operations::workspace::{Ask, Cause, Sign, Start, State, Workspaces};
use ferris_idea_session::backend::{Call, WeakBackend};
use ferris_idea_session::hello::random_id;
use ferris_idea_session::{Connection, ErrorCode, Inbound, Right, RpcError};
use serde_json::{Value, json};

mod agents;
mod ai;
pub(crate) mod ending;
mod guarding;
mod inside;
mod limits;
mod own;
mod parts;
mod previews;
mod served;
mod status;
mod tokens;

pub use ai::{MakeRelay, relay};
use guarding::Guarded;
use inside::Place;
use limits::{Books, Looks};
use previews::Published;
pub use served::rights;
use status::Begun;
pub use tokens::{Tokens, tokens};

/// The reason of `unavailable` while a workspace starts (behaviour 74).
pub const STARTING: &str = "workspace-starting";
/// The reason of `unavailable` for a search while a workspace ends (behaviour 48).
pub const STOPPING: &str = "workspace-stopping";
/// The reason's first word when a start is refused or a workspace ended by a failure.
pub const FAILED: &str = "workspace-failed";
/// The reason's first word when too many workspaces run.
pub const LIMIT: &str = "workspace-limit";
/// Why nothing starts while the engine is silent.
const NO_ENGINE: &str = "the engine of workspaces.engine does not answer; the server's operator \
                         must start it";
/// Why a project is not served at all.
const STILL_THERE: &str = "a workspace that this server started earlier may still run, and the engine \
                           does not say that it is gone; the server's operator must look at its output";
/// How long the server waits before it asks the engine again to remove a workspace.
const AGAIN: [Duration; 4] = [
    Duration::from_millis(500),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
];

/// Takes an audit record, `peer, action, target, outcome`; `false` when it was not written.
pub type Audit = Arc<dyn Fn(&str, &str, &str, &str) -> bool + Send + Sync>;

/// The seconds since 1970.
pub type Clock = Box<dyn Fn() -> u64 + Send + Sync>;

/// The backend's build for the workspaces: the server's own program.
#[derive(Debug, Clone)]
pub struct Program {
    /// The file.
    pub path: PathBuf,
    /// The system and processor it runs on, as an engine names its own (`linux/arm64`).
    pub platform: String,
}

impl Program {
    /// This process's program.
    pub fn own() -> std::io::Result<Self> {
        let arch = match std::env::consts::ARCH {
            "aarch64" => "arm64",
            "x86_64" => "amd64",
            other => other,
        };
        Ok(Self {
            path: std::env::current_exe()?,
            platform: format!("{}/{arch}", std::env::consts::OS),
        })
    }
}

/// The workspaces of one server.
pub struct Server {
    config: SelfHostConfig,
    host: DockerHost,
    platform: String,
    /// The backend for the workspaces; `None` in a server that starts none.
    build: Option<Backend>,
    /// This server's id, on everything it makes.
    id: String,
    owner: Option<(u32, u32)>,
    audit: Audit,
    clock: Clock,
    held: Mutex<Held>,
    /// The projects asked for so far, by name.
    projects: Mutex<HashMap<String, Weak<Project>>>,
    /// How long a backend may be silent, in milliseconds.
    silence: AtomicU64,
    /// How many bytes must stay free on the disk of the data folder.
    spare: AtomicU64,
    /// Held while the state is read and told, so that people learn the changes in their order.
    telling: Mutex<()>,
    /// How many workspaces are being ended, their record included.
    finishing: AtomicUsize,
    /// The served projects held back until what a server before this one left is gone.
    waiting: Mutex<Vec<WeakBackend>>,
    /// Where ports are published; without it none can be.
    desk: OnceLock<Arc<crate::previews::Desk>>,
    /// The AI relay and who may use it; without it no agent starts.
    relay: OnceLock<ai::Desk>,
    /// The OIDC issuer; without it no workspace gets a token.
    tokens: OnceLock<Arc<Tokens>>,
}

struct Held {
    list: Workspaces,
    books: Books,
    live: HashMap<String, Live>,
    /// The AI agents by their id, from before anything of one is made until the engine says it is gone.
    agents: HashMap<String, Arc<agents::Agent>>,
    /// The projects whose workspace is being ended now.
    ending: HashSet<String>,
    /// The last start of each project.
    begun: HashMap<String, Begun>,
    /// From what each project's workspace was made the last time.
    last: LastStarts,
    /// The server ends: nothing starts any more.
    closing: bool,
}

/// A workspace whose container runs.
#[derive(Clone)]
struct Live {
    place: Place,
    started: Arc<Started>,
    /// The inner backend's own channel; its end is the backend's.
    backend: End,
    /// The opaque id of each person's session, new for every start (behaviour 56).
    seats: HashMap<String, String>,
    /// The connection of each person's inner session.
    people: HashMap<String, Connection>,
    /// The sessions that opened a program inside.
    opened: HashSet<String>,
    /// Asked whether the backend still answers.
    watch: Connection,
    /// Whether it is being asked now.
    asked: Arc<AtomicBool>,
    /// Whether its network, gateway and container are still as they were made.
    guarded: Arc<Guarded>,
    /// The ports people published, and who did.
    published: BTreeMap<u16, Published>,
    /// Who used its processor time.
    looks: Arc<Mutex<Looks>>,
    /// What came from inside and was dropped since it was last recorded, and when that was.
    dropped: (u64, u64),
}

impl Live {
    /// Ends the inner sessions of its people. One that stayed would be used again after the next
    /// start, and what it opens there would not be known to delay the idle stop.
    fn leave(&self) {
        self.people.values().for_each(Connection::close);
    }
}

/// One served project and its workspace.
pub struct Project {
    server: Arc<Server>,
    name: String,
    folder: PathBuf,
    /// The backend that serves it, and how many inputs it had taken at the last look.
    backend: OnceLock<WeakBackend>,
    inputs: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The person without their name, which must not reach `running.json` or a container
/// (behaviour 56): `person:<id>`, `device:<fingerprint>`, else the peer as it is.
fn person_of(peer: &str) -> &str {
    let mut parts = peer.splitn(3, ':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("person" | "device"), Some(_), Some(name)) => &peer[..peer.len() - name.len() - 1],
        _ => peer,
    }
}

/// The image of `plan`, which a web IDE workspace names by its digest unless the operator's builder
/// makes it from the project's Dockerfile.
fn image_of(plan: &Plan) -> &str {
    match &plan.source {
        Some(Source::Image(image)) => image,
        Some(Source::Build { .. }) => "built from the project's Dockerfile",
        _ => "none",
    }
}

fn role_of(rights: &[Right]) -> Role {
    if rights.contains(&Right::Run) {
        Role::Runner
    } else if rights.contains(&Right::Edit) {
        Role::Editor
    } else {
        Role::Viewer
    }
}

/// How the workspaces and their agents are kept apart from the machine.
fn isolation(config: &SelfHostConfig) -> Isolation {
    match config.isolation {
        selfhost::Isolation::Gvisor => Isolation::Gvisor,
        selfhost::Isolation::Container => Isolation::Container,
    }
}

fn unavailable(message: impl Into<String>) -> RpcError {
    RpcError::new(ErrorCode::Unavailable, message)
}

/// The refusal as the caller's answer (behaviour 74).
fn answer(refusal: &Refusal) -> RpcError {
    match refusal {
        Refusal::Role => RpcError::new(ErrorCode::NotGranted, refusal.to_string()),
        Refusal::Budget(_) => unavailable(refusal.to_string()),
        Refusal::MaxRunning(_) => unavailable(format!("{LIMIT}: {refusal}")),
        _ => unavailable(format!("{FAILED}: {refusal}")),
    }
}

/// A refused start in words and as the caller's answer. What only the engine could say is not known while it
/// is silent; then that is the reason to name. `there` says that a workspace may have been there when the start
/// was looked at, so nothing else was checked: it went meanwhile, and the next request may start one.
fn refused(refusal: &Refusal, engine: bool, there: bool) -> (String, RpcError) {
    match refusal {
        Refusal::NotCleared(None) | Refusal::SizeLimits if !engine => {
            let error = unavailable(format!("{FAILED}: {NO_ENGINE}"));
            (NO_ENGINE.into(), error)
        }
        Refusal::Role | Refusal::NotCleared(_) => (refusal.to_string(), answer(refusal)),
        _ if there => (Refusal::NotGone.to_string(), answer(&Refusal::NotGone)),
        _ => (refusal.to_string(), answer(refusal)),
    }
}

fn cause_text(cause: &Cause) -> String {
    match cause {
        Cause::Suspend(SuspendReason::Idle) => {
            "nobody worked in it for workspaces.idle_minutes".into()
        }
        Cause::Suspend(SuspendReason::MaxRuntime) => {
            "it ran for workspaces.max_hours, the longest time".into()
        }
        Cause::Budget(why) => why.to_string(),
        Cause::Meter => "its use cannot be recorded".into(),
        Cause::StartTooLong => "the start took 30 minutes".into(),
        Cause::Person(who) => format!("asked for by {who}"),
        Cause::Upgrade => "the server is another build".into(),
        Cause::Unsound => "it is not as its start made it any more".into(),
        Cause::Crashes => "its backend crashed three times".into(),
        Cause::Unserved => "its project is not served any more".into(),
        Cause::Disk => "less than 2 GiB are free on the disk of the server's data folder".into(),
        Cause::Shutdown => "the server shuts down".into(),
    }
}

impl Server {
    /// Keeps `program` as the backend of the workspaces and removes everything a server before this one
    /// left on the engine. Nothing starts before that is done: when the engine does not answer, it goes on
    /// in a thread, and the projects that may still run are not served until then. An error is one of the
    /// server's own disk.
    pub fn open(
        config: SelfHostConfig,
        program: &Program,
        audit: Audit,
        clock: Clock,
    ) -> Result<Arc<Self>, String> {
        let version = ferris_idea_core::release::version_line();
        let runtime = config.data_dir.join("runtime");
        let build = Backend::keep(&runtime, &program.path, &version).map_err(|e| e.to_string())?;
        let server = Self::new(config, Some(build), &program.platform, audit, clock)?;
        limits::watch(&server);
        server.clear_or_go_on();
        Ok(server)
    }

    /// For a server that starts no workspaces (any more): removes what one before it left as
    /// [`Self::open`] does; `None` when it never had any.
    pub fn open_without_starts(
        config: SelfHostConfig,
        audit: Audit,
        clock: Clock,
    ) -> Result<Option<Arc<Self>>, String> {
        let had = ["usage/running.json", "runtime/server-id"];
        let there = |f: &&str| std::fs::symlink_metadata(config.data_dir.join(f)).is_ok();
        if !had.iter().any(there) {
            return Ok(None);
        }
        let server = Self::new(config, None, "", audit, clock)?;
        server.clear_or_go_on();
        Ok(Some(server))
    }

    fn new(
        config: SelfHostConfig,
        build: Option<Backend>,
        platform: &str,
        audit: Audit,
        clock: Clock,
    ) -> Result<Arc<Self>, String> {
        let usage = config.data_dir.join("usage");
        let runtime = config.data_dir.join("runtime");
        for dir in [&usage, &runtime] {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let id = own::server_id(&runtime)?;
        let books = Books::open(usage.clone());
        let (last, unread) = LastStarts::open(usage.join("last-starts.json"));
        if let Some(why) = unread {
            eprintln!("ferris-idea serve: usage/last-starts.json {why}; the next starts say so");
        }
        let list = Workspaces::open(
            usage.join("running.json"),
            (&config).into(),
            build.as_ref().map_or("", Backend::sha256),
            clock(),
        );
        Ok(Arc::new(Self {
            host: DockerHost::Unix(config.engine.clone()),
            platform: platform.to_owned(),
            build,
            id,
            owner: own_user(),
            audit,
            clock,
            held: Mutex::new(Held {
                list,
                books,
                live: HashMap::new(),
                agents: HashMap::new(),
                ending: HashSet::new(),
                begun: HashMap::new(),
                last,
                closing: false,
            }),
            projects: Mutex::default(),
            silence: AtomicU64::new(limits::SILENCE),
            spare: AtomicU64::new(MIN_FREE_BYTES),
            telling: Mutex::default(),
            finishing: AtomicUsize::new(0),
            waiting: Mutex::default(),
            desk: OnceLock::new(),
            relay: OnceLock::new(),
            tokens: OnceLock::new(),
            config,
        }))
    }

    /// [`Self::clear`] now, and when that fails again and again in a thread.
    fn clear_or_go_on(self: &Arc<Self>) {
        let said = |e: &str| eprintln!("ferris-idea serve: workspaces are not cleared yet: {e}");
        let Err(e) = self.clear() else {
            return;
        };
        said(&e);
        let clearing = Arc::downgrade(self);
        std::thread::spawn(move || {
            for wait in AGAIN.into_iter().chain(std::iter::repeat(AGAIN[3])) {
                std::thread::sleep(wait);
                let Some(server) = clearing.upgrade() else {
                    return;
                };
                match server.clear() {
                    Ok(()) => return,
                    Err(e) => said(&e),
                }
            }
        });
    }

    /// Before the project `folder` is served by `backend`: while a workspace of it may still run, which
    /// nobody here guards or charges, it answers with the reason instead (behaviour 71).
    fn hold_back(&self, folder: &Path, backend: &ferris_idea_session::Backend) {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        // Held while the state is read: whoever clears releases afterwards what it finds here.
        let mut waiting = lock(&self.waiting);
        if !lock(&self.held).list.may_be_there(&name) {
            return;
        }
        eprintln!(
            "ferris-idea serve: {name} is not served until its last workspace is known to be gone from \
             the engine at {}",
            self.config.engine.display()
        );
        backend.hold_back(Some(format!("{FAILED}: {STILL_THERE}")));
        waiting.push(backend.downgrade());
    }

    /// The workspace of the project `folder`.
    pub fn project(self: &Arc<Self>, folder: &Path) -> Arc<Project> {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let project = Arc::new(Project {
            server: Arc::clone(self),
            name: name.into_owned(),
            folder: folder.to_owned(),
            backend: OnceLock::new(),
            inputs: AtomicU64::new(0),
        });
        lock(&self.projects).insert(project.name.clone(), Arc::downgrade(&project));
        project
    }

    fn now(&self) -> u64 {
        (self.clock)()
    }

    /// When the container of `id`, whose use is charged up to `charged`, ended; `now` when it runs still.
    fn ended_at(&self, id: &str, charged: u64, now: u64) -> Result<u64, String> {
        let container = private::container_of(&self.host, id).map_err(|e| e.to_string())?;
        // It was never made, or somebody removed it: nobody knows of a second of use.
        let Some(c) = container else {
            return Ok(charged);
        };
        let ended = session::ended(&self.host, &c).map_err(|e| e.to_string())?;
        Ok(ended.map_or(now, |e| unix_of(&e.at).unwrap_or(now).min(now)))
    }

    /// Removes every workspace and agent this server left on the engine (none is taken over yet, behaviour 71),
    /// charges the listed ones up to now and removes the builds of other servers.
    fn clear(&self) -> Result<(), String> {
        // Before anything goes: a workspace that ended meanwhile is charged up to then (behaviour 71).
        let now = self.now();
        let listed: Vec<_> = {
            let held = lock(&self.held);
            let all = held.list.listed();
            all.map(|(e, _)| (e.project.clone(), e.id.clone(), e.charged, e.engine.clone()))
                .collect()
        };
        let agents: Vec<_> = {
            let held = lock(&self.held);
            let all = held.list.agents().iter();
            all.map(|a| (a.id.clone(), a.charged)).collect()
        };
        let mut ends = Vec::new();
        for (project, id, charged, engine) in listed {
            // Another engine cannot say that it is gone.
            if !engine.is_empty() && Path::new(&engine) != self.config.engine {
                return Err(format!(
                    "the workspace of {project} was started on the engine at {engine}; set \
                     workspaces.engine to it until the server has removed the workspace"
                ));
            }
            ends.push((project, self.ended_at(&id, charged, now)?));
        }
        let mut gone = Vec::new();
        for (id, charged) in agents {
            let end = self.ended_at(&id, charged, now)?;
            gone.push((id, end));
        }
        let mut left = private::found(&self.host, &self.id).map_err(|e| e.to_string())?;
        {
            let mut held = lock(&self.held);
            let mut listed: HashSet<_> = held.list.listed().map(|(e, _)| e.id.clone()).collect();
            listed.extend(gone.iter().map(|(id, _)| id.clone()));
            if left.iter().any(|id| !listed.contains(id)) {
                held.list.unlisted();
            }
            left.extend(listed);
        }
        for id in left {
            private::remove(&self.host, &id).map_err(|e| e.to_string())?;
        }
        let mut held = lock(&self.held);
        let Held { list, books, .. } = &mut *held;
        for (id, end) in &gone {
            let charged = list.agent_gone(id, books.even_unwritten(), *end);
            books.write();
            charged?;
            (self.audit)("server", "agent.end", id, "server started again");
        }
        for (project, end) in &ends {
            let why = "the server was started again".to_owned();
            let charged = list.gone(project, Some(why), books.even_unwritten(), *end);
            books.write();
            charged?;
            (self.audit)("server", "container.stop", project, "server started again");
        }
        if let Some(build) = &self.build {
            build.remove_others().map_err(|e| e.to_string())?;
        }
        list.cleared()?;
        drop(held);
        for backend in std::mem::take(&mut *lock(&self.waiting)) {
            if let Some(backend) = backend.upgrade() {
                backend.hold_back(None);
            }
        }
        for (project, _) in ends {
            self.changed(&project, None);
        }
        Ok(())
    }
}

impl Project {
    /// The state of the workspace.
    pub fn state(&self) -> State {
        lock(&self.server.held).list.state(&self.name)
    }

    /// Starts the workspace for `peer` (behaviours 51–54): `Ok` when it runs already, else the
    /// answer to the call that asked. The start goes on in a thread.
    pub fn start_for(self: &Arc<Self>, peer: &str, rights: &[Right]) -> Result<(), RpcError> {
        let role = role_of(rights);
        if role >= Role::Runner && self.state() == State::Starting {
            return Err(unavailable(STARTING));
        }
        let server = &self.server;
        let there = lock(&server.held).list.may_be_there(&self.name);
        let (mut checks, plan, engine) = if role < Role::Runner {
            (Checks::default(), None, true)
        } else {
            self.look(there)
        };
        let parts = plan.as_ref().map(parts::of).unwrap_or_default();
        let (changes, asked) = if plan.is_some() {
            let changes = lock(&server.held).last.changes(&self.name, &parts);
            let asked = parts::told(&changes);
            (changes, asked)
        } else {
            (Vec::new(), "asked".into())
        };
        checks.audited = (server.audit)(peer, "container.start", &self.name, &asked);
        let id = random_id();
        let person = person_of(peer);
        let made = {
            let mut held = lock(&server.held);
            let Held {
                list,
                books,
                begun,
                closing,
                ..
            } = &mut *held;
            if *closing {
                return Err(unavailable(format!("{FAILED}: the server ends")));
            }
            books.begin(server.now());
            let ask = Ask {
                project: &self.name,
                person,
                role,
                id: &id,
            };
            let made = list.start(ask, &checks, books.meter(), server.now());
            if let (Ok(Start::Make), Some(plan)) = (&made, &plan) {
                let new = Begun {
                    step: "network",
                    image: image_of(plan).to_owned(),
                    by: status::name_of(peer).to_owned(),
                    stopped_by: None,
                    changes,
                };
                begun.insert(self.name.clone(), new);
            }
            made
        };
        match (made, plan) {
            (Ok(Start::Runs), _) => Ok(()),
            (Ok(Start::Joined), _) => Err(unavailable(STARTING)),
            (Ok(Start::Make), Some(plan)) => {
                let (me, peer) = (Arc::clone(self), peer.to_owned());
                server.changed(&self.name, None);
                std::thread::spawn(move || me.make(&id, &plan, parts, &peer));
                Err(unavailable(STARTING))
            }
            // `Checks::verdict` refuses without a plan, so nothing is listed here.
            (Ok(Start::Make), None) => Err(unavailable(FAILED)),
            (Err(refusal), _) => {
                let (why, error) = refused(&refusal, engine, there);
                let outcome = format!("refused: {why}");
                (server.audit)(peer, "container.start", &self.name, &outcome);
                Err(error)
            }
        }
    }

    /// What a start by `peer` would do now (behaviour 52a): its differences from the last one, and why it
    /// would be refused. It asks what a start asks, except for the record, and makes nothing.
    pub fn plan_for(&self, peer: &str, rights: &[Right]) -> Result<Value, RpcError> {
        let role = role_of(rights);
        if role < Role::Runner {
            return Err(answer(&Refusal::Role));
        }
        let under_way = || {
            let text = "a workspace of this project starts, runs or stops; its state says more";
            Err(RpcError::new(ErrorCode::Conflict, text))
        };
        if !matches!(self.state(), State::Stopped | State::Failed(_)) {
            return under_way();
        }
        let there = lock(&self.server.held).list.may_be_there(&self.name);
        let (mut checks, plan, engine) = self.look(there);
        checks.audited = true;
        let parts = plan.as_ref().map(parts::of);
        let mut held = lock(&self.server.held);
        let Held {
            list,
            books,
            last,
            closing,
            ..
        } = &mut *held;
        if *closing {
            return Err(unavailable(format!("{FAILED}: the server ends")));
        }
        books.retry();
        let ask = Ask {
            project: &self.name,
            person: person_of(peer),
            role,
            id: "",
        };
        let mut told =
            json!({"changes": parts.map_or(Vec::new(), |p| last.changes(&self.name, &p))});
        if let Some(plan) = &plan {
            told["image"] = image_of(plan).into();
        }
        match list.would_start(&ask, &checks, books.meter(), self.server.now()) {
            Ok(Start::Make) => {}
            Ok(_) => return under_way(),
            Err(refusal) => told["refused"] = refused(&refusal, engine, there).0.into(),
        }
        Ok(told)
    }

    /// Ends the workspace for `peer`: `false` when nothing runs (behaviours 52, 69a).
    pub fn stop_for(self: &Arc<Self>, peer: &str, rights: &[Right]) -> Result<bool, RpcError> {
        let person = person_of(peer).to_owned();
        if role_of(rights) < Role::Runner {
            (self.server.audit)(peer, "container.stop", &self.name, "refused: role");
            return Err(answer(&Refusal::Role));
        }
        if let Some(begun) = lock(&self.server.held).begun.get_mut(&self.name) {
            begun.stopped_by = Some(status::name_of(peer).to_owned());
        }
        Ok(self.stop(Cause::Person(person)))
    }

    /// Begins to end the workspace; the rest goes on in a thread. `false` when there is none.
    pub fn stop(self: &Arc<Self>, cause: Cause) -> bool {
        let before = {
            let mut held = lock(&self.server.held);
            let before = held.list.state(&self.name);
            if !held.list.stop(&self.name, cause) {
                return false;
            }
            before
        };
        self.end(before == State::Starting);
        true
    }

    /// Ends a workspace that is listed as stopping, in a thread.
    fn end(self: &Arc<Self>, starting: bool) {
        let me = Arc::clone(self);
        self.server.changed(&self.name, None);
        std::thread::spawn(move || {
            if starting {
                // The start fails at its next step, and its own thread ends the rest.
                if let Some(id) = me.listed_id() {
                    let _ = private::remove(&me.server.host, &id);
                }
            } else {
                me.finish(None);
            }
        });
    }

    /// The checks of a start. Nothing new is made while a workspace may be `there`, so then the project's file is
    /// not read: its programs can change it between two looks (behaviour 48).
    fn look(&self, there: bool) -> (Checks, Option<Plan>, bool) {
        if there {
            return (Checks::default(), None, self.server.host.info().is_ok());
        }
        self.checks()
    }

    /// Everything behaviour 53 asks for except the budgets and the number of workspaces; the plan;
    /// and whether the engine answers.
    fn checks(&self) -> (Checks, Option<Plan>, bool) {
        let s = &self.server;
        let plan = self.plan().and_then(|p| {
            // Refused properties of the file end the start before anything is made.
            let refused = p.refused.iter();
            let refused: Vec<_> = refused
                .map(|r| format!("{} ({})", r.property, r.reason))
                .collect();
            if refused.is_empty() {
                Ok(p)
            } else {
                Err(format!("devcontainer.json: {}", refused.join("; ")))
            }
        });
        let engine = s.host.info();
        let answers = engine.is_ok();
        let beneath = ferris_idea_core::beneath::Entry::inside(&self.folder, Path::new(""), false)
            .and_then(|e| e.list());
        let checks = Checks {
            free_bytes: session::free_space(&s.config.data_dir),
            // Its figures are checked by `up` before anything is made, and again on the container.
            size_limits: answers,
            gateway_image: s.config.gateway_image.is_some(),
            not_root: s.owner.is_some_and(|(uid, _)| uid != 0),
            beneath: beneath.is_ok(),
            backend: engine.is_ok_and(|e| e.platform == s.platform),
            audited: false,
            plan: Some(plan.as_ref().map(|_| ()).map_err(Clone::clone)),
        };
        (checks, plan.ok(), answers)
    }

    /// The plan of the project's `devcontainer.json`, or of `workspaces.default_image`.
    fn plan(&self) -> Result<Plan, String> {
        let Some(file) = find_configs(&self.folder).into_iter().next() else {
            let image = self.server.config.default_image.as_deref().ok_or(
                "the project has no devcontainer.json; add one with an image named by its \
                 @sha256: digest, or set workspaces.default_image",
            )?;
            return plan_of_image(&self.folder, image).map_err(|e| e.to_string());
        };
        // Project code may have left a link; the server reads no file outside for it.
        let whole = |p: &Path| p.canonicalize().map_err(|e| e.to_string());
        let place = file.strip_prefix(&self.folder).unwrap_or(&file);
        if whole(&file)? != whole(&self.folder)?.join(place) {
            return Err(format!("{} is or lies behind a link", place.display()));
        }
        plan(&self.folder, &file).map_err(|e| {
            // Without the server's path (behaviour 74).
            let outside = whole(&self.folder).unwrap_or_default();
            e.to_string()
                .replace(&format!("{}/", outside.display()), "")
        })
    }

    fn with_live<T>(&self, change: impl FnOnce(&mut Live) -> T) -> Option<T> {
        lock(&self.server.held).live.get_mut(&self.name).map(change)
    }

    fn listed_id(&self) -> Option<String> {
        let held = lock(&self.server.held);
        let mut all = held.list.listed();
        all.find(|(e, _)| e.project == self.name)
            .map(|(e, _)| e.id.clone())
    }

    /// The start itself (behaviour 54); a failure or a stop meanwhile ends in [`Self::finish`].
    fn make(self: &Arc<Self>, id: &str, plan: &Plan, parts: Parts, peer: &str) {
        let s = &self.server;
        match self.container(id, plan) {
            Ok(live) => {
                let details = self.details(plan, &live.started);
                let end = live.backend.clone();
                // A start that cannot be recorded does not run (behaviour 73).
                let recorded = (s.audit)(peer, "container.start", &details, "started");
                let (kept, runs) = {
                    let mut held = lock(&s.held);
                    held.live.insert(self.name.clone(), live);
                    // The next start could not name its differences (behaviour 53).
                    let kept = held.last.keep(&self.name, parts);
                    let known = recorded && kept.is_ok();
                    (kept, known && held.list.running(&self.name, s.now()))
                };
                if runs {
                    s.changed(&self.name, None);
                } else {
                    end.end();
                    let unkept = kept.err().map(|e| format!("usage/last-starts.json {e}"));
                    self.finish(if recorded {
                        unkept
                    } else {
                        Some(Refusal::Audit.to_string())
                    });
                }
            }
            Err(why) => {
                let outcome = format!("failed: {why}");
                (s.audit)(peer, "container.start", &self.name, &outcome);
                // Someone stopped it meanwhile, which made the start fail: then that is the cause.
                let stopped = matches!(self.state(), State::Stopping(_));
                self.finish((!stopped).then_some(why));
            }
        }
    }

    /// What the record of a start says (behaviour 73): no secret, no text of the project.
    fn details(&self, plan: &Plan, started: &Started) -> String {
        let builder = self.server.config.builder_image.as_deref();
        let image = match (&plan.source, builder) {
            (Some(Source::Build { .. }), Some(by)) => format!("{} by {by}", image_of(plan)),
            _ => image_of(plan).to_owned(),
        };
        // Of the bytes the plan was read from: by now the project's commands ran, and the file may be
        // another one, or a pipe nobody writes to.
        let file = plan.config_sha256.as_deref().unwrap_or("none");
        let net = started.private_network.as_ref();
        let tokens = self.server.tokens.get();
        let tokens = tokens.map_or(String::new(), |t| format!("OIDC tokens {}, ", t.files()));
        format!(
            "{}: image {image}, backend {}, runtime {}, network {}, gateway {}, egress entries {}, \
             {tokens}devcontainer.json {file}",
            self.name,
            self.server.build.as_ref().map_or("none", Backend::sha256),
            started.runtime,
            net.map_or("none", |n| n.network.as_str()),
            net.map_or("none", |n| n.gateway.as_str()),
            net.map_or(0, |n| n.egress_entries),
        )
    }

    /// Makes the container and starts the backend in it.
    fn container(self: &Arc<Self>, id: &str, plan: &Plan) -> Result<Live, String> {
        let s = &self.server;
        let c = &s.config;
        let size = |n: u64| u32::try_from(n).map_err(|_| "its size is out of range".to_owned());
        let inner = Inner {
            backend: s.build.clone().ok_or("this server starts no workspaces")?,
            server: s.id.clone(),
            owner: s.owner.ok_or("the server's user is not known")?,
            vcpus: size(c.vcpus)?,
            memory_mib: c.memory_mib,
            max_hours: size(c.max_hours)?,
        };
        let egress = c.egress_allow.iter().map(|e| Egress {
            host: e.host.clone(),
            port: e.port,
        });
        let egress: Vec<_> = egress.collect();
        let network = Private::new(
            id,
            egress.clone(),
            c.gateway_image.as_deref(),
            SecretFiles::default(),
            inner,
        )
        .and_then(|n| match c.builder_image.as_deref() {
            Some(image) => n.with_builder(image),
            // Then a plan that needs a build is refused before anything is made.
            None => Ok(n),
        })
        .map(|n| match self.first_tokens(id) {
            Some(write) => n.with_fresh(write),
            None => n,
        })
        .map_err(|e| e.to_string())?;
        let started = up_told(
            &s.host,
            plan,
            isolation(c),
            &Network::Private(network),
            &|p| {
                self.step(p.name());
            },
        )
        .map_err(|e| {
            // The project's own text: for the operator's log, and never a record (behaviour 73).
            if let UpError::Build { output, .. } = &e {
                eprintln!(
                    "ferris-idea serve: the build of {} said last: {output:?}",
                    self.name
                );
            }
            e.to_string()
        })?;
        let gateway = c.gateway_image.as_deref().unwrap_or_default();
        let guard = Guard::new(s.host.clone(), id, &started.container, egress, gateway)
            .map_err(|e| e.to_string())?;
        self.step("backend");
        let place = Place {
            host: s.host.clone(),
            container: started.container.clone(),
            workspace: id.to_owned(),
            folder: plan.workspace_folder.clone(),
            run_dir: inside::run_dir(),
        };
        let (backend, watch) = self.backend(&place)?;
        let now = s.now();
        Ok(Live {
            looks: Looks::new(&s.host, &place.container, &started.runtime, now),
            place,
            started: Arc::new(started),
            backend,
            seats: HashMap::new(),
            people: HashMap::new(),
            opened: HashSet::new(),
            watch,
            asked: Arc::default(),
            guarded: Guarded::new(guard),
            published: BTreeMap::new(),
            dropped: (0, now),
        })
    }

    /// Starts the backend in the container and watches it.
    fn backend(self: &Arc<Self>, place: &Place) -> Result<(End, Connection), String> {
        let me = Arc::downgrade(self);
        let run_dir = place.run_dir.clone();
        place.start(move |errors| {
            if let Some(me) = me.upgrade() {
                me.crashed(&run_dir, &errors);
            }
        })
    }

    /// The backend with the socket in `run_dir` ended by itself (behaviour 70): it starts again,
    /// except the third time within 10 minutes or when its container does not run any more.
    fn crashed(self: &Arc<Self>, run_dir: &str, errors: &str) {
        let s = &self.server;
        let (again, mut place) = {
            let mut held = lock(&s.held);
            let Held { list, live, .. } = &mut *held;
            // Not while it starts or stops, nor a backend that was replaced already.
            let Some(l) = live.get(&self.name).filter(|l| l.place.run_dir == run_dir) else {
                return;
            };
            if list.state(&self.name) != State::Running {
                return;
            }
            let place = l.place.clone();
            (list.crashed(&self.name, s.now()), place)
        };
        // An ended container takes its backend along; nothing starts it again by itself.
        if let Ok(Some(ended)) = session::ended(&s.host, &place.container) {
            (s.audit)("server", "container.crash", &self.name, &ended.why);
            if lock(&s.held).list.stop(&self.name, Cause::Crashes) || !again {
                self.finish(Some(ended.why));
            }
            return;
        }
        let outcome = if again { "starts again" } else { "stopped" };
        (s.audit)("server", "container.crash", &self.name, outcome);
        // What the workspace said is its own text: for the operator's log, and never a record.
        eprintln!(
            "ferris-idea serve: the backend in workspace {} ended: {errors:?}",
            place.workspace
        );
        if !again {
            return self.finish(Some(cause_text(&Cause::Crashes)));
        }
        // The old one first, with its programs: a silent one still runs, and never do two.
        let ended = place.kill();
        place.run_dir = inside::run_dir();
        let failed = match ended.and_then(|()| self.backend(&place)) {
            Ok((end, watch)) => {
                let mut held = lock(&s.held);
                match held.live.get_mut(&self.name) {
                    Some(live) if live.place.workspace == place.workspace => {
                        (live.place, live.backend, live.watch) = (place, end, watch);
                        live.asked = Arc::default();
                        // Its people's sessions ended with it, and their programs.
                        live.leave();
                        live.people.clear();
                        live.opened.clear();
                    }
                    _ => end.end(),
                }
                return;
            }
            // The container may have ended while the backend started; then that is the reason.
            Err(why) => match session::ended(&s.host, &place.container) {
                Ok(Some(ended)) => ended.why,
                _ => why,
            },
        };
        if lock(&s.held).list.stop(&self.name, Cause::Crashes) {
            self.finish(Some(failed));
        }
    }

    /// Ends the programs, removes container, gateway and network, asking the engine until it says so,
    /// and closes the books (behaviours 69a, 73, 74).
    fn finish(&self, failure: Option<String>) {
        self.server.finishing.fetch_add(1, Ordering::SeqCst);
        self.finish_now(failure);
        self.server.finishing.fetch_sub(1, Ordering::SeqCst);
    }

    fn finish_now(&self, failure: Option<String>) {
        let s = &self.server;
        let live = {
            let mut held = lock(&s.held);
            // One that the engine keeps refusing to remove is due again and again.
            if !held.ending.insert(self.name.clone()) {
                return;
            }
            held.live.remove(&self.name)
        };
        let id = self.listed_id().unwrap_or_default();
        // The project's own agents, before the container they belong to (behaviour 67i).
        s.end_agents_of(&self.name, "its workspace ended");
        if let Some(l) = &live {
            s.unpublish_all(&l.place.workspace);
            // One that may have another way out gets no time (SPEC-0387 behaviour 37).
            if self.state() != State::Stopping(Cause::Unsound) {
                let _ = session::end_programs(&s.host, &l.place.container, s.config.max_hours);
            }
            l.backend.end();
            l.leave();
        }
        let cause = match (self.state(), &failure) {
            (_, Some(why)) => why.clone(),
            (State::Stopping(cause), None) => cause_text(&cause),
            _ => "ended".into(),
        };
        for wait in AGAIN.into_iter().chain(std::iter::repeat(AGAIN[3])) {
            match private::remove(&s.host, &id) {
                Ok(()) => break,
                Err(e) => {
                    let why = format!("{cause}; it is not removed yet: {e}");
                    lock(&s.held).list.unreachable(&self.name, &why);
                    s.changed(&self.name, None);
                }
            }
            std::thread::sleep(wait);
        }
        let now = s.now();
        let mut held = lock(&s.held);
        let Held { list, books, .. } = &mut *held;
        let listed = list.listed().find(|(e, _)| e.project == self.name);
        let used = listed.map(|(e, _)| (now.saturating_sub(e.started), e.vcpus, e.memory_mib));
        let (seconds, vcpus, memory) = used.unwrap_or_default();
        let target = format!(
            "{}: {seconds} s with {vcpus} vCPU and {memory} MiB",
            self.name
        );
        // Before anybody can see that it stopped, and so before the record of a next start.
        (s.audit)("server", "container.stop", &target, &cause);
        let done = list.gone(&self.name, failure, books.even_unwritten(), now);
        books.write();
        held.ending.remove(&self.name);
        drop(held);
        s.changed(&self.name, None);
        if let Err(e) = done {
            eprintln!("ferris-idea serve: workspace {}: {e}", self.name);
        }
    }
}

/// The project as the forwarder of its backend sees it.
pub struct Forwarded(pub Arc<Project>);

/// The key of the server's own session for the open documents among those of the people, whose ids
/// are hex digits.
const DOCUMENTS: &str = "documents";

impl Forwarded {
    /// Opens the inner session `key` with the seat that `seat` makes of its opaque id.
    fn enter(
        &self,
        key: &str,
        seat: impl FnOnce(String) -> crate::inner::Seat,
    ) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
        let (place, id) = {
            let mut held = lock(&self.0.server.held);
            let live = held.live.get_mut(&self.0.name);
            let live = live.ok_or_else(|| unavailable(ferris_idea_host::workspace::STOPPED))?;
            let id = live.seats.entry(key.to_owned()).or_insert_with(random_id);
            (live.place.clone(), id.clone())
        };
        let (conn, events) = place.attach(&seat(id)).map_err(|why| {
            eprintln!("ferris-idea serve: workspace {}: {why}", place.workspace);
            unavailable(format!("{FAILED}: the workspace's backend does not answer"))
        })?;
        let entered = self.0.with_live(|live| {
            if live.place.run_dir != place.run_dir {
                return false;
            }
            // One entry per session that is still there; what it opened before ended with it.
            live.people.retain(|_, c| c.alive());
            live.opened.remove(key);
            live.people.insert(key.to_owned(), conn.clone());
            true
        });
        if entered != Some(true) {
            // It stopped, or its backend was replaced, while the session opened.
            conn.close();
            return Err(unavailable(ferris_idea_host::workspace::STOPPED));
        }
        Ok((conn, events))
    }
}

impl Workspace for Forwarded {
    fn running(&self) -> bool {
        self.0.state() == State::Running
    }

    fn gone(&self) -> Result<(), RpcError> {
        let held = lock(&self.0.server.held);
        if !held.list.may_be_there(&self.0.name) {
            return Ok(());
        }
        Err(unavailable(match held.list.state(&self.0.name) {
            State::Starting | State::Running => STARTING.to_owned(),
            State::Failed(why) => format!("{FAILED}: {why}"),
            _ => STOPPING.to_owned(),
        }))
    }

    fn start(&self, call: &Call) -> Result<(), RpcError> {
        self.0.start_for(&call.peer, &call.rights)
    }

    fn attach(
        &self,
        session: &InnerSession,
    ) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
        self.enter(&session.session, |id| crate::inner::Seat {
            id,
            rights: session.rights.clone(),
            member: session.seat,
            documents: false,
            agents: self.0.offered(),
        })
    }

    fn documents(&self) -> Result<Connection, RpcError> {
        // Nothing comes from there unasked, and what does is not read.
        let (conn, _) = self.enter(DOCUMENTS, |id| crate::inner::Seat {
            id,
            rights: vec![Right::Edit],
            member: false,
            documents: true,
            agents: Vec::new(),
        })?;
        Ok(conn)
    }

    fn root(&self) -> String {
        let held = lock(&self.0.server.held);
        let live = held.live.get(&self.0.name);
        // Without a workspace no path of an answer is one of the project.
        live.map_or("/no-workspace".into(), |l| l.place.folder.clone())
    }

    fn input(&self, rights: &[Right]) {
        let server = &self.0.server;
        let sign = Sign::Input(role_of(rights));
        lock(&server.held)
            .list
            .observe(&self.0.name, sign, server.now());
    }

    fn opened(&self, session: &str) {
        self.0
            .with_live(|live| live.opened.insert(session.to_owned()));
    }

    fn agent(&self, call: &AgentCall<'_>) -> Result<AgentWay, String> {
        self.0.agent(call)
    }

    fn dropped(&self) {
        self.0.with_live(|live| live.dropped.0 += 1);
    }
}

#[cfg(test)]
mod tests {
    use super::person_of;

    /// Behaviour 56: a person's name reaches neither the list on disk nor the container.
    #[test]
    fn a_person_goes_on_without_their_name() {
        assert_eq!(person_of("person:7f3a:Ada: Lovelace"), "person:7f3a");
        assert_eq!(person_of("device:ab12:Ada's iPad"), "device:ab12");
        assert_eq!(person_of("person:7f3a"), "person:7f3a");
        assert_eq!(person_of("owner"), "owner");
    }
}
