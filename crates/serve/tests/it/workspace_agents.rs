//! `SPEC-0386` AK-35 (behaviours 67c to 67j) and AK-30 (68a, 68g, 68h): the server starts an AI agent beside a
//! person's workspace, gives it a credential of its own over its standard input only, and leaves nothing of it.
//! On the fake engine, whose programs run here: an agent that answers what it reads, and a gateway whose
//! input and output are the test's. No provider is asked.

use std::cell::Cell;
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;

use ferris_idea_containers::devcontainer::session::BACKEND;
use ferris_idea_host::agent_way::{AgentCall, AgentWay};
use ferris_idea_host::workspace::Workspace;
use ferris_idea_netguard::relay::channel::Opener;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::workspaces::{Forwarded, Program, Server, rights};
use ferris_idea_session::{
    Backend, BackendConfig, Call, ClientSession, Peer, Right, WorkspaceSet, in_process,
};
use serde_json::{Value, json};

use crate::workspace_ai::{Ai, KEY, NEW, OLD, ai, more};
use crate::workspace_served::{serve, session};
use crate::workspace_start::{RUNNER, WAIT, clock, selfhost_of};

const TREE: &str = ".ferris-idea/worktrees/imitated-1";

/// The operator's definition, which ends the file.
pub(crate) fn defined() -> String {
    format!(
        "[[agents]]\nid = \"imitated\"\nimage = \"ghcr.io/acme/agent@sha256:{}\"\n\
         command = [\"/usr/bin/agent\", \"--at={{relay}}\"]\nprovider = \"anthropic\"\n\
         env = {{ LANG = \"C.UTF-8\" }}\n",
        "c".repeat(64)
    )
}

pub(crate) struct Agents {
    pub(crate) a: Ai,
    pub(crate) set: WorkspaceSet,
    /// The ways to the agents that were started.
    ways: Arc<Mutex<Vec<AgentWay>>>,
    /// Holds the people who ask; the inner agent host's part is the test's.
    pub(crate) asks: Backend,
    /// How many agents were seen to be gone.
    ended: Cell<usize>,
}

/// What `work` gives, or a failure that says `what` did not happen: a rule that no longer ends something turns
/// its test red and does not hang it.
pub(crate) fn within<T: Send + 'static>(
    what: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (tx, done) = mpsc::channel();
    std::thread::spawn(move || tx.send(work()));
    let done = done.recv_timeout(WAIT);
    done.unwrap_or_else(|e| panic!("not within {} s: {what} ({e})", WAIT.as_secs()))
}

pub(crate) fn person(asks: &Backend, name: &str, rights: Vec<Right>) -> ClientSession {
    let (window, server) = in_process();
    let peer = Peer {
        name: format!("device:{name}:{name}"),
        rights,
    };
    let b = asks.clone();
    std::thread::spawn(move || b.serve_as(server, peer));
    ClientSession::open(window, "", "t", "h", None).unwrap()
}

pub(crate) fn start(who: &ClientSession, agent: &str, worktree: &str) -> String {
    let ask = json!({"agent": agent, "worktree": worktree});
    let said = who.call("test.agent", ask).unwrap();
    said.as_str().unwrap().to_owned()
}

/// Everything ready for a start by Ada, whose workspace runs: her key, a repository and the agent's worktree.
fn agents(gateway: &str) -> Agents {
    agents_of(ai(gateway))
}

pub(crate) fn agents_of(a: Ai) -> Agents {
    std::fs::create_dir_all(a.folder.join(TREE)).unwrap();
    std::fs::create_dir_all(a.folder.join(".git/objects")).unwrap();
    let program = format!(
        "#!/bin/sh\nif [ \"$1\" = agent-run ]; then\n  d=$(dirname \"$0\")\n  echo \"$*\" > \"$d/said\"\n  \
         IFS= read -r line\n  printf '%s\\n' \"$line\" > \"$d/line\"\n  exec cat\nfi\nexec {} \"$@\"\n",
        env!("CARGO_BIN_EXE_ferris-idea-serve")
    );
    let file = a.root.join("backend");
    std::fs::write(&file, program).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
    a.s.engine.run_locally(BACKEND, file.to_str().unwrap());
    let set = serve(&a.s, &a.folder);
    a.s.run();

    let ways: Arc<Mutex<Vec<AgentWay>>> = Arc::default();
    let asks = Backend::new(BackendConfig {
        rights: Right::ALL.to_vec(),
        // A device names no project: it gets the one folder the backend serves (`SPEC-0326` behaviour 14).
        folder: Some(a.folder.clone()),
        ..BackendConfig::default()
    });
    let (kept, at) = (Arc::clone(&ways), Forwarded(Arc::clone(&a.s.project)));
    let ask = move |call: &Call| {
        let made = at.agent(&AgentCall {
            session: &call.session,
            agent: call.params["agent"].as_str().unwrap(),
            worktree: call.params["worktree"].as_str().unwrap(),
        });
        Ok(match made {
            Ok(way) => {
                kept.lock().unwrap().push(way);
                json!("started")
            }
            Err(why) => json!(why),
        })
    };
    asks.register("test", "test.agent", Right::View, Arc::new(ask));
    Agents {
        a,
        set,
        ways,
        asks,
        ended: Cell::new(0),
    }
}

