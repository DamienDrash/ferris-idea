//! `SPEC-0317` v15 AK-19: a `local://` window's files are this machine's, so the features that
//! work on files here work in it as in a local window. The same script runs on a local window
//! and on the window `open_project` opens through the in-process path, and both end the same:
//! the window's root, a bookmark, New Scratch File, the TODO window's scan and the Tickets
//! window's store.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_core::tickets::{Actor, Kind, NewItem, Store, StoreKind, private_store_dir};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::keymap_actions::{MESSAGE_HISTORY, NEW_CHANGELIST};
use ferris_idea_workbench::todo_model::Node;
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

const NOW: u64 = 1_795_000_000;

/// A project with a file and a TODO, and a settings folder with one ticket of the project.
fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-local-parity-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/src")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    std::fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(
        root.join("src/main.rs"),
        "// TODO: count the lines\nfn main() {}\n",
    )
    .unwrap();
    let grant_file = dir.join("settings").join(ferris_idea_core::GRANT_FILE);
    let store = Store::new(private_store_dir(&grant_file, &root), StoreKind::Private);
    let plan = store
        .plan_create(
            &store.load(),
            NewItem::new(Kind::Task, "Count the lines"),
            &Actor::person("ada"),
            NOW,
        )
        .unwrap();
    store.apply(&plan, false).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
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

fn action(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

/// The script: what each feature leaves behind, one line per step.
fn script(bench: &Entity<WorkbenchView>, dir: &Path, cx: &mut VisualTestContext) -> Vec<String> {
    let root = dir.join("project");
    let mut seen = Vec::new();
    seen.push(format!(
        "root is the folder: {}",
        bench.read_with(cx, |b, _| b.project_root() == root.as_path())
    ));

    // A bookmark on the open file's caret line.
    let file = root.join("a.txt");
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    wait(cx, "a.txt is open", |cx| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).state.buffer.text() == "one\ntwo\nthree\n")
        })
    });
    action(bench, cx, "ToggleBookmark");
    seen.push(format!(
        "bookmarks: {:?}",
        bench.read_with(cx, |b, _| b
            .bookmarks()
            .list()
            .iter()
            .map(|m| m.place())
            .collect::<Vec<_>>())
    ));

    // New Scratch File lists the kinds; a scratch file outside the project opens from disk.
    action(bench, cx, "NewScratchFile");
    seen.push(format!(
        "scratch kinds listed: {}",
        bench.read_with(cx, |b, _| b.compare_popup().is_some())
    ));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let scratches = dir.join("scratches");
    let made = bench
        .update_in(cx, |b, window, cx| {
            b.create_scratch_in(&scratches, "txt", window, cx)
        })
        .expect("a scratch file");
    cx.run_until_parked();
    seen.push(format!(
        "scratch open: {}",
        bench.read_with(cx, |b, _| b.active_path() == Some(made.clone()))
    ));

    // The TODO window scans the project's files.
    action(bench, cx, "ActivateTODOToolWindow");
    let todo = bench
        .read_with(cx, |b, _| b.todo_tool_view())
        .expect("the TODO window");
    wait(cx, "the first scan", |cx| {
        todo.read_with(cx, |t, _| t.scanned())
    });
    seen.push(format!(
        "todo items: {:?}",
        todo.read_with(cx, |t, _| match t.nodes().first() {
            Some(Node::Project { items, .. }) => Some(*items),
            _ => None,
        })
    ));

    // The Tickets window reads the project's store.
    bench.update(cx, |b, _| b.use_ticket_settings(dir.join("settings")));
    action(bench, cx, "FerrisIDEA.Tickets");
    let tickets = bench
        .read_with(cx, |b, _| b.tickets_tool())
        .expect("the Tickets window");
    wait(cx, "the tickets are read", |cx| {
        tickets.read_with(cx, |t, _| t.model().read())
    });
    seen.push(format!(
        "tickets: {:?}",
        tickets.read_with(cx, |t, _| t
            .model()
            .rows()
            .iter()
            .map(|r| r.title.clone())
            .collect::<Vec<_>>())
    ));
    seen
}

