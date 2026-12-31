# Ferris IDEA roadmap

**As of 2026-12-31 · version 1.20.1 · stage stable (1.0 for two workflows) ·
AI-native phase open since 2026-11-24.** This is the roadmap for readers outside the project. It
covers the next twelve months, December 2026 to December 2027, and what the project does not
intend to do.

It is written from the project's internal tracking and carries no dates for future work: the
project does not promise delivery dates. The order of the sections below is the order of priority
the project owner set. Items use the status words of the
[content style guide](docs/design/CONTENT_STYLE_GUIDE.md): Works, Experimental, In progress,
Planned, Not planned. For a milestone, *Done* means its tasks are ticked with evidence.

Where the project stands in numbers: [How Ferris IDEA is made, Numbers](docs/HOW_IT_IS_MADE.md#numbers). What each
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

| Group | Rows | Parity on 2026-12-26 |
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
| M3 | IDE core: workspace, editor, search, window, settings, keymap | Done (98.4 % by the parity measure) |
| M4 | Language support: code insight, Python, JavaScript and TypeScript, Java and Kotlin, others, frameworks | Done (100 % by the parity measure) |
| M5 | Database tools | Done (100 % by the parity measure) |
| M6 | Advanced functions: debugger, Git, run and test, HTTP client, terminal, containers, remote, plugins, AI Assistant | Done (96.2 % by the parity measure) |
| M7 | Feature parity, verified against the reference | Done (94.9 % of the weight verified side by side) |
| M8 | Stabilization: performance budgets, fuzz and soak tests, project trust, file formats | Done |
| M9 | Quality gate QG-1 | Done: recorded as reached on 2026-11-16, with named limits ([gate report](docs/quality/QG-1-REPORT.md)) |
| M10 | Headless core and capability layer | Done |
| M11 | Hosting agents (MCP, Agent Client Protocol) | Done |
| M12–M15 | Several agents, project organisation, knowledge graph, agent intelligence | Done |
| M16 | Remote control of the local app from paired devices | Done |
| M17 | Mobile apps for iOS and Android | Done: tested on a simulator and an emulator, development builds of the iPhone app also on one real iPhone; not in an app store |
| M18 | Web IDE in the browser and self-hosting | Done; the web page has no debugger yet |
| M19 | Harness: Ferris IDEA as the place where developers and the AI of their choice build software together ([ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md)) | Done |
| M20 | Project cockpit, tickets for people and agents, boards to choose from | Done |
| M21 | Windows | In progress: the window and the vault run on Windows; the first public build is an unsigned preview with limits ([Windows preview](docs/PACKAGING.md#windows-preview)) |

## The next twelve months, in order of priority

Items of M25 and M28 that are under way are **In progress**; everything else here is **Planned**.

1. **Usability (M25):** the redesigned interface in small steps, and the whole interface in several
   languages, with languages of your own.
2. **Git workspace (M28):** branches, commit graph, staging of single lines, undo of Git actions
   (in progress), then routines, pipelines and pull requests.
3. **Agent workspace (M26):** one overview of projects, tasks and agents, agents that go on when the
   window closes, several models on one task.
4. **Previews and devices (M23, M24):** previews beside the code; emulators, simulators and phones in
   the window and for agents.
5. **Apple development (M27):** building and testing Xcode projects and Swift packages.
6. **Version 2.0 (M29):** pre-releases, upgrade and way back, an independent security review, hand
   tests on real devices, a beta of at least 28 days.
7. **Later:** hosted operation (M22), Python on Android and Google Play (M30), the desktop window in
   the browser (M31), a marketplace for extensions.

## Platforms and distribution

| Item | State |
|---|---|
| macOS (Apple Silicon) desktop window | Works |
| Signed and notarized macOS download on GitHub releases | Works (since v1.0.0) |
| Linux desktop window: the window self-test passed once on a virtual X display | Experimental |
| Linux release files (archives, AppImage, .deb) with build provenance from the public release workflow | Works |
| Package managers: Homebrew cask | Works |
| Package managers: AUR (the package is ready, no new accounts there at the moment) | Planned |
| Package managers: Flathub (its rules exclude manifests written by AI tools) | Not planned |
| Windows desktop window: an unsigned preview for Windows 11 on x64 (ZIP, since v1.16.0), tried only in virtual machines | Experimental |
| Android app as an APK on the release; iPhone app as an unsigned IPA | Experimental |
| Signature, installer and packages for Windows (Scoop, Chocolatey, winget) | Planned |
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