impl Agents {
    fn key(&self, name: &str) {
        let role = ferris_idea_operations::org::Role::Runner;
        let who = session(&self.set, &self.a.folder, name, role);
        let give = json!({"provider": "anthropic", "key": KEY});
        who.call("ai.key", give).unwrap();
    }

    pub(crate) fn ada(&self) -> ClientSession {
        self.key("Ada");
        let runner = rights(ferris_idea_operations::org::Role::Runner);
        person(&self.asks, "Ada", runner)
    }

    /// Starts the agent for `who`; answers the way to it and the gateway's end of its way to the relay.
    pub(crate) fn started(&self, who: &ClientSession) -> (AgentWay, Arc<Opener>, JoinHandle<()>) {
        // What the agent before this one got.
        let _ = std::fs::remove_file(self.a.root.join("line"));
        let gateway = gateway(&self.a.root);
        assert_eq!(start(who, "imitated", "imitated-1"), "started");
        let (opener, ended) = within("the gateway's program runs", move || {
            gateway.join().unwrap()
        });
        (self.ways.lock().unwrap().pop().unwrap(), opener, ended)
    }

    pub(crate) fn gone(&self) {
        let engine = &self.a.s.engine;
        self.a.until("the agent is gone", || {
            engine.volumes_made().is_empty() && !self.a.s.list().contains("imitated")
        });
        // The end is recorded after it (behaviour 73), once for each agent.
        let n = self.ended.get() + 1;
        self.ended.set(n);
        let recorded = || self.a.log().matches("server | agent.end | ").count();
        self.a.until("its end is recorded", || recorded() >= n);
        assert_eq!(recorded(), n, "{}", self.a.log());
    }

    /// The variables of the agent, once its program has read them.
    pub(crate) fn line(&self) -> Value {
        let read = || std::fs::read_to_string(self.a.root.join("line")).unwrap_or_default();
        self.a
            .until("the agent has its line", || read().ends_with('\n'));
        serde_json::from_str(&read()).unwrap()
    }
}

/// New pipes for the gateway program that starts next: the one before may still read from its own, and would
/// take what this one is to say.
fn new_pipes(root: &Path) {
    let pipes = ["up", "down"].map(|p| root.join(p));
    for p in &pipes {
        std::fs::remove_file(p).unwrap();
    }
    let made = std::process::Command::new("mkfifo").args(&pipes).status();
    assert!(made.unwrap().success());
}

/// Opens the gateway program's pipes, which waits for the program.
fn pipes(root: &Path) -> (File, File) {
    let up = File::options().write(true).open(root.join("up")).unwrap();
    (up, File::open(root.join("down")).unwrap())
}

/// Opens the gateway program's pipes and says that it listens.
fn gateway(root: &Path) -> JoinHandle<(Arc<Opener>, JoinHandle<()>)> {
    new_pipes(root);
    let root = root.to_owned();
    std::thread::spawn(move || {
        let (mut up, down) = pipes(&root);
        up.write_all(b"relay\n").unwrap();
        let opener = Arc::new(Opener::new(up));
        let reads = Arc::clone(&opener);
        let ended = std::thread::spawn(move || {
            let _ = reads.read(down);
        });
        (opener, ended)
    })
}

/// The agent's output ends, and so does its gateway's way to the relay.
fn all_ends(mut reader: Box<dyn Read + Send>, gateway: JoinHandle<()>) {
    within("the agent's output ends", move || {
        let _ = reader.read_to_end(&mut Vec::new());
    });
    within("the way to the relay ends", move || gateway.join().unwrap());
}

