//! `run.*` (`SPEC-0318` behaviours 5 and 21–24): the host project's run configurations, run on the
//! host with their before-launch chains; output on two streams (standard output and error) with
//! the last 1 MiB of each kept for `run.attach`, events in the session's event stream. Untrusted
//! host projects run nothing until `run.trust`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ferris_idea_core::{RunConfig, RunConfigs, RunEvent, add_detected, load_run_configs};
use ferris_idea_session::{Backend, Call, ErrorCode, Right, RpcError, SessionHandle};
use serde_json::{Value, json};

use crate::device_runs::{COMPUTER, Device};
use crate::ring::Output;
use crate::{HostOptions, Whose, add, internal, invalid};

struct Run {
    owner: String,
    /// The paired device that started it, in the window's backend.
    device: Option<Device>,
    /// The window asked to stop a device's run.
    stopped_at_computer: AtomicBool,
    name: String,
    started: Instant,
    stdout: Output,
    stderr: Output,
    stop: Mutex<Option<Box<dyn Fn() + Send>>>,
    state: Mutex<Value>,
}

#[derive(Default)]
struct Runs {
    map: Mutex<HashMap<String, Arc<Run>>>,
    next: AtomicU64,
}

impl Runs {
    /// The run of the call, the caller's own or, in a room, another member's
    /// (`SPEC-0323` v11 behaviours 69 and 70).
    fn get(&self, call: &Call) -> Result<(String, Arc<Run>, Whose), RpcError> {
        let id = crate::text(&call.params, "run")?.to_owned();
        let r = self
            .map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
            .ok_or_else(|| RpcError::new(ErrorCode::NotFound, format!("no run {id}")))?;
        let whose = crate::device_runs::whose(call, &r.owner, r.device.as_ref(), "run", &id)?;
        Ok((id, r, whose))
    }
}

/// How `run.list` shows a run to the caller: its own, or another room member's with `by`.
fn listed(call: &Call, id: &str, run: &Run) -> Option<Value> {
    let whose = crate::device_runs::whose(call, &run.owner, run.device.as_ref(), "run", id).ok()?;
    let mut v = run.state.lock().map(|s| s.clone()).unwrap_or_default();
    v["run"] = json!(id);
    v["name"] = json!(run.name);
    v["own"] = json!(matches!(whose, Whose::Own));
    if v["state"] == "running" {
        // How long, not since when: the clocks of host and device differ.
        v["seconds"] = json!(run.started.elapsed().as_secs());
        // What `run.stop` asks of the caller, whoever's run it is.
        v["stop"] = json!(crate::holds(call, Right::Run));
    }
    match whose {
        Whose::Own => {}
        Whose::Member(seat) => {
            v["by"] = json!(seat.name);
            v["client"] = json!(seat.client);
        }
        Whose::Device(device) => device.describe(&mut v),
    }
    Some(v)
}

/// Tells the other members of the room about the run (`SPEC-0323` v11 behaviour 73).
fn tell_room(session: &SessionHandle, id: &str, name: &str, state: Value) {
    let Some(b) = session.backend_now() else {
        return;
    };
    let Some(seat) = b.room_seat(session.id()).filter(|s| !s.guest) else {
        return;
    };
    let mut v = json!({ "run": id, "name": name, "by": seat.name, "client": seat.client });
    if let (Some(o), Some(extra)) = (v.as_object_mut(), state.as_object()) {
        o.extend(extra.clone());
    }
    b.notify_room_members("room.run", v, session.id());
}

/// The configurations of `root`: `.ferris-idea/run.toml` and the ones detected from build files.
pub fn configurations(root: &Path) -> RunConfigs {
    let mut configs = load_run_configs(root);
    if let Ok(ws) = ferris_idea_core::Workspace::open(root)
        && let Ok(files) = ws.files()
    {
        let model = ferris_idea_core::read_project(root, &files);
        // The reference IDE's configurations before the detected ones (SPEC-0049 v3 behaviour 13).
        add_detected(&mut configs, ferris_idea_core::idea_run_configs(root));
        add_detected(&mut configs, ferris_idea_core::suggest_run_configs(&model));
    }
    configs
}

