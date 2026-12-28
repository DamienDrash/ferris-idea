//! `SPEC-0317` v15.6 AK-26: a project in Safe Mode refuses to run its configuration on both
//! paths, the local window and the `local://` window. A test binary of its own, because Safe
//! Mode is switched on for the whole process (`ferris_idea_core::trust::enforce`).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

/// An untrusted project with one run configuration, and settings of its own.
fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-local-safe-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(
        dir.join("project/.ferris-idea/run.toml"),
        "[[run]]\nname = \"hello\"\ncommand = [\"echo\", \"parity\"]\n",
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    dir
}

/// The window of `dir/project`: a local window, or the one `open_project` opens in-process.
fn open_window(
    dir: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = dir.join("project");
    let (handle, bench) = if in_process {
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
    if in_process {
        // `SPEC-0278` behaviour 1: opening asks, whichever way the folder was opened.
        vcx.run_until_parked();
        let (question, _) = vcx.pending_prompt().expect("opening asks about trust");
        assert!(question.starts_with("Do you trust"), "{question}");
        vcx.simulate_prompt_answer("Open in Safe Mode");
        vcx.run_until_parked();
    }
    (bench, vcx)
}

/// Safe Mode, the selected configuration, what Run says, and whether anything ran.
fn script(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    let mut seen = vec![format!(
        "safe mode: {}",
        bench.read_with(cx, |b, _| b.safe_mode())
    )];
    bench.update(cx, |b, cx| b.select_run_configuration("hello", cx));
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    for _ in 0..20 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }
    seen.push(format!(
        "status: {}",
        bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
    ));
    seen.push(format!(
        "ran: {}",
        bench.read_with(cx, |b, cx| b
            .run_view()
            .and_then(|v| v.read(cx).selected_output().map(|(_, t)| t))
            .is_some_and(|t| t.contains("parity")))
    ));
    seen
}

/// SPEC-0275 v30 AK-54 (behaviour 28d): the key for the next area reaches "Trust Project…" between
/// the toolbar and the side bars, both ways round; Return there only opens the question.
#[gpui::test]
fn the_next_area_reaches_trust_project_and_return_only_asks(cx: &mut TestAppContext) {
    use ferris_idea_workbench::Area::{self, *};
    ferris_idea_core::trust::enforce();
    let dir = scratch("areas", cx);
    let (bench, cx) = open_window(&dir, false, cx);
    let file = dir.join("project/.ferris-idea/run.toml");
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    cx.run_until_parked();
    let step = |cx: &mut VisualTestContext, key: &str| -> Option<Area> {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        bench.update_in(cx, |b, window, cx| b.focused_area(window, cx))
    };
    let round = |cx: &mut VisualTestContext, key: &str| {
        let mut seen = Vec::new();
        while seen.last() != Some(&Editor) && seen.len() < 20 {
            seen.push(step(cx, key).expect("an area has the focus"));
        }
        seen
    };
    let forward = round(cx, "alt-f6");
    assert_eq!(forward[..5], [Status, Header, SafeMode, LeftBar, RightBar]);
    let mut back: Vec<Area> = forward[..forward.len() - 1].iter().rev().copied().collect();
    back.push(Editor);
    assert_eq!(round(cx, "alt-shift-f6"), back);

    assert_eq!(step(cx, "alt-f6 alt-f6 alt-f6"), Some(SafeMode));
    assert!(!cx.has_pending_prompt());
    // The toolkit presses the focused button when the key is released.
    cx.simulate_keystrokes("enter");
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
    let (message, _) = cx.pending_prompt().expect("the question");
    assert!(message.contains("rust"), "{message}");
    let safe = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.safe_mode());
    assert!(safe(cx), "Return decides nothing");
    cx.simulate_prompt_answer("Stay in Safe Mode");
    cx.run_until_parked();
    assert!(safe(cx));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0278 AK-16 (behaviour 7a): Trust Project… in File and Find Action asks the trust question;
