//! `SPEC-0062` v4 behaviour 8, AK-11: from the terminal to the editor, the project tree and the
//! searches and back with the keyboard alone, as on Linux and Windows, while a real shell still gets
//! Ctrl+C, Ctrl+R, Alt+B and Escape. A binary of its own: the keymap in use is the process's.

#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use ferris_idea_ui::keymap::{Keymap, KeymapFile};
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::appearance::CurrentIdeSettings;
use ferris_idea_workbench::status_note_model::StatusAnswer;
use ferris_idea_workbench::{WorkbenchView, keymaps};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;

/// The bundled keys of Linux and Windows for the actions of this test.
fn use_default_keymap(root: &std::path::Path, cx: &mut TestAppContext) {
    let mut user = KeymapFile::read_user(None);
    for action in [
        "ActivateProjectToolWindow",
        "ActivateTerminalToolWindow",
        "GotoAction",
        "GotoFile",
        "FindInPath",
        "Switcher",
        "ActivateNotificationsToolWindow",
        "FerrisIDEA.AiChat",
        "ActivateDatabaseToolWindow",
        "FerrisIDEA.NextArea",
        "FerrisIDEA.PressAnswer",
    ] {
        let keys = Keymap::bundled_default().shortcuts(action).to_vec();
        assert!(!keys.is_empty(), "{action}");
        user.set_action(action, Some(keys));
    }
    let file = root.join(".test-keymap.toml");
    user.write(&file).unwrap();
    cx.update(|cx| {
        cx.set_global(keymaps::UserKeymapFile(file));
        keymaps::load(cx);
    });
}

fn until(cx: &mut VisualTestContext, what: &str, done: impl Fn(&mut VisualTestContext) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(cx) {
        assert!(Instant::now() < end, "{what}");
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn in_terminal(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        bench
            .read(cx)
            .terminal()
            .is_some_and(|t| t.read(cx).focus().is_focused(window))
    })
}

fn in_editor(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        let editor = bench.read(cx).active_editor_entity().unwrap();
        editor.read(cx).focus().is_focused(window)
    })
}

#[gpui::test]
fn from_the_terminal_and_back_by_keyboard(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("ferris-term-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    use_default_keymap(&root, cx);
    let mut settings = ferris_idea_core::IdeSettings::default();
    settings.terminal.shell = Some("/bin/sh".into());
    cx.update(|cx| cx.set_global(CurrentIdeSettings(settings)));
    cx.executor().allow_parking();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| b.open(&root.join("a.txt"), window, cx));
    cx.run_until_parked();

    // Alt+F12 there, Alt+F12 back to the editor, and there again.
    cx.simulate_keystrokes("alt-f12");
    assert!(in_terminal(&bench, cx));
    let terminal = bench.read_with(cx, |b, _| b.terminal()).unwrap();
    terminal.update(cx, |t, _| t.set_ide_keys(true));
    cx.simulate_keystrokes("alt-f12");
    assert!(in_editor(&bench, cx), "Alt+F12 leaves the terminal");
    cx.simulate_keystrokes("alt-f12");
    assert!(in_terminal(&bench, cx));

    // The project tree and back.
    cx.simulate_keystrokes("alt-1");
    assert!(
        cx.update(|window, cx| bench.read(cx).tree_focus().is_focused(window)),
        "Alt+1"
    );
    cx.simulate_keystrokes("alt-f12");
    assert!(in_terminal(&bench, cx));

    // Notifications, AI Chat and Database, as Shift with 1, 2 and 3 arrives (AK-12).
    for (key, w) in [
        ("alt-!", ToolWindow::Notifications),
        ("alt-@", ToolWindow::AiChat),
        ("alt-#", ToolWindow::Database),
    ] {
        cx.simulate_keystrokes(key);
        assert!(
            bench.update_in(cx, |b, window, cx| b.tool_window_focused(w, window, cx)),
            "{key}"
        );
        cx.simulate_keystrokes("alt-f12");
        assert!(in_terminal(&bench, cx), "back after {key}");
    }

    // The next area after the last tool window is the editor (SPEC-0062 v6 AK-13).
    cx.simulate_keystrokes("ctrl-alt-pagedown");
    assert!(!in_terminal(&bench, cx), "Ctrl+Alt+Page Down leaves");
    cx.simulate_keystrokes("alt-f12");
    assert!(in_terminal(&bench, cx), "back after Ctrl+Alt+Page Down");

    // The searches; Escape gives the terminal the keyboard back.
    for keys in ["ctrl-shift-a", "ctrl-shift-n"] {
        cx.simulate_keystrokes(keys);
        let open =
            |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.everywhere().is_some());
        assert!(open(cx), "{keys}");
        cx.simulate_keystrokes("escape");
        assert!(!open(cx), "Escape after {keys}");
        assert!(in_terminal(&bench, cx), "back after {keys}");
    }
    for _ in 0..2 {
        cx.simulate_modifiers_change(Modifiers::shift());
        cx.simulate_modifiers_change(Modifiers::none());
    }
    assert!(
        bench.read_with(cx, |b, _| b.everywhere().is_some()),
        "Double Shift"
    );
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("ctrl-shift-f");
    assert!(
        bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::FindInFiles)),
        "Ctrl+Shift+F"
    );
    // Find in Files takes the terminal's place at the bottom.
    cx.simulate_keystrokes("alt-f12");
    assert!(in_terminal(&bench, cx), "back after Ctrl+Shift+F");

    // A program in the shell gets its keys: `cat -v` writes what arrives, line by line (Ctrl+J).
    terminal.update(cx, |t, _| {
        t.send_text("stty raw -echo; echo rea''dy; cat -v\r")
    });
    let text = |cx: &mut VisualTestContext| terminal.read_with(cx, |t, _| t.text());
    until(cx, "cat runs", |cx| text(cx).contains("ready"));
    // Alt+A is the shell's also while an answer has a button (SPEC-0061 v27 behaviour 74).
    let answer = StatusAnswer::failure("Not started").with_button("Show", "FerrisIDEA.FocusLine");
    bench.update(cx, |b, cx| b.set_answer(answer.clone(), cx));
    cx.simulate_keystrokes("ctrl-c ctrl-r alt-b alt-a escape ctrl-n f12 ctrl-j");
    until(cx, "the keys arrive", |cx| text(cx).contains("[24~"));
    let got = text(cx);
    assert!(got.contains("^C^R^[b^[a^[^N^[[24~"), "{got}");
    assert_eq!(bench.read_with(cx, |b, _| b.status_answer()), Some(answer));
    // Outside it presses the button.
    cx.simulate_keystrokes("alt-f12 alt-a");
    assert_eq!(bench.read_with(cx, |b, _| b.status_answer()), None);
    let _ = std::fs::remove_dir_all(&root);
}
