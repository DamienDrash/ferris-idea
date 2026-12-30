//! What a screen reader speaks of its own accord (`SPEC-0319` v20 behaviour 45e): the window's
//! sentences, each spoken once. They stand in the tree of the system beside what is drawn, so the
//! drawn answer is not live itself and its button is not spoken with it.

use gpui::{AnyElement, div, prelude::*, px};

use crate::semantics::{Annotated, Semantics};

/// How soon a sentence is spoken.
pub(super) use ferris_idea_uidriver::Live as Urgency;

/// The sentences of a window. Each one is an element of its own, so the same words said again are
/// spoken again; it stays until the next one comes.
#[derive(Default)]
pub(super) struct Announcer {
    /// The number of each sentence, its words, its urgency.
    said: Vec<(u64, String, Urgency)>,
    count: u64,
    /// The sentences were in a frame.
    drawn: bool,
}

impl Announcer {
    /// Speaks `sentence` with the next frame. Sentences of one frame are all spoken, in order.
    pub(super) fn say(&mut self, sentence: impl Into<String>, urgency: Urgency) {
        if std::mem::take(&mut self.drawn) {
            self.said.clear();
        }
        self.count += 1;
        self.said.push((self.count, sentence.into(), urgency));
    }

    /// The elements of this frame: without a look, taking no space and no click.
    pub(super) fn frame(&mut self) -> Vec<AnyElement> {
        self.drawn = !self.said.is_empty();
        self.said
            .iter()
            .map(|(number, sentence, urgency)| {
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .size(px(1.))
                    .semantics(Semantics::spoken(
                        format!("spoken-{number}"),
                        sentence.clone(),
                        *urgency,
                    ))
                    .into_any_element()
            })
            .collect()
    }
}
