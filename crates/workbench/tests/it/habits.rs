//! Eight habits people bring along from IntelliJ, held before the redesign moves anything: Escape
//! and ⇧Esc lead back into the code (`SPEC-0061`, `SPEC-0087` behaviour 6), a tool window's key and
//! button (`SPEC-0167` behaviours 2 and 6), nothing that happens by itself takes the keyboard or
//! moves the lines (`SPEC-0363` AK-11), ⌘Z goes by the focus (`SPEC-0057` behaviour 29),
//! a run from the code is the chosen one (`SPEC-0097` behaviour 4), typing finds rows (`SPEC-0089`).
//! Keys go through the window's own dispatch, without a menu bar behind it.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_ui::tool_windows::ToolWindow::{self, *};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px};

use crate::db_refactor_retest::{sqlite, window};
use crate::sql_beta_handtests::{click, click_tree_row, double_click};
use crate::undo_redo::{Bench, Editor, keys, open, text, typed, until};

/// The tool windows with a digit of their own that open without a search or a run before.
const DIGITS: [(ToolWindow, &str); 9] = [
    (Commit, "cmd-0"),
    (Project, "cmd-1"),
    (Bookmarks, "cmd-2"),
    (Run, "cmd-4"),
    (Debug, "cmd-5"),
    (Problems, "cmd-6"),
    (Structure, "cmd-7"),
    (Services, "cmd-8"),
    (Git, "cmd-9"),
];

/// A trusted project with 200 lines of code, two scripts that leave a mark when they run and the
/// configurations `serve` and `fail`.
fn project(tag: &str) -> PathBuf {
    let lines = "let value = 1;\n".repeat(200);
    let run = "[[run]]\nname = \"serve\"\ncommand = [\"echo\", \"1\"]\n\
               [[run]]\nname = \"fail\"\ncommand = [\"false\"]\n";
    let root = crate::undo_redo::workspace(
        &format!("habits-{tag}"),
        &[
            ("code.js", &lines),
            ("other.py", "open('other.txt', 'a').write('x')\n"),
            ("tool.py", "open('tool.txt', 'a').write('x')\n"),
            (".ferris-idea/run.toml", run),
        ],
    );
    let mut git = std::process::Command::new("git");
    assert!(
        git.args(["init", "-q"])
            .arg(&root)
            .status()
            .unwrap()
            .success()
    );
    ferris_idea_core::trust::trust_for_process(&root);
    root
}

/// Opens `code.js` scrolled, with the caret in one of the upper lines: a panel at the bottom
/// covers the lower ones.
fn code<'a>(root: &Path, cx: &'a mut TestAppContext) -> (Bench, Editor, &'a mut VisualTestContext) {
    let (bench, cx) = window(root, cx);
    let editor = open(&bench, cx, &root.join("code.js"));
    put_caret(&editor, cx);
    (bench, editor, cx)
}

fn put_caret(editor: &Editor, cx: &mut VisualTestContext) {
    for line in [100, 62] {
        editor.update(cx, |e, cx| e.go_to(line, 4, cx));
        cx.run_until_parked();
    }
    let (top, _) = editor.read_with(cx, |e, _| e.scrolled_rows());
    assert!(top > 20. && top < 60., "scrolled to {top}");
}

fn shown(bench: &Bench, cx: &mut VisualTestContext, w: ToolWindow) -> bool {
    bench.read_with(cx, |b, _| b.tool_window_shown(w))
}

fn focused(bench: &Bench, cx: &mut VisualTestContext, w: ToolWindow) -> bool {
    bench.update_in(cx, |b, window, cx| b.tool_window_focused(w, window, cx))
}

fn all_shown(bench: &Bench, cx: &mut VisualTestContext) -> Vec<ToolWindow> {
    let all = ToolWindow::ALL.into_iter();
    bench.read_with(cx, |b, _| all.filter(|w| b.tool_window_shown(*w)).collect())
}

/// The caret and the height at which its line is drawn in the window; the keyboard is in the code.
#[track_caller]
fn in_code(editor: &Editor, cx: &mut VisualTestContext, when: &str) -> (usize, gpui::Pixels) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.update(|window, cx| editor.read(cx).focus().is_focused(window)),
        "the keyboard is not in the code: {when}"
    );
    editor.read_with(cx, |e, _| {
        let at = e.caret();
        (at, e.point_below(at).expect("the caret's line is drawn").y)
    })
}

fn show(bench: &Bench, cx: &mut VisualTestContext, w: ToolWindow, key: &str) {
    keys(cx, key);
    assert!(shown(bench, cx, w), "{key} shows {w:?}");
    assert!(focused(bench, cx, w), "{key} gives {w:?} the keyboard");
}

