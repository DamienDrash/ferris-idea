//! Editing a cell of the data editor's grid (SPEC-0107 v3 behaviours 2 and 7): the field is drawn in
//! the cell with its text and caret, typing replaces the old value, and everything works with the
//! mouse alone and with the keyboard alone. Found by a usability run on 2026-12-26: 12 typed over 3
//! became 312 and nothing of it was to be seen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::{ServicesView, WorkbenchView, hit_targets};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

use crate::db_refactor_retest::{sqlite, until, window};
use crate::sql_beta_handtests::{click, click_tree_row, double_click, rect, services, workspace};

/// The data editor of `m56_hand` (`id`, `n = id % 7`: two narrow number columns), opened with F4.
fn data_editor(
    tag: &str,
    cx: &mut TestAppContext,
) -> Option<(
    PathBuf,
    Entity<ServicesView>,
    Entity<WorkbenchView>,
    &'static mut VisualTestContext,
)> {
    let Some(root) = workspace(tag, "select 1;\n") else {
        eprintln!("skipped: no sqlite3 program");
        return None;
    };
    hit_targets::enable();
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| b.toggle_database(window, cx));
    cx.run_until_parked();
    click_tree_row(&bench, cx, "m56_hand");
    cx.simulate_keystrokes("f4");
    until(cx, "the data editor loads", |cx| {
        bench.read_with(cx, |b, cx| {
            b.services_view()
                .is_some_and(|v| v.read(cx).table_state().is_some_and(|s| !s.3))
        })
    });
    let view = services(&bench, cx);
    Some((root, view, bench, cx))
}

/// The field is drawn over the cell `name`, a whole line high, and its caret lies inside the cell.
fn caret_is_seen(view: &Entity<ServicesView>, cx: &mut VisualTestContext, name: &str) {
    let cell = rect(cx, name);
    let (field, caret) = view.read_with(cx, |v, cx| {
        let f = v.cell_field().read(cx);
        let at = f.state.carets.primary().head;
        (f.painted_size(), f.point_below(at))
    });
    assert!(field.0 > 8. && field.1 >= 16., "the field is {field:?}");
    let caret = caret.expect("the caret's line is drawn");
    assert!(
        caret.x >= px(cell.x) && caret.x <= px(cell.x + cell.w),
        "the caret at {caret:?} is outside the cell {cell:?}"
    );
    assert!(
        caret.y > px(cell.y + 12.) && caret.y <= px(cell.y + cell.h + 4.),
        "the line ending at {caret:?} is outside the cell {cell:?}"
    );
}

fn typed(view: &Entity<ServicesView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| v.cell_field().read(cx).state.buffer.text())
}

fn text(view: &Entity<ServicesView>, cx: &mut VisualTestContext, row: usize) -> Option<String> {
    view.read_with(cx, |v, _| v.cell_text_at(row, 1))
}

fn changes(view: &Entity<ServicesView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |v, _| v.shown_edits().map_or(0, |e| e.count()))
}

/// AK-5: a double click shows the old value selected; typing replaces it; Escape drops it, a click
/// into the field places the caret, a click on another cell or on Submit keeps what was typed.
#[gpui::test]
fn ak5_a_cell_is_edited_with_the_mouse(cx: &mut TestAppContext) {
    let Some((root, view, _bench, cx)) = data_editor("cell-mouse", cx) else {
        return;
    };
    double_click(cx, "services-cell-2-1");
    caret_is_seen(&view, cx, "services-cell-2-1");
    assert_eq!(typed(&view, cx), "3", "the old value is there");
    assert!(view.read_with(cx, |v, cx| v.cell_field().read(cx).has_selection()));
    cx.simulate_input("12");
    caret_is_seen(&view, cx, "services-cell-2-1");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx, 2).as_deref(), Some("12"), "not 312");

    double_click(cx, "services-cell-2-1");
    cx.simulate_input("77");
    cx.simulate_keystrokes("escape");
    assert_eq!(text(&view, cx, 2).as_deref(), Some("12"));

    // A click into the field leaves the selection and keeps the cell open.
    double_click(cx, "services-cell-2-1");
    click(cx, "services-cell-2-1");
    assert!(view.read_with(cx, |v, _| v.editing()), "still edited");
    assert!(!view.read_with(cx, |v, cx| v.cell_field().read(cx).has_selection()));
    cx.simulate_keystrokes("end");
    cx.simulate_input("5");

    // A click on another cell keeps the typed text; an untouched cell stays unchanged.
    click(cx, "services-cell-4-1");
    assert_eq!(text(&view, cx, 2).as_deref(), Some("125"));
    double_click(cx, "services-cell-4-1");
    click(cx, "services-cell-5-1");
    assert_eq!(changes(&view, cx), 1);

    // Submit takes the text of the open cell along.
    double_click(cx, "services-cell-5-1");
    cx.simulate_input("40");
    click(cx, "services-submit");
    until(cx, "the changes are written", |_| {
        sqlite(
            &root.join("shop.db"),
            "select n from m56_hand where id in (3, 6)",
        )
        .trim()
            == "125\n40"
    });
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-6: the arrows reach a cell; typing starts with an empty field, F2 puts the caret behind the old
/// value, Enter selects it; ⌘↩ submits. A long text in the narrow column keeps its caret in view.
#[gpui::test]
fn ak6_a_cell_is_edited_with_the_keyboard(cx: &mut TestAppContext) {
    let Some((root, view, _bench, cx)) = data_editor("cell-keys", cx) else {
        return;
    };
    cx.simulate_keystrokes("down down right");
    cx.simulate_input("12");
    assert!(view.read_with(cx, |v, _| v.editing()), "typing edits");
    caret_is_seen(&view, cx, "services-cell-2-1");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx, 2).as_deref(), Some("12"));

    cx.simulate_keystrokes("f2");
    cx.simulate_input("4");
    cx.simulate_keystrokes("enter down enter");
    cx.simulate_input("8");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx, 2).as_deref(), Some("124"));
    assert_eq!(text(&view, cx, 3).as_deref(), Some("8"));

    cx.simulate_keystrokes("enter");
    cx.simulate_input(&"1234567890".repeat(9));
    caret_is_seen(&view, cx, "services-cell-3-1");
    cx.simulate_keystrokes("home");
    caret_is_seen(&view, cx, "services-cell-3-1");
    cx.simulate_keystrokes("escape");
    assert_eq!(text(&view, cx, 3).as_deref(), Some("8"));

    cx.simulate_keystrokes("cmd-enter");
    until(cx, "the changes are written", |_| {
        sqlite(
            &root.join("shop.db"),
            "select n from m56_hand where id in (3, 4)",
        )
        .trim()
            == "124\n8"
    });
    let _ = std::fs::remove_dir_all(&root);
}
