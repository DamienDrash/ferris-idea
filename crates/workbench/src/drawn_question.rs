//! A [`DrawnQuestion`] as a window draws it: a dimmed backdrop over the whole window and the question
//! in a frame. The workbench and the Welcome window ask with it.

use ferris_idea_i18n::protected;
use ferris_idea_ui::tooltip::Tip;
use gpui::{AnyElement, ClickEvent, Context, Window, div, prelude::*, px};

use crate::dialogs::{DrawnQuestion, Tick};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Reserved, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

/// Draws `q` over everything else; `answer` takes the number of the button pressed. With `persons`
/// its answers are the person's alone (`SPEC-0393` behaviour 5): a screen reader reads and presses
/// them, and while it is shown a program that operates the window is refused. `tick` ticks a
/// box the question offers.
pub(crate) fn frame<V: 'static>(
    q: &DrawnQuestion,
    persons: bool,
    answer: fn(&mut V, usize, &mut Window, &mut Context<V>),
    tick: fn(&mut V, Tick, &mut Context<V>),
    cx: &mut Context<V>,
) -> AnyElement {
    q.drawn_at(cx.background_executor().now());
    let p = Palette::current();
    let buttons = q.drawn_order().into_iter().map(|i| {
        let focused = i == q.focused_answer() && q.ring_on_tick().is_none();
        crate::metrics::button(("drawn-question", i), q.buttons[i].clone(), focused)
            .relative()
            // Never narrower than its words: a row too long wraps instead.
            .flex_none()
            // The focus ring, outside the button so that nothing moves with it.
            .when(focused, |b| {
                let ring = div().absolute().inset(px(-4.)).rounded(px(7.));
                b.child(ring.border_2().border_color(c(p.focus)))
            })
            // Marked without a tooltip for the self-test's size check (SPEC-0261 v5).
            .tip_text(format!("drawn-question-button-{i}"), Tip::default())
            .when(persons, |b| {
                b.semantics(
                    Semantics::new(Role::Button)
                        .name(q.buttons[i].clone())
                        .test_id(format!("agents-answer-{i}"))
                        .action(AxAction::Click)
                        .focused(focused)
                        .reserved(Reserved::Decision),
                )
            })
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| answer(this, i, window, cx)),
            )
    });
    gpui::deferred(
        div()
            .id("drawn-question")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(gpui::rgba(0x0000_0040))
            .flex()
            .justify_center()
            // The frame is as tall as its content: stretched to the backdrop's height it
            // left a tall empty area below its buttons (SPEC-0261 v5 behaviour 5).
            .items_start()
            .pt(px(96.))
            .text_color(c(p.ui_text))
            .child(
                div()
                    .id("drawn-question-box")
                    .tip_text("drawn-question-frame", Tip::default())
                    .relative()
                    .when(persons, |d| {
                        d.semantics(
                            Semantics::new(Role::AlertDialog)
                                .name(q.message.clone())
                                .description(q.detail.clone())
                                .test_id("agents-question")
                                .modal()
                                .reserved(Reserved::Decision),
                        )
                    })
                    .w(px(440.))
                    .h_auto()
                    .flex_none()
                    .max_h(px(560.))
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .bg(c(p.popup))
                    .border_1()
                    .border_color(c(p.popup_border))
                    .rounded(px(8.))
                    .shadow_lg()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .whitespace_normal()
                            .child(q.message.clone()),
                    )
                    .when(!q.detail.is_empty(), |d| {
                        d.child(
                            div().text_color(c(p.ui_dim)).flex().flex_col().children(
                                q.detail
                                    .lines()
                                    .map(|l| {
                                        div().min_h(px(14.)).whitespace_normal().child(l.to_owned())
                                    })
                                    .collect::<Vec<_>>(),
                            ),
                        )
                    })
                    // A notice with only OK asks nothing.
                    .when(q.buttons.len() > 1, |d| {
                        d.children(crate::language::own_words())
                    })
                    .children(q.ticks().iter().map(|&(which, on)| {
                        let focused = q.ring_on_tick() == Some(which);
                        let (id, label) = match which {
                            Tick::FromNowOn => {
                                ("agents-remember", protected!("close-agents-from-now-on"))
                            }
                            Tick::FourHours => {
                                ("agents-four-hours", protected!("close-agents-four-hours"))
                            }
                        };
                        let label = String::from(label);
                        div()
                            .id(id)
                            .relative()
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .when(focused, |b| {
                                let ring = div().absolute().inset(px(-4.)).rounded(px(7.));
                                b.child(ring.border_2().border_color(c(p.focus)))
                            })
                            .child(if on { "☑" } else { "☐" })
                            .child(label.clone())
                            .semantics(
                                Semantics::new(Role::CheckBox)
                                    .name(label)
                                    .test_id(id)
                                    .action(AxAction::Click)
                                    .checked(on)
                                    .focused(focused)
                                    .reserved(Reserved::Decision),
                            )
                            .on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    tick(this, which, cx)
                                }),
                            )
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .children(buttons),
                    ),
            ),
    )
    .with_priority(4)
    .into_any_element()
}
