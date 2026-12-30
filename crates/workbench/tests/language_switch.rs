//! The window's language (`SPEC-0369` AK-6, AK-7, AK-12, AK-14): a process that chose nothing
//! speaks English; a newly chosen language shows in the Welcome window and the settings at the
//! next frame, without a restart; Settings › Appearance › Language saves the choice, and
//! `FERRIS_IDEA_LANG` beats it. The language is one value for the whole process, so this test has
//! a process of its own; the user's settings are never read or written.
//!
//! Window tests need gpui's test support, which the workspace enables on macOS only.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_ui::tooltip::{self, Tip};
use ferris_idea_workbench::appearance::{
    IdeSettingsFile, ThemeFile, ide_settings, set_ide_settings,
};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::language;
use ferris_idea_workbench::project_windows::{QuitsInHarness, RecentProjectsFile, open_project};
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::tips::{self, Tipped, declared};
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, WelcomeView, show, welcome_window};
use ferris_idea_workbench::{Area, RemoteStateDir, WorkbenchView};
use gpui::{AppContext, InteractiveElement, TestAppContext, VisualTestContext, WindowHandle};

/// The language is one value for the process: the tests of this file take turns.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn folder() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-language-switch-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    dir.canonicalize().unwrap()
}

/// Draws the window and returns its title as drawn.
fn drawn(handle: WindowHandle<WelcomeView>, cx: &mut TestAppContext) -> String {
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    handle
        .read_with(cx, |view, _| view.shown_title().to_owned())
        .unwrap()
}

