//! The person's keys act on the person's choice (`SPEC-0319` v24 behaviour 56i, AK-35): one case for each
//! kind of place, each with the right its Return needs and without. The calls come as in
//! `ui_driver_step_tests.rs`; what the person does is input without the driver's mark.

use std::path::Path;

use ferris_idea_workbench::WorkbenchView;
use gpui::{Context, Modifiers, TestAppContext, point, px};

use super::step_tests::*;
use super::*;
use crate::ui_driver_window_tests::{WINDOWS, Window as Shown, project, pump, until, window};

/// A place whose Return needs a right.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// A list whose Return has one effect and that describes none of its rows.
    List,
    /// Search Everywhere, where the row decides.
    Everywhere,
    /// A tool window that declares its keys as a whole.
    Panel,
    /// A field of a dialog whose Return saves.
    Field,
}

const KINDS: [Kind; 4] = [Kind::List, Kind::Everywhere, Kind::Panel, Kind::Field];

fn act(w: &mut Shown, settings: &Path, tool: &'static str, args: serde_json::Value) {
    let job = send_call(settings, tool, args.clone());
    answer_of(w, job).unwrap_or_else(|e| panic!("{args}: {e}"));
}

fn in_bench(
    w: &mut Shown,
    f: impl FnOnce(&mut WorkbenchView, &mut Window, &mut Context<WorkbenchView>),
) {
    let bench = w.bench.clone();
    bench.update_in(w.cx, f);
    let _ = tree_of(w);
}

/// A profile whose rows lead to `src/main.rs`.
fn show_profile(w: &mut Shown) {
    let node = |name: &str, line: u32| {
        json!({"name": name, "module": null, "location": ["src/main.rs", line], "total": 1.0,
            "self_cost": 1.0, "calls": null, "children": []})
    };
    let run = json!({
        "plan": {"engine": "sample", "command": []}, "exit_code": 0, "timed_out": false, "millis": 1,
        "output": "", "profile": {"engine": "sample", "unit": "samples", "total": 2.0,
            "roots": [node("first", 1), node("second", 2)], "notes": []},
    });
    in_bench(w, |b, window, cx| {
        b.toggle_profiler(window, cx);
        let view = b.profiler_view().expect("the Profiler");
        view.update(cx, |v, cx| {
            v.show_run("run".into(), Ok(serde_json::from_value(run).unwrap()), cx)
        });
    });
}

impl Kind {
    fn right(self) -> &'static str {
        match self {
            Self::Panel => "run",
            _ => "write",
        }
    }

    /// The person opens it.
    fn open(self, w: &mut Shown) {
        match self {
            Self::List => in_bench(w, |b, window, cx| {
                b.menu_action("QuickChangeScheme", window, cx)
            }),
            Self::Everywhere => in_bench(w, |b, window, cx| {
                b.menu_action("SearchEverywhere", window, cx)
            }),
            Self::Panel => show_profile(w),
            Self::Field => in_bench(w, |b, window, cx| {
                b.open_connection_dialog(None, window, cx)
            }),
        }
    }

    /// The client with `ui` alone chooses or writes there.
    fn led(self, w: &mut Shown, settings: &Path) {
        match self {
            Self::List => act(
                w,
                settings,
                "ui_act",
                json!({"action": "press", "keys": "down"}),
            ),
            Self::Everywhere => {
                let text = json!({"command": "type_text", "text": "Toggle Bookmark"});
                act(w, settings, "ui_command", text);
                let bench = w.bench.clone();
                until(w.cx, "the action is found", |cx| {
                    marks_an_action(&bench, cx)
                });
            }
            Self::Panel => {
                let row = json!({"action": "click", "locator": "role=listitem[name~=\"second\"]"});
                act(w, settings, "ui_act", row);
            }
            Self::Field => act(
                w,
                settings,
                "ui_act",
                json!({"action": "press", "keys": "tab"}),
            ),
        }
    }

    /// Whether Return did what it does there.
    fn acted(self, w: &mut Shown) -> bool {
        for _ in 0..3 {
            pump(w.cx);
        }
        w.bench.read_with(w.cx, |b, cx| match self {
            // Choosing a theme closes it; no Escape is pressed here.
            Self::List => b.themes_popup().is_none(),
            Self::Everywhere => b.everywhere().is_none(),
            Self::Panel => b.active_file().is_some_and(|f| f.ends_with("main.rs")),
            // It says what is missing, or it is saved and closed.
            Self::Field => {
                let dialog = b.connection_dialog();
                dialog.is_none_or(|d| d.read(cx).note().is_some())
            }
        })
    }
}

