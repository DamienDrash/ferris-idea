//! Baselines on the Gantt board of the Tickets tool window (`SPEC-0352` v7 behaviours 113, 114):
//! Save Baseline… asks for a name and saves today's schedule as the person; the Baseline choice
//! draws each item's saved span as a thin bar and names its variance in words.

use ferris_idea_core::tickets::baseline::default_name;
use ferris_idea_core::tickets::planning::Day;
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, Entity, Window, div, prelude::*, px};

use super::TicketsToolView;
use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, Effect, Role, Semantics};
use crate::tickets_edit::Edit;
use crate::workbench_view::c;

impl TicketsToolView {
    /// Save Baseline…: the name field, filled with `baseline-YYYY-MM-DD` (behaviour 113).
    pub fn open_baseline_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = default_name(self.model.today());
        let field = cx.new(EditorView::field);
        field.update(cx, |f, cx| f.set_text(&name, cx));
        window.focus(&field.read(cx).focus(), cx);
        self.baseline_name = Some(field);
        cx.notify();
    }

    /// Puts `text` in the baseline's name field (checks).
    pub fn set_baseline_name(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(f) = &self.baseline_name {
            f.update(cx, |f, cx| f.set_text(text, cx));
        }
    }

    /// Whether the name field is open.
    pub fn baseline_form_open(&self) -> bool {
        self.baseline_name.is_some()
    }

    /// Save of the name field: today's schedule as a new baseline, as the person; a used name
    /// is the note (behaviour 113).
    pub fn save_baseline(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.baseline_name.take() else {
            return;
        };
        let name = f.read(cx).state.buffer.text();
        let today = self.model.today();
        self.send(Edit::SaveBaseline { name, today }, cx);
    }

    /// Cancel of the name field.
    pub fn cancel_baseline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.baseline_name = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The Baseline choice: `None` or a saved name, kept for the workspace (behaviour 114).
    pub fn choose_baseline(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.change_board(|s| s.baseline = name, cx);
    }

    /// The field of Save Baseline…, focused for typing.
    pub(super) fn baseline_field(&self) -> Option<&Entity<EditorView>> {
        self.baseline_name.as_ref()
    }

    /// The Gantt board's baseline row: Save Baseline…, or its name field, and the choice of the
    /// baseline with the project finish's variance (behaviours 113, 114).
    pub(super) fn baseline_bar(&self, finish: Option<Day>, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let mut row: Vec<AnyElement> = Vec::new();
        if let Some(field) = &self.baseline_name {
            row.push(
                div()
                    .id("tickets-baseline-name")
                    .w(px(220.))
                    .child(crate::metrics::field_frame().child(field.clone()))
                    .semantics(
                        Semantics::new(Role::TextInput)
                            .name(t!("tickets-baseline-name"))
                            .test_id("tickets-baseline-name"),
                    )
                    .into_any_element(),
            );
            row.push(Self::button(
                "tickets-baseline-save".into(),
                t!("tickets-save"),
                false,
                Effect::Write,
                cx,
                |this, _, cx| this.save_baseline(cx),
            ));
            row.push(Self::button(
                "tickets-baseline-cancel".into(),
                t!("common-cancel"),
                false,
                Effect::None,
                cx,
                |this, window, cx| this.cancel_baseline(window, cx),
            ));
        } else if !self.model.remote {
            row.push(Self::button(
                "tickets-baseline-new".into(),
                t!("tickets-baseline-save"),
                false,
                Effect::None,
                cx,
                |this, window, cx| this.open_baseline_form(window, cx),
            ));
        }
        let chosen = self.model.board_settings().baseline.clone();
        row.push(
            div()
                .pl_2()
                .text_color(c(p.ui_dim))
                .child(t!("tickets-baseline"))
                .into_any_element(),
        );
        row.push(Self::button(
            "tickets-baseline-none".into(),
            t!("common-none"),
            chosen.is_none(),
            Effect::None,
            cx,
            |this, _, cx| this.choose_baseline(None, cx),
        ));
        for b in self.model.baselines() {
            let name = b.name.clone();
            row.push(Self::button(
                format!("tickets-baseline-{}", b.name),
                b.name.clone(),
                chosen.as_deref() == Some(b.name.as_str()),
                Effect::None,
                cx,
                move |this, _, cx| this.choose_baseline(Some(name.clone()), cx),
            ));
        }
        let status = match (chosen.as_deref(), self.model.chosen_baseline()) {
            (None, _) => None,
            (Some(n), None) => Some(t!("tickets-baseline-gone", name = n)),
            (Some(_), Some(b)) => match (finish, b.finish) {
                (Some(now), Some(then)) => Some(match now.0 - then.0 {
                    0 => t!("tickets-baseline-as"),
                    n if n > 0 => t!("tickets-baseline-later", n = n),
                    n => t!("tickets-baseline-earlier", n = -n),
                }),
                _ => Some(t!("tickets-baseline-no-finish")),
            },
        };
        if let Some(s) = status {
            row.push(
                div()
                    .id("tickets-baseline-variance")
                    .pl_2()
                    .text_color(c(p.ui_muted))
                    .child(s.clone())
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(s)
                            .test_id("tickets-baseline-variance"),
                    )
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_1()
            .children(row)
            .into_any_element()
    }
}