/// What the relay answers to a request with `token` that comes over `way`.
fn asked(way: &Opener, token: &str) -> String {
    let ask = format!("GET /anthropic/v1/models HTTP/1.1\r\nHost: x\r\nx-api-key: {token}\r\n\r\n");
    answered(way, &ask)
}

/// What the relay answers to `request` that comes over `way`.
pub(crate) fn answered(way: &Opener, request: &str) -> String {
    let mut wire = way.open().unwrap().unwrap();
    wire.write_all(request.as_bytes()).unwrap();
    within("the relay answers and closes", move || {
        let mut answer = String::new();
        wire.read_to_string(&mut answer).unwrap();
        answer
    })
}

/// The agent runs beside the workspace: its variables come over its input, its credential works on its own
/// way, neither it nor the key is in a request to the engine, the list or a record, and at its end nothing is
/// left. What a program sends without a credential is counted and not written one by one.
#[test]
fn an_agent_starts_with_a_credential_and_leaves_nothing() {
    let t = agents(NEW);
    let ada = t.ada();
    let (mut way, relay, ended) = t.started(&ada);
    let engine = &t.a.s.engine;

    // The program reads its line first, and only then what the person's side says.
    way.writer.write_all(b"hello agent\n").unwrap();
    way.writer.flush().unwrap();
    let mut reader = way.reader;
    let (said, reader) = within("the agent answers", move || {
        let mut said = [0u8; 12];
        reader.read_exact(&mut said).unwrap();
        (said, reader)
    });
    assert_eq!(&said, b"hello agent\n");
    let line = t.line();
    let env = &line["env"];
    let at = env["ANTHROPIC_BASE_URL"].as_str().unwrap();
    assert!(
        at.starts_with("http://172.") && at.ends_with(":3129/anthropic"),
        "{at}"
    );
    let token = env["ANTHROPIC_AUTH_TOKEN"].as_str().unwrap();
    assert!(token.starts_with("fai_") && token.len() == 36, "{token}");
    let objects = t.a.folder.join(".git/objects").display().to_string();
    for (name, value) in [
        ("LANG", "C.UTF-8"),
        ("HOME", "/home/ferris-idea"),
        ("GIT_OBJECT_DIRECTORY", "/agent/work/.git/objects"),
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects.as_str()),
    ] {
        assert_eq!(env[name], value, "{name}");
    }
    let command = std::fs::read_to_string(t.a.root.join("said")).unwrap();
    assert_eq!(command, format!("agent-run -- /usr/bin/agent --at={at}\n"));

    // Past the relay's checks: only the provider is out of reach here.
    let own = asked(&relay, token);
    assert!(
        own.starts_with("HTTP/1.1 502 ") && own.contains("ai_relay: "),
        "{own}"
    );
    for _ in 0..3 {
        let foreign = asked(&relay, "fai_0");
        assert!(foreign.starts_with("HTTP/1.1 401 "), "{foreign}");
        assert!(foreign.contains("ai_token: "), "{foreign}");
    }
    let log = t.a.log();
    assert_eq!(
        log.matches("| ai.request | shop: agent ").count(),
        1,
        "{log}"
    );
    let counted = || {
        let log = t.a.log();
        let lines = log.lines();
        let lines = lines.filter_map(|l| l.split("container.dropped | shop | ").nth(1));
        let numbers = lines.map(|l| l.split(' ').next().unwrap().parse::<u32>().unwrap());
        numbers.sum::<u32>()
    };
    t.a.until("counted", || {
        t.a.s.ahead.fetch_add(61, Ordering::SeqCst);
        t.a.s.server.look();
        counted() >= 3
    });
    assert_eq!(counted(), 3);

    let everything = format!(
        "{}\n{}\n{}",
        engine.bodies().join("\n"),
        t.a.s.list(),
        t.a.log()
    );
    assert!(everything.contains("imitated") && !everything.contains(token));
    assert!(!everything.contains(KEY));

    (way.end)("its program ended");
    all_ends(reader, ended);
    t.gone();
    assert_eq!((way.why)(), "its program ended");
    assert_eq!(
        t.a.s.project.state(),
        State::Running,
        "its workspace goes on"
    );
}

