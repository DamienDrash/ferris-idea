//! Texts for agents stay English while the window speaks another language (`SPEC-0369` behaviour
//! 13). The language is one value for the whole process, so this test has a process of its own.

use ferris_idea_i18n::{current_language, in_english, message, set_language};

#[test]
fn english_only_inside_and_only_on_this_thread() {
    set_language("de");
    let german = message("tip-run-button");
    assert_eq!(german, "Ausführen");
    let other = in_english(|| {
        assert_eq!(message("tip-run-button"), "Run");
        assert_eq!(in_english(|| message("tip-run-button")), "Run");
        assert_eq!(
            message("tip-run-button"),
            "Run",
            "the inner end keeps the outer"
        );
        std::thread::spawn(|| message("tip-run-button")).join()
    });
    assert_eq!(other.unwrap(), german);
    assert_eq!(message("tip-run-button"), german);
    let failed = std::panic::catch_unwind(|| in_english(|| panic!("while making a text")));
    assert!(failed.is_err());
    assert_eq!(current_language(), "de");
}
