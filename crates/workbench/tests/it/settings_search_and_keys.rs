//! The search and the keys of the Settings dialog in a window (`SPEC-0388` behaviours 26, 27, 29,
//! 67, 69, 70): a miss says so, Enter in the search never presses, a key changes only its row, Tab
//! never changes the page, the selected row is in view. The dialog has a settings file of its own;
//! the user's settings are never read or written. Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::settings_model::{self, Page};
use ferris_idea_workbench::{KeyZone, SettingsView, WorkbenchView, semantics, settings_rows};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

/// The words a person might type for the fifteen tasks of the inventory of the dialog.
const TASKS: &[&[&str]] = &[
    &["font size", "bigger font", "text size", "zoom"],
    &["shortcut", "keyboard shortcuts", "hotkey", "key binding"],
    &["ai provider", "provider", "claude", "gemini", "codex"],
    &["database", "driver", "jdbc", "data source"],
    &["theme", "dark mode", "dark", "colors"],
    &["remote", "remote host", "ssh", "server"],
    &["permission", "agent permissions", "agent", "allow", "mcp"],
    &["format on save", "on save", "format", "reformat"],
    &["jdk", "java version", "sdk", "java home"],
    &["shell", "zsh", "terminal", "default shell"],
    &[
        "autocomplete",
        "completion",
        "ai completion",
        "suggestions",
        "copilot",
    ],
    &["tab size", "indent", "tabs or spaces", "tab width"],
    &["wrap", "word wrap", "soft wrap", "line length"],
    &["warning", "warnings", "unused", "disable inspection"],
    &["language", "deutsch", "interface language", "locale"],
];

/// More words a developer may type, without a task of their own.
const WORDS: &[&str] = &[
    "auto save",
    "autosave",
    "line numbers",
    "proxy",
    "update",
    "telemetry",
    "git",
    "git user name",
    "docker",
    "python interpreter",
    "node",
    "encoding",
    "line endings",
    "editorconfig",
    "notifications",
    "sound",
    "privacy",
    "api key",
    "token",
    "backup",
    "import settings",
    "color",
    "colour",
    "size font",
    "zeilenumbruch",
    "schrift",
];

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-settings-keys-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Compact mode and the zoom are switches of the whole program and move what a dialog draws. A test
/// that turns them over holds this alone; those that click or measure places share it.
static COMPACT_MODE: std::sync::RwLock<()> = std::sync::RwLock::new(());

pub(super) fn compact_mode_alone() -> std::sync::RwLockWriteGuard<'static, ()> {
    COMPACT_MODE.write().unwrap_or_else(|e| e.into_inner())
}

/// Held by a test that clicks at places: compact mode and the zoom stay as they are meanwhile.
pub(super) fn places_stay() -> std::sync::RwLockReadGuard<'static, ()> {
    COMPACT_MODE.read().unwrap_or_else(|e| e.into_inner())
}

struct Dialog<'a> {
    bench: Entity<WorkbenchView>,
    cx: &'a mut VisualTestContext,
    folders: [PathBuf; 2],
}

impl Drop for Dialog<'_> {
    fn drop(&mut self) {
        for f in &self.folders {
            let _ = std::fs::remove_dir_all(f);
        }
    }
}

impl<'a> Dialog<'a> {
    /// A window with throwaway files of its own for the settings, the theme and the keymap.
    fn new(tag: &str, cx: &'a mut TestAppContext) -> Self {
        let settings = folder(tag);
        let root = folder(&format!("{tag}-project"));
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        cx.update(|cx| {
            cx.set_global(ferris_idea_workbench::keymaps::UserKeymapFile(
                settings.join("keymaps/FerrisIDEA.toml"),
            ));
            cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
            cx.set_global(ThemeFile(settings.join("theme")));
            cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        });
        let at = root.clone();
        let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
        let bench = window.root(cx).unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.simulate_resize(gpui::size(px(1372.), px(860.)));
        let mut d = Dialog {
            bench,
            cx,
            folders: [settings, root],
        };
        d.open(Page::Appearance);
        d
    }

    /// A new dialog on `page`.
    fn open(&mut self, page: Page) -> Entity<SettingsView> {
        self.bench
            .update_in(self.cx, |b, window, cx| b.open_settings(page, window, cx));
        self.cx.run_until_parked();
        self.view()
    }

    fn view(&mut self) -> Entity<SettingsView> {
        self.bench
            .read_with(self.cx, |b, _| b.settings_dialog())
            .expect("Settings is open")
    }

    fn read<T>(&mut self, f: impl FnOnce(&SettingsView) -> T) -> T {
        let v = self.view();
        v.read_with(self.cx, |v, _| f(v))
    }

