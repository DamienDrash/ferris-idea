# SPEC-0359: Task graph over work items — dependencies, derived states, replay, agent tools

- **Version:** 2 · **Date:** 2026-12-16 (v2: the run state — leases, attempts, retries with
  backoff up to the `failed` result, recovery after a crash from the run log, the artefacts of an
  attempt, MCP `task_claim`, `task_renew`, `task_release`, `task_end`, `task_runs`, behaviours
  19–28, AK-9–AK-14; v1 2026-11-24: the first slice of ROADMAP M12.2 after GO-5)
- **Sources:** `GEN` (task graphs and issue trackers: dependencies as a directed acyclic graph,
  "blocked by" and "blocks", a ready queue of work whose dependencies are finished, the critical
  path as the longest chain of remaining work, event sourcing where the state is rebuilt by
  replaying an append-only log); `STD` (topological order and longest path in a directed acyclic
  graph, strongly connected components); ADR-0034 (one work item for tickets and the task graph;
  decisions 1, 3, 5, 6), ADR-0014 rule 2 (task graph, persisted records), ADR-0023 rules 7 and 12
  (untrusted content), ADR-0031 (project files never grant agents), ADR-0008 (an MCP tool per
  feature), AI-native vision §3.2 (the engine validates and applies; a model never sets a state or
  skips a guard), SPEC-0352 (work items, their store, states, transition table, event log,
  rights). No observation of the reference: the reference has no task graph of its own.
- **Feature matrix rows:** none (ROADMAP M12.2, AI-native phase after GO-5 of 2026-11-24).

## Purpose
ADR-0034 makes tickets and the task graph one source: the work items of SPEC-0352. SPEC-0352
already stores `depends_on` per item and refuses a cycle when an item is written. This spec adds
the engine that reads those items as one graph: which items wait for others, which are ready to be
picked up, which chain of remaining work is the longest, and why an item cannot start. It adds a
guard to the transition table so work cannot start before its dependencies are done, rebuilds the
graph from the event logs alone so a merged or hand-edited store can be checked, and gives agents
MCP tools to read the graph and to add or remove dependencies under the rights of SPEC-0352. v2
adds the run state: who works on an item now, each attempt and its result, retries and when work
has failed for good.

## Behaviour

### The graph
1. The **graph** of a store has one node per work item of the store (SPEC-0352 behaviour 11) and
   one edge per entry of an item's `depends_on`: the item depends on the target, the target
   **blocks** the item. The planning state in `item.toml` is the source of the graph; the event
   log checks it (behaviour 10). [ADR-0034 decisions 1 and 3]
2. A dependency is **satisfied** when its target is `done`. Every other state of the target keeps
   the dependency open, including `cancelled` and `failed`: such a dependency is named as a
   blocker that a person resolves by reopening the target or removing the dependency, never by
   the engine on its own. A target that is not in the store (after a hand edit or a merge) is a
   **missing** dependency and is open. [GEN, rule 12]
3. **Cycles.** Writing an item whose dependencies would form a cycle is refused (SPEC-0352
   behaviour 7), and the message names the cycle by keys in order, starting and ending with the
   item: "the dependencies would form a cycle: T-AAAAAA → T-BBBBBB → T-AAAAAA" (an item not yet
   written is named "the new item"). A cycle can still arise from a merge of two branches that
   each add one edge, or from a hand edit; reading finds every cycle (each strongly connected
   component of more than one item, and an item that depends on itself), reports it as the
   shortest cycle through its smallest id with the keys in order, and treats every item of the
   component as blocked by the cycle. [STD, ADR-0034 decision 3]

### Derived states
4. Every item has a **graph state**, computed on reading and never written:
   - `done`, `cancelled` and `failed` stay as stored;
   - an item in a cycle, or with an open dependency (behaviour 2), is `blocked`;
   - otherwise the stored state (an item stored as `blocked` stays `blocked`).

   An item whose graph state is `ready` is **ready**: stored as `ready`, with every dependency
   satisfied. Reading never changes the stored state: when the last dependency is done, the item
   becomes ready through its graph state at once, and its stored state changes only when a person
   or an agent moves it along the table. [vision §3.2: the engine validates; GEN]
