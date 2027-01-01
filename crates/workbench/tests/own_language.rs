//! A language of the person's own in the windows (`SPEC-0369` AK-20, AK-26, AK-27, behaviours 30,
//! 36 to 38): shown from the first window on, left with one key or one menu entry from everywhere,
//! never shown when another program wrote its file. The language is one value for the process, so
//! these tests have a program of their own; the user's settings are never read or written.

#![cfg(target_os = "macos")]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use ferris_idea_core::own_languages::Store;
use ferris_idea_i18n::{self as i18n, Catalog, own_in_use, syntax};
use ferris_idea_workbench::appearance::{
    IdeSettingsFile, ThemeFile, apply_saved_settings, ide_settings, set_ide_settings,
};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::project_windows::{QuitsInHarness, RecentProjectsFile};
use ferris_idea_workbench::semantics::{self, Rect};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, show, welcome_window};
use ferris_idea_workbench::window_menu::InWindow;
use ferris_idea_workbench::{WorkbenchView, drawn_prompt, language, menu_bar, trust_model};
use gpui::{
    Entity, Modifiers, PromptLevel, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    point, px, size,
};

/// The language is one value for the process: the tests of this file take turns.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

const FILE: &str = "de-mine";
const TEN_SECONDS: Duration = Duration::from_secs(10);

/// An own language based on German in which every text it may have reads `OWN`.
fn own_texts() -> String {
    let mut text = "### ferris-idea: language\n### format: 1\n### tag: de\n### name: Mine\n\
                    ### based-on: de\n"
        .to_owned();
    for (id, variables) in syntax::messages(i18n::SOURCE) {
        // A text has every value its English one has, so the others stay German.
        if variables.is_empty() && !id.contains('.') {
            text.push_str(&format!("\n{id} = OWN\n"));
        }
    }
    text
}

/// A test's own folder and settings, with the menu in the window, `own` stored as the person
/// confirmed it, and the setting that names it.
fn folder(tag: &str, own: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-own-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(dir.join("project/notes.txt"), "one\n").unwrap();
    let dir = dir.canonicalize().unwrap();
    Store::in_settings(&dir)
        .save(FILE, own.as_bytes(), false)
        .unwrap();
    std::fs::write(
        dir.join("settings.toml"),
        format!("[appearance]\nlanguage = \"own:{FILE}\"\n\n[terminal]\nshell = \"/bin/sh\"\n"),
    )
    .unwrap();
    i18n::set_language("en");
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let d = dir.clone();
    cx.update(move |cx| {
        cx.set_global(InWindow(true));
        cx.set_global(IdeSettingsFile(d.join("settings.toml")));
        cx.set_global(ThemeFile(d.join("theme")));
        cx.set_global(UserKeymapFile(d.join("keymap.toml")));
        cx.set_global(RecentProjectsFile(d.join("recent-projects")));
        cx.set_global(WelcomePluginsDir(d.join("plugins")));
        cx.set_global(QuitsInHarness::default());
        // Cargo runs every program with FERRIS_IDEA_LANG=en.
        cx.set_global(language::Override(None));
        apply_saved_settings(cx);
        language::way_back::install(cx);
    });
    cx.executor().allow_parking();
    dir
}

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| language::start(TEN_SECONDS, cx));
}

fn project(
    dir: &Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = dir.join("project");
    ferris_idea_core::trust::trust_for_process(&root);
    let file = root.join("notes.txt");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    cx.update(|window, _| window.activate_window());
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    (bench, cx)
}

/// Every name, value and tooltip the window tells of.
fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
        tree.iter()
            .flat_map(|n| [n.name(), n.raw_value()])
            .map(|text| text.unwrap_or("").to_owned())
            .collect()
    })
}

fn speaks_own(cx: &mut VisualTestContext) -> bool {
    !own_ids(cx).is_empty()
}

