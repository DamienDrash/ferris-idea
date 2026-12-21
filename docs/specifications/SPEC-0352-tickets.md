# SPEC-0352: Tickets for people and agents — data model, storage, agent rights, search

- **Version:** 9 · **Date:** 2026-12-14 (v9: PDF as a third export format, written by Ferris
  IDEA itself as text pages without scripts, links, forms or attachments, in the window and over
  `board_export`; behaviours 129–133, AK-44 and AK-45); 2026-12-13 (v8: the rest of M20.2 — attachments as files in the
  item's folder, copied in by a person or an agent, scanned for secrets, never opened or run;
  costs of the linked agent sessions per currency from the session history and the results of
  linked test runs from the test history, unknown values never shown as zero; findings filed by
  agents with a fingerprint, so the same finding found again comments the open item instead of
  filing it twice; MCP `ticket_attach`, `ticket_finding`, `link_session`; behaviours 117–128,
  AK-40 to AK-43); 2026-12-07 (v7: the rest of M20.3 — stages over adjacent Kanban
  columns with their own WIP limit, ranks as a planning field with reordering by dragging, and
  four more boards over the same items: Scrumban (Kanban over an iteration with a backlog column
  and a planning trigger), Lean (flow metrics as the cockpit counts them, value stream, cycle
  times, Kaizen board), To do (a checklist in rank order with the Gantt bars beside it) and
  Roadmap (epics and milestones on a time scale); baselines of the Gantt schedule with their
  variance; MCP `ticket_lean`, `ticket_roadmap`, `gantt_baseline`, `rank_before`/`rank_after` in
  `ticket_update`, `set_stages`/`set_ready_trigger` in `ticket_board`, `baseline` in
  `gantt_schedule`; behaviours 91–116, AK-32 to AK-39);
  2026-12-04 (v6: the burnup as its own chart on the Scrum board,
  dependency arrows on the Gantt board, the cumulative flow diagram as the sixth board Flow with
  MCP `ticket_flow`, and the export of every board as CSV or Markdown — Export in the window, MCP
  `board_export`, cells that cannot run as spreadsheet formulas, Markdown that cannot add links or
  HTML; behaviours 80–90, AK-27 to AK-31; M20.3, first part of M20.6);
  2026-12-01 (v5: agents work on items from the Tickets window —
  "Work on this with an agent ▸" in the detail, the linked sessions on the detail and the board
  card, Open inbox in the toolbar, as SPEC-0363 behaviour 63 asks; behaviours 76–79, AK-26);
  2026-11-25 (v4: planning fields `estimate`, `iteration`, `start`,
  `due`, `duration` and `urgent`, iterations as files of the store, the choice of board per
  workspace, and three more boards over the same items: Scrum (backlog, iteration, burndown and
  burnup, velocity, carry-over), Gantt (schedule by the critical path method over the
  dependencies, slack, the critical path highlighted, milestones, late items) and the Eisenhower
  matrix; MCP `ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`, `iteration_save`, the new
  fields in `ticket_update` and the board choice in `ticket_board`; behaviours 56–75, AK-19 to
  AK-25); 2026-11-24 (v3: editing in the Tickets window by a person — New, Edit
  of kind, title, priority, assignee, labels and description, Comment, Move to along the transition
  table, saving only the fields the person changed — and the first board, Kanban: one column per
  state, drag between columns as a change of state through the table with refused moves explained,
  WIP limits per column as a warning, swimlanes by assignee or kind, the list's filter and Show
  Closed shared, board settings in the user's settings folder, the MCP tool `ticket_board` and
  `kind` in `ticket_update`; behaviours 37–55, AK-13 to AK-18); 2026-11-24 (v2: a first Tickets tool
  window, read-only: the workspace store's items newest first with key, kind, title, state, priority
  and assignee, open items by default with Show Closed, a typed filter that uses the search of
  behaviour 24, the selected item's fields, description and comments as plain text beside the list,
  reloading while it is shown, notes for problems and the store; opened from View › Tool Windows,
  Find Action and the MCP tool `tool_windows`; behaviours 30–37, AK-10 to AK-12); 2026-11-18 (v1)
- **Sources:** `GEN` (issue trackers and task graphs: kinds, states with a transition table,
  priority, assignee, labels, comments, dependencies, links to version control; time-ordered
  identifiers; line-oriented text formats that merge well; v9: `STD` ISO 32000-1 (PDF 1.4
  subset: pages, the standard 14 fonts, WinAnsiEncoding); v3: the boards of hosted trackers and
  IDE task boards as their public documentation describes them — one column per status with its
  count and an optional limit, swimlanes by a field, a card moved to another column changes its
  status; v4: Scrum, Gantt and Eisenhower boards as common planning practice and the public
  documentation of hosted trackers describe them — a ranked backlog, time-boxed iterations,
  remaining and finished work per day, velocity as finished estimates per iteration, the
  critical path method with earliest and latest start and slack, milestones as zero-length
  items, the four quadrants of importance and urgency; v7: Kanban stages that span several
  statuses, ranked backlogs ordered by hand, Scrumban's planning trigger (order point), Lean's
  lead and cycle time, value stream and flow efficiency, percentiles of cycle times, Kaizen
  boards for improvements, roadmaps of epics and baselines of a schedule as common practice and
  the public documentation of hosted trackers describe them; v8: attachments of hosted trackers,
  fingerprints that group repeated findings of code scanners); `STD` (UUID version 7 of RFC 9562,
  Crockford Base32, JSON Lines, TOML 1.0, Git's built-in `union` merge driver); ADR-0034 (tickets,
  boards and the project cockpit, accepted with this spec), ADR-0014 rule 2 (task graph),
  ADR-0021 (envelope; amended by ADR-0034 decision 3), ADR-0023 rules 7 and 12 (untrusted content),
  ADR-0031 (project files never grant agents), ADR-0008 (an MCP tool per feature), SPEC-0053
  (agent rights, grant file, agent log, the question in the window). No observation of the
  reference: the reference's own task feature connects to external trackers and is not copied.
- **Feature matrix rows:** none (ROADMAP M20.1 and the core of M20.2, after 1.0; owner's order of
  2026-11-17).

## Purpose
People and agents need one place for the work of a project: a person writes a bug, an agent files
what it found, both comment and move the item along, and the task graph of M12.2 later works from
the same items. This spec fixes the work item (ADR-0034 decision 1) as format 1: its fields, its
states and their transition table, its files on disk, who may change what, and how items are
found. It covers the ticket model, its store, full-text search, the MCP tools and (v2) a
Tickets tool window, read-only in v2; v3 adds editing by a person in the window and the first
board, Kanban (M20.3); v4 adds the planning fields, iterations and the Scrum, Gantt and
Eisenhower boards (M20.3); v6 adds the burnup chart, the Gantt arrows, the cumulative flow
diagram (M20.3) and the export of the boards as CSV and Markdown (first part of M20.6); v7 completes
M20.3 with stages, ranks, Scrumban, Lean, the to-do list with Gantt, the roadmap and baselines;
v8 completes M20.2 with attachment files, costs and test runs of an item and findings filed by
agents. The cockpit
follows in M20.4 (SPEC-0351).

## Behaviour

### The work item
1. A work item has an `id`, a `kind`, a `title`, a `description`, a `state`, a `priority`, an
   optional `assignee`, `labels`, an optional `parent`, `depends_on`, `links`, acceptance
   `criteria`, `created`, `created_by` and its comments. [GEN, ADR-0034 decision 1]
2. **Kinds** (closed list in format 1): `task`, `bug`, `finding` (what an agent or an inspection
   found), `question`, `epic`, `milestone`, `incident`, `improvement`. A project adds labels, not
   kinds. [ADR-0034 decision 1]
3. **States** and their transition table, the same for every view and every caller:

   | From | To |
   |---|---|
   | `proposed` | `ready`, `blocked`, `cancelled` |
   | `ready` | `proposed`, `assigned`, `in_progress`, `blocked`, `cancelled` |
   | `assigned` | `ready`, `in_progress`, `blocked`, `cancelled` |
   | `in_progress` | `ready`, `assigned`, `in_review`, `blocked`, `failed`, `cancelled` |
   | `in_review` | `in_progress`, `done`, `failed`, `cancelled` |
   | `blocked` | `proposed`, `ready`, `assigned`, `in_progress`, `cancelled` |
   | `failed` | `ready`, `in_progress`, `cancelled` |
   | `done` | `ready` (reopen) |
   | `cancelled` | `proposed` (reopen) |

   A new item starts in `proposed`. Every other change of state is refused with the states it
   may go to. Guards: `assigned` needs an assignee; `done` needs every acceptance criterion met.
   [GEN, vision §3.2, ADR-0034 decision 1]
4. **Priority:** `low`, `normal` (default), `high`, `critical`. [GEN]
5. **Assignee and actors** are written `person:<name>` or `agent:<name>`; the name has 1 to 80
   characters without control characters. Every change records its actor. For a call over MCP the
   actor is `agent:<client name>` as the client named itself. [GEN]
6. **Links** have a kind and a target: `branch`, `commit` (7 to 64 hexadecimal digits),
   `pull-request`, `change-set`, `test-run`, `agent-session`, `ticket` (another item of the
   store, by id) and `attachment` (a path relative to the workspace without `..`, or an `https://`
   address). Attachments are references only: Ferris IDEA never fetches, opens or runs them for an
   agent. A target has 1 to 500 characters without control characters; at most 100 links.
   [ADR-0034 decisions 2 and 6, ROADMAP M20.2]
7. **Dependencies and parent:** `depends_on` and `parent` name items of the same store by id;
   an unknown item, the item itself and a cycle (through `depends_on`, or through `parent`) are
   refused. [GEN, ADR-0034 decision 7]
8. **Bounds:** title 1 to 200 characters on one line; description up to 64 KiB; comment 1 byte to
   64 KiB; at most 20 labels of 1 to 40 characters without white space or control characters; at
   most 50 criteria of 1 to 500 characters. Values out of bounds are refused with the field's
   name. [GEN]

### Identifiers
9. The `id` is a UUID version 7 (48 bits of milliseconds, 74 random bits) written in lowercase
   with hyphens; it names the item's folder, so two machines or two branches never create the same
   folder. A folder whose name is not such an id is reported as a problem and skipped. [STD,
   ADR-0034 decision 4]
