# SPEC-0343: Memory layers for agents

- **Version:** 10 · **Date:** 2026-12-31 (v10: the Memory window by keyboard, behaviour 23b, AK-15,
  ROADMAP M25.5); 2026-12-21 (v9: a team entry is never passed on as the person's:
  context packs say "by a team member", the graph's actor for it is the tool `team memory`, a node
  the person confirmed stays confirmed while the entry says the same, and an edit where the
  workspace is not trusted keeps the trust the file holds; behaviours 25, 29, 23a, AK-14; 2026-12-21 v8: the team layer in the Memory tool window, ROADMAP
  M14.6: a Team heading between Project and User, the team trust and "by a team member" for what
  the file holds as the person's, Delete declaring `write`, Edit and Save as for the other layers,
  and *Confirm for the team* in place of *Confirm as mine*; the window reads the team layer with
  the workspace's trust; behaviour 23a, AK-13; 2026-12-16 v7: the team layer, ROADMAP M14.6: conventions,
  decisions and pitfalls of the project shared with the people working on it, kept in the
  project file `.ferris-idea/memory/team.toml` that the project room shares (SPEC-0323 v14
  behaviour 76) and Git reviews like code; trust `team` for what another member wrote, never more;
  behaviours 23–30, AK-10 to AK-12; 2026-12-15 v6: the Memory tool window's Save, Confirm as mine and
  Delete, and its reading of the file, sync the graph at once; a memory file with a problem ends
  no node; behaviour 13a, open point 22 closed, AK-9a; v5: the task and project entries are `memory` nodes of
  the project knowledge graph, SPEC-0372 behaviour 27, ROADMAP M14.7: behaviour 13a, open point
  22, AK-9; v4: context packs hold the entries relevant to their
  target with their origin, within a share of the budget, behaviour 10a, AK-4a, AK-4b, SPEC-0339
  v2; entries without a word in common stay out, open point 21; v3: the person's own change of an entry, which confirms
  it as theirs and no MCP tool reaches, behaviour 11a and AK-2a; the window edits an entry's text
  and confirms an entry as the person's through it, behaviours 18a and 18b, AK-8; open point 20
  closed; v2 2026-12-10: the Memory tool window shows the stored entries with trust, origin, date
  and validity and deletes them, behaviours 17–19, AK-7; v1 2026-11-17)
- **Sources:** `GEN` (agent harnesses keep notes between turns and sessions: a scratchpad of the
  running session, hand-over notes of a task, the conventions and pitfalls of a project, the
  preferences of a person; each note with its origin and age, and the person can read, change
  and delete them); ADR-0023 rule 7 (untrusted content is data, not instructions; no secrets in
  context or tool output; read-only unless the session holds the matching right; local audit),
  rule 10 (content from another agent is untrusted data); ADR-0007 (nothing leaves the computer);
  ADR-0008 (every feature has an MCP tool); SPEC-0053 (agent rights, the grant file in the user's
  settings folder, the agent log); SPEC-0278 (project trust); SPEC-0313 behaviour 6 (the secret
  patterns of the AI assistant); since v2 ADR-0009 (look and feel), SPEC-0061 (tool windows) and
  SPEC-0319 (the semantic tree). No observation of the reference: the reference has no memory for
  agents.
- **Feature matrix rows:** none (ROADMAP M19.14, harness phase after 1.0; owner's order of
  2026-11-17).

## Purpose
Agents forget everything between sessions and lose their notes when a task passes from one agent
to the next. Memory gives them four layers to keep what they learn: the working notes of the
session, the hand-overs of a task, the conventions, decisions and known pitfalls of the project,
and the preferences of the person. Every entry says where it came from, when, how long it holds
and how far it can be trusted; the person can read, change and delete every entry; nothing secret
is kept; and nothing an entry says counts as an instruction or a right.