/// H1: Escape in a panel leads back into the code, to the same caret, whether the panel got the
/// keyboard by its key or by a click.
#[gpui::test]
fn h1_escape_in_a_panel_returns_to_the_code(cx: &mut TestAppContext) {
    let root = project("h1");
    let (bench, editor, cx) = code(&root, cx);
    keys(cx, "cmd-shift-f12");
    let before = in_code(&editor, cx, "all hidden");
    for (w, key) in DIGITS.into_iter().filter(|(w, _)| *w != Commit) {
        show(&bench, cx, w, key);
        keys(cx, "escape");
        assert_eq!(in_code(&editor, cx, key), before, "Escape in {w:?}");
        if shown(&bench, cx, w) {
            keys(cx, &format!("{key} {key}"));
        }
    }
    keys(cx, "cmd-1 escape");
    click(cx, "project-row-tool.py");
    assert!(focused(&bench, cx, Project), "the click is in the tree");
    keys(cx, "escape");
    in_code(&editor, cx, "Escape after a click");
    crate::undo_redo::done(&root);
}

/// H2: ⇧Esc and the header's Hide button hide the panel; the keyboard is in the code.
#[gpui::test]
fn h2_shift_escape_and_hide_lead_into_the_code(cx: &mut TestAppContext) {
    let root = project("h2");
    let (bench, editor, cx) = code(&root, cx);
    keys(cx, "cmd-shift-f12");
    let before = in_code(&editor, cx, "all hidden");
    for (w, key) in DIGITS {
        show(&bench, cx, w, key);
        keys(cx, "shift-escape");
        assert!(!shown(&bench, cx, w), "⇧Esc hides {w:?}");
        assert_eq!(in_code(&editor, cx, "⇧Esc"), before, "{w:?}");
        show(&bench, cx, w, key);
        click(cx, &format!("{}-header-hide", w.id()));
        assert!(!shown(&bench, cx, w), "Hide hides {w:?}");
        assert_eq!(in_code(&editor, cx, "Hide"), before, "{w:?}");
    }
    crate::undo_redo::done(&root);
}

/// H3: a tool window's digit opens it with the keyboard in it; from the code it gives a shown one
/// the keyboard; again it hides it. The button in the stripe shows and hides it too.
#[gpui::test]
fn h3_the_digit_opens_focuses_and_hides(cx: &mut TestAppContext) {
    let root = project("h3");
    let (bench, editor, cx) = code(&root, cx);
    keys(cx, "cmd-shift-f12");
    let before = in_code(&editor, cx, "all hidden");
    for (w, key) in DIGITS {
        show(&bench, cx, w, key);
        bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
        show(&bench, cx, w, key);
        keys(cx, key);
        assert!(!shown(&bench, cx, w), "{key} again hides {w:?}");
        assert_eq!(in_code(&editor, cx, key), before, "{w:?}");
    }
    for w in [Project, Problems, Git] {
        let button = format!("stripe-{}", w.id());
        click(cx, &button);
        assert!(shown(&bench, cx, w) && focused(&bench, cx, w), "{button}");
        click(cx, &button);
        assert!(!shown(&bench, cx, w), "{button} again");
        assert_eq!(in_code(&editor, cx, &button), before);
    }
    crate::undo_redo::done(&root);
}

/// H4: ⇧⌘F12 gives the code the whole window, a second time everything is as before.
#[gpui::test]
fn h4_hide_all_twice_is_as_before(cx: &mut TestAppContext) {
    let root = project("h4");
    let (bench, editor, cx) = code(&root, cx);
    keys(cx, "cmd-7 cmd-6");
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    let before = (all_shown(&bench, cx), in_code(&editor, cx, "before"));
    assert_eq!(before.0, [Project, Problems, Structure]);
    keys(cx, "cmd-shift-f12");
    assert_eq!(all_shown(&bench, cx), []);
    in_code(&editor, cx, "all hidden");
    keys(cx, "cmd-shift-f12");
    let after = (all_shown(&bench, cx), in_code(&editor, cx, "shown again"));
    assert_eq!(after, before);
    crate::undo_redo::done(&root);
}

/// H5: a run by key and by button, its good or bad end and saving leave the keyboard in the code
/// and every line where it was.
#[gpui::test]
fn h5_a_run_and_saving_leave_the_code_alone(cx: &mut TestAppContext) {
    let root = project("h5");
    let (bench, editor, cx) = code(&root, cx);
    typed(cx, "x");
    let before = in_code(&editor, cx, "typed");
    keys(cx, "cmd-s");
    assert!(!editor.read_with(cx, |e, _| e.is_modified()), "saved");
    assert_eq!(in_code(&editor, cx, "saved"), before);
    for (name, step, code) in [("serve", "ctrl-r", 0), ("fail", "run-button", 1)] {
        bench.update(cx, |b, cx| b.select_run_configuration(name, cx));
        press(cx, step);
        assert!(shown(&bench, cx, Run));
        assert_eq!(in_code(&editor, cx, "started"), before, "{name}");
        ends(&bench, cx, name, code);
        assert_eq!(in_code(&editor, cx, "ended"), before, "{name}");
    }
    crate::undo_redo::done(&root);
}

