//! A change in a window keeps what somebody else changed in `settings.toml` meanwhile (`SPEC-0129`
//! v9 behaviour 12, AK-12), and an open window takes that
//! change over (v10 behaviour 13, AK-13): by hand, through the agents' settings tool, in a second project window,
//! or with a file that cannot be read. The settings files are the test's own.

#![cfg(target_os = "macos")]

// A program of its own: the zoom and Compact mode set here are one value for the whole process, and
// the windows of tests beside it moved between the look for a button and the click on it.

use std::path::PathBuf;

use ferris_idea_core::{load_ide_settings, save_ide_settings};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{self, IdeSettingsFile, ThemeFile, ide_settings};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::settings_outside::SETTINGS_WATCH_INTERVAL;
use gpui::{Entity, TestAppContext, VisualTestContext, px};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn file(&self) -> PathBuf {
        self.0.join("settings.toml")
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }
}

/// Throwaway settings, holding `text`, that the application has read at its start, and two projects.
fn started(tag: &str, text: &str, cx: &mut TestAppContext) -> Folder {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-settings-elsewhere-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for project in ["one", "two"] {
        std::fs::create_dir_all(dir.join(project)).unwrap();
    }
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("settings.toml"), text).unwrap();
    cx.update(|cx| {
        cx.set_global(UserKeymapFile(dir.join("keymaps/FerrisIDEA.toml")));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        appearance::apply_saved_settings(cx);
    });
    Folder(dir)
}

fn window(
    dir: &Folder,
    project: &str,
    cx: &TestAppContext,
) -> (Entity<WorkbenchView>, VisualTestContext) {
    let mut cx = cx.clone();
    let root = dir.0.join(project);
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(&mut cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), &cx);
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

/// Opens Settings › Editor › General in `bench`.
fn open(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::Editor, window, cx)
    });
    cx.run_until_parked();
}

/// Presses Space on row `row` of the open dialog of `bench`: 0 trailing spaces, 1 final line break.
fn switch(bench: &Entity<WorkbenchView>, row: usize, cx: &mut VisualTestContext) {
    let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
    view.update_in(cx, |v, window, cx| {
        v.select_row(row, cx);
        window.focus(&v.focus(), cx);
    });
    cx.simulate_keystrokes("space");
    cx.run_until_parked();
}

const HEAD: &str = "[ferris-idea]\nkind = \"ide-settings\"\nformat = 1\n";

/// By hand in the file, while the dialog is open: the key, the comment and a key this version does
/// not know are still there after a switch in the dialog and after a zoom without it.
#[gpui::test]
fn a_change_by_hand_stays(cx: &mut TestAppContext) {
    let dir = started("hand", HEAD, cx);
    let (bench, mut cx) = window(&dir, "one", cx);
    open(&bench, &mut cx);
    std::fs::write(
        dir.file(),
        format!(
            "{HEAD}\n# my own Claude\n[ai]\nclaude_program = \"/opt/claude\"\nof_tomorrow = 7\n"
        ),
    )
    .unwrap();
    switch(&bench, 0, &mut cx);
    let saved = load_ide_settings(&dir.file());
    assert!(saved.editor.strip_trailing_spaces, "the switch is saved");
    assert_eq!(saved.ai.claude_program, "/opt/claude", "{}", dir.text());
    bench.update(&mut cx, |b, cx| b.set_ide_zoom(110, cx));
    let saved = load_ide_settings(&dir.file());
    assert_eq!(saved.appearance.ide_zoom, 110);
    assert_eq!(saved.ai.claude_program, "/opt/claude");
    let text = dir.text();
    assert!(text.contains("of_tomorrow = 7"), "{text}");
    assert!(text.contains("# my own Claude"), "{text}");
}

/// Through the agents' settings tool, which reads the file, changes a value and saves.
#[gpui::test]
fn a_change_of_an_agent_stays(cx: &mut TestAppContext) {
    let dir = started("agent", HEAD, cx);
    let (bench, mut cx) = window(&dir, "one", cx);
    open(&bench, &mut cx);
    let mut by_agent = load_ide_settings(&dir.file());
    by_agent.vcs.protected_branches = "main, release/*".into();
    by_agent.vcs.allow_force_push = false;
    save_ide_settings(&dir.file(), &by_agent).unwrap();
    switch(&bench, 0, &mut cx);
    let saved = load_ide_settings(&dir.file());
    assert!(saved.editor.strip_trailing_spaces);
    assert_eq!(saved.vcs.protected_branches, "main, release/*");
    assert!(!saved.vcs.allow_force_push);
}

