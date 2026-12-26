//! Search, runs and Git from the phone against a host with its functions bound (`SPEC-0326` v4
//! AK-21 to AK-24). Not on Android: the host functions are not built for it.
#![cfg(all(unix, not(target_os = "android")))]

mod common;

use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_mobile::{MobileCore, MobileError, RemoteProject, RunningKind, TerminalKey};
use ferris_idea_session::Right;

fn host(grant: &[Right]) -> Host {
    start_host_with(HostSetup {
        grant: grant.to_vec(),
        bind: Box::new(|b| {
            ferris_idea_host::bind(
                b,
                ferris_idea_host::HostOptions {
                    language_servers: false,
                    poll: Duration::from_millis(200),
                    ..ferris_idea_host::HostOptions::default()
                },
            );
        }),
        ..HostSetup::default()
    })
}

fn opened(grant: &[Right]) -> (Host, Arc<MobileCore>, Arc<RemoteProject>) {
    let host = host(grant);
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    (host, core, project)
}

fn git(host: &Host, args: &[&str]) {
    let ok = Command::new("git")
        .args(args)
        .current_dir(&host.project)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn ak21_search_finds_lines_also_in_unsaved_text() {
    let (_host, _core, project) = opened(&[Right::View, Right::Edit]);
    let found = project.search("hello".to_owned(), false, false).unwrap();
    assert_eq!(found.total, 1, "{found:?}");
    assert_eq!(found.files[0].path, "README.md");
    let m = &found.files[0].matches[0];
    assert_eq!((m.line, m.column, m.length), (1, 3, 5));
    assert_eq!(m.text, "# hello from the host");
    assert!(!found.truncated);
    // Unsaved text of an open document counts.
    let editor = Arc::clone(&project)
        .open_editor("src/main.rs".to_owned())
        .unwrap();
    editor
        .set_text("fn main() { hello() }\n".to_owned())
        .unwrap();
    let found = project.search("HELLO".to_owned(), false, false).unwrap();
    assert_eq!(found.total, 2, "{found:?}");
    let found = project.search("HELLO".to_owned(), false, true).unwrap();
    assert_eq!(found.total, 0);
    let found = project.search("h.l+o\\(".to_owned(), true, false).unwrap();
    assert_eq!(found.files[0].path, "src/main.rs");
    project.disconnect();
}

fn collect(run: &ferris_idea_mobile::RemoteRun) -> (String, Option<i32>) {
    let end = Instant::now() + Duration::from_secs(20);
    let mut text = String::new();
    while Instant::now() < end {
        let out = run.output(200).unwrap();
        text += &out.stdout;
        text += &out.stderr;
        if out.finished {
            return (text, out.exit_code);
        }
    }
    panic!("the run did not finish: {text}");
}

#[test]
fn ak22_a_run_delivers_its_output_across_a_resume_and_stops() {
    let host = host(&[Right::View, Right::Run]);
    std::fs::create_dir_all(host.project.join(".ferris-idea")).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        r#"[[run]]
name = "hello"
command = ["sh", "-c", "echo to-out; echo to-err >&2; sleep 1; echo later; exit 3"]

[[run]]
name = "slow"
command = ["sh", "-c", "echo started; sleep 30"]
"#,
    )
    .unwrap();
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    let configs = project.run_configurations().unwrap();
    assert!(configs.names.contains(&"hello".to_owned()), "{configs:?}");
    let run = Arc::clone(&project).start_run("hello".to_owned()).unwrap();
    assert_eq!(run.name(), "hello");
    // The connection drops while it runs; the output goes on from where it was.
    let first = run.output(2000).unwrap();
    project.drop_connection();
    project.reconnect().unwrap();
    let (rest, code) = collect(&run);
    let all = format!("{}{}{rest}", first.stdout, first.stderr);
    assert_eq!(all.matches("to-out").count(), 1, "{all}");
    assert_eq!(all.matches("to-err").count(), 1, "{all}");
    assert_eq!(all.matches("later").count(), 1, "{all}");
    assert_eq!(code, Some(3));

    let slow = Arc::clone(&project).start_run("slow".to_owned()).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    let mut seen = String::new();
    while !seen.contains("started") && Instant::now() < end {
        seen += &slow.output(200).unwrap().stdout;
    }
    slow.stop().unwrap();
    let started = Instant::now();
    let (_, _) = collect(&slow);
    assert!(started.elapsed() < Duration::from_secs(15));
    project.disconnect();
}

