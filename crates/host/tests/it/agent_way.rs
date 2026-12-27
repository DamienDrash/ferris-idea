//! SPEC-0386 AK-35 (behaviours 67b, 67h, 67i): the server starts an agent only while a call of the person
//! that names it is under way, once for each call, and the agent ends with the person's session.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_core::agent_control::{Caller, ControlLimits};
use ferris_idea_core::agent_host::outside::Offered;
use ferris_idea_core::agent_host::{AgentHost, AgentSnapshot, AgentState};
use ferris_idea_host::agent_outside::Server;
use ferris_idea_host::agent_way::{AgentCall, AgentWay, Desk, Elsewhere, OPEN, OPENED};
use ferris_idea_host::workspace::{InnerSession, STREAM_BUFFER, Workspace, bind_forwarder};
use ferris_idea_session::hello::{MAJOR, PROTOCOL};
use ferris_idea_session::{
    Backend, BackendConfig, Call, ClientSession, Connection, Inbound, Right, RpcError, StreamIn,
    TOO_LARGE, in_process,
};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(20);

/// A server whose agents are the other end of a socket.
struct Fake {
    project: PathBuf,
    inner: Backend,
    /// Agent and worktree of each start, and the agent's own end of its input and output.
    made: Mutex<Vec<(String, String, UnixStream)>>,
    /// Why each agent was ended, in order.
    ended: Arc<Mutex<Vec<String>>>,
    /// The connection of each inner session.
    conns: Mutex<Vec<Connection>>,
    dropped: Mutex<usize>,
    /// A start in the worktree `slow` waits for the other end of this.
    slow: Mutex<Option<mpsc::Receiver<()>>>,
}

impl Workspace for Fake {
    fn running(&self) -> bool {
        true
    }
    fn gone(&self) -> Result<(), RpcError> {
        Ok(())
    }
    fn start(&self, _: &Call) -> Result<(), RpcError> {
        Ok(())
    }
    fn attach(&self, _: &InnerSession) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
        let (window, server) = in_process();
        let inner = self.inner.clone();
        std::thread::spawn(move || inner.serve(server));
        let (conn, inbox) = Connection::start(window);
        let hello = json!({
            "protocol": PROTOCOL, "majors": [MAJOR], "build": "test", "client": "window",
            "project": self.project.display().to_string(), "capabilities": ["fs", "event"],
        });
        conn.call("session.hello", hello, WAIT)?;
        self.conns.lock().unwrap().push(conn.clone());
        Ok((conn, inbox))
    }
    fn documents(&self) -> Result<Connection, RpcError> {
        crate::mirror::attach(&self.inner, &self.project, crate::mirror::documents_peer())
            .map(|(conn, _)| conn)
    }
    fn root(&self) -> String {
        self.project.display().to_string()
    }
    fn dropped(&self) {
        *self.dropped.lock().unwrap() += 1;
    }
    fn agent(&self, call: &AgentCall<'_>) -> Result<AgentWay, String> {
        if call.worktree == "none" {
            return Err("the agent's worktree is no folder of the project".into());
        }
        let (own, theirs) = UnixStream::pair().unwrap();
        // No read and no write of a test waits for ever.
        theirs.set_read_timeout(Some(WAIT)).unwrap();
        theirs.set_write_timeout(Some(WAIT)).unwrap();
        let made = (call.agent.to_owned(), call.worktree.to_owned(), theirs);
        self.made.lock().unwrap().push(made);
        if call.worktree == "slow" {
            let slow = self.slow.lock().unwrap().take().unwrap();
            slow.recv_timeout(WAIT).unwrap();
        }
        let (closing, ended) = (own.try_clone().unwrap(), Arc::clone(&self.ended));
        let once = Mutex::new(false);
        let why = Arc::clone(&self.ended);
        Ok(AgentWay {
            reader: Box::new(own.try_clone().unwrap()),
            writer: Box::new(own),
            end: Arc::new(move |why| {
                if !std::mem::replace(&mut *once.lock().unwrap(), true) {
                    ended.lock().unwrap().push(why.to_owned());
                    let _ = closing.shutdown(std::net::Shutdown::Both);
                }
            }),
            why: Box::new(move || why.lock().unwrap().last().cloned().unwrap_or_default()),
        })
    }
}

/// What the inner `mcp.call` does when a test's call arrives there.
type Inside = Arc<dyn Fn(&Arc<Desk>, &Call) -> Result<Value, String> + Send + Sync>;