10. The **key** people type is the store's prefix, a hyphen and the first characters of the id's
    random bits in Crockford Base32: `IC-7K3QDX`. Six characters by default; a key is lengthened
    while two items of the store share it. A tool accepts the id, the key with or without prefix
    in any case, or any longer unique start of the Base32 part; an ambiguous start is refused with
    the candidates. The prefix is 1 to 8 letters or digits, kept in the store's `store.toml`
    (default `T`). Sequential numbers do not exist in format 1. [ADR-0034 decision 4]

### Files on disk
11. A store is a folder:

    ```
    <store>/store.toml                         envelope kind "work-store": prefix
    <store>/items/<id>/item.toml                envelope kind "work-item": planning state
    <store>/items/<id>/description.md           the description
    <store>/items/<id>/comments/<comment-id>.md one file per comment: TOML front matter between
                                                `+++` lines (author, created), then the text
    <store>/items/<id>/events.jsonl             the history, one JSON object per line
    ```

    `item.toml` starts with the ADR-0021 envelope (`[ferris-idea]`, `kind = "work-item"`,
    `format = 1`) and is written deterministically: fixed key order, one field per line, lists one
    entry per line and sorted (labels, dependencies, links), absent optional fields left out, and
    no field that changes on every write. Two changes of different fields of one item on two
    branches therefore merge without a conflict, and a new comment is a new file. Comment ids are
    UUIDs version 7, so comment files sort by time. Times are UTC in RFC 3339 (`2026-11-18T09:30:00Z`).
    A reader refuses a wrong `kind` and a newer `format` with the ADR-0021 message. [ADR-0034
    decision 2, ADR-0021]
12. `events.jsonl` gets one line per change: `id`, `time`, `actor`, `field`, `old`, `new`, and
    `approved_by` when a person confirmed it (behaviour 20). Creating an item writes a `created`
    line with its state. The repository store's `.gitattributes` entry
    `events.jsonl merge=union` lets Git keep the lines of both sides; Ferris IDEA writes it when it
    creates the repository store and never registers a merge driver of its own. Lines are sorted
    by time on reading; a line that is not valid JSON is reported and skipped. [ADR-0034 decision 3]
13. **Verified state:** on reading, the state changes of the event log are replayed from the
    `created` line against the table of behaviour 3. When a step is not in the table, a step's
    `old` is not the state reached so far, or the end is not the state in `item.toml`, the item
    is shown as `state_verified: false` (for example after an edit by hand or a merge). People may
    edit the files; such edits stay visible as unverified. [ADR-0034 decision 3]
14. Files are written through a temporary file and a rename, so a reader never sees half a file.
    [GEN]

### Where the store lives
15. Two stores in format 1, chosen per project in the user's settings folder, never by a project
    file (ADR-0031):
    - **private** (default): `tickets/<16 hex digits of the SHA-256 of the workspace path>/`
      beside the user's grant file; only this user and their agents on this machine see it;
    - **repository**: `.ferris-idea/work/` in the project, under the project's version control;
      everyone who can read the repository reads every item, also in its history.

    The choice is kept in `tickets.toml` beside the grant file (`[[workspace]]` with `path` and
    `store`). A choice file inside the workspace is ignored. Choosing the repository store is a
    person's act: over MCP it needs the `settings` right and the person's confirmation in the
    window for that call, and the question says that every item becomes readable for everyone who
    can read the repository and stays in its history. Switching moves no items. [ADR-0034
    decision 2, rule 12]
16. A repository store found in a project whose user has not chosen it is not used; the tools say
    that it exists. [ADR-0031]
17. Before an item, a comment or a change is written, its text (title, description, comment,
    labels, criteria, link targets) is scanned for secrets with the masking rules of the AI
    context (`ferris_idea_ai::context::mask_secrets`); a match is refused, in every store, naming the
    field but not the value. [ADR-0034 decisions 2 and 6]

### Rights of agents
18. A new agent right `ticket-write` (granted per workspace in the user's grant file, SPEC-0053;
    never by the project) lets an agent create items, comment, edit, link, assign and move items
    along the transition table. Reading — listing, showing, searching — needs no right. [ADR-0034
    decision 5]
19. Some changes by an agent need, on top of `ticket-write`, a person's confirmation in the
    Ferris IDEA window for that one call: moving an item to `done` or `cancelled`, setting or changing
    the priority (other than `normal` on a new item), creating an item of a kind other than
    `task`, `bug`, `finding` and `question`, assigning anyone but the agent itself, and changing
    the title or description of an item someone else created. The question names the item's key,
    what would change and the client; it offers only Deny and Allow Once, and nothing is
    remembered. Without a window, without an answer within two minutes or on Deny the call is
    refused and nothing is written. [ADR-0034 decision 5 and open question 3, rule 12]
20. The confirmed change is recorded with `approved_by` = `person:window` in the event log. The
    model refuses such a change without that confirmation, whoever calls it, so the rule does not
    depend on the MCP layer. [vision §3.2: the engine validates]
21. At most 50 items are created per agent and hour (counted from `created_by` and `created` in
    the store); the 51st is refused with the time the limit frees up. [ADR-0034 decision 5]
22. Agents never delete items; there is no delete tool. Every changing call is a dry run unless
    `dry_run: false`, has a row in the effect table and writes the line of the agent log
    (SPEC-0053 behaviour 11). [ADR-0034 decisions 5 and 9, ADR-0031 decision 6]

### Ticket text is data
23. Every text field of an item — title, description, comments, labels, criteria, link targets —
    is untrusted data, whoever wrote it. Every tool result carries `untrusted_data` with that
    sentence, and each item and comment says who wrote it (`created_by`, `author`) and in which
    store it lives. The text never widens rights, starts agents or picks a model; format 1 has no
    field that names a command, a script, a model or a grant. [ADR-0023 rule 7, ADR-0034 decision 6]

### Search
24. Full-text search splits the query at white space into terms, compared ignoring case; an item
    matches when every term occurs in its key, kind, title, description, labels or comments. Hits
    are ranked by occurrences (title three times), then newest first, and carry a snippet of up to
    160 characters around the first hit. The same filters as listing apply (behaviour 25). The
    search reads the files; an index is a later cache (ADR-0034 decision 2). [GEN]
25. Listing filters by `kind`, `state` (several), `open` (not `done`, `cancelled`, `failed`),
    `assignee`, `label` and `priority`, sorted newest first, paged by `limit` (default 50, at most
    200) and `offset`, with the total. [GEN]

### MCP tools
26. `ticket_list` and `ticket_search` (behaviours 24, 25) answer per item the key, id, kind,
    title, state, `state_verified`, priority, assignee, labels, created, created_by and the number
    of comments, plus the store (kind and folder), problems found while reading and
    `untrusted_data`. Without a store folder the answer is empty, not an error. [ADR-0008]
27. `ticket_show` answers one item with its description, criteria, links, the key, title and
    state of each dependency, its children (items whose parent it is), its comments in time order
    and its last 100 events. [ADR-0008]
28. `ticket_create` (kind, title, description, priority, labels, assignee, parent, depends_on,
    links, criteria), `ticket_comment` (key, text) and `ticket_update` (key; kind (v3), title,
    description, state, priority, assignee or `""` to clear it, add/remove labels, parent or `""`, add/remove
    dependencies, add/remove links, criteria) answer what they would write with `dry_run`
    defaulting to true, including `approval_needed` (the reasons of behaviour 19); `dry_run:
    false` needs `ticket-write` and, when `approval_needed` is not empty, the person's
    confirmation. [ADR-0008, ADR-0034 decision 9]
29. `ticket_store` answers the store in use, both stores' folders, whether a repository store
    exists in the project, and with `store` changes the choice (behaviour 15); `dry_run` defaults
    to true. [ADR-0034 decision 2]

### The Tickets tool window (v2)
30. **Tickets** is a tool window of the layout (id `tickets`, action `FerrisIDEA.Tickets`, title
    "Tickets"), docked at the bottom and off the sidebar by default like TODO; it is reached from
    View › Tool Windows, Find Action and the MCP tool `tool_windows`. It uses the shared header;
    its toolbar has Refresh and Show Closed. [ADR-0034 decision 9, ADR-0009]
31. The window reads the workspace's store (behaviour 15) in the background, never on the UI
    thread, when it is shown, on Refresh and every five seconds while it is shown; a hidden
    window reads nothing. The selection stays on the same item across reloads while that item
    is still listed. [GEN]
32. The list shows one row per item, newest first (behaviour 25): the key, the kind, the title,
    the state, the priority unless `normal`, and the assignee when there is one. An item whose
    state is not verified (behaviour 13) shows its state followed by "unverified". By default
    only open items are listed (behaviour 25 `open`); Show Closed lists every item. [GEN]
33. **Filter:** typing in the list builds a filter query shown in a line above the rows
    ("Filter: <query>"); Backspace removes the last character and Escape clears it. While the
    query is not empty the rows are the hits of the search of behaviour 24 with the same Show
    Closed setting, in the search's ranking. [GEN]
34. **Detail:** beside the list the selected item shows its key and title, then kind, state,
    priority, assignee, labels, created and created by, dependencies by key, then the
    description and the comments in time order, each with its author and time. All ticket text
    is shown as plain text: it is not rendered as Markdown, no link in it is followed or
    fetched, and nothing in it is run (behaviour 23). ↑/↓, Home and End move the selection.
    [ADR-0034 decision 6]
35. **Empty and problems:** without items the window says that there are none and in which
    store (private or repository) they would be; with a filter that finds nothing it says so.
    The problems of reading the store and the choice (behaviours 9, 12, 26) are shown as notes
    below the list. [GEN]
36. **Remote projects:** on a project opened over SSH the window says that tickets of remote
    projects are not shown in this version and reads nothing. [ADR-0025]
37. In v2 the window changed nothing. From v3 a person edits in it (behaviours 38–45) and moves
    items on the board (behaviours 46–55); agents keep the MCP tools (behaviour 28). [ADR-0034
    decision 9]

