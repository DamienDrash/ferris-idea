//! The overview of all projects and tasks (`SPEC-0392`) in real windows. It lists the agents of the
//! whole process, so these tests have a process of their own and take turns in it.

#![cfg(target_os = "macos")]

#[path = "../it/a_language_of_the_run.rs"]
mod a_language_of_the_run;
mod choice;
mod close_button;
mod four_hours;
mod from_now_on;
mod quitting;
mod stop_row;
mod tab;
mod waiting;
mod window;
mod without_window;

/// SPEC-0369 AK-24: what becomes of agents at work, and what a command of an agent needs, is asked in
/// Ferris IDEA's own words, whatever language of their own the person uses.
#[test]
fn no_question_takes_words_of_the_own_language() {
    a_language_of_the_run::asks_in_its_own_words(&[
        (
            "drawn_question.rs",
            "close_button::the_close_button_asks_about_agents",
            "agents-answer-0",
        ),
        (
            "overview_waiting.rs",
            "waiting::the_mouse_alone_allows_exactly_what_it_shows",
            "overview-wait-*-allow",
        ),
    ]);
}
