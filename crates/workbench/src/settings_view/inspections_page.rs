//! Settings › Editor › Inspections (`SPEC-0315` behaviours 4, 8 and 9): the list in language
//! groups, one line per inspection, and the selected one with its description, severity and Reset.
//! Side by side where both have room, one below the other in a narrow dialog.

use ferris_idea_i18n::t;
use ferris_idea_languages::inspections::{InspectionInfo, Level};
use ferris_idea_ui::tooltip::Tip;
use gpui::{Context, Window, div, prelude::*, px};

use super::key_zones::{KeyZone, row_in_view};
use super::{SettingsView, dialog_top, on_off, page_list_width};
use crate::doc_model::{DocBlock, description_blocks};
use crate::inspection_words::{about, language, name};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::{Page, dialog_size, inspection_child, inspection_rows};
use crate::workbench_view::{c, measure};

/// The height of a row and of a group's heading.
const ROW: f32 = 24.;
/// The sign of a severity and the gap to its word.
const SIGN: f32 = 14.;
const SIGN_GAP: f32 = 4.;
/// A page narrower than this has the details below the list, if it is at least so high in a
/// dialog of this height.
const NARROW: f32 = 660.;
const STACK_HEIGHT: f32 = 380.;

/// The severity in full, as the button of the details, a tip and a screen reader say it.
fn level_name(level: Level) -> String {
    match level {
        Level::Error => t!("settings-level-error"),
        Level::Warning => t!("settings-level-warning"),
        Level::Weak => t!("settings-level-weak"),
        Level::Info => t!("settings-level-fix-only"),
    }
}

/// The severity in the list: a sign and a short word, never a colour alone.
fn level_short(level: Level) -> (&'static str, String) {
    match level {
        Level::Error => ("status/error", t!("settings-level-error")),
        Level::Warning => ("status/warning", t!("settings-level-warning")),
        Level::Weak => ("status/info", t!("settings-level-weak-short")),
        Level::Info => (
            "codeInsight/intentionBulb",
            t!("settings-level-fix-only-short"),
        ),
    }
}

impl SettingsView {
    /// Page Up and Page Down roll the description of the selected inspection (behaviour 9).
    pub(super) fn roll_about(&mut self, key: &str) -> bool {
        let down = match key {
            "pagedown" => true,
            "pageup" => false,
            _ => return false,
        };
        if self.page != Page::Inspections {
            return false;
        }
        crate::scroll_bar::turn_page(&self.about_scroll, down);
        true
    }

    pub(super) fn inspections_page(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let rows = inspection_rows(&self.query);
        let viewport = window.viewport_size();
        let (width, height) = dialog_size(
            (f32::from(viewport.width), f32::from(viewport.height)),
            dialog_top(),
        );
        // Without the page's padding and the dialog's borders.
        let room = width - page_list_width(width, window) - 26.;
        let stacked = room < NARROW && height >= STACK_HEIGHT;
        let chosen = rows.get(self.selected).cloned();
        // Another inspection's description starts at its first line.
        let shown = chosen.as_ref().map(|r| r.id);
        if self.about_of != shown {
            self.about_of = shown;
            self.about_scroll.set_offset(Default::default());
        }
        let list = self.inspection_list(&rows, window, cx);
        let details = chosen.map(|r| self.inspection_details(&r, stacked, cx));
        let muted = c(p.ui_muted);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            // The page's header names the profile's file too: a small dialog keeps its room.
            .when(!stacked, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_color(muted)
                        .child(t!("settings-inspections-profile")),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(stacked, |d| d.flex_col().gap_2())
                    .when(!stacked, |d| d.gap_3())
                    .child(if stacked {
                        list.w_full().flex_1().min_h_0()
                    } else {
                        list.w(px(((room - 12.) * 0.6).floor()))
                            .flex_none()
                            .h_full()
                    })
                    .children(details),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(muted)
                    .child(t!("settings-inspections-help")),
            )
            .into_any_element()
    }

