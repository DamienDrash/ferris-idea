| SPEC-0363/AK-1 | `crates/workbench/src/ai_window/` (planned: conversation component, header, + menu) | planned: `ai_window::one_window_with_a_switcher_starts_agents_from_new` |
| SPEC-0363/AK-2 | `crates/workbench/src/ai_window/` (planned: calm chat-only rule) | planned: `ai_window::chat_only_shows_no_agent_machinery` |
| SPEC-0363/AK-3 | `crates/core/src/ai_sessions.rs` (planned: status vocabulary, host mapping) | planned: `ai_sessions::tests::host_states_map_to_the_vocabulary` |
| SPEC-0363/AK-4 | `crates/core/src/ai_sessions.rs` (planned: `status_sentence`); `crates/mcp/src/ai_sessions.rs` (planned) | planned: `ai_sessions::tests::every_status_is_a_sentence`; MCP `ai_sessions_answers_status_sentences` |
| SPEC-0363/AK-5 | `crates/core/src/ai_sessions.rs` (planned: ages, No sign of life) | planned: `ai_sessions::tests::ages_and_no_sign_of_life` |
| SPEC-0363/AK-6 | `crates/core/src/ai_sessions.rs` (planned: Error until resolved or dismissed) | planned: `ai_sessions::tests::an_error_stays_until_resolved_or_dismissed` |
| SPEC-0363/AK-7 | `crates/workbench/src/ai_window/switcher.rs` (planned) | planned: `ai_window::switcher_groups_rows_and_holds_them_under_focus` |
| SPEC-0363/AK-8 | `crates/workbench/src/ai_window/` (planned: count, banner, F2); `crates/ui/src/tool_windows.rs` (planned: stripe badge) | planned: `ai_window::needs_you_count_banner_and_f2` |
| SPEC-0363/AK-9 | `crates/workbench/src/` status bar (planned: needs-you entry) | planned: `ai_window::status_bar_entry_while_hidden` |
| SPEC-0363/AK-10 | `crates/core/src/ai_notify.rs` (planned: notifier port, macOS/Windows/freedesktop adapters) | planned: `ai_notify::tests::one_named_notification_per_session_without_actions` |
| SPEC-0363/AK-11 | `crates/workbench/src/ai_window/` (planned: focus rules) | planned: `ai_window::agent_events_never_move_the_focus` |
| SPEC-0363/AK-12 | `crates/workbench/src/ai_window/dock.rs` (planned) | planned: `ai_window::the_dock_stays_above_the_composer` |
| SPEC-0363/AK-13 | `crates/workbench/src/ai_window/dock.rs` (planned: pager) | planned: `ai_window::several_requests_page_and_hold` |
| SPEC-0363/AK-14 | `crates/workbench/src/ai_window/dock.rs` (planned: option-kind labels) | planned: `ai_window::buttons_are_named_by_option_kind` |
| SPEC-0363/AK-15 | `crates/core/src/ai_sessions/command_warnings.rs` (planned) | planned: `ai_sessions::command_warnings::tests::fixed_patterns_name_what_matched` |
| SPEC-0363/AK-16 | `crates/workbench/src/ai_window/dock.rs`, `crates/core/src/ai_sessions/queue.rs` (planned: reason item) | planned: `ai_window::a_reason_goes_after_the_rejection` |
| SPEC-0363/AK-17 | `crates/workbench/src/ai_window/dock.rs` (planned: 700 ms arming) | planned: `ai_window::allow_is_armed_after_the_request_changes` |
| SPEC-0363/AK-18 | `crates/workbench/src/ai_window/dock.rs` (planned: `Effect::Trust`); `crates/uidriver/src/security.rs` | planned: `ai_window::approving_stays_the_persons`; driver `tests/drive/ai_trust.json` |
| SPEC-0363/AK-19 | `crates/workbench/src/ai_window/keyboard_approval.rs`, `crates/uidriver/src/driver.rs` (planned: synthetic key tag), presence-check port (planned) | planned: `ai_window::keyboard_approval_settings`; `uidriver::tests::synthetic_keys_are_refused_on_trust`; MCP `ai_settings_sessions_keyboard_only_back_to_pointer` |
| SPEC-0363/AK-20 | `crates/workbench/src/ai_window/dock.rs` (planned: sign-in phases) | planned: `ai_window::sign_in_in_phases` |
| SPEC-0363/AK-21 | `crates/core/src/ai_sessions/errors.rs` (planned: error mapping); `crates/workbench/src/ai_window/dock.rs` | planned: `ai_sessions::errors::tests::known_errors_map_to_a_sentence_and_one_fix`; `ai_window::errors_name_one_fix_and_details_replace_in_place` |
| SPEC-0363/AK-22 | `crates/workbench/src/ai_window/composer.rs` (planned: mode picker); `crates/mcp/src/agent_host.rs` (`agent_host_configure`) | planned: `ai_window::no_questions_lasts_for_the_session`; MCP `agent_host_configure_refuses_no_questions_modes` |
| SPEC-0363/AK-23 | `crates/workbench/src/ai_window/composer.rs` (planned: model pickers) | planned: `ai_window::model_pickers` |
| SPEC-0363/AK-24 | `crates/workbench/src/ai_window/transcript.rs`, agent log tab (planned) | planned: `ai_window::transcript_rows_and_agent_log` |
| SPEC-0363/AK-25 | `crates/workbench/src/ai_window/transcript.rs` (planned: following) | planned: `ai_window::following_yields_to_the_reader` |
| SPEC-0363/AK-26 | `crates/workbench/src/ai_window/turns.rs`, `crates/workbench/src/diff_view.rs` (planned: banner) | planned: `ai_window::turn_cards_undo_and_diff_banner` |
| SPEC-0363/AK-27 | `crates/core/src/ai_sessions/queue.rs`, `crates/workbench/src/ai_window/queue.rs` (planned) | planned: `ai_window::the_queue_reorders_edits_and_waits`; `ai_sessions::queue::tests` |
| SPEC-0363/AK-28 | `crates/core/src/ai_sessions/queue.rs` (planned: bounds, session life) | planned: `ai_sessions::queue::tests::bounds_and_session_life`; `ai_window::closing_names_queued_messages` |
| SPEC-0363/AK-29 | `crates/workbench/src/ai_window/` (planned: Escape rule, Stop) | planned: `ai_window::one_escape_rule` |
| SPEC-0363/AK-30 | `crates/workbench/src/ai_window/` (planned: Claude Code sessions); `crates/core/src/terminal_agents.rs` | planned: `ai_window::claude_code_sessions_in_the_switcher` |
| SPEC-0363/AK-31 | `crates/core/src/ai_inbox.rs`, `crates/workbench/src/inbox_view.rs` (planned) | planned: `ai_inbox::tests::sources_groups_and_dismiss`; `ai_window::inbox_lists_and_opens` |
| SPEC-0363/AK-32 | `crates/workbench/src/tickets_view.rs` (planned: Work on this with an agent, linked sessions) | planned: `ai_window::a_session_works_on_a_ticket` |
| SPEC-0363/AK-33 | `crates/mcp/src/cockpit.rs` (planned: `inbox_open`) | planned: MCP `cockpit_agents_tile_counts_the_inbox` |
| SPEC-0363/AK-34 | `crates/workbench/src/ai_window/` (planned: semantics, live announcements) | planned: `ai_window::roles_announcements_and_focus_order` |
| SPEC-0363/AK-35 | `crates/workbench/src/ai_window/` (planned: icons, contrast) | planned: `ai_window::not_colour_only_and_contrast` |
| SPEC-0363/AK-36 | `crates/mcp/src/ai_sessions.rs`, `ai_queue.rs`, `ai_inbox.rs`, `ai_settings_sessions.rs` (planned, `TOOL_EFFECTS`) | planned: `crates/mcp/tests/it/ai_sessions.rs` |
| SPEC-0363/AK-37 | `crates/workbench/src/keymaps.rs` (planned: AI window key context) | planned: `keymaps::tests::ai_window_keys_do_not_clash` |
| SPEC-0363/AK-38 | the release with the last PR of `docs/design/ai-chat/PLAN.md` | planned: hand test 220 repeated with the Project Owner |
