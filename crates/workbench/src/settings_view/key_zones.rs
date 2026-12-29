//! Where the keys of the Settings dialog go (`SPEC-0388` behaviours 27, 29, 67, 69, 70): Tab and
//! Shift+Tab move between the search, the page list, the rows of the page and the header's
//! buttons and never change the page; Enter and Down in the search hand the keys to the first
//! hit and never press it; the selected row rolls into view after a key.

use gpui::{Context, Modifiers, Window, prelude::*, px};

use super::{
    AI_COMPLETION_ENDPOINT, AI_COMPLETION_MODEL, AI_COMPLETION_USES_ROW, AI_ENDPOINT, AI_KEY,
    AI_MODEL, AI_OPTION_ROWS, AI_SERVICE_ROW, SettingsView,
};
use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::settings_model::{Page, label_matches};
use crate::workbench_view::c;
use ferris_idea_i18n::t;
use ferris_idea_ui::theme::ThemeId;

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

/// The rows of Editor › General in their order.
const EDITOR_ROWS: [&str; 12] = [
    "Remove trailing spaces on save (not on the caret line)",
    "Ensure every saved file ends with a line break",
    "Semantic highlighting from the language server",
    "Show parameter name hints",
    "Show usages of declarations",
    "Show usages above the declaration (else at the line end)",
    "Show code author",
    "Highlight usages of the symbol at the caret",
    "Fold one-line methods when a file opens",
    "Fold the imports of Java and Kotlin files when a file opens",
    "Show configuration values in place of ${…} placeholders",
    "Show code folding arrows",
];

/// The rows of the AI Assistant page as they are drawn, with the labels that name them.
const AI_ROWS: [(usize, &[&str]); 15] = [
    (0, &["Use AI features"]),
    (
        7,
        &[
            "Claude",
            "Connect with",
            "My Claude plan",
            "Anthropic API key",
        ],
    ),
    (1, &["Chat uses"]),
    (AI_OPTION_ROWS + AI_MODEL, &["Model"]),
    (AI_SERVICE_ROW, &["Service"]),
    (AI_OPTION_ROWS + AI_ENDPOINT, &["Endpoint"]),
    (AI_OPTION_ROWS + AI_KEY, &["API key"]),
    (2, &["Inline completion", "Suggest code at the caret"]),
    (8, &["Request style"]),
    (AI_OPTION_ROWS + AI_COMPLETION_MODEL, &["Completion model"]),
    (AI_COMPLETION_USES_ROW, &["Completion uses"]),
    (
        AI_OPTION_ROWS + AI_COMPLETION_ENDPOINT,
        &["Completion endpoint"],
    ),
    (4, &["Serve MCP to local agents over HTTP"]),
    (6, &["Allow agents and scripts to operate the window"]),
    (5, &["Terminal lines to attach"]),
];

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

    fn take_zone(&mut self, zone: KeyZone) {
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
            let all = self.zones();
            let at = all.iter().position(|z| *z == zone).unwrap_or(0);
            let by = if m.shift { all.len() - 1 } else { 1 };
            self.enter_zone(all[(at + by) % all.len()], window, cx);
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
                self.close(cx);
                Some(true)
            }
            (KeyZone::Status(i), "enter" | "space") => {
                self.press_status(i, window, cx);
                Some(true)
            }
            // Escape keeps the page as it is (behaviour 19).
            (KeyZone::Status(_), "escape") if self.asking_reset.is_some() => {
                self.press_status(0, window, cx);
                Some(true)
            }
            (KeyZone::Status(_) | KeyZone::Header(_) | KeyZone::Close, "escape") => None,
            (KeyZone::Status(_) | KeyZone::Header(_) | KeyZone::Close, _) => Some(true),
            _ => None,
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
        let hit = |labels: Vec<String>| labels.iter().position(|l| label_matches(l, &query));
        let fixed = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        if self.misses() {
            return 0;
        }
        match self.page {
            Page::Appearance => {
                let mut rows: Vec<String> =
                    ThemeId::ALL.iter().map(|t| t.name().to_owned()).collect();
                rows.extend([
                    t!("settings-appearance-editor-scheme"),
                    t!("settings-appearance-sync-with-os"),
                    t!("settings-appearance-compact-mode"),
                    t!("settings-appearance-startup-animation"),
                    t!("settings-appearance-button-names"),
                    t!("settings-appearance-language"),
                ]);
                hit(rows)
            }
            Page::Editor => {
                let mut rows = fixed(&EDITOR_ROWS);
                rows.extend(self.ide.intentions.disabled.iter().cloned());
                hit(rows)
            }
            Page::EditorTabs => hit(
                crate::settings_model::tab_setting_rows(&self.ide.editor.tabs)
                    .into_iter()
                    .map(|(l, _)| l.to_owned())
                    .collect(),
            ),
            Page::CodeStyle => {
                let mut rows = fixed(&["Hard wrap at", "Show the right margin in the editor"]);
                rows.extend(fixed(&ferris_idea_core::CODE_STYLE_LANGUAGES));
                hit(rows)
            }
            Page::NaturalLanguages => hit(ferris_idea_languages::dictionaries::CATALOG
                .iter()
                .map(|e| e.name.to_owned())
                .collect()),
            Page::Ai => {
                let shown = self.ai_row_order(self.count());
                AI_ROWS
                    .iter()
                    .filter(|(row, _)| shown.contains(row))
                    .find(|(_, labels)| labels.iter().any(|l| label_matches(l, &query)))
                    .map(|(row, _)| *row)
            }
            // Their labels stand in the order of the rows.
            Page::SystemSettings | Page::Font | Page::VersionControl | Page::DevContainers => {
                hit(fixed(self.page.fixed_labels()))
            }
            // Keymap, Inspections and Advanced Settings list only what matches.
            _ => None,
        }
        .unwrap_or(0)
        .min(self.count().saturating_sub(1))
    }

    /// [`row_in_view`] with this dialog's roll.
    pub(super) fn row_in_view(&self) -> impl IntoElement + use<> {
        row_in_view(
            self.reveal_row.clone(),
            self.page_scroll.clone(),
            self.key_zone() == KeyZone::Page,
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