/// The project window of `dir/project`: a local window, or the one `open_project` opens through
/// the in-process path when the settings of `dir` say so.
fn open_window(
    dir: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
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

/// Closes the backend of an in-process window and removes the folders.
fn done(dirs: &[&Path]) {
    for dir in dirs {
        let shown = dir.join("project").display().to_string();
        if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
            let _ = live.close(ferris_idea_remote::Unsaved::Discard);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// SPEC-0317 v15 AK-19.
#[gpui::test]
fn a_local_folder_has_the_features_of_files_here_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("local", cx);
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = script(&bench, &local, vcx);
    let store = scratch("store", cx);
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = script(&bench, &store, vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "root is the folder: true".to_owned(),
            "bookmarks: [\"a.txt:1\"]".to_owned(),
            "scratch kinds listed: true".to_owned(),
            "scratch open: true".to_owned(),
            "todo items: Some(1)".to_owned(),
            "tickets: [\"Count the lines\"]".to_owned(),
        ]
    );
    done(&[&local, &store]);
}

fn git(dir: &Path, args: &[&str]) -> bool {
    std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A repository of the project with `a.txt` changed since its commit; `false` without `git`.
fn repository(dir: &Path) -> bool {
    let root = dir.join("project");
    if !git(&root, &["init", "-q", "-b", "main"]) {
        return false;
    }
    for args in [
        &["config", "user.name", "T"][..],
        &["config", "user.email", "t@example.invalid"],
        &["config", "commit.gpgsign", "false"],
        &["add", "."],
        &["commit", "-q", "-m", "base"],
    ] {
        assert!(git(&root, args), "git {args:?}");
    }
    std::fs::write(root.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    true
}

/// The commit area's script: the changed file in the active list, a new changelist, and the
/// commit message history kept in the project.
fn commit_script(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    let root = dir.join("project");
    action(bench, cx, "ActivateCommitToolWindow");
    let view = bench
        .read_with(cx, |b, _| b.commit_view())
        .expect("the Commit window");
    let lists = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.lists()
                .lists()
                .iter()
                .map(|l| format!("{} {:?}", l.name, l.files.iter().collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        })
    };
    wait(cx, "the changed file is listed", |cx| {
        lists(cx).iter().any(|l| l.contains("a.txt"))
    });
    let mut seen = vec![format!("lists: {:?}", lists(cx))];
    action(bench, cx, NEW_CHANGELIST);
    view.update(cx, |v, cx| v.set_list_name("Cart", cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    seen.push(format!("lists: {:?}", lists(cx)));
    seen.push(format!(
        "status: {}",
        bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
    ));
    ferris_idea_core::commit_messages::remember_commit_message(&root, "Count the lines").unwrap();
    action(bench, cx, MESSAGE_HISTORY);
    seen.push(format!(
        "message history: {:?}",
        view.read_with(cx, |v, _| v.message_history())
    ));

    // The diff viewer changes a file of the project.
    let (left, right) = (root.join("l.txt"), root.join("r.txt"));
    std::fs::write(&left, "a\nb\n").unwrap();
    std::fs::write(&right, "a\nB\n").unwrap();
    bench.update_in(cx, |b, window, cx| {
        b.compare_files(left.clone(), right.clone(), window, cx)
    });
    cx.run_until_parked();
    action(bench, cx, "Diff.ApplyLeftSide");
    seen.push(format!(
        "diff: {} / {:?}",
        bench
            .read_with(cx, |b, cx| b.status_message(cx))
            .unwrap_or_default(),
        std::fs::read_to_string(&right).unwrap()
    ));
    seen
}

/// SPEC-0317 v15 AK-20: the commit area on both paths.
#[gpui::test]
fn the_commit_area_keeps_changelists_and_messages_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("commit-local", cx);
    if !repository(&local) {
        eprintln!("skipped: no git");
        return;
    }
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = commit_script(&bench, &local, vcx);
    let store = scratch("commit-store", cx);
    assert!(repository(&store));
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = commit_script(&bench, &store, vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "lists: [\"Changes [\\\"a.txt\\\"]\"]".to_owned(),
            "lists: [\"Cart []\", \"Changes [\\\"a.txt\\\"]\"]".to_owned(),
            "status: Changelist 'Cart' created".to_owned(),
            "message history: Some(([\"Count the lines\"], 0))".to_owned(),
            "diff: Accepted the left side: r.txt changed / \"a\\nb\\n\"".to_owned(),
        ]
    );
    done(&[&local, &store]);
}

/// The AI windows' script: each window reads the records this machine keeps for the project, or
/// says that it cannot; a window that treats the files as elsewhere reads nothing.
fn ai_script(bench: &Entity<WorkbenchView>, dir: &Path, cx: &mut VisualTestContext) -> Vec<String> {
    let settings = dir.join("settings");
    bench.update(cx, |b, _| {
        b.use_memory_settings(settings.clone());
        b.use_knowledge_settings(settings.clone());
        b.use_agent_settings(settings.clone());
        b.use_cockpit_settings(settings.clone());
    });
    let mut seen = Vec::new();
    action(bench, cx, "FerrisIDEA.Memory");
    let memory = bench.read_with(cx, |b, _| b.memory_tool()).expect("Memory");
    wait(cx, "the memory is read", |cx| {
        memory.read_with(cx, |t, _| t.loaded() && !t.busy())
    });
    seen.push(format!(
        "memory read: {}",
        memory.read_with(cx, |t, _| t.loaded())
    ));
    action(bench, cx, "FerrisIDEA.Knowledge");
    let knowledge = bench
        .read_with(cx, |b, _| b.knowledge_tool())
        .expect("Knowledge");
    wait(cx, "the knowledge is read", |cx| {
        knowledge.read_with(cx, |t, _| t.loaded() && !t.busy())
    });
    seen.push(format!(
        "knowledge read: {}",
        knowledge.read_with(cx, |t, _| t.loaded())
    ));
    action(bench, cx, "FerrisIDEA.SessionHistory");
    let history = bench
        .read_with(cx, |b, _| b.session_history_tool())
        .expect("Session History");
    wait(cx, "the sessions are read", |cx| {
        history.read_with(cx, |t, _| t.loaded())
    });
    seen.push(format!(
        "sessions read: {}",
        history.read_with(cx, |t, _| t.loaded())
    ));
    action(bench, cx, "FerrisIDEA.ChangeSets");
    let sets = bench
        .read_with(cx, |b, _| b.change_sets_tool())
        .expect("Change Sets");
    wait(cx, "the change sets are read", |cx| {
        sets.read_with(cx, |t, _| t.loaded())
    });
    seen.push(format!(
        "change sets read: {}",
        sets.read_with(cx, |t, _| t.loaded())
    ));
    action(bench, cx, "FerrisIDEA.Cockpit");
    let cockpit = bench
        .read_with(cx, |b, _| b.cockpit_tool())
        .expect("Cockpit");
    wait(cx, "the cockpit is computed", |cx| {
        cockpit.read_with(cx, |t, _| t.model().computed())
    });
    seen.push(format!(
        "cockpit for this machine: {}",
        cockpit.read_with(cx, |t, _| t.model().error()
            != Some("the cockpit is computed for projects on this machine only"))
    ));
    seen
}

/// SPEC-0317 v15.2 AK-21.
#[gpui::test]
fn the_ai_windows_read_this_machines_records_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("ai-local", cx);
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = ai_script(&bench, &local, vcx);
    let store = scratch("ai-store", cx);
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = ai_script(&bench, &store, vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "memory read: true".to_owned(),
            "knowledge read: true".to_owned(),
            "sessions read: true".to_owned(),
            "change sets read: true".to_owned(),
            "cockpit for this machine: true".to_owned(),
        ]
    );
    done(&[&local, &store]);
}

