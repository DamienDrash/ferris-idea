//! `SPEC-0317` v16 AK-27: a `local://` window's files are this machine's, so the project tree's
//! file operations work in it as in a local window: Rename with the tab following the file, Cut,
//! Copy and Paste, Delete, and Undo and Redo of each of them from the tree. The same script runs on
//! a local window and on the window `open_project` opens through the in-process path, and both
//! end the same.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_core::file_ops::Transfer;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;

/// A project with two files and a folder, and the settings that choose the path.
fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-local-file-ops-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/dir")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), "alpha\n").unwrap();
    std::fs::write(dir.join("project/b.txt"), "beta\n").unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
        // The Delete and Undo questions are drawn in the window, as in the window self-test.
        cx.set_global(ferris_idea_workbench::dialogs::DrawnConfirmations);
    });
    dir
}

fn wait(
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

fn key(cx: &mut VisualTestContext, keystroke: &str) {
    cx.simulate_keystrokes(keystroke);
    cx.run_until_parked();
}

fn tabs(bench: &Bench, cx: &mut VisualTestContext) -> Vec<String> {
    bench.read_with(cx, |b, _| b.main_tab_titles())
}

fn status(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| format!("({e})"))
}

/// ⌘Z (or ⇧⌘Z) with the focus in the tree, answered with the first button.
fn tree_undo(bench: &Bench, cx: &mut VisualTestContext, redo: bool) {
    bench.update_in(cx, |b, window, cx| b.focus_tree(window, cx));
    cx.run_until_parked();
    let key_name = if redo { "cmd-shift-z" } else { "cmd-z" };
    let action = if redo { "$Redo" } else { "$Undo" };
    let taken = cx.update(|window, cx| {
        window.dispatch_keystroke(gpui::Keystroke::parse(key_name).unwrap(), cx)
    });
    cx.run_until_parked();
    if !taken {
        bench.update_in(cx, |b, window, cx| b.menu_action(action, window, cx));
        cx.run_until_parked();
    }
    if bench.read_with(cx, |b, _| b.drawn_question().is_some()) {
        key(cx, "enter");
    }
}

/// The script: what each operation leaves behind, one line per step.
fn script(bench: &Bench, root: &Path, cx: &mut VisualTestContext) -> Vec<String> {
    let mut seen = Vec::new();
    let a = root.join("a.txt");
    bench.update_in(cx, |b, window, cx| {
        b.open(&a, window, cx);
        b.focus_editor(window, cx);
    });
    wait(cx, "a.txt is open", |cx| tabs(bench, cx) == ["a.txt"]);

    // Rename: the file and its tab follow.
    bench.update_in(cx, |b, window, cx| b.start_rename(a.clone(), window, cx));
    cx.run_until_parked();
    bench.update_in(cx, |b, _, cx| b.set_name_field("z.txt", cx));
    cx.run_until_parked();
    key(cx, "enter");
    wait(cx, "the tab follows the rename", |cx| {
        tabs(bench, cx) == ["z.txt"]
    });
    seen.push(format!(
        "renamed: {} {:?} {:?}",
        read(root, "z.txt"),
        root.join("a.txt").exists(),
        tabs(bench, cx)
    ));

    // Undo and Redo of the rename from the tree.
    tree_undo(bench, cx, false);
    wait(cx, "the tab follows the undo", |cx| {
        tabs(bench, cx) == ["a.txt"]
    });
    seen.push(format!(
        "undone: {} | {} {:?}",
        status(bench, cx),
        read(root, "a.txt"),
        root.join("z.txt").exists()
    ));
    tree_undo(bench, cx, true);
    wait(cx, "the tab follows the redo", |cx| {
        tabs(bench, cx) == ["z.txt"]
    });
    seen.push(format!("redone: {}", status(bench, cx)));

    // Cut and Paste into a folder; the open file's tab follows.
    let z = root.join("z.txt");
    bench.update(cx, |b, cx| {
        b.cut_or_copy_files(std::slice::from_ref(&z), Transfer::Move, cx)
    });
    bench.update_in(cx, |b, window, cx| {
        b.start_paste(root.join("dir"), window, cx)
    });
    cx.run_until_parked();
    key(cx, "enter");
    wait(cx, "the tab follows the move", |cx| {
        bench.read_with(cx, |b, _| b.active_path()) == Some(root.join("dir/z.txt"))
    });
    seen.push(format!(
        "moved: {} {:?} {}",
        read(root, "dir/z.txt"),
        z.exists(),
        status(bench, cx)
    ));

    // Copy and Paste of a closed file.
    let b_txt = root.join("b.txt");
    bench.update(cx, |b, cx| {
        b.cut_or_copy_files(std::slice::from_ref(&b_txt), Transfer::Copy, cx)
    });
    bench.update_in(cx, |b, window, cx| {
        b.start_paste(root.join("dir"), window, cx)
    });
    cx.run_until_parked();
    key(cx, "enter");
    seen.push(format!(
        "copied: {} {}",
        read(root, "dir/b.txt"),
        read(root, "b.txt")
    ));

    // Delete, taken back from the tree.
    bench.update_in(cx, |b, window, cx| {
        b.ask_delete(std::slice::from_ref(&b_txt), window, cx)
    });
    cx.run_until_parked();
    key(cx, "enter");
    seen.push(format!(
        "deleted: {} {:?}",
        status(bench, cx),
        b_txt.exists()
    ));
    tree_undo(bench, cx, false);
    seen.push(format!(
        "delete undone: {} {}",
        status(bench, cx),
        read(root, "b.txt")
    ));

    // The tree shows the folder's new files (a remote tree lists the folder first).
    let dir = root.join("dir");
    wait(cx, "the tree lists the folder", |cx| {
        let expanded = bench.update(cx, |b, cx| {
            b.project_tree_call(&serde_json::json!({"action": "expand", "path": dir}), cx)
                .is_ok()
        });
        let rows = bench.read_with(cx, |b, _| b.tree_row_names());
        expanded
            && rows.iter().filter(|r| *r == "b.txt").count() == 2
            && rows.iter().filter(|r| *r == "z.txt").count() == 1
    });
    seen.push("tree lists dir/z.txt".into());
    seen
}