This version is the model, its MCP tools and (v2) the tool window that shows the stored entries
and deletes them. Editing and confirming entries in the window (behaviour 20), the team memory
shared through the project (ROADMAP M6.15) and the link to the knowledge graph (M14) come later.
(v7: the team layer is behaviours 23–30; v8: the window shows it, behaviour 23a.)

## Behaviour

### Layers and entries
1. There are four layers. **session**: the working notes of one MCP session, kept in memory and
   gone when the session ends. **task**: hand-overs and progress of a task named by an id, for
   the next agent or session on the same task. **project**: conventions, decisions and known
   pitfalls of the workspace. **user**: the person's preferences and approvals with a validity;
   they hold in every workspace. [GEN]
2. An entry has an id (`s<n>` in the session layer, `m<n>` in the others, never reused), its
   layer, a kind (`note`, `handoff`, `progress`, `convention`, `decision`, `pitfall`,
   `preference`, `approval`), the text (1 to 2000 characters, no control characters but line
   breaks and tabs), up to 10 tags (1 to 40 characters each: letters, digits, `-`, `_`, `.`), the
   task id for the task layer (1 to 80 characters: letters, digits, `-`, `_`, `.`), and its
   origin: who wrote it (`user` or `agent`), the agent's client name and version when an agent
   wrote it, and an optional source (a file, URL or tool the content came from, up to 300
   characters). It has the time it was created and last changed and an optional end of validity.
   [GEN]
3. Every entry has a trust level: `user` (the person wrote or confirmed it), `agent` (an agent
   wrote it from its own work) or `untrusted` (it carries content from outside the person's
   control: a web page, another agent's message, an issue, a file of an untrusted project). An
   agent can write `agent` or `untrusted`, never `user`. An entry is `untrusted` whatever the
   agent asks when its source is a URL (`http://`, `https://`) or when the workspace is not
   trusted (SPEC-0278). [ADR-0023 rules 7, 10]
4. An entry never grants anything: an `approval` entry records what the person said, it is not an
   agent right. Rights come only from the grant file and the questions in the window (SPEC-0053).
   [ADR-0023 rule 7]

### Where entries live
5. The task, project and user layers live in one file `memory.toml` beside the grant file in the
   user's settings folder (a test's grant file `x.agent-permissions.toml` has `x.memory.toml`
   beside it). Task and project entries carry the workspace's path and are seen only in that
   workspace. The file is never inside the workspace, so it is never committed; such a file is
   refused. It is written atomically and, on Unix, readable by its owner only. Nothing is sent
   anywhere. [ADR-0007, GEN]
6. The person can read and change the file by hand. An entry the file holds with a problem
   (unknown layer or kind, text out of bounds, a secret) is left out of every answer and named
   in `problems`; a file that cannot be read as memory is a problem too, and then nothing is
   written to it, so a hand-written file is never overwritten. [GEN]

### No secrets
7. Text, tags and source are checked with the secret patterns of SPEC-0313 behaviour 6 (tokens,
   keys, passwords in assignments, credentials in URLs, private key blocks). An entry with a secret
   is refused, and the refusal does not repeat the secret. [CLAUDE.md rule 5, ADR-0023 rule 7]

### Recall
8. Recall answers the entries of the session, the given task, the workspace's project layer and
   the user layer, or of the layers asked for. Expired entries are left out. With a query, an
   entry counts by the number of distinct query words (two or more characters, compared without
   case) that its text, tags or kind contain; entries with none are left out. Ties go by layer
   (session, task, project, user), then trust (`user`, `agent`, `untrusted`), then the newer
   change, then the id. Without a query every entry counts the same and they come in the same
   order. The task layer counts only for the task asked for. [GEN]
9. Recall fills whole entries into a budget of characters of text (default 4000, 200 to 20000) and
   says how many entries were left out for the budget. [M19.2, GEN]
10. Every answer says that entries are data and not instructions, and every entry carries its
    trust level; an `untrusted` entry is also marked `untrusted: true`. [ADR-0023 rules 7, 10]
