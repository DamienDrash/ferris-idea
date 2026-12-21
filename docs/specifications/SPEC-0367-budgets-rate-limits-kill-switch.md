# SPEC-0367: Budgets, rate limits and the emergency stop of every agent

- **Version:** 2 · **Date:** 2026-12-16 (v2: session budgets, the split on delegation, the
  person's rate limit and the overview, behaviours 10–15 made exact, AK-5–AK-8, D3–D5; v1: the
  emergency stop and the rate limit of ROADMAP M12.6, behaviours 1–9, AK-1–AK-4)
- **Sources:** `GEN` (kill switches that hold until a person lifts them and fail closed; rate
  limiting with a sliding window per client; budgets split when work is delegated); ADR-0014 rules 5
  and 7 (bounded delegation with cost budgets split on delegation; one security model with budgets,
  rate limits and an emergency stop), ADR-0023 rule 12 (security first), ADR-0007 (no telemetry:
  every record stays on the machine), ADR-0008 (an MCP tool per feature), SPEC-0053 (agent rights,
  the effect table, the agent log), SPEC-0348 (the agent host and its budgets), SPEC-0349 (agents
  conducting agents, `max_per_conductor`, `max_depth`), SPEC-0319 behaviour 37 (the emergency stop
  of the UI driver). No observation of the reference: the reference has no agents of its own to
  stop or limit.
- **Feature matrix rows:** none (ROADMAP M12.6, AI-native phase after GO-5 of 2026-11-24).

## Purpose
Agents work with the person's rights, and they work fast. The person needs one switch that stops
all of them at once and keeps them stopped until the person says otherwise, and limits that hold
whatever an agent tries: on how quickly a client may change things, and on what a session and its
delegates may spend. Ferris IDEA already caps the money agents report (SPEC-0348 behaviours 54,
62–68) and how many agents run and how deep they delegate (SPEC-0348 behaviour 12, SPEC-0349). This
spec adds the emergency stop, the rate limit, the budgets beyond money, the split on delegation,
and one place that shows them all.

## Behaviour

### The emergency stop
1. **The stop.** The person's emergency stop is the file `agents-stopped.json` in the settings
   folder beside the grant file, owner-only (0600 on Unix), with the time it was set and where. It
   holds for every project and every agent of the machine's user, across a restart of Ferris IDEA,
   until the person lifts it. A missing file is no stop; a file that cannot be read or parsed is a
   stop, and the refusal names the file. [GEN, rule 12]
2. **Agents stop.** Every agent host follows the file: within half a second of the stop it tells
   each running agent's transcript "The person stopped all agents; this session was stopped." and
   stops it as Stop does; while the stop holds, no agent starts — by the person, an MCP caller or a
   scheduled run — and none takes a prompt. Each refusal starts with `emergency_stop:`.
   [ADR-0014 rule 7]
3. **Changes are refused.** While the stop holds, the MCP server refuses every call that would
   change something — its row in the effect table names a change and the call is no dry run —
   before the tool runs, with "refused: emergency_stop: …" saying when the person stopped the
   agents and how to resume them. Reading and dry runs still answer. Tools that only stop something
   (`agent_host_stop`, `ui_driver_stop`) are never refused. The call's line in the agent log says
   `refused` (SPEC-0053 v7 behaviour 11). [ADR-0008, rule 12]
4. **Only the person.** The person sets the stop with **Tools › Stop All Agents** and lifts it with
   **Tools › Resume Agents**; both are in Search Everywhere. No MCP tool, agent, imported file or
   project file sets or lifts it. The status bar says what happened, or why the file could not be
   changed. [ADR-0031, rule 12]
5. **Logged.** Every set and lift is a line of `agents-stop-log.jsonl` beside the grant file
   (0600): time, `stop` or `resume`, and where. Lifting a stop that is not set writes nothing.
6. The emergency stop of the UI driver (SPEC-0319 behaviour 37) stays as it is: it ends a window
   automation; this stop holds for agents until lifted.

