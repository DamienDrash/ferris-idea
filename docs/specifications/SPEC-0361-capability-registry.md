# SPEC-0361: Capability registry — stable ids, versioned schemas, effects, rights, error codes, cancellation

- **Version:** 3 · **Date:** 2026-12-09 (v3: phase 2 of M10.2 for the Git tools: a tool that
  picks its operation with an argument carries one capability per value, the coarse id stays
  answered as a deprecated capability; behaviours 1, 12, 25 to 29, AK-14 to AK-17); 2026-12-09
  (v2: the plan of ROADMAP M10.2 in phases, and its first
  phase: ids `domain.verb`, old ids answered as aliases for a transition period with a
  deprecation notice, `ferris-idea serve` calling through the registry; behaviours 2, 17 to 24,
  AK-9 to AK-13); 2026-11-25 (v1: the first slice of ROADMAP M10.1 and the start of M10.2 after
  GO-5)
- **Sources:** `GEN` (API contracts that callers rely on across releases: semantic versioning,
  JSON Schema 2020-12, breaking-change detection over a recorded baseline as API lock files and
  schema registries do it, with "readers accept more, writers promise no more" as the
  compatibility rule; capability lists that agents read before calling); `STD` (JSON Schema
  2020-12; Semantic Versioning 2.0.0; MCP 2025-06-18 `tools/list`, `outputSchema`,
  `notifications/cancelled`); ADR-0037 (the decision), ADR-0012 rule 5, ADR-0035 (per-module
  declarations), ADR-0031 (every changing effect has a right), SPEC-0006 v57 behaviours 13 to 15
  and v58 behaviour 17 (error codes, cancellation, groups), SPEC-0053 (rights, the effects table),
  SPEC-0281 behaviour 5 (`ferris-idea call`). No observation of the reference: the reference has
  no capability registry.
- **Feature matrix rows:** none (ROADMAP M10.1, M10.2; AI-native phase after GO-5 of 2026-11-24).

## Purpose
An agent, a script or another program can ask Ferris IDEA what it can do and rely on the answer
across releases: every operation has a stable id, a version, the JSON schema of what it takes and
answers, what it changes, which rights it needs, which errors it may answer and how it is
cancelled. The registry is generated from what each tool module already declares, and a check
fails when a contract changes in a way that breaks existing callers.

## Behaviour

### What a capability is
1. A **capability** is one operation of Ferris IDEA with a contract (behaviours 2 to 8). Every
   MCP tool carries one capability of its own, and every capability is carried by one MCP tool; a
   split tool (v3, behaviour 25) carries in addition one capability per value of its operation
   argument. The registry lists all of them. [ADR-0037 decisions 1, 3]
2. **Id.** A capability's id is `domain.verb`: the domain of its tool's group (`files` →
   `workspace`; `navigation`, `editing`, `inspections` → `code`; `run` → `execution`; `debug` →
   `debug`; `vcs` → `git`; `database` → `database`; `web` → `web`; `containers` → `containers`;
   `remote` → `remote`; `ide` → `ui`) and the tool's name without a first word that only repeats
   the domain (v2): `git_commit` → `git.commit`, `debug_start` → `debug.start`, `remote_exec` →
   `remote.exec`, `code_actions` → `code.actions`, `ide_settings` → `ui.settings`,
   `workspace_info` → `workspace.info`; the repeating words are the domain's name and `db` for
   `database`, `container` for `containers`, `ide` for `ui`. A tool whose name has no such word
   keeps it whole (`workspace.read_file`), and so does one whose shorter id is taken by an id or
   alias. Once pinned (behaviour 12) the id is taken from the snapshot and never derived again: a
   tool moved to another group keeps its id; only a rename by name changes it (behaviour 20). A
   retired id or an alias is never given to another operation. [ADR-0037 decision 3, ADR-0012
   rule 5]
3. **Schemas.** The input schema is the JSON schema `tools/list` shows for the tool, and the output
   schema the tool's `outputSchema` when it declares one, both without prose: `description`,
   `title`, `examples`, `$schema`, `$comment` and `deprecated` are removed at every depth (a
   property named like one of them keeps its name). Prose is no contract, so improving a
   description never changes a version. [STD, ADR-0037 decision 2]
