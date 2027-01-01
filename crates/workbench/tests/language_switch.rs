//! The window's language (`SPEC-0369` AK-6, AK-7, AK-12, AK-14): a process that chose nothing
//! speaks English; a newly chosen language shows in the Welcome window and the settings at the
//! next frame, without a restart; Settings › Appearance › Language saves the choice, and
//! `FERRIS_IDEA_LANG` beats it. The language is one value for the whole process, so this test has
//! a process of its own; the user's settings are never read or written.
//!
//! Window tests need gpui's test support, which the workspace enables on macOS only.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_ui::theme::ThemeId;
use ferris_idea_ui::tool_windows::{Side, ToolWindow};
use ferris_idea_ui::tooltip::{self, Tip};
use ferris_idea_workbench::appearance::{
    CurrentIdeSettings, IdeSettingsFile, ThemeFile, ide_settings, set_ide_settings,
};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::language;
use ferris_idea_workbench::project_windows::{QuitsInHarness, RecentProjectsFile, open_project};
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::status_note_model::Kind;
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
    // Their test ids stay the same in every language.
    let id_names: Vec<String> = tree
        .rows()
        .into_iter()
        .map(|r| tree.id_name(r.id, &r.name).to_owned())
        .collect();
    assert_eq!(id_names[id_names.len() - 4..], english);
    assert_eq!(tree.state(), state);
    let labels: Vec<String> = run_list_model::rows(&Default::default())
        .iter()
        .map(|r| r.label().to_owned())
        .collect();
    assert_eq!(labels, ["Aktuelle Datei", "Konfigurationen bearbeiten…"]);
    assert_eq!(chrome::indent_label("    "), "4 Leerzeichen");
    use ferris_idea_workbench::problems_model::problem_count;
    assert_eq!(problem_count(2), "2 Probleme");
    let keymap = ferris_idea_ui::keymap::Keymap::bundled_macos();
    let hints = chrome::empty_editor_hints(&keymap, true, true);
    assert_eq!(hints[0].0, "Überall suchen");
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0369 behaviour 3: why live updates of the containers are paused is kept as what happened, so
/// the note follows the language at the next frame, not at the next try to connect.
#[gpui::test]
fn the_paused_updates_of_the_containers_follow_the_language(cx: &mut TestAppContext) {
    use ferris_idea_workbench::{ContainersView, UpdatesPaused};
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ferris_idea_i18n::set_language("en");
    let (view, cx) = cx.add_window_view(|_, cx| ContainersView::new(cx));
    view.update(cx, |v, cx| {
        v.show_docker(Err("no socket".into()), cx);
        let paused = UpdatesPaused {
            why: "the stream ended".into(),
            seconds: 2.0,
        };
        v.set_events_note(Some(paused), cx);
    });
    let shown = |view: &gpui::Entity<ContainersView>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        view.read_with(cx, |v, _| v.texts().join("\n"))
    };
    let english = "Live updates paused: the stream ended; connecting again in 2.0 s";
    assert!(shown(&view, cx).contains(english));
    for tag in ["de", "bg", "zh-CN"] {
        ferris_idea_i18n::set_language(tag);
        view.update(cx, |_, cx| cx.notify());
        let text = shown(&view, cx);
        assert!(!text.contains("Live updates paused"), "{tag}: {text}");
        assert!(text.contains("the stream ended"), "{tag}: {text}");
    }
    ferris_idea_i18n::set_language("en");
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
    // SPEC-0070 behaviour 4e: what an action did and what was refused, each with its own kind.
    let said = |cx: &mut VisualTestContext| {
        let answer = bench.read_with(cx, |b, _| b.status_answer()).unwrap();
        (answer.kind, answer.text)
    };
    bench.update(cx, |b, cx| {
        b.move_tool_window(ToolWindow::Project, Side::Right, cx)
    });
    assert_eq!(
        said(cx),
        (Kind::Info, "Projekt nach rechts verschoben".to_owned())
    );
    // The folder of the settings is a file: the choice cannot be saved.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, "").unwrap();
    bench.update(cx, |b, cx| {
        cx.set_global(IdeSettingsFile(blocked.join("settings.toml")));
        b.choose_theme(ThemeId::FerrisIdeaLight, cx);
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
    });
    let (kind, text) = said(cx);
    assert_eq!(kind, Kind::Error, "{text}");
    assert!(text.starts_with("Theme nicht gespeichert: "), "{text}");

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

