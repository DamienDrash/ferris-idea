//! The pages of Settings › Appearance & Behavior › System Settings and Notifications, the editor
//! scheme row of Appearance and the Advanced Settings page (`SPEC-0337`).

use ferris_idea_core::AgentsWhenWindowCloses;
use ferris_idea_core::advanced_settings::{AdvancedSetting, Kind, Value};
use ferris_idea_i18n::{protected, t};
use gpui::{Context, Window, div, prelude::*, px};

use super::SettingsView;
use super::options::{Mark, option_note, row_label};
use crate::palette::{EDITOR_SCHEMES, Palette};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::Page;
use crate::settings_rows::label_of;
use crate::workbench_view::c;

/// What the scheme row shows for an empty choice.
// not-shown: compared; `settings-appearance-scheme-same-as-theme` is drawn
pub(super) const SAME_AS_THEME: &str = "Same as theme";

/// A row of a settings page, selected or not.
fn row(id: (&'static str, usize), on: bool, p: &Palette) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .min_h(px(28.))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(4.))
        .when(on, |d| d.bg(c(p.tree_selection)))
        .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
}

/// A value as `Value::shown` says it, in the language of the interface.
fn value_shown(value: &Value) -> String {
    match value {
        Value::Switch(true) => t!("settings-on"),
        Value::Switch(false) => t!("settings-off"),
        Value::Text(t) if t.is_empty() => t!("settings-advanced-empty"),
        other => other.shown(),
    }
}

/// The name of an advanced setting and the sentence below it, in the language of the interface.
pub(super) fn advanced_words(a: &AdvancedSetting) -> (String, String) {
    crate::settings_rows::by_key(a.key)
        .map_or_else(Default::default, |r| (r.shown(), r.hint_shown()))
}

pub(super) fn check(on: bool) -> &'static str {
    if on { "☑" } else { "☐" }
}

/// The row of what becomes of agents when their window closes, under the three switches.
const AGENTS_CLOSING: usize = 3;

impl SettingsView {
    /// The rows of System Settings: label, value and what the switch does (`SPEC-0337`
    /// behaviour 2).
    fn system_rows(&self) -> [(String, bool, String); 3] {
        let s = &self.ide.system;
        [
            (
                label_of("system.confirm_quit"),
                s.confirm_quit,
                // ⌘Q is a fixed key of the macOS application menu; other systems have no quit
                // key in the bundled keymap (`SPEC-0028` v9 behaviour 14).
                if cfg!(target_os = "macos") {
                    t!("settings-quit-help-key")
                } else {
                    t!("settings-quit-help")
                },
            ),
            (
                label_of("system.reopen_last_project"),
                s.reopen_last_project,
                t!("settings-reopen-help"),
            ),
            (
                label_of("system.save_on_frame_deactivation"),
                s.save_on_frame_deactivation,
                t!("settings-save-help"),
            ),
        ]
    }

    /// Enter, Space or a click on row `row` of System Settings or Notifications.
    pub(super) fn toggle_general(&mut self, row: usize, cx: &mut Context<Self>) {
        let page = self.page;
        self.change_ide(
            |s| match (page, row) {
                (Page::SystemSettings, 0) => s.system.confirm_quit = !s.system.confirm_quit,
                (Page::SystemSettings, 1) => {
                    s.system.reopen_last_project = !s.system.reopen_last_project
                }
                (Page::SystemSettings, 2) => {
                    s.system.save_on_frame_deactivation = !s.system.save_on_frame_deactivation
                }
                (Page::SystemSettings, AGENTS_CLOSING) => {
                    use AgentsWhenWindowCloses::{Ask, Keep, Stop};
                    let now = &mut s.system.agents_when_window_closes;
                    *now = match *now {
                        Ask => Keep,
                        Keep => Stop,
                        Stop => Ask,
                    }
                }
                (Page::Notifications, 0) => s.notifications.log_info = !s.notifications.log_info,
                _ => {}
            },
            cx,
        );
    }

