# SPEC-0357: Agents in the window

- **Version:** 5.10 · **Date:** 2026-12-30 (v5.10: hosted agents can go on without the window, behaviour 22); 2026-12-15 (v5.9: the person starts a terminal agent from + in its
  confined terminal, and its session shows that terminal read-only; behaviour 35, AK-24) ·
  2026-12-15 (v5.8: the confined terminal exists in the agent host,
  SPEC-0348 v9.4 behaviours 60–61; its start in the window is still open; behaviour 35) · 2026-12-15 (v5.7: Start in terminal and Continue are reserved for
  the person, and typing into a terminal tab through the UI driver needs `run`; behaviour 35,
  AK-22 and AK-23, CLAUDE.md rule 12) · 2026-12-15 (v5.6: which terminal agents stay as they are
  and which fall under the network rule of ADR-0013 rule 4, behaviour 35, the project owner's decision of
  2026-12-15) ·
  2026-12-14 (v5.5: AK-21 for behaviour 2a) · 2026-12-13 (v5.4: no agent starts while **Use AI features** is
  off, and running agents are told and stopped when it is switched off; behaviour 2a, AK after
  SPEC-0363 AK-43; the coordinator's decision under CLAUDE.md rule 12 in the AI settings redesign
  approved by the project owner 2026-12-13) · 2026-12-08 (v5.3: hand test 221 recheck with Claude Code 2.1.339 —
  Claude Code writes an attachment of more than 64 KiB between the request's result and its note
  of a refusal, so the last 64 KiB held only the note; the transcript is read from its end back to
  the request instead, behaviour 16) · 2026-12-07 (v5.2: hand test 221 finding e — a request declined in
  Claude Code's terminal leaves Needs approval; Claude Code reports a refusal by no hook, so the
  answer is read from the end of its transcript, behaviour 16) · 2026-12-04 (v5.1: behaviour 23's labels of the Claude ACP
  adapter are replaced by SPEC-0368 behaviour 37) · 2026-12-01 (v5: the Agents tab is replaced by the session window of
  SPEC-0363; behaviours 2 and 3 move into its + menu with unchanged content, behaviours 1, 5–8,
  10, 11, 16 (state word), 20 (prompt field), 21, 26–28 and 31–33 are replaced as marked, behaviour
  34 holds for the dock and the transcript; behaviours 4, 9, 12–15, 17–19, 22–25, 29 and 30 stay;
  AK-12 and AK-13 are replaced by SPEC-0363 AK-1, AK-9 and AK-10; the window tests in
  `agents_window.rs` move to the ids of SPEC-0363 behaviour 81) · 2026-12-01 (v4.1: hand test 220 repeated with release 1.5.1 —
  the full text of an entry replaces its summary in view, terminal control codes are taken out of
  all agent text and log lines are shown by level and message, an agent without a model list says
  that it chooses its model and how to change it, a model outside the person's plan is named with
  what to do, long agent text wraps and never overlaps; a missing or late `Stop` no longer keeps
  a Claude Code turn Working; behaviours 16, 29, 32–34, AK-16–AK-20, IMP-0588, IMP-0589)
  · 2026-11-30 (v4: the tab reorganised after hand test 220 — an agent
  list with one action per row, a collapsed "Add or start an agent" area, the selected agent's
  card only; "Needs input" and "Needs approval" lead to the control that needs the person; agent
  text readable instead of raw JSON; a new ACP session starts in the agent's mode that asks;
  behaviours 26–31, AK-12–AK-15, IMP-0589, IMP-0590) · 2026-11-30 (v3.1: hook events of a subagent or a background agent
  of Claude Code no longer put a finished turn back to Working, behaviour 16, AK-11, hand test 220,
  IMP-0588) · 2026-11-24 (v3: a Claude Code session of an earlier run is
  continued from the Agents tab, behaviour 25, AK-10, gap A20 of OBS-0121) · 2026-11-24 (v2: Claude Code as a terminal agent of the Agents tab with
  its state from Claude Code's hooks, the mode it reports, stop and undo per turn in the tab, and a
  question on closing or quitting while an agent works; the found Claude ACP adapter labelled by the
  Claude plan mode; behaviours 13–24, AK-5–AK-9, gaps A17–A19 of OBS-0121, IMP-0550–IMP-0552)
  · 2026-11-23 (v1)
- **Sources:** `OBS` OBS-0121 (the reference's agent sessions: agent choice, approval cards with
  the command or the diff of an edit, a session list with "needs input", the files a turn changed
  with undo; Ferris IDEA's host reachable only over MCP, approvals impossible); `GEN` (Agent Client
  Protocol version 1; programs that speak it on stdio: Gemini CLI with `--acp`, Antigravity with
  `acp`, the ACP adapters for Claude Code and Codex); SPEC-0348 v2 (the agent host, its states,
  changes and undo); SPEC-0349 behaviour 7 (approving is the person's decision); SPEC-0138 (the AI
  Chat tool window); SPEC-0319 v7 (UI driver, declared effects); ADR-0008 (every feature has an
  MCP tool); ADR-0017 (credentials stay with the provider's program); ADR-0023 rules 7, 9 and 11
  (terminal agents with state from hooks); IMP-0546 to IMP-0549. v2: `OBS` OBS-0121 R13–R23 (the
  reference runs Claude with the plan as Claude Code in a terminal: session list with "needs
  input", mode chosen in the start field but another in force, stop and rewind only inside the
  program, a question on closing only while a background command runs); `DOC` Anthropic's public
  Claude Code documentation (command-line options `--settings`, `--permission-mode`, `--model`;
  hooks `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification`, `Stop`,
  `SessionEnd` receive a JSON object on standard input with `hook_event_name`,
  `permission_mode`, and per event `prompt`, `notification_type`, `message`); `GEN` Claude Code
  2.1.330's own `--help` (permission modes `manual`, `acceptEdits`, `plan`, `auto`, `dontAsk`,
  `bypassPermissions`); SPEC-0160 v2 behaviours 6–7 (Claude plan mode, Claude Code in the
  Terminal); SPEC-0358 (the Claude Code link); SPEC-0261 v6 and SPEC-0094 v3 (the questions on
  quitting and closing name running work); IMP-0550 to IMP-0552. v3: `OBS` OBS-0121 R23 and F24
  (the reference restores the agent session when the project opens; Ferris IDEA did not); `DOC`
  Claude Code's `--resume <session id>` and the `session_id` its hooks receive. v3.1: `GEN` Claude
  Code 2.1.332 run against a stand-in model server (no account): the hook input of an event inside
  a subagent carries `agent_id` and `agent_type`, and a background agent's `PreToolUse`,
  `PostToolUse` and `Notification` arrive after the main turn's `Stop`; hand test 220; IMP-0588. v4: hand test 220
  (2026-11-30, the project owner on the tab: "absolutely confusing"; he could not find where a
  card marked "Needs input" wanted his input; Codex through `codex-acp` began in "Full Access";
  cards showed raw JSON); `GEN` (ACP `session/new` answers `modes.currentModeId` and
  `availableModes`; `session/set_mode`); IMP-0589, IMP-0590; SPEC-0348 v3 behaviours 32 and 34;
  ADR-0019 and ADR-0027 (names and roles of the semantic tree). v4.1: hand test 220 repeated on
  2026-12-01 with release 1.5.1, `codex-acp` 0.16.0 and `codex-cli` 0.172.0 (the project owner:
  Details and Hide details "do nothing"; stderr shown with colour codes and JSON; no model choice
  and no word why; a fragment "30 column 25" drawn over "Mode: Default"; Codex's answer for a
  model a ChatGPT plan does not include, `model_not_in_accessible_catalog` / "not supported when
  using Codex with a ChatGPT account"); `STD` ECMA-48 (control functions: CSI, OSC and the other
  escape sequences, C0 and C1 controls); `GEN` the log formats of the Rust crates `tracing`
  (`<time> <LEVEL> <target>: <message>`) and `env_logger` (`[<time> <LEVEL> <target>] <message>`).