5. **Guard on starting work.** Moving an item into `in_progress`, `in_review` or `done` needs every
   dependency satisfied; otherwise the change is refused, naming each open dependency by key and
   state ("T-AAAAAA waits for T-BBBBBB (in_progress), T-CCCCCC (cancelled); finish them or remove
   the dependencies first"). The guard holds for every caller — the MCP tools, the Tickets window,
   the Kanban board — because it lives in the model's `plan_update`. Moving into `assigned`,
   `blocked`, `ready` and back to `proposed` stays allowed, so blocked work can be planned and
   assigned. [vision §3.2, ADR-0034 decision 1]
6. The **ready set** is the list of ready items (behaviour 4), ordered by priority (`critical`
   first), then by the number of unfinished items that depend on it directly or indirectly (more
   first), then by creation time (older first), then by id. The order depends only on the
   store's content. [GEN]
7. **Remaining depth** of an unfinished item (not `done`, not `cancelled`) outside a cycle is 1
   plus the largest remaining depth of its unfinished dependencies outside cycles. The **critical
   path** is the longest chain of unfinished items along dependencies outside cycles, listed from
   the item to do first to the item it finally unblocks: it is found from the item of the
   largest depth, going at each step to a dependency one step less deep, ties broken by the
   order of behaviour 6. Format 1 has no estimates, so every item counts as one step. [STD, GEN]
8. **Why blocked.** For one item the engine answers its graph state and, when it is `blocked`,
   every reason in a fixed order: the cycle it is in (keys in order), each open dependency (key,
   title, stored state, graph state) by key, each missing dependency (id), and "stored as
   blocked" when its stored state is `blocked`. It also answers the **root blockers**: the
   unfinished or missing items reached through open dependencies that have no open dependency
   themselves, sorted as in behaviour 6 — the items to work on first. A cancelled or failed
   dependency is its own root blocker. [GEN]

### Replay of the event log
9. The event log of each item (SPEC-0352 behaviour 12) is extended: the `created` line carries
   `depends_on` (the sorted ids) when the new item has dependencies. A `created` line without it
   means none, so logs written before this spec read as before.
10. **Replay.** From the event logs alone the engine rebuilds, per item, the state (as SPEC-0352
    behaviour 13) and the dependencies: starting from the `created` line, it applies the
    `depends_on` lines one after another, each time taking, among the lines not yet applied, the
    one whose `old` equals the dependencies reached so far, the earliest by time and then by id
    when several do. Replay therefore does not depend on the order of the lines in the file,
    which a union merge does not keep. When a line is left that does not fit, or the result
    differs from `item.toml`, the item reads `dependencies_verified: false`, as an unverified
    state does; the graph still uses `item.toml`. The rebuilt graph of a store written only
    through the engine equals the graph of its `item.toml` files. [ADR-0034 decision 3, GEN]
11. **Who added a dependency** is taken from the replay: the actor of the line (or of the
    `created` line) that added the id last. When the log does not say — no line added it, or the
    item's dependencies are not verified — it counts as added by a person. [ADR-0034 decision 5,
    rule 12]

### Rights and confirmation
12. Adding a dependency is a change of the item (SPEC-0352 behaviour 28) and needs `ticket-write`
    like every other change by an agent. [ADR-0034 decision 5]
13. An agent removing a dependency that it did not add itself (behaviour 11) — added by a person,
    by another agent, or unknown — needs a person's confirmation in the Ferris IDEA window for
    that one call, as in SPEC-0352 behaviour 19; the question names the item, the dependency and
    who added it. The model refuses the change without that confirmation, whoever calls it, so the
    rule holds for `ticket_update` as for the tools of this spec. Removing a dependency the same
    agent added needs no confirmation. [ADR-0034 decision 5, rule 12]