    fn typed(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// Name, value and bounds of the node `id`, `None` when it is not drawn.
    fn node(
        &mut self,
        id: &str,
    ) -> Option<(String, String, ferris_idea_workbench::semantics::Rect)> {
        self.cx.run_until_parked();
        self.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window))?;
            let n = tree.iter().find(|n| n.test_id() == Some(id))?;
            Some((
                n.name().unwrap_or_default().to_owned(),
                n.raw_value().unwrap_or_default().to_owned(),
                n.bounds(),
            ))
        })
    }

    fn search(&mut self) -> String {
        self.node("settings-search").expect("the search field").1
    }
}

/// Behaviour 26: none of the words ends on a Keymap page without actions; a miss keeps the page
/// and says so; the dialog searches as the model does, also when one word follows another.
#[gpui::test]
fn a_search_without_hits_says_so(cx: &mut TestAppContext) {
    let mut d = Dialog::new("miss", cx);
    let words: Vec<&str> = TASKS
        .iter()
        .copied()
        .flatten()
        .chain(WORDS)
        .copied()
        .collect();
    let mut missed = 0;
    for word in &words {
        d.open(Page::Font);
        d.typed(word);
        let (shown, left) = d.read(|v| (v.page(), v.pages()));
        assert_eq!(
            left,
            settings_model::pages(word),
            "the dialog searches as the model does"
        );
        let rows = d.read(|v| v.rows().len());
        assert!(
            shown != Page::Keymap || rows > 0,
            "`{word}` ends on Keymap without an action"
        );
        let miss = d.node("settings-miss").map(|n| n.0);
        if left == [Page::Keymap] && rows == 0 {
            missed += 1;
            assert_eq!(shown, Page::Font, "`{word}` left the page");
            assert_eq!(miss, Some(format!("No setting matches “{word}”")));
        } else {
            assert_eq!(miss, None, "`{word}` has hits");
        }
        d.keys("escape");
        assert_eq!(d.search(), "", "Escape clears `{word}`");
    }
    assert!(missed > 0, "some of the words are misses today");
    // One dialog for all words, each cleared letter by letter.
    d.open(Page::Font);
    for word in &words {
        d.typed(word);
        assert_eq!(d.read(|v| v.pages()), settings_model::pages(word));
        for _ in 0..word.chars().count() {
            d.keys("backspace");
        }
        assert_eq!(d.search(), "");
    }
}

/// Behaviour 26: a near word, Clear Search and the actions are offered and work by keys; the
/// page list stays usable.
#[gpui::test]
fn a_miss_offers_a_way_on(cx: &mut TestAppContext) {
    let mut d = Dialog::new("offers", cx);
    d.open(Page::Font);
    d.typed("spacingg");
    assert_eq!(d.node("settings-miss-0").expect("a near word").0, "spacing");
    d.keys("enter");
    assert_eq!(
        d.search(),
        "spacingg",
        "Enter in the search presses nothing"
    );
    d.keys("tab tab tab enter");
    assert_eq!(d.search(), "spacing");
    assert_eq!(d.read(|v| (v.page(), v.misses())), (Page::Font, false));

    d.keys("escape");
    d.typed("qqqxyz");
    assert_eq!(
        d.node("settings-miss-0").expect("no near word").0,
        "Clear Search"
    );
    assert_eq!(d.read(|v| v.listed().len()), Page::ALL.len());
    // The close button is the stop before the search (SPEC-0388 behaviour 1).
    d.keys("shift-tab shift-tab space");
    assert_eq!(d.search(), "", "Clear Search");
    d.typed("qqqxyz");
    d.keys("shift-tab shift-tab down enter");
    let everywhere = d
        .bench
        .read_with(d.cx, |b, _| b.everywhere())
        .expect("the actions");
    let text = everywhere.read_with(d.cx, |v, cx| v.query_text(cx));
    assert_eq!(text, "qqqxyz");
}

/// Behaviour 69: ⌫ in the search shortens the text on the pages where ⌫ on a row removes the
/// entry; the registry of Dev Containers stays listed.
#[gpui::test]
fn backspace_in_the_search_removes_no_entry(cx: &mut TestAppContext) {
    let mut d = Dialog::new("backspace", cx);
    let file = d.folders[0].join(ferris_idea_containers::devcontainer::FEATURES_FILE);
    ferris_idea_containers::devcontainer::write_registries(&file, &["ghcr.io/me/x".into()])
        .unwrap();
    let before = std::fs::read(&file).unwrap();
    d.open(Page::Font);
    d.typed("feature registries");
    assert_eq!(d.read(|v| v.page()), Page::DevContainers);
    // The entry is selected while the search still has the keys.
    let v = d.view();
    v.update(d.cx, |v, cx| v.select_row(2, cx));
    d.keys("backspace");
    assert_eq!(d.search(), "feature registrie");
    assert_eq!(std::fs::read(&file).unwrap(), before, "the entry stays");
    d.open(Page::Font);
    d.keys("escape");
    d.open(Page::Font);
    d.typed("untrusted");
    assert_eq!(d.read(|v| v.page()), Page::TrustedLocations);
    d.keys("backspace");
    assert_eq!(d.search(), "untruste");
}

