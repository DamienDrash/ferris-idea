//! The Language row of Settings › Appearance (`SPEC-0369` behaviour 8): `System (…)` and the
//! shipped languages by their own names, stepped with ←/→, Enter or a click; the window switches
//! at once (behaviour 11).

use ferris_idea_i18n::t;
use gpui::{Context, div, prelude::*, px};

use super::SettingsView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

impl SettingsView {
    /// Moves the language `by` steps through System and the shipped languages and applies it.
    pub fn step_language(&mut self, by: isize, cx: &mut Context<Self>) {
        let next = crate::language::step(&self.ide.appearance.language, by);
        self.change_ide(|s| s.appearance.language = next, cx);
    }

    /// The row at index `i` of the Appearance page.
    pub(super) fn language_row(&self, i: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let on = i == self.selected;
        let shown = crate::language::shown(&self.ide.appearance.language);
        let label = t!("settings-appearance-language");
        div()
            .pt_2()
            .child(
                div()
                    .id(("settings-theme", i))
                    .min_h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .when(on, |d| d.child(self.row_in_view()))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(
                        div()
                            .relative()
                            .w(px(150.))
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(label.clone())
                                    .test_id("settings-language-label"),
                            )
                            .child(super::setting_label(
                                "appearance.language",
                                &self.label_query(),
                                p,
                            )),
                    )
                    .child(
                        div()
                            .relative()
                            .min_w(px(120.))
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(shown.clone())
                                    .test_id("settings-language-value"),
                            )
                            .child(shown.clone()),
                    )
                    .child(
                        super::options::option_note(
                            "settings-language-note".into(),
                            t!("settings-appearance-language-hint"),
                        )
                        .text_xs(),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.click_option(i, window, cx);
                    }))
                    .semantics(
                        Semantics::new(Role::ComboBox)
                            .name(label)
                            .value(shown)
                            .test_id("settings-language")
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::Write]),
                    ),
            )
            // What a language changes today (SPEC-0369 v2.1 behaviour 8).
            .child(
                div()
                    .pl_2()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(t!("settings-appearance-language-scope"))
                            .test_id("settings-language-scope"),
                    )
                    .child(t!("settings-appearance-language-scope")),
            )
            .when_some(crate::language::override_note(), |d, note| {
                d.child(div().pl_2().text_xs().text_color(c(p.ui_muted)).child(note))
            })
            .into_any_element()
    }
}
