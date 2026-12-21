# SPEC-0373: Tasks and dependencies across projects

- **Version:** 2 · **Date:** 2026-12-16 (v2: the guard of the other ticket tools for an agent
  with and without the right `portfolio`, the window's guard with the person's portfolio, the
  portfolio value's name `tasks.blocked_by_other_projects`; behaviours 15–17, AK-7, AK-8; v1:
  ROADMAP M13.2 after GO-5 — references to items of
  other projects resolved only through the person's portfolio, read-only snapshots with a
  staleness marker, the start guard and cycles across stores, replay; MCP, rights and window in
  behaviours 14–17)
- **Sources:** `GEN` (issue trackers that link work across repositories and projects; references
  by a stable identifier instead of a location; caches that say how old they are; fail closed
  when a source cannot be read); `STD` (cycles in a directed graph); ADR-0014 rules 2 and 7 (the
  task graph is deterministic code; one security model), ADR-0031 (project files never grant
  agents anything: a project file never says where another project lies), ADR-0034 decisions 1,
  3, 5 (one work item, its event log, who changed it), SPEC-0359 v2 (the task graph, its guard,
  replay, confirmation), SPEC-0352 (work items and stores), SPEC-0351 v7 behaviours 37–40 (the
  portfolio and the right `portfolio`), SPEC-0364 behaviour 1 (a workspace learns nothing about
  another without a grant). No observation of the reference: the reference has no task graph.
- **Feature matrix rows:** none (ROADMAP M13.2, AI-native phase after GO-5 of 2026-11-24).
- **Amends:** SPEC-0352 behaviour 7 ("`depends_on` names items of the same store") — an entry of
  `depends_on` may also be a reference to an item of another project (behaviour 1); SPEC-0359
  "Out of scope: dependencies across stores and projects".

## Purpose
Work in one project often waits for work in another: a client waits for a library's release, a
service for a schema change. SPEC-0359 keeps the task graph inside one store. This spec lets an
item depend on an item of another project the person works on, with the same guard, the same
replay and the same confirmation, without a project file ever deciding which folders on the
machine are read: the other project is found only through the person's own portfolio list.

## Behaviour