/// Behaviours 27 and 29: Enter and Down in the search select the first hit and change nothing;
/// then Space is the row's, on every kind of row; Escape goes back with the text kept.
#[gpui::test]
fn enter_in_the_search_never_presses(cx: &mut TestAppContext) {
    let mut d = Dialog::new("enter", cx);
    let themes = ferris_idea_workbench::palette::ThemeId::ALL.len();
    for (word, page, row) in [
        ("compact mode", Page::Appearance, themes + 2),
        ("parameter name", Page::Editor, 3),
        ("line spacing", Page::Font, 2),
        ("update method", Page::VersionControl, 0),
        ("serve mcp", Page::AgentRights, 22),
        ("terminal lines", Page::Ai, 5),
        ("reformat code", Page::Keymap, 0),
        ("right margin in", Page::CodeStyle, 1),
    ] {
        for key in ["enter", "down"] {
            d.open(Page::Plugins);
            d.typed(word);
            let before = d.read(|v| v.ide().clone());
            d.keys(key);
            assert_eq!(d.read(|v| v.page()), page, "{word}");
            assert_eq!(d.read(|v| v.selected()), row, "{word}");
            assert_eq!(d.read(|v| v.key_zone()), KeyZone::Page, "{word}");
            assert!(
                d.read(|v| !v.recording() && *v.ide() == before),
                "{word}: {key}"
            );
            d.keys("escape");
            assert_eq!(d.read(|v| v.key_zone()), KeyZone::Search);
            assert_eq!(d.search(), word, "Escape keeps the text");
        }
    }
    // Inspections: the keyboard alone finds one and switches it.
    d.open(Page::Font);
    d.typed("unused import");
    let id = d.read(|v| v.inspection_ids()[0]);
    d.keys("enter space");
    assert_eq!(d.search(), "unused import", "the space is the row's");
    assert_eq!(d.read(|v| v.page()), Page::Inspections);
    let profile = ferris_idea_languages::inspection_profile::load(&d.folders[1]).unwrap();
    assert!(!profile.state(id).0, "{id} is off");
    // Letters stay out of the search as well while a row has the keys.
    d.typed("x");
    assert_eq!(d.search(), "unused import");
}

/// SPEC-0369 behaviour 13: only the application chooses the language. A test that changes the
/// setting leaves this process, and the tests beside it, in English.
#[gpui::test]
fn a_changed_language_setting_leaves_other_processes_in_english(cx: &mut TestAppContext) {
    let before = ferris_idea_core::IdeSettings::default();
    let mut after = before.clone();
    after.appearance.language = "de".into();
    cx.update(|cx| ferris_idea_workbench::language::follow_setting(&before, &after, cx));
    assert_eq!(ferris_idea_i18n::current_language(), "en");
}

/// Behaviour 69: Enter and Space on a row change no other row's value.
#[gpui::test]
fn a_key_changes_only_its_row(cx: &mut TestAppContext) {
    let _alone = compact_mode_alone();
    let mut d = Dialog::new("one-row", cx);
    // The rows whose Enter leaves the dialog's settings alone or opens something are looked at
    // in the values all the same.
    let lines = |s: &ferris_idea_core::IdeSettings| -> Vec<String> {
        format!("{s:#?}").lines().map(str::to_owned).collect()
    };
    for page in Page::ALL {
        // Rows that write files outside the settings under test or start a program.
        if matches!(
            page,
            Page::NaturalLanguages | Page::Plugins | Page::TrustedLocations
        ) {
            continue;
        }
        for row in 0..60 {
            for key in ["enter", "space"] {
                let v = d.open(page);
                v.update(d.cx, |v, cx| v.select_row(row, cx));
                if d.read(|v| v.selected()) != row {
                    continue;
                }
                let old = d.read(|v| v.ide().clone());
                let before = lines(&old);
                d.keys(key);
                // Find Agents, the first button of the agents' row, opens its dialog instead of
                // Settings: no setting changed by it.
                if page == Page::Ai && row == 19 {
                    let bench = d.bench.clone();
                    assert!(bench.read_with(d.cx, |b, _| b.settings_dialog().is_none()));
                    let now =
                        (d.cx).update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx));
                    assert!(now == old, "row {row} {key} changed a setting");
                    continue;
                }
                // "Devices…", the last row, leads to the list of the paired devices.
                if page == Page::AgentRights && row == 24 {
                    d.bench.clone().update_in(d.cx, |b, window, cx| {
                        assert!(b.settings_dialog().is_none() && b.devices_shown().is_some());
                        b.close_devices_dialog(window, cx);
                        let now = ferris_idea_workbench::appearance::ide_settings(cx);
                        assert!(now == old, "{key} changed a setting");
                    });
                    continue;
                }
                let after = lines(&d.read(|v| v.ide().clone()));
                let gone = before.iter().filter(|l| !after.contains(l)).count();
                // A row of these two holds several values of one language.
                if !matches!(page, Page::CodeStyle | Page::Grammar) {
                    assert!(gone <= 1, "{page:?} row {row} {key}: {before:?} {after:?}");
                }
                // Nothing outside the page changed: with its old values all is as it was.
                let mut back = d.read(|v| v.ide().clone());
                settings_model::copy_page(page, &old, &mut back);
                assert!(back == old, "{page:?} row {row} {key} changed another page");
                if page == Page::Ai && row != 0 {
                    assert!(d.read(|v| !v.ide().ai.enabled), "row {row} {key}");
                }
                if page == Page::Ai && row == 5 {
                    assert_eq!(before, after, "Terminal lines to attach has nothing to do");
                }
            }
        }
    }
    let v = d.open(Page::SystemSettings);
    v.update(d.cx, |v, cx| v.select_row(9, cx));
    assert_eq!(d.read(|v| v.selected()), 3, "four rows are drawn");
    // The search field has the keys, empty: Space, Enter and ⌫ reach no row.
    d.keys("shift-tab shift-tab shift-tab");
    assert_eq!(d.read(|v| v.key_zone()), KeyZone::Search);
    let before = d.read(|v| v.ide().clone());
    d.keys("space enter backspace left right");
    assert!(d.read(|v| *v.ide() == before));
    assert_eq!(d.search(), "");
}

