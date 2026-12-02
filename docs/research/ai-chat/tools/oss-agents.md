# Open-source coding agents: chat and agent UI research

**Scope:** Continue, Cline, Roo Code, Aider, Kilo Code, OpenCode, Goose.
**Purpose:** input for the redesign of the Ferris IDEA "AI Chat" tool window (tabs Chat, Agents).
**Source type:** `DOC` (public documentation, changelogs, vendor blogs) plus public GitHub issues and
community comments. No product was installed, decompiled or inspected for this document. All facts
are restated in our own words. All sources were accessed on **2026-12-01**.

**Confidence markers used below:**

- *(unverified)*: one secondary source only, or sources disagree.
- *(possibly outdated)*: the source is older than 2026, or it describes a version that has since been
  replaced.

**Project status at a glance (2026-12-01).** Several of these projects changed course during 2026, and
that changes how much weight their UI deserves:

| Tool | Status | Main surface |
|---|---|---|
| Continue | IDE extension frozen at a final 2.0.0; repo read-only, company moved to cloud agents and CLI checks | VS Code / JetBrains sidebar (legacy), `cn` CLI |
| Cline | Active; rebuilt on an open-source agent SDK (May 2026); Kanban board for parallel agents (Mar 2026) | VS Code sidebar, JetBrains tool window, CLI, browser Kanban |
| Roo Code | Shut down 2026-05-15; repo archived | VS Code sidebar (historical) |
| Aider | Maintenance mode (last feature release Aug 2025, patch Feb 2026); community fork `cecli` | Terminal REPL, watch mode, experimental browser UI |
| Kilo Code | Active; v7 rewrite on an OpenCode-based core (2026); Agent Manager | VS Code sidebar + Agent Manager tab, JetBrains, CLI |
| OpenCode | Active; 2.0 on 2026-10-16, weekly 2.x releases | TUI, desktop app, web, mobile push |
| Goose | Active; donated to the Agentic AI Foundation (Linux Foundation) Dec 2025 | Desktop app, CLI |

Sources: see each section.

---

## 1. Continue

### 1.1 Status

- The `continuedev/continue` README now says the repository is no longer actively maintained and is
  read-only. It names a final 2.0.0 release of the VS Code extension, CLI and JetBrains plugin that
  removed telemetry and authentication. For JetBrains it recommends the CLI instead of the plugin.
- The company moved its focus to "Mission Control" (cloud agents, checks on pull requests) and the `cn`
  CLI. Continue's blog post on this shift is dated February 2026 *(the post itself returned 404 on
  2026-12-01; date from search snippet, unverified)*.
- Lesson for us: Continue's IDE chat UI is a frozen reference point, not a moving target.

### 1.2 Layout and information architecture

- The chat lives in a sidebar webview (VS Code) or tool window (JetBrains). Cmd/Ctrl+L opens it and
  sends the current selection. The FAQ says users often "lose" the sidebar after it has been moved to
  the other side, and it tells them to press Cmd/Ctrl+L to bring it back.
- There are three modes in one selector below the input: **Chat** (no tools), **Plan** (read-only tools)
  and **Agent** (all tools). Cmd/Ctrl+. cycles through the modes.
- A tools icon in the input toolbar opens the per-tool policy list.

### 1.3 States

- **Waiting for permission:** a tool call shows **Continue** and **Cancel** buttons (policy "Ask First",
  the default).
- **Mode not available:** if the selected model or provider does not support tools, the Agent and Plan
  entries show "Not Supported". The FAQ says Agent mode may be greyed out for this reason, and that
  Continue then falls back to tools described in the system message.
- **Tool errors** go back to the model as context items, so the model decides how to go on. They are
  not shown to the user as a blocking error.
- Streaming, empty and cancelled states are not described in the current docs.

### 1.4 Approvals and diffs

- There are three policies per tool: **Ask First** (default), **Automatic** and **Excluded** (the tool is
  never sent to the model). The docs warn against setting tools that are not read-only to Automatic.
  Policies are stored locally per user.
- Edit/apply diffs appear inline in the editor. Cmd/Ctrl+Shift+Enter accepts all and
  Cmd/Ctrl+Shift+Backspace rejects all. When diffs are pending, **Accept All** and **Reject All**
  buttons also appear in the chat. Single changes can be accepted or rejected one by one.
- The CLI uses allow / ask / exclude. Saved choices go to `~/.continue/permissions.yaml`, and the
  `--auto` and `--readonly` mode flags override everything.
- There are no checkpoints or rewind in the IDE extension.

### 1.5 Context attachments

- Selection: Cmd/Ctrl+L (VS Code) or Cmd/Ctrl+J (JetBrains). Opt/Alt+Enter on send includes the active
  file.
- @-providers include `@Files`, `@Terminal` (the last command and its output), `@Git Diff`,
  `@Problems` (diagnostics of the current file) and `@Docs` (indexed documentation sites). Custom
  providers are possible.
- `@Codebase` (embeddings search) is deprecated. The docs now point to agent file tools, rules files and
  MCP instead.
- Rules: `.continue/rules` blocks.

### 1.6 Model selection

- A model dropdown in the chat. Model capabilities (`tool_use`, `image_input`) can be forced in
  `config.yaml`.
- The FAQ maps some HTTP errors to causes, for example a 404 from OpenRouter when the model does not
  support function calling. These mappings live in the FAQ, not in the UI.

### 1.7 Multiple agents

- None in the IDE extension. Parallel and background work moved to cloud agents in Mission Control,
  which can be started from Slack or GitHub.

### 1.8 Errors

- The FAQ covers network and SSL errors, proxies, 404s from providers and indexing failures. Most fixes
  are config edits followed by "Reload Window", so the UI gives little help itself.

### 1.9 Keyboard

- Cmd/Ctrl+L (open chat / add selection), Cmd/Ctrl+. (cycle mode), Cmd/Ctrl+Shift+Enter or Backspace
  (accept or reject all diffs).

### 1.10 Accessibility

- Issue #12326 (opened 2026-05-07) reports the extension as unusable with NVDA. Response action
  buttons (insert, copy, apply) have no labels, the settings panel cannot be operated by keyboard, focus
  order is unpredictable, and status toasts are not announced through live regions. The issue was
  closed automatically as stale in August 2026 because the repository is no longer maintained.

### 1.11 Praise and criticism

