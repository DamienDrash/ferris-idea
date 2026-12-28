//! `SPEC-0317` v14 AK-17 and AK-18, v17 AK-30, in real project windows of the test harness: the
//! script of AK-15 runs through a window's own entry points on a window without a backend and on
//! the window `open_project` opens, and both end every step the same; with the default settings
//! `open_project` opens a local folder through the in-process path.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_editor::documents::{DocumentEdit, DocumentRegistry};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

const A: &str = "hello world\nsecond line\n";

pub(crate) fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-local-in-process-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), A).unwrap();
    dir
}

/// The default settings: nothing chooses the path (`SPEC-0317` v17 detail 16).
pub(crate) fn settings(dir: &Path, cx: &mut TestAppContext) {
    let s = ferris_idea_core::IdeSettings::default();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(s));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
}

/// Lets the window's frame loop and the backend's threads run until `done` holds.
pub(crate) fn wait_for(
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

/// What one step leaves behind, compared across the two paths.
#[derive(Debug, PartialEq)]
struct Seen {
    step: &'static str,
    /// The step's answer: `None` when it was taken, else a word of its refusal.
    refused: Option<bool>,
    editor: String,
    registry: Option<(String, bool)>,
    disk: String,
}

/// The project window `open_project` opened for `root`.
pub(crate) fn window_of(root: &Path, cx: &mut TestAppContext) -> Entity<WorkbenchView> {
    let root = root.to_path_buf();
    cx.update(|cx| {
        ferris_idea_workbench::project_windows::workbenches(cx)
            .into_iter()
            .find(|b| {
                let b = b.read(cx);
                b.project_root() == root.as_path()
                    || b.remote_project()
                        .is_some_and(|(_, f)| Path::new(&f) == root)
            })
            .expect("a window of the project")
    })
}

/// The window whose root view is `bench`.
pub(crate) fn handle_of(
    bench: &Entity<WorkbenchView>,
    cx: &mut TestAppContext,
) -> gpui::AnyWindowHandle {
    cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|h| {
                h.downcast::<WorkbenchView>()
                    .and_then(|w| w.root(cx).ok())
                    .is_some_and(|root| &root == bench)
            })
            .expect("the window of the project")
    })
}

/// Runs the script of AK-15 on the open project window `bench` of `root` (AK-17).
fn script(bench: &Entity<WorkbenchView>, root: &Path, cx: &mut VisualTestContext) -> Vec<Seen> {
    let key = root.join("a.txt");
    let shown = bench.read_with(cx, |b, _| {
        b.remote_local_path("a.txt").unwrap_or_else(|| key.clone())
    });
    bench.update_in(cx, |b, window, cx| {
        b.open(&shown, window, cx);
    });
    let text = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .map(|e| e.read(cx).state.buffer.text())
                .unwrap_or_default()
        })
    };
    wait_for(cx, "a.txt opens", |cx| text(cx) == A);
    let registry = DocumentRegistry::global();
    let entry = || registry.get(&key).map(|d| (d.text.to_string(), d.modified));
    // The registry holds what the editor shows: at once on the local path, after the store
    // took the window's edit on the other.
    let settled = |cx: &mut VisualTestContext, what: &str| {
        wait_for(cx, what, |cx| {
            let t = text(cx);
            entry().is_some_and(|(r, _)| r == t)
        });
    };
    let mut seen = Vec::new();
    let mut look = |cx: &mut VisualTestContext, step, refused: Option<bool>| {
        seen.push(Seen {
            step,
            refused,
            editor: text(cx),
            registry: entry(),
            disk: std::fs::read_to_string(&key).unwrap(),
        });
    };
    let agent = |cx: &mut VisualTestContext, revision: Option<u64>, from: &str, to: &str| {
        let doc = registry.get(&key).expect("open");
        let edit = DocumentEdit {
            path: doc.path.clone(),
            revision: revision.unwrap_or(doc.revision),
            text: doc.text.to_string().replace(from, to),
            save: !doc.modified,
        };
        let answer = cx.update(|_, cx| WorkbenchView::edit_document_in(&edit, cx));
        cx.run_until_parked();
        (answer, doc.revision)
    };

    // Typing.
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_input("typed ");
    settled(cx, "the typing is in the registry");
    look(cx, "typing", None);

    // An agent's edit of the unsaved file: kept unsaved, the disk untouched.
    let (answer, read) = agent(cx, None, "hello", "HELLO");
    assert!(answer.is_ok(), "{answer:?}");
    settled(cx, "the agent's edit is in the registry");
    look(cx, "agent edit of the unsaved file", Some(answer.is_err()));

    // One ⌘Z takes back exactly the agent's edit.
    cx.simulate_keystrokes("cmd-z");
    settled(cx, "the undo is in the registry");
    look(cx, "undo of the agent's edit", None);

    // A stale edit, read before the undo, is refused and changes nothing.
    let (answer, _) = agent(cx, Some(read), "second", "SECOND");
    let why = answer.clone().unwrap_err();
    assert!(why.contains("meanwhile"), "{why}");
    look(cx, "stale agent edit", Some(answer.is_err()));

    // Save.
    cx.simulate_keystrokes("cmd-s");
    wait_for(cx, "the save reaches the registry", |_| {
        entry().is_some_and(|(_, m)| !m)
    });
    look(cx, "save", None);

    // An agent's edit of the saved file is saved.
    let (answer, _) = agent(cx, None, "second", "SECOND");
    assert!(answer.as_ref().is_ok_and(|e| !e.modified), "{answer:?}");
    settled(cx, "the agent's saved edit is in the registry");
    wait_for(cx, "the agent's edit is on disk", |cx| {
        std::fs::read_to_string(&key).unwrap() == text(cx)
    });
    look(cx, "agent edit of the saved file", Some(answer.is_err()));

    // ⌘Z after it: modified again.
    cx.simulate_keystrokes("cmd-z");
    settled(cx, "the second undo is in the registry");
    wait_for(cx, "the undone file is modified", |_| {
        entry().is_some_and(|(_, m)| m)
    });
    look(cx, "undo of the saved edit", None);
    cx.simulate_keystrokes("cmd-s");
    wait_for(cx, "the second save reaches the registry", |_| {
        entry().is_some_and(|(_, m)| !m)
    });

    // An external change of the unmodified file is followed.
    std::fs::write(&key, "external\n").unwrap();
    wait_for(cx, "the editor follows the disk", |cx| {
        text(cx) == "external\n" && entry().is_some_and(|(t, m)| t == "external\n" && !m)
    });
    look(cx, "external change", None);

    // Closing the editor lets the entry go.
    cx.simulate_keystrokes("cmd-w");
    wait_for(cx, "the entry goes", |_| entry().is_none());
    seen.push(Seen {
        step: "close",
        refused: None,
        editor: String::new(),
        registry: entry(),
        disk: std::fs::read_to_string(&key).unwrap(),
    });
    seen
}

