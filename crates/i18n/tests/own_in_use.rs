//! A language of the person's own as the language of a process (`SPEC-0369` behaviours 23, 33 and
//! 36). The language is one value for the process, so this test has a program of its own.

use ferris_idea_i18n::own::{Head, Own};
use ferris_idea_i18n::{
    Catalog, current_language, in_english, message, own_in_use, protected, revision, set_language,
    set_own, speaks_source,
};

const MINE: &str = "### ferris-idea: language\n### format: 1\n### tag: de\n### name: Deutsch\n\
                    ### based-on: de\n\nwelcome-open = Aufmachen\n";

#[test]
fn an_own_language_is_told_from_the_bundled_one_of_the_same_tag() {
    let start = revision();
    assert!(speaks_source() && own_in_use().is_none());
    set_language("en");
    assert_eq!(revision(), start, "English was in use already");

    set_language("de");
    let german = revision();
    assert!(german > start);
    let bundled = message("welcome-open");

    let own = Own::read(MINE.as_bytes()).unwrap();
    set_own("de-deutsch", Catalog::own(&own));
    assert_eq!(current_language(), "de", "the same tag");
    assert!(revision() > german, "and another language");
    assert_eq!(message("welcome-open"), "Aufmachen");
    assert_ne!(bundled, "Aufmachen");
    assert_eq!(protected!("share-role-viewer").as_str(), "Betrachter");
    let used = own_in_use().unwrap();
    assert_eq!(
        (&*used.file, &*used.name, &*used.based_on),
        ("de-deutsch", "Deutsch", "de")
    );
    in_english(|| assert_eq!(message("welcome-open"), "Open"));

    // A text changed in it is a change, too.
    let before = revision();
    let mut changed = own.clone();
    changed.set("welcome-open", "Los").unwrap();
    set_own("de-deutsch", Catalog::own(&changed));
    assert!(revision() > before);

    // One of the person's own with the tag of English is not English.
    let mine = Own::read(MINE.replace("tag: de", "tag: en").as_bytes()).unwrap();
    set_own("en-mine", Catalog::own(&mine));
    assert!(current_language() == "en" && !speaks_source());
    let own = revision();
    set_language("en");
    assert!(revision() > own && speaks_source() && own_in_use().is_none());
}

/// Behaviour 38: the language to show until, and instead of, a file that is not used.
#[test]
fn the_head_names_the_bundled_language_of_a_file_that_is_refused() {
    let broken = format!("{MINE}\n{{\n");
    assert!(Own::read(broken.as_bytes()).is_err());
    assert_eq!(Head::of(broken.as_bytes()).unwrap().based_on, "de");
    assert!(Head::of(b"welcome-open = x\n").is_none());
    let hidden = MINE.replace("Deutsch", "Deu\u{202e}tsch");
    assert!(Head::of(hidden.as_bytes()).is_none());
}