- Praised for open configuration (bring your own model, local models) and the free extension.
- Criticised for weak screen reader support (#12326) and fragile key and config handling, for example
  #12842, where a 401 "missing authentication header" was fixed only by putting the key directly into
  the config *(seen on a mirror, unverified)*.

**Sources:**
- https://github.com/continuedev/continue
- https://docs.continue.dev/ide-extensions/agent/how-to-customize
- https://docs.continue.dev/ide-extensions/agent/quick-start
- https://docs.continue.dev/ide-extensions/agent/how-it-works
- https://docs.continue.dev/ide-extensions/chat/context-selection
- https://docs.continue.dev/ide-extensions/edit/quick-start
- https://docs.continue.dev/edit/how-to-use-it
- https://docs.continue.dev/reference/deprecated-codebase
- https://docs.continue.dev/cli/tool-permissions
- https://docs.continue.dev/faqs
- https://docs.continue.dev/mission-control
- https://blog.continue.dev/from-extension-to-mission-control (404 on access)
- https://github.com/continuedev/continue/issues/12326

---

## 2. Cline

### 2.1 Status

- Active. In May 2026 Cline released an open-source agent SDK and rebuilt the CLI and Kanban on it.
  The IDE extensions are being moved to it. Cline describes this as its largest refactor, shipped to
  about 11 million users as a single release that bundled the legacy and new versions.
- Some features were dropped in the move: "Explain Changes" (use "View Changes" instead) and the
  Focus Chain todo list. `.clineignore` is "deprecating soon".

### 2.2 Layout and information architecture

- **VS Code:** a robot icon in the Activity Bar opens a sidebar. It can be dragged to the secondary
  sidebar, and "Cline: Open In New Tab" opens it as an editor tab.
- **JetBrains:** View → Tool Windows → Cline, docked on the right. Cline says the plugin is almost the
  same as VS Code. The main documented difference is terminal output, which appears in collapsible
  "Command Output" sections instead of streaming into the chat. Sources disagree on whether the plugin
  is GA or Early Access *(unverified)*.
- **Panel:** the chat, an input at the bottom, the Plan/Act toggle at the bottom, a settings gear at the
  top right, a **+** button for a new task and a clock button for **History**.
- **Task header:** an estimated cost that updates after each API request, and a context window progress
  bar with ↑ input and ↓ output tokens and the model's capacity (since January 2025).
- **History view:** each entry shows the first prompt, a timestamp and token use, and expands to a
  preview. It has fuzzy search over prompts, responses, code and file names, sorting (newest, oldest,
  most expensive, most tokens, most relevant) and stars. Starred tasks are protected from deletion.
- **Cline Kanban** (research preview, launched around 2026-03-26): a browser board started with
  `npx kanban` or `cline --kanban`. See 2.8.

### 2.3 States

- **Streaming:** the reasoning text streams in.
- **Waiting for approval:** every file edit and terminal command waits for approval, shown as an
  approve (check) or reject (X) control under the proposed change.
- **Command running:** a "Proceed While Running" button lets the agent continue while a long command
  keeps running. Cline's own troubleshooting guide lists cases where this button misbehaves when shell
  integration fails.
- **Checkpoint markers** appear after each tool use (see 2.4).
- **Resume:** reopening a task from History loads the whole conversation, checks the files against the
  checkpoints and continues, even days later.
- **Notifications:** optional OS notifications when approval is needed, and when an auto-approved
  command has been running for 30 seconds.

### 2.4 Approvals, diffs, checkpoints

- **Auto-approve** is checked per tool call, with separate toggles for: read project files, read all
  files, edit project files, edit all files, run safe commands, run all commands, browser, MCP and
  notifications. The "all files" and "all commands" toggles need their base toggle. The model itself
  flags each command with `requires_approval`, and that flag decides between "safe" and "all".
- **YOLO mode** approves everything, including the switch from Plan to Act. The docs call it dangerous.
- **Checkpoints** are snapshots in a shadow Git repository, so the user's own Git history is not
  touched. After each tool use the chat shows a bookmark-style "Checkpoint" marker with:
  - **Compare:** opens the IDE diff viewer for all files changed at that point.
  - **Restore**, with three choices: *Restore Files* (keep the conversation), *Restore Task Only* (drop
    later messages, keep the files) and *Restore Files & Task*.
- Editing an earlier message offers "Restore All", which resets the files to that checkpoint before the
  edited message is sent again.
- Checkpoints can slow down very large repositories and can be turned off.
- Cline presents checkpoints explicitly as the safety net that makes auto-approve acceptable.

### 2.5 Context attachments

- @-mentions through `@` or a **+** button: `@/path/file`, `@/path/folder/` (all files in it),
  `@problems` (the Problems panel), `@terminal` (recent output), `@git-changes`, `@<commit-hash>` (at
  least 7 characters) and `@https://url` (fetched and read). Several mentions can go in one message.
- Drag and drop from the workspace creates mentions. In VS Code, Shift must be held while dragging from
  the OS file manager.
- Images, PDFs, CSV and Excel files are supported. Images need a multimodal model.
- Editor context menu: Add to / Fix with / Explain with / Improve with Cline. Each sends the selection
  with its location.
- Rules: Cline Rules and workflows, shared by the CLI, VS Code and JetBrains.
- Known weak spot: `@terminal` depends on shell integration. The docs list "Shell Integration
  Unavailable" and missing output as common problems.

### 2.6 Model and mode selection

- The **Plan / Act** toggle sits at the bottom of the panel. Plan reads and discusses but does not edit
  or run anything. Act edits and runs. The conversation carries over when switching.
- "Use different models for Plan and Act": each mode keeps its own model, and switching mode switches
  the model.
- In the CLI, Tab toggles Plan/Act and Shift+Tab toggles auto-approve for everything.
- Unavailable models: the docs give no specific UI. API errors appear in the chat (see 2.9).

### 2.7 Context management

- Auto-compact summarises the history when the context window nears its limit.
- The Focus Chain todo list (v3.25) is now deprecated. Cline found it no longer helped enough on top of
  the new harness.

### 2.8 Multiple agents (Kanban)

- Each card is one task with its own **ephemeral Git worktree** and terminal. Gitignored folders such as
  `node_modules` are symlinked from the main checkout, so an agent that writes into them changes the
  main copy.
- A running card shows the agent's latest message or tool call (fed by hooks).
- Opening a card shows the agent's terminal UI and a diff against the base branch. Checkpoints narrow
  the diff to a range of messages. Clicking a diff line adds an inline comment that goes to the agent as
  feedback.
- **Commit** merges the worktree into a commit on the base branch. **Open PR** creates a branch and a
  pull request. The agent does the Git work and resolves conflicts.
- Linked cards start automatically when the card before them is finished (moved to trash). Trashing a
  card removes its worktree, and a resume ID brings the work back.
- Kanban works with any agent: Cline CLI, Claude Code, Codex and OpenCode are listed. It uses
  experimental flags that bypass permissions for more autonomy, which is a notable security trade-off.
- Needs-input signalling and notifications on the board are not documented.

### 2.9 Errors

- The API error docs recommend retry with exponential backoff for 429, 500, 502 and 503. The extension
  respects the provider's `retry-after` header *(community report)*.
- The docs do not describe how errors are styled. The Roo Code fork logged the same problem Cline had:
  rate limit waits looked like errors (see 3.8).

### 2.10 Keyboard

- Few documented shortcuts in the IDE beyond the VS Code commands (Open In New Tab, sidebar toggle). In
  the CLI: Tab for Plan/Act, Shift+Tab for auto-approve.

### 2.11 Accessibility

- Nothing documented. The Roo Code fork had an unannounced `@` menu (see 3.10), which suggests the
  shared webview code had the same gap *(inference)*.

### 2.12 Praise and criticism

- Praised for step-by-step human approval, transparent cost and token display, and checkpoints. Users
  on r/CLine compare it favourably with Roo for robustness and local models *(2025 comments, possibly
  outdated)*.
- Criticised for approval fatigue without auto-approve, terminal integration problems and storage
  growth from checkpoints on large repositories.

**Sources:**
- https://docs.cline.bot/core-workflows/checkpoints
- https://docs.cline.bot/features/auto-approve.md
- https://docs.cline.bot/features/yolo-mode
- https://docs.cline.bot/core-workflows/plan-and-act.md
- https://docs.cline.bot/usage/ide.md
- https://docs.cline.bot/core-workflows/working-with-files.md
- https://docs.cline.bot/features/at-mentions/overview
- https://docs.cline.bot/features/at-mentions/terminal-mentions
- https://docs.cline.bot/features/at-mentions/git-mentions
- https://docs.cline.bot/core-workflows/task-management.md
- https://docs.cline.bot/features/auto-compact
- https://docs.cline.bot/resources/deprecations
- https://docs.cline.bot/troubleshooting/terminal-integration-guide
- https://docs.cline.bot/api/errors
- https://docs.cline.bot/kanban
- https://docs.cline.bot/getting-started/installing-cline-jetbrains
- https://docs.cline.bot/cline-cli/interactive-mode.md
- https://cline.bot/blog/understanding-the-new-context-window-progress-bar-in-cline
- https://cline.bot/blog/introducing-cline-sdk-the-upgraded-agent-runtime
- https://cline.bot/blog/how-we-migrated-11-million-users-to-clines-biggest-refactor
- https://cline.bot/blog/announcing-kanban
- https://cline.bot/blog/cline-for-jetbrains
- https://www.testingcatalog.com/cline-debuts-kanban-for-local-parallel-cli-coding-agents/
- https://github.com/cline/kanban

---

## 3. Roo Code (historical)

### 3.1 Status

- The founder announced the shutdown on 2026-04-21. The extension, cloud and router were shut down on
  2026-05-15 and the GitHub repository was archived the same day. The archived README points users to
  Cline and Zoo Code, and the team moved on to Roomote. Kilo Code started as a Roo fork and carries much
  of this UI on.
- Roo Code is still worth studying because it went furthest with modes, orchestration and auto-approve
  controls among the Cline-family extensions.

### 3.2 Layout

- A sidebar opened from the Activity Bar, which could be moved to the secondary sidebar.
- **Header:** a **+** button (new task, focus input) and a settings gear.
- **Chat history:** messages, actions (edits, commands) and expandable message bodies. File paths open in
  the editor and code blocks have Copy.
- **Above the input:** context-dependent action buttons (approve or reject the proposed action).
- **Left of the input:** the mode dropdown, whose gear opens the Modes tab. The input also has a wand
  button, "Enhance Prompt", which rewrites the request more precisely, optionally using the task history.
- **Status colours:** a spinner while working, red messages for errors, green for success.

### 3.3 States

- Working (spinner), waiting for approval (action buttons), error (red), success (green).
- **Follow-up questions** came with clickable suggested answers. With auto-approve on, the first
  suggestion was picked after a timeout (1–300 s, default 60). Any user action cancelled the timeout.
- **Subtask states** (see 3.7): the parent task is paused while a child runs.

### 3.4 Approvals and checkpoints

- An Auto-Approve dropdown next to the input had a master "Enabled" toggle, All/None chips and tiles
  per category, each with a risk label: read (medium), edit (high), execute approved commands (high),
  browser (medium), MCP (medium-high), switch modes (low), create or complete subtasks (low), answer
  follow-up questions (low).
- **Command allow and deny lists** use prefixes. The longest match wins, and deny wins at equal
  specificity. Dangerous substitution patterns are never auto-approved. Outside-workspace and protected
  files (`.roo/`, `.rooignore`) need their own opt-ins.
- **Write delay:** after an edit, Roo waited (default 1000 ms) for the Problems pane to update before
  continuing, so the model saw fresh diagnostics.
- **Checkpoints** (shadow Git repository): a task checkpoint at the start and a checkpoint before each
  file change, shown in the chat.
  - **View Differences** lists modified, new and deleted files with green and red lines.
  - **Restore Files Only** needs no confirmation, so users can switch between implementations.
  - **Restore Files & Task** asks for confirmation because it cannot be undone.
  - Limits: changes made outside a task are not captured, unsaved editor changes are overwritten,
    nested Git repositories disable checkpoints, and Git is required.

### 3.5 Context attachments

- `@/file`, `@/folder/` (direct children only), images through a file mention, `@problems`,
  `@terminal`, `@<hash>`, `@git-changes`, `@https://…` (fetched as Markdown) and `/commands`.
- The `@` dropdown can be filtered by typing, moved through with the arrow keys and confirmed with Enter.
  Files listed in `.rooignore` are hidden.

### 3.6 Model and mode selection

- Built-in modes: **Code** (default, all tools), **Ask** (read-only), **Architect** (read plus Markdown
  edits), **Debug** and **Orchestrator** (no tools of its own, only delegates). Custom modes are
  possible.
- Switching: the dropdown, slash commands (`/code`, `/ask`, …) or Cmd/Ctrl+. to cycle. Roo could also
  *suggest* a mode switch that the user accepted with a click.
- **Sticky models:** each mode remembers its last model.

### 3.7 Multiple agents (Orchestrator / "Boomerang")

- The Orchestrator splits work into subtasks, each running in a suitable mode with its **own isolated
  history**. Only a summary returns to the parent. The parent pauses while the child runs.
- The UI shows the parent/child hierarchy and lets the user move between active and paused tasks.
- By default, creating and completing each subtask needs approval. Both can be auto-approved.
- This is sequential delegation, not parallel sessions.

### 3.8 Errors

- Issue #7922 (opened 2025-09-12, closed as completed 2026-01-06): during a rate limit backoff, the chat
  showed text that looked like an error. The fix asked for a neutral spinner with a per-second countdown
  and attempt counter ("retrying in N s, attempt k of n"), shown as **one live status row instead of
  repeated messages**, with input disabled, cancel restoring normal input, and accessible, localizable
  text. It shipped as "rate limit countdown UI with neutral loading state".

### 3.9 Keyboard

- Cmd/Ctrl+. cycles modes, and the `@` menu works with the arrow keys and Enter. Little else is
  documented.

### 3.10 Accessibility

- Issue #3186 (May 2025): the `@` context menu appeared on screen but screen readers (VoiceOver, NVDA,
  JAWS) did not announce it, and its items could not be reached. A fix commit was referenced in July
  2025, but the issue was closed as "not planned" in September 2025, with the maintainer saying it
  needed community support.