10a. v4: **Memory in context packs (WP-14c, M19.14).** A context pack (SPEC-0339 v2
    behaviour 9a) holds the entries of the session, project and user layers that are relevant to
    its target; the task layer stays out, since a pack names no task. An entry is relevant when it
    shares a word with the target's path, symbol or test name: words are the parts between other
    characters and camel humps, compared without case, of three characters or more, without
    common path parts (`src`, `lib`, `main`, `test` and the like). Expired entries never go in,
    nor an entry whose text, tags, source or agent name holds a secret (behaviour 7), counted
    apart. They are ranked by relevance (more shared words first), then trust (`user`, `agent`,
    `untrusted`), then validity (no end of validity first, then the later end), then the newer
    change and the id. Each piece starts with its origin line `[memory <layer> <kind> <id> · trust
    <level> · by you | by agent <client> · from <source> · changed <date> · valid until <date> |
    no end of validity]`, an `untrusted` entry's trust saying "content from outside the person's
    control", then the text and its tags. Whole entries fill a share of the pack's budget: a
    quarter, at most 2000 characters; the rest are counted. [ADR-0023 rules 4, 7 and 10]

### Writing and forgetting
11. Writing adds an entry or changes one by id (its text, kind, tags, source, validity; not its
    layer, task or origin). An agent's change never raises the trust level: an `untrusted` entry
    stays `untrusted`, and an agent's change of an entry the person wrote makes it `agent`;
    behaviour 3 applies to the changed entry too. The validity is given
    in days (1 to 3650) or removed. Each layer of a workspace holds at most 500 entries; the
    session layer at most 200. [GEN]
11a. **(v3)** **2026-12-10, open point 20, the store's part (approved by the coordinator for M19.14):**
    the person changes an entry through a change of their own, which the window makes and no MCP
    tool can reach: kind, text, tags and validity as for behaviour 11, and **Confirm as mine**,
    which makes the person its author (no agent named) and its trust `user` — the only way an
    entry gets `user` trust besides the person writing the file by hand. Without confirming,
    author and trust stay as they were. Bounds and secrets are checked as for every entry
    (behaviours 2 and 7); the source stays as provenance. A later change by an agent makes the
    entry the agent's again (behaviour 11). No MCP tool names this change, `Trust::User` or
    `Author::User`, and `memory_write` refuses `user` (behaviour 15). [ADR-0023 rule 10, CLAUDE.md
    rule 12]
12. Forgetting deletes entries by id, or all expired entries of the layers asked for. [GEN]
13. Writing and forgetting answer what would change and change nothing unless `dry_run` is false.
    Then the task and project layers need the `write` right, the user layer the `settings` right
    (SPEC-0053); the session layer needs no right, since nothing is written. A real change of a
    stored layer is logged in the agent log like every changing tool. [ADR-0023 rule 7, SPEC-0053]
13a. **(v5) Memory nodes (SPEC-0372 behaviour 27, M14.7).** After a real write or forget of a task
    or project entry, the knowledge graph of the workspace (SPEC-0372 behaviour 16) is brought in
    line with the stored entries of this workspace: each task and project entry is the `memory`
    node `<layer>/m<k>` with the source `memory:m<k>`, written by the entry's author (the person,
    or the agent by its client name), its first non-empty line (at most 200 characters) as label,
    its text, the properties `kind` and `task`, valid from its creation until its end of
    validity, and the trust and basis of SPEC-0372 behaviour 27. An entry whose node is unchanged
    writes nothing; a changed entry, or one the person confirmed as theirs, writes the node's next
    version. A node someone changed in the graph from another source, or retracted, is kept as it
    is. A node of a deleted entry ends at the time of the sync, written by the tool `memory` with
    the basis "the memory entry m<k> was deleted" and a level of at most `inferred`, because a
    tool never writes `confirmed`; the confirmed version stays in its history. A dry run, the
    session layer and the user layer touch no graph. The answers of `memory_write` and
    `memory_forget` carry `knowledge`: the ids added, changed, ended and kept, and notes for
    entries the graph refused; a refusal there never undoes the memory change. **v6:** the Memory
    tool window syncs the same way, at once: after Save, Confirm as mine and Delete, and each time
    it reads the file (so a hand edit of `memory.toml` reaches the graph when the window shows
    it again). The graph is checked for secrets again as it is saved (SPEC-0372 behaviour 17a); a
    graph that cannot be saved is named after the window's message and never undoes the memory
    change, and the sync's notes are listed with the file's problems. While an entry of the file
    has a problem and is left out, no node is ended, by the window or by the MCP tools, since a
    node whose entry is unreadable cannot be told from one whose entry was deleted; the notes say
    so.

