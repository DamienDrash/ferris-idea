# How Ferris IDEA is made

Who writes it, how it is checked, where it came from, and the numbers with the way each was measured.
What works and what is missing is on the page
[Status and known limits](https://damiendrash.github.io/ferris-idea/start/status-and-limits/).

## How it is built

- **Who writes, who reviews, who decides.** AI coding agents observe, specify, implement, test and
  review. One human project owner decides scope, the named approvals (publication, account logins)
  and anything that would weaken security. The rules every agent follows are in
  [AGENTS.md](../AGENTS.md).
- **Separated roles, and their limit.** Observation records what the reference visibly does.
  Specification states it in neutral words, with a source type per statement. The rule is that
  implementation reads only specifications for proprietary features. One role per commit: `obs:`,
  `spec:`, `impl:`. The separation is by role, commit and document type, not by person: one agent
  may take several roles in sequence.
- **How the reference is observed.** It is operated under its official trial, through its user
  interface and through the UI test interface its vendor publishes as open source; only what the
  interface shows is recorded. The rules forbid decompiling, reading the installation's files and
  touching license or trial data: [research boundaries](legal/RESEARCH_BOUNDARIES.md). Where
  a rule was broken, the material was removed. Comparisons were made against version 2026.2.4 of
  the reference, from 2026-10-31 on.
- **Open platform material is used with attribution.** Keymaps, theme and color-scheme files and
  icons of open areas come from `JetBrains/intellij-community` under Apache-2.0:
  [porting rules](legal/APACHE_PORTING.md), [provenance](legal/PROVENANCE.md).
- **Traceability.** The rule is: every feature has a specification, and each acceptance criterion
  is mapped to a test in [TRACEABILITY.md](specifications/TRACEABILITY.md). There are 293
  [specifications](specifications/README.md), 45 decision records and 126 observation
  records; the observation records stay in the project's working repository and are not
  published.
- **Five layers of checking.** Unit and integration tests; functional tests from outside for 55 of
  57 feature rows; a window self-test that presses real keys and clicks (120 groups, 2,785 steps,
  listed at commit `4223536e`); hand tests, by the owner in the early rounds and later by agents,
  marked as agent runs; side-by-side comparison with the reference.
- **CI.** The project's own server checks every branch as merged into `main`
  ([ADR-0030](adr/0030-ci-strategy.md)). It runs with the language tools switched off; tests
  that need them return early there and are reported as skipped, so a green run does not prove
  them. The public repository runs its own GitHub Actions on each export: the workspace tests on
  Linux, the package manifests, REUSE and the OpenSSF Scorecard.

### Rust facts

- Edition 2024, stable toolchain, Rust 1.100 or newer; 40 workspace crates.
- The window uses GPUI 0.3.0. Language intelligence comes over LSP, debugging over DAP, agents
  over MCP.
- `unsafe` is forbidden by a workspace lint in 37 of 40 crates. The exceptions are `crates/mobile`
  (generated UniFFI bindings), the binary crate `crates/app`, which does not apply the workspace
  lints and uses `unsafe` for process start-up and macOS AppKit calls, and `crates/win-acl`
  (Windows access control lists), which denies it outside documented calls of the Windows API.
- Rust packages are limited by their declared license to a permissive allow-list plus MPL-2.0
  (`cargo deny`). Native libraries compiled in are listed separately in
  [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md); one of them, libgit2, is GPL-2.0 with a
  linking exception.
- 27 measured performance budgets, 19 fuzz targets and a nightly soak test.
- Layers and crates: [ARCHITECTURE.md](../ARCHITECTURE.md).

## The story

### The question

Ferris IDEA began on 2026-10-30 as a research question: can an IDE with the functional scope of a
full commercial polyglot IDE with database tools be written from scratch in Rust by AI agents
working for one person? The method follows clean-room principles with one stated difference:
observation, specification and implementation are separate roles with separate commits and
separate inputs, but the roles are taken by AI agents, not by separated teams. Proprietary
behavior is observed through the user interface and written down in neutral words before it is
implemented; openly licensed platform material is used with attribution.

### What changed

An MCP server was part of the plan from the first day
([ADR-0008](adr/0008-mcp-server.md)); its first tool groups followed the open MCP server
plugin of the reference platform. What changed is the weight. Building an IDE with agents showed
what agents lack: they work on text and shell output, while the IDE beside them already knows the
symbols, the call graph, the debugger state and the database schema. The window self-test and the
UI driver exist because agents had to check their own work.

### The goal now

Ferris IDEA treats the agent as a first-class user of the IDE. The rule is that every feature we
build gets a tool. A tool that changes something checks a right, and a part of the tools previews
first by default. People keep the window and the rights. The original target stays: the functional scope of the reference, with deliberate deviations where the
project chose a different behavior
([293 recorded entries](specifications/IMPROVEMENTS.md), the project's own assessment).

This direction is written down in
[ADR-0023](adr/0023-ferris-idea-as-agent-harness.md), accepted on 2026-11-17. The
larger steps waited for a quality gate ([ADR-0015](adr/0015-quality-gate-ai-native.md)),
which the repository records as reached on 2026-11-16, with named limits
([gate report](quality/QG-1-REPORT.md)). The database tools come first.

### Timeline

50 versions from 2026-10-30 to 2027-01-02; v0.1.0 to v0.7.0 were cut retroactively on 2026-11-06.

| Date | Version | What happened |
|---|---|---|
| 2026-10-30 | v0.1.0, pre-alpha | Legal analysis and research rules in the first commit, together with the first code: workspace, settings, text buffer, SQL splitting, an MCP server with five tools |
| 2026-10-31 | v0.2.0, alpha | First desktop window: editor, project tree, tabs, terminal, commit window. First feature-presence score: 17.6 % |
| 2026-11-01 to 11-03 | v0.3.0 to v0.5.0 | Language server pool, run and debug, Java and Kotlin, profiler, remote hosts, containers; performance budgets, fuzz and soak tests |
| 2026-11-04 | v0.6.0 | Own themes, project trust. Score 54.5 % |
| 2026-11-05 | v0.7.0 | Side-by-side comparisons with the reference, operated by agents; MongoDB, Redis, connector catalogue. ADR-0023 proposed |
| 2026-11-07 | v0.10.0 | Remote projects on `ferris-idea serve`; hybrid post-quantum key exchange on the remote paths (ADR-0025); UI driver |
| 2026-11-09 to 11-10 | v0.11.0 to v0.14.0 | Paired devices, more host types, project rooms (server half), first mobile apps, WebSocket endpoint over TLS 1.3 |
| 2026-11-13 | v0.17.0 | Keymap coverage 46.5 % to 73.7 %; JavaScript and TypeScript compared against the reference |
| 2026-11-14 | Unreleased | Changelists, file properties, TODO window, window layouts. After a security review: database permissions moved out of the project to the user, and every changing tool checks a right ([ADR-0031](adr/0031-project-files-never-grant-agents.md)) |
| 2026-11-15 to 11-16 | Unreleased | Quality gate QG-1 recorded as reached, with named limits: 20 green CI runs of `main` in a row, the window self-test passed on macOS and once on Linux ([gate report](quality/QG-1-REPORT.md)) |
| 2026-11-17 | v0.19.0, v0.20.0, beta | Beta for both priority workflows: every hand test of the project workflow and of SQL against PostgreSQL and MySQL passed in agent runs, the window self-test green on the tagged commit |
| 2026-11-17 | v1.0.0 | First GitHub release, with a signed, notarized and stapled macOS download; [STABILITY.md](STABILITY.md) says what stays stable from now on |
| 2026-11-18 | v1.1.0 | Welcome window, Run, Debug and Profile in ⌥↩, Linux packages built (not published yet) |
| 2026-11-23 to 11-24 | v1.2.0, v1.2.1 | Agents tab: agents over ACP with an approval card per edit and command; Claude Code connected to the window as its IDE. Renamed to Ferris IDEA |
| 2026-11-24 | v1.3.0 | HTTP response handler scripts and cookies, drag and drop to remote hosts, Claude Code as a terminal agent |
| 2026-11-26 | v1.4.0 | Open source under Apache-2.0 ([ADR-0038](adr/0038-open-source-licence-apache-2-0.md)); Tickets tool window, task graph, capability registry, runs shared in project rooms |
| 2026-12-01 | v1.5.0, v1.5.1 | Kanban, Scrum, Gantt and Eisenhower boards, the cockpit, inline completion word by word, Run Anything, Zoom IDE; Linux packages and a Homebrew cask on every release |
| 2026-12-03 | v1.6.0 | AI Chat sessions with a prompt queue, an agent inbox and notifications when a session needs you; Java profiles with allocations, event types and a zoomable timeline; an MCP Bundle on every release; immutable releases |
| 2026-12-04 | v1.7.0 | The phone debugs, runs a terminal, shows test results and works with branches on the paired host; one listener serves several workspaces; every capability as a command and an early Rust SDK; Flow board and board export as CSV or Markdown; documentation website; a container image on every release |
| 2026-12-07 | v1.8.0 | Claude Agent on your own Claude plan through your installed Claude Code; agents run inside a sandbox; To do board, ranks, stages, baselines, roadmap and Lean numbers for tickets; cockpit export; serve adds and removes workspaces while running; a typed and cancellable Rust SDK and shell completion; the window in German, Bulgarian and Simplified Chinese; README and website in more languages |
| 2026-12-09 to 12-10 | v1.9.0, v1.10.0, v1.10.1 | Scheduled agent tasks and a watchdog; a Git worktree per agent, change-set review, credentials from the vault that an agent never sees |
| 2026-12-13 to 12-16 | v1.11.0, v1.12.0, v1.13.0 | Session history with costs, 1Password and KeePassXC references, budgets across agents, a knowledge graph of the project |
| 2026-12-21 | v1.14.0 | Tracker sync with GitHub, GitLab, Jira and Linear; team memory; self-hosting from one file; a web client that edits |
| 2026-12-22 | v1.15.0, v1.15.1 | Line Authors, exact undo of the Git actions an agent made (tool `git_undo`), new themes, shared debug sessions, passkeys; v1.15.1 closes security gaps of safe mode and of the server |
| 2026-12-23 | v1.15.2 | A revoked device stays revoked when several windows or servers change the device list at once |
| 2026-12-24 | v1.15.3 | A guest's role in a project room holds on a paired device; settings keep what was changed elsewhere, among it the protection of a branch |
| 2026-12-26 | v1.16.0 | An unsigned Windows preview, the Android app and the unsigned iPhone app as downloads; an agent that operates the window stays within its rights; the Edit menu no longer reaches the file behind a dialog |
| 2026-12-28 | v1.17.0 | Saving, branch switches and resets ask before they write over text that is not saved; names on the buttons and a key from area to area; deleted files of a folder come back; commands readable at a terminal |
| 2026-12-29 | v1.18.0 | A rare loss of changes at a commit or branch switch repaired; Generate and Optimize Imports for Rust; menus open under their buttons and close with a second click |
| 2026-12-29 | v1.19.0 | A download for Intel Macs; stopping an agent and quitting end what agents started; safe mode says so before the press; empty places offer the next step; six guides over MCP; the caret of an empty field stands before its hint |
| 2026-12-29 | v1.19.1 | Closing a project window ends the agents of that project |
| 2026-12-30 | v1.20.0 | An overview of all projects and their agent tasks; what waits for the person stands first in it; Rollback keeps the text of the files first; a deleted file keeps a struck row with its way back; Git and containers in the language of the window; settings lists by mouse and keyboard; one click opens a search result |
| 2026-12-31 | v1.20.1 | Protected settings are closed to agents and scripts at every step; coloured icons have their own colours again |
| 2027-01-02 | v1.21.0 | The window in German, Chinese and Bulgarian; a preview beside the code; agents go on without a window; a page for what agents may do; settings ask before they lower security; more decisions by keyboard; older basedpyright versions work |

Sources: [CHANGELOG.md](../CHANGELOG.md), `scripts/parity.sh`. The score is the project's own
weighted measure at each date.

## Questions people ask

**About a million lines of Rust in less than two months. Who has read this?**
Nobody in full. The code was written almost entirely by AI agents, and no person has read all of
it. Changes are reviewed and merged by a coordinating agent under written rules. Treat the code
accordingly.

What the project owner did himself:

- set the goal and the binding rules every agent follows ([CLAUDE.md](../CLAUDE.md),
  [AGENTS.md](../AGENTS.md)), and made the decisions those rules reserve for him: scope, the licence,
  publication, account logins, and anything that would weaken security;
- ran the first hand-test rounds in the window himself (rounds 1 to 4, 2026-10-31 to 2026-11-04);
  later rounds are run by agents and marked as agent runs;
- operated the reference IDE in a guided session on 2026-11-03 while an agent recorded what it
  showed, and signed in to the reference's trial himself.

What stands in for line-by-line human review:

- a specification per feature, written before the code, and tests mapped to its acceptance
  criteria;
- functional tests that drive Ferris IDEA from outside, for 55 of 57 feature rows;
- a window self-test that presses real keys and clicks;
- side-by-side comparison with the reference for 53 of 57 feature rows, with the differences
  recorded;
- ratchet tests that fail when the state of the project falls behind what is written down: an
  agent tool that changes something without checking a right or without a log line, a changelog
  whose newest version differs from the build, a keymap coverage or crate graph that no longer
  matches the code.

What that does not show is code quality, maintainability or the absence of defects.

**A percentage against a commercial product, after two months?**
The number in [PARITY.md](research/PARITY.md) is a feature-presence score: the project's
own weighted checklist of how much of the reference's functional scope exists in Ferris IDEA. Weights
and stages are the project's judgment, the rows are coarse (one row stands for all of Java and
Kotlin support), and the score says nothing about quality, depth or polish. The count that cannot
be misread is the plain one: 53 of 57 rows have a documented side-by-side
comparison. Ferris IDEA is not a substitute for the reference.

## Numbers

| | |
|---|---|
| Version and stage | v1.21.0, `stable` (the 1.0 stage, since v1.0.0) |
| Age | first commit 2026-10-30; 50 versions up to 2027-01-02 |
| Size | 43 crates, about 1,203,000 lines of Rust in 2,392 files |
| For agents | 510 MCP tools, 21 workspace rights, 4 permissions per database connection |
| Tests | 3,703 passed and 32 skipped in the Linux run of the workspace on 2026-11-15, including tests that return early without their external tool |
| Feature rows compared side by side | 53 of 57; the other 4 usable in the window or over MCP |
| Feature-presence score (own weighted measure, not a quality claim) | 98.5 %; 94.9 % of the weight compared side by side (the quality gate asks for 85 % and 50 %) |
| Downloads, installers, releases | every release since v1.0.0: a DMG for macOS on Apple Silicon, signed with a Developer ID, notarized and stapled; since v1.5.1 also unsigned Linux packages and a Homebrew cask |

### How each number was measured

Measured on v1.21.0 (tag `v1.21.0`), 2027-01-02, unless a date is given.

- Version and stage: `Cargo.toml`, `crates/core/src/release.rs`.
- Age and versions: `git log --reverse`, `git tag`, the headings of CHANGELOG.md.
- Size: `git ls-files '*.rs' ':!vendor' | xargs cat | wc -l`. Raw lines; tests, comments and blank
  lines included; the UI toolkit kept under `vendor/` is not counted.
- Tools: counted from the source by `scripts/version.py` (one `#[tool]`
  function per tool, its domain from its group), the number `tools/list` of
  `ferris-idea mcp --tools all` serves; `scripts/check-docs.sh` fails when the counts are of an
  older version. Rights: `crates/core/src/permissions.rs`.
- Tests: the build server's run of `cargo test --workspace` on Linux at commit `c92f957c`, cited
  from the [gate report](quality/QG-1-REPORT.md); the 32 skipped need a tool the build server
  does not provide. The source holds about 4,000 test functions (estimate: count of test
  attributes).
- Feature rows and score: `scripts/parity.sh` and the table in
  [PARITY.md](research/PARITY.md) (German). 57 rows, each with a weight from 1 to 5 and a
  stage from 0 to 4. Weights and stages are reasoned judgments.

## Listings and checks

<p align="center">
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="Official MCP Registry: io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="Listed on LobeHub MCP" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="DamienDrash/ferris-idea MCP server on Glama" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="Listed on mcpservers.org" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="Listed in Awesome Mac, IDEs" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="Listed in Awesome GPUI, developer tools" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="REUSE compliance check" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Sponsor on GitHub" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

## Acknowledgements

- **IntelliJ Platform, community edition** (`JetBrains/intellij-community`, Apache-2.0): the
  bundled keymaps, theme and color-scheme files and icons of open areas are unchanged copies; the
  Ferris IDEA themes inherit from the Islands themes and override colors. Rules, default values,
  action ids and menu titles of open areas were re-expressed from the same sources. All of it is
  recorded in [PROVENANCE.md](legal/PROVENANCE.md).
- **JetBrains Mono** (SIL OFL 1.1), the editor font, bundled unmodified with its license file.
- **Inter** by Rasmus Andersson (SIL OFL 1.1): the tagline of the banner at the top of the README is
  drawn from its outlines, together with JetBrains Mono; no font file is part of the banner.
- **Nord** color palette (MIT): the color values of the Ferris IDEA themes and of the brand.
- The Rust libraries this project stands on, among them GPUI, tree-sitter, ropey, gix, rmcp,
  wasmi, rustls, snow and libcrux, and the language servers and debug adapters of each language's
  community. The full list is in [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md).
- The specifications of the Language Server Protocol, the Debug Adapter Protocol and the Model
  Context Protocol.
- The [Contributor Covenant](https://www.contributor-covenant.org/) for the code of conduct. The
  structure of the README follows README conventions of the ArtCraft repositories; no affiliation.
