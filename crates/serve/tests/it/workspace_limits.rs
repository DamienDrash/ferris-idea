//! `SPEC-0386` AK-27, AK-28 and AK-29 (behaviours 19–23, 28, 54, 69, 70, 71, 74, M18.7 step 13): what
//! ends a workspace nobody stops, on the fake engine and with a clock the test sets ahead.

#[cfg(target_os = "linux")]
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_operations::month::{Month, rfc3339, unix_of};
use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::workspaces::{Program, Server};
use ferris_idea_session::{ClientSession, Op};
use serde_json::{Value, json};

use crate::workspace_served::{serve, session};
use crate::workspace_start::{
    PEER, RUNNER, Setup, WAIT, clock, gateway, real_server, selfhost_of, setup, var,
};

impl Setup {
    /// `seconds` pass, then the server looks.
    fn later(&self, seconds: u64) {
        self.ahead.fetch_add(seconds, Ordering::SeqCst);
        self.server.look();
    }

    fn now(&self) -> u64 {
        clock(&self.ahead)()
    }

    /// The clock goes ahead until the next month (UTC) begins in `seconds`: a budget counts per month,
    /// so a test of one says where that boundary lies.
    fn month_turns_in(&self, seconds: u64) {
        let now = self.now();
        let turn = format!("{}-01T00:00:00Z", Month::of(now + seconds).next());
        let ahead = unix_of(&turn).unwrap() - seconds - now;
        self.ahead.fetch_add(ahead, Ordering::SeqCst);
    }