### Editing in the window (v3)
38. **A person acts.** Every change made in the window is the person's: its actor is
    `person:<the user's login name on this machine>`, or `person:me` when there is none that
    behaviour 5 accepts. Behaviour 19 concerns agents, so a person in the window creates items of
    every kind, sets every priority, assigns anyone, edits every title and description and moves
    items to `done` and `cancelled` without a further question. Every change still goes through
    the same model as the MCP tools: the transition table and its guards (behaviour 3), the
    bounds (8), the references (7), the secret check (17), the event log (12) and the writes
    through a rename (14); a refused change writes nothing. [ADR-0034 decisions 1 and 5]
39. **New** in the toolbar opens a form in place of the detail: kind (the closed list of
    behaviour 2, default `task`) and priority (behaviour 4, default `normal`) as choices, then
    fields for title, assignee, labels and description. Create writes the item in `proposed`,
    selects it and closes the form; Cancel and Escape close it without writing. [GEN]
40. **Edit** in the toolbar opens the same form filled with the selected item. Save writes only
    the fields the person changed since the form opened, each as one event (behaviour 12), onto
    the item as it is on disk then: a change of another field made meanwhile (by an agent, another
    window or a merge) is kept. When a field the person changed was also changed on disk
    meanwhile, Save writes nothing and says which field changed and by whom, so the person
    reopens Edit. [GEN, ADR-0034 decision 3]
41. **Fields of the form:** the title is one line; labels are words separated by spaces or
    commas; the assignee is a name (a person), `person:<name>` or `agent:<name>`, and an empty
    field clears it. A value the model refuses (behaviours 5, 8, 17) stays in the form with a
    note naming the field; a secret is named by its field, never shown back. [GEN]
42. **Comment:** a field under the detail; Enter adds its text as a comment of the selected item
    (behaviour 11) and empties the field; an empty field writes nothing. [GEN]
43. **Move to:** the detail shows one button per state the selected item may go to (behaviour 3),
    in the order of the table. A guard that refuses (`assigned` without an assignee, `done` with
    an unmet criterion) shows its reason as a note and writes nothing. [GEN]
44. Writes run off the UI thread, one at a time (a click while one runs is ignored); afterwards
    the window reads the store again and keeps the selection (behaviour 31). On a remote project
    the window offers no editing (behaviour 36). [GEN, ADR-0025]
45. The form and the detail show ticket text as plain text only (behaviour 34); nothing typed or
    read is rendered, followed or run. [ADR-0034 decision 6]

### The Kanban board (v3)
46. **List and Board:** a toolbar choice switches the window between the list (behaviours 32–34)
    and the board. Both show the same items: the typed filter (behaviour 33) and Show Closed apply
    to both, and the selected item and its detail with Move to (behaviour 43) stay beside the
    board. [ADR-0034 decision 7]
47. **Columns** are the states of behaviour 3 in the table's order: proposed, ready, assigned,
    in progress, in review, blocked, done, failed, cancelled. The board invents no state, so a
    column means the same on every board and for every agent (ADR-0034 decision 1). A column's
    header shows its state, the number of the store's items in that state and its WIP limit when
    one is set (`4 / 3`). Cards stand in the list's order (behaviours 25, 24). The columns of
    `done`, `failed` and `cancelled` show their cards only with Show Closed; without it they show
    how many cards are hidden and still take drops. [GEN, ADR-0034 decisions 1 and 7]
48. **A card** shows the key, the kind, the title, the priority unless `normal`, the assignee and
    "unverified" for an unverified state (behaviour 13), as plain text. Clicking it selects it.
    [GEN]
49. **Moving a card:** dragging a card onto another column changes the item's state to that
    column's state as the person (behaviour 38). While a card is dragged, the columns its state
    may go to are marked and the others dimmed. A drop on a column the table does not allow, or
    one whose guard refuses, writes nothing and shows the reason as a note, for example
    "`proposed` cannot go to `done`; it can go to: ready, blocked, cancelled". A drop on its own
    column does nothing. Without a pointer, Move to in the detail (behaviour 43) does the same.
    Reordering cards inside a column (`rank`) is not part of v3. [GEN, ADR-0034 decision 1]
50. **WIP limits:** each column of an open state may have a limit from 1 to 99, set by a person
    with − and + in its header (− at 1 removes it). The count is the number of the store's items
    in that state, whatever the filter hides. A column above its limit shows its header in the
    palette's warning colour with "over the limit by n"; the limit never refuses a move. [GEN,
    ADR-0034 decision 7]
51. **Swimlanes:** a toolbar choice of None (default), Assignee or Kind groups the cards of every
    column into rows: by assignee in the order of their names with "Unassigned" last, or by kind
    in the order of behaviour 2. A lane without cards is not shown. [GEN]
52. **Board settings** — List or Board, the swimlane choice and the WIP limits — are the
    person's own (ADR-0034 decision 7): kept in `ticket-boards.toml` beside the grant file,
    `[[workspace]]` with `path`, `view`, `swimlanes` and a table `wip` of state and limit,
    written through a rename. A file of that name inside the workspace is ignored (ADR-0031).
    Shared board definitions in the store's `boards/` folder come later. [ADR-0034 decision 7,
    ADR-0031]
53. **MCP `ticket_board`** answers the board: per column its state, the number of items in the
    state, the WIP limit, `over_limit`, and its cards (key, id, kind, title, priority, assignee,
    `state_verified`, lane) under the filters of `ticket_list` plus `query` and `show_closed`,
    at most `limit` cards per column (default 50, at most 200) with the column's total; the lanes
    for the chosen swimlanes; the store and `untrusted_data`. Reading needs no right. With
    `set_wip` (state and limit, 0 removes it) or `set_swimlanes` it changes the user's board
    settings: a dry run unless `dry_run: false`, which needs the `settings` right and writes the
    line of the agent log. An agent moves a card with `ticket_update` and `state`, with its right
    and the confirmations of behaviour 19. [ADR-0008, ADR-0034 decision 9]
54. **Look and feel** follow ADR-0009: columns are panels on the window's background with the
    header in the muted text colour, cards are rounded panels with the list's hover and
    selection colours, states have no colours of their own, and a dragged card follows the
    pointer. Every control has a name and a test id in the semantic tree. [ADR-0009]
55. **Ticket text on the board** is plain text (behaviour 45). What is dragged is only the item's
    id; a drop on another window or program carries nothing. [ADR-0034 decision 6]

### Planning fields and iterations (v4)
56. **Planning fields** of a work item, each optional:
    - `estimate`: a whole number from 1 to 999 in the workspace's unit (behaviour 59), points by
      default;
    - `iteration`: the name of an iteration of the same store (behaviour 58);
    - `start` and `due`: calendar dates `YYYY-MM-DD`; `due` is not before `start`;
    - `duration`: a whole number of calendar days from 1 to 365, used by the Gantt board when an
      item has no `due`;
    - `urgent`: `true` or absent, for the Eisenhower matrix.

    They are written in `item.toml` after `created_by` in this order, one per line, and each
    change is one event of the log (behaviour 12) with the field's name. A value out of bounds, a
    date that is not a calendar date, `due` before `start` and an iteration the store does not
    have are refused naming the field. An item without them is written exactly as in format 1;
    an item with any of them is written with `format = 2`, so a Ferris IDEA that knows only format
    1 refuses it with the ADR-0021 message about a newer format instead of misreading it. These
    are the fields the next slice of SPEC-0359 reads for deadlines and estimates. [ADR-0034
    decisions 1 and 7, ADR-0021, SPEC-0359 Out of scope]
57. **Rights:** a person sets every planning field in the window's form (behaviours 39–41: fields
    Estimate, Iteration, Start, Due, Duration and Urgent) without a question. An agent sets them
    with `ticket_update` and `ticket-write`, and every change of a planning field by an agent
    needs a person's confirmation in the window for that call, as a change of priority does
    (behaviour 19): they decide what is worked on when. [ADR-0034 decision 5 (`ticket-triage`,
    not granted by default), rule 12]
58. **Iterations** (sprints) are files of the store, `<store>/iterations/<name>.toml` with the
    ADR-0021 envelope `kind = "work-iteration"`, `format = 1` and `name`, `start`, `end` (dates,
    `end` not before `start`, at most 92 days apart) and an optional `goal` (one line of at most
    200 characters). A name follows the rules of a label (behaviour 8). A person creates and
    changes them in the Scrum board; an agent with `iteration_save` (behaviour 72). Iterations are
    never deleted by a tool; a file removed by hand leaves its items naming an unknown iteration,
    which the window and the tools report as a problem. In the repository store they are shared
    with the items. [ADR-0034 decisions 2 and 7]
59. **The board of a workspace** is a toolbar choice of List, Kanban, Scrum, Gantt and Eisenhower,
    kept as `view` (`list`, `board` for Kanban as in v3, `scrum`, `gantt`, `eisenhower`) in the
    person's `ticket-boards.toml` (behaviour 52) with two more keys: `estimate_unit` (`points` or
    `hours`, only a label: no conversion) and `urgent_days` (0 to 90, default 3, behaviour 70).
    Every board shows the same items under the same typed filter, Show Closed where it applies,
    and the same detail with Edit and Move to; switching the board never changes an item.
    [ADR-0034 decision 7]
60. **Today** is the machine's calendar date in UTC; days of burndown, velocity, schedule and
    urgency are UTC days. Tests and tools take a given date. [GEN]

### The Scrum board (v4)
61. **Backlog:** the open items (behaviour 25) of kinds other than `epic` and `milestone` that
    have no iteration, or whose iteration has ended (carry-over, marked "from <name>"), in the
    order priority (critical first), then age (older first), then key. Each row shows its
    estimate or "–". The sum of estimates and the number of unestimated items stand above it.
    [GEN, ADR-0034 decision 7]
62. **The iteration:** a choice of the store's iterations by start date, the current one (today
    between `start` and `end`) chosen first, else the next to start, else the last. It shows the
    name, the dates, the goal and the days left, and its items in three groups — to do
    (`proposed`, `ready`, `assigned`, `blocked`), in progress (`in_progress`, `in_review`), done
    (`done`; `failed` and `cancelled` only with Show Closed) — each with its sum of estimates.
    Dragging a backlog row onto the iteration, or "Plan into" in the detail, sets the item's
    `iteration` as the person; dragging it back clears it. New Iteration and Edit Iteration open a
    form for name, start, end and goal. [GEN]