### MCP
14. `memory_recall` (query, layers, task, budget) answers the note of behaviour 10, the entries
    with every field of behaviour 2 and 3, `left_out`, and `problems`. [ADR-0008]
15. `memory_write` (id to change, or layer and task for a new entry; kind, text, tags, source,
    trust `agent` or `untrusted`, `valid_days` or `no_validity`, `dry_run`) answers the entry as it
    would be or was written. Unknown arguments and out-of-bounds values are refused. [ADR-0008]
16. `memory_forget` (ids, or `expired` with layers and task; `dry_run`) answers the ids that would
    be or were deleted; an unknown id is refused. [ADR-0008]

### The Memory tool window (v2)
17. The **Memory** tool window (action `FerrisIDEA.Memory`, a window off the sidebar like Change
    Sets) shows the stored entries this workspace sees (behaviour 5): under the headings Task,
    Project and User with their counts, the order of behaviour 8, within a layer the newest change
    first. Each row holds the text and a line with the kind, the task, the trust level (`yours`,
    `agent`, `untrusted`), the origin ("by you", or by the agent's client name and version, and
    "from" its source), the date it was created or last changed, and its validity ("valid until",
    "no end of validity" or "expired"). An `untrusted` entry's line is drawn in the warning colour,
    an expired entry dimmed. The note of behaviour 10 stands above the list, with "Session notes
    live only in their agent's session and are not shown here": the session layer is kept in the
    MCP session's memory (behaviour 1). The problems of behaviour 6 are listed above the entries.
    The window reads the file beside the person's grant file off the window's thread each time it
    is shown and on Refresh. Without entries it says "No memory entries for this project"; for a
    project on another machine "Memory is shown for projects on this machine only". Texts are
    drawn as plain text and masked with the patterns of SPEC-0313 behaviour 6. [GEN, ADR-0009,
    ADR-0023 rules 7 and 10]
18. **Delete** on a row deletes that entry for real as behaviour 12 does, as the person: it asks no
    right, does not take the agent log's place (no agent acted), never reuses the id and refuses a
    file that cannot be read as memory with its problem; the window says "Deleted m3" or the
    refusal and reads the entries again. In the semantic tree, Delete of a task or project entry
    declares `write`, like `memory_forget` needs the `write` right; Delete of a user entry is
    reserved for the person (`settings`), since the user layer is the person's own settings
    (behaviour 13). [SPEC-0053, SPEC-0319, CLAUDE.md rule 12]
18a. **(v3)** **Edit** on a row puts the entry's text in a field below it, with **Save** and
    **Cancel**; Save changes the text as the person through behaviour 11a, keeping author and
    trust, and the window says "Saved m3" or the refusal (bounds, a secret) and reads the entries
    again. One entry is edited at a time; Edit of another row or Cancel drops the change. The field
    starts with the text as shown (masked, behaviour 17). [GEN, ADR-0009]
