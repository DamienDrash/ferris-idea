//! The names of Undo steps in the window's language (`SPEC-0369` behaviour 14). A step keeps its
//! English name where it is stored and where agents read it; it is worded where it is drawn, so a
//! change of language changes the names of the steps taken before.

use ferris_idea_i18n::t;

/// The name of a refactoring's step as it is shown: the forms Ferris IDEA builds itself are
/// worded, a name from a language server or an agent stays as it is.
pub(crate) fn change_step(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("Change Signature of ") {
        return t!("f-step-signature", name = rest);
    }
    if let Some((from, to)) = name
        .strip_prefix("Rename ")
        .and_then(|r| r.split_once(" to "))
    {
        return t!("f-step-rename", from = from, name = to);
    }
    if let Some((what, to)) = name
        .strip_prefix("Move ")
        .and_then(|r| r.split_once(" to "))
    {
        return t!("f-step-move", name = what, folder = to);
    }
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In English a step's name stays the one it has.
    #[test]
    fn the_english_words_are_the_labels() {
        ferris_idea_i18n::in_english(|| {
            for name in [
                "Rename add to sum",
                "Move a.rs to src",
                "Change Signature of f",
                "Extract Method",
            ] {
                assert_eq!(change_step(name), name);
            }
        });
    }
}
