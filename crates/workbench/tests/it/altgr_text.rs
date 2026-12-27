//! `SPEC-0028` AK-18 (behaviour 15): a character typed with AltGr, delivered as the Windows backend
//! delivers it (Ctrl and Alt held, the character, and the mark that the key press types), is text
//! in every field and starts no command, although the keymap binds the chord of every key used
//! here. Not run here: Windows itself, which sets the mark for the right Alt key only.

#![cfg(target_os = "macos")]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ferris_idea_ui::keymap::{Keystroke as Chord, Shortcut};
use ferris_idea_workbench::TerminalView;
use ferris_idea_workbench::keymaps::{UserKeymapFile, set_shortcuts};
use gpui::{KeyDownEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext};

use super::chords_in_text_inputs::{focus_message, open, workspace};
use super::pair_device_window::{CHILD, in_a_child};
use super::welcome_window::{folder, isolate, welcome};

/// Per layout the key as the toolkit names it on Windows and what AltGr types on it.
const LAYOUTS: [(&str, &[(&str, &str)]); 4] = [
    (
        "German",
        &[
            ("q", "@"),
            ("e", "€"),
            ("m", "µ"),
            ("2", "²"),
            ("3", "³"),
            ("7", "{"),
            ("8", "["),
            ("9", "]"),
            ("0", "}"),
            ("ß", "\\"),
            ("+", "~"),
            ("<", "|"),
        ],
    ),
    (
        "French",
        &[
            ("\"", "#"),
            ("'", "{"),
            ("(", "["),
            ("-", "|"),
            ("_", "\\"),
            ("ç", "^"),
            ("à", "@"),
            (")", "]"),
            ("=", "}"),
            ("e", "€"),
            ("$", "¤"),
        ],
    ),
    (
        "Polish",
        &[
            ("a", "ą"),
            ("c", "ć"),
            ("e", "ę"),
            ("l", "ł"),
            ("n", "ń"),
            ("o", "ó"),
            ("s", "ś"),
            ("x", "ź"),
            ("z", "ż"),
            ("u", "€"),
        ],
    ),
    (
        "Spanish",
        &[
            ("º", "\\"),
            ("1", "|"),
            ("2", "@"),
            ("3", "#"),
            ("4", "~"),
            ("6", "¬"),
            ("e", "€"),
            ("`", "["),
            ("+", "]"),
            ("´", "{"),
            ("ç", "}"),
        ],
    ),
];

/// What Windows sends for a key with Ctrl and Alt: `types` with the right Alt key.
fn press(cx: &mut VisualTestContext, key: &str, typed: &str, types: bool) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke {
            modifiers: Modifiers {
                control: true,
                alt: true,
                ..Default::default()
            },
            key: key.into(),
            key_char: Some(typed.into()),
        },
        is_held: false,
        prefer_character_input: types,
    });
    cx.run_until_parked();
}

/// Types every character of `keys` into a field that takes its text from the platform's text
/// input: the key press does nothing, then the character is committed, as Windows does.
fn type_all(cx: &mut VisualTestContext, keys: &[(&str, &str)]) -> String {
    for (key, typed) in keys {
        press(cx, key, typed, true);
        cx.simulate_input(typed);
    }
    cx.run_until_parked();
    keys.iter().map(|(_, typed)| *typed).collect()
}

#[test]
fn altgr_types_in_every_field_of_the_project_window() {
    in_a_child("altgr_text::project_window_child");
}

