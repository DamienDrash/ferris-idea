//! `SPEC-0317` v27 AK-53 and AK-54: what a person finds again when a project opens is the same in
//! the in-process window every start opens and in a window without a backend: the tabs in their
//! order with pins, groups and the active one, the terminal's tabs, the root's path with `~`, and
//! the code authors.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::project_windows::{
    RecentProjectsFile, open_local_window, open_project, project_window, workbenches,
};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext};

/// `greet.rs` (pinned), `b.txt` (active) and `a.txt` in the main group, `a.txt` to its right.
const TABS: &str = r#"{
  "layout": { "kind": "split", "down": false, "ratio": 0.5,
    "first": { "kind": "group", "id": 0 }, "second": { "kind": "group", "id": 1 } },
  "groups": [
    { "id": 0, "paths": ["greet.rs", "b.txt", "a.txt"], "pinned": ["greet.rs"], "active": "b.txt" },
    { "id": 1, "paths": ["a.txt"], "active": "a.txt" }
  ],
  "focused": 0
}"#;

fn git(root: &Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-restored-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    std::fs::write(root.join("b.txt"), "b\n").unwrap();
    std::fs::write(root.join("greet.rs"), "fn greet() {\n    let _ = 1;\n}\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.name", "Ada"]);
    git(&root, &["config", "user.email", "ada@example.invalid"]);
    git(&root, &["config", "commit.gpgsign", "false"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "base"]);
    std::fs::write(root.join(".ferris-idea/editor-tabs.json"), TABS).unwrap();
    let shell = |cwd: &Path| serde_json::json!({ "cwd": cwd, "lines": ["kept line"] });
    std::fs::write(
        root.join(".ferris-idea/terminal-sessions.json"),
        serde_json::json!({ "tabs": [
            { "name": "server", "shells": [shell(&root)] },
            { "name": "notes", "shells": [shell(&root)] },
        ]})
        .to_string(),
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
        cx.set_global(RecentProjectsFile(dir.join("settings/recent-projects")));
    });
    dir
}

fn wait(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(cx) {
        assert!(Instant::now() < end, "timed out waiting until {what}");
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn window(
    dir: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = dir.join("project");
    let began = Instant::now();
    cx.update(|cx| match in_process {
        true => open_project(&root, cx),
        false => open_local_window(&root, None, cx),
    })
    .unwrap();
    println!("opened, in process {in_process}: {:?}", began.elapsed());
    let bench = cx.update(|cx| {
        workbenches(cx)
            .into_iter()
            .find(|b| b.read(cx).project_root() == root)
            .unwrap()
    });
    let handle = cx.update(|cx| project_window(&root, cx)).unwrap();
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    (bench, vcx)
}

/// What the person finds again, one line each.
fn script(bench: &Entity<WorkbenchView>, dir: &Path, cx: &mut VisualTestContext) -> Vec<String> {
    let root = dir.join("project");
    wait(cx, "the second group is back", |cx| {
        bench.read_with(cx, |b, _| b.split_state().is_some())
    });
    let mut seen = bench.read_with(cx, |b, _| {
        vec![
            format!("tabs: {:?}", b.main_tab_titles()),
            format!("pinned: {}", b.tab_pinned(&root.join("greet.rs"))),
            format!("active: {:?}", b.active_path() == Some(root.join("b.txt"))),
            format!("second group: {:?}", b.split_state()),
            format!(
                "root as typed: {}",
                b.tree_root_label() == root.display().to_string()
            ),
        ]
    });
    wait(cx, "the authors of greet.rs", |cx| {
        bench.update_in(cx, |b, window, cx| {
            b.open(&root.join("greet.rs"), window, cx)
        });
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| !e.read(cx).author_labels().is_empty())
        })
    });
    seen.push(bench.read_with(cx, |b, cx| {
        let e = b.active_editor_entity().unwrap();
        format!("authors: {:?}", e.read(cx).author_labels())
    }));
    // Opened from disk or not, a new terminal tab comes after the saved ones.
    bench.update_in(cx, |b, window, cx| b.new_terminal_tab(window, cx));
    seen.push(format!(
        "terminals: {:?}",
        bench.read_with(cx, |b, _| b.terminal_tabs())
    ));
    seen
}

