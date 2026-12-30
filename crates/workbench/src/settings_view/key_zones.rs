//! Where the keys of the Settings dialog go (`SPEC-0388` behaviours 27, 29, 67, 69, 70): Tab and
//! Shift+Tab move between the search, the page list, the rows of the page and the header's
//! buttons and never change the page; Enter and Down in the search hand the keys to the first
//! hit and never press it; the selected row rolls into view after a key.

use gpui::{Context, Modifiers, Window, prelude::*, px};

use super::SettingsView;
use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::settings_model::{Page, label_matches};
use crate::workbench_view::c;

/// The part of the dialog that has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyZone {
    /// The search field.
    Search,
    /// The page list.
    List,
    /// The rows of the page shown.
    Page,
    /// A button of the status line: Undo, or an answer to Reset Page….
    Status(usize),
    /// A button of the page's header.
    Header(usize),
    /// The close button in the title row (behaviour 1).
    Close,
}

/// `header_at` while the close button has the keys: it goes with the header's buttons, so whatever
/// takes the keys from them takes them from it too.
const CLOSE_AT: usize = usize::MAX;

/// The options of Editor › General; the disabled intentions stand after them.
const EDITOR_OPTIONS: usize = 12;

impl SettingsView {
    /// The part of the dialog that has the keys. A dialog just opened gives them to the page.
    pub fn key_zone(&self) -> KeyZone {
        if self.header_at == Some(CLOSE_AT) {
            KeyZone::Close
        } else if let Some(i) = self.status_at.filter(|i| *i < self.status_buttons().len()) {
            KeyZone::Status(i)
        } else if let Some(i) = self.header_at {
            KeyZone::Header(i)
        } else if self.list_has_keys {
            KeyZone::List
        } else if self.search_keys && !self.list_keys {
            KeyZone::Search
        } else {
            KeyZone::Page
        }
    }

    pub(super) fn take_zone(&mut self, zone: KeyZone) {
        self.font_step = None;
        self.row_cell = 0;
        self.keep_plugin();
        self.stop_recording();
        self.header_at = match zone {
            KeyZone::Header(i) => Some(i),
            KeyZone::Close => Some(CLOSE_AT),
            _ => None,
        };
        self.status_at = match zone {
            KeyZone::Status(i) => Some(i),
            _ => None,
        };
        self.list_has_keys = zone == KeyZone::List;
        self.search_keys = zone == KeyZone::Search;
        self.list_keys = matches!(
            zone,
            KeyZone::Page | KeyZone::Status(_) | KeyZone::Header(_) | KeyZone::Close
        );
        self.query_marked = false;
        self.ai_list = None;
        match zone {
            KeyZone::Page => {
                if !self.row_chosen && !self.query.is_empty() {
                    self.selected = self.first_hit_row();
                }
                self.row_chosen = true;
                self.reveal_row.set(true);
            }
            KeyZone::List => self.reveal_page = true,
            _ => {}
        }
    }

    /// The search field has the keys.
    pub(super) fn take_search_keys(&mut self) {
        self.take_zone(KeyZone::Search);
    }

