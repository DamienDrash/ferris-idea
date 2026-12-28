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

/// Types into the active file and saves it with ⌘S. `Ok` when the bytes on disk at `rel` are the
/// editor's within a few seconds; else what the window showed instead.
fn edit_and_save(
    bench: &Bench,
    root: &Path,
    rel: &str,
    cx: &mut VisualTestContext,
) -> Result<(), String> {
    let active = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .map(|e| (b.active_path(), e.read(cx).state.buffer.text()))
        })
    };
    wait(cx, "the file is the active one", |cx| {
        active(cx).is_some_and(|(p, _)| p == Some(root.join(rel)))
    });
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.run_until_parked();
    let before = active(cx).map(|(_, t)| t).unwrap_or_default();
    cx.simulate_input("typed ");
    cx.run_until_parked();
    let shown = active(cx).map(|(_, t)| t).unwrap_or_default();
    assert_ne!(before, shown, "the editor takes the typing");
    key(cx, "cmd-s");
    let modified = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).is_modified())
        })
    };
    for _ in 0..300 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if read(root, rel) == shown && !modified(cx) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!(
        "editor {shown:?}, disk {:?}, tab modified {}, status {:?}",
        read(root, rel),
        modified(cx),
        status(bench, cx)
    ))
}

/// F6 with the folder `to`, waiting until the file is there.
fn move_with_f6(bench: &Bench, to: &str, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| b.menu_action("Move", window, cx));
    cx.run_until_parked();
    let popup = bench
        .read_with(cx, |b, _| b.goto_popup())
        .expect("the Move popup is open");
    popup.update(cx, |g, cx| g.set_field_text(to, cx));
    cx.run_until_parked();
    key(cx, "enter");
    wait(cx, "the file is moved", |cx| {
        status(bench, cx).starts_with("Moved to")
    });
}

fn open_file(bench: &Bench, path: &Path, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.open(path, window, cx);
        b.focus_editor(window, cx);
    });
    wait(cx, "the file is open", |cx| {
        bench.read_with(cx, |b, cx| b.editor_for(path, cx).is_some())
    });
}