### MCP tools
14. `task_graph` answers the graph of the workspace's store: per item key, id, title, kind, stored
    state, graph state, priority, assignee, `depends_on` and `blocks` by key, open dependencies
    by key, remaining depth, `state_verified` and `dependencies_verified`; then `ready` (keys in
    ready-set order), `critical_path` (keys), `cycles` (each a list of keys), the store, problems
    met while reading and `untrusted_data`. By default only unfinished items are listed (`all:
    true` lists every item), in the order of the ready set followed by the other items newest
    first, paged by `limit` (default 100, at most 500) and `offset`. Needs no right. [ADR-0008]
15. `task_ready` answers the ready set (behaviour 6) with per item key, title, kind, priority,
    assignee and the number of items it unblocks, optionally only the items of one `assignee` or
    of none (`assignee: ""`), at most `limit` items (default 20, at most 200). Needs no right.
16. `task_why_blocked` (`key`) answers behaviour 8 for one item. Needs no right.
17. `task_depend` (`key`, `on`: a key or id) and `task_undepend` (`key`, `on`) plan adding or
    removing one dependency through the same model as `ticket_update` and answer what would
    change, the item's graph state afterwards and `approval_needed`; `dry_run` defaults to true.
    `dry_run: false` needs `ticket-write` and, when `approval_needed` is not empty (behaviour 13),
    the person's confirmation for that call. Adding a dependency that exists, or removing one that
    does not, is refused as "nothing would change"; a cycle is refused naming it (behaviour 3).
    Each has a row in the effect table and writes the line of the agent log. [ADR-0008, ADR-0031
    decision 6]

### Item text is data
18. Titles and every other text field in the answers of these tools are untrusted data (SPEC-0352
    behaviour 23): every answer carries `untrusted_data`, and the order of the graph, the ready
    set and the critical path depend only on states, priorities, dependencies, times and ids,
    never on text. Nothing in an item makes the engine start, assign or move work. [ADR-0023 rule
    7, ADR-0034 decision 6]

### Run state (v2)
19. **The run log.** The engine keeps the run state in its own local log `runs.jsonl` in the
    workspace's private ticket folder (SPEC-0352 behaviour 15), owner-only (0600 on Unix), also when
    the items lie in the repository store: run state is the engine's, not the items' (ADR-0034
    decision 1), and never shared through version control. Each line is one change: time, item id,
    actor, attempt, the lease's end, and the change. Lines are only appended. [ADR-0034 decision 1,
    rule 12]
20. **Claim and lease.** An identity claims an item for a lease of 60 to 3600 seconds (default 900);
    the claim starts the next attempt and moves the item to `in_progress` through `plan_update`, so
    the start guard (behaviour 5), the transition table and the roles hold. A claim is refused
    while another identity holds a live lease, while the item is assigned to someone else, and as
    behaviours 22 and 23 say. Only the holder renews its lease (from now, the same bounds),
    releases it or ends the attempt. [GEN: work queues with visibility timeouts; ADR-0014 rule 2]
21. **Release.** The holder gives the item back without a result: the attempt ends `released`,
    does not count as failed, and the item moves back to `ready`.
22. **Result and retry.** The holder ends its attempt `succeeded`, which moves the item to
    `in_review` (the review of SPEC-0352 and M12.1 decides `done`), or `failed`, which moves it
    back to `ready`. After a failed attempt the next claim waits 60 seconds, doubled after each
    further failure, at most one hour. [GEN: retries with exponential backoff]
23. **The `failed` result.** The third failed attempt in a row moves the item to `failed`. No
    claim is taken then until a person reopens the item (`failed` → `ready` or `in_progress`); the
    next claim starts the count from zero. The engine never retries on its own and never reopens.
    [rule 12, vision §3.2]
24. **Artefacts.** An attempt's end names at most 20 artefacts as links of SPEC-0352 behaviour 6
    (commit, branch, pull request, change set, test run, attachment), checked as links are, and a
    reason of at most 500 characters. They are kept with the attempt and answered with it; they
    are untrusted data (behaviour 18).
