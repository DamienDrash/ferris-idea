//! `SPEC-0323` v21 and v22, AK-65 and AK-67, in two real windows of the test harness on one
//! backend: the owner starts a debug session on the host and shares it in the Debug tool window, a
//! second member opens it in

//! theirs, watches while they only may, steps once they are allowed to, and loses it when the
//! owner stops sharing. The room, the host's `dap` family and the adapter's process are real; the
//! adapter itself is a small script that is always stopped in `main`.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing, Unsaved};
use ferris_idea_session::{Backend, Peer, Right};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::debug_model::{Command, Kind, Launch};
use ferris_idea_workbench::{DebugState, RemoteLaunch, RemoteStateDir, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::json;

/// Stopped in `main` from the start; each step goes one line on.
const ADAPTER: &str = r#"#!/usr/bin/env python3
import json, sys
inp, out = sys.stdin.buffer, sys.stdout.buffer
seq, line = 0, 1
def send(m):
    global seq
    seq += 1
    m["seq"] = seq
    b = json.dumps(m).encode()
    out.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
    out.flush()
def event(name, body):
    send({"type": "event", "event": name, "body": body})
def stopped(reason):
    event("stopped", {"reason": reason, "threadId": 1, "allThreadsStopped": True})
while True:
    head = inp.readline()
    if not head:
        break
    if not head.lower().startswith(b"content-length:"):
        continue
    n = int(head.split(b":")[1])
    inp.readline()
    req = json.loads(inp.read(n))
    cmd, args, body = req["command"], req.get("arguments") or {}, {}
    if cmd == "initialize":
        body = {"supportsConfigurationDoneRequest": True}
    elif cmd == "threads":
        body = {"threads": [{"id": 1, "name": "main"}]}
    elif cmd == "stackTrace":
        body = {"stackFrames": [{"id": 7, "name": "main", "line": line, "column": 1,
                                 "source": {"path": sys.argv[1]}}], "totalFrames": 1}
    elif cmd == "scopes":
        body = {"scopes": [{"name": "Locals", "variablesReference": 9, "expensive": False}]}
    elif cmd == "variables":
        body = {"variables": [{"name": "step", "value": str(line), "variablesReference": 0}]}
    elif cmd == "evaluate":
        body = {"result": "seen " + args["expression"], "variablesReference": 0}
    elif cmd == "setBreakpoints":
        body = {"breakpoints": [{"verified": True} for _ in args.get("breakpoints", [])]}
    send({"type": "response", "request_seq": req["seq"], "command": cmd, "success": True,
          "body": body})
    if cmd in ("launch", "attach"):
        event("initialized", {})
    elif cmd == "configurationDone":
        event("output", {"category": "stdout", "output": "hello from the program\n"})
        stopped("breakpoint")
    elif cmd == "next":
        line += 1
        stopped("step")
    elif cmd == "disconnect":
        event("terminated", {})
        break
"#;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-room-debug-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/main.py"), "a = 1\nb = 2\nc = 3\n").unwrap();
    let adapter = dir.join("adapter");
    std::fs::write(&adapter, ADAPTER).unwrap();
    std::fs::set_permissions(&adapter, std::fs::Permissions::from_mode(0o755)).unwrap();
    ferris_idea_core::trust::trust_for_process(&dir.join("project"));
    dir
}

fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out: {what}");
}

fn spot(id: &str, cx: &mut VisualTestContext) -> Option<gpui::Point<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    })
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let at = spot(id, cx).unwrap_or_else(|| panic!("no control {id} in view"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn show(
    live: &LiveProject,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window = handle.downcast::<WorkbenchView>().unwrap();
    let bench = window.root(cx).unwrap();
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(900.)));
    bench.update_in(vcx, |b, window, cx| b.toggle_debug_window(window, cx));
    (bench, vcx)
}

/// What the Debug tool window shows: paused, the frames' names, the variables, the console.
fn shown(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
) -> (bool, Vec<String>, Option<String>, String) {
    bench.read_with(cx, |b, cx| {
        let v = b.debug_view().expect("the Debug tool window");
        let v = v.read(cx);
        (
            matches!(v.state(), DebugState::Paused(_)),
            v.frame_names(),
            v.variable_value("step"),
            v.console().to_owned(),
        )
    })
}

/// The test id of the focused control.
fn focused(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let on = tree.focused().and_then(|n| n.test_id());
        on.unwrap_or_default().to_owned()
    })
}

