# SPEC-0357: Agents in the window

- **Version:** 4 · **Date:** 2026-11-30 (v4: the tab reorganised after hand test 220 — an agent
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
  ADR-0019 and ADR-0027 (names and roles of the semantic tree).
- **Feature matrix rows:** F-082 (KI-Assistenz), gaps A7, A8, A9, A10, A11 (v1) and A17, A18,
  A19 (v2), A20 (v3) of OBS-0121; hand test 220 findings 2a, 2b, 3 (v4).

## Purpose
A person wants to work with the coding agent of their choice inside Ferris IDEA: pick it, start
it, give it a task, see what it does, decide every edit and every command it asks for while seeing
the command or the diff, see which files the turn changed and undo the turn. Until now the agent
host of SPEC-0348 was reachable only over MCP, and an approval needed a window question that no
window could show, so a hosted agent could never change anything (OBS-0121 F4).

## Behaviour

### Where
1. The AI Chat tool window has two tabs in its header, **Chat** (SPEC-0138, as before) and
   **Agents**. The Agents tab belongs to the window's workspace and uses the agent host the
   window's in-process MCP server uses (one host per workspace and process), so an agent started
   over MCP is seen in the window and the other way round. [SPEC-0348 behaviour 31]

### Choosing and starting an agent (A11)
2. The tab lists the agents of `agent-host.toml` in the user's settings folder (SPEC-0348
   behaviour 11) by name, with a **Start** button each. A configuration problem is shown in
   words, and nothing can be started then. [SPEC-0348]
3. Below, **Found on this computer** lists ACP programs that are installed but not configured:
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
5. Each hosted agent has a row with its name, its id and its state in words — Working, Needs
   approval, Needs input, Idle, Done, Failed, Unknown — and **Stop** while it runs. Clicking a row
   selects it; a newly started agent is selected. [ADR-0023 rule 9, OBS-0121 R9]
6. The selected agent's output is shown oldest first: prompts, messages, thoughts (dimmed), tool
   calls, plans, permission requests and answers, refusals, stderr (dimmed), host notes and
   changes, each with its kind; agent text is shown as text, never as markup or links, with
   secrets masked (SPEC-0313 behaviour 6). The view follows the newest entry. [SPEC-0348
   behaviour 17]
7. A prompt field under the output sends with Enter (Shift+Enter: new line) or **Send**, only while
   the agent waits for input or is idle; otherwise the field says why. [SPEC-0348 behaviour 6]

### Approving (A8, A9)
8. Each waiting permission request of the selected agent is a card above the prompt field: its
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
10. The tool window's tab title shows the number of agents that need the person (approval or
    input) in parentheses, e.g. "Agents (1)". [OBS-0121 R7]

### What a turn changed (A10)
11. After each turn the output holds the host's summary; under the output, for the newest kept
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
16. The session gets a row in the list of hosted agents: the title (the first line of the first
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
20. The output of a terminal session lists its prompts (secrets masked), the reported mode
    changes, the notifications, the ends of turns with Claude Code's last answer of the turn when its hook hands it over (`last_assistant_message`); the rest of the conversation stays in the
    terminal. The prompt field of the tab does not send to a terminal agent; it says "Type in
    Claude Code's terminal". [GEN]
21. The tab title's count (behaviour 10) includes terminal sessions that need the person.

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

### The tab's layout (v4, hand test 220, IMP-0589)
26. The tab has three parts, top to bottom; behaviours 2, 3, 5, 8, 13, 16 and 25 keep their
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
27. **Needs you:** while the selected agent needs the person, a block framed in the focus colour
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
28. **Going there:** a click on the badge of an agent that needs the person, and Enter on a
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
    is shortened to its beginning. Whatever was replaced or shortened has a **Details** button
    that shows the whole text, masked as all agent text (behaviour 6), and hides it again.
    [IMP-0589]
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
31. The Mode button of an agent names a mode without questions with "(no questions)" in the
    warning colour; its accessible value says the same. [IMP-0590]

### Closing and quitting while an agent works (v2, A19, IMP-0551)
22. A hosted agent that is Working or Needs approval, and a terminal session that is Working or
    Needs approval, counts as running work of its project window: closing the window, closing
    projects and quitting ask first and name it, e.g. `demo: agent "Claude Code: add a test"
    (working)`, also while an answer is being written (the reference asks only while a background
    command runs). Choosing to close ends the hosted agents and the terminal sessions with the
    window; nothing is cut off without that question. [SPEC-0261 v6, SPEC-0094 v3, OBS-0121 R22]

### The Claude ACP adapter and the Claude plan (v2)
23. Under Found on this computer, and in the configured list, the Claude Code ACP adapter is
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

- **AK-12** v4: given one configured agent, found programs and no agent, the Add or start an
  agent area is open with Start and Add; after Start the list has one row with its badge, the area
  is closed and the card is below the list; a click on the area's header opens it again
  (behaviour 26; `agents_window::the_tab_lists_agents_above_one_card_and_hides_the_start_area`).
- **AK-13** v4: given an agent waiting for a sign-in while another agent is selected, its badge is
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
  in words with Details instead of raw JSON (behaviours 27–29; IMP-0589).
- **D11** v4: an agent's own default may be a mode without questions (Codex began in "Full
  Access", hand test 220). Here a new session starts in the agent's mode that asks, and a mode
  without questions is only the person's explicit choice (behaviours 30, 31; IMP-0590; D1).