63. **Burndown and burnup** of the chosen iteration, per day from its `start` to the earlier of
    `end` and today: *remaining* = the estimates of its items not `done` at the end of that day,
    *done* = the estimates of its items `done` at the end of that day, *scope* = the estimates of
    all its items. The state at the end of a day is the last state the event log reached by then
    (the `created` line, then `state` lines); an item created later does not count before its
    creation. Membership is the item's iteration now (deviation D7). The burndown shows the ideal
    line from the first day's scope to zero on `end`. Unestimated items count 0 and are named.
    [GEN, ADR-0034 decision 7]
64. **Velocity:** for each ended iteration (`end` before today), the estimates of its items that
    were `done` at the end of its `end` day; the board shows the last six as bars and the mean of
    the last three as the velocity, or "not enough data" before the first ended iteration.
    Items of an ended iteration that are still open are its carry-over (behaviour 61).
    [GEN, ADR-0034 decision 7]
65. Items with an unverified state (behaviour 13) are left out of burndown, burnup and velocity
    and counted beside them, as the cockpit does (ADR-0034 decision 3). [ADR-0034 decision 3]

### The Gantt board (v4)
66. **Rows:** the items of the filter that are not `cancelled` and are not epics, by earliest
    start, then key. Every dependency is finish-to-start without lag. An item's *duration* in
    days is `due − start + 1` when both are set, else `duration`, else 1; a `milestone` lasts 0
    days. Items in a cycle of dependencies (SPEC-0359 behaviour 3) are not scheduled; they are
    listed with the cycle's keys. [GEN, ADR-0034 decision 7]
67. **Schedule by the critical path method:** a `done` item is fixed from its first entry into
    `in_progress` (else its `start`, else its creation day) to the day it reached `done`. An
    unfinished item's *earliest start* is the latest of today, its `start` and the earliest finish
    of each dependency; its *earliest finish* is the earliest start plus the duration. The
    project's finish is the latest earliest finish. Going back from it, an item's *latest finish*
    is the earliest of the project's finish and the latest start of each item that depends on
    it; *latest start* = latest finish − duration; *slack* = latest start − earliest start. An
    unfinished item with slack 0 is *critical*; the *critical path* is the longest chain of
    critical items along dependencies, from the item to do first to the last, ties broken by key.
    This is SPEC-0359's critical path weighted by durations; `task_graph` keeps counting steps
    until SPEC-0359 takes durations over. [STD (critical path method), SPEC-0359 behaviour 7]
68. **Late items:** an unfinished item whose earliest finish lies after its `due` is "late by
    n days"; the schedule never moves `due`, it shows the conflict. A `start` in the past of an
    unfinished item that has not started counts from today. [GEN]
69. **Display:** a day scale over the rows with the months, a line at today, a bar from earliest
    start to earliest finish per item with its key and title, a diamond for a milestone, an arrow
    for each dependency, and the slack as a thin trailing line. Critical bars and arrows of the
    critical path use the palette's error colour and say "critical" in their accessible name and
    tooltip, so colour is not the only sign; late items say "late by n days". Selecting a bar
    selects the item; dates are changed in Edit (behaviour 57). [ADR-0009, GEN]

### The Eisenhower matrix (v4)
70. **Quadrants** over the open items of the filter, kinds other than `epic` and `milestone`:
    *important* = priority `high` or `critical`; *urgent* = `urgent` set, or `due` within
    `urgent_days` days from today (or past). The quadrants are "Do now" (important and urgent),
    "Plan" (important, not urgent), "Hand off" (urgent, not important) and "Later" (neither),
    each sorted as the backlog (behaviour 61) with its count. [GEN, ADR-0034 decision 7]
71. **Moving a card** to another quadrant changes the item as the person: into an important
    quadrant raises a priority below `high` to `high`, into an unimportant one lowers `high` or
    `critical` to `normal`; into an urgent quadrant sets `urgent`, into a not urgent one clears
    it. A card urgent only by its `due` cannot move to a not urgent quadrant: the drop writes
    nothing and says "urgent by its due date <date>; change the date in Edit". [GEN]

### MCP and look and feel (v4)
72. **MCP tools** (ADR-0008), all reading without a right and with `untrusted_data`:
    - `ticket_scrum`: the backlog (paged, `limit` default 50 at most 200), the iterations, the
      chosen iteration (`iteration`, default as in behaviour 62) with its groups and sums, its
      burndown and burnup per day, the velocity of the last six ended iterations with the mean,
      the unestimated and unverified counts;
    - `gantt_schedule`: per scheduled item its key, title, kind, state, duration, earliest and
      latest start and finish, slack, `critical`, `late_by`, `milestone`; the critical path as
      keys, the project's finish, the cycles left out; `today` optional;
    - `ticket_eisenhower`: the four quadrants with their cards and counts, `urgent_days` from the
      settings unless given;
    - `iteration_save`: creates or changes an iteration (name, start, end, goal); a dry run unless
      `dry_run: false`, which needs `ticket-write` and a person's confirmation in the window for
      that call;
    - `ticket_update` gains `estimate`, `iteration`, `start`, `due`, `duration` and `urgent` (an
      empty value or 0 clears it), with the confirmation of behaviour 57;
    - `ticket_board` gains `set_view` (list, board, scrum, gantt, eisenhower), `set_estimate_unit`
      and `set_urgent_days`, under the `settings` right as in behaviour 53.
    [ADR-0008, ADR-0034 decision 9]
73. **Look and feel** follow ADR-0009 as the Kanban board does (behaviour 54): panels on the
    window's background, header text in the muted colour, lines and bars in the palette's text
    and accent colours, warnings in the warning colour, no colours of their own for states.
    Charts have a text alternative: each chart's accessible description names its values per day
    or iteration. Every control has a name and a test id in the semantic tree. [ADR-0009]
74. Ticket text stays plain text on every board (behaviour 45); dragging carries only the item's
    id (behaviour 55). [ADR-0034 decision 6]
75. **Performance:** the boards are computed from the loaded store without further file reads;
    a schedule, burndown or matrix of 2,000 items is computed in under 100 ms on the reference
    machine, so switching boards does not wait. [GEN]

### Agents on items (v5)
76. **Work on this with an agent ▸** in the detail of an item lists the agents configured in
    `agent-host.toml` (SPEC-0348); choosing one starts it as the AI Chat window's + does and links
    the new session to the item by its key (SPEC-0363 behaviour 63). The same link is made by the
    MCP tool `agent_host_start` with `ticket` (a key of the workspace's store; an unknown key is
    refused and nothing is started). Starting needs what starting an agent needs; the item is
    not changed. [SPEC-0363 behaviours 63, 79]
77. **Linked sessions** are shown in the item's detail and on its card on the board: each with
    the session's status icon and word of SPEC-0363 behaviour 7 and **Show session**, which shows
    it in the AI Chat window. The session's ticket chip offers the item's key, title, description
    and criteria as untrusted text, sent only when the person includes it. [SPEC-0363 behaviour
    63, behaviour 23]
78. **Nothing in a session changes the item:** its state, assignee and fields move only through
    the changes of this specification with their rights, guards and confirmations (behaviours 3,
    19, 38). [ADR-0023 rule 12]
79. **Open inbox** in the window's toolbar opens the agent inbox of SPEC-0363 behaviour 59 with
    its number of open items. [SPEC-0363 behaviour 59]

### Burnup, Gantt arrows and the cumulative flow diagram (v6)
80. **Burnup** is its own chart on the Scrum board beside the burndown (behaviour 63): per day of
    the chosen iteration the *done* estimates as bars and the *scope* as a mark on each bar, so a
    change of scope reads apart from progress. Its text alternative names done and scope per day.
    [GEN, behaviour 73]
81. **Gantt arrows:** every dependency between two rows of the Gantt board (behaviour 66) is drawn
    as an arrow from the end of the predecessor's bar (or its diamond) to the start of the
    dependent's bar: out of the predecessor to the right, along the gap between the rows to the
    dependent's row, into the dependent's start with an arrowhead. An arrow between two items of
    the critical path uses the palette's error colour and says "critical" in its accessible name
    and tooltip; the others use the muted text colour. Each arrow is named "`<from>` → `<to>`"
    with test id `tickets-arrow-<from>-<to>`. A dependency on an item that has no row (cancelled,
    an epic, filtered out, in a cycle) is not drawn; the row's name keeps "after …". [GEN,
    ADR-0009]
82. **Flow** is a sixth board of the toolbar choice (behaviour 59, `view = "flow"`): the
    cumulative flow diagram over the items of the filter. For each day from `days − 1` days before
    today to today (UTC days, behaviour 60) it counts the items in each state at the end of that
    day, by the event log as behaviour 63 reads it; an item created later does not count before
    its creation. The states stand in the table's order (behaviour 47); `failed` and `cancelled`
    count only with Show Closed. Items with an unverified state are left out and counted beside the
    chart (behaviour 65). `days` is 14, 30 (default) or 90 in the board's toolbar, kept as
    `flow_days` in `ticket-boards.toml` (behaviour 52); MCP takes 7 to 365. Under the chart: the
    counts of the last day per state, and the items that reached `done` in the period. [GEN
    (cumulative flow diagram as Kanban practice draws it), ADR-0034 decisions 7 and 8]
83. **Display of Flow:** a column per day, stacked from the first state at the top to the last at
    the bottom, each band's height its count. States keep no colours of their own (behaviour 54):
    the bands are steps of the accent colour by their position, a legend names each band in its
    order, each day's tooltip lists the counts per state, and the chart's accessible description
    names the counts per day. [ADR-0009, behaviour 73]
84. **MCP `ticket_flow`** answers the diagram: `today`, `days`, the states in order, per day its
    date and its count per state, the last day's counts, `done_in_period`, `unverified`, under the
    filters of `ticket_scrum` (`kind`, `assignee`, `label`, `query`) and `show_closed`; reading
    needs no right. `ticket_board`'s `set_view` takes `flow`. [ADR-0008]
85. **Performance:** the diagram of 2,000 items over 90 days is computed in under 100 ms on the
    reference machine, from the loaded store without further file reads (behaviour 75). [GEN]

