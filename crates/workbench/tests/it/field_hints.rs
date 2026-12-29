//! `SPEC-0061` v34 behaviour 83 (AK-60): the hint of an empty field starts where its caret stands, in
//! a window of the test harness.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::everywhere_model::Filter;
use ferris_idea_workbench::{EditorView, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext};

use crate::db_refactor_retest::{until, window};
use crate::undo_redo::git;

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// The hint, given as its selector, is where the caret of `field` is, and goes with a blank.
#[track_caller]
fn at_the_caret(cx: &mut VisualTestContext, field: &Entity<EditorView>, hint: &'static str) {
    field.update(cx, |f, cx| f.set_text("", cx));
    draw(cx);
    let shown = cx.debug_bounds(hint).unwrap_or_else(|| panic!("no {hint}"));
    let (caret, _) = field.read_with(cx, |f, _| f.caret_spot(0)).expect(hint);
    let [left, top, high] = [shown.origin.x, shown.origin.y, shown.size.height].map(f32::from);
    assert_eq!(
        [left, top, high],
        [caret.x, caret.top, caret.bottom - caret.top],
        "{hint}"
    );
    field.update(cx, |f, cx| f.set_text(" ", cx));
    draw(cx);
    assert!(cx.debug_bounds(hint).is_none(), "{hint} beside a blank");
    field.update(cx, |f, cx| f.set_text("", cx));
}

fn act(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    draw(cx);
}

#[gpui::test]
fn the_caret_stands_before_the_hint(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("ferris-field-hints-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    assert!(git(&root, &["init", "-q"]));
    ferris_idea_core::trust::trust_for_process(&root);
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| b.open(&root.join("a.txt"), window, cx));

    for (id, tab, hint) in [
        (
            "SearchEverywhere",
            Filter::All,
            "field-hint Name, Name:line, *part or package.Name",
        ),
        (
            "TextSearchAction",
            Filter::Text,
            "field-hint Text in project files",
        ),
        (
            "GotoUrlAction",
            Filter::Endpoints,
            "field-hint Path, handler, or a method and a path: GET /users",
        ),
    ] {
        act(&bench, cx, id);
        let popup = bench.read_with(cx, |b, _| b.everywhere()).unwrap();
        assert_eq!(popup.read_with(cx, |v, _| v.filter()), tab);
        let field = popup.read_with(cx, |v, _| v.query_field());
        at_the_caret(cx, &field, hint);
    }
    cx.simulate_keystrokes("escape");

    act(&bench, cx, "Find");
    let field = bench.read_with(cx, |b, _| b.find_field()).unwrap();
    let hint = "field-hint Search";
    at_the_caret(cx, &field, hint);

    act(&bench, cx, "FindInPath");
    let view = bench.read_with(cx, |b, _| b.find_in_files()).unwrap();
    let [query, mask] = view.read_with(cx, |v, _| v.text_fields());
    at_the_caret(
        cx,
        &query,
        "field-hint Text to find in all files of the project",
    );
    at_the_caret(cx, &mask, "field-hint Files, e.g. *.cpp");

    act(&bench, cx, "ActivateCommitToolWindow");
    until(cx, "the Commit window", |cx| {
        bench.read_with(cx, |b, _| b.commit_view().is_some())
    });
    let commit = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
    let message = commit.read_with(cx, |v, _| v.message_field());
    at_the_caret(cx, &message, "field-hint Commit message");
    commit.update(cx, |v, cx| v.press("options", cx));
    let author = commit.read_with(cx, |v, _| v.author_field());
    at_the_caret(cx, &author, "field-hint Name <email>");
    let _ = std::fs::remove_dir_all(&root);
}
