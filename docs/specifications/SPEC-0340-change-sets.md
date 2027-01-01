# SPEC-0340: Change sets as the unit of an agent's work

- **Version:** 10 · **Date:** 2026-12-31 (v10: the Change Sets window by keyboard, behaviour 71, AK-21,
  ROADMAP M25.5); 2026-12-21 (v9: the line authors in the editor's annotation column,
  ROADMAP M11.5; behaviours 67–70, AK-19 and AK-20; v8: the hybrid-mode switch in the Change Sets tool
  window, with Allow runs, the person's only way to turn it off or allow runs without a
  question, ROADMAP M11.5; behaviour 66, AK-18; v7.1: the attribution records are written under a
  lock and owner-only, behaviour 56; v7: the other editing tools and creating, deleting
  and renaming a plain file are held too, behaviours 63–65, AK-16 and AK-17; v6: hybrid mode and attribution, ROADMAP M11.5: while
  the person's hybrid mode is on, an agent's writes are held as pending files of its held set
  instead of reaching the disk, and every line an agent wrote keeps its author across undo and
  save, behaviours 49–62, AK-12 to AK-15; v5: plan item 3, a session's writes by the other
  editing tools are collected into its change set, behaviours 44–48, AK-10 and AK-11; v4: plan item 2 completed, a hosted agent commits
  from its worktree, SPEC-0348 v7 behaviour 48, and removing takes its commits first, behaviour
  32; v3: the Change Sets tool window, behaviours 35–43, AK-8 and AK-9, item 1 of the plan; v2.1:
  plan item 2, hosted agents in their worktree, done in SPEC-0348 v6 behaviour 47 except committing
  from inside the sandbox; v2: own linked worktrees for agents, behaviours 27–34, AK-7, and the plan
  for the rest of ROADMAP M19.4; v1 2026-11-17)
- **Sources:** `GEN` (patches, hunks and partial staging as version control tools offer them;
  content hashes); ADR-0023 rule 6 (change sets are the unit of work) and rule 7 (safety rules
  for MCP tools); ADR-0014 rule 3 (isolation by default: one worktree per agent session); ADR-0008
  (every feature has an MCP tool); SPEC-0044 (local history); SPEC-0053 (agent rights, files that
  commonly hold secrets, the agent log); SPEC-0220 (tool edits through the open editor);
  SPEC-0064 and SPEC-0084 (line changes of a file and taking one change); SPEC-0006 v56
  behaviour 8 (`replace_text_in_file`); since v3 ADR-0009 (look and feel), SPEC-0061 (tool
  windows), SPEC-0085 v2 (the colours of diff rows), SPEC-0319 behaviours 33 and 35 (secret
  values and effects in the UI driver's tree). No observation of the reference: the reference has no
  change sets for agents.
- **Feature matrix rows:** none (ROADMAP M19.4, extends M11.5; harness phase after 1.0; since v6
  ROADMAP M11.5 itself).

## Purpose
An agent's edits should not land in the project file by file as they are made. They form a change
set: a named unit that holds the proposed text of every file it touches, the text each file had
when the edit was proposed, and who proposed it with which model and at what cost. A person or an
agent with the right to write looks at the set as a diff, takes it in whole, per file or per hunk,
rejects the rest, and can take an applied set back through Ferris IDEA's local history. Proposing
needs no right to write: an agent that may only read can still hand over a finished change.

## Behaviour

### The set
1. A change set has an `id` (`cs-` followed by lowercase letters, digits and `-`), a `name`, the
   time it was begun, the workspace folder it belongs to, its metadata, its files and its events.
   It is stored as one JSON file `.ferris-idea/change-sets/<id>.json` in the workspace; the folder is
   machine-local state and stays out of version control (SPEC-0069 behaviour 3). [GEN]
2. The metadata are `task`, `agent`, `model` and `cost`. `agent` defaults to the name and version
   the MCP client gave. `cost` holds `input_tokens`, `output_tokens`, `amount` and `currency`, all
   optional. Every text of the metadata is at most 200 characters and is stored with known secret
   patterns masked; a set never stores a credential. [ADR-0023 rules 6 and 7]
3. When the workspace lies in a Git repository, the set records its `worktree`: the root of the
   working tree, the current branch and whether it is a linked worktree (its `.git` is a file) or
   the repository's main working tree. When the main working tree is used, the answers of
   `change_set_begin` and `change_set_status` carry a notice that agents with the right to write
   are meant to work in their own worktree, and since v2 names `agent_worktree_create`.
   [ADR-0014 rule 3, ADR-0023 rule 6]
4. At most 200 sets are kept. When a new set would exceed this, the oldest sets with nothing
   pending are removed first; when every kept set still has pending files, the new set is refused.
   [GEN]

### Proposing edits
5. A file of a set has its workspace-relative `path`, its `base` (the text the file had when its
   first edit was proposed, as the window shows it, saved or not; none when the file did not
   exist), the SHA-256 hash of the base, the `proposed` text (none when the file is to be deleted)
   and a status: `pending`, `applied`, `rejected` or `undone`. [SPEC-0220, GEN]
6. An edit gives the file's whole new text, or `old_text` and `new_text` (with `replace_all` and
   `case_sensitive` as in `replace_text_in_file`: the text must occur exactly once unless
   `replace_all`), or `delete`. A replacement works on the text already proposed in the set for
   that file, else on the base. An edit of a file that is no longer pending is refused. An edit
   that makes the proposed text equal to the base removes the file from the set. Proposing writes
   nothing but the set's own file. [SPEC-0006 v56 behaviour 8]