/// Search Everywhere marks the action that was looked for.
fn marks_an_action(bench: &gpui::Entity<WorkbenchView>, cx: &mut gpui::VisualTestContext) -> bool {
    let popup = bench.read_with(cx, |b, cx| b.driver_popup(cx));
    let row = popup.and_then(|p| p.items.get(p.selected?).cloned());
    row.is_some_and(|i| i.action.as_deref() == Some("ToggleBookmark"))
}

/// The line that says why a key did nothing, as screen readers get it.
fn said(w: &mut Shown) -> Option<String> {
    let tree = tree_of(w);
    let line = (tree.iter()).find(|n| {
        n.test_id()
            .is_some_and(|id| id.starts_with("person-choice-"))
    })?;
    assert!(
        line.visible_bounds.is_some() && line.live().is_some(),
        "{line:?}"
    );
    line.raw_value().map(str::to_owned)
}

fn opened(
    tag: &str,
    kind: Kind,
    rights: &[&str],
    cx: &mut TestAppContext,
) -> (Shown, std::path::PathBuf) {
    let (root, settings) = project(tag, true, rights);
    let mut w = window(&root, &settings, true, cx);
    kind.open(&mut w);
    pause_over(&mut w);
    (w, settings)
}

/// Without the right: Return, and Return again, do nothing and say why; after the person's own arrow or
/// Tab, Return acts.
#[test]
fn choice_return_waits_for_the_person_without_the_right() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for kind in KINDS {
        fresh(|cx| {
            let (mut w, settings) = opened(&format!("choice-a{}", kind as u8), kind, &["ui"], cx);
            kind.led(&mut w, &settings);
            assert!(
                said(&mut w).is_none(),
                "{kind:?}: nothing was held back yet"
            );
            for press in 0..2 {
                w.cx.simulate_keystrokes("enter");
                assert!(!kind.acted(&mut w), "{kind:?}: Return {press} acts");
                let line = said(&mut w).unwrap_or_else(|| panic!("{kind:?}: it says why"));
                let says = [
                    "Nothing happened yet",
                    "a program chose",
                    "arrow key, Tab or a click",
                ];
                assert!(says.iter().all(|s| line.contains(s)), "{kind:?}: {line}");
            }
            // Away and back, by the person.
            let own = match kind {
                Kind::Field => "tab shift-tab",
                _ => "down up",
            };
            w.cx.simulate_keystrokes(own);
            assert!(said(&mut w).is_none(), "{kind:?}: the line goes");
            w.cx.simulate_keystrokes("enter");
            assert!(kind.acted(&mut w), "{kind:?}: the person chose");
            close(w);
        });
    }
}

/// With the right the client could press Return itself, so the person's acts at once.
#[test]
fn choice_return_acts_at_once_with_the_right() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for kind in KINDS {
        fresh(|cx| {
            let rights = ["ui", kind.right()];
            let (mut w, settings) = opened(&format!("choice-b{}", kind as u8), kind, &rights, cx);
            kind.led(&mut w, &settings);
            w.cx.simulate_keystrokes("enter");
            assert!(said(&mut w).is_none(), "{kind:?}");
            assert!(kind.acted(&mut w), "{kind:?}");
            close(w);
        });
    }
}