/// SPEC-0369 behaviour 3, SPEC-0388 behaviour 23: the pages of the settings, where they are kept and
/// their rows follow the language; the search finds a page by the words shown and by the English ones.
#[test]
fn the_settings_are_named_and_found_in_the_language() {
    use ferris_idea_workbench::settings_model::{macos_reserved_note, nearest_words, pages, part};
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ferris_idea_i18n::set_language("de");
    assert_eq!(Page::Keymap.shown(), "Tastenbelegung");
    assert_eq!(Page::Font.group_shown().as_deref(), Some("Editor"));
    assert_eq!(part("Code Folding"), "Codefaltung");
    assert!(
        Page::BuildTools
            .scope_shown()
            .starts_with("Aus diesem Projekt")
    );
    // Ids and the names programs read stay English.
    assert_eq!(Page::Keymap.title(), "Keymap");
    for words in [
        "Schrift Größe",
        "zeilenabstand",
        "font size",
        "Line spacing",
    ] {
        assert!(pages(words).contains(&Page::Font), "{words}");
    }
    for words in [
        "Geschützte Branches",
        "Schlüsselaustausch",
        "protected branches",
    ] {
        assert!(pages(words).contains(&Page::VersionControl), "{words}");
    }
    assert!(pages("Paketzug").iter().all(|p| *p == Page::Keymap));
    assert!(nearest_words("Zeilenabstnd").contains(&"zeilenabstand".to_owned()));
    let space = ferris_idea_ui::keymap::Keystroke::parse("control SPACE").unwrap();
    let taken = macos_reserved_note(&[ferris_idea_ui::keymap::Shortcut::Keyboard {
        first: space,
        second: None,
    }]);
    let said = "⌃Space wird von macOS verwendet (die vorherige Eingabequelle)";
    assert_eq!(taken.as_deref(), Some(said));
    ferris_idea_i18n::set_language("en");
    assert_eq!(Page::Keymap.shown(), "Keymap");
    assert!(!pages("zeilenabstand").contains(&Page::Font));
}

