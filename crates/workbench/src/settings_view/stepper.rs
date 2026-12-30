//! Numbers and choices of a row for the mouse (`SPEC-0150` behaviour 2, `SPEC-0129` behaviour 14):
//! − and + beside a number, one button per choice. The arrow keys and Space on the row do the same.

use ferris_idea_i18n::t;
use gpui::{Context, ElementId, SharedString, div, prelude::*, px};

use super::SettingsView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

impl SettingsView {
    /// A button of row `row`: a press selects the row, gives it the keys and does `press`.
    fn row_button(
        &self,
        (row, id): (usize, String),
        (label, name): (String, String),
        chosen: Option<bool>,
        press: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        let node = Semantics::new(Role::Button)
            .name(name)
            .test_id(id.clone())
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        div()
            .id(ElementId::from(SharedString::from(id)))
            .flex_none()
            .h(px(24.))
            .min_w(px(24.))
            .px_1()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(c(p.separator))
            .cursor_pointer()
            .relative()
            .when(chosen == Some(true), |d| d.bg(c(p.tree_selection)))
            .when(chosen != Some(true), |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .child(label)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                // Not also a click on the row.
                cx.stop_propagation();
                this.give_page_keys(row, window, cx);
                press(this, cx);
                cx.notify();
            }))
            .semantics(match chosen {
                Some(on) => node.selected(on),
                None => node,
            })
    }

    /// `value` between − and +; `name` is what the number is, `id` starts the ids of the buttons.
    pub(super) fn stepper(
        &self,
        row: usize,
        id: &str,
        name: &str,
        value: String,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let less = self.row_button(
            (row, format!("{id}-less-{row}")),
            ("−".into(), t!("settings-decrease", field = name)),
            None,
            |this, cx| this.adjust(-1., cx),
            cx,
        );
        let more = self.row_button(
            (row, format!("{id}-more-{row}")),
            ("+".into(), t!("settings-increase", field = name)),
            None,
            |this, cx| this.adjust(1., cx),
            cx,
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(less)
            .child(
                div()
                    .min_w(px(36.))
                    .px_1()
                    .flex()
                    .justify_center()
                    .child(value),
            )
            .child(more)
    }

    /// Spaces or tabs of the language `name` in row `row`, the one in use marked.
    pub(super) fn tabs_or_spaces(
        &self,
        row: usize,
        name: &str,
        tabs: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut both = div().flex().flex_none().gap_1();
        for (id, label, on) in [
            ("spaces", t!("settings-style-spaces"), !tabs),
            ("tabs", t!("settings-style-tabs"), tabs),
        ] {
            both = both.child(self.row_button(
                (row, format!("settings-style-{id}-{row}")),
                (label.clone(), format!("{name}: {label}")),
                Some(on),
                // The one in use stays in use.
                move |this, cx| {
                    if !on {
                        this.adjust(0., cx);
                    }
                },
                cx,
            ));
        }
        both
    }
}