/// Behaviour 67: Tab goes from the search to the filter, the list, the page and the header's buttons,
/// Shift+Tab the same way back, and the page stays.
#[gpui::test]
fn tab_moves_between_the_parts_and_shift_tab_back(cx: &mut TestAppContext) {
    let mut d = Dialog::new("tab", cx);
    d.open(Page::SystemSettings);
    d.keys("space");
    let ring = [
        KeyZone::Status(0),
        KeyZone::Header(0),
        KeyZone::Header(1),
        KeyZone::Close,
        KeyZone::Search,
        KeyZone::Filter,
        KeyZone::List,
        KeyZone::Page,
    ];
    for zone in ring {
        d.keys("tab");
        assert_eq!(
            d.read(|v| (v.key_zone(), v.page())),
            (zone, Page::SystemSettings)
        );
    }
    for zone in ring.iter().rev().skip(1) {
        d.keys("shift-tab");
        assert_eq!(
            d.read(|v| (v.key_zone(), v.page())),
            (*zone, Page::SystemSettings)
        );
    }
    // The button that has the keys is pressed by Space: the change is taken back.
    d.keys("tab");
    assert_eq!(
        d.read(|v| v.key_zone()),
        KeyZone::Header(0),
        "Revert changes"
    );
    d.keys("space");
    assert!(d.read(|v| !v.ide().system.confirm_quit));
    assert_eq!(d.read(|v| v.key_zone()), KeyZone::Page, "no button is left");
    // The keys of the list change the page, not a row.
    d.keys("shift-tab down");
    assert_eq!(d.read(|v| v.page()), Page::Notifications);
}

/// Behaviour 23 (P8): every label drawn for a setting is found by its page, and words in any order,
/// also with the page's name, land on the row.
#[gpui::test]
fn every_drawn_label_is_found(cx: &mut TestAppContext) {
    use semantics::Role;
    let mut d = Dialog::new("labels", cx);
    let mut missing = Vec::new();
    let mut seen = 0;
    for page in Page::ALL {
        d.open(page);
        d.cx.run_until_parked();
        let drawn: Vec<String> = d.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter(|n| {
                    let id = n.test_id().unwrap_or_default();
                    // The searches and filters of the dialog and of a page are no settings.
                    id.starts_with("settings-")
                        && id != "settings-filter-lowers"
                        && !id.contains("search")
                        && id != "settings-advanced-modified-only"
                        && (matches!(n.role(), Role::CheckBox | Role::ComboBox | Role::TextInput)
                            || id.ends_with("-label"))
                })
                .filter_map(|n| n.name().map(str::to_owned))
                .collect()
        });
        seen += drawn.len();
        for label in drawn {
            if !settings_model::pages(&label).contains(&page) {
                missing.push(format!("{page:?}: {label}"));
            }
        }
    }
    assert!(missing.is_empty(), "drawn and not found: {missing:#?}");
    assert!(seen > 60, "{seen} labels looked at");
    for (typed, page, row) in [
        ("font size", Page::Font, 1),
        ("size font", Page::Font, 1),
        ("branches protected", Page::VersionControl, 2),
        ("hints parameter", Page::Editor, 3),
    ] {
        d.open(Page::Plugins);
        d.typed(typed);
        d.keys("enter");
        assert_eq!(d.read(|v| (v.page(), v.selected())), (page, row), "{typed}");
    }
    for (typed, page) in [
        ("warnings", Page::Inspections),
        ("dark mode", Page::Appearance),
    ] {
        d.open(Page::Plugins);
        d.typed(typed);
        assert_eq!(d.read(|v| v.page()), page, "{typed}");
    }
    // The words the page's name holds do not hide the mark of the label.
    d.open(Page::Plugins);
    d.typed("font size");
    assert_eq!(d.node("settings-hit").expect("the mark").0, "Size");
}