/// What a run marker or ⌃⇧R stands for at `line` of `doc` with `text` (`SPEC-0097`).
fn context_config(root: &Path, doc: &str, text: &str, line: usize) -> Option<RunConfig> {
    let files = ferris_idea_core::Workspace::open(root).ok()?.files().ok()?;
    let model = ferris_idea_core::read_project(root, &files);
    if let Some(lang) = ferris_idea_languages::jvm::Jvm::of(doc) {
        let markers = ferris_idea_languages::jvm::run_markers(lang, text);
        if let Some(m) = markers.iter().find(|m| m.line == line)
            && let (ferris_idea_languages::jvm::MarkerKind::TestMethod, Some(method)) =
                (&m.kind, &m.method)
        {
            return ferris_idea_core::test_method_config(&model, doc, text, method);
        }
    }
    // The test or suite around the line of a Vitest or Jest file (SPEC-0045 v4 behaviour 12).
    if let Some(m) = ferris_idea_languages::js_tests::marker_at(doc, text, line)
        && let Some(c) = ferris_idea_core::js_test_config(
            &model,
            doc,
            text,
            &m.class,
            m.kind == ferris_idea_languages::jvm::MarkerKind::TestClass,
        )
    {
        return Some(c);
    }
    ferris_idea_core::context_config(&model, doc, text)
}

pub(crate) fn trust_refusal(root: &Path) -> RpcError {
    RpcError::new(ErrorCode::Denied, ferris_idea_core::trust::refusal(root))
        .hint("trust the host project with run.trust (the window's trust banner)")
}

/// Joins two new streams to a run's outputs.
/// The streams of an attach (standard output, error) and the offsets they start at.
type Attached = ((u32, u32), (u64, u64));

/// New streams for the run's standard output and error, from the given offsets (or everything
/// kept); returns the streams and the offsets they start at.
fn attach(
    session: &SessionHandle,
    run: &Arc<Run>,
    from: (Option<u64>, Option<u64>),
) -> Result<Attached, RpcError> {
    let none = || RpcError::new(ErrorCode::Unavailable, "the session has no connection now");
    let out = session.open_stream().ok_or_else(none)?;
    let err = session.open_stream().ok_or_else(none)?;
    let ids = (out.id(), err.id());
    let (o, e) = (run.stdout.clone(), run.stderr.clone());
    let starts = (o.start_for(from.0), e.start_for(from.1));
    std::thread::spawn(move || o.attach(out, starts.0));
    std::thread::spawn(move || e.attach(err, starts.1));
    Ok((ids, starts))
}

/// Read-only streams of another member's run (`SPEC-0323` v11 behaviours 69 and 72).
fn watch(
    session: &SessionHandle,
    run: &Arc<Run>,
    from: (Option<u64>, Option<u64>),
) -> Result<Attached, RpcError> {
    let none = || RpcError::new(ErrorCode::Unavailable, "the session has no connection now");
    let out = session.open_stream().ok_or_else(none)?;
    let err = session.open_stream().ok_or_else(none)?;
    let ids = (out.id(), err.id());
    let starts = (run.stdout.start_for(from.0), run.stderr.start_for(from.1));
    run.stdout.watch(out, starts.0);
    run.stderr.watch(err, starts.1);
    Ok((ids, starts))
}

/// The configurations and the name a `run.start` or `dap.plan` asks for (`name` or `context`).
pub(crate) fn requested_config(call: &Call) -> Result<(RunConfigs, String), RpcError> {
    let root = call.root.clone();
    match (&call.params["name"], &call.params["context"]) {
        (Value::String(n), _) if !call.params["configs"].is_null() => {
            Ok((planned(call)?, n.clone()))
        }
        (Value::String(n), _) => Ok((configurations(&root), n.clone())),
        (_, ctx @ Value::Object(_)) => {
            let b = crate::backend_of(call)?;
            let doc = crate::paths::doc_param(&root, ctx)?;
            let line = ctx["line"].as_u64().unwrap_or(0) as usize;
            let text = match b.document(&doc) {
                Some(d) => d.text,
                None => std::fs::read_to_string(crate::resolve(&root, &doc)?).map_err(internal)?,
            };
            let c = context_config(&root, &doc, &text, line).ok_or_else(|| {
                RpcError::new(
                    ErrorCode::NotFound,
                    format!("nothing to run at {doc}:{}", line + 1),
                )
            })?;
            let name = c.name.clone();
            Ok((
                RunConfigs {
                    configs: vec![c],
                    problems: Vec::new(),
                },
                name,
            ))
        }
        _ => Err(invalid("`name` or `context` is missing")),
    }
}

/// The configurations the window of this process planned itself (`SPEC-0323` v31 behaviour 111): of
/// nobody else, since what they start need not stand in the project.
fn planned(call: &Call) -> Result<RunConfigs, RpcError> {
    if !plans_itself(call)? {
        return Err(RpcError::new(
            ErrorCode::NotGranted,
            "only the window itself starts a run that is not one of the project's",
        ));
    }
    let mut configs: Vec<RunConfig> = serde_json::from_value(call.params["configs"].clone())
        .map_err(|e| invalid(format!("`configs`: {e}")))?;
    let verbatim = call.params["verbatim"].as_array();
    for c in &mut configs {
        c.verbatim = verbatim.is_some_and(|names| names.iter().any(|n| *n == c.name));
    }
    Ok(RunConfigs {
        configs,
        problems: Vec::new(),
    })
}

