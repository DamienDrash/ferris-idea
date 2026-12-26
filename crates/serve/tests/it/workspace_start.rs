//! `SPEC-0386` AK-20, AK-26, AK-28 and AK-29 (the server's part of behaviours 51–60, 69a, 70 and 73,
//! M18.7 step 12): a workspace from the request that starts it to its removal, on the fake engine,
//! which runs the backend asked for as a process of this machine.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::session::BACKEND;
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_host::workspace::{InnerSession, Workspace};
use ferris_idea_operations::selfhost;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::workspaces::{Forwarded, Program, Project, Server};
use ferris_idea_session::{ErrorCode, Right, RpcError};
use serde_json::json;

pub(crate) const WAIT: Duration = Duration::from_secs(60);
pub(crate) const RUNNER: [Right; 3] = [Right::View, Right::Edit, Right::Run];
pub(crate) const PEER: &str = "person:7f3a:Ada Lovelace";

pub(crate) struct Setup {
    pub(crate) engine: FakeEngine,
    pub(crate) dir: tempfile::TempDir,
    pub(crate) records: Arc<Mutex<Vec<String>>>,
    pub(crate) written: Arc<AtomicBool>,
    /// Each record takes half a second to write.
    slow: Arc<AtomicBool>,
    /// Seconds the server's clock is ahead.
    pub(crate) ahead: Arc<AtomicU64>,
    pub(crate) server: Arc<Server>,
    pub(crate) project: Arc<Project>,
}

fn image(letter: &str) -> String {
    format!("ghcr.io/acme/ide@sha256:{}", letter.repeat(64))
}

/// A server with one project whose folder is at the same path inside; `more` ends the
/// `[workspaces]` table and `platform` names the backend's build when it is not the engine's.
pub(crate) fn setup(more: &str, platform: Option<&str>) -> Setup {
    // A socket's path must stay short, and an agent sees no project beneath its own `/tmp`.
    let dir = tempfile::tempdir_in("/var/tmp").unwrap();
    let root = dir.path().canonicalize().unwrap();
    let folder = root.join("data/projects/shop");
    std::fs::create_dir_all(folder.join(".devcontainer")).unwrap();
    std::fs::create_dir_all(root.join("run")).unwrap();
    let inside = folder.display().to_string();
    let file = json!({"image": image("b"), "workspaceFolder": inside,
        "workspaceMount": format!("type=bind,source=${{localWorkspaceFolder}},target={inside}")});
    let file = file.to_string();
    std::fs::write(folder.join(".devcontainer/devcontainer.json"), file).unwrap();

    let engine = FakeEngine::start(&root.join("d.sock")).unwrap();
    engine.workspaces();
    engine.offer_runtime("runsc");
    engine.has_image(&image("b"));
    engine.run_locally(BACKEND, env!("CARGO_BIN_EXE_ferris-idea-serve"));
    engine.run_locally(&inside, &inside);
    engine.run_locally("/tmp/", &format!("{}/run/", root.display()));

    let mut config = selfhost_of(&root, more);
    // `more` may hold an organisation of its own.
    config.max_role = ferris_idea_operations::org::Role::Runner;
    std::fs::create_dir_all(&config.data_dir).unwrap();
    let real = DockerHost::Unix(engine.socket.clone()).info().unwrap();
    let program = Program {
        path: env!("CARGO_BIN_EXE_ferris-idea-serve").into(),
        platform: platform.map_or(real.platform, str::to_owned),
    };
    let records = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::new(AtomicBool::new(true));
    let slow = Arc::new(AtomicBool::new(false));
    let (log, on, late) = (
        Arc::clone(&records),
        Arc::clone(&written),
        Arc::clone(&slow),
    );
    let audit = Arc::new(
        move |peer: &str, action: &str, target: &str, outcome: &str| {
            let line = format!("{peer} | {action} | {target} | {outcome}");
            if late.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(500));
            }
            log.lock().unwrap().push(line);
            on.load(Ordering::SeqCst)
        },
    );
    let ahead = Arc::new(AtomicU64::new(0));
    let server = Server::open(config, &program, audit, clock(&ahead)).unwrap();
    let project = server.project(&folder);
    Setup {
        engine,
        dir,
        records,
        written,
        slow,
        ahead,
        server,
        project,
    }
}

