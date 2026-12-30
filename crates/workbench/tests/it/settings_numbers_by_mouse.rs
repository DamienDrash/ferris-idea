//! The numbers and choices of Code Style and Terminal lines to attach, once by clicks alone and
//! once by keys alone (`SPEC-0150` v8 AK-12). The settings file is the test's own.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_core::{CODE_STYLE_LANGUAGES, IdeSettings, load_ide_settings};
use ferris_idea_workbench::appearance::{self, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{SettingsView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

struct Dialog<'a> {
    folder: PathBuf,
    view: Entity<SettingsView>,
    cx: &'a mut VisualTestContext,
}

impl Drop for Dialog<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl<'a> Dialog<'a> {
    fn new(tag: &str, page: Page, cx: &'a mut TestAppContext) -> Self {
        let folder =
            std::env::temp_dir().join(format!("ferris-numbers-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("project")).unwrap();
        let folder = folder.canonicalize().unwrap();
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        cx.update(|cx| {
            cx.set_global(ferris_idea_workbench::keymaps::UserKeymapFile(
                folder.join("keymap.toml"),
            ));
            cx.set_global(IdeSettingsFile(folder.join("settings.toml")));
            cx.set_global(ThemeFile(folder.join("theme")));
            appearance::apply_saved_settings(cx);
        });
        let root = folder.join("project");
        let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
        let bench = window.root(cx).unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.simulate_resize(gpui::size(px(1372.), px(860.)));
        bench.update_in(cx, |b, window, cx| b.open_settings(page, window, cx));
        cx.run_until_parked();
        let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
        Dialog { folder, view, cx }
    }

    /// The settings as they are in the file.
    fn saved(&self) -> IdeSettings {
        load_ide_settings(&self.folder.join("settings.toml"))
    }

    fn centre(&mut self, id: &str) -> Option<gpui::Point<gpui::Pixels>> {
        self.cx.run_until_parked();
        self.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window))?;
            let n = tree.iter().find(|n| n.test_id() == Some(id))?;
            let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 20.)?;
            Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
        })
    }

    #[track_caller]
    fn click(&mut self, id: &str, times: usize) {
        for _ in 0..times {
            let at = self
                .centre(id)
                .unwrap_or_else(|| panic!("{id} is not in view"));
            self.cx.simulate_click(at, Modifiers::none());
        }
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str, times: usize) {
        for _ in 0..times {
            self.cx.simulate_keystrokes(keys);
        }
        self.cx.run_until_parked();
    }

    fn selected(&mut self) -> usize {
        self.view.read_with(self.cx, |v, _| v.selected())
    }
}

/// The row of Rust.
fn rust() -> usize {
    2 + CODE_STYLE_LANGUAGES
        .iter()
        .position(|l| *l == "Rust")
        .unwrap()
}

#[track_caller]
fn rust_has_tabs_8_and_the_margin_is_100(saved: &IdeSettings) {
    let style = saved.code_style.indent_for("Rust");
    assert!(style.use_tabs);
    assert_eq!((style.indent, style.tab), (8, 8));
    assert_eq!(saved.code_style.right_margin, 100);
    // Nothing else changed.
    assert_eq!(saved.code_style.indents.len(), 1);
    let mut other = saved.clone();
    other.code_style = IdeSettings::default().code_style;
    assert_eq!(other, IdeSettings::default());
}

#[gpui::test]
fn code_style_by_clicks_alone(cx: &mut TestAppContext) {
    let mut d = Dialog::new("mouse", Page::CodeStyle, cx);
    let row = rust();
    d.click(&format!("settings-style-tabs-{row}"), 1);
    assert_eq!(d.selected(), row, "the row clicked is the selected one");
    // The choice in use stays in use.
    d.click(&format!("settings-style-tabs-{row}"), 1);
    d.click(&format!("settings-style-more-{row}"), 5);
    d.click(&format!("settings-style-less-{row}"), 1);
    d.click("settings-style-less-0", 20);
    rust_has_tabs_8_and_the_margin_is_100(&d.saved());
    d.click(&format!("settings-style-spaces-{row}"), 1);
    assert!(!d.saved().code_style.indent_for("Rust").use_tabs);
}

#[gpui::test]
fn code_style_by_keys_alone(cx: &mut TestAppContext) {
    let mut d = Dialog::new("keys", Page::CodeStyle, cx);
    d.keys("left", 20);
    d.keys("down", rust());
    assert_eq!(d.selected(), rust());
    d.keys("space", 1);
    d.keys("right", 4);
    rust_has_tabs_8_and_the_margin_is_100(&d.saved());
}

#[gpui::test]
fn terminal_lines_by_clicks_and_by_keys(cx: &mut TestAppContext) {
    let mut d = Dialog::new("lines", Page::Ai, cx);
    let lines = |d: &Dialog| d.saved().ai.terminal_lines;
    let area = d.centre("settings-page-area").unwrap();
    // The row stands at the end of the page.
    for _ in 0..40 {
        if d.centre("settings-ai-more-5").is_some() {
            break;
        }
        d.cx.simulate_event(gpui::ScrollEvent {
            position: area,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-120.))),
            modifiers: Modifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
            source: Default::default(),
        });
    }
    let before = d.view.read_with(d.cx, |v, _| {
        ferris_idea_ai::context::terminal_lines(v.ide().ai.terminal_lines)
    });
    d.click("settings-ai-more-5", 1);
    let more = lines(&d);
    assert!(more > before, "{more} after {before}");
    assert_eq!(d.selected(), 5);
    d.click("settings-ai-less-5", 1);
    assert_eq!(lines(&d), before);
    // The click gave the row the keys.
    d.keys("right", 1);
    assert_eq!(lines(&d), more);
    d.keys("left", 1);
    assert_eq!(lines(&d), before);
}