/// The store window's project and backend are let go.
fn done(dir: &Path) {
    let shown = dir.join("project").display().to_string();
    if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A file moved with F6 while it is open is edited and saved at its new place, and after the move
/// was undone in the tree at its old place again, on both kinds of windows.
#[gpui::test]
fn a_file_moved_while_open_is_saved_at_its_new_place(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut seen = Vec::new();
    for (tag, in_process) in [("move-save-local", false), ("move-save-store", true)] {
        let dir = scratch(tag, cx);
        let root = dir.join("project");
        let (bench, vcx) = open_window(&dir, in_process, cx);
        open_file(&bench, &root.join("a.txt"), vcx);
        move_with_f6(&bench, "dir", vcx);
        seen.push((
            tag,
            "after F6",
            edit_and_save(&bench, &root, "dir/a.txt", vcx),
        ));

        open_file(&bench, &root.join("b.txt"), vcx);
        move_with_f6(&bench, "dir", vcx);
        tree_undo(&bench, vcx, false);
        wait(vcx, "the move is undone", |_| {
            root.join("b.txt").is_file() && !root.join("dir/b.txt").exists()
        });
        seen.push((
            tag,
            "after the undo",
            edit_and_save(&bench, &root, "b.txt", vcx),
        ));
        assert!(!root.join("a.txt").exists());
        done(&dir);
    }
    let lost: Vec<_> = seen.iter().filter(|s| s.2.is_err()).collect();
    assert!(lost.is_empty(), "{lost:#?}");
}

/// Every other way the window moves or renames an open file: Rename in the tree and its undo, Cut
/// and Paste of the file and of its folder, and F6 of a Java file, whose package line changes
/// with the move. After each the file is edited and saved where it is now.
#[gpui::test]
fn a_file_renamed_or_moved_any_other_way_is_saved_where_it_is(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut seen = Vec::new();
    for (tag, in_process) in [("other-save-local", false), ("other-save-store", true)] {
        let dir = scratch(tag, cx);
        let root = dir.join("project");
        std::fs::create_dir_all(root.join("src/one")).unwrap();
        std::fs::write(
            root.join("src/one/Shop.java"),
            "package one;\n\npublic class Shop {}\n",
        )
        .unwrap();
        let (bench, vcx) = open_window(&dir, in_process, cx);
        let a = root.join("a.txt");
        open_file(&bench, &a, vcx);
        bench.update_in(vcx, |b, window, cx| b.start_rename(a.clone(), window, cx));
        vcx.run_until_parked();
        bench.update_in(vcx, |b, _, cx| b.set_name_field("z.txt", cx));
        vcx.run_until_parked();
        key(vcx, "enter");
        seen.push((tag, "Rename", edit_and_save(&bench, &root, "z.txt", vcx)));

        let b_txt = root.join("b.txt");
        open_file(&bench, &b_txt, vcx);
        bench.update_in(vcx, |b, window, cx| {
            b.start_rename(b_txt.clone(), window, cx)
        });
        vcx.run_until_parked();
        bench.update_in(vcx, |b, _, cx| b.set_name_field("y.txt", cx));
        vcx.run_until_parked();
        key(vcx, "enter");
        wait(vcx, "the tab follows", |cx| {
            bench.read_with(cx, |b, _| b.active_path()) == Some(root.join("y.txt"))
        });
        tree_undo(&bench, vcx, false);
        seen.push((
            tag,
            "undo of Rename",
            edit_and_save(&bench, &root, "b.txt", vcx),
        ));

        let paste = |from: PathBuf, to: PathBuf, cx: &mut VisualTestContext| {
            bench.update(cx, |b, cx| {
                b.cut_or_copy_files(std::slice::from_ref(&from), Transfer::Move, cx)
            });
            bench.update_in(cx, |b, window, cx| b.start_paste(to, window, cx));
            cx.run_until_parked();
            key(cx, "enter");
        };
        paste(b_txt.clone(), root.join("dir"), vcx);
        seen.push((
            tag,
            "Paste of the file",
            edit_and_save(&bench, &root, "dir/b.txt", vcx),
        ));
        paste(root.join("dir"), root.join("src"), vcx);
        seen.push((
            tag,
            "Paste of its folder",
            edit_and_save(&bench, &root, "src/dir/b.txt", vcx),
        ));

        open_file(&bench, &root.join("src/one/Shop.java"), vcx);
        move_with_f6(&bench, "src/two", vcx);
        seen.push((
            tag,
            "F6 with a package line",
            edit_and_save(&bench, &root, "src/two/Shop.java", vcx),
        ));
        let java = read(&root, "src/two/Shop.java");
        assert!(java.contains("package two;"), "{java}");
        done(&dir);
    }
    let lost: Vec<_> = seen.iter().filter(|s| s.2.is_err()).collect();
    assert!(lost.is_empty(), "{lost:#?}");
}

/// The same with the file shown in a second editor group: typed and saved there.
#[gpui::test]
fn a_file_moved_while_open_in_a_split_is_saved_from_the_split(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut seen = Vec::new();
    for (tag, in_process) in [("split-save-local", false), ("split-save-store", true)] {
        let dir = scratch(tag, cx);
        let root = dir.join("project");
        let (bench, vcx) = open_window(&dir, in_process, cx);
        open_file(&bench, &root.join("a.txt"), vcx);
        bench.update_in(vcx, |b, window, cx| {
            b.menu_action("SplitVertically", window, cx)
        });
        vcx.run_until_parked();
        seen.push((
            tag,
            "before the move",
            edit_and_save(&bench, &root, "a.txt", vcx),
        ));
        move_with_f6(&bench, "dir", vcx);
        seen.push((
            tag,
            "after F6",
            edit_and_save(&bench, &root, "dir/a.txt", vcx),
        ));
        assert!(!root.join("a.txt").exists(), "nothing is written there");
        done(&dir);
    }
    let lost: Vec<_> = seen.iter().filter(|s| s.2.is_err()).collect();
    assert!(lost.is_empty(), "{lost:#?}");
}

/// SPEC-0317 v21 AK-37: a file shown in two editor groups is renamed in the tree, the rename is
/// undone and made again: both groups keep their tabs and their active tab, typing in one view
/// shows in the other and is saved, and Undo in a `local://` window still reaches the text typed
/// before.
#[gpui::test]
fn a_renamed_files_tabs_stay_in_their_editor_groups(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut ends = Vec::new();
    for (tag, in_process) in [("groups-local", false), ("groups-store", true)] {
        let dir = scratch(tag, cx);
        let root = dir.join("project");
        let (bench, vcx) = open_window(&dir, in_process, cx);
        open_file(&bench, &root.join("b.txt"), vcx);
        open_file(&bench, &root.join("a.txt"), vcx);
        bench.update_in(vcx, |b, window, cx| {
            b.menu_action("SplitVertically", window, cx)
        });
        vcx.run_until_parked();
        // The main group shows b.txt in front, the split a.txt.
        open_file(&bench, &root.join("b.txt"), vcx);
        let (main, split) = bench.read_with(vcx, |b, _| {
            let ids = b.group_ids();
            (ids[0], ids[1])
        });
        let focus = |id, cx: &mut VisualTestContext| {
            bench.update_in(cx, |b, window, cx| b.focus_group(id, window, cx));
            cx.run_until_parked();
        };
        let shown = |cx: &mut VisualTestContext| {
            let mut out = Vec::new();
            for id in [main, split] {
                focus(id, cx);
                out.push(bench.read_with(cx, |b, _| {
                    let front = b.active_path().unwrap_or_default();
                    let front = front.strip_prefix(&root).unwrap().to_path_buf();
                    format!("{:?} {}", b.group_titles(id), front.display())
                }));
            }
            out
        };
        let mut seen = vec![shown(vcx)];
        edit_and_save(&bench, &root, "a.txt", vcx).unwrap();
        let typed = read(&root, "a.txt");

        let a = root.join("a.txt");
        bench.update_in(vcx, |b, window, cx| b.start_rename(a.clone(), window, cx));
        vcx.run_until_parked();
        bench.update_in(vcx, |b, _, cx| b.set_name_field("z.txt", cx));
        vcx.run_until_parked();
        key(vcx, "enter");
        for (redo, now) in [
            (None, "z.txt"),
            (Some(false), "a.txt"),
            (Some(true), "z.txt"),
        ] {
            if let Some(redo) = redo {
                tree_undo(&bench, vcx, redo);
            }
            wait(vcx, "the file is there", |cx| {
                root.join(now).is_file()
                    && bench.read_with(cx, |b, cx| b.editor_for(&root.join(now), cx).is_some())
            });
            seen.push(shown(vcx));
            assert_eq!(read(&root, now), typed);
        }
        // Typed in the split: the main group's view shows it too, and it is saved at the new
        // place, nothing at the old one.
        focus(split, vcx);
        edit_and_save(&bench, &root, "z.txt", vcx).unwrap();
        let text = |cx: &mut VisualTestContext| {
            bench.read_with(cx, |b, cx| {
                let editor = b.editor_for(&root.join("z.txt"), cx).unwrap();
                editor.read(cx).state.buffer.text()
            })
        };
        let twice = read(&root, "z.txt");
        assert_eq!(text(vcx), twice);
        assert!(!a.exists());
        if in_process {
            // The view stayed: its undo goes back over the rename, and forward again.
            key(vcx, "cmd-z");
            assert_eq!(text(vcx), typed);
            key(vcx, "cmd-z");
            assert_eq!(text(vcx), "alpha\n");
            key(vcx, "cmd-shift-z");
            key(vcx, "cmd-shift-z");
            assert_eq!(text(vcx), twice);
        }
        ends.push(seen);
        done(&dir);
    }
    assert_eq!(ends[0], ends[1]);
    for (state, n) in ends[1].iter().zip(["a.txt", "z.txt", "a.txt", "z.txt"]) {
        assert_eq!(state[1], format!("[{n:?}] {n}"));
        assert!(
            state[0].contains(n) && state[0].ends_with(" b.txt"),
            "{state:?}"
        );
    }
}

const GONE: &str = "Not saved: a.txt is no longer in its folder. Your text is still here";

/// A file moved behind the window's back (an agent's `move_file` or `rename_file`, a terminal): the
/// tab keeps the old name, and a save writes the file its tab names; the moved one stays as it is.
#[gpui::test]
fn a_file_moved_by_someone_else_is_saved_where_its_tab_says(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = scratch("moved-outside", cx);
    let root = dir.join("project");
    let (bench, vcx) = open_window(&dir, true, cx);
    open_file(&bench, &root.join("a.txt"), vcx);
    std::fs::rename(root.join("a.txt"), root.join("dir/a.txt")).unwrap();
    let mut saved = edit_and_save(&bench, &root, "a.txt", vcx);
    if let Err(why) = &saved {
        // Saved before the backend saw the file go: it asks first, and the tab stays modified.
        assert!(why.contains("tab modified true"), "{why}");
        assert!(why.contains(GONE), "{why}");
        assert!(!root.join("a.txt").exists(), "nothing is written");
        key(vcx, "up");
        key(vcx, "enter");
        wait(vcx, "the answer writes", |_| root.join("a.txt").is_file());
        saved = Ok(());
    }
    saved.unwrap();
    assert_eq!(read(&root, "dir/a.txt"), "alpha\n");
    done(&dir);
}

/// SPEC-0317 v26 AK-49: the file moved behind the window's back is saved before the backend heard
/// of it, and after. Both ask in the same words and write nothing, also when saved again (v32); the
/// answer writes the file where the tab says.
#[gpui::test]
fn a_file_moved_by_someone_else_is_asked_about_in_both_orders(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    for noticed in [false, true] {
        let dir = scratch(&format!("moved-order-{noticed}"), cx);
        let root = dir.join("project");
        let (bench, vcx) = open_window(&dir, true, cx);
        open_file(&bench, &root.join("a.txt"), vcx);
        vcx.simulate_input("typed ");
        vcx.run_until_parked();
        let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
        assert!(live.with(|l| l.session().settle(Duration::from_secs(5))));
        std::fs::rename(root.join("a.txt"), root.join("dir/a.txt")).unwrap();
        if noticed {
            wait(vcx, "the backend saw the file go", |_| {
                live.with(|l| l.session().doc("a.txt").unwrap().disk_changed)
            });
        }
        key(vcx, "cmd-s");
        wait(vcx, "the save asks", |cx| {
            status(&bench, cx).contains(GONE) && bench.read_with(cx, |b, _| b.jvm_popup().is_some())
        });
        key(vcx, "cmd-s");
        assert!(!root.join("a.txt").exists(), "nothing is written");
        let modified = |cx: &mut VisualTestContext| {
            bench.read_with(cx, |b, cx| {
                b.active_editor_entity().unwrap().read(cx).is_modified()
            })
        };
        assert!(modified(vcx));
        if noticed {
            // The question is still there however long that takes
            // (SPEC-0070 behaviour 4d).
            let time = Duration::from_secs(10);
            let end = std::time::Instant::now() + time + Duration::from_secs(1);
            while std::time::Instant::now() < end {
                vcx.executor().advance_clock(Duration::from_millis(500));
                vcx.run_until_parked();
                std::thread::sleep(Duration::from_millis(100));
            }
            let note = status(&bench, vcx);
            assert!(note.contains(GONE), "{note:?}");
        }
        key(vcx, "up");
        key(vcx, "enter");
        wait(vcx, "the answer writes", |cx| {
            root.join("a.txt").is_file() && !modified(cx)
        });
        assert_eq!(read(&root, "a.txt"), "typed alpha\n");
        assert_eq!(read(&root, "dir/a.txt"), "alpha\n");
        done(&dir);
    }
}

/// SPEC-0317 v26 AK-48: another member moves the open file through the backend. Saved at once, by
/// a window that has not looked yet, and again afterwards, it is written at its new place without
/// a question; the tabs follow in both groups, and Undo still reaches the text typed before.
#[gpui::test]
fn a_file_moved_by_another_member_is_saved_at_its_new_place(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = scratch("moved-member", cx);
    let root = dir.join("project");
    let (bench, vcx) = open_window(&dir, true, cx);
    open_file(&bench, &root.join("a.txt"), vcx);
    bench.update_in(vcx, |b, window, cx| {
        b.menu_action("SplitVertically", window, cx)
    });
    vcx.run_until_parked();
    vcx.simulate_input("typed ");
    vcx.run_until_parked();
    let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
    live.call(
        "fs.rename",
        serde_json::json!({"from": "a.txt", "to": "dir/a.txt"}),
    )
    .unwrap();
    key(vcx, "cmd-s");
    let new = root.join("dir/a.txt");
    wait(vcx, "the tab follows and is saved", |cx| {
        read(&root, "dir/a.txt") == "typed alpha\n"
            && bench.read_with(cx, |b, cx| {
                b.active_path().as_ref() == Some(&new)
                    && !b.active_editor_entity().unwrap().read(cx).is_modified()
            })
    });
    let titles = bench.read_with(vcx, |b, _| {
        let ids = b.group_ids();
        ids.iter().map(|id| b.group_titles(*id)).collect::<Vec<_>>()
    });
    assert_eq!(titles.len(), 2);
    assert!(titles.iter().all(|t| t.len() == 1), "{titles:?}");
    edit_and_save(&bench, &root, "dir/a.txt", vcx).unwrap();
    assert!(!root.join("a.txt").exists(), "nothing at the old place");
    key(vcx, "cmd-z");
    key(vcx, "cmd-z");
    let shown = bench.read_with(vcx, |b, cx| {
        let editor = b.active_editor_entity().unwrap();
        editor.read(cx).state.buffer.text()
    });
    assert_eq!(shown, "alpha\n");
    done(&dir);
}

/// A document the backend no longer has open: the save says that it failed, and the tab stays
/// modified.
#[gpui::test]
fn a_save_the_backend_cannot_take_is_an_error_in_the_window(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = scratch("no-document", cx);
    let root = dir.join("project");
    let (bench, vcx) = open_window(&dir, true, cx);
    open_file(&bench, &root.join("a.txt"), vcx);
    let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
    live.with(|l| l.session().close_doc("a.txt")).unwrap();
    let why = edit_and_save(&bench, &root, "a.txt", vcx).expect_err("nothing takes the text");
    assert!(why.contains("tab modified true"), "{why}");
    assert!(why.contains("Could not save a.txt"), "{why}");
    assert_eq!(read(&root, "a.txt"), "alpha\n");
    done(&dir);
}

/// A file the window holds without a document of its backend (here Latin-1) is asked about when
/// the window closes, and Save All writes it.
#[gpui::test]
fn closing_asks_about_unsaved_files_outside_the_store(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = scratch("close-latin1", cx);
    let root = dir.join("project");
    let latin1 = root.join("latin1.txt");
    std::fs::write(&latin1, b"caf\xe9\n").unwrap();
    let (bench, vcx) = open_window(&dir, true, cx);
    open_file(&bench, &latin1, vcx);
    vcx.simulate_input("typed ");
    vcx.run_until_parked();
    let closed = vcx.simulate_close();
    vcx.run_until_parked();
    assert!(!closed, "the window asks first");
    let asked = bench.read_with(vcx, |b, _| b.drawn_question().is_some());
    assert!(asked, "the question names the file");
    key(vcx, "enter");
    wait(vcx, "Save All wrote the file", |_| {
        std::fs::read(&latin1).unwrap() == b"typed caf\xe9\n"
    });
    done(&dir);
}

/// A Java class renamed with ⇧F6 takes its file along; the file is saved under its new name.
/// SPEC-0317 v21 AK-35. Skipped without jdtls.
#[gpui::test]
fn a_java_type_renamed_with_its_file_is_saved_under_the_new_name(cx: &mut TestAppContext) {
    if ferris_idea_languages::servers::resolve(ferris_idea_languages::LanguageId::Java).is_err() {
        eprintln!("skipped: no jdtls");
        return;
    }
    cx.executor().allow_parking();
    let code = "public class Shop {\n    Shop next;\n}\n";
    let mut seen = Vec::new();
    for (tag, in_process) in [("type-save-local", false), ("type-save-store", true)] {
        let dir = scratch(tag, cx);
        let root = dir.join("project");
        ferris_idea_core::trust::trust_for_process(&root);
        std::fs::write(root.join("Shop.java"), code).unwrap();
        let (bench, vcx) = open_window(&dir, in_process, cx);
        open_file(&bench, &root.join("Shop.java"), vcx);
        let editor = bench
            .read_with(vcx, |b, cx| b.editor_for(&root.join("Shop.java"), cx))
            .unwrap();
        // The server may still be loading: asked again until it renames.
        let mut renamed = false;
        for _ in 0..20 {
            editor.update(vcx, |e, cx| e.go_to(0, 14, cx));
            bench.update_in(vcx, |b, window, cx| {
                b.rename_symbol_at_caret("Store", window, cx)
            });
            wait(vcx, "the rename answers", |cx| {
                let s = status(&bench, cx);
                !s.starts_with("Renaming")
            });
            renamed = status(&bench, vcx).starts_with("Renamed");
            if renamed {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        assert!(renamed, "{tag}: {}", status(&bench, vcx));
        seen.push((
            tag,
            "the file goes by the type's name",
            if root.join("Store.java").is_file() && !root.join("Shop.java").exists() {
                edit_and_save(&bench, &root, "Store.java", vcx)
            } else {
                Err(format!("still Shop.java; {}", status(&bench, vcx)))
            },
        ));
        // One ⌘Z takes back what was typed, the next the rename with its file; ⇧⌘Z twice makes
        // both again (SPEC-0193 behaviours 3 and 4, SPEC-0148 v2 behaviour 6).
        let shown = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.state.buffer.text());
        let typed = shown(vcx);
        key(vcx, "cmd-z");
        let renamed = shown(vcx);
        key(vcx, "cmd-z");
        assert_eq!(shown(vcx), code, "{tag}: {}", status(&bench, vcx));
        assert!(
            root.join("Shop.java").is_file() && !root.join("Store.java").exists(),
            "{tag}: {}",
            status(&bench, vcx)
        );
        key(vcx, "cmd-shift-z");
        assert_eq!(shown(vcx), renamed, "{tag}: {}", status(&bench, vcx));
        assert!(
            root.join("Store.java").is_file() && !root.join("Shop.java").exists(),
            "{tag}: {}",
            status(&bench, vcx)
        );
        key(vcx, "cmd-shift-z");
        assert_eq!(shown(vcx), typed);
        done(&dir);
    }
    let lost: Vec<_> = seen.iter().filter(|s| s.2.is_err()).collect();
    assert!(lost.is_empty(), "{lost:#?}");
}