### 3.11 Praise and criticism

- Praised for configurable modes, the Orchestrator, fine-grained auto-approve and sticky per-mode models.
- Criticised for feeling inconsistent and having a heavy settings surface *(2025 Reddit comments,
  possibly outdated)*. The shutdown left users without a path forward.

**Sources:**
- https://roocodeinc.github.io/Roo-Code/ (archived docs; docs.roocode.com redirects here)
- https://roocodeinc.github.io/Roo-Code/basic-usage/the-chat-interface
- https://roocodeinc.github.io/Roo-Code/basic-usage/using-modes
- https://roocodeinc.github.io/Roo-Code/basic-usage/context-mentions
- https://roocodeinc.github.io/Roo-Code/features/checkpoints
- https://roocodeinc.github.io/Roo-Code/features/auto-approving-actions
- https://roocodeinc.github.io/Roo-Code/features/boomerang-tasks
- https://docs.roocode.com/features/enhance-prompt
- https://github.com/RooCodeInc/Roo-Code/issues/7922
- https://github.com/RooCodeInc/Roo-Code/issues/3186
- https://www.morphllm.com/roo-code
- https://blog.kilo.ai/p/thank-you-roo
- https://axebps-redlib.hf.space/r/CLine/comments/1k24lvx/switched_from_roo_code_to_cline/ (Reddit mirror)

