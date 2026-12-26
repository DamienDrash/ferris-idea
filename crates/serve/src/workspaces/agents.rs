//! The AI agents of the workspaces (`SPEC-0386` behaviours 67b to 67j): what is checked before one is made,
//! its container with a gateway and a way to the relay of its own, its start with the credential on its
//! standard input, and every end, the credential first. A container is made by `containers`' `agent`, its
//! place in `running.json` is `operations::workspace`'s, and its input and output go through the person's
//! session (`host::agent_way`).

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::net::IpAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_containers::ExecOptions;
use ferris_idea_containers::channel::{Channel, End, Errors};
use ferris_idea_containers::devcontainer::agent::{self, Asked, WORK};
use ferris_idea_containers::devcontainer::agent_run;
use ferris_idea_containers::devcontainer::guard::{Guard, Kept};
use ferris_idea_containers::devcontainer::private::{self, Private};
use ferris_idea_containers::devcontainer::session::{self, HOME, Inner};
use ferris_idea_containers::devcontainer::up::{Progress, UpError};
use ferris_idea_core::agent_host::outside::Offered;
use ferris_idea_core::agent_worktree::{OwnGit, WORKTREES_DIR, check_name};
use ferris_idea_core::beneath::Folder;
use ferris_idea_host::agent_way::{AgentCall, AgentWay};
use ferris_idea_netguard::gateway::Egress;
use ferris_idea_netguard::relay::gate;
use ferris_idea_netguard::relay::pass::{Grant, Held as Credential};
use ferris_idea_operations::activity::SuspendReason;
use ferris_idea_operations::org::AiMode;
use ferris_idea_operations::selfhost::AgentSettings;
use ferris_idea_operations::start_checks::Refusal;
use ferris_idea_operations::workspace::{AgentAsk, Cause, Sign};
use ferris_idea_session::Right;
use ferris_idea_session::hello::random_id;

use super::ai::Desk;
use super::limits::{GVISOR, MINUTE};
use super::{AGAIN, Held, NO_ENGINE, Project, Server, cause_text, isolation, lock, person_of};

/// How long the gateway's program may take until it listens.
const LISTENS: Duration = Duration::from_secs(20);
/// The longest an agent runs in hours; `workspaces.max_hours` when that is less.
const MAX_HOURS: u64 = 12;
/// Why no agent starts behind a gateway from before the relay.
const OLD_GATEWAY: &str = "the gateway's image does not know the AI relay; the server's operator must \
                           build it again from this version";

/// How far the engine is with an agent.
#[derive(Default)]
struct Works {
    /// Something of it is being made now.
    making: bool,
    /// The engine says that all of it is gone, and its books are closed.
    removed: bool,
}

/// What a running agent consists of.
struct Runs {
    container: String,
    runtime: String,
    guard: Guard,
    errors: Errors,
}

/// An agent whose container exists or may exist, known from before anything of it is made.
pub(super) struct Agent {
    id: String,
    project: String,
    /// Its definition's id.
    name: String,
    person: String,
    started: u64,
    /// Its end is the credential's.
    credential: Mutex<Option<Credential>>,
    /// The way to the relay, and the program.
    way: Mutex<Option<End>>,
    program: Mutex<Option<End>>,
    /// Why it ended; set once, before anything of it is ended.
    why: OnceLock<String>,
    runs: OnceLock<Runs>,
    /// Whether the engine is being asked about it now.
    asked: AtomicBool,
    /// Its processor time at the last figure, and when that was.
    processor: Mutex<(u64, Option<u64>)>,
    works: Mutex<Works>,
    made: Condvar,
}

/// An agent of which something may be being made, until this is dropped.
struct Making<'a>(&'a Agent);

impl Drop for Making<'_> {
    fn drop(&mut self) {
        lock(&self.0.works).making = false;
        self.0.made.notify_all();
    }
}

/// A check under way; however it ends, the next look checks again.
struct Asking(Arc<Agent>);

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.asked.store(false, Ordering::SeqCst);
    }
}

