# Claude Code and OpenAI Codex: agent chat surfaces

Research input for the redesign of the Ferris IDEA **AI Chat** tool window (tabs *Chat* and
*Agents*). Source type `DOC` (public vendor documentation) plus public community sources (GitHub
issues, vendor forums, third-party blogs). Everything below is written in our own words; no
images were copied. All sources were accessed on **2026-12-01** unless noted otherwise.

Reading guide:

- **[uncertain]** marks a fact that comes from a third-party source, a forum post, or a page that
  looked inconsistent or in flux.
- **[may be outdated]** marks a fact tied to a version, a preview feature, or a product area the
  vendor was visibly restructuring at the time of access.
- Both vendors ship very often (Claude Code version numbers in the docs are around v2.1.3xx;
  Codex documentation moved from `developers.openai.com/codex` to `learn.chatgpt.com/docs` and the
  standalone "Codex app" is now documented as part of the "ChatGPT desktop app"). Treat any exact
  label as a snapshot.

Contents:

1. Claude Code (VS Code extension, JetBrains plugin, Desktop app Code tab, terminal UI)
2. OpenAI Codex (CLI, IDE extension, desktop app, Codex Cloud, Codex in JetBrains AI chat)
3. Takeaways for Ferris IDEA

---

## 1. Claude Code

Claude Code is one agent runtime (the `claude` CLI) with several front ends. The VS Code extension
bundles its own copy of the CLI and draws a graphical panel; the JetBrains plugin does **not** have
its own chat UI and instead runs the CLI inside the IDE terminal, connecting to it through a local
MCP server; the Desktop app's *Code* tab is a separate graphical client with sessions, panes and
worktrees; the terminal UI (TUI) is the reference surface that all others follow.

Primary sources for this section:

- VS Code: <https://code.claude.com/docs/en/vs-code>
- JetBrains: <https://code.claude.com/docs/en/jetbrains>
- Desktop: <https://code.claude.com/docs/en/desktop>
- Terminal: <https://code.claude.com/docs/en/interactive-mode>, <https://code.claude.com/docs/en/agent-view>
- Checkpoints: <https://code.claude.com/docs/en/checkpointing>
- Permissions: <https://code.claude.com/docs/en/permissions>
- Models: <https://code.claude.com/docs/en/model-config>
- Errors: <https://code.claude.com/docs/en/errors>
- Accessibility: <https://code.claude.com/docs/en/accessibility>

### 1.1 Layout and information architecture

**VS Code extension** (source: VS Code page)

- Entry points: a spark icon in the editor toolbar (only while a file is open), a spark icon in the
  Activity Bar (opens the sessions list), a status bar item that works without an open file, and
  the Command Palette. Several entry points exist precisely because the toolbar icon can be
  missing.
- Placement is user-chosen: the conversation panel defaults to the secondary (right) sidebar but can
  be dragged to the left sidebar or into the editor area as a tab. A setting picks the default.
  Opening a conversation as an editor tab locks its editor group by default so files do not open on
  top of it.
- One conversation per panel/tab; more conversations open as additional editor tabs or windows. A
  closed session tab can be reopened like a closed editor tab.
- **Session history** is a button at the top of the panel with two tabs: *Local* and *Web* (cloud
  sessions). It supports keyword search and browsing by time; sessions can be renamed or archived.
  Sessions idle for 14 days are archived automatically (configurable).
- **Sessions list** in the Activity Bar: an *Active* toggle narrows the list to sessions that need
  input, are working, or are unread. Status filters: *Needs input*, *Working*, *Completed*, *Open*,
  *Closed*. Sessions can be grouped into named, collapsible groups per workspace folder.
- A **Focus view** collapses tool calls, tool results and thinking into expandable rows so the
  transcript reads as a conversation.
- A **terminal mode** setting replaces the graphical panel with the CLI look.
- Context usage indicator appears only once usage passes a threshold (default 50 %). A small clock
  shows the remaining prompt-cache lifetime and turns red when the cache has likely expired.
- After a window reload, conversations in editor tabs come back with their tab; a sidebar
  conversation comes back only if it was active in the last 10 minutes. An interrupted step
  continues after reload (on by default). If the same conversation is open in another process, the
  panel shows a notice with an "open here anyway" action.

**JetBrains plugin** (source: JetBrains page)

- The plugin launches `claude` in the IDE's integrated terminal (shortcut Cmd+Esc / Ctrl+Esc or a
  toolbar button). The conversation itself is the terminal UI; the plugin adds IDE services:
  diffs in the native IDE diff viewer, automatic sharing of the current selection and active file,
  a shortcut to insert file references with line ranges, and access to IDE inspection diagnostics.
- An external terminal can attach to a running IDE with `/ide`; success is confirmed with a short
  "Connected to <IDE>" line.
- The CLI is not bundled; a missing `claude` on PATH produces a "Cannot launch Claude Code"
  notification. Settings live under *Settings > Tools > Claude Code [Beta]* (command path, Option+Enter
  for newlines on macOS, auto-update).
- Known friction: Esc in the JetBrains terminal moves focus to the editor by default, so it does not
  interrupt Claude until the user changes a terminal setting. Remote Development requires the
  plugin on the host, not the client.
- The integration channel is a local MCP server (`ide`) on an ephemeral loopback port, protected by
  a random token in a lock file. Only one tool (`getDiagnostics`) is visible to the model; the rest
  is internal RPC (open diff, read selection). An "accept connections from all interfaces" option
  exists for WSL2/remote cases and is documented as sending the token in cleartext.
- Security note from the vendor: in auto-accept-edits mode the agent may change IDE configuration
  files that the IDE itself executes, which can bypass shell-command approvals; the docs recommend
  Manual mode inside JetBrains IDEs.

**Desktop app, Code tab** (source: Desktop page)

