//! A harmless program in the place of an agent in a terminal.
#![allow(dead_code)]

use std::any::Any;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_core::agent_terminals::{Program, Terminal, TerminalAgent};
use ferris_idea_core::terminal_agents::{self, Mode, Registry};

pub const LIMIT: Duration = Duration::from_secs(20);

/// Ignores the end of its terminal and SIGTERM, and has started another in a group of its own.
pub const STUBBORN: &str = "trap '' HUP TERM; set -m
    sh -c 'while :; do sleep 1; done' & echo $! > child
    while :; do sleep 1; done";

/// The program. It is never reaped here, so its number stays its own.
struct Fake {
    child: Child,
    front: Arc<AtomicBool>,
}

impl Program for Fake {
    fn pid(&self) -> Option<u32> {
        Some(self.child.id())
    }
    fn hold(&self) -> Option<Box<dyn Any + Send + Sync>> {
        Some(Box::new(()))
    }
    fn runs_in_front(&self) -> bool {
        self.front.load(Ordering::SeqCst)
    }
}

pub struct Started {
    pub root: PathBuf,
    pub agent: TerminalAgent,
    pub sessions: Arc<Registry>,
    pub front: Arc<AtomicBool>,
    pub pid: u32,
    events: PathBuf,
}

/// A folder of its own for `name`.
pub fn folder(name: &str) -> PathBuf {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ferris-at-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `script` runs as the terminal's program of a new session in a project of its own.
pub fn start(name: &str, script: &str) -> Started {
    let root = folder(name);
    let settings = folder("settings");
    let sessions = terminal_agents::shared(&root);
    let session = sessions.start(&settings, Mode::Manual, None).unwrap();
    let child = Command::new("/bin/sh")
        .args(["-c", script])
        .current_dir(&root)
        .process_group(0)
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let front = Arc::new(AtomicBool::new(true));
    let events = std::fs::read_dir(settings.join(terminal_agents::SESSIONS_DIR))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "events"))
        .unwrap();
    let mut agent = TerminalAgent::new(sessions.clone(), session.id, session.guard);
    let pid = child.id();
    agent.started(Arc::new(Fake {
        child,
        front: front.clone(),
    }));
    Started {
        root,
        agent,
        sessions,
        front,
        pid,
        events,
    }
}

impl Started {
    /// Claude Code reports `event` through its hook.
    pub fn reports(&self, event: &str) {
        report(&self.events, event);
    }

    pub fn events(&self) -> PathBuf {
        self.events.clone()
    }

    /// Its process and the one it started.
    pub fn pids(&self) -> Vec<u32> {
        let file = self.root.join("child");
        let mut child = None;
        until("its child runs", || {
            child = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| t.trim().parse().ok());
            child.is_some()
        });
        vec![self.pid, child.unwrap()]
    }

    /// As its window hands it over, with a mark in the place of the terminal.
    pub fn handed_over(self) -> Terminal {
        Terminal {
            agent: self.agent,
            terminal: Box::new("its screen"),
        }
    }
}

pub fn report(events: &Path, event: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(events)
        .unwrap();
    writeln!(file, r#"{{"hook_event_name":"{event}","prompt":"fix it"}}"#).unwrap();
}

/// Whether `pid` still runs; one that ended and was not reaped does not.
pub fn alive(pid: u32) -> bool {
    let out = Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    !stat.is_empty() && !stat.starts_with('Z')
}

pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + LIMIT;
    while !done() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