---

## 4. Aider

### 4.1 Status

- The last feature release was v0.86.0 (August 2025), followed by a patch v0.86.2 (February 2026).
  Commits to main stopped around 2026-05-22 *(secondary sources)*. A community fork, `aider-ce`, has
  been renamed `cecli`.
- Aider is the reference for a **terminal-first, Git-first** workflow, not for GUI layout.

### 4.2 Layout

- A single REPL in the terminal, with no panels or tabs. The prompt shows the mode: `>` for code,
  `ask>` and `architect>`.
- **Watch mode** (`--watch-files`): the user writes comments ending in `AI!` (make the change) or `AI?`
  (answer a question) in any editor. Aider collects them, makes the change and removes the comments.
  Follow-ups (`/undo`, `/tokens`, …) happen in the terminal. In effect, the editor itself becomes the
  input field.
- An experimental browser UI (`aider --browser`) exists with few documented features.

### 4.3 States

- Working: a streaming response in the terminal. Ctrl-C interrupts safely and keeps the partial answer.
- **Confirmation prompts** are inline yes/no questions with a default, for example whether to add command
  output (with its token count) to the chat. `--yes-always` answers all of them. Shell commands
  suggested by the model are a special case that needs an explicit yes. A reported bug in 0.86.2
  treated a closed stdin as "yes" *(third-party, unverified)*.
- Done: optional desktop notification (`--notifications`) when the response is complete and aider waits
  for input: terminal-notifier or AppleScript on macOS, notify-send on Linux, a PowerShell box on
  Windows, or a custom command.

### 4.4 Approvals, diffs, undo

- There is no approval before an edit. Aider writes the files and **commits every edit** with a generated
  Conventional Commits message, adding "(aider)" to the author and committer names.
- Uncommitted user changes are committed separately before aider edits a file, so the user's work and
  the AI's work stay apart.
- `/diff` shows the changes since the last message. `/undo` drops the last aider commit. `/commit`
  commits outside edits. `/git` runs raw Git commands.
- The trade-off: Git history is the checkpoint system. It is simple and robust, but it fills the history
  unless squashed, and it needs a Git repository (aider offers to create one).

### 4.5 Context attachments

- Explicit file set: `/add` and `/drop` for editable files, `/read-only` for reference files. A repository
  map gives the model an overview of everything else.
- `/paste` (clipboard image or text), `/web <url>` (fetched as Markdown), `/run` and `/test` (shell output
  into the chat; `/test` adds it only on failure), `/voice` (dictation) and `/copy-context`.
- `/tokens` shows the context use per item. The docs say most models lose focus above roughly 25k
  tokens and advise keeping the file set small.

### 4.6 Model and mode selection

- Modes: **code**, **ask**, **architect** and **help**. A slash prefix applies to one message only, and
  `/chat-mode` makes the choice stick.
- **Architect/editor:** a strong reasoning model proposes the change, and a second editor model turns it
  into file edits. This costs two requests.
- `/model` switches the main model. A cheaper "weak model" writes commit messages.

### 4.7 Multiple agents

- None. One process per terminal.

### 4.8 Errors

- Edit failures are reported as "failed to apply edit to <file>". The docs blame models that ignore the
  edit format and suggest fewer files, a stronger model, the `whole` edit format or architect mode.
- Token limit errors show input tokens against the context window, output tokens against the output
  limit, and a marker for which limit was exceeded, followed by concrete advice (`/drop`, `/clear`,
  smaller changes). This is a good model of human-readable error text.

### 4.9 Keyboard

- Emacs-style line editing by default (Ctrl-R history search, Ctrl-P/N) or `--vim`. Multiline input with
  `{ … }` or Meta-Enter. Ctrl-X Ctrl-E opens the prompt in an external editor.

### 4.10 Accessibility

- Nothing documented. A plain linear terminal stream is generally easier for screen readers than a
  full-screen TUI *(general knowledge; research on blind programmers names terminal scrolling as a pain
  point)*.

### 4.11 Praise and criticism

- Praised for Git-native safety (every change is one commit), low overhead, precise context control and
  a quick round trip.
- Criticised for stalled development and for having no plan, approval or diff review before writing.

**Sources:**
- https://aider.chat/docs/usage/commands.html
- https://aider.chat/docs/usage/modes.html
- https://aider.chat/docs/git.html
- https://aider.chat/docs/usage/watch.html
- https://aider.chat/docs/usage/notifications.html
- https://aider.chat/docs/usage/browser.html
- https://aider.chat/docs/troubleshooting/edit-errors.html
- https://aider.chat/docs/troubleshooting/token-limits.html
- https://aider.chat/docs/faq
- https://pypi.org/project/aider-ce/0.93.2.dev0/
- https://rywalker.com/research/aider
- https://nextfuture.io.vn/blog/aider-chay-lenh-shell-khong-can-xac-nhan-khi-stdin-dong (stdin bug report, unverified)
- https://arxiv.org/abs/2506.13270v2 (screen reader programmers and AI assistants)

---

## 5. Kilo Code

### 5.1 Status

- Active. Version 7 (2026) is a complete rewrite of the VS Code extension on the same portable core as
  the Kilo CLI, which is based on an OpenCode server. Sessions and settings are shared between the CLI
  and the extension.
- A JetBrains "multi-agent control room" was announced on 2026-09-01.
- The v7 rollout was rough. Users reported freezes, memory use and lost features and asked for v5 back,
  and Kilo admitted it shipped too fast. A "human in the loop" update (2026-05-15) restored diff review
  before approval.

### 5.2 Layout

- **Sidebar chat:** several Kilo tabs can be open, each an independent agent. A **context progress
  graph** at the top of the chat shows activity bars, a context window bar (used, reserved, available)
  and token counts per turn. It can be collapsed.
- **Agent Manager:** a full editor tab (Cmd/Ctrl+Shift+M) with:
  - A worktree list in collapsible, colour-coded **sections**, each item showing its name and a PR badge.
  - Several **session tabs** per worktree (Cmd+Alt+Left/Right).
  - Optional panels: diff/review, terminal, a Documents inspector (Markdown preview), a read-only
    **Subagents inspector** (child transcripts) and a Browser panel.
  - A session dock with a background-agent row.
- **Unified Changes panel:** workspace and session changes in one panel with a source dropdown. The
  sidebar badge shows the session's added and deleted line counts.

### 5.3 States

- Busy, retrying, waiting (pending question or permission), stopped. **Cancel** asks the agent to stop
  cooperatively, and **Stop** ends the session by force and marks it stopped.
- Background subagents: running, completed, cancelled, failed.
- **A session that waits for a question or permission refuses new prompts** until it is answered.
- **PR badge colours:** grey (draft), purple (merged), red (closed or checks failing), pulsing yellow
  (changes requested or checks pending), green (open and clean).
