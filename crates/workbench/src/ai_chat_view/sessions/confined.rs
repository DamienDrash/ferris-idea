//! A terminal agent in the AI Chat window (`SPEC-0357` v5.9 behaviour 35): its row of +, the
//! person's Start in a confined terminal, and its session's read-only view of that terminal.

use gpui::{AnyElement, Context, Div, div, prelude::*, px};

use super::{AiChatView, Popup};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::workbench_view::c;

/// The line in place of the composer of a terminal agent's session.
const READ_ONLY: &str = "Read-only view of its confined terminal";

impl AiChatView {
    /// A terminal agent's row of +: it opens the question before the start.
    pub(super) fn confined_row(
        &self,
        id: String,
        name: String,
        off: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        Self::menu_row(
            format!("ai-new-agent-{id}"),
            name,
            Some(
                if off {
                    "AI features are off"
                } else {
                    "Starts in a confined terminal"
                }
                .to_owned(),
            ),
            off,
            Effect::None,
            None,
        )
        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
            if off {
                this.popup = None;
                cx.emit(crate::ai_chat_view::AiChatEvent::OpenAiSettings(
                    crate::AiRow::UseAiFeatures,
                ));
            } else {
                this.popup = Some(Popup::Confined(id.clone()));
            }
            cx.notify();
        }))
    }

    /// "Start <agent> in a confined terminal": its record and limits, Cancel and Start. Start is
    /// the person's alone (effect `trust`, reserved as a decision), as Run of a headless CLI.
    pub(super) fn confined_dialog(&self, agent: &str, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let (name, words) = self
            .agents
            .as_ref()
            .and_then(|a| a.read(cx).described(agent))
            .unwrap_or_else(|| (agent.to_owned(), String::new()));
        let title = format!("Start {name} in a confined terminal");
        let go = agent.to_owned();
        let button = |id: &'static str, label: &'static str, primary: bool, effect: Effect| {
            let mut sem = Semantics::new(Role::Button)
                .name(label)
                .test_id(id)
                .action(AxAction::Click)
                .effects(&[effect]);
            if effect == Effect::Trust {
                sem = sem.reserved(Reserved::Decision);
            }
            crate::metrics::button(id, label, primary)
                .relative()
                .semantics(sem)
        };
        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(360.))
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(title.clone())
                    .description(words.clone())
                    .test_id("ai-confined"),
            )
            .child(title)
            .child(div().text_xs().text_color(c(p.ui_dim)).child(format!(
                "{words}. It works in its own worktree, without Ferris IDEA's tools. This window shows its terminal and does not type into it."
            )))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        button("ai-confined-cancel", "Cancel", false, Effect::None).on_click(
                            cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.close_popup(cx)),
                        ),
                    )
                    .child(
                        button("ai-confined-start", "Start", true, Effect::Trust).on_click(
                            cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                let Some(agents) = this.agents.clone() else {
                                    return;
                                };
                                if agents.update(cx, |a, cx| a.start_terminal(&go, cx)) {
                                    this.close_popup(cx);
                                }
                            }),
                        ),
                    ),
            )
    }

    /// The read-only view of the confined terminal of hosted agent `id`, if it has one: its
    /// visible rows in the editor font. The terminal takes the view's width (`SPEC-0348` v9.9
    /// behaviour 61a) and the panel's height (v10.1 behaviour 61b): the columns and rows that fit
    /// are measured as the view is laid out.
    pub(in crate::ai_chat_view) fn confined_view(
        &self,
        id: &str,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let agents = self.agents.clone()?;
        let text = agents.read(cx).confined_screen(id)?;
        let p = Palette::current();
        let fit = id.to_owned();
        let panel = self.scroll.clone();
        let measure = gpui::canvas(
            move |bounds, window, cx| {
                let style = window.text_style();
                let size = style.font_size.to_pixels(window.rem_size());
                let run = style.to_run(1);
                let cell = window
                    .text_system()
                    .shape_line("0".into(), size, &[run], None)
                    .width;
                if f32::from(cell) > 0. {
                    // The padding of `p_2` and the border on both sides.
                    let room = f32::from(bounds.size.width) - 2. * (8. + 1.);
                    let cols = (room / f32::from(cell)).floor().max(0.) as u16;
                    // The rows that fit in the visible part of the transcript, less the same
                    // padding and border and the transcript's own padding; none before it is laid
                    // out.
                    let high = f32::from(panel.bounds().size.height);
                    let rows = (high > 0.).then(|| {
                        let room = high - 2. * (8. + 1.) - 16.;
                        (room / crate::fonts::line_height()).floor().max(0.) as u16
                    });
                    agents.update(cx, |a, _| a.fit_confined(&fit, cols, rows));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        Some(
            div()
                .p_2()
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(4.))
                .bg(c(p.island))
                .font_family(crate::fonts::editor_family())
                .text_sm()
                .whitespace_nowrap()
                .overflow_hidden()
                .relative()
                .semantics(
                    Semantics::new(Role::Label)
                        .name("Confined terminal")
                        .value(text.clone())
                        .test_id("ai-confined-screen"),
                )
                .child(measure)
                .children(
                    text.lines()
                        .map(|l| div().h(px(crate::fonts::line_height())).child(l.to_owned())),
                )
                .into_any_element(),
        )
    }

    /// The line in place of the composer of a terminal agent's session.
    pub(in crate::ai_chat_view) fn confined_line() -> AnyElement {
        let p = Palette::current();
        div()
            .flex_none()
            .p_2()
            .text_color(c(p.ui_muted))
            .relative()
            .semantics(
                Semantics::new(Role::Label)
                    .name(READ_ONLY)
                    .test_id("ai-confined-line"),
            )
            .child(READ_ONLY)
            .into_any_element()
    }
}