impl Agent {
    fn new(ask: &AgentAsk<'_>, now: u64) -> Self {
        Self {
            id: ask.id.to_owned(),
            project: ask.project.to_owned(),
            name: ask.agent.to_owned(),
            person: ask.person.to_owned(),
            started: now,
            credential: Mutex::default(),
            way: Mutex::default(),
            program: Mutex::default(),
            why: OnceLock::new(),
            runs: OnceLock::new(),
            asked: AtomicBool::new(false),
            processor: Mutex::new((now, Some(0))),
            works: Mutex::default(),
            made: Condvar::new(),
        }
    }

    pub(super) fn project(&self) -> &str {
        &self.project
    }

    /// Ends it for `why`, the credential first, without waiting for the engine. Only the first reason counts.
    fn close(&self, why: &str) {
        let _ = self.why.set(why.to_owned());
        drop(lock(&self.credential).take());
        for slot in [&self.way, &self.program] {
            if let Some(end) = lock(slot).take() {
                end.end();
            }
        }
    }

    /// An error with the reason when it ended already.
    fn still(&self) -> Result<(), String> {
        self.why.get().map_or(Ok(()), |why| Err(why.clone()))
    }

    /// Keeps `what` for [`Agent::close`], which looks into the slot after the reason is set. What comes too
    /// late is given back with that reason.
    fn keep<T>(&self, slot: &Mutex<Option<T>>, what: T) -> Result<(), (T, String)> {
        let mut slot = lock(slot);
        match self.still() {
            Ok(()) => {
                *slot = Some(what);
                Ok(())
            }
            Err(why) => Err((what, why)),
        }
    }

    fn keep_end(&self, slot: &Mutex<Option<End>>, end: &End) -> Result<(), String> {
        self.keep(slot, end.clone()).map_err(|(end, why)| {
            end.end();
            why
        })
    }

    /// Before each step of its start: nothing is made any more once it ended.
    fn step(&self, step: Progress) -> Result<(), UpError> {
        let mut works = lock(&self.works);
        self.still().map_err(UpError::Network)?;
        works.making |= !matches!(step, Progress::Image);
        Ok(())
    }

    /// Waits until nothing of it is being made.
    fn settled(&self) -> MutexGuard<'_, Works> {
        let mut works = lock(&self.works);
        while works.making {
            let woken = self.made.wait(works);
            works = woken.unwrap_or_else(PoisonError::into_inner);
        }
        works
    }

    /// Whether it worked in the last minute (behaviour 67j), judged from outside: a request of its credential
    /// was under way, or its container used a second of processor time beyond gVisor's own.
    fn works(&self, server: &Server, now: u64) -> bool {
        let Some(runs) = self.runs.get() else {
            return false;
        };
        let credential = lock(&self.credential);
        let asks = credential
            .as_ref()
            .is_some_and(|c| c.working(Instant::now()));
        drop(credential);
        let mut processor = lock(&self.processor);
        let (before, used) = *processor;
        let passed = now.saturating_sub(before);
        if passed < MINUTE {
            return asks;
        }
        let engine = ferris_idea_containers::devcontainer::usage::processor_ms;
        let figure = engine(&server.host, &runs.container);
        *processor = (now, figure);
        let own = if runs.runtime == "runsc" { GVISOR } else { 0 };
        let more = figure.zip(used).map(|(f, u)| f.saturating_sub(u));
        asks || more.is_some_and(|ms| (ms * MINUTE / passed).saturating_sub(own) >= 1000)
    }
}

/// Why the server ends an agent by itself.
fn ended_by(cause: &Cause) -> String {
    match cause {
        Cause::Suspend(SuspendReason::MaxRuntime) => {
            "it ran for the longest time, 12 hours or workspaces.max_hours".into()
        }
        other => cause_text(other),
    }
}