- **Feature matrix rows:** F-082 (KI-Assistenz), gaps A7, A8, A9, A10, A11 (v1) and A17, A18,
  A19 (v2), A20 (v3) of OBS-0121; hand test 220 findings 2a, 2b, 3 (v4), 2c–2f and 1 of the
  repetition (v4.1).

## Purpose
A person wants to work with the coding agent of their choice inside Ferris IDEA: pick it, start
it, give it a task, see what it does, decide every edit and every command it asks for while seeing
the command or the diff, see which files the turn changed and undo the turn. Until now the agent
host of SPEC-0348 was reachable only over MCP, and an approval needed a window question that no
window could show, so a hosted agent could never change anything (OBS-0121 F4).

## Behaviour

### Where
1. *(v5: replaced by SPEC-0363 behaviour 1 (one window with a session switcher, no tabs).)* The AI Chat tool window has two tabs in its header, **Chat** (SPEC-0138, as before) and
   **Agents**. The Agents tab belongs to the window's workspace and uses the agent host the
   window's in-process MCP server uses (one host per workspace and process), so an agent started
   over MCP is seen in the window and the other way round. [SPEC-0348 behaviour 31]

### Choosing and starting an agent (A11)
2. *(v5: moved into the + menu, SPEC-0363 behaviour 3; content unchanged.)* The tab lists the agents of `agent-host.toml` in the user's settings folder (SPEC-0348
   behaviour 11) by name, with a **Start** button each. A configuration problem is shown in
   words, and nothing can be started then. [SPEC-0348]
2a. **v5.4: Use AI features gates every agent.** While **Use AI features** (SPEC-0138 v9 behaviour
   1) is off, no configured agent and no Claude Agent starts: the + items say "AI features are
   off" and open the switch (SPEC-0363 v1.6 behaviour 3), and the agent host refuses a start from
   the window or over MCP (`agent_host_start`) with the reason `ai_off` and "AI features are off in
   Settings › Tools › AI Assistant." When the switch goes off, every running agent session gets the
   transcript line "AI features were switched off; this session was stopped." and is stopped and
   closed as Stop and Close session would (its process group ends, SPEC-0348); Claude Code in
   Terminal is the person's own program in a terminal and is not affected (SPEC-0368 behaviour 7).
   [rule 12]
3. *(v5: moved into the + menu and its Find agents dialog, SPEC-0363 behaviour 3; content unchanged.)* Below, **Found on this computer** lists ACP programs that are installed but not configured:
   Gemini CLI (`gemini`, argument `--acp`), Antigravity (`agy`, argument `acp`), the Claude Code
   ACP adapter (`claude-code-acp`) and the Codex ACP adapter (`codex-acp`), looked up in the
   folders of `PATH` and in `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`, only as
   regular executable files. **Add** writes one `[[agent]]` table with the program's absolute path
   and its argument into `agent-host.toml` (creating the file with mode 0600), keeping everything
   else in the file; an id already taken gets a number. Nothing is added without that click, and
   no tool call can add a program (SPEC-0348 behaviour 11 stays). [GEN, OBS-0121 R3]
4. Signing in stays with the agent's own program; a failed start shows the host's reason, which
   says so (SPEC-0348 behaviour 3). [ADR-0017]

### Following an agent (A7)
5. *(v5: replaced by SPEC-0363 behaviours 6–13 (sessions, status vocabulary, sentences, switcher).)* Each hosted agent has a row with its name, its id and its state in words — Working, Needs
   approval, Needs input, Idle, Done, Failed, Unknown — and **Stop** while it runs. Clicking a row
   selects it; a newly started agent is selected. [ADR-0023 rule 9, OBS-0121 R9]
6. *(v5: stderr dimmed in the output replaced by SPEC-0363 behaviours 43 and 45.)* The selected agent's output is shown oldest first: prompts, messages, thoughts (dimmed), tool
   calls, plans, permission requests and answers, refusals, stderr (dimmed), host notes and
   changes, each with its kind; agent text is shown as text, never as markup or links, with
   secrets masked (SPEC-0313 behaviour 6). The view follows the newest entry. [SPEC-0348
   behaviour 17]
7. *(v5: replaced by SPEC-0363 behaviours 49–52 (prompt queue).)* A prompt field under the output sends with Enter (Shift+Enter: new line) or **Send**, only while
   the agent waits for input or is idle; otherwise the field says why. [SPEC-0348 behaviour 6]

### Approving (A8, A9)
8. *(v5: the agent's labels on the buttons replaced by SPEC-0363 behaviours 25–27.)* Each waiting permission request of the selected agent is a card above the prompt field: its
   title and kind, the mark "You refused a similar request in this turn" when it has one
   (SPEC-0348 behaviour 25), and for each proposed edit its file and its lines as a diff (removed
   lines with `-`, added with `+`, unchanged context dimmed, at most 400 lines per card, then a
   note how many more). The buttons are the request's options of kind `allow_once` and
   `reject_*` with the agent's labels; an option of kind `allow_always` is never shown, and there
   is no way to approve future requests. [IMP-0546, IMP-0547, OBS-0121 R5d, R7]
9. Approving is the person's decision: the Allow button carries the effect reserved for the user,
   so the UI driver and every agent operating the window cannot press it (SPEC-0319); Reject and
   Stop can be pressed by them. Nothing is answered on a timer or by default. [SPEC-0349
   behaviour 7, ADR-0023 rule 7]
10. *(v5: replaced by SPEC-0363 behaviour 16 (needs-you count).)* The tool window's tab title shows the number of agents that need the person (approval or
    input) in parentheses, e.g. "Agents (1)". [OBS-0121 R7]

