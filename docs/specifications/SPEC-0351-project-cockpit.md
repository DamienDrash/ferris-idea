# SPEC-0351: Project cockpit

- **Version:** 8 · **Date:** 2026-12-16 (v8: the `agents` tile answers each agent's success rate
  from the recorded outcomes of its change sets — kept, rejected or undone — over the period, with
  "no data" instead of a guess, a threshold on it and the rate on the tile in the window;
  behaviours 43–46, AK-22, AK-23); 2026-12-15 (v7: the right `portfolio`, off by default and granted
  only by the person, lets an agent that asks for `scope: all` read every project's numbers by
  folder name, without the reasons' texts, each such call logged — decided by the Project Owner
  on 2026-12-15, variant B; behaviour 40, AK-20); 2026-12-14 (v6: the portfolio — one table of the main values and
  hints of several projects the person chose, each computed with its own saved cockpit; an agent
  sees only its own workspace's row, and whether a right may widen that is open for the Project
  Owner's decision; behaviours 37–42, AK-19 to AK-21); 2026-12-14 (v5: the `agents` tile answers the recorded costs per
  currency and a budget per project with its share spent; a new `databases` tile counts the
  connections of the workspace and the statements of their query history, which keeps each
  statement's run time, with the slow ones and without any statement text; behaviours 29–36,
  AK-15 to AK-18); 2026-12-04 (v4: Customize in the Cockpit window sets the tiles'
  order and the thresholds; `waiting_approvals` counts the approvals the agent sessions of the
  workspace wait for, on every server; Export of the cockpit as CSV or Markdown; behaviours
  25–28, AK-12 to AK-14); 2026-12-01 (v3: the `agents` tile answers `inbox_open`, the number
  of open items of the agent inbox of SPEC-0363, and offers Open inbox; behaviour 14, AK-11);
  2026-11-25 (v2: the `flow` tile from the work items' event logs, the
  `agents` tile from the session history, the `pull_requests` tile from a connected GitHub
  repository with an offline snapshot, weekly time series, the tile choice and thresholds per
  project with hints, the MCP tool `cockpit_settings`, and the Cockpit tool window; behaviours
  13–24, AK-5 to AK-10); 2026-11-19 (v1, headless)
