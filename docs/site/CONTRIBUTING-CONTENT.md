# Writing pages for the documentation website

This is the brief for everyone who writes the site's pages, people and AI agents alike. The site
itself, its building blocks and how to build it: [README.md](README.md). The rules for all public
text still apply: [CONTENT_STYLE_GUIDE.md](../design/CONTENT_STYLE_GUIDE.md),
[BRAND_GUIDELINES.md](../design/BRAND_GUIDELINES.md), [DESIGN_SYSTEM.md](../design/DESIGN_SYSTEM.md).

## The quality bar

1. **Task first.** A guide answers "how do I …" for one use case: what you get, the steps, what
   you see, what can go wrong. Concepts go to Explanation, lists of everything to Reference.
2. **Tested against the real application.** Every step, menu path, key, button label and output
   on a page was done in the released program (or the build you name) on the day you write it.
   What you could not try is not written as working.
3. **Accuracy over marketing.** The status words Works, Experimental, In progress, Planned and Not
   planned (`<Status is="…" />`), never a planned feature in the present tense, no superlatives, no
   "replacement", "clone", "drop-in" or "compatible with". Agent and security wording names the
   mechanism and its limit (BRAND_GUIDELINES §3).
4. **Real media only.** Screenshots and tours are frames of Ferris IDEA itself, recorded as
   described below, with build and date in the caption. Never images of other products, never a
   mock-up presented as the product.
5. **One home per fact.** Link to the reference instead of copying it; a number appears once,
   with its kind and date.
6. **Nothing internal.** No names of machines, private set-ups, people's accounts, home folders or
   tools of the development process. Demo projects live under `~/Projects/<name>` and look made up.
7. **Accessible.** Alt text says what an image shows; headings in order; link text names the
   target; status never by colour alone.

A page is finished when `npm run check` passes and you have read it in the light and the dark
theme, on a narrow window, and with the keyboard only.

## Page template

```mdx
---
title: Query and edit data            # what the reader wants to do, sentence case
seoTitle: Run SQL queries and edit table data   # for search results, at most about 45 characters
description: Write SQL in a console with completion, run scripts statement by statement, and edit rows in the result grid.
sidebar:
  order: 2                            # place within its group
---
import Tour from '../../../../components/Tour.astro';
import Command from '../../../../components/Command.astro';
import ToolExplorer from '../../../../components/ToolExplorer.astro';
import Status from '../../../../components/Status.astro';

One or two sentences: what this lets you do, and the status (<Status is="works" />).

<Tour id="sql-console" />            {/* or a Screenshot: one picture of the result early on */}

## Before you start
What must exist: a connection, a language server (with its install command), a right.

## <The task, as a verb phrase>
1. Numbered steps, one action each, with the exact menu path (**Tools › Database › New Console**)
   and the key (<kbd>⌘</kbd><kbd>↩</kbd>; name both systems or link the shortcut reference).
2. What you see after the step, when it is not obvious.

## When it does not work
The messages people meet, what they mean, what to do.

## For agents
The MCP tools behind this task and the right they need.

<ToolExplorer names={['run_sql', 'explain_sql']} />
```

Links between pages are written from the site root, `[Connect](/guides/databases/connect/)`;
the build adds the base path. In component props (`LinkCard href`, hero links) write them
relative on the home page, elsewhere through `withBase()` from `src/lib/base-links.mjs`.

## Making screenshots and tours

Frames come from the window's own UI driver, which draws the window into a PNG with no screen
recording, no cursor and nothing else of your desktop
([SPEC-0319](../specifications/SPEC-0319-ui-driver.md)).

1. **A throwaway setup.** A demo project under `~/Projects/<name>`, a throwaway settings folder
   (`FERRIS_IDEA_CONFIG_DIR=<folder>`) with `settings.toml` holding

   ```toml
   [mcp]
   http = true

   [ui.driver]
   external = true
   ```

   and `agent-permissions.toml` granting the project the right `ui` (and `write` for typing):

   ```toml
   [[workspace]]
   path = "/absolute/path/to/Projects/demo-shop"
   allow = ["ui"]
   ```

   then `ferris-idea trust add ~/Projects/demo-shop` with the same `FERRIS_IDEA_CONFIG_DIR`.
2. **Start the window in the background:** `FERRIS_IDEA_CONFIG_DIR=<folder> FERRIS_IDEA_NO_TAKEOVER=1
   FERRIS_IDEA_UI_BACKGROUND=1 ferris-idea ui ~/Projects/demo-shop`. It starts minimized and does
   not take the focus; `ferris-idea drive --project ~/Projects/demo-shop status` answers once it is
   ready. Theme Ferris IDEA Dark unless the page is about themes.
3. **A single screenshot:** `ferris-idea drive --project <folder> screenshot shot.png`, then crop
   and save as WebP (quality 80 to 85, at most 1 MB) under `src/assets/` and show it with the
   `Screenshot` component and its full caption.
