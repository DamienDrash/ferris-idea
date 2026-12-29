//! `SPEC-0393` behaviours 11 and 14: stopping an agent, and every way Ferris IDEA ends, ends the
//! agent and what it started, and nothing else. Its own test binary: ending all agents would end
//! other tests' agents, and a deadline ends the process.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use ferris_idea_core::agent_host::{self, AgentDef, AgentHost, AgentState};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-agent.sh"
);

/// Starts a program in its own group, one that leaves the group (`set -m`) and one that ignores
/// SIGTERM, notes their numbers, and is then the fake ACP agent.
const WITH_PROGRAMS: &str = r#"/bin/sleep 300 & a=$!
(trap '' TERM; exec /bin/sleep 301) & b=$!
set -m; /bin/sleep 302 & c=$!; set +m
echo $$ $a $b $c > pids.txt
/bin/sh "$0""#;

/// The same, but the agent itself goes on when its input ends and ignores SIGTERM.
const STUBBORN: &str = r#"trap '' TERM
/bin/sleep 300 & a=$!
echo $$ $a > pids.txt
/bin/sh "$0"
while :; do /bin/sleep 1; done"#;

/// On Linux the numbers in `pids.txt` are those of the sandbox's own PID namespace, so the
/// processes are looked for by what they run instead.
fn running(pid: u32) -> bool {
    let out = Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    !stat.is_empty() && !stat.starts_with('Z')
}

fn gone(pids: &[u32]) -> bool {
    let until = Instant::now() + Duration::from_secs(5);
    while pids.iter().any(|p| running(*p)) {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Whether agents can be hosted here: always on macOS; elsewhere only where the sandbox can be
/// applied (`SPEC-0348` behaviour 40), else the test says why it ends early.
fn hostable() -> bool {
    match agent_host::sandbox_ready() {
        Ok(()) => true,
        Err(why) => {
            if cfg!(target_os = "macos") {
                panic!("macOS always has a sandbox: {why}");
            }
            eprintln!("no agent is started here, its sandbox cannot be applied: {why}");
            false
        }
    }
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ferris-idea-ends-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

/// Starts the agent `script` and waits until it is ready: its id and the numbers it noted, as
/// the system knows them.
fn started(host: &AgentHost, root: &Path, script: &str) -> (String, Vec<u32>) {
    let def = AgentDef {
        id: "fake".into(),
        name: None,
        command: "/bin/sh".into(),
        args: vec!["-c".into(), script.into(), FAKE.into()],
        env: vec![],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: false,
        adapter: Default::default(),
    };
    // As the window does at its start.
    agent_host::ending::agents_end_with_this_process();
    let plan = agent_host::plan(&def, root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 4).unwrap();
    let s = host
        .wait(&id, Duration::from_secs(30), |s| {
            s.state == AgentState::WaitingForInput
        })
        .unwrap();
    assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
    let noted: Vec<u32> = std::fs::read_to_string(root.join("pids.txt"))
        .unwrap()
        .split_whitespace()
        .map(|p| p.parse().unwrap())
        .collect();
    let pids = if cfg!(target_os = "linux") {
        below(s.pid)
    } else {
        noted.clone()
    };
    assert!(pids.len() >= noted.len(), "{pids:?} for {noted:?}");
    assert!(pids.iter().all(|p| running(*p)), "{pids:?}");
    (id, pids)
}

/// `pid` and every process below it.
fn below(pid: u32) -> Vec<u32> {
    let out = Command::new("/bin/ps")
        .args(["-A", "-o", "pid=,ppid="])
        .output()
        .unwrap();
    let rows: Vec<(u32, u32)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.parse().ok()?, w.next()?.parse().ok()?))
        })
        .collect();
    let mut all = vec![pid];
    let mut at = 0;
    while at < all.len() {
        let parent = all[at];
        all.extend(rows.iter().filter(|r| r.1 == parent).map(|r| r.0));
        at += 1;
    }
    all
}

/// A program of this test beside the agents: nothing that ends agents may touch it.
struct Bystander(Child);

