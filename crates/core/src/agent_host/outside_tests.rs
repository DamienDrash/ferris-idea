//! Agents that a server runs (`SPEC-0348` behaviour 38a, `SPEC-0386` behaviours 67b, 67h, 67k): the server
//! and its agent are threads of the test, with a socket pair for the agent's input and output.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::outside::{Agent, Names, Offered, Outside, WORK};
use super::*;
use crate::agent_control::{Caller, ControlLimits, Origin};
use crate::agent_worktree::WORKTREES_DIR;

/// A server whose agent writes down what it reads.
struct Fake {
    root: PathBuf,
    refuses: Option<&'static str>,
    /// What was asked for: agent and worktree.
    asked: Mutex<Vec<(String, String)>>,
    read: Arc<Mutex<Vec<Value>>>,
    why: Arc<Mutex<Option<String>>>,
}

impl Fake {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            refuses: None,
            asked: Mutex::default(),
            read: Arc::default(),
            why: Arc::default(),
        }
    }

    fn worktree(&self) -> PathBuf {
        let asked = lock(&self.asked);
        self.root.join(WORKTREES_DIR).join(&asked.last().unwrap().1)
    }
}

/// An ACP agent that names the file `src/new.rs` of its working folder in each turn, and makes it.
fn speaks(way: UnixStream, worktree: &Path, read: &Mutex<Vec<Value>>) {
    let mut out = way.try_clone().unwrap();
    let mut say = |v: Value| {
        let _ = out.write_all(format!("{v}\n").as_bytes());
    };
    for line in BufReader::new(way).lines().map_while(Result::ok) {
        let m: Value = serde_json::from_str(&line).unwrap();
        let answer = |result: Value| json!({"jsonrpc": "2.0", "id": m["id"], "result": result});
        match m["method"].as_str() {
            Some("initialize") => say(answer(json!({"protocolVersion": 1, "authMethods": []}))),
            Some("session/new") => say(answer(json!({"sessionId": "s1"}))),
            Some("session/prompt") => {
                std::fs::write(worktree.join("new.rs"), "fn main() {}\n").unwrap();
                let update = json!({"sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": format!("{WORK}/new.rs")}});
                say(json!({"jsonrpc": "2.0", "method": "session/update",
                    "params": {"sessionId": "s1", "update": update}}));
                say(answer(json!({"stopReason": "end_turn"})));
            }
            _ => {}
        }
        lock(read).push(m);
    }
}

impl Outside for Fake {
    fn agents(&self) -> Vec<Offered> {
        vec![offered()]
    }

    fn open(&self, agent: &str, worktree: &str) -> Result<Agent, String> {
        lock(&self.asked).push((agent.to_owned(), worktree.to_owned()));
        if let Some(why) = self.refuses {
            return Err(why.to_owned());
        }
        let place = self.worktree();
        assert!(place.join(".git/objects").is_dir(), "its own Git folder");
        let (here, there) = UnixStream::pair().unwrap();
        let read = Arc::clone(&self.read);
        std::thread::spawn(move || speaks(there, &place, &read));
        let (closing, why, over) = (
            here.try_clone().unwrap(),
            Arc::clone(&self.why),
            Arc::clone(&self.why),
        );
        Ok(Agent {
            input: Some(Box::new(here.try_clone().unwrap())),
            output: Some(Box::new(here)),
            end: Box::new(move || {
                let _ = closing.shutdown(std::net::Shutdown::Both);
                *lock(&why) = Some("the workspace ended it".into());
            }),
            ended: Box::new(move || lock(&over).clone()),
        })
    }
}

fn offered() -> Offered {
    Offered {
        id: "imitated".into(),
        name: "Imitated agent".into(),
    }
}

fn origin(host: &AgentHost) -> Origin {
    let who = Caller::client("workspace:ada");
    let limits = ControlLimits::default();
    host.conductors()
        .check_start(&who, &limits, &host.list())
        .unwrap()
}