### What a turn changed (A10)
11. *(v5: newest turn only replaced by SPEC-0363 behaviours 46 and 47.)* After each turn the output holds the host's summary; under the output, for the newest kept
    turn of the selected agent with changes, a block lists its files with kind and `+added −removed`
    (or "binary"), and an **Undo turn N** button. Undo goes through the host (SPEC-0348 behaviour
    28): all or nothing; a refusal names the files that block it. Clicking a file opens it in the
    editor. [IMP-0548, IMP-0549, OBS-0121 R5a–R5e]

### MCP
12. `agent_host_detect` (reads, needs no right) answers the ACP programs found (behaviour 3) with
    name, program path, argument and whether `agent-host.toml` has them already. It never adds
    one. Starting, prompting, reading, answering, changes and stopping stay the tools of SPEC-0348.
    [ADR-0008]

### Claude Code as a terminal agent (v2, A17, A18)
13. Under the configured agents the tab offers **Claude Code (Terminal)** when Anthropic's `claude`
    program is installed (found as in SPEC-0160 behaviour 2), with a mode — **Manual** (the
    default: Claude Code asks before every edit and command it has no rule for), **Accept edits**
    or **Plan** — a model field (empty: Claude Code's own default) and **Start**. Claude Code's
    modes without questions (`auto`, `dontAsk`, `bypassPermissions`) are not offered. This is the
    person's own program signed in with their own account in a terminal, the use within
    Anthropic's current terms (SPEC-0160 v2), so it is offered whatever the Claude plan mode is.
    [OBS-0121 R13, R14, DOC]
14. Start goes through `WorkbenchView::open_claude_code_terminal` (SPEC-0160 behaviour 7): the
    project's Claude Code link is started first (`ensure_started`, SPEC-0358 behaviour 1), so
    Claude Code finds Ferris IDEA as its IDE; a new terminal tab named "Claude Code" opens and
    the command is typed with Enter: the program, `--settings` with a file of this session,
    `--permission-mode` with the mode and `--model` when one is given (letters, digits, `.`, `-`,
    `_`, `[`, `]` only). Signing in stays in Claude Code. The tab is not saved with the
    terminal tabs (SPEC-0205 behaviour 6): its session does not come back after a restart, and
    its lines are the agent's conversation. Prompts go into Claude Code's terminal; the tab's
    task field says so, and typing into it changes nothing (Send carries the effect, SPEC-0319
    behaviour 35). [SPEC-0160, SPEC-0358, ADR-0017]
15. The session's settings file only adds hooks for the events `SessionStart`, `UserPromptSubmit`,
    `PreToolUse`, `PostToolUse`, `Notification`, `Stop` and `SessionEnd`; each hook appends the
    JSON object Claude Code hands it, and a line break, to the session's event file. Both files lie
    in the folder `agent-sessions` of the settings folder (mode 0700) and are created with mode
    0600; Ferris IDEA reads at most 64 KiB per event. Nothing of the user's own Claude Code
    settings is read or changed, and no hook gives Claude Code an answer. [DOC]
16. *(v5: the state word Unknown replaced by SPEC-0363 behaviour 11 (No sign of life); the event rules stay.)* The session gets a row in the list of hosted agents: the title (the first line of the first
    prompt, at most 60 characters, secrets masked; "Claude Code" before it), the state in words,
    the mode (behaviour 17), and **Stop** and **Show terminal** while it runs. The state follows
    the events, read four times a second: `SessionStart` → Needs input ("waits for your first
    prompt"); `UserPromptSubmit`, `PreToolUse`, `PostToolUse` → Working; `Notification` of type
    `permission_prompt` → Needs approval ("answer Claude Code in its terminal"), of other types →
    Needs input with Claude Code's message; `Stop` → Idle ("the turn ended; waits for your next
    prompt"); `SessionEnd` or a closed terminal tab → Done. While a change Claude Code proposed
    through the link waits in the diff viewer (SPEC-0358 behaviour 17), a Working session is shown
    as Needs approval ("review the proposed change in the diff viewer"). Before the first event the
    row says Needs input ("Claude Code is starting; answer it in its terminal if it asks"); 30
    seconds without any event make it Unknown ("Claude Code reports no state; are its hooks
    switched off?"), never Idle. [ADR-0023 rules 9, 11, OBS-0121 R16, R20]
    **v3.1 (IMP-0588, hand test 220):** the turn is open from `UserPromptSubmit` to `Stop`. An
    event whose input carries a non-empty `agent_id` comes from a subagent or a background agent
    of Claude Code, which can go on after the main turn ended. While the turn is open such an
    event counts as above; after `Stop` (or Stop of behaviour 18) its `PreToolUse` and
    `PostToolUse` leave the row Idle ("the turn ended; a background agent of Claude Code still
    works"), so a finished turn is never shown as Working and is not named as running work on
    closing or quitting (behaviour 22). A `Notification` of type `permission_prompt` still makes
    the row Needs approval, since only the person can answer it; the background agent's next
    `PreToolUse` or `PostToolUse` after the answer makes it Idle again. Events without `agent_id`
    count as before, also after `Stop`. [GEN]
    **v4.1 (IMP-0588, hand test 220 repeated):** `Stop` ends Working whatever fields it carries.
    A `PostToolUse` without `agent_id` read after `Stop` reports a tool of the ended turn and
    leaves the state as it is; a `PreToolUse` without `agent_id` after `Stop` is new work of
    Claude Code and opens a turn again until its `Stop`. A `Notification` of type `idle_prompt`
    (or, without a type, a message saying Claude is waiting for your input) while the turn is
    open ends the turn as if `Stop` had come — the turn is closed with what it changed and the
    row says Needs input — so a missing or late `Stop` never leaves the row Working. [GEN]
    **v5.2 (hand test 221 finding e):** Claude Code runs no hook when the person refuses a
    permission request in its terminal ("No" or Escape; seen with Claude Code 2.1.337: after
    `PreToolUse`, `PermissionRequest` and the `Notification` of type `permission_prompt` nothing
    follows, not even `idle_prompt`), so the row would stay Needs approval until Claude Code ends.
    From a `PreToolUse` without `agent_id` until the next event of the main agent but a
    `Notification` (the row Working
    or Needs approval; the person may answer before the `permission_prompt` arrives, which
    Claude Code sends some seconds late), Ferris IDEA reads,
    whenever its length changed, the last 64 KiB of the session's transcript, the file named by
    `transcript_path` in its events, only when it is a regular `.jsonl` file inside the `projects`
    folder of Claude Code's settings folder (`$CLAUDE_CONFIG_DIR`, else `~/.claude`) after links
    are resolved; nothing else of it is kept or shown. When the transcript holds the request's
    `tool_result` (by its `tool_use_id`) followed by Claude Code's note that the person
    interrupted the tool use, the request was refused: the turn is closed as "Turn N declined"
    with what it changed and the row becomes Idle ("you declined Claude Code's request; waits for
    your next prompt"), shown as Ready. A `tool_result` without that note means the tool ran: the
    row is Working until the next event. A missing or unreadable transcript changes nothing.
    [GEN, hand test 221]
    **v5.3 (hand test 221 recheck):** "the last 64 KiB" is replaced: between the request's
    `tool_result` and the note Claude Code may write other entries of any size (seen with Claude
    Code 2.1.339: an `attachment` of about 133 KB, `api-request-blob` lines of about 77 KB), so
    the transcript is read line by line from its end backwards until the request's own
    `tool_use` (the main agent's entry naming its `tool_use_id`), at most 8 MiB in all; nothing
    before the request is read. A line longer than 1 MiB is skipped without being kept or
    parsed, as is a line that is no JSON or not yet ended; only entries of type `user` and
    `assistant` count for the answer. The safety rules above (which file, nothing kept or shown)
    are unchanged. [GEN, hand test 221]
17. **Mode in force (IMP-0550):** the row shows the mode Claude Code reports in its newest event
    (`permission_mode`), not the one chosen; until the first event it says "asked for: <mode>, not
    yet confirmed". When the reported mode differs from the chosen one, the row says so in the
    warning colour with both modes; Shift+Tab inside Claude Code changes it, and the row follows.
    [OBS-0121 R15]
18. **Stop (IMP-0552):** Stop sends Escape to Claude Code's terminal, which interrupts the turn;
    Claude Code stays open. **Show terminal** brings the session's terminal tab to the front.
    **v2.1** (hand test 2026-11-24, where quitting after Stop still named the agent as working):
    Claude Code runs no `Stop` hook for an interrupted turn, so after Stop a Working or Needs
    approval session becomes Needs input ("interrupted; waits for your next prompt"), its turn is
    closed as "Turn N interrupted" with the files it changed (Undo turn as in behaviour 19), and
    it no longer counts as running work (behaviour 22); Claude Code's next event sets the state
    again. Escape typed into the terminal by the person is not seen this way
    (`terminal_agents::tests::stop_ends_the_working_state_and_closes_the_turn`). [OBS-0121 R21, DOC]
19. **What a turn changed, undo (IMP-0552):** when Ferris IDEA reads `UserPromptSubmit` the
    workspace is recorded as for a hosted agent (SPEC-0348 behaviour 26); at `Stop` it is
    compared, and the turn's files are listed under the output with **Undo turn N** as in
    behaviour 11. Undo puts back the files of the turn, all or nothing, and refuses with the names
    of files changed again after the turn (by anyone), so a later change is never overwritten
    unseen. [OBS-0121 R19]
20. *(v5: the prompt field replaced by SPEC-0363 behaviour 58.)* The output of a terminal session lists its prompts (secrets masked), the reported mode
    changes, the notifications, the ends of turns with Claude Code's last answer of the turn when its hook hands it over (`last_assistant_message`); the rest of the conversation stays in the
    terminal. The prompt field of the tab does not send to a terminal agent; it says "Type in
    Claude Code's terminal". [GEN]
21. *(v5: replaced by SPEC-0363 behaviour 16.)* The tab title's count (behaviour 10) includes terminal sessions that need the person.

### Continuing after a restart (v3, A20)
25. The session id Claude Code hands its hooks (`session_id`; letters, digits and `-`, at most 64
    characters, others are ignored) is kept with the title, the chosen mode and the model in
    `.ferris-idea/claude-code-sessions.json` of the project: local state of one user, listed in
    the generated ignore file (SPEC-0069 behaviour 3a), newest first, at most 20 sessions. When
    the Agents tab opens, the sessions of earlier runs are listed under "Running and finished
    agents" as "finished earlier" with **Continue** (titles masked). Continue starts Claude Code
    as in behaviour 14 with the saved mode and model and `--resume <id>`, with a new hooks file;
    the entry leaves the list and the new session takes its place in the file (also when Claude
    Code reports a new id for it). Nothing is continued without the click; a session Claude
    Code no longer has ends with Claude Code's own message in its terminal. MCP
    `agent_host_list` answers `resumable_sessions` (session id, masked title, mode, model);
    continuing is done in the window. [OBS-0121 R23, F24]

### Which terminal agents are confined (v5.6, the project owner's decision of 2026-12-15)
35. **Boundary.** Claude Code (Terminal) that the person starts themselves, by Start (behaviours 13
    and 14), by Continue (behaviour 25) or by the ways of SPEC-0160 behaviour 7, stays as behaviours
    13–25 describe it: in the project folder, outside the sandbox, with the person's own rights and
    network and with the Claude Code link. Reason: it asks in its terminal and the person is there;
    its modes without questions are not offered (behaviour 13); Accept edits skips the question for
    edits only, commands still ask. Every other terminal agent, one that is another program or one
    that the person did not start themselves (a schedule, the watchdog, another agent, a tool
    call), falls under the full rule of ADR-0013 rule 4 with its amendments, as a headless CLI does
    (SPEC-0348 behaviours 55–57): no network by default; with a list per agent that only the
    person writes, exact host names, HTTPS only through the allowlist proxy; every connection
    logged; its own worktree; no Ferris IDEA tools, which includes the Claude Code link; no vault
    values. **Such an agent is not offered and not started until a confined terminal exists**;
    it never runs unconfined instead. Ferris IDEA offers no other program as a terminal agent
    today. The confined terminal needs:
    - a new terminal created inside the agent's sandbox, since the sandbox keeps the person's
      existing terminals closed and opens only a pair the sandboxed process created itself
      (SPEC-0347 behaviour 6b);
    - a start in the window (`crates/workbench`) that opens its tab on that terminal instead of
      typing the command into an ordinary one (behaviour 14).

    A program the person types into an ordinary terminal tab is not an agent of Ferris IDEA, and
    this behaviour does not touch it. **v5.8:** the first part exists: the agent host runs a
    terminal agent (`[agent.adapter.terminal]`) in a new pseudo-terminal created inside its
    sandbox, under the full rule (SPEC-0348 v9.4 behaviours 60–61, AK-28). The start in the window
    is still open, so such an agent is still not offered there.
    **v5.9: the start in the window.** In the + menu (SPEC-0363 behaviour 3) a terminal agent's
    row says "Starts in a confined terminal" and opens **Start <name> in a confined terminal**:
    its record and limits in words (SPEC-0348 behaviour 59), "It works in its own worktree,
    without Ferris IDEA's tools. This window shows its terminal and does not type into it.",
    Cancel and Start. Start declares the effect `trust` and is reserved for the person
    (decision), as Run of a headless CLI: the UI driver refuses it to every external client. It
    starts the agent through the host's terminal start at 120 columns and 40 rows (SPEC-0348
    behaviour 61), closes the dialog and shows its session. The session shows the host's lines and
    `network` entries as every agent's, and below them the terminal: the host's bytes fed to the
    terminal emulator of SPEC-0038 at that size, its visible rows drawn as text in the editor
    font, values that look like credentials masked as in the transcript. The view is read-only:
    no key, paste or click reaches the agent, and what the emulator would answer to the agent's
    queries is dropped. In place of the composer a line says "Read-only view of its confined
    terminal". Stop ends it as every agent. Typing into it, reading it over MCP and changing its
    size stay open (SPEC-0348 open point 9); a typing path will need the `run` rule of v5.7
    and the person's keyboard only. [GEN, ADR-0013 rule 4, CLAUDE.md rule 12]
    **Only the person starts it (v5.7):** **Start in terminal** and the **Continue** of behaviour
    25 declare the effect `trust` and are reserved for the person (decision). The UI driver refuses
    them to every external client, whatever its rights (SPEC-0319 behaviour 35), and the question's
    **Cancel** stays open to it. Before v5.7 both declared only `run`, so a client with `ui` and
    `run` could start Claude Code without the person. No menu entry, keymap action or MCP tool
    starts or continues Claude Code. **+** › **Claude Code in Terminal…**, a switcher row of an
    earlier session and `ai_session_focus` only show the start card or the question.

    **Typing into a terminal tab needs `run` (v5.7, deviation, CLAUDE.md rule 12).** What an
    external client of the UI driver types into a terminal tab reaches the shell and runs there:
    text, Return, another key, or a click passed on by mouse reporting. So the terminal tab
    declares the effect `run`, as starting a program does. It names the keys it sends to the shell
    before the keymap (Return, Tab, Backspace, Escape, the arrows, Ctrl+C and the like), so those
    keys carry its effect and not their keymap action's. With `ui` alone the driver answers
    `not_granted` and nothing reaches the shell. Before v5.7 the tab declared no effect (`none`):
    a client with `ui` alone could type a command line such as `claude` with its line break, and
    press Ctrl+C. The person's own keyboard and mouse are unchanged. The other ways in stay as
    they are:
    - Paste through the driver is reserved for the person (clipboard).
    - The private tab of a sign-in token is reserved (secret, SPEC-0368 behaviour 12a).
    - `type_text` never types into the terminal (SPEC-0319).
    - `terminal_command` already needs `run`.
    - Container and SSH terminals are the same terminal tab.
    - Run consoles take no typed input.
    [ADR-0013 rule 4, ADR-0023 rule 11, CLAUDE.md rule 12]

### The tab's layout (v4, hand test 220, IMP-0589)
26. *(v5: replaced by SPEC-0363 behaviours 1–5, 13–24 and 30.)* The tab has three parts, top to bottom; behaviours 2, 3, 5, 8, 13, 16 and 25 keep their
    content and move as follows. [IMP-0589]
    - **Agents:** one row per hosted agent, Claude Code session and Claude Code session of an
      earlier run, newest last: the name (with the title, masked), a state badge in words and at
      most one action. For Needs approval and Needs input the badge is that action (behaviour 28);
      Working, Idle and Unknown: **Stop**; an earlier run: **Continue**; Done and Failed: none.
      Without any row it says "No agent yet. Start one under Add or start an agent." Clicking a row
      selects it.
    - **Add or start an agent:** a disclosure (a button with ▸ or ▾ and the number of agents it
      offers) holding the configuration problem, the configured agents with Start, Claude Code
      (Terminal) with mode, model and Start, and Found on this computer with Add. It is closed
      while the Agents list has a row and open while it has none; a click on its header opens or
      closes it, and that choice holds until the next Start.
    - **The selected agent:** only the selected agent's card: a header with its name, its badge,
      Stop while it runs and, for Claude Code, Show terminal; the block of behaviour 27; mode and
      model (behaviour 31); the output; the files of the newest turn; the task field. The note of
      the tab (what was refused or done) stands between the list and the card.
27. *(v5: replaced by SPEC-0363 behaviours 1–5, 13–24 and 30.)* **Needs you:** while the selected agent needs the person, a block framed in the focus colour
    stands directly under the card's header, above the output, so it is in view however long the
    output is; it is a group named "Needs your approval", "Sign in to continue", "The agent waits
    for your answer" or "Answer Claude Code in its terminal". It holds the place of the input:
    - Needs approval: the permission cards of behaviour 8 with their diff (at most 240 pixels
      high, scrolling inside);
    - a hosted agent waiting for a sign-in (SPEC-0348 v3 behaviour 34): the reason in words
      (behaviour 29) and the sign-in choices as buttons, "Sign in: <method>";
    - any other Needs input of a hosted agent: the agent's words, and the task field below is
      framed in the focus colour too;
    - a Claude Code session that needs the person: its words and Show terminal.
    Cards and sign-in choices are shown only there, never again lower in the card. [IMP-0589]
28. *(v5: replaced by SPEC-0363 behaviours 1–5, 13–24 and 30.)* **Going there:** a click on the badge of an agent that needs the person, and Enter on a
    selected row of the list, select that agent and move the keyboard focus to the place of the
    input: the task field for a question, the block of behaviour 27 otherwise, which is then drawn
    with a tinted background until another agent is selected. Selecting such an agent by clicking
    its row shows the block the same way. The badge is a button named after its target, e.g.
    "Needs input: go to the sign-in of gemini-2". In the list, Up and Down select the previous
    and next row; in the block, Enter shows Claude Code's terminal and Escape goes back to the
    list. Allow and the sign-in choices are pressed with the pointer only: a key never answers a
    permission or signs in (behaviour 9). [IMP-0589, ADR-0027]
29. **Readable agent text:** an output entry, the reason of a state and the reason of a sign-in
    are shown as text, never as raw JSON. A JSON object or array inside the text is replaced in the
    summary: an error object by its message (`error.message`, `message`, or `error` when it is
    text), a list of models (an array, or `models`, `availableModels` or `data` of an object, whose
    items have `modelId`, `id` or `name`) by "N models: a, b, c, d, e and K more", other data by
    "data from the agent (N fields)"; the words before it are kept. Rust debug notation after it
    (`Some(…)`, `None`) is left out of the summary. A text longer than 12 lines or 800 characters
    is shortened to its beginning. [IMP-0589]
    **v4.1:** before anything else, terminal control codes are taken out of all agent text —
    entries, states, notes, titles and the masked text alike: escape sequences (CSI such as
    colours and cursor moves, OSC such as window titles and links, the other ESC sequences, the
    8-bit CSI), control characters other than line feed and tab, and the bidirectional overrides
    and isolates; a carriage return becomes a line break. A log line of a Rust program — a time
    stamp, a level (`ERROR`, `WARN`, `INFO`, `DEBUG`, `TRACE`) and its targets and spans, or the
    same in brackets — is summarised as the level in words and the message, e.g. "Error: turn
    failed: …"; a level without a time stamp counts only when a target follows. Whatever the
    summary replaced, left out or shortened has a button **Show full text** — "Show full text
    (N more lines)" when the full text has N more lines — that puts the full text in the place of
    the summary, in the editor font on a tinted background, and brings its beginning into view;
    the button then says **Show less** and puts the summary back. The full text is the agent's text
    with control codes taken out, each JSON object or array laid out on lines of its own with
    indentation, and masked as all agent text (behaviour 6). While a full text is open, new output
    does not move the view; the view follows the newest entry again once every full text is
    closed. The entry's accessible value says "summary" or "full text". [IMP-0589, STD ECMA-48]
30. **Safe start mode (IMP-0590):** when the session of a hosted agent is open and the agent
    offers modes, the tab checks once per session the mode the agent reports. Unless it is already
    a mode that asks, the tab asks the agent (`session/set_mode`) for its safest mode: the one
    whose id or name is "default", else one whose id or name says it asks ("ask", "manual"), else
    a read-only one ("read-only", "read only", "plan"); a mode without questions ("full access",
    "bypass", "yolo", "dont ask", "auto edit", "accept edits") is never taken this way. The
    note then says "<agent> started in <mode>, which asks before changes; choose another under
    Mode". A mode without questions is only ever the person's choice with Mode, and it is not
    changed back. The check runs in the window's Agents tab, also for agents started over MCP; an
    agent whose session opened while no Agents tab was open is checked when the tab opens. Rule 12.
31. *(v5: replaced by SPEC-0363 behaviour 36.)* The Mode button of an agent names a mode without questions with "(no questions)" in the
    warning colour; its accessible value says the same. [IMP-0590]

### Model, plan and layout (v4.1, hand test 220 repeated, IMP-0589)
32. *(v5: replaced by SPEC-0363 behaviour 39.)* **The model the agent chooses:** when the session of a hosted agent is open and the agent
    offers no list of models (SPEC-0348 v3 behaviour 33), the options row says "Model: chosen by
    <agent> (it offers no choice here)", with <agent> the name of its entry in `agent-host.toml`
    (else its id), and a button **Why?** (then **Hide why**) that shows: the agent did not offer
    a list of models when its session opened, so Ferris IDEA cannot switch the model; the agent
    takes its model from its own configuration; to use another model, set it there (Codex:
    `model` in `~/.codex/config.toml`) or add the agent's own option to `args` of its entry in
    `agent-host.toml` (Codex: `-c model="<name>"`), then start the agent again. When the agent
    offers models, the Model button of SPEC-0348 behaviour 33 stays as it is.
33. *(v5: replaced by SPEC-0363 behaviour 33.)* **A model outside the plan:** when the agent's state or one of its newest 200 output entries
    says that the person's plan does not include the model — Codex's error code
    `model_not_in_accessible_catalog`, or a text saying the model "is not supported when using"
    the agent with an account — the options row shows in the warning colour "<agent> cannot use
    the model <name>: your plan with its provider does not include it." and how to go on: without
    a list of models "Choose a model your plan includes in the agent's own configuration or with
    arguments in agent-host.toml (see Why?), then start the agent again.", with one "Choose a
    model your plan includes under Model.". The name is taken from the error (`'<name>' model`,
    `model "<name>" is not`, `model_not_in_accessible_catalog: <name>`) and masked; without one the
    note says "the model it is set to". No credential is read or shown.
34. *(v5: holds for the dock and the transcript of SPEC-0363.)* **Wrapping:** agent text — the note, the block of behaviour 27, the entries, the line above the
    task field and the texts of behaviours 32 and 33 — wraps within the width of the tab and is
    drawn only inside its own box, so no text runs over a neighbour such as the Mode button. A
    button with a long label grows in height and wraps instead of running over its neighbours.
    The note says agent words in their summary (behaviour 29). The line above the task field is
    one line: the first line of the reason, at most 200 characters, then "…"; the whole reason
    stands in the block of behaviour 27 or in the output.

### Closing and quitting while an agent works (v2, A19, IMP-0551)
22. A hosted agent that is Working or Needs approval, and a terminal session that is Working or
    Needs approval, counts as running work of its project window: closing the window, closing
    projects and quitting ask first and name it, e.g. `demo: agent "Claude Code: add a test"
    (working)`, also while an answer is being written (the reference asks only while a background
    command runs). Choosing to close ends the hosted agents and the terminal sessions with the
    window; nothing is cut off without that question. [SPEC-0261 v6, SPEC-0094 v3, OBS-0121 R22]
    **v5.10:** hosted agents go on without the window when the person says so (SPEC-0393 behaviour 5); terminal
    sessions end with it. [SPEC-0393]

### The Claude ACP adapter and the Claude plan (v2)
23. *(v5.1: replaced by SPEC-0368 behaviour 37 — the adapter runs the person's installed Claude
    Code through `CLAUDE_CODE_EXECUTABLE` and is labelled "uses your Claude Code sign-in — your
    plan when you signed in with it".)* Until v5.1: under Found on this computer, and in the configured list, the Claude Code ACP adapter is
    labelled by the Claude plan mode (SPEC-0160 v2 behaviour 6): in Chat mode "may use your Claude
    plan, as the chat does"; in Terminal mode "needs your own Anthropic API key — with the plan,
    use Claude Code (Terminal)". [SPEC-0160 v2]

### MCP (v2)
24. `agent_host_list` also answers `terminal_sessions`: per session its id, title, state, detail,
    chosen and reported mode, model, and per turn its number, files with kind and counts, and
    whether it was undone. [ADR-0008]

## Acceptance criteria
- **AK-1** Given a settings folder with a fake ACP agent in `agent-host.toml`, when the person
  opens the Agents tab, then the agent is listed with Start; Start shows a row "Needs input";
  typing a prompt and Enter shows the prompt and the agent's answer and the row "Idle"; Stop shows
  "Done" (behaviours 1, 2, 5–7).
- **AK-2** Given a prompt that makes the agent ask for an edit with a diff, then a card shows the
  title, the file and the `-`/`+` lines, Allow once and Reject but no Always allow; the tab title
  counts one agent needing the person; Reject leaves the file unchanged and the agent's next,
  similar request carries the mark; Allow once (pressed by a person in the window) lets the turn
  end (behaviours 8–10).
- **AK-3** Given a turn that wrote a file and created another through a command, then the changes
  block lists both with Undo turn; Undo removes both; the UI driver can press Reject and Stop but
  its press of Allow is refused as reserved for the user (behaviours 9, 11).
- **AK-4** Given programs named `gemini` and `agy` in a folder of `PATH`, then they are offered
  under Found on this computer and by `agent_host_detect`; Add writes an `[[agent]]` with the
  absolute path and argument into `agent-host.toml` (mode 0600) and the agent moves to the
  configured list; a non-executable file is not offered (behaviours 3, 12).
- **AK-5** v2: given a stand-in `claude` program, Start of Claude Code (Terminal) in mode Accept
  edits starts the project's link and types the program with `--settings`, `--permission-mode
  acceptEdits` and the model into a new terminal tab "Claude Code"; the settings file has mode
  0600 and the seven hooks (behaviours 13–15).
- **AK-6** v2: events written to the event file move the row through Needs input, Working, Needs
  approval, Idle and Done with the words of behaviour 16; the title is the first prompt; a
  reported mode other than the chosen one is named with both (behaviours 16, 17).
- **AK-7** v2: a turn between `UserPromptSubmit` and `Stop` that writes one file and creates
  another lists both with Undo turn; Undo restores both; a file changed again after the turn
  blocks Undo and is named (behaviour 19).
- **AK-8** v2: with a session Working or a hosted agent Needs approval, the quit and close
  questions name it; Idle asks nothing (behaviour 22).
- **AK-9** v2: the Claude ACP adapter's label follows the Claude plan mode; `agent_host_list`
  answers the terminal session (behaviours 23, 24).
- **AK-10** v3: a session with a session id and a title is saved and, in a new registry, offered
  to continue; a session id with other characters is not saved; Continue types
  `--permission-mode`, `--model` and `--resume` with the saved values into a new terminal tab
  "Claude Code", the entry leaves the list, and a new id replaces the old one in the file
  (`terminal_agents::tests::sessions_are_kept_and_continued_after_a_restart`,
  `an_earlier_claude_code_session_is_continued_from_the_agents_tab`); `agent_host_list` answers
  `resumable_sessions` with the title masked (behaviour 25).
- **AK-11** v3.1: after `UserPromptSubmit`, `PreToolUse`, `PostToolUse` and `Stop`, tool events
  with an `agent_id` leave the row Idle with the background-agent detail and the quit question
  names no agent; a `permission_prompt` notification after `Stop` makes it Needs approval and the
  next background `PostToolUse` Idle again; inside an open turn a subagent's event keeps the row
  Working (`terminal_agents::tests::background_agent_events_after_the_turn_keep_it_idle`)
  (behaviours 16, 22).

- **AK-12** *(v5: replaced by SPEC-0363 AK-1, AK-9 and AK-10.)* v4: given one configured agent, found programs and no agent, the Add or start an
  agent area is open with Start and Add; after Start the list has one row with its badge, the area
  is closed and the card is below the list; a click on the area's header opens it again
  (behaviour 26; `agents_window::the_tab_lists_agents_above_one_card_and_hides_the_start_area`).
- **AK-13** *(v5: replaced by SPEC-0363 AK-1, AK-9 and AK-10.)* v4: given an agent waiting for a sign-in while another agent is selected, its badge is
  a button named after the sign-in; a click selects it and the "Sign in to continue" block with
  the sign-in buttons is drawn inside the tab, above the output, with the keyboard focus; the
  buttons are not drawn anywhere else; for a question the focus is in the task field; Up and Down
  move the selection (behaviours 27, 28;
  `agents_window::needs_input_leads_to_the_sign_in_and_the_answer`).
- **AK-14** v4: an error object with a debug suffix is shown by its message, a model list as a
  count with names, a long text shortened, each with Details; in the window no drawn text holds
  `{"` until Details is pressed (behaviour 29; `agents_view::agents_text::tests`,
  `agents_window::needs_input_leads_to_the_sign_in_and_the_answer`).
- **AK-15** v4: an agent that reports "Full Access" when its session opens is switched to its mode
  "Default"; one offering only read-only and full access gets read-only; one already in a mode
  that asks keeps it; the person can then choose Full Access, which is labelled "(no questions)"
  and stays (behaviours 30, 31; `agents_view::agents_text::tests::a_new_session_starts_in_the_mode_that_asks`,
  `agents_window::needs_input_leads_to_the_sign_in_and_the_answer`).
- **AK-16** v4.1: colour codes, titles, links, other escape sequences, control characters and
  bidirectional overrides are taken out of agent text, line feeds and tabs stay; a coloured
  `tracing` line with a JSON error is shown as "Error: turn failed: <message>", an `env_logger`
  line as "Info: <message>"; text that only looks like a log line is kept; in the window no
  entry, note or state holds an escape character or JSON (behaviour 29;
  `agents_view::agents_text::tests::terminal_control_codes_are_taken_out`,
  `a_log_line_is_shown_by_level_and_message`,
  `agents_window::agent_text_is_clean_the_model_choice_explained_and_nothing_overlaps`).
- **AK-17** v4.1: the full text has every line and each JSON value laid out; Show full text
  (28 more lines) of a forty-line answer puts all forty lines in the summary's place, in view
  below the options row, and Show less brings the summary back (behaviour 29;
  `agents_view::agents_text::tests::the_full_text_has_every_line_and_json_laid_out`,
  `agents_window::agent_text_is_clean_the_model_choice_explained_and_nothing_overlaps`,
  `agents_window::needs_input_leads_to_the_sign_in_and_the_answer`).
- **AK-18** v4.1: an agent without a list of models shows "Model: chosen by <name> (it offers no
  choice here)" and Why? explains its own configuration and `agent-host.toml`; Codex's error for
  a model outside a ChatGPT plan names the model, the plan and what to do; other errors do not
  (behaviours 32, 33; `agents_view::agents_text::tests::a_model_outside_the_plan_is_recognised`,
  `agents_window::agent_text_is_clean_the_model_choice_explained_and_nothing_overlaps`).
- **AK-19** v4.1: `Stop` without any other field ends Working; a `PostToolUse` after it leaves the
  row Idle; a turn without `Stop` is ended by `idle_prompt` with its changes, after which a
  background agent's event leaves it Idle and quitting names no agent (behaviour 16;
  `terminal_agents::tests::stop_and_idle_prompt_always_end_working`).
- **AK-20** v4.1: a long error ending "line 30 column 25" wraps inside the block of behaviour 27;
  the block is below the header, the options row with Mode below the block, no entry overlaps the
  options row or the block, nothing overlaps the note, and the line above the task field is one
  line (behaviour 34;
  `agents_window::agent_text_is_clean_the_model_choice_explained_and_nothing_overlaps`).
- **AK-21** v5.5: with Use AI features off a start is refused with `ai_off` before anything runs,
  and switching it off writes "AI features were switched off; this session was stopped." into
  each running session and stops it (core
  `agent_host::tests::use_ai_features_off_stops_and_refuses_agents`; protocol
  `agent_host_start_is_refused_while_ai_features_are_off`; window
  `agents_window::switching_ai_features_off_stops_running_agents`) (behaviour 2a).
- **AK-22** v5.7: an external client with the rights `ui` and `run` pressing **Start in
  terminal** or **Continue** is refused as `reserved`; the person's click starts and continues
  Claude Code, and the switcher's keys reach the Continue question (window
  `claude_code_runs_as_a_terminal_agent_of_the_agents_tab`,
  `an_earlier_claude_code_session_is_continued_from_the_agents_tab`) (behaviour 35).
- **AK-23** v5.7: with `ui` alone, typing `claude …` with a line break, typing without it,
  Return and Ctrl+C into a terminal tab are refused as `not_granted` and nothing reaches the
  shell; with `ui` and `run` the typed line and Return reach it; the person's own typing and
  Return reach it unchanged (window
  `terminal_driver_rights::typing_into_the_terminal_needs_the_run_right`) (behaviour 35).
- **AK-24** v5.9: given a terminal agent with no hosts, then Settings › Agents names it
  `Terminal agent, in a confined terminal · no network`; its + row says "Starts in a confined
  terminal" and opens the dialog; an external client with `ui` and `run` pressing Start is
  refused as `reserved`; the person's Start runs it on its own `/dev/ttys…` at 40 rows and 120
  columns, its session shows that output in the read-only view with the read-only line in place
  of the composer, typing into the chat reaches nothing, and Stop ends it (window
  `confined_terminal_window::a_terminal_agent_starts_from_plus_and_shows_its_terminal`; unit
  `agents_view::agents_text::tests::records_and_limits_are_words`) (behaviour 35).

## Out of scope
- Context chips for agents (A13), model, effort and mode selection of ACP agents (A14), signing
  in through the agent (`authenticate`, A15), titles of ACP sessions, sounds, sessions kept across
  restarts (A16). v2: other CLI agents than Claude Code as terminal agents.
- Passing Ferris IDEA's MCP tools to hosted agents (A12): needs rights per agent (M19.1, M19.6).
- A side-by-side diff view of a turn (the block names the files; the unified diff is in MCP
  `agent_host_changes`).
- Installing agents from a catalogue: Ferris IDEA offers only programs already installed.

## Notes on the agents offered (2026-11-30, hand test 220)
- Gemini CLI: Google no longer supports Gemini CLI for individual Gemini Code Assist accounts and
  points to Antigravity; signing in with such an account works, but no session can be opened
  (OBS-0130, hand test 220 step 3). Gemini CLI stays in the list for other account types;
  Antigravity is offered beside it (behaviour 3).
- Codex ACP adapter: `codex-acp` 0.16.0 cannot use the model `gpt-6.2-sol` with a ChatGPT plan
  (`model_not_in_accessible_catalog`); this is a limit of the adapter, not of Ferris IDEA
  (OBS-0130, hand test 220 step 2).
- Open improvements from hand test 220: IMP-0588 (card state follows the turn), IMP-0589
  (readable tab, input reachable, no raw JSON), IMP-0590 (safer start mode).

## Known deviations from the reference
- **D1** The reference's default agent mode edits files and runs commands without asking (OBS-0121
  R5a, R5d). Here every request waits for the person, and there is no mode without approvals
  (behaviours 8, 9; IMP-0546).
- **D2** The reference offers "Always allow" with broad patterns (`cd *`). Here no standing
  approval exists (behaviour 8; SPEC-0348 D1; IMP-0547).
- **D3** The reference's undo misses files changed by commands and once found no turn (OBS-0121
  R5c). Here the changes come from the workspace itself and Undo is all or nothing (behaviour 11;
  SPEC-0348 D4; IMP-0548).
