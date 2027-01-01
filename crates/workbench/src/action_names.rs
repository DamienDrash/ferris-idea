//! The names of the actions in the window's language (`SPEC-0369` behaviours 1 to 4), as the keymap
//! page and Find Action show them. Keymaps and agents keep the ids and the English names of
//! [`action_title`]; a name the menus already have is read from `menus.ftl`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use ferris_idea_i18n as i18n;
use ferris_idea_languages::everywhere::action_title;
use ferris_idea_ui::tool_windows::ToolWindow;

use crate::menu_texts::{self, words};

// i18n-id: act-name-*
// i18n-id: act-group-*

/// Whether English, and so the program, has message `id`.
fn has(id: &str) -> bool {
    static IDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    IDS.get_or_init(|| i18n::syntax::message_ids(i18n::SOURCE))
        .contains(id)
}

/// The name of one of the ten actions that differ by a digit only.
fn numbered(id: &str) -> Option<String> {
    let number = |prefix: &str| {
        let rest = id.strip_prefix(prefix)?;
        (rest.len() == 1).then(|| rest.parse::<i64>().ok())?
    };
    number("GotoBookmark")
        .map(|n| i18n::t!("act-bookmark-goto-bookmark", number = n))
        .or_else(|| {
            number("ToggleBookmark").map(|n| i18n::t!("act-bookmark-toggle-bookmark", number = n))
        })
}

/// The name of action `id` in the window's language, when the program has one for it: the actions
/// of plugins keep the name their plugin gives.
pub fn translated(id: &str) -> Option<String> {
    let (english, _) = action_title(id);
    if let Some((label, _)) = ferris_idea_ui::menus::menu_title(id)
        && label == english
    {
        return Some(menu_texts::entry(id, label));
    }
    if let Some(name) = numbered(id) {
        return Some(name);
    }
    let own = format!("act-name-{}", words(id));
    if has(&own) {
        return Some(i18n::message(&own));
    }
    ToolWindow::ALL
        .into_iter()
        .find(|w| w.action() == id)
        .map(crate::button_names::window_name)
}

/// [`translated`], else the English name.
pub fn name(id: &str) -> String {
    translated(id).unwrap_or_else(|| action_title(id).0)
}

/// The name of the group Find Action shows beside an action, from its English name.
pub fn group(english: &str) -> String {
    [
        format!("menu-group-{}", words(english)),
        format!("act-group-{}", words(english)),
    ]
    .iter()
    .find(|id| has(id))
    .map_or_else(|| english.to_owned(), |id| i18n::message(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_languages::everywhere::{ACTION_TITLES, UNBOUND_ACTIONS};
    use ferris_idea_ui::keymap::Keymap;

    fn ids() -> BTreeSet<String> {
        let (default, macos) = (Keymap::bundled_default(), Keymap::bundled_macos());
        default
            .actions()
            .chain(macos.actions())
            .map(|(id, _)| id.to_owned())
            .chain(UNBOUND_ACTIONS.iter().map(|id| (*id).to_owned()))
            .chain(ACTION_TITLES.iter().map(|(id, _, _)| (*id).to_owned()))
            .collect()
    }

    /// SPEC-0369 behaviours 2 and 3: every action of the bundled keymaps and every group has a
    /// name in every language, and in English it is the name agents read.
    #[test]
    fn every_action_and_group_has_a_name_in_every_language() {
        let ids = ids();
        for language in i18n::languages() {
            let has = i18n::syntax::message_ids(&language.tag);
            for id in &ids {
                let own = format!("act-name-{}", words(id));
                if i18n::syntax::message_ids(i18n::SOURCE).contains(&own) {
                    assert!(has.contains(&own), "{own} in {}", language.tag);
                }
            }
        }
        i18n::in_english(|| {
            for id in &ids {
                assert_eq!(translated(id), Some(action_title(id).0), "{id}");
                if let Some(g) = action_title(id).1 {
                    assert_eq!(group(g), g, "{id}");
                    let own = [
                        format!("menu-group-{}", words(g)),
                        format!("act-group-{}", words(g)),
                    ];
                    assert!(own.iter().any(|m| has(m)), "no message for the group {g}");
                }
            }
        });
    }
}
