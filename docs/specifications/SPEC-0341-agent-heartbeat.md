# SPEC-0341: Heartbeat for agents (watchdog)

- **Version:** 4 · **Date:** 2026-12-09 (v4 2026-12-09, v3.1 2026-12-09, v3 2026-12-09, v2
  2026-12-04, v1 2026-11-17)
- **Changes in v4:** a dead agent's session is resumed through ACP `session/load` when the agent
  advertised `loadSession`: the beat saves resumable sessions (behaviour 24), the host loads one
  under the same hosted id without prompting it (behaviour 25, SPEC-0348 v5.8 behaviour 46),
  saved sessions are resumed after a restart of Ferris IDEA (behaviour 26), a change to or from
  `unknown` no longer sets the attempts back, so an agent that dies after every resume is
  escalated (behaviour 27), and hosted ids continue after the saved ones, so no new agent takes a
  saved session's id (behaviour 28, out of scope's "hosted ids" closed); `agent_watch_status`
  answers `sessions` (behaviour 17); AK-11.
- **Changes in v3.1:** the state is read, changed and written under its own lock; a round's save
  is merged by agent id, so an acknowledgement saved during the round is never lost (behaviour
  21); AK-10.
- **Changes in v3:** the beat runs the watchdog's round before the scheduler's over every agent
  of the agent host, scheduled runs included (behaviour 21, SPEC-0348 open point 5); a hosted
  agent whose process died by itself is seen as gone (behaviour 19); a woken turn is prompted only
  once it is idle (behaviour 20); the stop rule `stop_when_escalated` (behaviours 14, 18, 23);
  `host` of `agent_watch_status` says who runs the rounds (behaviours 17, 22); AK-9.
- **Changes in v2:** the agent host of SPEC-0348 is the watchdog's host, and a beat runs the rounds
  (behaviours 19–22, AK-8); "Hosting agents" and "The timer" leave Out of scope.
- **Sources:** `GEN` (watchdogs and supervisors of long-running processes: progress timeouts,
  restart limits with back-off, escalation to a person instead of restarting forever); ADR-0023
  rule 9 (visible state per agent, "unknown" never idle), rule 7 (safety rules for MCP tools),
  rule 16 (sessions survive restarts, resuming through ACP `session/load` or CLI resume flags);
  ADR-0008 (every feature has an MCP tool); SPEC-0053 (agent rights, the grant file in the user's
  settings folder, the agent log). No observation of the reference: the reference has no agent
  watchdog.
- **Feature matrix rows:** none (ROADMAP M19.12, harness phase after 1.0; owner's order of
  2026-11-17).

## Purpose
An agent that Ferris IDEA hosts can hang (it works but makes no progress), fall asleep (it went idle
while its task is open) or die (its process is gone). A watchdog notices this, wakes the agent with
a prompt the user wrote, or resumes its saved session after the process is gone, and stops after a
few attempts or when the budget is spent and tells the person instead of trying forever. An agent
that waits for an approval or an answer, or whose state Ferris IDEA cannot tell, is never nudged.

This version is the model without a host of its own: Ferris IDEA does not host agents yet (ROADMAP
M11.2, M11.3, M19.5). The watchdog decides over an interface that the agent host of M19.5 provides
(state, progress, process, saved session, waking, resuming, notices); its configuration, its own
state and its MCP tools exist now.

## Behaviour

### What the watchdog sees
1. Per watched agent the host reports an observation: its state (`working`,
   `waiting_for_approval`, `waiting_for_input`, `idle`, `done`, `failed`, `unknown`; ADR-0023 rule
   9), whether its process is `alive`, `gone` or not known, a progress counter that grows with
   every sign of progress (output, tool calls, edits; the host chooses, the watchdog only compares)
   or none, and the money spent so far in cents or none. [ADR-0023, GEN]
2. Progress is a growing counter or a change of state. Time since the last progress is measured
   with the watchdog's clock; nothing reads wall time directly, so the decisions can be tested with
   a fake clock. [GEN]

### Decisions per round
3. The watchdog acts only while it is enabled for the workspace (behaviour 13); off by default.
   One round observes every agent the host lists once, in the order of their ids, and takes at most
   one action per agent. [GEN]
4. `done` and `failed` end the watch of the agent: nothing is done for it until its state changes.
   [GEN]
5. `waiting_for_approval` and `waiting_for_input` need the person: the agent is never woken and
   never resumed in these states, because a wake prompt must not answer an approval or a question
   in the person's place. [ADR-0023 rule 9, GEN]