4. **A tour:** write `src/content/tours/<id>/script.json` (format in the header of
   `scripts/record-tour.py`): per step one `ferris-idea drive` verb, the element to ring, the
   caption and the alt text. Then run

   ```sh
   FERRIS_IDEA_CONFIG_DIR=<folder> python3 scripts/record-tour.py src/content/tours/<id> \
     --project ~/Projects/demo-shop --build "v1.6.0 release build"
   ```

   It writes the frames and `tour.json`. Look at every frame and correct each caption and alt
   text to what the frame shows, in both files. `src/content/tours/window-basics/` is an example.
5. **Clean up:** quit the window (`ferris-idea quit --discard`), delete the demo project and the
   settings folder.

The bar "Automated by ferris-idea-drive" in the frames is the window's own sign that a script
drives it; leave it in.

## The sections

Each section names its pages, the sources to read first and the building blocks it uses. The
draft pages already exist with their title and description; turn a draft into a page, add pages
as the use case needs them, and remove `draft: true` when the page meets the quality bar.

The place of a page in the menu is a line in `src/sidebar.mjs`.

Sources for every section: the page
[Status and known limits](https://damiendrash.github.io/ferris-idea/start/status-and-limits/), the
[CHANGELOG](../../CHANGELOG.md) for what changed when, the
[feature matrix](../research/FEATURE_MATRIX.md), the specifications under
[docs/specifications](../specifications/README.md) (their behaviours are the exact rules), and the
generated [MCP tools](src/content/docs/reference/mcp-tools.mdx) and
[shortcuts](src/content/docs/reference/keyboard-shortcuts.mdx).

### start

Get started: `start/install` (done), `start/window-tour` (done), `start/first-project`,
`start/connect-an-agent`.

- **first-project:** open a folder, trust it or keep safe mode, the project model from build
  files, recent projects and the Welcome window. Sources:
  [SPEC-0094](../specifications/SPEC-0094-open-and-recent-projects.md),
  [SPEC-0278](../specifications/SPEC-0278-project-trust-and-safe-mode.md),
  [SPEC-0048](../specifications/SPEC-0048-project-model.md),
  [SPEC-0355](../specifications/SPEC-0355-welcome-window.md). Blocks: `Tour`, `ShortcutFinder ids`.
- **connect-an-agent:** Claude Code and any MCP client, over stdio and HTTP, the first grant, the
  first refused call and the log. Sources: [llms-install.md](../../llms-install.md),
  [SPEC-0006](../specifications/SPEC-0006-mcp-server.md),
  [SPEC-0221](../specifications/SPEC-0221-mcp-http-transport.md),
  [SPEC-0053](../specifications/SPEC-0053-agent-permissions.md),
  [SPEC-0358](../specifications/SPEC-0358-claude-code-link.md). Blocks: `Command` (client
  configuration per platform and the container), `FlowDiagram`, `ToolExplorer names`.

### project

Work in a project: navigate and search, edit and refactor, local history, bookmarks, TODO, split
editors. Sources: SPEC-0029, SPEC-0031, SPEC-0056 to SPEC-0059, SPEC-0065 to SPEC-0083,
SPEC-0112, SPEC-0193, SPEC-0331 to SPEC-0334. Blocks: `Tour` per workflow (find usages, rename,
extract), `ShortcutFinder ids` per page.

### languages

One page per language: Rust, Python, Java and Kotlin, JavaScript and TypeScript, Go, then C and
C++, PHP, Ruby, HTML and CSS. Each page: what works (and its status), the language server and
debug adapter to install with the exact command (the MCP tool `language_servers` names it), the
project model, run, test and debug, formatting and linting. Sources: SPEC-0023, SPEC-0024,
SPEC-0042, SPEC-0050 to SPEC-0052, SPEC-0097, SPEC-0122, SPEC-0123, SPEC-0132, SPEC-0139 to
SPEC-0141, SPEC-0168, SPEC-0170, SPEC-0171, SPEC-0185, SPEC-0320, SPEC-0329, SPEC-0330, and the
table of language servers in `guides/languages/overview`. Blocks: `Command` for installs, `Tour` for one round trip per
language (open, complete, run, debug).

### databases

Connect (PostgreSQL, MySQL, SQLite, TLS, the keychain), the SQL console, results and editing data,
schema tree, DDL, schema diff, query plans, ER diagram, export, the other dialects and non-relational
stores, and what an agent may do per connection. Sources: SPEC-0005, SPEC-0007 to SPEC-0022,
SPEC-0089, SPEC-0093, SPEC-0099, SPEC-0107, SPEC-0108, SPEC-0110, SPEC-0111, SPEC-0116,
SPEC-0164, SPEC-0190 to SPEC-0192, SPEC-0300 to SPEC-0304, SPEC-0310 to SPEC-0312. Blocks:
`Tour` (connect, query, edit a row), `ToolExplorer domain="database"`, `Status` per dialect.

### run-debug

Run configurations and their editor, tests and the results tree, debugging (breakpoints and their
properties, stepping, inline values, evaluate, attach). Sources: SPEC-0039, SPEC-0045, SPEC-0047,
SPEC-0054, SPEC-0087, SPEC-0088, SPEC-0091, SPEC-0127, SPEC-0146, SPEC-0147, SPEC-0178,
SPEC-0194, SPEC-0327. Blocks: `Tour` (set a breakpoint, step, evaluate), `ToolExplorer
domain="debug"` and `domain="execution"`.

### profiling

CPU and allocation profiles, Java Flight Recorder, the timeline and its zoom, attach. Sources:
SPEC-0120, SPEC-0136, SPEC-0250 to SPEC-0252. Blocks: `Tour`, `Screenshot`.

### vcs

Commit with a diff, changelists, branches, merge and rebase, conflicts in the three-way view,
history and blame, stash and cherry-pick, push and pull, commit hooks. Sources: SPEC-0032 to
SPEC-0037, SPEC-0055, SPEC-0063, SPEC-0064, SPEC-0068, SPEC-0084, SPEC-0086, SPEC-0101,
SPEC-0106, SPEC-0109, SPEC-0144, SPEC-0145, SPEC-0230, SPEC-0231, SPEC-0277, SPEC-0335. Blocks:
`Tour` (commit, resolve a conflict), `ToolExplorer domain="git"`.

### http

`.http` files, environments and variables, responses, endpoints. Sources: SPEC-0046, SPEC-0096,
SPEC-0102, SPEC-0103. Blocks: `Tour`, code blocks with the request syntax.

### terminal

Tabs and sessions, shell integration and search, links, the current folder, what an agent may read
(`terminal-read`). Sources: SPEC-0038, SPEC-0062, SPEC-0118, SPEC-0153, SPEC-0161, SPEC-0205 to
SPEC-0207, SPEC-0328. Blocks: `Tour` without a prompt that shows a user or host name.

### remote

SSH hosts and remote projects, the headless backend `ferris-idea serve`, pairing devices, containers
and Kubernetes, Compose, remote debugging, WSL and other hosts. Sources: SPEC-0119, SPEC-0121,
SPEC-0158, SPEC-0240 to SPEC-0243, SPEC-0253, SPEC-0317, SPEC-0318, SPEC-0321, SPEC-0322,
SPEC-0324, SPEC-0325, [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md), ADR-0025.
Blocks: `Command` (serve, pair, container), `FlowDiagram` for the connection path,
`ToolExplorer domain="remote"` and `domain="containers"`. Use neutral example host names
(`build-host.example`).

### team

Project rooms: share, join by link, roles, following, shared runs and terminals, history.
Sources: SPEC-0323, SPEC-0360. Blocks: `Tour` with two windows of made-up people.

### ai

AI Chat and the assistant with your own endpoint or a local model, inline completion, the Agents
tab (Claude Code, ACP agents), approvals and the inbox, rights and the log, sandbox, change sets,
memory, check gates. Sources: SPEC-0138, SPEC-0143, SPEC-0157, SPEC-0160, SPEC-0162,
SPEC-0313, SPEC-0338 to SPEC-0350, SPEC-0357, SPEC-0358, SPEC-0363,
[AI_NATIVE_VISION.md](../architecture/AI_NATIVE_VISION.md) (for what is planned, never written as
present). Blocks: `Tour` (a session from prompt to approved change), `FlowDiagram`,
`ToolExplorer names`. Model and provider names only as examples, without endorsement.

### planning

Tickets, the board views (done: `guides/planning/boards`), the task graph, iterations, the
cockpit. Sources: SPEC-0351, SPEC-0352, SPEC-0359, ADR-0034. Blocks: `Tour`, `ToolExplorer
names`.

### plugins

Installing, updating and removing plugins, what a plugin may do (network capability), plugin
inspections and run configurations; there is no marketplace. Sources: SPEC-0104, SPEC-0126,
SPEC-0156, SPEC-0166, SPEC-0210, SPEC-0211, SPEC-0276, SPEC-0314.

### settings

Layered settings and the dialog, keymaps (recording, conflicts, macOS deviations), themes and
colour schemes, fonts and code style, EditorConfig, compact mode, exchange files to move settings.
Sources: SPEC-0002, SPEC-0028, SPEC-0060, SPEC-0105, SPEC-0129, SPEC-0137, SPEC-0150, SPEC-0165,
SPEC-0303, SPEC-0337, [docs/formats](../formats/README.md). Blocks: `ShortcutFinder`, and a
`SchemaTable` of each exchange file's schema.

### explanation

Every page of this section is written: `agent-calls`, `architecture`, `comparison`, `other-ides`,
`parity`, `privacy`, `remote-model` and `security-and-privacy`. Sources: [ARCHITECTURE.md](../../ARCHITECTURE.md),
[SECURITY_ASSURANCE.md](../architecture/SECURITY_ASSURANCE.md), [SECURITY.md](../../SECURITY.md),
[COMPARISON.md](../COMPARISON.md), ADR-0025, ADR-0026, SPEC-0317, SPEC-0321. Which model or service sees
what, and what it costs, is on `guides/ai/ai-chat`. Blocks: `FlowDiagram`.

### reference

Generated, never typed by hand: MCP tools, keyboard shortcuts, command line. Still to add: the
settings and exchange file formats from the schemas in [docs/formats](../formats/README.md)
(`SchemaTable`), and the capability ids. One sentence per command goes into
`src/data/cli-notes.json`.
