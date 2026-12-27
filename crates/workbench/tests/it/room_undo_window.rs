//! `SPEC-0323/AK-91` (v29 behaviour 115) in a real remote project window of the test harness: a
//! rename the host carried out over two files is taken back by Undo in either editor and brought
//! again by Redo, with the keys and from the menu, while another person's typing in both files
//! stays; what this person typed since goes first. The backend runs in this process with its room;
//! only the language server is a stand-in, which finds the word itself.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing};
use ferris_idea_session::backend::WeakBackend;
use ferris_idea_session::{Backend, Call, ClientSession, Right, RpcError, in_process};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, WindowHandle, px};
use serde_json::{Value, json};

const A: &str = "old()\nend\n";
const B: &str = "use old\n";

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-room-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), A).unwrap();
    std::fs::write(dir.join("project/b.txt"), B).unwrap();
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

/// The host's rename of the word `old` (or `new`) in both files, carried out as `lsp.rename` does.
fn rename(b: &WeakBackend, call: &Call) -> Result<Value, RpcError> {
    let new = call.params["new_name"].as_str().unwrap_or_default();
    let old = if new == "new" { "old" } else { "new" };
    let docs = ["a.txt", "b.txt"].map(String::from);
    let ops = |_: usize, text: &str| {
        let at = text.find(old).expect("the word is there");
        Ok(vec![
            serde_json::from_value(json!({"at": at, "delete": old.len(), "insert": new})).unwrap(),
        ])
    };
    let b = b.upgrade().expect("the backend lives");
    let group = b.apply_for_person(call.session.client(), &docs, ops)?;
    Ok(
        json!({"old_name": old, "new_name": new, "files": docs, "changed": docs, "applied": true,
        "group": group}),
    )
}

struct Seen<'a> {
    bench: Entity<WorkbenchView>,
    room: &'a Backend,
}