/// Behaviour 7 (P9): the rows are what the pages draw, both ways: no setting is drawn that the rows
/// do not know, and none stands in the rows that no page draws.
#[gpui::test]
fn the_rows_are_what_is_drawn(cx: &mut TestAppContext) {
    use std::collections::BTreeSet;
    let mut d = Dialog::new("rows", cx);
    // Service, Endpoint and API key are drawn while the chat uses an address, Completion endpoint
    // while inline completion has one of its own.
    d.cx.update(|_, cx| {
        let mut ide = ferris_idea_core::IdeSettings::default();
        ide.ai.endpoint = "http://127.0.0.1:9/v1".into();
        ide.ai.completion_endpoint = "http://127.0.0.1:9/v2".into();
        cx.set_global(CurrentIdeSettings(ide));
    });
    let mut wrong = Vec::new();
    for page in Page::ALL {
        d.open(page);
        d.cx.run_until_parked();
        let drawn: BTreeSet<String> = d.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter(|n| {
                    let id = n.test_id().unwrap_or_default();
                    id.starts_with("settings-") && id.ends_with("-label")
                })
                .filter_map(|n| n.name().map(str::to_owned))
                .collect()
        });
        let known: BTreeSet<String> = settings_rows::of(page).map(|r| r.shown()).collect();
        // The arrows' row says its value after its label.
        let name = |l: &String| match l.strip_prefix("Show code folding arrows: ") {
            Some(_) => "Show code folding arrows".to_owned(),
            None => l.clone(),
        };
        let drawn: BTreeSet<String> = drawn.iter().map(name).collect();
        wrong.extend(
            drawn
                .difference(&known)
                .map(|l| format!("{page:?}: no row for {l}")),
        );
        wrong.extend(
            known
                .difference(&drawn)
                .map(|l| format!("{page:?}: not drawn: {l}")),
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The effects of the button `id` in the semantic tree.
fn effects(d: &mut Dialog, id: &str) -> Vec<semantics::Effect> {
    d.cx.run_until_parked();
    d.cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
        let n = tree.iter().find(|n| n.test_id() == Some(id));
        n.unwrap_or_else(|| panic!("{id}"))
            .effects
            .clone()
            .unwrap_or_default()
    })
}

impl Dialog<'_> {
    fn status(&mut self) -> String {
        self.node("settings-status").expect("the status line").0
    }

    fn saved(&self) -> ferris_idea_core::IdeSettings {
        ferris_idea_core::load_ide_settings(&self.folders[0].join("settings.toml"))
    }
}

