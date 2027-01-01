//! The questions only the person answers never take the words of their own language (`SPEC-0369`
//! AK-24, behaviours 33 to 35): one test of this program per source file that
//! `tests/protected_questions.txt` names, run again in such a language.

#![cfg(target_os = "macos")]

use std::collections::BTreeSet;

use ferris_idea_plugins::{RunAllowance, SuggestedCommand};
use ferris_idea_workbench::PluginRunDialog;
use ferris_idea_workbench::plugin_run_model::PluginRunEntry;
use ferris_idea_workbench::semantics;
use gpui::{Context, Entity, Render, TestAppContext, Window, div, prelude::*};

use crate::a_language_of_the_run::asks_in_its_own_words;

type Row = (&'static str, &'static str, &'static str);

const AGENTS: &[Row] = &[
    (
        "agents_claude_token.rs",
        "ai_assistant_handtests::ai_claude_block_states",
        "agents-claude-token-save",
    ),
    (
        "agents_view.rs",
        "ai_assistant_handtests::claude_code_runs_as_a_terminal_agent_of_the_agents_tab",
        "agents-start-claude-code",
    ),
    (
        "agents_view/pickers.rs",
        "ai_window::no_questions_lasts_for_the_session",
        "agents-mode-switch",
    ),
    (
        "agents_view/sections.rs",
        "agents_window::agents_are_found_started_prompted_approved_refused_and_undone",
        "ai-find-add-gemini",
    ),
    (
        "ai_chat_view/dock.rs",
        "ai_assistant_handtests::a_plan_session_is_never_named_claude_code",
        "ai-allow-1",
    ),
    (
        "ai_chat_view/failure.rs",
        "ai_window::sign_in_in_phases",
        "ai-sign-in-open",
    ),
    (
        "ai_chat_view/menu_keys.rs",
        "confined_terminal_window::a_confined_terminal_starts_by_keyboard",
        "ai-confined-start",
    ),
    (
        "ai_chat_view/sessions.rs",
        "ai_assistant_handtests::an_earlier_claude_code_session_is_continued_by_keyboard",
        "ai-continue-confirm",
    ),
    (
        "context_menu.rs",
        "ai_assistant_handtests::hand_tests_213_and_214_terminal_run_problems_and_diff_in_the_chat",
        "menu-Selection",
    ),
    (
        "terminal_view.rs",
        "ai_assistant_handtests::connect_sheet_over_settings_steps_aside_for_the_private_tab",
        "terminal-view",
    ),
];
const SETTINGS: &[Row] = &[
    (
        "settings_view.rs",
        "ai_settings_apply::apply_revert_and_the_masked_key",
        "settings-ai-key-remove-confirm",
    ),
    (
        "settings_view/ai_buttons.rs",
        "ai_assistant_handtests::hand_test_spec_0368_claude_switch_status_install_and_sign_in",
        "settings-ai-claude-sign-out",
    ),
    (
        "settings_view/ai_sessions_section.rs",
        "ai_settings_apply::sessions_and_agents_apply_at_once_and_approval_asks",
        "settings-ai-keyboard-space_twice",
    ),
    (
        "settings_view/chat_uses_section.rs",
        "ai_assistant_handtests::chat_uses_writes_its_keys",
        "settings-ai-chat-uses-claude_api_key",
    ),
    (
        "settings_view/claude_plan_section.rs",
        "ai_assistant_handtests::chat_uses_writes_its_keys",
        "settings-ai-claude-confirm-plan",
    ),
    (
        "settings_view/devcontainers_page.rs",
        "devcontainers_window::dev_container_switches_and_registries_are_the_persons",
        "settings-devc-registry-field",
    ),
    (
        "settings_view/exposing.rs",
        "settings_exposing::a_search_hit_asks_too",
        "settings-exposes-turn-on",
    ),
    (
        "settings_view/general_pages.rs",
        "settings_led::undo_and_revert_are_the_persons",
        "settings-revert",
    ),
    (
        "settings_view/options.rs",
        "settings_exposing::a_search_hit_asks_too",
        "settings-vcs-3",
    ),
    (
        "settings_view/rights_page.rs",
        "settings_rights::a_program_changes_no_right",
        "settings-withdraw-all",
    ),
    (
        "settings_view/row_buttons.rs",
        "settings_led::a_program_installs_and_grants_no_plugin",
        "settings-row-grant-0",
    ),
    (
        "settings_view/status_line.rs",
        "settings_led::undo_and_revert_are_the_persons",
        "settings-undo",
    ),
];
const OTHERS: &[Row] = &[
    (
        "change_sets_view.rs",
        "change_sets_window::only_the_persons_key_decides",
        "change-sets-accept-all",
    ),
    (
        "knowledge_view.rs",
        "knowledge_window::only_the_persons_key_changes_the_records",
        "knowledge-confirm-e1",
    ),
    (
        "memory_view.rs",
        "memory_window::only_the_persons_key_changes_the_entries",
        "memory-confirm-m2",
    ),
    (
        "plugin_network_dialog.rs",
        "plugin_network_question::a_plugin_connects_only_after_the_persons_answer",
        "plugin-network-allow",
    ),
    (
        "plugin_run_dialog.rs",
        "own_words::a_command_of_a_plugin_is_asked_about",
        "plugin-run-choice-0",
    ),
    (
        "semantics.rs",
        "close_tab_asks::the_key_asks_in_both_groups",
        "native-prompt-answer-0",
    ),
    (
        "services_view.rs",
        "http_scripts_window::a_handler_runs_only_after_approval_in_the_window",
        "services-script-approve",
    ),
    (
        "workbench_pair_device.rs",
        "pair_dialog_keys::both_dialogs_work_with_keys_only_and_with_clicks_only",
        "pair-match",
    ),
    (
        "workbench_room_share.rs",
        "share_local_window::a_project_is_shared_with_clicks_alone_and_with_keys_alone",
        "room-share-person-runner-*",
    ),
    (
        "workbench_devices.rs",
        "pair_device_window::a_device_pairs_from_the_window_and_works_on_its_project",
        "device-right-*",
    ),
];

/// Files whose questions another test program opens, with the same rule.
const ELSEWHERE: &[&str] = &[
    "drawn_question.rs",      // overview/main.rs
    "overview_waiting.rs",    // overview/main.rs
    "workbench_held_back.rs", // screen_reader.rs
    "workbench_release.rs",   // screen_reader.rs
];
/// Files that draw no question and have no words of their own.
const WITHOUT_WORDS: &[&str] = &[
    "screen_reader.rs",         // presses what others draw
    "workbench_dialog_keys.rs", // keys of dialogs others draw
    "workbench_answer.rs",      // says what the button of an answer does
    "everywhere_described.rs",  // rows named as the action or page they open
];

#[test]
fn no_question_of_an_agent_takes_words_of_the_own_language() {
    asks_in_its_own_words(AGENTS);
}

#[test]
fn no_question_of_the_settings_takes_words_of_the_own_language() {
    asks_in_its_own_words(SETTINGS);
}

#[test]
fn no_other_question_takes_words_of_the_own_language() {
    asks_in_its_own_words(OTHERS);
}

/// Every file of the table of questions has its test.
#[test]
fn every_source_file_with_a_question_is_opened() {
    let named: BTreeSet<&str> = include_str!("../protected_questions.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(':').map(|(file, _)| file))
        .collect();
    let tables = [AGENTS, SETTINGS, OTHERS];
    let opened = tables.iter().copied().flatten().map(|(file, ..)| *file);
    let opened = opened.chain(ELSEWHERE.iter().chain(WITHOUT_WORDS).copied());
    assert_eq!(opened.collect::<BTreeSet<_>>(), named);
}

struct Host(Entity<PluginRunDialog>);

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        div()
            .relative()
            .size_full()
            .child(self.0.clone())
            .children(semantics::frame_end(false))
    }
}