/// asking trusts nothing, and an external client cannot run it.
#[gpui::test]
fn trust_project_is_an_action_that_only_asks(cx: &mut TestAppContext) {
    ferris_idea_core::trust::enforce();
    let dir = scratch("action", cx);
    let (bench, cx) = open_window(&dir, false, cx);
    assert!(!cx.has_pending_prompt());
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("TrustProject", window, cx)
    });
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "the question is asked");
    assert!(bench.read_with(cx, |b, _| b.safe_mode()));
    cx.simulate_prompt_answer("Stay in Safe Mode");
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.safe_mode()));
    assert_eq!(
        ferris_idea_ui::menus::menu_title("TrustProject"),
        Some(("Trust Project…", "File"))
    );
    assert!(ferris_idea_languages::everywhere::UNBOUND_ACTIONS.contains(&"TrustProject"));
    assert!(ferris_idea_uidriver::command::invokable("TrustProject").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn an_untrusted_folder_runs_nothing_on_both_paths(cx: &mut TestAppContext) {
    ferris_idea_core::trust::enforce();
    cx.executor().allow_parking();
    let mut seen = Vec::new();
    let mut dirs = Vec::new();
    for (tag, in_process) in [("local", false), ("store", true)] {
        let dir = scratch(tag, cx);
        let (bench, vcx) = open_window(&dir, in_process, cx);
        seen.push(script(&bench, vcx));
        dirs.push(dir);
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(
        seen[0],
        vec![
            "safe mode: true".to_owned(),
            "status: Cannot start hello: Safe mode: this project is not trusted, so nothing in it runs"
                .to_owned(),
            "ran: false".to_owned(),
        ]
    );
    for dir in &dirs {
        let shown = dir.join("project").display().to_string();
        if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
            let _ = live.close(ferris_idea_remote::Unsaved::Discard);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// SPEC-0094 AK-23 (v11, behaviour 9): Don't Open in the only window has the Welcome window there
/// before that window goes.
#[gpui::test]
fn dont_open_never_leaves_the_program_without_a_window(cx: &mut TestAppContext) {
    use ferris_idea_workbench::project_windows::{OnLastProjectClosed, RecentProjectsFile};
    ferris_idea_core::trust::enforce();
    cx.executor().allow_parking();
    let dir = scratch("dont-open", cx);
    let without_window = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = without_window.clone();
    let _closed = cx.update(|cx| {
        cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
        cx.set_global(ferris_idea_workbench::welcome_view::WelcomePluginsDir(
            dir.join("plugins"),
        ));
        cx.set_global(OnLastProjectClosed(std::rc::Rc::new(
            ferris_idea_workbench::welcome_view::show,
        )));
        cx.on_window_closed(move |cx, _| seen.set(seen.get() || cx.windows().is_empty()))
    });
    let (bench, cx) = open_window(&dir, true, cx);
    bench.update_in(cx, |b, window, cx| b.ask_trust(true, window, cx));
    drop(bench);
    cx.simulate_prompt_answer("Don’t Open");
    cx.run_until_parked();
    let welcome = cx
        .cx
        .update(|cx| ferris_idea_workbench::welcome_view::welcome_window(cx));
    assert!(welcome.is_some());
    assert!(!without_window.get());
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0061 v27 AK-47: a run refused in safe mode has "Trust Project…" as its button. The key opens
/// the trust question and nothing else; the refused run does not start afterwards.
#[gpui::test]
fn the_button_of_a_refused_run_only_asks(cx: &mut TestAppContext) {
    use ferris_idea_uidriver::Reserved;
    use ferris_idea_workbench::semantics;
    ferris_idea_core::trust::enforce();
    let dir = scratch("answer", cx);
    let (bench, cx) = open_window(&dir, false, cx);
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let refuse = |cx: &mut VisualTestContext| {
        bench.update(cx, |b, cx| b.select_run_configuration("hello", cx));
        bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let answer = bench.read_with(cx, |b, _| b.status_answer()).unwrap();
        assert!(
            answer
                .text
                .starts_with("Not started: this project is in safe mode")
        );
        let button = answer.button.expect("a button");
        assert_eq!(
            (&*button.label, &*button.action),
            ("Trust Project…", "TrustProject")
        );
    };
    refuse(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let button = tree.iter().find(|n| n.test_id() == Some("answer-button"));
        assert_eq!(button.unwrap().reserved, Some(Reserved::Trust));
    });
    assert!(!cx.has_pending_prompt());
    cx.simulate_keystrokes("cmd-alt-a");
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "the question is asked");
    let safe = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.safe_mode());
    assert!(safe(cx), "asking trusts nothing");
    cx.simulate_prompt_answer("Stay in Safe Mode");
    cx.run_until_parked();
    assert!(safe(cx));
    let running = bench.read_with(cx, |b, cx| {
        b.run_view()
            .and_then(|v| v.read(cx).selected_output().map(|(_, t)| t))
            .is_some_and(|t| t.contains("parity"))
    });
    assert!(!running, "the refused run does not start");
    for action in ["FerrisIDEA.PressAnswer", "TrustProject"] {
        assert!(ferris_idea_uidriver::command::invokable(action).is_err());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
