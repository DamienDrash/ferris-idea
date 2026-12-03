# Ferris IDEA roadmap

**As of 2026-12-01 (main `b79db65f`) · version 1.6.0 · stage stable (1.0 for two workflows) ·
AI-native phase open since 2026-11-24.** This is the roadmap for readers outside the project. It
covers the next twelve months, December 2026 to December 2027, and what the project does not
intend to do.

It is written from the project's internal tracking and carries no dates for future work: the
project does not promise delivery dates. The order of the sections below is the order of priority
the project owner set. Items use the status words of the
[content style guide](docs/design/CONTENT_STYLE_GUIDE.md): Works, Experimental, In progress,
Planned, Not planned. For a milestone, *Done* means its tasks are ticked with evidence.

Where the project stands in numbers: [README, Development Status](README.md#development-status). What each
version changed: [CHANGELOG.md](CHANGELOG.md).

## How progress is measured

Progress is measured as **parity**, a feature-presence score: the project's own weighted checklist
of how much of the reference's functional scope exists in Ferris IDEA. The [feature matrix](docs/research/FEATURE_MATRIX.md) has 57 rows. Each row has a weight from 1 to 5
and a stage from 0 to 4:

| Stage | Meaning | Share counted |
|---|---|---|
| 0 | open | 0 |
| 1 | part of the logic, as a library or an MCP tool | 0.10 |
| 2 | logic largely complete and tested, but without a complete window part | 0.30 |
| 3 | usable by its user: in the window for a person, over MCP for an agent | 0.70 |
| 4 | compared with the reference side by side, with the comparison documented | 1.00 |

Parity is the weighted sum of the shares. It measures feature presence by reasoned judgment. It
does not measure quality, effort or completeness inside a row, and the rows are coarse. The
method and every row's evidence are in [PARITY.md](docs/research/PARITY.md) (German).

| Group | Rows | Parity on 2026-12-01 |
|---|---|---|
| IDE core | 18 | 98.4 % |
| Languages | 11 | 100.0 % |
| Database tools | 11 | 100.0 % |
| Advanced functions | 17 | 96.2 % |
| **All** | **57** | **98.5 %** |
| Verified side by side (stage 4), share of the weight | | 94.9 % |

<sub>Measured with <code>scripts/parity.sh</code>. Functional tests from outside cover 55 of the 57 rows; the other 2 have a named reason.</sub>

## Milestones

The numbers are the project's internal milestone numbers; they are kept so that documents and
changelog entries that name them can be followed. Milestone states are a second vocabulary beside
the feature status words: Done, In progress, Planned, Not reached.

| # | Milestone | State |
|---|---|---|
| M0 | Legal analysis and research rules, in the first commit together with the first code | Done |
| M1 | Repository, architecture, decision records | Done |
| M2 | Reference environment for observation and comparison | Done |
| M3 | IDE core: workspace, editor, search, window, settings, keymap | In progress (98.4 %; look and feel still open) |
| M4 | Language support: code insight, Python, JavaScript and TypeScript, Java and Kotlin, others, frameworks | Done by the parity measure (100 %) |
| M5 | Database tools | Done by the parity measure (100 %) |
| M6 | Advanced functions: debugger, Git, run and test, HTTP client, terminal, containers, remote, plugins, AI Assistant | In progress (96.2 %; remote debugging, every host type, collaboration, UI driver open) |
| M7 | Feature parity, verified against the reference | In progress (94.9 % of the weight verified) |
| M8 | Stabilization: performance budgets, fuzz and soak tests, project trust, file formats | Done except splitting very large source files; hand tests of parts of it open |
| M9 | Quality gate QG-1 | Done: recorded as reached on 2026-11-16, with named limits ([gate report](docs/quality/QG-1-REPORT.md)); the project owner opened the AI-native phase on 2026-11-24 |
| M10 | Headless core and capability layer | In progress: the capability registry is Done ([SPEC-0361](docs/specifications/SPEC-0361-capability-registry.md)) |
| M11 | Hosting agents (MCP on the current revision, Agent Client Protocol) | Planned |
| M12–M15 | Several agents, project organisation, knowledge graph, agent intelligence | Planned; first specifications exist |
| M16 | Remote control of the local app from paired devices | In progress |
| M17 | Mobile apps for iOS and Android | In progress |
| M18 | Web IDE in the browser | Planned; its WebSocket endpoint is In progress |
| M19 | Harness MVP: Ferris IDEA as the place where developers and the AI of their choice build software together ([ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md)) | In progress: context packs and the task scheduler are Done |
| M20 | Project cockpit, tickets for people and agents, boards to choose from | In progress: the decision record is Done ([ADR-0034](docs/adr/0034-tickets-boards-and-project-cockpit.md)), a first slice of tickets is on main |

## The next twelve months, in order of priority

### 1. Finish the classical IDE (M3, M6, M7, M8)

All **In progress**:

- Look and feel: the remaining parts of the New UI themes, icons and metrics.
- Remote debugging: debug adapters on the host through the backend, remote attach (JVM, debugpy,
  lldb, Node) over forwarded ports, containers and pods as targets.
- Every host type: backend builds for Linux, macOS and Windows, transports over SSH, Docker and
  Kubernetes exec, WSL, and paired `ferris-idea serve --pair` for hosts without SSH.
- Working together on one project in a room owned by `ferris-idea serve`; the server half exists,
  the window part is open.
- UI driver and semantic tree: one accessibility tree for screen readers and automation, locators
  by role and name, MCP tools `ui_*` and `ferris-idea drive`.
- Accessibility: the project decided on 2026-11-26 to move to upstream GPUI to get a screen-reader
  tree ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)). Until then the window does not
  support screen readers.