fn run_output(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.run_view()
            .and_then(|v| v.read(cx).selected_output().map(|(_, t)| t))
            .unwrap_or_default()
    })
}

/// The run area's script: the folder's Safe Mode as this machine's trust has it, the project's
/// configuration run on this machine, and a terminal tab with a shell of this machine.
fn run_script(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    let root = dir.join("project");
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"hello\"\ncommand = [\"echo\", \"parity\"]\n",
    )
    .unwrap();
    let mut seen = vec![format!(
        "safe mode: {}",
        bench.read_with(cx, |b, _| b.safe_mode())
    )];
    bench.update(cx, |b, cx| b.select_run_configuration("hello", cx));
    seen.push(format!(
        "selected: {:?}",
        bench.read_with(cx, |b, _| b.selected_run_configuration())
    ));
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    wait(cx, "the run printed its line", |cx| {
        run_output(bench, cx).contains("parity")
    });
    seen.push("ran: true".to_owned());
    bench.update_in(cx, |b, window, cx| b.new_terminal_tab(window, cx));
    seen.push(format!(
        "terminal tabs: {:?}",
        bench.read_with(cx, |b, _| b.terminal_tabs())
    ));
    seen
}

/// SPEC-0317 v15.3 AK-22.
#[gpui::test]
fn runs_and_shells_are_this_machines_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("run-local", cx);
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = run_script(&bench, &local, vcx);
    let store = scratch("run-store", cx);
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = run_script(&bench, &store, vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "safe mode: false".to_owned(),
            "selected: Some(\"hello\")".to_owned(),
            "ran: true".to_owned(),
            "terminal tabs: [\"Local\"]".to_owned(),
        ]
    );
    done(&[&local, &store]);
}