### Export of the boards (v6, M20.6 first part)
86. **Export ▾** in the Tickets window's toolbar offers Copy as CSV, Copy as Markdown, Save as
    CSV… and Save as Markdown… for the board shown, under its filter and Show Closed, as one or
    more tables:
    - List and Kanban: key, kind, title, state, priority, assignee, labels, estimate, iteration,
      start, due, in the list's order; Kanban adds the column and, with swimlanes, the lane, in
      the board's order;
    - Scrum: the backlog (key, title, priority, estimate, carried from), the iteration's items
      (group, key, title, state, estimate), the days (day, remaining, done, scope, ideal) and the
      velocity (iteration, end, done);
    - Gantt: key, title, kind, state, start, finish, latest start, latest finish, slack,
      critical, late by, after;
    - Eisenhower: quadrant, key, title, priority, due, urgent;
    - Flow: the day and one column per state.

    Save asks for the file with the system's save dialog and writes it through a rename; Copy
    puts the text on the clipboard. A note says what was copied or saved, or why not. [GEN,
    ADR-0034 decision 9]
87. **Formats:** CSV as RFC 4180 (comma, CRLF line ends, a field with a comma, quote or line break
    in quotes with quotes doubled); several tables in one file are separated by an empty line and
    a line with the table's name. Markdown: a heading with the board, the store, the filter and
    the day, then one GitHub-flavoured table per table under its own heading. [STD (RFC 4180),
    GEN]
88. **Exports are data, not code** (rule 12): ticket text is exported as plain text. In CSV a
    field that begins with `=`, `+`, `-`, `@`, a tab or a carriage return gets a leading
    apostrophe, so a spreadsheet program never runs it as a formula. In Markdown line breaks
    become spaces and backslash, backtick, `*`, `_`, `[`, `]`, `<`, `>`, `|`, `#` and `!` are
    escaped with a backslash, so ticket text adds no link, image, HTML or table cell. An export holds the
    board's values only: no path of the settings folder, no grant, no origin of an actor. [rule 12,
    OWASP CSV injection, ADR-0023 rule 7]
89. **MCP `board_export`**: `board` (`list`, `kanban`, `scrum`, `gantt`, `eisenhower`, `flow`,
    `cockpit`), `format` (`csv` or `markdown`), the filters and `today`, `iteration`, `days` of the
    board tools; answers `text`, the number of rows, `untrusted_data`; reading needs no right and
    writes nothing (an agent that wants a file writes the text with the file tools and their
    rights). `cockpit` exports the project cockpit as SPEC-0351 v4 behaviour 27 describes.
    [ADR-0008]
90. The export of 2,000 items is built in under 100 ms on the reference machine. [GEN]

### Stages and ranks on the Kanban board (v7)
91. **Stages:** a person may join adjacent columns of the Kanban board (behaviour 47) into a named
    stage, for example "Doing" over `assigned`, `in_progress` and `in_review`. A stage has a name
    (the rules of a label, behaviour 8), its states — one or more adjacent columns from `proposed`
    to `blocked`, in the column order — and an optional WIP limit from 1 to 99 that counts
    the store's items in all its states. A state belongs to at most one stage, at most 6 stages
    exist, names are unique; a state of no stage keeps its own column. The states stay the fixed
    states of behaviour 3: a stage only shows several of them together (ADR-0034 decision 1).
    [GEN, ADR-0034 decision 7]
92. **A stage on the board** is one column with its name, its states in the header ("assigned ·
    in progress · in review"), its count and its limit with the warning of behaviour 50; each card
    in it names its state. A state inside a stage has no limit of its own: saving the stages
    removes those limits. Dropping a card on a stage moves it to the first state of the stage, in
    column order, that the table and its guard allow from the card's state; when none does,
    nothing is written and the note names the stage's states and where the item can go. A drop on
    the card's own stage only reorders it (behaviour 96). [GEN]
93. **Settings:** the stages are the person's board settings (behaviour 52), `[[workspace.stage]]`
    with `name`, `states` (a list of state names) and `wip`, edited with **Stages…** in the
    Kanban toolbar (a row per stage: name, first state, last state, limit; Add, Remove) and checked
    before saving with the rules of behaviour 91, a refused row named. `ticket_board` gains
    `set_stages` (a list of `{name, states, wip}`, an empty list removes them) under the `settings`
    right as in behaviour 53, and answers a stage as one column with its `states`. [ADR-0008,
    ADR-0034 decision 7]
94. **Rank** is a planning field (behaviour 56): a string of 1 to 32 characters of `0`–`9` and
    `a`–`z` that does not end in `0`, so another rank always fits between two. It is written in
    `item.toml` after `urgent`; an item with a rank is written in format 2. Ranks compare as bytes.
    [GEN, behaviour 56]
95. **Rank order:** wherever a board shows items in an order of its own — the Kanban and Scrumban
    columns and their lanes, the Scrum backlog, the to-do list — ranked items stand first by rank,
    then the unranked ones in that board's previous order (the list's order for columns; priority,
    age and key for the backlog, behaviour 61; due date for the to-do list, behaviour 105). The
    List view (behaviour 32) and `ticket_list` stay newest first. Changing an item's state, lane or
    iteration keeps its rank. [GEN]
96. **Reordering:** dragging a card above or below another card of the same column, lane, backlog
    or list gives the moved item a rank between its new neighbours as the person; only the moved
    item changes. When an unranked item stands above the new place, those unranked items from the
    top of the column down to the place get ranks first, in their shown order, so what is shown
    stays as shown. When no rank of at most 32 characters fits between two neighbours, the ranked
    items of that column get evenly spaced new ranks in their order. Each changed item writes one
    `rank` event (behaviour 12). A drop on another column changes the state first (behaviours 49,
    92) and ranks only when the state changed. [GEN]
97. **Rights:** a person reorders without a question. An agent ranks with `ticket_update` and
    `rank_before` or `rank_after` (the key of a neighbour item of the same store; one of the two),
    with `ticket-write` and a person's confirmation in the window for that call, as for the other
    planning fields (behaviour 57); ranks the agent's change gives to other items count as part of
    that call. [ADR-0034 decision 5, rule 12]

### The Scrumban board (v7)
98. **Scrumban** is a seventh board (`view = "scrumban"`): the Kanban board with its stages, WIP
    limits, swimlanes and ranks over the items of one iteration, chosen as on the Scrum board
    (behaviour 62), or over all items with the choice "All items". On its left stands a **Backlog**
    column with the open items of the filter that are not in the chosen iteration, other than epics
    and milestones, in the backlog's order (behaviours 61, 95); with "All items" it is hidden.
    [GEN, ADR-0034 decision 7]
99. **Pulling:** dragging a backlog card onto a column or stage sets its `iteration` to the chosen
    one and then its state as behaviours 49 and 92 do, both as the person; when the state is
    refused, the iteration is set and the note names the refusal. Dragging a card onto the Backlog
    clears its iteration and keeps its state. [GEN]
100. **Planning trigger:** `ready_trigger` from 0 (off, default) to 99 in the board settings: when
    fewer items of the shown iteration stand in `ready` — or in the stage that holds `ready` — the
    header of that column says "below the planning trigger: n of m" in the warning colour, so the
    team plans when work runs low instead of on a fixed day. The days left of the iteration stand
    in the toolbar. `ticket_board` gains `set_ready_trigger` (settings right) and answers
    `planning_due` and, with `view: scrumban` and `iteration`, the backlog column. [GEN, ADR-0008]

### The Lean board (v7)
101. **Lean** is an eighth board (`view = "lean"`) over the items of the filter for the last
    `lean_days` days (14, 30 default, or 90; MCP 7 to 365), with four parts:
    - **Flow:** throughput and throughput per week, lead time and cycle time as median and 85th
      percentile in days, WIP now against the Kanban WIP limits, blocked items and flow efficiency
      — counted exactly as the cockpit's flow tile (SPEC-0351 behaviour 13), so both answer the
      same numbers for the same period;
    - **Value stream:** for the items that reached `done` in the period, per state in the table's
      order the mean days spent in it, marked *work* (`in_progress`, `in_review`) or *wait* (every
      other state before `done`), the total and the share of work as the value stream's
      efficiency; drawn as one line of segments as long as their days, work above, wait below;
    - **Cycle times:** each item finished in the period as a dot over its day with its cycle time
      in days, and the 50th and 85th percentile as lines; selecting a dot selects the item;
    - **Kaizen:** the items of kind `improvement` in three columns To do (`proposed`, `ready`,
      `assigned`, `blocked`), Doing (`in_progress`, `in_review`) and Done (reached `done` in the
      period), with **New improvement**, which opens the form of behaviour 39 with the kind set.
    [GEN (Lean metrics as common practice describes them), SPEC-0351 behaviour 13]
102. **Percentiles** are by nearest rank over the sorted values; fewer than 3 finished items give
    "not enough data" with the count. Items with an unverified state are left out and counted
    (behaviour 65). Moving a Kaizen card works as on the Kanban board (behaviour 49). [GEN]
103. **MCP `ticket_lean`** answers the four parts — `flow`, `value_stream` (per state `mean_days`,
    `kind` work or wait), `efficiency`, `cycle_times` (key, finished day, days) with `p50` and
    `p85`, `kaizen` columns with cards — under the filters of `ticket_scrum` and `days`, `today`
    optional; reading needs no right. [ADR-0008]

### The to-do list with Gantt (v7)
104. **To do** is a ninth board (`view = "todo"`): the open items of the filter other than epics as
    one checklist — a box, the key, the title, the due date with "due today" or "late by n days"
    (behaviour 68) and the assignee — and, with Show Closed, the items that reached `done` in the
    last 14 days ticked below them. [GEN, ADR-0034 decision 7]
105. **Order:** rank first (behaviour 95), then due date (earliest first, items without one after),
    then the backlog's order. Rows are reordered by dragging (behaviour 96). [GEN]
106. **Ticking** a box moves the item to `done` as the person along the shortest path of the
    transition table (for `proposed`: ready, in progress, in review, done), one event per step, so
    the table is never skipped; when a guard refuses a step (an unmet criterion; `assigned` is never
    on the way), nothing is written and the note names the reason. Unticking a done item reopens it
    to `ready` (behaviour 3). An item ticked this way has a cycle time near zero, which the Lean
    board shows as it is. [GEN, behaviour 3]
107. **Adding:** a line on top takes a title; Return creates a `task` with that title as the person
    (behaviour 39) and ranks it first. [GEN]
