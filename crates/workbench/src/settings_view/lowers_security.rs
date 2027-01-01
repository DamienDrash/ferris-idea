//! The filter "Lowers security" of the Settings dialog (`SPEC-0388` behaviours 35, 37 and 38): every
//! row that lowers security with its state and what it exposes, and every right of that kind agents
//! hold, by project. The list only leads to the rows: nothing is switched or withdrawn here.

use ferris_idea_core::{Grant, advanced_settings};
use ferris_idea_i18n::{Protected, protected};
use gpui::{AnyElement, Context, Window, div, prelude::*, px};

use super::ai_sessions_section::{APPROVAL_ROW, approval_shown};
use super::exposing::{REPORT_KEY, exposes, on, why_on};
use super::key_zones::{KeyZone, focus_outline};
use super::rights_page::{MCP_HTTP_ROW, WINDOW_ROW, meaning, plain_name};
use super::{AI_COMPLETION_ENDPOINT, AI_ENDPOINT, AI_OPTION_ROWS, SettingsView, ai_saved};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::{Page, text_matches};
use crate::settings_rows::label_at;
use crate::workbench_view::c;

/// The rows of the table "Lowers security" but the address of problem reports, whose place on
/// Advanced Settings depends on that page's own search.
const ROWS: [(Page, usize); 11] = [
    (Page::Ai, 0),
    (Page::Ai, AI_OPTION_ROWS + AI_ENDPOINT),
    (Page::Ai, AI_OPTION_ROWS + AI_COMPLETION_ENDPOINT),
    (Page::Ai, APPROVAL_ROW),
    (Page::AgentRights, MCP_HTTP_ROW),
    (Page::AgentRights, WINDOW_ROW),
    (Page::VersionControl, 1),
    (Page::VersionControl, 3),
    (Page::VersionControl, 4),
    (Page::DevContainers, 0),
    (Page::DevContainers, 1),
];

/// Where an entry leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Row(Page, usize),
    /// The address of problem reports.
    Report,
    /// The cell of this right and project.
    Right(usize, usize),
}

/// One entry of the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowersSecurity {
    /// The title of its page.
    pub page: String,
    pub label: String,
    /// On, Off, the address, the choice, or the project that granted the right.
    pub state: String,
    pub exposes: String,
    /// Why it is on by default.
    pub why: Option<String>,
    place: Place,
}

impl LowersSecurity {
    fn matches(&self, query: &str) -> bool {
        let text = format!(
            "{} {} {} {}",
            self.page, self.label, self.state, self.exposes
        );
        query.split_whitespace().all(|w| text_matches(&text, w))
    }

