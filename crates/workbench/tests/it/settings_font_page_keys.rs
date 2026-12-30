//! The Font page of Settings with the keyboard alone and with the mouse alone (`SPEC-0388`
//! behaviours 67, 68, 70; `SPEC-0129` AK-17): Tab reaches every control, the one with the keys has
//! the one outline and is in view. The dialog has a settings file of its own; nothing is drawn on a
//! screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::Rect;
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{KeyZone, SettingsView, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// The controls of the page in reading order.
const STOPS: [&str; 9] = [
    "settings-font-family-0",
    "settings-font-less-1",
    "settings-font-value-1",
    "settings-font-more-1",
    "settings-font-less-2",
    "settings-font-value-2",
    "settings-font-more-2",
    "settings-font-ligatures",
    "settings-font-preview",
];

struct Dialog<'a> {
    view: Entity<SettingsView>,
    cx: &'a mut VisualTestContext,
    folder: PathBuf,
    /// Where the page is drawn; its node moves with what is rolled.
    area: Rect,
}

impl Drop for Dialog<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl<'a> Dialog<'a> {
    fn new(tag: &str, cx: &'a mut TestAppContext) -> Self {
        let folder =
            std::env::temp_dir().join(format!("ferris-font-page-{tag}-{}", std::process::id()));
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
            cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        });
        let root = folder.join("project");
        let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
        let bench = window.root(cx).unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        // Low enough that the preview is below the edge of the page.
        cx.simulate_resize(gpui::size(px(1040.), px(440.)));
        bench.update_in(cx, |b, window, cx| b.open_settings(Page::Font, window, cx));
        cx.run_until_parked();
        let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
        let mut d = Dialog {
            view,
            cx,
            folder,
            area: Rect::default(),
        };
        d.area = d.nodes("settings-page-area")[0];
        d
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn font(&mut self) -> (f32, f32, bool) {
        self.view.read_with(self.cx, |v, _| {
            let e = &v.ide().editor;
            (e.font_size, e.line_spacing, e.ligatures)
        })
    }

    fn zone(&mut self) -> KeyZone {
        self.view.read_with(self.cx, |v, _| v.key_zone())
    }

    fn nodes(&mut self, id: &str) -> Vec<Rect> {
        self.cx.run_until_parked();
        self.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("the tree");
            tree.iter()
                .filter(|n| n.test_id() == Some(id))
                .map(|n| n.bounds())
                .collect()
        })
    }

    /// The one focus outline lies on the control `id` and inside the page.
    #[track_caller]
    fn at(&mut self, id: &str) {
        let outlines = self.nodes("settings-focus");
        assert_eq!(outlines.len(), 1, "{id}: one outline");
        let o = outlines[0];
        let area = self.area;
        assert!(
            o.y >= area.y && o.y + o.h <= area.y + area.h,
            "{id}: {o:?} in {area:?}"
        );
        let n = self.nodes(id)[0];
        assert!(
            o.x <= n.x + 2. && o.y <= n.y + 2. && o.x + o.w >= n.x + n.w - 2.,
            "{id}: {o:?} on {n:?}"
        );
        // The families are one stop: its outline is around the row with the whole list.
        assert!(id == STOPS[0] || o.h <= n.h + 6., "{id}: {o:?} on {n:?}");
    }

    fn click(&mut self, id: &str) {
        let r = self.nodes(id)[0];
        let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn ak17_tab_reaches_every_control_of_the_font_page(cx: &mut TestAppContext) {
    let mut d = Dialog::new("tab", cx);
    d.at(STOPS[0]);
    for id in &STOPS[1..] {
        d.keys("tab");
        d.at(id);
    }
    d.keys("tab");
    assert_eq!(d.zone(), KeyZone::Close, "after the preview");
    d.keys("shift-tab");
    for id in STOPS.iter().rev() {
        d.at(id);
        d.keys("shift-tab");
    }
    assert_eq!(d.zone(), KeyZone::List, "before the families");
    d.keys("tab");
    d.at(STOPS[0]);
    let default = ferris_idea_core::IdeSettings::default().editor;
    assert_eq!(
        d.font(),
        (default.font_size, default.line_spacing, default.ligatures),
        "Tab changes nothing"
    );
}

#[gpui::test]
fn ak17_size_and_line_spacing_by_key(cx: &mut TestAppContext) {
    let mut d = Dialog::new("keys", cx);
    let (size, spacing, ligatures) = d.font();
    // − and +.
    d.keys("tab space");
    assert_eq!(d.font().0, size - 1.);
    d.at(STOPS[1]);
    let marked = |d: &mut Dialog| {
        d.view
            .read_with(d.cx, |v, cx| v.font_field(0).read(cx).has_selection())
    };
    d.keys("tab");
    assert!(marked(&mut d), "typing replaces the value");
    d.keys("tab");
    assert!(!marked(&mut d), "not after the field was left");
    d.keys("enter enter");
    assert_eq!(d.font().0, size + 1.);
    d.at(STOPS[3]);
    // The field: what is typed replaces the value; leaving it with Tab applies it.
    d.keys("shift-tab");
    d.cx.simulate_input("20");
    assert_eq!(d.font().0, size + 1., "not before it is left");
    d.keys("tab");
    assert_eq!(d.font().0, 20.);
    d.at(STOPS[3]);
    d.keys("shift-tab up up down");
    assert_eq!(d.font().0, 21.);
    d.at(STOPS[2]);
    // Escape takes back what was typed and leaves the dialog open.
    d.cx.simulate_input("9");
    d.keys("escape");
    assert_eq!(d.font().0, 21.);
    // Enter goes into the field of the row and applies there.
    d.keys("enter");
    d.at(STOPS[2]);
    d.cx.simulate_input("15");
    d.keys("enter");
    assert_eq!(d.font(), (15., spacing, ligatures));
    // The arrows go on through the rows; the box is switched by Space.
    d.keys("down down space");
    assert_eq!(d.font(), (15., spacing, !ligatures));
    d.at(STOPS[7]);
    // Tab leaves the preview, whose text it does not change.
    let text = d.view.read_with(d.cx, |v, cx| v.font_preview_text(cx));
    d.keys("tab tab");
    let after = d.view.read_with(d.cx, |v, cx| v.font_preview_text(cx));
    assert_eq!(after, text);
    assert_ne!(d.zone(), KeyZone::Page);
}

#[gpui::test]
fn ak17_the_font_page_by_mouse(cx: &mut TestAppContext) {
    let mut d = Dialog::new("mouse", cx);
    d.cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    d.area = d.nodes("settings-page-area")[0];
    let (size, spacing, ligatures) = d.font();
    // Also after Tab stood on another button of the row.
    d.keys("tab");
    d.click("settings-font-more-1");
    assert_eq!(d.font().0, size + 1.);
    assert_eq!(d.nodes("settings-focus").len(), 1);
    // From the search into a field: the field has the only outline.
    d.click("settings-search");
    d.click("settings-font-value-2");
    d.at("settings-font-value-2");
    d.click("settings-font-less-2");
    assert!(d.font().1 < spacing);
    d.click("settings-font-ligatures");
    assert_eq!(d.font().2, !ligatures);
    d.at("settings-font-ligatures");
}

/// After a change the status line stands under the page: Tab goes on to Undo.
#[gpui::test]
fn ak17_tab_reaches_undo_and_the_controls_after_a_change(cx: &mut TestAppContext) {
    let mut d = Dialog::new("undo", cx);
    let size = d.font().0;
    d.keys("tab space");
    assert_eq!(d.font().0, size - 1.);
    for id in &STOPS[2..] {
        d.keys("tab");
        d.at(id);
    }
    d.keys("tab");
    assert_eq!(d.zone(), KeyZone::Status(0), "Undo after the preview");
    d.keys("shift-tab");
    d.at(STOPS[8]);
    d.keys("tab space");
    assert_eq!(d.font().0, size, "Undo by key");
    assert_eq!(d.nodes("settings-focus").len(), 1);
}

/// A click out of a number field applies what was typed; until then it is marked.
#[gpui::test]
fn ak17_a_click_out_of_a_number_field_applies_it(cx: &mut TestAppContext) {
    let mut d = Dialog::new("leave", cx);
    d.cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    d.cx.update(|window, _| window.activate_window());
    let (size, spacing, ligatures) = d.font();
    let typed = |d: &mut Dialog, id: &str, text: &str| {
        d.click(id);
        d.keys("cmd-a");
        d.cx.simulate_input(text);
        d.cx.run_until_parked();
    };
    typed(&mut d, "settings-font-value-1", "20");
    assert_eq!(d.font().0, size, "not while typing");
    assert_eq!(d.nodes("settings-unsaved-Size").len(), 1);
    assert_eq!(d.nodes("settings-unsaved-Line spacing").len(), 0);
    // Into the other field: that one keeps the keys.
    typed(&mut d, "settings-font-value-2", "1.5");
    assert_eq!(d.font(), (20., spacing, ligatures));
    assert_eq!(d.nodes("settings-unsaved-Size").len(), 0);
    d.click("settings-font-ligatures");
    assert_eq!(d.font(), (20., 1.5, !ligatures));
    let row = d.view.read_with(d.cx, |v, _| v.selected());
    assert_eq!(row, 3, "the row clicked keeps the keys");
    // + goes on from the number typed.
    typed(&mut d, "settings-font-value-1", "16");
    d.click("settings-font-more-1");
    assert_eq!(d.font().0, 17.);
    // No number: refused, the value in effect stands there again.
    typed(&mut d, "settings-font-value-1", "x");
    d.click("settings-search");
    assert_eq!(d.font().0, 17.);
    assert_eq!(d.nodes("settings-unsaved-Size").len(), 0);
}

/// The close button and another page apply a typed number, too.
#[gpui::test]
fn ak17_closing_or_another_page_applies_a_typed_number(cx: &mut TestAppContext) {
    let mut d = Dialog::new("close", cx);
    d.cx.update(|window, _| window.activate_window());
    d.keys("tab tab");
    d.cx.simulate_input("20");
    d.view.update_in(d.cx, |v, _, cx| v.show(Page::Editor, cx));
    d.cx.run_until_parked();
    assert_eq!(d.font().0, 20.);
    let at = d.view.read_with(d.cx, |v, _| v.selected());
    assert_eq!(at, 0, "the new page keeps its row");
    d.view.update_in(d.cx, |v, _, cx| v.show(Page::Font, cx));
    d.cx.run_until_parked();
    d.click("settings-font-value-1");
    d.keys("cmd-a");
    d.cx.simulate_input("18");
    d.click("settings-close");
    assert_eq!(d.font().0, 18.);
}
