//! A terminal on the host from the phone (`SPEC-0326` v5 AK-30, AK-31 and the terminal part of
//! AK-35). Not on Android: the host functions are not built for it.
#![cfg(all(unix, not(target_os = "android")))]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_mobile::{
    MobileCore, MobileError, Reconnection, RemoteProject, RemoteTerminal, TerminalKey,
};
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
                    shell: Some("/bin/sh".into()),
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

/// Reads until the whole text contains `want` or the terminal ended; returns the whole text.
/// `read` hands the text over only when it changed, so the last text is kept in `seen`: output
/// that arrived with an earlier read (on Linux often all in one chunk) counts too.
fn until(term: &RemoteTerminal, seen: &mut String, want: &str) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if seen.contains(want) {
            return seen.clone();
        }
        let out = term.read(200).unwrap();
        if let Some(t) = out.text {
            *seen = t;
        }
        if seen.contains(want) || out.ended {
            return seen.clone();
        }
    }
    panic!("{want:?} did not arrive: {seen}");
}

fn command(term: &RemoteTerminal, line: &str) {
    term.write(line.to_owned()).unwrap();
    term.key(TerminalKey::Enter).unwrap();
}

#[test]
fn ak30_a_typed_command_runs_in_the_project_and_ctrl_c_interrupts() {
    let (host, _core, project) = opened(&[Right::View, Right::Run]);
    let term = Arc::clone(&project).open_terminal(80, 24).unwrap();
    let mut seen = String::new();
    // `TERM=dumb` and a colour sequence printed by the command: the phone shows neither.
    command(
        &term,
        "printf '\\033[1;31mred\\033[0m-%s\\n' $((6*7)); echo $TERM; pwd",
    );
    let text = until(&term, &mut seen, "dumb\n");
    assert!(text.contains("red-42"), "{text}");
    assert!(!text.contains('\u{1b}'), "{text:?}");
    let project_dir = host.project.display().to_string();
    let text = until(&term, &mut seen, &project_dir);
    assert!(text.contains(&project_dir), "{text}");
    // Ctrl-C ends a running command; the shell goes on.
    command(&term, "sleep 30");
    std::thread::sleep(Duration::from_millis(500));
    let started = Instant::now();
    term.key(TerminalKey::Interrupt).unwrap();
    command(&term, "echo after-$((2+3))");
    until(&term, &mut seen, "after-5");
    assert!(started.elapsed() < Duration::from_secs(10));
    term.resize(100, 30).unwrap();
    term.close_shell().unwrap();
    assert!(term.read(0).unwrap().ended);
    assert!(term.write("x".to_owned()).is_err());
    project.disconnect();
}

/// The host names the exit code only in its list of terminals: what it really answers is read here.
#[test]
fn ak30_a_shell_that_ends_gives_its_exit_code() {
    let (_host, _core, project) = opened(&[Right::View, Right::Run]);
    let term = Arc::clone(&project).open_terminal(80, 24).unwrap();
    command(&term, "exit 3");
    let end = Instant::now() + Duration::from_secs(20);
    let out = loop {
        let out = term.read(200).unwrap();
        if out.ended {
            break out;
        }
        assert!(Instant::now() < end, "the shell did not end");
    };
    assert_eq!((out.exit_code, out.reason), (Some(3), None));
    project.disconnect();
}

#[test]
fn ak31_the_terminal_goes_on_after_a_resume_and_ends_with_a_new_session() {
    let (host, _core, project) = opened(&[Right::View, Right::Run]);
    let term = Arc::clone(&project).open_terminal(80, 24).unwrap();
    let mut seen = String::new();
    command(&term, "echo one-$((1+0))");
    until(&term, &mut seen, "one-1");
    // Output printed while the connection is gone arrives once after the resume; what was typed
    // meanwhile reaches the shell once.
    command(&term, "sleep 1; echo two-$((1+1))");
    until(&term, &mut seen, "echo two-");
    project.drop_connection();
    command(&term, "echo three-$((1+2))");
    assert!(matches!(
        project.reconnect().unwrap(),
        Reconnection::Resumed { .. }
    ));
    let text = until(&term, &mut seen, "three-3");
    let text = if text.contains("two-2") {
        text
    } else {
        until(&term, &mut seen, "two-2")
    };
    assert_eq!(text.matches("one-1").count(), 1, "{text}");
    assert_eq!(text.matches("two-2").count(), 1, "{text}");
    assert_eq!(text.matches("three-3").count(), 1, "{text}");
    // The host no longer has the session: the terminal ended with it.
    host.end_device_sessions();
    std::thread::sleep(Duration::from_millis(300));
    assert!(matches!(
        project.reconnect().unwrap(),
        Reconnection::Reopened { .. }
    ));
    let out = term.read(0).unwrap();
    assert!(out.ended, "{out:?}");
    assert!(out.reason.unwrap().contains("new session"));
    project.disconnect();
}

#[test]
fn ak35_without_run_no_terminal_opens() {
    let (_host, _core, project) = opened(&[Right::View]);
    let e = Arc::clone(&project).open_terminal(80, 24).err().unwrap();
    assert!(matches!(e, MobileError::NotGranted(_)), "{e}");
    project.disconnect();
}
