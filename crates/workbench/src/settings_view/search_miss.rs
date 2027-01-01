//! What the Settings dialog shows when the search finds nothing (`SPEC-0388` behaviour 26): the
//! text that matches no setting, the nearest words the search knows, Clear Search, and the same
//! text as a search among the actions. The page shown before stays and comes back.

use ferris_idea_i18n::t;
use gpui::{Context, Window, div, prelude::*, px};

use super::{SettingsEvent, SettingsView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::{Page, keymap_rows, nearest_words};
use crate::workbench_view::c;

/// What a person can do after a miss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MissOffer {
    /// Search for this word instead.
    Word(String),
    /// Clear Search.
    Clear,
    /// Search Actions for the text.
    Actions,
}

impl SettingsView {
    /// Whether the search holds text that no page and no action matches.
    pub fn misses(&self) -> bool {
        !self.lowering
            && !self.query.trim().is_empty()
            && self.rows.is_empty()
            && self.pages().iter().all(|p| *p == Page::Keymap)
    }

    /// Whether no action matches the search text (before the rows are read again).
    pub(super) fn keymap_misses(&self) -> bool {
        keymap_rows(&crate::keymaps::current(), &self.extra, &self.query).is_empty()
    }

    /// The pages the list shows: those with hits, Keymap only with actions that match; all of
    /// them on a miss, so the list stays usable.
    pub fn listed(&self) -> Vec<Page> {
        if self.covered() {
            return Page::ALL.to_vec();
        }
        let mut pages = self.pages();
        if self.rows.is_empty() {
            pages.retain(|p| *p != Page::Keymap);
        }
        pages
    }

    /// Shows a page chosen in the list; after a miss the search is cleared, or the page would
    /// stay hidden behind the miss.
    pub(super) fn show_from_list(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.covered() {
            self.query.clear();
        }
        self.show(page, cx);
        self.header_at = None;
        self.list_has_keys = true;
    }

    pub(super) fn miss_offers(&self) -> Vec<MissOffer> {
        let mut all: Vec<MissOffer> = nearest_words(&self.query)
            .into_iter()
            .map(MissOffer::Word)
            .collect();
        all.push(MissOffer::Clear);
        // The Welcome window has no project and so no search among the actions.
        if self.root.is_some() {
            all.push(MissOffer::Actions);
        }
        all
    }

    pub(super) fn press_miss_offer(
        &mut self,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.miss_offers().get(i).cloned() {
            Some(MissOffer::Word(w)) => self.query = w,
            Some(MissOffer::Clear) => self.query.clear(),
            Some(MissOffer::Actions) => {
                cx.emit(SettingsEvent::SearchActions(self.query.trim().to_owned()));
                return;
            }
            None => return,
        }
        self.after_query(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn miss_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let text = t!("settings-miss", query = self.query.trim());
        let offers = self.miss_offers();
        let words = offers.iter().any(|o| matches!(o, MissOffer::Word(_)));
        let button = |(i, o): (usize, MissOffer)| {
            let label = match &o {
                MissOffer::Word(w) => w.clone(),
                MissOffer::Clear => t!("empty-clear"),
                MissOffer::Actions => t!("settings-miss-actions", query = self.query.trim()),
            };
            let on = i == self.selected && self.key_zone() == super::key_zones::KeyZone::Page;
            crate::metrics::button(("settings-miss", i), label.clone(), false)
                .relative()
                .when(on, |d| d.child(super::key_zones::focus_outline()))
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .selected(on)
                        .test_id(format!("settings-miss-{i}"))
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.press_miss_offer(i, window, cx)
                }))
        };
        let (near, rest): (Vec<_>, Vec<_>) = offers
            .into_iter()
            .enumerate()
            .partition(|(_, o)| matches!(o, MissOffer::Word(_)));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(text.clone())
                            .test_id("settings-miss"),
                    )
                    .child(text),
            )
            .when(words, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_color(c(p.ui_muted))
                                .child(t!("settings-miss-similar")),
                        )
                        .children(near.into_iter().map(button)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(rest.into_iter().map(button)),
            )
            .into_any_element()
    }
}
