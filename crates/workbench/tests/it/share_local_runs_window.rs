//! `SPEC-0323` v29 AK-88 and AK-89 (behaviour 111): a project shared from its window, with a second
//! window as the guest on the real listener. Typing goes both ways and each takes back their own;
//! what the owner starts while sharing is in the room by its rules, what ran before is not; the
//! owner's window shows the guest's run and ends it; after the end the window keeps what it started
//! and starts the next run alone.

#![cfg(target_os = "macos")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_debugger::{Runtime, Target};
use ferris_idea_remote::{LiveProject, PairedProject, Timing};
use ferris_idea_workbench::{DebugState, WorkbenchView, semantics};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::pair_device_window::{
    CHILD, click, device_reads_code, in_a_child, menu, node, open, private, until, visual,
};

#[test]
fn what_the_owner_starts_while_sharing_is_in_the_room() {
    in_a_child("share_local_runs_window::runs_child");
}

const HOLD: &str = "command = [\"sh\", \"-c\", \"echo ready-$((40+2)); exec sleep 60\"]\n";

/// The project has one run configuration, `name`.
fn only_run(project: &Path, name: &str) {
    let text = format!("[[run]]\nname = \"{name}\"\n{HOLD}");
    std::fs::write(project.join(".ferris-idea/run.toml"), text).unwrap();
}

/// A program under a debugger that listens for one client, always stopped in `main`.
fn debuggee(source: PathBuf) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let (mut out, mut inp) = (stream.try_clone().unwrap(), BufReader::new(stream));
        let mut send = move |m: Value| {
            let text = m.to_string();
            let _ = write!(out, "Content-Length: {}\r\n\r\n{text}", text.len());
        };
        loop {
            let mut head = String::new();
            if inp.read_line(&mut head).unwrap_or(0) == 0 {
                return;
            }
            let Some(n) = head.strip_prefix("Content-Length:") else {
                continue;
            };
            let mut bytes = vec![0; n.trim().parse::<usize>().unwrap() + 2];
            inp.read_exact(&mut bytes).unwrap();
            let ask: Value = serde_json::from_slice(&bytes[2..]).unwrap();
            let frame = json!({"id": 7, "name": "main", "line": 1, "column": 1,
                "source": {"path": source}});
            let body = match ask["command"].as_str().unwrap() {
                "threads" => json!({"threads": [{"id": 1, "name": "main"}]}),
                "stackTrace" => json!({"stackFrames": [frame], "totalFrames": 1}),
                "scopes" => json!({"scopes": []}),
                _ => json!({}),
            };
            send(
                json!({"seq": 1, "type": "response", "request_seq": ask["seq"], "success": true,
                "command": ask["command"], "body": body}),
            );
            let event = |name: &str, body: Value| json!({"seq": 1, "type": "event", "event": name, "body": body});
            match ask["command"].as_str().unwrap() {
                "attach" => send(event("initialized", json!({}))),
                "configurationDone" => send(event(
                    "stopped",
                    json!({"reason": "breakpoint", "threadId": 1, "allThreadsStopped": true}),
                )),
                _ => {}
            }
        }
    });
    port
}

/// Shares the project and lets a guest in as a runner; their window on it.
fn a_guest_comes_in(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> LiveProject {
    menu("Remote.ShareProject", cx);
    click("room-share-project", cx);
    click("pair-start", cx);
    let (addr, store, id, pending) = device_reads_code(bench, dir, "eve", cx);
    let came = std::thread::spawn(move || {
        let done = pending.confirm(&store).is_ok();
        (done, store)
    });
    click("pair-match", cx);
    until(cx, "the role is asked", |cx| {
        node("pair-role-runner", cx).is_some()
    });
    click("pair-role-runner", cx);
    click("pair-let-in", cx);
    let (done, store) = came.join().unwrap();
    assert!(done);
    until(cx, "the dialog says how it went", |cx| {
        node("pair-close", cx).is_some()
    });
    click("pair-close", cx);
    click("room-share-close", cx);
    let folder = dir.parent().unwrap().join("project").display().to_string();
    let project =
        PairedProject::open_with(&addr.to_string(), &folder, None, store, id).expect("let in");
    LiveProject::start(Box::new(project), Timing::default())
}

/// What `live`'s person sees of `kind` (`run`, `term` or `dap`): who started it, and its name or mode.
fn seen(live: &LiveProject, kind: &str) -> Vec<(bool, String)> {
    let (method, list, says) = match kind {
        "run" => ("run.list", "runs", "name"),
        "term" => ("term.list", "terminals", "mode"),
        _ => ("dap.list", "sessions", "mode"),
    };
    let v = live
        .host_call(method, json!({}), Duration::from_secs(10))
        .unwrap();
    let list = v[list].as_array().unwrap_or_else(|| panic!("{v}"));
    list.iter()
        .map(|x| (x["own"] == true, x[says].as_str().unwrap_or("?").to_owned()))
        .collect()
}

fn text(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.active_text(cx))
        .unwrap_or_default()
}