### The rate limit
7. **Per client.** Each MCP client, by the name it gives, may make at most 120 calls that change
   something (behaviour 3's sense) in any 60 seconds, counted per server process. Reading, dry runs
   and the tools that only stop neither count nor are limited. [GEN, ADR-0014 rule 7]
8. **Refusal.** A call over the limit is refused before it runs with "refused: rate_limit: `<client>`
   made 120 calls that change something in the last 60 s; try again in N s"; its line in the agent
   log says `refused`. Other clients are not affected.
9. A server embedded in another program or a test may fix another limit; otherwise the person's
   own limit per client applies (behaviour 14).

### Budgets beyond money and their split
10. **Session budgets.** `agent-host.toml` `[budget]` may also cap each hosted agent session:
    `session_calls` (tool calls, 1 to 1 000 000), `session_files` (files written, 1 to 1 000 000)
    and `session_seconds` (running time, 1 s to a week). The host counts what the agent reports
    over ACP: each tool call once by its id, each file once by the target of a completed edit,
    deletion or move, and the time since the session opened (D3). Use is counted when a call or
    file is added and checked at least once a second while the agent reports anything, and
    before every prompt. A session at a cap: its running turn ends as Stop ends it (waiting
    permission requests cancelled, `session/cancel`), it takes no further prompt, and permission
    requests it still sends are cancelled; the refusal is a `budget` line of the agent log with
    `refused` `call` or `prompt`, as the money caps' are (SPEC-0348 behaviour 64). Use that
    cannot be counted or read counts as the cap reached. A cap is the person's: no agent or tool
    raises it. [ADR-0014 rule 5]
11. **Split on delegation.** With `per_conductor_micros` and `share_percent` (1 to 100) set, each
    agent a conductor starts through MCP (SPEC-0349) gets as its share that percentage of the
    conductor's **unallocated** budget: its cap minus what its agents spent minus what its
    running delegates still hold of their shares (at least one millionth). The delegate's use
    counts against its share and the conductor's budget; a delegate past its share takes no
    prompt. A start while nothing is unallocated is refused and logged with the conductor as
    `caller`. A delegate that ends gives back what it did not spend. The shares of all running
    delegates therefore never exceed the conductor's remainder. [ADR-0014 rule 5]
12. **Kept.** Session use (per agent and ACP session id, the newest 500) and the shares are kept in
    the sums file of SPEC-0348 behaviour 66, under its lock, so they hold across a restart and
    across processes: a session resumed by a new host is still at its cap.

### One place for the person
13. **The overview.** Settings › Tools › AI Assistant › Agents shows, read only: the emergency stop
    (not set, or since when, and how to lift it), the rate limit per MCP client, the session
    budgets, each delegate's share with what it spent, the newest five sessions' use, and the
    money budget of SPEC-0348 behaviour 67. Which clients are near the rate limit is counted by
    the server they call, so `agent_limits` shows it (D4).
14. **The person's rate limit.** `[control] changes_per_minute` (1 to 10 000) of `agent-host.toml`
    sets the limit per MCP client of behaviour 7; unset, or a file with a problem, keeps 120. It
    is read at each call that changes something, so a change applies at once. The person sets it
    and the session budgets in that file (Edit Agent Configuration); Settings shows them (D5).
15. **MCP.** `agent_limits` answers what behaviour 13 shows and the clients with at least four
    fifths of their limit used in the last minute (`clients_near_limit`); it needs no right,
    changes nothing, and answers while the stop holds. [ADR-0008]

## Acceptance criteria
- **AK-1** Given no stop, then nothing is refused; when the person sets it, then the file and its
  log are 0600, the refusal names the time, lifting removes it and is logged, lifting again writes
  nothing, and a broken file counts as a stop
  (`agent_stop::tests::the_stop_is_kept_logged_and_fails_closed`) (behaviours 1, 5).
- **AK-2** Given a running agent and a host that follows the stop, when the person sets it, then a
  prompt is refused with `emergency_stop:`, the agent ends without any call with the transcript
  line of behaviour 2, a start is refused; once lifted, an agent starts again
  (`agent_host::stop_tests::the_emergency_stop_stops_running_agents_and_refuses_new_ones`)
  (behaviour 2).
- **AK-3** Given an MCP client with the `write` right and the stop set, then `create_file` with
  `dry_run: false` is refused with "refused: emergency_stop:", nothing is written and the log line
  says `refused`, a dry run and reading still answer; once lifted, the file is created
  (`it::emergency_stop::the_emergency_stop_refuses_changes_until_the_person_lifts_it` in
  `crates/mcp`) (behaviour 3).
- **AK-4** Given a limit of two changing calls per minute, then two calls pass, a dry run passes
  without counting, the third change is refused with "refused: rate_limit:" and logged `refused`,
  and nothing is written (`it::emergency_stop::a_client_over_its_limit_of_changes_is_refused`);
  the window slides and counts per client (`control::tests::the_limit_counts_per_client_in_a_sliding_window`)
  (behaviours 7, 8).

- **AK-5 (v2)** Given `session_calls = 2`, when the agent reports two tool calls in a turn, then
  the turn ends, the next prompt is refused with "2 of 2 tool calls", a `budget` line with
  `refused` `call` is logged and the kept use shows 2 calls and 2 files; a new host picking up the
  same session refuses its prompt; with `session_seconds = 1` a prompt after a second is refused
  (`agent_host::budget::tests::session_budgets_end_the_turn_refuse_prompts_and_are_kept`)
  (behaviours 10, 12).
- **AK-6 (v2)** Given `per_conductor_micros = 10000` and `share_percent = 50`, then two delegates
  get 5000 and 2500, the first takes no prompt once it spent 9000, a third start is refused as
  "held in full as shares" and logged with the caller, and after the second ends a new delegate
  gets 500 (`agent_host::budget::tests::delegates_get_shares_of_their_conductors_budget`)
  (behaviours 11, 12).
- **AK-7 (v2)** The overview shows the stop with its time, the person's rate limit, the clients
  near it and the budget, and a file with a problem keeps 120
  (`agent_limits::tests::the_overview_shows_every_limit`); Settings › AI › Agents shows the stop,
  the rate limit and the session budget read only
  (`settings_agents_section_shows_the_budget_across_agents` in `crates/workbench`) (behaviour 13).
- **AK-8 (v2)** Given `changes_per_minute = 1`, then the second change of a client is refused, and
  `agent_limits` answers while the stop holds with the stop, the limit, the client near it and the
  session budget (`it::emergency_stop::the_persons_limit_holds_and_agent_limits_shows_every_limit`;
  `control::tests::the_limit_counts_per_client_in_a_sliding_window`) (behaviours 14, 15).

## Out of scope
- A stop per project or per agent: Stop in the Agents tab and `agent_host_stop` stop one agent.
- Limits on reading: reading changes nothing; its cost is in the money budgets.
- Telling a remote relay or another machine's Ferris IDEA: the stop holds for this machine's user.

## Known deviations from common tools
- **D1** A stop file that cannot be read counts as a stop, instead of being ignored (behaviour 1).
- **D2** No agent and no tool can lift the stop; only the person in the window can (behaviour 4).
- **D3** Session budgets count what the agent reports over ACP. A call the agent does not report
  is not counted; the agent's sandbox (SPEC-0348 v4) bounds what it can do unreported. Running time
  is wall time, idle time included, so a session left open runs out.
- **D4** Settings shows the rate limit but not the clients near it: those counts live in the MCP
  server each client calls, so `agent_limits` of that server shows them.
- **D5** The person edits the limits in `agent-host.toml`, not in fields of Settings: one file,
  outside the workspace, that no tool writes (SPEC-0348 behaviour 11).
- **Hosted agents as conductors** (SPEC-0349 open point 1): until a hosted agent's MCP calls carry
  its hosted id, the conductor of behaviour 11 is the MCP client that started the delegate.