6. `unknown` never counts as idle or hung: the agent is never woken in it. When the state has been
   `unknown` without progress for `unknown_after` seconds, the person gets one notice; the notice is
   not repeated until the state changes. [ADR-0023 rule 9]
7. A process that is `gone` while the state is neither `done` nor `failed` means the agent died.
   When resuming is on and the host has a saved session for it marked resumable, the watchdog
   resumes that session; otherwise it escalates (behaviour 10). A process whose liveness is not
   known is never taken as gone. [ADR-0023 rule 16, GEN]
8. A `working` agent without progress for `stall_after` seconds is hung, an `idle` one without
   progress for `idle_after` seconds is asleep; both are woken with the wake prompt. After a wake or
   a resume the watchdog waits `grace` seconds before it judges the agent again. [GEN]
9. Before every wake or resume the limits are checked; any one that is reached escalates instead:
   - `max_attempts` wakes and resumes in a row without progress in between;
   - `max_actions` wakes and resumes of the agent in all;
   - the budget: with `budget_cents` set, spending at or above it, or spending the host does not
     report (it cannot be checked, so it counts as reached);
   - no wake prompt configured (only for a wake; resuming needs no prompt).
   Progress (behaviour 2) sets the attempts in a row back to 0; the count of all actions and the
   spending are never set back. [GEN]
10. Escalating marks the agent `escalated` with its reason and sends the person one notice. From
    then on the watchdog takes no action for the agent until the person acknowledges the
    escalation; acknowledging sets the attempts in a row back to 0 and the clock of progress to
    now, but neither the count of all actions nor the budget. So the number of actions per agent
    stays bounded by `max_actions` whatever happens. A failed wake or resume escalates with the
    host's reason. [GEN]

### Security
11. The wake prompt is the text the user wrote in the watchdog's configuration in their own
    settings folder (behaviour 13). It is never taken from an agent's output, from the workspace or
    from an MCP call, and it is the only text the watchdog ever sends to an agent. [ADR-0023 rule
    7, GEN]
12. Resuming never widens an agent's rights: the resumed session gets the rights its saved session
    had, less every right the workspace no longer grants now (the intersection of both). A session
    saved without rights is resumed without rights. [ADR-0023 rule 7, SPEC-0053]
13. Every wake, resume, escalation, notice and acknowledgement writes one line to the agent log
    `.ferris-idea/agent-log.jsonl` (SPEC-0053 behaviour 5) with `time`, `tool` (`agent_watch`),
    `agent`, `action`, `reason` and, as they apply, `attempt`, `actions`, `prompt_chars` (the
    length of the prompt, never its text) and `rights`. A wake or a resume is taken only after its
    line was written: when the log cannot be written, nothing is sent and the agent is escalated.
    [SPEC-0053, ADR-0023 rule 7]

### Configuration and persistence
14. The configuration lives in the user's settings folder beside the grant file of SPEC-0053
    (`agent-watch.toml`), one `[[workspace]]` table per workspace with `path` and the keys
    `enabled` (default false), `wake_prompt` (none), `stall_after` (600), `idle_after` (300),
    `grace` (300), `unknown_after` (900), all in seconds, `max_attempts` (3), `max_actions` (10),
    `budget_cents` (none), `resume` (true) and, v3, `stop_when_escalated` (false; behaviour 23). Paths are compared after resolving links. A file
    inside the workspace is ignored and reported, so a cloned project cannot configure the
    watchdog; unknown keys or values outside the bounds of behaviour 15 make the file a problem and
    leave the watchdog off. [SPEC-0053, GEN]
15. Bounds: every time from 60 to 86 400 seconds, `max_attempts` from 1 to 10, `max_actions` from 1
    to 50, a wake prompt of 1 to 2 000 characters without control characters other than line breaks
    and tabs. [GEN]
16. The watchdog's own state per agent — phase (`watching`, `needs_person`, `unknown`, `woken`,
    `resumed`, `escalated`, `ended`), the last state and progress seen, the time of the last
    progress, the attempts in a row, all actions, the time of the last action, the escalation
    reason and whether the unknown notice was sent — is saved after every round that changed it in
    `agent-watch-state.json` beside the configuration, per workspace, written through a temporary
    file and a rename. It is read back when the watchdog starts, so a restart of Ferris IDEA neither
    forgets an escalation nor sets the limits back. A state file that cannot be read starts empty
    and is reported. [ADR-0023 rule 16, GEN]