25. **Run states.** Replaying an item's lines in log order gives its run state at a moment:
    `leased` (holder, attempt, until), `waiting` (failed attempts, not before), `failed` (behaviour
    23), `succeeded` (the last attempt succeeded) or `idle`; and every attempt with its holder,
    start, end, result (`running`, `succeeded`, `failed`, `released`, `expired`), reason and
    artefacts.
26. **Recovery after a crash.** Nothing of the run state is kept only in memory: after a crash of
    the holder or of Ferris IDEA the log alone gives it. A lease that ran out is an `expired`
    attempt that counts as failed from the lease's end, so its item waits for the backoff and may
    then be claimed again by anyone; the item keeps its stored state until then. A line that
    cannot be read is named as a problem and skipped; the others count. [GEN: leases instead of
    locks held by a process]
27. **One change at a time.** A change of the run state holds an advisory lock on the log while it
    reads the log, plans the change again, writes the item and appends its line; the system frees
    the lock when its process ends. So two claims at once, from one or two processes, take one
    lease. [rule 12]
28. **MCP.** `task_claim` (`key`, `lease`), `task_renew` (`key`, `lease`), `task_release` (`key`)
    and `task_end` (`key`, `result`, `reason`, `artefacts`) answer the line, the run state and the
    item's state afterwards and `approval_needed`; `dry_run` defaults to true and writes nothing;
    `dry_run: false` needs `ticket-write` and, when the model asks for one, the person's
    confirmation for that call. `task_runs` answers one item's run state with every attempt, or
    every item that has a run, newest change first, at most 100, with the problems of the log; it
    needs no right. Every answer carries `untrusted_data`; each tool has its row in the effect
    table and its call is logged. [ADR-0008]

## Acceptance criteria
- **AK-1** Given items with dependencies in several states, when the graph is read, then items
  with an open, cancelled, failed or missing dependency are `blocked`, items stored `ready` with
  every dependency done are in the ready set in the order of behaviour 6, closed items keep their
  state, and reading changes no file (behaviours 1, 2, 4, 6).
- **AK-2** Given an item and a new dependency that closes a cycle, when it is planned, then it is
  refused naming the cycle by keys in order; given a store whose files hold a cycle (as after a
  merge), when read, then the cycle is reported once through its smallest id and its items are
  blocked by it (behaviour 3).
- **AK-3** Given an item with an open dependency, when it is moved to `in_progress`, `in_review` or
  `done`, then the change is refused naming each open dependency; moving it to `assigned` or
  `blocked` is allowed; once the dependency is done the move to `in_progress` is allowed
  (behaviour 5).
- **AK-4** Given a chain and a side branch of unfinished items, when the critical path and the
  remaining depths are computed, then the path is the longest chain from the item to do first to
  the last, ties are broken as in behaviour 7, and done items do not count (behaviour 7).
- **AK-5** Given an item blocked through a chain, a cancelled dependency and a hand-set `blocked`
  state, when asked why it is blocked, then every reason is named in the fixed order and the root
  blockers are the first unfinished items of each chain (behaviour 8).
- **AK-6** (property) Given random sequences of creating items and adding and removing
  dependencies through the engine, when the event logs are replayed, then the rebuilt graph
  equals the graph of `item.toml`, every item reads `dependencies_verified: true`, and shuffling
  the lines of every event log gives the same rebuilt graph; given an `item.toml` edited by hand,
  the item reads `dependencies_verified: false` (behaviours 9, 10).
- **AK-7** Given dependencies added by a person, by an agent A and by an agent B, when agent A
  removes each, then only removing its own needs no confirmation; the others are refused by the
  model without confirmation and written with `approved_by` with it (behaviours 11, 13).
- **AK-8** Given an MCP client, when it calls `task_graph`, `task_ready` and `task_why_blocked`,
  then they need no right and carry `untrusted_data`; `task_depend` and `task_undepend` answer dry
  runs, refuse `dry_run: false` without `ticket-write`, refuse a cycle naming it, refuse removing
  a person's dependency without a window or on Deny and write it on Allow Once (behaviours
  12–18).

