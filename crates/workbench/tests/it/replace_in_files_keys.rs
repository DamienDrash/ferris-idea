//! `SPEC-0066` v8 behaviour 20 (AK-10) in a window of the test harness: Replace, Replace All and Close
//! of Replace in Files with the keyboard alone and with the mouse alone.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::{FindInFilesView, WorkbenchView};
use gpui::{Entity, KeyDownEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext};

use crate::db_refactor_retest::{until, window};

const TEXT: &str = "total one\ntotal two\ntotal three\ntotal four\n";

struct Shown<'a> {
    root: PathBuf,
    bench: Entity<WorkbenchView>,
    view: Entity<FindInFilesView>,
    cx: &'a mut VisualTestContext,
}

impl Shown<'_> {
    fn on_disk(&self) -> String {
        std::fs::read_to_string(self.root.join("a.txt")).unwrap()
    }

    fn left(&self) -> usize {
        self.on_disk().matches("total").count()
    }

    fn button(&mut self) -> Option<&'static str> {
        let view = self.view.clone();
        self.cx
            .update(|window, cx| view.read(cx).focused_button(window))
    }

    /// Waits until `n` matches are left on disk and in the list.
    #[track_caller]
    fn wait_left(&mut self, n: usize) {
        let (view, file) = (self.view.clone(), self.root.join("a.txt"));
        until(self.cx, "the file and the list", |cx| {
            let text = std::fs::read_to_string(&file).unwrap();
            let said = match n {
                0 => String::new(),
                1 => "1 match in 1 file".into(),
                n => format!("{n} matches in 1 file"),
            };
            text.matches("total").count() == n && view.read_with(cx, |v, _| v.summary() == said)
        });
    }

    fn click(&mut self, id: &'static str) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        let at = self.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
        self.cx.simulate_click(at.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn panel_shown(&mut self) -> bool {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        self.cx.debug_bounds("fif-close").is_some()
    }
}

/// Replace in Files over a project with one closed file with four matches of "total".
fn open<'a>(tag: &str, cx: &'a mut TestAppContext) -> Shown<'a> {
    let root = std::env::temp_dir().join(format!("ferris-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("a.txt"), TEXT).unwrap();
    std::fs::write(root.join("b.txt"), "nothing\n").unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("b.txt"), window, cx);
        b.menu_action("ReplaceInPath", window, cx);
    });
    cx.run_until_parked();
    let view = bench.read_with(cx, |b, _| b.find_in_files()).unwrap();
    Shown {
        root,
        bench,
        view,
        cx,
    }
}

#[gpui::test]
fn ak10_replace_with_the_keyboard(cx: &mut TestAppContext) {
    let mut s = open("replace-keys", cx);
    s.cx.simulate_input("total");
    s.wait_left(4);
    s.cx.simulate_keystrokes("tab");
    s.cx.simulate_input("sum");
    assert_eq!(s.button(), None, "the replacement field");
    s.cx.simulate_keystrokes("tab");
    assert_eq!(s.button(), None, "the file mask");
    s.cx.simulate_keystrokes("tab");
    assert_eq!(s.button(), Some("fif-replace"));

    // Up and Down choose the match, Enter replaces that one; the focus stays.
    s.cx.simulate_keystrokes("down enter");
    s.wait_left(3);
    assert!(s.on_disk().starts_with("total one\nsum two\n"));
    assert_eq!(s.button(), Some("fif-replace"));

    // A held key replaces nothing more, on neither button.
    let held = |s: &mut Shown| {
        for key in ["enter", "space"] {
            s.cx.simulate_event(KeyDownEvent {
                keystroke: Keystroke::parse(key).unwrap(),
                is_held: true,
                prefer_character_input: false,
            });
        }
        s.cx.run_until_parked();
    };
    held(&mut s);
    s.cx.simulate_keystrokes("tab");
    assert_eq!(s.button(), Some("fif-replace-all"));
    held(&mut s);
    assert_eq!(s.left(), 3);

    // Close stands between Replace All and the query, in both directions.
    s.cx.simulate_keystrokes("tab");
    assert_eq!(s.button(), Some("fif-close"));
    s.cx.simulate_keystrokes("tab");
    assert_eq!(s.button(), None, "the query again");
    s.cx.simulate_keystrokes("shift-tab");
    assert_eq!(s.button(), Some("fif-close"));
    s.cx.simulate_keystrokes("shift-tab");
    assert_eq!(s.button(), Some("fif-replace-all"));
    s.cx.simulate_keystrokes("space");
    s.wait_left(0);
    assert_eq!(s.on_disk(), TEXT.replace("total", "sum"));

    s.cx.simulate_keystrokes("tab enter");
    assert!(!s.panel_shown(), "Close by Enter");
    let editor = s
        .bench
        .read_with(s.cx, |b, _| b.active_editor_entity())
        .unwrap();
    assert!(
        s.cx.update(|window, cx| editor.read(cx).focus().is_focused(window)),
        "the editor has the focus"
    );
    let _ = std::fs::remove_dir_all(&s.root);
}

/// Enter in a field opens the match, as before; it never replaces.
#[gpui::test]
fn ak10_enter_in_a_field_replaces_nothing(cx: &mut TestAppContext) {
    let mut s = open("replace-field-enter", cx);
    s.cx.simulate_input("total");
    s.wait_left(4);
    s.cx.simulate_keystrokes("tab");
    s.cx.simulate_input("sum");
    s.cx.simulate_keystrokes("enter");
    s.cx.run_until_parked();
    assert!(!s.panel_shown(), "the match is opened");
    assert_eq!(s.on_disk(), TEXT);
    let _ = std::fs::remove_dir_all(&s.root);
}

#[gpui::test]
fn ak10_replace_with_the_mouse(cx: &mut TestAppContext) {
    let mut s = open("replace-mouse", cx);
    s.view.update(s.cx, |v, cx| {
        v.set_query("total", cx);
        v.set_replacement("sum", cx);
    });
    s.wait_left(4);
    s.click("fif-replace");
    s.wait_left(3);
    assert_eq!(s.button(), None, "the click leaves the focus in the field");
    s.click("fif-replace-all");
    s.wait_left(0);
    assert_eq!(s.button(), None);
    s.click("fif-close");
    assert!(!s.panel_shown());
    let _ = std::fs::remove_dir_all(&s.root);
}