- The open hand tests and the side-by-side comparisons of the rows that are not at stage 4.
- Code health: split the two source files of about 30,000 lines each that most changes touch.

### 2. Headless core and agent hosting (M10, M11)

**Planned** unless marked:

- Every MCP tool and window action behind the capability registry, coarse tools split into
  `domain.verb` capabilities with a transition period for the old names (**In progress**).
- `ferris-idea serve` as a headless service with workspaces, documents, sessions and an event
  stream ([ADR-0012](docs/adr/0012-headless-core-capability-api.md)); several workspaces per process.
- MCP on the current protocol revision (stateless, Streamable HTTP, tasks).
- Agents as subprocesses over the Agent Client Protocol (Claude Code and Codex through adapters,
  Gemini CLI natively), an adapter layer with each agent's capabilities and limits, and a hybrid
  mode in which an agent's changes are attributed and offered as a preview
  ([ADR-0013](docs/adr/0013-protocol-adapters.md)).
- A CLI by domain and verb, and an SDK crate.

### 3. The harness (M19)

**Planned** unless marked:

- Tool selection for agents: tool groups per task, tool search, unlocking step by step.
- Verification gates per project (format, build, inspections, affected tests) as deterministic
  code; a model cannot mark a gate as passed.
- Change sets as the unit of work: diff preview, apply per file or hunk, revert through the local
  history (**In progress**: model and MCP tools exist, the window view is missing,
  [SPEC-0340](docs/specifications/SPEC-0340-change-sets.md)).
- An agent host with a visible state per agent (working, waiting for approval, waiting for input,
  idle, done, failed, unknown), agents that can drive other agents under rights and budgets, a
  heartbeat that wakes stalled agents, memory layers, and an encrypted vault from which agents
  receive handles, never secret values.
- Local models (Ollama or llama.cpp), model choice per task, costs per key or subscription.
- A desktop sandbox for agent processes (macOS Seatbelt, Linux Landlock or containers) with
  outbound network blocked except an allow list.
- Session history with replay, stored locally, without telemetry.
- A benchmark of reproducible tasks with success rate, cost and duration per agent and model. Until
  it exists, the project makes no claim that its tools make agents better.

Done in this milestone: context packs `context_for`
([SPEC-0339](docs/specifications/SPEC-0339-context-packs.md)) and the task scheduler.

### 4. Several agents and project organisation (M12–M15, M20)

**Planned**:

- Identity, role, capability profile and right as separate models; structured agent messages and a
  decision log ([SPEC-0360](docs/specifications/SPEC-0360-identities-roles-messages.md)).
- A persistent task graph with deterministic state transitions
  ([SPEC-0359](docs/specifications/SPEC-0359-task-graph.md)).
- A worktree, runtime and test database per session; a merge queue that tests the merged state;
  budgets, rate limits and an emergency stop ([ADR-0014](docs/adr/0014-orchestration-principles.md)).
- Hierarchical teams with bounded delegation, cross-project tasks, a project knowledge graph with
  origin and trust, and an agent register with measured run times, success rates and costs.
- Tickets for people and agents, boards to choose from (Kanban, Scrum, Scrumban, Gantt, Lean,
  to-do lists), a project cockpit with build, delivery, flow and agent KPIs, optional sync with
  GitHub Issues, GitLab, Jira or Linear through their official APIs only, reports and export.

### 5. Remote, mobile, web (M16–M18)

Plan: [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md). Network rules for every path:
[ADR-0025](docs/adr/0025-network-security-for-remote-connections.md).

| Item | State |
|---|---|
| Remote projects over SSH with `ferris-idea serve` on the host | Experimental |
| Paired devices: pairing, rights per device, device log, revoke | In progress |
| Remote access to projects, runs, terminals and agent tasks from a paired device | Planned |
| Mobile apps: pair, browse, read and edit a file (simulator and emulator) | In progress |
| Mobile apps: debugging, terminal, tests, Git, agents; a local offline mode | Planned |
| WebSocket endpoint over TLS 1.3 in `ferris-idea serve` | In progress; never run in a real browser |
| GPUI in the browser (WebGPU with WebGL2 fallback) as a time-boxed spike, else a lean TypeScript client | In progress (spike) |
| Web client, workspaces from `devcontainer.json`, self-hosting | Planned |

## Platforms and distribution

| Item | State |
|---|---|
| macOS (Apple Silicon) desktop window | Works |
| Signed and notarized macOS download on GitHub releases | Works (since v1.0.0) |
| Linux desktop window: the window self-test passed once on a virtual X display | In progress |
| Linux release files (archives, AppImage, .deb) with build provenance from the public release workflow | In progress |
| Package managers: Homebrew cask, AUR, Flathub | In progress |
| Windows desktop window and Windows packages (Scoop, Chocolatey, winget) | Planned; there is no Windows build yet |
| Automatic updates | Planned |

## Not planned

- Loading the reference platform's JVM plugins. Plugins are WebAssembly modules.
- Trial periods, license checks or telemetry in the product ([ADR-0007](docs/adr/0007-no-restrictions.md)).
- An agent loop or a model of Ferris IDEA's own: the user brings the agent and the model.
- Rebuilding the reference's AI assistant. Its open-source MCP server plugin served as a template
  for the first tool groups, and its MCP database tools were observed
  ([PROVENANCE.md](docs/legal/PROVENANCE.md), OBS-0004).
- The design, icons and texts of the reference's proprietary parts.

## How this file is kept

It is rewritten from the internal tracking when a version is cut. If this file and the code
disagree, the code and [CHANGELOG.md](CHANGELOG.md) are right; please open an issue.
