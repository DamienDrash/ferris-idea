//! `SPEC-0323` v10 AK-41 in a real remote project window of the test harness: two people type in
//! one file at the same time. The backend runs in this process with the room bound, the window is
//! one participant and a second session on the same backend is another person (Bob). Bob's change
//! sets appear in the open editor without a question, the window's typing reaches the room, typing
//! on both sides at once ends in the same text everywhere, and the window's undo takes back only
//! its own typing.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing};
use ferris_idea_session::{Backend, ClientSession, in_process};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, WindowHandle, px};
use serde_json::json;

const A: &str = "hello world\nsecond line\n";

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-room-coedit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), A).unwrap();
    dir
}

/// Lets the window's frame loop and the backend's threads run until `done` holds.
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

/// The text of the window's editor in front.
fn shown(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.active_editor_entity()
            .map(|e| e.read(cx).state.buffer.text())
            .unwrap_or_default()
    })
}

#[gpui::test]
fn two_people_type_in_one_file_and_each_undoes_only_their_own(cx: &mut TestAppContext) {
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
        *kept.lock().unwrap() = Some(b.clone());
    });
    let project = InProcessProject::open_with(
        "room-coedit-host",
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

    // Bob: a participant of his own on a session of his own.
    let b = backend
        .lock()
        .unwrap()
        .clone()
        .expect("the backend is bound");
    let (side, server) = in_process();
    let served = b.clone();
    std::thread::spawn(move || served.serve(server));
    let folder = dir.join("project").display().to_string();
    let mut bob = ClientSession::open(side, &folder, "t", "h", None).unwrap();
    bob.call("room.join", json!({"agent": "Bob Stone"}))
        .unwrap();
    let room_text = |name: &str| b.document(name).unwrap().text;
    let bob_types = |bob: &mut ClientSession, at: usize, text: &str| {
        bob.call(
            "room.apply",
            json!({"changes": [{"kind": "edit", "path": "a.txt", "ops": [{"at": at, "insert": text}]}]}),
        )
        .unwrap();
    };

    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window: WindowHandle<WorkbenchView> = handle.downcast().unwrap();
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    wait_for(cx, "the window is in the room", |cx| {
        bench.read_with(cx, |b, _| b.room_view().is_some())
    });
    bench.update_in(cx, |b, window, cx| {
        let p = b.remote_local_path("a.txt").unwrap();
        b.open(&p, window, cx);
    });
    wait_for(cx, "a.txt opens", |cx| shown(&bench, cx) == A);

    // Bob's change appears in the open editor, without a question and without a save.
    bob_types(&mut bob, 0, "Bob: ");
    wait_for(cx, "Bob's typing shows in the window", |cx| {
        shown(&bench, cx) == format!("Bob: {A}")
    });

    // The window's typing at the end of the first line reaches the room.
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_keystrokes("end");
    cx.simulate_input(" (window)");
    let both = "Bob: hello world (window)\nsecond line\n";
    wait_for(cx, "the window's typing reaches the room", |_| {
        room_text("a.txt") == both
    });
    assert_eq!(shown(&bench, cx), both);

    // Both at once: Bob types on the second line against the text before the window's next key,
    // which the room already has. The room moves Bob's change past the window's; everyone ends
    // with the same text, both changes kept, no question.
    let before = b.document("a.txt").unwrap().revision;
    cx.simulate_input("!");
    wait_for(cx, "the window's key reaches the room", |_| {
        room_text("a.txt") != both
    });
    bob.call(
        "room.apply",
        json!({"changes": [{"kind": "edit", "path": "a.txt", "base": before,
            "ops": [{"at": both.find("second").unwrap(), "insert": ">> "}]}]}),
    )
    .unwrap();
    let merged = "Bob: hello world (window)!\n>> second line\n";
    wait_for(
        cx,
        "both changes meet in the room and in the window",
        |cx| room_text("a.txt") == merged && shown(&bench, cx) == merged,
    );
    let note = bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned());
    assert!(!note.to_lowercase().contains("conflict"), "{note}");

    // The window's undo takes back its own typing only; Bob's stays.
    for _ in 0..12 {
        cx.simulate_keystrokes("cmd-z");
        cx.run_until_parked();
    }
    let own_undone = format!("Bob: {}", A.replacen("second", ">> second", 1));
    wait_for(cx, "the undo reaches the room", |cx| {
        shown(&bench, cx) == own_undone && room_text("a.txt") == own_undone
    });

    // Bob's later change still arrives after the undo.
    bob_types(&mut bob, 0, "+");
    let last = format!("+{own_undone}");
    wait_for(cx, "Bob's next change shows", |cx| {
        shown(&bench, cx) == last
    });
    assert_eq!(room_text("a.txt"), last);

    let _ = bob.call("room.leave", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
}