/// Two project windows with their dialogs open: neither puts back what the other changed.
#[gpui::test]
fn two_windows_keep_each_others_changes(cx: &mut TestAppContext) {
    let dir = started("windows", HEAD, cx);
    let (one, mut cx1) = window(&dir, "one", cx);
    let (two, mut cx2) = window(&dir, "two", cx);
    open(&one, &mut cx1);
    open(&two, &mut cx2);
    switch(&one, 0, &mut cx1);
    switch(&two, 1, &mut cx2);
    let saved = load_ide_settings(&dir.file());
    assert!(saved.editor.ensure_line_break_at_end, "the second window's");
    assert!(saved.editor.strip_trailing_spaces, "the first window's");
    let now = cx.update(|cx| ide_settings(cx));
    assert!(now.editor.strip_trailing_spaces && now.editor.ensure_line_break_at_end);
}

/// A file that cannot be read as TOML is left as it is, and the person is told.
#[gpui::test]
fn a_file_with_a_typing_error_is_not_overwritten(cx: &mut TestAppContext) {
    let dir = started("typo", HEAD, cx);
    let (bench, mut cx) = window(&dir, "one", cx);
    let broken = format!("{HEAD}\n[ai]\nclaude_program = \"/opt/claude\n");
    std::fs::write(dir.file(), &broken).unwrap();
    bench.update(&mut cx, |b, cx| b.set_ide_zoom(110, cx));
    assert_eq!(dir.text(), broken);
    let said = bench.read_with(&cx, |b, cx| b.status_message(cx)).unwrap();
    assert!(
        said.contains("not saved") && said.contains("settings.toml"),
        "{said}"
    );
    assert!(said.contains("line 6"), "{said}");

    // Repaired by hand: the next change writes the one that could not be saved too.
    let repaired = format!("{HEAD}\n[ai]\nclaude_program = \"/opt/claude\"\n");
    std::fs::write(dir.file(), &repaired).unwrap();
    bench.update(&mut cx, |b, cx| b.toggle_compact_mode(cx));
    let saved = load_ide_settings(&dir.file());
    assert!(saved.appearance.compact_mode);
    assert_eq!(saved.appearance.ide_zoom, 110);
    assert_eq!(saved.ai.claude_program, "/opt/claude");
}

/// Writes `text` as the file somebody else saved, and lets the windows look at it.
fn by_hand(dir: &Folder, text: &str, cx: &mut VisualTestContext) {
    std::fs::write(dir.file(), text).unwrap();
    look(cx);
}

/// The windows look at the file twice a second.
fn look(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.executor().advance_clock(SETTINGS_WATCH_INTERVAL);
        cx.run_until_parked();
    }
}

fn status(bench: &Entity<WorkbenchView>, cx: &VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.status_message(cx))
        .unwrap_or_default()
}

/// A change by hand is in effect in both windows and named; what lowers security is not, until the
/// person sets it, and what raises it is.
#[gpui::test]
fn open_windows_take_a_change_over(cx: &mut TestAppContext) {
    let dir = started("takeover", HEAD, cx);
    let (one, mut cx1) = window(&dir, "one", cx);
    let (two, _) = window(&dir, "two", cx);
    look(&mut cx1);
    by_hand(
        &dir,
        &format!("{HEAD}\n[editor]\nfont_size = 17\n[ai]\nclaude_program = \"/opt/claude\"\n"),
        &mut cx1,
    );
    let now = cx.update(|cx| ide_settings(cx));
    assert_eq!(now.editor.font_size, 17.0);
    assert_eq!(now.ai.claude_program, "/opt/claude");
    for bench in [&one, &two] {
        let said = status(bench, &cx1);
        assert!(said.contains("editor.font_size"), "{said}");
    }

    // The two doors stay shut in the running window, and the file is not changed.
    let open = format!("{HEAD}\n[mcp]\nhttp = true\n[ui.driver]\nexternal = true\n");
    by_hand(&dir, &open, &mut cx1);
    let now = cx.update(|cx| ide_settings(cx));
    assert!(!now.mcp.http && !now.ui.driver.external);
    let said = status(&one, &cx1);
    assert!(
        said.contains("mcp.http") && said.contains("lowers security"),
        "{said}"
    );
    assert_eq!(dir.text(), open);

    // A window whose own switch is on goes off when the file says so.
    cx1.update(|_, cx| {
        let mut s = ide_settings(cx);
        s.mcp.http = true;
        appearance::set_ide_settings(s, cx).unwrap();
    });
    assert!(cx.update(|cx| ide_settings(cx)).mcp.http);
    by_hand(&dir, &format!("{HEAD}\n[mcp]\nhttp = false\n"), &mut cx1);
    assert!(!cx.update(|cx| ide_settings(cx)).mcp.http);

    // A broken file changes nothing and is reported.
    let before = cx.update(|cx| ide_settings(cx));
    by_hand(&dir, "[editor]\nfont_size = \n", &mut cx1);
    assert_eq!(cx.update(|cx| ide_settings(cx)), before);
    let said = status(&two, &cx1);
    assert!(
        said.contains("cannot be read") && said.contains("line 2"),
        "{said}"
    );
}