fn folder(tag: &str, repository: bool) -> PathBuf {
    let dir = test_folder(&format!("ferris-idea-agent-outside-{tag}"))
        .canonicalize()
        .unwrap();
    std::fs::write(dir.join("README"), "one\n").unwrap();
    let steps: [&[&str]; 3] = [
        &["init", "-q", "-b", "main"],
        &["add", "."],
        &["commit", "-q", "-m", "one"],
    ];
    for args in steps.iter().filter(|_| repository) {
        let done = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(*args)
            .current_dir(&dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdout(Stdio::null())
            .status();
        assert!(done.unwrap().success());
    }
    dir
}

fn wait(host: &AgentHost, id: &str, until: impl Fn(&AgentSnapshot) -> bool) -> AgentSnapshot {
    let s = host.wait(id, Duration::from_secs(30), &until).unwrap();
    assert!(until(&s), "{s:?}");
    s
}

fn said(host: &AgentHost, id: &str, kind: &str) -> String {
    let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
    let of_kind = entries.iter().filter(|e| e.kind == kind);
    of_kind
        .map(|e| e.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 38a, 67h: no process is started here; the agent has the worktree the host made, knows it by its own path, and
/// each message has the path of its reader.
#[test]
fn a_servers_agent_works_in_a_worktree_of_this_host() {
    let root = folder("works", true);
    let (host, server) = (AgentHost::new(&root), Fake::new(&root));
    let started = host.start_outside(&server, &offered(), None, 2, origin(&host));
    let id = started.unwrap();
    let s = wait(&host, &id, |s| s.state == AgentState::WaitingForInput);
    assert_eq!(id, "imitated-1");
    let place = server.worktree();
    assert_eq!((s.pid, s.cwd.clone()), (0, place.clone()));
    assert!(s.sandbox.is_none(), "{s:?}");
    assert_eq!(
        *lock(&server.asked),
        [("imitated".to_owned(), "imitated-1".to_owned())]
    );
    let words = said(&host, &id, "host");
    assert!(words.contains("in a container of its own"), "{words}");
    assert!(!words.contains("sandbox"), "{words}");
    assert!(host.session_envs(None).unwrap().is_empty());
    assert!(host.reset_test_database(&id).is_err());

    host.prompt(&id, &format!("{}/README", place.display()))
        .unwrap();
    wait(&host, &id, |s| s.state == AgentState::Idle);
    let new = place.join("new.rs").display().to_string();
    assert_eq!(said(&host, &id, "message"), new);
    let read = lock(&server.read).clone();
    let of = |method: &str| read.iter().find(|m| m["method"] == method).unwrap()["params"].clone();
    assert_eq!(of("session/new"), json!({"cwd": WORK, "mcpServers": []}));
    let prompt = of("session/prompt")["prompt"].to_string();
    assert!(prompt.contains(&format!("\"{WORK}/README\"")), "{prompt}");
    let changes = host.changes(&id).unwrap();
    assert!(format!("{changes:?}").contains("new.rs"), "{changes:?}");

    let ended = host.stop(&id).unwrap();
    assert!(ended.exited, "{ended:?}");
    let words = said(&host, &id, "host");
    assert!(
        words.contains("the server ended it: the workspace ended it"),
        "{words}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 67b, 67c, 67k: what the server refuses leaves no worktree, and without a repository, with AI switched off or
/// with every place taken it is not even asked.
#[test]
fn a_refused_start_leaves_nothing() {
    let root = folder("refused", true);
    let (host, mut server) = (Arc::new(AgentHost::new(&root)), Fake::new(&root));
    server.refuses = Some("ai_key: hand over your key first");
    let start = |host: &AgentHost, server: &Fake, most: u32| {
        host.start_outside(server, &offered(), None, most, origin(host))
    };
    let why = start(&host, &server, 2).unwrap_err();
    assert!(why.contains("ai_key: hand over your key first"), "{why}");
    assert!(!server.worktree().exists());
    assert!(host.list().is_empty());
    lock(&server.asked).clear();

    assert!(start(&host, &server, 0).is_err());
    host.set_ai_features(false);
    assert_eq!(start(&host, &server, 2).unwrap_err(), AI_OFF);
    let plain = folder("plain", false);
    let why = start(&AgentHost::new(&plain), &server, 2).unwrap_err();
    assert!(why.contains("holds no Git repository"), "{why}");
    assert!(!why.contains("worktree = false"), "{why}");
    assert!(lock(&server.asked).is_empty());
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&plain);
}

/// 67h: only a value that is the path, or begins with it and `/`, is another place's name.
#[test]
fn paths_are_exchanged_whole() {
    let names = Names {
        here: "/w/a".into(),
        there: WORK.into(),
    };
    let mut m =
        json!({"a": ["/w/a", "/w/a/b c", "/w/ab", "see /w/a", 1, null], "/w/a": {"b": "/w/a/"}});
    names.outward(&mut m);
    let out = json!({"a": [WORK, format!("{WORK}/b c"), "/w/ab", "see /w/a", 1, null],
        "/w/a": {"b": format!("{WORK}/")}});
    assert_eq!(m, out);
    names.inward(&mut m);
    assert_eq!(m["a"][1], "/w/a/b c");
}
