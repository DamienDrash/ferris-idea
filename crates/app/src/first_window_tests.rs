//! `SPEC-0317` v27 AK-51 and AK-52: the first window of a start, opened by the start-up work
//! `ferris-idea launch` and `ferris-idea ui` run, in a window of GPUI's test platform: it serves its
//! project itself, so *Pair a Device…* reaches its set-up, and a project that does not open is named
//! in the Welcome window. In a process of its own with a home and a settings folder of the test's.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_workbench::pair_device_model::Step;
use ferris_idea_workbench::{WorkbenchView, project_windows, welcome_view};
use gpui::{Entity, TestAppContext, VisualTestContext};

use crate::workbench::{before_the_application, run_started, with_startup_animation};

const CHILD: &str = "FERRIS_IDEA_TEST_FIRST_WINDOW";

/// Runs the test `child` of this file alone in a process whose home is a new folder.
fn in_a_home_of_its_own(child: &str, prepare: impl FnOnce(&Path)) {
    let home = std::env::temp_dir().join(format!("ferris-idea-{child}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::create_dir_all(home.join("greeter")).unwrap();
    let home = home.canonicalize().unwrap();
    std::fs::write(home.join("greeter/greet.txt"), "hello\n").unwrap();
    prepare(&home);
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("first_window_tests::{child}"),
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, &home)
        .env("HOME", &home)
        .env("FERRIS_IDEA_CONFIG_DIR", home.join("config"))
        .env("FERRIS_IDEA_KEY_FILE", "1")
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
        .env_remove("FERRIS_IDEA_UI_BACKGROUND")
        .output()
        .unwrap();
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&home);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("child done"), "the child ran: {said}");
}

/// What `launch` does once it knows its folder, inside the test's application.
fn start(root: &Path, file: Option<PathBuf>, cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    before_the_application(false);
    let root = root.to_path_buf();
    cx.update(|cx| {
        with_startup_animation(
            false,
            move |cx| run_started(Some(root), file, false, cx),
            cx,
        );
    });
}