/// The open dialog shows the change, keeps what is being typed, and Revert changes leaves it.
#[gpui::test]
fn an_open_dialog_follows_and_keeps_typing(cx: &mut TestAppContext) {
    let dir = started("dialog", HEAD, cx);
    let (bench, mut cx) = window(&dir, "one", cx);
    look(&mut cx);
    bench.update_in(&mut cx, |b, window, cx| {
        b.open_settings(Page::VersionControl, window, cx)
    });
    cx.run_until_parked();
    let view = bench.read_with(&cx, |b, _| b.settings_dialog()).unwrap();
    view.update(&mut cx, |v, cx| v.set_protected_text("main, rel", cx));
    let text = format!(
        "{HEAD}\n[terminal]\nshell = \"/bin/zsh\"\n[vcs]\nprotected_branches = \"main, master, develop\"\nupdate_method = \"rebase\"\n"
    );
    by_hand(&dir, &text, &mut cx);
    let (typed, shell) = view.read_with(&cx, |v, cx| (v.protected_text(cx), v.shell_text(cx)));
    assert_eq!(typed, "main, rel", "typing stays");
    assert_eq!(shell, "/bin/zsh");
    let shown = view.read_with(&cx, |v, _| v.ide().clone());
    assert_eq!(shown.vcs.protected_branches, "main, master, develop");
    // An own change on the page, then Revert changes: only the own one goes.
    view.update(&mut cx, |v, cx| {
        v.change_ide(|s| s.vcs.allow_force_push = false, cx)
    });
    cx.run_until_parked();
    view.update(&mut cx, |v, cx| v.revert_page(cx));
    cx.run_until_parked();
    let saved = load_ide_settings(&dir.file());
    assert!(saved.vcs.allow_force_push);
    assert_eq!(saved.vcs.protected_branches, "main, master, develop");
    assert_eq!(
        saved.vcs.update_method,
        ferris_idea_core::UpdateMethod::Rebase
    );
}

/// Undo takes back only the change made in the dialog: one from outside after it stays
/// (`SPEC-0388` behaviour 20), and a value somebody set again since has nothing to undo.
#[gpui::test]
fn undo_leaves_a_change_from_outside(cx: &mut TestAppContext) {
    let dir = started("undo", HEAD, cx);
    let (bench, mut cx) = window(&dir, "one", cx);
    look(&mut cx);
    bench.update_in(&mut cx, |b, window, cx| {
        b.open_settings(Page::Font, window, cx)
    });
    cx.run_until_parked();
    let view = bench.read_with(&cx, |b, _| b.settings_dialog()).unwrap();
    view.update(&mut cx, |v, cx| {
        v.change_ide(|s| s.editor.font_size = 18.0, cx)
    });
    cx.run_until_parked();
    // Force push is switched off by hand: undoing the font size must not switch it on again.
    let with = |size: &str, vcs: &str| format!("{HEAD}\n[editor]\nfont_size = {size}\n{vcs}");
    let off = "[vcs]\nallow_force_push = false\n";
    by_hand(&dir, &with("18.0", off), &mut cx);
    view.update_in(&mut cx, |v, window, cx| v.undo_last(window, cx));
    cx.run_until_parked();
    let saved = load_ide_settings(&dir.file());
    let default = ferris_idea_core::IdeSettings::default();
    assert_eq!(saved.editor.font_size, default.editor.font_size);
    assert!(!saved.vcs.allow_force_push, "the change from outside stays");

    view.update(&mut cx, |v, cx| {
        v.change_ide(|s| s.editor.font_size = 18.0, cx)
    });
    cx.run_until_parked();
    by_hand(&dir, &with("22.0", off), &mut cx);
    view.update_in(&mut cx, |v, window, cx| v.undo_last(window, cx));
    cx.run_until_parked();
    assert_eq!(load_ide_settings(&dir.file()).editor.font_size, 22.0);
}