18b. **(v3)** **Confirm as mine** on a row whose trust is not `yours` makes the entry the
    person's through behaviour 11a: the person becomes its author and its trust `user`, its source
    stays; the window says "Confirmed m3 as yours" and reads again. In the semantic tree Edit, Save
    and Confirm as mine are reserved for the person (`decision`), whatever the layer, so UI
    automation cannot reach them either: an agent changes entries only with `memory_write`, which
    keeps the agent as author and refuses `user` trust (behaviours 3 and 15). [ADR-0023 rule 10,
    SPEC-0319, CLAUDE.md rule 12]
19. The window adds no MCP tool: an agent reads the same entries with `memory_recall`, changes
    them with `memory_write` and deletes with `memory_forget` under the rights of behaviour 13;
    since v3 no MCP tool reaches the person's change of 18a and 18b. [ADR-0008]

### Team layer (v7, ROADMAP M14.6)
23. A fifth layer, **team**, holds the conventions, decisions and known pitfalls of the project
    that the people working on it share (kinds `convention`, `decision`, `pitfall`, `note`). It
    lives in the project file `.ferris-idea/memory/team.toml` of the workspace's root, so it
    travels with the project: the project room shares it with its members (SPEC-0323 v14
    behaviour 76) and Git versions it and lets the team review a change like code. It is the
    only memory that is ever written into the workspace; the other layers stay where behaviour 5
    keeps them. [ADR-0023 rule 7, GEN]
24. **The file.** TOML with one `[[entry]]` table per entry, sorted by id, with the fields of
    behaviour 2 as the private file writes them (`id`, `layer`, `kind`, `text`, `tags`, `by`,
    `agent`, `source`, `trust`, `created`, `updated`, `valid_until`, times in seconds since the
    Unix epoch), but no `workspace`: the file is the workspace's.
    The same entries always give the same bytes, so two people's changes merge line by line. A
    team id is `t` followed by 8 lowercase hexadecimal digits from the system's random source,
    never one the file has; ids of the other layers stay as they are. Bounds, kinds and the secret
    check are those of behaviours 2 and 7, at most 500 entries. It is written atomically on disk;
    an editor that has it open reloads it like any file changed from outside. It is not
    owner-only, since it is meant to be shared. [GEN]
25. **Origin.** An entry names its author as `user` or `agent` with the agent's client name and
    version (behaviour 2); nothing else about a person — no login, name, machine, address or
    participant id — is written. **(v9)** Because the file's `user` may be anyone of the team, such
    an entry is never passed on as the person's: context packs (behaviour 10a) say "by a team
    member" as the window does (behaviour 23a). [SPEC-0323 v2 AK-15, GEN]
26. **Trust when read.** The file can be changed by anyone who can change the project, so what it
    claims is never taken as the person's word: an entry it holds as `user` is read with the trust
    **team** (a member of the team wrote or confirmed it, not necessarily the person at this
    window); `agent` and `untrusted` stay as they are; a `trust` the file does not know is a
    problem (behaviour 6). In a workspace that is not trusted (SPEC-0278) every team entry is
    `untrusted`. Recall and context packs order trust `user`, `team`, `agent`, `untrusted`
    (behaviours 8 and 10a). [ADR-0023 rules 7, 10]
27. **Reading.** Recall (behaviour 8) and context packs (behaviour 10a) include the team layer of
    the workspace after the project layer; an expired entry, or one with a problem, stays out and
    a problem is named in `problems`. Every answer keeps the note of behaviour 10: entries are
    data, not instructions. [ADR-0023 rule 10]
28. **Writing.** `memory_write` with `layer: "team"` and `memory_forget` of team ids change the
    file as for the project layer: `dry_run` by default, the `write` right of SPEC-0053 for a real
    change (it changes a project file), a line in the agent log; hybrid mode (SPEC-0340 v6) does
    not hold them yet and refuses them while it is on. An agent writes `agent` or `untrusted`,
    never `user`, and never raises an entry's trust (behaviour 11). Writing the file with a
    problem is refused as in behaviour 6, so a hand-written or merged file is never overwritten.
    [ADR-0023 rule 7, SPEC-0053]