/// The ids of the elements that show a text of the own language.
fn own_ids(cx: &mut VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
        tree.iter()
            .filter(|n| [n.name(), n.raw_value()].contains(&Some("OWN")))
            .map(|n| n.test_id().unwrap_or("without an id").to_owned())
            .collect()
    })
}

/// The place of the element whose name begins with `start`.
fn named(start: &str, cx: &mut VisualTestContext) -> Option<Rect> {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let tree = semantics::tree(semantics::window_id(window))?;
        let found = tree
            .iter()
            .find(|n| n.name().is_some_and(|name| name.starts_with(start)));
        found
            .and_then(|n| n.visible_bounds)
            .filter(|r| r.w > 0. && r.h > 0.)
    })
}

fn by_id(id: &str, cx: &mut VisualTestContext) -> Rect {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
        let found = tree.iter().find(|n| n.test_id() == Some(id));
        found.and_then(|n| n.visible_bounds).expect("to be seen")
    })
}

fn click(r: Rect, cx: &mut VisualTestContext) {
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

/// The window speaks German, the setting says so, and the own language is where it was.
fn back_in_german(dir: &Path, cx: &mut VisualTestContext) {
    assert!(own_in_use().is_none());
    assert_eq!(i18n::current_language(), "de");
    assert_eq!(own_ids(cx), [""; 0], "the next frame has no text of it");
    let saved = ferris_idea_core::load_ide_settings(&dir.join("settings.toml"));
    assert_eq!(saved.appearance.language, "de");
    assert!(Store::in_settings(dir).read(FILE).is_ok(), "it is kept");
}

/// Chooses the own language again, as Settings does, and waits until it shows.
fn again(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let mut settings = ide_settings(cx);
        settings.appearance.language = format!("own:{FILE}");
        set_ide_settings(settings, cx).unwrap();
    });
    let end = Instant::now() + TEN_SECONDS;
    while own_in_use().is_none() {
        assert!(Instant::now() < end, "the own language is not used");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(speaks_own(cx));
}

