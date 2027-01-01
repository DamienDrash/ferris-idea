//! The names and descriptions of the inspections in the window's language (SPEC-0369 behaviour 14,
//! SPEC-0315 behaviour 8). `crates/languages` keeps its English for MCP, the profile file and the
//! suppression comments: here it is only worded where the window draws it. The examples of a
//! description are code and stay as they are.

use ferris_idea_i18n::{message, t};
use ferris_idea_languages::inspections::{catalogue, description, name_of};

use crate::everywhere_view::SETTINGS_PREFIX;

/// What stands before the id in the Search Everywhere entry of an inspection, after
/// [`SETTINGS_PREFIX`].
// not-shown: part of an action id
pub(crate) const ENTRY_PREFIX: &str = "Inspections/";

/// What separates the description of an inspection from its example.
// not-shown: compared with the description of the languages crate
const EXAMPLE: &str = "\n\nReported:\n";

fn of(kind: &str, id: &str) -> String {
    message(&format!("inspection-{kind}-{}", id.replace('.', "-")))
}

/// The name of the inspection `id`; an id that is none of Ferris IDEA's stays as it is.
// i18n-id: inspection-name-*
pub(crate) fn name(id: &'static str) -> String {
    match description(id) {
        Some(_) => of("name", id),
        None => name_of(id).to_owned(),
    }
}

/// The lines of an example that are sentences, not code, and their messages.
// not-shown-from: lines of the descriptions of the languages crate, compared
const SENTENCES: [(&str, &str); 4] = [
    ("After the quick fix:", "inspection-fixed"),
    (
        "After the quick fix the line is removed.",
        "inspection-line-removed",
    ),
    (
        "After the quick fix the declaration is removed.",
        "inspection-declaration-removed",
    ),
    (
        "After the quick fix the statement is deleted.",
        "inspection-statement-deleted",
    ),
];
// not-shown-to-here

/// A line of an example as the window shows it: code stays.
// i18n-id: inspection-fixed inspection-line-removed inspection-declaration-removed
// i18n-id: inspection-statement-deleted
fn example_line(line: &str) -> String {
    SENTENCES
        .iter()
        .find(|(english, _)| *english == line)
        .map_or_else(|| line.to_owned(), |(_, id)| message(id))
}

/// The description of the inspection `id`, its example behind it.
// i18n-id: inspection-about-*
pub(crate) fn about(id: &str) -> String {
    let Some(english) = description(id) else {
        return String::new();
    };
    let about = of("about", id);
    match english.split_once(EXAMPLE) {
        Some((_, example)) => {
            let example: Vec<String> = example.split('\n').map(example_line).collect();
            format!(
                "{about}\n\n{}\n{}",
                t!("inspection-reported"),
                example.join("\n")
            )
        }
        None => about,
    }
}

/// The language group of an inspection (`InspectionInfo::language`).
pub(crate) fn language(group: &str) -> String {
    // not-shown-from: the groups of the languages crate, compared
    match group {
        "Java" => t!("inspection-language-java"),
        "Kotlin" => t!("inspection-language-kotlin"),
        "JavaScript and TypeScript" => t!("inspection-language-javascript"),
        "Python" => t!("inspection-language-python"),
        "Properties" => t!("inspection-language-properties"),
        "Natural language" => t!("inspection-language-prose"),
        "General" => t!("inspection-language-general"),
        other => other.to_owned(),
    }
    // not-shown-to-here
}

/// The inspection whose English name is `english`, in the window's language; anything else stays.
/// Two inspections with one English name have one name in every language.
pub(crate) fn name_of_english(english: &str) -> String {
    catalogue()
        .into_iter()
        .find(|i| i.name == english)
        .map_or_else(|| english.to_owned(), |i| name(i.id))
}