/// Highlight Usages in File on a call of `add`: the language server's usages in the file; then
/// Safe Delete of a function without usages.
fn usages_script(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    let file = dir.join("project/src/add.c");
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    wait(cx, "add.c is open", |cx| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).state.buffer.text().starts_with("int add"))
        })
    });
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("the editor");
    editor.update(cx, |e, cx| e.go_to(1, 25, cx));
    action(bench, cx, "HighlightUsagesInFile");
    let note = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
    };
    wait(cx, "the usages are highlighted", |cx| {
        note(cx).contains("highlighted")
    });
    let mut seen = vec![note(cx)];

    // Safe Delete of the function nobody calls deletes it through the editor.
    action(bench, cx, "Escape");
    editor.update(cx, |e, cx| e.go_to(2, 5, cx));
    action(bench, cx, "SafeDelete");
    wait(cx, "the unused function is deleted", |cx| {
        !editor.read_with(cx, |e, _| e.state.buffer.text().contains("unused"))
    });
    seen.push(format!(
        "after Safe Delete: {:?}",
        editor.read_with(cx, |e, _| e.state.buffer.text())
    ));
    seen
}

/// SPEC-0317 v15.5 AK-24: usage highlighting on both paths, with clangd.
#[gpui::test]
fn usages_in_the_file_come_from_the_language_server_on_both_paths(cx: &mut TestAppContext) {
    if !std::process::Command::new("clangd")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipped: no clangd");
        return;
    }
    cx.executor().allow_parking();
    let code = "int add(int a, int b) { return a + b; }\nint main(void) { return add(1, add(2, 3)); }\nint unused(void) { return 0; }\n";
    let mut seen = Vec::new();
    let mut dirs = Vec::new();
    for (tag, in_process) in [("usages-local", false), ("usages-store", true)] {
        let dir = scratch(tag, cx);
        std::fs::write(dir.join("project/src/add.c"), code).unwrap();
        let (bench, vcx) = open_window(&dir, in_process, cx);
        seen.push(usages_script(&bench, &dir, vcx));
        dirs.push(dir);
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(
        seen[0],
        vec![
            "3 usages of add highlighted (Escape removes the highlighting)".to_owned(),
            "after Safe Delete: \"int add(int a, int b) { return a + b; }\\nint main(void) { return add(1, add(2, 3)); }\\n\"".to_owned(),
        ]
    );
    done(&[&dirs[0], &dirs[1]]);
}