4. **Effects.** `changes` lists what a call may change (`files`, `repository`, `database`,
   `settings`, `ide`, `processes`, `remote`, `network`) and `reaches` what it reaches while
   reading (`database`, `process`, `network`, `agents`), both from the tool's row of the effects
   table (SPEC-0053 v8 behaviour 13); `access` is `read` when `changes` is empty, else `change`.
   [ADR-0031, ADR-0035]
5. **Dry run.** `dry_run` names the argument that asks for a preview and whether leaving it out
   is a preview: `dry_run` with its default, or `apply` (a preview unless `apply` is true); none
   when every call is real. [SPEC-0053]
6. **Rights.** `rights` lists the checks a call must pass, from the row: each agent right by its
   name (`write`, `run`, `vcs-write`, …), `database-permission`, `trusted-project` and
   `user-confirmation`. The emergency stop of the UI driver and Ferris IDEA's own records are no
   right on purpose and are not listed. A capability that changes something has at least one
   right, unless its row carries one of those two. An empty list means the capability only
   reads, with the access every MCP session of the workspace has. [ADR-0031]
7. **Error codes.** `errors` lists the stable codes of `data.code` (SPEC-0006 v57 behaviour 13) a
   call may answer: always `cancelled`, `internal`, `invalid_argument`, `not_found` and
   `unknown_argument`; `not_granted` and `denied` when it checks a right, a database permission or
   asks the user, or takes a path; `withheld` when it takes a path whose file may hold secrets;
   `safe_mode` when it needs a trusted project. A caller treats a code it does not know like
   `internal`. A tool that sets codes of its own declares them in a later version. [STD, SPEC-0006]
8. **Cancellation.** Every capability is cancelled the same way: `notifications/cancelled` for its
   request, or the caller going away, stops the call; it answers `cancelled`, and a program it
   started ends with its process group (SPEC-0006 v57 behaviour 15). The registry answers this
   per capability as `cancel` with `ends_processes` true when the capability changes `processes`.
   A change finished before the cancel stays; a dry run never changes anything. [STD, SPEC-0006]

### Versions and compatibility
9. **Version.** A capability's version is `major.minor.0`. A pinned capability whose contract is
   unchanged has its pinned version; one that changed compatibly since it was pinned has the
   pinned version one minor up; one that was never pinned has `1.0.0`. The patch number stays 0:
   without prose a contract has no change that is neither compatible nor breaking. [STD,
   ADR-0037 decision 4]
10. **Compatible and breaking.** Comparing the pinned contract with the current one:
    - **Input** may only accept more. Breaking: a property removed (the server refuses unknown
      arguments, SPEC-0006 v59 behaviour 21), a property becoming required, a required property
      added, a type no longer accepted (`integer` is within `number`), an enum value removed, a
      lower bound raised or an upper bound lowered (`minimum`, `maxLength`, `maxItems`, …),
      `additionalProperties` closed, a default changed. Compatible: the opposite of each.
    - **Output** may only promise more. Breaking: the output schema removed, a property removed,
      a required property becoming optional, a type or enum widened, a bound loosened.
      Compatible: a property added, an output schema added.
    - `$ref` into `$defs`/`definitions` is followed; `anyOf`/`oneOf` (a plain schema counting as
      one variant) is compatible when every old input variant is still accepted by a new variant,
      and every new output variant is one an old variant allowed.
    - Any other keyword (`pattern`, `const`, `format`, `allOf`, …) that changes is breaking, so a
      person decides.
    - `changes`, `reaches` and `rights`: an added entry is breaking (a caller that worked is
      refused or does more than it was allowed), a removed one compatible. `errors`: added or
      removed, compatible. `dry_run`: added compatible; removed or its default changed breaking.
    [GEN, STD, ADR-0037 decision 5]
11. **Within a major version only compatible changes.** A breaking change of a pinned capability
    is accepted only when its major version is raised by name; the minor starts again at 0. A
    pinned capability whose tool is gone is accepted only when retired by name; it stays in the
    snapshot marked `retired`. [ADR-0037 decision 5]

