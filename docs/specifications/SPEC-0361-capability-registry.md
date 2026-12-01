# SPEC-0361: Capability registry — stable ids, versioned schemas, effects, rights, error codes, cancellation

- **Version:** 1 · **Date:** 2026-11-25 (v1: the first slice of ROADMAP M10.1 and the start of
  M10.2 after GO-5)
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
1. A **capability** is one operation of Ferris IDEA with a contract (behaviours 2 to 8). In this
   version every MCP tool is exactly one capability and every capability is carried by one MCP
   tool; the registry lists all of them. [ADR-0037 decisions 1, 3]
2. **Id.** A capability's id is `domain.name`: the domain of its tool's group (`files` →
   `workspace`; `navigation`, `editing`, `inspections` → `code`; `run` → `execution`; `debug` →
   `debug`; `vcs` → `git`; `database` → `database`; `web` → `web`; `containers` → `containers`;
   `remote` → `remote`; `ide` → `ui`) and the tool's name. Once pinned (behaviour 12) the id is
   taken from the snapshot and never derived again: a tool moved to another group keeps its id. A
   retired id is never given to another operation. [ADR-0037 decision 3, ADR-0012 rule 5]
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
    retired), sorted by id. The check compares the registry generated now with it, matched by
    tool, and fails with one line per problem — a removed capability, each breaking difference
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
17. The UI driver (ADR-0027) and `ferris-idea serve` (ADR-0026, a `capabilities.*` method family)
    read the same registry; that is a later version of this spec. [ADR-0037 decision 7]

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

## Out of scope
- Splitting coarse tools (one tool with an `action` argument) into several `domain.verb`
  capabilities, and old names kept working for a deprecation period (later M10.2).
- UI actions of the window as capabilities, the UI driver and `ferris-idea serve` as callers of
  the registry (behaviour 17, later versions).
- Preview → apply as one protocol for every changing capability, deadlines and progress per
  capability, audit with actor beyond today's agent log, and per-tool error codes (M10.1, later
  versions).

## Known deviations from the reference
None: the reference has no capability registry.