/// SPEC-0326 AK-76: the app asked for output while the connection was gone, as it does after a
/// minute in the background. The run goes on, nothing is missing or doubled, and Stop works.
#[test]
fn ak76_a_run_is_followed_on_after_the_connection_was_lost_while_reading() {
    let host = host(&[Right::View, Right::Run]);
    std::fs::create_dir_all(host.project.join(".ferris-idea")).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"ticker\"\ncommand = [\"sh\", \"-c\", \
         \"i=0; while [ $i -lt 300 ]; do i=$((i+1)); echo tick-$i.; sleep 0.1; done\"]\n",
    )
    .unwrap();
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    let run = Arc::clone(&project).start_run("ticker".to_owned()).unwrap();
    let mut text = String::new();
    let until = |text: &mut String, tick: &str| {
        let end = Instant::now() + Duration::from_secs(20);
        while !text.contains(tick) {
            assert!(Instant::now() < end, "no {tick}: {text}");
            let out = run.output(200).unwrap();
            assert!(!out.finished && !out.lost, "{out:?}");
            *text += &out.stdout;
        }
    };
    until(&mut text, "tick-3.");
    for _ in 0..2 {
        project.drop_connection();
        // The app reads on without a connection: told so, not refused, and not in a busy loop.
        for _ in 0..3 {
            let asked = Instant::now();
            let out = run.output(200).unwrap();
            assert!(out.lost && !out.finished, "{out:?}");
            assert!(asked.elapsed() >= Duration::from_millis(200) || !out.stdout.is_empty());
            text += &out.stdout;
        }
        project.reconnect().unwrap();
        let next = text.matches("tick-").count() + 5;
        until(&mut text, &format!("tick-{next}."));
    }
    let shown: Vec<&str> = text.lines().collect();
    for (i, line) in shown.iter().enumerate() {
        assert_eq!(*line, format!("tick-{}.", i + 1), "{text}");
    }
    run.stop().unwrap();
    let asked = Instant::now();
    collect(&run);
    assert!(asked.elapsed() < Duration::from_secs(15));
    project.disconnect();
}

/// `SPEC-0382` AK-8: a run and a terminal's program are counted while they run, and ended from here.
#[test]
fn what_runs_is_listed_while_it_runs_and_ended_by_its_id() {
    let (host, _core, project) = opened(&[Right::View, Right::Run]);
    std::fs::create_dir_all(host.project.join(".ferris-idea")).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"slow\"\ncommand = [\"sleep\", \"60\"]\n",
    )
    .unwrap();
    let wait = |want: &[RunningKind]| {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let now = project.running().unwrap();
            if now.iter().map(|r| r.kind).eq(want.iter().copied()) {
                return now;
            }
            assert!(Instant::now() < end, "not {want:?}: {now:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let term = Arc::clone(&project).open_terminal(80, 24).unwrap();
    wait(&[]);
    let run = Arc::clone(&project).start_run("slow".to_owned()).unwrap();
    term.write("sleep 60".to_owned()).unwrap();
    term.key(TerminalKey::Enter).unwrap();
    let both = wait(&[RunningKind::Run, RunningKind::Terminal]);
    assert_eq!(
        (both[0].id.clone(), both[0].name.as_str()),
        (run.id(), "slow")
    );
    assert!(
        both.iter().all(|r| r.own && r.can_stop && r.by.is_none()),
        "{both:?}"
    );
    assert!(
        both[0].seconds.is_some() && both[1].seconds.is_none(),
        "{both:?}"
    );
    for (one, left) in both.iter().zip([&[RunningKind::Terminal][..], &[]]) {
        project.stop_running(one.kind, one.id.clone()).unwrap();
        wait(left);
    }
    project.disconnect();
}

#[test]
fn ak23_git_status_and_a_commit() {
    let (host, _core, project) = opened(&[Right::View, Right::Edit, Right::VcsWrite]);
    git(&host, &["init", "-q", "-b", "main"]);
    git(&host, &["config", "user.name", "Test"]);
    git(&host, &["config", "user.email", "test@example.invalid"]);
    git(&host, &["add", "-A"]);
    git(&host, &["commit", "-q", "-m", "first"]);
    std::fs::write(host.project.join("README.md"), "# changed\n").unwrap();
    std::fs::write(host.project.join("new.txt"), "new\n").unwrap();
    let status = project.git_status().unwrap();
    assert_eq!(status.branch.as_deref(), Some("main"));
    let paths: Vec<&str> = status.files.iter().map(|f| f.path.as_str()).collect();
    assert!(
        paths.contains(&"README.md") && paths.contains(&"new.txt"),
        "{status:?}"
    );
    let readme = status.files.iter().find(|f| f.path == "README.md").unwrap();
    assert_eq!(readme.unstaged.as_deref(), Some("modified"));
    let id = project
        .commit("From the phone".to_owned(), Vec::new())
        .unwrap();
    assert_eq!(id.len(), 7, "{id}");
    assert!(project.git_status().unwrap().files.is_empty());
    project.disconnect();
}

#[test]
fn ak24_the_host_refuses_what_a_view_only_device_may_not_do() {
    let (host, _core, project) = opened(&[Right::View]);
    std::fs::create_dir_all(host.project.join(".ferris-idea")).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"hello\"\ncommand = [\"sh\", \"-c\", \"touch ran\"]\n",
    )
    .unwrap();
    git(&host, &["init", "-q", "-b", "main"]);
    git(&host, &["add", "-A"]);
    git(&host, &["commit", "-q", "-m", "first"]);
    std::fs::write(host.project.join("README.md"), "# changed\n").unwrap();
    // Reading is allowed.
    assert!(project.run_configurations().is_ok());
    assert_eq!(project.git_status().unwrap().files.len(), 1);
    let e = Arc::clone(&project)
        .start_run("hello".to_owned())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::NotGranted(_)), "{e}");
    let e = project.commit("no".to_owned(), Vec::new()).err().unwrap();
    assert!(matches!(e, MobileError::NotGranted(_)), "{e}");
    std::thread::sleep(Duration::from_millis(300));
    assert!(!host.project.join("ran").exists());
    assert_eq!(project.git_status().unwrap().files.len(), 1);
    project.disconnect();
}