/// The question before a command of a plugin runs, as the table opens it.
#[gpui::test]
fn a_command_of_a_plugin_is_asked_about(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let (_, cx) = cx.add_window_view(|_, cx| {
        let entry = PluginRunEntry {
            config_name: "Demo: serve".into(),
            plugin_name: "Demo".into(),
            type_title: "Server".into(),
            command: SuggestedCommand {
                name: "serve".into(),
                program: "demo".into(),
                args: vec!["--port".into(), "8080".into()],
                cwd: String::new(),
                env: Default::default(),
            },
            allowance: RunAllowance {
                plugin: "demo".into(),
                kind: "server".into(),
                name: "serve".into(),
                program: "demo".into(),
                args: vec!["--port".into(), "8080".into()],
                cwd: String::new(),
                env: Default::default(),
            },
            always_allowed: false,
        };
        let dialog =
            cx.new(|cx| PluginRunDialog::new(entry, std::path::Path::new("/work/shop"), cx));
        Host(dialog)
    });
    cx.run_until_parked();
    let tree = cx.update(|window, _| semantics::tree(semantics::window_id(window)));
    let tree = tree.expect("a tree");
    let question = tree.reserved_modal().expect("a question of the person");
    assert_eq!(question.test_id(), Some("plugin-run-dialog"));
}