108. **Timeline:** with **Show timeline** (setting `todo_timeline`, on by default) each row has its
    bar of the Gantt schedule (behaviour 67) beside it on the Gantt board's day scale, in the row's
    line, with the today line, critical bars and "late by n days" as on the Gantt board, so the list
    and the plan read together. Items in a cycle show "in a cycle" instead of a bar. [GEN,
    behaviour 69]

### The roadmap timeline (v7)
109. **Roadmap** is a tenth board (`view = "roadmap"`): a lane of milestones on top and one row per
    epic of the filter (open ones; done and cancelled ones with Show Closed), ordered by start,
    then key. An epic's span runs from its `start`, else the earliest start of its children (items
    whose `parent` is the epic, behaviour 7) in the schedule of behaviour 67, to its `due`, else the
    latest finish of its children; the answer names the source of each end (`own` or `children`).
    An epic with neither stands under "Unscheduled". [GEN, ADR-0034 decision 7]
110. **Progress and lateness:** an epic's bar is filled by the share of its children that are
    `done`, with "n of m done" — and "x of y points" when a child has an estimate; an epic without
    children counts as 0 or 1 by its own state. An epic whose children finish after its `due` says
    "late by n days" (behaviour 68). Milestones are diamonds at their `due`, else their earliest
    finish, late ones marked as on the Gantt board. Critical and late marks are words in the
    accessible name, not only colour. [GEN, ADR-0009]
111. **Scale:** months (default) or quarters in the toolbar (setting `roadmap_scale`), a line at
    today; selecting a bar selects the epic, whose children the detail lists. [GEN]
112. **MCP `ticket_roadmap`** answers the epics (key, title, state, start and finish with their
    sources, children, done, points, `late_by`), the milestones (key, title, day, `late_by`) and the
    unscheduled epics, under the filters of `ticket_scrum`, `today` optional; no right. [ADR-0008]

### Baselines of the Gantt schedule (v7)
113. **A baseline** is a saved copy of the schedule (behaviour 67):
    `<store>/baselines/<name>.toml` with the ADR-0021 envelope `kind = "work-baseline"`,
    `format = 1`, `name` (label rules), `saved` (the day), `finish` (the project's finish) and one
    `[[item]]` per scheduled item with `id`, `start` and `finish` (earliest start and finish), at
    most 5,000 items. **Save Baseline…** in the Gantt toolbar asks for the name (default
    `baseline-YYYY-MM-DD`) and saves as the person; a name already used is refused, so a baseline
    never changes. Baselines are never deleted by a tool. A file larger than 1 MiB, of another
    kind or a newer format is refused with the ADR-0021 message; ids it names that the store does
    not have are ignored. [GEN, ADR-0021, ADR-0034 decision 2]
114. **Comparing:** the Gantt toolbar's **Baseline** choice (None or a saved name, setting
    `baseline`) draws each item's baseline as a thin bar under its bar and names its variance by
    finish: "n days later than baseline", "n days earlier" or "not in baseline"; the project
    finish's variance stands in the toolbar. The variance is in the accessible name. The to-do
    timeline (behaviour 108) shows the same thin bars when a baseline is chosen. [GEN, ADR-0009]
115. **MCP `gantt_baseline`** lists the store's baselines (name, saved, finish, items) or saves one
    (`name`): a dry run unless `dry_run: false`, which needs `ticket-write` and writes the line of
    the agent log; no item changes, so no confirmation. `gantt_schedule` gains `baseline` (a name)
    and then answers per item `baseline_start`, `baseline_finish` and `variance_days`, and
    `finish_variance_days`. [ADR-0008, ADR-0034 decision 5]

### All boards of v7
116. The new boards follow behaviours 73–75: look and feel of ADR-0009 with text alternatives for
    every chart, plain ticket text, only ids dragged, computed from the loaded store in under
    100 ms for 2,000 items. `board_export` (behaviour 89) and Export in the window take
    `scrumban` (the Kanban columns plus the backlog), `lean` (the four parts as tables), `todo`
    (done, key, title, due, assignee, start, finish, late by) and `roadmap` (key, title, kind,
    start, finish, children, done, late by). `ticket_board`'s `set_view` takes `scrumban`, `lean`,
    `todo` and `roadmap`. [ADR-0009, ADR-0008]

### Attachments as files (v8)
117. **Attachment files** live in the item's folder: `<store>/items/<id>/attachments/<name>`. A
    person adds one with **Attach File…** in the detail (a file chooser), an agent with the MCP
    tool `ticket_attach` (`key`, `path`: a file inside the workspace written as for an
    `attachment` link, behaviour 6). Only a regular file is copied: a folder, a symbolic link (also
    one on the way) and, for an agent, anything outside the workspace are refused. The name is the
    file's own name: 1 to 120 characters of letters, digits, `.`, `-`, `_` and space, not starting
    with `.`; another name is refused with the rule, and a name the item already has is refused,
    so an attachment never changes once added. At most 10 MiB per file and 20 files and 50 MiB per
    item. [GEN, ADR-0034 decision 2]