#[test]
fn ak32_a_test_run_delivers_its_report_also_across_a_break_and_at_a_line() {
    let host = host(&[Right::View, Right::Run]);
    std::fs::create_dir_all(host.project.join(".ferris-idea")).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        r#"[[run]]
name = "unit"
kind = "test"
report = "tap"
command = ["sh", "-c", "sleep 1; echo 1..3; echo ok 1 - adds; echo not ok 2 - divides; echo '  ---'; echo '  message: by zero'; echo '  ...'; echo ok 3 - skipped one '# SKIP later'"]

[[run]]
name = "plain"
command = ["sh", "-c", "echo plain"]
"#,
    )
    .unwrap();
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    let configs = project.run_configurations().unwrap();
    assert_eq!(configs.tests, ["unit"], "{configs:?}");
    let run = Arc::clone(&project).start_run("unit".to_owned()).unwrap();
    assert!(run.test_report().is_none());
    // The run ends while the connection is gone: the report is replayed with the resume.
    project.drop_connection();
    std::thread::sleep(Duration::from_millis(2500));
    project.reconnect().unwrap();
    let (_, code) = collect(&run);
    assert_eq!(code, Some(0));
    let end = Instant::now() + Duration::from_secs(5);
    let report = loop {
        if let Some(r) = run.test_report() {
            break r;
        }
        assert!(Instant::now() < end, "no report");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(report.counts.tests, 3, "{report:?}");
    assert_eq!(report.counts.passed, 1, "{report:?}");
    assert_eq!(report.counts.failed, 1, "{report:?}");
    assert_eq!(report.counts.skipped, 1, "{report:?}");
    let failed = report
        .tests
        .iter()
        .find(|t| t.status == ferris_idea_mobile::TestStatus::Failed)
        .unwrap();
    assert!(failed.name.contains("divides"), "{failed:?}");
    // A plain run has no report.
    let plain = Arc::clone(&project).start_run("plain".to_owned()).unwrap();
    collect(&plain);
    assert!(plain.test_report().is_none());
    // A line without a marker is named.
    let e = Arc::clone(&project)
        .start_run_at("README.md".to_owned(), 1)
        .err()
        .unwrap();
    assert!(e.to_string().contains("nothing to run"), "{e}");
    project.disconnect();
}
