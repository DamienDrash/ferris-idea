//! An empty place (`SPEC-0087` behaviour 21, `SPEC-0067` behaviour 25): one sentence that says why there
//! is nothing, and one button for the next step.

use ferris_idea_uidriver::{AxAction, Effect, Role};
use gpui::prelude::*;
use gpui::{Div, SharedString, Stateful, div};

use crate::palette::Palette;
use crate::semantics::{Annotated, Semantics};
use crate::workbench_view::c;

/// The button of an empty place, before it has something to do.
pub(crate) fn button(id: &'static str, words: String) -> Stateful<Div> {
    crate::metrics::button(id, words.clone(), false)
        .flex_none()
        .whitespace_nowrap()
        .semantics(
            Semantics::new(Role::Button)
                .name(words)
                .test_id(id)
                .action(AxAction::Click)
                .effects(&[Effect::None]),
        )
}

/// The sentence above `button`.
pub(crate) fn place(
    id: &'static str,
    sentence: impl Into<SharedString>,
    button: impl IntoElement,
) -> Div {
    let sentence = sentence.into();
    div()
        .px_3()
        .py_2()
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .child(
            div()
                .max_w_full()
                .whitespace_normal()
                .text_color(c(Palette::current().ui_text))
                .semantics(
                    Semantics::new(Role::Label)
                        .name(sentence.to_string())
                        .test_id(id),
                )
                .child(sentence),
        )
        .child(button)
}
