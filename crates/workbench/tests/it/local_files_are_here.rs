//! `SPEC-0317` v29 AK-55: a `local://` window is not told that its files are elsewhere. Open
//! Containing Folder has nothing to refuse there, and the question on closing names the unsaved
//! file by its path; the window of a project on another machine keeps both texts.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{AnyWindowHandle, Entity, TestAppContext, VisualTestContext, px};

fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-files-here-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/notes.txt"), "one\n").unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    dir
}

/// Types into notes.txt of the window and asks to close it; the question's message and detail.
fn question_on_closing(
    handle: AnyWindowHandle,
    bench: &Entity<WorkbenchView>,
    file: &Path,
    cx: &mut TestAppContext,
) -> (String, String) {
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| b.open(file, window, cx));
    let mut open = false;
    for _ in 0..600 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        open = bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).state.buffer.text() == "one\n")
        });
        if open {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(open, "{} is open", file.display());
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_input("typed ");
    assert!(!cx.simulate_close(), "the window asks first");
    bench.update_in(cx, |b, window, cx| {
        let q = b.drawn_question().expect("a question").clone();
        b.answer_drawn_question(2, window, cx);
        (q.message, q.detail)
    })
}

#[gpui::test]
fn a_local_project_is_not_taken_for_one_on_a_host(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    ferris_idea_remote::local::set_host_functions(Arc::new(|backend| {
        ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
    }));
    let dir = scratch("local", cx);
    let root = dir.join("project");
    assert!(
        cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&root, cx))
            .unwrap()
    );
    let handle = cx.windows()[0];
    let bench = handle
        .downcast::<WorkbenchView>()
        .unwrap()
        .root(cx)
        .unwrap();
    let file = root.join("notes.txt");
    bench.read_with(cx, |b, _| {
        assert!(b.remote_project().is_some(), "a window with a backend");
        assert_eq!(b.reveal_refusal(&file), None);
        assert_eq!(b.reveal_refusal(&root), None);
    });
    let (message, detail) = question_on_closing(handle, &bench, &file, cx);
    assert_eq!(message, "1 file is unsaved");
    assert_eq!(detail, file.display().to_string());
    if let Some(live) = ferris_idea_remote::live::find("local://", &root.display().to_string()) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn a_project_on_another_machine_still_says_so(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = scratch("host", cx);
    let setup: Setup =
        Arc::new(|b| ferris_idea_host::bind(b, ferris_idea_host::HostOptions::default()));
    let opened = InProcessProject::open_with(
        "some-host",
        &dir.join("project"),
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(opened), Timing::default());
    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let bench = handle
        .downcast::<WorkbenchView>()
        .unwrap()
        .root(cx)
        .unwrap();
    let stand_in = bench.read_with(cx, |b, _| b.project_root().to_path_buf());
    let file = stand_in.join("notes.txt");
    bench.read_with(cx, |b, _| {
        assert_eq!(
            b.reveal_refusal(&file).as_deref(),
            Some("notes.txt is on the host, not on this computer")
        );
        assert_eq!(
            b.reveal_refusal(&stand_in).as_deref(),
            Some("The project is on the host, not on this computer")
        );
    });
    let (message, detail) = question_on_closing(handle, &bench, &file, cx);
    assert_eq!(message, "1 remote file is unsaved");
    assert_eq!(
        detail,
        format!("some-host:{}/notes.txt", dir.join("project").display())
    );
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    let _ = std::fs::remove_dir_all(&dir);
}
