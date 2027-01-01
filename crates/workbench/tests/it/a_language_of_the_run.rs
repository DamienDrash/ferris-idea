//! A run of these tests in a language of the person's own (`SPEC-0369` AK-24, behaviours 33 to 35).
//!
//! The questions only the person may answer need a set-up each, and the tests of this program have
//! them. So [`asks_in_its_own_words`] starts the program again with some of them, in a language whose
//! every text begins with [`MARK`]: a text with the mark is the person's own, one without is Ferris IDEA's.
//! The mark is taken off before the tree keeps an element, so the tests read what they expect.

#![cfg(target_os = "macos")]

use std::cell::RefCell;
use std::collections::BTreeSet;

use ferris_idea_i18n::own::{Head, Own, english_body};
use ferris_idea_i18n::{self as i18n, Catalog, protected, syntax};
use ferris_idea_workbench::semantics::{self, Effect, Look, Reserved, Role, Semantics, Tree};

/// Before every text of the person's own.
const MARK: char = '\u{a4}';
/// Set in the program that runs the tests of the table.
const RUN: &str = "FERRIS_IDEA_TEST_OWN_WORDS";

thread_local! {
    /// The elements with words of the own language: id and name.
    static OWN: RefCell<BTreeSet<(String, String)>> = RefCell::default();
    static SAID: RefCell<BTreeSet<String>> = RefCell::default();
}

fn say(line: String) {
    if SAID.with(|s| s.borrow_mut().insert(line.clone())) {
        println!("own-words {line}");
    }
}

/// Whether the element is the person's own decision, as `scripts/check-locales.py` counts them.
fn persons(effects: Option<&[Effect]>, reserved: Option<Reserved>) -> bool {
    effects.is_some_and(|e| e.contains(&Effect::Trust))
        || matches!(
            reserved,
            Some(
                Reserved::Decision
                    | Reserved::Trust
                    | Reserved::Settings
                    | Reserved::Keychain
                    | Reserved::Secret
            )
        )
}

fn each(s: &mut Semantics) {
    let mut own = false;
    for text in [&mut s.name, &mut s.value, &mut s.description] {
        if let Some(text) = text.as_mut().filter(|t| t.contains(MARK)) {
            text.retain(|c| c != MARK);
            own = true;
        }
    }
    let id = s.test_id.clone().unwrap_or_default();
    let name = s.name.clone().unwrap_or_default();
    if persons(s.effects.as_deref(), s.reserved) && i18n::own_in_use().is_some() {
        say(format!(
            "{} {id} | {name}",
            if own { "OWN" } else { "seen" }
        ));
    }
    OWN.with(|o| match own {
        true => o.borrow_mut().insert((id, name)),
        false => o.borrow_mut().remove(&(id, name)),
    });
}

fn whole(tree: &Tree) {
    for question in tree.iter().filter(|n| {
        n.node.is_modal() && persons(n.effects.as_deref(), n.reserved)
            || n.role() == Role::AlertDialog && n.reserved.is_none()
            // Questions in several steps that are no alert.
            || n.role() == Role::Dialog
                && matches!(n.test_id(), Some("pair-dialog" | "agents-claude-token"))
    }) {
        let of = question.test_id().unwrap_or_default();
        // What lies in it and was painted after it: what shows through from behind has another order, and
        // the tree gives an element of a dialog to a row behind it where that one is smaller.
        let parts: Vec<_> = tree
            .iter()
            .filter(|n| n.order > question.order && question.bounds().contains_rect(&n.bounds()))
            .collect();
        let has_line = parts.iter().any(|n| n.test_id() == Some("own-words"))
            // The toolkit's question has it at the end of its detail.
            || question.node.description().is_some_and(|d| {
                d.ends_with(protected!("own-lang-question").as_str())
            });
        say(format!("{} {of}", if has_line { "line" } else { "NOLINE" }));
        for n in parts {
            let key = (
                n.test_id().unwrap_or_default().to_owned(),
                n.name().unwrap_or_default().to_owned(),
            );
            if OWN.with(|o| o.borrow().contains(&key)) {
                say(format!("OWN {} | {} in {of}", key.0, key.1));
            }
        }
    }
}

/// English, with [`MARK`] before every text a person may change.
fn marked() -> Own {
    let mut own = Own::new(Head::new("en", "Marked", "en").expect("a head"));
    for (id, _) in syntax::messages(i18n::SOURCE) {
        if let Some(body) = english_body(&id) {
            let _ = own.set(&id, &format!("{MARK}{}", body.trim_start()));
        }
    }
    own
}

/// Runs first in the program started again, and does nothing anywhere else.
#[test]
fn speaks_marked_words() {
    speak();
}

/// Takes the own language where the run has one: also for a test that starts a program of its own,
/// which hands its lines on with [`pass_on`].
pub fn speak() {
    if std::env::var_os(RUN).is_none() {
        return;
    }
    let own = marked();
    println!("own-words texts {}", own.texts().len());
    i18n::set_own("marked", Catalog::own(&own));
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    semantics::look_at(Look { each, whole });
}

/// Says again what a program this test started said of the words.
#[allow(dead_code)] // one of the programs with this module starts others
pub fn pass_on(said: &str) {
    if std::env::var_os(RUN).is_some() {
        for line in said.lines().filter_map(|l| l.split_once("own-words ")) {
            println!("own-words {}", line.1);
        }
    }
}

/// Runs `table` in the own language: the source file of each question
/// (`tests/protected_questions.txt`), a test that opens it, and an element of it that only the person
/// presses (`*` stands for a part that differs between runs). Every element has to come, and no word
/// of the own language with it.
pub fn asks_in_its_own_words(table: &[(&str, &str, &str)]) {
    let program = std::env::current_exe().expect("this program");
    let mut run = std::process::Command::new(program);
    run.args(["--exact", "--test-threads=1", "--nocapture"])
        .arg(format!("{}::speaks_marked_words", module()))
        .args(table.iter().map(|(_, test, _)| *test))
        .env(RUN, "1");
    let out = run.output().expect("this program runs again");
    let said = String::from_utf8_lossy(&out.stdout);
    let words: Vec<&str> = said
        .lines()
        .filter_map(|l| l.split_once("own-words ").map(|(_, w)| w))
        .collect();
    let texts = words.iter().find_map(|w| w.strip_prefix("texts "));
    let texts: usize = texts.and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    assert!(
        texts > 5_000,
        "the own language has only {texts} texts\n{said}"
    );
    let wrong: Vec<&&str> = words
        .iter()
        .filter(|w| w.starts_with("OWN ") || w.starts_with("NOLINE "))
        .collect();
    assert!(wrong.is_empty(), "questions in other words: {wrong:#?}");
    for (file, test, element) in table {
        let (start, end) = element.split_once('*').unwrap_or((element, ""));
        let shown = words.iter().any(|w| {
            let seen = w.strip_prefix("seen ").and_then(|w| w.split_once(" | "));
            seen.is_some_and(|(id, _)| match element.contains('*') {
                true => id.starts_with(start) && id.ends_with(end),
                false => id == *element,
            })
        });
        assert!(shown, "{file}: {test} did not show {element}");
    }
}

/// The name of this module as the tests of its program have it.
fn module() -> &'static str {
    let path = module_path!();
    path.split_once("::").map_or(path, |(_, inner)| inner)
}