/// Behaviour 67c: each reason refuses before anything is made, is recorded, and takes no place.
#[test]
fn a_start_is_refused_with_its_reason_and_makes_nothing() {
    let t = agents(NEW);
    let a = &t.a;
    let before = a.s.engine.created().len();
    let refuses = |who: &ClientSession, agent: &str, tree: &str, why: &str| {
        let said = start(who, agent, tree);
        assert!(said.contains(why), "{said:?} is not {why:?}");
        let last = a.s.records.lock().unwrap().last().cloned().unwrap();
        assert!(last.contains("| agent.start | shop: "), "{last}");
        assert!(last.contains("| refused: ") && last.contains(why), "{last}");
        assert!(!a.s.list().contains("imitated"), "{why}");
        assert_eq!(a.s.engine.created().len(), before, "{why}");
        assert!(a.s.engine.volumes_made().is_empty(), "{why}");
    };
    let runner = rights(ferris_idea_operations::org::Role::Runner);
    let ada = person(&t.asks, "Ada", runner.clone());
    refuses(
        &ada,
        "imitated",
        "imitated-1",
        "hand over your key for anthropic",
    );
    let ada = t.ada();
    for lost in [Right::Agents, Right::Run] {
        let less = runner.iter().copied().filter(|r| *r != lost).collect();
        let less = person(&t.asks, "Ada", less);
        refuses(
            &less,
            "imitated",
            "imitated-1",
            "needs the rights agents and run",
        );
    }
    let eve = person(&t.asks, "Eve", runner);
    refuses(
        &eve,
        "imitated",
        "imitated-1",
        "needs the rights agents and run",
    );
    refuses(&ada, "other", "imitated-1", "defines no such agent");
    for tree in ["none", "../../..", "", "a/b"] {
        let said = start(&ada, "imitated", tree);
        assert_ne!(said, "started", "{tree:?}");
        assert!(!a.s.list().contains("imitated"), "{tree:?}");
    }
    let link = a.folder.join(".ferris-idea/worktrees/link-1");
    std::os::unix::fs::symlink("/usr", link).unwrap();
    refuses(&ada, "imitated", "link-1", "no folder of the project");
    let git = a.folder.join(".git");
    std::fs::rename(&git, a.folder.join("away")).unwrap();
    refuses(
        &ada,
        "imitated",
        "imitated-1",
        "does not hold a Git repository itself",
    );
    std::fs::write(&git, "gitdir: away").unwrap();
    refuses(
        &ada,
        "imitated",
        "imitated-1",
        "does not hold a Git repository itself",
    );
    std::fs::remove_file(&git).unwrap();
    std::fs::rename(a.folder.join("away"), &git).unwrap();
    a.s.server.keep_free(u64::MAX);
    refuses(&ada, "imitated", "imitated-1", "are free on the disk");
    a.s.server.keep_free(0);
    a.s.written.store(false, Ordering::SeqCst);
    refuses(&ada, "imitated", "imitated-1", "audit");
    a.s.written.store(true, Ordering::SeqCst);

    // The counterpart: nothing of the above stays.
    let (way, ..) = t.started(&ada);
    (way.end)("enough");
    t.gone();
}

/// Behaviour 67i: an agent whose requests cannot be recorded and one that ran for 12 hours end alone, and the
/// end of the workspace ends its agent first.
#[test]
fn every_end_of_the_server_takes_the_whole_agent() {
    let t = agents(NEW);
    let ada = t.ada();
    let ends = |why: &str, end: &dyn Fn(&Opener)| {
        let (way, relay, ended) = t.started(&ada);
        end(&relay);
        all_ends(way.reader, ended);
        t.a.until(why, || (way.why)().contains(why));
        t.gone();
    };
    ends("its requests cannot be recorded", &|relay| {
        let line = t.line();
        let token = line["env"]["ANTHROPIC_AUTH_TOKEN"]
            .as_str()
            .unwrap()
            .to_owned();
        t.a.s.written.store(false, Ordering::SeqCst);
        // The agent ends before it is answered (behaviour 68h), so its connection may just break.
        let ask =
            format!("GET /anthropic/v1/models HTTP/1.1\r\nHost: x\r\nx-api-key: {token}\r\n\r\n");
        let mut wire = relay.open().unwrap().unwrap();
        wire.write_all(ask.as_bytes()).unwrap();
        within("the connection ends", move || {
            let _ = wire.read_to_end(&mut Vec::new());
        });
    });
    t.a.s.written.store(true, Ordering::SeqCst);
    ends("it ran for the longest time", &|_| {
        t.a.s.ahead.fetch_add(12 * 3600, Ordering::SeqCst);
        // Somebody works, so the workspace itself does not end as idle.
        Forwarded(Arc::clone(&t.a.s.project)).input(&RUNNER);
        t.a.s.server.look();
    });
    assert_eq!(t.a.s.project.state(), State::Running);
    ends("its workspace ended", &|_| {
        t.a.s
            .project
            .stop(ferris_idea_operations::workspace::Cause::Shutdown);
    });
    t.a.s.until("stopped", |s| *s == State::Stopped);
    let recorded = || t.a.log().contains("| container.stop | ");
    t.a.until("its stop is recorded", recorded);
    let log = t.a.log();
    let at = |what: &str| log.rfind(what).unwrap_or_else(|| panic!("{what}: {log}"));
    assert!(at("| agent.end | ") < at("| container.stop | "), "{log}");
    t.a.s.nothing_left();
}