impl Seen<'_> {
    fn open(&self, cx: &mut VisualTestContext, name: &str) {
        self.bench.update_in(cx, |b, window, cx| {
            let p = b.remote_local_path(name).unwrap();
            b.open(&p, window, cx);
        });
        let text = self.room.document(name).map(|d| d.text);
        wait_for(cx, "the file opens", |cx| {
            let shown = self.shown(cx);
            text.as_ref().map_or(!shown.is_empty(), |t| *t == shown)
        });
        self.bench
            .update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    }

    fn shown(&self, cx: &mut VisualTestContext) -> String {
        self.bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .map(|e| e.read(cx).state.buffer.text())
                .unwrap_or_default()
        })
    }

    fn note(&self, cx: &mut VisualTestContext) -> String {
        self.bench
            .read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
    }

    /// Both files read `a` and `b` in the room, and the one in front in the window as well.
    fn both(&self, cx: &mut VisualTestContext, what: &str, a: &str, b: &str) {
        wait_for(cx, what, |cx| {
            let room = ["a.txt", "b.txt"].map(|d| self.room.document(d).unwrap().text);
            let shown = self.shown(cx);
            room == [a, b] && (shown == a || shown == b)
        });
    }

    /// Edit › Undo or Edit › Redo.
    fn menu(&self, cx: &mut VisualTestContext, id: &str) {
        self.bench
            .update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn undo_takes_back_a_rename_the_host_made(cx: &mut TestAppContext) {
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
        let weak = b.downgrade();
        let handler = move |call: &Call| rename(&weak, call);
        b.register("lsp", "lsp.rename", Right::Edit, Arc::new(handler));
        *kept.lock().unwrap() = Some(b.clone());
    });
    let project = InProcessProject::open_with(
        "room-undo-host",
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
    let room = backend
        .lock()
        .unwrap()
        .clone()
        .expect("the backend is bound");

    // Bob: a participant of his own on a session of his own.
    let (side, server) = in_process();
    let served = room.clone();
    std::thread::spawn(move || served.serve(server));
    let folder = dir.join("project").display().to_string();
    let bob = ClientSession::open(side, &folder, "t", "h", None).unwrap();
    bob.call("room.join", json!({"agent": "Bob Stone"}))
        .unwrap();
    let bob_types = |text: &str| {
        let at = |path| json!({"kind": "edit", "path": path, "ops": [{"at": 0, "insert": text}]});
        let changes = json!({"changes": [at("a.txt"), at("b.txt")]});
        bob.call("room.apply", changes).unwrap();
    };

    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window: WindowHandle<WorkbenchView> = handle.downcast().unwrap();
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    let w = Seen { bench, room: &room };
    wait_for(cx, "the window is in the room", |cx| {
        w.bench.read_with(cx, |b, _| b.room_view().is_some())
    });

    // The person types in a.txt, renames, and types again; b.txt is opened only then.
    w.open(cx, "a.txt");
    cx.simulate_keystrokes("end");
    cx.simulate_input("1");
    wait_for(cx, "the typing reaches the room", |_| {
        room.document("a.txt")
            .is_some_and(|d| d.text == "old()1\nend\n")
    });
    w.bench.update_in(cx, |b, window, cx| {
        b.rename_symbol_at_caret("new", window, cx)
    });
    w.both(cx, "the rename arrives", "new()1\nend\n", "use new\n");
    wait_for(cx, "the window says so", |cx| {
        w.note(cx).starts_with("Renamed old to new in 2 files")
    });
    cx.simulate_keystrokes("cmd-end");
    cx.simulate_input("2");
    bob_types("Bob: ");
    w.both(cx, "all is there", "Bob: new()1\nend\n2", "Bob: use new\n");

    // Undo with the keys: first what was typed since, then the whole rename, then what was typed
    // before it. Bob's words stay.
    cx.simulate_keystrokes("cmd-z");
    w.both(
        cx,
        "the typing since goes first",
        "Bob: new()1\nend\n",
        "Bob: use new\n",
    );
    cx.simulate_keystrokes("cmd-z");
    w.both(
        cx,
        "the rename goes",
        "Bob: old()1\nend\n",
        "Bob: use old\n",
    );
    wait_for(cx, "the window names it", |cx| {
        w.note(cx) == "Undone: Rename old to new (2 files)"
    });
    cx.simulate_keystrokes("cmd-z");
    w.both(
        cx,
        "the first typing goes",
        "Bob: old()\nend\n",
        "Bob: use old\n",
    );
    // Redo in the opposite order.
    cx.simulate_keystrokes("cmd-shift-z");
    w.both(
        cx,
        "the first typing is back",
        "Bob: old()1\nend\n",
        "Bob: use old\n",
    );
    cx.simulate_keystrokes("cmd-shift-z");
    w.both(
        cx,
        "the rename is back",
        "Bob: new()1\nend\n",
        "Bob: use new\n",
    );
    wait_for(cx, "the window names it again", |cx| {
        w.note(cx) == "Redone: Rename old to new (2 files)"
    });

    // The same from the menu, in the other file, which was not open when the rename was made.
    w.open(cx, "b.txt");
    w.menu(cx, "$Undo");
    w.both(
        cx,
        "Undo in the menu takes it back",
        "Bob: old()1\nend\n",
        "Bob: use old\n",
    );
    w.menu(cx, "$Redo");
    w.both(
        cx,
        "Redo in the menu brings it again",
        "Bob: new()1\nend\n",
        "Bob: use new\n",
    );
    wait_for(cx, "the window is told", |cx| {
        w.note(cx) == "Redone: Rename old to new (2 files)"
    });

    // Somebody of the person's own took it back elsewhere: the window says why it does nothing.
    let group = room_group(&live);
    live.call("room.undo", json!({ "group": group })).unwrap();
    w.both(
        cx,
        "it is taken back",
        "Bob: old()1\nend\n",
        "Bob: use old\n",
    );
    cx.simulate_keystrokes("cmd-z");
    wait_for(cx, "the window says why", |cx| {
        w.note(cx) == "Cannot undo Rename old to new: that change was taken back already"
    });
    w.both(
        cx,
        "nothing changed",
        "Bob: old()1\nend\n",
        "Bob: use old\n",
    );

    let _ = bob.call("room.leave", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The number the rename has in the room: its entry in b.txt, where the window typed nothing.
fn room_group(live: &LiveProject) -> u64 {
    let all = live.call("room.since", json!({"seq": 0})).unwrap();
    all["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["doc"] == "b.txt" && e["author"] != "Bob Stone")
        .and_then(|e| e["group"].as_u64())
        .unwrap_or_else(|| panic!("no rename in {all}"))
}