/// A click of the person acts at once, and the letters they type choose, but not in what a client
/// wrote.
#[test]
fn choice_the_mouse_acts_at_once_and_letters_choose() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, settings) = opened("choice-click", Kind::List, &["ui"], cx);
        Kind::List.led(&mut w, &settings);
        let tree = tree_of(&mut w);
        let list = tree.iter().find(|n| n.test_id() == Some("keys-themes"));
        let r = list.and_then(|n| n.visible_bounds).expect("the list");
        let at = point(px(r.x + r.w / 2.), px(r.y + r.h - 20.));
        w.cx.simulate_click(at, Modifiers::none());
        assert!(Kind::List.acted(&mut w), "the click chooses the theme");
        close(w);
    });
    // A key with Shift writes as well as a text.
    for wrote in [None, Some("text"), Some("key")] {
        fresh(|cx| {
            let tag = format!("choice-letters-{}", wrote.unwrap_or("none"));
            let (mut w, settings) = opened(&tag, Kind::Everywhere, &["ui"], cx);
            let press = |w: &mut Shown, keys| {
                act(
                    w,
                    &settings,
                    "ui_act",
                    json!({"action": "press", "keys": keys}),
                )
            };
            match wrote {
                Some("text") => {
                    Kind::Everywhere.led(&mut w, &settings);
                    w.cx.simulate_keystrokes("backspace");
                }
                Some(_) => {
                    press(&mut w, "shift-t");
                    w.cx.simulate_input("oggle Bookmark");
                }
                None => {
                    press(&mut w, "down");
                    w.cx.simulate_input("Toggle Bookmark");
                }
            }
            let bench = w.bench.clone();
            until(w.cx, "the action is found", |cx| {
                marks_an_action(&bench, cx)
            });
            w.cx.simulate_keystrokes("enter");
            let acted = Kind::Everywhere.acted(&mut w);
            assert_eq!(acted, wrote.is_none(), "wrote {wrote:?}");
            close(w);
        });
    }
}

/// What a client chose in one place waits there while the person is in another, and no program's
/// key chooses for the person.
#[test]
fn choice_of_a_client_waits_where_it_was_made() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for there in [false, true] {
        fresh(|cx| {
            let tag = format!("choice-there-{there}");
            let (mut w, settings) = opened(&tag, Kind::Panel, &["ui"], cx);
            if there {
                Kind::Panel.led(&mut w, &settings);
            }
            let open = json!({"command": "invoke", "action": "SearchEverywhere"});
            act(&mut w, &settings, "ui_command", open);
            // The first Escape of the person stops the client.
            until(w.cx, "the list is closed", |cx| {
                cx.simulate_keystrokes("escape");
                w.bench.read_with(cx, |b, _| b.everywhere().is_none())
            });
            let _ = tree_of(&mut w);
            w.cx.simulate_keystrokes("enter");
            assert_eq!(said(&mut w).is_some(), there, "led there: {there}");
            assert_eq!(Kind::Panel.acted(&mut w), !there, "led there: {there}");
            if there {
                semantics::synthesizing(|| w.cx.simulate_keystrokes("down up"));
                w.cx.simulate_keystrokes("enter");
                assert!(
                    !Kind::Panel.acted(&mut w),
                    "a program's keys choose nothing"
                );
                w.cx.simulate_keystrokes("up down enter");
                assert!(Kind::Panel.acted(&mut w), "the person's do");
            }
            close(w);
        });
    }
}

/// What a client does elsewhere holds back no key, and neither do the editor's own keys wait.
#[test]
fn choice_ordinary_work_beside_a_client_stays_quiet() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, settings) = opened("choice-quiet", Kind::Panel, &["ui"], cx);
        let other = json!({"command": "tool_window", "id": "problems", "op": "close"});
        act(&mut w, &settings, "ui_command", other);
        w.cx.simulate_keystrokes("enter");
        assert!(said(&mut w).is_none());
        assert!(Kind::Panel.acted(&mut w), "the person's own row opens");
        close(w);
    });
    fresh(|cx| {
        let (root, settings) = project("choice-editor", true, &["ui"]);
        let mut w = window(&root, &settings, true, cx);
        let file = json!({"command": "open_file", "path": "src/main.rs", "line": 1, "column": 1});
        act(&mut w, &settings, "ui_command", file);
        let before = w.bench.read_with(w.cx, |b, cx| b.active_text(cx)).unwrap();
        w.cx.simulate_keystrokes("enter");
        assert!(said(&mut w).is_none());
        let after = w.bench.read_with(w.cx, |b, cx| b.active_text(cx)).unwrap();
        assert_eq!(after, format!("\n{before}"), "a line in the editor");
        close(w);
    });
    // What the person opened with a key is their choice.
    fresh(|cx| {
        let (mut w, settings) = opened("choice-own", Kind::Panel, &["ui"], cx);
        Kind::Panel.led(&mut w, &settings);
        w.cx.simulate_keystrokes("ctrl-`");
        let _ = tree_of(&mut w);
        assert!(w.bench.read_with(w.cx, |b, _| b.themes_popup().is_some()));
        w.cx.simulate_keystrokes("enter");
        assert!(said(&mut w).is_none());
        assert!(Kind::List.acted(&mut w));
        close(w);
    });
}