/// A repository with an upstream that has a branch `feature` this clone has not fetched yet; the
/// branch ignores `*.log`. `a.txt` is changed and `notes.log` is new. `false` without `git`.
fn upstream_repository(dir: &Path) -> bool {
    let root = dir.join("project");
    if !git(&root, &["init", "-q", "-b", "main"]) {
        return false;
    }
    let origin = dir.join("origin.git");
    assert!(git(dir, &["init", "-q", "--bare", "origin.git"]));
    let origin = origin.display().to_string();
    for args in [
        &["config", "user.name", "T"][..],
        &["config", "user.email", "t@example.invalid"],
        &["config", "commit.gpgsign", "false"],
        &["add", "."],
        &["commit", "-q", "-m", "base"],
        &["remote", "add", "origin", origin.as_str()],
        &["push", "-q", "origin", "main"],
        &["checkout", "-q", "-b", "feature"],
    ] {
        assert!(git(&root, args), "git {args:?}");
    }
    std::fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    for args in [
        &["add", ".gitignore"][..],
        &["commit", "-q", "-m", "ignore logs"],
        &["push", "-q", "origin", "feature"],
        &["checkout", "-q", "main"],
        &["branch", "-q", "-D", "feature"],
        &["update-ref", "-d", "refs/remotes/origin/feature"],
    ] {
        assert!(git(&root, args), "git {args:?}");
    }
    std::fs::write(root.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    std::fs::write(root.join("notes.log"), "kept\n").unwrap();
    true
}

/// The Git actions' script: after each local operation the Commit window shows the new status.
fn vcs_script(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    action(bench, cx, "ActivateCommitToolWindow");
    let view = bench
        .read_with(cx, |b, _| b.commit_view())
        .expect("the Commit window");
    let files = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.files());
    let note = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
    };
    wait(cx, "both files are listed", |cx| files(cx).len() == 2);
    let mut seen = vec![format!("files: {:?}", files(cx))];

    // Stash Changes from the stash popup: the changed file leaves the list.
    bench.update_in(cx, |b, window, cx| b.open_stashes(window, cx));
    let popup = bench
        .read_with(cx, |b, _| b.stash_popup())
        .expect("the stash popup");
    popup.update(cx, |p, cx| {
        p.select(0, cx);
        p.choose(false, cx);
    });
    wait(cx, "the stash ran", |cx| !note(cx).ends_with('…'));
    seen.push(format!("stash: {}", note(cx)));
    wait(cx, "the stashed file left the list", |cx| {
        files(cx).len() == 1
    });
    seen.push(format!("files: {:?}", files(cx)));

    // Fetch brings the upstream's branch; the list stays.
    bench.update(cx, |b, cx| b.fetch_from_log(cx));
    wait(cx, "the fetch ran", |cx| !note(cx).ends_with('…'));
    seen.push(format!("fetch: {}", note(cx)));
    seen.push(format!("files: {:?}", files(cx)));

    // Checking out the fetched branch ignores the log file.
    bench.update_in(cx, |b, window, cx| {
        b.checkout_from_log("origin/feature".into(), window, cx)
    });
    seen.push(format!("checkout: {}", note(cx)));
    wait(cx, "the ignored file left the list", |cx| {
        files(cx).is_empty()
    });
    seen.push(format!(
        "branch: {:?}, files: {:?}",
        bench.read_with(cx, |b, _| b.branch()),
        files(cx)
    ));
    seen
}