/// Behaviours 18 to 20, AK-6 (P7): on every page with settings of its own a change is named with
/// both values, Undo takes it back and gives the keys to its row; Reset Page… asks with the count,
/// Escape keeps, Reset resets and is undone. By keys alone, saved each time.
#[gpui::test]
fn the_status_line_names_a_change_and_undoes_it(cx: &mut TestAppContext) {
    let mut d = Dialog::new("status", cx);
    let themes = ferris_idea_workbench::palette::ThemeId::ALL.len();
    for (page, row, key, label) in [
        (Page::Appearance, themes + 2, "space", "Compact mode"),
        (Page::SystemSettings, 0, "space", "Confirm before quitting"),
        (Page::Notifications, 0, "space", "Keep informational notes"),
        (Page::Editor, 3, "space", "Show parameter name hints"),
        (Page::EditorTabs, 3, "space", "Show file icon"),
        (Page::Font, 1, "right", "Font size"),
        (Page::CodeStyle, 1, "space", "Show the right margin"),
        (Page::VersionControl, 1, "space", "Allow force push"),
        // It lowers security and asks first: → and Enter are Turn On (behaviour 48).
        (Page::Ai, 0, "space right enter", "Use AI features"),
        (Page::Grammar, 0, "space", "Commit messages"),
        (Page::Advanced, 0, "space", "Compact middle packages"),
        (Page::Terminal, 0, "enter", "Shell path"),
    ] {
        // The field of Terminal keeps the first Tab for itself. On Font Tab goes from Size over its
        // +, the −, field and + of Line spacing, the ligatures and the preview (SPEC-0129 AK-17).
        let tab = match page {
            Page::Terminal => "tab tab",
            Page::Font => "tab tab tab tab tab tab tab",
            _ => "tab",
        };
        // Those Tabs went to the end of the Font page: after a reset the keys are on its last row,
        // the ligatures, before the preview.
        let tab_after_reset = match page {
            Page::Font => "tab tab",
            _ => tab,
        };
        let v = d.open(page);
        assert_eq!(d.status(), "", "{page:?}: nothing changed yet");
        let before = d.read(|v| v.ide().clone());
        if page == Page::Terminal {
            v.update(d.cx, |v, cx| v.set_shell_text("/bin/test-shell", cx));
            d.cx.update(|window, cx| v.update(cx, |v, cx| v.focus_shell(window, cx)));
        } else {
            v.update(d.cx, |v, cx| v.select_row(row, cx));
        }
        d.keys(key);
        let changed = d.read(|v| v.ide().clone());
        assert!(changed != before, "{page:?}");
        assert!(d.saved() == changed, "{page:?} is saved");
        let said = d.status();
        assert!(said.starts_with(label), "{page:?}: {said}");
        if page == Page::Ai {
            // Behaviour 48: here the line repeats what is exposed.
            assert!(said.contains(" is on. Exposes: "), "{said}");
        } else {
            assert!(
                said.contains(" is now ") && said.contains("(was "),
                "{said}"
            );
            assert!(said.contains("saved in settings.toml"), "{said}");
        }

        d.keys(tab);
        assert_eq!(d.read(|v| v.key_zone()), KeyZone::Status(0), "{page:?}");
        d.keys("space");
        assert!(d.read(|v| *v.ide() == before), "{page:?}: undone");
        assert!(d.saved() == before, "{page:?}: undone in the file");
        assert_eq!(
            d.read(|v| (v.page(), v.selected(), v.key_zone())),
            (page, row, KeyZone::Page),
            "the keys are the row's again"
        );
        assert!(d.status().starts_with("Undone: "), "{}", d.status());
        assert!(d.node("settings-undo").is_none(), "one step");

        // Reset Page…: Undo, Revert changes, then this button.
        if page == Page::Terminal {
            assert_eq!(v.read_with(d.cx, |v, cx| v.shell_text(cx)), "");
            v.update(d.cx, |v, cx| v.set_shell_text("/bin/test-shell", cx));
        }
        d.keys(key);
        assert!(d.read(|v| *v.ide() == changed), "{page:?}: again");
        d.keys(tab);
        d.keys("tab tab enter");
        let asked = format!("Reset 1 setting of {} to its default?", page.title());
        assert_eq!(d.status(), asked);
        assert!(d.read(|v| *v.ide() == changed), "only asked");
        assert_eq!(d.read(|v| v.key_zone()), KeyZone::Status(0), "on Keep");
        d.keys("escape");
        assert!(d.read(|v| *v.ide() == changed), "Escape keeps");
        assert_eq!(d.read(|v| v.key_zone()), KeyZone::Header(1));
        d.keys("enter tab enter");
        assert!(d.read(|v| *v.ide() == before), "{page:?}: reset");
        assert_eq!(d.read(|v| v.key_zone()), KeyZone::Page);
        let said = d.status();
        let reset = format!("1 setting of {} reset to its default", page.title());
        assert!(said.starts_with(&reset), "{said}");
        d.keys(tab_after_reset);
        assert_eq!(d.read(|v| v.key_zone()), KeyZone::Status(0), "{page:?}");
        d.keys("enter");
        assert!(d.read(|v| *v.ide() == changed), "{page:?}: reset undone");
        // The next page starts from the defaults.
        v.update(d.cx, |v, cx| v.change_ide(|s| *s = before, cx));
    }
}