### Snapshot and check
12. **Snapshot.** `crates/mcp/capabilities.jsonl` holds the pinned contracts: one capability per
    line as JSON (id, tool, version, input, output, changes, reaches, dry_run, rights, errors,
    retired; v2 aliases; v3 `binds` and `deprecated`), sorted by id. The check compares the
    registry generated now with it, matched by tool and bound arguments (v3), and fails with one line per problem — a removed capability, each breaking difference
    (where, what) — each naming the command that accepts it. Compatible changes and new
    capabilities pass. The check is the test `capabilities::tests::the_snapshot_holds` of the MCP
    crate, so `scripts/check-pr.sh` and the server CI run it with the crate's tests.
    [ADR-0037 decisions 4, 6]
13. **Pinning.** `scripts/capabilities.sh update [--major <id>]… [--retire <id>]…` writes a new
    snapshot: every current capability with its id and version of behaviour 9, a breaking change
    one major up only for an id named with `--major`, a removed one marked retired only when named
    with `--retire`; anything else in the way is refused, listed, and nothing is written.
    `scripts/capabilities.sh check` runs the check alone. At the daily version cut, after
    `scripts/changelog.sh assemble`, `scripts/capabilities.sh update` pins the day's compatible
    changes and new capabilities. [ADR-0037 decision 6]

### Callers
14. **MCP tool `capabilities`** (read only, no right, group `ide`): without arguments it lists
    every capability by id with tool, version, access, changes, reaches, dry_run, rights, errors
    and cancel, and the count; `domain` keeps one domain (an unknown domain is refused with the
    list of domains); `schemas: true` adds each input and output schema; `id` answers one
    capability, found by id or by tool name, with its schemas (an unknown one answers
    `not_found`). [ADR-0008, ADR-0037 decision 7]
15. **`ferris-idea capabilities [--json] [<domain> | <id>]`** prints the same registry without a
    workspace: one line per capability (id, version, access, rights) sorted by id, or with
    `--json` the answer of behaviour 14; given an id or tool name, that capability with its
    schemas. An unknown domain or id exits with status 2 and says so. [ADR-0037 decision 7]
16. **`ferris-idea call <directory> <id> [<json>]`** accepts a capability id wherever it accepted a
    tool name (SPEC-0281 behaviour 5) and calls the capability's tool through the same server path,
    with the same rights, log, history and cancellation. A name that is neither an id nor a tool
    is answered as an unknown tool, as before. [ADR-0037 decision 7]
17. **`ferris-idea serve`** (ADR-0026) binds the method family `capabilities` next to `mcp`
    (SPEC-0318 behaviour 29), behind the right `agents`, for the host project with its agent
    rights, permissions file and safe mode (v2):
    - `capabilities.list {id?, domain?, schemas?}` answers what the MCP tool `capabilities`
      answers for the same arguments (behaviour 14), refusals included.
    - `capabilities.call {id, arguments?}` takes a capability id or an alias (behaviour 19), not a
      tool name (`mcp.call` takes those), and calls the capability's tool through the server path
      of `mcp.call`, written to the host's audit log like it. It answers
      `{id, tool, version, result}` with the current id, plus `deprecated` when called by an
      alias; an unknown id is refused with `not_found` and the hint to `capabilities.list`, a
      refusal or failure of the tool like `mcp.call`'s.
    The UI driver (ADR-0027) as a caller is phase 4 (behaviour 22). [ADR-0037 decision 7]

### Old ids and the transition period (v2)
18. **Aliases.** A renamed capability keeps its old id as an alias with the day `until` which it
    is answered at least (snapshot field `aliases: [{id, until}]`, behaviour 12). The transition
    period is at least 180 days from the rename and covers at least one published minor version.
    v2 renames the 98 pinned ids whose tool name repeats the domain (behaviour 2), each with its
    old id until 2027-06-07. [GEN, ADR-0037 decision 3]