fn launch(
    live: &LiveProject,
    bench: &Entity<WorkbenchView>,
    project: &Path,
    cx: &mut VisualTestContext,
) {
    let stand_in = bench.read_with(cx, |b, _| b.remote_local_path("").unwrap());
    let launch = Launch {
        kind: Kind::Python,
        adapter: Vec::new(),
        interpreter: None,
        program: project.join("main.py"),
        args: Vec::new(),
        cwd: project.to_path_buf(),
        env: Default::default(),
        breakpoints: Default::default(),
        prepare: String::new(),
        special: Default::default(),
        attach: None,
        browser: None,
        remote: Some(RemoteLaunch {
            live: live.clone(),
            stand_in,
            root: project.display().to_string(),
            attach: None,
            target_root: None,
        }),
    };
    let view = bench.read_with(cx, |b, _| b.debug_view().unwrap());
    view.update(cx, |v, cx| v.start("app", launch, cx));
}

#[gpui::test]
fn a_member_opens_a_shared_debug_session_and_steps_when_allowed(cx: &mut TestAppContext) {
    if std::process::Command::new("python3")
        .arg("-V")
        .output()
        .is_err()
    {
        eprintln!("skipped: the stand-in debug adapter needs python3");
        return;
    }
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = scratch();
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    let project = dir.join("project");
    let backend: Arc<Mutex<Option<Backend>>> = Arc::default();
    let kept = Arc::clone(&backend);
    let command = vec![
        dir.join("adapter").display().to_string(),
        project.join("main.py").display().to_string(),
    ];
    let setup: Setup = Arc::new(move |b| {
        ferris_idea_session::room::bind(b, ferris_idea_session::room::RoomConfig::default());
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                extra_adapters: vec![("debugpy".into(), command.clone())],
                ..ferris_idea_host::HostOptions::default()
            },
        );
        *kept.lock().unwrap() = Some(b.clone());
    });
    let ada = InProcessProject::open_fixed_with(
        "room-debug-ada",
        &project,
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let ada = LiveProject::start(Box::new(ada), Timing::default());
    ada.call("room.create", json!({"name": "demo"})).unwrap();
    let link = ada.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
    let b = backend.lock().unwrap().clone().expect("the backend");
    let rita = InProcessProject::open_on(
        &b,
        "room-debug-rita",
        &project,
        Peer {
            name: "ssh:rita@10.0.0.7".into(),
            rights: Right::ALL.to_vec(),
        },
    )
    .unwrap();
    let rita = LiveProject::start(Box::new(rita), Timing::default());
    rita.call("room.join", json!({"link": link})).unwrap();

    let (theirs, rx) = show(&rita, cx);
    let (own, ax) = show(&ada, cx);
    for (bench, x) in [(&own, &mut *ax), (&theirs, &mut *rx)] {
        until(x, "the window is in the room", |cx| {
            bench.read_with(cx, |b, _| b.room_view().is_some())
        });
    }

    // Ada makes Rita a runner; Rita's window comes back into the room by itself with the role.
    let runner = json!({"person": "ssh:rita", "role": "runner"});
    ada.call("room.set_role", runner).unwrap();
    until(rx, "Rita's window is back as a runner", |_| {
        rita.call("room.status", json!({})).is_ok_and(|s| {
            let here = s["participants"].as_array().unwrap();
            here.iter()
                .any(|p| p["id"] == "ssh:rita" && p["role"] == "runner")
        })
    });

    // Ada debugs; nothing is shared by itself.
    launch(&ada, &own, &project, ax);
    until(ax, "Ada's program is stopped", |cx| shown(&own, cx).0);
    let mode = |cx: &mut VisualTestContext| {
        own.read_with(cx, |b, cx| b.debug_view().unwrap().read(cx).shared_mode())
    };
    let rows = |cx: &mut VisualTestContext| {
        theirs.read_with(cx, |b, cx| b.debug_view().unwrap().read(cx).shared_rows())
    };
    assert_eq!(mode(ax), Some("off"));
    assert!(rows(rx).is_empty());

    // Shared for watching: Rita opens it and sees where it stands, but cannot step.
    click("debug-share-read", ax);
    until(ax, "the host shares it", |cx| mode(cx) == Some("read"));
    until(rx, "Rita's window lists it", |cx| {
        rows(cx).iter().any(|r| r.contains("watch only"))
    });
    click("debug-watch-shared-0", rx);
    until(rx, "Rita sees the stop and its stack", |cx| {
        let (paused, frames, _, console) = shown(&theirs, cx);
        paused && frames == ["main"] && console.contains("hello from the program")
    });
    let step = |cx: &mut VisualTestContext| {
        let v = theirs.read_with(cx, |b, _| b.debug_view().unwrap());
        assert!(v.update(cx, |v, cx| v.command(Command::StepOver, cx)));
    };
    step(rx);
    until(rx, "the step is refused in the console", |cx| {
        shown(&theirs, cx).3.contains("[Ferris IDEA]")
    });
    ax.run_until_parked();
    assert_eq!(shown(&own, ax).2.as_deref(), Some("1"), "nothing moved");

    // Shared for control: Rita's step moves the program in both windows.
    click("debug-share-control", ax);
    until(ax, "the host allows control", |cx| {
        mode(cx) == Some("control")
    });
    until(rx, "Rita's window knows", |cx| {
        rows(cx).iter().any(|r| r.contains("watch and control"))
    });
    step(rx);
    until(rx, "Rita sees the next line with its variables", |cx| {
        let (paused, _, step, _) = shown(&theirs, cx);
        paused && step.as_deref() == Some("2")
    });
    until(ax, "Ada's window follows the step", |cx| {
        shown(&own, cx).2.as_deref() == Some("2")
    });
    // What only the owner does stays theirs, and is said.
    let v = theirs.read_with(rx, |b, _| b.debug_view().unwrap());
    v.update(rx, |v, cx| v.command(Command::ResetFrame(7), cx));
    until(rx, "the refusal names whose session it is", |cx| {
        shown(&theirs, cx).3.contains("only they can do that")
    });

    // Not shared any more: Rita's window lets go, Ada's session goes on.
    click("debug-share-off", ax);
    until(rx, "Rita's window says so and lists nothing", |cx| {
        let ended = theirs.read_with(cx, |b, cx| {
            matches!(
                b.debug_view().unwrap().read(cx).state(),
                DebugState::Ended(_)
            )
        });
        ended && shown(&theirs, cx).3.contains("stopped sharing") && rows(cx).is_empty()
    });
    assert!(shown(&own, ax).0, "Ada's program is still stopped there");

    // AK-82 (v28 behaviour 106): the same with keys alone, from the tool window with the focus.
    for (bench, x) in [(&own, &mut *ax), (&theirs, &mut *rx)] {
        x.run_until_parked();
        bench.update_in(x, |b, window, cx| {
            window.focus(&b.debug_view().unwrap().read(cx).focus(), cx);
        });
    }
    ax.simulate_keystrokes("tab");
    assert_eq!(focused(ax), "debug-share-off");
    ax.simulate_keystrokes("tab space");
    until(ax, "the host shares it again", |cx| {
        mode(cx) == Some("read")
    });
    assert_eq!(focused(ax), "debug-share-read");
    until(rx, "Rita's window lists it again", |cx| rows(cx).len() == 1);
    rx.simulate_keystrokes("tab");
    assert_eq!(focused(rx), "debug-watch-shared-0");
    rx.simulate_keystrokes("enter");
    until(rx, "Rita sees the stop again", |cx| shown(&theirs, cx).0);
    // The stop opens its line in the editor, which takes the focus as in every debug session. Back in the
    // tool window the focused row goes with the sharing.
    until(rx, "the line of the stop has the focus", |cx| {
        focused(cx) != "debug-watch-shared-0"
    });
    theirs.update_in(rx, |b, window, cx| {
        window.focus(&b.debug_view().unwrap().read(cx).focus(), cx);
    });
    rx.simulate_keystrokes("tab");
    assert_eq!(focused(rx), "debug-watch-shared-0");
    ax.simulate_keystrokes("shift-tab enter");
    until(rx, "and it ends again", |cx| rows(cx).is_empty());
    until(rx, "the focus stays in the tool window", |cx| {
        theirs.update_in(cx, |b, window, cx| {
            b.debug_view().unwrap().read(cx).focus().is_focused(window)
        })
    });
    let _ = rita.close(Unsaved::Discard);
    let _ = ada.close(Unsaved::Discard);
    let _ = std::fs::remove_dir_all(&dir);
}
