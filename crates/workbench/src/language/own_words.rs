//! What a question of the person says while a language of their own is in use (`SPEC-0369`
//! behaviour 35): that its words are Ferris IDEA's.

use ferris_idea_i18n::{own_in_use, protected};
use gpui::{Div, ParentElement, Styled, div};

use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::workbench_view::c;

/// The line under the text of a question the window draws; nothing in a bundled language.
pub fn own_words() -> Option<Div> {
    own_in_use()?;
    let line = protected!("own-lang-question").to_string();
    Some(
        div()
            .relative()
            .semantics(
                Semantics::new(Role::Label)
                    .name(line.clone())
                    .test_id("own-words"),
            )
            .text_xs()
            .text_color(c(Palette::current().ui_muted))
            .whitespace_normal()
            .child(line),
    )
}

/// The detail of a question the system draws, with the same line at its end.
pub fn asked(detail: impl Into<String>) -> String {
    let mut detail = detail.into();
    if own_in_use().is_some() {
        if !detail.is_empty() {
            detail.push_str("\n\n");
        }
        detail.push_str(protected!("own-lang-question").as_str());
    }
    detail
}