struct Setup {
    dir: PathBuf,
    fake: Arc<Fake>,
    outer: Backend,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn setup(tag: &str, inside: Inside) -> Setup {
    let dir = std::env::temp_dir().join(format!("idc-agentway-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let config = |name: &str| BackendConfig {
        state_dir: Some(dir.join(name)),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    };
    let inner = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        ..config("inner")
    });
    inner.take_documents_from(ferris_idea_host::mirror::PEER);
    let desk = Desk::bind(&inner);
    let handler = move |call: &Call| {
        let done = inside(&desk, call);
        Ok(done.unwrap_or_else(|why| json!({ "error": why })))
    };
    inner.register("mcp", "mcp.call", Right::Agents, Arc::new(handler));
    let fake = Arc::new(Fake {
        project: dir.join("p"),
        inner,
        made: Mutex::default(),
        ended: Arc::default(),
        conns: Mutex::default(),
        dropped: Mutex::default(),
        slow: Mutex::default(),
    });
    let outer = Backend::new(config("outer"));
    bind_forwarder(&outer, fake.clone());
    Setup { dir, fake, outer }
}

fn open(s: &Setup) -> ClientSession {
    let (window, srv) = in_process();
    let b = s.outer.clone();
    std::thread::spawn(move || b.serve(srv));
    let project = s.dir.join("p").display().to_string();
    ClientSession::open(window, &project, "test", "testhost", None).unwrap()
}

/// The person starts `agent` with the tool.
fn start(s: &ClientSession, agent: &str) -> Value {
    let params = json!({"tool": "agent_host_start",
        "arguments": {"agent": agent, "dry_run": false}});
    s.call_within("mcp.call", params, WAIT).unwrap()
}