- **Sources:** ADR-0034 decision 8 (the cockpit: tiles with value, definition, sources, "not
  enough data"; the DORA keys; code and build KPIs) and decisions 5 and 6 of its open questions
  (no hosted services and no advisory download without the user); ADR-0007 (no telemetry: every KPI
  is computed on the machine, nothing is sent); ADR-0008 (every feature has an MCP tool);
  SPEC-0088 v3 behaviour 9 (the test history); SPEC-0098 (Ferris IDEA's inspections); v2:
  SPEC-0352 (work items and their event log), SPEC-0344 (session history), ADR-0025 (remote
  paths), ADR-0031 (project files never grant), ADR-0009 (look and feel), the GitHub REST API's
  public documentation for listing pull requests; `GEN` (flow metrics as Kanban practice defines
  them: throughput, lead and cycle time, WIP, flow efficiency; DORA
  keys as the DevOps research programme defines them; the OSV format for advisories; LCOV and
  Cobertura for coverage); v5: SPEC-0344 v5 (cost events), SPEC-0093 v3 behaviour 13 (the query
  history), ADR-0015 (budgets and limits), IMP-0372, `GEN` (ISO 4217 currency codes); v8: SPEC-0340 (change
  sets, their states and events). No observation of the reference: the reference has no project cockpit.
- **Feature matrix rows:** none (ROADMAP M20.4, after 1.0; owner's order of 2026-11-18).

## Purpose
One answer to "how is this project doing", computed on the machine from data that is already there:
the last test runs, Ferris IDEA's inspections, coverage reports, the advisories of a local copy against
the lockfiles, and Git (commits, open branches, deployments as tags). Every number carries its
definition, its sources and the time they were read. Where the data does not support a number, the
tile says so instead of guessing. v1 has no window view; the tool answers the tiles. v2 adds the
flow of the work items, the agents' sessions, open pull requests of a connected repository, time
series, the person's choice of tiles with thresholds, and the Cockpit tool window. v4 lets the
window set the order and the thresholds, counts waiting approvals and exports the cockpit.

## Behaviour

### Answer
1. The cockpit is computed `as_of` a time (seconds since the Unix epoch, default now) over a period
   of `period_days` (1 to 365, default 30) ending then. Records later than `as_of` are left out, so
   the same data and the same `as_of` give the same answer. [GEN]
2. The answer lists the tiles asked for (`tiles`, default all of behaviour 3), each with:
   - `id` and `title`;
   - `status`: `ok`, or `not_enough_data` with a `reason`;
   - `values`: named numbers, times and lists;
   - `definition`: what each value means;
   - `sources`: what was read, each with `kind`, a `path` or name, and the `time` of the data (the
     newest record used, a file's modification time, or `as_of` for what was computed at the call).
   The order is fixed, and lists are sorted. [ADR-0034]
3. The tiles of v1 are `tests`, `build`, `coverage`, `inspections`, `dependencies`, `git` and
   `delivery`. `not_available` names the KPIs of ADR-0034 that v1 does not compute, each with the
   reason:
   - flow KPIs and incidents wait for the tickets of ROADMAP M20.1/M20.2;
   - open pull requests need a connected hosting service, which is off by default (ADR-0034
     question 5);
   - agent KPIs wait for the session records of M19.10;
   - database KPIs are not in v1.
   [ADR-0034]
4. Nothing is sent over the network and nothing is recorded about the call (ADR-0007). The tool
   reads; it writes no file. [ADR-0007]

### Code and build
5. `tests`:
   - Source: the test history of this project in the user's settings folder (SPEC-0088 v3
     behaviour 9). A file counts when its name is the hash of this project and its configuration.
   - Values: per configuration the last run in the period (time and the counts passed, failed,
     errors, skipped); the runs in the period; the green share of the last 20 runs across all
     configurations (green: no failure and no error); the time since the last green run.
   - Without a run in the period: `not_enough_data`. Flaky tests need the commit of each run, which
     the history does not keep; they are not counted.
   [SPEC-0088, ADR-0034]
6. `build`: Ferris IDEA keeps no record of builds yet, so the tile is `not_enough_data`. It says so
   and points to the test runs and to a configured CI as later sources. [ADR-0034]
7. `coverage`:
   - Source: the newest coverage report of these files in the project: `lcov.info`,
     `coverage/lcov.info`, `coverage.lcov`, `target/coverage/lcov.info`, `coverage.xml`,
     `cobertura.xml`, `coverage/cobertura-coverage.xml`.
   - Line coverage in per cent with two decimals. LCOV sums `LF` and `LH`. Cobertura reads
     `line-rate` of the root `coverage` element.
   - The report's modification time is the source's time. Without a readable report:
     `not_enough_data`.
   [GEN, ADR-0034]
8. `inspections`:
   - Ferris IDEA's own inspections over the project's sources, as `inspect_code` runs them
     (SPEC-0098), at the call.
   - Values: problems by level and the ten inspection ids with the most problems (ties by id),
     with `checked_at` = `as_of`.
   - Inspections read the current files; they cannot look back to `as_of`.
   [SPEC-0098]
9. `dependencies`:
   - **Versions:** from the project's `Cargo.lock` (ecosystem `crates.io`) and `package-lock.json`
     (ecosystem `npm`, lockfile versions 2 and 3) at the root.
   - **Advisories:** from a local copy of OSV records in `<user cache>/osv/`: JSON files, one record
     each, in any subfolders; at most 100 000 files, each at most 1 MB. Ferris IDEA does not download
     this copy in v1; the user puts it there (ADR-0034 question 6).
   - **Match:** a package and version are affected when a record names its ecosystem and name, and
     the version is in `versions` or inside a `SEMVER` or `ECOSYSTEM` range of `introduced`,
     `fixed` and `last_affected` events.
   - **Values:** the affected packages with version, advisory ids and the first fixed version, and
     the counts by severity. Severity is `database_specific.severity`, else `unknown`.
   - **Untrusted text:** advisory texts (summary, details) are not answered; they are text from
     outside.
   - The newest record's `modified` time is the copy's date.
   - **No data:** without a copy or without a lockfile, `not_enough_data`.
   [ADR-0034, GEN, ADR-0023 rule 7]

### Git and delivery
10. `git`. Read from the repository through Ferris IDEA's Git library, never by running hooks:
    - the main branch: `main`, else `master`, else HEAD;
    - its commits in the period: count, authors, newest commit time;
    - the local branches whose tip is not reachable from the main branch: name and the time of
      its tip, oldest first, at most 50 named, all counted;
    - the remote-tracking branches not merged: count only.
    - The commit walk stops after 20 000 commits and says so.
    - Without a repository: `not_enough_data`.
    [GEN]
11. `delivery` (the DORA keys from Git):
    - **Deployment:** a tag matching `deploy_tags` (a pattern with `*`, default `v*`). Its time is
      the tag's creation time (tagger date, or the commit time for a lightweight tag).
    - **Deployment frequency:** deployments in the period per week, and the share of the period's
      weeks with at least one.
    - **Lead time for changes:** the median, over the commits first contained in a deployment in
      the period, of the deployment time minus the commit time. A commit is first contained in a
      deployment when no earlier deployment contains it; at most 20 000 commits per deployment.
    - **Failed deployment:** a deployment is a rollback when its commit is an ancestor of the
      commit of the deployment before it. That earlier deployment counts as failed.
    - **Change failure rate:** failed deployments in the period divided by the period's
      deployments.
    - **Failed deployment recovery time:** the median from a failed deployment to the next
      deployment.
    - **Limits:** without incidents (tickets, M20.2) failures are rollbacks only, and the tile
      says so. Fewer than two deployments up to `as_of` give `not_enough_data`.
    [ADR-0034, GEN]

### MCP
12. MCP `project_cockpit` with `as_of`, `period_days`, `tiles` and `deploy_tags` answers
    behaviours 2 and 3. It reads only and needs no right. Unknown tiles and values out of
    bounds are refused. [ADR-0008]

### Flow, agents and pull requests (v2)
13. `flow` from the workspace's ticket store (SPEC-0352): every item's state at a time is the one
    its event log reached by then (the `created` line, then `state` lines), so records after
    `as_of` are left out (behaviour 1). Values:
    - `throughput`: items that reached `done` in the period, and per week (two decimals);
    - `lead_time_median`: seconds from creation to `done`, over the items done in the period;
    - `cycle_time_median`: seconds from the first entry into `in_progress` to `done`, same items;
    - `wip`: items in `assigned`, `in_progress` or `in_review` at `as_of`, each with its key and
      the seconds since it entered that state, oldest first (at most 50 named, all counted);
    - `blocked`: items in `blocked` at `as_of` with key and age, and `blocked_seconds`, the time
      items spent in `blocked` inside the period;
    - `flow_efficiency`: time in `in_progress` divided by cycle time over the items done in the
      period, in per cent (format 1 has no stages marked "waiting");
    - `incidents`: items of kind `incident` created in the period;
    - `unverified`: items with an unverified state (SPEC-0352 behaviour 13), left out of every
      other value.
    Ticket keys only; titles are not answered. A store without items gives `not_enough_data`;
    medians without a done item in the period are `null` with the reason in `notes`.
    [ADR-0034 decision 8, SPEC-0352]
14. `agents` from the session history of this workspace (SPEC-0344): sessions started in the
    period, per client (its name without the version) the sessions, tool calls, calls that ended
    in an error and calls refused (a missing right or a person's Deny), and the check gates that
    failed. `waiting_approvals` is the number of questions open in the Ferris IDEA window now, as
    the window counts them; a server without a window answers `null` and says why. Without a
    session in the period: `not_enough_data`. **v3:** the tile also answers `inbox_open`, the
    number of open items of the agent inbox (SPEC-0363 behaviours 59–65: what agents need from or
    hand to the person, without the dismissed and the seen ones), counted from the session
    registry of the workspace and the ticket store on every server, with or without a window, and
    also when the tile has not enough data otherwise; in the Cockpit window selecting the tile
    offers **Open inbox**. [ADR-0034 decision 8, SPEC-0344, SPEC-0363 behaviour 64]
15. `pull_requests` comes only from a connected hosting service (ADR-0034 open question 5:
    off by default). v2 connects GitHub: the person sets, per project, the repository
    (`owner/name`, proposed from the `origin` remote) and the name of a keychain entry that
    holds a token; the token never enters a file, a log or an answer. A refresh — the window's
    Refresh, or `refresh: true` over MCP with the `http` right — asks GitHub's REST API for the
    open pull requests over HTTPS only, with the token, at most 300 (three pages), and keeps the
    answer as a snapshot (number, title, draft, author login, created time, the time of the
    fetch) in the user's cache folder, owner-only. Values: `open`, `drafts`, `age_median` and the
    oldest ten with number, age and draft, from the newest snapshot, with the snapshot's time as
    the source's time. Without a connection: `not_enough_data` "no connected service"; offline or
    on an error: the last snapshot with its date and the error in `notes`, or `not_enough_data`.
    Titles are untrusted text and answered as plain text. Nothing else is ever fetched.
    [ADR-0034 decisions 8 and question 5, ADR-0025, ADR-0007, rule 12]
16. `not_available` keeps only what v2 does not compute: databases, cost and budget, the agent
    success rate (needs change sets linked to items). **v8:** the success rate is computed
    (behaviour 43) and no longer named there. [ADR-0034]

### Choice, thresholds and time series (v2)
17. **Tile choice per project:** the person's choice — which tiles in which order,
    `period_days`, `deploy_tags` and the thresholds — lives in `cockpit.toml` beside the grant
    file, `[[workspace]]` per project path, written through a rename. A file of that name inside
    the workspace is ignored (ADR-0031). Without a choice every tile is shown in the order of
    behaviour 3 and v2. [ADR-0034 decision 8, ADR-0031]
18. **Thresholds** are set per value — `tests.green_share`, `coverage.line_coverage_percent`,
    `dependencies.affected`, `delivery.change_failure_rate`, `flow.wip`, `flow.blocked`,
    `flow.cycle_time_median`, `flow.throughput_per_week`, `agents.errors`,
    `pull_requests.open`, `pull_requests.age_median` — each with a `min` or a `max`; a list counts
    by its length, a missing or `null` value never gives a hint. A value beyond
    its threshold gives a **hint** in the answer: tile, value, the value, the threshold and a
    sentence ("WIP 7 is above 5"). Hints show in the window on the tile in the palette's warning
    colour; they never notify outside the window. [ADR-0034 decision 8, ADR-0007]
19. **Time series:** with `series`, each tile that has one answers weekly points over the period,
    oldest first, each with the week's start and the value: `tests` the green share of the week's
    runs, `flow` throughput, cycle time median, WIP and blocked at the week's end, `agents`
    sessions and tool calls, `delivery` deployments. A week without data has `null`. The same
    data and `as_of` give the same series. [ADR-0034 decision 8]

### MCP and the window (v2)
20. MCP `project_cockpit` gains the tiles `flow`, `agents` and `pull_requests`, `series` (default
    false) and `refresh` (pull requests; needs `http`), answers `hints`, and uses the saved
    choice when `tiles` is not given. `cockpit_settings` answers the saved choice and changes it
    with `tiles`, `period_days`, `deploy_tags`, `thresholds` and `github` (repository and
    keychain entry name): a dry run unless `dry_run: false`, which needs the `settings` right.
    [ADR-0008]
21. **The Cockpit tool window** (View › Tool Windows, Find Action, `tool_windows` id `cockpit`):
    the chosen tiles in a grid, in the saved order. A tile shows its title, its main value, a
    sparkline of its series, the hint when a threshold is crossed, or "Not enough data" with the
    reason. Selecting a tile shows its values, definition and sources with their times as plain
    text. Refresh computes in the background; Customize opens the choice of tiles, their order,
    the period and the thresholds. [ADR-0034 decision 8]
22. **Look and feel** follow ADR-0009: tiles are panels on the window's background with the title
    in the muted text colour, the main value in the text colour, sparklines in the accent colour,
    hints in the warning colour; colour is never the only sign (the hint's sentence stands on the
    tile). Every control and tile has a name and a test id in the semantic tree. [ADR-0009]
23. **Reading only:** computing the cockpit writes nothing but the pull request snapshot of a
    refresh; nothing is sent anywhere except the GitHub request of behaviour 15. [ADR-0007]
24. **Performance:** the tiles are computed off the UI thread; flow and agents for 2,000 items and
    500 sessions in under one second on the reference machine. [GEN]

### The window's choice, waiting approvals and export (v4)
25. **Customize** (behaviour 21) also sets the order and the thresholds: the chosen tiles stand in
    their order, each with ↑ and ↓ (the first has no ↑, the last no ↓), and every move is saved
    at once (behaviour 17). Below them, one row per value of behaviour 18 that belongs to a chosen
    tile: its name, a choice of None, Min and Max, and a number. Apply Thresholds checks every
    row — a finite number not below 0; at most 100 for a share or a per cent value; a whole number
    for a count — and saves them together, as `cockpit_settings` does; a wrong number is named
    with its value and nothing is saved. A threshold of a tile chosen off is kept, not shown.
    After a save the cockpit is computed again (behaviour 24). [ADR-0034 decision 8]
26. **`waiting_approvals`** (behaviour 14) is the number of approval requests the agent sessions of
    this workspace wait for now in this process: the permission requests of hosted agents
    (SPEC-0348) and Claude Code sessions in Needs approval (SPEC-0363 behaviour 7), counted from the
    session registry the window and the MCP server share. Every server answers it, with or
    without a window, 0 when nothing waits; it replaces v2's `null`. Approvals asked of a person
    for MCP calls of an outside client are not counted (they are answered at once or time out).
    The `agents` tile with `waiting_approvals` above 0 says "n approvals waiting" on the tile and
    `agents.waiting_approvals` takes a threshold. [SPEC-0363 behaviour 7, SPEC-0348]
27. **Export ▾** in the Cockpit window's toolbar offers Copy as CSV, Copy as Markdown, Save as CSV…
    and Save as Markdown… of the cockpit as computed last, in the formats and with the guards of
    SPEC-0352 v6 behaviours 87 and 88: a table of the values (tile, value, the value as text,
    definition), a table of the hints (tile, value, the value, threshold, sentence), a table of the
    tiles without enough data (tile, reason) and, with series, a table of the weekly points (tile,
    series, week, value). Sources' paths and times are left out (they name the user's folders).
    MCP: `board_export` with `board: cockpit` (SPEC-0352 v6 behaviour 89). [ADR-0007, rule 12]
28. Nothing of an export leaves the machine; Copy uses the clipboard and Save the file the person
    chose. [ADR-0007]

### Costs, budget and databases (v5)
29. **Costs:** the `agents` tile reads the `cost` events (SPEC-0344) of the sessions of behaviour
    14 and answers `cost`, one entry per currency, in micro-units: `priced` (a price Ferris IDEA
    knows), `estimated` (the agent's own estimate) and `not_billed` (the agent says the step is not
    billed per token, as on a subscription), and `input_tokens`, `output_tokens` and
    `unpriced_steps` (cost events without a price) over all of them. Amounts of different
    currencies are never added or converted: there is no exchange rate on the machine and none is
    downloaded (ADR-0007, ADR-0034 question 6). Without a cost event in the period `cost` is empty
    and the tile says "No cost recorded"; with only unpriced steps it says "n steps without a
    price". With `series`, `cost` has weekly points (priced plus estimated, micro-units) when the
    period has exactly one currency, otherwise no series and the reason "costs in n currencies".
    [SPEC-0344, ADR-0007]
30. **Budget:** `cockpit.toml` (behaviour 17) keeps at most one `budget` per project: `amount`
    (a positive decimal number with at most 2 places, at most 1 000 000), `currency` (three
    capital letters, ISO 4217 form) and `period` (`week`, Monday to Sunday, or `month`, the calendar
    month), both in UTC as the other tiles count. The `agents` tile then answers `budget`:
    amount, currency, period, its start, `spent` (priced plus estimated costs of that currency
    from the period's start until `as_of`; `not_billed` costs do not count), `share` (spent of
    amount in per cent, two places), `includes_estimates` and `other_currencies` (the number of
    currencies whose costs the budget does not see). The budget's period is its own and does not
    follow the tile's `period_days`. [ADR-0034 decision 8]
31. **The budget's hint:** `agents.budget_share` is a threshold value of behaviour 18 (a share,
    `max` only). With a budget and no threshold of its own, the hint comes at 100 per cent:
    "Budget spent: 104.20 of 100.00 EUR this month". A budget informs; it never stops, slows or
    refuses an agent — limits that act are M12.6 (ADR-0015) and out of scope. Costs of other
    currencies never count towards it. [ADR-0007, ADR-0015]
32. **`cockpit_settings`** takes `budget` (an object as in behaviour 30, or `null` to remove it)
    and answers it; a wrong amount, currency or period is named with its value and nothing is
    saved. In the window, Customize has a Budget row — amount, currency, Week or Month, Apply and
    Remove — checked the same way. [ADR-0008]
33. **Query run time:** the query history of a connection (SPEC-0093 v3 behaviour 13) keeps each
    statement's run time in milliseconds, from the start of its execution until its result or
    error came back, as `ms`; entries written before v5 have none. Nothing else of the history
    changes: statements with a secret are still never written down (IMP-0372).
    [SPEC-0093, IMP-0372]
34. **The `databases` tile** (id `databases`, after `agents` in the order of behaviour 3):
    `connections` (the connection profiles of the workspace's `.ferris-idea/connections.toml`),
    `by_kind` (their number per database kind), `used` (connections with a statement in the
    period), `statements` and `failed` (the history entries in the period and those that ended in
    an error), `slow` (entries whose `ms` is at least `slow_ms`), `untimed` (entries without
    `ms`), `run_time_median` (milliseconds over the timed entries) and `slowest`: up to five
    entries, slowest first, each with the connection's name, `ms`, the time it ran and the
    statement's first keyword (`SELECT`, `UPDATE`, …) only. A run of a statement again keeps only
    its newest time (SPEC-0093 behaviour 13), so `statements` counts entries, not executions; the
    definition says so. `slow_ms` is a setting of the project in `cockpit.toml`, 1 to 600 000,
    1 000 by default. Without a profile the tile says "No database connection in this project";
    with profiles and no entry in the period "No statement in the period". The sources are the
    profiles file and the history folder with its newest time. [SPEC-0093, ADR-0034 decision 8]
35. **No statement text** leaves the history for the cockpit: not in the tile, the detail, the
    MCP answer, the hints nor the export of behaviour 27 — a statement can hold personal data as a
    literal. Connection names are the profiles' own names; hosts, users and secrets of a profile
    are never read for the tile. The tile opens no connection and runs nothing on a database.
    [rule 12, ADR-0007]
36. **Thresholds and series of `databases`:** `databases.slow`, `databases.failed` and
    `databases.run_time_median` take a threshold (behaviour 18); with `series` the tile has weekly
    `statements` and `slow`. `board_export` with `board: cockpit` includes the tile's values like
    every other tile's, and `slowest` as its rows without statement text. [ADR-0034 decision 8]

### The portfolio (v6, M20.6)
37. **The portfolio** is the person's list of projects in `cockpit.toml` (behaviour 17), a
    top-level `portfolio` with at most 50 project folders. A folder that no longer exists stays in
    the list and its row says "Folder not found". The list is the person's, never a project's
    (ADR-0031). [ADR-0034 decision 8]
38. **A row per project:** its folder's name and, from its cockpit computed with that project's
    own saved choice (period, tags, thresholds, budget; behaviours 17, 30) as of the same time,
    one column per value: `tests.green_share`, `coverage.line_coverage_percent`,
    `dependencies.affected`, `delivery.deployment_frequency_per_week`, `flow.throughput`,
    `flow.wip`, `flow.blocked`, `agents.sessions`, `agents.budget_share`, `databases.slow`,
    `pull_requests.open`, and `hints`, the number of its hints. A value its cockpit does not have
    is empty, with the tile's reason in the detail; nothing is guessed. Rows stand in the list's
    order. The projects are computed one after another in the background, each with the limits of
    behaviour 1; nothing is sent (ADR-0007). [ADR-0034 decision 8, ADR-0007]
39. **The window:** the Cockpit window's toolbar has **Portfolio**, which shows the table instead of
    the tiles: one row per project with its values, a row's hints in the warning colour, and
    Add This Project and Remove on the selected row; the list is saved at once. A row's detail
    names each empty value's reason. Export (behaviour 27) exports the table shown, without
    paths. [ADR-0009]
40. **MCP `portfolio`** answers the rows of behaviour 38 with `as_of` as `project_cockpit` takes
    it. By default (`scope: own`) an agent sees only the row of the server's own workspace when
    the portfolio lists it; the other projects are left out without their names or paths, and the
    answer says only how many there are (`not_shown`). **v7:** with `scope: all` it asks for every
    row; that needs the right `portfolio` (SPEC-0053 v14), which is off by default and only the
    person grants: in the window's question for that call, or for the workspace with "Always";
    without a window nobody is asked and the call is refused. With it the answer holds every row
    of the list, each named by its folder's name, never a path; another project's row holds only
    its numbers and hint count, not the reasons' texts (they may quote that project's files or
    connections, `reasons_withheld`), and a folder name that looks like a secret is shown as
    "project n". Every such call is a line of the agent log that names the right (SPEC-0053
    behaviour 11). The answer says which (`scope`: `own` or `all`). The full table stays the
    person's, in the window. *Decided by the Project Owner on 2026-12-15, variant B:* a right of
    its own, off by default. Changing the list over MCP
    (`add_this_project`, `remove_this_project`) concerns only the server's own workspace, needs the
    `settings` right and is a dry run unless `dry_run=false`. Rows name a project by its folder's
    name. [rule 12, SPEC-0053, ADR-0025, ADR-0031, ADR-0008]
41. **Exports:** `board_export` with `board: portfolio` in CSV, Markdown and PDF (SPEC-0352 v9)
    holds the table of the granted rows with folder names, not paths. [SPEC-0352 v6, v9]
42. The portfolio of 50 projects is computed in the background and shows each row as it comes;
    the window stays responsive. [ADR-0009]

### The agents' success rate (v8)
43. **Outcome of a change set:** the `agents` tile reads the change sets of the workspace
    (SPEC-0340, their records in `.ferris-idea/change-sets/`) and replays each set's events up to
    `as_of`. A file's state is that of its last event that names it: `apply` and `collect`
    (written to the workspace) make it applied, `reject` rejected, `undo` undone; `begin`, `edit`,
    `integrate` and `not collected` change no file's state. A set's outcome at `as_of` is:
    - `undone` when one of its files is undone (the change was rolled back);
    - else `kept` when one of its files is applied;
    - else `rejected` when one of its files is rejected;
    - else `open`: nothing of it was decided yet.
    A set belongs to the period when its last event at or before `as_of` lies in the period. Its
    agent is the set's `agent` (the MCP client, unless the agent named itself), by the name without
    its version, as `by_client` counts the sessions. Records that cannot be read are left out.
    The sets are the source rather than the work items: a set's own record says whether its change
    stayed, while an item that reached `done` says nothing about whose change was kept.
    [SPEC-0340, GEN]
44. **Success rate:** the tile answers `success` with `kept`, `rejected`, `undone` and `open`
    (counts of the sets of the period), `rate` (kept of kept, rejected and undone, in per cent with
    two places) and `by_agent`, the same per agent, and `success_rate`, the rate of all agents.
    Open sets never count in a rate. Without a decided set in the period `rate` and `success_rate`
    are `null` and `success.reason` says "no change set was decided in the period"; nothing is
    estimated or carried over from another period. An agent without a decided set has `rate`
    `null`. `success` is answered with or without a session in the period, like `inbox_open`
    (behaviour 14). The sources name the change-set folder with the time of the newest event used.
    [ADR-0034 decision 8]
45. **Threshold:** `agents.success_rate` takes a threshold (behaviour 18), a per cent value of at
    most 100 in Customize (behaviour 25); below a `min` the hint reads "Agents: success rate 50 is
    below 80". [ADR-0034 decision 8]
46. **The window:** the `agents` tile's main value adds the rate when it is known: "3 sessions,
    75 % success" (with waiting approvals after it); the detail lists `success` as every value.
    [ADR-0009]

## Acceptance criteria
- **AK-1** `crates/mcp/tests/it/cockpit.rs`: `tests_coverage_and_inspections`:
  - a test history of two configurations, with a run after `as_of` left out;
  - green share and the time since the last green run;
  - an LCOV and a Cobertura report;
  - inspections counted by level;
  - an empty project gives `not_enough_data` with reasons;
  - the `build` tile is always `not_enough_data`.
- **AK-2** `cockpit.rs`: `dependencies_from_a_local_advisory_copy`: `Cargo.lock` and
  `package-lock.json` matched against OSV records with `versions`, `SEMVER` and `ECOSYSTEM` ranges
  and `last_affected`. An unaffected version is not listed, and a fixed version is named. No
  advisory text is answered.
- **AK-3** `cockpit.rs`: `git_and_delivery_from_a_repository`: a repository built in the test:
  - commits in the period;
  - an unmerged branch;
  - four `v*` tags with one rollback, giving frequency, lead time, change failure rate and
    recovery time with their exact values;
  - fewer than two tags give `not_enough_data`.
- **AK-4** `cockpit.rs`: `the_tool_is_deterministic_and_reads_only`:
  - two calls with the same `as_of` answer the same;
  - every tile has a definition and sources with times;
  - unknown tiles and `period_days` out of bounds are refused;
  - the workspace and the settings folder are unchanged.

- **AK-5** `crates/mcp/tests/it/cockpit.rs`: `flow_from_the_event_log`: a store with items moved
  through their states on given days: throughput, lead and cycle time medians, WIP and blocked
  with ages, blocked time, flow efficiency and incidents have their exact values; an event after
  `as_of` is left out; an unverified item is counted apart; an empty store gives
  `not_enough_data` (behaviour 13).
- **AK-6** `cockpit.rs`: `agents_from_the_session_history`: sessions of two clients with calls,
  errors, refusals and a failed gate: the counts per client; `waiting_approvals` is `null` without
  a window; no session gives `not_enough_data` (behaviour 14).
- **AK-7** `cockpit.rs`: `pull_requests_from_a_snapshot`: without a connection
  `not_enough_data`; with a snapshot its values and date; a refresh without `http` is refused;
  the token is in no answer and no file (behaviour 15).
- **AK-8** `cockpit.rs`: `choice_thresholds_and_series`: a saved choice orders the tiles, a
  `cockpit.toml` inside the workspace is ignored, crossed thresholds give hints with their
  sentence, and weekly series have their values and `null` for empty weeks; `cockpit_settings` is a
  dry run by default and needs `settings` (behaviours 17–20).
- **AK-9** `crates/workbench/tests/it/cockpit.rs`: the Cockpit window opens from its action, shows
  the chosen tiles with values, a hint and a "Not enough data" tile, and is known to
  `tool_windows` as `cockpit` (behaviours 21, 22).
- **AK-10** the existing AK-1 to AK-4 hold with the new tiles chosen off (behaviour 3).
- **AK-11** `cockpit.rs`: `cockpit_agents_tile_counts_the_inbox`: a store with a question to the
  person and an item assigned to the person by an agent gives `inbox_open` 2, also without a
  session in the period; after one of them is dismissed in the inbox it gives 1 (behaviour 14 v3,
  SPEC-0363 AK-33).

- **AK-12** `crates/workbench/tests/it/cockpit.rs`: Customize moves a tile down and up and the
  order is saved and shown; a threshold set in the rows is saved and gives its hint after the
  computation; a wrong number (negative, above 100 for a share, not a number) is named and nothing
  is saved (behaviour 25).
- **AK-13** `crates/mcp/tests/it/cockpit.rs`: `waiting_approvals_counts_the_sessions`: without a
  session it is 0 without a window; a hosted test agent that asks for a permission makes it 1, and
  its threshold gives a hint (behaviour 26).
- **AK-14** `crates/mcp/tests/it/cockpit.rs` and the window test: `board_export` with
  `board: cockpit` answers the tables of behaviour 27 in both formats with no path of the settings
  folder; Export › Copy as Markdown in the window puts the same text on the clipboard (behaviours
  27, 28).
- **AK-15** `crates/mcp/tests/it/cockpit.rs`: a session history with cost events in EUR (priced,
  estimated, not billed, one without a price) and one in USD answers `cost` per currency with the
  right parts and `unpriced_steps` 1, and no sum across currencies; without cost events `cost` is
  empty (behaviour 29).
- **AK-16** same file: `cockpit_settings` saves a budget of 10.00 EUR per month and refuses an
  amount of 0, a currency `eur` and a period `day` by name; the `agents` tile answers `spent`
  and `share` of this month's EUR costs without the not-billed ones and gives the hint above
  100 per cent; a budget never changes what an agent may do (behaviours 30–32).
- **AK-17** `crates/database` tests: a recorded statement keeps its `ms`; an entry of a file
  written before v5 loads without it (behaviour 33).
- **AK-18** `crates/mcp/tests/it/cockpit.rs`: a workspace with two profiles and a history with a
  slow, a failed and an untimed entry answers `connections` 2, `slow` 1, `failed` 1, `untimed` 1
  and `slowest` with the first keyword only; no answer, hint or export holds the statement's
  text; without profiles the tile says why (behaviours 34–36). The window test shows the tile and
  the Budget row of Customize (behaviour 32).
- **AK-19** `crates/mcp/tests/it/cockpit.rs` (the computation the window uses): a portfolio of three projects — one with tickets
  and a threshold, one without data, one folder removed — answers three rows in the list's order
  with the values of each project's own cockpit, empty values with reasons, the hint count, and
  "Folder not found" (behaviours 37, 38).
- **AK-20** same file: with two listed projects, the server of one of them answers one row and
  `not_shown` 1, and neither the name nor the path of the other; `add_this_project` without the
  `settings` right is refused, with it a dry run answers and `dry_run=false` saves; v7: `scope:
  all` without the right `portfolio` is refused, with it every row is answered by folder name,
  `not_shown` 0, no path and another project's reasons withheld (behaviour 40).
- **AK-21** the window test: Portfolio shows the rows, Add This Project and Remove change the saved
  list, and Export › Copy as Markdown holds the table without paths (behaviours 39, 41).
- **AK-22** `crates/mcp/tests/it/cockpit.rs`: `v2::agents_success_rate_from_the_change_sets`: sets
  of two agents — applied; applied then undone; applied with an `undo` after `as_of`; rejected;
  only proposed; applied before the period — answer `kept` 2, `rejected` 1, `undone` 1, `open` 1,
  `rate` 50, 66.67 for the one agent and 0 for the other, and the set before the period not at all;
  without a set `rate` and `success_rate` are `null` with the reason, also without a session;
  `not_available` no longer names the success rate; a `min` threshold on `agents.success_rate`
  gives its hint (behaviours 43–45).
- **AK-23** `cockpit_model::tests`: the `agents` main value with a rate reads "3 sessions, 75 %
  success", without one "3 sessions"; a threshold row for `agents.success_rate` above 100 is
  refused (behaviours 45, 46).

## Out of scope
- **Connected services:** hosted CI runs and deployments; pull requests of hosts other than
  GitHub (GitLab and others) (M20.5, ADR-0034 question 5).
- **Incidents in the DORA keys:** failures from incidents linked to a deployment; v2 counts
  incidents in `flow` only.
- **Stages marked "waiting"** for flow efficiency (they come with Kanban stages, SPEC-0352).
- **Advisory copy:** downloading the OSV copy (ADR-0034 question 6).
- **Agents and databases:** v5: limits that stop or slow an agent
  when a budget is spent (M12.6, ADR-0015); converting currencies; the load of a database server
  and its own statistics (`pg_stat_statements` and the like), which need a connection.
- **Exports:** v6 has PDF (SPEC-0352 v9) and the portfolio. Tasks and dependencies across
  projects (M13.2), opening a project from its row, and a portfolio of projects on remote hosts.

## Known deviations from the reference
None: the reference has no project cockpit.