/// The variables of behaviours 67e and 67g; no value of the definition wins over one of the server.
fn variables(
    def: &AgentSettings,
    token: &str,
    (relay, gateway): (&str, IpAddr),
    place: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut env = def.env.clone();
    let mut set = |name: &str, value: &str| env.insert(name.to_owned(), value.to_owned());
    match def.provider.as_str() {
        "anthropic" => {
            set("ANTHROPIC_BASE_URL", relay);
            set("ANTHROPIC_AUTH_TOKEN", token);
        }
        "openai" => {
            set("OPENAI_BASE_URL", &format!("{relay}/v1"));
            set("OPENAI_API_KEY", token);
        }
        other => return Err(format!("ai_provider: the relay has no address for {other}")),
    }
    let gateway = gateway.to_string();
    for name in ["NO_PROXY", "no_proxy"] {
        set(name, &gateway);
    }
    set("HOME", HOME);
    set("TMPDIR", "/tmp");
    let git = Path::new(WORK).join(".git");
    let own = OwnGit {
        objects: git.join("objects"),
        dir: git,
        alternate: Path::new(place).join(".git/objects"),
    };
    for (name, value) in own.env() {
        set(&name, &value.to_string_lossy());
    }
    Ok(env)
}

fn hosts(def: &AgentSettings) -> Vec<Egress> {
    let one = |e: &ferris_idea_operations::selfhost::Egress| Egress {
        host: e.host.clone(),
        port: e.port,
    };
    def.hosts.iter().map(one).collect()
}

impl Server {
    /// Ends `agent` for `why`; container, gateway, network and volume go in a thread.
    pub(super) fn end_agent(self: &Arc<Self>, agent: &Arc<Agent>, why: &str) {
        agent.close(why);
        let (me, agent) = (Arc::clone(self), Arc::clone(agent));
        std::thread::spawn(move || me.remove_agent(&agent));
    }

    /// [`Self::end_agent`] for the agent that `operations` names, if it is there still.
    pub(super) fn agent_due(self: &Arc<Self>, id: &str, cause: &Cause) {
        let agent = lock(&self.held).agents.get(id).cloned();
        if let Some(agent) = agent {
            self.end_agent(&agent, &ended_by(cause));
        }
    }

    /// Ends all agents of `project` and waits until the engine says that they are gone.
    pub(super) fn end_agents_of(&self, project: &str, why: &str) {
        let all: Vec<_> = {
            let held = lock(&self.held);
            let own = held.agents.values().filter(|a| a.project == project);
            own.cloned().collect()
        };
        // Every credential before the first removal.
        all.iter().for_each(|a| a.close(why));
        all.iter().for_each(|a| self.remove_agent(a));
    }

    /// Removes everything of an agent that was closed, asking the engine until it says so, and closes its
    /// books. Whoever calls it later or at the same time waits for the same end.
    fn remove_agent(&self, agent: &Agent) {
        if lock(&agent.works).making {
            // Its start fails at its next step, and what that left goes below.
            let _ = private::remove(&self.host, &agent.id);
        }
        let mut works = agent.settled();
        if works.removed {
            return;
        }
        for wait in AGAIN.into_iter().chain(std::iter::repeat(AGAIN[3])) {
            match private::remove(&self.host, &agent.id) {
                Ok(()) => break,
                Err(e) => eprintln!(
                    "ferris-idea serve: agent {} of {} is not removed yet: {e}",
                    agent.id, agent.project
                ),
            }
            std::thread::sleep(wait);
        }
        works.removed = true;
        let now = self.now();
        let done = {
            let mut held = lock(&self.held);
            let Held {
                list,
                books,
                agents,
                ..
            } = &mut *held;
            agents.remove(&agent.id);
            let done = list.agent_gone(&agent.id, books.even_unwritten(), now);
            books.write();
            done
        };
        drop(works);
        // Its own words: for the operator's log, and never a record.
        let said = agent
            .runs
            .get()
            .map(|r| r.errors.tail())
            .unwrap_or_default();
        if !said.is_empty() {
            eprintln!("ferris-idea serve: agent {} said last: {said:?}", agent.id);
        }
        let target = format!(
            "{}: {} {}, {} s",
            agent.project,
            agent.name,
            agent.id,
            now.saturating_sub(agent.started)
        );
        let why = agent.why.get().map_or("ended", String::as_str);
        (self.audit)("server", "agent.end", &target, why);
        if let Err(e) = done {
            eprintln!("ferris-idea serve: agent {}: {e}", agent.id);
        }
    }