### References
1. A **reference** is an entry of `depends_on` written `<project>:<item id>`: the name of a
   project folder, a colon and the UUID of an item of that project's store. The name is 1 to 100
   characters without `/`, `\`, `:` or control characters and is not `.` or `..`; it is a name,
   never a path, and nothing joins it to a path. Input may give the item by its key
   (`<project>:<KEY>`, as SPEC-0352 behaviour 10 resolves keys); it is stored by id. An item has
   at most 20 references. [GEN, ADR-0031]
2. **Resolution only through the portfolio.** A reference's project is the folder of the
   person's portfolio (SPEC-0351 behaviour 37, `cockpit.toml` beside the grant file) whose folder
   name equals the reference's name. No other list, setting, environment value or project file
   is consulted. The reference **reads** as one of:
   - `found`: the project's store holds the item — its key, title, state and whether its state is
     verified by its event log (SPEC-0352 behaviour 13);
   - `not_read`: the portfolio was not read for this call;
   - `no_portfolio`: the portfolio file cannot be read, is damaged, or lies inside the workspace;
   - `unknown_project`: no folder of the portfolio has the name;
   - `ambiguous`: several folders of the portfolio have the name;
   - `own_project`: the name is the folder of the item's own project;
   - `unreadable`: the folder does not exist, or the choice of its store cannot be read;
   - `missing`: the store was read and has no readable item with that id.
   [ADR-0031 decision 1, rule 12: fail closed]
3. **Read-only.** The other project's store is the one the person chose for it (SPEC-0352
   behaviour 15) and is only read: nothing is written in it, and its items, keys and event logs
   are read as SPEC-0352 reads them. Each project is read at most once per snapshot, and only
   when a reference needs it. [rule 12]
4. **Staleness.** A snapshot is taken at a moment (`as_of`); every `found` reference carries it.
   A snapshot older than 60 seconds is **stale**: it is still shown, marked `stale`, but never
   counts for the guard (behaviour 6), which then asks to read again. [GEN]

### The graph and the guard
5. A reference is **satisfied** when it reads `found`, the item is `done`, its state is verified
   by its event log, and the snapshot is not stale. Every other reading keeps it open — a
   cancelled, failed or unverified `done` item included: across projects a hand-edited state
   does not unblock work (D2). [rule 12]
6. An item with an open reference has the graph state `blocked` (SPEC-0359 behaviour 4) and is
   never in the ready set. The start guard (SPEC-0359 behaviour 5) refuses moving it into
   `in_progress`, `in_review` or `done`, naming each open reference as `<project>:<KEY> (<state>)`
   or `<project>:<id> (<reading>)`, after the open dependencies of its own store. Without a
   snapshot every reference is `not_read` and the move is refused. [SPEC-0359 behaviour 5]
7. **Why blocked.** SPEC-0359 behaviour 8 names, after the missing dependencies, each open
   reference with its reading, by reference text; each is its own root blocker. A cycle across
   projects (behaviour 9) comes first, as SPEC-0359's cycles do.

### Changing references
8. **Adding** a reference needs a snapshot: the project must read `found` with the item, taken
   from a portfolio project other than the item's own; otherwise the change is refused naming the
   reading. A reference that exists already, or more than 20, is refused. Removing accepts the
   stored text or the same input form. A stored reference that no longer resolves is kept and
   blocks; it is not refused when other fields change. [SPEC-0359 behaviour 17]
9. **Cycles across stores.** When a change of `depends_on` is planned with a snapshot, the engine
   follows dependencies from the item through its own store and, by their references, through the
   stores of the portfolio, as read in the snapshot; a change that would close a cycle through
   another project is refused, naming it from the item back to it by keys, other projects' keys
   as `<project>:<KEY>`. On reading with a snapshot, an item on such a cycle is `blocked` by it.
   A project that cannot be read ends a path; its reference blocks on its own. [STD, SPEC-0359
   behaviour 3]
10. **Replay.** References are entries of `depends_on` like ids: the `created` and `depends_on`
    lines of the event log carry them, replay (SPEC-0359 behaviour 10) rebuilds them, and who
    added a reference (behaviour 11 there) decides whether an agent needs a person's confirmation
    to remove it (behaviour 13 there). [ADR-0034 decisions 3, 5]
11. **Older builds** read a reference as a missing dependency: the item is blocked there, and
    such a build refuses changes of the item. That is the safe direction.
12. Nothing in another project's item makes the engine start, assign or move work; its title is
    untrusted data (SPEC-0359 behaviour 18).
13. Every order — readings, reasons, cycles — depends only on reference texts, states, times and
    ids, never on titles.

### Agents and the window
14. **MCP `task_graph` with `across: true`** reads a snapshot and adds per item its references
    with their readings and `as_of`, `stale` and the cycles across projects. An agent sees
    another project's key, title and state only with the right `portfolio` (SPEC-0351 v7
    behaviour 40); without it each reference answers only its text, its project's name as written
    in the own item and whether it blocks. [SPEC-0364 behaviour 1, rule 12]
15. **MCP `task_depend` and `task_undepend`** accept a reference in `on`. Resolving it for an
    agent needs the right `portfolio` besides `ticket-write` for `dry_run: false`; without it the
    call is refused before any other project is read, so an agent cannot probe for items. The
    effect table row and the agent log line stay those of SPEC-0359 behaviour 17. **v2:** every
    other ticket tool (`ticket_update`, `task_claim` and the rest) takes a snapshot for the guard
    only when the agent holds the right `portfolio` without being asked (granted, or allowed
    "Always" in the session); otherwise its references read `not_read` and the guard refuses the
    move, which the person can make in the window. `task_graph` with `across: true` names the
    right in its agent log line when it shows details.
16. **Tickets window:** an item's detail lists its references under "Other projects", each as the
    guard names it (`<project>:<KEY> (<state>)` or the reading), in the warning colour when it
    blocks; they are read again with the item. A person's move in the window is checked with a
    snapshot of the person's own portfolio. [ADR-0009]
17. **Portfolio:** the portfolio table (SPEC-0351 behaviour 38) gains the column
    `tasks.blocked_by_other_projects` ("Blocked by other projects" in the window): the number of
    the project's open items with at least one reference that blocks, read with a snapshot of
    the portfolio; a store whose choice cannot be read leaves the value empty with its reason.
    [SPEC-0351 behaviour 38]

## Acceptance criteria
- **AK-1** Given a portfolio with projects A and B, when an item of A references an item of B by
  key, then it is stored as `B:<id>`; a name not in the portfolio, a name twice in it, A's own
  name, a path-like name and a missing item are refused naming the reading; reading B writes no
  file of B (behaviours 1–3, 8).
- **AK-2** Given an item of A that references an item of B, when B's item is not done, cancelled,
  or `done` without a verifying event log, or the snapshot is stale, then the item is `blocked`,
  is not ready, and the move to `in_progress` is refused naming the reference; when B's item is
  done and the snapshot fresh, the move is allowed (behaviours 4–7).
- **AK-3** Given a damaged portfolio file, a portfolio file inside the workspace, a folder that
  is gone and no snapshot at all, then every reference reads `no_portfolio`, `unreadable` or
  `not_read` and blocks (behaviours 2, 6).
- **AK-4** Given A's item a depending on `B:b` and B's item b depending on `A:a2`, when a2 is
  planned to depend on a, then the change is refused naming the cycle across both projects; given
  files that hold such a cycle, then reading marks a blocked by it (behaviour 9).
- **AK-5** Given references added and removed through the engine, when the event logs are
  replayed, then the rebuilt dependencies equal `item.toml` and are verified; an agent removing a
  reference a person added needs a person's confirmation (behaviour 10).
- **AK-6** Given more than 20 references or an existing one, then the change is refused; a stored
  reference that no longer resolves is kept when the title changes (behaviour 8).
- **AK-7** (MCP) `task_graph` with `across: true` answers each reference's text, project and
  whether it blocks, and another project's key, title, state and reading only with the right
  `portfolio`; `task_depend` with a reference is refused without it, answers a dry run and is
  written with it and `ticket-write`; `portfolio` counts `tasks.blocked_by_other_projects` until
  the other item is done (behaviours 14, 15, 17).
- **AK-8** (window) the Tickets window lists an item's reference as the guard names it, open
  while the other item is not done and no longer open once it is (behaviour 16).

## Out of scope
- Projects on remote hosts and projects not in the person's portfolio; another person's projects.
- Writing in another project: references only read it; changing an item there is done in that
  project.
- Watching other projects for changes: a snapshot is read when asked, and it says how old it is.
- Following another project's own dependencies for the critical path or the ready order: a
  reference counts as one open step.

## Known deviations from common trackers
- **D1** A project is found only through the person's own list, never through a path or URL in a
  shared file, so a cloned repository cannot make Ferris IDEA read other folders (behaviour 2).
- **D2** Across projects only a `done` that its event log verifies, read less than a minute ago,
  unblocks work (behaviours 4, 5).
- **D3** A reference that cannot be resolved blocks and says why, instead of being dropped
  (behaviours 2, 6).
