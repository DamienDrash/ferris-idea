//! What safe mode holds back says so before the press: the mark and the words of a held button
//! (`SPEC-0278` v12 behaviour 5e), and which words the safe mode banner has room for (behaviour 7).

use ferris_idea_i18n::protected;
use ferris_idea_ui::tooltip::Tip;
use gpui::{AnyElement, Div, IntoElement, ParentElement, Styled, div, px};

use crate::icon_images::icon_sized;
use crate::palette::Palette;
use crate::semantics::{Annotated, Semantics};
use crate::workbench_view::c;

/// What does not happen in safe mode when the button is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// Run and Debug: no program starts.
    Start,
    /// Commit and Rollback: Git changes nothing.
    Git,
}

impl Held {
    /// That it is held back, and what does not happen: one line each.
    fn lines(self) -> [String; 2] {
        let what = match self {
            Held::Start => protected!("trust-held-start").to_string(),
            Held::Git => protected!("trust-held-git").to_string(),
        };
        [protected!("trust-held").to_string(), what]
    }
}

/// The shield, `size` wide.
pub(crate) fn shield(size: f32) -> AnyElement {
    icon_sized("ferris-idea/shield", size)
}

/// `icon` with the shield on its lower right corner while `held`; it takes no more room.
pub(crate) fn marked(icon: AnyElement, held: Option<Held>) -> AnyElement {
    if held.is_none() {
        return icon;
    }
    let shield = div().absolute().right(px(-4.)).bottom(px(-3.));
    div()
        .relative()
        .flex_none()
        .child(icon)
        .child(shield.child(self::shield(12.)))
        .into_any_element()
}

/// `tip` with the words below it while `held`.
pub(crate) fn tip(mut tip: Tip, held: Option<Held>) -> Tip {
    tip.details.extend(held.into_iter().flat_map(Held::lines));
    tip
}

/// `said` with the words as its description while `held`.
pub(crate) fn described(said: Semantics, held: Option<Held>) -> Semantics {
    match held {
        Some(held) => said.description(held.lines().join(". ")),
        None => said,
    }
}

/// The words below a header button that has the keyboard focus. The button describes itself with
/// them, so a screen reader gets no second copy.
pub(crate) fn hint(held: Held) -> Div {
    let k = Palette::current().tooltip;
    let words = div()
        .px(px(8.))
        .py(px(4.))
        .rounded(px(4.))
        .border_1()
        .border_color(c(k.border))
        .bg(c(k.background))
        .text_color(c(k.text))
        .text_size(px(12.))
        .whitespace_nowrap()
        .relative()
        .semantics(Semantics::marked("held-hint"))
        .children(held.lines().map(|line| div().child(line)));
    crate::metrics::under_button(false, div().pt(px(4.)).child(words))
}

/// The most lines of the banner.
pub(crate) const LINES: usize = 2;

/// What the banner says in `room` for its words: the sentence, and whether the note on the key,
/// `note` wide, stands beside it. `wide` measures a text.
pub(crate) fn banner_words<'a>(
    whole: &'a str,
    short: &'a str,
    note: f32,
    room: f32,
    wide: impl Fn(&str) -> f32,
) -> (&'a str, bool) {
    // Each line but the last ends before a word that did not fit.
    let word = |text: &str| text.split(' ').map(&wide).fold(0., f32::max);
    let fits = |text: &str, room: f32| {
        // Text without spaces breaks at any letter.
        let lost = word(text).min(room / 4.) * (LINES - 1) as f32;
        wide(text) + lost <= room * LINES as f32
    };
    if note > 0. && fits(whole, room - note) {
        (whole, true)
    } else if fits(whole, room) {
        (whole, false)
    } else {
        (short, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0278 AK-20 (behaviour 7): the note goes first, then the sentence is the short one, which
    /// has two lines at most in every language where the banner is 480 px wide.
    #[test]
    fn the_banner_gives_way_note_first() {
        // Wider than the letters of the window's font at 14 px.
        let wide = |text: &str| {
            text.chars()
                .map(|c| if c > '\u{2e80}' { 14. } else { 7.5 })
                .sum()
        };
        for tag in ["en", "de", "bg", "zh-CN"] {
            let catalog = ferris_idea_i18n::Catalog::new(tag);
            let [whole, short] =
                ["trust-banner", "trust-banner-short"].map(|id| catalog.format(id, &[]));
            let at = |room| banner_words(&whole, &short, 200., room, wide);
            assert_eq!(at(1400.), (&*whole, true), "{tag}");
            let mut shown = Vec::new();
            for room in (100..1400).rev() {
                let now = at(room as f32);
                if shown.last() != Some(&now) {
                    shown.push(now);
                }
            }
            assert_eq!(shown, [(&*whole, true), (&whole, false), (&short, false)]);
            // 480 less the shield, the gaps, the edges and the button.
            let button = wide(&catalog.format("answer-trust", &[])) + 26.;
            let room = 480. - 16. - 16. - 24. - button;
            assert!(wide(&short) <= 2. * room - 60., "{tag}: {short} in {room}");
        }
    }

    /// The words of a held button; nothing without.
    #[test]
    fn only_a_held_button_has_the_words() {
        let held = tip(Tip::plain("Run"), Some(Held::Start));
        assert_eq!(
            held.details,
            [
                "Held back: this project is in safe mode",
                "Ferris IDEA starts none of its programs"
            ]
        );
        assert_eq!(tip(Tip::plain("Run"), None), Tip::plain("Run"));
    }
}