    /// The buttons the page's header shows now, in their order.
    pub(super) fn header_buttons(&self) -> Vec<&'static str> {
        let mut all = Vec::new();
        if self.page_changed() {
            all.push("settings-revert");
        }
        if self.page_not_default() {
            all.push("settings-restore-defaults");
        }
        all
    }

    /// The zones Tab goes through: the page only when it has rows.
    fn zones(&self) -> Vec<KeyZone> {
        let mut all = vec![KeyZone::Search, KeyZone::List];
        if self.count() > 0 || self.page == Page::Terminal {
            all.push(KeyZone::Page);
        }
        all.extend((0..self.status_buttons().len()).map(KeyZone::Status));
        if !self.misses() {
            all.extend((0..self.header_buttons().len()).map(KeyZone::Header));
        }
        all.push(KeyZone::Close);
        all
    }

    /// A key that belongs to a zone rather than to a row: `Some(true)` when it is done,
    /// `Some(false)` when it is text for the search, `None` when the zone's own keys go on.
    pub(super) fn zone_key(
        &mut self,
        key: &str,
        m: &Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let zone = self.key_zone();
        if key == "tab" {
            self.tab(m.shift, window, cx);
            return Some(true);
        }
        if self.font_row_key(key, window, cx) {
            return Some(true);
        }
        if self.misses() && zone == KeyZone::Page && matches!(key, "enter" | "space") {
            self.press_miss_offer(self.selected, window, cx);
            return Some(true);
        }
        match (zone, key) {
            (KeyZone::Search, "enter") if self.query.is_empty() || self.misses() => Some(true),
            (KeyZone::Search, "enter" | "down") => {
                if self.zones().contains(&KeyZone::Page) {
                    self.enter_zone(KeyZone::Page, window, cx);
                }
                Some(true)
            }
            // The first Escape clears the text, the next one closes (behaviour 29).
            (KeyZone::Search, "escape") if !self.query.is_empty() => {
                self.query.clear();
                self.after_query(cx);
                Some(true)
            }
            (KeyZone::Search, "escape") => None,
            // Taken here: on Trusted Locations and Dev Containers ⌫ removes the selected entry,
            // and it did so while a search was typed.
            (KeyZone::Search, "backspace") if !self.query.is_empty() => {
                self.query.pop();
                self.after_query(cx);
                Some(true)
            }
            // No other key of the search reaches a row (behaviour 69).
            (KeyZone::Search, k) => Some(k.chars().count() > 1),
            (KeyZone::Header(i), "enter" | "space") => {
                match self.header_buttons().get(i).copied() {
                    Some("settings-revert") => self.revert_page(cx),
                    Some(_) => {
                        self.ask_reset_page(window, cx);
                        return Some(true);
                    }
                    None => {}
                }
                if i >= self.header_buttons().len() {
                    self.leave_button(window, cx);
                }
                Some(true)
            }
            (KeyZone::Close, "enter" | "space") => {
                self.close(window, cx);
                Some(true)
            }
            (KeyZone::Status(i), "enter" | "space") => {
                self.press_status(i, window, cx);
                Some(true)
            }
            // Escape keeps the page as it is (behaviour 19), and the dialog open.
            (KeyZone::Status(_), "escape") if self.asking_reset.is_some() || self.asking_close => {
                self.press_status(0, window, cx);
                Some(true)
            }
            (KeyZone::Status(_) | KeyZone::Header(_) | KeyZone::Close, "escape") => None,
            (KeyZone::Status(_) | KeyZone::Header(_) | KeyZone::Close, _) => Some(true),
            _ => None,
        }
    }

    /// Tab (`back`: Shift+Tab): the next stop of the Font page, else the next part of the dialog.
    pub(super) fn tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab_on_font(back, window, cx) {
            return;
        }
        let zone = self.key_zone();
        let all = self.zones();
        let at = all.iter().position(|z| *z == zone).unwrap_or(0);
        let by = if back { all.len() - 1 } else { 1 };
        let next = all[(at + by) % all.len()];
        self.enter_zone(next, window, cx);
        if next == KeyZone::Page && self.page == Page::Font && !self.misses() {
            self.tab_into_font(back, window, cx);
        }
    }

    /// The button that had the keys is gone: the page has them, or the list where it has no rows,
    /// never the window alone (behaviour 20).
    pub(super) fn leave_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_page = self.zones().contains(&KeyZone::Page);
        let zone = if on_page {
            KeyZone::Page
        } else {
            KeyZone::List
        };
        self.enter_zone(zone, window, cx);
    }

    pub(super) fn enter_zone(
        &mut self,
        zone: KeyZone,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.take_zone(zone);
        window.focus(&self.focus, cx);
        // The page of Terminal is one field: the keys go into it.
        if zone == KeyZone::Page && self.page == Page::Terminal && !self.misses() {
            self.focus_shell(window, cx);
        }
    }

    /// The search text without the words the page's name holds: "font size" marks and finds Size
    /// on Font (behaviour 23).
    pub(super) fn label_query(&self) -> String {
        crate::settings_model::words_beside_title(self.page, &self.query)
    }

    /// The first row of the page shown whose label holds the search text, else its first row.
    fn first_hit_row(&self) -> usize {
        let query = self.label_query();
        let shown = self.ai_row_order(self.count());
        let hit = crate::settings_rows::of(self.page)
            .filter(|r| self.page != Page::Ai || r.at.is_some_and(|at| shown.contains(&at)))
            .find(|r| r.at.is_some() && r.matches(&query))
            .and_then(|r| r.at);
        match self.page {
            _ if self.misses() => return 0,
            Page::Editor => hit.or_else(|| {
                let off = &self.ide.intentions.disabled;
                let i = off.iter().position(|l| label_matches(l, &query))?;
                Some(EDITOR_OPTIONS + i)
            }),
            Page::NaturalLanguages => ferris_idea_languages::dictionaries::CATALOG
                .iter()
                .position(|e| label_matches(e.name, &query)),
            // Keymap, Inspections and Advanced Settings list only what matches.
            Page::Advanced => None,
            _ => hit,
        }
        .unwrap_or(0)
        .min(self.count().saturating_sub(1))
    }

    /// [`row_in_view`] with this dialog's roll.
    pub(super) fn row_in_view(&self) -> impl IntoElement + use<> {
        // The answers of a question lie below their row and roll into view themselves.
        let answers = self.approval_answers_have_keys();
        row_in_view(
            if answers {
                Default::default()
            } else {
                self.reveal_row.clone()
            },
            self.page_scroll.clone(),
            self.key_zone() == KeyZone::Page && self.focused_row_button().is_none() && !answers,
            px(2.),
        )
    }

    /// The same for the lists that Keymap, Inspections and Grammar roll themselves.
    pub(super) fn reveal_in_table(&self) {
        if !self.reveal_row.get() || self.misses() {
            return;
        }
        match self.page {
            Page::Keymap => self
                .keymap_scroll
                .scroll_to_item(self.selected, gpui::ScrollStrategy::Top),
            Page::Inspections | Page::Grammar => self.table_scroll.scroll_to_item(self.selected),
            _ => return,
        }
        self.reveal_row.set(false);
    }
}