    /// The rows under the headings of their languages, with the scroll bar beside them.
    fn inspection_list(
        &self,
        rows: &[InspectionInfo],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = Palette::current();
        // As wide as the longest short word, in every row, so that the signs stand below each other.
        let wide = measure(window, 12.);
        let level_width = [Level::Error, Level::Warning, Level::Weak, Level::Info]
            .into_iter()
            .map(|l| wide(&level_short(l).1))
            .fold(0., f32::max)
            .ceil()
            + SIGN
            + SIGN_GAP
            + 1.;
        let mut lines = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            if i == 0 || rows[i - 1].language != r.language {
                lines.push(
                    div()
                        .flex_none()
                        .h(px(ROW))
                        .px_2()
                        .flex()
                        .items_center()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(div().min_w_0().truncate().child(language(r.language)))
                        .into_any_element(),
                );
            }
            lines.push(self.inspection_row(i, r, level_width, cx));
        }
        div()
            .flex()
            .child(
                div()
                    .id("settings-inspections")
                    .track_scroll(&self.table_scroll)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(lines),
            )
            .child(crate::scroll_bar::vertical(
                "settings-inspections-scrollbar",
                t!("settings-page-inspections"),
                &self.table_scroll,
                c(p.ui_dim).opacity(0.6),
            ))
    }

    fn inspection_row(
        &self,
        i: usize,
        r: &InspectionInfo,
        level_width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let (enabled, level) = self.inspection_profile.state(r.id);
        let changed = self.inspection_profile.is_changed(r.id);
        let on = i == self.selected;
        let keys = self.key_zone() == KeyZone::Page;
        let shown = name(r.id);
        let (sign, word) = level_short(level);
        let mut facts = vec![language(r.language), level_name(level)];
        if changed {
            facts.push(t!("settings-page-modified"));
        }
        let facts = facts.join(" · ");
        let tip = format!("{shown}\n{facts}");
        // not-shown-from: test ids
        let (row_id, check_id) = (
            format!("settings-inspection-row-{}", r.id),
            format!("settings-inspection-check-{}", r.id),
        );
        // not-shown-to-here
        div()
            .id(("settings-inspection", i))
            .flex_none()
            .h(px(ROW))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(4.))
            .relative()
            .when(on, |d| {
                d.bg(c(p.tree_selection)).child(row_in_view(
                    self.reveal_row.clone(),
                    self.table_scroll.clone(),
                    keys,
                    px(0.),
                ))
            })
            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .when(changed, |d| d.text_color(c(p.link)))
            .child(
                div()
                    .id(("settings-inspection-check", i))
                    .flex_none()
                    .w(px(14.))
                    .relative()
                    .child(if enabled { "☑" } else { "☐" })
                    .semantics(
                        Semantics::new(Role::CheckBox)
                            .name(shown.clone())
                            .test_id(check_id)
                            .checked(enabled)
                            .action(AxAction::Click)
                            .effects(&[Effect::Write]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.selected = i;
                        this.change_inspection(false, cx);
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .flex()
                    .gap_1()
                    .child(div().min_w_0().truncate().child(shown.clone()))
                    // A change from the default is not told by the colour alone.
                    .when(changed, |d| d.child(div().flex_none().child("•")))
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(shown.clone())
                            .test_id(format!("{row_id}-name")),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(level_width))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(SIGN_GAP))
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(crate::icon_images::icon_sized(sign, SIGN))
                    .child(div().whitespace_nowrap().child(word))
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(level_name(level))
                            .test_id(format!("{row_id}-level")),
                    ),
            )
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(shown)
                    .description(facts)
                    .test_id(row_id)
                    .checked(enabled)
                    .selected(on)
                    // The page has the focus; ↑ and ↓ move between its rows.
                    .announced(on && keys)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                this.selected = i;
                cx.notify();
            }))
            .tooltip(move |_, cx| crate::tips::view(Tip::plain(tip.clone()), cx))
            .into_any_element()
    }

    /// The selected inspection: its name, id, description, severity and Reset.
    fn inspection_details(
        &self,
        r: &InspectionInfo,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = Palette::current();
        let muted = c(p.ui_muted);
        let (enabled, level) = self.inspection_profile.state(r.id);
        let id_line = match r.short_name {
            Some(s) => format!("{} · {s}", r.id),
            None => r.id.to_owned(),
        };
        let heading = div()
            .flex_none()
            .flex()
            .map(|d| {
                if stacked {
                    d.flex_wrap().items_center().gap_x_2()
                } else {
                    d.flex_col().gap_1()
                }
            })
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(name(r.id))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(name(r.id))
                            .test_id("settings-inspection-name"),
                    ),
            )
            .child(div().text_xs().text_color(muted).child(id_line));
        let blocks = description_blocks(&about(r.id))
            .into_iter()
            .map(|b| match b {
                DocBlock::Code(t) => div()
                    .font_family(crate::fonts::editor_family())
                    .text_color(muted)
                    .children(
                        t.lines()
                            .map(|l| div().child(l.to_owned()))
                            .collect::<Vec<_>>(),
                    ),
                DocBlock::Text(t, _) => div().child(t),
                _ => div(),
            });
        // A long description scrolls by the wheel, its bar and Page Up/Down: severity and Reset
        // stay in view.
        let text = div()
            .flex_initial()
            .min_h_0()
            .relative()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("settings-inspection-about")
                    .track_scroll(&self.about_scroll)
                    .min_h_0()
                    .pr(px(12.))
                    .overflow_y_scroll()
                    .child(
                        div().relative().children(blocks).semantics(
                            Semantics::new(Role::Label)
                                .name(about(r.id))
                                .test_id("settings-inspection-about"),
                        ),
                    ),
            )
            .child(div().absolute().top_0().bottom_0().right_0().child(
                crate::scroll_bar::vertical(
                    "settings-inspection-about-scrollbar",
                    name(r.id),
                    &self.about_scroll,
                    c(p.ui_dim).opacity(0.6),
                ),
            ));
        let severity = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap_x_2()
            .gap_y_1()
            .items_center()
            .child(div().text_color(muted).child(t!("settings-level")))
            .child(
                div()
                    .id("settings-inspection-severity")
                    .px_2()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(p.separator))
                    .hover(|s| s.bg(c(p.tree_hover)))
                    .relative()
                    .child(level_name(level))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(level_name(level))
                            .test_id("settings-inspection-severity")
                            .action(AxAction::Click)
                            .effects(&[Effect::Write]),
                    )
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.change_inspection(true, cx)
                    })),
            )
            .child(div().text_color(muted).child(on_off(enabled)))
            .child(
                div()
                    .id("settings-inspection-reset")
                    .text_color(c(p.link))
                    .cursor_pointer()
                    .relative()
                    .child(t!("settings-reset-one"))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("settings-reset-one"))
                            .test_id("settings-inspection-reset")
                            .action(AxAction::Click)
                            .effects(&[Effect::Write]),
                    )
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.reset_inspection(cx)),
                    ),
            );
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .map(|d| if stacked { d.gap_1() } else { d.gap_2() })
            .child(heading)
            .child(text)
            .child(severity)
    }

    /// Rolls the list until the selected inspection is in view.
    pub(super) fn reveal_inspection(&self) {
        let rows = inspection_rows(&self.query);
        self.table_scroll
            .scroll_to_item(inspection_child(&rows, self.selected));
    }
}