    /// One look at every running agent: whether it works, whether it is as its start made it, and whether
    /// its way to the relay is open.
    pub(super) fn look_at_agents(self: &Arc<Self>, now: u64) {
        let all: Vec<_> = lock(&self.held).agents.values().cloned().collect();
        for agent in all {
            if agent.works(self, now) {
                let mut held = lock(&self.held);
                held.list.observe(&agent.project, Sign::Agent, now);
            }
            if agent.runs.get().is_none() || agent.asked.swap(true, Ordering::SeqCst) {
                continue;
            }
            let me = Arc::clone(self);
            std::thread::spawn(move || me.check_agent(&Asking(agent).0));
        }
    }

    fn check_agent(self: &Arc<Self>, agent: &Arc<Agent>) {
        let Some(runs) = agent.runs.get() else {
            return;
        };
        match runs.guard.keep() {
            Ok(Kept::Sound) => {}
            Ok(Kept::StartedAgain) => {
                let target = format!("{}: {} {}", agent.project, agent.name, agent.id);
                let outcome = "it had ended and was started again";
                (self.audit)("server", "agent.gateway", &target, outcome);
            }
            Err(why) => {
                if agent.still().is_ok() {
                    eprintln!("ferris-idea serve: agent {}: {why}", agent.id);
                    self.end_agent(agent, "it is not as its start made it any more");
                }
                return;
            }
        }
        if agent.still().is_ok()
            && lock(&agent.way).is_none()
            && let Err(why) = self.open_way(agent, &runs.guard)
        {
            // The next look tries again.
            eprintln!("ferris-idea serve: agent {}: {why}", agent.id);
        }
    }

    /// Opens the agent's way to the relay (behaviours 67f, 68a) and answers the gateway's address once its
    /// program takes connections. A thread of its own carries it until it ends.
    fn open_way(self: &Arc<Self>, agent: &Arc<Agent>, guard: &Guard) -> Result<IpAddr, String> {
        let desk = self.relay.get().ok_or("this server has no AI relay")?;
        let (channel, at) = guard.relay().map_err(|e| {
            eprintln!("ferris-idea serve: agent {}: the AI relay: {e}", agent.id);
            "its way to the AI relay does not open"
        })?;
        let Channel {
            reader,
            writer,
            end,
            ..
        } = channel;
        agent.keep_end(&agent.way, &end)?;
        let (tx, listens) = mpsc::channel();
        let (relay, of, carried) = (Arc::clone(&desk.relay), Arc::clone(agent), end.clone());
        std::thread::spawn(move || {
            let told = tx.clone();
            let ready = move || {
                let _ = told.send(Ok(()));
            };
            let done = gate::attend(&relay, &of.id, reader, writer, ready);
            carried.end();
            lock(&of.way).take();
            let old = done.is_err_and(|e| e.kind() == ErrorKind::Unsupported);
            let _ = tx.send(Err(if old {
                OLD_GATEWAY
            } else {
                "its way to the AI relay ended"
            }));
        });
        let answer = listens.recv_timeout(LISTENS);
        answer
            .unwrap_or(Err("its gateway does not take AI requests"))
            .map_err(|why| {
                end.end();
                why.to_owned()
            })?;
        Ok(at)
    }
}

impl Project {
    /// What a workspace knows of the server's agents: nothing when AI is off.
    pub(super) fn offered(&self) -> Vec<Offered> {
        let all = self.server.relay.get().map(|_| &self.server.config.agents);
        let one = |a: &AgentSettings| Offered {
            id: a.id.clone(),
            name: a.name.clone(),
        };
        all.into_iter().flatten().map(one).collect()
    }