/// Measures the selected row it is a child of and rolls the page until the row is in view; with
/// `focused` the row carries the focus outline, `outside` the row, or the segments and buttons of a
/// row would cover it (a list cuts what is outside its rows: 0 there).
pub(super) fn row_in_view(
    reveal: std::rc::Rc<std::cell::Cell<bool>>,
    page: gpui::ScrollHandle,
    focused: bool,
    outside: gpui::Pixels,
) -> impl IntoElement {
    let measure = gpui::canvas(
        move |row, window, cx| {
            if !reveal.take() {
                return;
            }
            let area = page.bounds();
            // A margin of 4 shows that the row ends there.
            let below = row.bottom() + px(4.) - area.bottom();
            let above = area.top() + px(4.) - row.top();
            let by = if above > px(0.) {
                above
            } else if below > px(0.) {
                -below
            } else {
                return;
            };
            let mut offset = page.offset();
            offset.y = (offset.y + by).min(px(0.));
            page.set_offset(offset);
            // The next frame draws the page rolled.
            let view = window.current_view();
            cx.defer(move |cx| cx.notify(view));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    gpui::div()
        .absolute()
        .inset_0()
        .child(measure)
        .when(focused, |d| {
            d.child(
                gpui::div()
                    .absolute()
                    .top(-outside)
                    .bottom(-outside)
                    .left(-outside)
                    .right(-outside)
                    .child(focus_outline()),
            )
        })
}

/// The outline of the one control that has the keys (`SPEC-0388` behaviour 70): 2 px in the
/// theme's focus colour, or in one that can be seen ([`Palette::focus_outline`]), over the control it is a child of. A line of the dialog's ground inside it
/// keeps it apart from the fill of a selected list row, whose colour is near the focus colour.
pub(super) fn focus_outline() -> impl IntoElement {
    let p = Palette::current();
    gpui::div()
        .absolute()
        .inset_0()
        .rounded(px(4.))
        .border_2()
        .border_color(c(p.focus_outline()))
        .child(
            gpui::div()
                .size_full()
                .rounded(px(2.))
                .border_1()
                .border_color(c(p.dialog)),
        )
        .semantics(
            Semantics::new(Role::Group)
                .name("Focus")
                .test_id("settings-focus"),
        )
}
