//! `SPEC-0088` AK-11 (behaviour 14): after a run the reason of a failed test stands behind the line that
//! declares it and its mark in the gutter says so; no line moves; the note goes once the test passes.

#![cfg(target_os = "macos")]

use std::path::Path;

use ferris_idea_uidriver::tree::Rect;
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::ai_assistant_handtests::until;
use super::twelfth_package_keymap::{keys, open, window, workspace};

const RUN: &str = r#"[[run]]
name = "unit"
kind = "test"
report = "junit"
command = ["cat", "report.xml"]
"#;

const TESTS: &str = "def test_adds():\n    assert 1 + 1 == 2\n\n\ndef test_divides():\n    assert 4 / 2 == 3\n\n\ndef test_last():\n    pass\n";

fn report(root: &Path, divides: &str) {
    let text = format!(
        "<testsuites><testsuite name=\"pytest\"><testcase classname=\"tests.test_calc\" name=\"test_adds\"/><testcase classname=\"tests.test_calc\" name=\"test_divides\">{divides}</testcase></testsuite></testsuites>"
    );
    std::fs::write(root.join("report.xml"), text).unwrap();
}

fn run(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
}

/// The notes of the open file: line and text.
fn notes(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<(usize, String)> {
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.read_with(cx, |e, _| {
        e.line_notes()
            .iter()
            .map(|(_, n)| (n.line, n.text.clone()))
            .collect()
    })
}

/// Name and place of the gutter mark `id`.
fn mark(id: &str, cx: &mut VisualTestContext) -> Option<(String, Rect)> {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        Some((n.name()?.to_owned(), n.visible_bounds?))
    })
}

#[gpui::test]
fn a_failed_test_marks_its_line_until_it_passes(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = workspace(
        "test-notes",
        &[
            ("tests/test_calc.py", TESTS),
            (".ferris-idea/run.toml", RUN),
            ("report.xml", ""),
        ],
    );
    ferris_idea_core::trust::trust_for_process(&root);
    let (bench, cx) = window(&root, cx);
    open(&bench, cx, &root.join("tests/test_calc.py"));
    until(cx, 20, "the tests have marks", |cx| {
        mark("gutter-run-9", cx).is_some()
    });
    let before = mark("gutter-run-9", cx).unwrap();
    assert_eq!(mark("gutter-run-5", cx).unwrap().0, "Run or debug, line 5");

    report(&root, "<failure message=\"assert 2.0 == 3&#10; + more\"/>");
    run(&bench, cx);
    until(cx, 30, "the failure stands behind its line", |cx| {
        !notes(&bench, cx).is_empty()
    });
    let said = (4, "✖ Failed: assert 2.0 == 3".to_owned());
    assert_eq!(notes(&bench, cx), std::slice::from_ref(&said));
    assert_eq!(
        mark("gutter-run-5", cx).unwrap().0,
        "Run or debug, line 5: failed in the last run"
    );
    assert_eq!(mark("gutter-run-9", cx).unwrap(), before, "no line moves");

    // A line typed above moves the note with its test.
    open(&bench, cx, &root.join("tests/test_calc.py"));
    keys(cx, "enter");
    until(cx, 20, "the mark moves", |cx| {
        mark("gutter-run-6", cx).is_some_and(|(name, _)| name.ends_with("failed in the last run"))
    });
    assert_eq!(notes(&bench, cx), [(5, said.1)]);

    // A run that leaves it out keeps the note, one in which it passes takes it away.
    report(&root, "<skipped/>");
    run(&bench, cx);
    until(cx, 30, "the second run is over", |cx| {
        bench.read_with(cx, |b, cx| {
            b.run_view()
                .and_then(|v| v.read(cx).test_results())
                .is_some_and(|t| t.summary.contains("ignored"))
        })
    });
    mark("gutter-run-6", cx);
    assert_eq!(notes(&bench, cx).len(), 1, "skipped");
    report(&root, "");
    run(&bench, cx);
    until(cx, 30, "the note goes", |cx| notes(&bench, cx).is_empty());
    assert_eq!(mark("gutter-run-6", cx).unwrap().0, "Run or debug, line 6");
    let _ = std::fs::remove_dir_all(&root);
}
