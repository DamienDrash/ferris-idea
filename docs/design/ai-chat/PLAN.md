# AI Chat redesign — implementation plan

- **Date:** 2026-12-01 · **Specification:** [SPEC-0363](../../specifications/SPEC-0363-ai-chat-window.md)
  v1 · **Design base:** [ARENA.md](ARENA.md) (Atlas with grafts) and the Project Owner's decisions
  Q1–Q5 of 2026-12-01.
- **Code state:** `947a04934` (v1.5.1) as described in
  [CURRENT_STATE.md](../../research/ai-chat/CURRENT_STATE.md); line numbers there.
- **Rules that shape the split:** each pull request stays below 2000 changed lines and builds and
  passes alone (CLAUDE.md rule 14); the product works between any two of them (the old views stay
  inside the new frame until they are replaced); one role per commit (`spec:` for the version bumps
  of other specs, `impl:` for code); new MCP tools in their own modules with `TOOL_EFFECTS`
  (rule 13, ADR-0035); window tests under `crates/workbench/tests/it/` are macOS-only and are built
  and run on the Mac before merging; the queue drain of 2026-11-30 and the WIP limit decide when
  each pull request is pushed.
- **Preconditions:** PR #1323 (SPEC-0357 v4.1, hand test 220 fixes) merged; the coordinator then
  applies SPEC-0357 v5 as listed in SPEC-0363 "Changes to other specifications" before r1 is
  merged.

## Order

| PR | Branch | Content | Size (estimate) | Builds on |
|---|---|---|---|---|
| r1 | `ai-chat-r1-sessions` | Session registry, status vocabulary and sentences in core, switcher in the header around the old views, MCP `ai_sessions` and `ai_session_focus` | 1,600–1,900 | — |
| r1b | `ai-chat-r1b-conversation` | One conversation component for chat and agents (transcript, tool rows, status line, Stop) | 1,700–1,950 | r1 |
| r2 | `ai-chat-r2-dock` | Request dock, approvals by option kind, arming, keyboard setting (a) and (b), synthetic-key tag | 1,500–1,900 | r1b |
| r2b | `ai-chat-r2b-errors-log` | Error mapping, Details in place, agent log tab, turn cards with command-changed files, diff banner | 1,400–1,800 | r2 |
| r2c | `ai-chat-r2c-presence` | Keyboard setting (c): OS presence check on macOS, Windows, Linux | 900–1,400 | r2 |
| r3 | `ai-chat-r3-queue` | Prompt queue with reorder, edit, remove; Escape rule; MCP `ai_queue` | 1,300–1,700 | r1b (r2 for the reason item) |
| r4 | `ai-chat-r4-inbox` | Needs-you machinery (count, badge, banner, F2, status bar entry, notifications), inbox, ticket and cockpit links, MCP `ai_inbox`, `ai_settings_sessions` | 1,800–2,000, else split r4a notifications / r4b inbox | r2 |
| r5 | `ai-chat-r5-polish` | Live announcements, focus order, keymap clash test, contrast and greyscale checks, 320 px pass, hand test 220 round | 900–1,400 | r1–r4 |

r2c and r3 can be built in parallel with r2b once r2 is merged. Splits marked "else" are made when
the estimate is exceeded during work, never by merging a half-working state.

## r1 — session model, switcher, status sentences, MCP list

**Covers:** SPEC-0363 behaviours 2 (switcher, count without badge), 5–15, 22 (status line text
only), 73, 74, 79 (`agent_host_list` fields); AK-3, AK-4, AK-5, AK-6, AK-7, AK-36 (the two read
tools).

**Files**
- New `crates/core/src/ai_sessions.rs`: the registry of sessions per workspace (chat sessions as
  objects, hosted agents from `agent_host`, Claude Code sessions from `terminal_agents`, earlier
  Claude Code sessions), status vocabulary, host mapping (behaviour 8), `status_sentence`, ages,
  No sign of life clock, Error-until-resolved. Reuses `agent_host` snapshots (`state_since`,
  `turns`, `last_stop_reason`, `exit_code`; `agent_host.rs:678-728`) and the terminal snapshot
  (`terminal_agents.rs:239-257`), which already carry everything needed but are not drawn today.