fn wait_for(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(cx) {
        assert!(Instant::now() < end, "timed out waiting until {what}");
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_first_window_serves_its_project_and_can_pair_a_device() {
    in_a_home_of_its_own("pairing_child", |_| {});
}

#[gpui::test]
fn pairing_child(cx: &mut TestAppContext) {
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    let file = root.join("greet.txt");
    start(&root, Some(file.clone()), cx);

    let benches = cx.update(|cx| project_windows::workbenches(cx));
    assert_eq!(benches.len(), 1, "one project window");
    let bench: Entity<WorkbenchView> = benches[0].clone();
    let window = cx
        .update(|cx| project_windows::project_window(&root, cx))
        .expect("the window is the folder's project window");
    let recent = std::fs::read_to_string(home.join("config/recent-projects")).unwrap();
    assert_eq!(recent.lines().next(), root.to_str(), "the recent projects");
    let vcx = VisualTestContext::from_window(window, cx).into_mut();

    // The project is not trusted: the question is asked at once (SPEC-0278 behaviour 1).
    vcx.run_until_parked();
    assert!(vcx.has_pending_prompt(), "the trust question");
    assert!(bench.read_with(vcx, |b, _| b.safe_mode()));
    vcx.simulate_prompt_answer("Trust Project");
    wait_for(vcx, "the project is trusted", |cx| {
        !bench.read_with(cx, |b, _| b.safe_mode())
    });

    // The file the start named is in the active tab (SPEC-0094 v7 behaviour 19).
    wait_for(vcx, "the file is open", |cx| {
        bench.read_with(cx, |b, _| b.active_file()) == Some(file.clone())
    });
    // Paths are shown as before, with `~`.
    assert_eq!(
        bench.read_with(vcx, |b, _| b.tree_root_label()),
        "~/greeter"
    );

    bench.update_in(vcx, |b, window, cx| {
        b.menu_action("Remote.PairDevice", window, cx);
    });
    vcx.run_until_parked();
    let step = bench.read_with(vcx, |b, _| b.pair_dialog_model().map(|m| m.step.clone()));
    assert_eq!(step, Some(Step::Setup), "the pairing dialog's set-up");

    let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    println!("child done");
}

/// `SPEC-0319` behaviour 46: the first window reads its files through its own backend, so `open_file`
/// answers when the file is there, with the tab and the caret, and says why when it is not opened.
#[test]
fn open_file_answers_once_the_first_window_shows_the_file() {
    in_a_home_of_its_own("open_file_child", |home| {
        std::fs::write(
            home.join("config/settings.toml"),
            "[ui.driver]\nexternal = true\n",
        )
        .unwrap();
        std::fs::write(home.join("greeter/picture.bin"), [0_u8, 159, 146, 150, 0]).unwrap();
    });
}

/// One `open_file` of an external client, as the window's MCP server passes it on.
fn open_file(
    root: &Path,
    path: &str,
    cx: &mut VisualTestContext,
) -> Result<serde_json::Value, String> {
    use ferris_idea_mcp::window::{UiCall, UiCallKind};
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    let call = UiCall {
        workspace: root.to_path_buf(),
        window: None,
        kind: UiCallKind::Command {
            command: ferris_idea_uidriver::UiCommand::OpenFile {
                path: path.to_owned(),
                line: Some(2),
                column: Some(3),
            },
            actor: ferris_idea_uidriver::Actor::External {
                client: "claude-code".to_owned(),
                session: "s1".to_owned(),
            },
            grants: ferris_idea_uidriver::Grants::of(&["ui"]),
        },
    };
    // From the application, as the server does: not while the window itself is updated.
    cx.cx.update(|cx| crate::ui_driver::handle(call, reply, cx));
    let mut got = None;
    wait_for(cx, "open_file answers", |_| {
        got = answer.try_recv().ok();
        got.is_some()
    });
    got.unwrap().result.map_err(|e| e.message)
}

#[gpui::test]
fn open_file_child(cx: &mut TestAppContext) {
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    std::fs::write(root.join("greet.txt"), "hello\nworld\n").unwrap();
    start(&root, None, cx);
    let window = cx
        .update(|cx| project_windows::project_window(&root, cx))
        .expect("the project window");
    let bench = cx.update(|cx| project_windows::workbenches(cx))[0].clone();
    let vcx = VisualTestContext::from_window(window, cx).into_mut();
    vcx.run_until_parked();
    vcx.simulate_prompt_answer("Trust Project");
    wait_for(vcx, "the project is trusted", |cx| {
        !bench.read_with(cx, |b, _| b.safe_mode())
    });

    let file = root.join("greet.txt");
    let shown = serde_json::json!({"opened": file, "active": file, "caret": [2, 3]});
    assert_eq!(open_file(&root, "greet.txt", vcx).unwrap(), shown);
    // Open already: the same answer.
    assert_eq!(open_file(&root, "greet.txt", vcx).unwrap(), shown);
    // Not text: an error with the reason, not a success without a tab.
    let why = open_file(&root, "picture.bin", vcx).unwrap_err();
    assert!(
        why.contains("not opened") && why.contains("picture.bin"),
        "{why}"
    );
    assert_eq!(bench.read_with(vcx, |b, _| b.active_file()), Some(file));

    let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    println!("child done");
}

#[test]
fn a_first_project_that_does_not_open_is_named_in_the_welcome_window() {
    in_a_home_of_its_own("failing_child", |home| {
        // The backend's state folder cannot be made: a file has its name.
        std::fs::write(home.join("config/remote"), "in the way").unwrap();
    });
}

#[gpui::test]
fn failing_child(cx: &mut TestAppContext) {
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    start(&root, None, cx);
    cx.run_until_parked();
    assert!(
        cx.update(|cx| project_windows::workbenches(cx)).is_empty(),
        "no project window of another kind"
    );
    let welcome = cx
        .update(|cx| welcome_view::welcome_window(cx))
        .expect("the Welcome window");
    let note = welcome
        .read_with(cx, |view, _| view.note().map(str::to_owned))
        .unwrap()
        .unwrap_or_default();
    assert!(note.contains(root.to_str().unwrap()), "{note}");
    println!("child done");
}