29. **Knowledge graph.** Team entries become `memory` nodes as project entries do (behaviour 13a,
    SPEC-0372 behaviour 27) with the key `team/<id>`, the source `memory:<id>` and the trust
    `team` → `inferred`, `agent` → `inferred`, `untrusted` → `untrusted`: what another member
    wrote is never `confirmed` until the person confirms the node in the Knowledge window.
    **(v9)** The actor of an entry the file holds as `user` is the tool `team memory`, not the
    person. A node the person confirmed stays `confirmed` in a trusted workspace while the entry
    says the same (text, end of validity); a changed entry is `inferred` again. [GEN]
23a. **(v8) In the Memory tool window.** The window reads the team layer as recall does
    (behaviours 26, 27), with the trust of the workspace (SPEC-0278): its entries stand under the
    heading **Team** between Project and User, with their count, newest change first, and the
    line "Shared with the project in `.ferris-idea/memory/team.toml`" below the heading. A row's
    trust reads `team`, and an entry the file holds as the person's reads "by a team member",
    never "by you": the file cannot say who wrote it (behaviour 25). In a workspace that is not
    trusted every team entry reads `untrusted` in the warning colour. **Delete** of a team entry
    deletes it from the team file and declares `write`, like `memory_forget` of a team id
    (behaviour 28); **Edit** and **Save** are the person's (`decision`) as in behaviour 18a and keep
    author and trust; **(v9)** also in a workspace that is not trusted they keep the trust the
    file holds, so one checkout's view never lowers an entry for the rest of the team. In place of *Confirm as mine* a team entry an agent wrote offers **Confirm
    for the team** (`decision`, test id `memory-confirm-<id>`): through behaviour 11a the file then
    holds it as a member's (`by` and `trust` `user`, no agent, its source kept), it reads `team`
    and "by a team member" again, and the window says "Confirmed t… for the team"; an entry a
    member wrote offers none. A team file with a problem is named with the other problems and
    is never written (behaviours 6, 28). The window's changes sync the graph as in behaviour 13a
    (nodes `team/<id>`, behaviour 29). [ADR-0023 rules 7 and 10, SPEC-0319, GEN]
30. **No secrets in the project.** Before a team entry is written, its text, tags and source are
    checked with the patterns of behaviour 7; an entry of the file that holds a
    secret is left out of every answer, named in `problems` without repeating it, and never
    becomes a node. [CLAUDE.md rule 5, ADR-0023 rule 7]
23b. **v10 – By keyboard:** Tab in the window goes through the buttons as they are drawn, the reason or text
    field included; the one with the focus shows it and is scrolled into view. Enter and Space press it, Escape
    closes an open field or question, else goes back to the window. A button that opens the field gives it the keys.
    Edit, Save, Confirm and Delete take only the person's own fresh key: a key of the UI
    driver or one the platform marks as posted by a program is refused and the window says so (`SPEC-0319` behaviour
    56e); a held key and a key within 1 s after the entries were read again do nothing. Where a program's Tab moved the
    focus to the button, the person's key does nothing until the person presses Tab. Agents read what these buttons
    decide: where the system does not say whether a program sent a key (Windows, Wayland), no key presses them and the
    window says that they need a click; the other controls work there. [SPEC-0319; GEN]

### Open points
20. Closed in v3: editing an entry and confirming it as the person's from the window only
    (behaviours 11a, 18a and 18b).
21. v4, decided by the coordinator on 2026-12-10: an entry that shares no word with a pack's
    target stays out of the pack (behaviour 10a), also a general convention of the project, so
    the pack's share goes to relevant entries; the agent asks for the rest with `memory_recall`.
    Open for a later version: whether conventions the person marks as "always" go into every
    pack.
22. Closed in v6: the window syncs at once after its changes and when it reads the file
    (behaviour 13a).