- **Reasoning blocks** stay expanded by default, and terminal blocks can be collapsed (since 2026-05).
- Stuck permission prompts now show an error instead of leaving disabled buttons.

### 5.4 Approvals, diffs, checkpoints

- **Permissions** per tool are Allow / Ask / Deny, with shell commands covered by the `bash` tool
  permission. The old command allowlist was removed. Custom agents can carry their own permissions.
- The **permission dock** in the Agent Manager offers approve once, approve always and deny.
- **Auto-approve toggle** in the prompt controls, kept across restarts.
- **Diff before approval:** patch operations show their diff in the permission prompt (restored in May
  2026), with side-by-side as the default. Generated and very large files stay collapsed. Open issues
  include long diffs taking too much vertical space (#9730) and step-level restore (#8378).
- Each message that changed files has a **diff badge** that opens the Diff Viewer.
- **Snapshots** (Git based) are taken before and after edits:
  - Hovering over a user message shows **Revert to here** (disabled while the agent runs).
  - A banner at the bottom then shows the number of reverted messages and a per-file list of undone
    changes with counts, and it says that sending a new message makes the revert permanent.
  - **Redo** steps forward one message, and **Redo All** restores everything.
  - If files could not be restored, the banner says only the conversation was rewound and why
    (snapshots off, with an **Enable snapshots** button, or no checkpoint for that range).
  - Revert works per user message, not per step.
- **Agent Manager review:**
  - The diff against the parent branch can be scoped to Branch, Staged, Unstaged or Session, in unified
    or split view.
  - Line-level review comments can be sent to the agent in one batch (with path, line and code) or
    posted to GitHub.
  - **Apply to local** copies a worktree's changes onto the local checkout and opens a dialog for any
    conflicts.
  - PR merge controls include **Fix with Kilo** for conflicts.

### 5.5 Context attachments

- `@file` (dragging from the Explorer inserts mentions), `@terminal` (up to 500 lines or 50,000
  characters), `@git-changes`, **Past chats** (another session's history), **Worktrees** (Agent Manager
  only: path, branch, base branch and metadata) and **Model** (`@provider/model` asks for a model for a
  subagent without changing the current session's model).
- Images: Shift-drag from the OS file manager.
- No `@problems`. Diagnostics go through the lightbulb actions "Explain/Fix with Kilo Code" instead.

### 5.6 Model and mode selection

- "Modes" were renamed **Agents** (Code, Plan, Debug, plus custom ones). Each agent can have a default
  model.
- The **model picker** is a dropdown with an expand button for a full view showing price per million
  input and output tokens, context size and capabilities. Models can be starred as favourites, which
  replaced the old profiles.
- Typing "free" filters to free models, and an "Auto Free" tier routes to the best available free model.
- Credits: personal and organisation balances are separate. A low-balance warning can mean the user is
  in the wrong environment, which the docs explain but the UI apparently does not *(unverified)*.
- If a small background model is unavailable, Kilo falls back to the main model, which can cost money
  without the user noticing.

### 5.7 Multiple agents

- **Agent Manager:** each task in its own Git worktree under `.kilo/worktrees/`, created with Cmd/Ctrl+N
  (branch name, first message) or Cmd/Ctrl+Shift+N (immediately from the default branch). Existing
  branches, PR URLs or worktrees can be imported. Setup scripts run on creation and `.env` files are
  copied.
- **Multi-version mode:** the same prompt runs up to four times, in separate worktrees and optionally on
  different models, and the results are compared side by side.
- One terminal per session (Cmd+/), plus run and setup scripts (Cmd+E).
- Sessions in the same worktree share files, so writes need coordination. Closing a managed worktree
  deletes its folder and branch.
- **Notifications:** sound, VS Code notification and OS notification for "turn finished" and "needs
  input". All three are off by default and each decides on its own: the OS notification shows only when
  the window is not focused, and the VS Code notification only when the session is not visible.
- JetBrains: one agent server for the main workspace and all its worktrees. "Continue in Worktree" moves
  a running conversation and its uncommitted changes into a new worktree. "Open in New Frame" opens a
  worktree for full debugging.

### 5.8 Errors

- No dedicated documentation. Stuck permission prompts now show errors (May 2026). Billing problems are
  explained in the FAQ rather than in the UI *(unverified)*.

### 5.9 Keyboard

- Agent Manager: Cmd+Shift+M (open), Cmd+N / Cmd+Shift+N (new worktree), Cmd+T (new session tab),
  Cmd+W (close), Cmd+D (diff panel), Cmd+/ (terminal), Cmd+E (run script), Cmd+1…9 (jump by index) and
  **Cmd+Shift+/ (show all shortcuts)**.

### 5.10 Accessibility

- Nothing documented.

### 5.11 Praise and criticism

- Praised for the Agent Manager as a "control room": worktrees, PR badges, line comments sent back to
  the agent, multi-model comparison.
- Criticised for the v7 regressions (freezes, memory, lost features, generic labels such as "general
  agent", forced history migration), for diffs shown only after approval (fixed), and for long diff
  blocks.

**Sources:**
- https://kilo.ai/docs/automate/agent-manager
- https://kilo.ai/docs/code-with-ai/platforms/vscode/whats-new
- https://kilo.ai/docs/code-with-ai/agents/context-mentions
- https://kilo.ai/docs/code-with-ai/features/checkpoints
- https://kilo.ai/docs/customize/agent-permissions
- https://kilo.ai/docs/getting-started/settings/notifications
- https://kilo.ai/docs/getting-started/faq/credits-and-billing
- https://kilo.ai/docs/code-with-ai/agents/free-and-budget-models
- https://blog.kilo.ai/p/we-are-so-back-human-in-the-loop
- https://blog.kilo.ai/p/kilo-for-jetbrains-a-multi-agent-control-room
- https://blog.kilo.ai/p/new-vs-code-week-two
- https://blog.kilo.ai/p/new-vs-code-week-three
- https://blog.kilo.ai/p/we-completely-rebuilt-the-kilo-vs-code-extension/comments
- https://dev.to/kilocode/completely-rebuilt-the-kilo-code-extension-for-vs-code-join-the-beta-test-11g7
- https://www.producthunt.com/p/kilocode/kilo-code-v7-for-vs-code

---

## 6. OpenCode

### 6.1 Status

- Very active. OpenCode 2.0 launched on 2026-10-16 with background agents, "Code Mode" (agents write
  scripts that combine MCP and OpenAPI calls), stable TUI plugins and a shared local background service
  for the terminal, desktop and web clients. 2.x releases followed every few days through November 2026.
- The docs exist in V1 and V2 versions with different keybind names. The notes below follow V2 unless
  stated otherwise.

### 6.2 Layout

- **TUI:** a timeline with a composer at the bottom, **tabs** (Ctrl+Tab and Ctrl+Shift+Tab, Ctrl+X W to
  close, Ctrl+Shift+T to reopen), a command palette (Ctrl+P) and a recent sessions and projects picker
  (Ctrl+O). Directories in one Git repository, including worktrees, count as one project.
- **Desktop:**
  - Window tabs that persist across restarts (since 1.18, July 2026) and a sidebar toggle for vertical
    tabs.
  - A session details menu in the header.
  - Side panel tabs (Cmd+1…9, Shift+Cmd+[ and ]).
  - An **Inbox** sidebar with a "Working" shelf, grouping of unread sessions, pins, a collapsible archive
    and a **"Needs attention"** group that also catches archived sessions waiting for input.
  - An experimental Recent sessions sidebar.
- **Mobile push** notifications carry the question, answer, error or permission details (2.4.3).

### 6.3 States

- Working, with an activity pulse on vertical tabs. Background activity has a pill or menu listing
  running subagents and shells.
- **Waiting for input:** questions (answerable with number keys) and permission prompts. Permission
  prompts from a subagent show while the user views that subagent and reappear after a reload.
- **Unread:** a dot on tabs and side panel tabs, plus "Mark as read" and "Mark as unread" in menus. An
  unread mark stays until the session is visited again.
- **Failed:** failed-run indicators on tabs and an error card in the timeline. Execution failures before
  the first model step are now shown (2.2.1).
- **Steering and queueing:** Enter while the agent works steers the running session, and Ctrl+X Enter
  queues a prompt.
- **Side question:** `/btw` asks something without adding it to the conversation, and its answer gets an
  unread dot if it finishes in a hidden tab.

### 6.4 Approvals, diffs, undo

- **Rule-based permissions:** each rule has an action, a resource pattern and an effect
  (allow / deny / ask). The last matching rule wins, and with no match the answer is ask.
- A shell scanner (Bash, Zsh, sh, PowerShell) checks every subcommand and every `cd` target. Commands
  it cannot analyse need approval as a whole.
- The **ask prompt** offers:
  - **once**
  - **always**, which saves the proposed patterns as project-scoped allow rules that never override a
    deny
  - **reject**, which also rejects *every other pending request in that session*, optionally with
    feedback for the model.
- The base policy allows almost everything but asks before reading `.env` files. The Plan agent denies
  edits. Paths outside the project are allowed by default (`external_directory`), which is a weak
  default worth noting. Organisation policies can only deny, never grant.
- Edit and patch diffs are drawn in the TUI.
- **Undo/redo:** `/undo` (Ctrl+X U) reverts the last user message and the work after it and puts that
  prompt back in the composer for editing. `/redo` restores it. Sending a new prompt accepts the revert.
  The desktop app can rewind or **fork** from any message (2.2.0). V1 docs say undo uses Git, so the
  project must be a repository.

### 6.5 Context attachments

- `@` searches and attaches files, with optional line ranges (`@src/auth.ts#20-45`).
- `!` at the start of an empty prompt opens a shell mode whose output stays in the session.
- `/editor` (Ctrl+X E) opens the prompt in `$EDITOR`. Clipboard paste uses Ctrl+V, with an error if the
  clipboard cannot be read.

### 6.6 Model and mode selection

- Primary agents **Build** (default) and **Plan**, switched with `/agents` (Ctrl+X A) or Shift+Tab to
  cycle.
- `/models` (Ctrl+X M), with F2 cycling recent models.
- A session stores its model separately from its agent.
- **Plan and quota limits shown where they block** (2.1.2–2.2.2): free-limit notices show the reset
  time, `/connect` and `/models` actions, and **restore the submitted prompt**. The desktop app adds
  reset details, an account link and a composer tray for usage limits.
- A June 2026 issue (#32391) shows the earlier state: a quota error appeared as "retrying in 61722s",
  which confused the user.

### 6.7 Multiple agents

- **Subagents** (General, Explore, custom ones) run in background **child sessions**, and the parent gets
  a report when a child goes idle.
- 2.0 lets the primary agent keep working while subagents and shell commands run.
- Subagent sessions show the parent's side panel tabs, and Home / End / Ctrl+G jump within them.
- Desktop worktree pickers: Cmd+Alt+O (worktree), Cmd+Alt+B (base branch).
- **Attention signalling:** the Windows taskbar shows session progress and the number of sessions that
  need the user, and flashes when a permission or question waits. Notifications say what is being asked
  and clear once answered. Sounds and notifications for questions can be configured on their own.

### 6.8 Errors

- Structured session errors carry `retryAfterMs` so clients can show provider retry timing (2.1.2).
- Earlier issues: quota errors with retry times in hours (PR #26369 suggests failing fast instead),
  rate limits misread as context overflow (#13015), and provider-specific rate limit formats not
  recognised (#15858).
- Loading and offline failures in previews, file search and diffs now show an error instead of an empty
  result (2.2.6).

### 6.9 Keyboard

- A leader key (default Ctrl+X) plus chords, all remappable in `tui.json` and disableable with
  `"none"`.
- PageUp and PageDown page the timeline from the composer.
- Desktop: number keys answer questions, and holding the modifier shows tab numbers.

### 6.10 Accessibility (from the changelog, Oct–Nov 2026)

- A **Reduce motion** setting. Dialogs focus their most useful control, and searchable pickers open with
  the search field focused.
- One consistent focus ring that does not appear after mouse clicks. Focus moves to the next item when
  the focused item is removed. Invisible or oversized Tab stops were removed.
- **Screen readers no longer skip a reply while it is still streaming** (2.4.2). Menus, tooltips and
  toasts opened from dialogs are reachable. The inbox no longer announces sessions that are already
  running as "working" on load.
- All 35 non-default themes were tuned to WCAG 2.2 contrast (2.4.3). Mobile targets are 44 px.

### 6.11 Praise and criticism

- Praised for speed and short round trips, a clean TUI, free model choice and the shared service across
  TUI, desktop, web and mobile.
- Criticised on Hacker News for memory use (about 1 GB cited), feature overload ("too much GUI in a
  TUI") and fast releases that break features (March 2026 thread).

**Sources:**
- https://opencode.ai/docs/cli/tui/
- https://opencode.ai/v2/docs/cli/tui/
- https://opencode.ai/v1/docs/tui/
- https://opencode.ai/docs/cli/keybinds/
- https://opencode.ai/docs/permissions/
- https://opencode.ai/docs/agents/
- https://opencode.ai/changelog
- https://raw.githubusercontent.com/sst/opencode/dev/CHANGELOG.md (entries v2.1.2–v2.4.3, 2026-10-21 to 2026-11-29)
- https://alternativeto.net/news/2026/10/opencode-2-0-officially-launches-with-background-agents-code-mode-and-a-rebuilt-api/
- https://thenewstack.io/opencode-2-shared-service/
- https://github.com/anomalyco/opencode/issues/32391
- https://github.com/anomalyco/opencode/issues/13015
- https://github.com/anomalyco/opencode/pull/15858
- https://news.ycombinator.com/item?id=44482504
- https://hacker-news-nextjs.vercel.app/item/47460525 (mirror of HN item 47460525)

---

## 7. Goose

### 7.1 Status

- Block contributed Goose to the Agentic AI Foundation (Linux Foundation) at its founding on 2025-12-09.
  The repository moved to the `aaif-goose` organisation in April 2026 *(single source)*.
- Goose ships a desktop app and a CLI. It is a general agent built on MCP extensions, not only a coding
  tool.

### 7.2 Layout

- **Desktop sidebar** with Home, Chat, Recipes, Apps, Scheduler, Extensions and Settings. Its style
  (tiles or list), position (any window edge), behaviour (push or overlay) and items (reorder, hide) can
  be changed. Its open or closed state is remembered.
- **Chats section:** the 10 most recent sessions, with **status icons: a spinning blue icon for
  processing, a green dot for a finished task the user has not looked at yet, a red dot for an error.**
- **Session History** ("View All") offers cross-session search (limited to the 10 most recent matching
  messages), plus rename, duplicate, export (JSON or Markdown), import and delete. Delete is permanent
  and also removes the session from the CLI.
- **Each session has its own working directory**, set with a switcher at the bottom. Sessions open in the
  same window or a new one.
- **Bottom toolbar:** working directory, extensions, model and permission mode.

### 7.3 States

- Processing, finished-but-unseen, error (see the icons above).
- **Queued messages:** Enter while Goose works adds the message to a queue that can be edited,
  reordered by dragging, sent at once, deleted or cleared.
- **Interrupt:** clicking Send interrupts the current task, and words such as "stop" or "wait" halt it
  when typed in the right place. The CLI uses Ctrl+C.
- **Waiting for approval:** Allow / Deny buttons on a tool call (Manual and Smart modes).

### 7.4 Approvals and rewind

- **Permission modes:** Completely Autonomous (the default), Manual Approval and Smart Approval. Smart
  Approval auto-approves low-risk actions and asks for others, with the risk rating made by the LLM
  provider on a best-effort basis. Some docs also list a Chat-only mode *(docs disagree)*.
- Each session has its own mode. Changing the default affects new sessions only. Mid-session switching
  uses the mode button in the bottom bar or `/mode`.
- **Per-tool overrides** (Manual and Smart only): Always Allow, Ask Before, Never Allow, set per
  extension and tool.
- The **default is fully autonomous**, which is the opposite of Cline, Continue and Roo.
- There are no file checkpoints. Editing a past message offers **Edit in Place** (later history is
  deleted for good) or **Fork Session** (a new "(edited)" session; the original stays). Cmd/Ctrl+Enter
  forks.

### 7.5 Context attachments

- Drag and drop files, a file browser button, a pasted path, or `@` for quick file search.
- Voice dictation with local or cloud providers. Saying "submit" sends the message.
- Recipes (YAML) package instructions, extensions and parameters. Context recall across sessions needs
  the Chatrecall extension.

### 7.6 Model selection

- A model switcher in the toolbar, but the docs say the change applies to new sessions. The CLI cannot
  change the model mid-session. A `/model` command was added later *(release notes, unverified
  scope)*.
- For 429 errors the docs recommend upgrading the provider plan or routing through OpenRouter. For 401
  errors or exhausted credits they recommend checking the provider dashboard and running
  `goose configure` again. These are documentation fixes, not UI help.

### 7.7 Multiple agents

- Several sessions can run in parallel in one window. The status icons are the needs-attention signal.
- Subagents and sub-recipes can run in parallel, with a fixed cap of 10 concurrent workers. They cannot
  nest. Subagents time out after 5 minutes (default) and return no output if they fail. Parallel
  sub-recipes are experimental.
- A Scheduler can run recipes on a schedule.

### 7.8 Errors

- The red dot marks a failed session in the sidebar. The in-chat error format is not documented.

### 7.9 Keyboard

- Cmd/Ctrl+N (new session in the current directory), Cmd/Ctrl+T (new session in this window), Cmd/Ctrl+O
  (pick a directory), Cmd/Ctrl+/ (toggle the sidebar), Cmd/Ctrl+F (search), Cmd/Ctrl+Opt+Shift+G
  (Quick Launcher). All can be changed in Settings → Keyboard.

### 7.10 Accessibility

- Nothing documented.

### 7.11 Praise and criticism

- Praised for being general purpose and MCP-native, with recipes, a scheduler and a clear status
  vocabulary in the sidebar.
- Criticised because the autonomous default trusts the LLM to judge risk, and because 10 recent chats is
  a small window for heavy users.

**Sources:**
- https://goose-docs.ai/docs/guides/managing-tools/goose-permissions
- https://goose-docs.ai/docs/guides/managing-tools/tool-permissions
- https://goose-docs.ai/docs/guides/sessions/session-management
- https://goose-docs.ai/docs/guides/sessions/in-session-actions
- https://goose-docs.ai/docs/guides/desktop-navigation
- https://goose-docs.ai/docs/guides/handling-llm-rate-limits-with-goose
- https://goose-docs.ai/docs/troubleshooting/known-issues
- https://goose-docs.ai/blog/2025/09/26/subagents-vs-subrecipes
- https://goose-docs.ai/docs/guides/context-engineering/subagents
- https://goose-docs.ai/docs/tutorials/subrecipes-in-parallel
- https://block.github.io/goose/docs/guides/goose-permissions
- https://github.com/aaif-goose/goose/releases
- https://linuxfoundation.org/press/linux-foundation-announces-the-formation-of-the-agentic-ai-foundation
- https://latent.space/wiki/aaif/

---

## 8. Cross-tool comparison

| Aspect | Continue | Cline | Roo Code | Aider | Kilo Code | OpenCode | Goose |
|---|---|---|---|---|---|---|---|
| Default approval | Ask First | Ask (per category) | Ask (per category) | None (commit per edit) | Ask (per tool) | Allow, except `.env` reads | Autonomous |
| Approval granularity | per tool | per category + model-flagged commands | per category + prefix allow/deny | yes/no prompts | per tool, once/always/deny | pattern rules, once/always/reject-all | per tool, mode-wide |
| Rewind | none | checkpoint: files / task / both | checkpoint: files / files+task | `/undo` Git commit | revert per message + redo + banner | undo/redo, fork from message | edit in place / fork |
| Diff review | inline editor diff, accept/reject all | IDE diff via Compare | View Differences | `/diff` | Diff badge, Changes panel, Agent Manager review with line comments | TUI diffs, desktop review | – |
| Parallel work | none in IDE (cloud) | Kanban board + worktrees | sequential subtasks | none | Agent Manager + worktrees + multi-version | tabs, background subagents, Inbox | parallel sessions, subagents (≤10) |
| Needs-input signal | – | OS notification | – | OS notification when done | sound / VS Code / OS, by focus and visibility | Inbox "Needs attention", unread marks, taskbar, push | sidebar dots (blue/green/red) |
| Model per mode | – | Plan/Act models | sticky per mode | architect + editor | per agent default | per agent / session | per session (new sessions) |
| Documented a11y work | open bug, unfixed | none | open bug, closed | none | none | many fixes (2.2–2.4) | none |

---

## 9. Takeaways for Ferris IDEA

### 9.1 Adopt

1. **One status vocabulary in every list.** Goose's sidebar (spinning = working, green = finished but
   unseen, red = error) and OpenCode's Inbox (Working, unread, Needs attention, archived but waiting)
   show that the Agents tab needs a small fixed set of states, each shown with an icon *and* text:
   working, needs input, finished-unread, failed, stopped. A session waiting for input should sort to
   the top of the list. Archived sessions that still wait must not disappear (OpenCode 2.4.2).
2. **"Needs input" decides how loud a notification is.** Kilo's three channels decide independently: an
   OS notification only when the IDE window is not focused, an in-IDE notification only when the session
   is not visible. Notifications should name what is being asked and clear themselves once answered
   (OpenCode 2.4.0). In Ferris IDEA this maps to the tool window stripe badge, the IDE notification and a
   macOS user notification.
3. **Block new prompts while a session waits for an answer** (Kilo), but allow **queueing** and
   **steering** (Goose, OpenCode). The input should say clearly which of the three will happen.
4. **Rewind with explicit scope.** Cline's three restore options (files / conversation / both) and Kilo's
   revert banner are the best patterns found. The banner should list the files undone with line counts,
   say "send a new message to make this permanent", offer Redo, and *say plainly when only the
   conversation was rewound and why*. Restoring the conversation alone can skip confirmation. Anything
   that deletes history needs a confirmation (Roo).
5. **Shadow snapshots, not the user's Git history**, for checkpoints (Cline, Roo). Aider's commit per
   edit is robust but pollutes history. It can be an option, never the default.
6. **Show the diff in the approval itself** (Kilo learned this the hard way in May 2026): show the diff
   before the user approves, side by side by default, collapse generated or huge files, and cap the
   height of long diff blocks.
7. **Permission choices: once / always (project-scoped) / reject.** OpenCode's model, where "always" saves
   a narrow pattern rule that never overrides a deny, and organisation policy can only deny, fits ADR-0012
   (security first). Shell approval should check every subcommand (OpenCode's scanner) instead of
   trusting the model's own `requires_approval` flag (Cline).
8. **Treat rate limits and quota waits as a status, not an error.** Show one live row with a countdown,
   the attempt number and a cancel action, in neutral styling, never repeated messages (Roo #7922).
   Quota waits measured in hours should fail fast and show the reset time and actions ("switch model",
   "connect account"). **Restore the submitted prompt** so nothing is lost (OpenCode 2.1.2–2.2.2).
9. **Human-readable errors with the numbers.** Aider's token-limit message (input against window, output
   against limit, which one was exceeded, what to do) is the model to follow. Raw provider text belongs
   in an expandable details section.
10. **Per-mode or per-agent model memory** (Roo sticky models, Cline Plan/Act models, Kilo per-agent
    defaults), with the price and context size visible in an expanded model picker (Kilo). When a model
    cannot do tools, say so on the mode itself ("Not supported with this model": Continue), never hide
    the mode silently.
11. **Context usage visible but quiet:** a thin context bar with ↑/↓ tokens (Cline) or a collapsible
    per-turn graph (Kilo). The cost estimate should be marked as an estimate.
12. **Rich, typed `@` mentions** with the IDE's own sources: file with line range (`#20-45`, OpenCode),
    folder, problems, terminal output (capped by size, as in Kilo's 500 lines / 50k characters), Git
    changes, commit, URL, past chat, and the editor selection through a shortcut. Prefer IDE data
    (Problems view, run console) over fragile shell integration (Cline's main terminal complaint).
13. **Worktree-isolated parallel agents with review in the IDE** (Kilo Agent Manager, Cline Kanban): one
    worktree per agent, a diff against the base branch with Branch / Unstaged / Session scope, line
    comments sent back to the agent in one batch, "Apply to local" with a conflict dialog. Show the
    shared-folder risk (Kanban's symlinked `node_modules`) instead of hiding it.
14. **Subagent transparency:** a read-only child transcript (Kilo's Subagents inspector, OpenCode's child
    sessions) and permission prompts from a child shown in the parent's context.
15. **Keyboard first:** every action gets a shortcut, plus a "show all shortcuts" overlay (Kilo
    Cmd+Shift+/), number keys for answering questions, Cmd+1…9 for sessions, and a dedicated shortcut to
    jump to the session that needs input. All remappable through the IDE keymap.
16. **Accessibility from the start.** OpenCode's 2.2–2.4 fixes give a checklist:
    - streamed replies must be readable while streaming, not skipped
    - status changes are announced once, not again on load
    - one consistent focus ring
    - focus moves sensibly when an item is removed
    - no invisible Tab stops
    - dialogs focus their most useful control
    - Reduce motion
    - WCAG 2.2 contrast in every theme.

    Every icon button needs an accessible name. Continue #12326 and Roo #3186 (unannounced `@` popup)
    are exactly the failures to avoid.
17. **Fork from any message** as a safe alternative to destructive editing (Goose, OpenCode desktop).
18. **Side questions that do not pollute the context** (OpenCode `/btw`) are a cheap, useful feature.

### 9.2 Avoid

1. **Autonomous by default** (Goose) or allow-all base policies (OpenCode lets agents reach outside the
   project by default). Under ADR-0012 the default is "ask" for writes, shell and anything outside the
   project.
2. **Model-judged risk as the only gate** (Goose Smart Approval, Cline's `requires_approval` flag). It can
   be a hint in the prompt, never the deciding factor.
3. **YOLO switches without friction or scope.** If offered at all, make them per session, visible as a
   persistent banner, and never let them cover mode transitions silently.
4. **Bypassing permissions to run parallel agents** (Cline Kanban's experimental flags). Parallel agents
   must use the same permission engine and the same approval surface.
5. **Error styling for waits**, repeated retry messages, and countdowns in raw seconds ("61722s"). Format
   durations and give the reason.
6. **Rewrites that drop users' history or features** (Kilo v7) and features that are quietly withdrawn
   (Cline's Focus Chain, Explain Changes). Plan migration of stored sessions from day one.
7. **Overloaded surfaces** ("too much GUI in a TUI", OpenCode on HN). Roo's settings sprawl and dozens of
   toggles fall into the same trap. Keep the Chat tab simple and put depth in the Agents tab and in
   settings.
8. **Losing the panel:** Continue's FAQ has to explain how to find a sidebar that was moved. The tool
   window must always be reachable through a shortcut and the stripe.
9. **Unlabelled icon-only buttons and popups without screen reader announcements** (Continue, Roo).
10. **Hard-coded small history windows** (Goose shows the 10 most recent chats, and search returns at most
    10 hits). Provide a searchable, paged history with stars (Cline's history view, including sorting by
    cost and tokens).
11. **Silent cost fallbacks** (Kilo falling back to a paid main model when the small model is missing).
    Any switch to a model that costs money must be visible.
12. **Depending on shell integration for context** (Cline's `@terminal` problems). Use the IDE's own
    terminal and run console buffers.

### 9.3 Possible IMP entries (proposals for `docs/specifications/IMPROVEMENTS.md`)

These cover weaknesses observed in *other* tools. Whether they become deviations depends on what the
reference IDE does, which is outside the scope of this document.

- A neutral rate limit and quota status row with a countdown, reset time and restored prompt.
- A revert banner that states its scope (files, conversation or both) and the reason when files could
  not be restored.
- A needs-input signal whose channel depends on focus (stripe badge, IDE notification, OS notification).
- A screen reader checklist for streamed chat output.

---

*Compiled 2026-12-01 from public sources only. No product was installed or inspected. Facts were
paraphrased, and the only short quoted fragments are single words, short labels and UI strings named
as such.*