19. **Resolution and notice.** Wherever an id is accepted — `capabilities` with `id`
    (behaviour 14), `ferris-idea capabilities <id>` (15), `ferris-idea call` (16),
    `ferris-idea <domain> <verb>` (SPEC-0366, the old verb `git-status` beside `status`) and
    `capabilities.call` (17) — an alias names its capability and the call is the same. The
    answer carries the notice: a JSON answer the field
    `deprecated: {id, use, until, message}`, a command a line `note: …` on standard error with the
    same content, its standard output unchanged so that scripts keep reading it. A tool name is
    no alias: it stays accepted without a notice. Listings, help and shell completion name only
    current ids; a listed capability names its `aliases`. [GEN, STD]
20. **Renaming and dropping.** `scripts/capabilities.sh update --rename <old>=<new>` renames a
    pinned id: `<new>` must be `domain.verb` in lower case and taken by no id, retired id or
    alias; the old id becomes an alias until 180 days later. `--drop-alias <old>` removes an
    alias, refused before its day; a dropped alias stays in the snapshot marked `dropped`, no
    longer answered and never given again. Anything else in the way is refused and nothing is written. [ADR-0037 decision 6]
21. **The MCP tool list is not touched.** MCP tools keep their names; an alias is no tool, so
    `tools/list` lists exactly the tools it listed before and its size budget (SPEC-0006 v62
    behaviour 26) is unchanged. Renaming MCP tools themselves is no part of M10.2.

### The plan of M10.2 (v2)
22. **Phases.** M10.2 is done when phases 1 to 4 are on `main`; each phase is a version of this
    spec and lands on its own:
    - **Phase 1 (v2):** ids `domain.verb` and aliases (behaviours 2, 18 to 21); `ferris-idea
      serve` reads and calls through the registry (behaviour 17).
    - **Phase 2 (v3 for the Git tools, behaviours 25 to 29): coarse tools split.** A tool that selects its operation with an argument
      (`action`, `operation`, `kind` as an enum: `git_branch_action`, `git_commit_action`,
      `git_stash`, `docker_container`, `debug_breakpoints` and the like, listed by a test from the
      input schemas) becomes one capability per value: a capability may be carried by its tool
      with fixed arguments (`binds: {action: "delete"}`), its input schema the tool's without the
      bound argument, its effects and rights from the row of that value. The coarse id stays
      answered as a deprecated capability for the transition period of behaviour 18 and is then
      retired. The MCP tools stay coarse (behaviour 21).
    - **Phase 3 (v4): UI actions.** The window's actions (the action registry of the keymap and
      menus) become capabilities of the domain `ui` with the window as carrier, effects from the
      action's declared change, only while a window serves them; listed separately so that a
      headless caller knows which need the window.
    - **Phase 4 (v5): the UI driver.** The steps of the UI driver (ADR-0027) name capability ids;
      the driver resolves them through the registry with the notice of behaviour 19, and the
      agent log records the capability id and version beside the tool.
23. **After the phases.** Aliases are dropped at the version cut after their day (behaviour 20);
    the remaining open points of M10.1 (preview → apply as one protocol, deadlines and progress,
    per-tool error codes) stay with M10.1.
24. The UI driver and the window's actions are not callers or capabilities in v2; until phase 4
    the driver calls tools by name as before.

### Split tools (v3)
25. **One capability per value.** A tool module declares the split of a tool that picks its
    operation with an argument (`TOOL_SPLITS`, in its own file as ADR-0035 wants): the argument
    and, per value it accepts, a verb and the row of that value — what it changes, its dry run,
    what it reaches, its checks — never more than the tool's row (behaviours 4 to 6). Each value
    is a capability carried by the tool with the argument fixed, `binds: {<argument>: <value>}`
    (`null` for the call that leaves the argument out). Its id is `domain.<base>_<verb>`, where
    `<base>` is the tool's verb (behaviour 2) without a last word that repeats the argument's
    name (`git_branch_action` → `branch`); its input schema is the tool's without the bound
    argument; its output schema the tool's; effects, dry run and rights from the value's row;
    its error codes as behaviour 7 gives them for that row. Values the tool accepts only to
    refuse them (the window-only entries of `git_commit_action`) are no capability.
    [ADR-0037 decision 3]
