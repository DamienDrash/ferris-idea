//! The search and the keys of the Settings dialog in a window (`SPEC-0388` behaviours 26, 27, 29,
//! 67, 69, 70): a miss says so, Enter in the search never presses, a key changes only its row, Tab
//! never changes the page, the selected row is in view. The dialog has a settings file of its own;
//! the user's settings are never read or written. Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::settings_model::{self, Page};
use ferris_idea_workbench::{KeyZone, SettingsView, WorkbenchView, semantics};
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
    d.keys("tab tab enter");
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
        ("serve mcp", Page::Ai, 4),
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

/// Behaviour 69: Enter and Space on a row change no other row's value.
#[gpui::test]
fn a_key_changes_only_its_row(cx: &mut TestAppContext) {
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
    assert_eq!(d.read(|v| v.selected()), 2, "three rows are drawn");
    // The search field has the keys, empty: Space, Enter and ⌫ reach no row.
    d.keys("shift-tab shift-tab");
    assert_eq!(d.read(|v| v.key_zone()), KeyZone::Search);
    let before = d.read(|v| v.ide().clone());
    d.keys("space enter backspace left right");
    assert!(d.read(|v| *v.ide() == before));
    assert_eq!(d.search(), "");
}

/// Behaviour 67: Tab goes from the search to the list, the page and the header's buttons,
/// Shift+Tab the same way back, and the page stays.
#[gpui::test]
fn tab_moves_between_the_parts_and_shift_tab_back(cx: &mut TestAppContext) {
    let mut d = Dialog::new("tab", cx);
    d.open(Page::SystemSettings);
    d.keys("space");
    let ring = [
        KeyZone::Header(0),
        KeyZone::Header(1),
        KeyZone::Close,
        KeyZone::Search,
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
    d.keys("space");
    assert!(d.read(|v| !v.ide().system.confirm_quit));
    assert_eq!(d.read(|v| v.key_zone()), KeyZone::Page, "no button is left");
    // The keys of the list change the page, not a row.
    d.keys("shift-tab down");
    assert_eq!(d.read(|v| v.page()), Page::Notifications);
}

/// Behaviour 70: after each key the selected row lies inside the area of the page.
#[gpui::test]
fn the_selected_row_is_in_view(cx: &mut TestAppContext) {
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
        ("tab", "settings-revert"),
        ("tab", "settings-restore-defaults"),
        ("tab", "settings-close"),
        ("tab", "settings-search"),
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
    d.keys("shift-tab");
    d.typed("qqqxyz");
    d.keys("tab tab");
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
    d.keys("tab");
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