/// SPEC-0388 behaviour 64: where a page's settings are kept, with what no project can do, is read
/// whole at 150 % in a small window, in every language and beside the buttons of the header.
#[gpui::test]
fn the_line_of_a_page_is_read_whole_in_every_language(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder().join("page-lines");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    // A switch that is on: "Reset Page…" takes its place from the sentence.
    let mut ide = ferris_idea_core::IdeSettings::default();
    ide.mcp.http = true;
    cx.update(|cx| {
        cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(UserKeymapFile(dir.join("keymap.toml")));
        cx.set_global(CurrentIdeSettings(ide));
    });
    let root = dir.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(760.)));
    bench.update(cx, |b, cx| b.set_ide_zoom(150, cx));
    let draw = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    for tag in ["en", "de", "zh-CN", "bg"] {
        ferris_idea_i18n::set_language(tag);
        for page in Page::ALL {
            bench.update_in(cx, |b, window, cx| b.open_settings(page, window, cx));
            draw(cx);
            let (drawn, needed, whole, reset) = cx.update(|window, _| {
                assert!((window.zoom() - 1.5).abs() < 0.01);
                let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
                let find = |id: &str| tree.iter().find(|n| n.test_id() == Some(id));
                let line = find("settings-page-scope").expect("the line");
                let (at, seen) = (line.bounds(), line.visible_bounds.expect("in view"));
                let text = line.name().unwrap().to_owned();
                assert_eq!(text, page.scope_shown());
                let run = gpui::TextRun {
                    len: text.len(),
                    font: window.text_style().font(),
                    color: Default::default(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let size = window.rem_size() * 0.75;
                let lines = window
                    .text_system()
                    .shape_text(text.into(), size, &[run], Some(gpui::px(at.w)), None)
                    .unwrap();
                let height = lines.iter().map(|l| l.size(gpui::px(14.)).height);
                let needed = height.fold(gpui::px(0.), |a, b| a + b);
                let whole = (seen.h - at.h).abs() < 0.6 && (seen.w - at.w).abs() < 0.6;
                let reset = find("settings-restore-defaults").is_some();
                (at.h, f32::from(needed), whole, reset)
            });
            assert!(
                whole && drawn > needed - 0.6,
                "{tag}, {page:?}: {drawn} of {needed} points high, whole: {whole}"
            );
            if page == Page::AgentRights {
                assert!(reset, "{tag}: with the button");
                assert!(drawn < 42.6, "{tag}: {drawn} points taken from the table");
            }
        }
    }
    ferris_idea_i18n::set_language("en");
    bench.update(cx, |b, cx| b.set_ide_zoom(100, cx));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0369 behaviours 11 and 14: the connection dialog, a note that stands in it included, follows
/// a change of the language while it is open; its fields keep their places and what is typed.
#[gpui::test]
fn the_connection_dialog_follows_the_language(cx: &mut TestAppContext) {
    use ferris_idea_database::SslMode;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ferris_idea_i18n::set_language("en");
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = folder().join("connection");
    std::fs::create_dir_all(&root).unwrap();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(gpui::px(1372.), gpui::px(885.)));
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the dialog is open");
    dialog.update(cx, |d, cx| {
        d.set_field(
            "URL",
            "postgresql://ada@db.example/shop?sslmode=require",
            cx,
        );
        d.apply_url_field(cx);
        assert_eq!(d.note().unwrap().0, "Fields taken from the URL");
        d.set_ssl(SslMode::Require, cx);
    });
    let drawn = |tag: &str, cx: &mut VisualTestContext| {
        ferris_idea_i18n::set_language(tag);
        bench.update(cx, |_, cx| cx.notify());
        dialog.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the drawn dialog");
            (tree.iter().filter_map(|n| n.name().map(str::to_owned))).collect::<Vec<_>>()
        })
    };
    for (tag, note, names) in [
        (
            "de",
            "Felder aus der URL übernommen",
            ["Verbindung testen", "Speichern", "verify-full verwenden"],
        ),
        (
            "zh-CN",
            "已从 URL 填写字段",
            ["测试连接", "保存", "使用 verify-full"],
        ),
        (
            "bg",
            "Полетата са взети от URL",
            [
                "Проверка на връзката",
                "Запазване",
                "Използване на verify-full",
            ],
        ),
    ] {
        let shown = drawn(tag, cx);
        for name in names {
            assert!(
                shown.iter().any(|n| n == name),
                "{tag}: {name} in {shown:?}"
            );
        }
        dialog.update(cx, |d, cx| {
            assert_eq!(d.note().unwrap(), (note.to_owned(), false));
            assert_eq!(d.form(cx).host, "db.example");
        });
    }
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0369 behaviour 3: the folders of the Database tree are worded in the language, their test
/// ids stay the English words.
#[gpui::test]
fn the_database_folders_keep_their_test_ids_in_german(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ferris_idea_i18n::set_language("de");
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = folder().join("database");
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    let file = root.join("shop.db");
    let made = std::process::Command::new("sqlite3")
        .arg(&file)
        .arg("create table item(id integer primary key);")
        .status();
    if !made.is_ok_and(|status| status.success()) {
        eprintln!("skipped: no sqlite3 program");
        ferris_idea_i18n::set_language("en");
        return;
    }
    std::fs::write(
        root.join(".ferris-idea/connections.toml"),
        format!(
            "[[connection]]\nid = \"shop\"\nname = \"shop\"\ndialect = \"sqlite\"\npath = {file:?}\n"
        ),
    )
    .unwrap();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(gpui::px(1372.), gpui::px(885.)));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateDatabaseToolWindow", window, cx)
    });
    let drawn = |id: &str, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the drawn window");
            let node = tree.iter().find(|n| n.test_id() == Some(id));
            node.and_then(|n| Some((n.name().map(str::to_owned), n.visible_bounds?)))
        })
    };
    let (_, arrow) = drawn("db-arrow-shop", cx).expect("the connection has an arrow");
    let middle = gpui::point(
        gpui::px(arrow.x + arrow.w / 2.),
        gpui::px(arrow.y + arrow.h / 2.),
    );
    cx.simulate_click(middle, gpui::Modifiers::none());
    let (name, _) = drawn("db-row-tables", cx).expect("the folder keeps its id");
    let shown = ferris_idea_i18n::message("database-tables");
    assert_eq!(name.as_deref(), Some(shown.as_str()));
    assert_ne!(shown, "tables");
    assert!(drawn("db-arrow-tables", cx).is_some());
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0315 AK-9, SPEC-0369 behaviour 3: the Inspections page names them in the window's
/// language, and Settings and Search Everywhere find one by that name and by the English one.
#[gpui::test]
fn the_inspections_are_named_and_found_in_the_windows_language(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder().join("inspections");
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

    bench.update_in(cx, |b, window, cx| {
        b.open_inspection_settings(Some("java.unused-local"), window, cx)
    });
    let title = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            let node = tree
                .iter()
                .find(|n| n.test_id() == Some("settings-inspection-name"));
            node.and_then(|n| n.name()).map(str::to_owned)
        })
    };
    assert_eq!(
        title(cx).as_deref(),
        Some("Nicht verwendete lokale Variable")
    );
    for query in ["Nicht verwendete lokale", "unused local variable"] {
        // Opened anew, its search is empty.
        bench.update_in(cx, |b, window, cx| {
            b.open_inspection_settings(None, window, cx)
        });
        cx.run_until_parked();
        cx.simulate_input(query);
        cx.run_until_parked();
        let dialog = bench
            .read_with(cx, |b, _| b.settings_dialog())
            .expect("the settings dialog");
        let found = dialog.read_with(cx, |v, _| v.inspection_ids());
        assert!(found.contains(&"java.unused-local"), "{query}: {found:?}");
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
    }
    assert!(bench.read_with(cx, |b, _| b.settings_dialog()).is_none());

    for query in ["Größe mit null", "Size compared with zero"] {
        bench.update_in(cx, |b, window, cx| {
            b.menu_action("SearchEverywhere", window, cx)
        });
        let popup = bench
            .read_with(cx, |b, _| b.everywhere())
            .expect("the popup");
        popup.update(cx, |v, cx| v.set_query(query, cx));
        let started = std::time::Instant::now();
        let wanted = "Größe mit null verglichen (Java)";
        loop {
            cx.run_until_parked();
            let first = popup.read_with(cx, |v, _| match v.results().selected_row() {
                Some(ferris_idea_workbench::everywhere_model::Row::Action(a)) => {
                    Some(a.name.clone())
                }
                _ => None,
            });
            if first.as_deref() == Some(wanted) {
                break;
            }
            assert!(started.elapsed().as_secs() < 30, "{query}: {first:?}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        cx.simulate_keystrokes("enter");
        assert_eq!(
            title(cx).as_deref(),
            Some("Größe mit null verglichen"),
            "{query}"
        );
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0315 AK-10, AK-11: the Inspections page in every language, at 100 % and 150 %, in a usual
/// and in a small window: one line per row, no text over another, the selected row, its severity
/// and Reset in view; its long description rolls by keys and by the wheel; the list is worked with
/// keys alone and with the mouse alone.
#[gpui::test]
fn the_inspections_page_keeps_one_line_per_row_in_every_language(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder().join("inspection-rows");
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

    /// The bounds, the visible part and the checked state of the nodes whose test id begins so.
    type Seen = (String, [f32; 4], Option<[f32; 4]>, Option<bool>);
    fn seen(prefix: &str, cx: &mut VisualTestContext) -> Vec<Seen> {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter_map(|n| {
                    let id = n.test_id().filter(|id| id.starts_with(prefix))?;
                    let b = n.bounds();
                    Some((
                        id.to_owned(),
                        [b.x, b.y, b.x + b.w, b.y + b.h],
                        n.visible_bounds.map(|v| [v.x, v.y, v.x + v.w, v.y + v.h]),
                        n.checked(),
                    ))
                })
                .collect()
        })
    }
    fn one(id: &str, cx: &mut VisualTestContext) -> Seen {
        let found = seen(id, cx).into_iter().find(|n| n.0 == id);
        found.unwrap_or_else(|| panic!("{id} is not drawn"))
    }
    let whole = |n: &Seen| {
        n.2.is_some_and(|v| (0..4).all(|i| (v[i] - n.1[i]).abs() < 0.6))
    };
    let inside = |a: &[f32; 4], b: &[f32; 4]| {
        a[0] >= b[0] - 0.6 && a[1] >= b[1] - 0.6 && a[2] <= b[2] + 0.6 && a[3] <= b[3] + 0.6
    };

    // The system tells the pointer's place in the window's own points, before the zoom.
    let pointer = |v: &[f32; 4], zoom: u16| {
        let own = |a: f32, b: f32| gpui::px((a + b) / 2. * f32::from(zoom) / 100.);
        gpui::point(own(v[0], v[2]), own(v[1], v[3]))
    };

    const LONG: &str = "python.method-could-be-static";
    for (tag, zoom, width, height) in ["de", "bg", "en", "zh-CN"].into_iter().flat_map(|tag| {
        [(150, 1440., 900.), (150, 1100., 760.)]
            .into_iter()
            .chain([(100, 1440., 900.), (100, 1100., 760.)])
            .map(move |(zoom, w, h)| (tag, zoom, w, h))
    }) {
        let at = format!("{tag}, {zoom} %, {width} x {height}");
        ferris_idea_i18n::set_language(tag);
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(height)));
        // The window has its zoom before the page opens, as a person's has.
        bench.update_in(cx, |b, _, cx| b.set_ide_zoom(zoom, cx));
        seen("", cx);
        bench.update_in(cx, |b, window, cx| {
            b.open_inspection_settings(Some(LONG), window, cx)
        });
        let dialog = one("settings-dialog", cx);
        let points = width * 100. / f32::from(zoom);
        assert!(dialog.1[2] <= points, "{at}: the zoom is on: {dialog:?}");

        let rows = seen("settings-inspection-row-", cx);
        let texts: Vec<&Seen> = rows
            .iter()
            // The rows themselves, which have a checked state, hold their texts.
            .filter(|n| n.3.is_none())
            .collect();
        assert!(texts.len() >= 100, "{at}: {} texts", texts.len());
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                let apart = a.1[2] <= b.1[0] + 0.6
                    || b.1[2] <= a.1[0] + 0.6
                    || a.1[3] <= b.1[1] + 0.6
                    || b.1[3] <= a.1[1] + 0.6;
                assert!(apart, "{at}: {a:?} over {b:?}");
            }
        }
        for id in ["settings-inspection-reset", "settings-inspection-severity"] {
            let n = one(id, cx);
            assert!(whole(&n) && inside(&n.1, &dialog.1), "{at}: {n:?}");
        }
        let row = one(&format!("settings-inspection-row-{LONG}"), cx);
        assert!(whole(&row), "{at}: the selected row is in view: {row:?}");

        // The description rolls to its end by Page Down and back by the wheel.
        const ABOUT: &str = "settings-inspection-about";
        let top = one(ABOUT, cx);
        if !whole(&top) {
            for _ in 0..40 {
                cx.simulate_keystrokes("pagedown");
            }
            let end = one(ABOUT, cx);
            let v = end.2.expect("the end is in view");
            assert!((v[3] - end.1[3]).abs() < 0.6, "{at}: the last line {end:?}");
            assert!(end.1[1] < top.1[1], "{at}: rolled {end:?}");
            let over = pointer(&v, zoom);
            cx.simulate_mouse_move(over, None, gpui::Modifiers::none());
            cx.simulate_event(gpui::ScrollEvent {
                position: over,
                delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(5000.))),
                ..Default::default()
            });
            assert_eq!(one(ABOUT, cx).1, top.1, "{at}: rolled back");
        } else {
            assert!(zoom == 100, "{at}: a long description at 150 % rolls");
        }
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(bench.read_with(cx, |b, _| b.settings_dialog()).is_none());
    }

    // Keys alone, then the mouse alone: off, another severity, back to the default.
    ferris_idea_i18n::set_language("de");
    bench.update_in(cx, |b, _, cx| b.set_ide_zoom(150, cx));
    seen("", cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_inspection_settings(None, window, cx)
    });
    let state = |cx: &mut VisualTestContext| {
        let rows = seen("settings-inspection-row-", cx);
        let on = rows.iter().find(|n| n.3.is_some()).expect("a row").3;
        let level = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            let n = tree
                .iter()
                .find(|n| n.test_id() == Some("settings-inspection-severity"));
            n.and_then(|n| n.name()).unwrap_or_default().to_owned()
        });
        (on.unwrap(), level)
    };
    let first = seen("settings-inspection-check-", cx).remove(0).0;
    let begin = state(cx);
    assert_eq!(begin, (true, "Warnung".to_owned()));
    cx.simulate_keystrokes("space enter");
    assert_eq!(state(cx), (false, "Schwache Warnung".to_owned()));
    cx.simulate_keystrokes("delete");
    assert_eq!(state(cx), begin);
    let mut click = |id: &str| {
        let v = one(id, cx).2.expect("in view");
        let at = pointer(&v, 150);
        cx.simulate_click(at, gpui::Modifiers::none());
        state(cx)
    };
    assert_eq!(click(&first), (false, "Warnung".to_owned()));
    let quiet = (false, "Schwache Warnung".to_owned());
    assert_eq!(click("settings-inspection-severity"), quiet);
    assert_eq!(click("settings-inspection-reset"), begin);

    bench.update_in(cx, |b, _, cx| b.set_ide_zoom(100, cx));
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0369 behaviour 14: a finding is read in the window's language in the Problems window and
/// in the tip at the caret; the finding itself, which MCP answers and exports give, stays English.
#[gpui::test]
fn a_finding_is_read_in_german_and_answered_in_english(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder().join("findings");
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let source = "class A {\n    void f() {\n        int unused = 1;\n    }\n}\n";
    std::fs::write(root.join("A.java"), source).unwrap();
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
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("A.java"), window, cx);
        b.menu_action("ActivateProblemsViewToolWindow", window, cx);
    });

    let wanted = "Die Variable 'unused' wird nie verwendet";
    let started = std::time::Instant::now();
    let row = loop {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let names: Vec<String> = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter(|n| n.test_id().is_some_and(|id| id.starts_with("problem-")))
                .filter_map(|n| n.name().map(str::to_owned))
                .collect()
        });
        if let Some(row) = names.iter().find(|n| n.contains(wanted)) {
            break row.clone();
        }
        assert!(started.elapsed().as_secs() < 30, "{names:?}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(row, format!("Ferris IDEA: {wanted} :3"));

    let at = source.find("unused").unwrap();
    bench.update_in(cx, |b, window, cx| {
        b.focus_editor(window, cx);
        b.active_editor_entity()
            .expect("the editor")
            .update(cx, |e, cx| e.select_range(at..at, cx));
        b.menu_action("ShowErrorDescription", window, cx);
    });
    cx.run_until_parked();
    // The status bar repeats the finding at the caret.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bar: Vec<String> = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
        tree.iter()
            .filter_map(|n| n.name().map(str::to_owned))
            .filter(|n| n.contains("unused"))
            .collect()
    });
    assert!(!bar.iter().any(|n| n.contains("is never used")), "{bar:?}");
    let tip = format!("{:?}", bench.read_with(cx, |b, _| b.doc_blocks()));
    assert!(tip.contains(wanted), "{tip}");
    assert!(!tip.contains("is never used"), "{tip}");

    // What the inspections give to a program, in the same German process.
    let found =
        ferris_idea_languages::inspections::file_findings_as_diagnostics(&root.join("A.java"));
    assert!(
        found
            .iter()
            .any(|d| d.message == "Variable 'unused' is never used"),
        "{found:?}"
    );
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0369 behaviour 14: why the engine cannot be reached is read in German, the engine's own
/// words stay inside, and the error itself, which MCP answers give, is English.
#[gpui::test]
fn an_engine_error_is_read_in_german_and_answered_in_english(cx: &mut TestAppContext) {
    use ferris_idea_workbench::ContainersView;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ferris_idea_i18n::set_language("de");
    let error = ferris_idea_containers::DockerError::Connect(
        "unix:///run/none.sock".into(),
        "no such file".into(),
    );
    let (view, cx) = cx.add_window_view(|_, cx| ContainersView::new(cx));
    view.update(cx, |v, cx| v.show_docker(Err(error.to_string()), cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let shown = view.read_with(cx, |v, _| v.texts().join("\n"));
    assert!(
        shown.contains("Docker unter unix:///run/none.sock ist nicht erreichbar"),
        "{shown}"
    );
    assert!(shown.contains("no such file"), "{shown}");
    assert!(!shown.contains("cannot reach Docker"), "{shown}");
    assert_eq!(
        error.to_string(),
        "cannot reach Docker at unix:///run/none.sock: no such file"
    );
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0369 behaviour 14: why an entry of the Memory file is left out is read in German with the
/// file and the entry named; the store's own sentence, which agents get, stays English.
#[gpui::test]
fn a_problem_of_the_memory_file_is_read_in_german(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder().join("memory");
    let _ = std::fs::remove_dir_all(&dir);
    let (root, settings) = (dir.join("project"), dir.join("settings"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&settings).unwrap();
    let grant = settings.join(ferris_idea_core::GRANT_FILE);
    let file = ferris_idea_core::memory::memory_file(&grant);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        "next_id = 2\n[[entry]]\nid = \"m1\"\nlayer = \"user\"\nkind = \"convention\"\n\
         text = \"x\"\ncreated = 1\nupdated = 1\nby = \"user\"\ntrust = \"sure\"\n",
    )
    .unwrap();
    ferris_idea_i18n::set_language("de");
    let window = cx.add_window(|_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    bench.update(cx, |b, _| b.use_memory_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Memory", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.memory_tool())
        .expect("the Memory window");
    let mut said = None;
    for _ in 0..50 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        said = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .find(|n| n.test_id() == Some("memory-problem-0"))
                .and_then(|n| n.name().map(str::to_owned))
        });
        if said.is_some() && tool.read_with(cx, |t, _| t.loaded()) {
            break;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    let said = said.expect("the problem of the file is shown");
    assert!(said.contains("Eintrag m1 wird ausgelassen"), "{said}");
    assert!(said.contains(&file.display().to_string()), "{said}");
    assert!(!said.contains("is left out"), "{said}");
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0369 behaviours 14 and 33: a changed host key is read in German, as strictly as in English,
/// with the host as it is; the error itself, which MCP answers give, stays English.
#[gpui::test]
fn a_changed_host_key_is_read_in_german(cx: &mut TestAppContext) {
    use ferris_idea_workbench::RemoteView;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ferris_idea_i18n::set_language("de");
    let error = ferris_idea_remote::RemoteError::HostKeyChanged("me@box".into());
    let (view, cx) = cx.add_window_view(|_, cx| RemoteView::new(cx));
    view.update(cx, |v, cx| v.show_error(error.to_string(), cx));
    let shown = view.read_with(cx, |v, _| v.error().map(str::to_owned));
    assert_eq!(
        shown.as_deref(),
        Some(
            "me@box: Der Host-Schlüssel hat sich seit der letzten Verbindung GEÄNDERT. Es wurde \
             nichts gesendet. Vor dem Aktualisieren von known_hosts beim Besitzer des Hosts \
             nachfragen"
        )
    );
    assert!(error.to_string().contains("CHANGED"), "{error}");
    ferris_idea_i18n::set_language("en");
}

/// A project window in German with `files` in its folder, and the dialogs' settings kept there.
fn german_project<'a>(
    name: &str,
    files: &[(&str, &str)],
    cx: &'a mut TestAppContext,
) -> (gpui::Entity<WorkbenchView>, &'a mut VisualTestContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let dir = folder().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    for (file, text) in files {
        std::fs::write(root.join(file), text).unwrap();
    }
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
    (bench, cx)
}

/// SPEC-0369 behaviour 14: the headings of the Search Everywhere list are in the window's language.
#[gpui::test]
fn the_headings_of_search_everywhere_are_german(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let source = "class SettingsPanel {\n    // settings\n}\n";
    let (bench, cx) = german_project("headings", &[("SettingsPanel.java", source)], cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("SearchEverywhere", window, cx)
    });
    let popup = bench
        .read_with(cx, |b, _| b.everywhere())
        .expect("the popup");
    popup.update(cx, |v, cx| v.set_query("settings", cx));
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let names: Vec<String> = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter(|n| n.test_id().is_some_and(|id| id.starts_with("ew-row-")))
                .filter_map(|n| n.name().map(str::to_owned))
                .collect()
        });
        let english = ["Files", "Symbols", "Actions"];
        assert!(
            !names.iter().any(|n| english.contains(&n.as_str())),
            "{names:?}"
        );
        if ["Dateien", "Symbole", "Aktionen"]
            .iter()
            .all(|wanted| names.iter().any(|n| n == wanted))
        {
            break;
        }
        assert!(started.elapsed().as_secs() < 30, "{names:?}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0369 behaviour 14: why the page Build Tools names a JDK is read in German.
#[gpui::test]
fn why_a_jdk_was_chosen_is_read_in_german(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    // The project asks for the Java of a JDK this computer has.
    let here = ferris_idea_core::java_environment(&ferris_idea_core::JavaSearch::from_env(
        &folder().join("jdk-none"),
    ));
    let Some(feature) = here.selected.and_then(|i| here.jdks[i].feature) else {
        eprintln!("skipped: this computer has no JDK");
        return;
    };
    let version = format!("{feature}\n");
    let (bench, cx) = german_project("jdk", &[(".java-version", &version)], cx);
    bench.update_in(cx, |view, window, cx| {
        view.open_settings(Page::BuildTools, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench
        .read_with(cx, |view, _| view.settings_dialog())
        .expect("the settings dialog");
    let shown = dialog.read_with(cx, |v, _| format!("{:?}", v.info()));
    let wanted = format!("passt zum Java {feature} des Projekts");
    assert!(shown.contains(&wanted), "{shown}");
    assert!(!shown.contains("the project's Java"), "{shown}");
    ferris_idea_i18n::set_language("en");
}

/// German for the tests of the SSH sentences, chosen as the application does at its start.
fn german() {
    ferris_idea_workbench::language::apply_at_start(&ferris_idea_core::IdeSettings::default());
    ferris_idea_i18n::set_language("de");
}

/// SPEC-0369 behaviour 14: why an SSH connection failed and why a remote write did nothing are
/// read in German in the Open Remote window, with host and path as they are; the errors
/// themselves, which MCP answers and the log give, stay English.
#[gpui::test]
fn why_an_ssh_connection_failed_is_read_in_german(cx: &mut TestAppContext) {
    use ferris_idea_remote::RemoteError;
    use ferris_idea_workbench::RemoteView;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    german();
    let (view, cx) = cx.add_window_view(|_, cx| RemoteView::new(cx));
    let host = || "me@box".to_owned();
    for (error, english, german) in [
        (
            RemoteError::AuthRequired(host()),
            "me@box: login refused. Ferris IDEA uses your SSH keys and agent only; add a key (`ssh-add`) or an IdentityFile in ~/.ssh/config",
            "me@box: Anmeldung abgelehnt. Ferris IDEA verwendet nur Ihre SSH-Schlüssel und Ihren Agent; fügen Sie einen Schlüssel hinzu (`ssh-add`) oder eine IdentityFile in ~/.ssh/config",
        ),
        (
            RemoteError::Unreachable(host(), "Connection refused".into()),
            "me@box: cannot reach the host: Connection refused",
            "me@box: Der Host ist nicht erreichbar: Connection refused",
        ),
        (
            RemoteError::TimedOut(host(), 10),
            "me@box: no answer within 10 s",
            "me@box: keine Antwort innerhalb von 10 s",
        ),
        (
            RemoteError::Changed {
                path: "/srv/a.txt".into(),
                expected: "1".into(),
                host: "2".into(),
            },
            "conflict: /srv/a.txt changed on the host since it was read (expected stamp 1, host stamp 2); nothing was written",
            "Konflikt: /srv/a.txt wurde seit dem Lesen auf dem Host geändert (erwarteter Stempel 1, Stempel des Hosts 2); nichts wurde geschrieben",
        ),
    ] {
        view.update(cx, |v, cx| v.show_error(error.to_string(), cx));
        let shown = view.read_with(cx, |v, _| v.error().map(str::to_owned));
        assert_eq!(shown.as_deref(), Some(german));
        assert_eq!(error.to_string(), english);
    }
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0369 behaviours 14 and 33: a database row says in German why its SSH tunnel did not open,
/// the security sentences as strictly as in English; the session's error stays English.
#[test]
fn why_a_database_tunnel_did_not_open_is_read_in_german() {
    use ferris_idea_remote::RemoteError;
    use ferris_idea_workbench::db_tree_model::short_error;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    german();
    let told = |error: &RemoteError| {
        format!(
            "connection `shop`: SSH tunnel: {}",
            ferris_idea_database::Tunnel::explain(error)
        )
    };
    let changed = told(&RemoteError::HostKeyChanged("me@box".into()));
    assert_eq!(
        short_error(&changed),
        "SSH-Tunnel: me@box: Der Host-Schlüssel hat sich seit der letzten Verbindung GEÄNDERT. \
         Es wurde nichts gesendet. Vor dem Aktualisieren von known_hosts beim Besitzer des Hosts \
         nachfragen"
    );
    assert!(changed.contains("CHANGED"), "{changed}");
    let refused = short_error(&told(&RemoteError::AuthRequired("me@box".into())));
    assert!(
        refused.starts_with("SSH-Tunnel: me@box: Anmeldung abgelehnt."),
        "{refused}"
    );
    let classical = told(&RemoteError::NoPqKex("bastion".into()));
    assert_eq!(
        short_error(&classical),
        "SSH-Tunnel: Der SSH-Host `bastion` bietet keinen Post-Quanten-Schlüsselaustausch. Ferris \
         IDEA öffnet SSH-Tunnel nur mit Post-Quanten-Schutz (ADR-0025): Aktualisieren Sie OpenSSH \
         auf dem SSH-Host auf 9.0 oder neuer (ML-KEM ab 9.9). An die Datenbank wurde nichts \
         gesendet."
    );
    assert!(classical.contains("Nothing was sent to the database."));
    ferris_idea_i18n::set_language("en");
}

/// SPEC-0369 behaviours 14 and 33: what Git's report says about SSH is German, both the refusal
/// and the notice of a classical key exchange; the outcome agents get stays English.
#[test]
fn what_git_says_about_ssh_is_read_in_german() {
    use ferris_idea_remote::RemoteError;
    use ferris_idea_workbench::vcs_ops_model::{fetch_report, push_report};
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    german();
    let refusal = RemoteError::NoPqKex("the remote".into()).to_string();
    let mut outcome = ferris_idea_vcs::RemoteOutcome {
        ok: false,
        command: Vec::new(),
        updates: Vec::new(),
        auth_required: false,
        ssh_refusal: Some(refusal.clone()),
        timed_out: false,
        messages: String::new(),
        pq: None,
        pq_notice: None,
    };
    let said = push_report(&Ok(outcome.clone()), 1);
    assert!(
        said.contains("das Remote: Der Host bietet keinen Post-Quanten-Schlüsselaustausch"),
        "{said}"
    );
    assert!(said.contains("es wurde nichts gesendet"), "{said}");
    assert_eq!(outcome.ssh_refusal, Some(refusal));

    outcome.ok = true;
    outcome.ssh_refusal = None;
    outcome.pq = Some(false);
    let notice = ferris_idea_remote::classic_kex_notice(
        &["ssh.dev.azure.com".to_owned()],
        &["diffie-hellman-group14-sha256".to_owned()],
    );
    outcome.pq_notice = Some(notice.clone());
    let said = fetch_report(&Ok(outcome.clone()));
    assert!(
        said.contains("Git über SSH zu ssh.dev.azure.com hat den klassischen Schlüsselaustausch"),
        "{said}"
    );
    assert!(!said.contains("Recorded traffic"), "{said}");
    assert_eq!(outcome.pq_notice, Some(notice));
    ferris_idea_i18n::set_language("en");
}