/// Presses the toolbar's Run button or a key.
fn press(cx: &mut VisualTestContext, step: &str) {
    match step {
        "run-button" => click(cx, step),
        _ => keys(cx, step),
    }
}

/// Waits until the run of `name` ended with `code`.
fn ends(bench: &Bench, cx: &mut VisualTestContext, name: &str, code: i32) {
    until(cx, "the run ends", |cx| {
        bench.read_with(cx, |b, cx| {
            let states = b.run_view().map(|v| v.read(cx).tab_states());
            states.is_some_and(|s| s.iter().any(|t| t.0 == name && !t.1 && t.2 == Some(code)))
        })
    });
}

/// H5: the request of an agent (a prepared one, asked by a script) does neither.
#[gpui::test]
fn h5_a_request_of_an_agent_leaves_the_code_alone(cx: &mut TestAppContext) {
    use crate::agents_window::{agents, click, node, own_folders, until, window};
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake-acp-conversation.sh"
    );
    let (root, settings) = own_folders(
        "habits-request",
        &format!("[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"{script}\"]\n"),
    );
    std::fs::write(root.join("notes.txt"), "line\n".repeat(200)).unwrap();
    let (bench, cx) = window(&root, &settings, cx);
    keys(cx, "cmd-shift-f12");
    bench.update_in(cx, |b, w, cx| b.menu_action("FerrisIDEA.AiChat", w, cx));
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-fake");
    until(cx, 10, "the agent is ready", |cx| {
        node(cx, "ai-status-line")
            .is_some_and(|n| n.name().is_some_and(|n| n.contains("ready for your first")))
    });
    let id = agents(&bench, cx).read_with(cx, |v, _| v.selected().unwrap());
    let editor = open(&bench, cx, &root.join("notes.txt"));
    put_caret(&editor, cx);
    let before = in_code(&editor, cx, "before the request");
    let host = ferris_idea_core::agent_host::shared(&root);
    host.prompt(&id, "needs-approval").unwrap();
    until(cx, 10, "the request is drawn", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    assert_eq!(in_code(&editor, cx, "the agent asks"), before);
    click(cx, "ai-dont-allow-1");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// H6: ⌘Z in the code takes back the typing and leaves the deleted file away; in the tree it
/// brings the file back, after a question, and leaves the typing. A click gives the focus too.
#[gpui::test]
fn h6_undo_acts_on_what_has_the_focus(cx: &mut TestAppContext) {
    let root = project("h6");
    cx.update(|cx| cx.set_global(ferris_idea_workbench::dialogs::DrawnConfirmations));
    let (_, editor, cx) = code(&root, cx);
    let old = text(&editor, cx);
    typed(cx, "zz");
    let new = text(&editor, cx);
    let file = root.join("other.py");
    click(cx, "project-row-other.py");
    keys(cx, "delete enter");
    assert!(!file.exists(), "deleted in the tree");
    let spot = editor.read_with(cx, |e, _| e.point_below(e.caret()).unwrap());
    cx.simulate_click(spot - gpui::point(px(0.), px(4.)), Modifiers::none());
    keys(cx, "cmd-z");
    assert_eq!(text(&editor, cx), old, "the typing is taken back");
    assert!(!file.exists(), "the file stays deleted");
    keys(cx, "cmd-shift-z");
    assert_eq!(text(&editor, cx), new);
    keys(cx, "cmd-1");
    keys(cx, "cmd-z");
    assert!(!file.exists(), "first the question");
    keys(cx, "enter");
    assert!(file.exists(), "the file is back");
    assert_eq!(text(&editor, cx), new, "the typing stays");
    crate::undo_redo::done(&root);
}

/// H6: a row stored in the database stays stored, whatever ⌘Z is pressed on.
#[gpui::test]
fn h6_undo_never_changes_a_stored_row(cx: &mut TestAppContext) {
    let Some(root) = crate::sql_beta_handtests::workspace("habits-row", "select 1;\n") else {
        return eprintln!("skipped: no sqlite3 program");
    };
    let (bench, cx) = window(&root, cx);
    let editor = open(&bench, cx, &root.join("query.sql"));
    typed(cx, "zz");
    bench.update_in(cx, |b, window, cx| b.toggle_database(window, cx));
    click_tree_row(&bench, cx, "m56_hand");
    keys(cx, "f4");
    until(cx, "the rows are shown", |cx| {
        bench.read_with(cx, |b, cx| {
            let rows = b.services_view().and_then(|v| v.read(cx).table_state());
            rows.is_some_and(|s| !s.3)
        })
    });
    double_click(cx, "services-cell-2-1");
    typed(cx, "99");
    keys(cx, "enter cmd-enter");
    let ask = "select n from m56_hand where id = 3";
    let stored = || sqlite(&root.join("shop.db"), ask).trim().to_owned();
    until(cx, "the row is stored", |_| stored() == "99");
    assert!(focused(&bench, cx, Services), "the keyboard is in the rows");
    keys(cx, "cmd-z cmd-enter");
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    keys(cx, "cmd-z cmd-z cmd-z");
    assert_eq!(text(&editor, cx), "select 1;\n", "only the typing");
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(stored(), "99", "the stored row stays");
    let _ = std::fs::remove_dir_all(&root);
}

/// H7: a run from the code becomes the chosen one; ⌃R and the button repeat it from another file.
#[gpui::test]
fn h7_a_run_from_the_code_is_the_chosen_one(cx: &mut TestAppContext) {
    let root = project("h7");
    let (bench, _, cx) = code(&root, cx);
    let chosen =
        |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.selected_run_configuration());
    assert_eq!(chosen(cx).as_deref(), Some("serve"));
    open(&bench, cx, &root.join("tool.py"));
    let runs = |name: &str| std::fs::read_to_string(root.join(name)).unwrap_or_default();
    for (i, step) in ["ctrl-shift-r", "ctrl-r", "run-button"].iter().enumerate() {
        press(cx, step);
        assert_eq!(chosen(cx).as_deref(), Some("tool.py"), "{step}");
        until(cx, "the script ran", |_| runs("tool.txt").len() == i + 1);
        ends(&bench, cx, "tool.py", 0);
        open(&bench, cx, &root.join("other.py"));
    }
    assert_eq!(runs("other.txt"), "", "the file in front did not run");
    crate::undo_redo::done(&root);
}