- **D4** The reference keeps agents in editor tabs and a session list with history; here the
  Agents tab of the AI Chat tool window shows the agents of this run and, v3, Claude Code
  sessions of earlier runs to continue (behaviour 25).
- **D5** The reference installs agents from a catalogue; here only installed programs are offered,
  and only the person adds them.
- **D6** v2: the reference's start field showed "Manual" while Claude Code ran in its auto mode
  (OBS-0121 R15). Here the row shows the mode Claude Code reports, says when it differs from the
  one chosen, and the modes without questions are not offered (behaviours 13, 17; IMP-0550).
- **D7** v2: the reference asks on closing or quitting only while a background command runs and
  cuts an answer in progress off without a word (OBS-0121 R22). Here a turn in progress counts as
  running work and is named in the question (behaviour 22; IMP-0551).
- **D8** v2: the reference stops and rewinds Claude Code only inside its terminal, and its rewind
  resets whole files including later changes of others (OBS-0121 R19, R21). Here Stop and Undo
  turn are in the tab, and Undo refuses while a file changed after the turn, naming it
  (behaviours 18, 19; IMP-0552).
- **D9** v2: the reference's Claude session is an editor tab with Claude Code's own screen; here
  it is a terminal tab with a row in the Agents tab. Approvals stay in Claude Code's terminal, and
  edits proposed through the link are decided in the diff viewer (SPEC-0358).
- **D10** v4: the reference's session list marks a session "needs input" (OBS-0121 R7); hand test
  220 showed that a mark alone does not tell where the input is wanted. Here the badge is a button
  that goes to the control, which stands framed under the agent's header, and agent data is shown
  in words with Details instead of raw JSON (behaviours 27–29; IMP-0589). v4.1: the full text
  replaces the summary in view, terminal control codes never reach the screen, and an agent's own
  model choice and a model outside the plan are explained in words (behaviours 29, 32, 33).
- **D11** v4: an agent's own default may be a mode without questions (Codex began in "Full
  Access", hand test 220). Here a new session starts in the agent's mode that asks, and a mode
  without questions is only the person's explicit choice (behaviours 30, 31; IMP-0590; D1).
