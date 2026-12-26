//! `SPEC-0386` AK-22, AK-28, AK-29 and a part of AK-31: `selfhost` as a process of its own, whose people
//! may run something, over wss and on the fake engine. The engine belongs to the test, so it outlives a
//! server that is killed; every program a person starts belongs to the backend in the workspace.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::session::BACKEND;
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_operations::selfhost;
use ferris_idea_serve::workspaces::Program;
use ferris_idea_session::{ClientSession, Op};
use ferris_idea_web::client::connect;
use serde_json::{Value, json};

use crate::operations_cli::{Kill, mode, setup};
use crate::workspace_start::WAIT;
use crate::wss_serve::{Certs, certs, free_port};

/// The configuration of [`the_server`].
pub(crate) const FILE: &str = "FERRIS_IDEA_TEST_SELFHOST_FILE";
/// What a person types, edits and has as a credential: none of it may reach a record or the engine.
const TYPED: &str = "typed-in-a-terminal";
const EDITED: &str = "edited_and_not_saved";
const PRINTED: &str = "printed-by-a-run";

/// Leaves the process id of whoever started it in `started/<name>`, then answers on its standard input
/// and output: `lsp` a hover with the text it was given, `dap` each request with its name. Like the
/// real clangd it publishes the diagnostics of each text it gets; questions wait for them.
const TOOL: &str = r#"#!/usr/bin/env python3
import json, os, sys
name, started = os.path.basename(sys.argv[0]), os.path.join(os.path.dirname(sys.argv[0]), "../started")
with open(os.path.join(started, name + ".new"), "w") as f:
    f.write(str(os.getppid()))
os.rename(os.path.join(started, name + ".new"), os.path.join(started, name))
i, o = sys.stdin.buffer, sys.stdout.buffer
def send(m):
    b = json.dumps(m).encode()
    o.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
    o.flush()
text = ""
while True:
    n = 0
    while True:
        line = i.readline()
        if not line:
            sys.exit()
        if line == b"\r\n":
            break
        if line.lower().startswith(b"content-length:"):
            n = int(line.split(b":")[1])
    m = json.loads(i.read(n))
    if name == "lldb-dap":
        send({"seq": 1, "type": "response", "request_seq": m["seq"], "success": True,
              "command": m["command"], "body": {}})
        continue
    p = m.get("params") or {}
    if m.get("method") == "textDocument/didOpen":
        text = p["textDocument"]["text"]
    if m.get("method") == "textDocument/didChange":
        text = p["contentChanges"][-1]["text"]
    if m.get("method") in ("textDocument/didOpen", "textDocument/didChange"):
        send({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
              "params": {"uri": p["textDocument"]["uri"], "diagnostics": []}})
    if "id" in m and "method" in m:
        send({"jsonrpc": "2.0", "id": m["id"], "result": {
            "initialize": {"capabilities": {"hoverProvider": True, "textDocumentSync": 1}},
            "textDocument/hover": {"contents": "the server has: " + text},
        }.get(m["method"])})
"#;

/// Not a test of its own: the server process of the tests below and of [`with_small_backend`], which names the
/// file.
///
/// [`with_small_backend`]: crate::operations_cli::with_small_backend
#[test]
fn the_server() {
    let Ok(file) = std::env::var(FILE) else {
        return;
    };
    let config = selfhost::load(Path::new(&file)).unwrap_or_else(|p| panic!("{p:?}"));
    if !config.starts_workspaces() {
        let code = ferris_idea_serve::operations::serve(config, None);
        panic!("the server ended by itself: {code:?}");
    }
    // Without an engine nothing runs, and any platform will do.
    let engine = DockerHost::Unix(config.engine.clone()).info();
    let program = Program {
        path: crate::kept_backend(),
        platform: engine.map_or_else(|_| Program::own().unwrap().platform, |e| e.platform),
    };
    let code = ferris_idea_serve::operations::serve(config, Some(program));
    panic!("the server ended by itself: {code:?}");
}

struct World {
    engine: FakeEngine,
    dir: tempfile::TempDir,
    data: PathBuf,
    file: PathBuf,
    certs: Certs,
    port: u16,
}