/// The window part, in a process of its own for its keymap and shell.
#[gpui::test]
fn project_window_child(cx: &mut TestAppContext) {
    let Some(own) = std::env::var_os(CHILD).map(std::path::PathBuf::from) else {
        return;
    };
    let root = workspace("altgr").expect("git");
    let (bench, commit, cx) = open(&root, cx);
    // Every chord of the table that has a name in a keymap duplicates the line.
    cx.update(|_, cx| {
        cx.set_global(UserKeymapFile(own.join("keymap.toml")));
        let chords = LAYOUTS
            .iter()
            .flat_map(|(_, keys)| *keys)
            .filter_map(|(key, _)| Chord::from_platform(key, true, true, false, false))
            .map(|first| Shortcut::Keyboard {
                first,
                second: None,
            })
            .collect();
        set_shortcuts("EditorDuplicate", Some(chords), cx).unwrap();
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let _seen = cx.update(|_, cx| {
        cx.intercept_keystrokes(move |e, _, _| sink.borrow_mut().push(e.keystroke.clone()))
    });

    // The editor.
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("call.txt"), window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity().unwrap());
    let text = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.state.buffer.text());
    for (layout, keys) in LAYOUTS {
        for (key, typed) in keys {
            let before = text(cx);
            press(cx, key, typed, true);
            assert_eq!(text(cx), before, "{layout}: AltGr+{key} starts no command");
            let last = seen.borrow().last().cloned().unwrap();
            assert_eq!(last.modifiers, Modifiers::none(), "{layout}: AltGr+{key}");
            assert_eq!(last.key, *typed, "{layout}: AltGr+{key}");
            cx.simulate_input(typed);
            let count = |text: &str| text.matches(typed).count();
            assert_eq!(count(&text(cx)), count(&before) + 1, "{layout}: {typed}");
        }
    }
    let before = text(cx);
    // The left Ctrl and Alt keys are a chord, also where the layout has a character for them.
    press(cx, "m", "µ", false);
    assert_eq!(text(cx), before.repeat(2), "the line is duplicated");

    // The commit message, and the search field of the Find in Files dialog.
    let keys = LAYOUTS[2].1;
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateCommitToolWindow", window, cx)
    });
    focus_message(&commit, cx);
    let typed = type_all(cx, keys);
    assert_eq!(commit.read_with(cx, |v, cx| v.message(cx)), typed);
    bench.update_in(cx, |b, window, cx| b.menu_action("FindInPath", window, cx));
    cx.run_until_parked();
    let dialog = bench.read_with(cx, |b, _| b.find_in_files().unwrap());
    let typed = type_all(cx, keys);
    assert_eq!(dialog.read_with(cx, |d, cx| d.query_text(cx)), typed);
    let _ = std::fs::remove_dir_all(&root);
}

/// The bytes that reach the program in a terminal: each character as UTF-8 and nothing else; the
/// left Ctrl and Alt keys keep ESC and the control code.
#[gpui::test]
fn altgr_characters_reach_the_program_in_the_terminal(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = folder("altgr-terminal");
    let (ready, got) = (dir.join("ready"), dir.join("got"));
    let script = format!(
        "stty raw -echo; : > '{}'; exec cat > '{}'",
        ready.display(),
        got.display()
    );
    let at = dir.clone();
    let window = cx.add_window(move |_, cx| {
        TerminalView::with_command(at, vec!["/bin/sh".into(), "-c".into(), script], cx)
    });
    let view = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    view.update_in(cx, |v, window, cx| window.focus(&v.focus(), cx));
    let end = Instant::now() + Duration::from_secs(20);
    while !ready.exists() {
        cx.run_until_parked();
        assert!(Instant::now() < end, "the program started");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut sent = String::new();
    for (_, keys) in LAYOUTS {
        sent += &type_all(cx, keys);
    }
    cx.simulate_keystrokes("ctrl-alt-r");
    sent += "\u{1b}\u{12}";
    let read = || String::from_utf8_lossy(&std::fs::read(&got).unwrap_or_default()).into_owned();
    while read().len() < sent.len() && Instant::now() < end {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(read(), sent);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Welcome window's search takes its text from the key itself.
#[gpui::test]
fn altgr_types_in_the_search_of_the_welcome_window(cx: &mut TestAppContext) {
    let dir = folder("altgr");
    let _quits = isolate(cx, &dir);
    cx.update(ferris_idea_workbench::welcome_view::show);
    cx.run_until_parked();
    let handle = welcome(cx).unwrap();
    let mut window = VisualTestContext::from_window(handle.into(), cx);
    for (layout, keys) in LAYOUTS {
        for (key, typed) in keys {
            press(&mut window, key, typed, true);
        }
        let all: String = keys.iter().map(|(_, typed)| *typed).collect();
        let query = handle
            .update(&mut window, |view, _, cx| {
                let query = view.query().to_owned();
                view.set_query("", cx);
                query
            })
            .unwrap();
        assert_eq!(query, all, "{layout}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