/// Whether the call comes from the window in whose process this backend runs.
fn plans_itself(call: &Call) -> Result<bool, RpcError> {
    Ok(!call.device && crate::backend_of(call)?.serves_window_ui())
}

/// Binds `run.*`.
pub fn bind(backend: &Backend, options: &HostOptions) {
    let runs = Arc::new(Runs::default());
    let trust_file = options.trust_file.clone();
    add(backend, "run", "run.configs", Right::View, false, |call| {
        let c = configurations(&call.root);
        Ok(json!({
            "configs": c.configs, "problems": c.problems,
            "trusted": ferris_idea_core::trust::allows_project_code(&call.root),
        }))
    });
    add(backend, "run", "run.trust", Right::Run, true, move |call| {
        let file = trust_file
            .clone()
            .or_else(ferris_idea_core::trust::trust_file)
            .ok_or_else(|| {
                RpcError::new(ErrorCode::Unavailable, "no settings folder on the host")
            })?;
        ferris_idea_core::trust::add_location(
            &file,
            &call.root,
            ferris_idea_core::trust::TrustKind::Project,
        )
        .map_err(internal)?;
        // Effective now, without reading the file again.
        ferris_idea_core::trust::trust_for_process(&call.root);
        Ok(json!({ "trusted": true }))
    });
    let r = Arc::clone(&runs);
    add(backend, "run", "run.start", Right::Run, true, move |call| {
        let root = call.root.clone();
        if !ferris_idea_core::trust::allows_project_code(&root) {
            return Err(trust_refusal(&root));
        }
        let (configs, name) = requested_config(call)?;
        // What the window planned opens its pages where the person is: here.
        let start = if call.params["configs"].is_null() {
            ferris_idea_core::start_host_run
        } else {
            ferris_idea_core::start_window_run
        };
        let handle = start(&root, &configs, &name).map_err(|e| {
            if e.contains("Safe mode") {
                trust_refusal(&root)
            } else {
                RpcError::new(ErrorCode::NotFound, e)
            }
        })?;
        let id = format!("r{}", r.next.fetch_add(1, Ordering::SeqCst) + 1);
        let flag = handle.stopper();
        let run = Arc::new(Run {
            owner: call.session.id().to_owned(),
            device: Device::of(call),
            stopped_at_computer: AtomicBool::new(false),
            name: name.to_owned(),
            started: Instant::now(),
            stdout: Output::default(),
            stderr: Output::default(),
            stop: Mutex::new(Some(Box::new(move || {
                flag.store(true, Ordering::SeqCst);
            }))),
            state: Mutex::new(json!({ "state": "running" })),
        });
        r.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), Arc::clone(&run));
        // Before anything of the run is reported, and also when the device's connection is gone.
        if let (Some(d), Some(b)) = (&run.device, call.session.backend_now()) {
            d.tell_window(&b, "run.device", json!({ "run": id, "name": name }));
        }
        {
            let (run, session, id) = (Arc::clone(&run), call.session.clone(), id.clone());
            std::thread::spawn(move || follow(handle, &run, &session, &id));
        }
        {
            let run = Arc::clone(&run);
            call.session.on_end(Box::new(move || {
                if let Some(stop) = run.stop.lock().ok().and_then(|mut s| s.take()) {
                    stop();
                }
            }));
        }
        let ((stdout, stderr), _) = attach(&call.session, &run, (Some(0), Some(0)))?;
        tell_room(&call.session, &id, &name, json!({ "state": "running" }));
        Ok(json!({ "run": id, "name": name, "stdout": stdout, "stderr": stderr }))
    });
    let r = Arc::clone(&runs);
    add(backend, "run", "run.stop", Right::Run, true, move |call| {
        // Another member's run needs the `run` right too, which this method already asks.
        let (id, run, whose) = r.get(call)?;
        if matches!(whose, Whose::Device(_)) {
            run.stopped_at_computer.store(true, Ordering::SeqCst);
        }
        if let Some(stop) = run.stop.lock().ok().and_then(|mut s| s.take()) {
            stop();
        }
        Ok(json!({ "run": id, "stopping": true }))
    });
    let r = Arc::clone(&runs);
    add(
        backend,
        "run",
        "run.attach",
        Right::View,
        false,
        move |call| {
            let (id, run, whose) = r.get(call)?;
            let from = (
                call.params["stdout_from"].as_u64(),
                call.params["stderr_from"].as_u64(),
            );
            let ((stdout, stderr), (so, se)) = match whose {
                Whose::Own if !crate::holds(call, Right::Run) => {
                    return Err(RpcError::new(
                        ErrorCode::NotGranted,
                        "run.attach of an own run needs the right run",
                    ));
                }
                Whose::Own => attach(&call.session, &run, from)?,
                Whose::Member(_) | Whose::Device(_) => watch(&call.session, &run, from)?,
            };
            Ok(json!({
                "run": id, "stdout": stdout, "stderr": stderr,
                "stdout_from": so, "stderr_from": se,
            }))
        },
    );
    let r = Arc::clone(&runs);
    add(
        backend,
        "run",
        "run.list",
        Right::View,
        false,
        move |call| {
            let map = r.map.lock().unwrap_or_else(|e| e.into_inner());
            let mut list: Vec<Value> = map
                .iter()
                .filter_map(|(id, x)| listed(call, id, x))
                .collect();
            list.sort_by_key(|v| v["run"].as_str().unwrap_or_default().to_owned());
            Ok(json!({ "runs": list }))
        },
    );
}