- `crates/core/src/terminal_agents.rs`: the four-per-second event read moves from the view into
  the registry's poll (fixes the dependency on an open Agents tab, CURRENT_STATE §4.6).
- `crates/workbench/src/ai_chat_view.rs`: the hand-made Chat/Agents tabs (`:1786-1817`) are
  replaced by the header switcher; the shown session decides which old view is drawn below
  (chat view or the selected agent's card from `agents_view`). New chat (⌘N) creates a chat
  session instead of clearing the one conversation.
- `crates/workbench/src/agents_view.rs`, `agents_view/sections.rs`: the agent list and the "Add or
  start an agent" disclosure are removed; their Start, Add, Claude Code start and Continue move
  into the + menu and the Find agents dialog (reuse of the existing row code for the dialog).
- New `crates/workbench/src/ai_window/switcher.rs`: popup with groups, filter, no re-sort under
  focus. Reuses `gpui::deferred(gpui::anchored()…)`, `metrics::menu_frame`/`menu_item`,
  `popup_place`, `list_nav.rs`, `Tipped`.
- New `crates/mcp/src/ai_sessions.rs` (`ai_sessions`, `ai_session_focus`, `TOOL_EFFECTS`);
  `crates/mcp/src/agent_host.rs`: `status`, `status_sentence`, `since`, `error` in
  `agent_host_list`.
- Own SVG icons for the nine statuses (`crates/ui/src/icons.rs` or the workbench's icon assets).

**Tests:** unit `ai_sessions::tests::{host_states_map_to_the_vocabulary, every_status_is_a_sentence,
ages_and_no_sign_of_life, an_error_stays_until_resolved_or_dismissed}`; window
`ai_window::switcher_groups_rows_and_holds_them_under_focus`; MCP
`crates/mcp/tests/it/ai_sessions.rs` (`ai_sessions_answers_status_sentences`); the existing
`agents_window.rs` tests are moved to the switcher (a mapping of old to new test ids in the PR body,
SPEC-0363 behaviour 81) and keep passing; `ai_assistant_handtests.rs` keeps passing.

**Risks:** the registry becomes the one owner of session state; the old views must read from it
without a second source of truth. Chat sessions as objects change `AiChatView`'s single conversation
— kept small by moving the conversation fields into a `ChatSession` struct without changing their
drawing.

## r1b — one conversation component

**Covers:** behaviours 1, 4, 22 (Stop ⌘F2), 40–44, 56 (Stop, not Escape yet), 57, 58; AK-1, AK-2,
AK-11, AK-25, AK-30.

**Files**
- New `crates/workbench/src/ai_window/conversation.rs` and `transcript.rs`: one component drawing
  chat messages and agent entries; agent entries mapped to tool rows with human labels by ACP kind,
  collapsed thoughts, plan checklist; status line with Stop. Reuses `ai_markdown` and
  `AiChatView::blocks/flow/code_block` (`ai_chat_view.rs:1066`, `:1229`, `:1536`) for chat answers,
  `agents_text.rs` (`readable()`, control-code removal, Show full text) for agent text,
  `scroll_bar::vertical`, `ScrollHandle::scroll_to_item`.
- Transcript moved to GPUI's variable-height `list` / `ListState` (`vendor/gpui` `elements/list.rs`);
  a spike first (streaming re-measures the newest item; text measurement cache, CURRENT_STATE §4.4).
- `crates/workbench/src/ai_chat_view.rs` and `agents_view.rs` shrink to adapters, then the old
  drawing code is deleted in the same PR (the net change keeps the PR within budget).
- Claude Code start card and "Type in Claude Code's terminal" composer line (reuse of the start
  code from `sections.rs`).
- `crates/workbench/src/workbench_keymap_*.rs` / `keymaps.rs`: `FerrisIDEA.AiStop` on ⌘F2 in the
  window's key context.

**Tests:** window `ai_window::{one_window_with_a_switcher_starts_agents_from_new,
chat_only_shows_no_agent_machinery, agent_events_never_move_the_focus,
following_yields_to_the_reader, claude_code_sessions_in_the_switcher}`; `ai_assistant_handtests.rs`
(AK-7 to AK-9a of SPEC-0138 keep passing: Markdown, code actions, chips, layout bounds).

**Risks:** the largest change of the series. If the spike shows that `list` cannot hold streaming
Markdown at 60 fps, the transcript stays on the current scroll container for this PR and BP-24 moves
to r5. Keep every `ai-*` test id that survives.

## r2 — request dock and approvals

**Covers:** behaviours 23–32, 34, 35, 36, 37, 38, 39, 72 (keyboard and seconds settings), 77
(keyboard part), 79 (`agent_host_configure`, `agent_host_respond` reason without the queue: the
reason waits as a pending prompt until r3); AK-12 to AK-20, AK-22, AK-23.

**Files**
- New `crates/workbench/src/ai_window/dock.rs`: placement above the status line, half-height cap,
  inner scroll, pager, option-kind buttons, "calls it" line, standing-approval note, 700 ms arming,
  Trust line, sign-in phases, question. Reuses `metrics::button(id, label, primary)` (the Agents tab
  did not use it), `diff_lines()` (`agents_view.rs:258-267`), `semantics.rs` with `Effect::Trust`
  (`agents_view.rs:1013`, `sections.rs:434`).
- New `crates/core/src/ai_sessions/command_warnings.rs`: the fixed patterns of behaviour 26.
- New `crates/workbench/src/ai_window/keyboard_approval.rs`: Pointer only and Space twice
  (arming 1 s, second press within 2 s, no repeat, no Enter); platform "injected" flags read in the
  key event conversion of `vendor/gpui` (macOS event source, Windows injected flag, X11 send-event).
- `crates/uidriver/src/driver.rs`, `security.rs`, `tree.rs`: key events of the driver tagged
  synthetic and refused on `Effect::Trust` (SPEC-0319 next version; the `spec:` commit goes first).
- `crates/workbench/src/ai_window/composer.rs`: Mode list with normalised labels and the inline
  no-questions confirmation (Trust, session only), Model lists, "Model: set by …" explanation
  (content of SPEC-0357 behaviour 32, reused from `agents_text.rs`).
- `crates/workbench/src/settings_view.rs`, `settings_model.rs`: "Sessions and agents" section with
  Apply and Revert (SPEC-0138 behaviour 13 pattern).
- `crates/mcp/src/agent_host.rs`: `agent_host_configure` refuses modes without questions;
  `agent_host_respond` takes `reason`; new `crates/mcp/src/ai_settings_sessions.rs` (read, and
  keyboard setting only back to `pointer`).

**Tests:** window `ai_window::{the_dock_stays_above_the_composer, several_requests_page_and_hold,
buttons_are_named_by_option_kind, allow_is_armed_after_the_request_changes,
approving_stays_the_persons, keyboard_approval_settings, sign_in_in_phases,
no_questions_lasts_for_the_session, model_pickers}`; unit
`ai_sessions::command_warnings::tests::fixed_patterns_name_what_matched`,
`uidriver::tests::synthetic_keys_are_refused_on_trust`; MCP
`agent_host_configure_refuses_no_questions_modes`,
`ai_settings_sessions_keyboard_only_back_to_pointer`; driver run `tests/drive/ai_trust.json`
(`ferris-idea drive run`) expecting `reserved` for Allow, sign-in and Switch.

**Risks:** the injected-key flags are not available on every platform (Wayland); the setting must say
so. Arming must not make the pointer path feel broken: the filling bar shows why a click did nothing.

## r2b — errors, agent log, turn cards, diff banner

**Covers:** behaviours 33, 45, 46, 47, 48; AK-21, AK-24, AK-26.

**Files**
- New `crates/core/src/ai_sessions/errors.rs`: error kinds and their sentence and fix, reusing the
  plan detection of SPEC-0357 behaviour 33 and `readable()` from `agents_text.rs`; local endpoint
  "not reachable" versus "model not found" from the chat's request errors (`ferris_idea_ai`).
- Agent log: a read-only editor tab fed from the host's stderr ring, cleaned at intake with the
  shared control-code helper (moved out of `agents_text.rs`; `strip_ansi` of `build_errors.rs`
  joined into it), level filter, Copy (masked).
- `crates/workbench/src/ai_window/turns.rs`: a card per kept turn (the host keeps 8;
  `agents_view.rs:932-940` drew only the newest), "changed by a command" from the host's
  start/end comparison, Undo with the honest list.
- `crates/workbench/src/diff_view.rs`: read-only banner "Proposed by … — decide in AI Chat" with
  Back to the request (reuses the Claude Code link's proposal view).

**Tests:** unit `ai_sessions::errors::tests::known_errors_map_to_a_sentence_and_one_fix`; window
`ai_window::{errors_name_one_fix_and_details_replace_in_place, transcript_rows_and_agent_log,
turn_cards_undo_and_diff_banner}`.

**Risks:** agents change their error texts; unknown errors must fall back to the generic sentence
with Details, never to raw JSON.

## r2c — OS presence check (keyboard setting c)

**Covers:** behaviour 30 (System check); part of AK-19.

**Files:** a presence-check port in `crates/core` (trait with a test implementation), adapters:
macOS LocalAuthentication (`LAContext.evaluatePolicy` with the action as reason), Windows
`UserConsentVerifier`, Linux polkit through its D-Bus authority with an action id of our own;
the setting's third choice enabled only where the adapter reports availability.

**Tests:** window `ai_window::keyboard_approval_settings` with the test port (confirm, refuse,
cancel); a hand test per platform on real hardware (Touch ID, Windows Hello, a polkit agent).

**Risks:** three native code paths; the polkit action needs an installed policy file, which a
user-level install may not have — then the choice is shown disabled with that reason.

## r3 — queue and Escape rule

**Covers:** behaviours 27 (reason at the head of the queue), 49–55, 56 (Escape), 75, 76; AK-16,
AK-27, AK-28, AK-29, AK-36 (`ai_queue`).

**Files**
- New `crates/core/src/ai_sessions/queue.rs`: items with origin, order, edit lock, paused state,
  bounds; the pump that sends the first item at Ready runs where turn ends are seen (the registry's
  poll of the host), not in the view, so it also works for sessions started over MCP.
- New `crates/workbench/src/ai_window/queue.rs`: the list above the composer, drag by handle (the
  drag code of the Tickets board, SPEC-0352 behaviour 49, as the pattern), ⌥↑/⌥↓, ⌥⇧↑/⌥⇧↓, inline
  edit with chips, remove and ⌘Z.
- `crates/workbench/src/ai_window/conversation.rs`: the Escape rule in the window's key context
  (`capture_key_down` order: popup, inline step, stop, chip, editor).
- Close and quit questions name queued messages (`quit_model`, SPEC-0261's prepare-quit step).
- New `crates/mcp/src/ai_queue.rs` with `TOOL_EFFECTS`.

**Tests:** unit `ai_sessions::queue::tests` (order, moves, edit lock, waits while needs-you, paused
after stop, bounds, session life); window `ai_window::{the_queue_reorders_edits_and_waits,
closing_names_queued_messages, one_escape_rule, a_reason_goes_after_the_rejection}`; MCP
`crates/mcp/tests/it/ai_sessions.rs` (`ai_queue` add refused for a chat, edit refused for another
client's item).

**Risks:** Escape now stops agent turns; the rule must never fire while a popup or inline step is
open (tested order). A queued item must never be sent while the session needs the person.

## r4 — needs-you machinery, inbox, tickets and cockpit

**Covers:** behaviours 16–20, 59–66, 77 (notifications), 78, 79 (`agent_host_start` `ticket`);
AK-8, AK-9, AK-10, AK-31, AK-32, AK-33, AK-36 (`ai_inbox`).

**Files**
- `crates/ui/src/tool_windows.rs`: a number badge on the stripe button (new; nothing like it
  exists).
- `crates/workbench/src/ai_window/`: count, banner, F2/⇧F2 actions; status bar entry while hidden
  (the status bar code of the workbench).
- New `crates/core/src/ai_notify.rs`: a notifier port with a recording test implementation and
  adapters (macOS UserNotifications, Windows toast, freedesktop over D-Bus); one notification per
  session, replace and withdraw, no actions.
- New `crates/core/src/ai_inbox.rs`: sources from the session registry, `message_list` and the
  decision log of SPEC-0360, the work items of SPEC-0352 (assignment events by `agent:` actors,
  `in_review` with the gate); seen and dismissed marks in `.ferris-idea/` (added to the generated
  ignore file); background reads every five seconds while shown.
- New `crates/workbench/src/inbox_view.rs`: the editor tab with groups, rows of fixed height
  (`uniform_list`, `bookmarks_view.rs:558` as the pattern), open and dismiss; the optional pinned
  column in the AI Chat window at ≥ 640 px.
- Tickets window (`crates/workbench/src/tickets_view.rs` or its module): "Work on this with an
  agent ▸", linked sessions on the detail and the board card, Open inbox in the toolbar.
- `crates/mcp/src/cockpit.rs`: `inbox_open` in the `agents` tile; new `crates/mcp/src/ai_inbox.rs`;
  `agent_host_start` takes `ticket`.
- `spec:` commits first: SPEC-0351 v3 and SPEC-0352 v5 as listed in SPEC-0363.

**Tests:** window `ai_window::{needs_you_count_banner_and_f2, status_bar_entry_while_hidden,
inbox_lists_and_opens, a_session_works_on_a_ticket}`; unit
`ai_notify::tests::one_named_notification_per_session_without_actions`,
`ai_inbox::tests::sources_groups_and_dismiss`; MCP `cockpit_agents_tile_counts_the_inbox`,
`ai_inbox` refusals.

**Risks:** the largest surface outside the window; split into r4a (badge, banner, F2, status bar,
notifications) and r4b (inbox, tickets, cockpit) if the estimate is exceeded. OS notifications need
the app's notification permission on macOS; a refused permission is shown in the setting.

## r5 — accessibility and polish

**Covers:** behaviours 67–71, 81 (remaining ids); AK-34, AK-35, AK-37, AK-38.

**Files:** live-region property in the semantic builder (`crates/workbench/src/semantics.rs`,
`crates/uidriver/src/tree.rs`) and an announcement queue per window; the focus order of behaviour
69; the keymap clash test in `keymaps.rs`; greyscale and contrast checks with the SPEC-0060 figures;
a 320 px pass over every state; the hand test 220 round with the Project Owner.

**Tests:** window `ai_window::{roles_announcements_and_focus_order, not_colour_only_and_contrast}`;
unit `keymaps::tests::ai_window_keys_do_not_clash`; hand test 220 repeated.

**Risks:** accesskit's live regions in the vendored GPUI are new; if a platform adapter ignores them,
the announcements fall back to a `Status` node whose name changes once per event.

## Reuse at a glance

| Need | Existing code |
|---|---|
| Header, buttons, menus, popups | `metrics::panel_header`, `header_button`, `button`, `menu_frame`, `menu_item`; `gpui::deferred(anchored)`; `popup_place` |
| Lists and keys | `list_nav.rs`, `uniform_list`, `capture_key_down`, `key_context`, `Semantics::handles_keys` |
| Tooltips | `Tipped` (`tips.rs`) |
| Chat rendering | `ai_markdown`, `AiChatView::blocks/flow/code_block`, Apply preview |
| Agent text | `agents_text.rs` (`readable()`, control codes, log lines, full text, model-outside-plan detection) |
| Diffs | `diff_lines()`, `diff_view.rs` (Claude Code link proposals) |
| Scrolling | `scroll_bar::vertical`, `ScrollHandle`, GPUI `list`/`ListState` (spike) |
| Person-only controls | `Effect::Trust` in `semantics.rs`, refused by `uidriver` |
| Data | `agent_host` snapshots and kept turns; `terminal_agents` registry; ticket store and messages of SPEC-0352/SPEC-0360 |
