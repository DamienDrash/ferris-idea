//! `SPEC-0067` v18 behaviours 4 and 27 (AK-18): one click on a result opens it, the rest of a double
//! click reaches nothing below, and the line under the list says beforehand what Return does.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::semantics::{self, Consumer};
use ferris_idea_workbench::{EverywhereView, WorkbenchView};
use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

use crate::db_refactor_retest::window;
use crate::everywhere_described::{act, ask, draw, row, said};

type Bench = Entity<WorkbenchView>;

/// A project whose file has text under every place of the popup, and the popup over it.
fn open<'a>(tag: &str, cx: &'a mut TestAppContext) -> (PathBuf, Bench, &'a mut VisualTestContext) {
    let root = std::env::temp_dir().join(format!("ferris-one-click-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    let line = format!("{}\n", "word ".repeat(60));
    let text = format!("{}wombat here\n{}", line.repeat(4), line.repeat(80));
    std::fs::write(root.join("quokka.txt"), text).unwrap();
    semantics::set_consumer(Consumer::SelfTest, true);
    let (bench, cx) = window(&root, cx);
    (root, bench, cx)
}

fn popup(bench: &Bench, cx: &mut VisualTestContext) -> Option<Entity<EverywhereView>> {
    bench.read_with(cx, |b, _| b.everywhere())
}

/// Search for `query` on the tab of `action`.
fn search(bench: &Bench, cx: &mut VisualTestContext, action: &str, query: &str) {
    act(bench, cx, action);
    let popup = popup(bench, cx).unwrap();
    ask(&popup, cx, query);
}

fn middle(cx: &mut VisualTestContext, id: &str) -> Point<Pixels> {
    let (x, y) = said(cx)[id].visible_bounds.unwrap().centre();
    point(px(x), px(y))
}

/// Press number `count` of a click at `position`, as the system counts them.
fn press(cx: &mut VisualTestContext, position: Point<Pixels>, count: usize) {
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: count,
    });
    draw(cx);
}

/// Where the hit starts in the file: after four lines of 301 characters.
const HIT: usize = 4 * 301;

/// The caret, and whether something is selected.
fn caret(bench: &Bench, cx: &mut VisualTestContext) -> (usize, bool) {
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity());
    editor
        .expect("a file is open")
        .read_with(cx, |e, _| (e.caret(), e.selection_range().is_some()))
}

fn will(cx: &mut VisualTestContext) -> String {
    let all = said(cx);
    let line = &all["ew-will"];
    assert_eq!(line.live(), Some("polite"), "spoken when it changes");
    line.raw_value().unwrap().to_owned()
}

#[gpui::test]
fn one_click_opens_and_the_second_reaches_nothing(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("mouse", cx);
    for clicks in 1..=3 {
        search(&bench, cx, "TextSearchAction", "wombat");
        let hit = row(cx, "wombat here");
        let at = middle(cx, hit.test_id().unwrap());
        press(cx, at, 1);
        assert!(popup(&bench, cx).is_none(), "one click opens and closes");
        for count in 2..=clicks {
            press(cx, at, count);
        }
        assert_eq!(caret(&bench, cx), (HIT, false), "{clicks} clicks");
    }
    // The next click there is a new one and reaches the text.
    search(&bench, cx, "TextSearchAction", "wombat");
    let hit = row(cx, "wombat here");
    let at = middle(cx, hit.test_id().unwrap());
    press(cx, at, 1);
    press(cx, at, 1);
    assert_ne!(
        caret(&bench, cx).0,
        HIT,
        "the guard keeps only the rest of a click"
    );
    press(cx, at, 2);
    assert!(
        caret(&bench, cx).1,
        "a double click in the text selects a word"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn the_second_press_on_a_button_of_the_popup_opens_nothing(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("offer", cx);
    search(&bench, cx, "GotoClass", "quokka");
    let popup = popup(&bench, cx).unwrap();
    crate::db_refactor_retest::until(cx, "the button", |cx| {
        said(cx).contains_key("ew-empty-button")
    });
    let at = middle(cx, "ew-empty-button");
    press(cx, at, 1);
    row(cx, "quokka.txt");
    press(cx, at, 2);
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()));
    assert!(bench.read_with(cx, |b, _| b.active_editor_entity().is_none()));
    assert_eq!(popup.read_with(cx, |v, cx| v.query_text(cx)), "quokka");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn the_line_says_what_return_does(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("line", cx);
    search(&bench, cx, "SearchEverywhere", "quokka");
    row(cx, "quokka.txt");
    assert_eq!(will(cx), "Return will: open quokka.txt");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert!(popup(&bench, cx).is_none());
    assert_eq!(caret(&bench, cx).0, 0);

    search(&bench, cx, "TextSearchAction", "wombat");
    row(cx, "wombat here");
    assert_eq!(will(cx), "Return will: open quokka.txt at line 5");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(caret(&bench, cx).0, HIT);

    search(&bench, cx, "SearchEverywhere", "6*7");
    row(cx, "= 42");
    assert_eq!(will(cx), "Return will: copy 42");

    // The arrow keys change the line, so the row they reach is spoken.
    search(&bench, cx, "GotoAction", "Save");
    row(cx, "Save All");
    let mut heard = vec![will(cx)];
    for _ in 0..3 {
        cx.simulate_keystrokes("down");
        heard.push(will(cx));
    }
    heard.dedup();
    assert_eq!(heard.len(), 4, "{heard:?}");
    let _ = std::fs::remove_dir_all(&root);
}
