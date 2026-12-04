//! `SPEC-0046` v7 behaviour 13, AK-16: scripts in their own process, inside the system's sandbox,
//! stopped at the time and memory limits.

use std::collections::BTreeMap;
use std::time::Instant;

use ferris_idea_http_script::{Runner, ScriptInput, ScriptResponse, WALL_LIMIT};

fn runner() -> Runner {
    Runner::Process {
        program: env!("CARGO_BIN_EXE_ferris-idea-http-script").into(),
        args: Vec::new(),
    }
}

fn input(script: &str) -> ScriptInput {
    let headers = vec![("Content-Type".to_owned(), "application/json".to_owned())];
    ScriptInput {
        script: script.into(),
        response: ScriptResponse::new(200, &headers, Some(r#"{"path": "/login"}"#)).0,
        globals: BTreeMap::new(),
    }
}

#[test]
fn a_script_runs_in_its_own_confined_process() {
    let out = runner().run(&input(
        r#"client.test("ok", function () { client.assert(response.status === 200); });
           client.global.set("seen", response.body.path);"#,
    ));
    assert_eq!(out.error, None, "{out:?}");
    assert!(out.passed());
    assert_eq!(out.globals.get("seen").map(String::as_str), Some("/login"));
    if cfg!(target_os = "macos") {
        assert_eq!(out.isolation, "seatbelt");
    } else {
        assert!(
            ["landlock", "process"].contains(&out.isolation.as_str()),
            "{}",
            out.isolation
        );
    }
}

#[test]
fn a_script_that_runs_too_long_is_stopped() {
    let started = Instant::now();
    // Backtracking without a loop of the script's own: only the wall limit stops it.
    let out = runner().run(&input(
        "client.log('start'); /^(a+)+$/.test('a'.repeat(64) + 'b');",
    ));
    let took = started.elapsed();
    assert!(
        out.error
            .as_deref()
            .is_some_and(|e| e.contains("time limit")),
        "{out:?}"
    );
    assert!(took < WALL_LIMIT * 2, "stopped in {took:?}");
}

#[test]
fn a_script_that_takes_too_much_memory_is_stopped() {
    // One string of 900 MiB, built from a 1 MiB one in a single allocation (Boa's `repeat` copies
    // into one buffer). On Linux the data limit refuses that allocation before a page is written,
    // so the process ends at once and the result says so; that it is quick on a loaded machine
    // too needs the process to be not dumpable (a crash handler held it for 12 s on the build
    // server, #1392). Where there is no data limit (macOS), copying into the buffer crosses the
    // memory limit after 512 MiB, in a fraction of a second, and the watcher stops it.
    let started = Instant::now();
    let out = runner().run(&input(
        "const big = 'x'.repeat(1024).repeat(1024).repeat(900);
         client.log('never', big.length);",
    ));
    let took = started.elapsed();
    let error = out.error.clone().unwrap_or_default();
    if cfg!(target_os = "linux") {
        assert!(
            error.contains("asked for more memory than its limit"),
            "the data limit must refuse the allocation: {out:?}"
        );
    } else {
        assert!(error.contains("memory"), "{out:?}");
    }
    assert!(out.log.is_empty());
    assert!(
        took < WALL_LIMIT,
        "stopped in {took:?}, before the time limit"
    );
}

#[test]
fn a_missing_script_program_is_an_error_not_a_panic() {
    let out = Runner::Process {
        program: "/nonexistent/ferris-idea".into(),
        args: Vec::new(),
    }
    .run(&input("client.log(1);"));
    assert!(out.error.is_some());
}