fn done(dir: &Path) {
    let shown = dir.join("project").display().to_string();
    if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-53.
#[gpui::test]
fn a_project_comes_back_the_same_in_both_windows(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let local = scratch("local", cx);
    let (bench, vcx) = window(&local, false, cx);
    let on_local = script(&bench, &local, vcx);
    let store = scratch("store", cx);
    let (bench, vcx) = window(&store, true, cx);
    let on_store = script(&bench, &store, vcx);
    assert_eq!(on_store, on_local);
    assert_eq!(on_local[0], r#"tabs: ["greet.rs", "b.txt", "a.txt"]"#);
    assert_eq!(on_local[1], "pinned: true");
    assert_eq!(on_local[2], "active: true");
    assert_eq!(on_local[3], r#"second group: Some((["a.txt"], false))"#);
    assert_eq!(on_local[5], r#"authors: [(0, "Ada")]"#);
    assert!(
        on_local[6].contains(r#"["server", "notes", "#),
        "{on_local:?}"
    );
    done(&local);
    done(&store);
}

/// AK-54: a window that goes before the backend has answered leaves the remembered tabs as they
/// were written.
#[gpui::test]
fn tabs_still_on_their_way_are_not_written_over(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = scratch("early", cx);
    let (bench, vcx) = window(&dir, true, cx);
    bench.update_in(vcx, |b, window, cx| b.restore_editors(window, cx));
    assert!(bench.read_with(vcx, |b, _| b.main_tab_titles().is_empty()));
    drop(bench);
    vcx.update(|window, _| window.remove_window());
    let kept = std::fs::read_to_string(dir.join("project/.ferris-idea/editor-tabs.json")).unwrap();
    assert_eq!(kept, TABS);
    done(&dir);
}

/// The rows Go to File shows for `query`, once its search has answered.
fn go_to_file(
    bench: &Entity<WorkbenchView>,
    query: &str,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    cx.simulate_keystrokes("cmd-shift-o");
    cx.run_until_parked();
    let popup = bench.read_with(cx, |b, _| b.everywhere()).unwrap();
    popup.update(cx, |v, cx| v.set_query(query, cx));
    let rows = |cx: &mut VisualTestContext| {
        popup.read_with(cx, |v, _| {
            let rows = v.results().rows.iter();
            rows.filter_map(|r| r.path().map(str::to_owned))
                .collect::<Vec<_>>()
        })
    };
    let end = Instant::now() + Duration::from_secs(10);
    while rows(cx).is_empty() && Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    let found = rows(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    found
}

/// SPEC-0318 behaviour 14 and SPEC-0031 behaviour 12: Go to File finds the project's files while a
/// file outside the project folder is among the tabs, restored or opened later, shown or behind
/// another tab.
#[gpui::test]
fn go_to_file_finds_with_a_tab_outside_the_project(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|_| {
        ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
            ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
        }));
    });
    let mut seen = Vec::new();
    for (tag, active, restored) in [
        ("behind", "b.txt", true),
        ("shown", "outside", true),
        ("later", "b.txt", false),
    ] {
        let dir = scratch(tag, cx);
        let root = dir.join("project");
        std::fs::create_dir_all(dir.join("Documents")).unwrap();
        let outside = dir.join("Documents/note.txt");
        std::fs::write(&outside, "outside\n").unwrap();
        let mut paths = vec![Path::new("b.txt")];
        if restored {
            paths.push(&outside);
        }
        let active = match active {
            "outside" => outside.as_path(),
            name => Path::new(name),
        };
        let tabs = serde_json::json!({
            "layout": { "kind": "group", "id": 0 },
            "groups": [{ "id": 0, "paths": paths, "pinned": [], "active": active }],
            "focused": 0
        });
        std::fs::write(root.join(".ferris-idea/editor-tabs.json"), tabs.to_string()).unwrap();
        let (bench, vcx) = window(&dir, true, cx);
        wait(vcx, "the tabs are back", |cx| {
            bench.read_with(cx, |b, _| b.main_tab_titles().len() == paths.len())
        });
        if !restored {
            bench.update_in(vcx, |b, window, cx| b.open(&outside, window, cx));
            wait(vcx, "the outside file is open", |cx| {
                bench.read_with(cx, |b, _| b.active_path() == Some(outside.clone()))
            });
        }
        let first = go_to_file(&bench, "greet", vcx);
        // Another file in front: the outside one is now among the recent files.
        bench.update_in(vcx, |b, window, cx| b.open(&root.join("a.txt"), window, cx));
        wait(vcx, "a.txt is in front", |cx| {
            bench.read_with(cx, |b, _| b.active_path() == Some(root.join("a.txt")))
        });
        seen.push((tag, first, go_to_file(&bench, "greet", vcx)));
        done(&dir);
    }
    let found = || vec!["greet.rs".to_owned()];
    assert_eq!(
        seen,
        ["behind", "shown", "later"].map(|tag| (tag, found(), found()))
    );
}