/// Turns a run's events into stream data and `run.event` notifications until it ends.
fn follow(handle: ferris_idea_core::RunHandle, run: &Run, session: &SessionHandle, id: &str) {
    while let Ok(event) = handle.events.recv() {
        match event {
            RunEvent::Started { name, command } => {
                session.notify(
                    "run.event",
                    json!({ "run": id, "kind": "started", "name": name, "command": command }),
                );
            }
            RunEvent::Output { stderr, text } => {
                let mut line = text.into_bytes();
                line.push(b'\n');
                if stderr {
                    run.stderr.push(&line);
                } else {
                    run.stdout.push(&line);
                }
            }
            RunEvent::Finished(outcome) => {
                if let Some(report) = &outcome.report {
                    session.notify(
                        "run.event",
                        json!({ "run": id, "kind": "tests", "name": outcome.name, "report": report }),
                    );
                }
                let mut v = json!({
                    "run": id, "kind": "finished", "name": outcome.name,
                    "exit_code": outcome.exit_code, "timed_out": outcome.timed_out,
                    "stopped": outcome.stopped, "start_error": outcome.start_error,
                    "millis": outcome.millis, "success": outcome.success(),
                });
                if let Ok(mut s) = run.state.lock() {
                    *s = json!({ "state": "finished", "exit_code": outcome.exit_code,
                        "success": outcome.success(), "stopped": outcome.stopped });
                }
                let at_computer = outcome.stopped && run.stopped_at_computer.load(Ordering::SeqCst);
                if at_computer {
                    v["stopped_by"] = json!(COMPUTER);
                }
                // The notice first: a window that hears `finished` finds it in `notice.list`
                // (`SPEC-0324` v3 behaviour 13).
                let title = if at_computer {
                    format!("{} was stopped at the computer", outcome.name)
                } else {
                    notice_title(
                        &outcome.name,
                        outcome.success(),
                        outcome.report.as_ref().map(|r| &r.totals),
                    )
                };
                session.post_notice("run", &title, None);
                session.notify("run.event", v);
                tell_room(
                    session,
                    id,
                    &outcome.name,
                    json!({ "state": "finished", "exit_code": outcome.exit_code,
                        "success": outcome.success() }),
                );
            }
            RunEvent::ChainStopped { failed } => {
                session.notify(
                    "run.event",
                    json!({ "run": id, "kind": "chain_stopped", "failed": failed }),
                );
            }
        }
    }
    run.stdout.end("done");
    run.stderr.end("done");
    if let Ok(mut s) = run.stop.lock() {
        s.take();
    }
}

/// The notice of a finished run (`SPEC-0324` behaviour 13): with a test report and failures, how
/// many of how many tests failed (v9), else whether the run finished or failed.
fn notice_title(name: &str, success: bool, totals: Option<&ferris_idea_core::Totals>) -> String {
    match totals {
        Some(t) if t.failed + t.errors > 0 => {
            format!(
                "{name}: {} of {} tests failed",
                t.failed + t.errors,
                t.tests
            )
        }
        _ if success => format!("{name} finished"),
        _ => format!("{name} failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::Totals;

    /// SPEC-0324 v9 AK-23: a run with failing tests says how many of how many failed.
    #[test]
    fn a_failing_test_run_names_its_failures() {
        let t = |tests, failed, errors| Totals {
            tests,
            passed: tests - failed - errors,
            failed,
            errors,
            skipped: 0,
        };
        assert_eq!(
            notice_title("unit", false, Some(&t(12, 2, 1))),
            "unit: 3 of 12 tests failed"
        );
        assert_eq!(
            notice_title("unit", true, Some(&t(12, 0, 0))),
            "unit finished"
        );
        assert_eq!(notice_title("build", false, None), "build failed");
        assert_eq!(notice_title("build", true, None), "build finished");
    }
}
