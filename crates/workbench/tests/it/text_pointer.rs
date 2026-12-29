//! `SPEC-0061` v32 behaviour 80 (AK-57): the mouse pointer over text, in a window of the test harness
//! with a moving mouse. What is said to the toolkit is read back; the system's pointer is not.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::{EditorView, WorkbenchView, hit_targets, text_pointer};
use gpui::{
    Bounds, CursorStyle, Entity, EntityInputHandler, Modifiers, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

const TEXT: &str =
    "fn main() {\n    let first = 1;\n    second(first);\n}\n\nfn second(n: i32) {}\n";

fn window(
    tag: &str,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = std::env::temp_dir().join(format!("ferris-pointer-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.rs"), TEXT).unwrap();
    let root = root.canonicalize().unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    hit_targets::enable();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("main.rs"), window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    (bench, cx)
}

/// The pointer at `at`, with `held` down.
fn at(cx: &mut VisualTestContext, at: Point<Pixels>, held: Modifiers) -> Option<CursorStyle> {
    cx.simulate_mouse_move(at, None, held);
    cx.run_until_parked();
    cx.update(|window, _| text_pointer::shown(window))
}

/// The middle of the first character of `word` in the editor.
fn word(editor: &Entity<EditorView>, cx: &mut VisualTestContext, word: &str) -> Point<Pixels> {
    let from = TEXT.find(word).unwrap();
    let b = editor.update_in(cx, |e, window, cx| {
        let all = e.painted_bounds();
        e.bounds_for_range(from..from + 1, all, window, cx).unwrap()
    });
    point(b.origin.x + px(3.), b.origin.y + b.size.height / 2.)
}

fn middle(b: Bounds<Pixels>) -> Point<Pixels> {
    b.center()
}

#[gpui::test]
fn the_editor_has_the_text_pointer_over_text_only(cx: &mut TestAppContext) {
    let (bench, cx) = window("editor", cx);
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    let none = Modifiers::none();
    let beam = Some(CursorStyle::IBeam);
    let name = word(&editor, cx, "second(first)");
    assert_eq!(at(cx, name, none), beam);
    let all = editor.read_with(cx, |e, _| e.painted_bounds());
    // Below the last line too; not in the gutter.
    let below = point(middle(all).x, all.bottom() - px(20.));
    assert_eq!(at(cx, below, none), beam);
    let gutter = point(all.origin.x + px(5.), name.y);
    assert!(editor.read_with(cx, |e, _| e.in_gutter(gutter)));
    assert_eq!(at(cx, gutter, none), None);

    // A name with the modifier of a jump held; a keyword, a number and the gap beside are none.
    let jump = cx.update(|_, cx| Modifiers::secondary_key(cx));
    let hand = Some(CursorStyle::PointingHand);
    assert_eq!(at(cx, name, jump), hand);
    assert_eq!(at(cx, name, Modifiers::shift()), beam);
    let let_ = word(&editor, cx, "let first");
    assert_eq!(at(cx, let_, jump), beam);
    let one = word(&editor, cx, "1;");
    assert_eq!(at(cx, one, jump), beam);
    assert_eq!(at(cx, below, jump), beam);
    // Pressed and let go without a move of the mouse.
    assert_eq!(at(cx, name, none), beam);
    cx.simulate_modifiers_change(jump);
    cx.run_until_parked();
    assert_eq!(cx.update(|w, _| text_pointer::shown(w)), hand);
    cx.simulate_modifiers_change(none);
    cx.run_until_parked();
    assert_eq!(cx.update(|w, _| text_pointer::shown(w)), beam);

    // The text of a folded line keeps it, its marker is no text.
    editor.update(cx, |e, cx| {
        e.run_action("CollapseAllRegions", cx);
    });
    cx.run_until_parked();
    let folded = editor.read_with(cx, |e, _| e.painted_placeholders().to_vec());
    assert!(!folded.is_empty(), "main is folded");
    let start = word(&editor, cx, "main");
    assert_eq!(at(cx, start, none), beam);
    let brace = word(&editor, cx, "{\n    let");
    let marker = point(brace.x + px(22.), brace.y);
    assert_eq!(at(cx, marker, none), Some(CursorStyle::Arrow));
}

#[gpui::test]
fn fields_the_commit_message_and_the_terminal_have_it_too(cx: &mut TestAppContext) {
    let (bench, cx) = window("fields", cx);
    let none = Modifiers::none();
    let beam = Some(CursorStyle::IBeam);

    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateCommitToolWindow", window, cx);
    });
    cx.run_until_parked();
    let commit = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
    let message = commit.read_with(cx, |v, _| v.message_field());
    let b = message.read_with(cx, |e, _| e.painted_bounds());
    assert_eq!(at(cx, middle(b), none), beam);

    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateTerminalToolWindow", window, cx);
    });
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.terminal()).is_some());
    let place = point(px(700.), px(780.));
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    let above = editor.read_with(cx, |e, _| e.painted_bounds());
    assert!(!above.contains(&place), "the terminal is there");
    assert_eq!(at(cx, place, none), beam);
}
