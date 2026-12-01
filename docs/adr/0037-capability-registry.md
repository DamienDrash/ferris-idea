# ADR-0037: One capability registry, generated from the tool modules and pinned by a snapshot

- **Status:** accepted · **Version:** 1 · **Date:** 2026-11-25 · decided by the coordinator under
  the Project Owner's general authority of 2026-11-13 and GO-5 of 2026-11-24 (ROADMAP M9.2), which
  opened M10
- **Related:** [ADR-0012](0012-headless-core-capability-api.md) rule 5 (the capability layer this
  ADR makes concrete), [ADR-0008](0008-mcp-server.md) (an MCP tool per feature),
  [ADR-0015](0015-quality-gate-ai-native.md) (M10 after QG-1),
  [ADR-0026](0026-session-protocol-window-and-serve.md) (the session protocol of
  `ferris-idea serve`), [ADR-0027](0027-ui-driver-and-semantic-tree.md) (the UI driver),
  [ADR-0031](0031-project-files-never-grant-agents.md) (every changing effect has a right),
  [ADR-0035](0035-tool-registry-and-number-reservations.md) (a tool module declares its own
  router and rows), [SPEC-0006](../specifications/SPEC-0006-mcp-server.md) v57 behaviours 13 to 15
  (stable error codes, annotations, cancellation), [SPEC-0053](../specifications/SPEC-0053-agent-permissions.md)
  (rights and the effects table), [SPEC-0361](../specifications/SPEC-0361-capability-registry.md)
  (the behaviour)

## Context

ADR-0012 rule 5 promised a capability layer for M10: `domain.verb` names, versioned typed schemas,
declared effects, preview and apply, error codes, cancellation, one layer for every caller. Much
of it already exists, spread over the MCP server:

- more than 300 tools, each with a JSON input schema generated from its argument type;
- the effects table (ADR-0031, ADR-0035): what each tool changes and reaches, its dry-run argument
  and the rights its code checks, written in the tool's own module and held by tests;
- the tool groups (`SPEC-0006` v58), stable error codes in `data.code` (v57 behaviour 13) and
  cancellation by `notifications/cancelled` that ends the programs a call started (behaviour 15).

What is missing is the contract a caller can rely on across releases: a stable id that does not
depend on MCP's tool namespace, a version, and a rule that a schema or right does not change under
a caller's feet. Each new caller — `ferris-idea call`, the UI driver, `ferris-idea serve`, a later
SDK — would otherwise read the same facts from different places.

## Decision

1. **A capability is an operation with a contract.** Its contract: a stable id `domain.name`, a
   version `major.minor.0`, the JSON schema of its input (and of its structured output when it
   declares one), what it changes and reaches, its dry-run argument and default, the rights and
   checks a call must pass, the stable error codes it may answer, and how it is cancelled. The
   model and its rules live in the domain crate `ferris-idea-core` (`capability`), which knows no
   protocol (ADR-0012 rule 1).
2. **Generated, never hand-kept.** The registry is generated at run time from what each tool module
   already declares under ADR-0035: the router (name, input and output schemas), the
   `TOOL_EFFECTS` row and the `TOOL_GROUPS` entry. There is no list of capabilities in the code; a
   tool without a row or group fails the registry's test as it fails today's ratchets. Prose
   (descriptions, titles, examples) is not part of the contract, so improving a description never
   changes a version.
3. **For now one MCP tool is one capability.** Its id is the domain of its group plus the tool name
   (`workspace.read_file`, `git.git_commit`); the domains are ADR-0012's (`workspace`, `code`,
   `execution`, `debug`, `git`, `database`, `ui`) plus `web`, `containers` and `remote` for the
   groups that have no other home. An id, once pinned, is never derived again and never reused:
   moving a tool to another group keeps its id, and a removed capability stays in the snapshot as
   retired. Splitting a tool into several `domain.verb` capabilities, and the UI actions of the
   window, are later slices of M10.2.
4. **A pinned snapshot is the contract on record.** `crates/mcp/capabilities.jsonl` holds one line
   per capability, sorted by id, so that pull requests touching different capabilities change
   different lines. The running server reports each capability's version from it: unchanged, the
   pinned version; changed compatibly, one minor version up; new, `1.0.0`.
5. **Evolution rules.** Within a major version a capability changes only compatibly: its input may
   only accept more (new optional properties, wider types, more enum values, looser bounds), its
   output may only promise more (new properties, nothing that was required becomes optional, no
   wider type), its changes, reaches and rights may only shrink, its dry run may not go away or
   change its default, error codes may be added. A keyword the rules do not understand counts as
   breaking when it changes, so a person decides. A breaking change needs the major version raised
   by name; removing a capability needs it retired by name.
6. **The check runs with the tests.** A test of the MCP crate compares the generated registry with
   the snapshot and fails on a breaking change or a removal, naming the command that would accept
   it (`scripts/capabilities.sh update --major <id>` or `--retire <id>`). Compatible changes and
   new capabilities pass, so parallel pull requests that add tools or optional arguments do not
   all have to edit the snapshot (ADR-0035); `scripts/capabilities.sh update` pins them at the
   daily version cut, after `scripts/changelog.sh assemble`.
7. **One registry for every caller.** The MCP tool `capabilities`, `ferris-idea capabilities` and
   `ferris-idea call` read the same registry; the UI driver and `ferris-idea serve` (as a
   `capabilities.*` method family of ADR-0026) read it in later slices. A capability is called
   through the same server path as its MCP tool, so the rights, the agent log, the session history,
   the untrusted marking and cancellation stay exactly one implementation.

## Consequences

- Callers can rely on an id and a version; a reviewer sees a contract change as a changed line of
  the snapshot and a failing test, not as a surprise in a client.
- The snapshot is a second place that knows every tool, but it is written only by the script and
  never read for behaviour except the version; a stale snapshot costs nothing until a cut.
- A security improvement that adds a right to an existing tool is a breaking change by these rules
  and needs a major version. That is intended: a caller that worked yesterday is refused today.
- The number of capabilities equals the number of tools until M10.2 splits the coarse tools.

## Alternatives considered

- **Hand-written schema files per capability** (as OpenAPI or protobuf services keep them):
  rejected; a second source drifts from the argument types, and every new tool would edit a
  shared file again (ADR-0035).
- **Comparing with `origin/main` instead of a snapshot** (as `buf breaking` can): rejected for
  now; it needs a second build of main in every check, and a version needs a record anyway.
- **A new crate for the registry now**: rejected; the model fits the domain crate, and the
  generation needs the MCP routers, so it lives next to them until `serve` hosts the registry.
- **Semantic versions with a patch number**: the contract has no change that is neither
  compatible nor breaking once prose is excluded, so the patch number stays `0`.
