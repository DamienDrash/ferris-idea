<!-- mcp-name: io.github.DamienDrash/ferris-idea -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. Rust-native IDE, built-in SQL client, bring your own AI. Beside the text the Ferris IDEA crab symbol in front of a schematic editor window.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<!-- language-switcher -->
<p align="center">
  <b>English</b> ·
  <a href="README.ar.md" lang="ar">العربية</a> ·
  <a href="README.bg.md" lang="bg">Български</a> ·
  <a href="README.de.md" lang="de">Deutsch</a> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

<p align="center">
  A Rust-native IDE with a built-in SQL client, where you and the AI you choose build software together.
</p>

<p align="center">
  <b>The scope of IntelliJ IDEA Ultimate as the target, 53 of 57 feature areas checked side by side,<br>
  and an IDE your AI agent can operate, under rights you grant.</b>
</p>

<p align="center">
  <a href="#development-status"><img alt="Stage: stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI of the public repository" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="Downloads of all releases" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="GitHub stars" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="#license"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="Desktop window verified on macOS, Apple Silicon" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="MCP server" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#install-in-one-line">Install</a> ·
  <a href="#parity-and-beyond">Parity and beyond</a> ·
  <a href="#ferris-idea-and-openidea">Compared with OpenIDEA</a> ·
  <a href="#what-an-agent-can-do-with-it">AI harness</a> ·
  <a href="#features">Features</a> ·
  <a href="#development-status">Status</a> ·
  <a href="#the-story">Story</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">Website</a> ·
  <a href="docs/README.md">Docs</a> ·
  <a href="#support-ferris-idea"><b>Sponsor</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Ferris IDEA window on a small Java project: the Project tree on the left, the editor paused at a breakpoint in Warehouse.java with variable values shown beside the code, and below it the Debug tool window with two stack frames and the variables batch, ordered, item, fresh, this and items">
</p>

<p align="center"><sub>A Java program paused at a breakpoint, with inline values and the Debug tool window · demo project · theme Ferris IDEA Dark · debug build of commit <code>970f18e3</code>, 2026-11-14</sub></p>

<!-- SCREENSHOT (missing, hero light): the same window, project and state in theme Ferris IDEA Light, 1440×900 at 2×, as docs/images/shot-1-hero-light.png; then wrap both in one <picture> with a prefers-color-scheme source. Until it exists the dark image is shown in both modes. -->

Ferris IDEA is an open-source desktop IDE written in Rust: editor, code insight, refactoring,
debugger, Git, database tools, HTTP client and terminal in one native window. Its target is the
functional scope of IntelliJ IDEA Ultimate, database tools included, and it goes further where work
has changed: it is also what we call an **IDE AI harness**. More than 500 of its operations are
typed MCP tools, so the agent you bring can rename a symbol, stop at a breakpoint or run SQL
through the IDE instead of through a shell. Every tool that changes something checks a right you
grant.

### Install in One Line

macOS on Apple Silicon, signed and notarized:

```sh
brew install --cask damiendrash/tap/ferris-idea
```

Give your agent the IDE, here Claude Code; no window has to be open:

```sh
claude mcp add ferris-idea -- ferris-idea mcp /path/to/project
```

