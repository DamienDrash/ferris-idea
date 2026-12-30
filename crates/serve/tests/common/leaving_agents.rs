//! Shared by the test programs of `ferris-idea-serve` and `ferris-idea` (`SPEC-0393` AK-4): a
//! project with an agent that starts programs of its own, and how many of them the system still
//! runs. It is no test program itself.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The agent itself and the three programs it starts.
pub const PROCESSES: usize = 4;

/// A project, its settings and one configured agent.
pub struct Scene {
    /// Holds the project, its settings and whatever else a test puts beside them.
    pub dir: PathBuf,
    pub project: PathBuf,
    /// How long the agent's programs sleep: the number is in the command line of the agent and of
    /// all its programs and of nothing else, also inside the sandbox of Linux, whose process
    /// numbers are others.
    mark: String,
}

impl Scene {
    /// An agent that ends with its input, or, `stubborn`, one that goes on and ignores SIGTERM. One
    /// of its programs is in its group, one ignores SIGTERM and one leaves the group.
    pub fn new(stubborn: bool) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        // Seconds: macOS sleeps for no number beyond 32 bits.
        let mark = format!("7{:06}{n:02}", std::process::id() % 1_000_000);
        let dir = std::env::temp_dir().join(format!("ferris-idea-leaving-{mark}"));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let project = dir.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let config = dir.join("config");
        std::fs::create_dir_all(&config).unwrap();
        let fake = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../core/tests/fixtures/fake-acp-agent.sh")
            .canonicalize()
            .unwrap();
        let (first, last) = if stubborn {
            ("trap '' TERM\n", "\nwhile :; do /bin/sleep 1; done")
        } else {
            // Something after the agent's part: else the shell becomes that part, without the mark.
            ("", "\nexit $?")
        };
        let script = format!(
            "{first}/bin/sleep {mark} &\n(trap '' TERM; exec /bin/sleep {mark}) &\n\
             set -m; /bin/sleep {mark} & set +m\n/bin/sh \"$0\"{last}"
        );
        std::fs::write(
            config.join("agent-permissions.toml"),
            format!("[[workspace]]\npath = {project:?}\nallow = [\"agents\"]\n"),
        )
        .unwrap();
        std::fs::write(config.join("settings.toml"), "[ai]\nenabled = true\n").unwrap();
        // A JSON string is a TOML string as well.
        std::fs::write(
            config.join("agent-host.toml"),
            format!(
                "[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"-c\", {}, {}]\n",
                json!(script),
                json!(fake)
            ),
        )
        .unwrap();
        Self { dir, project, mark }
    }

    /// `program`, with the settings of this scene.
    pub fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut c = Command::new(program);
        c.env("FERRIS_IDEA_CONFIG_DIR", self.dir.join("config"))
            .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        c
    }

    /// The numbers of the agent's processes that run now.
    pub fn running(&self) -> Vec<u32> {
        let out = Command::new("/bin/ps")
            .args(["-A", "-ww", "-o", "pid=,stat=,args="])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| l.contains(&self.mark))
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                let pid = w.next()?.parse().ok()?;
                (!w.next()?.starts_with('Z')).then_some(pid)
            })
            .collect()
    }

    /// The agent and all its programs run.
    pub fn wait_until_running(&self) {
        let until = Instant::now() + Duration::from_secs(20);
        while self.running().len() < PROCESSES {
            assert!(Instant::now() < until, "only {:?} run", self.running());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// What still runs once the server is gone; a moment for the system to clear what was killed.
    pub fn left(&self) -> Vec<u32> {
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            let left = self.running();
            if left.is_empty() || Instant::now() > until {
                return left;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Scene {
    /// A failed test leaves nothing on the machine either.
    fn drop(&mut self) {
        for pid in self.running() {
            let _ = send_signal("KILL", pid);
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn send_signal(name: &str, pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-s", name, &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Waits until `server` ended by itself, and says whether with status 0.
pub fn ended(server: &mut Child) -> bool {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = server.try_wait().unwrap() {
            return status.success();
        }
        if Instant::now() > until {
            let _ = server.kill();
            let _ = server.wait();
            panic!("the server did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the agent was started. Elsewhere than on macOS there may be no sandbox to start it in
/// (`SPEC-0348` behaviour 40); the test then says so and ends early.
pub fn hosted(answer: &str) -> bool {
    if answer.contains("\"hosted\"") {
        return true;
    }
    assert!(
        !cfg!(target_os = "macos") && answer.contains("sandbox"),
        "{answer}"
    );
    eprintln!("no agent is started here: {answer}");
    false
}

/// An MCP server on standard input and output, with its client's ends of both.
pub struct Mcp {
    pub server: Child,
    pub stdin: Option<std::process::ChildStdin>,
    _stdout: BufReader<std::process::ChildStdout>,
}

impl Mcp {
    /// Starts `command` and through it the agent; `None` where no agent can be hosted.
    pub fn with_agent(mut command: Command) -> Option<Self> {
        let mut server = command.spawn().unwrap();
        let mut stdin = server.stdin.take().unwrap();
        let mut stdout = BufReader::new(server.stdout.take().unwrap());
        let mut ask = |message: Value| {
            writeln!(stdin, "{message}").unwrap();
            while let Some(id) = message.get("id") {
                let mut line = String::new();
                assert!(stdout.read_line(&mut line).unwrap() > 0, "no answer {id}");
                let answer: Value = serde_json::from_str(&line).unwrap();
                if answer.get("id") == Some(id) {
                    return answer;
                }
            }
            Value::Null
        };
        ask(
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "leaving", "version": "0"}}}),
        );
        ask(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        let answer = ask(
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "agent_host_start", "arguments": {"agent": "fake", "dry_run": false}}}),
        );
        let text = answer["result"]["content"][0]["text"]
            .as_str()
            .map_or_else(|| answer.to_string(), str::to_owned);
        let mut mcp = Self {
            server,
            stdin: Some(stdin),
            _stdout: stdout,
        };
        if hosted(&text) {
            return Some(mcp);
        }
        mcp.stdin.take();
        let _ = mcp.server.wait();
        None
    }
}

/// AK-4 for the MCP server `mcp` starts in a scene: the client goes, or a signal comes.
pub fn an_mcp_server_ends_its_agents(mcp: impl Fn(&Scene) -> Command) {
    for (how, stubborn) in [
        ("client", false),
        ("client", true),
        ("TERM", true),
        ("INT", false),
        ("HUP", false),
    ] {
        let scene = Scene::new(stubborn);
        let Some(mut m) = Mcp::with_agent(mcp(&scene)) else {
            return;
        };
        scene.wait_until_running();
        if how == "client" {
            m.stdin.take();
        } else {
            assert!(send_signal(how, m.server.id()));
        }
        let as_asked = ended(&mut m.server);
        assert_eq!(
            scene.left(),
            Vec::<u32>::new(),
            "{how}, stubborn {stubborn}"
        );
        assert!(as_asked, "{how}: status");
    }
}