    fn used(&self) -> u64 {
        used_in(&self.dir.path().join("data/usage"))
    }
    /// The record is written right after the workspace is gone.
    fn recorded(&self, what: &str) {
        let since = Instant::now();
        while !self.said(what) {
            assert!(since.elapsed() < WAIT, "no record says {what:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn signal(&self, signal: &str) -> String {
        let pid = self.backend_pids().pop().expect("a backend");
        let sent = Command::new("kill").args([signal, &pid]).status().unwrap();
        assert!(sent.success());
        pid
    }
}

/// A program of the test that ends with it.
struct Ended(Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Whether process `pid` runs.
fn runs(pid: &str) -> bool {
    let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
    let stat = String::from_utf8_lossy(&out.unwrap().stdout).into_owned();
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

/// The use written in `usage`, in seconds of a vCPU.
fn used_in(usage: &Path) -> u64 {
    let files = std::fs::read_dir(usage).unwrap().map(|e| e.unwrap().path());
    // The lists of what runs and of the last starts lie beside the months.
    let month = |p: &std::path::PathBuf| {
        let name = p.file_name().and_then(|n| n.to_str());
        let name = name.and_then(|n| n.strip_suffix(".json"));
        name.and_then(Month::parse).is_some()
    };
    let read = |p: std::path::PathBuf| -> Value {
        serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
    };
    let all: Vec<Value> = files.filter(month).map(read).collect();
    let rows = all.iter().flat_map(|f| f["usage"].as_array().unwrap());
    rows.map(|r| r["vcpu_seconds"].as_u64().unwrap()).sum()
}

/// The notices of `who` so far.
fn notices(
    who: &mut ClientSession,
    from: &std::sync::mpsc::Receiver<(String, Value)>,
) -> Vec<String> {
    // The whole time: changes of the state come over the same event, and one of those ends a wait.
    let since = Instant::now();
    while since.elapsed() < Duration::from_millis(300) {
        who.pump(Duration::from_millis(50));
    }
    let all = from
        .try_iter()
        .filter_map(|(_, v)| Some(v["notice"].as_str()?.to_owned()));
    all.collect()
}

/// AK-27: a viewer's requests, an open connection and a container that is busy by itself do not delay
/// the idle stop; the notice comes five minutes before, to people who may run something; the text a
/// person did not save is still there afterwards, and the use is charged to who started it.
#[test]
fn an_idle_workspace_is_stopped_and_loses_no_text() {
    let s = setup(&format!("{}\nidle_minutes = 30", gateway()), None);
    let folder = s
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("data/projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    let set = serve(&s, &folder);
    let mut viewer = session(&set, &folder, "v", Role::Viewer);
    let mut runner = session(&set, &folder, "r", Role::Runner);
    let (seen, told) = (
        viewer.listen_host("container."),
        runner.listen_host("container."),
    );
    s.run();
    s.later(600);
    // Typing in a document is a person's input, although it does not go into the workspace.
    runner.open_doc("a.c").unwrap();
    let edit = [Op {
        at: 0,
        delete: 0,
        insert: "// new\n".into(),
    }];
    runner.edit("a.c", &edit).unwrap();
    assert!(runner.settle(WAIT));
    s.later(1);
    for minute in 1..=24 {
        s.engine.used_processor(minute * 60_000);
        assert!(viewer.call("run.list", json!({})).is_ok());
        s.later(60);
    }
    assert_eq!(s.project.state(), State::Running);
    assert_eq!(notices(&mut runner, &told), Vec::<String>::new());
    s.later(70);
    assert_eq!(notices(&mut runner, &told), ["idle"]);
    s.later(240);
    assert_eq!(s.project.state(), State::Running);
    assert_eq!(
        notices(&mut runner, &told),
        Vec::<String>::new(),
        "told once"
    );
    s.later(60);
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
    s.recorded("server | container.stop | shop: ");
    s.recorded("workspaces.idle_minutes");
    assert_eq!(notices(&mut viewer, &seen), Vec::<String>::new());
    let text = viewer.open_doc("a.c").unwrap().text();
    assert_eq!(text, "// new\nint one;\n");
    let used = s.used();
    assert!((2 * 2400..2 * 2600).contains(&used), "{used}");
}

/// AK-27: a program somebody opened keeps the workspace while it works, also as short children and
/// beside a busy backend, and not when it only waits, whatever the backend uses by itself; the longest
/// runtime ends it all the same.
#[test]
fn work_delays_the_idle_stop_but_not_the_longest_runtime() {
    let more = format!("{}\nidle_minutes = 30\nmax_hours = 1", gateway());
    let s = setup(&more, None);
    let folder = s
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("data/projects/shop");
    let set = serve(&s, &folder);
    let mut runner = session(&set, &folder, "r", Role::Runner);
    let told = runner.listen_host("container.");
    s.run();
    runner.call("term.open", json!({})).unwrap();
    // The backend uses 7 s a minute, a shell's ended children 1.2 s and one sleeping program nothing.
    let used = |minute: u64, busy: u64| {
        let (ours, work) = (minute * 7_000, busy * 1_200);
        let list = [(11, 0, ours, ours), (20, 11, 30, 30 + work), (21, 20, 0, 0)];
        s.engine.used_by(ours + work + 30, &list);
    };
    // Its window is open all the time: without the heartbeat a real one sends, the server takes a session for
    // broken after 45 real seconds, which many looks take on a slow machine.
    let beat = |runner: &ClientSession| runner.call("session.ping", json!({})).unwrap();
    for minute in 1..=54 {
        used(minute, minute);
        s.later(60);
        beat(&runner);
        assert_eq!(s.project.state(), State::Running, "minute {minute}");
    }
    s.later(120);
    assert_eq!(notices(&mut runner, &told), ["longest-runtime"]);
    s.later(300);
    s.until("stopped", |s| *s == State::Stopped);
    s.recorded("workspaces.max_hours");

    // After the next start a program counts again, but what an idle workspace's backend uses is no
    // work, however much: it stops 30 minutes after the fifth minute.
    s.run();
    runner.call("term.open", json!({})).unwrap();
    for minute in 1..=5 {
        used(100 + minute, 100 + minute);
        s.later(60);
        beat(&runner);
    }
    for minute in 1..=31 {
        used(105 + minute, 105);
        s.later(60);
        beat(&runner);
        if minute < 29 {
            assert_eq!(s.project.state(), State::Running, "minute {minute}");
        }
    }
    s.until("stopped", |s| *s == State::Stopped);
    s.recorded("workspaces.idle_minutes");
    s.nothing_left();
}

/// AK-27: with an open terminal in which nothing happens the backend inside sleeps.
#[cfg(target_os = "linux")]
#[test]
fn an_idle_backend_hardly_wakes() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    let set = serve(&s, &folder);
    let runner = session(&set, &folder, "r", Role::Runner);
    s.run();
    runner.call("term.open", json!({})).unwrap();
    let pid = s.backend_pids().pop().expect("a backend");
    // How often each thread woke by itself so far.
    let wakes = || -> BTreeMap<String, u64> {
        let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).unwrap();
        let count = |task: std::fs::DirEntry| {
            let text = std::fs::read_to_string(task.path().join("status")).ok()?;
            let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name));
            let woke = field("voluntary_ctxt_switches:")?.trim().parse().ok()?;
            let id = task.file_name().to_string_lossy().into_owned();
            Some((format!("{} {id}", field("Name:")?.trim()), woke))
        };
        tasks.flatten().filter_map(count).collect()
    };
    // The start and the shell's prompt are over.
    std::thread::sleep(Duration::from_secs(3));
    let before = wakes();
    std::thread::sleep(Duration::from_secs(10));
    let mut woke = wakes();
    for (thread, n) in &mut woke {
        *n -= before.get(thread).unwrap_or(&0);
    }
    woke.retain(|_, n| *n > 0);
    assert!(woke.values().sum::<u64>() < 60, "in 10 s: {woke:?}");
}

/// AK-27: a budget at 100 % stops the workspace after a warning, refuses the next start, and a server
/// that starts again still knows what was used.
#[test]
fn a_used_up_budget_stops_and_outlives_a_restart() {
    let more = format!(
        "{}\nidle_minutes = 240\n[organisation]\nid = \"acme\"\nbudget_vcpu_hours_per_person = 1",
        gateway()
    );
    let s = setup(&more, None);
    let folder = s
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("data/projects/shop");
    let set = serve(&s, &folder);
    let mut runner = session(&set, &folder, "r", Role::Runner);
    let told = runner.listen_host("container.");
    // Two weeks from either end of a month.
    s.month_turns_in(14 * 86_400);
    s.run();
    s.later(23 * 60);
    assert_eq!(notices(&mut runner, &told), Vec::<String>::new());
    s.later(2 * 60);
    assert_eq!(notices(&mut runner, &told), ["budget"]);
    s.later(5 * 60);
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
    s.recorded("vCPU-hours for this month are used up");
    let why = s.ask(&RUNNER);
    assert!(why.contains("budget: person:7f3a's vCPU-hours"), "{why}");

    let next = again(&s, s.dir.path(), &more, &s.ahead);
    let why = loop {
        let e = next.project(&folder).start_for(PEER, &RUNNER).unwrap_err();
        if !e.message.contains("clearing away") {
            break e.message;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(why.contains("budget: person:7f3a's vCPU-hours"), "{why}");
}

/// AK-27 (behaviours 20, 21, 23): a budget used up shortly before a month ends (UTC) refuses starts until
/// then and no longer.
#[test]
fn a_used_up_budget_is_free_again_in_the_next_month() {
    let more = format!(
        "{}\nidle_minutes = 240\n[organisation]\nid = \"acme\"\nbudget_vcpu_hours_per_person = 1",
        gateway()
    );
    let s = setup(&more, None);
    s.month_turns_in(40 * 60);
    let next = Month::of(s.now()).next();
    s.run();
    // Two vCPUs: the hour is used up after half an hour, ten minutes before the month ends.
    s.later(25 * 60);
    s.later(5 * 60);
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
    s.later(5 * 60);
    let why = s.ask(&RUNNER);
    assert!(
        why.contains("budget: person:7f3a's vCPU-hours")
            && why.contains(&format!("start again on {next}-01 (UTC)")),
        "{why}"
    );
    s.later(10 * 60);
    assert_eq!(Month::of(s.now()), next);
    s.run();
}

/// A server that starts with the data folder in `root`, on the engine of `s`, its clock `ahead` seconds ahead.
fn again(s: &Setup, root: &Path, more: &str, ahead: &Arc<AtomicU64>) -> Arc<Server> {
    let mut config = selfhost_of(root, more);
    config.engine = s.engine.socket.clone();
    config.max_role = Role::Runner;
    let engine = ferris_idea_containers::DockerHost::Unix(s.engine.socket.clone());
    let program = Program {
        path: crate::kept_backend(),
        platform: engine.info().unwrap().platform,
    };
    Server::open(config, &program, Arc::new(|_, _, _, _| true), clock(ahead)).unwrap()
}

/// AK-29: use that cannot be written stops what runs and starts nothing, until the disk takes it.
#[test]
fn a_workspace_whose_use_cannot_be_written_does_not_run() {
    let s = setup(&gateway(), None);
    s.run();
    s.later(60);
    let used = s.used();
    assert!((120..240).contains(&used), "{used}");
    let usage = s.dir.path().join("data/usage");
    let month = rfc3339(s.now())[..7].to_owned();
    let file = usage.join(format!("{month}.json"));
    std::fs::remove_file(&file).unwrap();
    // Nothing can replace a folder.
    std::fs::create_dir_all(file.join("in the way")).unwrap();
    s.later(60);
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
    s.recorded("its use cannot be recorded");
    let why = s.ask(&RUNNER);
    assert!(
        why.contains("the use of workspaces cannot be recorded"),
        "{why}"
    );
    std::fs::remove_dir_all(&file).unwrap();
    s.run();
    assert!(
        s.used() >= used + 120,
        "what ran meanwhile is not forgotten"
    );
}

/// AK-29 (behaviour 74): a disk with too little space stops what runs, and the people of the project read
/// why; with enough space the next start runs.
#[test]
fn a_nearly_full_disk_stops_what_runs() {
    let s = setup(&gateway(), None);
    s.run();
    s.later(15);
    assert_eq!(s.project.state(), State::Running);
    // No disk has that much: the server reads the real one.
    s.server.keep_free(u64::MAX);
    s.later(15);
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
    s.recorded("less than 2 GiB are free on the disk");
    s.server.keep_free(0);
    s.run();
    s.later(15);
    assert_eq!(s.project.state(), State::Running);
}

/// AK-20 (behaviour 54): a start that takes thirty minutes ends and leaves nothing.
#[test]
fn a_start_of_thirty_minutes_ends() {
    let s = setup(&gateway(), None);
    s.engine.misbehave("the gateway does not answer");
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    s.later(29 * 60);
    assert_eq!(s.project.state(), State::Starting);
    s.later(2 * 60);
    s.until("ended", |s| *s == State::Stopped);
    s.nothing_left();
    s.recorded("the start took 30 minutes");
}

/// AK-28: a backend that is there and silent counts as crashed and comes back; a container that ended
/// is not started again, and the reason is the engine's.
#[test]
fn a_silent_backend_comes_back_and_an_ended_container_does_not() {
    let s = setup(&gateway(), None);
    let root = s.dir.path().canonicalize().unwrap();
    let folder = root.join("data/projects/shop");
    let set = serve(&s, &folder);
    let runner = session(&set, &folder, "r", Role::Runner);
    s.run();
    // A program that left its terminal for good, and one a lifecycle command could have started.
    let term = runner.call("term.open", json!({})).unwrap();
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    let conn = runner.connection().unwrap();
    conn.open_sending(stream);
    let line = "(trap '' HUP; sleep 987 & echo $! > pid.new; mv pid.new pid)\n";
    conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    let since = Instant::now();
    let program = loop {
        if let Ok(pid) = std::fs::read_to_string(folder.join("pid")) {
            break pid.trim().to_owned();
        }
        assert!(since.elapsed() < WAIT, "the terminal did not run");
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut other = Ended(
        // Without this test's own output, which would stay open as long as it runs.
        Command::new("sleep")
            .arg("986")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    s.server.silent_after(Duration::from_secs(2));
    s.later(15);
    let silent = s.signal("-STOP");
    s.later(15);
    let since = Instant::now();
    while !s.said("container.crash | shop | starts again")
        || s.backend_pids().iter().all(|p| *p == silent)
    {
        assert!(
            since.elapsed() < WAIT,
            "the silent backend was not replaced"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    s.until("running", |s| *s == State::Running);
    // This machine is the container here; only on Linux it says what a program's environment is.
    if cfg!(target_os = "linux") {
        assert!(!s.backend_pids().contains(&silent), "two backends run");
        assert!(!runs(&program), "its program goes on");
    } else {
        let _ = Command::new("kill")
            .args(["-9", &silent, &program])
            .status();
    }
    assert!(other.0.try_wait().unwrap().is_none(), "not the backend's");

    s.engine.workspaces_end(&rfc3339(s.now()), true);
    while let Some(pid) = s.backend_pids().pop() {
        let _ = Command::new("kill").args(["-9", &pid]).status();
        std::thread::sleep(Duration::from_millis(50));
    }
    let failed = s.until("failed", |s| matches!(s, State::Failed(_)));
    assert!(
        format!("{failed:?}").contains("out of memory"),
        "{failed:?}"
    );
    s.until("gone", |_| !s.list().contains("shop"));
    s.nothing_left();
    assert!(s.backend_pids().is_empty());
}

/// AK-28 (behaviour 70): somebody who only waits keeps their terminal. The backend inside ends a session
/// without any traffic for 45 s, so this test waits longer, with the looks the server has every 15 s.
#[test]
fn a_program_outlives_a_quiet_session() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    let set = serve(&s, &folder);
    let runner = session(&set, &folder, "r", Role::Runner);
    s.run();
    let term = runner.call("term.open", json!({})).unwrap();
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    let conn = runner.connection().unwrap();
    for _ in 0..5 {
        s.later(0);
        // The window's heartbeat, which the server answers itself.
        runner.call("session.ping", json!({})).unwrap();
        std::thread::sleep(Duration::from_secs(10));
    }
    let (_, end) = conn.read_stream(stream, Duration::from_millis(200));
    assert_eq!(end, None, "the terminal ended while nobody typed");
    conn.open_sending(stream);
    conn.send_data(stream, b"echo still-$((40 + 2))\n", WAIT)
        .unwrap();
    let (since, mut seen) = (Instant::now(), String::new());
    while !seen.contains("still-42") {
        assert!(since.elapsed() < WAIT, "{seen:?}");
        let (bytes, _) = conn.read_stream(stream, Duration::from_millis(200));
        seen.push_str(&String::from_utf8_lossy(&bytes));
    }
}

/// AK-28 (behaviour 71): after a restart a workspace that ended meanwhile is charged up to its end by
/// the engine's word, not up to the server's start.
#[test]
fn a_restart_charges_up_to_the_engines_end() {
    let s = setup(&gateway(), None);
    s.run();
    s.later(60);
    s.engine.workspaces_end(&rfc3339(s.now() + 600), false);
    // The first server still lives in this process and writes too, so the next one gets the folder as
    // a server that was killed leaves it.
    let (left, root) = (s.dir.path().join("data"), s.dir.path().join("after"));
    for name in ["usage", "runtime"] {
        std::fs::create_dir_all(root.join("data").join(name)).unwrap();
    }
    // It looks every 15 seconds and writes the list before the use: copied until both say the same.
    let usage = root.join("data/usage");
    let since = Instant::now();
    loop {
        for file in std::fs::read_dir(left.join("usage")).unwrap() {
            let from = file.unwrap().path();
            // One that is just being written has another ending and may be gone the next moment.
            if from.extension().is_some_and(|e| e == "json") {
                std::fs::copy(&from, usage.join(from.file_name().unwrap())).unwrap();
            }
        }
        let list = std::fs::read(usage.join("running.json")).unwrap();
        let list: Value = serde_json::from_slice(&list).unwrap();
        let of = |what: &str| list["workspaces"][0][what].as_u64().unwrap();
        let used = used_in(&usage);
        if used == of("vcpus") * (of("charged") - of("started")) {
            break;
        }
        assert!(since.elapsed() < WAIT, "{used} s in the use, {list}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let id = "runtime/server-id";
    std::fs::copy(left.join(id), root.join("data").join(id)).unwrap();
    // Five hours pass for the next one only. The first would find its workspace idle at its next look and
    // remove the container, and of one that is gone nobody knows when it ended.
    let later = Arc::new(AtomicU64::new(s.ahead.load(Ordering::SeqCst) + 5 * 3600));
    let next = again(&s, &root, &gateway(), &later);
    let since = Instant::now();
    let list = usage.join("running.json");
    while std::fs::read_to_string(&list).unwrap().contains("shop") {
        assert!(since.elapsed() < WAIT, "not cleared");
        std::thread::sleep(Duration::from_millis(20));
    }
    // The use is written right after the list.
    let mut used = used_in(&usage);
    while used < 2 * 660 && since.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(10));
        used = used_in(&usage);
    }
    assert!((2 * 660..2 * 700).contains(&used), "{used}");
    drop(next);
    let _ = Command::new("chmod")
        .arg("-R")
        .arg("u+w")
        .arg(&root)
        .status();
}

/// A project that leaves the served set takes its workspace along.
#[test]
fn a_project_that_is_served_no_more_has_no_workspace() {
    let s = setup(&gateway(), None);
    let root = s.dir.path().canonicalize().unwrap().join("data/projects");
    std::fs::create_dir_all(root.join("other")).unwrap();
    let base = ferris_idea_session::BackendConfig::default();
    let set = s
        .server
        .serve(&[root.join("other"), root.join("shop")], &base)
        .unwrap();
    s.run();
    s.later(15);
    assert_eq!(s.project.state(), State::Running);
    set.remove(&root.join("shop").display().to_string())
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    s.later(15);
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
    s.recorded("not served any more");
}

/// A part of AK-31, on demand: on a real engine a busy program keeps its workspace by the engine's own
/// figures, a waiting one does not, and a server that starts after a kill clears what it left.
#[test]
#[ignore = "needs a Linux engine: FERRIS_IDEA_TEST_WORKSPACE_ENGINE and its companions"]
fn a_real_engine_tells_work_from_waiting() {
    let dir = tempfile::tempdir_in(var("PROJECTS")).unwrap();
    let ahead = Arc::new(AtomicU64::new(0));
    let (server, folder) = real_server(dir.path(), &ahead);
    let set = {
        let base = ferris_idea_session::BackendConfig::default();
        server.serve(std::slice::from_ref(&folder), &base).unwrap()
    };
    let runner = session(&set, &folder, "r", Role::Runner);
    let project = server.project(&folder);
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let since = Instant::now();
        while !done() {
            assert!(since.elapsed() < 3 * WAIT, "{what}: {:?}", project.state());
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("{what} after {} ms", since.elapsed().as_millis());
    };
    let start = || {
        until("running", &|| {
            let _ = runner.call("term.open", json!({}));
            project.state() == State::Running
        });
        let term = runner.call("term.open", json!({})).unwrap();
        let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
        runner.connection().unwrap().open_sending(stream);
        stream
    };
    let look = |seconds: u64| {
        ahead.fetch_add(seconds, Ordering::SeqCst);
        server.look();
    };
    let stream = start();
    let send = |line: &str| {
        let conn = runner.connection().unwrap();
        conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    };
    send("(while :; do :; done) & echo $! > busy\n");
    until("busy", &|| folder.join("busy").exists());
    for _ in 0..3 {
        // Real seconds of work in one minute of the clock, then a jump that is too short to be idle.
        std::thread::sleep(Duration::from_secs(3));
        look(60);
        look(14 * 60);
        assert_eq!(project.state(), State::Running, "45 minutes of work");
    }
    send("kill $(cat busy); echo > quiet\n");
    until("quiet", &|| folder.join("quiet").exists());
    look(60);
    for _ in 0..2 {
        // The backend and a shell that waits do not count.
        std::thread::sleep(Duration::from_secs(3));
        look(60);
        look(9 * 60);
        assert_eq!(project.state(), State::Running);
    }
    std::thread::sleep(Duration::from_secs(3));
    look(11 * 60);
    until("stopped idle", &|| project.state() == State::Stopped);

    // As after a kill: the next server finds what runs, by the id both have.
    start();
    let next = real_server(dir.path(), &ahead).0;
    let list = dir.path().join("data/usage/running.json");
    until("cleared", &|| {
        !std::fs::read_to_string(&list).unwrap().contains("shop")
    });
    drop(next);
    let data = dir.path().join("data");
    let _ = Command::new("chmod")
        .arg("-R")
        .arg("u+w")
        .arg(data)
        .status();
}