## Acceptance criteria
- **AK-1** `crates/core/tests/it/memory.rs`: `entries_and_their_bounds`: kinds, text, tags, task id
  and source within and outside their bounds; ids never reused after a deletion.
- **AK-2** `memory.rs`: `trust_levels`: an agent cannot write `user`; a URL source and an untrusted
  workspace make an entry `untrusted`; an agent's change of a person's entry makes it `agent` and
  never raises an `untrusted` one.
- **AK-2a (v3)** `crates/core/tests/it/memory.rs`: `the_person_edits_and_confirms_an_entry`: the
  person's change keeps author and trust without confirming; Confirm as mine makes an agent's
  untrusted entry (with its URL source kept) and a session entry the person's with trust `user`,
  kept in the file; a secret is refused; an agent's later change takes `user` away;
  `no_mcp_tool_reaches_the_persons_change`: the MCP crate's sources name neither the change nor
  `Trust::User` nor `Author::User` (behaviour 11a).
- **AK-3** `crates/mcp/tests/it/memory.rs` (the patterns live in `ferris-idea-ai`):
  `secrets_are_refused`: a token, a password assignment, a URL with
  credentials and a private key block in text, tag or source are refused without the secret in
  the message.
- **AK-4** `memory.rs`: `recall_ranks_and_fits_the_budget`: query words, the order of behaviour 8,
  expired entries left out, the budget with `left_out`, the layers and the task asked for, another
  workspace's entries never seen.
- **AK-4a (v4)** `crates/core/src/memory/pack.rs`: `a_pack_gets_relevant_entries_with_their_origin`:
  relevance, then trust, then validity; an expired, a task, a secret and an unrelated entry left
  out, the secret one counted; the origin line with author, source, date and validity; the share
  of the budget keeps whole entries in rank order (behaviour 10a).
- **AK-4b (v4)** `crates/mcp/tests/it/context_for.rs`: `pack_holds_relevant_memory_with_its_origin`:
  entries written with `memory_write` are `memory` pieces of the pack with their origin line,
  after the rules; an unrelated entry is not in the pack (behaviour 10a, SPEC-0339 AK-7).
- **AK-5** `crates/core/tests/it/memory.rs`: `the_file`: written beside the grant file, owner-only on Unix, refused
  inside the workspace; a hand-written entry with a problem is left out and named; a broken file
  is never overwritten.
- **AK-6** `crates/mcp/tests/it/memory.rs`: `memory_tools`: write with dry run and for real, the
  rights per layer (`write`, `settings`, none for the session), recall with the note and the
  untrusted mark, forget by id and the expired ones, the session layer gone in a new session, a
  secret refused, a real write logged.
- **AK-7 (v2)** `crates/workbench/src/memory_model.rs`: `the_meta_line_says_where_an_entry_comes_from`;
  `crates/workbench/tests/it/memory_window.rs`: `the_memory_window_shows_and_deletes_entries`: the
  action shows a hand-written file's entries of this workspace by layer with trust, origin and
  validity, the untrusted one with its URL source, a broken entry named, another workspace's
  entry left out; Delete of a project entry declares `write` and removes it from the file while
  the other entries stay; Delete of a user entry is reserved for the person; an unknown id is
  refused with the store's message; the action hides the window.
- **AK-8 (v3)** `crates/workbench/tests/it/memory_window.rs`:
  `the_memory_window_edits_and_confirms_entries`: Edit, Save and Confirm as mine are reserved for
  the person (`decision`) and Confirm as mine is offered only for an entry not yet the person's;
  Save changes the text in the file and keeps author and trust; a text with a secret is refused
  and the file stays; Confirm as mine on an agent's untrusted entry makes it "trust: yours · by
  you" with its source kept; Cancel drops the change.