/// The tabs of the Run tool window and which of them run.
fn tabs(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    bench.read_with(cx, |b, cx| {
        let states = b.run_view().map(|v| v.read(cx).tab_states());
        (states.unwrap_or_default().into_iter())
            .map(|(name, on, ..)| (name, on))
            .collect()
    })
}

fn tab(name: &str, on: bool) -> (String, bool) {
    (name.to_owned(), on)
}

/// Runs the project's configuration with the button's action and waits for its output.
fn runs(bench: &Entity<WorkbenchView>, name: &str, cx: &mut VisualTestContext) {
    menu("Run", cx);
    until(cx, &format!("{name} runs"), |cx| {
        let out = bench.read_with(cx, |b, cx| b.run_view()?.read(cx).output_of(name));
        out.is_some_and(|o| o.contains("ready-42"))
    });
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn runs_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
        ferris_idea_host::bind(
            backend,
            ferris_idea_host::HostOptions {
                language_servers: false,
                shell: Some("/bin/sh".into()),
                ..ferris_idea_host::HostOptions::default()
            },
        );
    }));
    let dir = private(&root.join("shared"));
    let bench = open(&dir, true, cx);
    let project = dir.join("project");
    ferris_idea_core::trust::trust_for_process(&project);
    let own = bench.read_with(cx, |b, _| b.remote_live().unwrap());
    let vcx = visual(&bench, cx);

    // Before the sharing: a run and a shell of the window alone.
    only_run(&project, "before");
    runs(&bench, "before", vcx);
    bench.update_in(vcx, |b, window, cx| b.new_terminal_tab(window, cx));
    let guest = a_guest_comes_in(&bench, &dir.join("eve"), vcx);
    let eve = {
        let live = guest.clone();
        let handle = vcx
            .update(|_, cx| ferris_idea_workbench::open_live_window(live, cx))
            .unwrap();
        let window = handle.downcast::<WorkbenchView>().unwrap();
        window.root(vcx).unwrap()
    };
    let ecx = visual(&eve, vcx);
    until(ecx, "both windows are in the room", |cx| {
        [&bench, &eve].map(|w| w.read_with(cx, |b, _| b.room_view().is_some())) == [true, true]
    });
    for kind in ["run", "term", "dap"] {
        assert_eq!(
            seen(&guest, kind),
            [],
            "{kind}: what ran before stays alone"
        );
        assert_eq!(seen(&own, kind), [], "{kind}");
    }

    typing_goes_both_ways(&bench, &eve, vcx, ecx);

    // A run.
    only_run(&project, "shared");
    runs(&bench, "shared", vcx);
    assert_eq!(
        tabs(&bench, vcx),
        [tab("before", true), tab("shared", true)]
    );
    assert_eq!(seen(&guest, "run"), [(false, "shared".to_owned())]);

    // A terminal: nobody sees it until it is shared.
    bench.update_in(vcx, |b, window, cx| {
        b.new_terminal_tab(window, cx);
        window.focus(&b.terminal().unwrap().read(cx).focus(), cx);
    });
    until(vcx, "the shell runs on the backend", |_| {
        seen(&own, "term") == [(true, "off".to_owned())]
    });
    vcx.simulate_input("echo said-$((40+2))");
    vcx.simulate_keystrokes("enter");
    until(vcx, "the shell answers", |cx| {
        let said = bench.read_with(cx, |b, cx| b.terminal_text(cx));
        said.is_some_and(|s| s.contains("said-42"))
    });
    assert_eq!(seen(&guest, "term"), []);
    share(&own, "term", "read");
    assert_eq!(seen(&guest, "term"), [(false, "read".to_owned())]);

    // A debug session, too.
    let target = Target::Address {
        host: "127.0.0.1".into(),
        port: debuggee(project.join("a.txt")),
    };
    bench.update_in(vcx, |b, window, cx| {
        b.attach(Runtime::Python, target, "program", window, cx)
    });
    until(vcx, "the program is stopped", |cx| {
        bench.read_with(cx, |b, cx| {
            let v = b.debug_view().map(|v| v.read(cx).state().clone());
            matches!(v, Some(DebugState::Paused(_)))
        })
    });
    assert_eq!(seen(&own, "dap"), [(true, "off".to_owned())]);
    assert_eq!(seen(&guest, "dap"), []);
    share(&own, "dap", "read");
    assert_eq!(seen(&guest, "dap"), [(false, "read".to_owned())]);

    menu("Stop", vcx);
    until(vcx, "the debugging is over", |cx| {
        bench.read_with(cx, |b, cx| {
            let v = b.debug_view().map(|v| v.read(cx).state().clone());
            matches!(v, Some(DebugState::Ended(_)))
        })
    });

    // The guest's run is in the owner's window and ends there.
    menu("ActivateRunToolWindow", vcx);
    guest
        .host_call(
            "run.start",
            json!({"name": "shared"}),
            Duration::from_secs(10),
        )
        .unwrap();
    until(vcx, "the owner sees the guest's run", |cx| {
        tabs(&bench, cx).contains(&tab("shared (eve)", true))
    });
    let view = bench.read_with(vcx, |b, _| b.run_view().unwrap());
    view.update(vcx, |v, cx| v.select_title("shared (eve)", cx));
    menu("Stop", vcx);
    until(vcx, "it is over", |cx| {
        tabs(&bench, cx).contains(&tab("shared (eve)", false))
    });

    // After the end the window goes on with what it started, and starts the next run alone.
    menu("Remote.ShareProject", vcx);
    click("room-share-stop", vcx);
    click("room-share-close", vcx);
    until(vcx, "the window is in no room", |cx| {
        bench.read_with(cx, |b, _| b.room_view().is_none())
    });
    assert!(tabs(&bench, vcx).contains(&tab("shared", true)));
    let listed = seen(&own, "run").len();
    only_run(&project, "after");
    runs(&bench, "after", vcx);
    assert_eq!(seen(&own, "run").len(), listed, "a run of the window alone");
    for name in ["before", "shared", "after"] {
        view.update(vcx, |v, cx| v.select_title(name, cx));
        menu("Stop", vcx);
        until(vcx, &format!("{name} is over"), |cx| {
            tabs(&bench, cx).contains(&tab(name, false))
        });
    }
}