/// SPEC-0369 behaviour 3: the entries of the project tree that are no files follow the language,
/// a program reads their one name; the run list and the empty editor speak it too.
#[test]
fn the_tree_the_run_list_and_the_empty_editor_follow_the_language() {
    use ferris_idea_workbench::project_tree::{ExtraRoots, ProjectTree};
    use ferris_idea_workbench::{chrome, run_list_model};
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let root = folder().join("tree");
    let extras = ExtraRoots {
        scratches: Some(root.join("s")),
        consoles: root.join("c"),
    };
    for dir in ["s", "c"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let mut tree = ProjectTree::with_extras(&root, extras);
    let extra = tree.rows().last().unwrap().id;
    tree.expand(extra);
    let last = |tree: &ProjectTree| {
        let names: Vec<String> = tree.rows().into_iter().map(|r| r.name).collect();
        names[names.len() - 4..].to_vec()
    };
    let english = [
        "External Libraries",
        "Scratches and Consoles",
        "Scratches",
        "Database Consoles",
    ];
    ferris_idea_i18n::set_language("en");
    assert_eq!(last(&tree), english);
    let state = tree.state();
    ferris_idea_i18n::set_language("de");
    let german = [
        "Externe Bibliotheken",
        "Notizdateien und Konsolen",
        "Notizdateien",
        "Datenbankkonsolen",
    ];
    assert_eq!(last(&tree), german);
    assert_eq!(tree.state(), state);
    let labels: Vec<String> = run_list_model::rows(&Default::default())
        .iter()
        .map(|r| r.label().to_owned())
        .collect();
    assert_eq!(labels, ["Aktuelle Datei", "Konfigurationen bearbeiten…"]);
    assert_eq!(chrome::indent_label("    "), "4 Leerzeichen");
    let keymap = ferris_idea_ui::keymap::Keymap::bundled_macos();
    let hints = chrome::empty_editor_hints(&keymap, true, true);
    assert_eq!(hints[0].0, "Überall suchen");
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0369 AK-6, AK-7, AK-12, AK-14.
#[gpui::test]
fn a_chosen_language_shows_at_the_next_frame(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder();
    let file = dir.join("settings.toml");
    {
        let dir = dir.clone();
        let file = file.clone();
        cx.update(move |cx| {
            cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
            cx.set_global(IdeSettingsFile(file));
            cx.set_global(ThemeFile(dir.join("theme")));
            cx.set_global(UserKeymapFile(dir.join("keymap.toml")));
            cx.set_global(WelcomePluginsDir(dir.join("plugins")));
            cx.set_global(QuitsInHarness::default());
        });
    }
    cx.update(show);
    let handle = cx
        .update(|cx| welcome_window(cx))
        .expect("the Welcome window");

    // AK-14: nothing chose a language, whatever the machine's.
    assert_eq!(ferris_idea_i18n::current_language(), "en");
    assert_eq!(drawn(handle, cx), "Welcome to Ferris IDEA");

    // AK-6, AK-12: each first language at the next frame, in the same window.
    for (tag, title) in [
        ("de", "Willkommen bei Ferris IDEA"),
        ("bg", "Добре дошли в Ferris IDEA"),
        ("zh-CN", "欢迎使用 Ferris IDEA"),
        ("en", "Welcome to Ferris IDEA"),
    ] {
        assert_eq!(ferris_idea_i18n::set_language(tag), tag);
        cx.update(|cx| cx.refresh_windows());
        assert_eq!(drawn(handle, cx), title, "{tag}");
    }

    // The tooltips of the buttons, with their shortcut; what agents read of them stays English.
    ferris_idea_i18n::set_language("de");
    let run = declared!(MAIN_TOOLBAR, "run-button");
    let more = declared!(MAIN_TOOLBAR, "run-more");
    let keymap = ferris_idea_workbench::keymaps::current();
    let (german, english) = (tips::of(run), Tip::of(run, &keymap, true));
    assert_eq!(german.title, "Ausführen");
    assert_eq!((german.shortcut, "Run"), (english.shortcut, run.title));
    let detail = "Die aktuelle Datei profilen, ausführen oder debuggen";
    assert_eq!(tips::of(more).details, [detail]);
    let _ = gpui::div().id("a").tip(more);
    let _ = gpui::div()
        .id("b")
        .tip_with("run-button", move || tips::of(run));
    for control in [run, more] {
        let read = tooltip::declared_text(control.name, &keymap, true).unwrap();
        assert!(read.starts_with(control.title), "{read}");
    }
    ferris_idea_i18n::set_language("en");

    // Settings › Appearance › Language: System first; a step saves the next choice.
    handle
        .update(cx, |view, window, cx| {
            view.open_settings(Page::Appearance, window, cx)
        })
        .unwrap();
    drawn(handle, cx);
    let row = cx.update(|cx| language::shown(&ide_settings(cx).appearance.language));
    assert!(row.starts_with("System ("), "{row}");
    let dialog = handle
        .read_with(cx, |view, _| view.settings_dialog())
        .unwrap()
        .expect("the settings dialog");
    // The frame of the dialog speaks the window's language too (SPEC-0388 behaviour 77).
    let before = ferris_idea_i18n::current_language();
    for (tag, search, close) in [
        ("de", "Suchen", "Schließen"),
        ("en", "Search settings", "Close"),
    ] {
        ferris_idea_i18n::set_language(tag);
        cx.update(|cx| cx.refresh_windows());
        drawn(handle, cx);
        let names = cx
            .update_window(handle.into(), |_, window, _| {
                let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
                ["settings-search", "settings-close"].map(|id| {
                    let node = tree.iter().find(|n| n.test_id() == Some(id));
                    node.and_then(|n| n.name()).unwrap_or_default().to_owned()
                })
            })
            .unwrap();
        assert_eq!(names, [search, close].map(str::to_owned), "{tag}");
    }
    ferris_idea_i18n::set_language(&before);
    dialog.update(cx, |v, cx| {
        v.step_language(1, cx);
        v.step_language(1, cx);
    });
    let chosen = cx.update(|cx| ide_settings(cx)).appearance.language;
    let saved = ferris_idea_core::load_ide_settings(&file)
        .appearance
        .language;
    assert_eq!(chosen, saved, "the choice is saved");
    assert_ne!(chosen, "system");

    // AK-7: FERRIS_IDEA_LANG, set for every program Cargo runs, beats the setting; without it the
    // chosen language shows.
    let pinned = std::env::var(ferris_idea_i18n::ENV)
        .ok()
        .filter(|v| !v.trim().is_empty());
    let title = drawn(handle, cx);
    match pinned.as_deref() {
        Some("en") => {
            assert_eq!(ferris_idea_i18n::current_language(), "en");
            assert_eq!(title, "Welcome to Ferris IDEA");
        }
        Some(_) => {}
        None => assert_eq!(ferris_idea_i18n::current_language(), chosen),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0369 behaviour 11: the window of a project on this computer names it in the window's
/// language, in its title and in the line that says where the keyboard is, and follows a change of
/// the setting made in that same window.
#[gpui::test]
fn the_project_window_follows_the_language(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder().join("window");
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    cx.update(|cx| {
        cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(UserKeymapFile(dir.join("keymap.toml")));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
        ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
    }));
    ferris_idea_i18n::set_language("de");
    cx.update(|cx| open_project(&root, cx)).unwrap();
    let handle = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find_map(|w| w.downcast::<WorkbenchView>())
            .expect("the project window")
    });
    let bench = handle.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.run_until_parked();
    assert_eq!(
        cx.window_title().as_deref(),
        Some("project — Dieser Computer")
    );
    // No file is open: the window starts with the keyboard in the project tree.
    assert_eq!(
        bench.update_in(cx, |b, window, cx| b.focused_area(window, cx)),
        Some(Area::Panel(ToolWindow::Project))
    );
    let line = |cx: &mut VisualTestContext| {
        bench
            .update_in(cx, |b, window, cx| b.focus_line(window, cx))
            .unwrap_or_default()
    };
    assert_eq!(
        line(cx),
        "Fokus: Projekt · ⌥F6 nächster Bereich · Escape zum Editor"
    );

    bench.update_in(cx, |_, _, cx| {
        let mut settings = ide_settings(cx);
        settings.appearance.language = "bg".into();
        set_ide_settings(settings, cx).unwrap();
    });
    cx.run_until_parked();
    // FERRIS_IDEA_LANG, set for every program Cargo runs, beats the setting.
    let computer = match ferris_idea_i18n::current_language().as_str() {
        "bg" => "Този компютър",
        "en" => "This Computer",
        other => panic!("{other}"),
    };
    assert_eq!(cx.window_title(), Some(format!("project — {computer}")));
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}