    /// Starts the agent that `call` names (behaviours 67b to 67g). Blocks until its program was started.
    pub(super) fn agent(self: &Arc<Self>, call: &AgentCall<'_>) -> Result<AgentWay, String> {
        let s = &self.server;
        let backend = call.session.backend_now();
        let backend = backend.ok_or("the person's session ended")?;
        let peer = backend.session_peer(call.session.id());
        let def = s.config.agents.iter().find(|a| a.id == call.agent);
        // No other word of the caller goes into a record.
        let named = def.map_or("an agent the server's file does not define", |d| {
            d.id.as_str()
        });
        let target = format!("{}: {named}", self.name);
        let refused = |why: String| {
            (s.audit)(&peer, "agent.start", &target, &format!("refused: {why}"));
            why
        };
        let rights = backend.session_rights(call.session.id());
        let guest = backend
            .room_seat(call.session.id())
            .is_some_and(|seat| seat.guest);
        let may = !guest && rights.contains(&Right::Agents) && rights.contains(&Right::Run);
        let (desk, def) = self.may_start(&peer, may, def).map_err(refused)?;
        let (agent, place) = self.place_for(&peer, def).map_err(refused)?;
        let checked = self.can_be_made(call.worktree).and_then(|()| {
            let asked = (s.audit)(&peer, "agent.start", &target, "asked");
            asked
                .then_some(())
                .ok_or_else(|| Refusal::Audit.to_string())
        });
        if let Err(why) = checked {
            // Nothing of it was made. Whoever ended its workspace meanwhile finds nothing on the engine.
            let mut held = lock(&s.held);
            held.agents.remove(&agent.id);
            let _ = held.list.agent_gone(&agent.id, None, s.now());
            drop(held);
            return Err(refused(why));
        }
        let made = self.make_agent(&agent, def, call.worktree, &place, desk);
        let started = made.and_then(|channel| {
            let runs = agent.runs.get();
            let details = format!(
                "{}: {} {}, image {}, runtime {}, provider {}, {} hosts",
                self.name,
                def.id,
                agent.id,
                def.image,
                runs.map_or("none", |r| r.runtime.as_str()),
                def.provider,
                def.hosts.len()
            );
            // A start that cannot be recorded does not run (behaviour 73).
            if (s.audit)(&peer, "agent.start", &details, "started") {
                Ok(channel)
            } else {
                Err(Refusal::Audit.to_string())
            }
        });
        let channel = started.map_err(|why| {
            // Whatever broke off because it ended: the reason of the end says more.
            let why = agent.still().err().unwrap_or(why);
            (s.audit)(&peer, "agent.start", &target, &format!("failed: {why}"));
            s.end_agent(&agent, &why);
            why
        })?;
        let (server, ends, of) = (Arc::clone(s), Arc::clone(&agent), agent);
        Ok(AgentWay {
            reader: Box::new(channel.reader),
            writer: Box::new(channel.writer),
            end: Arc::new(move |why| server.end_agent(&ends, why)),
            why: Box::new(move || of.why.get().cloned().unwrap_or_default()),
        })
    }