impl Drop for World {
    fn drop(&mut self) {
        for pid in self.backends() {
            let _ = Command::new("kill").args(["-9", &pid]).status();
        }
        // The kept build is read-only.
        let mut chmod = Command::new("chmod");
        let _ = chmod.args(["-R", "u+w"]).arg(&self.data).status();
    }
}

impl World {
    fn new() -> Self {
        // A socket's path must stay short.
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (certs, port) = (certs(&root), free_port());
        let image = |c: &str| format!("ghcr.io/acme/ide@sha256:{}", c.repeat(64));
        let more = format!(
            "max_role = \"runner\"\n[workspaces]\nengine = \"{}/d.sock\"\ngateway_image = \"{}\"\n",
            root.display(),
            image("a")
        );
        let (data, file) = setup(&root, &certs, port, &more);
        for folder in ["bin", "started", "run"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for tool in ["clangd", "lldb-dap"] {
            std::fs::write(root.join("bin").join(tool), TOOL).unwrap();
            mode(&root.join("bin").join(tool), 0o755);
        }
        let project = data.join("projects/demo");
        let inside = project.display().to_string();
        std::fs::write(project.join("a.c"), "int one;\n").unwrap();
        std::fs::create_dir_all(project.join(".ferris-idea")).unwrap();
        let run = format!(
            "[[run]]\nname = \"hello\"\ncommand = [\"sh\", \"-c\", \"echo {PRINTED} by $PPID\"]\n"
        );
        std::fs::write(project.join(".ferris-idea/run.toml"), run).unwrap();
        std::fs::create_dir_all(project.join(".devcontainer")).unwrap();
        let path = std::env::var("PATH").unwrap_or_default();
        let container = json!({"image": image("b"), "workspaceFolder": inside,
            "workspaceMount": format!("type=bind,source=${{localWorkspaceFolder}},target={inside}"),
            "containerEnv": {"PATH": format!("{}/bin:{path}", root.display())}});
        std::fs::write(
            project.join(".devcontainer/devcontainer.json"),
            container.to_string(),
        )
        .unwrap();

        let engine = FakeEngine::start(&root.join("d.sock")).unwrap();
        engine.workspaces();
        engine.offer_runtime("runsc");
        engine.has_image(&image("b"));
        engine.run_locally(BACKEND, env!("CARGO_BIN_EXE_ferris-idea-serve"));
        engine.run_locally(&inside, &inside);
        engine.run_locally("/tmp/", &format!("{}/run/", root.display()));
        Self {
            engine,
            dir,
            data,
            file,
            certs,
            port,
        }
    }

    fn project(&self) -> PathBuf {
        self.data.join("projects/demo")
    }

    /// Starts the server and waits until it listens.
    fn server(&self) -> Server {
        self.server_as("runner")
    }

    /// The same after the operator lowered `max_role` in the file.
    fn server_switched_off(&self) -> Server {
        self.server_as("editor")
    }

    fn server_as(&self, role: &str) -> Server {
        let file = std::fs::read_to_string(&self.file).unwrap();
        let now = ["runner", "editor"].map(|r| format!("max_role = \"{r}\""));
        let was = now.iter().find(|n| file.contains(n.as_str())).unwrap();
        let file = file.replace(was, &format!("max_role = \"{role}\""));
        std::fs::write(&self.file, file).unwrap();
        let mut child = Kill(
            Command::new(std::env::current_exe().unwrap())
                .args(["workspace_process::the_server", "--exact", "--nocapture"])
                .env(FILE, &self.file)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut err = BufReader::new(child.0.stderr.take().unwrap()).lines();
        let mut said = Vec::new();
        loop {
            let Some(Ok(line)) = err.next() else {
                panic!("the server ended: {said:#?}");
            };
            let listens = line.starts_with("Web access secret written to ");
            said.push(line);
            if listens {
                break;
            }
        }
        let said = Arc::new(Mutex::new(said));
        let more = Arc::clone(&said);
        std::thread::spawn(move || {
            for line in err.map_while(Result::ok) {
                more.lock().unwrap().push(line);
            }
        });
        let secret = std::fs::read_to_string(self.data.join("secrets/owner-secret")).unwrap();
        let secret = secret.trim().to_owned();
        Server {
            child,
            said,
            secret,
        }
    }

    /// The owner's window over wss.
    fn window(&self, server: &Server) -> ClientSession {
        self.window_on(server, &self.project())
    }

    fn window_on(&self, server: &Server, project: &Path) -> ClientSession {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], self.port));
        let origin = format!("https://localhost:{}", self.port);
        let ca = &self.certs.ca;
        let (transport, _) = connect(addr, "localhost", ca, &origin, &server.secret).unwrap();
        let project = project.display().to_string();
        ClientSession::open(transport, &project, "t", "h", None).unwrap()
    }

    /// The inner backends that run.
    fn backends(&self) -> Vec<String> {
        let run = format!("{}/run/", self.dir.path().canonicalize().unwrap().display());
        processes()
            .into_iter()
            .filter(|(_, _, line)| line.contains(&run) && line.contains("--workspace"))
            .map(|(pid, _, _)| pid)
            .collect()
    }

    /// The ids of the workspace's running containers: a project's container has the same name at each
    /// start, but never the same id.
    fn containers(&self) -> Vec<String> {
        let made = self.engine.running_made();
        let engine = DockerHost::Unix(self.engine.socket.clone());
        let all = engine.containers().unwrap().into_iter();
        let up = all.filter(|c| c.state == "running" && made.contains(&c.name));
        up.map(|c| c.id).collect()
    }

    /// Who started the program that left `name`.
    fn starter(&self, name: &str) -> String {
        let file = self.dir.path().join("started").join(name);
        wait(name, || std::fs::read_to_string(&file).ok())
            .trim()
            .to_owned()
    }
}