26. **Calls.** A call by a split capability's id — `ferris-idea call`, `ferris-idea <domain>
    <verb>`, `capabilities.call` — calls its tool with the bound argument set, through the same
    server path, so the tool's own checks, log and history apply as for any call of the tool. A
    call that gives the bound argument itself is refused with `unknown_argument`, naming the
    capability that takes it, and nothing is done.
27. **The coarse capability is deprecated.** The tool's own capability keeps its id, version and
    contract, so existing callers keep working. `scripts/capabilities.sh update` marks it
    `deprecated: {until}` at the first version cut that finds the tool split, 180 days on
    (behaviour 18); v3 marks the six Git tools of behaviour 28 until 2027-06-07. Named by its id it
    answers the notice of behaviour 19 with `split`, the ids that replace it, in place of `use`
    (`deprecated: {id, split, until, message}`, the command line a `note:`); named by its tool's
    name it carries no notice. `capabilities` lists it with `deprecated: {until, split}`; the help
    and shell completion of `ferris-idea <domain>` leave its verb out, which stays accepted with
    the note. After its day it is retired like an alias is dropped (behaviour 23, a later
    version).
28. **The Git tools of v3.** `git_stash` (`git.stash_list`, `_show`, `_push`, `_apply`, `_pop`,
    `_drop`), `git_branch_action` (`git.branch_delete`, `_rename`, `_checkout_revision`,
    `_checkout_and_rebase`, `_is_merged`, `_compare`, `_diff_worktree`), `git_rebase`
    (`git.rebase_onto` for the call without `action`, `_continue`, `_abort`, `_skip`),
    `git_line_change` (`git.line_change_list` without `action`, `_rollback`, `_commit`),
    `changelists` (`git.changelists_list`, `_create`, `_rename`, `_set_active`, `_delete`,
    `_move`) and `git_commit_action` (`git.commit_menu` without `action`, `_show_repository`,
    `_compare_local`, `_copy_patch`, `_cherry_pick`, `_checkout`, `_reset`, `_revert`, `_undo`,
    `_edit_message`, `_fixup`, `_squash`, `_drop`, `_push_up_to`, `_new_branch`, `_new_tag`). The
    reading values — stash list and show, branch is-merged, compare and diff-worktree, the line
    change list, the changelist list, the commit menu, show-repository, compare-local and
    copy-patch — need no right, as the tools' code already decides.
29. **What is left of phase 2.** A test lists every tool whose input has an argument `action` or
    `operation`, or `kind` as an enum, and names each as split or as still coarse; a new tool of
    that kind fails it until it is one or the other. Still coarse after v3: the container tools
    (`docker_compose`, `docker_container`, `docker_image`, `docker_network`, `docker_volume`,
    `kubernetes_object`, `kubernetes_port_forward`, `kubernetes_workload`), `debug_resume`,
    `run_configuration_edit`, `room_comment`, `room_runs`, `generate_code`, the agent tools
    (`ai_inbox`, `ai_queue`, `ai_session_focus`), the file tools (`file_operation_undo`, `file_properties`,
    `file_type`) and the window tools (`editor_tabs`, `project_tree`, `window_layouts`,
    `keymap_lookup`, `set_shortcut`, `welcome`); `ui_act`, `ui_command`, `editor_action` and
    `run_plugin_action` take the window's open-ended action ids and go with phase 3. `tools/list`
    stays as it is (behaviour 21).

## Acceptance criteria
- **AK-1** Given the server's routers, when the registry is generated, then every MCP tool is
  exactly one capability with an id `domain.name`, a version, its effects, its dry run, its error
  codes including `cancelled`, and an object input schema; ids are unique. (behaviours 1–8)
- **AK-2** Given any capability that changes something, then it lists at least one right, unless
  its row carries the emergency stop or Ferris IDEA's own records. (behaviour 6)
- **AK-3** Given pairs of contracts, when they are compared, then each rule of behaviour 10 is
  marked breaking or compatible as stated, including `$ref` and `anyOf` and an unknown keyword.
  (behaviour 10)
- **AK-4** Given a snapshot, when a capability changes compatibly, then the check passes and the
  version is one minor up; when it breaks, the check fails naming `--major <id>`, pinning without
  it is refused and with it gives the next major; when a tool is gone, the check fails until it is
  retired, and a retired id stays in the snapshot; a regenerated id never replaces a pinned one.
  (behaviours 2, 9, 11–13)
- **AK-5** Given the merged tree, when the MCP crate's tests run, then the generated registry
  passes against `crates/mcp/capabilities.jsonl`. (behaviour 12)
- **AK-6** Given the MCP server, when `capabilities` is called without arguments, with `domain`,
  with an unknown domain, with `id` and with an unknown id, then it answers as behaviour 14 says.
  (behaviour 14)
- **AK-7** Given the command line, when `ferris-idea capabilities`, `… --json`, `… <domain>`,
  `… <id>` and `… <unknown>` run, then they print or refuse as behaviour 15 says. (behaviour 15)
- **AK-8** Given a workspace, when `ferris-idea call <dir> workspace.read_file '{"path": …}'`
  runs, then it answers as `ferris-idea call <dir> read_file …` does. (behaviour 16)

- **AK-9** Given the registry, then every id is `domain.verb` as behaviour 2 derives it from its
  tool, the 98 renamed capabilities each list their old id as an alias until 2027-06-07, and no
  id, retired id or alias is given twice. (behaviours 2, 18)
- **AK-10** Given an alias, when `capabilities` is called with it as `id`, when
  `ferris-idea call <dir> <alias>` runs and when `ferris-idea <domain> <old verb>` runs, then each
  answers as with the current id, the JSON answer with `deprecated` naming the current id and the
  day, the commands with the note on standard error and the same standard output. (behaviour 19)
- **AK-11** Given a snapshot, when an id is renamed, then the old id becomes an alias 180 days
  long; a rename to a taken id or to no `domain.verb` is refused; dropping an alias before its day
  is refused, after it the alias stays marked `dropped` and is no longer answered. (behaviour 20)
- **AK-12** Given `ferris-idea serve --stdio`, when `capabilities.list` runs with `domain`, and
  `capabilities.call` with a current id, an alias, a tool name and an unknown id, then it lists as
  the MCP tool does, calls the capability with the host project's rights, adds `deprecated` for
  the alias and refuses the tool name and the unknown id with `not_found`. (behaviour 17)
- **AK-13** Given the server, then the names `tools/list` lists are exactly the registry's tools
  and no alias. (behaviour 21)

- **AK-14** Given the registry, then every value of behaviour 28 is one capability with its id,
  `binds`, the tool's input schema without the bound argument, and changes, reaches and rights
  within the tool's row; the reading values list no right. (behaviours 25, 28)
- **AK-15** Given a workspace with a Git repository, when `ferris-idea call <dir> git.stash_push`,
  `git.stash_list` and `ferris-idea git stash-list` run, then they answer as `git_stash` with that
  `action`; when `git.stash_list` is called with `action`, it is refused with `unknown_argument`
  and nothing is done. (behaviour 26)
- **AK-16** Given the coarse id `git.stash`, when `capabilities` is called with it as `id`, then the
  answer carries `deprecated` with `split` and 2027-06-07; by the tool name `git_stash` it carries
  none; `ferris-idea git --help` does not list `stash` and `ferris-idea git stash` still answers,
  with the note on standard error. (behaviour 27)
- **AK-17** Given the server's tools, then every tool with an operation argument is split or named
  as still coarse, and no split's row claims more than its tool's. (behaviours 25, 29)

## Out of scope
- The rest of phase 2 (behaviour 29), retiring a coarse capability after its day, and phases 3
  and 4 of behaviour 22: UI actions, the UI driver (later versions).
- Renaming MCP tools (behaviour 21).
- Preview → apply as one protocol for every changing capability, deadlines and progress per
  capability, audit with actor beyond today's agent log, and per-tool error codes (M10.1, later
  versions).

## Known deviations from the reference
None: the reference has no capability registry.