/// A row of the context actions as the window shows it: a row named after an inspection and
/// "Disable rule '…'" name it in the window's language. The English title stays the key.
pub(crate) fn action_title(title: &str) -> String {
    // not-shown-from: the title of the languages crate, compared
    let rule = title
        .strip_prefix("Disable rule '")
        .and_then(|rest| rest.strip_suffix('\''));
    // not-shown-to-here
    match rule {
        Some(rule) => t!("inspection-disable-rule", name = name_of_english(rule)),
        None => name_of_english(title),
    }
}

/// The name and, to tell Java's from Kotlin's, the language of an inspection.
fn entry_title(name: &str, language: &str) -> String {
    format!("{name} ({language})")
}

/// The Search Everywhere entries of the inspections: id and English title.
pub(crate) fn search_entries() -> impl Iterator<Item = (String, String)> {
    catalogue().into_iter().map(|i| {
        (
            format!("{SETTINGS_PREFIX}{ENTRY_PREFIX}{}", i.id),
            entry_title(i.name, i.language),
        )
    })
}

/// The entry of the inspection `id` (without [`ENTRY_PREFIX`]) in the window's language.
pub(crate) fn entry_shown(id: &str) -> Option<String> {
    catalogue()
        .into_iter()
        .find(|i| i.id == id)
        .map(|i| entry_title(&name(i.id), &language(i.language)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGUAGES: [&str; 4] = ["en", "de", "zh-CN", "bg"];

    /// The ids of the messages of `tag`'s inspections file.
    fn ids_of(tag: &str) -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../i18n/locales")
            .join(tag)
            .join("inspections.ftl");
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once(" = "))
            .filter(|(_, text)| !text.trim().is_empty())
            .map(|(id, _)| id.to_owned())
            .collect()
    }

    /// SPEC-0315 AK-8: every inspection has a name and a description in every language, a new one
    /// without them fails here, and no message is left over from one that is gone.
    #[test]
    fn every_inspection_has_its_texts_in_every_language() {
        let inspections = catalogue();
        for tag in LANGUAGES {
            let ids = ids_of(tag);
            for i in &inspections {
                for kind in ["name", "about"] {
                    let id = format!("inspection-{kind}-{}", i.id.replace('.', "-"));
                    assert!(ids.contains(&id), "{tag}: {id}");
                }
            }
            let of_one = |id: &&String| {
                id.starts_with("inspection-name-") || id.starts_with("inspection-about-")
            };
            assert_eq!(
                ids.iter().filter(of_one).count(),
                2 * inspections.len(),
                "{tag}"
            );
        }
    }

    /// A sentence between the examples without a message would stay English in every language.
    #[test]
    fn the_examples_are_code_or_known_sentences() {
        for i in catalogue() {
            let english = description(i.id).unwrap();
            let (_, example) = english.split_once(EXAMPLE).expect(i.id);
            for line in example.split('\n') {
                let code = line.is_empty() || line.starts_with("    ");
                let known = SENTENCES.iter().any(|(sentence, _)| *sentence == line);
                assert!(code || known, "{}: {line}", i.id);
            }
        }
    }

    /// In English the messages are the words of the languages crate, which agents read; a group
    /// without a message of its own would show English in German.
    #[test]
    fn the_english_messages_are_the_crates_words() {
        ferris_idea_i18n::in_english(|| {
            for i in catalogue() {
                assert_eq!(name(i.id), i.name, "{}", i.id);
                assert_eq!(about(i.id), description(i.id).unwrap(), "{}", i.id);
                assert_eq!(language(i.language), i.language);
                assert_eq!(name_of_english(i.name), i.name);
            }
            assert_eq!(
                action_title("Disable rule 'Repeated word'"),
                "Disable rule 'Repeated word'"
            );
            assert_eq!(action_title("Remove variable"), "Remove variable");
        });
        assert!(
            catalogue()
                .iter()
                .all(|i| message("inspection-reported") != "inspection-reported"
                    && !language(i.language).starts_with("inspection-"))
        );
    }
}