/// Behaviour 18: the line stands at the foot of the dialog on every page and is not rolled away;
/// a change stays named when another page is shown, and Undo goes back to its row.
#[gpui::test]
fn the_status_line_stands_on_every_page(cx: &mut TestAppContext) {
    let mut d = Dialog::new("status-pages", cx);
    d.cx.simulate_resize(gpui::size(px(1040.), px(440.)));
    for page in Page::ALL {
        d.open(page);
        let line = d.node("settings-status").expect("the line").2;
        assert!(line.y + line.h <= 440., "{page:?}: {line:?}");
        if let Some((_, _, area)) = d.node("settings-page-area") {
            assert!(line.y >= area.y + area.h, "{page:?}: below the page");
        }
    }
    d.open(Page::Font);
    let v = d.view();
    v.update(d.cx, |v, cx| v.select_row(1, cx));
    let size = d.read(|v| v.ide().editor.font_size);
    d.keys("right");
    let said = d.status();
    assert!(
        said.starts_with(&format!("Font size is now {} (was {size})", size + 1.)),
        "{said}"
    );
    v.update(d.cx, |v, cx| v.show(Page::Plugins, cx));
    assert_eq!(d.status(), said);
    v.update_in(d.cx, |v, window, cx| v.undo_last(window, cx));
    assert_eq!(d.read(|v| v.ide().editor.font_size), size);
    assert_eq!(
        d.read(|v| (v.page(), v.selected(), v.key_zone())),
        (Page::Font, 1, KeyZone::Page)
    );
    // A theme is chosen on another way than the other settings, and undone all the same.
    d.open(Page::Appearance);
    let v = d.view();
    // (The first choice ever goes back to the theme shown, one value for the process: that case is
    // in `theme_switch.rs`.)
    for row in [1, 3] {
        v.update(d.cx, |v, cx| v.select_row(row, cx));
        d.keys("enter");
    }
    let said = d.status();
    let change = "Theme is now Islands Light (was Ferris IDEA Light), saved in settings.toml";
    assert_eq!(said, change);
    d.keys("tab space");
    let light = Some("Ferris IDEA Light");
    assert_eq!(
        d.read(|v| v.ide().appearance.theme.clone()).as_deref(),
        light
    );
    assert_eq!(d.saved().appearance.theme.as_deref(), light);
    assert_eq!(
        d.read(|v| v.selected()),
        3,
        "the keys are on the row pressed"
    );
}

/// Security: what only the person may switch on, UI automation cannot reach by Undo, Revert
/// changes or Reset either.
#[gpui::test]
fn undo_of_a_guarded_setting_is_the_persons(cx: &mut TestAppContext) {
    use semantics::Effect;
    let mut d = Dialog::new("status-guard", cx);
    for (page, row, effect) in [
        (Page::VersionControl, 1, Effect::Write),
        (Page::VersionControl, 3, Effect::Trust),
        (Page::VersionControl, 4, Effect::Trust),
        (Page::Ai, 0, Effect::Write),
        (Page::AgentRights, 22, Effect::Trust),
        (Page::AgentRights, 23, Effect::Trust),
    ] {
        let v = d.open(page);
        v.update(d.cx, |v, cx| v.select_row(row, cx));
        let before = d.read(|v| v.ide().clone());
        d.keys("space");
        // What is off by default asks first (behaviour 48).
        if d.node("settings-exposes-keep").is_some() {
            d.keys("right enter");
        }
        for id in ["settings-undo", "settings-revert"] {
            assert_eq!(effects(&mut d, id), [effect], "{page:?} {row}: {id}");
        }
        assert_eq!(
            effects(&mut d, "settings-restore-defaults"),
            [Effect::None],
            "only asks"
        );
        v.update_in(d.cx, |v, window, cx| v.ask_reset_page(window, cx));
        assert_eq!(effects(&mut d, "settings-reset-page"), [effect]);
        v.update(d.cx, |v, cx| v.change_ide(|s| *s = before, cx));
    }
}

/// Behaviour 18: an error stands in the line as an error, and no Undo of an older change beside
/// it.
#[gpui::test]
fn an_error_stands_in_the_status_line(cx: &mut TestAppContext) {
    let mut d = Dialog::new("status-error", cx);
    let v = d.open(Page::Font);
    v.update(d.cx, |v, cx| v.select_row(1, cx));
    d.keys("right");
    assert!(d.node("settings-undo").is_some());
    // The settings file cannot be written: a folder stands in its place.
    let file = d.folders[0].join("no-file");
    std::fs::create_dir_all(file.join("x")).unwrap();
    d.cx.update(|_, cx| cx.set_global(IdeSettingsFile(file)));
    d.keys("right");
    let (text, error) = v.read_with(d.cx, |v, cx| v.status_text(cx));
    assert!(text.starts_with("Settings not saved: "), "{text}");
    assert!(error);
    assert!(d.node("settings-undo").is_none());
    // A theme is saved on a way of its own: its error stands there too, never "saved in".
    let v = d.open(Page::Appearance);
    v.update(d.cx, |v, cx| v.select_row(1, cx));
    d.keys("enter");
    let (text, error) = v.read_with(d.cx, |v, cx| v.status_text(cx));
    assert!(text.starts_with("Settings not saved: "), "{text}");
    assert!(error);
}

