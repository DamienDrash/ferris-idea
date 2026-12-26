//! Debugging from the phone (`SPEC-0326` v5 AK-35 to AK-38) with the host's real `debugpy`; skipped
//! where the host has none. Not on Android: the host functions are not built for it.
#![cfg(all(unix, not(target_os = "android")))]

mod common;

use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_mobile::{
    Breakpoint, DebugState, MobileCore, MobileError, Reconnection, RemoteDebug, RemoteProject,
};
use ferris_idea_session::Right;

const PROGRAM: &str = "def add(a, b):
    total = a + b
    return total


x = add(2, 3)
print(\"result\", x)
";

fn has_debugpy() -> bool {
    Command::new("python3")
        .args(["-c", "import debugpy"])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn host(grant: &[Right]) -> Host {
    let host = start_host_with(HostSetup {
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
    });
    std::fs::write(host.project.join("main.py"), PROGRAM).unwrap();
    std::fs::write(host.project.join("main.js"), "console.log(1)\n").unwrap();
    std::fs::create_dir_all(host.project.join(".ferris-idea")).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"py\"\ncommand = [\"python3\", \"main.py\"]\n\n\
         [[run]]\nname = \"js\"\ncommand = [\"node\", \"main.js\"]\n",
    )
    .unwrap();
    host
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

/// Waits for a stop or the end; returns the state and the output seen meanwhile.
fn settle(debug: &RemoteDebug, output: &mut String) -> DebugState {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        let u = debug.state(500).unwrap();
        output.push_str(&u.output);
        if matches!(
            u.state,
            DebugState::Stopped { .. } | DebugState::Ended { .. }
        ) {
            return u.state;
        }
    }
    panic!("the debug session neither stopped nor ended: {output}");
}

fn stopped_at(state: &DebugState) -> (String, u32, i64) {
    match state {
        DebugState::Stopped { frames, .. } => {
            let f = &frames[0];
            (f.path.clone().unwrap_or_default(), f.line, f.id)
        }
        other => panic!("not stopped: {other:?}"),
    }
}

fn value(debug: &RemoteDebug, frame: i64, name: &str) -> Option<String> {
    debug
        .variables(frame)
        .unwrap()
        .into_iter()
        .flat_map(|s| s.variables)
        .find(|v| v.name == name)
        .map(|v| v.value)
}

#[test]
fn ak36_a_breakpoint_stops_steps_shows_variables_and_runs_to_the_end() {
    if !has_debugpy() {
        eprintln!("skipped: no debugpy on this host");
        return;
    }
    let (_host, _core, project) = opened(&[Right::View, Right::Debug]);
    let debug = Arc::clone(&project)
        .start_debug(
            "py".to_owned(),
            vec![Breakpoint {
                path: "main.py".to_owned(),
                line: 2,
            }],
        )
        .unwrap();
    let mut output = String::new();
    let state = settle(&debug, &mut output);
    let (path, line, frame) = stopped_at(&state);
    assert_eq!((path.as_str(), line), ("main.py", 2), "{state:?}");
    assert_eq!(value(&debug, frame, "a").as_deref(), Some("2"));
    assert_eq!(value(&debug, frame, "b").as_deref(), Some("3"));
    debug.step_over().unwrap();
    let state = settle(&debug, &mut output);
    let (_, line, frame) = stopped_at(&state);
    assert_eq!(line, 3, "{state:?}");
    assert_eq!(value(&debug, frame, "total").as_deref(), Some("5"));
    debug.resume().unwrap();
    let state = settle(&debug, &mut output);
    assert!(
        matches!(
            state,
            DebugState::Ended {
                exit_code: Some(0),
                ..
            }
        ),
        "{state:?}"
    );
    assert!(output.contains("result 5"), "{output}");
    project.disconnect();
}

#[test]
fn ak38_a_resumed_session_still_answers_and_stop_ends_the_program() {
    if !has_debugpy() {
        eprintln!("skipped: no debugpy on this host");
        return;
    }
    let (_host, _core, project) = opened(&[Right::View, Right::Debug]);
    let debug = Arc::clone(&project)
        .start_debug(
            "py".to_owned(),
            vec![Breakpoint {
                path: "main.py".to_owned(),
                line: 2,
            }],
        )
        .unwrap();
    let mut output = String::new();
    let (_, line, _) = stopped_at(&settle(&debug, &mut output));
    assert_eq!(line, 2);
    project.drop_connection();
    assert!(matches!(
        project.reconnect().unwrap(),
        Reconnection::Resumed { .. }
    ));
    // The frame ids of the stop stay valid: the adapter never noticed.
    let u = debug.state(0).unwrap();
    let (_, _, frame) = stopped_at(&u.state);
    assert_eq!(value(&debug, frame, "a").as_deref(), Some("2"));
    // Breakpoints change while stopped; then stop ends it.
    let set = debug
        .set_breakpoints("main.py".to_owned(), vec![3])
        .unwrap();
    assert_eq!(set.len(), 1);
    assert!(set[0].verified, "{set:?}");
    debug.stop().unwrap();
    assert!(matches!(
        debug.state(0).unwrap().state,
        DebugState::Ended { .. }
    ));
    project.disconnect();
}

#[test]
fn ak37_ak35_other_kinds_and_missing_rights_are_refused() {
    let (_host, _core, project) = opened(&[Right::View, Right::Debug]);
    let e = Arc::clone(&project)
        .start_debug("js".to_owned(), Vec::new())
        .err()
        .unwrap();
    assert!(e.to_string().contains("node"), "{e}");
    assert!(e.to_string().contains("desktop"), "{e}");
    project.disconnect();
    let (_host, _core, project) = opened(&[Right::View, Right::Run]);
    let e = Arc::clone(&project)
        .start_debug("py".to_owned(), Vec::new())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::NotGranted(_)), "{e}");
    assert!(e.to_string().contains("debug"), "{e}");
    project.disconnect();
}

/// SPEC-0326 AK-77: a missing debug adapter is the host's answer, not a lost connection, and names
/// the interpreter it was looked for in.
#[test]
fn ak77_a_missing_adapter_is_no_lost_connection() {
    use std::os::unix::fs::PermissionsExt;
    if has_debugpy() {
        eprintln!("skipped: the host's own python3 has debugpy");
        return;
    }
    let host = host(&[Right::View, Right::Debug]);
    std::fs::create_dir_all(host.project.join("tools")).unwrap();
    let python = host.project.join("tools/python");
    std::fs::write(&python, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        host.project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"py\"\ncommand = [\"tools/python\", \"main.py\"]\n",
    )
    .unwrap();
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    let e = Arc::clone(&project)
        .start_debug("py".to_owned(), Vec::new())
        .err()
        .unwrap();
    assert!(matches!(e, MobileError::Remote(_)), "{e:?}");
    let said = e.to_string();
    assert!(
        said.contains("tools/python") && !said.contains("lost"),
        "{said}"
    );
    assert!(project.is_connected());
    // A connection that is really gone is still called that.
    project.drop_connection();
    let e = project.run_configurations().unwrap_err();
    assert!(matches!(e, MobileError::Disconnected(_)), "{e:?}");
    project.disconnect();
}
