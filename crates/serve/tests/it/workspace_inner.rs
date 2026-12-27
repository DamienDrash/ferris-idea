//! `SPEC-0386` behaviours 58–60 (M18.7 step 8) on the real process: `serve --workspace` and
//! `serve --attach workspace`, as the server's engine runs them in a container.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_core::agent_host::outside::Offered;
use ferris_idea_serve::inner::{ATTACH, Seat};
use ferris_idea_session::frame::{Frame, read_frame};
use ferris_idea_session::{Connection, ErrorCode, Inbound, Message, Right, Transport};
use serde_json::{Value, json};

const LIMIT: Duration = Duration::from_secs(20);

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"));
    // Nothing of the person who runs the test: the home folder is empty, as in a workspace.
    c.arg("serve").env("HOME", dir).env("SHELL", "/bin/sh");
    c
}

/// The backend of a new project, once its socket is there.
fn backend(dir: &Path) -> (Running, PathBuf) {
    let (project, run) = (dir.join("project"), dir.join("run"));
    std::fs::create_dir_all(&project).unwrap();
    let mut command = serve(dir);
    command.arg(&project).arg("--workspace").arg("--run-dir");
    let child = Running(command.arg(&run).spawn().unwrap());
    let start = Instant::now();
    while !run.join("workspace.sock").exists() {
        assert!(start.elapsed() < LIMIT, "the backend does not listen");
        std::thread::sleep(Duration::from_millis(20));
    }
    (child, project.canonicalize().unwrap())
}

/// One `serve --attach workspace`, as the engine runs it.
fn attach(dir: &Path) -> (Running, Connection, mpsc::Receiver<Inbound>) {
    let mut command = serve(dir);
    command.args(["--attach", ATTACH, "--run-dir"]);
    command.arg(dir.join("run"));
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let (conn, events) = Connection::start(Transport {
        reader: Box::new(child.stdout.take().unwrap()),
        writer: Box::new(child.stdin.take().unwrap()),
        closer: Arc::new(|| {}),
    });
    (Running(child), conn, events)
}

fn seat(id: char, rights: &[Right], member: bool) -> Seat {
    Seat {
        id: id.to_string().repeat(32),
        rights: rights.to_vec(),
        member,
        documents: false,
        agents: Vec::new(),
    }
}

fn person(dir: &Path, project: &Path, seat: &Seat) -> (Running, Connection) {
    let (child, conn, _) = attach(dir);
    let hello = seat.hello(&project.display().to_string());
    let answer = conn.call("session.hello", hello, LIMIT).unwrap();
    assert_eq!(
        answer["rights"].as_array().unwrap().len(),
        seat.rights.len()
    );
    (child, conn)
}

