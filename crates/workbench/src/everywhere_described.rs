//! What Search Everywhere says to screen readers and the UI driver (`SPEC-0067` behaviour 26).

use std::path::Path;

use ferris_idea_i18n::t;
use ferris_idea_languages::endpoints::EndpointKind;
use ferris_idea_uidriver::security::{effects_of_action, reserved_action};
use ferris_idea_uidriver::{AxAction, Effect, Reserved, Role};

use crate::everywhere_model::Row;
use crate::everywhere_view::SETTINGS_PREFIX;
use crate::semantics::Semantics;

/// A control of the popup that changes only what it shows.
pub(crate) fn control(role: Role, id: impl Into<String>, name: impl Into<String>) -> Semantics {
    Semantics::new(role)
        .name(name)
        .test_id(id)
        .action(AxAction::Click)
        .effects(&[Effect::None])
}

/// Row `i` of the results: its name is what was found, its description where. A click chooses it, and that is
/// the person's unless it only goes somewhere.
pub(crate) fn row(row: &Row, i: usize, selected: bool) -> Semantics {
    let id = format!("ew-row-{i}");
    let place =
        |path: &str, line: usize| t!("search-line", file = file_name(path), line = line + 1);
    let hit = |name: String, about: Vec<String>| {
        let about: Vec<String> = about.into_iter().filter(|a| !a.is_empty()).collect();
        let hit = control(Role::ListItem, id.clone(), name).selected(selected);
        match about.is_empty() {
            true => hit,
            false => hit.description(about.join(", ")),
        }
    };
    match row {
        Row::Header(title) => Semantics::new(Role::Heading)
            .name(crate::everywhere_view::heading(title))
            .test_id(id),
        Row::Calculator(value) => {
            hit(format!("= {value}"), Vec::new()).reserved(Reserved::Clipboard)
        }
        Row::File(f) => {
            let folder = Path::new(&f.path).parent().map(|d| d.display().to_string());
            let folder = folder.filter(|d| !d.is_empty());
            let about = folder.map(|d| t!("search-file", folder = d));
            hit(file_name(&f.path), about.into_iter().collect())
        }
        Row::Class(s) | Row::Symbol(s) => {
            let inside = (!s.container.contains('/') && !s.container.is_empty())
                .then(|| t!("search-in", container = s.container.clone()));
            let name = format!("{}{}", s.name, s.params.as_deref().unwrap_or_default());
            hit(
                name,
                vec![inside.unwrap_or_default(), place(&s.path, s.line)],
            )
        }
        Row::Action(a) => {
            let page = a.id.starts_with(SETTINGS_PREFIX);
            let group = if page {
                Some(t!("search-setting"))
            } else {
                a.group.clone()
            };
            let said = hit(a.name.clone(), group.into_iter().collect());
            let said = match a.shortcut.clone().filter(|s| !s.is_empty()) {
                Some(keys) => said.keyboard_shortcut(keys),
                None => said,
            };
            match opening(&a.id) {
                Some(why) => said.reserved(why),
                None => said,
            }
        }
        Row::Endpoint(e) => {
            let at = &e.endpoint;
            let client = (at.kind == EndpointKind::Client).then(|| t!("search-client"));
            hit(
                format!("{} {}", at.method_label(), at.path),
                vec![
                    at.handler.clone(),
                    client.unwrap_or_default(),
                    place(&at.file.to_string_lossy(), at.line),
                ],
            )
        }
        Row::Text(t) => hit(t.text.trim().to_owned(), vec![place(&t.path, t.line)]),
    }
}

/// Why running the action or opening the settings page `id` by a click is the person's; `None`
/// for an action known to change nothing. A program has `invoke`, `choose` and `settings`, which
/// check it (`SPEC-0319` behaviours 48, 49 and 51).
fn opening(id: &str) -> Option<Reserved> {
    if id.starts_with(SETTINGS_PREFIX) {
        return Some(Reserved::Settings);
    }
    let harmless = effects_of_action(id).is_some_and(|e| e == [Effect::None]);
    reserved_action(id).or((!harmless).then_some(Reserved::Decision))
}

pub(crate) fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0067 AK-17: a click on a row is not a way round the rights of an action.
    #[test]
    fn only_harmless_actions_open_for_a_program() {
        assert_eq!(opening("GotoFile"), None);
        for id in ["Run", "$Undo", "TrustProject", "no such action"] {
            assert_eq!(opening(id), Some(Reserved::Decision), "{id}");
        }
        assert_eq!(opening("$Paste"), Some(Reserved::Clipboard));
        assert_eq!(opening("Settings:Ai"), Some(Reserved::Settings));
    }
}
