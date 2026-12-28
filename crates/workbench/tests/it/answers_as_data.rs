//! The kind of an answer in the status bar is data (`SPEC-0070` v15 AK-14, `SPEC-0061` v24 AK-44):
//! the Notifications log, which the MCP tool `notifications` reads, gives the kind the workbench
//! said, whatever names and language the sentence has. Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_core::notifications::NotificationRegistry;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::status_note_model::StatusAnswer;
use gpui::{Entity, TestAppContext, VisualTestContext, px};

use super::chords_in_text_inputs::workspace;

fn window(
    root: &Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

/// The newest entry of the log as the MCP tool gives it: its text and its kind.
fn newest(root: &Path, cx: &mut VisualTestContext) -> (String, &'static str) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let all = NotificationRegistry::global().list(root);
    let first = all.into_iter().next().expect("an answer is listed");
    (first.text, first.kind.name())
}

/// SPEC-0070 AK-14: a branch named after an error is checked out, which is an outcome.
#[gpui::test]
fn a_checked_out_branch_is_an_outcome_whatever_its_name(cx: &mut TestAppContext) {
    let Some(root) = workspace("answers-branch") else {
        return;
    };
    let made = std::process::Command::new("git")
        .args(["branch", "error-page"])
        .current_dir(&root)
        .status();
    assert!(made.unwrap().success());
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.checkout_from_log("error-page".into(), window, cx)
    });
    assert_eq!(
        newest(&root, cx),
        ("Checked out error-page".into(), "info"),
        "from the Git log"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0070 AK-14: Run without a configuration did not happen; the user's own Cancel before a
/// start is an outcome, whatever the configuration is called.
#[gpui::test]
fn a_refused_run_is_a_failure_and_a_cancelled_one_is_not(cx: &mut TestAppContext) {
    let root = folder("run");
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    let (text, kind) = newest(&root, cx);
    assert!(text.starts_with("No run configurations"), "{text}");
    assert_eq!(kind, "error");

    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"error-server\"\ncommand = [\"sleep\", \"30\"]\n",
    )
    .unwrap();
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    bench.update_in(cx, |b, window, cx| {
        assert!(b.drawn_question().is_some(), "it runs already: asked");
        b.answer_drawn_question(1, window, cx);
    });
    assert_eq!(
        newest(&root, cx),
        ("Not started: error-server keeps running".into(), "info")
    );
    bench.update_in(cx, |b, window, cx| b.menu_action("Stop", window, cx));
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0061 AK-44: the log gives the kind of the answer in German too; the same words as a plain
/// sentence later are judged by themselves again.
#[gpui::test]
fn the_log_gives_the_kind_of_a_german_answer(cx: &mut TestAppContext) {
    let root = folder("german");
    let (bench, cx) = window(&root, cx);
    let refused = "Nicht gestartet: a.js wurde nicht gespeichert";
    for (answer, kind) in [
        (StatusAnswer::failure(refused), "error"),
        (
            StatusAnswer::outcome("Zweig error-page ausgecheckt"),
            "info",
        ),
    ] {
        bench.update(cx, |b, cx| b.set_answer(answer.clone(), cx));
        assert_eq!(newest(&root, cx), (answer.text.clone(), kind));
        assert_eq!(bench.read_with(cx, |b, _| b.status_answer()), Some(answer));
    }
    bench.update(cx, |b, cx| b.hold_status(refused.into(), cx));
    assert_eq!(newest(&root, cx), (refused.into(), "info"));
    let _ = std::fs::remove_dir_all(&root);
}

fn folder(tag: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("ferris-idea-answers-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}
