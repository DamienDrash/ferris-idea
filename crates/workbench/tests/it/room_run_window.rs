//! `SPEC-0323` v13 AK-47 (window part) in a real remote project window of the test harness: the
//! window follows a second participant (Bob) on the same backend, and the run Bob starts opens
//! read-only in the window's Run tool window. The room and its notifications are real; the host's
//! `run` family is a stand-in here that streams two lines (its real form is tested in
//! `ferris-idea-host`, `room_share`).

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing};
use ferris_idea_session::{Backend, ClientSession, Right, in_process};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, WindowHandle, px};
use serde_json::json;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-room-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), "a\n").unwrap();
    dir
}

fn wait_for(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..600 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting until {what}");
}

/// The host's `run` family as a stand-in: `run.start` tells the room, `run.attach` streams two
/// lines and ends, `run.list` reports the end.
fn fake_runs(b: &Backend) {
    b.register(
        "run",
        "run.start",
        Right::Run,
        Arc::new(|call| {
            let id = call.params["id"].as_str().unwrap_or("r1").to_owned();
            if let Some(b) = call.session.backend_now()
                && let Some(seat) = b.room_seat(call.session.id())
            {
                b.notify_room_members(
                    "room.run",
                    json!({"run": id, "name": "app", "by": seat.name, "client": seat.client,
                        "state": "running"}),
                    call.session.id(),
                );
            }
            Ok(json!({"run": id, "name": "app"}))
        }),
    );
    b.register(
        "run",
        "run.attach",
        Right::View,
        Arc::new(|call| {
            let out = call.session.open_stream().unwrap();
            let err = call.session.open_stream().unwrap();
            let ids = (out.id(), err.id());
            std::thread::spawn(move || {
                out.write(b"first-line\nsecond-line\n");
                out.close("done");
                err.close("done");
            });
            Ok(
                json!({"run": call.params["run"], "stdout": ids.0, "stderr": ids.1,
                "stdout_from": 0, "stderr_from": 0}),
            )
        }),
    );
    b.register(
        "run",
        "run.list",
        Right::View,
        Arc::new(|_| {
            Ok(
                json!({"runs": [{"run": "r2", "name": "app", "state": "finished",
                "exit_code": 0, "success": true, "own": false}]}),
            )
        }),
    );
}

fn run_output(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.run_view()
            .and_then(|v| v.read(cx).selected_output().map(|(_, t)| t))
            .unwrap_or_default()
    })
}

#[gpui::test]
fn the_run_of_the_followed_person_opens_read_only(cx: &mut TestAppContext) {
    let dir = scratch();
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    let backend: Arc<Mutex<Option<Backend>>> = Arc::default();
    let kept = Arc::clone(&backend);
    let setup: Setup = Arc::new(move |b| {
        ferris_idea_session::room::bind(b, ferris_idea_session::room::RoomConfig::default());
        fake_runs(b);
        *kept.lock().unwrap() = Some(b.clone());
    });
    let project = InProcessProject::open_with(
        "room-run-host",
        &dir.join("project"),
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(project), Timing::default());
    live.call("room.create", json!({"name": "demo"})).unwrap();
    let b = backend
        .lock()
        .unwrap()
        .clone()
        .expect("the backend is bound");
    let (side, server) = in_process();
    let served = b.clone();
    std::thread::spawn(move || served.serve(server));
    let folder = dir.join("project").display().to_string();
    let bob = ClientSession::open(side, &folder, "t", "h", None).unwrap();
    bob.call("room.join", json!({"agent": "Bob Stone", "role": "runner"}))
        .unwrap();
    let bob_client = bob.info.client.clone();

    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window: WindowHandle<WorkbenchView> = handle.downcast().unwrap();
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    wait_for(cx, "Bob is in the window's room", |cx| {
        bench.read_with(cx, |b, _| {
            b.room_view()
                .is_some_and(|v| v.avatars().shown.iter().any(|a| a.client == bob_client))
        })
    });

    // Not followed: only the status line tells of Bob's run.
    bob.call("run.start", json!({"id": "r1"})).unwrap();
    wait_for(cx, "the window tells of Bob's run", |cx| {
        bench.read_with(cx, |b, _| {
            b.status_note().is_some_and(|s| s.contains("started app"))
        })
    });
    assert_eq!(run_output(&bench, cx), "");

    // Followed: Bob's next run opens in the Run tool window with its output.
    bench.update_in(cx, |b, window, cx| {
        b.room_avatar_clicked(&bob_client, window, cx)
    });
    bob.call("run.start", json!({"id": "r2"})).unwrap();
    wait_for(cx, "Bob's run shows in the window", |cx| {
        let out = run_output(&bench, cx);
        out.contains("first-line") && out.contains("second-line")
    });
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    let _ = std::fs::remove_dir_all(&dir);
}
