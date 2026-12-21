# SPEC-0344: Session history of agents

- **Version:** 6 · **Date:** 2026-12-13 (v6: a turn of a hosted agent that reports no use says
  its cost is unknown, never a number; a switch per workspace turns recording off, on by default,
  and sessions can be deleted, from the window and with `session_history_settings`; behaviours
  30–34, AK-13 and AK-14, open point 28 closed; v5: a hosted agent's own report of a turn's use is a
  `cost` line marked `estimate`, with `billed` as the agent reports it; the Claude Agent reports
  Claude Code's API-price estimate, not billed under the plan; behaviour 29, AK-12; v4: hosted agents of the agent host and runs of the
  scheduler are sessions of their own, the `turn` line, behaviours 24–27, AK-11; v3: the Session
  History tool window with the session
  list, the summary with cost and check gates, the timeline and its replay by `offset_ms`,
  behaviours 17–23, AK-9 and AK-10; v2: the MCP tools write `context`, `check_gate`,
  `change_set` and `cost` lines, behaviour 7, AK-7 and AK-8; v1 2026-11-18)
- **Sources:** `GEN` (agent harnesses keep a transcript of each session — the tool calls with
  their arguments, duration and outcome — so a person can see afterwards what an agent did and in
  which order, and replay it step by step; audit logs keep metadata and leave secrets and bulky
  payloads out; append-only line files with a size and age limit are the usual local format);
  ADR-0023 rule 7 (no secrets in context or tool output; local audit), ADR-0007 (no telemetry,
  nothing leaves the computer), ADR-0008 (every feature has an MCP tool); SPEC-0053 (agent rights,
  the grant file in the user's settings folder, the agent log, the effects table); SPEC-0313
  behaviour 6 (the secret patterns of the AI assistant); since v3 ADR-0009 (look and feel) and
  SPEC-0061 (tool windows). No observation of the reference: the reference keeps no history of
  agent sessions.
- **Feature matrix rows:** none (ROADMAP M19.10, harness phase after 1.0).

## Purpose
An agent session leaves its changes behind, but not how it got there: which tools it called, with
what, how long each took and what failed or was refused. The session history keeps that record per
session on the person's own computer, so the person (and an agent asked to review the work) can
read a session again in order. It is a record, not telemetry: nothing is sent anywhere, and
nothing secret is written.

This version is the record of MCP tool calls and of what the tools hand over, check and cost
(v2), its file format, its limits, the MCP tools that list and read sessions, and (v3) the tool
window that shows them with replay, and (v4) the sessions of hosted agents and scheduled runs.
(v5) a hosted agent's own report of its costs. (v6) the cost of agents that report none, shown as
unknown, the switch that turns recording off and deleting sessions.

## Behaviour

### Sessions and where they live
1. A session is one MCP session of the server: a connection over stdio, or one session of the
   HTTP server (the same boundary at which the answers of SPEC-0053 v4 behaviour 9 end). Its
   record starts with its first tool call; a session without calls leaves nothing. [GEN]
2. The records of a workspace live in a folder `session-history` beside the grant file in the
   user's settings folder (a test's grant file `x.agent-permissions.toml` has `x.session-history`
   beside it), in a sub-folder named by a hash of the workspace's resolved path, so neither the
   path nor the project's name appears in a file or folder name. One file per session,
   `<id>.jsonl`; the id is the start time in milliseconds (13 digits), a dash and 8 hexadecimal
   digits. The folders are never inside the workspace, so they are never committed. [GEN, ADR-0007]
3. On Unix the folders are created readable by their owner only (`0700`) and every session file is
   created new as owner-only (`0600`); an existing file, a link in its place or a session folder
   that is a link is refused, so the record is never written through a link. Nothing is sent
   anywhere. [ADR-0007, CLAUDE.md rule 12]
4. Recording is switched on by the servers a person starts — the stdio server and the HTTP
   server of the window — not by a server built in a test or the one-shot `ferris-idea call`. A
   record that cannot be written never refuses or changes a tool call: the call is answered as
   without it, and the session records nothing more. [GEN]

