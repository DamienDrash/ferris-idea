//! What Return or a click does with the chosen result of Search Everywhere, said beforehand
//! (`SPEC-0067` v18 behaviour 27).

use ferris_idea_i18n::t;

use crate::everywhere_described::file_name;
use crate::everywhere_model::{Row, SELECT_ITEM};
use crate::everywhere_view::SETTINGS_PREFIX;

/// The actions safe mode refuses at once, whatever is open (`SPEC-0278` behaviour 5e).
// not-shown: action ids
const HELD_BACK: [&str; 3] = ["Run", "Debug", "ChangesView.Revert"];

/// Whether choosing `row` is refused while the project is `held` in safe mode.
pub(crate) fn refused(row: &Row, held: bool) -> bool {
    held && matches!(row, Row::Action(a) if HELD_BACK.contains(&a.id.as_str()))
}

/// "Return will: open zoo.py at line 2"; `line` counts from 0. While the AI chat chooses, a place is
/// `attached` instead of opened. Nothing for a heading.
pub(crate) fn sentence(row: &Row, line: Option<usize>, attached: bool) -> Option<String> {
    let what = match row {
        Row::Header(_) => return None,
        Row::Calculator(value) => t!("will-copy", value = value.clone()),
        Row::Action(a) if a.id.starts_with(SETTINGS_PREFIX) => {
            t!("will-settings", page = a.name.clone())
        }
        Row::Action(a) => match a.name.strip_suffix('…') {
            Some(name) => t!("will-ask", name = name),
            None => t!("will-run", name = a.name.clone()),
        },
        _ => {
            let name = file_name(row.path()?);
            match line {
                _ if attached => t!("will-attach", name = name),
                Some(line) => t!("will-open-at", name = name, line = line + 1),
                None => t!("will-open", name = name),
            }
        }
    };
    let key = match crate::keymaps::label(SELECT_ITEM).as_str() {
        // The person took the key away; the click still does it.
        "" => t!("will-click"),
        "↩" => t!("will-return"),
        key => key.to_owned(),
    };
    Some(t!("will-line", key = key, what = what))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_languages::everywhere::ActionHit;

    fn action(id: &str, name: &str) -> Row {
        Row::Action(ActionHit {
            id: id.into(),
            name: name.into(),
            shortcut: None,
            group: None,
            positions: Vec::new(),
        })
    }

    /// SPEC-0067 AK-18: each kind of result has its own words.
    #[test]
    fn each_kind_says_what_return_does() {
        let says = |row: Row, line| {
            let said = sentence(&row, line, false).unwrap();
            said.split_once(" will: ").unwrap().1.to_owned()
        };
        assert_eq!(says(action("SaveAll", "Save All"), None), "run “Save All”");
        assert_eq!(says(action("Run", "Run…"), None), "open “Run”");
        assert_eq!(
            says(action("Settings:Ai", "AI"), None),
            "open the settings page “AI”"
        );
        assert_eq!(says(Row::Calculator("42".into()), None), "copy 42");
        assert_eq!(sentence(&Row::Header("Files"), None, false), None);
    }

    /// SPEC-0067 AK-18: only what safe mode refuses is said to be refused, and only while it holds.
    #[test]
    fn a_refusal_is_said_only_in_safe_mode() {
        assert!(refused(&action("Run", "Run"), true));
        assert!(!refused(&action("Run", "Run"), false));
        assert!(!refused(&action("SaveAll", "Save All"), true));
    }
}