### MCP tools
17. `agent_watch_status` (reads, needs no right) answers the configuration of the workspace (with
    `wake_prompt_set` and the prompt's length, not the prompt), the files consulted, their
    problems, the watched agents with their saved state, and `host`, which says that no agent host
    is attached yet until M19.5 provides one. v4: and `sessions`, the saved resumable sessions
    (hosted id, definition, when saved, rights, whether it got Ferris IDEA's tools), without the
    agent's session id, and `sessions_file`. [ADR-0008]
18. `agent_watch_configure` changes the configuration of the workspace: `enabled`, the times, the
    limits, `budget_cents`, `resume`, `stop_when_escalated` (v3), and `acknowledge`, a list of agent ids whose escalation the
    person acknowledges. It has a dry run (`dry_run`, default true) that answers the configuration
    it would write. `dry_run: false` needs the `settings` right (it changes the user's own
    settings, SPEC-0053 v8) and is logged. It never sets the wake prompt: an argument
    `wake_prompt`, like any unknown argument, is refused; the prompt it keeps is the one in the
    file. Values outside the bounds of behaviour 15 are refused with the bound. Unknown agent ids
    in `acknowledge` are refused. [ADR-0008, ADR-0023 rule 7]

### Host and beat (v2)
19. **The agent host is the host.** The watchdog watches the agents hosted by the process that runs
    the beat (behaviour 20), by their hosted ids (SPEC-0348 behaviour 1). An observation is the
    agent's state (the same seven names), its process (`gone` once it ended, else `alive`), its
    progress counter (SPEC-0348 behaviour 9) and its spending: 0 cents for an agent whose sandbox
    lists no hosts — it can reach no paid service (SPEC-0348 v4 behaviour 38) — and not reported
    otherwise, since the host does not count money. v4: the host keeps a resumable session for an
    agent that advertised `loadSession` (behaviour 24); a dead agent without one is escalated
    (behaviour 7). v3: the
    host calls an agent whose process ended by itself with an exit code other than 0 or by a
    signal `failed` (SPEC-0348 behaviour 7), which would end the watch; the watchdog sees it as
    died instead: process `gone`, state `unknown` (what it was doing is not known), so it is
    escalated with one notice. An agent the host or the person stopped, one that ended with exit
    code 0 and one whose protocol failed end the watch as `done` or `failed`. [SPEC-0348]
20. **Waking.** An idle agent gets the wake prompt as its next prompt (SPEC-0348 behaviour 6). A
    hung one is `working` with its turn still open, where a prompt would be refused: the host first
    cancels the turn (`session/cancel`), waits up to 10 seconds for it to end, and then sends the
    wake prompt; a turn that does not end makes the wake fail, and the watchdog escalates with that
    reason (behaviour 10). v3: the wake prompt goes only to an agent that is `idle` then; an agent
    that waits for the person by then, or is in any other state, is not prompted and the wake
    fails (behaviour 5). [GEN, SPEC-0348]
21. **The beat.** One round of the watchdog and one of the scheduler (SPEC-0342 v2) run every 15
    seconds in the process that holds the workspace's beat lock: the file
    `agent-beat-<16 hex digits>.lock` beside the grant file, named by the start of the SHA-256 of
    the resolved workspace path, locked exclusively and held for the life of the process. Another
    process of the same workspace runs no round, so no two watchdogs write the same state and no
    run starts twice. Each round reads the configuration, the state and the grants afresh and saves
    the state when it changed. The beat starts with the agent host of an MCP server (the window's
    and `ferris-idea mcp`) and ends with it. Without a known settings folder there is no beat.
    v3: the watchdog's round runs first and watches every agent the agent host lists, the ones a
    scheduled run started included, so a run sees the woken turn in the same beat. v3.1: every
    write of the state takes the lock file `<state file>.lock` for its read, change and write. A
    round merges its records into the saved ones by agent id: a record saved by someone else since
    the round read it (an acknowledgement of `agent_watch_configure`) is kept, the round's change
    of every other agent is written; `agent_watch_configure` acknowledges on the records it reads
    under that lock. [GEN, ADR-0023 rule 16]
22. **Notices.** A notice of the watchdog (behaviours 6, 10) is recorded in the workspace's
    notifications (SPEC-0061 behaviour 64), an escalation as an error. `agent_watch_status` and
    `schedule_list` answer `host`: whether this process runs the beat, another process holds it,
    or no settings folder is known. v3: in `agent_watch_status` it is an object with `kind` (the
    ACP agent host of the workspace), `rounds` (the sentence of `schedule_list`), `wakes` and
    `never` (what the watchdog does not do). What a round did stays visible in the records of
    `agent_watch_status`, the agent log (behaviour 13) and the notifications. [SPEC-0061, ADR-0008]
23. **Stopping (v3).** With `stop_when_escalated` (default false) an escalated agent whose process
    still runs is stopped through the host (SPEC-0348 behaviour 5) right after its escalation, and
    a line with `action` `stop` is written to the agent log. Stopping only takes something away:
    it is never held back by a log that cannot be written. It never answers a permission request
    in the person's place other than by cancelling it, which the stop does anyway. An agent that
    waits for the person is never escalated by the watchdog and so never stopped by it. [GEN,
    SPEC-0348]

### Resuming through `session/load` (v4)
24. **Saved sessions.** Once a hosted agent's session is open and the agent advertised the ACP
    capability `loadSession` in its answer to `initialize`, the beat saves the session in
    `agent-sessions.json` beside the configuration, per workspace, written through a temporary file
    and a rename: the hosted id, the definition it was started from, the agent's session id, the
    rights (the workspace's grants when it was first saved if the agent got Ferris IDEA's tools,
    else none), its process id and start time, and when it was saved. The file holds no prompt, no
    output and no credential. An agent without the capability has no saved session. An agent that
    the person, the host or the watchdog stopped, one that ended with exit code 0 and one whose
    protocol failed has ended its session, and its entry is removed; one that died (behaviour 19)
    keeps it, and so does one whose process ended with Ferris IDEA's. At most 32 sessions are kept
    per workspace, the oldest dropped. [ADR-0023 rule 16, GEN]
25. **Resuming.** When a resume is due (behaviour 7), the host starts the definition the saved
    session names, read afresh from `agent-host.toml`, as a manual start does (its sandbox, the
    cleaned environment, no vault values) under the same hosted id, and after `initialize` sends
    `session/load` with the saved session id, the workspace and its MCP servers instead of
    `session/new` (SPEC-0348 v5.8 behaviour 46). The project's shared rules and skills are not
    passed again: the session had them. Ferris IDEA's tools go to it only when its definition
    still gives them and the rights of behaviour 12 equal the workspace's grants now, because the
    IDE's MCP server applies the workspace's grants and a narrower set would be widened; otherwise
    it is resumed without them. The resume fails, and the watchdog escalates with the reason
    (behaviour 10), when the definition is gone, `max_agents` agents run already, the sandbox
    cannot be applied, the agent no longer advertises `loadSession` or answers `session/load`
    with an error. Neither the handshake nor the history the agent replays while it loads counts
    as progress. A resumed agent is `waiting_for_input` ("resumed its saved session; waits for your
    next prompt"), which notifies the person; the watchdog never prompts it (behaviour 5), so the
    person decides whether its task goes on. [ADR-0023 rules 7, 9, 16]
26. **After a restart.** Saved sessions whose agents this host does not host are watched too:
    process `gone`, state `unknown`, no progress, spending not reported. So after a restart of
    Ferris IDEA or of `ferris-idea mcp` the beat resumes them (behaviour 7) within the limits of
    behaviour 9; their records, an escalation and the counts included, carry over (behaviour 16).
    [ADR-0023 rule 16]
27. **Bounded resuming.** A change of state to or from `unknown` is no progress for the attempts in
    a row (behaviour 9); it still restarts the clock of the unknown notice (behaviour 6). So an
    agent that dies again after every resume is escalated after `max_attempts` resumes, and
    `max_actions` bounds it as before. [GEN]
28. **Hosted ids across processes.** Each round the beat continues the host's numbering after the
    highest number among the ids (`<definition>-<n>`) of the workspace's saved sessions and saved
    records, so a newly started agent never takes the id of a saved session or of an earlier
    process's record. A saved session applies to a hosted agent of its id only when the process id
    and the start time match, or the agent is its resume; an agent of the same id started before
    the beat continued the numbering is never resumed onto that session. [GEN]

## Acceptance criteria
- **AK-1** Given a fake host and a fake clock, when a working agent makes no progress for
  `stall_after` and an idle one for `idle_after`, then each is woken once with the configured
  prompt, judged again only after `grace`, and progress sets its attempts back (behaviours 2, 3, 8).
- **AK-2** Given agents that wait for approval, wait for input, are `unknown`, `done` or `failed`,
  when any time passes, then none is woken; an `unknown` one gets exactly one notice after
  `unknown_after` (behaviours 4, 5, 6).
- **AK-3** Given an agent whose process is gone, when it has a resumable saved session, then it is
  resumed with the intersection of its saved rights and the workspace's current grants; without a
  session, with resuming off or when the resume fails, it is escalated; an unknown liveness is
  never taken as gone (behaviours 7, 12).
- **AK-4** Given an agent that never makes progress, when rounds go on, then after `max_attempts`
  actions it is escalated with one notice and nothing more is sent; after acknowledging, the
  attempts start again but `max_actions` and the budget still stop it; a budget reached, spending
  not reported with a budget set, and a missing wake prompt escalate instead of waking (behaviours
  9, 10).
- **AK-5** Given a log that cannot be written, when a wake is due, then nothing is sent; every
  wake, resume, escalation, notice and acknowledgement leaves one line in the agent log with the
  prompt's length but not its text (behaviour 13).
- **AK-6** Given a configuration file, when it is read, then defaults, bounds, unknown keys, a file
  inside the workspace and other workspaces' tables follow behaviours 14 and 15; given saved state,
  when a new watchdog starts from it, then escalations and counts are kept (behaviour 16).
- **AK-7** Given an MCP client, when it calls `agent_watch_status`, then it gets the configuration
  without the prompt's text and the saved agents; `agent_watch_configure` answers a dry run by
  default, refuses `dry_run: false` without the `settings` right, refuses `wake_prompt`, values
  out of bounds and unknown agents, and with the right writes the file, keeps the prompt and
  acknowledges an escalation (behaviours 17, 18).

- **AK-8** v2: given a fake ACP agent hosted in its sandbox that hangs in a turn and a watchdog
  with a fake clock, then after `stall_after` the turn is cancelled and the agent gets the wake
  prompt as its next turn, which it answers; an agent with a listed host reports no spending; a
  second beat lock on the same workspace is refused; the round's state is saved
  (`agent_host::beat::tests`) (behaviours 19–21).
- **AK-9** v3: given fake ACP agents hosted by the agent host and a beat with a fake clock, then an
  agent waiting for approval gets nothing however long it waits and its request stays open; an
  agent whose process crashed is escalated with one error notice in the notifications; with
  `stop_when_escalated` an escalated hung agent is stopped and the stop is logged; the wake prompt
  is the only text the watchdog sends, once per `grace` (behaviours 5, 19–23).
- **AK-10** v3.1: given a round that read the state and an acknowledgement saved before the round
  saves, then the agent stays acknowledged and the round's other changes are saved; with rounds and
  acknowledgements writing at the same time, no acknowledgement is lost (behaviours 10, 21).
- **AK-11** v4: given a fake ACP agent that advertises `loadSession` and crashes, then the beat
  saves its session, resumes it under the same id with `session/load`, the replayed history is in
  its output, it is `waiting_for_input` and gets no prompt; when it crashes after every resume it
  is escalated after `max_attempts` resumes; an agent without `loadSession` is escalated; an agent
  the person stopped has no saved session; given a saved session and a new host (a restart), the
  beat resumes it and an agent started then gets a higher number; an agent that no longer
  advertises `loadSession` fails its resume and is escalated with the reason (behaviours 24–28,
  `agent_host::beat::tests`); `agent_watch_status` answers `sessions` (behaviour 17).

## Out of scope
- Terminal agents with state detection (ROADMAP M11.3) and their CLI resume flags.
- Resuming by hand from the window or an MCP tool; the watchdog resumes (behaviour 25).
- Agents hosted by another process than the one that holds the beat (behaviour 21).
- Changing the wake prompt from the window's settings; until then the user edits the file.
- Per-agent configuration (one configuration per workspace in this version).
- Sessions saved by a process that does not hold the beat (behaviour 21): only the beat's host
  saves and resumes sessions.

## Known deviations from the reference
The reference has no agent watchdog; nothing is copied. Deviations from common practice, on
purpose:
- **D1** No endless restart loop: every agent's actions are bounded by `max_actions`, which neither
  an acknowledgement nor a restart of Ferris IDEA sets back (behaviours 10, 16).
- **D2** Unknown is not idle (ADR-0023 rule 9), and an agent waiting for a person is never nudged,
  so a wake prompt cannot answer an approval prompt (behaviours 5, 6).
- **D3** An agent cannot write its own wake prompt: the configuration lives in the user's settings
  folder, a project's files cannot configure the watchdog, and the prompt is never set over MCP
  (behaviours 11, 14, 18).