/// SPEC-0317 v15.4 AK-23: Git actions on both paths.
#[gpui::test]
fn git_actions_run_on_this_machines_repository_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("vcs-local", cx);
    if !upstream_repository(&local) {
        eprintln!("skipped: no git");
        return;
    }
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = vcs_script(&bench, vcx);
    let store = scratch("vcs-store", cx);
    assert!(upstream_repository(&store));
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = vcs_script(&bench, vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "files: [\"a.txt\", \"notes.log\"]".to_owned(),
            "stash: Stash done".to_owned(),
            "files: [\"notes.log\"]".to_owned(),
            "fetch: Fetched 1 reference(s)".to_owned(),
            "files: [\"notes.log\"]".to_owned(),
            "checkout: Checked out feature".to_owned(),
            "branch: Some(\"feature\"), files: []".to_owned(),
        ]
    );
    done(&[&local, &store]);
}

/// The rest of the window's script: the file type in the status bar, Replace in Files over an
/// open and a closed file, a closed tab reopened, and the tabs saved and restored.
fn rest_script(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    let root = dir.join("project");
    std::fs::write(root.join("b.txt"), "two and two\n").unwrap();
    let file = root.join("a.txt");
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    let text = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .map(|e| e.read(cx).state.buffer.text())
                .unwrap_or_default()
        })
    };
    wait(cx, "a.txt is open", |cx| text(cx) == "one\ntwo\nthree\n");
    let mut seen = vec![format!(
        "file type: {:?}",
        bench.read_with(cx, |b, cx| b.status_file_type(cx))
    )];

    // Replace in Files: the open file through its editor, the closed one on disk.
    action(bench, cx, "ReplaceInPath");
    let find = bench
        .read_with(cx, |b, _| b.find_in_files())
        .expect("Replace in Files");
    find.update(cx, |f, cx| {
        f.set_query("two", cx);
        f.set_replacement("2", cx);
        f.replace(true, cx);
    });
    cx.run_until_parked();
    seen.push(format!(
        "replaced: {} / {:?} / {:?}",
        bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned()),
        text(cx),
        std::fs::read_to_string(root.join("b.txt")).unwrap()
    ));

    // A closed tab comes back.
    action(bench, cx, "CloseContent");
    bench.update_in(cx, |b, window, cx| b.reopen_closed_tab(window, cx));
    wait(cx, "a.txt is open again", |cx| {
        bench.read_with(cx, |b, _| b.active_path()) == Some(file.clone())
    });
    seen.push("reopened: true".to_owned());

    // The tabs are written to the project and read again.
    bench.update_in(cx, |b, window, cx| b.reload_saved_editors(window, cx));
    wait(cx, "the saved tab is restored", |cx| {
        bench.read_with(cx, |b, _| b.active_path()) == Some(file.clone())
    });
    seen.push(format!(
        "tabs saved in the project: {}",
        root.join(".ferris-idea/editor-tabs.json").is_file()
    ));
    seen
}

/// SPEC-0317 v15.6 AK-25: the rest of the window on both paths.
#[gpui::test]
fn tabs_file_types_and_replace_work_on_both_paths(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("rest-local", cx);
    let (bench, vcx) = open_window(&local, false, cx);
    let on_local = rest_script(&bench, &local, vcx);
    let store = scratch("rest-store", cx);
    let (bench, vcx) = open_window(&store, true, cx);
    let on_store = rest_script(&bench, &store, vcx);

    assert_eq!(on_local, on_store);
    assert_eq!(
        on_local,
        vec![
            "file type: Some(\"Plain Text\")".to_owned(),
            "replaced: Replaced 3 occurrences in 2 files / \"one\\n2\\nthree\\n\" / \"2 and 2\\n\""
                .to_owned(),
            "reopened: true".to_owned(),
            "tabs saved in the project: true".to_owned(),
        ]
    );
    done(&[&local, &store]);
}