    /// What is spoken: the row, its state, what it exposes and why it is on.
    fn spoken(&self) -> String {
        let mut all = vec![&self.page, &self.label, &self.state, &self.exposes];
        all.extend(&self.why);
        all.into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// An address, or that there is none.
fn address(text: &str) -> String {
    match text.trim() {
        "" => protected!("rights-state-empty").into(),
        a => a.to_owned(),
    }
}

impl SettingsView {
    /// Whether the page area shows something else than the page: the filter, or the offers of a
    /// search without a hit. No control of the page is there then.
    pub(super) fn covered(&self) -> bool {
        self.lowering || self.misses()
    }

    /// The entries the filter shows for the search text.
    pub fn lowering_rows(&self) -> Vec<LowersSecurity> {
        let state = |page: Page, row: usize| -> String {
            let i = row.wrapping_sub(AI_OPTION_ROWS);
            match on(&self.ide, self.devc_switches, page, row) {
                Some(true) => protected!("rights-state-on").into(),
                Some(false) => protected!("rights-state-off").into(),
                None if row == APPROVAL_ROW => {
                    approval_shown(self.ide.ai.sessions.keyboard_approval).into()
                }
                None => address(ai_saved(&self.ide.ai, i)),
            }
        };
        let rows = ROWS.iter().filter_map(|(page, row)| {
            Some(LowersSecurity {
                page: page.shown(),
                label: label_at(*page, *row),
                state: state(*page, *row),
                exposes: exposes(&self.ide, self.devc_switches, *page, *row)?.into(),
                why: why_on(*page, *row).map(Into::into),
                place: Place::Row(*page, *row),
            })
        });
        let report = (advanced_settings::ADVANCED
            .iter()
            .filter(|a| a.key == REPORT_KEY))
        .map(|a| LowersSecurity {
            page: Page::Advanced.shown(),
            label: super::general_pages::advanced_words(a).0,
            state: address(&self.ide.database.report_url),
            exposes: protected!("rights-exposes-report-address").into(),
            why: None,
            place: Place::Report,
        });
        let rights = self
            .rights
            .projects
            .iter()
            .enumerate()
            .flat_map(|(column, p)| {
                (Grant::ALL.iter().enumerate())
                    .filter(|(_, g)| g.lowers_security() && p.held.contains(g))
                    .map(move |(i, g)| LowersSecurity {
                        page: Page::AgentRights.shown(),
                        label: plain_name(*g).into(),
                        state: protected!("rights-state-granted", project = &p.name).into(),
                        exposes: meaning(*g).into(),
                        why: None,
                        place: Place::Right(i + 1, column),
                    })
            });
        rows.chain(report)
            .chain(rights)
            .filter(|r| r.matches(&self.query))
            .collect()
    }

    /// The filter is pressed: its list stands in place of the page, or the page comes back.
    pub(super) fn toggle_lowering(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.lowering;
        // What the page asks or records ends as when another page is shown.
        self.show(self.page, cx);
        if on {
            self.read_rights(cx);
            self.devc_info(cx);
        }
        self.lowering = on;
        self.enter_zone(KeyZone::Filter, window, cx);
        cx.notify();
    }

    /// A key of the filter's list. It takes all of them: the page behind it gets none.
    pub(super) fn lowering_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let last = self.count().saturating_sub(1);
        match key {
            "up" => self.selected = self.selected.saturating_sub(1),
            "down" => self.selected = (self.selected + 1).min(last),
            "home" => self.selected = 0,
            "end" => self.selected = last,
            "enter" | "space" => self.open_lowering(self.selected, window, cx),
            "escape" => self.enter_zone(KeyZone::Filter, window, cx),
            // Text goes to the search.
            k => return k.chars().count() > 1,
        }
        self.reveal_row.set(true);
        cx.notify();
        true
    }

    /// Shows the row of entry `i` on its page, with the keys on it and nothing pressed.
    pub(super) fn open_lowering(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.lowering_rows().get(i).map(|r| r.place) else {
            return;
        };
        self.query.clear();
        let (page, row) = match place {
            Place::Row(page, row) => (page, row),
            Place::Right(row, _) => (Page::AgentRights, row),
            Place::Report => (Page::Advanced, 0),
        };
        self.show(page, cx);
        let row = match place {
            Place::Report => self.report_row(cx),
            // An address whose service is not chosen has no field: the switch above it has the keys.
            Place::Row(Page::Ai, row) if !self.ai_row_order(self.count()).contains(&row) => 0,
            _ => row,
        };
        self.give_page_keys(row, window, cx);
        if let Place::Right(_, column) = place {
            self.select_rights_column(column);
        }
        self.reveal_row.set(true);
        cx.notify();
    }

    /// The toggle beside the search, with the number of its rows.
    pub(super) fn lowering_filter(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let has_keys = self.key_zone() == KeyZone::Filter;
        let text =
            protected!("rights-filter-lowers", count = self.lowering_rows().len()).to_string();
        div()
            .id("settings-filter-lowers")
            .relative()
            .min_w_0()
            .px_2()
            .h(px(26.))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .rounded(px(4.))
            .border_1()
            .border_color(c(p.field_border()))
            .when(self.lowering, |d| d.bg(c(p.tree_selection)))
            .hover(|d| d.bg(c(p.tree_hover)))
            .when(has_keys, |d| d.child(focus_outline()))
            .child(super::general_pages::check(self.lowering))
            .child(div().min_w_0().truncate().child(text.clone()))
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                this.toggle_lowering(window, cx)
            }))
            .semantics(
                Semantics::new(Role::CheckBox)
                    .name(text)
                    .checked(self.lowering)
                    .focused(has_keys)
                    .test_id("settings-filter-lowers")
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .into_any_element()
    }

    /// The list of the filter in the page area.
    pub(super) fn lowering_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let rows = self.lowering_rows();
        let keys = self.key_zone() == KeyZone::Page;
        let help: Protected = if rows.is_empty() {
            protected!("rights-filter-lowers-none", query = self.query.trim())
        } else {
            protected!("rights-filter-lowers-help")
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(help.to_string())
                            .test_id("settings-lowering-help"),
                    )
                    .child(help.to_string()),
            )
            .children(rows.into_iter().enumerate().map(|(i, r)| {
                let on = keys && i == self.selected;
                div()
                    .id(("settings-lowering", i))
                    .relative()
                    .w_full()
                    .px_2()
                    .py_1()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|d| d.bg(c(p.tree_hover)))
                    .when(on, |d| {
                        d.bg(c(p.tree_selection))
                            .child(super::key_zones::row_in_view(
                                self.reveal_row.clone(),
                                self.page_scroll.clone(),
                                true,
                                px(0.),
                            ))
                    })
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(r.spoken())
                            .selected(on)
                            .focused(on)
                            .test_id(format!("settings-lowering-{i}"))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(r.label),
                            )
                            .child(div().flex_none().max_w(px(260.)).child(r.state)),
                    )
                    .child(div().text_color(c(p.ui_muted)).child(r.page))
                    .child(div().w_full().child(r.exposes))
                    .children(r.why.map(|w| div().w_full().child(w)))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.open_lowering(i, window, cx)
                    }))
            }))
            .into_any_element()
    }
}