/// AK-26: the key leads back from the editor, the terminal and under an open question, which
/// stays open and unanswered.
#[gpui::test]
fn the_key_leads_back_from_everywhere_in_the_project(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("project", &own_texts(), cx);
    cx.update(|cx| cx.set_prompt_builder(drawn_prompt::renderer));
    start(cx);
    assert_eq!(own_in_use().unwrap().file, FILE);
    let (bench, cx) = project(&dir, cx);
    assert!(speaks_own(cx), "from the first frame on");

    cx.simulate_keystrokes("ctrl-alt-shift-0");
    back_in_german(&dir, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    let said = bench.read_with(cx, |b, _| b.status_answer()).unwrap().text;
    assert!(
        said.starts_with("Das Fenster spricht wieder Deutsch."),
        "{said}"
    );
    assert!(
        said.contains("Mine") && said.contains("Erscheinungsbild"),
        "{said}"
    );

    // A terminal with a shell in it has the keys.
    again(cx);
    cx.simulate_keystrokes("alt-f12");
    let in_terminal = cx.update(|window, cx| {
        let terminal = bench.read(cx).terminal();
        terminal.is_some_and(|t| t.read(cx).focus().is_focused(window))
    });
    assert!(in_terminal);
    cx.simulate_keystrokes("ctrl-alt-shift-0");
    back_in_german(&dir, cx);

    // A question: it says what it said, and the key answers nothing.
    again(cx);
    let (title, detail) = trust_model::question(Path::new("/work/shop"));
    let answers = trust_model::answers(Path::new("/work/shop"), true);
    let buttons = trust_model::prompt_buttons(&answers);
    let reply = cx.update(|window, cx| {
        window.prompt(PromptLevel::Warning, &title, Some(&detail), &buttons, cx)
    });
    let given = Rc::new(Cell::new(None));
    let slot = given.clone();
    cx.foreground_executor()
        .spawn(async move { slot.set(reply.await.ok()) })
        .detach();
    cx.run_until_parked();
    cx.executor().advance_clock(drawn_prompt::SETTLE);
    // Its words are Ferris IDEA's in the own language, too (behaviour 33).
    assert!(own_in_use().is_some());
    assert!(title.contains("shop") && !title.contains("OWN"), "{title}");
    assert!(!detail.contains("OWN"), "{detail}");
    let own = own_ids(cx);
    assert!(
        own.iter().all(|id| !id.starts_with("native-prompt")),
        "{own:?}"
    );
    cx.simulate_keystrokes("ctrl-alt-shift-0");
    back_in_german(&dir, cx);
    assert_eq!(given.get(), None, "nobody answered");
    let open = cx.update(|window, _| drawn_prompt::shown(window).is_some());
    assert!(open, "the question stays");
    cx.simulate_keystrokes("escape");

    // With a bundled language the key does nothing.
    cx.simulate_keystrokes("ctrl-alt-shift-0");
    back_in_german(&dir, cx);
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-26: the toolkit names the character Shift and 0 type and leaves Shift out of the key.
#[gpui::test]
fn the_digit_key_counts_on_every_layout(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("layout", &own_texts(), cx);
    start(cx);
    let (_bench, cx) = project(&dir, cx);
    let held = Modifiers {
        control: true,
        alt: true,
        shift: true,
        ..Modifiers::default()
    };
    // US and British, German and Nordic, French.
    for key in [")", "=", "0"] {
        cx.simulate_modifiers_change(held);
        cx.simulate_keystrokes(&format!("ctrl-alt-{key}"));
        cx.simulate_modifiers_change(Modifiers::default());
        back_in_german(&dir, cx);
        again(cx);
    }
    // Expand, and a US 0 without Shift, stay what they are.
    for key in ["=", "0", "9"] {
        cx.simulate_keystrokes(&format!("ctrl-alt-{key}"));
        assert!(own_in_use().is_some(), "{key} without Shift");
    }
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-26: the same in the Welcome window and in its Settings dialog, whose keymap gives the key to
/// no action.
#[gpui::test]
fn the_key_leads_back_in_the_welcome_window_and_its_settings(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("welcome", &own_texts(), cx);
    start(cx);
    cx.update(show);
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).unwrap();
    let view = handle.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.update(|window, _| window.activate_window());
    assert!(speaks_own(cx));
    cx.simulate_keystrokes("ctrl-alt-shift-0");
    back_in_german(&dir, cx);

    again(cx);
    view.update_in(cx, |v, window, cx| {
        v.open_settings(Page::Appearance, window, cx)
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-alt-shift-0");
    back_in_german(&dir, cx);
    assert!(view.read_with(cx, |v, _| v.settings_dialog().is_some()));
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-26, behaviour 36: the last entry of the View menu says it in the bundled language and does
/// it, with the mouse alone; the system's menu bar has it too. Without an own language it is gone.
#[gpui::test]
fn the_view_menu_leads_back_with_the_mouse(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("menu", &own_texts(), cx);
    start(cx);
    let (_bench, cx) = project(&dir, cx);
    let entry = "Ihre Sprache „Mine“ ist in Gebrauch: zu Deutsch wechseln";
    let last = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let menus = menu_bar::window_menus(cx);
            let (_, view) = menus.into_iter().find(|(name, _)| *name == "View").unwrap();
            match view.into_iter().last() {
                Some(ferris_idea_workbench::context_menu::MenuEntry::Item(i)) => i.label,
                _ => String::new(),
            }
        })
    };
    assert_eq!(last(cx), entry);
    let button = by_id("main-menu-button", cx);
    click(button, cx);
    let view = by_id("main-menu-View", cx);
    let at = point(px(view.x + 4.), px(view.y + 4.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    // The list is higher than the window: the wheel brings its end.
    let first = named("OWN", cx).expect("an entry of the open menu");
    cx.simulate_event(ScrollEvent {
        position: point(px(view.x + 20.), px(first.y.max(view.y) + 200.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-2000.))),
        ..Default::default()
    });
    let item = named(entry, cx).expect("the last entry");
    click(item, cx);
    back_in_german(&dir, cx);
    assert_ne!(last(cx), entry);
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-20 and behaviour 38: a file another program wrote is not used. The language it is based on
/// shows, and one note says why; the setting stays.
#[gpui::test]
fn a_file_changed_outside_is_not_shown(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("changed", &own_texts(), cx);
    let file = dir.join("languages").join(format!("{FILE}.ftl"));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("= OWN", "= EVIL")).unwrap();
    start(cx);
    assert!(own_in_use().is_none());
    assert_eq!(i18n::current_language(), "de");
    let (bench, cx) = project(&dir, cx);
    assert!(names(cx).iter().all(|n| n != "EVIL" && n != "OWN"));
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    let said = bench.read_with(cx, |b, _| b.status_answer()).unwrap().text;
    let why = "sie wurde außerhalb von Ferris IDEA geändert";
    assert_eq!(
        said,
        format!("Ihre Sprache „Mine“ wird nicht verwendet: {why}")
    );
    let setting = cx.update(|_, cx| ide_settings(cx)).appearance.language;
    assert_eq!(setting, format!("own:{FILE}"));
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Behaviours 10 and 38: one that is not ready in time leaves the bundled language behind it and is
/// switched to when it is; FERRIS_IDEA_LANG never selects one.
#[gpui::test]
fn a_slow_one_shows_when_it_is_ready(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("slow", &own_texts(), cx);
    cx.update(|cx| language::start(Duration::ZERO, cx));
    let end = Instant::now() + TEN_SECONDS;
    while own_in_use().is_none() {
        assert!(Instant::now() < end, "it never shows");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(i18n::message("welcome-open"), "OWN");

    cx.update(|cx| cx.set_global(language::Override(Some("bg".into()))));
    start(cx);
    assert!(own_in_use().is_none());
    assert_eq!(i18n::current_language(), "bg");
    // Nor by its name.
    cx.update(|cx| cx.set_global(language::Override(Some(format!("own:{FILE}")))));
    start(cx);
    assert!(own_in_use().is_none());
    i18n::set_language("en");
    assert_eq!(Catalog::new("de").tag(), "de");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-24: the question before a web address of a preview opens in the browser is Ferris IDEA's in the
/// own language, too, and says so (behaviours 33 and 35).
#[gpui::test]
fn the_link_question_of_a_preview_keeps_its_words(cx: &mut TestAppContext) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder("link", &own_texts(), cx);
    std::fs::write(
        dir.join("project/READ.md"),
        "See [the shop](https://lantern.example/contact).\n",
    )
    .unwrap();
    start(cx);
    let (bench, cx) = project(&dir, cx);
    assert!(own_in_use().is_some());
    bench.update_in(cx, |b, window, cx| {
        b.open(&dir.join("project/READ.md"), window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-alt-5");
    let until = Instant::now() + TEN_SECONDS;
    let link = loop {
        let _ = names(cx);
        let tree = cx.update(|window, _| semantics::tree(semantics::window_id(window)));
        let link = tree.and_then(|t| {
            let link = t.iter().find(|n| n.test_id() == Some("preview-link-0"));
            link.map(|n| n.bounds())
        });
        match link {
            Some(link) => break link,
            None => assert!(Instant::now() < until, "the preview shows its link"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    click(link, cx);
    cx.run_until_parked();
    let (title, detail) = cx.pending_prompt().expect("the question");
    assert_eq!(title, "Diese Adresse im Browser öffnen?");
    assert!(
        detail.contains("https://lantern.example/contact"),
        "{detail}"
    );
    assert!(
        detail.ends_with("Diese Frage steht immer in den Worten von Ferris IDEA."),
        "{detail}"
    );
    // Its answers, too: there is no other Cancel to press.
    assert!(cx.opened_url().is_none());
    cx.simulate_prompt_answer("Abbrechen");
    cx.run_until_parked();
    assert!(cx.opened_url().is_none());
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}
