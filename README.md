<!-- mcp-name: io.github.DamienDrash/ferris-idea -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. Rust-native IDE, built-in SQL client, bring your own AI. Beside the text the Ferris IDEA crab symbol in front of a schematic editor window.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  An open-source IDE written in Rust, with a built-in SQL client.<br>
  AI agents you connect use the same operations, under rights you grant.
</p>

<p align="center">
  <b>Target: the scope of IntelliJ IDEA Ultimate. 53 of 57 feature areas checked side by side.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI of the public repository" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Desktop window verified on macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="MCP server" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Try it</a> ·
  <a href="#install"><b>Install</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Documentation</b></a> ·
  <a href="#status">Status</a> ·
  <a href="#connect-your-agent">Connect an agent</a> ·
  <a href="#contributing">Contributing</a> ·
  <a href="#support-ferris-idea">Sponsor</a>
</p>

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

> [!WARNING]
> **Stable for two workflows only:** a project in Python, JavaScript, TypeScript, Java or SQL, and SQL
> on PostgreSQL or MySQL. The window is verified on macOS with Apple Silicon only. The code was written
> almost entirely by AI agents, and no person has read all of it. There was no external security review.
> [What works and what is missing](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Ferris IDEA window on a small Python project: the Project tree on the left, the editor paused at a breakpoint in pricing.py with the values of discount and goods beside the code, the AI Chat on the right with a demo agent's request to edit one file, its diff and the buttons Don't allow, Don't allow, tell why… and Allow once, and below them the Debug tool window with three stack frames and the variables discount, goods and lines">
</p>

<p align="center"><sub>A Python program paused at a breakpoint, and an agent's edit that waits for your answer. The project and the agent are made up. Drawn off-screen on 2026-12-27 with a debug build of the v1.16.0 source.</sub></p>

Ferris IDEA is a desktop IDE: editor, code insight, refactoring, debugger, Git, database tools, HTTP
client and terminal in one native window. It has no price, no account and no license check.

The same operations are [MCP](https://modelcontextprotocol.io/) tools. An agent such as Claude Code can
rename a symbol, stop at a breakpoint or run SQL through the IDE instead of through a shell. Every tool
that changes something checks a right you grant.

<sub>Independent project: not affiliated with, endorsed by, or sponsored by JetBrains. Full notice: <a href="#independent-project-notice">Independent Project Notice</a>.</sub>

## Try It in the Browser

[Open the editor with a sample project](https://damiendrash.github.io/ferris-idea/try/): no installation, no account.
Edit Java, Python and other files, search the project, and run SQL on a SQLite database inside the page.
It is not the full IDE: there is no terminal, build, debugger, language server, Git or AI agent, and you cannot
open your own files. What you type is gone when you close the page.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a>

## Install

macOS on Apple Silicon and on Intel, signed and notarized. The download for Intel Macs is Experimental: a
contributor tested a test build of it on a MacBook Pro (15,1) with macOS 15.8.5; it is not tested on our
own hardware.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| System | What you get |
|---|---|
| macOS without Homebrew | the DMG on the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 and aarch64 | AppImage, Debian package or archive on the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest); unsigned; the window is not verified on a real Linux desktop |
| Windows 11, x64 | an unsigned ZIP, [a preview](https://damiendrash.github.io/ferris-idea/start/windows-preview/) without an installer |
| Container, no window | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` starts the MCP server for the folder |
| Phone and tablet | apps that connect to your computer, [Experimental](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/); [the iPhone beta](https://damiendrash.github.io/ferris-idea/start/install/#iphone) |

Commands for each system, and how to check a download:
[Install Ferris IDEA](https://damiendrash.github.io/ferris-idea/start/install/). Then take
[Your first ten minutes](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/). Language
servers and debug adapters are not included; Ferris IDEA names the install command for a missing one.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## What's New in 1.20

Released on 2026-12-30.

- A new tab, Overview, lists your projects with their agent tasks: state, last message, changes, checks and cost.
- The overview starts with every request that waits for you; a command can be allowed once right there.
- Rollback in the Commit window names the files and first keeps their text in the Local History.
- A deleted file keeps its row in the Project tree, struck through, with a button that brings it back.
- The Commit window, the Git log, branches and containers speak German, Simplified Chinese and Bulgarian.
- Shortcuts, plugins and trusted locations in Settings have buttons on their rows, for mouse and keyboard.
- One click opens a result of Search Everywhere.

In plain words: [What's new](https://damiendrash.github.io/ferris-idea/whats-new/). Every change:
[CHANGELOG.md](CHANGELOG.md).

<a id="development-status"></a>

## Status

**Works** means implemented, tested and usable today, not polished. **Experimental** means implemented,
but incomplete or unstable. **In progress** means that parts exist: do not rely on them yet.

The window on Linux, the self-hosted server, project rooms, and the phone and tablet apps are
**Experimental**. Do not rely on them yet where your data or your security depends on them: the Linux window
was seen only on virtual displays and in virtual machines, the server has had no independent security
review, and the release files of the apps were not installed on a real device.

Only parts of the window are described to screen readers. What was added since version 1.6 was not
compared side by side yet. Every known gap:
[Status and known limits](https://damiendrash.github.io/ferris-idea/start/status-and-limits/).

<a id="highlights"></a><a id="features"></a>

## What You Can Do

**Write code.** Completion, inspections, quick fixes, and rename or extract across files, for Python,
JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++, PHP, Ruby, HTML and CSS. **Works.**
[Refactor and format code](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/)

**Work with data.** A SQL console, editing in the result grid, ER diagrams, query plans, and a comparison
of two schemas that writes the migration script. **Works** on PostgreSQL, MySQL, MariaDB and SQLite.
[Use Ferris IDEA as a SQL client](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) ·
[Other systems](https://damiendrash.github.io/ferris-idea/guides/databases/systems/)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Ferris IDEA window with a SQL file that joins customers and orders, the result grid below it with five rows of customer, city, orders and spent, and the Database tool window on the right with a SQLite schema tree: four tables, the columns, keys and indexes of orders, and one view">
</p>

<p align="center"><sub>SQL, result grid and schema tree on a made-up SQLite database. Drawn off-screen on 2026-12-27 with a debug build of the v1.16.0 source.</sub></p>

**Debug and test.** Breakpoints with conditions, values beside the code, hot swap for Java, and a tree of
test results. **Works.** [Debug a program](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/)

**Use Git.** From the commit with a diff to rebase and conflicts in three panes: **Works.** Seeing which
agent wrote a line: **Experimental.**
[Commit changes](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) ·
[See which lines an agent wrote](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/)

**Reach further.** An HTTP client and a terminal: **Works.** Containers, Kubernetes, projects over SSH and
a profiler: **Experimental.** [Work over SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) ·
[Containers](https://damiendrash.github.io/ferris-idea/guides/remote/containers/)

**Work with agents.** On macOS, run Claude Code and other agents in the window and review what they wrote by
hunk. Plan with them in the same tickets. **Experimental.**
[Agents](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) ·
[Review changes](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) ·
[Tickets](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a>

## Connect Your Agent

With Ferris IDEA installed on macOS, add it to Claude Code. No window has to be open:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Other systems and MCP clients:
[Connect an AI agent](https://damiendrash.github.io/ferris-idea/start/connect-an-agent/). The project is
tested with Claude Code; other clients are expected to work.

<a id="what-keeps-you-in-control"></a>

Reading is allowed from the start, except for files whose names commonly hold secrets. A change needs a
right, and a refusal says which one:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

You grant it in your own settings folder. A file of the project never grants an agent anything. There are
21 rights for a project and 4 for a database connection, and every call that changes something leaves a
line in a local log. [Grant rights to an agent](https://damiendrash.github.io/ferris-idea/guides/ai/rights/)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Read this before you grant `run`.** In a project you trust, an agent with `run` starts programs as
> you, without a sandbox. Secrets are recognized by file name only. What an agent reads, rows of a
> database included, goes to the provider of its model.
> [Every known limit](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits)

Ferris IDEA offers 508 MCP tools. Counted with v1.20.0 on 2026-12-30. A count says nothing about depth:
[all tools with their rights](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/).

## Use It, or Not Yet

**Try Ferris IDEA if**

- you want the IntelliJ way of working with code and databases in one open-source, native window;
- you build with agents and want them to use a debugger, a database session and refactorings instead of a
  shell;
- you want to read a codebase written by agents from specifications;
- you work on macOS on Apple Silicon, or on Linux and accept a window that is not verified there yet.

**Do not use it yet if**

- you need an IDE proven by years of daily use, or a language outside the two stable workflows without
  rough edges;
- you are on Windows and need more than an unsigned preview;
- you need full screen-reader support;
- you need an audited security boundary between an agent and your machine.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## How It Compares

The scope of IntelliJ IDEA Ultimate is written down as a list of feature areas. The count at the top of
this page is the areas where Ferris IDEA was operated beside the original and the differences were recorded:
[Parity with IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/). Prices, terms
and other open-source IDEs: [Comparison](https://damiendrash.github.io/ferris-idea/explanation/comparison/),
with every source in [docs/COMPARISON.md](docs/COMPARISON.md).

<a id="configuration-and-files"></a><a id="faq"></a>

## Documentation

- **Start:** [install](https://damiendrash.github.io/ferris-idea/start/install/), [first ten minutes](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/), [update and uninstall](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/)
- **Databases:** [connect](https://damiendrash.github.io/ferris-idea/guides/databases/connect/), [query and edit](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/)
- **Host it for a team:** [install the server](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/)
- **Look up:** [shortcuts](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [command line](https://damiendrash.github.io/ferris-idea/reference/cli/), [configuration files](https://damiendrash.github.io/ferris-idea/reference/file-formats/)
- **Ask:** [questions and answers](https://damiendrash.github.io/ferris-idea/faq/), or [an issue](https://github.com/DamienDrash/ferris-idea/issues). There is no chat and no support promise.
- **For developers:** [ARCHITECTURE.md](ARCHITECTURE.md), [all documents](docs/README.md), [roadmap](ROADMAP.md), [what stays stable since 1.0](docs/STABILITY.md)

<a id="the-story"></a><a id="who-decides"></a>

## How It Is Built

AI agents write the specifications, the code and the tests, and review them. The project owner,
**Damien Frigewski**, a private person, decides scope, publication and anything that would weaken security. The
rule is that every feature has a specification first, and that a proprietary feature is built from the
specification only. How this works, its limits, the history and the measured numbers:
[How Ferris IDEA is made](docs/HOW_IT_IS_MADE.md).

Development happens in a private working repository. This repository receives exports of it, without the
development history. Contact for anything that is not a public issue: Damien Frigewski,
<dfrigewski@gmail.com>. Security reports: [SECURITY.md](SECURITY.md).

<a id="build-from-source"></a>

## Contributing

Issues, reproductions, translations and security reports are welcome. Code from outside is merged after you
accept the [Contributor License Agreement](docs/legal/CLA.md). Read [CONTRIBUTING.md](CONTRIBUTING.md) and
the [research boundaries](docs/legal/RESEARCH_BOUNDARIES.md) first. How to build the program:
[Build from source](CONTRIBUTING.md#build-from-source).

## Support Ferris IDEA

Ferris IDEA stays open source and free of charge for everyone, and **sponsoring unlocks nothing in the
IDE**. [GitHub Sponsors](https://github.com/sponsors/DamienDrash) pays for code signing, test machines, and
the AI quotas most of the code is written and reviewed with. A star or a bug report helps as well.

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
project wants them used. "Ferris IDEA" is not a registered trademark. Third-party parts keep their own
licenses: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) and [PROVENANCE.md](docs/legal/PROVENANCE.md).

## Independent Project Notice

Ferris IDEA is an independent research project. It is not affiliated with, endorsed by, or
sponsored by JetBrains or the ArtCraft team. JetBrains, IntelliJ IDEA and DataGrip are
trademarks of JetBrains s.r.o.; ArtCraft is a trademark of the ArtCraft Team. All other names are
trademarks of their owners.

## Acknowledgements

Keymaps, theme files and icons of open areas come from the IntelliJ Platform, community edition
(Apache-2.0), the editor font is JetBrains Mono, and the colors are those of Nord. The full list:
[Acknowledgements](docs/HOW_IT_IS_MADE.md#acknowledgements).