- Left **sidebar** of sessions (each with its own history and project folder), "+ New" (Cmd/Ctrl+N),
  grouping and sorting from a heading menu, archive under *View all > Archived*, rename by clicking
  the title.
- Main area is a free **pane layout**: chat, diff, browser, terminal, file editor, plan, tasks,
  subagent and (macOS) iOS Simulator panes can be dragged, resized, minimised, closed
  (Cmd/Ctrl+\\), or popped out into separate windows and docked back.
- A **session details rail** beside the chat shows cards for Environment, Changes (with `+N -M`
  line counts that open the diff), Context usage and other status.
- **Split view** shows two sessions side by side (Option/Alt-click a session); the non-focused one
  is dimmed. Cmd/Ctrl-click opens a session in its own window.
- **Environments**: Local, Cloud (keeps running when the app closes), SSH, WSL. Optional per-session
  **Git worktree** isolation under `<project>/.claude/worktrees/`.
- PR monitoring in the Changes card: CI status, auto-fix of failing checks, "merge when ready".

**Terminal UI** (sources: interactive mode, agent view)

- Linear transcript plus a prompt box with a footer (mode indicator, hints). `Ctrl+O` toggles a
  detailed transcript viewer with timestamps and the model used per message; collapsed lines (for
  example repeated MCP calls) expand there.
- `Ctrl+T` toggles Claude's to-do checklist in the status area; `/tasks` lists background shells
  and subagents.
- **Agent view** (`claude agents`, research preview **[may be outdated]**) is a full-screen table of
  background sessions grouped by state: *Pinned*, *Ready for review* (open PRs), *Needs input*,
  *Working*, *Completed*. Each row has a name, a one-line model-written summary, age and a PR link.
  A *peek panel* (Space) shows the pending question or latest status and allows a reply without
  attaching.

### 1.2 States

| State | How it appears (surface) | Source |
|---|---|---|
| Empty / onboarding | Sign-in screen opens automatically when not logged in (VS Code); onboarding can be hidden by a setting. JetBrains: login happens on first `claude` run in the terminal. | VS Code, JetBrains |
| Working | VS Code: the agent counter dot; Agent view: animated icon, state *Working*. A "Run in background" button appears under a command or subagent after ~2 s. | VS Code, agent view |
| Streaming | Text streams into the transcript; screen readers in VS Code are told only the completed reply, not every streamed token. | VS Code (accessibility) |
| Thinking | Shown as its own collapsible block ("Claude, thinking" label for screen readers); hidden in Focus view; Desktop cycles Normal / Thinking / Verbose with Ctrl+O. | VS Code, Desktop |
| Waiting for input | VS Code: blue dot on the spark tab icon means a permission request is pending; session filter *Needs input*. Agent view: yellow icon. TUI: footer "← 2 agents" when background sessions wait. | VS Code, agent view |
| Permission request | See 1.3. | Permissions |
| Error / failed | Inline error lines (prefixed `API Error:` for API failures); Agent view red *Failed* state. | Errors, agent view |
| Done | VS Code: orange dot when Claude finished while the tab was hidden; Agent view: green *Completed*; Desktop: OS notification if the session is not in view. | VS Code, agent view, Desktop |
| Cancelled / stopped | Esc stops mid-turn and keeps work done so far; queued messages are then sent. Agent view: grey *Stopped*. | Interactive mode, agent view |
| Idle (background) | Agent view: dimmed *Idle*; exited processes shown with a different glyph; replying restarts them from the saved conversation. | Agent view |
| Partial response | Message such as "Server error mid-response. The response above may be incomplete." | Errors |

Queued messages are a first-class state in the TUI: messages typed while Claude works are listed
greyed in the transcript until Claude starts on them; `Up` takes them back into the input box;
Ctrl+Enter sends them right away (source: interactive mode).

### 1.3 Approvals and diffs

**Permission modes** (sources: VS Code, Desktop, permissions)

- Manual (`default`): asks before edits and most shell commands.
- Accept edits (`acceptEdits`): edits and a few file-system commands auto-approved.
- Plan: explores and proposes a plan without editing; in VS Code the plan opens as a Markdown
  document that the user can annotate with inline comments before approving.
- Auto: a background classifier reviews actions against the request instead of asking the user.
  Default starting mode in recent VS Code versions **[may be outdated]**; requires newer models and
  can be disabled by admins.
- Bypass permissions: no prompts; hidden behind an explicit opt-in setting and documented as only
  for sandboxed machines. Not available in cloud sessions.
- The mode indicator sits at the bottom of the prompt box (VS Code, Desktop); the TUI cycles modes
  with Shift+Tab, the Desktop app deliberately does not (it uses Cmd+Shift+M).

**Permission prompt (TUI)** (source: permissions)

- A titled box (for example "Bash command") with a short description, the exact command, a line
  saying approval is required, then numbered options such as *Yes*, *Yes, and don't ask again for
  <pattern>*, *Yes, and switch to auto mode*, *No*. Footer hints: Esc to cancel, Tab to amend.
- "Don't ask again" scope differs by tool: shell commands and web domains are saved per repository
  (into a local settings file), file edits only until the session ends. The broad options are only
  offered when the prompt can show everything the saved rule would allow; otherwise only a one-time
  approval is offered.
- Tab on *Yes* or *No* opens a **comment field**, so the user can approve or deny with a note that
  is passed to the model.
- Esc on a permission prompt equals *No* without a comment.
- VS Code: Left/Right arrows change where an approval is saved.

**Diff review** (sources: VS Code, JetBrains, Desktop, interactive mode)

- VS Code (Manual mode): side-by-side diff of original vs proposed content with accept / reject, and
  an option to tell Claude what to do instead. Edits the user makes inside the proposed side are
  reported back to Claude. Newer versions add **per-change** "Accept this change" / "Reject this
  change" buttons under each change, plus palette commands to accept or reject the change at the
  cursor; above 100 changes only whole-file review is offered.
