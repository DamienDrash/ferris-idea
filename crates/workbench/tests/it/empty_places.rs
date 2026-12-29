//! `SPEC-0087` v13 behaviour 21 (AK-15), `SPEC-0067` v16 behaviour 25 (AK-16): an empty Run window and an
//! empty list of Search Everywhere say so in one sentence and offer the next step, by key and by
//! mouse. In a window of the test harness.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_workbench::everywhere_model::Filter;
use ferris_idea_workbench::semantics::{self, Consumer};
use ferris_idea_workbench::{EverywhereView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::db_refactor_retest::{until, window};

type Bench = Entity<WorkbenchView>;

fn open(
    tag: &str,
    configured: bool,
    cx: &mut TestAppContext,
) -> (PathBuf, Bench, &'static mut VisualTestContext) {
    let root = std::env::temp_dir().join(format!("ferris-empty-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    let root = root.canonicalize().unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    std::fs::write(root.join("quokka.txt"), "a line with wombat\n").unwrap();
    if configured {
        let run = "[[run]]\nname = \"hello\"\ncommand = [\"echo\", \"hello\"]\n";
        std::fs::write(root.join(".ferris-idea/run.toml"), run).unwrap();
    }
    semantics::set_consumer(Consumer::SelfTest, true);
    let (bench, cx) = window(&root, cx);
    draw(cx);
    (root, bench, cx)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn act(bench: &Bench, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    draw(cx);
}

/// The words of the element and its middle, if it is shown.
fn shown(cx: &mut VisualTestContext, id: &str) -> Option<(String, gpui::Point<gpui::Pixels>)> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let node = tree.iter().find(|n| n.test_id() == Some(id))?;
        let (x, y) = node.visible_bounds?.centre();
        Some((node.name()?.to_owned(), point(px(x), px(y))))
    })
}

fn words(cx: &mut VisualTestContext, id: &str) -> String {
    shown(cx, id).unwrap_or_else(|| panic!("no {id}")).0
}

/// The Run window opened, or activated again, by its action: its button has the keys.
fn activate(bench: &Bench, cx: &mut VisualTestContext) {
    act(bench, cx, "ActivateRunToolWindow");
    let run = bench.read_with(cx, |b, _| b.run_view()).expect("shown");
    assert!(cx.update(|window, cx| run.read(cx).entry_focus().is_focused(window)));
}

/// Presses the button `id` with Return, or with the mouse.
fn press(cx: &mut VisualTestContext, id: &str, mouse: bool) {
    let (_, at) = shown(cx, id).unwrap_or_else(|| panic!("no {id}"));
    if mouse {
        cx.simulate_click(at, Modifiers::none());
    } else {
        cx.simulate_keystrokes("enter");
        let keystroke = gpui::Keystroke::parse("enter").unwrap();
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
    }
    draw(cx);
}

#[gpui::test]
fn run_offers_what_to_run(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("run", true, cx);
    for mouse in [false, true] {
        activate(&bench, cx);
        assert_eq!(words(cx, "run-empty"), "Nothing has run yet.");
        assert_eq!(words(cx, "run-empty-button"), "Choose What to Run…");
        press(cx, "run-empty-button", mouse);
        assert!(
            bench.read_with(cx, |b, _| b.run_chooser().is_some()),
            "mouse: {mouse}"
        );
        let run = bench.read_with(cx, |b, _| b.run_view()).unwrap();
        assert!(
            run.read_with(cx, |v, _| v.tabs().is_empty()),
            "nothing started"
        );
        cx.simulate_keystrokes("escape");
        assert!(bench.read_with(cx, |b, _| b.run_chooser().is_none()));
    }
    // The first run takes its place, and the keys go to the console.
    activate(&bench, cx);
    bench.update(cx, |b, cx| b.select_run_configuration("hello", cx));
    act(&bench, cx, "Run");
    let run = bench.read_with(cx, |b, _| b.run_view()).unwrap();
    until(cx, "the run", |cx| {
        run.read_with(cx, |v, _| !v.tabs().is_empty())
    });
    assert!(shown(cx, "run-empty-button").is_none());
    assert!(cx.update(|window, cx| run.read(cx).focus().is_focused(window)));
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(bench.read_with(cx, |b, _| b.run_view().is_none()), "Escape");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn run_without_a_configuration_offers_to_add_one(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("run-none", false, cx);
    for mouse in [false, true] {
        activate(&bench, cx);
        assert!(words(cx, "run-empty").starts_with("Nothing to run yet."));
        assert_eq!(words(cx, "run-empty-button"), "Add Run Configuration…");
        press(cx, "run-empty-button", mouse);
        assert!(
            bench.read_with(cx, |b, _| b.run_config_dialog().is_some()),
            "mouse: {mouse}"
        );
        cx.simulate_keystrokes("escape");
        draw(cx);
        assert!(bench.read_with(cx, |b, _| b.run_config_dialog().is_none()));
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn ask(popup: &Entity<EverywhereView>, cx: &mut VisualTestContext, query: &str) {
    popup.update(cx, |v, cx| {
        v.query_field().update(cx, |q, cx| q.set_text(query, cx))
    });
}

fn found(popup: &Entity<EverywhereView>, cx: &mut VisualTestContext) -> bool {
    popup.read_with(cx, |v, _| !v.results().rows.is_empty())
}

fn sentence(cx: &mut VisualTestContext, wanted: &str) {
    until(cx, wanted, |cx| {
        shown(cx, "ew-empty").is_some_and(|s| s.0 == wanted)
    });
}

#[gpui::test]
fn search_offers_the_next_place(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("search", false, cx);
    for mouse in [false, true] {
        act(&bench, cx, "GotoClass");
        let popup = bench.read_with(cx, |b, _| b.everywhere()).unwrap();
        // The popup comes back with its last query, which may be answered already.
        ask(&popup, cx, "");
        draw(cx);
        ask(&popup, cx, "quokka");
        // Return right after the last letter, before there is an answer, does nothing.
        popup.update(cx, |v, cx| v.press("SearchEverywhere.SelectItem", cx));
        assert_eq!(popup.read_with(cx, |v, _| v.filter()), Filter::Classes);
        sentence(cx, "Nothing found for “quokka” here.");
        assert_eq!(words(cx, "ew-empty-button"), "Search in Everything");
        press(cx, "ew-empty-button", mouse);
        assert_eq!(popup.read_with(cx, |v, _| v.filter()), Filter::All);
        until(cx, "the file", |cx| found(&popup, cx));
        assert!(shown(cx, "ew-empty").is_none());

        ask(&popup, cx, "xyzzyplugh");
        sentence(cx, "Nothing found for “xyzzyplugh” in this project.");
        assert_eq!(words(cx, "ew-empty-button"), "Include Non-Project Items");
        press(cx, "ew-empty-button", mouse);
        assert!(popup.read_with(cx, |v, _| v.everything()));
        sentence(cx, "Nothing found for “xyzzyplugh”.");
        assert_eq!(words(cx, "ew-empty-button"), "Clear Search");
        press(cx, "ew-empty-button", mouse);
        let field = popup.read_with(cx, |v, _| v.query_field());
        assert_eq!(field.read_with(cx, |f, _| f.state.buffer.text()), "");
        assert!(shown(cx, "ew-empty").is_none());
        // The field kept the keys.
        cx.simulate_input("quokka");
        until(cx, "the file again", |cx| found(&popup, cx));
        // With a row, Return opens it.
        cx.simulate_keystrokes("enter");
        draw(cx);
        assert!(bench.read_with(cx, |b, _| b.everywhere().is_none()));
        let path = bench.read_with(cx, |b, _| b.active_path()).unwrap();
        assert!(path.ends_with(Path::new("quokka.txt")), "{path:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn the_endpoints_tab_offers_everything(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("endpoints", false, cx);
    act(&bench, cx, "GotoUrlAction");
    sentence(cx, "No endpoints found in this project.");
    press(cx, "ew-empty-button", false);
    let popup = bench.read_with(cx, |b, _| b.everywhere()).unwrap();
    assert_eq!(popup.read_with(cx, |v, _| v.filter()), Filter::All);
    assert!(shown(cx, "ew-empty").is_none(), "nothing is asked");
    let _ = std::fs::remove_dir_all(&root);
}