/// The keys of the person, as the keyboard sends them: down, down again while held, and up.
fn hold_return(w: &mut Shown) {
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    for is_held in [false, true, true] {
        w.cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held,
            prefer_character_input: false,
        });
    }
    w.cx.simulate_event(gpui::KeyUpEvent { keystroke });
}

/// A list that a client opens is marked already; nor does a held Return or its release act.
#[test]
fn choice_a_list_that_a_client_opens_waits() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (root, settings) = project("choice-opens", true, &["ui"]);
        let mut w = window(&root, &settings, true, cx);
        let open = json!({"command": "invoke", "action": "QuickChangeScheme"});
        act(&mut w, &settings, "ui_command", open);
        hold_return(&mut w);
        assert!(!Kind::List.acted(&mut w));
        assert!(said(&mut w).is_some(), "it says why");
        close(w);
    });
}

/// A client marks a row in a panel and goes away: the mark waits there while the person chooses
/// elsewhere, and when the client brings the keys back itself.
#[test]
fn choice_a_mark_waits_when_the_keys_come_back() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for person_returns in [true, false] {
        fresh(|cx| {
            let tag = format!("choice-back-{person_returns}");
            let (root, settings) = project(&tag, true, &["ui"]);
            let mut w = window(&root, &settings, true, cx);
            let file = json!({"command": "open_file", "path": "Cargo.toml"});
            show_profile(&mut w);
            pause_over(&mut w);
            if person_returns {
                // The person is in the editor while the client marks the row.
                act(&mut w, &settings, "ui_command", file.clone());
                w.cx.simulate_keystrokes("down");
                pause_over(&mut w);
                Kind::Panel.led(&mut w, &settings);
            }
            act(&mut w, &settings, "ui_command", file);
            if person_returns {
                w.cx.simulate_keystrokes("down");
                // By the menu bar, which sends no key.
                in_bench(&mut w, |b, window, cx| {
                    let focus = b.profiler_view().unwrap().read(cx).focus();
                    window.focus(&focus, cx);
                });
            } else {
                let back = json!({"command": "tool_window", "id": "profiler", "op": "focus"});
                act(&mut w, &settings, "ui_command", back);
            }
            // The window builds the tree that this needs by itself.
            semantics::set_consumer(Consumer::SelfTest, false);
            pump(w.cx);
            w.cx.simulate_keystrokes("enter");
            assert!(!Kind::Panel.acted(&mut w), "person {person_returns}");
            assert!(said(&mut w).is_some(), "person {person_returns}");
            w.cx.simulate_keystrokes("up down enter");
            assert!(Kind::Panel.acted(&mut w), "person {person_returns}");
            close(w);
        });
    }
}

/// What the person does in another window chooses nothing in this one, and closing it forgets nothing.
#[test]
fn choice_another_window_chooses_nothing_here() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, settings) = opened("choice-two", Kind::List, &["ui"], cx);
        Kind::List.led(&mut w, &settings);
        let (other, _) = project("choice-two-other", false, &[]);
        let second = w.cx.add_window(move |_, cx| WorkbenchView::new(&other, cx));
        let second = gpui::VisualTestContext::from_window(second.into(), w.cx).into_mut();
        second.run_until_parked();
        second.simulate_keystrokes("down up");
        second.simulate_click(point(px(300.), px(300.)), Modifiers::none());
        second.update(|window, _| window.remove_window());
        second.run_until_parked();
        w.cx.update(|window, _| window.activate_window());
        w.cx.simulate_keystrokes("enter");
        assert!(!Kind::List.acted(&mut w));
        assert!(said(&mut w).is_some());
        close(w);
    });
}
