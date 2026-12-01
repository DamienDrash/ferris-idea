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
    // A 64 MiB block from three repeats (about 2100 loop iterations, not a million), then copies
    // of it: the memory limit is crossed after nine large allocations, in well under a second even
    // on a loaded machine, so the wall limit never comes first (a loop of 1 MiB copies took longer
    // than the 5 s time limit in a loaded server CI run on 2026-11-30).
    let out = runner().run(&input(
        "const kept = []; const block = 'x'.repeat(1024).repeat(1024).repeat(64);
         for (let i = 0; i < 64; i++) { kept.push(block + i); }
         client.log('never');",
    ));
    let error = out.error.clone().unwrap_or_default();
    assert!(
        error.contains("memory") || error.contains("without a result"),
        "{out:?}"
    );
    assert!(out.log.is_empty());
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