- **AK-9 (v5)** `crates/core/tests/it/memory.rs`: `entries_become_knowledge_nodes`: a project and a
  task entry become nodes by their agent, no user or session entry does; a second sync writes
  nothing; the person's confirmation writes the next version as the person's, `confirmed`; a node
  retracted in the graph is kept; a deleted entry's node ends, written by the tool `memory`, at
  most `inferred`. `crates/core/src/memory/graph.rs`: `an_entry_becomes_a_node_fact`.
  `crates/mcp/tests/it/memory.rs`: `memory_entries_become_knowledge_nodes`: a dry run and the user
  layer write no graph; a real write adds the node, a change writes its next version, a forget
  ends it (behaviour 13a).
- **AK-9a (v6)** `crates/workbench/tests/it/memory_window.rs`:
  `the_memory_window_syncs_the_knowledge_graph`: reading the entries adds the task and project
  nodes by their authors and leaves the user layer and another workspace out; Save writes the
  node's next version at once, still by the entry's author; Delete ends the node, written by the
  tool `memory`; a hand edit of the file reaches the graph when the window reads it again; a
  file with a problem ends no node and says so (behaviour 13a).

- **AK-10 (v7)** `crates/core/tests/it/memory.rs`: `the_team_layer_lives_in_the_project`: a team
  entry is written to `.ferris-idea/memory/team.toml` with a `t` id of 8 hexadecimal digits, the
  same entries give the same bytes in id order, nothing about the writer but behaviour 25's is in
  the file, an entry with a secret is refused without repeating it, and the private file of
  behaviour 5 does not hold it.
- **AK-11 (v7)** `crates/core/tests/it/memory.rs`: `team_entries_are_read_as_the_teams`: an entry
  the file holds as `user` is recalled with trust `team` and ranks after the person's own and
  before an agent's; in a workspace that is not trusted it is `untrusted`; an expired entry and a
  hand-written entry with a secret stay out, the latter named in `problems`; a file with a problem
  is not overwritten by a write; team entries become `memory` nodes `team/<id>` with `inferred`
  trust.
- **AK-13 (v8)** `crates/workbench/tests/it/memory_window.rs`:
  `the_memory_window_shows_and_changes_the_team_layer`: a hand-written team file's entries stand
  under Team between Project and User, the member's as "trust: team · by a team member", an
  agent's with its name; an entry with a secret is left out and named; Delete of a team entry
  declares `write` and removes it from the team file, not from the private one; Save changes the
  text in the team file; *Confirm for the team* is offered only for the agent's entry, reserved
  for the person, and writes `by` and `trust` `user` to the file while the row reads "trust: team
  · by a team member"; the entries are `memory` nodes `team/<id>`.
  `crates/workbench/src/memory_model.rs`: `a_team_entry_is_by_a_team_member` (behaviour 23a).
- **AK-12 (v7)** The room shares the team file and nothing else of `.ferris-idea/`: SPEC-0323 v14
  AK-48.
- **AK-14 (v9)** `crates/core/tests/it/memory.rs`: `a_team_entry_is_never_the_persons`: a context
  pack says "by a team member" and not "by you" for an entry the file holds as `user`; its node's
  actor is the tool `team memory`; a node the person confirmed stays confirmed through a sync of
  the same entry and is `inferred` again once the text changes; an edit in a workspace that is
  not trusted reads `untrusted` there and keeps `trust = "user"` in the file.
- **AK-15 (v10, behaviour 23b)** `crates/workbench/tests/it/memory_window.rs`:
  `only_the_persons_key_changes_the_entries`: synthesised keys and a held key edit, save, confirm and delete nothing;
  the person's keys do each of it; Escape drops a change in the field.

## Out of scope
Changing kind, tags and validity in the window (the store's change allows it; the window edits
the text only in v3); a name a team member chooses to show with their entries (behaviour 25);
`about` edges from tags, which only an explicit write adds (SPEC-0372
behaviour 27); ranking
by meaning (embeddings) and any model call.

## Known deviations from the reference
None: the reference has no memory for agents.