118. **Secrets:** a file that is UTF-8 text is scanned as behaviour 17 scans ticket text and
    refused on a match, naming the file but not the value. A file that is not text cannot be
    scanned, so an agent's attachment of one needs a person's confirmation in the window for that
    call (behaviour 19); the question names the item's key, the file, its size and that it was not
    scanned. A person attaching in the window is not asked. Names of key material — `.env`,
    `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `*.jks`, `*.keystore`, `id_rsa*`, `id_ecdsa*`,
    `id_ed25519*` — are refused for everyone. [rule 12, ADR-0034 decision 6]
119. **Writing:** the file is copied through a temporary file and a rename (behaviour 14), readable
    by the user only in the private store; the event log gets one `attachment` line whose `new` is
    `{name, bytes, sha256}`. `ticket_attach` is a dry run unless `dry_run: false`, which needs
    `ticket-write` and writes the line of the agent log. No tool removes an attachment; a person
    removes the file. [ADR-0034 decisions 5 and 9]
120. **Reading:** `ticket_show` and the detail list the attachments from the folder by name with
    bytes, SHA-256 and `text` or `binary`; a file without its event line is listed and marked
    `unrecorded`, a folder or link inside `attachments/` is reported as a problem and not listed.
    Ferris IDEA never opens, runs or renders an attachment and no tool returns its content: the
    detail offers **Reveal** (in the system's file manager) and **Copy Path**. [ADR-0034 decision 6,
    ADR-0023 rule 7]

### Costs and test runs of an item (v8)
121. **Costs:** a link of kind `agent-session` whose target is a session id of the session history
    (SPEC-0344 behaviour 2: 13 digits, a dash, 8 hexadecimal digits) resolves to that session of
    the workspace: its client, start, tool calls and errors, and its `cost` lines summed per
    currency — priced lines, the agent's own estimates (SPEC-0344 v5) and lines reported as not
    billed each summed apart — with the number of lines without a price. The item's **cost** is
    the sum over its resolved sessions per currency. Currencies are never converted and an estimate
    is never added to a price. A session the history no longer has says "not in the session
    history" and adds nothing; another target of the kind stays a plain link. [SPEC-0344]
122. **Linking the calling session:** `ticket_create`, `ticket_update`, `ticket_comment` and
    `ticket_finding` take `link_session: true`, which adds an `agent-session` link to the MCP
    session of the call when its server records sessions (SPEC-0344); when it does not, the call
    is refused with that reason and nothing is written. A session already linked is not linked
    again; the link counts toward the 100 links of behaviour 6. [ADR-0008]
123. **Test runs:** a link of kind `test-run` whose target is `<configuration>@<time>` (the
    configuration's name and the run's finish in RFC 3339, split at the last `@`) resolves to that
    run of the test history (SPEC-0088 behaviour 9): tests passed, failed and ignored, and the
    duration. The history keeps 10 runs per configuration; an older run says "not in the test
    history". A link written as `<configuration>@last` is resolved when it is written to the newest
    run of that configuration and refused when the history has none. [SPEC-0088]
124. **Showing:** `ticket_show` answers `cost` (per currency `priced`, `estimated` and `unbilled`
    in micro-units, `unpriced` lines, `sessions`) and for each link of the two kinds `resolved`
    with its numbers or `missing` with the reason. The detail shows a **Cost and tests** section in
    words — "USD 1.23 in 2 sessions · 3 steps without a price", "cargo test · 2026-12-13 10:00 ·
    120 passed, 1 failed" — and leaves it out when the item has no such links. A value that is not
    known is never shown as zero. Reading needs no right. [ADR-0008, behaviour 23]

### Findings filed by agents (v8)
125. **MCP `ticket_finding`** files what an agent found as an item of kind `finding`: `title`,
    `description`, `source` (`inspection`, `test`, `build`, `review`, `security` or `other`),
    `fingerprint` (1 to 500 characters on one line that stay the same when the same problem is
    found again, for example the inspection, the file and the symbol), and optional `priority`,
    `labels`, `links` and `link_session`. The fingerprint is kept as the label `fp-` with the first
    16 hexadecimal digits of the SHA-256 of the source, a zero byte and the fingerprint, beside the
    label `source-<source>`; format 1 needs no field of its own and the list's label filter finds
    every repeat. [ADR-0034 decision 1]
126. **Found again:** when an open item of the store (behaviour 25) has that `fp-` label, nothing is
    created: the answer names that item, and the call adds the comment "Found again by <actor>
    (<source>)" at most once per item and hour. When only items that are not open have it, a new
    item is created with a `ticket` link to the newest of them, so a fix that did not hold reads as
    a regression. [GEN]
127. **Rights:** as `ticket_create` of a `finding` (behaviours 17–22): a dry run unless `dry_run:
    false`, which needs `ticket-write`; the limit of 50 items per hour counts created items, not
    comments; a priority other than `normal` needs a person's confirmation. The answer says
    `would_create`, `created`, `would_comment` or `found_again` with the key. [ADR-0034 decision 5]
128. **Filed without a person:** an agent that files the findings of a run calls `ticket_finding`
    once per finding; the fingerprint keeps a second run from filing them again, so agents file
    findings without a person copying them, and nothing is filed without such a call. [GEN]

### PDF reports (v9, M20.6)
129. **PDF** is a third format of Export (behaviour 86) and `board_export` (behaviour 89): the same
    tables as CSV and Markdown, laid out on A4 pages in portrait. Each page has a header with the
    board, the store's name, the filter and the day (as Markdown's heading, behaviour 87), and a
    footer "Page n of m". A table starts with its name; its header row is repeated on every page it
    continues on. Columns share the page width in proportion to their longest text, at least
    one tenth each; a cell longer than its column is cut and ends in "…". Long tables continue on
    further pages; an export has at most 500 pages, and a larger one is refused with the number
    of pages it would need. The window offers **Save as PDF…** (a PDF is not copied to the
    clipboard). [GEN, ADR-0034 decision 9]
130. **Written by Ferris IDEA itself:** a PDF 1.4 file with the standard font Helvetica (not
    embedded, as every PDF reader has it) in the WinAnsi encoding. A character outside it is
    written as `?`, and the footer of the last page says how many there were ("3 characters could
    not be shown"). The file holds only page content of text and lines: no JavaScript or other
    action, no link, no form field, no embedded file, no external reference, no compression and no
    encryption. Text is written as PDF string literals with `\`, `(` and `)` escaped, so ticket
    text cannot end a string and add an operator. The document information holds only the title
    (the board's name) and the producer "Ferris IDEA": no author, no user or host name, no path and
    no time, so the same board and day give the same bytes. [rule 12, ADR-0007, ISO 32000-1]
131. **Exports are data, not code** (behaviour 88) holds for PDF as well: what a PDF shows is the
    same text as the CSV's values without the formula guard (a PDF has no formulas) and with line
    breaks as spaces. [rule 12]
132. **MCP:** `board_export` with `format: pdf` answers `pdf_base64` (the file in standard Base64),
    `bytes`, `pages`, the number of rows and `untrusted_data`, and no `text`; reading needs no
    right and writes nothing (behaviour 89). `board: cockpit` and, with SPEC-0351 v6, `portfolio`
    take `pdf` as well. [ADR-0008]
133. A PDF of 2,000 items is built in under 300 ms on the reference machine. [GEN]

## Acceptance criteria
- **AK-1** Given a new store, when an item is created, updated and commented, then `item.toml`
  has the envelope, fixed key order, sorted one-per-line lists and no changing timestamp field,
  the comment is its own file, every change is one event line, and reading gives back the same
  item (behaviours 1, 11, 12, 14).
- **AK-2** Given an item, when its state is changed along and against the table, then legal steps
  are kept, illegal ones are refused naming the allowed states, `assigned` without assignee and
  `done` with an unmet criterion are refused; an `item.toml` edited by hand to a state the events
  do not reach reads as unverified (behaviours 3, 13).
- **AK-3** Given values out of bounds, unknown or cyclic dependencies and parents, links of a
  wrong form, then each is refused naming the field (behaviours 6, 7, 8).
- **AK-4** Given several items, when keys are computed and resolved, then ids are UUID version 7,
  keys have the prefix and six Base32 characters, lengthen on a shared start, and resolve from id,
  key, lower case and a longer start, while an ambiguous start is refused (behaviours 9, 10).
- **AK-5** Given two branches that each change another field of one item and add a comment, when
  their `item.toml` texts are merged line by line and their event logs by union, then the result
  has both changes without conflict and reads as verified (behaviours 11, 12, 13).
- **AK-6** Given an agent actor, when it closes an item, cancels one, changes a priority, creates an
  epic, assigns someone else or edits another's title without confirmation, then the model
  refuses; with a person's confirmation it writes and records `approved_by`; the 51st item within
  an hour is refused (behaviours 19, 20, 21).
- **AK-7** Given items with text, when searching with one or several terms in any case, then only
  items that contain every term are found, the title ranks higher, filters and paging hold
  (behaviours 24, 25).
- **AK-8** Given the choice file, when no choice is made, the private store beside the grant file
  is used; a repository choice uses `.ferris-idea/work/` and writes its `.gitattributes`; a choice
  file inside the workspace is ignored (behaviours 12, 15, 16).
- **AK-9** Given an MCP client, when it calls the ticket tools, then reading needs no right and
  marks text as untrusted data; changing tools answer dry runs, refuse `dry_run: false` without
  `ticket-write`, refuse a secret in the text, refuse a change that needs confirmation without a
  window or on Deny, write it on Allow Once, and `ticket_store` needs `settings` and the
  confirmation to choose the repository store (behaviours 15, 17, 18, 19, 22, 23, 26–29).
- **AK-10** Given a store with open, closed and unverified items, when the window's model lists
  them, then open items come newest first with key, kind, title, state, priority unless normal
  and assignee, unverified states are marked, Show Closed adds the closed ones, and the
  selection stays on its item across a reload (behaviours 31, 32).
- **AK-11** Given a typed filter, when it holds several terms in any case, then the rows are the
  search hits in ranking order with the Show Closed setting; Backspace and Escape shorten and
  clear it; an empty result, an empty store (naming the store) and a remote project each give
  their message, and reading problems are notes (behaviours 33, 35, 36).
- **AK-12** Given the window in the workbench, when it is opened from its action, then it lists
  the items of the workspace store, the detail shows the selected item's description and
  comments as plain text, and the tool window is known to `tool_windows` as `tickets`
  (behaviours 30, 34).

- **AK-13** Given a store and a person's actor, when the window's editing creates an item of
  kind `epic` with priority `high`, edits its title and labels, comments, and moves it along the
  table to `cancelled`, then each is written without a question and with the person as actor,
  only changed fields become events, a guard or a secret is refused naming its reason or field
  with nothing written, and a field changed meanwhile on disk is kept unless the person changed
  the same field, which is refused naming it (behaviours 38–43).
- **AK-14** Given the window in the workbench, when a person uses New, Edit, Comment and Move to,
  then the files of the store hold the change, the list shows it and the selection stays on the
  item (behaviours 39–44).
- **AK-15** Given items in several states, when the board is built with and without Show Closed,
  a filter and swimlanes, then there is one column per state in the table's order, counts count
  every item of the state, closed columns hide their cards without Show Closed and say how many,
  a column above its WIP limit warns, and lanes group by assignee or kind in their order
  (behaviours 46–48, 50, 51).
- **AK-16** Given the board, when a card is dropped on an allowed column, on a column the table
  forbids and on `assigned` without an assignee, then the first changes the state as the person
  and the others write nothing and explain why (behaviour 49).
- **AK-17** Given the settings folder, when the view, the swimlanes and WIP limits are saved and
  read again, then they come back per workspace, and a `ticket-boards.toml` inside the workspace
  is ignored (behaviour 52).
- **AK-18** Given an MCP client, when it calls `ticket_board`, then it gets columns, counts,
  limits and cards with `untrusted_data` without a right; `set_wip` is a dry run by default and
  needs `settings` for `dry_run: false`; `ticket_update` with `kind` changes the kind, and an
  agent's change to `epic` needs a person's confirmation (behaviours 19, 28, 53).

- **AK-19** Given an item, when the planning fields are set, changed and cleared, then
  `item.toml` writes them in their order with `format = 2` only while one is set, each change is
  one event, values out of bounds, a non-date, `due` before `start` and an unknown iteration are
  refused naming the field, and an agent's change needs a person's confirmation (behaviours 56,
  57).
- **AK-20** Given iteration files, when they are saved and read, then they carry the envelope,
  `end` before `start` and more than 92 days are refused, and the settings keep the board choice,
  the estimate unit and `urgent_days` per workspace (behaviours 58, 59).
- **AK-21** Given items with estimates in a current and two ended iterations and an event log of
  their states, when the Scrum board is computed for a given day, then the backlog holds the
  unplanned and carried-over items in order, the groups and sums are right, burndown, burnup and
  scope per day follow the event log, velocity is the mean of the last three ended iterations,
  and unestimated and unverified items are counted apart (behaviours 61–65).
- **AK-22** Given a dependency graph with durations, dates, a milestone, a done item and a cycle,
  when the schedule is computed for a given day, then earliest and latest dates, slack, the
  critical path, late items and the cycle left out are as the critical path method gives
  (behaviours 66–68).
- **AK-23** Given open items of every priority with and without `urgent` and due dates, when the
  matrix is computed, then each lands in its quadrant, and moves change priority and `urgent` as
  behaviour 71 says or are refused for an urgency by date (behaviours 70, 71).
- **AK-24** Given an MCP client, when it calls `ticket_scrum`, `gantt_schedule` and
  `ticket_eisenhower`, then they answer without a right with `untrusted_data`; `iteration_save`
  and `ticket_update` with planning fields are dry runs by default, need `ticket-write` and a
  person's confirmation for `dry_run: false`; `ticket_board` with `set_view` needs `settings`
  (behaviours 57, 72).
- **AK-25** Given the window in the workbench, when the person chooses Scrum, Gantt and
  Eisenhower, then each board shows the store's items as computed by its model, the choice is
  kept for the workspace, and planning an item into an iteration and moving a card between
  quadrants write the change as the person (behaviours 59, 62, 69, 71, 73).
- **AK-26** Given an item and a configured agent, when the person chooses "Work on this with an
  agent ▸" and the agent, then the session starts linked to the item's key, the detail and the card
  show its status with Show session, the item is unchanged, Open inbox opens the inbox; over MCP
  `agent_host_start` with `ticket` links the session and refuses an unknown key (behaviours
  76–79; window test `ai_window::a_session_works_on_a_ticket` of SPEC-0363, MCP
  `agent_host_start_links_a_ticket`).

- **AK-27** Given items moved through their states on given days, one created inside the period,
  one unverified and one cancelled, when the cumulative flow diagram is computed for 14 days, then
  each day's counts per state are exact, the later item counts from its creation on, the unverified
  item is counted apart, the cancelled one counts only with Show Closed, and `done_in_period` is
  right (behaviour 82; `crates/core/tests/it/plan_boards.rs`).
- **AK-28** Given an MCP client, when it calls `ticket_flow` with and without filters and `days`
  out of bounds, then it gets the days and counts of AK-27, the bounds are refused, no right is
  needed, and `ticket_board` `set_view: flow` is kept (behaviours 82, 84).
- **AK-29** Given the window in the workbench, when the person chooses Scrum, Gantt and Flow, then
  the Scrum board shows the burnup chart with done and scope per day, the Gantt board an arrow per
  drawn dependency with "critical" on the critical path's arrows, and Flow a band per state with
  the legend, the period choice kept in the settings (behaviours 80–83).
- **AK-30** Given tables with commas, quotes, line breaks, a cell that begins with `=` and ticket
  text with Markdown and HTML, when they are exported, then the CSV is RFC 4180 with the formula
  guard and the Markdown escapes the text; each board gives its tables with the columns of
  behaviour 86 (behaviours 86–88; `crates/core/tests/it/export.rs`).
- **AK-31** Given an MCP client, when it calls `board_export` for each board and the cockpit in
  both formats, then it gets the text and rows of AK-30 without a right and nothing is written;
  given the window, Export › Copy as CSV and Copy as Markdown put the shown board on the
  clipboard (behaviours 86, 89).
- **AK-32** Given stages over adjacent columns, when stages that overlap, skip a column, mix
  closed states or repeat a name are saved, then each is refused naming the row; given valid
  stages, the board shows one column per stage with its count over all its states and its limit,
  the states' own limits are removed, and a drop on a stage moves the item to the first state the
  table allows or writes nothing with the reason (behaviours 91–93; core and MCP `set_stages`).
- **AK-33** Given ranked and unranked items, when cards are reordered, then only the moved item gets
  a rank between its neighbours, unranked items above the place get ranks in their shown order,
  an exhausted gap re-ranks the column evenly, columns and backlog stand in rank order, the item is
  written in format 2, and an agent's `rank_before` needs the right and a person's confirmation
  (behaviours 94–97).
- **AK-34** Given iterations and items, when the Scrumban board is computed and a backlog card is
  pulled onto a column, then the backlog holds the open items outside the iteration in rank order,
  the pull sets the iteration and the state, a refused state still sets the iteration with the
  reason, and the planning trigger reports `planning_due` below its count (behaviours 98–100).
- **AK-35** Given items moved through their states on given days, when the Lean board is computed,
  then its flow numbers equal the cockpit's flow tile for the period, the value stream's mean days
  per state and efficiency are exact, the percentiles are by nearest rank with "not enough data"
  below 3, and Kaizen holds the `improvement` items in its three columns; `ticket_lean` answers the
  same without a right (behaviours 101–103).
- **AK-36** Given open items, when the to-do list is computed, ticked and added to, then it stands
  in rank, due and backlog order, a tick walks the shortest legal path to `done` with one event per
  step or writes nothing for an unmet criterion, unticking reopens to `ready`, an added title
  becomes a task ranked first, and each row has its schedule bar (behaviours 104–108).
- **AK-37** Given epics with and without dates and children and milestones, when the roadmap is
  computed, then each span and its sources, the progress with points, "late by" and the
  unscheduled epics are exact; `ticket_roadmap` answers the same without a right (behaviours
  109–112).
- **AK-38** Given a schedule, when a baseline is saved, saved again under the same name, read with
  a foreign kind, too large or naming unknown ids, then the first is written, the second refused,
  the bad files refused with the ADR-0021 message and unknown ids ignored; after items move, the
  variances per item and of the finish are exact; `gantt_baseline` saves only with `dry_run:
  false` and `ticket-write` (behaviours 113–115).
- **AK-39** Given the window in the workbench, when the person chooses Kanban with stages,
  Scrumban, Lean, To do and Roadmap and a Gantt baseline, then each shows the parts of behaviours
  91–114 with names and test ids, reordering by dragging ranks the card, ticking a to-do row moves
  it to done, and Export offers the new boards (behaviour 116).

- **AK-40** Given an item and files in the workspace, when a text file, a text file with a secret,
  a binary file, a key file name, a link, a used name and a file over 10 MiB are attached, then
  the first is copied with one `attachment` event of its size and SHA-256, the others are refused
  naming the rule, an agent's binary attachment needs a person's confirmation, and `ticket_show`
  lists the attachments without their content (behaviours 117–120).
- **AK-41** Given sessions in the session history with priced, estimated, unbilled and unpriced
  `cost` lines in two currencies, and runs in the test history, when an item links two sessions,
  one pruned session and two test runs, then its cost per currency, the counts and the run results
  are exact, the pruned session and an older run say why they are missing, nothing unknown is
  zero, `@last` resolves to the newest run, and `link_session` links the calling session once or
  is refused without a recording server (behaviours 121–124).
- **AK-42** Given a store, when `ticket_finding` files a finding, files it again, files it after
  the first was done, and files one with another source, then it creates one item with its `fp-`
  and `source-` labels, comments the open item at most once an hour instead of a second item,
  creates a new item linked to the done one, and creates a separate item for the other source;
  without `ticket-write` only the dry run answers (behaviours 125–128).
- **AK-43** Given the window, when the person attaches a file and opens an item with linked
  sessions and test runs, then the detail lists the attachment with Reveal and Copy Path and shows
  Cost and tests in words, and no attachment is opened (behaviours 117, 120, 124).
- **AK-44** Given a Kanban board with ticket text holding `(`, `)`, `\`, a line break, a
  character outside WinAnsi and a text longer than its column, when it is exported as PDF, then
  the file starts with `%PDF-1.4`, every page has its header and "Page n of m", the strings are
  escaped, the character is `?` and counted on the last page, the long text ends in "…", the file
  holds none of `/JavaScript`, `/JS`, `/URI`, `/Launch`, `/AcroForm`, `/EmbeddedFile`, `/OpenAction`,
  `/AA` and no date, and the same board gives the same bytes twice; a board of 2,000 items splits
  over pages with the header row repeated, and a board above 500 pages is refused with its count
  (behaviours 129–131, 133).
- **AK-45** Given the MCP server, when `board_export` is called with `format: pdf`, then it answers
  Base64 that decodes to the file of AK-44 without a right; in the window Export › Save as PDF…
  writes that file (behaviours 129, 132).

## Out of scope
- Gantt: dependency types other than finish-to-start, lag, a working calendar, summary bars for
  epics and dragging bars: next versions. Scrum: iteration membership over time from the event log
  (D7), shared board definitions. Lean: a value stream over custom steps other than the states,
  Monte Carlo forecasts. Roadmap: lanes by label or team, dragging epics. Baselines: deleting or
  renaming one in the window (a person removes the file).
- The cockpit and its KPIs: ROADMAP M20.4, SPEC-0351. The event log is kept for them.
- Editing parent, dependencies, links and acceptance criteria in the window, confirming a
  field-wise merge of a conflicting `item.toml`, and shared board definitions in the store's
  `boards/` folder: next versions; until then the MCP tools and the files.
- **Next slices, in this order:** M20.4 the cockpit (SPEC-0351); M20.5 tracker import and
  sync over official APIs; v9: the portfolio over several projects (SPEC-0351 v6, with M13.2).
  PDF: charts as drawings (the tables carry their values), fonts other than Helvetica and
  characters outside WinAnsi, landscape pages, PDF/A. Each
  extends format 1 without changing the fields above.
- The project room store (ADR-0034 decision 2, M6.15), the private store as its own Git
  repository, moving items between stores, items with `visibility = "private"`, and marking a
  false secret match: next versions.
- Standing rights `ticket-triage` and `ticket-manage` that skip the question of behaviour 19
  (ADR-0034 open question 3, alternative): a Project Owner decision.
- File tools refusing paths inside a store (ADR-0034 decision 5): until then an agent with `write`
  can change the files, and the result reads as unverified (behaviour 13).
- A search index and external tracker sync (M20.5).
- Attachments: previews, removing or renaming one in the window, attachments of comments, and a
  content scan of files that are not text (v8 asks a person instead). Costs: conversion between
  currencies, budgets per item (SPEC-0351 cockpit).
- A JSON Schema of the kinds `work-item` and `work-store` under `docs/formats/`.

## Known deviations from the reference
The reference keeps tasks in external trackers and a local list of current tasks; nothing of it is
copied. Deviations from common trackers, on purpose:
- **D1** The store is private by default; sharing through the repository is a person's deliberate
  choice (behaviour 15).
- **D2** Ticket text is untrusted data for agents, and an agent cannot close, cancel or
  reprioritise without a person's confirmation for that call (behaviours 19, 23).
- **D3** No sequential numbers: keys from random ids never collide across branches and machines
  (behaviour 10).
- **D4** Board columns are the fixed states, never states of their own, and a WIP limit warns
  instead of refusing a move (behaviours 47, 50).
- **D5** Saving an edit writes only the fields the person changed and refuses when one of them
  changed meanwhile, instead of overwriting the item with the form (behaviour 40).
- **D6** A rank is a sortable string between its neighbours, so reordering changes only the moved
  item and two branches that reorder different items merge without conflict, instead of a position
  number that renumbers the whole column; unranked items keep the order by priority and age
  (behaviours 61, 94–96).
- **D7** Burndown and burnup count the iteration's members of today, not the membership of each
  day; a change of scope during the iteration shows as a changed scope line from the day it is
  read, not on the day it happened (behaviour 63).
- **D8** A late item is shown late; the schedule never moves its due date or its dependencies
  silently (behaviour 68).
- **D9** An agent cannot plan (estimate, iteration, dates, urgency) without a person's
  confirmation for that call (behaviour 57).
- **D10** Exports guard spreadsheet formulas and escape Markdown instead of writing ticket text
  as it is (behaviour 88): common trackers' CSV exports open as formulas in spreadsheet programs.
- **D11** A stage only shows several fixed states together and a drop picks the first state the
  table allows, instead of columns that are states of their own (behaviours 91–92, D4).
- **D12** Ticking a to-do item walks the transition table one step at a time with every event
  written, instead of jumping to done past the table (behaviour 106).
- **D13** A baseline never changes once saved and a name is never reused, so a variance always
  refers to the plan as it was (behaviour 113).
- **D14** Attachments are files a person can reveal, never opened, rendered or run by Ferris IDEA,
  and an agent's file that cannot be scanned for secrets needs a person's confirmation (behaviours
  118, 120): hosted trackers preview attachments in the browser.
- **D15** Costs stay in their currency, estimates apart from prices, and what is not known is said,
  never shown as zero (behaviours 121, 124).
- **D16** A finding found again comments its open item instead of filing a duplicate, and one found
  after its item was closed is filed as a new item linked to the old one (behaviour 126).