/// The project window of `dir/project`: a local window, or the one `open_project` opens through
/// the in-process path when the settings of `dir` say so.
fn open_window(
    dir: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    let root = dir.join("project");
    let (handle, bench) = if in_process {
        // The host functions the application gives every `local://` backend (SPEC-0318).
        ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
            ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
        }));
        assert!(
            cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&root, cx))
                .unwrap()
        );
        let shown = root.display().to_string();
        let bench = cx
            .update(|cx| {
                ferris_idea_workbench::project_windows::workbenches(cx)
                    .into_iter()
                    .find(|b| b.read(cx).remote_project().is_some_and(|(_, f)| f == shown))
            })
            .expect("the in-process window");
        assert!(!bench.read_with(cx, |b, _| b.files_elsewhere()));
        let handle = cx.update(|cx| {
            cx.windows()
                .into_iter()
                .find(|h| {
                    h.downcast::<WorkbenchView>()
                        .and_then(|w| w.root(cx).ok())
                        .is_some_and(|r| r == bench)
                })
                .expect("its window")
        });
        (handle, bench)
    } else {
        let at = root.clone();
        let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
        let bench = window.root(cx).unwrap();
        (window.into(), bench)
    };
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    (bench, vcx)
}

/// SPEC-0317 v16 AK-27.
#[gpui::test]
fn file_operations_and_their_undo_work_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("local", cx);
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = script(&bench, &local.join("project"), vcx);
    let store = scratch("store", cx);
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = script(&bench, &store.join("project"), vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "renamed: alpha\n false [\"z.txt\"]".to_owned(),
            "undone: Undone: Rename a.txt to z.txt | alpha\n false".to_owned(),
            "redone: Redone: Rename a.txt to z.txt".to_owned(),
            "moved: alpha\n false Moved z.txt to dir/z.txt".to_owned(),
            "copied: beta\n beta\n".to_owned(),
            "deleted: Deleted b.txt (kept in Local History) false".to_owned(),
            "delete undone: Undone: Delete b.txt beta\n".to_owned(),
            "tree lists dir/z.txt".to_owned(),
        ]
    );
    let shown = store.join("project").display().to_string();
    if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(&local);
    let _ = std::fs::remove_dir_all(&store);
}