/// Behaviour 70: after each key the selected row lies inside the area of the page.
#[gpui::test]
fn the_selected_row_is_in_view(cx: &mut TestAppContext) {
    let _alone = compact_mode_alone();
    let mut d = Dialog::new("view", cx);
    d.cx.simulate_resize(gpui::size(px(1040.), px(440.)));
    d.open(Page::Editor);
    let area = d.node("settings-page-area").expect("the page's area").2;
    let mut rolled = false;
    let down = (1..12).map(|i| ("down", i));
    let up = (0..11).rev().map(|i| ("up", i));
    for (key, row) in down.chain(up) {
        d.keys(key);
        let b = d
            .node(&format!("settings-editor-{row}"))
            .expect("the row")
            .2;
        assert!(
            b.y >= area.y && b.y + b.h <= area.y + area.h,
            "row {row} after {key}: {b:?} in {area:?}"
        );
        rolled |= row == 11;
    }
    assert!(rolled);
    d.open(Page::Keymap);
    d.keys(&["down"; 40].join(" "));
    d.node("settings-keymap-row-40").expect("the row is drawn");
}

/// Behaviour 70 (P6): exactly one control carries the focus outline, whatever has the keys: a row
/// of every page, the search, the page list, a button of the header, a button of a miss.
#[gpui::test]
fn one_control_has_the_focus_outline(cx: &mut TestAppContext) {
    let _alone = compact_mode_alone();
    let mut d = Dialog::new("outline", cx);
    fn outlines(d: &mut Dialog) -> Vec<ferris_idea_workbench::semantics::Rect> {
        d.cx.run_until_parked();
        d.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter(|n| n.test_id() == Some("settings-focus"))
                .map(|n| n.bounds())
                .collect()
        })
    }
    for page in Page::ALL {
        d.open(page);
        // These two are text without a row.
        let rows = usize::from(!matches!(page, Page::BuildTools | Page::Languages));
        if matches!(page, Page::Plugins | Page::TrustedLocations) {
            // Without an entry there is no row to outline.
            assert!(outlines(&mut d).len() <= 1, "{page:?}");
            continue;
        }
        assert_eq!(outlines(&mut d).len(), rows, "{page:?}");
    }
    // On the control that has the keys: the outline lies on the node named.
    d.open(Page::SystemSettings);
    d.keys("space");
    for (keys, id) in [
        ("tab", "settings-undo"),
        ("tab", "settings-revert"),
        ("tab", "settings-restore-defaults"),
        ("tab", "settings-close"),
        ("tab", "settings-search"),
        ("tab", "settings-filter-lowers"),
        ("tab", "settings-page-System Settings"),
    ] {
        d.keys(keys);
        let at = outlines(&mut d);
        assert_eq!(at.len(), 1, "{id}");
        let n = d.node(id).unwrap_or_else(|| panic!("{id}")).2;
        assert!(
            (at[0].x - n.x).abs() <= 2. && (at[0].y - n.y).abs() <= 2.,
            "{id}: {at:?} on {n:?}"
        );
    }
    d.keys("shift-tab shift-tab");
    d.typed("qqqxyz");
    d.keys("tab tab tab");
    assert_eq!(d.read(|v| v.key_zone()), KeyZone::Page);
    assert_eq!(outlines(&mut d).len(), 1, "a button of the miss");
}

/// The way of the window self-test to a shortcut (`settings_steps` in the app crate): Tab goes to
/// the page list and keeps the page (behaviour 67), Down goes through the pages to Keymap, Enter in
/// the search only selects the first hit (behaviour 27), the next Enter waits for the keystroke.
#[gpui::test]
fn the_keyboard_reaches_a_shortcut_of_the_keymap(cx: &mut TestAppContext) {
    let mut d = Dialog::new("shortcut", cx);
    d.typed("sync with os");
    assert_eq!(d.read(|v| v.page()), Page::Appearance);
    for _ in 0.."sync with os".len() {
        d.keys("backspace");
    }
    assert_eq!(d.search(), "");
    d.keys("tab tab");
    assert_eq!(d.read(|v| v.page()), Page::Appearance);
    d.keys("down");
    assert_eq!(d.read(|v| v.page()), Page::SystemSettings);
    d.keys("down down down");
    assert_eq!(d.read(|v| v.page()), Page::Keymap);
    d.typed("saveall");
    let first = |v: &SettingsView| v.rows().first().map(|r| r.action.clone());
    assert_eq!(d.read(first).as_deref(), Some("SaveAll"));
    d.keys("enter");
    assert!(!d.read(|v| v.recording()));
    d.keys("enter");
    assert!(d.read(|v| v.recording()));
    let added = || {
        ferris_idea_workbench::keymaps::Keystroke::parse("control alt shift K").is_ok_and(|k| {
            ferris_idea_workbench::keymaps::current()
                .actions_for(&k, None)
                .contains(&"SaveAll")
        })
    };
    d.keys("ctrl-alt-shift-k");
    assert!(!d.read(|v| v.recording()) && added());
    d.keys("shift-backspace");
    assert!(!added());
    assert_eq!(
        (d.read(first).as_deref(), d.search().as_str()),
        (Some("SaveAll"), "saveall")
    );
    d.keys("enter");
    d.keys("ctrl-alt-shift-k");
    assert!(added());
    d.keys("shift-delete");
    assert!(!added());
}