impl Bystander {
    fn start() -> Self {
        Self(
            Command::new("/bin/sleep")
                .arg("303")
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }

    fn untouched(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}

impl Drop for Bystander {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// AK-4: Stop leaves neither the agent nor what it started, whether that stayed in its process
/// group, left it or ignores SIGTERM; another agent and a program beside it go on.
#[test]
fn stop_ends_the_agent_and_what_it_started() {
    if !hostable() {
        return;
    }
    let (root, other_root) = (folder("stop"), folder("other"));
    let (host, other) = (agent_host::shared(&root), agent_host::shared(&other_root));
    let mut beside = Bystander::start();
    let (kept, kept_pids) = started(&other, &other_root, WITH_PROGRAMS);

    let (id, pids) = started(&host, &root, WITH_PROGRAMS);
    let s = host.stop(&id).unwrap();
    assert!(s.exited, "{s:?}");
    let left: Vec<u32> = pids.iter().copied().filter(|p| running(*p)).collect();
    assert!(
        gone(&pids),
        "still running after Stop: {left:?} of {pids:?}"
    );

    let (id, pids) = started(&host, &root, STUBBORN);
    let begun = Instant::now();
    assert!(host.stop(&id).unwrap().exited);
    assert!(
        gone(&pids),
        "an agent that ignores everything is ended: {pids:?}"
    );
    assert!(
        begun.elapsed() < Duration::from_secs(20),
        "{:?}",
        begun.elapsed()
    );

    assert!(beside.untouched(), "a program that is no agent's was ended");
    assert!(
        kept_pids.iter().all(|p| running(*p)),
        "another agent was ended"
    );
    assert!(other.stop(&kept).unwrap().exited);
    assert!(gone(&kept_pids));
    for d in [root, other_root] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// AK-2 in part: a host that goes with its last holder takes its agent and what that started along.
#[test]
fn a_host_that_goes_leaves_nothing() {
    if !hostable() {
        return;
    }
    let root = folder("host");
    // Several times: the agent ends as soon as its input does, which must not hide its programs.
    for _ in 0..5 {
        let host = agent_host::shared(&root);
        let (_, pids) = started(&host, &root, WITH_PROGRAMS);
        drop(host);
        assert!(gone(&pids), "outlived their host: {pids:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// Runs the test `name` of this binary in a process of its own, which starts agents and ends by
/// itself; answers the agents' numbers it noted and how long it took.
fn in_a_process(name: &str, script: &str) -> (Vec<u32>, Duration) {
    let note = folder(&format!("note-{name}")).join("pids");
    let begun = Instant::now();
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("FERRIS_IDEA_AGENTS_END", &note)
        .env("FERRIS_IDEA_AGENTS_END_SCRIPT", script)
        .output()
        .unwrap();
    let took = begun.elapsed();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let pids = std::fs::read_to_string(&note)
        .unwrap_or_else(|e| panic!("{e}: {out:?}"))
        .split_whitespace()
        .map(|p| p.parse().unwrap())
        .collect();
    let _ = std::fs::remove_dir_all(note.parent().unwrap());
    (pids, took)
}

/// In the process of its own: an agent, its numbers noted for the test that watches.
fn inside(name: &str) -> Option<std::sync::Arc<AgentHost>> {
    let note = std::env::var_os("FERRIS_IDEA_AGENTS_END")?;
    let script = std::env::var("FERRIS_IDEA_AGENTS_END_SCRIPT").unwrap();
    let root = folder(name);
    let host = agent_host::shared(&root);
    let (_, pids) = started(&host, &root, &script);
    let pids: Vec<String> = pids.iter().map(ToString::to_string).collect();
    std::fs::write(note, pids.join(" ")).unwrap();
    Some(host)
}

/// AK-4: the deadline of a signal ends agents that ignore the end of their input, although
/// nothing else of the quit was carried out.
#[test]
fn the_deadline_ends_every_agent() {
    if let Some(_host) = inside("deadline") {
        assert!(ferris_idea_core::arm_signal_deadline());
        std::thread::sleep(Duration::from_secs(60));
        std::process::exit(3);
    }
    if !hostable() {
        return;
    }
    let mut beside = Bystander::start();
    for script in [STUBBORN, WITH_PROGRAMS] {
        let (pids, _) = in_a_process("the_deadline_ends_every_agent", script);
        assert!(gone(&pids), "outlived the program: {pids:?}");
    }
    assert!(beside.untouched());
}

/// AK-4: a quit that is carried out ends every agent in time, and starts no other.
#[test]
fn a_quit_ends_every_agent() {
    if let Some(host) = inside("quit") {
        let grace = agent_host::ending::Grace::QUIT;
        let begun = Instant::now();
        ferris_idea_core::end_started_programs(grace);
        assert!(
            begun.elapsed() < ferris_idea_core::SIGNAL_DEADLINE,
            "{:?}",
            begun.elapsed()
        );
        assert!(host.list().iter().all(|s| s.exited || !running(s.pid)));
        let def = AgentDef {
            id: "late".into(),
            name: None,
            command: "/bin/sh".into(),
            args: vec![FAKE.into()],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: false,
            adapter: Default::default(),
        };
        let root = folder("late");
        let late = AgentHost::new(&root);
        let plan = agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let why = late.start(&def, plan, 4).unwrap_err();
        assert!(why.contains("Ferris IDEA is quitting"), "{why}");
        std::process::exit(0);
    }
    if !hostable() {
        return;
    }
    let mut beside = Bystander::start();
    for script in [STUBBORN, WITH_PROGRAMS] {
        let (pids, _) = in_a_process("a_quit_ends_every_agent", script);
        assert!(gone(&pids), "outlived the program: {pids:?}");
    }
    assert!(beside.untouched());
}