/// Behaviours 67i, 73: a start that cannot be recorded does not run, and one whose workspace ends meanwhile
/// says so; nothing of either stays.
#[test]
fn a_start_that_breaks_off_leaves_nothing() {
    let t = agents(NEW);
    let ada = t.ada();
    let written = Arc::clone(&t.a.s.written);
    let root = t.a.root.clone();
    let unwritten = std::thread::spawn(move || {
        // The gateway's program runs: the question was recorded, the start is not yet.
        let (mut up, down) = pipes(&root);
        written.store(false, Ordering::SeqCst);
        up.write_all(b"relay\n").unwrap();
        (up, down)
    });
    let said = start(&ada, "imitated", "imitated-1");
    assert!(said.contains("audit"), "{said}");
    drop(within("the gateway's program ran", move || {
        unwritten.join().unwrap()
    }));
    t.a.s.written.store(true, Ordering::SeqCst);
    t.gone();
    assert!(t.ways.lock().unwrap().is_empty());

    // Its gateway never says that it listens.
    let project = Arc::clone(&t.a.s.project);
    let root = t.a.root.clone();
    new_pipes(&root);
    let stops = std::thread::spawn(move || {
        let open = pipes(&root);
        project.stop(ferris_idea_operations::workspace::Cause::Shutdown);
        open
    });
    let said = start(&ada, "imitated", "imitated-1");
    drop(within("its workspace was stopped", move || {
        stops.join().unwrap()
    }));
    assert_eq!(said, "its workspace ended");
    t.a.s.until("stopped", |s| *s == State::Stopped);
    t.gone();
    t.a.s.nothing_left();
}

/// Behaviours 67i, 71: an agent is in the list while it is there, and a server that starts again removes and
/// charges what the one before it left.
#[test]
fn a_new_server_removes_a_left_agent() {
    let t = agents(NEW);
    let ada = t.ada();
    let _left = t.started(&ada);
    assert!(t.a.s.list().contains("imitated"), "{}", t.a.s.list());
    assert_eq!(t.a.s.engine.volumes_made().len(), 1);
    let records: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = Arc::clone(&records);
    let audit = move |_: &str, action: &str, _: &str, outcome: &str| {
        log.lock().unwrap().push(format!("{action} | {outcome}"));
        true
    };
    let program = Program {
        path: crate::kept_backend(),
        platform: "linux/other".into(),
    };
    let config = selfhost_of(&t.a.root, &more());
    let clock = clock(&t.a.s.ahead);
    let _next = Server::open(config, &program, Arc::new(audit), clock).unwrap();
    t.a.until("removed", || {
        let gone = "agent.end | server started again".to_owned();
        records.lock().unwrap().contains(&gone)
    });
    t.a.until("the engine is empty", || {
        t.a.s.engine.running_made().is_empty()
    });
    assert!(t.a.s.engine.volumes_made().is_empty());
    assert!(!t.a.s.list().contains("imitated"), "{}", t.a.s.list());
}

/// A gateway from before the relay: no agent starts, the operator is told what to do, and nothing stays.
#[test]
fn an_old_gateway_image_starts_no_agent() {
    let t = agents(OLD);
    let ada = t.ada();
    let said = start(&ada, "imitated", "imitated-1");
    assert!(said.contains("build it again"), "{said}");
    t.gone();
    assert!(
        t.a.s
            .said("| agent.start | shop: imitated | failed: the gateway's image")
    );
    assert_eq!(t.a.s.project.state(), State::Running);
}