/// The owner's one terminal or debug session gets `mode`.
fn share(own: &LiveProject, kind: &str, mode: &str) {
    let (key, list) = match kind {
        "term" => ("term", "terminals"),
        _ => ("session", "sessions"),
    };
    let limit = Duration::from_secs(10);
    let all = own
        .host_call(&format!("{kind}.list"), json!({}), limit)
        .unwrap();
    let id = all[list][0][key].clone();
    own.host_call(
        &format!("{kind}.share"),
        json!({ key: id, "mode": mode }),
        limit,
    )
    .unwrap();
}

fn typing_goes_both_ways(
    bench: &Entity<WorkbenchView>,
    eve: &Entity<WorkbenchView>,
    vcx: &mut VisualTestContext,
    ecx: &mut VisualTestContext,
) {
    for (w, cx) in [(bench, &mut *vcx), (eve, &mut *ecx)] {
        w.update_in(cx, |b, window, cx| {
            let p = b.remote_local_path("a.txt").unwrap();
            b.open(&p, window, cx);
        });
        until(cx, "a.txt opens", |cx| text(w, cx) == "hello\n");
        w.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    }
    let both = |cx: &mut VisualTestContext, what: &str, now: &str| {
        until(cx, what, |cx| {
            text(bench, cx) == now && text(eve, cx) == now
        });
    };
    vcx.simulate_input("own ");
    both(vcx, "the owner's typing is in both windows", "own hello\n");
    ecx.simulate_keystrokes("end");
    ecx.simulate_input(" eve");
    both(
        ecx,
        "the guest's typing is in both windows",
        "own hello eve\n",
    );
    vcx.simulate_keystrokes("cmd-z");
    both(vcx, "the owner takes back their own", "hello eve\n");
    ecx.simulate_keystrokes("cmd-z");
    both(ecx, "the guest takes back theirs", "hello\n");
}