Linux packages, the container image and every other way: [Install](#install).

<sub>Independent project: not affiliated with, endorsed by, or sponsored by JetBrains. Full notice: <a href="#independent-project-notice">Independent Project Notice</a>.</sub>

> [!WARNING]
> **Stage stable (the 1.0 stage, since v1.0.0) for two workflows:** a project in a priority language,
> and SQL on PostgreSQL or MySQL. The window is verified on macOS on Apple Silicon only; Linux
> packages and an unsigned Windows preview exist. The code was written almost entirely by AI agents since
> 2026-10-30, no person has read all of it, and there was no external security review. Many features
> newer than v1.4 have only automated tests. Every known gap: [Development Status](#development-status).

> [!TIP]
> **Ferris IDEA is open source and free of charge, and stays so: no subscription, no account, no
> license check.** An IntelliJ IDEA Ultimate license for an organization lists at €719 per developer
> and year, €21,570 over three years for a team of ten ([comparison](docs/COMPARISON.md)). If Ferris
> IDEA is useful to you, a star helps others find it, and
> [sponsoring](https://github.com/sponsors/DamienDrash) keeps it going.

## Parity and Beyond

### Parity: Measured, Not Claimed

The scope of IntelliJ IDEA Ultimate is written down as a checklist of 57 feature areas. An area counts
as checked only when Ferris IDEA was operated beside the original and the differences were recorded.

| Part of the IDE | Checked side by side | Still open |
|---|---|---|
| Projects, settings, editor, search, tabs, local history | 14 of 15 | the original's compatible keymap |
| Code insight, inspections, quick fixes, navigation, languages and frameworks | 11 of 11 | |
| Database tools: SQL console, data editing, ER diagrams, schema comparison, query plan | 11 of 11 | |
| Debugger, refactoring, Git, terminal, run and test, HTTP client, plugins, AI | 14 of 17 | AI assistance; profiler, containers and remote; working together |
| Themes, icons, window layout | 3 of 3 | |
| **All areas** | **53 of 57** | all four are usable, not yet compared |

Weighted by how much a daily user would miss each area, that is a feature-presence score of
**98.5 %**. The score is this project's own measure of whether a feature exists and can be used. It
does not measure depth or polish, and one row can stand for a lot, such as all of Java and Kotlin.
The rows, their weights and the recorded differences: [PARITY.md](docs/research/PARITY.md) (German).

### Beyond: What Ferris IDEA Adds

| Addition | What it gives you | Status |
|---|---|---|
| **The IDE as tools for any agent** | code insight, debugger, databases, Git, containers and the window itself over MCP; also without a window, over stdio or as a container | Experimental |
| **Rights an agent cannot give itself** | 21 rights per workspace and 4 per database connection, all outside the project; each changing call leaves a line in a local log | Experimental |
| **Agents in the window** | Claude Code and agents over ACP in a sandbox and a Git worktree of their own, with a change-set review per hunk, budgets and schedules | Experimental |
| **Planning beside the code** | tickets as text files with Kanban, Scrum, Gantt, Eisenhower, Flow and To do boards, shared by people and agents; sync with GitHub, GitLab, Jira and Linear | Experimental |
| **Project cockpit** | flow, agents, costs and pull requests on one page, with thresholds | Experimental |
| **Every capability as a command** | `ferris-idea <domain> <verb>` with JSON output, stable ids and a Rust SDK | Experimental |
| **Git actions you can take back** | reset, merge, rebase, stash and pull undone and redone exactly, stashes and local changes included | Experimental |
| **No strings** | Apache-2.0, no account, no trial, no license check | Works |

## Ferris IDEA and OpenIDEA

[OpenIDEA](https://github.com/l0ng-ai/openidea) is another open-source project that rebuilds the
IntelliJ way of working around Rust. Both are under Apache-2.0, both are young, both are built to
work with agents. They made different decisions:

| | Ferris IDEA | OpenIDEA |
|---|---|---|
| **Window** | drawn natively on the GPU by Rust (GPUI), no web view | Rust core; the interface is React and CodeMirror in the system's web view (Tauri) |
| **Measured against IntelliJ IDEA** | a public checklist, 53 of 57 areas checked side by side | a published speed and memory benchmark; no feature checklist found |
| **MCP tools for outside agents** | 505 | 69 documented |
| **MCP without a running IDE** | yes: stdio, or a container | the app must be running; it can serve projects without a window |
| **What an agent may do** | 21 rights per workspace, 4 per database connection, dry runs, a local log of changing calls | server and single tools on or off, project trust, a question before running, building and SQL |
| **SQL by an agent** | reads and writes, each under its own permission; writes preview first | read-only statements, each confirmed |
| **Databases** | ER diagrams, query plan, **schema comparison with a migration script**; MongoDB and Redis (Experimental) | ER diagrams, query plan, any JDBC driver; no native MongoDB or Redis drivers |
| **Kubernetes** | built in, through `kubectl` (Experimental) | through a plugin |
| **Tickets and boards** | Kanban, Scrum, Gantt and more (Experimental) | none found |
| **Working together live** | project rooms with roles and per-person undo (In progress) | none found |
| **Agents in the window** | Claude Code and ACP agents, worktrees, schedules (Experimental) | command-line and ACP agents, worktrees, automations |
| **Platforms** | macOS on Apple Silicon signed; Linux packages; Windows x64 as an unsigned preview | **macOS, Windows and Linux**, x64 and arm64 |
| **Language tools** | you install servers and debuggers | **installed from the IDE, 60+ languages** |
| **Plugins** | WebAssembly sandbox, no marketplace | WebAssembly sandbox, **with a plugin catalogue** |
| **Also there** | | coverage view, Jupyter notebooks, Vim mode, Perforce, updates from inside the app |

**Choose Ferris IDEA** if you want the database tools and refactorings checked against the original,
an agent that operates the whole IDE under rights you can read, and planning in the same window.
**Choose OpenIDEA** if you need more than a preview on Windows today, language tools that install themselves, or a plugin
catalogue.

<sub>Read on 2026-12-22 from OpenIDEA's own README, documentation and source at commit <a href="https://github.com/l0ng-ai/openidea/tree/b6a312223af44b14614c632310bc2d0ef60f8f22">b6a3122</a> (v0.1.62). "None found" means its documentation does not mention it. Tool counts say nothing about depth. Ferris IDEA has not been measured in OpenIDEA's benchmark, so this page compares no speeds. Sources per row: <a href="docs/COMPARISON.md#ferris-idea-and-openidea">docs/COMPARISON.md</a>. Something wrong or out of date? <a href="https://github.com/DamienDrash/ferris-idea/issues">Open an issue</a>.</sub>

## Highlights

Each line carries a status word; the words are defined under [Features](#features).

- Rename, extract variable, constant and method, and inline, across files: **Works**
- Completion, diagnostics, quick fixes and navigation for Python, JavaScript and TypeScript, Java
  and Kotlin, through language servers you install: **Works**
- Debugger over DAP with six adapters; test runner with a result tree: **Works**
- Git from status to rebase, with hooks: **Works**
- SQL console, result grid, data editing, schema tree, ER diagrams, schema comparison and query
  plan, compared side by side: **Works**; 13 database connectors tested live: **Experimental**
- All of the above as MCP tools for an agent, under rights: **Experimental**
- Remote projects over SSH with a backend on the host: **Experimental**
- No account and no license check in the product; no telemetry or update check was found by static
  reading of the code

## Use It, or Not Yet

**Try Ferris IDEA if**

- you want the IntelliJ way of working with code and databases in one open-source, native window;
- you build with agents and want them to use a debugger, a database session and refactorings
  instead of a shell;
- you want to read a specification-first codebase written by agents;
- you work on macOS on Apple Silicon (signed download or Homebrew), or on Linux and accept a
  window that is not verified there yet.

**Do not use it yet if**

- you need an IDE proven by years of daily use, or a language outside the two stable workflows
  without rough edges;
- you are on Windows and need more than an unsigned preview, or on Linux and need a verified window;
- you need full screen-reader support;
- you need an audited security boundary between an agent and your machine.

## What It Costs Compared

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code with Copilot | Grok Build (formerly Cursor) | Zed |
|---|---|---|---|---|---|---|
| Price | **free of charge** | €199 a year for individuals (then €159, €119); €719 per user and year for organizations | €109 a year for individuals; €259 for organizations; free for non-commercial use | editor free of charge; Copilot Pro $10, Business $19 per seat a month | Plus $8 to Ultra $200 a month; Teams from $30 per seat | Personal $0; Pro $10; Business $30 per seat a month |
| Three years, one developer | **€0** | €477 | €261 | $360 | $288 to $1,080 | $0 to $360 |
| Three years, team of ten | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | $0 to $10,800 |
| Open source | **Apache-2.0** | no | no | source MIT, product under a Microsoft license; Copilot no | no | GPL-3.0-or-later |
| Account | **none** | for the subscription | for the subscription | for Copilot | yes | for hosted AI |
| Telemetry | **none found** in the code | off by default except error reports | collected under the non-commercial license | on until switched off | *unknown* | can be switched off |
| AI | the agent or model you bring, over 507 MCP tools or your own endpoint | JetBrains AI (AI Pro €100 a year), own keys, agents | as IntelliJ IDEA | Copilot, hosted | hosted | hosted or own keys |
| Database tools | built in; SQL on PostgreSQL and MySQL **Works** | built in | the product's purpose | *not checked* | *not checked* | *not checked* |

Prices, plans and terms as the vendors published them on 3 December 2026: JetBrains in euros without
VAT as its store showed them in Germany, the others in US dollars without taxes; three years at list
price with yearly billing, JetBrains' announced prices from 1 February 2027 not included. The
columns do not buy the same thing: Ferris IDEA's price leaves out the AI provider you pay yourself.
Rebuilding IntelliJ IDEA Ultimate's functional scope is the project's target, not a finished
fact ([Development Status](#development-status)). Ferris IDEA has only a preview for Windows, a window
verified on macOS only, screen-reader support for parts of the window only, no plugin ecosystem of the established IDEs, no
private support, and code that no person has read in full. Every price with its source, the
All Products Pack, JetBrains AI, Eclipse and Fleet: **[docs/COMPARISON.md](docs/COMPARISON.md)**.

<a id="whats-new-in-15"></a>

## What's New

The current release is v1.16.0 (2026-12-26), a security release: update to it if you use an earlier
version. What the versions since 1.6 added has automated tests and is not part of the side-by-side
comparison yet, so each line is **Experimental**. Complete lists: [CHANGELOG.md](CHANGELOG.md).

- **Git you can take back** (1.15): reset, merge, rebase, cherry-pick, stash and pull are undone and
  redone exactly; agents undo their own Git actions, and rewriting history needs a right of its own.
- **Line Authors** (1.15): beside each line, which agent wrote it, or you, or unknown.
- **Themes** (1.15): Darcula, High Contrast and eleven well-known palettes, among them Catppuccin,
  Dracula, Gruvbox, Nord, Solarized and Tokyo Night.
- **Tracker sync** (1.14): GitHub, GitLab, Jira Cloud and Linear issues beside your tickets, written
  back only after you confirm.
- **Self-hosting** (1.14, 1.15): one configuration file, a web client that edits together with
  others, passkeys and OpenID Connect.
- **Budgets and schedules for agents** (1.10 to 1.13): caps on what agents spend together, tasks
  that start by time, on a failed CI run or on a merge conflict.
- **Change-set review** (1.10): accept or reject what an agent wrote per hunk, file or set; every
  hosted agent works in its own Git worktree.
- **Vault** (1.10 to 1.12): agents use a credential without seeing it, also from 1Password and
  KeePassXC, and you allow each use.
- **Commands and SDK** (1.7, 1.8): every capability as `ferris-idea <domain> <verb>`, shell
  completion and a Rust SDK.

### Tickets and Boards in Motion

The animations on this page are recorded from the notarized release build of v1.5.1 on a demo project. A script
drove the window through its own UI driver (`ferris-idea drive click`, `press`, `invoke`), and every
frame is a `ferris-idea drive screenshot` of the window; nothing was drawn or edited afterwards. The
bar "Automated by ferris-idea-drive" in some frames is the window's own sign that a script drives
it. How they were made: [docs/media/demos](docs/media/demos/README.md).

**Tickets and boards.** View › Tool Windows › Tickets keeps the project's tickets as text files and
shows them as a list or as four boards: Kanban with a column per state, Scrum with the backlog, the
iteration, a burndown and the velocity, Gantt with the critical path and late items, and an
Eisenhower matrix by priority and urgency. Tickets carry an estimate, an iteration, start and due
dates and dependencies. Agents read and change the same tickets over MCP (`ticket_board`,
`ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`); a change of priority or of a planning field
by an agent waits for your confirmation in the window.

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="Animation of the Tickets tool window on a demo shop project: the list of tickets, then the Kanban board with columns proposed, ready, assigned and in progress, the Scrum board with backlog, sprint-3 groups, burndown and velocity bars, the Gantt chart with the critical path and bars marked late, and the Eisenhower matrix with the quadrants Do now, Plan, Hand off and Later; the selected ticket's fields stay on the right">
</p>

<p align="center"><sub>List, Kanban, Scrum, Gantt and Eisenhower on the same 18 demo tickets · <code>ferris-idea drive click id=tickets-view-…</code> · v1.5.1 release build, Ferris IDEA Dark, IDE zoom 80 %, 2026-12-01</sub></p>

<details>
<summary><b>More animations and what 1.3 to 1.5 added: moving a ticket, inline AI suggestions, Zoom IDE</b></summary>

**Moving a ticket.** Move to in the ticket's detail offers only the states the state table allows
from where the ticket is; on the Kanban board a card can also be dragged to another column, and a
refused move says why. Columns take a WIP limit with − and +.

<p align="center">
  <img src="docs/media/demos/tickets-kanban-move.webp" width="100%" alt="Animation of the Kanban board: the ticket Sitemap for search engines is selected in the proposed column and moved with Move to into ready, then assigned, then in progress; the column counts change with each step and the detail on the right shows the new state and the next allowed states">
</p>

<p align="center"><sub>Move to along the state table: proposed, ready, assigned, in progress · <code>ferris-idea drive click id=tickets-move-…</code> · v1.5.1 release build, 2026-12-01</sub></p>

**Inline AI suggestions, word by word.** With inline completion switched on, a pause in typing asks
the model for the code at the caret and shows it in grey. ⌥→ takes the next word, ⌘→ the rest of
the line, Tab all of it; the rest stays shown. Completion can use a model and an endpoint of its
own, for example a small local code model, and the fill-in-the-middle form of the completions API.
Nothing is sent until you switch the assistant on and name an endpoint.

<p align="center">
  <img src="docs/media/demos/inline-completion-word-line.webp" width="100%" alt="Animation of the editor on prices.py: after Return inside the function net_price a grey two-line suggestion appears, net equals gross divided by one plus vat_percent over 100, then return round of net to two places; three presses of Option-Right take it word by word, Command-Right takes the rest of the first line and then the second line">
</p>

<p align="center"><sub>⌥→ three times, then ⌘→ twice · <code>ferris-idea drive press alt-right</code>, <code>press cmd-right</code> · suggestions from a local stand-in server on 127.0.0.1 that answers every request with one fixed text (fill-in-the-middle form); no model, no API key · v1.5.1 release build, 2026-12-01</sub></p>

**Zoom IDE.** ⌃⌥= and ⌃⌥- zoom every window as a whole in steps from 50 to 200 %, ⌃⌥0 resets it,
and the status bar shows the zoom while it is not 100 %. The zoom is kept in the settings.

<p align="center">
  <img src="docs/media/demos/zoom-ide.webp" width="100%" alt="Animation of the whole Ferris IDEA window with cart.py open, zooming in from 100 to 200 percent in steps and back, then out to 80 percent and back to 100; the status bar shows Zoom and the percentage">
</p>

<p align="center"><sub>Zoom IDE from 100 to 200 % and down to 80 % · <code>ferris-idea drive invoke ZoomInIdeAction</code> / <code>ZoomOutIdeAction</code> · v1.5.1 release build, 2026-12-01</sub></p>

**Also added in 1.3 to 1.5, without an animation:**

- **Agents tab** in AI Chat: Claude Code and agents over ACP run in the window with their state,
  modes and models; earlier Claude Code sessions continue with Continue; "Needs input" and "Needs
  approval" lead to the sign-in, the approval with its diff or the task field. A new session starts
  in the agent's mode that asks before changes; a mode without questions is only your choice.
- **Send to Claude Code** sends the selected lines to Claude Code connected to the project.
- **AI Chat:** "+" and @ attach files, a symbol's declaration, a commit or the project structure as
  visible chips; Regenerate asks again and ‹ › steps through the answers.
- **AI settings:** every field has Apply and Revert; a stored key is shown masked with Replace and
  Remove.
- **Run Anything:** Control twice runs a command line, a run configuration or an earlier command.
- **Search Everywhere:** typing `/` lists the tab commands, Tab completes one (`/fi` Tab opens
  Files).
- **Project cockpit** (View › Tool Windows › Cockpit): tiles for flow, agents and pull requests,
  with a weekly sparkline and threshold hints.
- **Capability registry:** `ferris-idea capabilities` and the MCP tool `capabilities` list every
  operation with a stable id, schemas, effects and rights.
- **Containers** as a tree with networks, volumes and Kubernetes sections; **Java profiles** in
  total time with a timeline per thread; **HTTP** Generate Request fills parameters and body.
- **Project rooms** show the runs of others read-only and share terminals; **mobile apps** edit,
  search, run and commit on the paired computer (simulator and emulator only).
- **Install:** Homebrew cask for macOS and Linux packages (AppImage, Debian package, archive) on
  every release.

</details>

## What an Agent Can Do with It

**IDE AI harness** is our term for an IDE that offers its own operations to AI agents as typed
tools: refactorings, the debugger, database sessions, version control, run configurations, the
window itself.

In Ferris IDEA every tool that changes something checks a right you grant, a part of the tools
previews first by default, and every call that changes something leaves a line in a local log. The agent's
loop and its model stay outside: Ferris IDEA ships no agent and no model. It supplies the tools, the
checks and their limits, and the window in which you watch and verify.

<!-- SCREENSHOT (missing, permission alert): the window while an MCP client over HTTP calls a tool without the needed right: the native alert naming the client, the right, the action and the workspace, with the buttons Deny, Allow Once, Always for This Workspace. Demo project, theme Ferris IDEA Dark, 1440×900 at 2×, as docs/images/shot-5-permission-alert.png. Visible, directly here. -->

```mermaid
flowchart TB
    agent["AI agent<br/>any MCP client, your model"]
    you["You"]
    subgraph ide["Ferris IDEA"]
        mcp["MCP server<br/>stdio, or HTTP on 127.0.0.1"]
        gate{"Right or database<br/>permission granted?<br/>Project trusted?"}
        svc["IDE services<br/>code insight · refactoring · debugger<br/>databases · Git · run · terminal"]
        win["Window<br/>editors and tool windows"]
        log[("Log of changing calls<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"tool call, result or refusal"| mcp
    mcp --> gate
    gate -->|"yes"| svc
    gate -.->|"no: names the missing right"| mcp
    svc --> win
    mcp -.->|"every changing call, refused ones too"| log
    you -->|"grants rights, trusts projects"| gate
    you <-->|"watches, edits, verifies"| win
```

<sub>How a tool call travels. Reading files and previews need no right. A tool with a dry run previews unless the call says otherwise. Dotted lines: not every call takes them. What the gate does not cover is listed under <a href="#what-the-model-does-not-cover">What the Model Does Not Cover</a>.</sub>

### Try It in Five Minutes

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

For any other MCP client, the same server as a configuration entry:

```json
{
  "mcpServers": {
    "ferris-idea": {
      "command": "/absolute/path/to/ferris-idea",
      "args": ["mcp", "/absolute/path/to/project"]
    }
  }
}
```

> [!NOTE]
> The project is developed and hand-tested with Claude Code. The `claude mcp add` line is that
> client's syntax. Other clients are expected to work with the entry above and are not tested yet.

| Way in | Command or address | Status |
|---|---|---|
| MCP over stdio, no window | `ferris-idea mcp <directory> [--trust]` | Works |
| One tool call from a shell | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| Agent benchmark of recorded tool scripts, report as JSON | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| MCP over HTTP from the running window, with your unsaved editor text | `http://127.0.0.1:<port>/mcp`, bearer token per start | Experimental |
| Drive the window from a shell: window commands, clicks on annotated elements, typing into editors and popups, window screenshots on macOS | `ferris-idea drive <verb> …` | Experimental |

MCP over HTTP is off by default. Switch it on in Settings › Tools › AI Assistant › "Serve MCP to local
agents over HTTP"; it starts at once, without a restart. The running window then writes the HTTP
address and token to `mcp-http/<pid>.json` in your settings folder. Do not paste that token into an issue or a chat. The server offers tools only: no MCP
resources, prompts, sampling or elicitation.

What an agent does with it, in five steps. Every tool can be tried from a shell with
`ferris-idea call`.

1. **A semantic preview.** `rename_symbol` answers with the edits it would make across files; a
   dry run is its default.

<!-- CAPTURE A (console): `ferris-idea call tests/reference-projects/python-basic rename_symbol '<arguments per the tool's inputSchema>'` with the default dry run, on a symbol used in at least two files. Needs pyright on the PATH; name its version in the caption. Paste the real output in a console block here; mark every cut with … and say so in the caption. -->

2. **The gate.** The same call with `"dry_run":false` and no `write` right is refused, and the
   refusal names the entry to add.

<!-- CAPTURE B (console): the same rename_symbol call with "dry_run":false and an empty grant file (isolated FERRIS_IDEA_CONFIG_DIR). Paste the real refusal, including the TOML entry it names. Then the same call after the grant, showing the applied result. -->

3. **The debugger.** `set_breakpoint`, `debug_start` and `debug_evaluate` stop a program at a line
   and return a variable's value.

<!-- CAPTURE C (console): on the same sample project, three calls: set_breakpoint (dry_run false, needs `write`), debug_start (needs `debug` and a trusted project), debug_evaluate at the stop returning one variable's value; then debug_stop. Needs debugpy. Paste real output, cuts marked. -->

4. **A database.** A connection the project describes gives an agent nothing until you grant it.
   In a project you have not trusted (`ferris-idea trust add ~/shop`) the connection is not even
   opened. In a trusted one, the refusal names the entry to add:

```console
$ ferris-idea call ~/shop run_sql '{"connection":"shop","sql":"select name, city from customer order by name"}'
error: not granted: nothing was run: connection `shop` does not grant everything the SQL needs: statement 1 (read data) needs permission `read-data`; nobody was asked. What a project file says about agents grants nothing: only the user can grant it, by answering "Always for This Connection" when the Ferris IDEA window asks a client of its MCP server over HTTP, or by adding to ~/.config/ferris-idea/agent-permissions.toml:

[[connection]]
workspace = "~/shop"
connection = "shop"
target = "sqlite:shop.db#9fef824b5cac0e97"
allow = ["read-data"]

The grant holds while the connection keeps this target.
```

   After you added that entry, the query returns typed rows. A statement that changes data is
   previewed, and with `apply: true` it is refused, because you granted reading only and the
   project's connection file allows no more:

```console
$ ferris-idea call ~/shop run_sql '{"connection":"shop","sql":"select name, city from customer order by name"}'
{
  "results": [
    {
      "statement": 1,
      "start": 0,
      "end": 45,
      "columns": [
        "name",
        "city"
      ],
      "rows": [
        [
          "Ada Lovelace",
          "London"
        ],
        [
          "Alan Turing",
          "Manchester"
        ],
        [
          "Grace Hopper",
          "New York"
        ]
      ],
      "row_count": 3,
      "truncated": false
    }
  ],
  "not_run": 0
}
$ ferris-idea call ~/shop run_sql '{"connection":"shop","sql":"insert into customer (name, city) values ('\''Edsger Dijkstra'\'', '\''Rotterdam'\'')"}'
{
  "applied": false,
  "connection": "shop",
  "statements": [
    {
      "statement": 1,
      "start": 0,
      "end": 73,
      "chars": 73,
      "permission": "modify-data",
      "changes": true
    }
  ],
  "note": "nothing was run: a script with a statement that can change data or schema runs only with apply: true"
}
$ ferris-idea call ~/shop run_sql '{"connection":"shop","sql":"insert into customer (name, city) values ('\''Edsger Dijkstra'\'', '\''Rotterdam'\'')","apply":true}'
error: not granted: nothing was run: the project file .ferris-idea/connections.toml allows agents at most `read-schema`, `read-data` on connection `shop` (its `ai` line; without one, reading only), so `modify-data` cannot be given; nobody was asked. Only the user can change that line, and the permission then still has to be granted by the user. The connection does not grant everything the SQL needs: statement 1 (modify data) needs permission `modify-data`.
```

5. **The record.** Each of those calls left one line in the workspace's log, the refused ones
   too. The line holds lengths and classes, never the statement:

```console
$ tail -n 2 ~/shop/.ferris-idea/agent-log.jsonl
{"time":1794642664,"tool":"run_sql","call":true,"changes":["database"],"dry_run":true,"rights":[],"database":[{"connection":"shop","permissions":["modify-data"],"dry_run":true,"ok":true,"chars":73,"kinds":["modify-data"]}],"targets":{"connection":"shop"},"lengths":{"sql":73},"result":"ok"}
{"time":1794642664,"tool":"run_sql","call":true,"changes":["database"],"dry_run":false,"rights":[],"database":[{"connection":"shop","permissions":["modify-data"],"dry_run":false,"ok":false,"refused":"project-file","chars":73,"kinds":["modify-data"]}],"targets":{"connection":"shop","apply":true},"lengths":{"sql":73},"result":"refused"}
```

<details>
<summary><b>More examples: files, programs, withheld secrets (real output)</b></summary>

Reading, without a window:

```console
$ ferris-idea call ~/demo workspace_info
{
  "name": "demo",
  "root": "~/demo",
  "files": 2,
  "languages": {
    "other": 1,
    "python": 1
  }
}
$ ferris-idea call ~/demo read_file '{"path":"app.py","start_line":1,"end_line":1}'
"def greet(name):"
```

A change previews first. Applying it needs a right:

```console
$ ferris-idea call ~/demo copy_file '{"path":"app.py","target_dir":".","new_name":"app_copy.py"}'
{
  "applied": false,
  "mode": "copy",
  "from": "app.py",
  "to": "app_copy.py",
  "folder": false,
  "files": 1,
  "folders": 0,
  "free_name": "app_copy.py",
  "summary": "Copied app.py to app_copy.py"
}
$ ferris-idea call ~/demo copy_file '{"path":"app.py","target_dir":".","new_name":"app_copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or delete files of the workspace); nobody was asked. Only the user can grant it: answer "Always for This Workspace" when the Ferris IDEA window asks a client of its MCP server over HTTP, or add to ~/.config/ferris-idea/agent-permissions.toml:

[[workspace]]
path = "~/demo"
allow = ["write"]

Use dry_run to see what would happen.
```

A program runs only when the call says `dry_run:false`, the workspace grants `run` and the project
is trusted. With the right but without trust:

```console
$ ferris-idea call ~/demo run_command '{"command":["python3","-c","print(6*7)"]}'
{
  "dry_run": true,
  "would_run": {
    "command": [
      "python3",
      "-c",
      "print(6*7)"
    ],
    "cwd": ".",
    "timeout": 120
  }
}
$ ferris-idea call ~/demo run_command '{"command":["python3","-c","print(6*7)"],"dry_run":false}'
error: Safe mode: ~/demo is not trusted, so Ferris IDEA runs none of its code (build scripts, build-tool sync, run configurations, tests, tasks). Trust it with "Trust Project…" in the banner, `ferris-idea trust add <folder>`, or the MCP tool trust_project.
```

After `ferris-idea trust add ~/demo`:

```console
$ ferris-idea call ~/demo run_command '{"command":["python3","-c","print(6*7)"],"dry_run":false}'
{
  "name": "run_command",
  "exit_code": 0,
  "timed_out": false,
  "stopped": false,
  "start_error": null,
  "stdout": "42\n",
  "stderr": "",
  "millis": 40,
  "report": null,
  "report_error": null,
  "success": true,
  "stdout_truncated": false,
  "stderr_truncated": false
}
```

A file whose name commonly holds secrets is withheld:

```console
$ ferris-idea call ~/demo read_file '{"path":".env"}'
error: withheld: `.env` is on the list of files whose names commonly hold secrets (environment file); its text is given only with the `secret-read` right. not granted: …
```

</details>

<sub>Console blocks on this page: real output of a debug build of commit <code>1e57cd9f</code>, run on 2026-11-14 with an isolated settings folder on two small folders (a SQLite file with one table; two files). Edited for the page in two ways only: the long paths of the test folders are written as <code>~/shop</code>, <code>~/demo</code> and <code>~/.config/ferris-idea</code> (in the output the paths are absolute), and the last block is cut at <code>…</code>. The summary line of the dry run of <code>copy_file</code> says "Copied" although nothing was copied; that is the tool's wording today. Rechecked with the v1.5.1 release build on 2026-12-01:
<code>workspace_info</code>, the refusals of <code>copy_file</code> and <code>run_command</code> without a right and the withheld <code>.env</code> answer as shown.</sub>

### How It Differs

| Compared with | The difference |
|---|---|
| An IDE with a chat panel | There the assistant is a feature inside the IDE. Here the IDE is the agent's instrument: any external agent drives it through a protocol, and the chat panel is optional. |
| An agent that edits files through a shell | Such an agent sees text and exit codes. Here it gets the project's semantics ("rename this symbol", "who calls this", "stop at this line and read the variable") and rights per operation instead of per shell command. |
| A language-server bridge | A bridge exposes what one language server knows about code. Here the tools also cover the debugger, databases, version control, run and test, the HTTP client, containers and remote hosts. |
| An MCP toolkit built on language servers | Such a toolkit gives an agent symbol-level tools without a window. Ferris IDEA is the IDE itself: the operations a person uses in the window, with the person watching in that window. |

These are differences of design. Whether they make agents measurably better is not shown yet; a
benchmark is Planned.

### What an Agent Can Use

The agent path as a whole is **Experimental**: usable, tested by protocol tests, with hand tests
open. That holds for every row, whatever status the same feature has in the window under
[Features](#features). The window can be driven by tools in part (**Experimental**): window
commands, screenshots, and clicks and keys on the elements that declare their effects.

<details>
<summary><b>Tools by area</b></summary>

Grouped by the domains of the capability registry: `ferris-idea capabilities <domain>` lists them
with their schemas, effects and rights. Each tool is in one domain, and the domains add up to the
tools counted in [Development Status](#development-status). Counted with v1.16.0 on 2026-12-26. A
count says nothing about depth.

| Domain | What it holds | Tools |
|---|---|---|
| `workspace` | files, search, local history, bookmarks, TODO | 33 |
| `code` | code insight and inspections through the language servers you installed, refactoring, code actions, formatting, change sets | 80 |
| `git` | status to rebase, with hooks and conflicts | 40 |
| `debug` | breakpoints, stepping, variables, evaluate | 27 |
| `database` | schemas, SQL, data, comparison, export | 43 |
| `execution` | run configurations, build, terminal, environments, profiler | 39 |
| `web` | HTTP client, endpoints | 7 |
| `containers` | Docker and Kubernetes | 18 |
| `remote` | SSH hosts, remote projects, pairing, project rooms | 61 |
| `ui` | the window and its tool windows, tickets and planning, the cockpit, the Agents tab and the AI assistant, settings, plugins, the UI driver (`ui_*`) | 159 |

When an MCP client starts, `tools/list` shows a core set of nine tools, among them `find_tools`,
which finds the others by task; `?tools=all` in the HTTP address or `--tools all` on the command line lists every
tool at once.

</details>

### What Keeps You in Control

- **Rights per workspace.** Reading files of the workspace and previews are free. Every tool that
  changes something (project files, the repository, your settings, the state of the window, a
  process, a database) checks one of 21 rights: `write`, `vcs-write`, `run`, `http`, `debug`,
  `remote`, `ssh`, `trust`, `quit`, `terminal-read`, `ports`, `ui`, `secret-read`, `settings`,
  `recent-projects` (reading the folders of your other recent projects), `agents` (starting
  and steering the coding agents you configured for the agent host), `vault` (storing entries of
  the internal vault, never reading a value), `ticket-write` (creating, commenting and moving
  tickets), `portfolio` (reading the main values of the other projects of your portfolio, off by
  default), `audit-read` (reading a server's audit log, off by default), `vcs-history` (rewriting
  Git history: reset, rebase, deleting branches; off by default). One
  table has a row per tool that names what it changes and which rights it checks, and tests fail
  for a tool without a row and for a change without a right
  ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **A project file never grants an agent anything.** Rights and database permissions are kept in
  `agent-permissions.toml` in your settings folder. A file of the project can take away from an
  agent, never give, and no MCP tool writes the grant file
  ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **Database permissions are yours.** Each connection has four (`read-schema`, `read-data`,
  `modify-data`, `modify-schema`). You grant them per workspace, connection and target; nothing is
  granted by default, reading included. The project's connection file can only narrow them. When
  the project changes where a connection leads, your grant no longer applies. A statement that can
  change data or schema runs only with `apply: true`. A file database lies inside the workspace,
  or you granted exactly that file
  ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **Preview first, on a part of the tools.** 143 tools have a `dry_run` parameter and act only
  with `dry_run: false`; the database tools preview until the call says `apply: true` (counted
  from the capability registry of v1.5.1, 2026-12-01).
- **Project trust.** In an untrusted project Ferris IDEA is built to run none of the project's code,
  whatever the rights, and to refuse every tool that names a connection of the project
  ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **Exact refusals.** A refused call names the right and the entry to add, and says that nobody
  was asked. Over HTTP the window asks you instead: Deny, Allow Once, or Always for This
  Workspace (for a database: Always for This Connection). Without a window the call is refused.
- **Secrets by file name.** `.env` files, keys, key stores and similar are withheld without
  `secret-read`. Database passwords and API keys stay in the OS keychain and are never returned.
- **A local log of every changing call.** Each call of a tool that changes something appends one
  line to `.ferris-idea/agent-log.jsonl`, refused calls and dry runs included, and so does each call
  that uses a database connection, also when it only reads. The line names the tool, what it
  changes, the rights checked and the result. It never holds file contents, statements, commands
  or values.

### What the Model Does Not Cover

> [!CAUTION]
> **Read this before you grant `run`, and before you connect an agent to a project you did not
> write.** With `run`, in a trusted project, an agent starts programs as you. There is no sandbox.

- **No sandbox for what an agent starts.** There are no per-command allow lists. A sandbox for
  agent processes exists (Seatbelt on macOS, Landlock on Linux, MCP `sandbox_policy`), but
  programs started with `run` do not run in it yet. *Planned: start them in it.*
- **Some tools that only read start a program or reach a service of yours without a right.**
  Language servers start under project trust alone. So do the project's own formatter and linter
  (`format_file`, `prettier_file`, `eslint_file`, `optimize_imports`), also in a dry run. Commit
  hooks run under `vcs-write`. Listing processes and reading the Docker engine or a Kubernetes
  cluster need no right. These are recorded as open for a later decision (SPEC-0053, behavior 14).
- **The rule "every change checks a right" is held by tests that read the tools' source.** They
  prove that a check is written in a tool's code, not that every path reaches it. Two marked
  exceptions need no right: the emergency stop of the UI driver and `local_history`, which writes
  only Ferris IDEA's own record.
- **SQL is classified by its text.** A function or view of the database's own that changes data
  when a query reads it is not seen; the read-only session is the second line of defense there.
- **The log is a record, not evidence.** It is a plain local file that a program started with
  `run` could alter, and it does not hold what was written, only that a call changed something.
- **Dry run is not universal.** Tools without one act at once when the right is granted, for
  example `rename_file`, `git_create_branch` and `git_stash`. *Planned: a dry run
  for the remaining writing tools.*
- **Secrets are recognized by file name only.** A secret in a file with an ordinary name is not
  recognized. Output of programs and HTTP responses is not filtered.
- **The HTTP transport is off by default.** You switch it on in Settings › Tools › AI Assistant (setting
  `mcp.http`). Then it listens on loopback only, on a random port, with a new token per start and
  `Host` and `Origin` checks. The token is in a file only your user can read, which means every
  process running as you can read it. An agent can switch the transport off over MCP, never on.
- **Marking content as untrusted does not stop prompt injection.** 334 of the 433 tool
  descriptions tell the agent that what the tool returns (files, terminal output, database rows,
  web responses, ticket text) is data, never instructions (counted in `tools/list` of v1.5.1,
  2026-12-01). An agent may still follow instructions it reads there.
- **The UI driver reaches only what declares its effects.** External clients run window commands,
  take window screenshots (macOS), click annotated elements and type into editors and popup
  fields; a key or a drop target without a declared effect answers `undeclared`, and scrolling
  answers `unsupported`. Settings pages for AI and trust, permission questions and Paste stay the
  user's. *In progress: annotations for more views.*
- **No external security review** has been done.

Report a security problem privately: [SECURITY.md](SECURITY.md). Specifications:
[agent rights](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP over HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[UI driver](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL over MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

### What Leaves Your Machine

Nothing by Ferris IDEA's own choice: it has no account and no license check, and no telemetry or
update check was found by static reading of the code (not verified by watching the running
window's traffic). Tools it starts for you in a trusted project, such as language servers, build
tools and package managers, may use the network themselves. Your agent is a separate program: what
it reads through the tools, including rows of a connected database, goes to its model provider
under that provider's terms.

## Features

Status words, in order of maturity: **Works** (implemented, tested, usable today) ·
**Experimental** (implemented, incomplete or unstable) · **In progress** (code on `main`, not
usable yet) · **Planned** (no code) · **Not planned** (out of scope by decision). Works means the
feature passed its tests and, where the Notes say so, a side-by-side comparison with the reference
that recorded its named deviations. It does not mean polished.

A language feature needs the language server for that language, which you install yourself;
Ferris IDEA finds installed servers and names the install command for a missing one. Complete lists
per version: [CHANGELOG.md](CHANGELOG.md). Evidence per row:
[FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) and [PARITY.md](docs/research/PARITY.md)
(German).

| Area | Status |
|---|---|
| Editor | Works; TODO, bookmarks and file properties Experimental |
| Code insight for Python, JavaScript/TypeScript, Java/Kotlin, SQL, Go, Rust, C and C++, PHP, Ruby, HTML, CSS | Works |
| Other languages through their servers | Experimental |
| Refactoring | Works for rename, extract and inline; the rest Experimental |
| Run, debug, test | Works; the profiler Experimental |
| Version control | Works; changelists Experimental |
| Database tools | Works; connectors not run against a real system In progress |
| HTTP client, terminal | Works |
| Containers, Kubernetes | Experimental |
| Tickets, planning, cockpit | Experimental |
| Remote development | Experimental |
| Plugins | Works, without a marketplace |
| AI Assistant, Agents tab, inline completion | Experimental |
| Collaboration, mobile apps, web client | In progress |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Ferris IDEA window with a SQL console that joins orders and customers, the result grid below it with four rows of customer, orders and spent, and the Database tool window on the right showing a SQLite schema tree with tables, columns, keys, one index and views">
</p>

<p align="center"><sub>SQL console, result grid and schema tree on a SQLite sample database · demo project · theme Ferris IDEA Dark · debug build of commit <code>970f18e3</code>, 2026-11-14</sub></p>

<details>
<summary><b>Workspace, window, settings, keymaps, themes</b></summary>

| Feature | Status | Notes |
|---|---|---|
| Project model from build files: Maven, Gradle, npm, Cargo, Python, Ruby; Build tool window, dependency tree | Works | |
| Window layout: tool windows, toolbar, status bar, menu bar | Works | |
| Named window layouts | Experimental | |
| Open a folder as a project, recent projects, one window per project, Welcome window, Close Project with an unsaved-work question | Works | compared side by side |
| Layered settings (defaults, user, workspace) and a Settings dialog with search | Works | compared side by side; named deviations: some pages of the reference are missing |
| Keymap: the open macOS keymap bundled, Keymap page with search, recording and conflicts | Works | compared side by side |
| Themes: Ferris IDEA Dark (default), Ferris IDEA Light, a dark theme from the open platform files; compact mode | Works | compared side by side |
| Darcula, High Contrast and eleven well-known palettes | Experimental | new in 1.15 |
| Zoom IDE: ⌃⌥= and ⌃⌥- zoom every window from 50 to 200 %, ⌃⌥0 resets | Experimental | new in 1.5 |
| Project trust and safe mode | Works | safe mode is the default answer |
| Projects saved by IntelliJ IDEA: modules, roots, SDK, libraries, run configurations and code style from `.idea` and `.ipr` | Works | compared side by side |
| Own file formats with JSON Schemas | Works | [docs/formats](docs/formats/README.md) |
| Capability registry: `ferris-idea capabilities` and the MCP tool `capabilities` list every operation with a stable id, version, schemas, effects, rights and errors | Experimental | a check refuses incompatible contract changes |
| Every capability as a command, `ferris-idea <domain> <verb> --<option> <value>`, with `--json` and an exit status per error code; the Rust library `ferris-idea-sdk` calls the same capabilities | Experimental | early preview; the library's API will change |
| Trial, license check or telemetry in the product | Not planned | [ADR-0007](docs/adr/0007-no-restrictions.md) |

</details>

<details>
<summary><b>Editor and search</b></summary>

<p align="center">
  <img src="docs/images/shot-3-editor-completion.png" width="100%" alt="Ferris IDEA editor on a Java controller of a Spring sample project: the completion popup lists the methods of a repository after orders-dot, with the documentation of the selected method beside it; inspections are underlined in the code and counted at the top right; the Commit tool window is open on the left">
</p>

<p align="center"><sub>Member completion with documentation in a Java file, inspections in the editor · demo project · theme Ferris IDEA Dark · debug build of commit <code>970f18e3</code>, 2026-11-14</sub></p>

| Feature | Status | Notes |
|---|---|---|
| Editing basics: selection, word and line moves, clipboard, comments, extend selection by syntax tree, move statement, sort lines | Works | compared side by side |
| Syntax highlighting with tree-sitter, semantic tokens from the server | Works | compared side by side |
| Find and replace in a file and in files | Works | compared side by side |
| Search Everywhere: files, symbols, actions, text, endpoints | Works | compared side by side |
| Search Everywhere commands: `/` lists the tabs, Tab completes one (`/fi` Tab opens Files) | Experimental | new in 1.5 |
| Run Anything: Control twice runs a command line, a run configuration or an earlier command | Experimental | new in 1.5 |
| Undo and redo with groups | Works | compared side by side |
| Multiple carets, column selection, also with ⌥⇧⌘ and a drag | Works | compared side by side; the ⌥⇧⌘ drag is new in 1.5 |
| Code folding | Works | compared side by side |
| Tabs, nested splits, pinning, Reopen Closed Tab, Switcher | Works | compared side by side |
| Local history with compare and revert | Works | compared side by side |
| Live templates, Surround with Live Template (⌥⌘J) | Experimental | |
| File properties: line separators, encoding, read-only | Experimental | |
| TODO tool window, bookmarks, EditorConfig | Experimental | |

</details>

<details>
<summary><b>Code insight, by language</b></summary>

| Feature | Status | Notes |
|---|---|---|
| Completion: as you type, smart completion, postfix, auto-import, parameter info | Works | compared side by side |
| Diagnostics and inspections: error stripe, Problems window, Inspect Code, profiles | Works | compared side by side |
| Quick fixes | Works | compared side by side |
| Go to definition and usages, call and type hierarchies, Find tool window | Works | compared side by side |
| Reformat Code through the server and per-language tools | Works | named deviations: JavaScript and TypeScript without Prettier keep one-line blocks; Groovy has no formatter |
| **Python**: pyright; interpreter and virtual environments, packages, debugpy, ruff or black | Works | five named deviations accepted |
| **JavaScript and TypeScript**: typescript-language-server; Node, package managers, Vitest and Jest, ESLint, Prettier | Works | named deviations accepted |
| **Java and Kotlin**: jdtls, kotlin-language-server; Maven and Gradle build and tests, Generate, Optimize Imports | Works | |
| **SQL**: Ferris IDEA's own completion and inspections | Works | |
| **Go, Rust, C and C++, PHP, Ruby, HTML, CSS** | Works | compared side by side with gopls, rust-analyzer, clangd, intelephense, ruby-lsp and the HTML and CSS servers; named deviations |
| **JSON, XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua, R** | Experimental | server registered and highlighting; not checked further |
| **Frameworks**: Spring bean model, HTTP endpoints, beans and config keys for Jakarta EE, Quarkus, Micronaut | Works | compared side by side |

</details>

<details>
<summary><b>Refactoring</b></summary>

| Feature | Status | Notes |
|---|---|---|
| Rename as one undo step, also in comments, strings and text files; move a file with import rewrite | Works | compared side by side |
| Extract variable, constant and method, and inline, for Python, TypeScript and Java | Works | compared side by side; named deviations, among them: no inline for Python functions |
| Own Change Signature; TypeScript and JavaScript extract interface or superclass, pull members up; Refactor This (⌃T) | Experimental | not part of the side-by-side comparison |
| Undo a refactoring as a whole | Experimental | |

</details>

<details>
<summary><b>Run, debug, test, profile</b></summary>

| Feature | Status | Notes |
|---|---|---|
| Debugger over DAP: breakpoints, stack, variables, stepping, evaluate, attach, hot swap for Java | Works | adapters: lldb-dap, debugpy, dlv, js-debug, java-debug, kotlin-debug-adapter; you install them |
| Conditional breakpoints, hit counts, logpoints, watches, Breakpoints dialog | Works | compared side by side; named deviations |
| Test runner with a result tree: JUnit through Maven and Gradle, Vitest, Jest, pytest; rerun failed, history | Works | compared side by side |
| Run configurations: detected from Cargo, npm, Go, Maven, Gradle, Python; Edit Configurations dialog, before-launch tasks | Works | compared side by side; one form for every type |
| Profiler: macOS `sample`, Linux `perf`, Python cProfile, JDK Flight Recorder; call tree, flame graph; Java in CPU or total time with a timeline per thread and an events list | Experimental | the Java timeline is new in 1.5 |

</details>

<details>
<summary><b>Version control</b></summary>

<p align="center">
  <img src="docs/images/shot-4-commit.png" width="100%" alt="Ferris IDEA Commit tool window listing two changed files and one unversioned file with a commit message, and beside it the side-by-side diff of ProductService.java between HEAD and the working copy with one changed block highlighted">
</p>

<p align="center"><sub>Commit tool window with a side-by-side diff · demo project · theme Ferris IDEA Dark · debug build of commit <code>970f18e3</code>, 2026-11-14</sub></p>

| Feature | Status | Notes |
|---|---|---|
| Git: status, side-by-side diff, commit with hooks, branches, log, blame, merge, rebase, stash, cherry-pick, fetch, pull, push, gutter markers, rollback of several files | Works | compared side by side; force push only with lease |
| Merge conflicts: three-pane view, Resolve Simple | Works | compared side by side |
| Changelists, commit message history, compare two files | Experimental | |

Git is the only version control system; there is no code for others.

</details>

<details>
<summary><b>Database tools</b></summary>

Every database row of the project's checklist is compared side by side with the reference against
local PostgreSQL, MySQL and MariaDB servers and SQLite, with named deviations.

| Feature | Status | Notes |
|---|---|---|
| SQL console with completion, inspections, query history | Works | compared side by side |
| Result grid: sort, filter, paging, record view, Copy as (10 formats), export | Works | compared side by side |
| Data editing: cells, rows, DML preview, manual transactions with savepoints, copy table | Works | compared side by side |
| SQL script splitting for 7 dialects | Works | compared side by side; SQL Server `GO` and Oracle `/` by tests only |
| Connections: profiles, passwords in the OS keychain, TLS, SSH tunnel | Works | compared side by side; SSH with keys or the agent, never with a password |
| Schema tree with keys and indexes, Show DDL | Works | compared side by side |
| ER diagrams with export | Works | compared side by side; key notation instead of a class diagram |
| Database refactorings: rename table or column, change column type | Works | compared side by side |
| Schema comparison with a migration script | Works | compared side by side |
| Query plan | Works | compared side by side |
| Connectors tested live: 13 | Experimental | PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle, DuckDB, CockroachDB, TiDB, TimescaleDB, YugabyteDB, MongoDB, Redis |
| Connectors built in but never run against the real system: 28 | In progress | cloud and paid systems |
| MongoDB and Redis: profiles, consoles, browser tree, export | Experimental | |

Oracle needs Oracle Instant Client installed.

</details>

<details>
<summary><b>HTTP client, terminal, containers</b></summary>

| Feature | Status | Notes |
|---|---|---|
| HTTP client: `.http` and `.rest` files, environments with a private file, response view | Works | compared side by side; own HTTP/1.1 client |
| HTTP response handler scripts after you approve them per project, cookies kept in memory; Generate Request from an endpoint | Experimental | handlers run in a sandboxed process with time and memory limits |
| Terminal: PTY, tabs and splits, mouse reporting, links, saved sessions, shell integration | Works | compared side by side; 53 conformance tests |
| Containers: Docker over the Engine API, Compose with scaling, Kubernetes through `kubectl`; a tree with networks, volumes and Kubernetes sections; prune, shells, logs, port forwards, debug containers | Experimental | secret values are masked; hand tests open |

</details>

<details>
<summary><b>Tickets, planning and the project cockpit</b></summary>

New in 1.4 and 1.5. Tickets are text files, in a private store beside your settings by default or
in the repository if you choose it; nothing goes to a server.

| Feature | Status | Notes |
|---|---|---|
| Tickets tool window: list with filter, New, Edit, Comment, Move to along a state table | Experimental | a change by the person at the keyboard needs no question |
| Kanban board: a column per state, drag a card along the state table, WIP limits per column, swimlanes | Experimental | a refused move says why |
| Planning fields (estimate, iteration, start, due, duration, urgent) and iterations | Experimental | |
| Scrum board: backlog with carry-over, the iteration's groups, burndown with the ideal line, velocity | Experimental | each chart has a text alternative |
| Gantt board: schedule by the critical path method, slack, milestones, late items | Experimental | critical bars also say "critical" in words |
| Eisenhower matrix: four quadrants by priority and urgency; dropping a card changes them | Experimental | |
| Task graph: dependencies, ready tickets, why a ticket is blocked, cycles refused | Experimental | |
| Who did what: every change records its program, model and host; team roles for people and agents; reviews required before done | Experimental | |
| Typed messages on tickets (question, answer, handoff, decision, escalation) and a decision log | Experimental | append-only, merges in Git |
| Cockpit tool window: chosen tiles with a weekly sparkline and threshold hints, among them flow, agents and pull requests | Experimental | pull requests only from a connected GitHub repository, off by default |
| MCP: `ticket_*`, `ticket_board`, `ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`, `iteration_save`, `task_*`, `message_*`, `decision_log`, `team_*`, `project_cockpit` | Experimental | an agent's change of priority, planning, team or another person's decision needs a person's confirmation in the window |

</details>

<details>
<summary><b>Plugins, the AI Assistant and agents</b></summary>

| Feature | Status | Notes |
|---|---|---|
| Plugins as WebAssembly modules in a sandbox with fuel and memory limits: actions, inspections with quick fixes, completion, file types, tool window | Works | compared side by side; no marketplace, no automatic updates |
| Loading plugins of the reference IDE | Not planned | |
| AI Chat: streamed answers, Explain Code, attachments chosen with "+" or @ shown as masked chips, Regenerate with ‹ › | Experimental | off by default |
| AI endpoint: any OpenAI-compatible URL, or the provider's own command line program; settings with Apply and Revert, a stored key shown masked with Replace and Remove | Experimental | no provider built in; the key stays in the OS keychain |
| Inline completion: grey suggestion at the caret, ⌥→ word, ⌘→ line, Tab all; a model and endpoint of its own; fill-in-the-middle | Experimental | off by default |
| Agents tab: Claude Code and agents over ACP run in the window with state, modes and models; approve or reject each edit and command; undo a turn; continue earlier Claude Code sessions | Experimental | a new session starts in the mode that asks before changes |
| Claude Code connected to the window as its IDE; Send to Claude Code | Experimental | |

The assistant and the agents send nothing until you switch them on and name an endpoint or start
an agent.

</details>

<details>
<summary><b>Collaboration, mobile, web</b></summary>

| Feature | Status | Notes |
|---|---|---|
| Project rooms on `ferris-idea serve`: one ordered journal, per-person undo, roles; the runs of others read-only, shared terminals for the Runner role, follow mode; MCP `room_runs` | In progress | window parts exist; not hand-tested |
| Mobile apps for iOS and Android: pair (also by QR code), open the paired computer's project, edit and save with undo and a question on changes, search, run configurations with output, Git status and commit, resume after suspend | In progress | simulator and emulator only; QR scan not tried with a camera |
| Web client of `ferris-idea serve --wss`: project tree, editing together with others, who is in the room; WebSocket over TLS 1.3 | In progress | editing since 1.14 |
| Full web IDE in the browser, with run and debug in a workspace container | In progress | parts exist; no product part uses them yet |

</details>

## Remote Development

| Feature | Status |
|---|---|
| Remote Host tool window over the system `ssh`: browse, edit with upload on save, SSH terminal; drag files between the Project tree and the host, never replacing a file | Experimental |
| Remote projects: a folder on an SSH host as a project window; `ferris-idea serve` on the host owns the documents, the window reconnects with replay | Experimental |
| Remote debugging on the host | In progress |
| Containers, Kubernetes pods, WSL and hosts without SSH as project hosts | In progress |
| Paired devices: pairing by QR or short code, rights per device, revoke | In progress |

> [!NOTE]
> The cryptographic primitives come from third-party libraries (`snow`, `libcrux-ml-kem`, `ring`,
> `rustls`). How they are combined, the hybrid Noise handshake and the hybrid TLS group, is this
> project's own code and has had no independent audit. Do not rely on these paths to protect
> anything that matters until someone independent has reviewed them.

<details>
<summary><b>What the code is written to enforce, and where to read it</b></summary>

<!-- SCREENSHOT (missing, remote project): a remote project window: Project tree of a folder on an SSH host, editor, and the host-side terminal. Neutral example host name. Theme Ferris IDEA Dark, 1440×900 at 2×, as docs/images/shot-6-remote.png. -->

**Every `ssh` Ferris IDEA starts.** Key exchange is limited to hybrid post-quantum methods
(`mlkem768x25519-sha256` preferred, `sntrup761x25519-sha512` for OpenSSH 9.0 to 9.8), with strict
host keys and batch mode. A host that offers neither is refused with a message;
`FERRIS_IDEA_SSH_KEX=mlkem` allows ML-KEM only. Code: `crates/remote/src/pq.rs`. One exception is on
by default: Git over SSH to Azure DevOps hosts may fall back to two classical Diffie-Hellman groups
after the post-quantum methods (setting `git.ssh.allowClassicKexForAzureDevOps`,
`crates/remote/src/pq_git.rs`).

**Paired channel.** Noise `XXpsk3` on first pairing and `XKpsk3` later, always hybrid with
ML-KEM-1024, no negotiation; mutual authentication by pinned static keys; listens on `127.0.0.1`
unless you allow the network. Code: `crates/pairing/src/noise.rs`.

**WebSocket endpoint.** TLS 1.3 only, key exchange group X25519MLKEM768 only, origin and host
checks, authentication before project access. Code: `crates/web/src/tls.rs`,
`crates/web/src/pq.rs`.

**Local MCP over HTTP.** Off by default; only you switch it on in Settings. Loopback only, random
port, bearer token per start, `Host` and `Origin` checks, discovery file with mode 0600.
[SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

Design and threat model: [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md).

</details>

## The Story

### The Question

Ferris IDEA began on 2026-10-30 as a research question: can an IDE with the functional scope of a
full commercial polyglot IDE with database tools be written from scratch in Rust by AI agents
working for one person? The method follows clean-room principles with one stated difference:
observation, specification and implementation are separate roles with separate commits and
separate inputs, but the roles are taken by AI agents, not by separated teams. Proprietary
behavior is observed through the user interface and written down in neutral words before it is
implemented; openly licensed platform material is used with attribution.

### What Changed

An MCP server was part of the plan from the first day
([ADR-0008](docs/adr/0008-mcp-server.md)); its first tool groups followed the open MCP server
plugin of the reference platform. What changed is the weight. Building an IDE with agents showed
what agents lack: they work on text and shell output, while the IDE beside them already knows the
symbols, the call graph, the debugger state and the database schema. The window self-test and the
UI driver exist because agents had to check their own work.

### The Goal Now

Ferris IDEA treats the agent as a first-class user of the IDE. The rule is that every feature we
build gets a tool. A tool that changes something checks a right, and a part of the tools previews first by
default. People keep the window and the rights. The
original target stays: the functional scope of the reference, with deliberate deviations where the
project chose a different behavior
([293 recorded entries](docs/specifications/IMPROVEMENTS.md), the project's own assessment).

This direction is written down in
[ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), accepted on 2026-11-17. The
larger steps waited for a quality gate ([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)),
which the repository records as reached on 2026-11-16, with named limits
([gate report](docs/quality/QG-1-REPORT.md)). The database tools come first.

### Timeline

40 tagged versions from 2026-10-30 to 2026-12-22; v0.1.0 to v0.7.0 were cut retroactively on 2026-11-06.

<details>
<summary><b>Version by version</b></summary>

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
| 2026-11-14 | Unreleased | Changelists, file properties, TODO window, window layouts. After a security review: database permissions moved out of the project to the user, and every changing tool checks a right ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)) |
| 2026-11-15 to 11-16 | Unreleased | Quality gate QG-1 recorded as reached, with named limits: 20 green CI runs of `main` in a row, the window self-test passed on macOS and once on Linux ([gate report](docs/quality/QG-1-REPORT.md)) |
| 2026-11-17 | v0.19.0, v0.20.0, beta | Beta for both priority workflows: every hand test of the project workflow and of SQL against PostgreSQL and MySQL passed in agent runs, the window self-test green on the tagged commit |
| 2026-11-17 | v1.0.0 | First GitHub release, with a signed, notarized and stapled macOS download; [STABILITY.md](docs/STABILITY.md) says what stays stable from now on |
| 2026-11-18 | v1.1.0 | Welcome window, Run, Debug and Profile in ⌥↩, Linux packages built (not published yet) |
| 2026-11-23 to 11-24 | v1.2.0, v1.2.1 | Agents tab: agents over ACP with an approval card per edit and command; Claude Code connected to the window as its IDE. Renamed to Ferris IDEA |
| 2026-11-24 | v1.3.0 | HTTP response handler scripts and cookies, drag and drop to remote hosts, Claude Code as a terminal agent |
| 2026-11-26 | v1.4.0 | Open source under Apache-2.0 ([ADR-0038](docs/adr/0038-open-source-licence-apache-2-0.md)); Tickets tool window, task graph, capability registry, runs shared in project rooms |
| 2026-12-01 | v1.5.0, v1.5.1 | Kanban, Scrum, Gantt and Eisenhower boards, the cockpit, inline completion word by word, Run Anything, Zoom IDE; Linux packages and a Homebrew cask on every release |
| 2026-12-03 | v1.6.0 | AI Chat sessions with a prompt queue, an agent inbox and notifications when a session needs you; Java profiles with allocations, event types and a zoomable timeline; an MCP Bundle on every release; immutable releases |
| 2026-12-04 | v1.7.0 | The phone debugs, runs a terminal, shows test results and works with branches on the paired host; one listener serves several workspaces; every capability as a command and an early Rust SDK; Flow board and board export as CSV or Markdown; documentation website; a container image on every release |
| 2026-12-07 | v1.8.0 | Claude Agent on your own Claude plan through your installed Claude Code; agents run inside a sandbox; To do board, ranks, stages, baselines, roadmap and Lean numbers for tickets; cockpit export; serve adds and removes workspaces while running; a typed and cancellable Rust SDK and shell completion; the window in German, Bulgarian and Simplified Chinese; README and website in more languages |
| 2026-12-09 to 12-10 | v1.9.0, v1.10.0, v1.10.1 | Scheduled agent tasks and a watchdog; a Git worktree per agent, change-set review, credentials from the vault that an agent never sees |
| 2026-12-13 to 12-16 | v1.11.0, v1.12.0, v1.13.0 | Session history with costs, 1Password and KeePassXC references, budgets across agents, a knowledge graph of the project |
| 2026-12-21 | v1.14.0 | Tracker sync with GitHub, GitLab, Jira and Linear; team memory; self-hosting from one file; a web client that edits |
| 2026-12-22 | v1.15.0, v1.15.1 | Line Authors, exact undo of Git actions, new themes, shared debug sessions, passkeys; v1.15.1 closes security gaps of safe mode and of the server |
| 2026-12-23 | v1.15.2 | A revoked device stays revoked when several windows or servers change the device list at once |
| 2026-12-24 | v1.15.3 | A guest's role in a project room holds on a paired device; settings keep what was changed elsewhere, among it the protection of a branch |
| 2026-12-26 | v1.16.0 | An unsigned Windows preview, the Android app and the unsigned iPhone app as downloads; an agent that operates the window stays within its rights; the Edit menu no longer reaches the file behind a dialog |

Sources: [CHANGELOG.md](CHANGELOG.md), `scripts/parity.sh`. The score is the project's own
weighted measure at each date.

</details>

### What Comes Next

**Planned** unless marked. More: [the roadmap](ROADMAP.md).

1. Compare the last four feature rows side by side: the reference's compatible keymap, the AI
   assistant, profiler with containers and remote, collaboration (**In progress**).
2. Decide the open points of the agent model (formatters and linters under trust alone), start
   the programs an agent runs in the sandbox, add a dry run where one is missing.
3. Operate the window fully through tools (**In progress**: window commands, screenshots and the
   elements that declare their effects today).
4. A benchmark that runs the same agent with and without Ferris IDEA's tools.
5. Windows beyond the preview: a signature, an installer and checks on an x64 PC
   ([ADR-0036](docs/adr/0036-windows-support.md), proposed), and screen-reader support for the editor's text and the other views that are not described yet ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).

### Questions You Will Ask

**About a million lines of Rust in less than two months. Who has read this?**
Nobody in full. The code was written almost entirely by AI agents, and no person has read all of
it. Changes are reviewed and merged by a coordinating agent under written rules. Treat the code
accordingly.

What the project owner did himself:

- set the goal and the binding rules every agent follows ([CLAUDE.md](CLAUDE.md),
  [AGENTS.md](AGENTS.md)), and made the decisions those rules reserve for him: scope, the licence,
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
The number under [Parity and Beyond](#parity-and-beyond) is a feature-presence score: the project's
own weighted checklist of how much of the reference's functional scope exists in Ferris IDEA. Weights
and stages are the project's judgment, the rows are coarse (one row stands for all of Java and
Kotlin support), and the score says nothing about quality, depth or polish. The count that cannot
be misread is the one at the top of this page: 53 of 57 rows have a documented side-by-side
comparison. Ferris IDEA is not a substitute for the reference.

## How It Is Built

- **Who writes, who reviews, who decides.** AI coding agents observe, specify, implement, test and
  review. One human project owner decides scope, the named approvals (publication, account logins)
  and anything that would weaken security. The rules every agent follows are in
  [AGENTS.md](AGENTS.md).
- **Separated roles, and their limit.** Observation records what the reference visibly does.
  Specification states it in neutral words, with a source type per statement. The rule is that
  implementation reads only specifications for proprietary features. One role per commit: `obs:`,
  `spec:`, `impl:`. The separation is by role, commit and document type, not by person: one agent
  may take several roles in sequence.
- **How the reference is observed.** It is operated under its official trial, through its user
  interface and through the UI test interface its vendor publishes as open source; only what the
  interface shows is recorded. The rules forbid decompiling, reading the installation's files and
  touching license or trial data: [research boundaries](docs/legal/RESEARCH_BOUNDARIES.md). Where
  a rule was broken, the material was removed. Comparisons were made against version 2026.2.4 of
  the reference, from 2026-10-31 on.
- **Open platform material is used with attribution.** Keymaps, theme and color-scheme files and
  icons of open areas come from `JetBrains/intellij-community` under Apache-2.0:
  [porting rules](docs/legal/APACHE_PORTING.md), [provenance](docs/legal/PROVENANCE.md).
- **Traceability.** The rule is: every feature has a specification, and each acceptance criterion
  is mapped to a test in [TRACEABILITY.md](docs/specifications/TRACEABILITY.md). There are 293
  [specifications](docs/specifications/README.md), 45 decision records and 126 observation
  records; the observation records stay in the project's working repository and are not
  published.
- **Five layers of checking.** Unit and integration tests; functional tests from outside for 55 of
  57 feature rows; a window self-test that presses real keys and clicks (120 groups, 2,785 steps,
  listed at commit `4223536e`); hand tests, by the owner in the early rounds and later by agents,
  marked as agent runs; side-by-side comparison with the reference.
- **CI.** The project's own server checks every branch as merged into `main`
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). It runs with the language tools switched off; tests
  that need them return early there and are reported as skipped, so a green run does not prove
  them. The public repository runs its own GitHub Actions on each export: the workspace tests on
  Linux, the package manifests, REUSE and the OpenSSF Scorecard.

<details>
<summary><b>Rust facts</b></summary>

- Edition 2024, stable toolchain, Rust 1.100 or newer; 39 workspace crates.
- The window uses GPUI 0.3.0. Language intelligence comes over LSP, debugging over DAP, agents
  over MCP.
- `unsafe` is forbidden by a workspace lint in 36 of 39 crates. The exceptions are `crates/mobile`
  (generated UniFFI bindings), the binary crate `crates/app`, which does not apply the workspace
  lints and uses `unsafe` for process start-up and macOS AppKit calls, and `crates/win-acl`
  (Windows access control lists), which denies it outside documented calls of the Windows API.
- Rust packages are limited by their declared license to a permissive allow-list plus MPL-2.0
  (`cargo deny`). Native libraries compiled in are listed separately in
  [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md); one of them, libgit2, is GPL-2.0 with a
  linking exception.
- 27 measured performance budgets, 18 fuzz targets and a nightly soak test.
- Layers and crates: [ARCHITECTURE.md](ARCHITECTURE.md).

</details>

## Development Status

**Stage: stable, the 1.0 stage, since v1.0.0 (2026-11-17); current version v1.16.0 (2026-12-26). The
stage holds for both priority workflows:** a project in a priority
language (open, edit, navigate, run or debug, commit with Git) and SQL against PostgreSQL or MySQL.
Every hand test of both workflows passed in an agent run, the window self-test is green on the
tagged commit, the rows of both workflows are at parity stage 3 or higher, and v1.0.0 is a GitHub
release with a signed and notarized macOS download. 1.0 is a claim about these two workflows, not
about every feature: the gaps below still hold. The quality gate QG-1
([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)) asks whether the classical IDE is complete
enough for the AI-native phase; the repository records it as reached on 2026-11-16, with the limits
named in the [gate report](docs/quality/QG-1-REPORT.md). The gate is not a stage.

| | |
|---|---|
| Version and stage | v1.16.0, `stable` (the 1.0 stage, since v1.0.0) |
| Age | first commit 2026-10-30; 40 tagged versions up to 2026-12-22 |
| Size | 39 crates, about 1,005,000 lines of Rust in 1,863 files |
| For agents | 507 MCP tools, 21 workspace rights, 4 permissions per database connection |
| Tests | 3,703 passed and 32 skipped in the Linux run of the workspace on 2026-11-15, including tests that return early without their external tool |
| Feature rows compared side by side | 53 of 57; the other 4 usable in the window or over MCP |
| Feature-presence score (own weighted measure, not a quality claim) | 98.5 %; 94.9 % of the weight compared side by side (the quality gate asks for 85 % and 50 %) |
| Downloads, installers, releases | every release since v1.0.0: a DMG for macOS on Apple Silicon, signed with a Developer ID, notarized and stapled; since v1.5.1 also unsigned Linux packages and a Homebrew cask |

<details>
<summary><b>How each number was measured</b></summary>

Measured on `main` at commit `d200f5db2` (v1.15.1), 2026-12-22, unless a date is given.

- Version and stage: `Cargo.toml`, `crates/core/src/release.rs`.
- Age and versions: `git log --reverse`, `git tag`, the headings of CHANGELOG.md.
- Size: `git ls-files '*.rs' ':!vendor' | xargs cat | wc -l`. Raw lines; tests, comments and blank
  lines included; the UI toolkit kept under `vendor/` is not counted.
- Tools: counted from the source at each version cut by `scripts/version.py` (one `#[tool]`
  function per tool, its domain from its group), the number `tools/list` of
  `ferris-idea mcp --tools all` serves; `scripts/check-docs.sh` fails when the counts are of an
  older version. Rights: `crates/core/src/permissions.rs`.
- Tests: the build server's run of `cargo test --workspace` on Linux at commit `c92f957c`, cited
  from the [gate report](docs/quality/QG-1-REPORT.md); the 32 skipped need a tool the build server
  does not provide. The source holds about 4,000 test functions (estimate: count of test
  attributes).
- Feature rows and score: `scripts/parity.sh` and the table in
  [PARITY.md](docs/research/PARITY.md) (German). 57 rows, each with a weight from 1 to 5 and a
  stage from 0 to 4. Weights and stages are reasoned judgments.

</details>

What is missing or weak:

- **Hand tests are open.** A round of 144 hand tests was open on 2026-11-10 (not recounted since).
  At least five failed hand tests have no recorded passing retest: query plan, plugins, Ruby, ER
  diagram, schema comparison. Many newer features are checked only by automated tests or partial
  agent runs in the window, not by a person.
- **One platform is verified.** The window is built and tested on macOS (Apple Silicon). On Linux
  the headless tests run, and the window self-test passed once in a virtual machine on a virtual
  X display ([report](docs/quality/QG-1-LINUX-WINDOW.md)); the window on a real Linux desktop is
  not verified. The Windows preview was tried only in virtual machines, not on a Windows 11 PC.
- **Signed download for macOS only.** The DMG for macOS on Apple Silicon is signed and notarized.
  The Linux packages (since v1.5.1) are unsigned, covered by `SHA256SUMS` and build provenance;
  the window is verified on macOS only. The Windows ZIP (since v1.16.0) is unsigned too, so
  Windows may show a warning, and there is no installer. Ferris IDEA does
  not look for updates itself; Homebrew and AppImageUpdate do.
- **You install the language tools.** Language servers and debug adapters are not bundled.
- **Four rows are not compared side by side yet:** the reference's compatible keymap, the AI
  assistant, profiler with containers and remote, and collaboration. 28 of 41 database connectors
  were never run against the real system.
- **Keymap.** 384 of the 419 actions of the open macOS keymap exist
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md), measured from source text); other
  platforms' keymaps are not measured.
- **Agent side.** See [What the Model Does Not Cover](#what-the-model-does-not-cover).
- **Implemented without a window proof:** remote debugging, more host types, paired devices.
  Project rooms have window parts that are not hand-tested. The web client is new. The mobile
  apps run in a simulator and an emulator only.
- **Accessibility.** Screen readers get only the parts of the window that describe themselves, such
  as Settings, the Delete question and many tool windows; the editor's text, the Commit window and
  other views are not described yet, and VoiceOver itself has not been tried ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **Known defect, not reproduced since.** Once, Go to File and Recent Files showed nothing right
  after "Trust Project" on a new project; later window runs did not show it again, and the cause
  is not found.
- **Dependencies.** `cargo deny` ignores several "unmaintained" advisories that come in through
  the UI toolkit; reasons are in [`deny.toml`](deny.toml).
- **No independent security audit** of the remote design or the agent model.
- **Comparisons depend on the reference's trial.** Side-by-side checks run under its official
  trial, which is limited in time.
- **Some tracking documents are German** (the score, the feature matrix, part of the traceability
  matrix, the research rules).

## Platforms and Requirements

The [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest) has a signed and
notarized DMG for macOS on Apple Silicon and, since v1.5.1, unsigned Linux packages for x86_64 and
aarch64 (portable archive, AppImage, Debian package). Since v1.16.0 there is an unsigned preview for
Windows 11 on x64, a ZIP that runs unpacked. What is missing there:
[WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md).

| Target | State |
|---|---|
| Desktop window, macOS on Apple Silicon | Experimental: built, self-tested, hand-tested |
| Desktop window, Linux (X11, Wayland) | In progress: headless tests run; window self-test passed once on a virtual X display; not checked on a real desktop |
| Desktop window, Windows 11 (x64) | Experimental: unsigned preview since v1.16.0; tried only in virtual machines; no signature and no installer yet ([ADR-0036](docs/adr/0036-windows-support.md), proposed) |
| Headless backend `ferris-idea serve`, macOS, Linux, Windows | In progress: build script exists; not every target was run |
| macOS app bundle | Works: the release DMG is signed with a Developer ID, notarized and stapled; a bundle you build yourself is ad-hoc signed for your machine |
| iOS and Android apps | In progress: simulator and emulator only; not in an app store |

Verified on one machine: an Apple Silicon Mac with macOS 27. External programs Ferris IDEA calls when
you use the feature: `git`, `ssh`, `kubectl`, and per language a server and a debug adapter.

<!-- CAPTURE E (measurement): on the build Mac, for the tagged version: size of target/ after `cargo build -p ferris-idea`, resident memory of the window idle on a sample project, minimum macOS version the binary starts on. Add as a three-row table here, labelled "measured on one machine". -->

| Language | Language server | Debug adapter |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript, TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | none needed | — |

The MCP tool `language_servers` lists what Ferris IDEA found and names the install command for what
is missing.

## Install

| Channel | Command or place | Status |
|---|---|---|
| Direct download, macOS on Apple Silicon | the signed and notarized DMG on the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest); open it and drag Ferris IDEA to Applications | Works |
| Build from source, macOS on Apple Silicon (other systems: [Platforms](#platforms-and-requirements)) | [Build from Source](#build-from-source) | Works |
| Direct download, Linux x86_64 and aarch64 | AppImage, `.deb` or portable archive on the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest); unsigned, check with `SHA256SUMS` and `gh attestation verify` | Works (the window is verified on macOS only) |
| Homebrew (tap `damiendrash/tap`), macOS on Apple Silicon | `brew install --cask damiendrash/tap/ferris-idea` (the notarized app, and the `ferris-idea` command) | Works |
| Container (`ghcr.io/damiendrash/ferris-idea`), Linux x86_64 and aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` starts the MCP server for the mounted folder; headless only ([Container image](docs/PACKAGING.md#container-image)) | Works (from v1.6.0) |
| Direct download, Windows 11 x64 | `ferris-idea-<version>-windows-x86_64-unsigned.zip` on the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest) (since v1.16.0): unpack it anywhere and start `ferris-idea.exe`; unsigned, so check it first ([how](docs/PACKAGING.md#windows-preview)) and expect a warning from Windows | Experimental: a preview, no installer |
| Direct download, Android 9 or later (arm64) | `ferris-idea-<version>-android-arm64.apk` on the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest) (since v1.16.0); compare its certificate with [SECURITY.md](SECURITY.md#verifying-a-download) before you install it; not in an app store | Experimental: run on an emulator only |
| winget, Scoop, Chocolatey, Windows | — | Planned: once the preview has proved itself |
| AUR (`ferris-idea-bin`), Arch Linux | — | Planned: the package is ready; the AUR does not accept new accounts at the moment |
| Flathub, Linux | — | Not possible for now: Flathub's rules exclude submissions opened by AI tools and manifests written by them, and this project's manifests are written by agents |
| Direct download, iPhone (iOS 17 or later) | since v1.16.0: `ferris-idea-<version>-ios-unsigned.ipa`. An iPhone does not install it as it is; you sign it or build from source with your own Apple account ([how, and the limits](docs/site/src/content/docs/start/install.mdx#iphone)). Not offered in France, no liability for an installation there ([why](docs/site/src/content/docs/start/install.mdx#iphone)) | Experimental: tested in the simulator only |

The command line program is inside the app: `/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`.
An MCP client starts it as `ferris-idea mcp <project folder>`; step by step, also for AI agents
that set it up themselves: [llms-install.md](llms-install.md).

## Build from Source

Requirements: `git`, and the stable Rust toolchain with `rustfmt` and `clippy`, Rust 1.100 or newer,
installed with [rustup](https://rustup.rs). The checkout's `rust-toolchain.toml` names that
toolchain; `rustup toolchain install` in the checkout installs or updates it. On macOS, the Xcode
command line tools (`xcode-select --install`). On Linux (Debian and Ubuntu package names): a C and
C++ compiler and `pkg-config`, because SQLite and DuckDB are compiled from their bundled sources;
the OpenSSL headers; and the libraries the window toolkit needs:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

On 64-bit ARM Linux also `lld`: the checkout's `.cargo/config.toml` links with it there, because
GNU ld cannot link the debug build on that architecture. To open the window, Linux needs a Vulkan
driver; without a graphics driver that brings one, Mesa's software driver works
(`mesa-vulkan-drivers`).

Clone the repository with `git clone` and the URL GitHub shows under **Code**, then `cd` into the
new folder. In that checkout:

1. Build: `cargo build -p ferris-idea` (a cold debug build of a fresh clone took 7 min 7 s on an
   Apple Silicon Mac, measured once).
2. Check: `target/debug/ferris-idea --version`
3. Open the window: `target/debug/ferris-idea ui /path/to/project`
4. Or call a tool without a window: `target/debug/ferris-idea call /path/to/project workspace_info`
5. Or connect an agent: [Try It in Five Minutes](#try-it-in-five-minutes)

Notes:

- `ferris-idea --help` prints every command; `ferris-idea <command> --help` explains one.
- On macOS, `scripts/bundle-macos.sh` makes a release build (`cargo build --release -p ferris-idea`)
  and puts a local, ad-hoc signed `FerrisIDEA.app` into `target/bundle/macos/`; start it with
  `open target/bundle/macos/FerrisIDEA.app`. It is not notarized and runs on the Mac that built it.
- `ferris-idea ui --selftest` opens a window on a temporary folder and checks it with key presses
  and clicks. It takes over the screen for a few minutes; do not type or click while it runs. Its
  last line is the result, such as `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` is heavy and many tests need external tools; for a change, run
  `scripts/check-pr.sh` ([CONTRIBUTING.md](CONTRIBUTING.md)).

Verified for this page on 2026-11-16, in a fresh clone on macOS 27 (Apple Silicon): `cargo build
-p ferris-idea`, `ferris-idea --version`, `ferris-idea ui`, `ferris-idea mcp`, `ferris-idea call` and
`scripts/bundle-macos.sh`; the window self-test of the bundle passed 1063 of 1063 checks. The
Linux packages are the ones the build scripts of the bundled C libraries and the window toolkit
need, as the Linux self-test machine installs them (`scripts/linux-ui-selftest-lima.sh`). On
Ubuntu 24.04 (x86_64, gcc 13) on the same day: `cargo build -p ferris-idea`, `ferris-idea --version`, `ferris-idea call`, `ferris-idea mcp` and the database steps of Try It
in Five Minutes; `ferris-idea ui` and its self-test were not re-run there, because that machine has
no display.

## Configuration and Files

<details>
<summary><b>Where Ferris IDEA keeps things, and how to remove them</b></summary>

Your settings folder is `$FERRIS_IDEA_CONFIG_DIR`, else `$XDG_CONFIG_HOME/ferris-idea`, else
`~/.config/ferris-idea`.

| File | Place | Holds |
|---|---|---|
| `settings.toml` | settings folder | your IDE settings |
| `agent-permissions.toml` | settings folder | the rights you granted agents, per workspace |
| `trusted-projects.toml` | settings folder | the projects and folders you trust |
| `keymaps/FerrisIDEA.toml` | settings folder | your own shortcuts |
| `window-layouts.json` | settings folder | named window layouts |
| `mcp-http/<pid>.json` | settings folder | address and token of a running window's MCP server; mode 0600 |
| `tickets/`, `tickets.toml`, `ticket-boards.toml` | settings folder | the private ticket store of each project, the store chosen per project, and your board choices |
| `.ferris-idea/run.toml`, `breakpoints.toml`, `bookmarks.toml`, `changelists.toml` | workspace | run configurations and per-project state |
| `.ferris-idea/connections.toml`, `stores.toml` | workspace | database and store profiles, without passwords |
| `.ferris-idea/agent-log.jsonl` | workspace | the log of runs and requests by agents |

Passwords and API keys are in the OS keychain, not in these files. Formats and schemas:
[docs/formats](docs/formats/README.md). To remove Ferris IDEA's data, delete the settings folder and
the `.ferris-idea` folder of each project, and remove its entries from the keychain.

</details>

## Documentation

<details>
<summary><b>Documentation map</b></summary>

| Topic | Where |
|---|---|
| Documentation website | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| Index of all documents | [docs/README.md](docs/README.md) |
| Architecture, layers, crates, processes | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Decisions | [docs/adr](docs/adr/README.md) |
| Specifications and traceability | [docs/specifications](docs/specifications/README.md) |
| Agent side: rights, HTTP transport, trust, UI driver | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md), [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md), [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md), [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| Direction: agent harness, later phase | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), [vision](docs/architecture/AI_NATIVE_VISION.md) |
| Remote, mobile, web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md), [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| Feature matrix and score | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md), [PARITY.md](docs/research/PARITY.md) |
| Database connectors | [docs/connectors](docs/connectors/README.md) |
| Research rules and legal summary | [docs/legal](docs/legal/README.md) |
| Roadmap | [ROADMAP](ROADMAP.md) |
| Changes per version | [CHANGELOG.md](CHANGELOG.md) |
| What stays stable from 1.0 | [STABILITY.md](docs/STABILITY.md) |
| Contributing, checks, security reports, conduct | [CONTRIBUTING.md](CONTRIBUTING.md), [checks and self-test](docs/testing/CHECKS_AND_SELFTEST.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Licensing, name and logo | [LICENSING.md](LICENSING.md), [TRADEMARKS.md](TRADEMARKS.md) |
| Brand and documentation rules | [docs/design](docs/design/README.md) |

</details>

**Getting help.** Questions and bug reports go to the repository's issues; forms exist for both.
There is no chat and no support promise.

**Versioning.** [Semantic Versioning](https://semver.org/); versions before 1.0.0 were `0.x`. A
working day with user-visible changes gets a minor version and an annotated tag; released versions
also have a GitHub release with the downloads. File formats carry a version and older ones are
migrated on read. What stays stable from 1.0 on, among them the command line and the MCP tool
names and schemas, is in [STABILITY.md](docs/STABILITY.md).

## FAQ

<details>
<summary><b>Is it safe to let an agent use my IDE?</b></summary>

It adds checks a shell does not have, and it is not risk-free. An agent can read your project
without asking, except files whose names commonly hold secrets. It reaches a database only after
you granted that connection. Every tool that changes something checks a right you grant per
workspace, a part of them previews first, and an untrusted project is built to run no code and to
refuse its database connections. What an agent runs is not sandboxed: with the `run` right an
agent starts programs as you. Read
[What the Model Does Not Cover](#what-the-model-does-not-cover) first.

</details>

<details>
<summary><b>Which agents and clients work?</b></summary>

Any client that speaks MCP over stdio, or over HTTP with a bearer token. The project is tested
with Claude Code. Other clients are expected to work and are not tested yet.

</details>

<details>
<summary><b>Does Ferris IDEA include an agent or a model?</b></summary>

No model and no agent of its own. It provides tools, rights and checks; the agent loop belongs to
the agent you connect. The Agents tab of AI Chat starts agents you installed yourself, such as
Claude Code or an agent that speaks the Agent Client Protocol, and shows their state, approvals
and changes (**Experimental**). The built-in AI Assistant is an optional chat with your endpoint.

</details>

<details>
<summary><b>Can an agent click through the window?</b></summary>

In part (**Experimental**), off by default and behind its own right `ui`. Window commands open
files, tool windows and Settings pages and invoke allowed actions; clicks and keys reach the
elements that declare their effects; text goes into editors and popup fields; screenshots of the
window work on macOS. The animations under [What's New](#whats-new) were made this way.

</details>

<details>
<summary><b>Does it work offline?</b></summary>

The IDE, the MCP server and the local tools need no network and no account. The network is used by
what you ask for (Git remotes, HTTP requests, package indexes, remote hosts, the AI Assistant if
you switch it on) and by tools Ferris IDEA starts for you in a trusted project.

</details>

<details>
<summary><b>What does it cost?</b></summary>

Ferris IDEA has no price, no trial and no paid tier; the [license](#license) terms apply. The agent
you bring has its own costs.

</details>

<details>
<summary><b>Is it open source?</b></summary>

Yes. Since 2026-11-25 Ferris IDEA is under the Apache License 2.0, an OSI-approved open-source
license: you may use, change and pass it on for any purpose, a competing product included. The
name and logo are not covered ([TRADEMARKS.md](TRADEMARKS.md)).

</details>

<details>
<summary><b>Is it a replacement for the reference IDE?</b></summary>

No. The reference defines the functional target. Ferris IDEA is usable day to day for its two
priority workflows (the stable stage since 1.0); many other features are less complete than the
reference.

</details>

<details>
<summary><b>Why should I trust an IDE written by AI agents?</b></summary>

Do not trust it; check it. Each feature has a status word, the gaps are on this page, the
specifications and tests are in the repository, and the rules the agents follow are in
[AGENTS.md](AGENTS.md).

</details>

## Listings and Checks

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

## Who Decides

The project owner is **Damien Frigewski**, a private person. He decides scope, publication and
anything that would weaken security, and he is the licensor. Agents propose, implement and review
under [AGENTS.md](AGENTS.md).

Contact for anything that is not a public issue: Damien Frigewski,
<dfrigewski@gmail.com>. Security reports: [SECURITY.md](SECURITY.md).

Development happens in a private working repository. This repository, `DamienDrash/ferris-idea`,
receives exports of it with a fresh history, each as one squashed pull request (for every
published version and sometimes in between), without the development history.

## Support Ferris IDEA

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Sponsor Ferris IDEA on GitHub Sponsors" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

Ferris IDEA stays open source and free of charge for everyone, and **sponsoring unlocks nothing in
the IDE**: no paid features, no early builds, no priority. Sponsoring pays for code signing (the
Apple Developer Program for the notarized macOS download, a Windows certificate for the Windows build),
test machines for macOS, Linux and Windows, and the AI quotas most of the code is written and
reviewed with.

Not able to sponsor? [Report a bug](https://github.com/DamienDrash/ferris-idea/issues), send a
reproduction, or tell people about it; a star helps others find it.

## Contributing

Issues, reproductions and security reports are welcome; code from outside is merged after you
accept the [Contributor License Agreement](docs/legal/CLA.md). Read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[research boundaries](docs/legal/RESEARCH_BOUNDARIES.md) first, and report security problems
privately as [SECURITY.md](SECURITY.md) describes.

## License

Ferris IDEA is open source under the [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). In short:
you may use, build, change and pass it on for any purpose, commercial use included. Whoever gets a
copy from you must get the license and the [NOTICE](NOTICE) file with it, and changed files must
say that they were changed. The license includes a patent license from each contributor. The
licensor is Damien Frigewski; contact: <dfrigewski@gmail.com> (details in
[LICENSING.md](LICENSING.md)). This paragraph is a summary, not the terms: the license text
decides. Versions published before 2026-11-25 were under the PolyForm Shield License 1.0.0.

Ferris IDEA comes as is, without warranty, as far as the law allows (license, sections 7 and 8).
Keep backups of what you open with it.

The name and logo are not covered by the license: [TRADEMARKS.md](TRADEMARKS.md) says how the
project wants them used. "Ferris IDEA" is not a registered trademark. Third-party parts keep their own licenses: [NOTICE](NOTICE),
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), [LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) and
[PROVENANCE.md](docs/legal/PROVENANCE.md).

## Independent Project Notice

Ferris IDEA is an independent research project. It is not affiliated with, endorsed by, or
sponsored by JetBrains or the ArtCraft team. JetBrains, IntelliJ IDEA and DataGrip are
trademarks of JetBrains s.r.o.; ArtCraft is a trademark of the ArtCraft Team. All other names are
trademarks of their owners.

## Acknowledgements

- **IntelliJ Platform, community edition** (`JetBrains/intellij-community`, Apache-2.0): the
  bundled keymaps, theme and color-scheme files and icons of open areas are unchanged copies; the
  Ferris IDEA themes inherit from the Islands themes and override colors. Rules, default values,
  action ids and menu titles of open areas were re-expressed from the same sources. All of it is
  recorded in [PROVENANCE.md](docs/legal/PROVENANCE.md).
- **JetBrains Mono** (SIL OFL 1.1), the editor font, bundled unmodified with its license file.
- **Inter** by Rasmus Andersson (SIL OFL 1.1): the tagline of the banner at the top of this page is
  drawn from its outlines, together with JetBrains Mono; no font file is part of the banner.
- **Nord** color palette (MIT): the color values of the Ferris IDEA themes and of the brand.
- The Rust libraries this project stands on, among them GPUI, tree-sitter, ropey, gix, rmcp,
  wasmi, rustls, snow and libcrux, and the language servers and debug adapters of each language's
  community. The full list is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- The specifications of the Language Server Protocol, the Debug Adapter Protocol and the Model
  Context Protocol.
- The [Contributor Covenant](https://www.contributor-covenant.org/) for the code of conduct. The
  structure of this page follows README conventions of the ArtCraft repositories; no affiliation.