    /// Whether AI is on, the person may, the agent is defined and a key is there: the first half of
    /// behaviour 67c.
    fn may_start<'a>(
        &'a self,
        peer: &str,
        may: bool,
        def: Option<&'a AgentSettings>,
    ) -> Result<(&'a Desk, &'a AgentSettings), String> {
        let config = &self.server.config;
        let desk = self.ai().map_err(|e| e.message)?;
        let person = person_of(peer);
        if !(may && (desk.may)(person)) {
            return Err(
                "an AI agent needs the rights agents and run, and no guest has them".into(),
            );
        }
        let def = def.ok_or_else(|| -> String {
            if config.agents.is_empty() {
                return "this server has no AI agent; its operator defines one with [[agents]]"
                    .into();
            }
            "the server's file defines no such agent".into()
        })?;
        let provider = &def.provider;
        if !config.organisation.ai_providers.contains(provider) {
            return Err("ai_provider: its provider is not in organisation.ai_providers".into());
        }
        let own = desk.relay.keys_of(person);
        if config.organisation.ai == AiMode::OwnKey && !own.contains(&provider.as_str()) {
            return Err(format!(
                "ai_key: hand over your key for {provider} first, under AI on the project's page"
            ));
        }
        Ok((desk, def))
    }

    /// Takes the agent's place in the list, and answers where the workspace has the project.
    fn place_for(&self, peer: &str, def: &AgentSettings) -> Result<(Arc<Agent>, String), String> {
        let s = &self.server;
        let (id, now) = (random_id(), s.now());
        let mut held = lock(&s.held);
        let Held {
            list,
            books,
            live,
            agents,
            closing,
            ..
        } = &mut *held;
        if *closing {
            return Err("the server ends".into());
        }
        let ask = AgentAsk {
            project: &self.name,
            person: person_of(peer),
            id: &id,
            agent: &def.id,
            vcpus: def.vcpus,
            memory_mib: def.memory_mib,
        };
        let place = live.get(&self.name).map(|l| l.place.folder.clone());
        let place = place.ok_or("the workspace does not run")?;
        books.begin(now);
        let agent = Arc::new(Agent::new(&ask, now));
        list.agent_start(ask, books.meter(), now)
            .map_err(|e| e.to_string())?;
        agents.insert(id, Arc::clone(&agent));
        Ok((agent, place))
    }

    /// The second half of behaviour 67c, without the record.
    fn can_be_made(&self, worktree: &str) -> Result<(), String> {
        let s = &self.server;
        if session::free_space(&s.config.data_dir) < Some(s.spare.load(Ordering::Relaxed)) {
            return Err(cause_text(&Cause::Disk));
        }
        if s.host.info().is_err() {
            return Err(NO_ENGINE.into());
        }
        // Not a file or a link: then the repository is elsewhere, and the agent could not read it.
        let git = std::fs::symlink_metadata(self.folder.join(".git"));
        if !git.is_ok_and(|m| m.is_dir()) {
            return Err(
                "an agent on a server works in a Git worktree, and the project folder does not \
                 hold a Git repository itself"
                    .into(),
            );
        }
        check_name(worktree)?;
        Folder::root(&self.folder)
            .and_then(|f| f.below(&Path::new(WORKTREES_DIR).join(worktree)))
            .map(|_| ())
            .map_err(|_| "the agent's worktree is no folder of the project".into())
    }

    /// Makes the container, opens the way to the relay and starts the program with its credential.
    fn make_agent(
        &self,
        agent: &Arc<Agent>,
        def: &AgentSettings,
        worktree: &str,
        place: &str,
        desk: &Desk,
    ) -> Result<Channel, String> {
        let s = &self.server;
        let c = &s.config;
        let text = |e: UpError| e.to_string();
        let size = |n: u64| u32::try_from(n).map_err(|_| "its size is out of range".to_owned());
        let inner = Inner {
            backend: s.build.clone().ok_or("this server starts no workspaces")?,
            server: s.id.clone(),
            owner: s.owner.ok_or("the server's user is not known")?,
            vcpus: size(def.vcpus)?,
            memory_mib: def.memory_mib,
            max_hours: size(c.max_hours.min(MAX_HOURS))?,
        };
        let gateway = c.gateway_image.as_deref();
        let private = Private::for_agent(&agent.id, hosts(def), gateway, inner).map_err(text)?;
        let asked = Asked {
            image: def.image.clone(),
            project: self.folder.clone(),
            place: place.to_owned(),
            worktree: worktree.to_owned(),
        };
        let making = Making(agent);
        let made = agent::start(&s.host, &private, &asked, isolation(c), &|p| agent.step(p));
        drop(making);
        let made = made.map_err(text)?;
        let gateway = gateway.unwrap_or_default();
        let guard = Guard::new(
            s.host.clone(),
            &agent.id,
            &made.container,
            hosts(def),
            gateway,
        );
        let guard = guard.map_err(text)?.for_agent();
        // After its checks and before the program (behaviour 67f).
        let at = s.open_way(agent, &guard)?;
        let (alive, may) = (Arc::downgrade(agent), Arc::clone(&desk.may));
        let person = agent.person.clone();
        let credential = desk.relay.issue(Grant {
            person: agent.person.clone(),
            project: self.name.clone(),
            workspace: agent.id.clone(),
            provider: def.provider.clone(),
            alive: Arc::new(move || {
                alive.upgrade().is_some_and(|a| a.still().is_ok()) && may(&person)
            }),
        });
        let credential = credential.map_err(|e| e.to_string())?;
        let relay = gate::address(at, &def.provider);
        let env = variables(def, credential.token(), (&relay, at), place)?;
        let line = agent_run::line(&env).ok_or("its variables are longer than 64 KiB")?;
        agent
            .keep(&agent.credential, credential)
            .map_err(|(_, why)| why)?;
        let command = agent_run::command(&def.command_with(&relay));
        let options = ExecOptions {
            workdir: Some("/".into()),
            env: Vec::new(),
            user: Some(made.user),
        };
        let channel = s
            .host
            .channel(&made.container, &agent.id, &command, &options);
        let mut channel = channel.map_err(|e| e.to_string())?;
        agent.keep_end(&agent.program, &channel.end)?;
        let told = channel.writer.write_all(&line);
        told.and_then(|()| channel.writer.flush())
            .map_err(|_| "its program does not start")?;
        let _ = agent.runs.set(Runs {
            container: made.container,
            runtime: made.runtime,
            guard,
            errors: channel.errors.clone(),
        });
        Ok(channel)
    }
}