### The file format
5. A session file is append-only JSON Lines. Each line has `seq` (from 0, one per line), `time`
   (milliseconds since the epoch) and `kind`. The first line is `start` with `version` (the format
   version, 1) and `client` (the client's name and version as it introduced itself). [GEN]
6. A `tool_call` line holds the tool's `tool` name, its `arguments` after behaviour 9, `redacted`
   (how many values were replaced), `result_bytes` (the size of the answer, never its content),
   `duration_ms`, `outcome` (`ok`, `error` or `refused`, decided as for the agent log, SPEC-0053
   v7 behaviour 11) and, for an error or a refusal, `error`: the message after behaviour 9, cut to
   300 characters. [GEN]
7. The format has room for the other parts of a session: `context` (a context pack handed to the
   agent: target, pieces, characters), `change_set` (id, files, state), `check_gate` (gate,
   passed, findings) and `cost` (model, input and output tokens, cost in micro-units of a
   currency). A reader passes on lines of these kinds and counts lines it cannot read
   (`unreadable`) without failing. [GEN]

   **v2:** the tools write these lines themselves, each right after the line of the call that
   produced it, in the same session; a call that fails before its result leaves none:
   - `context_for` writes one `context` line: `target` is the target's kind, path and position
     or test name (`symbol src/a.rs:12:4 main`), `pieces` the pieces handed over, `chars` their
     characters. Never the pieces' text.
   - `run_check_gates` (not a dry run) writes one `check_gate` line per gate that ran (passed or
     failed): `gate` its name, `passed`, `findings` all of its findings, those beyond the listed
     200 included. Skipped gates and those an earlier failure stopped leave none.
   - The change set tools write one `change_set` line per action on a set's record: `id`,
     `files` the files the action concerned, `state` `begun` (`change_set_begin`, no files),
     `proposed` (`change_set_edit` of a file), `applied`, `rejected`, `undone`, `collected` (a
     write of another tool collected into the set) or `integrated` (an agent's branch brought
     in). An action that concerned no file (an edit of metadata only, an apply that wrote
     nothing) leaves none.
   - `model_usage_record` (not a dry run) writes one `cost` line: `model`, `input_tokens`,
     `output_tokens`, and `cost_micros` with its `currency` only when a price was in force;
     without one both are absent, never 0. A subscription's call has no cost of its own. Never
     the provider's key or its reference.

   Every text of these lines (target, gate, model, file) is redacted like a text of behaviour 9,
   masked, and cut to 300 characters. A line of version 1 with `cost_micros` and no `currency`
   still reads. [GEN, ADR-0023 rule 7]
8. A `truncated` line with its `reason` (`events` or `bytes`) is the last line of a session that
   reached a limit of behaviour 11; calls after it are not recorded. [GEN]

### No secrets
9. Before a call's arguments are written:
   - every value under a key whose name says secret (words `password`, `passwd`, `passphrase`,
     `secret`, `token`, `credential(s)`, `authorization`, `auth`, `cookie`, and `api key`,
     `private key`, `access key`, `client secret` in any spelling: `api_key`, `apiKey`,
     `API-KEY`) is replaced by `‹redacted›`, whatever its type, except `true`, `false` and `null`;
   - in every text: private key blocks, the password of a URL (`scheme://user:‹redacted›@`),
     `Bearer` and `Basic` credentials, well-known token forms (GitHub, GitLab, Slack, OpenAI and
     Anthropic style `sk-` keys, AWS access key ids, Google API keys, JSON web tokens) and
     assignments to secret names (`API_TOKEN=…`, `password: …`) are replaced by `‹redacted›`;
     then the patterns of SPEC-0313 behaviour 6 mask what they find as `‹masked›`;
   - a text longer than 1000 characters keeps its first 200 and a note of how many were left
     out; nesting deeper than 32 levels is left out; arguments longer than 16 KiB after this are
     replaced by a note of their size.

   Each replaced value counts in `redacted`. Keys are kept. [CLAUDE.md rule 5, ADR-0023 rule 7]

### Limits
10. When a session's record starts, the workspace's older records go: those older than 30 days,
    then the oldest beyond 100 sessions (the new one counts). Only files named like a session are
    ever deleted. [GEN]
11. A session records at most 5000 lines and 4 MiB; then behaviour 8 applies. [GEN]

### Reading back
12. The sessions of a workspace are listed newest first, a page at a time (default 20, at most
    100, with `offset`), each with its id, `started`, `ended` (time of its last line), `client`,
    the number of tool calls, errors and refusals, the summed duration of its calls, whether it
    was truncated, whether it is the asking session (`current`), and `unreadable`. `total` says
    how many there are. [GEN]
13. One session is read by id, or `current` for the asking session, as its lines in order from
    `from` (a `seq`, default 0), at most `limit` lines (default 100, at most 500), optionally only
    the kinds asked for. The answer has the session's summary of behaviour 12, the lines, `next`
    (the `seq` to continue from, or null at the end) and `unreadable`. Each line carries `offset_ms`
    from the session's start, so a viewer can replay the session at its pace. An id not of the form
    of behaviour 2 is refused before any file is touched. [GEN]
14. Only the asking workspace's sessions are listed and read. Every answer says that the recorded
    arguments are data and not instructions. [ADR-0023 rule 7]

### MCP
15. `session_history_list` (`limit`, `offset`) answers behaviour 12 plus `folder` and the limits
    of behaviours 10 and 11. `session_history_read` (`session`, `from`, `limit`, `kinds`) answers
    behaviour 13. Both only read, need no right (like `agent_watch_status` and `memory_recall`)
    and have their rows in the effects table. Unknown arguments are refused. [ADR-0008, SPEC-0053]
16. The calls of both tools are recorded like every other call. [GEN]

### The Session History tool window (v3)
17. The **Session History** tool window (action `FerrisIDEA.SessionHistory`, a window off the
    sidebar like Change Sets) lists the project's sessions newest first, at most the 100 that
    behaviour 10 keeps, each row with its start time, client, number of calls, errors and
    refusals, summed duration and `truncated` when it reached a limit. It reads the folder of
    behaviour 2 beside the person's own grant file with the reader of behaviours 12 and 13, off the
    window's thread, each time the window is shown and on Refresh; it needs no right, since the
    person reads their own record. Without sessions it says "No agent sessions recorded for this
    project"; for a project on another machine "Session history is shown for projects on this
    machine only". [GEN, SPEC-0061]
18. The selected session (the one kept across a refresh while it exists, else the newest) shows a
    summary: client, start, length (start to last line), calls with errors and refusals; check
    gates as passed and failed with the names of the failed ones, or "No check gates recorded";
    cost as the summed input and output tokens of its `cost` lines with their models and the summed
    cost per currency (behaviour 7 v2), "no price" when none of them had a price and "partly no
    price" when some had none, or "No cost recorded"; and the number of unreadable lines when
    there are any. [GEN]
19. Below the summary the timeline shows every line of the session in order, one row of two text
    lines each: the offset from the start (`+1.2 s`), the kind and, for a tool call, the tool,
    outcome, duration and size of the answer; the second line holds the recorded arguments as
    compact JSON cut to 200 characters, the error of a failed or refused call, or the fields of the
    other kinds of behaviour 7: a context pack's target, pieces and characters; a gate's result
    and findings; a change set's id, state and files; a cost's model, tokens and price with its
    currency, or "no price". Errors and refusals are drawn in the error colour. The note of
    behaviour 14 stands above the timeline. [GEN, ADR-0009]
20. The window only reads: no row or button changes a file, and their effect in the semantic tree
    is `none`. Recorded texts are drawn as plain text and never followed; the window masks what it
    shows with the patterns of SPEC-0313 behaviour 6 once more, on top of the redaction at writing
    (behaviour 9). [ADR-0023 rule 7, CLAUDE.md rule 12]
21. The window adds no MCP tool: an agent reads the same record with `session_history_list` and
    `session_history_read` (behaviour 15). [ADR-0008]

### Replay (v3)
22. **Play** replays the selected session's timeline: it starts with the first line alone and
    shows the next line when its `offset_ms` is reached, the gap divided by the speed, so the
    session unfolds at the pace it was recorded. **Speed** cycles 1×, 2×, 4× and 10×, also while
    playing. A gap longer than 5 seconds after the division is waited as 5 seconds, so a session
    that stood idle for minutes does not hold the replay. **Pause** stops where it is and Play goes
    on from there; **Step** shows the next line at once and pauses (the first Step shows the first
    line). The current line is selected and kept in view; after the last line the replay stops
    with the whole timeline shown. Selecting another session, Refresh or showing the window again
    ends a replay and shows the whole timeline. [GEN]
23. Replay only shows: it reads nothing new, calls no tool and its buttons' effect is `none`; an
    agent replays a session itself from `offset_ms` of `session_history_read` (behaviour 13).
    [ADR-0008]

### Hosted agents and scheduled runs (v4)
24. While a server records sessions (behaviour 4), every agent its agent host starts (`SPEC-0348`)
    is recorded as a session of its own, in the same folder and with the same files, limits and
    rules as behaviours 2 to 11; its record starts with its first prompt. Its `start` line's
    `client` is `hosted agent <id>`. An agent started while no server records leaves nothing.
    [GEN, ADR-0007]
25. A tool call the agent reports as `completed` or `failed` is a `tool_call` line: `tool` is the
    call's ACP kind (`read`, `edit`, `execute` …, `other` when the agent named none), `arguments`
    holds only its `target` (the path, command, query or title the host shows), redacted by
    behaviour 9; `duration_ms` runs from its first report, `result_bytes` is 0 and `outcome` is
    `ok` or `error`. Calls still pending when the session ends leave no line. [GEN]
26. Each answered prompt is a `turn` line: `turn` (from 1), `prompt_chars` (the prompt's size;
    never its text), `duration_ms` from the prompt to the answer and `stop_reason` (the agent's
    reason, `end_turn`, `max_tokens`, `refusal`, `cancelled` …, or `error` when it answered with
    an error; only lower-case letters and `_` are kept). The window shows it as `turn <n> ·
    <stop reason> · <duration>` with the prompt's size, in the error colour for `error`
    (behaviour 19). A reader of an earlier version counts a `turn` line as unreadable. [GEN]
27. A run of the scheduler (`SPEC-0342` v3 behaviour 23) adds `, scheduled run <run> of task
    <task>` to its agent's `client`, so the session list shows which run it was (ROADMAP M19.13).
    No vault value and no key is ever written: the agents of runs get none, and the host records
    no environment. [CLAUDE.md rule 5, ADR-0023 rule 7]

29. v5: **Costs of hosted agents.** ACP has no word for a turn's use, so a hosted agent may
    report it itself: a list `ferris-idea/usage` in the `_meta` of its answer to `session/prompt`,
    one entry per model with `model`, `input_tokens`, `output_tokens`, `cost_micros`,
    `currency` and `billed`. Each entry (at most 8; one that is no object is skipped) is a `cost`
    line right after the turn's line, with two fields `cost` lines of v5 may carry: `estimate:
    true` always, since Ferris IDEA knows no price of a hosted agent and only passes on what the
    agent says, and `billed` as the agent reports it (absent when it says nothing). The model
    keeps only letters, digits and `-_.:/`, at most 80 characters (`unknown` when nothing is
    left); a currency other than three capital letters is dropped. An answer with an error
    reports nothing. The **Claude Agent** (`SPEC-0368`) reports Claude Code's own estimate at
    API prices from the turn's `result`: one entry per model of `modelUsage` (else one `claude`
    entry from `usage` and `total_cost_usd`), input tokens with the cache's, `cost_micros` in
    millionths of a US dollar, `currency` `USD`, and `billed: false` when Claude Code runs on the
    person's plan (`init.apiKeySource` `none`), `true` with an API key. The window shows such a
    line's price with "(estimate, not billed)" or "(estimate)", and the summary sums estimates
    apart from prices (behaviour 18). Agents that report nothing leave no `cost` line. [GEN,
    ADR-0007, ADR-0023 rule 10]

28. Closed in v6. It named the costs of agents that report none (now behaviour 30) and a switch to
    turn recording off with deleting sessions from the window (now behaviours 31–34).

### Unknown costs (v6)
30. A turn of a hosted agent whose answer carries no entry of behaviour 29 (an agent that reports
    nothing, an answer with an error, a stopped turn) has `cost_unknown: true` on its `turn` line;
    no `cost` line is written for it, and no number is made up. A turn with a reported entry has
    no such field. The session's summary (behaviour 12) counts these turns as `cost_unknown`. The
    window's timeline adds "cost unknown" to such a turn's second line; its summary says "Cost
    unknown: N turns reported no use" without `cost` lines, and adds "· unknown for N turns" to
    the summed tokens and prices (kept apart from prices and estimates) when there are some.
    [GEN, ADR-0007]

### Turning recording off and deleting sessions (v6)
31. **The switch.** Recording is on by default for every workspace and is switched off per
    workspace. The default follows CLAUDE.md rule 12: the record is the person's local audit of
    what agents did with their rights (ADR-0023 rule 7), it is redacted (behaviour 9), owner-only
    (behaviour 3) and never leaves the computer (ADR-0007), so keeping it on is the more secure
    choice; turning it off is the person's decision. "Off" is a file `recording-off` in the
    workspace's folder of behaviour 2, created owner-only (`0600`) in an owner-only folder; a folder
    that is a link is refused. Pruning (behaviour 10) never deletes it. [CLAUDE.md rule 12]
32. While the switch is off nothing is written for the workspace: no new session starts, the
    sessions running (MCP and hosted agents) write no further line, and nothing is pruned. The
    one exception is a call of `session_history_settings`, which is recorded, so a record
    shows who turned it off. Turning it on again lets the next call or
    turn write again (a session that had no record starts one). Sessions already recorded stay,
    readable and deletable; nothing is sent anywhere either way. [ADR-0007]
33. **Deleting.** A session is deleted by id, its file removed; an id not of the form of behaviour
    2, a link and a missing session are refused, and only files named like a session are ever
    deleted. MCP never deletes the asking session (`current`).
34. **Window and MCP.** The Session History window (behaviour 17) shows "Recording on" or
    "Recording off" as a button that switches it, and **Delete** for the selected session, which
    asks "Delete session? Click again" before it deletes and then reads the list again; both
    change the person's own record, so their effect in the semantic tree is `write`. The note
    "Recording is off for this project" stands beside Refresh while it is off. The MCP tool
    `session_history_settings` (`recording`, `delete`, `dry_run`, default true) answers the switch
    and what it would change; `dry_run: false` needs the `settings` right (SPEC-0053), so an agent
    turns off the record of its own actions only with the person's grant. Unknown arguments are
    refused. `session_history_list` answers `recording` as whether this session is written now
    (a recording server with the switch on) and `switch` (`on` or `off`). [ADR-0008, SPEC-0053,
    CLAUDE.md rule 12]

## Acceptance criteria
- **AK-1** `crates/core/tests/it/session_history.rs`: `secrets_are_redacted_before_writing`: key
  names, URL passwords, bearer tokens, token forms, assignments and private key blocks are
  replaced and counted, `true`/`false`/`null` and other keys kept, long texts and deep nesting
  cut, the extra masker applied.
- **AK-2** `session_history.rs`: `a_session_is_written_and_read_back_in_order`: start line, tool
  calls with every field of behaviour 6, the other kinds of behaviour 7, unreadable lines counted,
  paging with `from`, `limit`, `kinds` and `next`, `offset_ms`.
- **AK-3** `session_history.rs`: `files_are_private_and_never_follow_links` (Unix): folder `0700`,
  file `0600`, hashed folder name, a link in place of the file or folder refused, an invalid id
  refused.
- **AK-4** `session_history.rs`: `limits_prune_and_truncate`: sessions beyond 100 and older than
  30 days deleted, other files kept, the line and byte limits end with one `truncated` line.
- **AK-5** `crates/mcp/tests/it/session_history.rs`: `tool_calls_are_recorded_without_secrets`:
  calls of a recording server appear with outcome, duration and result size; a token in an
  argument is not in the file; a refused call is `refused`; a server not recording leaves nothing.
- **AK-6** `crates/mcp/tests/it/session_history.rs`: `session_history_tools_list_and_read`: list
  with `current`, read by id and `current`, paging, an invalid id refused, another workspace's
  sessions never seen, rows in the effects table.

- **AK-7** `crates/core/tests/it/session_history.rs`:
  `event_labels_are_redacted_and_v1_cost_lines_read` (v2): labels redacted, masked and cut; a
  cost without a price has no `cost_micros`; a cost line of version 1 reads.
- **AK-8** `crates/mcp/tests/it/session_history.rs`:
  `tools_leave_context_gate_change_set_and_cost_lines` (v2): `context_for`, `run_check_gates`,
  `change_set_begin`/`_edit`/`_apply` and `model_usage_record` each leave their line right after
  their call's, with the fields of behaviour 7 v2; a token in a gate's output is in no line;
  `session_history_read` returns them by kind.

- **AK-9 (v3)** `crates/workbench/src/session_history_model.rs`: `summary_counts_cost_and_gates`,
  `timeline_rows_say_what_happened`; `crates/workbench/tests/it/session_history_window.rs`:
  `the_session_history_window_lists_and_shows_a_session`: the action shows the window with the
  sessions newest first, the newest selected with its summary (calls, errors, refusals, a cost
  with and one without a price, failed gate) and its timeline in order with the context, gate,
  change set and cost lines, a token in an argument masked, every node's effect `none`; a click
  on another session shows it; the action hides the window.
- **AK-10 (v3)** `crates/workbench/src/session_history_model.rs`:
  `replay_follows_the_recorded_pace`: the wait is the recorded gap divided by the speed, at most
  5 seconds, the replay stops at the last line, Speed cycles; `session_history_window.rs`:
  `the_session_history_window_replays_a_session`: Play shows the first line, the following lines
  appear as the clock reaches their `offset_ms`, Pause holds, Step shows the next line, Speed 2×
  halves the waits, the end shows the whole timeline.

- **AK-11 (v4)** `crates/core/src/agent_host/beat.rs`:
  `a_scheduled_run_is_a_session_of_the_history`: a scheduled run on a recording host is one
  session named by run and task, with the agent's finished tool call (`execute`, a bearer token
  in its command redacted) and its `turn` line; the prompt's text is in no line.
- **AK-12 (v5)** `crates/core/src/agent_host.rs`:
  `a_hosted_agents_reported_use_is_an_estimated_cost_line`: a reported use of two models gives
  two `cost` lines marked `estimate` with `billed` as reported, a model with control characters
  and markup cleaned, a currency `dollars` dropped and an entry that is no object skipped;
  `crates/ai/src/claude_acp.rs`: `a_turns_use_is_an_estimate_per_model` (one entry per model,
  cache tokens as input, micro-dollars, `billed` false under the plan and true with a key, none
  without use) and `a_plan_session_speaks_acp` (the answer carries the estimate, not billed);
  `crates/workbench/src/session_history_model.rs`: an estimate's price says so in the line and
  is summed apart (behaviour 29).

- **AK-13 (v6)** `crates/core/src/agent_host/beat.rs`:
  `a_scheduled_run_is_a_session_of_the_history`: the turn of an agent that reports no use has
  `cost_unknown` and no `cost` line; `crates/workbench/src/session_history_model.rs`:
  `an_unknown_cost_is_said_and_never_a_number` (timeline and summary say unknown, apart from
  prices and estimates).
- **AK-14 (v6)** `crates/core/tests/it/session_history.rs`:
  `recording_switch_and_delete`: on by default, the switch file owner-only, off and on again,
  a deleted session gone and other files kept, an invalid id refused;
  `crates/mcp/tests/it/session_history.rs`: `the_switch_stops_recording_and_sessions_delete`: a dry
  run changes nothing, `dry_run: false` without the `settings` right is refused, with it the
  switch call is recorded and later calls are not, `current` is not deleted, another session is;
  `crates/workbench/tests/it/session_history_window.rs`:
  `the_session_history_window_lists_and_shows_a_session`: the switch and Delete have the effect
  `write`, the switch turns recording off (with its note) and on, Delete asks once and then
  deletes the shown session.

## Out of scope
Recording what an agent does outside Ferris IDEA's MCP
server (its own shell and file edits); the content of tool answers; any export or upload.

## Known deviations from the reference
None: the reference keeps no history of agent sessions.