/// AK-17: the same script ends every step the same on a window without a backend and on the
/// window of the in-process path; v17 AK-30: that window is what `open_project` opens with the
/// default settings.
#[gpui::test]
fn the_agent_script_matches_on_a_local_and_an_in_process_window(cx: &mut TestAppContext) {
    let local = scratch("local");
    settings(&local, cx);
    let root = local.join("project");
    assert!(
        cx.update(|cx| ferris_idea_workbench::project_windows::open_local_window(&root, None, cx))
            .unwrap()
    );
    let bench = window_of(&root, cx);
    assert!(
        bench.read_with(cx, |b, _| b.remote_project().is_none()),
        "the window without a backend"
    );
    let handle = handle_of(&bench, cx);
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    let on_local = script(&bench, &root, vcx);

    let store = scratch("store");
    settings(&store, cx);
    let root = store.join("project");
    assert!(
        cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&root, cx))
            .unwrap()
    );
    let bench = window_of(&root, cx);
    let shown = root.display().to_string();
    assert_eq!(
        bench.read_with(cx, |b, _| b.remote_project()),
        Some(("local://".to_owned(), shown.clone())),
    );
    assert_eq!(
        bench.read_with(cx, |b, _| b.remote_title()),
        Some("project — This Computer".to_owned())
    );
    let live = ferris_idea_remote::live::find("local://", &shown).expect("the live project");
    let handle = handle_of(&bench, cx);
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    let on_store = script(&bench, &root, vcx);

    // AK-18: the folder again brings its window to the front, no second window or backend.
    assert!(
        !cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&root, cx))
            .unwrap()
    );
    // A change of a file of the store and a file of the local window is refused as a whole.
    let (in_store, in_local) = (root.join("a.txt"), local.join("project/a.txt"));
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    bench.update_in(vcx, |b, window, cx| {
        let p = b.remote_local_path("a.txt").unwrap();
        b.open(&p, window, cx);
    });
    let local_bench = window_of(&local.join("project"), cx);
    let lcx = VisualTestContext::from_window(handle_of(&local_bench, cx), cx).into_mut();
    local_bench.update_in(lcx, |b, window, cx| b.open(&in_local, window, cx));
    let registry = DocumentRegistry::global();
    wait_for(vcx, "both files are open", |_| {
        registry.held_by_store(&in_store) && registry.get(&in_local).is_some()
    });
    let edit = |path: &Path| {
        let doc = registry.get(path).unwrap();
        DocumentEdit {
            path: doc.path.clone(),
            revision: doc.revision,
            text: format!("{}!", doc.text),
            save: false,
        }
    };
    let change = ferris_idea_editor::documents::DocumentChange {
        edits: vec![edit(&in_store), edit(&in_local)],
        name: None,
        on_disk: Vec::new(),
    };
    let before = (
        registry.get(&in_store).unwrap().text.to_string(),
        registry.get(&in_local).unwrap().text.to_string(),
    );
    let refused = vcx.update(|_, cx| WorkbenchView::edit_documents_in(&change, cx));
    let (_, why) = refused.unwrap_err();
    assert!(why.contains("spans project windows"), "{why}");
    vcx.run_until_parked();
    assert_eq!(
        (
            registry.get(&in_store).unwrap().text.to_string(),
            registry.get(&in_local).unwrap().text.to_string()
        ),
        before,
        "nothing changed"
    );

    assert_eq!(on_local, on_store);
    assert_eq!(on_local.len(), 9);
    assert_eq!(
        on_local[1].registry,
        Some(("typed HELLO world\nsecond line\n".into(), true))
    );
    assert_eq!(on_local[1].disk, A, "kept unsaved");
    assert_eq!(on_local[2].editor, format!("typed {A}"));
    assert_eq!(on_local[5].disk, "typed hello world\nSECOND line\n");
    assert_eq!(on_local[6].registry, Some((format!("typed {A}"), true)));
    assert_eq!(on_local[8].registry, None);
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    let _ = std::fs::remove_dir_all(&local);
    let _ = std::fs::remove_dir_all(&store);
}
