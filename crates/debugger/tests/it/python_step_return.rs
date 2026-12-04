//! SPEC-0091 v23 behaviour 47 (AK-29): Step Over on a `return` line stops in the caller with real debugpy, also when the
//! caller is a module's top level (it does not run the program to its end). Skipped without
//! debugpy.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_debugger::{DebugSession, SourceBreakpoint, StopState, known_adapters};
use serde_json::json;

const WAIT: Duration = Duration::from_secs(60);

const APP: &str = r#"def add(a, b):
    c = a + b
    return c

def twice(v):
    d = add(v, v)
    return d * 2

x = add(1, 2)
print("x", x)
y = twice(x)
print("y", y)
"#;

fn at(state: &StopState) -> (i64, i64, String) {
    match state {
        StopState::Stopped {
            thread_id, frames, ..
        } => (*thread_id, frames[0].line, frames[0].name.clone()),
        other => panic!("not stopped: {other:?}"),
    }
}

#[test]
fn step_over_a_return_stops_in_the_caller() {
    let Some(adapter) = known_adapters()
        .into_iter()
        .find(|a| a.name == "debugpy")
        .and_then(|a| a.command)
    else {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "required tool missing: debugpy"
        );
        eprintln!("skipped: debugpy is not installed");
        return;
    };
    let dir = std::env::temp_dir().join(format!("ferris-idea-pyret-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir: PathBuf = dir.canonicalize().unwrap();
    let script = dir.join("app.py");
    std::fs::write(&script, APP).unwrap();
    let launch = json!({
        "type": "python", "request": "launch", "program": script, "cwd": dir,
        "console": "internalConsole", "justMyCode": true, "stopOnEntry": false,
    });
    let breakpoints = BTreeMap::from([(script.clone(), vec![SourceBreakpoint::from(3)])]);
    let (mut s, _) = DebugSession::launch(
        &adapter,
        "debugpy",
        launch,
        &breakpoints,
        &Default::default(),
    )
    .unwrap();
    let (thread, line, _) = at(&s.wait_state(WAIT, 20).unwrap());
    assert_eq!(line, 3);
    // Return to the module's top level: the stop is on the calling line (or the next one).
    s.next(thread).unwrap();
    let (thread, line, name) = at(&s.wait_state(WAIT, 20).unwrap());
    assert_eq!(line, 9, "stopped at {name}:{line}");
    // Without the breakpoint, into `twice` and over the return of `add` into `twice`.
    s.set_breakpoints(&script, &[SourceBreakpoint::from(6)])
        .unwrap();
    s.resume_continue(thread).unwrap();
    let (thread, line, _) = at(&s.wait_state(WAIT, 20).unwrap());
    assert_eq!(line, 6);
    s.next(thread).unwrap();
    let (thread, line, _) = at(&s.wait_state(WAIT, 20).unwrap());
    assert_eq!(line, 7);
    s.next(thread).unwrap();
    let (_, line, name) = at(&s.wait_state(WAIT, 20).unwrap());
    assert_eq!(line, 11, "stopped at {name}:{line}");
    let _ = std::fs::remove_dir_all(&dir);
}

const TIDES: &str = r#"def average(readings):
    """Mean of the readings."""
    total = sum(readings)
    return total / len(readings)


if __name__ == "__main__":
    data = [118.2, 119.0, 117.6, 119.6]
    print(average(data))
"#;

/// Waits as the Debug tool window does: in short slices until the program stops or ends.
fn wait_in_slices(s: &mut DebugSession) -> StopState {
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        match s.wait_state(Duration::from_millis(200), 20).unwrap() {
            StopState::Running if std::time::Instant::now() < deadline => {}
            other => return other,
        }
    }
}

/// The window's way: stop, step to the `return`, evaluate there, step over the `return` of a
/// function called from the `__main__` block; the stop is on the calling line.
#[test]
fn step_over_a_return_into_the_main_block_as_the_window_waits() {
    let Some(adapter) = known_adapters()
        .into_iter()
        .find(|a| a.name == "debugpy")
        .and_then(|a| a.command)
    else {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "required tool missing: debugpy"
        );
        eprintln!("skipped: debugpy is not installed");
        return;
    };
    let dir = std::env::temp_dir().join(format!("ferris-idea-pyret2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir: PathBuf = dir.canonicalize().unwrap();
    let script = dir.join("tides.py");
    std::fs::write(&script, TIDES).unwrap();
    let launch = json!({
        "type": "python", "request": "launch", "program": script, "args": [], "cwd": dir,
        "env": {}, "console": "internalConsole", "justMyCode": true, "stopOnEntry": false,
    });
    let breakpoints = BTreeMap::from([(script.clone(), vec![SourceBreakpoint::from(3)])]);
    let (mut s, _) = DebugSession::launch(
        &adapter,
        "debugpy",
        launch,
        &breakpoints,
        &Default::default(),
    )
    .unwrap();
    let (thread, line, _) = at(&wait_in_slices(&mut s));
    assert_eq!(line, 3);
    let _ = s.threads();
    s.next(thread).unwrap();
    let (thread, line, _) = at(&wait_in_slices(&mut s));
    assert_eq!(line, 4);
    let frame = s.stack_trace(thread).unwrap()[0].id;
    let _ = s.evaluate_value("readings", frame, "hover");
    let _ = s.threads();
    s.next(thread).unwrap();
    let state = wait_in_slices(&mut s);
    let (_, line, name) = at(&state);
    assert_eq!(line, 9, "stopped at {name}:{line}");
    let _ = std::fs::remove_dir_all(&dir);
}
