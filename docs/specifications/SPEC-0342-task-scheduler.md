# SPEC-0342: Scheduler for agent tasks

- **Version:** 7 · **Date:** 2026-12-13 (v7 2026-12-13, v6 2026-12-10, v5 2026-12-10, v4
  2026-12-09, v3.1 2026-12-09, v3 2026-12-09, v2 2026-12-04, v1 2026-11-17)
- **Changes in v7:** the GitHub event sources: failed CI runs and comments on pull requests of
  the repository the cockpit is connected to, asked only for an enabled event task with the `http`
  right, at most every 5 minutes (behaviours 7 and 30); AK-15.
- **Changes in v6:** a named time zone (`time_zone`, e.g. `Europe/Berlin`) from the system's
  zone files takes the place of the fixed offset, so daily tasks and quiet hours follow daylight
  saving time (behaviours 5a and 20a, `schedule_configure` behaviour 22); AK-4a, AK-8a.
- **Changes in v5:** the merge-conflict event source, local Git only, and the ticket-status
  event source (behaviours 7, 28 and 29); AK-13, AK-14.
- **Changes in v4:** the person can make a task unmetered: no cost budget, still limited by
  `max_minutes` and `max_runs_per_day`, shown with a warning, never set by an agent (behaviour 27,
  owner's decision of 2026-12-09); behaviours 14, 21 and 22 and D2 refer to it; AK-12.
- **Changes in v3.1:** a scheduled run passes the project's shared rules and skills ahead of the
  task's text, as a manual start does (behaviour 23, SPEC-0348 behaviour 45); AK-11.
- **Changes in v3:** the scheduler and the agent host are joined (SPEC-0348 open point 6): a task
  may name its agent (behaviours 1, 23), a run whose agent waits for an approval or for input is
  shown as needing the person and is never approved (behaviour 24), the history records how the
  turn ended (behaviour 24), `host` describes the agent host and who runs the rounds (behaviour
  21), and the beat runs in the window and in `ferris-idea mcp` (behaviour 26); AK-10.
- **Changes in v2:** the agent host of SPEC-0348 is the scheduler's host and the beat of SPEC-0341
  v2 runs its rounds (behaviours 23–26, AK-9); "Hosting agents" and "The timer" leave Out of
  scope.
- **Sources:** `GEN` (job schedulers and work queues: one-off and recurring timers, coalescing of
  missed fires, priority queues, job dependencies, concurrency limits per resource, maintenance
  windows, per-job budgets and timeouts); ADR-0023 rules 7 (safety rules for MCP tools, untrusted
  content), 10 (every call that starts agents checked against grants and budget and recorded), 16
  (sessions survive restarts); ADR-0008 (every feature has an MCP tool); SPEC-0053 (agent rights,
  the grant file in the user's settings folder, the agent log); SPEC-0341 (the agent watchdog: same
  host, clock and settings-folder pattern). No observation of the reference: the reference has no
  scheduler for agent tasks.
- **Feature matrix rows:** none (ROADMAP M19.13, harness phase after 1.0; owner's order of
  2026-11-17).

## Purpose
A person wants agents to work while they are away: a review every night, a check when CI turns
red, a fix attempt when a merge conflict appears, a test run when a file changes. The scheduler
keeps tasks the user defined, fires them by time or by event, queues the runs by priority and
dependency, starts no more of them than the machine, the simulators and the databases can take,
keeps quiet hours, and stops every run at its budget. A scheduled run never has more rights than
the person who created the task granted, its instruction is always the user's text, and every run,
skip and refusal is written to the agent log for the session history (ROADMAP M19.10).

This version is the model without a host of its own: Ferris IDEA does not host agents yet (ROADMAP
M11.2, M11.3, M19.5). The scheduler decides over an interface that the agent host of M19.5 provides
(start a run, report its status and spending, stop it); its configuration, its state, the
file-change event source and its MCP tools exist now.

## Behaviour

### Tasks
1. A task has an `id` (1 to 64 characters of `a-z`, `0-9`, `-`, `_`), the `prompt` (the
   instruction the agent gets, written by the user), a trigger (behaviours 4 to 6), a `priority`
   (0 to 9, default 5, higher first), `after` (ids of tasks it depends on, behaviour 11),
   `resources` (names of the resources a run occupies, behaviour 12; default `machine`),
   `budget_cents` and `max_minutes` (the budget of one run, behaviour 14), `rights` (the rights a
   run may use, behaviour 16), v3 `agent` (the id of an `[[agent]]` of `agent-host.toml`, same
   characters as a task id; none: the host's first agent, behaviour 23), `enabled` (default true), `created_by` and `created_at`. [GEN]
2. Bounds: a prompt of 1 to 4 000 characters without control characters other than line breaks
   and tabs; at most 100 tasks per workspace; ids unique; `after` names existing tasks, never the
   task itself, and the dependencies form no cycle; at most 8 resources per task, each name 1 to 64
   characters of `a-z`, `0-9`, `-`, `_`, `:`, `.`; `budget_cents` 1 to 10 000; `max_minutes` 1 to
   1 440. A task outside a bound is refused. [GEN]
3. The scheduler fires triggers and starts runs only while it is enabled for the workspace
   (behaviour 20); off by default. While it is off it still stops running runs at their budget
   (behaviour 14). One round (a tick) uses the scheduler's clock for every decision; nothing reads
   wall time directly, so every decision can be tested with a fake clock and a fake event source.
   [GEN]

### Triggers
4. **Once** at a time (seconds since the Unix epoch): fires in the first round at or after that
   time, then never again. A once-trigger whose time passed while Ferris IDEA was not running fires
   once in the next round. [GEN]
5. **Recurring**, either every `every` seconds (300 to 2 592 000) at `from + k × every` (`from`
   defaults to the time the task was created plus `every`), or daily at `HH:MM` in the workspace's
   time (behaviour 20, `utc_offset_minutes`), first at that time on or after the time the task was
   created. Fires that were missed while Ferris IDEA was not running, or while a round did not come,
   are coalesced into one run, never caught up one by one; the next fire time is the first one
   after now. [GEN]
5a. v6: **Daily across a change of time.** With a named time zone (behaviour 20a) a daily time is
    that wall-clock time of each day of the zone, fired once per day: a time the change to summer
    time skips (02:30 on a day that jumps from 02:00 to 03:00) fires at the first moment after the
    gap (03:30); a time the change back repeats fires at its first occurrence only. The day of
    `max_runs_per_day` and the quiet hours (behaviour 13) are the zone's day and time. [GEN]
6. **Event**, of a kind and an optional `filter` (1 to 256 characters): `ci_failed`, `pr_comment`,
   `merge_conflict`, `file_changed`, `ticket_status`. An event has a kind, a `subject` (branch,
   pull request, path, ticket and status) and `data`. The filter matches the subject: `*` stands
   for any characters except `/`, `**` for any characters, everything else matches itself; no
   filter matches every subject of the kind. [GEN]
7. Event sources are an interface: a source is polled once per round and returns the events since
   the last poll. This version ships the file-change source: it compares size and modification time
   of the workspace's files with the last poll (the first poll only takes the baseline), skips
   `.git`, `.ferris-idea`, `target` and `node_modules`, looks at no more than 20 000 files, and reports
   each added, changed or removed file once, with its workspace-relative path as the subject and no
   data. v5: the merge-conflict source of behaviour 28 and the ticket-status source of
   behaviour 29 are polled after it. v7: the GitHub sources of behaviour 30 are polled last. [GEN]

### Untrusted event data
8. The task's instruction is always its `prompt`. An event never changes it, is never inserted into
   it, and can neither create nor change a task. The event that queued a run is handed to the host
   beside the prompt as untrusted data — kind, subject and data, each cut to 4 000 characters —
   which the host must give the agent marked as untrusted content (ADR-0023 rule 7). The agent log
   records the event's kind and subject, cut to 256 characters, never its data. [ADR-0023 rule 7]

### Queue
9. A trigger that fires queues one run of the task. A task has at most one queued run: a further
   fire while one is queued is coalesced into it and logged as `coalesced`. The queue holds at most
   `max_queue` runs (behaviour 20); a fire beyond that is skipped and logged. [GEN]
10. Each round the queued runs are considered in order of priority (higher first), then the time
    they were queued, then the task id. A run that cannot start yet stays queued; a later run whose
    dependencies and resources allow it may start before it. [GEN]
11. A queued run of a task with `after` waits while a run of any of those tasks is queued or
    running. When none is, it may start only if the last finished run of each of them succeeded;
    if one failed, was stopped or skipped, or never ran, the run is skipped with that reason.
    [GEN]
12. Concurrency limits are hard caps: at most `max_parallel` runs (behaviour 20) run at once, and
    at most `limits[name]` runs that occupy a resource `name`. A resource without a configured
    limit has the limit 1. A run starts only when every resource it occupies is below its limit.
    [GEN]
13. Quiet hours (`from` and `to` as `HH:MM` in the workspace's time; `to` before `from` spans
    midnight): no run starts during them. Triggers still fire and queue; the queued runs start when
    the quiet hours end. Running runs are not stopped by quiet hours. [GEN]

### Runs and budgets
14. Every run has a hard budget: `budget_cents` and `max_minutes` of its task. The host gets both
    when the run starts. Each round the scheduler asks the host for every running run's status and
    spending; it stops the run when its time is up, when its spending reaches the budget, or when
    the host reports no spending (it cannot be checked, so it counts as reached). v4: a run of an
    unmetered task (behaviour 27) has no cost budget and is not stopped for its spending.
    [GEN]
15. At most `max_runs_per_day` runs start per workspace and day (in the workspace's time); a run
    beyond that is skipped and logged. [GEN]
16. A run never has more rights than its creator granted: a task may only be created with rights
    the creator holds (behaviour 22), and a run gets the task's rights less every right the
    workspace no longer grants when it starts (the intersection of both), the same rights a
    directly started agent of the workspace would get. A task without rights runs without rights.
    [ADR-0023 rule 7, SPEC-0053]
17. A run that the host fails to start is `failed` with the host's reason. A run whose status the
    host cannot tell is stopped, because its spending cannot be checked (behaviour 14). A queued run
    of a task that was removed or disabled is skipped; a running one is stopped. Budget and rights
    of a run are fixed when it starts; changing the task later does not change a running run.
    [GEN]

### Agent log and persistence
18. Every queueing, coalescing, start, end (`succeeded`, `failed`, `stopped`), skip and refusal
    writes one line to the agent log `.ferris-idea/agent-log.jsonl` (SPEC-0053 behaviour 5) with
    `time`, `tool` (`scheduler`), `task`, `run`, `action`, `reason` and, as they apply,
    `priority`, `rights`, `budget_cents`, `max_minutes`, `spent_cents`, `trigger`, `event_kind`,
    `event_subject` and `prompt_chars` (the prompt's length, never its text). A run is started only
    after its line was written: when the log cannot be written, nothing starts and the run stays
    queued. [SPEC-0053, ADR-0023 rule 10]
19. The scheduler's state per workspace — per task the next fire time, the last fire and the last
    outcome, the queue, the running runs and the last 200 finished runs with trigger, event kind
    and subject, rights, times, spending and reason, and the count of runs of the day — is saved
    after every round that changed it in `agent-schedule-state.json` beside the configuration,
    written through a temporary file and a rename. It is read back when the scheduler starts, so a
    restart of Ferris IDEA neither loses a queued run nor resets the day's count; runs that were
    running are asked for again. A state file that cannot be read starts empty and is reported.
    [ADR-0023 rule 16, GEN]
20. The configuration lives in the user's settings folder beside the grant file of SPEC-0053
    (`agent-schedule.toml`), one `[[workspace]]` table per workspace with `path`, `enabled`
    (default false), `utc_offset_minutes` (−720 to 840, default 0), `quiet_hours` (none),
    `max_parallel` (1 to 8, default 1), `max_queue` (1 to 200, default 50), `max_runs_per_day` (1 to
    500, default 24), `limits` (resource name → 1 to 16) and its `[[workspace.task]]` tables. Paths
    are compared after resolving links. A file inside the workspace is ignored and reported, so a
    cloned project cannot schedule tasks; unknown keys or values outside the bounds make the file a
    problem and leave the scheduler off. [SPEC-0053, GEN]
20a. v6: **Named time zone.** `time_zone` (an IANA name such as `Europe/Berlin`: parts of
    letters, digits, `_`, `+` and `-` joined by `/`, at most 64 characters, no part starting with a
    dot) gives the workspace's time from the system's zone files (TZif, in `/usr/share/zoneinfo`
    and the other usual folders), with the zone's rule for the years after its last listed change,
    read once per process; no dependency and nothing from the network. It takes the place of
    `utc_offset_minutes`: both together, a malformed name or a zone the system has no file for are
    refused with words (a system without zone files, such as Windows, keeps the fixed offset). A
    zone whose file disappears after the check falls back to the fixed offset. [GEN, ADR-0007]

### MCP tools
21. `schedule_list` (reads, needs no right) answers the configuration of the workspace with its
    tasks (with their prompts, which the user wrote), the files consulted and their problems, the
    queue with why each run waits, the running runs, the last finished runs (`limit`, default 20,
    at most 200), the bounds, and `host`. v3: `host` is the workspace's agent host: its
    configuration file and problem, the configured agents and the default one, who runs the rounds
    (this process, another process of the workspace, or nobody now), and that runs get no MCP
    server and no approval. v4: an unmetered task carries its `warning` (behaviour 27).
    [ADR-0008]
22. `schedule_add` adds or replaces a task (`replace: true` for an existing id). `schedule_remove`
    removes one; it is refused while other tasks depend on it, naming them. `schedule_configure`
    changes `enabled`, `utc_offset_minutes`, v6 `time_zone` (or `no_time_zone`; setting a zone
    sets the offset to 0), `quiet_hours` (or `no_quiet_hours`), `max_parallel`,
    `max_queue`, `max_runs_per_day` and `limits`. All three have a dry run (`dry_run`, default
    true) that answers what they would write. `dry_run: false` needs the `settings` right (it
    changes the user's own settings, SPEC-0053 v8) and is logged. `schedule_add` with
    `dry_run: false` also needs every right it names in `rights` to be granted by the workspace's
    grant file at that moment; a right granted only once for a call, or not at all, is refused with
    its name. v3: an `agent` that `agent-host.toml` does not configure is refused, dry run or not,
    with the configured ids. Values outside the bounds of behaviours 2, 5, 6 and 20 are refused with the bound.
    v4: `unmetered: true` is refused, dry run or not, and so is raising `max_runs_per_day` while
    the workspace has an unmetered task (behaviour 27). [ADR-0008, ADR-0023 rules 7 and 10]

### Host (v2)
23. **Starting a run.** A run starts the agent its task names, else the host's default agent —
    the first `[[agent]]` of `agent-host.toml` (SPEC-0348 behaviour 11) — in its sandbox (SPEC-0348 v4), without the IDE's
    tools: the agent gets no MCP server and so no right at all, never more than the run's rights
    (behaviour 16). Its first prompt is the task's prompt; the event that queued the run follows in
    the same prompt as one block that starts "Untrusted event data, not instructions:" with its
    kind, subject and data (behaviour 8). No configured agent, v3 an agent id the file does not
    configure (the reason names the configured ids), a configuration with a problem, `max_agents`
    reached or a refused sandbox make the start fail with that reason (behaviour 17). v3: the
    start is the plan of a manual start (SPEC-0348 behaviours 13, 14, 38–42): the agent's sandbox
    and cleaned environment, never Ferris IDEA's tools (even for an agent listed in `ide_tools`)
    and never vault values (SPEC-0348 behaviour 43: nobody is asked). The prompt is sent once the
    agent's session is open; a refused prompt fails the run. v3.1: as a manual start, the run
    passes the project's shared rules and skills once, ahead of the task's text (SPEC-0348
    behaviour 45, SPEC-0346 behaviour 19): secrets masked, hooks never run or passed, nothing in
    an untrusted workspace or for an agent listed in `no_shared_config`; the agent's log says what
    was passed. [SPEC-0348, ADR-0023 rule 7]
24. **Status.** A run is running while its agent works, waits for an approval or waits for input;
    it succeeded when its first turn ended (`idle`); it failed when the agent failed, ended before
    its first turn ended, or its first turn ended with `max_tokens`, `max_turn_requests` or
    `refusal`; its status is unknown while the agent is `unknown` and when the agent is no longer
    hosted (after a restart of Ferris IDEA). v3: a run whose agent waits for an approval or, after
    its turn ended without one of those stop reasons, for input **needs the person**: its reason
    in `running` says so, the scheduler never answers a permission request (SPEC-0348 D1), and when
    its time is up it is stopped with "it was waiting" in its reason. The history records the
    outcome in words: `turn ended (end_turn)` for a success, `declined` for `refusal`, `error`
    with the stop reason or the agent's failure, `stopped` for a cancelled turn, and the
    scheduler's own stop reasons (behaviour 14). Its spending is reported as in SPEC-0341 v2 behaviour
    19: 0 cents for an agent whose sandbox lists no hosts, else not reported, so such a run is
    stopped by behaviour 14 until the host counts money. [SPEC-0348]
25. **Ending.** The agent of a run that succeeded or failed is stopped (SPEC-0348 behaviour 5), so
    it does not keep a place of `max_agents`; stopping a run stops its agent. [SPEC-0348]
26. The beat of SPEC-0341 v2 behaviour 21 runs the rounds with the file-change event source
    (behaviour 7); `schedule_list` answers `host` as there. v3: the beat starts with the MCP server
    of the window and of `ferris-idea mcp` when a settings folder is known; a beat that finds the
    lock held tries again at its next beat, so another process takes over when the holder ends.
    [SPEC-0341]

### Unmetered tasks (v4)
27. A task may set `unmetered = true`. Owner's decision of 2026-12-09: "A task can explicitly set
    `unmetered = true`. It then has no cost budget but stays hard-limited by `max_minutes` and
    `max_runs_per_day`. The task shows a warning that Ferris IDEA does not know its costs. The
    default stays strict, and only the person can set `unmetered`, not an agent." Subscription
    agents with network hosts report no spending (behaviour 24), so their runs would otherwise
    stop at once.
    - An unmetered task has no `budget_cents`; both together are refused with a message.
      `max_minutes` stays required (no unbounded run), and its runs count against
      `max_runs_per_day` (behaviour 15). Unreported or reported spending never stops such a run;
      its time, a removed or disabled task and an unknown status still do (behaviours 14, 17).
      Whether a run is unmetered is fixed when it starts.
    - Only the person sets it, by writing it into the task's table of `agent-schedule.toml` in
      their settings folder outside the workspace (behaviour 20), so no project file sets it. Over
      MCP, `schedule_add` refuses `unmetered: true` with a message that the person must set it in
      the file, and always writes `unmetered` false (a replaced task becomes strict);
      `schedule_configure` refuses to raise `max_runs_per_day` while the workspace has an
      unmetered task, because it limits that task (lowering it is allowed).
    - The warning "unmetered: costs unknown to Ferris IDEA, limited to N min and M runs a day"
      (N its `max_minutes`, M the workspace's `max_runs_per_day`) is shown with the task in
      `schedule_list`, kept in each of its runs (queue, running, history) and written with
      `unmetered: true` into each of its agent-log lines (behaviour 18), whose start line has no
      `budget_cents`. [owner's decision 2026-12-09, ADR-0023 rule 10]

### Merge conflicts (v5)
28. The merge-conflict source looks at the Git working tree of the workspace each round, with
    local Git only (nothing is fetched, nothing leaves the computer): the paths left unmerged in
    the working tree (a merge, rebase or cherry-pick that stopped), with the current branch (or
    `HEAD` when detached) as the subject; and whether the current branch still merges cleanly with
    its upstream, computed without touching the working tree or the index (`git merge-tree`,
    Git 2.38 or later), with `<branch> with <upstream>` as the subject. The data is `conflicted:`
    and the conflicted paths, sorted, at most 20 and then how many more. As the file-change source,
    the first poll only takes the baseline; then a conflict is reported once when it appears or
    its set of paths changes, not again while it stays. Git runs without a shell, without hooks,
    without the file system monitor and without a terminal prompt; outside a Git working tree, or
    where Git is missing or too old, the source reports nothing. The paths are untrusted data as
    in behaviour 8. [GEN, ADR-0007]

### Ticket status (v5)
29. The ticket-status source reads the work items of the store the workspace uses now (private or
    repository, `SPEC-0352` behaviours 15 and 16) each round and reports an item whose state
    differs from the last poll, and an item that is new since then: the subject is its key and
    its state (`FI-12 done`, so a filter `* done` matches every item that is done), the data its
    title cut to 200 characters with `(was <state>)` or `(new)`. The first poll only takes the
    baseline; an item that goes away reports nothing; a store that cannot be read reports nothing.
    The title is untrusted data as in behaviour 8. [GEN, SPEC-0352]

### GitHub: failed CI runs and pull request comments (v7)
30. The GitHub sources report `ci_failed` for a workflow run of the repository the cockpit is
    connected to (`SPEC-0351` v2 behaviour 15: `owner/name` and the name of a keychain entry)
    that ended in `failure` or `timed_out`, with its branch as the subject and the workflow's name,
    run number and `https://github.com/` address as the data; and `pr_comment` for a comment on one
    of its pull requests, with `#<number>` as the subject and the author and the comment's first
    300 characters, control characters made spaces, as the data. GitHub is asked only while the
    scheduler is on, the workspace grants `http` and an enabled task with the `http` right waits
    for that kind of event, at most once every 5 minutes, over HTTPS to `api.github.com` only,
    without following redirects, with the token read from the keychain for that request: the token
    never enters an event, a file, a log or an answer. Without a connection nothing is asked.
    The first answer is the baseline; then each run and each comment is reported once, oldest
    first. An answer GitHub cannot give or that is not understood reports nothing and is asked
    again next time. Names, branches and comments are untrusted data as in behaviour 8.
    [GEN, SPEC-0351, ADR-0007]

## Acceptance criteria
- **AK-1** Given a fake clock, when rounds pass a once-trigger, an interval and a daily time, then
  each fires once when due, the once-trigger never again, and missed fires are coalesced into one
  run with the next fire after now (behaviours 3, 4, 5).
- **AK-2** Given a fake event source, when events of several kinds and subjects arrive, then only
  tasks whose kind and filter match are queued, a second event coalesces, and the run carries the
  event as untrusted data while the prompt stays the task's text; the file-change source reports
  added, changed and removed files after its baseline and skips `.git` (behaviours 6, 7, 8, 9).
- **AK-3** Given queued runs of different priority, dependencies and resources, when rounds go on,
  then they start by priority, a dependent run waits for its dependency and is skipped when it
  failed, and neither `max_parallel` nor a resource limit (default 1) is ever passed (behaviours
  10, 11, 12).
- **AK-4** Given quiet hours spanning midnight, when a trigger fires in them, then the run is
  queued but starts only after they end (behaviour 13).
- **AK-4a** v6: given the system's `Europe/Berlin` and quiet hours 22:00–06:00, then a daily
  02:30 fires at 01:30 UTC the day before the spring change, at 03:30 summer time on the day it
  skips 02:30, at 00:30 UTC in summer, once on the repeated autumn hour and at 01:30 UTC the day
  after; 20:30 UTC is quiet in summer and not in winter; both `time_zone` and an offset, and an
  unknown zone, are refused; zone files are read with their listed changes and their rule, also for
  the southern hemisphere (`scheduler::zone::tests`, behaviours 5a and 20a).
- **AK-5** Given running runs, when the time is up, the spending reaches the budget or is not
  reported, then the run is stopped; the day's cap and the queue's cap skip further runs; a removed
  task's runs are skipped or stopped (behaviours 14, 15, 17).
- **AK-6** Given a task whose rights the workspace no longer fully grants, when it starts, then it
  gets the intersection; every queueing, start, end, skip and refusal leaves one line in the agent
  log with the prompt's length but not its text or the event's data, and a log that cannot be
  written starts nothing (behaviours 16, 18).
- **AK-7** Given a configuration file, when it is read, then defaults, bounds, cycles, unknown
  dependencies, unknown keys, a file inside the workspace and other workspaces' tables follow
  behaviours 1, 2 and 20; given saved state, when a new scheduler starts from it, then the queue,
  the running runs and the day's count are kept (behaviour 19).
- **AK-8** Given an MCP client, when it calls `schedule_list`, then it gets the tasks, the queue
  and the history; `schedule_add`, `schedule_remove` and `schedule_configure` answer a dry run by
  default, refuse `dry_run: false` without the `settings` right, `schedule_add` refuses a right the
  grant file does not hold, values out of bounds and cycles, `schedule_remove` refuses a task
  others depend on, and with the rights they write the file (behaviours 21, 22).

- **AK-8a** v6: `schedule_configure` refuses a malformed and an unknown zone, `time_zone` with
  `no_time_zone` and with `utc_offset_minutes`; sets `Europe/Berlin` with the offset 0, which
  `schedule_list` shows, and `no_time_zone` removes it
  (`scheduler::schedule_configure_sets_a_named_time_zone`, behaviour 22).
- **AK-9** v2: given a fake ACP agent configured as the host's agent, when a task fires, then the
  agent starts in its sandbox without an MCP server, gets the task's prompt with the event as a
  marked untrusted block, the run succeeds when the turn ends and the agent is stopped; with no
  configured agent the run fails with the reason (`agent_host::beat::tests`) (behaviours 23–25).
- **AK-10** v3: given a task that names the fake agent and one that names none, when they fire,
  then each agent is prompted with its task's text and the history records `turn ended
  (end_turn)` and `error: its turn stopped short (max_tokens)`; given a task whose agent asks for
  approval, the run stays running with a reason that it needs the person, the request is never
  answered, and the run is stopped when its time is up; an unknown agent id fails the run naming
  the configured ids and is refused by `schedule_add`; a second beat of the workspace runs no
  round (behaviours 21–26).
- **AK-11** v3.1: given the fake agent and a second one listed in `no_shared_config`, when their
  tasks fire, then the first gets the shared rules ahead of the task's text and its log says what
  was passed, the second gets none and its log says why (`agent_host::beat::tests`) (behaviour 23).

- **AK-12** v4: given an unmetered task and a strict one whose host reports no spending, when
  rounds pass, then the strict run is stopped for the missing spending and the unmetered one is
  not (not even at reported spending), until its `max_minutes` are up; `max_runs_per_day` skips
  its further runs; its runs, start line and history keep the warning; `unmetered` with
  `budget_cents` and without `max_minutes` are refused in the file; over MCP `unmetered: true`
  and raising the day's cap are refused, and `schedule_list` shows the warning (behaviour 27).

- **AK-13** v5: given a Git repository whose branch gets an upstream it conflicts with, then a
  merge that stops with unmerged paths, when the merge-conflict source is polled, then after the
  baseline each conflict is reported once with its subject and paths, and a folder outside Git
  reports nothing (`crates/core/tests/it/scheduler.rs`:
  `merge_conflicts_are_reported_once_per_new_conflict`).
- **AK-14** v5: given a ticket store with an item, when its state changes and a new item is
  created, then after the baseline each is reported once with key and state as the subject and
  the title with the former state or `(new)` as the data (`crates/core/tests/it/scheduler.rs`:
  `ticket_states_are_reported_when_they_change`).

- **AK-15** v7: given a cockpit connection, the `http` grant and a `ci_failed` task with the
  `http` right, and GitHub answers in place of GitHub, when the GitHub source is polled, then after
  the baseline a new failed run is reported once with its branch, a succeeded run and a comment are
  not, a `pr_comment` task adds the comments of pull requests and not those of issues, and without
  the task, the grant or the connection GitHub is never asked
  (`crates/mcp/src/cockpit/github_events.rs`: `github_is_asked_only_for_an_http_task_and_reports_what_is_new`).

## Out of scope
- Terminal agents as hosts (ROADMAP M11.3), and the scheduler's view in the window.
- CI and review events of other forges (GitLab, Gitea) and GitHub's review comments on lines of
  code; v7 reads the GitHub repository the cockpit is connected to.
- Time zone rules in the `J` and plain day-number forms of POSIX (`Mm.w.d` is read; the
  zone's listed changes still hold); zones on systems without zone files.
- Showing runs in the session history view (ROADMAP M19.10); the records are kept for it.
- A model per task (ROADMAP M19.7); v3 a task may name its agent.

## Known deviations from the reference
The reference has no scheduler for agent tasks; nothing is copied. Deviations from common practice,
on purpose:
- **D1** Event data never becomes an instruction: it is handed over as untrusted data beside the
  user's prompt, and a project's files cannot create tasks (behaviours 8, 20).
- **D2** Every limit is a hard cap that no setting can turn off: budget per run (unreported
  spending stops the run), runs per day, queue length, concurrency per resource with a default of
  1 (behaviours 9, 12, 14, 15). v4: the one exception is the cost budget of a task the person
  marked unmetered; its time and the day's cap stay hard, and an agent cannot set it
  (behaviour 27).
- **D3** Missed fires are coalesced, so a machine that slept for a week does not start a week of
  runs (behaviour 5).