/// H8: typing in the Database tree and in the list of configurations finds the row.
#[gpui::test]
fn h8_typing_finds_rows(cx: &mut TestAppContext) {
    let root = project("h8");
    let (bench, _, cx) = code(&root, cx);
    keys(cx, "ctrl-alt-r");
    let list = bench.read_with(cx, |b, _| b.run_chooser()).expect("open");
    keys(cx, "f a i");
    let row = list.read_with(cx, |c, _| c.highlighted());
    assert_eq!(row.as_deref(), Some("fail"));
    crate::undo_redo::done(&root);

    let Some(root) = crate::sql_beta_handtests::workspace("habits-type", "select 1;\n") else {
        return eprintln!("skipped: no sqlite3 program");
    };
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| b.toggle_database(window, cx));
    click_tree_row(&bench, cx, "item");
    keys(cx, "m 5 6");
    let tree = bench.read_with(cx, |b, _| b.database_view()).unwrap();
    let row = tree.read_with(cx, |v, _| v.selected_row_label());
    assert_eq!(row.as_deref(), Some("m56_hand"));
    let _ = std::fs::remove_dir_all(&root);
}

/// H1: Escape in the Commit window leads back into the code and keeps the typed message; an open
/// menu goes first.
#[gpui::test]
fn h1_escape_in_the_commit_window_returns_to_the_code(cx: &mut TestAppContext) {
    let root = project("h1-commit");
    let (bench, editor, cx) = code(&root, cx);
    let before = in_code(&editor, cx, "at the start");
    show(&bench, cx, Commit, "cmd-0");
    typed(cx, "half a thought");
    let view = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
    let message = view.read_with(cx, |v, _| v.message_field());
    click(cx, "commit-tool-group");
    cx.update(|window, cx| window.focus(&message.read(cx).focus(), cx));
    keys(cx, "escape");
    assert!(focused(&bench, cx, Commit), "first the menu closes");
    keys(cx, "escape");
    assert_eq!(in_code(&editor, cx, "Escape in Commit"), before);
    assert!(shown(&bench, cx, Commit));
    assert_eq!(text(&message, cx), "half a thought");
    crate::undo_redo::done(&root);
}

/// H2: with several panels ⇧Esc hides the one with the keyboard; from the code a bottom one.
#[gpui::test]
fn h2_shift_escape_hides_the_window_with_the_keyboard(cx: &mut TestAppContext) {
    let root = project("h2-two");
    let (bench, editor, cx) = code(&root, cx);
    keys(cx, "cmd-shift-f12");
    bench.update_in(cx, |b, window, cx| b.toggle_database(window, cx));
    show(&bench, cx, Run, "cmd-4");
    keys(cx, "shift-escape");
    assert_eq!(all_shown(&bench, cx), [Database]);
    in_code(&editor, cx, "Run is hidden");
    keys(cx, "shift-escape");
    assert_eq!(all_shown(&bench, cx), [], "from the code as before");
    crate::undo_redo::done(&root);
}