struct Server {
    child: Kill,
    said: Arc<Mutex<Vec<String>>>,
    secret: String,
}

impl Server {
    fn pid(&self) -> String {
        self.child.0.id().to_string()
    }
}

/// Process id, parent and command line of everything that runs.
fn processes() -> Vec<(String, String, String)> {
    let mut ps = Command::new("ps");
    let out = ps.args(["-axww", "-o", "pid=,ppid=,command="]).output();
    let out = out.unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut all = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let mut next = || words.next().unwrap_or_default().to_owned();
        all.push((next(), next(), line.to_owned()));
    }
    all
}

fn wait<T>(what: &str, mut done: impl FnMut() -> Option<T>) -> T {
    wait_told(what, || done().ok_or_else(|| "nothing".to_owned()))
}

/// As [`wait`], and says what came instead the last time.
fn wait_told<T>(what: &str, mut done: impl FnMut() -> Result<T, String>) -> T {
    let since = Instant::now();
    loop {
        let instead = match done() {
            Ok(found) => return found,
            Err(e) => e,
        };
        assert!(since.elapsed() < WAIT, "not in time: {what}; {instead}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Starts the workspace as a person does, and waits until it runs.
fn run_workspace(s: &ClientSession, server: &Server) {
    wait("a start", || match s.call("container.start", json!({})) {
        Ok(v) => Some(v),
        // What the server before this one left is removed first.
        Err(e) if e.message.contains("clearing away") => None,
        Err(e) => panic!("{e}"),
    });
    wait("a workspace that runs", || {
        let v = s.call("container.status", json!({})).unwrap();
        assert_ne!(v["state"], "failed", "{v} {:#?}", server.said.lock());
        (v["state"] == "running").then_some(())
    });
}

fn stream_of(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap()).unwrap()
}

/// What stream `id` carries until `needle` is in it.
fn read_until(s: &ClientSession, id: u32, needle: &str) -> String {
    let conn = s.connection().unwrap();
    let mut all = Vec::new();
    wait(needle, || {
        all.extend(conn.read_stream(id, Duration::from_millis(100)).0);
        let text = String::from_utf8_lossy(&all).into_owned();
        text.contains(needle).then_some(text)
    })
}

/// The addresses process `pid` listens on for TCP connections.
fn listeners(pid: &str) -> Option<Vec<String>> {
    let arguments = ["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-Fn", "-p", pid];
    let out = Command::new("lsof").args(arguments).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let names = text.lines().filter_map(|l| l.strip_prefix('n'));
    Some(names.map(str::to_owned).collect())
}

/// AK-22: over wss a person's terminal, run, debugger and language server are programs of the backend in
/// the workspace, which listens on no port, and the server has no child; the language server sees text
/// nobody saved. AK-29: neither the log nor the engine learns what was typed, edited or printed, nor
/// the credential. AK-28, AK-31: the next server removes what a killed one left before it starts
/// anything, and one that is asked to end leaves nothing.
#[test]
fn the_server_process_runs_nothing_itself_and_a_killed_one_leaves_nothing_for_long() {
    if Command::new("python3").arg("-V").output().is_err() {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "the fake language server and debug adapter need python3"
        );
        eprintln!("skipped: the fake language server and debug adapter need python3");
        return;
    }
    let w = World::new();
    let project = w.project();
    let server = w.server();
    let mut ada = w.window(&server);
    run_workspace(&ada, &server);
    let backends = w.backends();
    assert_eq!(backends.len(), 1, "{backends:?}");

    // A terminal, with input.
    let term = ada.call("term.open", json!({})).unwrap();
    let conn = ada.connection().unwrap();
    let stream = stream_of(&term["stream"]);
    conn.open_sending(stream);
    let line = format!(": {TYPED}; echo $PPID > parent.new && mv parent.new parent\n");
    conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    let parent = wait("the terminal", || {
        std::fs::read_to_string(project.join("parent")).ok()
    });
    assert!(backends.contains(&parent.trim().to_owned()), "{parent}");

    // A run, with its output.
    let run = ada.call("run.start", json!({"name": "hello"})).unwrap();
    let said = read_until(&ada, stream_of(&run["stdout"]), "\n");
    assert!(said.contains(PRINTED), "{said}");
    let parent = said.split_whitespace().last().unwrap().to_owned();
    assert!(backends.contains(&parent), "{said}");

    // The language server, about text that is not saved.
    ada.open_doc("a.c").unwrap();
    let edit = Op {
        at: 0,
        delete: 0,
        insert: format!("int {EDITED};\n"),
    };
    ada.edit("a.c", &[edit]).unwrap();
    assert!(ada.settle(WAIT));
    let at = json!({"doc": "a.c", "line": 0, "character": 5});
    wait_told("the language server's answer", || {
        let hover = ada.call("lsp.hover", at.clone());
        let hover = hover.map_err(|e| format!("{:?}: {e}", e.code))?;
        let hover = hover.to_string();
        hover.contains(EDITED).then_some(()).ok_or(hover)
    });
    assert!(backends.contains(&w.starter("clangd")));
    let disk = std::fs::read_to_string(project.join("a.c")).unwrap();
    assert_eq!(disk, "int one;\n");

    // The debugger.
    let debug = ada.call("dap.start", json!({"adapter": "lldb-dap"}));
    let debug = debug.unwrap();
    let stream = stream_of(&debug["stream"]);
    conn.open_sending(stream);
    let ask = json!({"seq": 7, "type": "request", "command": "initialize"}).to_string();
    let ask = format!("Content-Length: {}\r\n\r\n{ask}", ask.len());
    conn.send_data(stream, ask.as_bytes(), WAIT).unwrap();
    read_until(&ada, stream, "\"request_seq\": 7");
    assert!(backends.contains(&w.starter("lldb-dap")));

    // With all of it running: nothing is the server's, and nothing inside listens.
    let pid = server.pid();
    let own: Vec<_> = processes()
        .into_iter()
        .filter(|(_, parent, _)| *parent == pid)
        .collect();
    assert_eq!(own, []);
    if let Some(all) = listeners(&pid) {
        let port = format!(":{}", w.port);
        // The control: `lsof` sees the server's own port.
        assert!(all.iter().any(|a| a.ends_with(&port)), "{all:?}");
        assert_eq!(listeners(&backends[0]).unwrap(), [""; 0]);
    }

    let asked = w.engine.bodies().join("\n") + &w.engine.requests.lock().unwrap().join("\n");
    let log = crate::sealed_audit(&w.data);
    for action in ["container.start", "term.open", "run.start", "dap.start"] {
        assert!(log.contains(action), "{action} is not in {log}");
    }
    let heard = server.said.lock().unwrap().join("\n");
    for secret in [TYPED, EDITED, PRINTED, &server.secret] {
        assert!(!log.contains(secret), "{secret} is in the log");
        assert!(!asked.contains(secret), "the engine got {secret}");
        assert!(!heard.contains(secret), "{secret} is in the output");
    }

    // Killed, it stops nothing; the next one does, before anything starts.
    let left = w.containers();
    assert_eq!(left.len(), 2, "container and gateway: {left:?}");
    drop(ada);
    drop(server);
    assert_eq!(w.containers(), left);
    let mut server = w.server();
    let ada = w.window(&server);
    run_workspace(&ada, &server);
    let now = w.containers();
    assert_eq!(now.len(), 2, "{now:?}");
    assert!(!now.iter().any(|n| left.contains(n)), "{now:?} {left:?}");
    assert!(crate::sealed_audit(&w.data).contains("server started again"));

    // Asked to end, it takes its workspace along and says that all went well.
    let mut kill = Command::new("kill");
    assert!(
        kill.args(["-TERM", &server.pid()])
            .status()
            .unwrap()
            .success()
    );
    let ended = wait("the end of the server", || {
        server.child.0.try_wait().unwrap()
    });
    assert_eq!(ended.code(), Some(0), "{:#?}", server.said.lock());
    assert_eq!(w.engine.running_made(), Vec::<String>::new());
    assert!(crate::sealed_audit(&w.data).contains("the server shuts down"));
}

/// AK-28, behaviour 71: a server that starts no workspaces any more still removes what a killed one left,
/// before it serves the project; while the engine does not answer, only that project is not served, and
/// both people and the operator are told.
#[test]
fn a_server_that_is_switched_off_removes_what_a_killed_one_left() {
    let w = World::new();
    let other = w.data.join("projects/other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("b.c"), "int two;\n").unwrap();
    let read = |s: &ClientSession, path: &str| s.call("fs.read", json!({ "path": path }));

    let server = w.server();
    let ada = w.window(&server);
    run_workspace(&ada, &server);
    drop(ada);
    drop(server);
    assert_eq!(w.containers().len(), 2, "container and gateway");
    let server = w.server_switched_off();
    // Before the first answer, not some time later.
    assert_eq!(w.containers(), Vec::<String>::new());
    let ada = w.window(&server);
    assert_eq!(read(&ada, "a.c").unwrap()["text"], "int one;\n");
    assert!(ada.call("container.start", json!({})).is_err());
    assert!(crate::sealed_audit(&w.data).contains("server started again"));
    drop(ada);
    drop(server);

    // The same with an engine that does not answer.
    let server = w.server();
    let ada = w.window(&server);
    run_workspace(&ada, &server);
    drop(ada);
    drop(server);
    w.engine.go_away();
    let server = w.server_switched_off();
    let (ada, ben) = (w.window(&server), w.window_on(&server, &other));
    assert_eq!(read(&ben, "b.c").unwrap()["text"], "int two;\n");
    let search = json!({"query": "one"});
    for (method, params) in [
        ("fs.read", json!({"path": "a.c"})),
        ("fs.list", json!({})),
        ("doc.open", json!({"path": "a.c"})),
        ("search.text", search),
        ("git.status", json!({})),
        ("room.status", json!({})),
    ] {
        let e = ada.call(method, params).expect_err(method);
        assert!(e.message.starts_with("workspace-failed"), "{method}: {e}");
        assert!(!e.message.contains(&w.data.display().to_string()), "{e}");
    }
    let said = server.said.lock().unwrap().join("\n");
    assert!(said.contains("demo is not served until"), "{said}");
    assert!(!said.contains("other is not served"), "{said}");
    w.engine.come_back().unwrap();
    wait("the project", || read(&ada, "a.c").ok());
    assert_eq!(w.containers(), Vec::<String>::new());
    drop((ada, ben));
    drop(server);

    // The engine that is set now cannot say what the one before it still runs.
    let server = w.server();
    let ada = w.window(&server);
    run_workspace(&ada, &server);
    drop(ada);
    drop(server);
    let list = w.data.join("usage/running.json");
    let text = std::fs::read_to_string(&list).unwrap();
    let own = json!(w.engine.socket).to_string();
    assert!(text.contains(&own), "{own}: {text}");
    std::fs::write(&list, text.replace(&own, "\"/run/other.sock\"")).unwrap();
    let server = w.server_switched_off();
    let e = read(&w.window(&server), "a.c").unwrap_err();
    assert!(e.message.starts_with("workspace-failed"), "{e}");
    let said = server.said.lock().unwrap().join("\n");
    assert!(said.contains("the engine at /run/other.sock"), "{said}");
    assert_eq!(w.containers().len(), 2);
}
