# Ferris IDEA documentation

**You use Ferris IDEA, or want to try it:** the manual is the website,
**<https://damiendrash.github.io/ferris-idea/>**. This folder holds the documents behind the program,
for people who build, check, package or host it. Each topic has one home; other files link to it.

## Use it: the website

| You want to | Page |
|---|---|
| install the program | [Install](https://damiendrash.github.io/ferris-idea/start/install/) |
| open your first project | [Your first project](https://damiendrash.github.io/ferris-idea/start/first-project/) |
| let an AI agent use it | [Connect an agent](https://damiendrash.github.io/ferris-idea/start/connect-an-agent/); instructions for the agent itself: [llms-install.md](../llms-install.md) |
| look up a tool, a key, a command or a file | [MCP tools](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/), [shortcuts](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [command line](https://damiendrash.github.io/ferris-idea/reference/cli/), [file formats](https://damiendrash.github.io/ferris-idea/reference/file-formats/), [files and folders](https://damiendrash.github.io/ferris-idea/reference/files-and-folders/) |
| know what works and what does not | [Status and known limits](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) |
| compare cost and terms with other IDEs | [COMPARISON.md](COMPARISON.md) (prices read on 2026-12-03, each with its source) |
| read what changed | [CHANGELOG.md](../CHANGELOG.md) |
| report a security problem | [SECURITY.md](../SECURITY.md) |

## Host it and rely on it

| Topic | Document |
|---|---|
| Workspaces on your own server | [SELF_HOSTING.md](SELF_HOSTING.md) |
| What stays stable from 1.0 on | [STABILITY.md](STABILITY.md) |
| Upgrading to 2.0 (draft; 2.0 is Planned) | [UPGRADING.md](UPGRADING.md), plan in [ADR-0046](adr/0046-version-2-0.md) |
| File formats and their JSON Schemas | [formats/](formats/README.md) |
| Describing a database system of your own | [connectors/](connectors/README.md) |
| License, trademarks, third-party notices | [LICENSING.md](../LICENSING.md), [TRADEMARKS.md](../TRADEMARKS.md) (proposal), [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md) |

## Contribute to it

Begin with [CONTRIBUTING.md](../CONTRIBUTING.md) and the [Code of Conduct](../CODE_OF_CONDUCT.md); AI agents
also follow [AGENTS.md](../AGENTS.md). Everything is in English unless marked.

| Topic | Document |
|---|---|
| Architecture and decisions | [ARCHITECTURE.md](../ARCHITECTURE.md), [decision records](adr/README.md) |
| What each feature must do | [specifications](specifications/README.md), [which test proves it](specifications/TRACEABILITY.md) |
| How agents are held to their rights | [ADR-0023](adr/0023-ferris-idea-as-agent-harness.md) (accepted), [agent rights](specifications/SPEC-0053-agent-permissions.md), [MCP over HTTP](specifications/SPEC-0221-mcp-http-transport.md) |
| Tests and checks | [checks and the window self-test](testing/CHECKS_AND_SELFTEST.md), [fuzz and soak tests](testing/HARDENING.md) |
| Quality reports | [QG-1 gate report](quality/QG-1-REPORT.md) ([ADR-0015](adr/0015-quality-gate-ai-native.md)), [its window self-test on Linux](quality/QG-1-LINUX-WINDOW.md), [Linux packages](quality/LINUX-PACKAGES.md) |
| Windows port | [WINDOWS_PORT.md](architecture/WINDOWS_PORT.md) |
| Interface and brand | [application interface](design/APPLICATION_UI.md), [brand and documentation style](design/README.md) |
| Writing for the website | [how it is built](site/README.md), [how to write a page](site/CONTRIBUTING-CONTENT.md) |
| Translating | [TRANSLATIONS.md](TRANSLATIONS.md) |
| Releasing | [release files and package managers](PACKAGING.md), [the macOS download](RELEASE_MACOS.md), [the Linux packages](quality/LINUX-PACKAGES.md#releasing) |
| Research | [technology evaluation](research/TECH_EVALUATION.md), [feature matrix](research/FEATURE_MATRIX.md), [parity](research/PARITY.md), [dependencies](research/DEPENDENCIES.md) (partly German) |
| Legal | [summary](legal/README.md); in German: [porting Apache-2.0 sources](legal/APACHE_PORTING.md), [research boundaries](legal/RESEARCH_BOUNDARIES.md), [provenance](legal/PROVENANCE.md) |
| Where the project is going | [roadmap](../ROADMAP.md), [long-term direction](architecture/AI_NATIVE_VISION.md) with its [readiness](architecture/READINESS.md) and [milestones](architecture/FUTURE_MILESTONES.md) |