- JetBrains: proposed edits open in the native IDE diff viewer (setting *Diff tool* = `auto`);
  community sources single this out as the strongest part of the plugin **[uncertain]**
  (<https://www.eesel.ai/blog/claude-code-jetbrains-integration>).
- Desktop: a diff pane opened from the Changes card; hover a line and click **+** to leave a line
  comment; Cmd/Ctrl+Enter submits all comments and Claude answers with a new diff. `/code-review`
  produces a review card with "walk through in changes", "fix this one", "apply fixes".
- TUI: `/diff` opens a diff panel/dialog of the session's changes.

**Checkpoints and rewind** (source: checkpointing; VS Code)

- Every user prompt that starts a turn creates a checkpoint of the files Claude's edit tools touched;
  the last 100 are kept and survive session resume; snapshots are swept after about 30 days.
- TUI: `/rewind` (alias `/undo`) or Esc Esc on an empty prompt opens a menu listing past prompts
  with actions: restore code and conversation, restore conversation only, restore code only,
  summarise from here, summarise up to here, cancel. After restoring the conversation the old
  prompt is put back in the input for editing.
- VS Code: hover a message to reveal a rewind button with three choices: fork conversation from
  here, rewind code to here, or both.
- Documented limits worth copying as honest UI: shell-only file changes are not tracked; most
  subagent edits are not restored; restoring can discard changes others made later to the same
  file; symlinked/hard-linked files are skipped with a "skipped N files" warning.

### 1.4 Context attachments

(sources: VS Code, JetBrains, interactive mode)

- `@`-mentions with fuzzy matching for files, folders (trailing slash), line ranges
  (`@file.ts#5-10`), terminal output by terminal name (`@terminal:name`), and a browser target.
- The current selection and the open file are attached automatically; the prompt footer shows how
  many lines are selected. Both can be turned off. In JetBrains the transcript shows a line like
  "Selected N lines from <file>" when this happens.
- A queued message keeps the selection that existed when it was queued.
- Read-deny rules (for example for `.env`) block both the selection and the open-file notice.
- Images: paste from clipboard (TUI inserts an `[Image #N]` chip), Shift+drag files into the VS Code
  prompt box; attachments show as removable chips.
- Shell output: `!` prefix runs a command in the TUI and Claude responds to its output.
- Rules/memory: `CLAUDE.md` files and `/memory`; slash menu groups commands into Customize, Context
  and Settings sections in VS Code.
- IDE diagnostics are available to the model through a tool (JetBrains, VS Code).

### 1.5 Model and mode selection

(sources: VS Code, Desktop, model config)

- VS Code: model name button in the prompt box or `/model`; an *Effort* row and an extra switch
  appear when the model supports them. Desktop: model picker at the right of the row under the
  prompt (Shift+Cmd+I), effort menu (Shift+Cmd+E), permission mode menu (Cmd+Shift+M).
- TUI `/model` picker: aliases (`default`, `opus`, `sonnet`, `haiku`, 1M-context variants, a plan
  hybrid), Enter switches and saves as default, `s` switches for this session only. An effort
  slider is adjusted with Left/Right; unsupported levels fall back to the highest supported level
  below.
- **Unavailable models**: models excluded by an organisation are hidden from the picker; selecting
  one explicitly is rejected with "restricted by your organization's settings", and a model set via
  flag or environment is replaced at start-up with a warning. A mistyped name gets a "did you
  mean" warning. Plan-gated models show labels such as "Requires usage credits"; a mid-session
  consent prompt can ask whether to continue with credits or switch back, and it times out after a
  few minutes, keeping the current model.
- **Fallback chain**: on overload or a non-retryable server error the session can switch to a
  configured fallback model for one turn and shows a notice (TUI labels it `warning:`); it never
  falls back on auth, billing, rate-limit or policy errors.
- Error texts for plan problems are explicit, for example that a model family is not available on
  a given plan (source: errors).

### 1.6 Multiple agents and parallel sessions

(sources: VS Code, Desktop, agent view)

- **Subagents** inside one conversation: VS Code shows "N agents" at the bottom of the prompt box;
  its dot says whether a subagent works or waits for permission. Clicking it (or `/tasks`) opens an
  agent map with status, elapsed time, token count, inspect and stop.
- **Parallel sessions**: editor tabs/windows (VS Code), sidebar plus split view and worktrees
  (Desktop), background sessions plus Agent view (TUI). Dispatching a prompt from Agent view starts
  a new background session in its own worktree by default.
- **Needs-input signalling**: tab dots (blue = permission pending, orange = finished unseen),
  session filters, terminal tab title with a waiting count ("2 awaiting input"), OS notifications
  (Desktop, Agent view), phone push for sessions started remotely, terminal bell in screen reader
  mode, and a hook event for "agent needs input" / "agent completed".
- Keyboard switching: Ctrl+Tab / Cmd+Shift+[ ] (Desktop), Alt+1..9 and arrow keys (Agent view),
  "← " on an empty prompt backgrounds the current session and shows Agent view.
- Side questions (`/btw`, Desktop Cmd+;) open a separate thread that does not disturb the main one.

### 1.7 Error display

(source: errors; VS Code troubleshooting)

- Errors are short one-line messages with the recovery step built in, for example "Not logged in ·
  Please run /login", "Login expired · Please run /login", "Context limit reached · /compact or
  /clear to continue". The middle dot separates *what happened* from *what to do*.
- Categories: server/overload, partial response, authentication, usage and spend limits (session,
  weekly, monthly spend, credits), model availability, network/TLS, request size.
- Transient failures are retried silently up to 10 times with backoff before anything is shown;
  completed blocks are never re-run (avoids duplicate tool calls); TLS errors are shown
  immediately.
- VS Code adds extension-level errors (process exited with code N, CLI not found, start-up timeout)
  and a "Show Logs" command for raw logs; raw logs are kept out of the transcript.
- Desktop shows environment-level errors (organisation disabled local sessions, SSH auth/cert
  failures) with the host name in the message.

### 1.8 Keyboard operation

| Action | VS Code | Desktop (macOS) | TUI |
|---|---|---|---|
| Focus chat / toggle editor-chat | Cmd/Ctrl+Esc | — | — |
| New conversation | Cmd/Ctrl+N (opt-in) / Cmd+Shift+Esc new tab | Cmd+N | `/clear` |
| Stop turn | Esc | Esc | Esc (Ctrl+C also interrupts) |
| Send / newline | Enter / Shift+Enter (Ctrl/Cmd+Enter option) | Enter | Enter / `\`+Enter, Shift+Enter in many terminals |
| Insert @ reference to selection | Option/Alt+K | — | — |
| Toggle compact view | Ctrl+Option/Alt+F (Focus view) | Ctrl+O (view modes) | Ctrl+O (transcript viewer) |
| Rewind | hover button | — | Esc Esc on empty prompt, `/rewind` |
| Cycle permission mode | mode indicator | Cmd+Shift+M | Shift+Tab |
| Model / effort | `/model` | Cmd+Shift+I / Cmd+Shift+E | `/model`, `/effort` |
| Switch sessions | tabs | Ctrl+Tab, Cmd+Shift+[ ] | ← for Agent view, Alt+1..9 |
| Show all shortcuts | — | Cmd+/ | `?` in some views |

Other notes: a key to send queued messages now (Ctrl+Enter / Ctrl+X Ctrl+S), Ctrl+R prompt-history
search, Ctrl+G to edit the prompt in an external editor, Ctrl+B to background a running command,
vim editing mode, user-rebindable keys in `keybindings.json`. On recent macOS versions a system
overlay can capture Cmd+Esc, which the docs call out. (sources: VS Code, Desktop, interactive mode)

### 1.9 Accessibility

(sources: accessibility page; VS Code page; GitHub issue #11002)

- **VS Code panel**: screen reader support is always on. It announces completed replies (not
  streaming text), permission requests, questions, status changes, queued messages and errors. Each
  turn begins with a hidden heading, and speakers are labelled ("You", "Claude", "Claude, Bash",
  "Claude, thinking"). A command moves focus to the newest message or the pending prompt.
- **TUI screen reader mode** (opt-in flag, env variable or user setting; deliberately *not*
  switchable from project settings): no box drawing, no colour-only cues, static progress text,
  tables read as "Header: value" sentences, diffs read line by line with `+`/`-` so an edit
  approval can be heard before answering. Every message starts with a searchable label (`you:`,
  `claude:`, `thinking:`, `tool:`, `tool error:`, `error:`, `warning:`, `Permission Required:`).
  Menus become numbered lists ("Select with numbers"), yes/no prompts take typed `y`/`n`. A terminal
  bell rings when a reply finishes, when a prompt needs an answer, and when a long tool finishes.
  OSC 133 markers let terminals jump between turns. Permission mode changes via Shift+Tab are
  announced once.
- Other: reduced-motion setting, colour-blind themes, a visible-cursor mode for magnifiers.
- Community: the original request (opened November 2025, closed July 2026) was motivated partly by
  Codex CLI being easier with screen readers; remaining complaints include input re-rendering per
  keystroke and having to press Enter after a menu number **[uncertain]**
  (<https://github.com/anthropics/claude-code/issues/11002>).

### 1.10 Praise and criticism

- JetBrains users repeatedly ask for a native tool window instead of a terminal session: persistent
  chat state, rich text input, native approve/reject controls, following JetBrains UI guidelines.
  Several third-party plugins exist only to fill this gap **[uncertain]**
  (<https://github.com/anthropics/claude-code/issues/13120>;
  <https://claudeissues.com/issue/75425-feature-native-gui-for-jetbrains-plugin-without-cli-dependency-or-additional-ins>;
  <https://github.com/adobe/clawdea>).
- Third-party guides favour the VS Code panel over the terminal for multi-file diff review and the
  permission gate, and the terminal for quick or pipe-heavy work **[uncertain]**
  (<https://www.eesel.ai/blog/claude-code-vs-code-extension>,
  <https://www.datacamp.com/tutorial/claude-code-in-vs-code>).
- The most common setup complaint is sign-in/API-key confusion between the IDE and the shell
  environment; the vendor documents launching the editor from a terminal as the fix (VS Code page).
- JetBrains' own AI chat also hosts a separate "Claude Agent" that is not the Claude Code plugin
  (<https://blog.jetbrains.com/ai/2025/09/introducing-claude-agent-in-jetbrains-ides/>); users can
  confuse the two **[uncertain]**.

---

## 2. OpenAI Codex

Codex is one agent (open-source CLI, Rust) with these front ends: the **CLI/TUI**, the **IDE
extension** (VS Code and forks; Xcode and JetBrains have their own integrations), the **desktop
app** (as of late 2026 documented as the Codex side of the "ChatGPT desktop app"
**[may be outdated]**), **Codex Cloud** (remote tasks on web, desktop and mobile) and Codex as an
agent inside **JetBrains AI chat**.

Documentation note: the old `developers.openai.com/codex/...` URLs redirect to
`learn.chatgpt.com/docs/...`. The pages below were read through the vendor's single-file
"Codex Manual" (<https://developers.openai.com/codex/codex-manual.md>), which names each page's
canonical URL; those canonical URLs are cited.

Primary sources for this section:

- IDE extension: <https://learn.chatgpt.com/docs/codex/ide>
- IDE commands and slash commands: <https://learn.chatgpt.com/docs/developer-commands?surface=ide>
- IDE settings: <https://learn.chatgpt.com/docs/developer-settings?surface=ide>
- CLI overview: <https://learn.chatgpt.com/docs/codex/cli>
- CLI options and interactive shortcuts: <https://learn.chatgpt.com/docs/developer-commands?surface=cli>
- Desktop app: <https://learn.chatgpt.com/docs/reference/commands>, <https://learn.chatgpt.com/docs/projects>
- Code review / review pane: <https://learn.chatgpt.com/docs/code-review>
- Permissions: <https://learn.chatgpt.com/docs/permission-modes>, <https://learn.chatgpt.com/docs/sandboxing>,
  <https://learn.chatgpt.com/docs/agent-approvals-security>
- Notifications: <https://learn.chatgpt.com/docs/notifications>
- Long-running work: <https://learn.chatgpt.com/docs/long-running-work>
- Troubleshooting: <https://learn.chatgpt.com/docs/reference/troubleshooting>
- Cloud: <https://learn.chatgpt.com/docs/cloud>
- JetBrains AI chat: <https://www.jetbrains.com/help/ai-assistant/2026.3/codex-agent.html>

### 2.1 Layout and information architecture

**IDE extension (VS Code, Cursor, Windsurf)** (sources: IDE page, IDE commands, IDE settings,
projects)

- Lives in a **sidebar** (Codex icon or "Open Codex Sidebar" command); additional Codex panels can
  be opened. The page illustration shows: task summary at the top, **edit cards** per changed file
  (`file +2 −2` with *Undo* and *Review*), and a composer at the bottom with model and mode
  dropdowns.
- Chats belong to the open workspace (the IDE extension does not expose the cloud "Projects"
  view); past chats are picked from **Recent chats**. In a multi-root workspace the user picks the
  root for the chat.
- A gear menu opens *Codex Settings* (agent behaviour shared with the CLI via `config.toml`);
  editor-only behaviour uses `chatgpt.*` editor settings. Two layers, clearly separated.
- Notable editor settings: follow-up behaviour (`queue` vs `steer`), Enter behaviour (always send,
  modifier only for multi-line, modifier always), review delivery (inline in the current chat vs a
  separate review chat), CodeLens above `TODO` comments to hand them to Codex, UI locale.

**CLI / TUI** (source: CLI overview)

- Header box with name, version, model and working directory; a prompt line; a footer showing
  remaining context ("100% context left") and "? for shortcuts". Commands and diffs appear inline
  as they happen. A fullscreen transcript mode can be chosen with `/tui`.
- `/agents` (and `codex agents`) opens an **agent command center** to browse chats and switch
  between agents on a shared local or remote server.

**Desktop app** (sources: commands, projects, code review)

- Sidebar with **projects** and **chats**: pin projects and chats, rename, search, archive (also
  "archive all chats" per project); restore from settings. A local project can attach several
  folders, one of them primary.
- New chat targets **Local**, **Worktree** or **Cloud**; chosen in the composer area. Wrong target
  can be cancelled and the prompt recovered with Up.
- Workspace area with tabs: file tree, file search, a **review tab/pane**, integrated terminal
  (bottom panel), built-in browser; layouts cycle between full view, split view and hidden tabs.
- **Activity view** (bell in the sidebar) lists chats that are unread, running or waiting for a
  response.
- Side chats (`/side`, Cmd+Option+S) for questions that should not disturb the main chat.

**Codex Cloud** (sources: cloud page; legacy cloud environment section of the manual)

- Tasks run in isolated cloud workspaces from published "environments"; they continue while the
  user's computer sleeps. Results are reviewed as changed files and checks; the user asks for
  follow-ups, commits or opens a PR. Cloud tasks appear as separate conversations on desktop, web
  and mobile. The CLI can submit cloud tasks and apply their results locally (`codex cloud`).
- The IDE extension can hand a chat to the cloud (`/cloud`, `/cloud-environment`) and back to local
  (`/local`).

**JetBrains AI chat** (source: JetBrains AI Assistant help)

- Codex is selected in the agent picker of JetBrains' own AI chat (2025.3+); sign-in via JetBrains
  AI subscription, OpenAI API key, or ChatGPT account. JetBrains made Codex its recommended default
  agent in mid-2026 **[may be outdated]**
  (<https://blog.jetbrains.com/ai/2026/06/codex-is-now-the-recommended-agent-in-jetbrains-ai/>).
- A separate path runs Codex as an agent provider inside GitHub Copilot for JetBrains
  **[uncertain]**
  (<https://github.blog/changelog/2026-07-07-codex-as-agent-provider-and-agentic-enhancements-in-jetbrains-ides/>).

### 2.2 States

| State | How it appears (surface) | Source |
|---|---|---|
| Empty / onboarding | Install, sign in, choose where to work (chat, project or folder); TUI header with model and directory. | ChatGPT desktop app page, CLI |
| Working / running | Desktop Activity view "running"; optional floating "pet" shows *Running*. TUI: status row with spinner (suppressed when animations are off). | Notifications; PR #20564 |
| Steering vs queued | Messages sent during a run either **steer** the current run or are **queued** for the next; queued messages sit above the composer and can be edited, reordered, sent or deleted. CLI: Enter steers, Tab queues. | Prompting section of manual (<https://learn.chatgpt.com/docs/prompting>), CLI shortcuts |
| Goal in progress | `/goal` shows a progress row above the composer with pause, resume, edit, clear. | Long-running work |
| Needs input | Pet state *Needs input*; Activity view "waiting for your response"; separate notification switches for permission requests and questions. | Notifications |
| Approval request | Inline request; Enter approves, Esc declines (desktop). See 2.3. | Commands |
| Blocked / paused | Pet state *Blocked*; safety monitoring can pause a task with a notice and findings, resumable only where the surface supports it (CLI and mobile end the task instead). | Notifications; agent approvals |
| Done | Pet *Ready*; turn-completion notification (never / only in background / always). Edit cards with Undo/Review in the IDE. | Notifications; IDE page |
| Stuck | Troubleshooting tells users to check first whether Codex is silently waiting for an approval. | Troubleshooting |

### 2.3 Approvals and diffs

**Permission model** (sources: permission modes, sandboxing, agent approvals)

- Two independent controls: the **sandbox** (what files and network the agent can technically
  reach) and the **approval policy** (when it must stop and ask). The docs stress that changing who
  approves does not widen the sandbox.
- User-facing modes in the permissions control *below the composer* (desktop and IDE): **Ask for
  approval** (recommended start; works inside the workspace and pauses before crossing it),
  **Approve for me** (eligible requests go to an automatic reviewer agent), **Full access** (no
  sandbox, no prompts; desktop shows a model-specific warning first), plus named/custom permission
  profiles. CLI: `/permissions`. A mode can be shown disabled or be missing because of app version,
  environment or organisation policy; troubleshooting covers "Approve for me is missing or
  disabled".
- Default local sandbox: write only inside the workspace, **network off**. Destructive app/MCP tool
  calls always need approval when the tool declares itself destructive.
- `/approve` in the IDE retries one action that the automatic reviewer denied.
- Older names "Chat / Agent / Agent (full access)" and the `untrusted` policy are retired; the
  latter can even stop the client from starting if left in config **[may be outdated]**.
- In JetBrains AI chat the modes are *Read-only*, *Workspace access*, *Auto review*, *Full access*,
  and an approval request offers **Allow once / Allow for session / Allow commands starting with
  <prefix> / Reject** (source: JetBrains help).

**Diffs and review**

- IDE extension: a short summary plus per-file edit cards; the user can open a focused diff, keep
  what they want, ask for follow-ups in the same view. The docs recommend Git checkpoints before
  and after a task rather than offering a full checkpoint system (source: IDE page).
- Desktop **review pane** (Git projects only) reflects the real repository state, not just the
  agent's edits. Scopes: *Unstaged* (default), *Staged*, *Commit*, *Branch* (vs base),
  *Last turn* (only the latest assistant turn). Stage, unstage or **revert at diff, file or hunk
  level**. Hover a line and click **+** for an inline comment, then send a chat message such as
  "address the inline comments". `/review` produces prioritised findings that appear as inline
  comments. Clicking a file name opens it in the chosen editor; Cmd-click a line opens that line
  (source: code review).
- PR review inside the app: Summary and Changes tabs, *mark as viewed* per file, stacked PRs,
  configurable review instructions; reviewing in chat never posts, approves or merges by itself
  (source: code review).
- JetBrains AI chat: click a changed file to open its diff; per-file revert icon and a *Rollback*
  button for all changes (source: JetBrains help).

**Undo / rewind**

- CLI: Esc twice on an empty composer edits the previous user message and **forks** the chat from
  there (conversation rewind, not file rewind). `/fork` copies a chat (sources: CLI shortcuts, IDE
  slash commands).
- Desktop: Cmd+Z undoes the last *app* action; file-level undo is done through the review pane
  (revert) or Git.
- Community: users asked for per-block keep/undo controls and reported the IDE *Undo*/*Review*
  buttons missing at times **[uncertain]**
  (<https://community.openai.com/t/codex-vscode-extension-issues/1388623>).

### 2.4 Context attachments

(sources: projects, prompting, CLI shortcuts, IDE commands)

- IDE: open files and the current selection are included automatically for the current turn;
  `/ide-context` turns this off. Commands "add selection to chat" and "add file to chat" exist
  (no default keys). `@` inserts file paths; recent chats can be referenced from the composer.
- CLI: `@` fuzzy file search inserts a path; `/mention` attaches a file; `--image` or paste for
  images; `!` runs a shell command under the current sandbox; `--search` enables live web search,
  visible in the transcript.
- Desktop: attach files and images, project **Sources**, plugins and MCP servers via `@`, memories
  where available, "Appshots" to capture app state.
- Rules: `AGENTS.md` (scaffolded with `/init`), project instructions in desktop projects.

### 2.5 Model and mode selection

(sources: IDE slash commands, CLI, model selection, workspace model availability, settings reference)

- IDE composer: model dropdown and mode dropdown; `/model` and `/reasoning` (effort) per chat;
  `/fast` toggles a faster service tier when the plan offers it; `/plan` toggles plan mode; `/goal`
  starts a persistent goal.
- CLI: `/model` picks model and reasoning effort together; `/status` shows model, approval policy,
  writable roots, context and rate limits.
- Desktop: Ctrl+Shift+M model picker, Ctrl+Cmd+M recent models.
- **Unavailable models**: availability depends on seat, role, workspace and surface; admin defaults
  never grant access to a model the user does not have; Codex Cloud cannot change its default
  model. There is a "rate limit model switch reminder" (a nudge to change model when limits are
  hit) that users can dismiss permanently (config key `notice.hide_rate_limit_model_nudge`). The
  exact UI text was not documented on the pages read **[uncertain]**.
- When usage limits are reached mid-turn, the current turn is allowed to finish (fair use); Plus
  and Pro users can then buy credits (source: pricing FAQ in the manual,
  <https://learn.chatgpt.com/docs/pricing>).

### 2.6 Multiple agents and parallel sessions

(sources: long-running work, notifications, commands, CLI slash commands, settings reference)

- Each chat has its own context, messages, results and goal; parallel chats are encouraged, with
  **worktrees** so they do not write to the same checkout.
- **Subagents** (`/subagents`, multi-agent tools) with a configurable maximum of concurrently open
  spawned threads.
- **Needs-attention signalling** (desktop): Activity view, unread markers (Shift+Esc clears all),
  "next chat needing attention" (Cmd+Option+A), mark chat unread, system notifications with
  separate switches for completion vs permission/question, a floating "pet" companion with
  Running / Needs input / Ready / Blocked states, mobile approvals.
- IDE: no notification controls; the user is told to keep the chat open, or configure an external
  `notify` program on the host. CLI: configurable TUI notifications and an external notifier.
- CLI `/ps` shows background terminals and their recent output.

### 2.7 Error display

(sources: troubleshooting, agent approvals, forum threads)

- Troubleshooting is organised by symptom ("stuck states", "approve for me missing", "feature works
  in CLI but not in desktop", terminal issues) rather than by error code; recovery patterns are
  step lists (check pending approval, run `git status` in the terminal, start a smaller chat).
- `/feedback` uploads logs and returns a session ID; raw logs and session transcripts live in
  files on disk, not in the chat.
- `/status` exposes rate limits and context usage on demand rather than as a permanent banner.
- Safety-monitoring pauses show a notice with findings and an explicit resume step where
  supported.
- Community reports for the IDE extension centre on stuck loading, crashes on paste, lost prompts,
  steering applied at unexpected times, and queueing that steers instead of queuing
  **[uncertain]** (<https://community.openai.com/t/codex-vscode-extension-issues/1388623>,
  <https://community.openai.com/t/codex-vscode-extension-has-serious-issues/1386820>,
  <https://community.openai.com/t/stream-disconnected-before-completion-stream-closed-before-response-completed/1342139>).
  A recurring raw error string in forum titles is "stream disconnected before completion", i.e.
  transport errors reach users unrewritten **[uncertain]**.

### 2.8 Keyboard operation

| Action | IDE extension | Desktop app (macOS) | CLI |
|---|---|---|---|
| New chat | Cmd/Ctrl+N | Cmd+N | `/new` |
| Command menu | `/` in composer, palette | Cmd+Shift+P or Cmd+K | `/` |
| Approve / decline request | buttons | Enter / Esc | prompt keys |
| Steer vs queue follow-up | setting + Cmd/Ctrl+Shift+E (other behaviour once) **[uncertain, key truncated in source]** | setting + shown shortcut | Enter steers, Tab queues |
| Edit previous message (fork) | — | Up restores previous prompt | Esc Esc on empty composer |
| Model picker | dropdown, `/model` | Ctrl+Shift+M | `/model` |
| Switch chats | Recent chats | Ctrl+Tab, Cmd+Shift+[ ], Cmd+1..9 | `/resume`, `/agents` |
| Next chat needing attention | — | Cmd+Option+A | — |
| Review tab | — | Ctrl+Shift+G | `/review` |
| Terminal | — | Ctrl+` | `!` prefix |
| Prompt history search | — | — | Ctrl+R |
| Copy last response | — | — | Ctrl+O |

The desktop app lists all shortcuts with Cmd+/ and lets users rebind them in *Settings > Keyboard
Shortcuts*; the IDE extension exposes commands for VS Code keybinding. CLI keybindings are
configurable per context (`tui.keymap`). (sources: commands, IDE commands, CLI slash commands)

### 2.9 Accessibility

- No accessibility page for the IDE extension or desktop app was found in the documentation read
  **[uncertain]**.
- CLI: since May 2026 the TUI honours "animations off" for live activity rows so screen readers do
  not hear spinner noise (<https://github.com/openai/codex/pull/20564>, referencing issue #20489).
- Community: Codex CLI was cited by a blind user as smoother than Claude Code because menu numbers
  and y/n answers apply without pressing Enter **[uncertain]**
  (<https://github.com/anthropics/claude-code/issues/11002>). An NVDA mailing-list thread reports
  a focus problem in Codex; details not verified **[uncertain]**
  (<https://groups.google.com/a/nvaccess.org/g/nvda-users/c/I_ZVXcahlvg>). A forum request asks for
  read-aloud in the desktop and mobile apps
  (<https://community.openai.com/t/add-read-aloud-text-to-speech-support-to-codex-desktop-and-codex-mobile/1382393>).
- Desktop: adjustable font size shortcuts; the IDE honours the editor's chat font settings.

### 2.10 Praise and criticism

- Praised (vendor positioning and community): one agent across CLI, IDE, desktop, cloud and mobile
  with shared configuration; review pane with hunk-level stage/revert; steer vs queue choice;
  sandbox-first defaults (network off) **[uncertain for sentiment]**.
- Criticised: IDE extension stability and prompt handling (see 2.7); missing changelog visibility
  for the extension; multi-root workspace support regressions; IDE has no notification controls
  (documented) **[uncertain]** (<https://community.openai.com/t/codex-vscode-extension-issues/1388623>).
- Product restructuring risk: the standalone Codex app became part of the ChatGPT desktop app
  during 2026; labels like *Chat / Work / Codex* switching (Ctrl+1/2/3) and "dots" agents now share
  the same window **[may be outdated]**.

---

## 3. Takeaways for Ferris IDEA

These are design inputs, not decisions; the spec for the AI Chat tool window decides. Each point
names the evidence above.

### Adopt

1. **Native tool window, not a terminal.** The strongest community signal about Claude Code in
   JetBrains IDEs is the request for a native panel with persistent sessions, rich input and native
   approve/reject controls (1.10). Ferris IDEA's *Chat* tab should be a real GPUI panel; a terminal
   view can be an optional "raw" mode (as VS Code's terminal mode).
2. **Session list with state filters in the *Agents* tab.** Group or filter by *Needs input*,
   *Working*, *Ready for review*, *Completed*, *Failed*, *Stopped* (Claude agent view, VS Code
   sessions list, Codex Activity view). Each row: name, one-line summary, age, linked change/PR.
3. **Layered attention signals** that never rely on colour alone: a badge with a count on the tool
   window stripe button, a per-session icon whose *shape* differs by state (Claude uses distinct
   glyphs), a "next session needing attention" action with a shortcut (Codex Cmd+Option+A), OS
   notifications with separate switches for *finished* vs *needs approval/question*, and an
   optional sound/bell (1.6, 2.6).
4. **Permission prompt anatomy.** Title naming the tool, a one-line purpose, the exact command or a
   diff, and explicit scope options: once / this session / always for this pattern in this
   project / reject (Claude TUI, Codex in JetBrains). Offer broader scopes only when the UI can show
   everything the rule would allow (1.3). Let the user attach a comment to *Yes* or *No*.
   Enter = approve, Esc = decline when the prompt has focus (Codex desktop).
5. **Separate sandbox from approval policy** in both the model and the UI (Codex 2.3). The mode
   selector below the composer shows the effective mode; unavailable modes are shown *disabled with
   a reason* (policy, version, environment) instead of silently missing. Aligns with rule 12
   (security first): default to "ask", network off.
6. **Diff review in the IDE diff viewer with hunk granularity.** Accept/reject per change, accept
   all, revert per file and hunk, line comments that are sent back as review guidance, and a
   "last turn" scope next to the working-tree view (VS Code per-change buttons; Codex review pane;
   Desktop line comments). Treat user edits inside the proposed side as feedback to the agent.
7. **Checkpoints with an honest restore menu.** Restore code / conversation / both from any earlier
   prompt, fork from a message, and state clearly what cannot be restored (shell-only changes,
   external edits, links) with a "skipped N files" result (1.3). Put the old prompt back into the
   composer after rewinding.
8. **Steer vs queue as an explicit, visible choice.** Queued messages shown above the composer,
   editable, reorderable, removable; a second key to send now; Esc stops the turn without losing
   the queue (Claude TUI, Codex). Persist the IDE selection *as it was when queued*.
9. **Context chips with automatic, switchable editor context.** Current selection and file attached
   by default and shown as a chip with line count; `@` for files, folders, line ranges, symbols,
   terminal output, run console, inspections; per-file deny rules apply to automatic context as
   well (1.4, 2.4). Ferris-specific: add symbols and inspection results from our own index.
10. **Errors as "what happened · what to do" one-liners.** Retry transient failures quietly with a
    small "retrying" hint, never re-run completed tool calls, and keep raw logs behind a "Show log"
    action (1.7). Auth: a clear sign-in action in place of the composer. Limits: show reset time
    and alternatives. Model unavailable: name the reason (plan, policy, outage) and offer the
    nearest allowed model; announce a fallback switch inline as a warning line.
11. **Screen reader semantics from the start.** Announce completed replies (not token streams),
    approvals, questions, state changes, queued messages and errors; hidden per-turn headings and
    speaker labels such as "Agent, Bash"; a "focus latest message/pending approval" action;
    numbered/typed alternatives for menus; reduced motion (Claude VS Code and TUI, Codex PR #20564).
12. **Keyboard-complete operation.** One shortcut to toggle focus between editor and chat, a model
    picker and mode picker reachable by key, session switching by key, a shortcut list (Cmd+/), and
    everything rebindable through the IDE keymap (1.8, 2.8). Avoid Esc conflicts with "return to
    editor" (the JetBrains terminal pitfall in 1.1) by giving Esc a defined meaning per focus area.
13. **Background sessions with isolation.** Parallel agents in their own Git worktree by default,
    surviving window close, with a peek panel to answer a question without opening the full
    session (Claude agent view, Codex worktrees). Fits ADR-0008 (MCP tools) and remote work.
14. **Side questions.** A short side thread (`/btw`, `/side`) that does not pollute the main
    session context.

### Avoid

1. **Terminal-wrapped chat inside an IDE** as the only UI (Claude JetBrains plugin): input editing,
   focus and Esc handling fight the IDE, and users build third-party GUIs to escape it (1.10).
2. **Unclear steer/queue semantics.** Codex forum reports show users losing prompts or steering by
   accident (2.7). Always show which of the two will happen before sending.
3. **Raw transport errors in the transcript** ("stream disconnected before completion" style).
   Rewrite into human text with a retry action; keep the raw text in the log (2.7).
4. **Hidden waiting states.** Codex troubleshooting has to tell users to check whether the agent is
   silently waiting for approval (2.2). A pending approval must be impossible to miss, also when the
   tool window is hidden.
5. **Notification gaps in the IDE surface.** The Codex IDE extension has no notification controls
   (2.6); Ferris IDEA should use the IDE notification system and tool window badges.
6. **Silent capability loss.** Do not hide a permission mode or model without saying why (Codex
   "Approve for me missing or disabled"); do not let a project file switch on accessibility or
   weaken security settings (Claude refuses project-level screen reader enablement for the same
   kind of reason).
7. **Unencrypted or network-exposed IDE bridges.** Claude's IDE bridge is loopback `ws://` with a
   token and an opt-in "all interfaces" mode that sends the token in cleartext (1.1). Ferris IDEA's
   agent integration is in-process or follows ADR-0025 for remote paths; no plaintext option.
8. **Auto-accept modes that can reach IDE-executed config.** Claude documents that accept-edits
   mode in JetBrains can modify IDE configuration that the IDE runs, bypassing command approvals
   (1.1). Treat `.idea`-style run configurations, build scripts and hooks as protected paths that
   always need approval.
9. **Mode switching by an easily mistyped chord** without feedback. Claude announces mode changes
   for screen readers only on Shift+Tab, not via `/plan` (1.9); every mode change, however
   triggered, should be visible and announced.
10. **Too many product concepts in one window.** The 2026 merge of Codex into a general ChatGPT
    desktop app adds Chat/Work/Codex switching, pets and "dots" next to coding chats (2.10). Keep
    the AI Chat tool window focused on two tabs: the conversation and the agents overview.

### Open questions for the spec

- Should "Auto"/"Approve for me"-style classifier approvals exist at all in Ferris IDEA, given
  rule 12? If yes, only as an explicit opt-in per project with a visible reviewer verdict.
- Checkpoint storage: own snapshot store (Claude) or Git-based (Codex recommends Git checkpoints)?
  The local-history subsystem of the IDE may already cover this.
- Where do cloud/remote agent sessions appear: same *Agents* list with an environment column, or a
  separate group?