/// The real time and what `ahead` adds.
pub(crate) fn clock(ahead: &Arc<AtomicU64>) -> Box<dyn Fn() -> u64 + Send + Sync> {
    let ahead = Arc::clone(ahead);
    Box::new(move || {
        std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() + ahead.load(Ordering::SeqCst)
    })
}

pub(crate) fn gateway() -> String {
    format!("gateway_image = \"{}\"", image("a"))
}

/// AK-34 (behaviour 52a): the start that was asked right after says what the plan said, for every refusal of
/// the tests here; only the record of the start is not tried before.
fn same_as_planned(planned: Result<serde_json::Value, RpcError>, start: &RpcError) {
    match planned {
        Ok(plan) => match plan["refused"].as_str() {
            Some(why) if why.contains("clearing away") => {}
            Some(why) => assert!(start.message.ends_with(why), "{why} | {start}"),
            None => assert!(
                start.message == "workspace-starting" || start.message.contains("audit"),
                "{start}"
            ),
        },
        Err(e) if e.code == ErrorCode::Conflict => {}
        Err(e) => assert_eq!((e.code, &e.message), (start.code, &start.message)),
    }
}

impl Setup {
    pub(crate) fn until(&self, what: &str, done: impl Fn(&State) -> bool) -> State {
        let since = Instant::now();
        loop {
            let state = self.project.state();
            if done(&state) {
                return state;
            }
            let log = self.records.lock().unwrap().join("\n");
            assert!(since.elapsed() < WAIT, "not {what}: {state:?}\n{log}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Asks for a start once the server has cleared the engine, and answers what the caller gets.
    pub(crate) fn ask(&self, rights: &[Right]) -> String {
        let since = Instant::now();
        loop {
            let planned = self.project.plan_for(PEER, rights);
            let e = self.project.start_for(PEER, rights).unwrap_err();
            if !e.message.contains("clearing away") {
                same_as_planned(planned, &e);
                return e.message;
            }
            assert!(since.elapsed() < WAIT, "{}", e.message);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub(crate) fn run(&self) {
        assert_eq!(self.ask(&RUNNER), "workspace-starting");
        self.until("running", |s| *s == State::Running);
    }

    pub(crate) fn list(&self) -> String {
        let file = self.dir.path().join("data/usage/running.json");
        std::fs::read_to_string(file).unwrap()
    }

    pub(crate) fn nothing_left(&self) {
        assert_eq!(self.engine.running_made(), Vec::<String>::new());
        let private = |n: &String| *n != ferris_idea_netguard::gateway::UPLINK;
        let networks = self.engine.networks_made();
        assert_eq!(networks.into_iter().filter(private).count(), 0);
        assert!(!self.list().contains("shop"), "{}", self.list());
    }

    pub(crate) fn said(&self, what: &str) -> bool {
        self.records
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.contains(what))
    }

    pub(crate) fn backend_pids(&self) -> Vec<String> {
        let run = format!("{}/run/", self.dir.path().canonicalize().unwrap().display());
        let mut ps = Command::new("ps");
        let out = ps.args(["-axww", "-o", "pid=,command="]).output();
        let out = out.unwrap().stdout;
        let own = |l: &&str| l.contains(&run) && l.contains("--workspace");
        let text = String::from_utf8_lossy(&out).into_owned();
        let pid = |l: &str| l.split_whitespace().next().unwrap().to_owned();
        text.lines().filter(own).map(pid).collect()
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        for pid in self.backend_pids() {
            let _ = Command::new("kill").args(["-9", &pid]).status();
        }
        // The kept build is read-only.
        let data = self.dir.path().join("data");
        let _ = Command::new("chmod")
            .arg("-R")
            .arg("u+w")
            .arg(data)
            .status();
    }
}

/// AK-20, AK-29: ten requests at once make one container; the person's inner session runs a
/// program; the stop removes everything; the list, the engine and the records hold no name of a
/// person except the record's own actor.
#[test]
fn a_workspace_starts_once_serves_a_person_and_goes() {
    let s = setup(&gateway(), None);
    // The first one waits until the engine is cleared.
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    std::thread::scope(|t| {
        for _ in 0..10 {
            t.spawn(|| {
                if let Err(e) = s.project.start_for(PEER, &RUNNER) {
                    assert_eq!(e.message, "workspace-starting");
                    assert_eq!(e.code, ErrorCode::Unavailable);
                }
            });
        }
    });
    s.until("running", |s| *s == State::Running);
    s.project.start_for(PEER, &RUNNER).unwrap();
    assert_eq!(s.engine.running_made().len(), 2, "container and gateway");
    assert!(s.list().contains("person:7f3a") && !s.list().contains("Ada"));
    assert!(!s.engine.bodies().join("\n").contains("7f3a"));

    let inside = Forwarded(Arc::clone(&s.project));
    let session = InnerSession {
        session: "outer-1".into(),
        rights: RUNNER.to_vec(),
        seat: false,
    };
    let (conn, _events) = inside.attach(&session).unwrap();
    let marker = PathBuf::from(inside.root()).join("made-inside");
    let term = conn.call("term.open", json!({}), WAIT).unwrap();
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    conn.open_sending(stream);
    let line = format!("echo hello > '{}'\n", marker.display());
    conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    let since = Instant::now();
    while std::fs::read_to_string(&marker).unwrap_or_default() != "hello\n" {
        assert!(since.elapsed() < WAIT, "the terminal did not run");
        std::thread::sleep(Duration::from_millis(20));
    }

    let refused = s.project.stop_for(PEER, &[Right::View]).unwrap_err();
    assert_eq!(refused.code, ErrorCode::NotGranted);
    // Whoever sees that it stopped finds the record of it, however long that takes to write.
    s.slow.store(true, Ordering::SeqCst);
    assert!(s.project.stop_for(PEER, &RUNNER).unwrap());
    s.until("stopped", |s| *s == State::Stopped);
    assert!(s.said("asked for by person:7f3a"));
    s.nothing_left();
    assert!(!inside.running() && inside.attach(&session).is_err());
    let started = format!("shop: image {}", image("b"));
    assert!(s.said(&started) && s.said("runtime runsc") && s.said("egress entries 0"));
    let log = s.records.lock().unwrap().join("\n");
    assert!(
        !log.contains("hello") && !log.contains("made-inside"),
        "{log}"
    );
}

/// AK-20: each of these is refused with its reason and before the engine makes anything.
#[test]
fn a_start_that_cannot_be_verified_makes_nothing() {
    let refuse = |s: &Setup, rights: &[Right], want: &str| {
        let why = s.ask(rights);
        assert!(why.contains(want), "{why:?} does not say {want:?}");
        assert!(s.engine.created().is_empty() && s.engine.networks_made().is_empty());
        assert!(s.said("refused: "));
    };
    let s = setup(&gateway(), None);
    refuse(&s, &[Right::View, Right::Edit], "the role runner is needed");
    s.written.store(false, Ordering::SeqCst);
    refuse(&s, &RUNNER, "the audit log does not take");
    s.written.store(true, Ordering::SeqCst);

    let folder = s.dir.path().join("data/projects/shop");
    let file = folder.join(".devcontainer/devcontainer.json");
    std::fs::write(&file, r#"{"image": "alpine", "privileged": true}"#).unwrap();
    refuse(&s, &RUNNER, "privileged");
    std::fs::remove_file(&file).unwrap();
    refuse(&s, &RUNNER, "workspaces.default_image");
    let outside = s.dir.path().join("outside.json");
    std::fs::write(&outside, format!(r#"{{"image": "{}"}}"#, image("b"))).unwrap();
    std::os::unix::fs::symlink(&outside, &file).unwrap();
    refuse(&s, &RUNNER, "link");

    refuse(&setup("", None), &RUNNER, "gateway_image");
    let other = setup(&gateway(), Some("linux/riscv64"));
    refuse(&other, &RUNNER, "no backend build fits");
    s.engine.go_away();
    refuse(&s, &RUNNER, "workspace-failed");
}

/// Behaviour 73: what the project's own commands do to its file neither holds the start up nor changes the
/// record, which names the file the workspace was made from.
#[test]
fn a_project_that_replaces_its_file_meanwhile_starts_and_is_recorded_as_it_was() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    let file = folder.join(".devcontainer/devcontainer.json");
    let swap = folder.join("swap.sh");
    let line = format!("#!/bin/sh\nrm '{0}' && mkfifo '{0}'\n", file.display());
    std::fs::write(&swap, line).unwrap();
    crate::operations_cli::mode(&swap, 0o755);
    let mut plan: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    plan["postCreateCommand"] = json!([swap.display().to_string()]);
    std::fs::write(&file, plan.to_string()).unwrap();
    let was = ferris_idea_containers::devcontainer::session::hash(&file).unwrap();
    s.run();
    assert!(
        std::fs::read_dir(folder.join(".devcontainer"))
            .unwrap()
            .count()
            == 1
    );
    assert!(!std::fs::symlink_metadata(&file).unwrap().is_file());
    assert!(s.said(&format!("devcontainer.json {was} | started")));
    // A start of one that runs reads no file either.
    s.project.start_for(PEER, &RUNNER).unwrap();
}

/// AK-20: a step that fails takes everything back and says why; the next request starts again.
#[test]
fn a_failed_start_leaves_nothing_and_says_why() {
    let s = setup(&gateway(), None);
    s.engine.misbehave("the workspace is privileged");
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    let failed = s.until("failed", |s| matches!(s, State::Failed(_)));
    assert!(format!("{failed:?}").contains("privileged"), "{failed:?}");
    s.until("gone", |_| !s.list().contains("shop"));
    s.nothing_left();
    s.engine.misbehave("");
    s.run();
}

/// AK-34 (behaviours 48, 52a): while what ran may still be there, asking says that and nothing of the
/// project's file, which its programs could change.
#[test]
fn a_plan_reads_no_file_while_the_last_workspace_may_be_there() {
    let s = setup(&gateway(), None);
    let root = s.dir.path().canonicalize().unwrap();
    std::fs::write(root.join("data/usage/running.json"), "{ broken").unwrap();
    let mut config = selfhost_of(&root, &gateway());
    config.engine = root.join("nobody.sock");
    config.max_role = ferris_idea_operations::org::Role::Runner;
    let program = Program {
        path: env!("CARGO_BIN_EXE_ferris-idea-serve").into(),
        platform: "linux/amd64".into(),
    };
    let audit = Arc::new(|_: &str, _: &str, _: &str, _: &str| true);
    let ahead = Arc::new(AtomicU64::new(0));
    let server = Server::open(config, &program, audit, clock(&ahead)).unwrap();
    let project = server.project(&root.join("data/projects/shop"));
    let plan = project.plan_for(PEER, &RUNNER).unwrap();
    assert!(plan["refused"].is_string(), "{plan}");
    assert_eq!((&plan["changes"], plan.get("image")), (&json!([]), None));
}

/// AK-28: a backend that ends comes back; the third time within ten minutes ends the workspace.
#[test]
fn a_crashed_backend_comes_back_twice() {
    let s = setup(&gateway(), None);
    s.run();
    let inside = Forwarded(Arc::clone(&s.project));
    let session = InnerSession {
        session: "outer-1".into(),
        rights: vec![Right::View],
        seat: false,
    };
    for _ in 0..2 {
        let before = s.backend_pids();
        assert_eq!(before.len(), 1);
        assert!(
            Command::new("kill")
                .args(["-9", &before[0]])
                .status()
                .unwrap()
                .success()
        );
        let since = Instant::now();
        while s.backend_pids().first().is_none_or(|p| *p == before[0])
            || inside.attach(&session).is_err()
        {
            assert!(since.elapsed() < WAIT, "the backend did not come back");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let last = s.backend_pids();
    assert!(
        Command::new("kill")
            .args(["-9", &last[0]])
            .status()
            .unwrap()
            .success()
    );
    let failed = s.until("failed", |s| matches!(s, State::Failed(_)));
    assert!(format!("{failed:?}").contains("three times"), "{failed:?}");
    s.until("gone", |_| !s.list().contains("shop"));
    s.nothing_left();
}

/// AK-28 (without taking over): what a server before this one left is removed before a start.
#[test]
fn a_new_server_first_removes_what_ran() {
    let s = setup(&gateway(), None);
    s.run();
    let config = selfhost_of(s.dir.path(), &gateway());
    let program = Program {
        path: env!("CARGO_BIN_EXE_ferris-idea-serve").into(),
        platform: "linux/other".into(),
    };
    let next = Server::open(
        config,
        &program,
        Arc::new(|_, _, _, _| true),
        Box::new(|| 1),
    );
    let next = next.unwrap();
    let since = Instant::now();
    while !s.engine.running_made().is_empty() {
        assert!(since.elapsed() < WAIT, "it still runs");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(next);
    let _ = &s.server;
}

/// AK-28: two servers use one engine. One that starts again removes what it left itself; the other
/// one's workspace, gateway and network stay.
#[test]
fn a_restart_leaves_another_servers_workspace_alone() {
    let (one, two) = (setup(&gateway(), None), setup(&gateway(), None));
    let config = |s: &Setup| {
        let mut c = selfhost_of(s.dir.path(), &gateway());
        c.engine = one.engine.socket.clone();
        c.max_role = ferris_idea_operations::org::Role::Runner;
        c
    };
    // The second server's folder, on the first one's engine.
    let folder = two
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("data/projects/shop");
    let inside = folder.display().to_string();
    one.engine.run_locally(&inside, &inside);
    let program = || Program {
        path: env!("CARGO_BIN_EXE_ferris-idea-serve").into(),
        platform: DockerHost::Unix(one.engine.socket.clone())
            .info()
            .unwrap()
            .platform,
    };
    let clock = || std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let open = |s: &Setup| {
        let audit = Arc::new(|_: &str, _: &str, _: &str, _: &str| true);
        Server::open(config(s), &program(), audit, Box::new(clock)).unwrap()
    };
    one.run();
    let mine = one.engine.running_made();
    let other = open(&two).project(&folder);
    let since = Instant::now();
    while other.state() != State::Running {
        let _ = other.start_for(PEER, &RUNNER);
        assert!(since.elapsed() < WAIT, "{:?}", other.state());
        std::thread::sleep(Duration::from_millis(20));
    }
    let both = one.engine.running_made();
    assert_eq!((mine.len(), both.len()), (2, 4));

    // The first one starts again: once it takes starts, it has cleared the engine.
    let again = open(&one).project(&one.dir.path().join("data/projects/shop"));
    let refused = |e: ferris_idea_session::RpcError| e.message.contains("clearing away");
    while again.start_for(PEER, &[Right::Run]).is_err_and(refused) {
        assert!(since.elapsed() < WAIT, "not cleared");
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = one.engine.running_made();
    let theirs = |n: &&String| !mine.contains(n);
    assert!(
        both.iter().filter(theirs).all(|n| left.contains(n)),
        "{left:?}"
    );
    assert!(!mine.iter().any(|n| left.contains(n)), "{left:?}");
    assert_eq!(other.state(), State::Running);
}

pub(crate) fn selfhost_of(root: &Path, more: &str) -> selfhost::SelfHostConfig {
    let root = root.canonicalize().unwrap();
    let organisation = if more.contains("[organisation]") {
        ""
    } else {
        "[organisation]\nid = \"acme\"\n"
    };
    let text = format!(
        "[server]\ndata_dir = \"{0}/data\"\ntls_cert = \"/c\"\ntls_key = \"/k\"\n\
         [workspaces]\nengine = \"{0}/d.sock\"\n{more}\n{organisation}",
        root.display()
    );
    selfhost::parse(&text).unwrap_or_else(|p| panic!("{p:?}"))
}

/// A server on the real engine that the variables name: its socket, the isolation, the gateway's image and
/// a workspace's image with glibc, both by digest and on the engine already, and a folder a container can
/// mount, in which `dir` lies. `ahead` moves its clock.
pub(crate) fn real_server(dir: &Path, ahead: &Arc<AtomicU64>) -> (Arc<Server>, PathBuf) {
    real_server_told(dir, ahead, |_| {})
}

/// [`real_server`], whose records `told` gets too, a line each.
pub(crate) fn real_server_told(
    dir: &Path,
    ahead: &Arc<AtomicU64>,
    told: impl Fn(&str) + Send + Sync + 'static,
) -> (Arc<Server>, PathBuf) {
    let folder = dir.join("data/projects/shop");
    std::fs::create_dir_all(&folder).unwrap();
    let text = format!(
        "[server]\ndata_dir = \"{}/data\"\ntls_cert = \"/c\"\ntls_key = \"/k\"\n\
         [workspaces]\nengine = \"{}\"\nisolation = \"{}\"\ngateway_image = \"{}\"\n\
         default_image = \"{}\"\nmemory_mib = 1024\nvcpus = 1\n[organisation]\nid = \"acme\"\n",
        dir.display(),
        var("WORKSPACE_ENGINE"),
        var("ISOLATION"),
        var("GATEWAY_IMAGE"),
        var("GLIBC_IMAGE"),
    );
    let mut config = selfhost::parse(&text).unwrap_or_else(|p| panic!("{p:?}"));
    config.max_role = ferris_idea_operations::org::Role::Runner;
    let program = Program {
        path: env!("CARGO_BIN_EXE_ferris-idea-serve").into(),
        ..Program::own().unwrap()
    };
    let audit = move |peer: &str, action: &str, target: &str, outcome: &str| {
        let line = format!("{peer} | {action} | {target} | {outcome}");
        println!("{line}");
        told(&line);
        true
    };
    let server = Server::open(config, &program, Arc::new(audit), clock(ahead)).unwrap();
    (server, folder)
}

pub(crate) fn var(name: &str) -> String {
    std::env::var(format!("FERRIS_IDEA_TEST_{name}")).unwrap()
}

/// A part of AK-31, on demand: the same start on a real engine. A program that is asked to end gets
/// the time for it (behaviour 69a).
#[test]
#[ignore = "needs a Linux engine: FERRIS_IDEA_TEST_WORKSPACE_ENGINE and its companions"]
fn a_real_engine_runs_a_persons_program_and_lets_it_end() {
    let dir = tempfile::tempdir_in(var("PROJECTS")).unwrap();
    let (server, folder) = real_server(dir.path(), &Arc::default());
    let project = server.project(&folder);
    let since = Instant::now();
    let until = |what: &str, done: &dyn Fn() -> bool| {
        while !done() {
            let state = project.state();
            let ended = matches!(state, State::Failed(_)) || since.elapsed() > 3 * WAIT;
            assert!(!ended, "{what}: {state:?}");
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("{what} after {} ms", since.elapsed().as_millis());
    };
    until("asked", &|| {
        let e = project.start_for(PEER, &RUNNER).unwrap_err();
        assert!(
            e.message == "workspace-starting" || e.message.contains("clearing"),
            "{e}"
        );
        e.message == "workspace-starting"
    });
    until("running", &|| project.state() == State::Running);
    let inside = Forwarded(Arc::clone(&project));
    let session = InnerSession {
        session: "outer-1".into(),
        rights: RUNNER.to_vec(),
        seat: false,
    };
    let (conn, _events) = inside.attach(&session).unwrap();
    let term = conn.call("term.open", json!({}), WAIT).unwrap();
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    conn.open_sending(stream);
    let line = "sh -c 'trap \"sleep 2; echo bye > bye; exit\" TERM; id -u > up; \
                while :; do sleep 1; done'\n";
    conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    until("program", &|| folder.join("up").exists());
    assert!(project.stop_for(PEER, &RUNNER).unwrap());
    until("stopped", &|| project.state() == State::Stopped);
    assert_eq!(
        std::fs::read_to_string(folder.join("bye")).unwrap(),
        "bye\n"
    );
    let data = dir.path().join("data");
    let _ = Command::new("chmod")
        .arg("-R")
        .arg("u+w")
        .arg(data)
        .status();
}