fn soon(what: &str, done: impl Fn() -> bool) {
    let since = Instant::now();
    while !done() {
        assert!(since.elapsed() < WAIT, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 67h: the bytes of both sides arrive whole, and the end of the program with its reason.
#[test]
fn an_agent_of_a_call_gets_its_input_and_output() {
    let kept: Arc<Mutex<Vec<Elsewhere>>> = Arc::default();
    let keep = Arc::clone(&kept);
    let s = setup(
        "whole",
        Arc::new(move |desk, call| {
            keep.lock()
                .unwrap()
                .push(desk.open(&call.session, "claude", "claude-1")?);
            Ok(json!("started"))
        }),
    );
    let person = open(&s);
    assert_eq!(start(&person, "claude"), "started");
    let (agent, worktree, mut theirs) = s.fake.made.lock().unwrap().pop().unwrap();
    assert_eq!((agent.as_str(), worktree.as_str()), ("claude", "claude-1"));
    let here = kept.lock().unwrap().pop().unwrap();

    // More than the credit of a stream, both ways.
    let whole: Vec<u8> = (0..700_000_u32).map(|n| (n % 251) as u8).collect();
    let (input, sent) = (Arc::clone(&here.input), whole.clone());
    let writes = std::thread::spawn(move || input.write(&sent));
    let mut got = vec![0u8; whole.len()];
    theirs.read_exact(&mut got).unwrap();
    assert!(writes.join().unwrap() && got == whole, "input");
    let (mut to, sent) = (theirs.try_clone().unwrap(), whole.clone());
    let writes = std::thread::spawn(move || to.write_all(&sent));
    let mut got = Vec::new();
    while got.len() < whole.len() {
        got.extend(here.output.recv_timeout(WAIT).unwrap());
    }
    writes.join().unwrap().unwrap();
    assert!(got == whole, "output");

    theirs.shutdown(std::net::Shutdown::Both).unwrap();
    assert_eq!(here.ended.recv_timeout(WAIT).unwrap(), "its program ended");
    assert_eq!(*s.fake.ended.lock().unwrap(), ["its program ended"]);
}

/// SPEC-0348 behaviour 38a: the agent host in the workspace speaks ACP with the server's agent over that way, ends it
/// by closing it, and says the server's reason for an end of the agent's own.
#[test]
fn the_agent_host_speaks_with_the_servers_agent() {
    let host: Arc<Mutex<Option<AgentHost>>> = Arc::default();
    let held = Arc::clone(&host);
    let s = setup(
        "host",
        Arc::new(move |desk, call| {
            let offered = Offered {
                id: "claude".into(),
                name: "Claude".into(),
            };
            let server = Server::new(call.session.clone(), desk, vec![offered.clone()]);
            let held = held.lock().unwrap();
            let host = held.as_ref().unwrap();
            let (who, limits) = (Caller::peer("workspace:ada"), ControlLimits::default());
            let conductors = host.conductors();
            let origin = conductors.check_start(&who, &limits, &host.list())?;
            let id = host.start_outside(&server, &offered, None, 8, origin)?;
            Ok(json!(id))
        }),
    );
    let project = s.dir.join("p");
    for args in [
        &["init", "-q"][..],
        &["commit", "-q", "--allow-empty", "-m", "one"],
    ] {
        let mut git = std::process::Command::new("git");
        git.args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"]);
        assert!(
            git.args(args)
                .current_dir(&project)
                .status()
                .unwrap()
                .success()
        );
    }
    *host.lock().unwrap() = Some(AgentHost::new(&project));
    let person = open(&s);
    for ends_itself in [true, false] {
        let id = start(&person, "claude");
        let id = id.as_str().unwrap_or_else(|| panic!("{id}"));
        let (_, worktree, mut theirs) = s.fake.made.lock().unwrap().pop().unwrap();
        assert_eq!(worktree, id);
        let mut lines = BufReader::new(theirs.try_clone().unwrap()).lines();
        let mut read =
            || -> Value { serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap() };
        let mut answer = |to: &Value, result: Value| {
            let line = json!({"jsonrpc": "2.0", "id": to["id"], "result": result});
            theirs.write_all(format!("{line}\n").as_bytes()).unwrap();
        };
        let first = read();
        assert_eq!(first["method"], "initialize");
        answer(&first, json!({"protocolVersion": 1, "authMethods": []}));
        let new = read();
        assert_eq!(
            (&new["method"], &new["params"]["cwd"]),
            (&json!("session/new"), &json!("/agent/work"))
        );
        answer(&new, json!({"sessionId": "s1"}));
        let host = host.lock().unwrap();
        let host = host.as_ref().unwrap();
        let ready = |s: &AgentSnapshot| s.state == AgentState::WaitingForInput;
        assert!(ready(&host.wait(id, WAIT, ready).unwrap()));
        let why = if ends_itself {
            theirs.shutdown(std::net::Shutdown::Both).unwrap();
            assert!(host.wait(id, WAIT, |s| s.exited).unwrap().exited);
            "its program ended"
        } else {
            assert!(host.stop(id).unwrap().exited);
            "the workspace ended it"
        };
        assert_eq!(s.fake.ended.lock().unwrap().last().unwrap(), why);
        let (_, said, _) = host.read(id, 0, 100).unwrap();
        let line = format!("the server ended it: {why}");
        assert!(said.iter().any(|e| e.text == line), "{said:?}");
    }
}

/// 67b: no call, a dry run, another agent, a second time in one call and another form start nothing.
#[test]
fn only_a_call_that_names_the_agent_starts_it_and_once() {
    let s = setup(
        "permit",
        Arc::new(|desk, call| {
            let first = desk.open(&call.session, "claude", "claude-1").map(|_| ());
            let second = desk.open(&call.session, "claude", "claude-2").map(|_| ());
            Ok(json!([first.err(), second.err()]))
        }),
    );
    let person = open(&s);
    let no = json!("no call that starts this agent is under way; nothing was started");
    assert_eq!(start(&person, "claude"), json!([null, no]), "once");
    assert_eq!(start(&person, "codex"), json!([no, no]), "another agent");
    for params in [
        json!({"tool": "agent_host_start", "arguments": {"agent": "claude"}}),
        json!({"tool": "agent_host_start", "arguments": {"agent": "claude", "dry_run": true}}),
        json!({"tool": "agent_host_stop", "arguments": {"agent": "claude", "dry_run": false}}),
    ] {
        let answer = person
            .call_within("mcp.call", params.clone(), WAIT)
            .unwrap();
        assert_eq!(answer, json!([no, no]), "{params}");
    }
    assert_eq!(s.fake.made.lock().unwrap().len(), 1);
    assert_eq!(*s.fake.dropped.lock().unwrap(), 9, "each is counted");
}

/// 67b: an event with a further field, or one left out, is dropped although a call is under way.
#[test]
fn an_agent_is_asked_for_in_one_form_only() {
    let s = setup(
        "form",
        Arc::new(|_, call| {
            let good = json!({"n": "1", "agent": "claude", "worktree": "claude-1", "stream": 1});
            for (key, value) in [
                ("image", json!("evil")),
                ("command", json!(["sh"])),
                ("agent", json!(7)),
                ("worktree", json!("")),
                ("stream", json!(-1)),
                ("n", json!("x".repeat(65))),
            ] {
                let mut bad = good.clone();
                bad[key] = value;
                call.session.notify("agent.open", bad);
            }
            let mut less = good;
            less.as_object_mut().unwrap().remove("worktree");
            call.session.notify("agent.open", less);
            Ok(json!("asked"))
        }),
    );
    let person = open(&s);
    assert_eq!(start(&person, "claude"), "asked");
    soon("seven dropped", || *s.fake.dropped.lock().unwrap() == 7);
    assert!(s.fake.made.lock().unwrap().is_empty());
}

/// 67c, 67i: the server's reason reaches the caller; the end of the person's session, of the inner session
/// and a workspace that sends without waiting each end the agent.
#[test]
fn an_agent_ends_with_whoever_it_belongs_to() {
    let kept: Arc<Mutex<Vec<Elsewhere>>> = Arc::default();
    let keep = Arc::clone(&kept);
    let s = setup(
        "ends",
        Arc::new(move |desk, call| {
            let tree = call.params["arguments"]["worktree"]
                .as_str()
                .unwrap_or("claude-1");
            keep.lock()
                .unwrap()
                .push(desk.open(&call.session, "claude", tree)?);
            Ok(json!("started"))
        }),
    );
    let ended = |n: usize, why: &str| {
        soon(why, || s.fake.ended.lock().unwrap().len() == n);
        let said = s.fake.ended.lock().unwrap()[n - 1].clone();
        assert!(said.contains(why), "{said:?} is not {why:?}");
    };
    let mut person = open(&s);
    let params = json!({"tool": "agent_host_start",
        "arguments": {"agent": "claude", "dry_run": false, "worktree": "none"}});
    let refused = person.call_within("mcp.call", params, WAIT).unwrap();
    assert_eq!(
        refused["error"],
        "the agent's worktree is no folder of the project"
    );

    assert_eq!(start(&person, "claude"), "started");
    let flood = kept.lock().unwrap().pop().unwrap();
    // The agent takes nothing; a socket holds some of it.
    std::thread::spawn(move || while flood.input.write(&[7u8; 65536]) {});
    ended(1, "more than 1 MiB");

    assert_eq!(start(&person, "claude"), "started");
    s.fake
        .conns
        .lock()
        .unwrap()
        .iter()
        .for_each(Connection::close);
    ended(2, "the workspace ended it");

    assert_eq!(start(&person, "claude"), "started");
    let output = kept.lock().unwrap().pop().unwrap().output;
    // Said by the person; a lost connection alone is waited for.
    person.bye().unwrap();
    ended(3, "the person's session ended");
    assert!(output.recv_timeout(WAIT).is_err());
}

/// 67h: a workspace that sent too much before the server read any of it is told so, however late it reads:
/// here the flood is over before the agent is asked for.
#[test]
fn a_flood_before_the_agent_is_there_ends_it_as_one() {
    let told = Arc::new(AtomicBool::new(false));
    let (opened, knows) = (Arc::clone(&told), Arc::clone(&told));
    let s = setup(
        "early",
        Arc::new(move |_, call| {
            let flood = call.session.open_stream().ok_or("no connection")?;
            let (tx, closed) = mpsc::channel();
            let sink = move |i: StreamIn| {
                if let StreamIn::Closed(why) = i {
                    let _ = tx.send(why);
                }
            };
            call.session.on_input(flood.id(), Arc::new(sink));
            let stream = flood.id();
            std::thread::spawn(move || flood.write(&vec![7u8; STREAM_BUFFER + (1 << 20)]));
            let why = closed.recv_timeout(WAIT).map_err(|e| e.to_string())?;
            assert_eq!(why, TOO_LARGE);
            let ask =
                json!({"n": "0", "agent": "claude", "worktree": "claude-1", "stream": stream});
            call.session.notify(OPEN, ask);
            // An agent is started only while the call is under way.
            soon("told", || opened.load(Ordering::SeqCst));
            Ok(json!("asked"))
        }),
    );
    // A workspace of its own making, which takes any agent.
    let takes = move |_: &Call| {
        knows.store(true, Ordering::SeqCst);
        Ok(Value::Null)
    };
    let inner = &s.fake.inner;
    inner.register("agent", OPENED, Right::View, Arc::new(takes));
    let person = open(&s);
    assert_eq!(start(&person, "claude"), "asked");
    soon("ended", || !s.fake.ended.lock().unwrap().is_empty());
    let said = s.fake.ended.lock().unwrap()[0].clone();
    assert!(said.contains("more than 1 MiB"), "{said}");
}

/// 67i: a connection that is lost before the workspace said that it knows of its agent ends it for the same
/// reason as one that is lost later.
#[test]
fn a_connection_lost_at_the_start_is_the_workspaces_end() {
    let told = Arc::new(AtomicBool::new(false));
    let (opened, knows) = (Arc::clone(&told), Arc::clone(&told));
    let s = setup(
        "lost",
        Arc::new(move |_, call| {
            let stream = call.session.open_stream().ok_or("no connection")?.id();
            let ask =
                json!({"n": "0", "agent": "claude", "worktree": "claude-1", "stream": stream});
            call.session.notify(OPEN, ask);
            // An agent is started only while the call is under way.
            soon("told", || opened.load(Ordering::SeqCst));
            Ok(json!("asked"))
        }),
    );
    let fake = Arc::clone(&s.fake);
    let closes = move |_: &Call| {
        knows.store(true, Ordering::SeqCst);
        let conns = fake.conns.lock().unwrap();
        conns.iter().for_each(Connection::close);
        // Its answer finds no connection any more, whoever is faster.
        soon("lost", || conns.iter().all(|c| !c.alive()));
        Ok(Value::Null)
    };
    let inner = &s.fake.inner;
    inner.register("agent", OPENED, Right::View, Arc::new(closes));
    let person = open(&s);
    // The connection may be gone before the call's own answer.
    let params =
        json!({"tool": "agent_host_start", "arguments": {"agent": "claude", "dry_run": false}});
    let _ = person.call_within("mcp.call", params, WAIT);
    soon("ended", || !s.fake.ended.lock().unwrap().is_empty());
    assert_eq!(s.fake.ended.lock().unwrap()[0], "the workspace ended it");
}

/// 67i: the inner connection is lost while the server still makes the agent: it ends as soon as it is there,
/// and nothing of it is carried.
#[test]
fn an_agent_that_comes_after_its_session_ends_at_once() {
    let kept: Arc<Mutex<Vec<Elsewhere>>> = Arc::default();
    let keep = Arc::clone(&kept);
    let s = setup(
        "late",
        Arc::new(move |desk, call| {
            if call.params["arguments"]["dry_run"] == false {
                let open = desk.open(&call.session, "claude", "slow")?;
                keep.lock().unwrap().push(open);
            }
            Ok(json!("done"))
        }),
    );
    let (go, slow) = mpsc::channel();
    *s.fake.slow.lock().unwrap() = Some(slow);
    let person = open(&s);
    let plan = |person: &ClientSession| {
        let params = json!({"tool": "agent_host_start",
            "arguments": {"agent": "claude", "dry_run": true}});
        person.call_within("mcp.call", params, WAIT).unwrap()
    };
    assert_eq!(plan(&person), "done");
    // Each inner session holds the workspace until everything that reads it has ended.
    let one_session = Arc::strong_count(&s.fake);
    let start = std::thread::spawn(move || {
        let params = json!({"tool": "agent_host_start",
            "arguments": {"agent": "claude", "dry_run": false}});
        let said = person.call_within("mcp.call", params, WAIT);
        (person, said)
    });
    soon("the start is under way", || {
        s.fake.made.lock().unwrap().len() == 1
    });
    s.fake.conns.lock().unwrap()[0].close();
    let (person, said) = start.join().unwrap();
    assert!(said.is_err(), "its session is gone");
    assert_eq!(plan(&person), "done", "in a new inner session");
    // The start under way holds it once itself.
    soon("the first inner session ended", || {
        Arc::strong_count(&s.fake) == one_session + 1
    });
    assert!(s.fake.ended.lock().unwrap().is_empty());
    go.send(()).unwrap();
    soon("the agent ended", || {
        !s.fake.ended.lock().unwrap().is_empty()
    });
    assert_eq!(
        *s.fake.ended.lock().unwrap(),
        ["the person's session ended"]
    );
    assert!(kept.lock().unwrap().is_empty());
}