    /// The scheme row of Appearance moves `by` through "Same as theme" and the bundled schemes
    /// (`SPEC-0337` behaviour 4).
    pub(super) fn cycle_scheme(&mut self, by: isize, cx: &mut Context<Self>) {
        self.change_ide(
            |s| {
                let names: Vec<&str> = std::iter::once("")
                    .chain(EDITOR_SCHEMES.iter().map(|(n, _)| *n))
                    .collect();
                let at = names
                    .iter()
                    .position(|n| *n == s.appearance.editor_scheme)
                    .unwrap_or(0) as isize;
                let next = (at + by).rem_euclid(names.len() as isize) as usize;
                s.appearance.editor_scheme = names[next].to_owned();
            },
            cx,
        );
    }

    /// The scheme the scheme row shows.
    pub fn editor_scheme_shown(&self) -> &str {
        match crate::palette::scheme_of(&self.ide.appearance.editor_scheme) {
            Some(_) => self.ide.appearance.editor_scheme.trim(),
            None => SAME_AS_THEME,
        }
    }

    /// The Advanced Settings rows shown for the search.
    pub fn advanced_rows(&self) -> Vec<&'static AdvancedSetting> {
        crate::settings_model::advanced_page_rows(
            &self.query,
            &self.advanced_query,
            self.advanced_modified_only,
            &self.ide,
        )
    }

    /// The bar above a page: its title and, where the page has settings of its own, "Revert
    /// changes" while it differs from what the dialog opened with and "Reset Page…" while it differs
    /// from the defaults (`SPEC-0105` v7 behaviour 8, `SPEC-0388` behaviour 19).
    pub(super) fn page_header(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let on = match self.key_zone() {
            super::KeyZone::Header(i) => self.header_buttons().get(i).copied(),
            _ => None,
        };
        let button = |id: &'static str, label: String, effect: Effect| {
            div()
                .id(id)
                .px_2()
                .py(px(2.))
                .rounded(px(4.))
                .flex_none()
                .whitespace_nowrap()
                // White with a grey border on the dialog colour (SPEC-0060 v15 behaviour 20).
                .bg(c(p.island))
                .border_1()
                .border_color(c(if on == Some(id) {
                    p.focus_outline()
                } else {
                    p.separator
                }))
                .text_xs()
                .cursor_pointer()
                .hover(|s| s.bg(c(p.tree_hover)))
                .relative()
                .child(label.clone())
                .when(on == Some(id), |d| {
                    d.child(super::key_zones::focus_outline())
                })
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .selected(on == Some(id))
                        .focused(on == Some(id))
                        .action(AxAction::Click)
                        .effects(&[effect]),
                )
        };
        // Where the page's settings belong (`SPEC-0105` v9 behaviour 13).
        let scope = |v: &Self| {
            let scope = match v.lowering {
                true => String::new(),
                false => v.page.scope_shown(),
            };
            div()
                .text_xs()
                .line_height(px(14.))
                .text_color(c(p.ui_muted))
                .child(scope.clone())
                .semantics(
                    Semantics::new(Role::Label)
                        .name(scope)
                        .test_id("settings-page-scope"),
                )
        };
        // The long sentence of the rights has a line of its own: in the gap beside the title it
        // would take the height of the table.
        let below = self.page == Page::AgentRights && !self.lowering;
        div()
            // As high as its sentence needs: half of one about security would say something else.
            .min_h(px(32.))
            .flex_none()
            .px_3()
            .py(px(2.))
            .flex()
            .when(below, |d| d.flex_wrap().pb_1())
            .items_center()
            .gap_x_2()
            .border_b_1()
            .border_color(c(p.separator))
            .child(
                div()
                    .map(|d| if below { d.flex_1() } else { d.flex_none() })
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(if self.lowering {
                        protected!("rights-lowers-security").to_string()
                    } else {
                        self.page.shown()
                    }),
            )
            .when(!below, |d| d.child(scope(self).flex_1().min_w_0()))
            .when(self.page_changed() && !self.lowering, |d| {
                let effect = if self.revert_guarded() {
                    Effect::Trust
                } else {
                    Effect::Write
                };
                d.child(
                    button(
                        "settings-revert",
                        protected!("settings-revert").into(),
                        effect,
                    )
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.revert_page(cx)),
                    ),
                )
            })
            .when(self.page_not_default() && !self.lowering, |d| {
                d.child(
                    // Only the question; what it does stands on its Reset.
                    button(
                        "settings-restore-defaults",
                        t!("settings-reset-page"),
                        Effect::None,
                    )
                    .on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, window, cx| this.ask_reset_page(window, cx),
                    )),
                )
            })
            .when(below, |d| d.child(scope(self).w_full()))
            .into_any_element()
    }

    fn advanced_selected(&self) -> Option<&'static AdvancedSetting> {
        self.advanced_rows().get(self.selected).copied()
    }

    /// Enter, Space, a click (`by` 0) or Left/Right (`by` ±1) on the selected Advanced Settings
    /// row: a switch turns over, a number moves a step; a text row is edited in the field.
    pub(super) fn step_advanced(&mut self, by: i64, cx: &mut Context<Self>) {
        let Some(a) = self.advanced_selected() else {
            return;
        };
        if matches!(a.kind, Kind::Number { .. }) && by == 0 {
            return;
        }
        self.change_ide(|s| a.step(s, by), cx);
    }

    /// Delete on Advanced Settings: the selected row back to its default (behaviour 5).
    pub(super) fn reset_advanced(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self.advanced_selected() else {
            return;
        };
        self.clear_note();
        self.change_ide(|s| a.reset(s), cx);
        if a.kind == Kind::Text {
            let shown = a.value(&self.ide);
            if let Value::Text(t) = shown {
                self.advanced_field.update(cx, |f, cx| f.set_text(&t, cx));
            }
        }
        cx.notify();
    }

    /// Enter on a text row: its value goes into the field below the list, which takes the focus.
    pub(super) fn edit_advanced(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(a) = self.advanced_selected() else {
            return false;
        };
        let Value::Text(text) = a.value(&self.ide) else {
            return false;
        };
        self.advanced_editing = Some(a.key);
        self.advanced_field
            .update(cx, |f, cx| f.set_text(&text, cx));
        let focus = self.advanced_field.read(cx).focus();
        window.focus(&focus, cx);
        cx.notify();
        true
    }

    /// Enter in the field: the text is checked and applied; a refused text changes nothing and
    /// the note says why (behaviour 5).
    /// A new address for problem reports asks first.
    pub(super) fn apply_advanced_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(a) = self
            .advanced_editing
            .and_then(ferris_idea_core::advanced_settings::find)
        else {
            return false;
        };
        let text = self.advanced_field.read(cx).state.buffer.text();
        let mut next = self.ide.clone();
        match a.set(&mut next, Value::Text(text.clone())) {
            Ok(())
                if a.key == super::exposing::REPORT_KEY
                    && self.asks_before_report_address(&text, window, cx) =>
            {
                false
            }
            Ok(()) => {
                self.clear_note();
                self.change_ide(|s| *s = next, cx);
                true
            }
            Err(e) => {
                self.tell(Err(t!("settings-value-not-saved", why = e.to_string())));
                cx.notify();
                false
            }
        }
    }

    /// Sets the Advanced Settings field (tests).
    pub fn set_advanced_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.advanced_field.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// System Settings (`SPEC-0337` behaviour 2).
    pub(super) fn system_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .children(
                self.system_rows()
                    .into_iter()
                    .enumerate()
                    .map(|(i, (label, on, hint))| {
                        self.option_row(
                            ("settings-system", i),
                            format!("settings-system-{i}"),
                            Mark::Check(on),
                            label,
                            cx,
                        )
                        .flex_wrap()
                        .child(
                            div()
                                .debug_selector(move || format!("settings-system-hint-{i}"))
                                .flex_1()
                                // Beside a long label the explanation takes a line of its own.
                                .min_w(px(220.))
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .child(hint),
                        )
                    }),
            )
            .child(self.agents_when_closing_row(cx))
            .child(
                div()
                    .pt_2()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(t!("settings-system-note")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(t!("settings-option-help")),
            )
            .into_any_element()
    }

    /// "When a window with working agents closes: Ask / Keep running / Stop" (`SPEC-0393` behaviour
    /// 5), a choice that Enter, Space and a click move on; the person's alone.
    fn agents_when_closing_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let now = match self.ide.system.agents_when_window_closes {
            AgentsWhenWindowCloses::Ask => protected!("settings-agents-closing-ask").to_string(),
            AgentsWhenWindowCloses::Keep => protected!("settings-agents-closing-keep").to_string(),
            AgentsWhenWindowCloses::Stop => protected!("settings-agents-closing-stop").to_string(),
        };
        self.option_row(
            ("settings-system", AGENTS_CLOSING),
            format!("settings-system-{AGENTS_CLOSING}"),
            Mark::Choice,
            protected!("settings-agents-closing").to_string(),
            cx,
        )
        .h_auto()
        .min_h(px(28.))
        .child(
            div()
                .relative()
                .semantics(
                    Semantics::new(Role::Label)
                        .name(now.clone())
                        .test_id("settings-agents-closing-value"),
                )
                .child(now),
        )
    }

    /// Notifications (`SPEC-0337` behaviour 3).
    pub(super) fn notifications_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                self.option_row(
                    ("settings-notifications", 0),
                    "settings-notifications-0".into(),
                    Mark::Check(self.ide.notifications.log_info),
                    label_of("notifications.log_info"),
                    cx,
                )
                .h_auto()
                .min_h(px(28.)),
            )
            .child(
                div()
                    .pt_2()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(t!("settings-notes-help")),
            )
            .into_any_element()
    }

    /// The scheme row of Appearance, row `i` of the page (`SPEC-0337` behaviour 4).
    pub(super) fn scheme_row(&self, i: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let shown = match self.editor_scheme_shown() {
            SAME_AS_THEME => t!("settings-appearance-scheme-same-as-theme"),
            name => name.to_owned(),
        };
        div()
            .pt_2()
            .child(
                row(("settings-theme", i), i == self.selected, p)
                    .when(i == self.selected, |d| d.child(self.row_in_view()))
                    .flex_wrap()
                    .child(
                        div()
                            .relative()
                            .w(px(150.))
                            .child(super::setting_label(
                                "appearance.editor_scheme",
                                &self.label_query(),
                                p,
                            ))
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(label_of("appearance.editor_scheme"))
                                    .test_id("settings-scheme-label"),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .min_w(px(120.))
                            .child(shown.clone())
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(shown)
                                    .test_id("settings-scheme-value"),
                            ),
                    )
                    .child(
                        option_note(
                            "settings-scheme-note".into(),
                            t!("settings-appearance-editor-scheme-hint"),
                        )
                        .text_xs(),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.click_option(i, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// Advanced Settings (`SPEC-0337` behaviour 5).
    pub(super) fn advanced_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let selected = self.selected;
        let rows = self.advanced_rows();
        let editing = self.advanced_editing;
        // Its own search and "Show modified only" (`SPEC-0337` v2 behaviour 5b).
        let only = self.advanced_modified_only;
        let tools = div()
            .flex()
            .items_center()
            .gap_2()
            .pb_1()
            .child(
                crate::metrics::field_frame()
                    .flex_1()
                    .relative()
                    .child(self.advanced_search.clone())
                    .children(self.tool_outline(0))
                    .semantics(
                        Semantics::new(Role::SearchInput)
                            .name(t!("settings-advanced-search"))
                            .value(self.advanced_query.clone())
                            .test_id("settings-advanced-search"),
                    ),
            )
            .child(
                div()
                    .id("settings-advanced-modified-only")
                    .relative()
                    .children(self.tool_outline(1))
                    .flex()
                    .gap_1()
                    .cursor_pointer()
                    .child(check(only))
                    .child(t!("settings-advanced-modified-only"))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.toggle_advanced_modified_only(cx)
                    }))
                    .semantics(
                        Semantics::new(Role::CheckBox)
                            .name(t!("settings-advanced-modified-only"))
                            .checked(only)
                            .focused(self.key_zone() == super::KeyZone::Tool(1))
                            .test_id("settings-advanced-modified-only")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    ),
            );
        // The page rolls as a whole when it is taller than its area (`SPEC-0105` v8 behaviour 12).
        div()
            .id("settings-advanced")
            .flex()
            .flex_col()
            .gap_1()
            .child(tools)
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .py_2()
                        .text_color(c(p.ui_muted))
                        .child(t!("settings-advanced-none")),
                )
            })
            .children(rows.into_iter().enumerate().map(|(i, a)| {
                let (label, hint) = advanced_words(a);
                let value = a.value(&self.ide);
                let modified = a.modified(&self.ide);
                let lowers = a.key == super::exposing::REPORT_KEY;
                let shown = match &value {
                    Value::Switch(b) => check(*b).to_owned(),
                    other => value_shown(other),
                };
                let number = matches!(a.kind, Kind::Number { .. });
                row(("settings-advanced-row", i), i == selected, p)
                    .when(i == selected, |d| d.child(self.row_in_view()))
                    .flex_col()
                    .items_start()
                    .py_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .w_full()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(row_label(a.label, &label, label.clone()))
                                    .when(lowers, |d| {
                                        d.child(
                                            div()
                                                .debug_selector(|| "settings-lowers-badge".into())
                                                .child(super::exposing::badge(i)),
                                        )
                                    }),
                            )
                            .when(number, |d| {
                                d.child(super::small_button(("advanced-less", i), "‹", p).on_click(
                                    cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                        this.selected = i;
                                        this.step_advanced(-1, cx);
                                    }),
                                ))
                            })
                            .child(
                                div()
                                    .max_w(px(320.))
                                    .truncate()
                                    .when(lowers, |d| {
                                        d.debug_selector(|| "settings-lowers-value".into())
                                    })
                                    .when(editing == Some(a.key), |d| d.text_color(c(p.ui_muted)))
                                    .child(shown),
                            )
                            .when(number, |d| {
                                d.child(super::small_button(("advanced-more", i), "›", p).on_click(
                                    cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                        this.selected = i;
                                        this.step_advanced(1, cx);
                                    }),
                                ))
                            })
                            .when(modified, |d| {
                                d.child(
                                    div()
                                        .id(("advanced-reset", i))
                                        .px_1()
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(c(p.separator))
                                        .text_xs()
                                        .hover(|s| s.bg(c(p.tree_hover)))
                                        .child(t!("settings-reset-one"))
                                        .on_click(cx.listener(
                                            move |this, _: &gpui::ClickEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.selected = i;
                                                this.reset_advanced(cx);
                                            },
                                        )),
                                )
                            }),
                    )
                    .child(div().text_xs().text_color(c(p.ui_muted)).child({
                        let value = value_shown(&a.default_value());
                        if modified {
                            t!("settings-advanced-key-modified", key = a.key, value = value)
                        } else {
                            t!("settings-advanced-key", key = a.key, value = value)
                        }
                    }))
                    .child(div().text_xs().text_color(c(p.ui_muted)).child(hint))
                    .children(self.exposing_lines(i, cx))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        if a.kind == Kind::Text {
                            this.selected = i;
                            this.edit_advanced(window, cx);
                        } else {
                            // A switch or a number: the page takes the keys (`SPEC-0105` v11
                            // behaviour 17).
                            this.click_option(i, window, cx);
                        }
                    }))
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(label)
                            .value(value_shown(&value))
                            .test_id(format!("settings-advanced-row-{i}"))
                            .selected(i == selected)
                            .announced(
                                i == selected
                                    && self.key_zone() == super::KeyZone::Page
                                    && !self.exposure_answers_have_keys(),
                            )
                            .action(AxAction::Click)
                            .effects(&[Effect::Write]),
                    )
            }))
            .child(
                div()
                    .pt_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_color(c(p.ui_muted)).child(
                        match editing.and_then(ferris_idea_core::advanced_settings::find) {
                            Some(a) => advanced_words(a).0,
                            None => t!("settings-advanced-text-value"),
                        },
                    ))
                    .child(
                        crate::metrics::field_frame()
                            .flex_1()
                            .child(self.advanced_field.clone()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(t!("settings-advanced-help")),
            )
            .into_any_element()
    }

    /// Closes the dialog's event flow for the field: Escape and Tab leave it (behaviour 5).
    pub(super) fn leave_advanced_field(&mut self, window: &mut Window, cx: &mut gpui::App) {
        self.advanced_editing = None;
        window.focus(&self.focus, cx);
    }
}
