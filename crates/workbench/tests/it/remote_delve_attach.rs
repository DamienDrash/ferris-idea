//! SPEC-0322 AK-18 and AK-24 through the window's debug path: Attach to Process in a remote
//! project with the Go row for `127.0.0.1:<port>` reaches a real headless Delve server on the
//! (in-process) host's loopback. The session stops at a breakpoint set in the stand-in folder,
//! the console says what Stop does to the server before the stop, Resume reaches the next round,
//! and Stop detaches: the program keeps running and the console says the server stays up. Skipped
//! without `go` and `dlv` (`FERRIS_IDEA_REQUIRE_TOOLS` makes that fail). SPEC-0322 behaviour 12:
//! a container port published on every interface is refused with the host's fix.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use ferris_idea_debugger::{Runtime, SourceBreakpoint};
use ferris_idea_workbench::debug_model::{Command as Debug, Controller, Kind, Launch, Update};

const SERVER: &str = "package main

import (
\t\"fmt\"
\t\"os\"
\t\"time\"
)

func main() {
\t_ = os.WriteFile(\"pid\", []byte(fmt.Sprint(os.Getpid())), 0o600)
\tfor i := 0; i < 6000; i++ {
\t\tn := i * 2
\t\t_ = os.WriteFile(\"count.tmp\", []byte(fmt.Sprint(i)), 0o600)
\t\t_ = os.Rename(\"count.tmp\", \"count\")
\t\ttime.Sleep(20 * time.Millisecond)
\t\t_ = n
\t}
}
";

/// Line of `time.Sleep(…)` in [`SERVER`].
const SLEEP: u64 = 15;

const WAIT: Duration = Duration::from_secs(60);

/// The Delve server and the program below it, ended when the test is over.
struct Server(Child, PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(pid) = std::fs::read_to_string(&self.1)
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
        {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .status();
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn ready() -> bool {
    let dlv = ferris_idea_debugger::delve_binary().is_some();
    let go = Command::new("go").arg("version").output().is_ok();
    if dlv && go && ferris_idea_debugger::can_debug_unattended() {
        return true;
    }
    assert!(
        ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
        "dlv, go or unattended debugging missing"
    );
    eprintln!("skipped: dlv, go or unattended debugging missing");
    false
}

/// Builds [`SERVER`] in `project` and starts it under a headless multi-client Delve server.
fn delve_server(project: &Path) -> (Server, u16) {
    std::fs::write(project.join("go.mod"), "module srv\n\ngo 1.21\n").unwrap();
    std::fs::write(project.join("main.go"), SERVER).unwrap();
    let binary = project.join("srv");
    let built = Command::new("go")
        .args(["build", "-gcflags=all=-N -l", "-o"])
        .arg(&binary)
        .arg(".")
        .current_dir(project)
        .status()
        .is_ok_and(|s| s.success());
    assert!(built, "go build failed");
    let mut child = Command::new(ferris_idea_debugger::delve_binary().unwrap())
        .arg("exec")
        .arg(&binary)
        .args([
            "--headless",
            "--accept-multiclient",
            "--continue",
            "--api-version=2",
            "--listen=127.0.0.1:0",
        ])
        .current_dir(project)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let server = Server(child, project.join("pid"));
    // "API server listening at: 127.0.0.1:<port>"
    let port = BufReader::new(stdout)
        .lines()
        .map_while(Result::ok)
        .find_map(|l| {
            l.split("127.0.0.1:")
                .nth(1)
                .and_then(|p| p.trim().parse().ok())
        })
        .expect("the Delve server named no port");
    (server, port)
}

/// The loop's round, as the program last wrote it. The program renames a whole file over
/// `count`: `os.WriteFile` alone truncates before it writes, and a read between the two found an
/// empty file, round 0, while the program ran on.
fn round(project: &Path) -> u64 {
    std::fs::read_to_string(project.join("count"))
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or_default()
}

/// Updates until `done` holds for one of them; all of them, in order.
fn until(debug: &Controller, what: &str, done: impl Fn(&Update) -> bool) -> Vec<Update> {
    let t0 = Instant::now();
    let mut seen = Vec::new();
    while t0.elapsed() < WAIT {
        for u in debug.poll() {
            if let Update::Failed(why) = &u {
                panic!("{what}: the session failed: {why}; before: {seen:?}");
            }
            let hit = done(&u);
            seen.push(u);
            if hit {
                return seen;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{what}: not within {WAIT:?}; seen: {seen:?}");
}

fn console(updates: &[Update]) -> String {
    updates
        .iter()
        .filter_map(|u| match u {
            Update::Output(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

/// Local `name` of a stop.
fn local(update: &Update, name: &str) -> i64 {
    let Update::Stopped { locals, .. } = update else {
        panic!("not a stop: {update:?}");
    };
    locals
        .iter()
        .find(|v| v.name == name)
        .and_then(|v| v.value.parse().ok())
        .unwrap_or_else(|| panic!("no local {name}: {locals:?}"))
}

#[test]
fn the_window_attaches_to_a_headless_delve_server_on_the_host() {
    use ferris_idea_remote::{LiveProject, Timing, inprocess::InProcessProject};
    if !ready() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("ferris-idea-wb-rdlv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::create_dir_all(dir.join("stand-in")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let project = dir.join("project");
    let stand_in = dir.join("stand-in");
    let (server, port) = delve_server(&project);
    let setup: ferris_idea_remote::inprocess::Setup = std::sync::Arc::new(|b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let opened = InProcessProject::open_with(
        "delve-host",
        &project,
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(opened), Timing::default());

    // What the dialog's Go row for `127.0.0.1:<port>` hands the workbench (behaviour 17).
    let rows = ferris_idea_workbench::attach_rows(&[], &format!("127.0.0.1:{port}"));
    let row = rows
        .iter()
        .find(|r| r.runtime == Runtime::Go)
        .expect("a Go row");
    let target = row.target.clone().unwrap();
    let attach = serde_json::json!({ "kind": "address", "host": "127.0.0.1", "port": port });

    // Breakpoints of the window are set in the stand-in folder (behaviour 14).
    let main_go = stand_in.join("main.go");
    let breakpoints = BTreeMap::from([(
        main_go.clone(),
        vec![SourceBreakpoint {
            line: SLEEP,
            ..Default::default()
        }],
    )]);
    let debug = Controller::start(Launch {
        kind: Kind::of_runtime(Runtime::Go),
        adapter: Vec::new(),
        interpreter: None,
        program: PathBuf::from(target.to_string()),
        args: Vec::new(),
        cwd: PathBuf::new(),
        env: BTreeMap::new(),
        breakpoints,
        prepare: String::new(),
        special: Default::default(),
        attach: None,
        browser: None,
        remote: Some(ferris_idea_workbench::RemoteLaunch {
            live: live.clone(),
            stand_in: stand_in.clone(),
            root: String::new(),
            attach: Some(attach),
            target_root: None,
        }),
    });

    // The explanation comes before the first stop; the stop is in the stand-in folder.
    let seen = until(&debug, "the first stop", |u| {
        matches!(u, Update::Stopped { .. })
    });
    assert!(
        console(&seen).contains(ferris_idea_debugger::DELVE_SERVER_NOTE.trim()),
        "{seen:?}"
    );
    let stop = seen.last().unwrap();
    let Update::Stopped { frames, .. } = stop else {
        unreachable!()
    };
    assert_eq!(frames[0].line, SLEEP as i64, "{frames:?}");
    assert_eq!(
        frames[0].path.as_deref(),
        Some(main_go.as_path()),
        "{frames:?}"
    );
    let first = local(stop, "n");

    // Resume: the next stop is the loop's next round.
    debug.send(Debug::Continue);
    let seen = until(&debug, "the next stop", |u| {
        matches!(u, Update::Stopped { .. })
    });
    assert_eq!(local(seen.last().unwrap(), "n"), first + 2);

    // Stop detaches; the program goes on without the breakpoint; the server stays up
    // (SPEC-0322 v13 behaviour 10, #1414).
    debug.send(Debug::Stop);
    let seen = until(&debug, "the detach", |u| matches!(u, Update::Detached));
    let said = console(&seen);
    assert!(
        said.contains(&format!(
            "the Delve server at 127.0.0.1:{port} on the host stays up"
        )) && said.contains("the program keeps running"),
        "{said}"
    );
    let before = round(&project);
    std::thread::sleep(Duration::from_millis(600));
    let after = round(&project);
    assert!(
        after > before,
        "the program does not run on: {before} -> {after}"
    );

    live.disconnect();
    drop(server);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0322 behaviour 12 through the window's debug path: attaching to a container whose debug
/// port is published on every interface fails, and what the window says carries the host's fix,
/// `-p 127.0.0.1:<port>:<port>`. The host's `docker` is a stand-in that answers `inspect`.
#[test]
fn an_open_container_port_is_refused_with_the_fix() {
    use std::os::unix::fs::PermissionsExt;

    use ferris_idea_remote::{LiveProject, Timing, inprocess::InProcessProject};
    let dir = std::env::temp_dir().join(format!("ferris-idea-wb-rdock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::create_dir_all(dir.join("stand-in")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let docker = dir.join("docker");
    std::fs::write(
        &docker,
        "#!/bin/sh\ncat <<'EOF'\n[{\"NetworkSettings\": {\"Ports\": {\"5678/tcp\": \
         [{\"HostIp\": \"0.0.0.0\", \"HostPort\": \"5678\"}]}}, \"Mounts\": []}]\nEOF\n",
    )
    .unwrap();
    std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o700)).unwrap();
    let program = docker.to_string_lossy().into_owned();
    let setup: ferris_idea_remote::inprocess::Setup = std::sync::Arc::new(move |b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                docker_program: Some(program.clone()),
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let opened = InProcessProject::open_with(
        "docker-host",
        &dir.join("project"),
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(opened), Timing::default());
    let attach = serde_json::json!({ "kind": "docker", "container": "api", "port": 5678 });
    let debug = Controller::start(Launch {
        kind: Kind::of_runtime(Runtime::Python),
        adapter: Vec::new(),
        interpreter: None,
        program: PathBuf::from("docker:api:5678"),
        args: Vec::new(),
        cwd: PathBuf::new(),
        env: BTreeMap::new(),
        breakpoints: BTreeMap::new(),
        prepare: String::new(),
        special: Default::default(),
        attach: None,
        browser: None,
        remote: Some(ferris_idea_workbench::RemoteLaunch {
            live: live.clone(),
            stand_in: dir.join("stand-in"),
            root: String::new(),
            attach: Some(attach),
            target_root: None,
        }),
    });
    let t0 = Instant::now();
    let why = loop {
        assert!(t0.elapsed() < WAIT, "the attach neither failed nor started");
        if let Some(why) = debug.poll().into_iter().find_map(|u| match u {
            Update::Failed(why) => Some(why),
            Update::Stopped { .. } | Update::Running => panic!("attached to an open port: {u:?}"),
            _ => None,
        }) {
            break why;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        why.contains("published on every interface") && why.contains("-p 127.0.0.1:5678:5678"),
        "{why}"
    );
    live.disconnect();
    let _ = std::fs::remove_dir_all(&dir);
}