/// Opens a terminal, types `line` and waits until each of `files` holds a process id.
fn run_in_terminal(conn: &Connection, line: &str, files: &[PathBuf]) -> (Value, Vec<String>) {
    let term = conn.call("term.open", json!({}), LIMIT).unwrap();
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    conn.open_sending(stream);
    conn.send_data(stream, line.as_bytes(), LIMIT).unwrap();
    let start = Instant::now();
    loop {
        let texts = files
            .iter()
            .map(|f| std::fs::read_to_string(f).unwrap_or_default());
        let pids: Vec<_> = texts.filter(|t| t.ends_with('\n')).collect();
        if pids.len() == files.len() {
            let pids = pids.iter().map(|p| p.trim().to_owned()).collect();
            return (term["term"].clone(), pids);
        }
        assert!(start.elapsed() < LIMIT, "the terminal did not run {line:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn lives(pid: &str) -> bool {
    if cfg!(target_os = "linux") {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        return !stat.is_empty() && !stat.contains(") Z ");
    }
    let ps = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
    let stat = String::from_utf8_lossy(&ps.unwrap().stdout)
        .trim()
        .to_owned();
    !stat.is_empty() && !stat.starts_with('Z')
}

/// Behaviour 60: an inner session has exactly the rights and the seat of its hello, sees another
/// one's terminal only when both have a seat and it is shared, and what it started ends with
/// its connection, a job that ignores the hang-up included.
#[test]
fn a_closed_attach_ends_what_its_session_started() {
    let dir = tempfile::tempdir().unwrap();
    let (_backend, project) = backend(dir.path());
    let run = [Right::View, Right::Run];
    let (ada_attach, ada) = person(dir.path(), &project, &seat('a', &run, true));
    let (_b, ben) = person(dir.path(), &project, &seat('b', &run, true));
    let (_c, cat) = person(dir.path(), &project, &seat('c', &run, false));
    let (_d, dan) = person(dir.path(), &project, &seat('d', &[Right::View], true));

    let refused = dan.call("term.open", json!({}), LIMIT).unwrap_err();
    assert_eq!(refused.code, ErrorCode::NotGranted);

    let files = [project.join("job"), project.join("program")];
    // Only Linux can find what ignores the hang-up; a workspace's backend is always a Linux one.
    let linux = cfg!(target_os = "linux");
    let trap = if linux { "trap \"\" HUP; " } else { "" };
    let line = format!(
        "nohup sh -c 'echo $$ > job; exec sleep 300' & \
         sh -c '{trap}echo $$ > program; while :; do sleep 1; done'\n"
    );
    let (term, pids) = run_in_terminal(&ada, &line, &files);
    let (_, bens) = run_in_terminal(&ben, "echo $$ > ben\n", &[project.join("ben")]);
    let listed = |c: &Connection| {
        let v = c.call("term.list", json!({}), LIMIT).unwrap();
        v["terminals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["term"] == term)
    };
    assert!(listed(&ada) && !listed(&ben), "shared by nobody yet");
    let share = json!({ "term": term, "mode": "read" });
    ada.call("term.share", share, LIMIT).unwrap();
    assert!(listed(&ben), "a member sees what a member shares");
    assert!(!listed(&cat), "without a common room nobody sees it");

    assert!(pids.iter().all(|p| lives(p)));
    drop(ada_attach);
    let gone = |p: &String| !lives(p);
    let start = Instant::now();
    let expected = if linux { &pids[..] } else { &pids[1..] };
    while !expected.iter().all(gone) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{pids:?} still run"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    if !linux {
        let _ = Command::new("kill").arg(&pids[0]).status();
    }
    assert!(lives(&bens[0]), "another person's terminal goes on");
    assert!(!listed(&ben));
    // Behaviour 73: the inner backend keeps no audit log.
    assert!(!dir.path().join(".config").exists() && !dir.path().join("Library").exists());
}

/// Behaviours 58, 60: no session without a named one, no folder that was there before, no TCP
/// port, and a bridge that ends with the backend.
#[test]
fn only_a_named_session_gets_in_and_the_bridge_ends_with_the_backend() {
    let dir = tempfile::tempdir().unwrap();
    let (backend, project) = backend(dir.path());
    let project = project.display().to_string();
    let (_a, conn, _) = attach(dir.path());
    let mut hello = seat('a', &[Right::View], true).hello(&project);
    hello.as_object_mut().unwrap().remove("inner");
    let refused = conn.call("session.hello", hello, LIMIT).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Invalid, "{refused:?}");

    let mut second = serve(dir.path());
    second.arg(&project).arg("--workspace").arg("--run-dir");
    let second = second.arg(dir.path().join("run")).output().unwrap();
    assert_eq!(second.status.code(), Some(2), "the folder exists already");

    let bare = serve(dir.path()).arg(&project).arg("--workspace").output();
    assert_eq!(bare.unwrap().status.code(), Some(2), "without --run-dir");

    // A bridge that got in. Its standard input stays open here, as the engine keeps it.
    let mut command = serve(dir.path());
    command.args(["--attach", ATTACH, "--run-dir"]);
    command.arg(dir.path().join("run"));
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut bridge = Running(command.spawn().unwrap());
    let hello = Message::Request {
        id: json!(1),
        method: "session.hello".into(),
        params: seat('a', &[Right::View], true).hello(&project),
    };
    let (input, output) = (bridge.0.stdin.as_mut(), bridge.0.stdout.as_mut());
    let hello = Frame::message(hello.to_text());
    hello.write_to(input.unwrap()).unwrap();
    let answer = read_frame(output.unwrap()).unwrap().unwrap();
    assert!(answer.text().unwrap().contains("\"rights\":[\"view\"]"));
    drop(backend);
    let start = Instant::now();
    while bridge.0.try_wait().unwrap().is_none() {
        assert!(start.elapsed() < Duration::from_secs(5), "the bridge hangs");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Behaviours 67a, 67b: a person's call asks the server for the agent that its hello named, with a worktree made
/// for it, and says the server's refusal; the project's own `agent-host.toml` names none, and a refused start
/// leaves no worktree.
#[test]
fn a_persons_call_asks_the_server_for_its_agent() {
    let dir = tempfile::tempdir().unwrap();
    let (_backend, project) = backend(dir.path());
    std::fs::create_dir_all(project.join(".ferris-idea")).unwrap();
    let own = "[[agent]]\nid = \"own\"\ncommand = \"/bin/sh\"\n";
    for file in [".ferris-idea/agent-host.toml", "agent-host.toml"] {
        std::fs::write(project.join(file), own).unwrap();
    }
    for args in [
        &["init", "-q"][..],
        &["commit", "-q", "--allow-empty", "-m", "one"],
    ] {
        let mut git = Command::new("git");
        git.args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"]);
        assert!(
            git.args(args)
                .current_dir(&project)
                .status()
                .unwrap()
                .success()
        );
    }
    let rights = [Right::View, Right::Edit, Right::Run, Right::Agents];
    let ada = Seat {
        agents: vec![Offered {
            id: "imitated".into(),
            name: "Imitated".into(),
        }],
        ..seat('a', &rights, true)
    };
    let (_attach, conn, events) = attach(dir.path());
    let hello = ada.hello(&project.display().to_string());
    conn.call("session.hello", hello, LIMIT).unwrap();
    let call = |tool: &str, arguments: Value| {
        let said = conn.call(
            "mcp.call",
            json!({"tool": tool, "arguments": arguments}),
            LIMIT,
        );
        said.map(|v| v["result"].clone()).map_err(|e| e.message)
    };
    let listed = call("agent_host_list", json!({})).unwrap();
    assert_eq!(
        listed["agents"],
        json!([{"id": "imitated", "name": "Imitated"}])
    );
    let why = call("agent_host_start", json!({"agent": "own"})).unwrap_err();
    assert!(why.contains("no agent of this server"), "{why}");
    let plan = call("agent_host_start", json!({"agent": "imitated"})).unwrap();
    assert_eq!(plan["plan"]["cwd"], "/agent/work");
    let asked =
        |i: &Inbound| matches!(i, Inbound::Notification { method, .. } if method == "agent.open");
    assert!(
        !events.try_iter().any(|i| asked(&i)),
        "a dry run asks nothing"
    );

    let answers = conn.clone();
    let server = std::thread::spawn(move || {
        let mut events = std::iter::from_fn(|| events.recv_timeout(LIMIT).ok());
        let asks = events.find_map(|i| match i {
            Inbound::Notification { method, params } if method == "agent.open" => Some(params),
            _ => None,
        });
        let asks = asks.expect("the server is asked for the agent in time");
        let no = json!({"n": asks["n"], "error": "ai_key: hand over your key first"});
        answers.call("agent.opened", no, LIMIT).unwrap();
        asks
    });
    let start = json!({"agent": "imitated", "dry_run": false});
    let why = call("agent_host_start", start).unwrap_err();
    let asks = server.join().unwrap();
    assert!(why.contains("ai_key: hand over your key first"), "{why}");
    assert_eq!(asks["agent"], "imitated");
    assert_eq!(asks["worktree"], "imitated-1");
    assert!(asks["stream"].is_u64(), "{asks}");
    let left = project.join(".ferris-idea/worktrees/imitated-1");
    assert!(!left.exists(), "nothing of the start stays");
}