#[cfg(test)]
mod tests {
    use ferris_idea_containers::fake;
    use ferris_idea_netguard::relay::pass::Passes;

    use super::*;

    fn agent() -> Arc<Agent> {
        let ask = AgentAsk {
            project: "shop",
            person: "device:Ada",
            id: "a1",
            agent: "imitated",
            vcpus: 1,
            memory_mib: 1024,
        };
        Arc::new(Agent::new(&ask, 0))
    }

    /// Behaviour 67i: when the program and the way to the relay end, the credential is gone already, and what
    /// comes later is refused with the first reason.
    #[test]
    fn the_credential_ends_first() {
        let (agent, held) = (agent(), Arc::new(()));
        let watched = Arc::downgrade(&held);
        let grant = Grant {
            person: "device:Ada".into(),
            project: "shop".into(),
            workspace: "a1".into(),
            provider: "anthropic".into(),
            alive: Arc::new(move || Arc::strong_count(&held) > 0),
        };
        let credential = Passes::default().issue(grant, Instant::now()).unwrap();
        let kept = agent.keep(&agent.credential, credential);
        assert!(kept.is_ok() && watched.upgrade().is_some());
        let seen: Arc<Mutex<Vec<bool>>> = Arc::default();
        let end = |of: &Arc<Mutex<Vec<bool>>>| {
            let (seen, watched) = (Arc::clone(of), watched.clone());
            fake::end(move || lock(&seen).push(watched.upgrade().is_none()))
        };
        agent.keep_end(&agent.way, &end(&seen)).unwrap();
        agent.keep_end(&agent.program, &end(&seen)).unwrap();
        agent.close("signed out");
        agent.close("later");
        assert_eq!(*lock(&seen), [true, true]);
        let late: Arc<Mutex<Vec<bool>>> = Arc::default();
        let said = agent.keep_end(&agent.program, &end(&late));
        assert_eq!(said, Err("signed out".to_owned()));
        assert_eq!(lock(&late).len(), 1, "what comes too late ends at once");
    }

    /// Behaviour 67i: after its end nothing more is made, and its removal waits for what is being made.
    #[test]
    fn an_end_waits_for_what_is_being_made() {
        let ended = agent();
        ended.close("signed out");
        let said = ended.step(Progress::Network).unwrap_err();
        assert!(said.to_string().contains("signed out"), "{said}");
        assert!(!lock(&ended.works).making);

        let agent = agent();
        agent.step(Progress::Image).unwrap();
        assert!(!lock(&agent.works).making, "nothing is on the engine yet");
        agent.step(Progress::Network).unwrap();
        let (tx, settled) = mpsc::channel();
        let of = Arc::clone(&agent);
        let waits = std::thread::spawn(move || {
            drop(of.settled());
            tx.send(()).unwrap();
        });
        let early = settled.recv_timeout(Duration::from_millis(200));
        assert!(early.is_err(), "it is being made still");
        drop(Making(&agent));
        settled.recv_timeout(Duration::from_secs(20)).unwrap();
        waits.join().unwrap();
    }
}