- **AK-9** v2: given an item waiting for an open dependency, when it is claimed, then the claim is
  refused by the start guard; given a ready item, then a claim takes a lease and moves it to
  `in_progress`, another identity's claim and renewal are refused, the holder renews, a lease of
  10 seconds is refused, an item assigned to someone else is refused, and the log is 0600
  (`task_runs::a_claim_takes_a_lease_under_the_start_guard`) (behaviours 19, 20).
- **AK-10** v2: given three failed attempts in a row, then each waits 60 and 120 seconds before the
  next claim (refused before), the item goes back to `ready`, the third makes it `failed` and
  claims are refused until a person reopens it, after which the count starts again
  (`task_runs::failures_retry_with_backoff_until_the_item_fails`) (behaviours 22, 23).
- **AK-11** v2: given a claim whose holder ends without a word, when the lease ran out, then the
  log alone gives an `expired` attempt counted as failed, the backoff, and a claim by another
  identity afterwards; the old holder cannot end it; a broken line is named and the others count
  (`task_runs::a_crash_loses_only_the_lease`) (behaviours 25, 26).
- **AK-12** v2: given a release, then the item is `ready` and nothing counts as failed; given a
  succeeded end with a commit and a branch, then the item is `in_review` and the attempt keeps
  them, a commit that is no hash is refused, and a further claim is refused
  (`task_runs::results_keep_their_artefacts`) (behaviours 21, 22, 24).
- **AK-13** v2: given eight claims of one item at once from separate handles of the log, then
  exactly one lease is taken and one line written (`task_runs::many_claims_at_once_take_one_lease`)
  (behaviour 27).
- **AK-14** v2: given an MCP client, then `task_runs` needs no right and carries
  `untrusted_data`, a dry-run claim writes nothing, `dry_run: false` needs `ticket-write`, and with
  it a claim, a second claim refused, a renewal and a failed end with an artefact are answered
  and kept (`it::task_runs::runs_are_claimed_and_ended_over_mcp` in `crates/mcp`) (behaviour 28).

## Out of scope
- Deadlines, estimates, durations and the critical path method with slack: the planning fields
  and the Gantt board of SPEC-0352 v4 (ROADMAP M20.3). Dependency types other than
  finish-to-start and lag: ROADMAP M20.3 (coordinator's decision of 2026-12-16); here every item
  counts as one step.
- Escalations to the owner role, handoffs and the decision log: messages of SPEC-0360 (ROADMAP
  M12.3); an attempt's handoff is written there and may name the attempt's artefacts.
- A lease per identity across workspaces, and retries scheduled by the engine itself: the engine
  only refuses an early claim; who claims again stays with the agents and people.
- Moving stored states automatically (for example `blocked` back to `ready` when the last
  dependency is done): reading never writes; an explicit command for a person may follow.
- A review by another identity as a guard of `done` (vision §3.2): with the identities of M12.1.
- Showing the graph and the run state in the window (graph state, ready set and reasons in the
  Tickets window, a graph view): ROADMAP M20.3 (coordinator's decision of 2026-12-16).
- Dependencies across stores and projects: ROADMAP M13.2.

## Known deviations from common trackers
- **D1** A cancelled or failed dependency keeps blocking until a person resolves it, instead of
  being dropped silently (behaviour 2).
- **D2** Work cannot start while a dependency is open, for every caller; trackers that only show
  "blocked by" allow it (behaviour 5).
- **D3** An agent cannot remove a dependency it did not add without a person's confirmation for
  that call (behaviour 13).
- **D4** The graph is checked by replaying its event log, so a hand edit or a merge shows as
  unverified instead of being taken as fact (behaviour 10).
- **D5** A lease that runs out counts as a failed attempt, and after three the work stops until a
  person looks at it, instead of being handed to the next worker without end (behaviours 23,
  26).