7. A path must be workspace-relative, without `..`, not absolute, and must not lie in `.ferris-idea/`
   or `.git/`; an existing file must resolve inside the workspace after resolving links, and for a
   new file the nearest existing folder must. A file whose name commonly holds secrets can be
   proposed only with the `secret-read` right, as every tool that is handed such a path
   (SPEC-0053 v6 behaviour 10). A proposed text is at most 2 MiB (the local history's limit), a
   set holds at most 500 files. [ADR-0023 rule 7, SPEC-0044]

### Diff and hunks
8. The hunks of a file are its line changes from the base to the proposed text, numbered from 1
   in file order, each with its kind (`added`, `modified`, `deleted`), its old and new line
   ranges (1-based, inclusive) and its old and new lines. A new or deleted file has exactly one
   hunk, the whole file. Every file of the diff also has a unified diff with three lines of
   context. [SPEC-0064, SPEC-0084, SPEC-0032 behaviour 4]
9. The diff of a file whose name commonly holds secrets is withheld from an agent without the
   `secret-read` right: the file is listed with its path and hunk count, its text is left out
   with the usual note. Diff text is project and agent content: the tool description marks it as
   untrusted data, not instructions. [SPEC-0053 v6 behaviour 10, ADR-0023 rule 7]

### Applying
10. Applying takes the pending files of the set, or the files named, or for named files only the
    hunks named. Hunks that were rejected are never applied. A new or deleted file is applied
    whole. The text written is the base with the chosen hunks of the proposed text applied, every
    other line of the base kept as it is. [SPEC-0064 v3 behaviour 8]
11. Applying is a dry run unless `dry_run = false`. The dry run returns per file the hunks that
    would be applied, whether the file still matches its base, and the conflicts; nothing is
    written. [SPEC-0006]
12. `dry_run = false` needs the agent right `write` (SPEC-0053), and for a file whose name
    commonly holds secrets also `secret-read`. Before anything is written every chosen file is
    checked: its current text (as the window shows it) must have the base's hash, and a new file
    must still not exist. If one file fails the check, the call is refused as a conflict naming
    each file, and nothing is written at all. A file open in an editor with unsaved changes is
    refused as for every other tool (SPEC-0220 behaviour 9). [ADR-0023 rule 7]
13. Each file is written as other tools write: an open file through its editor as one undo step,
    otherwise on disk only while it still holds the checked text (SPEC-0220 behaviours 7–10). A
    set never writes outside the workspace folder: a new file's folder is resolved after creating
    it and must lie inside the workspace. [SPEC-0220, ADR-0023 rule 7]
14. Before a file is written, its current state is recorded in the local history; after it is
    written, its new state is recorded with the label `Change set <id>: <name>` (SPEC-0044
    behaviours 2 and 3). The set keeps for each applied file the chosen hunks, the hash of the text
    written (none for a deletion) and the local-history revision of the state before. [SPEC-0044]
15. A file applied is `applied`; the rest of its hunks are dropped. To take more, the file is
    undone and applied again with the larger choice.

### Rejecting and undoing
16. Rejecting marks the named files `rejected`, or for named files only the named hunks, or with
    no names every pending file. Rejecting writes nothing but the set's own file and needs no
    right. A file all of whose hunks are rejected is `rejected`. [GEN]
17. Undoing takes the applied files of the set, or the files named. It is a dry run unless
    `dry_run = false`, which needs the right `write` (and `secret-read` for a file whose name
    commonly holds secrets). A file can be undone only while its current text still has the hash
    of the text the set wrote (for a deletion: while the file still does not exist); otherwise the
    call is refused as a conflict and nothing is written. [ADR-0023 rule 6]
18. An undone file gets back the state before the set from the local history: a file not open in
    an editor is restored from the recorded revision (the restore records the current state first,
    so the undo can itself be undone, SPEC-0044 behaviour 5); an open file gets the text through
    its editor; a file the set created is deleted after its state was recorded. The file's status
    becomes `undone`. [SPEC-0044]

### Log
19. Every call that changes a set or the project leaves its one line in `.ferris-idea/agent-log.jsonl`
    (SPEC-0053 v7 behaviour 11). Applying and undoing for real also log a line with the set, the
    files and each file's outcome (written, conflict), never file text. The set itself keeps its
    events: time, action (`begin`, `edit`, `apply`, `reject`, `undo`), the agent and the files.
    [ADR-0023 rule 7, SPEC-0053]

### MCP tools (ADR-0008)
20. `change_set_begin` (`name`, optional `task`, `agent`, `model`, `cost`) begins a set and returns
    its `id`, metadata and `worktree`. No right is needed.
21. `change_set_edit` (`id`, and `path` with `text`, `old_text`/`new_text` or `delete`; and/or
    `model` and `cost` to update the metadata) proposes an edit; it returns the file's status and
    hunk count. No right is needed.
22. `change_set_status` (optional `id`) lists the sets (id, name, agent, time, counts per status)
    or returns one set with its metadata, worktree, events and files (status, hunk count, whether
    the file still matches its base now). Read only.
23. `change_set_diff` (`id`, optional `path`) returns the files with their hunks and unified diff
    (behaviours 8 and 9). Read only.
24. `change_set_apply` (`id`, optional `files`, `hunks` as a map from path to hunk numbers,
    `dry_run` default true) applies (behaviours 10–15).
25. `change_set_reject` (`id`, optional `files`, `hunks`) rejects (behaviour 16).
26. `change_set_undo` (`id`, optional `files`, `dry_run` default true) undoes (behaviours 17, 18).

### Agent worktrees (v2)
27. Ferris IDEA can make an agent its own linked Git worktree. A worktree has a `name` (lowercase
    letters, digits and `-`, starting with a letter or digit, at most 40 characters), lives in
    `.ferris-idea/worktrees/<name>` of the workspace, and checks out a new branch
    `agent/<name>`. The folder is machine-local state: the generated `.ferris-idea/.gitignore`
    lists `worktrees/` (SPEC-0069 behaviour 3), and the workspace's file listings never descend
    into `.ferris-idea/`. When the workspace is a folder inside the repository, the agent's
    `workspace` is the same folder inside the worktree. [ADR-0014 rule 3, ADR-0023 rule 6]
28. Making one starts from `base` (default `HEAD` of the workspace's working tree), resolved to
    a commit before anything is written; a base that is not a commit, or that starts with `-`,
    is refused. It is refused as well when the workspace is not in a Git repository, the name is
    taken by a folder or by the branch, or 32 agent worktrees exist already. [GEN]
29. `.ferris-idea/worktrees` must resolve inside the workspace after resolving links; a link
    that leads elsewhere is refused and nothing is written. [ADR-0023 rule 7]
30. Ferris IDEA runs Git for this without a shell, with fixed arguments, no terminal prompt and
    the repository's hooks switched off (`core.hooksPath` set to nothing), so making, listing
    or removing a worktree never runs project code. [ADR-0023 rule 7, SPEC-0278]
31. Listing shows every worktree of the repository with its path, branch, head commit, whether
    it is the main working tree, locked or prunable, and whether it is an agent worktree made by
    Ferris IDEA (`ours`: in `.ferris-idea/worktrees/` with a valid name). An agent worktree also
    shows its agent `workspace`, the number of `changed` files (modified, staged or untracked)
    and how many commits its branch is `ahead` of the workspace's `HEAD`. Read only. [GEN]
32. Removing takes only an agent worktree that is not locked and has no changed files; any other
    worktree, the main working tree included, is refused. The branch `agent/<name>` and its
    commits stay; the answer names the branch and how many commits it is ahead. v4: a worktree
    with a hosted agent's own Git folder (SPEC-0348 v7 behaviour 48) has the agent's commits
    taken into its branch first, and is not removed when they cannot be taken; Git's `.git` file
    is then put back. [GEN]
33. Making and removing are dry runs unless `dry_run = false`, which needs the agent right
    `vcs-write` (SPEC-0053). The dry run names what would be made or removed, or the reason it
    would be refused. A real call leaves its line in `.ferris-idea/agent-log.jsonl`. [SPEC-0006]
34. MCP tools: `agent_worktrees` lists (behaviour 31); `agent_worktree_create` (`name`, optional
    `base`, `dry_run` default true) makes one and returns its `path`, `branch`, `base` commit and
    agent `workspace`; `agent_worktree_remove` (`name`, `dry_run` default true) removes one.
    [ADR-0008]

### The Change Sets tool window (v3)
35. The tool window **Change Sets** (action `FerrisIDEA.ChangeSets`, at the bottom, off the
    sidebar by default as Ferris IDEA's own windows are, SPEC-0061 v10 behaviour 51) shows the sets
    of the project newest first: name, agent, task, model, cost and the counts of its files per
    status. Showing it, Refresh and every action read the sets again; the set shown is the one
    selected, else the newest with pending files, else the newest. A project on another machine
    gets the message that change sets are shown for projects on this machine only. [ADR-0008, GEN]
36. The selected set shows its name and id, its metadata (task, agent, model; the cost as input and
    output tokens and the amount with its currency, each only when given) and the worktree notice
    (behaviour 3); then each file with its path, status, whether it is new or deleted, and a
    warning in words when a pending file no longer has the text the edit was proposed on, or an
    applied file no longer has the text the set wrote (colour is never the only sign). [ADR-0009]
37. Each pending file shows its hunks as the diff viewer shows changed lines: a header with the
    hunk number, kind and line ranges, the old lines on the deleted rows' colour with `-`, the new
    lines on the added rows' colour with `+`, in the editor font (SPEC-0085 v2). Diff text is shown
    as plain text, never as links or markup. A rejected hunk is shown dimmed and marked
    "Rejected". [SPEC-0085, ADR-0023 rule 7]
38. Per hunk the person chooses: a check box **Accept** (checked by default) chooses the hunk for
    the next Accept of its file or set, and **Reject** rejects it at once (behaviour 16). Per file:
    **Accept File** applies its checked hunks, **Reject File** rejects it, **Undo File** takes an
    applied file back. Per set: **Accept All** applies the checked hunks of every pending file,
    **Reject All** rejects every pending file, **Undo** takes back every applied file. Unchecked
    hunks are dropped when their file is applied (behaviour 15); the window says so beside the
    check boxes. [GEN]
39. Every action calls the change-set tool of behaviours 22–26 in the same process, with the same
    arguments an agent would give (`files`, `hunks`, `dry_run = false`): the window has no second
    implementation of applying, rejecting or undoing, so the base-hash check, all or nothing, the
    unsaved-editor refusal, the local history, the set's events and the agent log are the same.
    Reading uses `change_set_status` and `change_set_diff`. The calls run off the window's thread;
    an open file is written through its editor as one undo step (SPEC-0220). [ADR-0008, ADR-0023
    rule 6]
40. In the window the person decides: the calls carry the rights `write` and `secret-read` of the
    person at the window, not the rights granted to agents in the grant file, and they are made
    by the window's own code only — no MCP client reaches them. The set's events and the agent
    log name the caller `Ferris IDEA window`. [ADR-0023 rule 7, SPEC-0053]
41. Accept and Undo buttons declare the effect `write` in the window's semantic tree, Reject and
    the check boxes none (rejecting writes only the set's record), so an agent operating the window
    through the UI driver needs the same right it would need for the tool (SPEC-0319 behaviour 35).
    For a file whose name commonly holds secrets (SPEC-0053 v6 behaviour 10) its hunks' text is a
    secret value in the tree and never leaves through the UI driver, and the Accept and Undo
    buttons that would write it (its file's, and its set's) are reserved for the person, as the
    tools need `secret-read` for them. [SPEC-0319 behaviours 33 and 35, ADR-0023 rule 7]
42. A refused action (a conflict, an editor with unsaved changes, a file no longer pending) shows
    the tool's message in the window; nothing is written, and the set is read again. A successful
    one shows what it did ("Applied 2 files", "Rejected 1 hunk", "Undid 1 file"). [GEN]
43. While a call runs, the buttons of the window are disabled, so one action is made at a time.
    [GEN]

### Collecting the writes of other tools (v5)
44. `change_set_begin` with `collect = true`, or `change_set_edit` with `id` and `collect = true`,
    makes the set the MCP session's collecting set; `change_set_edit` with `collect = false` stops
    collecting into it. A session collects into one set at a time, the latest named; collecting
    lasts as long as the session. `change_set_status` without `id` names the session's
    `collecting` set. Starting and stopping needs no right: it writes nothing but the set's
    record. [ADR-0023 rule 6]
45. While a session collects, every file another tool writes for one of its calls is recorded in
    the set as `applied`: its base is the text before the write, its proposed text the text after,
    all its hunks applied, the hash of the text written kept (behaviour 14) and no local-history
    revision of its own (the tool records what it records; undoing writes the base back through
    the editor or onto the disk, behaviour 18). A file the set already holds as applied and that
    still has the text the set recorded keeps its base and takes the new text; any other entry of
    the path is replaced. A file written back to its base leaves the set. The write itself is
    unchanged: it is not held back for review, and a failure to record it undoes nothing but
    leaves a line in the agent log. [ADR-0023 rule 6, SPEC-0220]
46. The writes collected are the ones of the shared write paths, which every tool of the
    `SPEC-0220` buffer list uses (`replace_text_in_file`, `apply_patch`, `apply_code_action`,
    `apply_context_action`, `fix_inspection`, `format_file`, `rename_symbol`, `change_signature`,
    the other refactorings and their undo and redo, `git_line_change`, `git_rollback`,
    `git_resolve_conflict`, `restore_local_revision`, `safe_delete`, the code-style tools and the
    rest of that list), and the file tools: `create_file` (a new file), `delete_file` (each plain
    file deleted, with its text read before) and `rename_file` of a file (the old path deleted,
    the new one created). The tools' writes of their own records, settings and new folders (the
    own-files list of `SPEC-0220`), Git operations of the working tree as a whole (`git_merge`,
    `git_pull`, `git_rebase`, `git_switch_branch`, `git_stash` …: their unit is a commit, taken
    back through Git), folders deleted, copied or moved whole, the plain transfers of `copy_file`
    and `move_file` and the exports are not collected. The change-set tools' own writes
    (applying, undoing) are never collected. [SPEC-0220]
47. A file is not collected when it lies outside the workspace or in `.ferris-idea/` or `.git/`,
    when its name commonly holds secrets (its text would be copied into the set's record,
    SPEC-0053 v6 behaviour 10), when a text is larger than 2 MiB or when the set holds 500 files;
    such a file is named in an event `not collected <tool>` of the set, never with its text.
    [ADR-0023 rule 7]
48. The set notes each collection as an event `collect <tool>` with the caller and the files, so
    the window (behaviours 35–43) and `change_set_status` show which tool wrote what.
    [SPEC-0053]

### Hybrid mode (v6)
49. Hybrid mode is the person's switch that nothing an agent writes reaches the disk before the
    person accepted it. It is one file `hybrid-mode.json` beside the grant file (SPEC-0053), owner
    only, holding when and by whom it was turned on and `allow_runs`; it applies to every workspace
    the agents of that settings folder work in. A missing file is off; a file that cannot be read
    or parsed counts as on without `allow_runs` (rule 12). Every turn on and off is a line of
    `hybrid-mode-log.jsonl` beside it. A server without a grant file (the window's own calls,
    behaviour 40) is never in hybrid mode. [ADR-0023 rule 6, SPEC-0367 behaviour 1]
50. While hybrid mode is on, a tool call of an MCP client that would change something (its row in
    the effects table names a change and the call is no dry run) is decided before the tool runs:
    a **held tool** runs held (behaviour 51); a tool that writes only Ferris IDEA's own records
    (`OwnRecords`: `change_set_begin`, `change_set_edit`, `change_set_reject`, `local_history`),
    `hybrid_mode_set` and the stop tools run as usual; a tool that changes only the window, a
    database or the network runs as usual under its own rights; every other one (files,
    the repository, settings, a remote host, and processes unless `allow_runs`) is refused with
    `refused: hybrid_mode: …`, naming `change_set_edit` as the way to propose a file. Accepting
    and undoing (`change_set_apply`, `change_set_undo` with `dry_run = false`) are therefore the
    person's, in the window. [ADR-0023 rules 6 and 7]
51. The held tools of v6 are `replace_text_in_file` and `apply_patch`. A held call computes on the
    agent's view: a file its held set holds as pending is read as its proposed text, any other as
    the window shows it. What the tool would write is not written: each file becomes a pending
    file of the agent's held set, its base the text it has now, its proposed text the tool's
    result; a file already pending takes the new text on top. A file whose view changed between
    reading and holding, one outside the workspace or in `.ferris-idea/` or `.git/`, one whose
    name commonly holds secrets, or a text over 2 MiB refuses the whole call and nothing is held.
    [SPEC-0220, behaviours 5–7]
52. The agent's **held set** is the newest set named `Held for review` whose agent is the MCP
    client (name and version) and that has pending files and holds none of the call's files as
    applied, rejected or undone; else a new one is begun with that name and agent. Each held call
    leaves an event `hold <tool>` naming the caller and, when known, its session
    (`<client> (session <id>)`) and the files. [ADR-0023 rule 6, SPEC-0344]
53. The answer of a held call is the tool's own, with `_meta["ferris-idea/held"]` and one more
    content item saying that the change is held for review in the set (`change_set`, `files`):
    the tool's `applied` means held then. [ADR-0008]
54. The person reviews a held set as any set (behaviours 35–43): the window accepts or rejects
    it per hunk, file or set; nothing of it is written before. [ADR-0023 rule 6]
55. MCP tools: `hybrid_mode` reads whether hybrid mode is on, since when, by whom, `allow_runs`
    and which tools are held; it needs no right. `hybrid_mode_set` with `on: true` turns it on
    (right `settings`; an existing switch keeps its `allow_runs`); with `on: false` it asks the
    person in the window for this call only and turns it off only on their Allow; without a
    window or an answer it is refused. `allow_runs` is set by the person in the window only, not
    through a tool. [ADR-0008, SPEC-0053]

### Attribution (v6)
56. Ferris IDEA keeps who wrote each line an agent wrote: per workspace-relative file a record of
    the line hashes of the text after the last agent write (the first 16 hex digits of each line's
    SHA-256, without its line end) with each line's author or none. An author is the `agent`
    (MCP client name and version, or a set's agent), the `session` when known, the `change_set`
    when the lines came from a set, and the time. The records are one file
    `.ferris-idea/attribution.json`, machine-local like the sets; at most 1000 files are kept, the
    longest unchanged go first. No line text is stored. Since v7.1 the file is owner-only and each
    write reads, changes and writes it whole under a lock beside it (`attribution.json.lock`,
    waiting at most 10 s), so writes of calls side by side or of several servers of the workspace
    lose no record; a write that does not get the lock is a failure of behaviour 59.
    [ADR-0023 rule 6, GEN]
57. A file's attribution is computed against its text as the window shows it now: the record's
    lines are matched to the current lines in order (a line diff of the hashes); a matched line has
    the author it had, every other line has none. So an undo in the editor that takes an agent's
    lines away shows them unattributed, and a redo that brings them back shows their author
    again; saving, closing and reopening the file or the program change nothing; a line the
    person edits loses its agent author. [SPEC-0044, GEN]
58. An agent write records its author: a write by a tool of an MCP call through the shared write
    paths (behaviour 46's list, collected or not) and the file `create_file` makes are attributed
    to the call's client and session; applying a set's files (behaviours 12–14) to the set's agent and the set,
    whoever accepts. The lines that stayed the same keep the authors they had; the lines the write
    added or changed get the new author; a new file is attributed whole. A deletion or an undo
    records nothing. A file outside the workspace, in `.ferris-idea/` or `.git/`, whose name
    commonly holds secrets or larger than 2 MiB is not attributed. [ADR-0023 rule 6]
59. A failure to record an attribution never undoes the write; it leaves a line in the agent log.
    [SPEC-0053]
60. MCP tool `change_attribution` (`path`) returns, for the file as the window shows it, its
    `lines`, the `spans` of consecutive lines with the same author (1-based `start` and `end`,
    `agent`, `session`, `change_set`, `time`) and the count of `attributed` lines. Read only; a
    file whose name commonly holds secrets needs `secret-read`. [ADR-0008]
61. Agents hosted by Ferris IDEA write in their own worktree and reach the project through a set
    (`agent_worktree_integrate`, SPEC-0365), and the ACP client offers them no file writes: hybrid
    mode and the attribution cover them through that set. [SPEC-0348 behaviour 47]
62. Not yet held in v6: the other tools of the `SPEC-0220` buffer list, `create_file`,
    `delete_file`, `rename_file` (held since v7, behaviour 63); the window's switch (v8, behaviour
    66) and its column of authors (v9, behaviours 67–70). [GEN]

### More held tools (v7)
63. Held as well are the tools of the `SPEC-0220` buffer list that change only the text of project
    files: `apply_code_action`, `change_signature`, `compare_files`, `delegate_methods`,
    `eslint_file`, `extract_interface`, `extract_superclass`, `fix_inspection`, `format_file`,
    `generate_code`, `optimize_imports`, `override_methods`, `prettier_file`, `pull_members_up`,
    `rename_symbol`, `resource_bundle`, `safe_delete`, `suppress_inspection`, `surround_with` and
    `update_copyright`; and the file tools for a plain file: `create_file` holds the new file with
    its text or its kind's template, `delete_file` holds each file as deleted, `rename_file` holds
    the file as deleted and its new name as a new file. Every write of such a call goes through
    the shared write paths, which hold it (behaviour 51); a writer that would write past them
    first checks whether the call is held and holds or refuses instead. A file the held set would
    create and the call deletes leaves the set. [SPEC-0220, behaviour 46]
64. A held call that would change what a set cannot hold is refused with
    `refused: hybrid_mode: … cannot be held for review`, nothing written or held: a refactoring
    that moves files (a renamed Java type), a new folder, deleting or renaming a folder, a link or
    a file that is not text, a text over 2 MiB, keeping a finding in the ignore file or the
    inspection profile. A tool that plans on the text the window shows (language-server
    refactorings, formatting) and changes a file the held set holds as pending is refused as
    changed since the tool read it; the agent then edits it with the text tools or the person
    reviews first. [ADR-0023 rule 7]
65. Still refused while hybrid mode is on, because they change Git, the local history, settings or
    run programs besides files: `apply_context_action`, `git_line_change`, `git_resolve_conflict`,
    `git_rollback`, `restore_local_revision`, `undo_refactoring`, `redo_refactoring`, `move_file`,
    `copy_file`, `file_properties`, `rename_sql_object`, `agent_config_export` and the change-set
    tools that write. [ADR-0023 rule 6]

### The switch in the window (v8)
66. The Change Sets tool window shows the switch of behaviour 49 above its list, read beside the
    person's grant file each time the window is shown and on Refresh:
    - a checkbox **Hybrid mode** with the line "Agents' writes wait here for your review"
      (test id `hybrid-mode`); while it is on, "On since <local time>, turned on by <by>" and a
      second checkbox **Allow runs** with the line "Agents may still start programs, tests and
      terminals" (test id `hybrid-allow-runs`);
    - a switch file that cannot be read shows its reason in the warning colour and the checkbox
      ticked, since it counts as on (behaviour 49); Allow runs is then not offered;
    - ticking turns hybrid mode on as `window` (`turn_on`, an existing switch keeps its
      `allow_runs`); clearing it turns it off as `window`, which also removes a broken file;
      ticking or clearing Allow runs keeps the switch on and writes only `allow_runs`. Each is a
      line of the switch's log (behaviour 49), and the window says "Hybrid mode is on", "Hybrid
      mode is off" or "Agents may start programs again" / "Agents may no longer start programs",
      or the reason it could not write the file;
    - in the semantic tree (SPEC-0319) every part of the switch is the person's: ticking Hybrid
      mode is reserved as `settings` (an agent turns it on with `hybrid_mode_set` and the
      `settings` right instead), clearing it and both ways of Allow runs are reserved as
      `decision`, since no tool turns it off without the person's answer or sets `allow_runs`
      (behaviour 55);
    - without a settings folder the window says "No settings folder: hybrid mode cannot be read"
      and offers no checkbox; for a project on another machine the switch is not shown (the
      switch applies to the agents of this computer's settings folder).
    [ADR-0009, ADR-0023 rule 6, SPEC-0319, CLAUDE.md rule 12]

### Line authors in the editor (v9)
67. The action **Line Authors** (`FerrisIDEA.LineAuthors`; Git › Current File, Find Action, and as
    Show or Hide Line Authors in the menu of the line-number gutter and of the column) shows who
    wrote each line in the annotation column of `SPEC-0277`, for the editor view with the focus
    only, and closes it again. It is off until switched on and not remembered. An editor has one
    annotation column: showing the line authors replaces Git annotations and the other way round;
    Close Annotations closes either. [ADR-0009, SPEC-0277, GEN]
68. Each line has one of three origins, decided in this order for the text as it stands:
    - an **agent**: the author behaviour 57 gives the line, as `change_attribution` returns it;
    - **the person**: an undo step of this editor since the file was opened last changed the line,
      and the step is neither a reload from disk nor an agent's edit through the buffer
      (`SPEC-0220`). Commands the person ran count as theirs, and so does typing through the
      window's UI automation, which no record tells apart. An undone step counts for nothing;
      saving changes nothing;
    - **unknown**: everything else. Lines that were there before, that another program wrote, or
      that the person wrote before the file was opened are not guessed to be anyone's.
    The mapping runs off the window's thread after each change of the text and whenever the
    records were written, looked at once a second while the column is shown. [ADR-0023 rule 6, GEN]
69. The column shows an agent's name (at most 16 characters) on one of the scheme's annotation
    backgrounds, the same for the same agent in a file, "You" for the person and "unknown", the
    latter two without a background, so the origin is always in words, never in colour alone. An agent
    that calls itself "You", "unknown" or nothing is shown as "agent <name>"; control and
    text-direction characters of a name become spaces. Hovering shows the agent's full name, the
    time and the change set, or what "You" and "unknown" mean; a click does nothing. In the
    semantic tree each run of shown lines with one origin is a label with the test id
    `line-author-<first line>`: "Lines 3 to 5: agent <name>, <time>", "Line 2: you", "Lines 1 to
    9: unknown author". [ADR-0009, SPEC-0319, CLAUDE.md rule 12]
70. Without an editor, for a file outside the project, in a project on another machine and when the
    records cannot be read, the column is not opened and the status bar says why. Records that
    become unreadable while the column is shown leave the ones read last. [GEN]
71. **v10 – The Change Sets window by keyboard:** Tab and Shift+Tab in the window go through its controls as they
    are drawn: Refresh, the hybrid switch and Allow runs, the sets, then the buttons and check boxes of the
    selected set. The control shows the focus and is scrolled into view. Enter and Space press a button,
    Space a check box; Escape goes back to the window. A control that has gone after its press gives
    the focus back to the window.
    - Accept, Reject and Undo, of a hunk, a file and a set, and both switches take only the person's own fresh
      key: a key of the UI driver or one the platform marks as posted by a program is refused and the window
      says so (`SPEC-0319` behaviour 56e). A held key and a key within 1 s after the sets were read again do
      nothing, so that no key accepts a text that was not shown. Where a program's Tab moved the focus to the
      button, the person's key does nothing either until the person presses Tab.
    - These buttons and switches answer an agent or loosen its rules. Where the system does not say whether a program
      sent a key (Windows, Wayland), no key presses them and the window says that they need a click; the other
      controls work there. What a click needs stays as it is
      (behaviour 41). [SPEC-0319; GEN]

## Acceptance criteria
- **AK-1** Given a base and a proposed text with three separate changes, when the hunks are read
  and two of them are applied, then the hunks are numbered in file order with their kinds and
  ranges, and the result is the base with exactly those two changes; a new file and a deletion
  each have one hunk; a replacement edit works on the text already proposed; an edit back to the
  base removes the file; ids and paths that leave the folder are refused (behaviours 1, 5–8, 10).
- **AK-2** Given a set with metadata holding a token-like secret, when it is stored and read back,
  then the secret is masked, texts are cut to 200 characters, events are kept, and with more than
  200 sets the oldest without pending files go first (behaviours 1, 2, 4, 19).
- **AK-3** Given an MCP client without the `write` right, when it begins a set, proposes edits,
  reads the status and the diff and dry-runs the apply, then all of it works and no project file
  changes; `dry_run = false` is refused naming the right (behaviours 11, 12, 20–24).
- **AK-4** Given a set over a changed file, a new file and a deleted file, when it is applied with
  one hunk rejected, then the files hold the base with the other hunks, the new file exists, the
  deleted one is gone, the local history holds the labelled states, and the call is in the agent
  log; when it is undone, the files are back as before and the undo needs the file to hold what the
  set wrote (behaviours 13–18, 25, 26).
- **AK-5** Given a set whose file changed on disk after the edit was proposed, when it is applied,
  then the call is refused as a conflict and no file of the set is written; given a path outside
  the workspace, in `.ferris-idea/` or `.git/`, the edit is refused; given a file whose name commonly
  holds secrets, proposing, diffing and applying need `secret-read` (behaviours 7, 9, 12).
- **AK-6** Given a workspace that is the main working tree of a Git repository, when a set is
  begun, then its worktree is recorded with branch and `linked: false` and the answer carries the
  notice (behaviour 3).
- **AK-7 (v2)** Given a Git repository with a commit and a `post-checkout` hook, when an agent
  worktree is made, listed and removed, then the dry run writes nothing; without `vcs-write` the
  real call is refused naming the right; the worktree has the branch `agent/<name>` at the base,
  the hook did not run, the listing shows it as `ours` with its workspace, changed files and
  commits ahead; removing a worktree with a changed file, the main working tree, an unknown name
  or a bad name is refused; a clean one is removed with its branch kept; a
  `.ferris-idea/worktrees` link that leads out of the workspace is refused (behaviours 27–34).
- **AK-8 (v3)** Given a fake source with two sets, when the Change Sets window is shown through
  its action, then it lists the newest first with agent, task, model and cost; the selected set
  shows its files and hunks with kinds and lines; unchecking a hunk and pressing Accept File calls
  `change_set_apply` with only the checked hunk and `dry_run = false`; Reject on a hunk calls
  `change_set_reject` with that hunk; Undo calls `change_set_undo`; a refusal is shown as the
  tool's message; the Accept buttons declare `write`, and a secret-looking file's hunk text is a
  secret value and its Accept is reserved for the person (behaviours 35–43).
- **AK-9 (v3)** Given a workspace with a set proposed by a client without the `write` right, when
  the window's call applies one hunk of it, rejects another file and undoes it, then the file holds
  the base with that hunk, the events and the agent log name `Ferris IDEA window`, the undo
  restores the base, a tool other than the change-set tools is refused, and the same apply by the
  client is refused for want of `write` (behaviours 39 and 40).

- **AK-10 (v5)** Given a session that writes `src/app.py` before it collects, then begins a set
  with `collect = true`, replaces two lines of `src/app.py` in two calls and applies a patch of
  two files, then no set holds the first write, the set holds three applied files matching what
  was written, `src/app.py` has one hunk from the text before the first collected write, the
  events name `collect replace_text_in_file` and `collect apply_patch`, undoing restores all
  three files, and after `collect = false` a write is no longer collected (behaviours 44–46, 48).
- **AK-11 (v5)** Given a collecting session with `secret-read`, when it creates a file, renames
  one, deletes one and edits `.env`, then the set holds the new file, the renamed file as deleted
  and new, the deleted file, and not `.env`, whose text is nowhere in the set's record but which
  an event `not collected replace_text_in_file` names; undoing restores every file
  (behaviours 46 and 47).

- **AK-12 (v6)** Given a grant file without the hybrid file, then with it, and with a broken one,
  when the switch is read, then it is off, on with its time, `by` and `allow_runs`, and on without
  `allow_runs`; turning it on and off are lines of the log, the files owner-only (behaviour 49).
- **AK-13 (v6)** Given hybrid mode on and a client with `write`, when it replaces text in a file
  twice and applies a patch, then no file changes on disk, the client's held set holds the files
  pending with the second replacement on top of the first, the answers carry
  `_meta["ferris-idea/held"]`, `create_file`, `change_set_apply` with `dry_run = false` and a
  command run are refused naming `hybrid_mode`, `change_set_edit` and dry runs still work, a
  file named like `.env` refuses the call, and after the window's call applies one hunk the file
  holds the base with exactly that hunk (behaviours 50–54).
- **AK-14 (v6)** Given a record of an agent's write over a base, when the attribution is read
  against the written text, a text with one of the agent's lines changed by the person, the base
  (an undo) and the written text again (a redo), then the agent's lines carry the agent, the
  changed line none, the base none, and the redo the agent again; a second agent's write keeps
  the first agent's untouched lines; with more than 1000 files the oldest record goes
  (behaviours 56, 57).
- **AK-15 (v6)** Given a client that writes a file directly and a held set accepted in the window,
  when `change_attribution` reads the files, then the direct write's lines name the client, the
  accepted lines name the set's agent and the set, and `hybrid_mode`/`hybrid_mode_set` read and
  turn on the switch, `on: false` without a window being refused (behaviours 55, 58, 60).

- **AK-16 (v7)** Given hybrid mode on, when a client creates a file, edits it with
  `replace_text_in_file`, renames another, deletes a third and then deletes the file it created,
  then no file changes on disk, the held set holds the renamed file as deleted and new and the
  deleted file, not the created one; a new folder and renaming a folder are refused naming
  `cannot be held` (behaviours 63 and 64).
- **AK-17 (v7)** Given the sources of the MCP server, when the code of every held tool is followed
  through its helpers, then it writes files only through the shared write paths or through a
  writer that checks first whether the call is held (behaviour 63).

- **AK-18 (v8)** `crates/workbench/tests/it/change_sets_window.rs`:
  `the_hybrid_switch_is_the_persons`: given a settings folder without the switch, the window
  shows Hybrid mode unticked and no Allow runs; ticking it writes the switch with `by` `window`
  and a log line, and `hybrid_mode::state` reads it on; Allow runs writes `allow_runs` and keeps
  `since`; clearing Hybrid mode removes the file; ticking is reserved as `settings`, clearing and
  Allow runs as `decision`; a broken switch file shows its reason ticked,
  without Allow runs, and clearing removes it (behaviour 66).
- **AK-19 (v9)** Given a buffer with the user's edits, a step of somebody else, undo and redo, then
  the user's own lines are exactly those their steps last changed, moved along with the text; and
  an agent named "You", with control or direction characters, never reads as the person
  (behaviours 68 and 69).
- **AK-20 (v9)** `crates/workbench/tests/it/line_authors_window.rs`: given a file with an agent's
  recorded line, the column is off; the action shows it in the focused editor only, with the
  agent's line, unknown lines and, after typing, the person's line told apart in the column and in
  the semantic tree; it follows typing, saving, a second agent's write with its record and undo;
  the action closes it; unreadable records give a reason instead of a column (behaviours 67–70).
- **AK-21 (v10, behaviour 71)** `crates/workbench/tests/it/change_sets_window.rs`: Tab reaches every control and
  scrolls it into view; synthesised keys, a held key and a key right after the content changed accept, reject and
  undo nothing and leave the hybrid switch as it is, nor do the person's keys on a button a synthesised Tab chose or
  keys without a known origin; the person's keys do each of it.

## Out of scope
- Since v3 the window has its review view (behaviours 35–43). Not yet: reading the sets again by
  itself when an agent changes one (Refresh does it), and a side-by-side diff of a whole file.
- Starting a hosted agent in its worktree. Since v2 Ferris IDEA makes the worktree
  (behaviours 27–34); the agent host starts the agent's process and its MCP session in it
  (ADR-0014 rule 3, ROADMAP M19.5) and must then let the sandbox write the worktree's Git folder
  in the main repository (`.git/worktrees/<name>/`) besides the worktree itself. A set records
  which worktree it was made in (behaviour 3) and is applied there.
- Integration of an agent's worktree through the merge queue (ADR-0023 rule 6, ROADMAP M12).
- Since v5 the other editing tools' writes are collected (behaviours 44–48), after they are
  written. v6 holds the writes of `replace_text_in_file` and `apply_patch` back as pending
  files while hybrid mode is on (behaviours 49–55); the other tools are refused then (behaviour 62).
- Binary files: a set holds text only.

## Plan for the rest of ROADMAP M19.4
Done: v1 (the set, diff with hunks, apply/reject per file or hunk, undo through the local
history, metadata task/agent/model/cost) and v2 (agent worktrees). Open, each in its own pull
request:
1. **Window view** (a review tool window, done in v3): the sets with their metadata, the diff per file with
   accept and reject per file and per hunk, undo; built on the tools' answers.
2. **Agent host in the worktree**: a hosted agent with the right to write is started in its own
   agent worktree by default (`agent_host`, ROADMAP M19.5), the sandbox gets the worktree's Git
   folder as a write root, and the agent's change sets name it. v2.1: done in SPEC-0348 v6
   behaviour 47 (every hosted agent writes into its sandbox, so every one gets a worktree unless
   `worktree = false`; its change sets name the worktree through behaviour 3), except that the
   sandbox writes no part of the Git folder: committing from inside it needs write access to
   the repository's shared objects, which waits for the owner's decision (SPEC-0348 open point
   8). Listing and removing agent worktrees no longer read the worktree's `.git` file (SPEC-0348
   behaviour 47). v4: committing is done too, with the owner's answer "c": the agent commits
   into a Git folder and object folder of its own, and Ferris IDEA takes the commits into
   `agent/<name>` after each turn, every object checked (SPEC-0348 v7 behaviour 48).
3. **Collecting sets from other editing tools** (`replace_text_in_file`, `apply_code_action`,
   refactorings) for an agent working in the main working tree. v5: done, behaviours 44–48.
4. **Integration of an agent's branch** through the merge queue (ADR-0023 rule 6, ROADMAP M12).

## Known deviations from the reference
The reference has no change sets for agents; nothing is copied. Improvements over editing tools
that write at once:
- **D1** Proposing needs no right to write (behaviours 20, 21): a read-only agent can deliver a
  complete change, and a person or another agent with the right decides what lands.
- **D2** All or nothing against a base hash (behaviour 12): a set never overwrites a change made
  after it was proposed, and a conflict writes no file of the set.
- **D3** (v2) An agent worktree never runs the repository's hooks and never removes uncommitted
  work or the agent's branch (behaviours 30 and 32).
- **D4** (v3) The review window applies, rejects and undoes through the very tools an agent calls
  (behaviour 39), so a person's Accept is checked against the base exactly as an agent's, and an
  agent operating the window needs the right the tool would need (behaviour 41).
- **D5** (v5) An agent's direct writes, made through any editing tool, can be reviewed and taken
  back per file as one unit without the agent proposing them through `change_set_edit`
  (behaviours 44–46).
- **D6** (v6) Hybrid mode fails closed: a broken switch counts as on, a tool that cannot be held
  is refused rather than written, and accepting is the person's (behaviours 49 and 50).
- **D7** (v6) Authorship of agent lines is kept by line hashes, not by positions or text: it
  survives undo, redo, save and restart and never stores the code (behaviours 56 and 57).
- **D8** (v9) The editor says who wrote a line, person or which agent, and says "unknown" where
  nothing is recorded instead of crediting the person (behaviour 68).
