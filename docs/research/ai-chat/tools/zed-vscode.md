# AI chat and agent UI research: Zed and VS Code

**Purpose:** input for the redesign of the Ferris IDEA "AI Chat" tool window (tabs Chat, Agents).
**Source type:** `DOC` (public vendor documentation, changelogs, blog posts) plus public community
sources (GitHub issues and discussions, Hacker News). No product was inspected, decompiled or used
behind a login. All facts are restated in our own words.
**Access date for every URL below:** 2026-12-01.
**Confidence markers:** *(unconfirmed)* = only one secondary or user-reported source;
*(may be outdated)* = feature marked preview/experimental or sources disagree; *(not documented)* =
the official pages are silent, so do not infer behaviour.

Both products changed fast during 2025-2026. Zed went from a single agent panel (2025) to parallel
threads with a Threads Sidebar (April 2026) and Terminal Threads (May 2026). VS Code went from the
Copilot Chat view with Ask/Edit/Agent modes (2025) to "harnesses", an Agents window and a unified
sessions list (late 2025 to late 2026). Where older and newer docs disagree, the newer state is
described and the change is noted.

---

## 1. Zed: Agent Panel, Threads Sidebar, external agents (ACP)

### 1.1 Layout and information architecture

- **Agent Panel** is a dockable panel holding one thread at a time: the transcript on top, a
  message editor (composer) at the bottom with agent selector, model selector, profile selector and
  token usage near it. A `+` / "New Thread…" menu chooses which agent the new thread uses (Zed's own
  agent, any installed external agent, "New From Summary", or a Terminal thread).
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Threads Sidebar** (since Zed v0.233, 22 April 2026) lists all threads grouped by project. Each
  row shows title, a status indicator and which agent runs it. The bottom bar holds "Add Project",
  a Thread History button (clock) and the sidebar toggle. Terminal Threads appear in the same list
  with a terminal icon.
  Sources: <https://zed.dev/docs/ai/parallel-agents>, <https://zed.dev/blog/parallel-agents>
- **Layout presets:** "Panel Layout > Agentic" docks Agent Panel and Threads Sidebar on the left and
  the Project and Git panels on the right; "Classic" restores the editor-centred layout. Existing
  users had to opt in to the new default. Sidebar position, default width and auto-open are
  settings; double-clicking the divider resets the width.
  Sources: <https://zed.dev/docs/ai/parallel-agents>, <https://zed.dev/blog/parallel-agents>
- **Sidebar instead of tabs:** users had asked for tabbed agent threads (several running in
  parallel); Zed answered in the discussion that it chose a sidebar design and did not plan tabs.
  Source: <https://github.com/zed-industries/zed/discussions/42381>
- **Thread History** holds every thread including archived ones, across projects; it has fuzzy
  search on titles, restore, and permanent delete (trash icon). Archiving a running thread is not
  possible until it finishes.
  Source: <https://zed.dev/docs/ai/parallel-agents>
- **Thread titles** are generated automatically and can be edited or regenerated from the thread's
  ellipsis menu; a setting falls back to the first line of the first message.
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Terminal Threads** (20 May 2026): a terminal hosted as a thread, scoped to the project/worktree,
  for CLI agents (`claude`, `codex`, `amp`…). Its sidebar title follows the running process. Zed
  states ACP threads integrate more tightly with editing and review, terminal threads trade that
  for "any CLI works". A Claude billing change announced in May 2026 was the trigger; a June 2026
  update said that change was postponed *(may be outdated)*.
  Sources: <https://zed.dev/blog/terminal-threads>, <https://zed.dev/blog/anthropic-subscription-changes>

### 1.2 External agents via ACP

- The **Agent Client Protocol** (ACP) is a JSON-RPC protocol over stdin/stdout; the editor hosts the
  thread UI, the agent subprocess owns runtime, authentication, model choice, tools and its own
  configuration. Launched with Gemini CLI (August 2025), then Claude Code beta (3 September 2025),
  Codex (October 2025), and an **ACP Registry** (January 2026) from which agents are installed.
  Sources: <https://zed.dev/blog/bring-your-own-agent-to-zed>, <https://zed.dev/blog/claude-code-via-acp>,
  <https://zed.dev/blog/codex-is-live-in-zed>, <https://zed.dev/blog/acp-registry>,
  <https://zed.dev/docs/ai/external-agents>
- **Installing:** command `zed: acp registry`, or Agent Settings > External Agents > Add Agent >
  Install from Registry; custom agents are a settings entry with command, arguments, environment.
  Extension-provided agents are deprecated and migrated to registry entries.
  Source: <https://zed.dev/docs/ai/external-agents>
- **What the host still controls vs. what the agent owns:**
  - Model, mode, thinking effort, fast mode: shown in the composer only *when the agent offers
    them*; other options under "Agent Options".
  - Zed profiles and Zed Skills do not apply; agents may read their own instruction files.
  - MCP servers configured in Zed may be forwarded over ACP; agents may also read their own MCP
    config, so a missing tool must be checked in both places.
  - Steering a running turn with a queued message works only for Zed's own agent.
  - Restoring history and token usage depend on the integration.
  Sources: <https://zed.dev/docs/ai/external-agents>, <https://zed.dev/docs/ai/agent-panel>
- **Protocol-level UI hints** that a host can render (from the ACP spec): tool calls have a status
  (pending, in progress, completed, failed) and a coarse *kind* (read, edit, delete, move, search,
  execute, think, fetch, switch mode, other) meant for icons; content can be text/images, a **diff**
  (path, old text, new text), a **live terminal**, or a reference to a sub-session (subagent).
  Permission requests carry options typed allow-once / allow-always / reject-once / reject-always;
  the agent, not the editor, owns remembered decisions, and a cancelled turn must answer a pending
  permission request with "cancelled". The spec warns agents not to switch into a mode that reduces
  user oversight without user action.
  Source: <https://agentclientprotocol.com/protocol/tool-calls>
- **Importing external sessions:** Thread History > Import Threads, pick agents; sessions without a
  working directory are skipped, duplicates not re-added, imported threads land archived. Not
  supported for some agents (Cursor, Gemini CLI).
  Sources: <https://zed.dev/docs/ai/external-agents>, <https://zed.dev/docs/ai/parallel-agents>
- **Known gaps (2025, may be partly fixed):** Claude Code beta lacked plan mode and many built-in
  slash commands at launch (SDK limits); a later discussion still asked for a reasoning-effort toggle
  and access to CLI slash commands; another asked for Claude Code's own IDE-integration protocol.
  Sources: <https://zed.dev/blog/claude-code-via-acp>,
  <https://github.com/zed-industries/zed/discussions/52293>,
  <https://github.com/zed-industries/zed/discussions/58338>

### 1.3 States

- **Empty / onboarding:** before first use, a model (Zed agent) or an external agent must be
  configured; docs point to LLM Providers, External Agents and an "AI Quick Start". Detailed empty
  state visuals are *(not documented)*. Plan side: on the Free plan hosted models are not included
  but own keys and external agents work; trial restricts hosted models to one model.
  Sources: <https://zed.dev/docs/ai/agent-panel>, <https://zed.dev/docs/ai/plans-and-usage>
- **Working / streaming:** responses stream; tool use is shown inline as cards. While generating,
  Zed prevents system idle sleep (display may still sleep; setting `agent.prevent_idle_sleep`).
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Queued input while working:** messages sent during generation are queued; each queued message
  can be edited, removed, sent at once ("Send Now", double Enter) or switched to "Steer" (interrupt
  at the agent's next step, Zed agent only). A stop button interrupts.
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Waiting for permission:** a tool card with a decision menu appears in the transcript (see 1.4).
  In the sidebar, a status decoration on the agent icon was reportedly added in February 2026:
  warning triangle for "blocked on permission", red cross for "stopped with error", blue dot for
  "finished, unseen" *(unconfirmed: seen only in a commit summary on a source mirror; the official
  docs just say "status indicator")*.
  Sources: <https://zed.dev/docs/ai/parallel-agents>,
  <https://git.secluded.site/zed/commit/71a6d0005a911e4db66b20fb0f580f54dd229c6e.patch>
- **Context almost full:** token usage of the thread is shown near the profile selector; Zed's own
  agent auto-compacts near a threshold and shows an expandable "Context Compacted" entry; `/compact`
  forces it. Models with small windows get a banner near the limit offering a new thread or "New
  From Summary".
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Error:** shown in the panel; release notes mention a clearer error when the Zed sign-in has
  expired and that Zed stopped auto-retrying "payment required" and "request limit reached"
  errors (retrying cannot help). A reported external-agent failure surfaced only as a generic
  "failed to launch / internal error" message.
  Sources: <https://zed.dev/releases/stable>, <https://zed.dev/releases/preview>,
  <https://github.com/zed-industries/zed/issues/37463>
- **Done:** optional desktop notification and/or sound when Zed is in the background and
  generation finishes or the agent waits (`agent.notify_when_agent_waiting`,
  `agent.play_sound_when_agent_done`).
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Cancelled:** stopping keeps a "Restore Checkpoint" button even if the agent was interrupted in the
  middle of an edit.
  Source: <https://zed.dev/docs/ai/agent-panel> (older revision mirrored at
  <https://git.secluded.site/zed/blob/v0.203.4/docs/src/ai/agent-panel.md>)

### 1.4 Approvals and diffs

- **Permission prompt:** a tool card in the thread with a menu: allow once, deny once, "always for
  <tool>" (sets the tool default), "always for <pattern>" (only when Zed can derive a safe pattern;
  MCP tools only get the per-tool option).
  Source: <https://zed.dev/docs/ai/tool-permissions>
- **Policy model:** global default confirm/allow/deny (`agent.tool_permissions.default`, default
  confirm), per-tool defaults, regex lists always_allow / always_deny / always_confirm matched against
  the shell command, file path, URL or `mcp:<server>:<tool>`. Precedence: built-in security rules >
  deny > confirm > allow > tool default > global default. Chained shell commands are split and each
  part checked; hard-coded rules block recursive deletion of `/`, `~`, `$HOME`, `.`, `..`.
  Source: <https://zed.dev/docs/ai/tool-permissions>
- **Edits are reviewed after, not before:** with the default "confirm", file edits inside the
  project do not prompt; the user reviews afterwards. Edits to Zed's settings folders, skills folders
  and symlink targets outside the project still prompt. A prompt caused by an always_confirm rule
  shows only the file path, not the proposed change.
  Source: <https://zed.dev/docs/ai/tool-permissions>
- **Review:** after edits the panel shows a summary (files changed, lines added/removed) in an
  accordion above the composer; "Review Changes" (`shift-ctrl-r`) opens a multibuffer tab with all
  changed hunks; accept or reject per hunk or all at once. Setting `agent.single_file_review` shows
  the same keep/reject controls inline in normal buffers (temporarily replacing the git gutter
  diff). Claude Code via ACP uses the same multibuffer review.
  Sources: <https://zed.dev/docs/ai/agent-panel>, <https://zed.dev/blog/claude-code-via-acp>
- **Follow the agent:** a crosshair toggle (bottom left) makes the editor jump to every file the agent
  touches; holding cmd/ctrl while submitting turns following on.
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Checkpoints and edit-and-resend:** each user message that led to edits carries a "Restore
  Checkpoint" button returning the code to the state before that message. Any sent message can be
  edited and resubmitted; since late 2025 editing an old message no longer restores the checkpoint
  automatically (that had discarded large amounts of work), it only rejects unaccepted edits.
  Sources: <https://zed.dev/docs/ai/agent-panel>,
  <https://git.secluded.site/zed/commit/96c429d2c3b09739eda0a5acd3fe34c4321a7dbf> (PR #37801)
- **Worktree isolation:** a title-bar worktree picker gives a thread its own git worktree (starts on
  detached HEAD; branch picker beside it). When a worktree thread goes to history and nothing else
  uses the worktree, Zed saves its git state and deletes it from disk; restoring recreates it.
  Source: <https://zed.dev/docs/ai/parallel-agents>

### 1.5 Context attachments

- `@` mentions: files, directories, symbols, previous threads, Skills, diagnostics, branch diffs,
  URLs. Images via `@`, drag and drop or paste (vision-capable models only).
  Source: <https://zed.dev/docs/ai/agent-panel>
- Pasting a multi-line selection from a buffer turns it into an @-mention automatically;
  `cmd-shift-v` pastes raw text. Selected editor or terminal text is added with `cmd->` ("agent: add
  selection to thread") or "Selection" in the `+` menu.
  Source: <https://zed.dev/docs/ai/agent-panel>
- "New From Summary" starts a fresh thread seeded with a summary of the current one (a context
  hand-off instead of a long thread).
  Source: <https://zed.dev/docs/ai/agent-panel>

### 1.6 Model and mode selection

- Model selector (`cmd-alt-/`); choosing a model saves it as default, together with thinking, effort
  and fast-mode settings. Holding cmd/ctrl (or `cmd-enter` in the picker) applies a choice to the
  current thread only, marked with a dot; from there it can be reset or promoted to default.
  Favourites (star) and `alt-tab` cycling between favourites. Provider logos distinguish the same
  model offered by several providers.
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Profiles** decide which built-in and MCP tools exist for the thread; **Tool Permissions** decide
  whether a call needs confirmation. A "No tools" label marks a model that cannot call tools; a
  warning icon near the selector marks a model that cannot take every tool of an MCP server.
  Source: <https://zed.dev/docs/ai/agent-panel>
- **Unavailable models:** trial users get one hosted model; Opus-class models were excluded from the
  trial; at the spend limit usage stops until reset. How the picker shows a model outside the plan is
  *(not documented)*. One user report: signed in to Copilot, yet Copilot models did not appear in
  the agent model list *(unconfirmed)*.
  Sources: <https://zed.dev/docs/ai/plans-and-usage>, <https://zed.dev/pricing>,
  <https://github.com/zed-industries/zed/issues/30784>
- External agents expose their own model/mode controls through ACP (see 1.2).

### 1.7 Multiple agents and parallel sessions

- Several threads run at once, each with own agent, context window and history; threads of
  different agents can be mixed (Zed agent in one, Claude/Codex in another, CLI in a terminal thread).
  Sources: <https://zed.dev/docs/ai/parallel-agents>, <https://zed.dev/blog/parallel-agents>
- Switching: click in the sidebar or `ctrl-tab` / `shift-ctrl-tab` through recent threads (with an
  arrow-key switcher).
  Source: <https://zed.dev/docs/ai/parallel-agents>
- "Needs input" signalling: status decoration in the sidebar (see 1.3, partly unconfirmed); desktop
  notification and sound when the window is in the background; terminal threads rely on the CLI
  ringing the terminal bell (Claude Code needs to be configured for it; Amp via an env variable).
  Sources: <https://zed.dev/docs/ai/agent-panel>, <https://zed.dev/blog/terminal-threads>
- Threads touching the same files can be isolated per thread with a worktree, decided per thread.
  Source: <https://zed.dev/blog/parallel-agents>

### 1.8 Error display and diagnostics

- Errors appear inline in the thread *(exact visual design not documented)*. Specific improvements
  in release notes: clearer message for an expired sign-in; no automatic retry for payment/limit
  errors. Sources: <https://zed.dev/releases/stable>, <https://zed.dev/releases/preview>
- Raw protocol traffic is kept out of the panel: `dev: open acp logs` shows the messages between Zed
  and an external agent, recommended for bug reports. A thread can be exported as Markdown ("open
  active thread as markdown") for reports.
  Sources: <https://zed.dev/docs/ai/external-agents>, <https://zed.dev/docs/ai/agent-panel>
- Login problems of external agents are handled inside the thread by the agent's own flow (for
  example `/login` for Claude Agent, a "Log in to Poolside" action that runs the CLI login in a
  terminal). Zed's own provider keys do not carry over to external agents.
  Source: <https://zed.dev/docs/ai/external-agents>

### 1.9 Keyboard operation

| Action | macOS | Linux/Windows |
|---|---|---|
| Send | `enter` | `enter` |
| Expand composer | `shift-alt-escape` | same |
| New thread | `cmd-n` | `ctrl-n` |
| New thread menu (pick agent) | `cmd-alt-shift-n` | `ctrl-alt-shift-n` |
| Model selector | `cmd-alt-/` | `ctrl-alt-/` |
| Cycle favourite models | `alt-tab` | `alt-l` |
| Review changes (multibuffer) | `shift-ctrl-r` | `ctrl-shift-r` |
| Add selection to thread | `cmd->` | `ctrl->` |
| Paste without @-mention conversion | `cmd-shift-v` | `ctrl-shift-v` |
| Toggle Threads Sidebar | `cmd-alt-j` | `ctrl-alt-j` |
| Focus sidebar without toggling | `cmd-alt-;` | `ctrl-alt-;` |
| Search threads (sidebar focused) | `cmd-f` | `ctrl-f` |
| Thread History | `cmd-g` | `ctrl-g` |
| Archive selected thread | `shift-backspace` | same |
| Cycle recent threads | `ctrl-tab` / `shift-ctrl-tab` | same |
| Jump between prompts / scroll thread from composer | `ctrl-alt-up/down`, `ctrl-pageup/pagedown`, `ctrl-home/end` | same |

When the thread itself has focus, arrows, Page Up/Down and Home/End scroll it. Right-click on a
response offers copy as text/Markdown, scroll to top/bottom, open thread as Markdown. Every agent
action can be bound (for example `agent: new external agent thread` with a specific agent id).
Sources: <https://zed.dev/docs/ai/agent-panel>, <https://zed.dev/docs/ai/parallel-agents>,
<https://zed.dev/docs/ai/external-agents>

### 1.10 Accessibility

- No user-facing accessibility documentation for the Agent Panel was found. Zed's contributor UI
  checklist has an accessibility/ergonomics section that starts with keyboard reachability.
  Source: <https://zed.dev/docs/development/ui-checklist>
- GPUI-derived crates on docs.rs show an AccessKit-based accessibility module, but these are forks;
  whether upstream Zed exposes the agent panel to screen readers is *(not documented)*.
  Source: <https://docs.rs/crate/open-gpui/0.1.0/source/src/_accessibility.rs> (fork, not Zed)
- Relevance for Ferris IDEA: Zed's strength here is keyboard coverage, not assistive technology. We
  are on GPUI too, so we cannot rely on Zed for a screen-reader model and must design our own.

### 1.11 Praise and criticism

- **Praised:** speed and native feel; review of agent edits as a multibuffer with per-hunk
  accept/reject; following the agent through files; one place for many agents (own, ACP, CLI).
  Sources: <https://news.ycombinator.com/item?id=45116688>, <https://zed.dev/blog/claude-code-via-acp>
- **Criticised (Claude Code beta thread, September 2025):** missing slash commands such as compact
  and clear, no model switching or plan mode at first, no view of how full the context window is
  ("Prompt too long" with no warning), auto-accept that did not behave as expected, background tasks
  invisible, verbose edit output. One commenter felt it was "totally rushed out the door"
  (<https://news.ycombinator.com/item?id=45116688>). Several of these were later addressed
  (token display, compaction, ACP v2) *(may be outdated)*.
  Sources: <https://news.ycombinator.com/item?id=45116688>, <https://zed.dev/docs/ai/agent-panel>
- **Criticised (2026):** no tabbed thread UI for power users running many agents; Zed declined.
  Source: <https://github.com/zed-industries/zed/discussions/42381>
- **Structural weakness:** feature parity differs per agent (steering, history restore, token
  usage, slash commands), so the same panel behaves differently depending on the agent chosen.
  Source: <https://zed.dev/docs/ai/external-agents>

---

## 2. VS Code: Copilot Chat, agents, Agents window, sessions, cloud agent

Terminology moved during 2025-2026. Current docs speak of **harnesses** (Copilot, Claude, Codex,
deprecated "Local"), **agents** (Ask, Agent, Plan, custom agents), **permission levels**, a **Session
Target** (where it runs: this computer, cloud…), and two surfaces: the **Chat view** in the editor
window and the separate **Agents window**. The 2025 terms "agent mode", "edit mode" and
"Copilot coding agent" map roughly onto these.
Sources: <https://code.visualstudio.com/docs/agents/agent-harnesses>,
<https://code.visualstudio.com/docs/agents/agents-window>

### 2.1 Layout and information architecture

- **Chat view** lives in the Secondary Side Bar next to the editor (`ctrl-cmd-i` / `Ctrl+Alt+I`).
  Top: sessions list for the current workspace; centre: conversation; bottom: chat input with four
  controls chosen before the first prompt: **Session Target**, **Agent**, **Language model**,
  **Permissions**. The sessions list has a *compact* mode (list and conversation share the panel,
  back button) and a *side-by-side* mode; it can be hidden.
  Source: <https://code.visualstudio.com/docs/agents/run/chat-view>
- **Other chat surfaces:** chat as an editor tab ("New Chat Editor"), chat in a separate window,
  **inline chat** in the editor or terminal, and **Quick Chat** (temporary overlay). A startup
  "agent sessions welcome page" can show recent sessions, an embedded chat and quick actions.
  Sources: <https://code.visualstudio.com/docs/agents/run/chat-view>,
  <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>
- **Agents window** (opened with "Open in Agents" in the title bar, a command, or `code --agents`):
  an agent-first window. Primary side bar = sessions across all projects (grouped by workspace) plus
  Automations and Customizations; centre = session area (several sessions can sit side by side);
  secondary side bar = Files, Changes, Search, Browser, Canvases; a session-scoped Terminal runs in
  the session's folder or worktree. Docs stress checking which session is active, because terminal
  and browser belong to that session.
  Source: <https://code.visualstudio.com/docs/agents/agents-window>
- **History of this IA:** VS Code 1.106 (12 November 2025) introduced an "Agent Sessions" view
  collecting local chats and background/cloud sessions (Copilot coding agent, Copilot CLI, Codex),
  called "Agent HQ", with delegation via a cloud button.
  Source: <https://code.visualstudio.com/updates/v1_106>
- **Sessions and chats:** a session can hold several chats (nested sessions, Copilot and Claude
  harnesses only), side chats (quote a response fragment, "Ask in a Side Chat", `/btw`), and forks
  (`/fork`, "Fork Conversation" from a checkpoint).
  Source: <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>

### 2.2 States

- **Empty / onboarding:** prerequisites are a Copilot sign-in or another provider (BYOK). The
  quickstart recommends Copilot harness + Agent + Auto model + Manual permissions for a first task.
  Detailed empty-state visuals are *(not documented)*. By default the Agents window requires GitHub
  sign-in.
  Sources: <https://code.visualstudio.com/docs/agents/run/chat-view>,
  <https://code.visualstudio.com/docs/agents/agents-window>
- **Thinking / working:** reasoning tokens can be shown; the default style keeps the latest reasoning
  in a fixed-height scrolling area, and tool calls can be folded into the collapsible thinking block
  (1.106, then experimental). A **View Mode** (Compact, Verbose, Conversation) controls how much
  reasoning and tool detail the transcript shows. Terminal tool progress offers "Show Terminal" /
  "Show Output".
  Sources: <https://code.visualstudio.com/updates/v1_106>,
  <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>
- **Plan / progress:** agents keep a **todo list** updated as steps complete; the user can amend it
  in natural language. The **Plan** agent asks clarifying questions and produces a plan to approve
  before code changes.
  Sources: <https://code.visualstudio.com/docs/agents/run/planning>,
  <https://code.visualstudio.com/updates/v1_106>
- **Waiting for user input:** besides tool approvals, the agent can ask structured clarifying
  questions in an interactive "questions carousel" (`askQuestions` tool).
  Source: <https://code.visualstudio.com/docs/agents/reference/ai-features-cheat-sheet>
- **Input while working:** the Send button turns into a menu: **Add to Queue**, **Steer with
  Message** (stop after the current tool call and handle the message; the default), **Stop and
  Send**. Queued messages can be reordered by drag and drop. Stopping does not undo completed edits
  or commands.
  Source: <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>
- **Permission request:** see 2.3.
- **Error:** see 2.7.
- **Done / background:** window notification on response and on confirmation request, each `off`,
  `windowNotFocused` (default) or `always`. Sessions continue after closing the window for the
  Copilot harness and cloud targets; the deprecated Local harness stops with the window.
  Sources: <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>,
  <https://code.visualstudio.com/docs/agents/agent-harnesses>
- **Cancelled:** "Stop and Send" or stop; edits made so far stay (and can be undone via the working
  set or a checkpoint).
  Source: <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>
- **Archived / done:** sessions move out of the active list via Archive (Chat view) or "Mark as
  Done" (Agents window); archiving a worktree session commits uncommitted changes to the session
  branch before removing the worktree folder. Preview settings auto-mark sessions whose PR merged.
  Source: <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>

### 2.3 Approvals

- **Prompt content:** tool name, inputs, and the command, path or destination it will act on.
  Buttons: **Allow Once**, **Skip**, plus a dropdown for scope (**In this Session**, **Always
  Allow**) and for *what* is approved: for terminal commands the exact command or a suggested prefix;
  for web fetch only the shown host (scheme and subdomains are distinct); for files a single file or,
  when offered, the enclosing git repository. Read approval never implies edit approval. If only
  Allow Once and Skip are shown, no saved scope is offered.
  Source: <https://code.visualstudio.com/docs/agents/run/approvals>
- **Permission levels** (chat input toolbar): **Manual** (default; ask for anything not yet
  approved), **Assisted** (a model decides what needs review, with customisable instructions),
  **Allow all** (skip ordinary confirmations, including destructive ones). **Autopilot** (Copilot
  harness, preview in 2026) additionally answers the agent's questions itself, retries on errors and
  continues until done. Docs warn that bypass levels skip prompts for edits, commands and external
  tools and recommend sandboxing or dev containers against prompt injection. Terminology differs
  between doc pages ("Bypass Approvals" vs "Allow all") *(may be outdated)*.
  Sources: <https://code.visualstudio.com/docs/agents/run/approvals>,
  <https://code.visualstudio.com/learn/foundations/approvals-autonomy-and-context-budget>,
  <https://visualstudiomagazine.com/Articles/2026/03/12/Hands-On-with-VS-Code-1-111-Autopilot-Preview.aspx>
- **Terminal rules:** `chat.tools.terminal.autoApprove` maps prefixes or anchored regexes to
  allow/deny; subcommands are detected with a tree-sitter shell parser (1.106); an explicit "ask"
  rule beats any allow rule; detected file writes can block auto-approval (experimental).
  Sources: <https://code.visualstudio.com/docs/agents/run/approvals>,
  <https://code.visualstudio.com/updates/v1_106>
- **Two-phase approval for untrusted content:** URL fetches can need approval before the request and
  again before the returned content enters the context (post-approval, guarding against prompt
  injection); MCP tools that declare open-world access can get the same treatment.
  Sources: <https://code.visualstudio.com/docs/agents/run/approvals>,
  <https://code.visualstudio.com/updates/v1_106>
- **Managing approvals:** "Chat: Manage Tool Approval" lists saved approvals; "Chat: Reset Tool
  Confirmations" clears client-side ones; hovering a completed tool call's check mark shows whether it
  was auto-approved and why. Organisations can enforce manual approval by policy.
  Sources: <https://code.visualstudio.com/docs/agents/run/approvals>,
  <https://code.visualstudio.com/updates/v1_106>
- Keyboard shortcuts for Allow/Skip are *(not documented)* on these pages.

### 2.4 Diffs, keep/undo, checkpoints

- **Working set (Copilot harness in the editor window):** a collapsible list above the chat input of
  files edited by the agent. Edits are already on disk (tests run against them) but "pending".
  Changes are highlighted in the editor with an overlay to step between them and **Keep** / **Undo**
  per hunk, per file, or for all files. Keep neither stages nor commits; staging a file in Source
  Control implicitly keeps its pending edits. Edits made through the terminal or scripts are *not*
  tracked; docs send users to Source Control for those.
  Source: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>
- **Diff pill (Claude/Codex harnesses, Agents window, cloud):** a pill above the input shows files
  and line statistics and opens a multi-diff editor.
  Source: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>
- **Agents window Changes panel** (`alt-cmd-b` / `Ctrl+Alt+B`): per-file diffs, an "Other Files"
  group for edits outside the workspace (such as session plans), a changeset selector ("Branch
  Changes"), **Mark as Reviewed** per file (cleared when the file changes again), inline / side by
  side diff, and **review comments on a diff range sent back to the agent** ("Submit Feedback"). A
  badge marks unseen changes.
  Sources: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>,
  <https://www.gitclear.com/open_repos/Microsoft/vscode/pull_requests/10770061/review_code>
  *(badge: unconfirmed, PR mirror)*
- **Auto-accept:** a delay after which pending edits are kept automatically (deprecated Local harness;
  hovering pauses the countdown). Setting to move focus to the next change after Keep/Undo.
  Source: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>
- **Checkpoints:** before each request the affected files are snapshotted (on by default). Hover an
  earlier request > **Restore Checkpoint** > confirm: later requests are removed from the history and
  files restored. Checkpoints cannot undo terminal side effects, network calls or deployments. A
  changed-files summary can be shown after each request.
  Sources: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>,
  <https://code.visualstudio.com/docs/agents/run/chat-view>
- **Editing an earlier request** reverts the file changes of that and later requests, then resends
  (configurable). Contrast with Zed, which stopped doing the automatic revert.
  Source: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>
- In 1.106 edited files stopped opening automatically (opt back in via an accessibility setting).
  Source: <https://code.visualstudio.com/updates/v1_106>

### 2.5 Context attachments

- **Implicit context:** active file or selection may be included depending on surface, harness and
  settings; docs recommend attaching important files explicitly.
- **`#` mentions:** files, folders, symbols, `#codebase`, `#terminalSelection` (terminal output),
  tools such as `#fetch`; **Add Context** button; pasting an issue or PR URL in the Agents window.
- **Images** (screenshots, mock-ups) with crop and mark-up before sending (desktop); **browser
  elements** picked in the integrated browser add HTML, CSS and a screenshot.
- Terminal commands can be attached with output and exit code (1.106). A message starting with `!`
  runs a shell command directly in the session (no agent, no approval) with output in the transcript.
- **Rules / instructions:** custom instructions, prompt files, custom agents, agent skills invoked
  via `/` slash commands.
- Accessibility help says **Delete** removes an attached context item.
Sources: <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>,
<https://code.visualstudio.com/docs/agents/agents-window>, <https://code.visualstudio.com/updates/v1_106>

### 2.6 Model and mode selection

- **Model picker** in the chat input: pinned section on top, groups by provider (for Claude harness:
  Anthropic and Copilot; for Codex: Copilot and ChatGPT). A reasoning model opens a submenu (`>`) for
  effort; effort and context size are remembered per session; higher effort costs more credits.
  Hovering a response shows which model produced it.
  Sources: <https://code.visualstudio.com/docs/agent-customization/language-models>,
  <https://code.visualstudio.com/docs/agents/agent-harnesses>
- **Auto** chooses a model per request by availability and task (GA December 2025, with a credit
  discount on paid plans); an "Optimize for" tier selector (Efficiency / Balance / Intelligence) where
  offered. When the weekly limit is hit but premium credits remain, Auto keeps working.
  Sources: <https://github.blog/changelog/2025-12-10-auto-model-selection-is-generally-available-in-github-copilot-in-visual-studio-code/>,
  <https://docs.github.com/en/copilot/concepts/auto-model-selection>,
  <https://code.visualstudio.com/docs/agent-customization/language-models>
- **Language Models editor** (gear in the picker or "Chat: Manage Language Models"): all models with
  capabilities, context size, billing details, visibility (eye icon), filters (`@provider`,
  `@capability`, `@visible`), add BYOK providers (Anthropic, Gemini, OpenAI, OpenRouter, Ollama…).
  Sources: <https://code.visualstudio.com/docs/agent-customization/language-models>,
  <https://code.visualstudio.com/blogs/2025/10/22/bring-your-own-key>
- **Unavailable / not in plan:** organisations can restrict models and set an "Org default";
  existing conversations keep their model. When a router has no available model the chat keeps its
  current model and shows a notice. Users repeatedly reported premium models greyed out with
  "Upgrade" despite an active plan *(unconfirmed user reports)*.
  Sources: <https://code.visualstudio.com/docs/agent-customization/language-models>,
  <https://github.com/orgs/community/discussions/192198>,
  <https://github.com/orgs/community/discussions/161595>
- **Agents/modes:** Ask (read-only tools), Agent (implements and validates), Plan (`/plan` in some
  harnesses), plus custom agents. Switching agent does not change harness; changing model does not
  change harness. The harness can only be chosen before the first prompt; "Continue with a different
  harness" exists for later. The Session Target picker shows only targets whose requirements are met.
  Sources: <https://code.visualstudio.com/docs/agents/agent-harnesses>,
  <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>

### 2.7 Multiple agents, background and cloud sessions

- **Sessions list** in the Chat view (current workspace, grouped by time) and in the Agents window
  (all workspaces, grouped by workspace). Filters: active vs archived/done; an **External** filter
  pulls in sessions from Copilot CLI, the Copilot app, Claude Code and Codex (default: last 7 days).
  Each session shows status and change statistics; a session counts as in progress while any of its
  chats works; progress and unread markers are per chat.
  Sources: <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>,
  <https://code.visualstudio.com/docs/agents/agents-window>
- **Starting in parallel:** New Session (`cmd-n`), choose environment (This Computer, SSH, dev
  container, cloud), isolation (work on the branch in place vs **New Worktree** from a base branch),
  permission level, harness/agent/model. **Alt+Enter** sends and starts the session in the background
  without leaving the composer. Docs warn that two sessions in one folder can edit the same files
  unless worktrees are used.
  Source: <https://code.visualstudio.com/docs/agents/agents-window>
- **Opening elsewhere:** a session can be opened as editor tab, to the side, or moved between Chat
  view and Agents window without changing harness or worktree.
  Source: <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>
- **Cloud agent** (formerly "Copilot coding agent"): delegate from chat with a "Delegate this task
  to the GitHub Copilot cloud agent" button next to Send, choosing whether to include local
  changes; the agent works in GitHub's infrastructure, opens a pull request and requests the user's
  review; progress and logs are found via the GitHub side bar and "View Session". Each commit links to
  the session log. In 2026 the Agents window offers experimental **Cloud** sessions as a target that
  replace the Actions-based flow when enabled.
  Sources: <https://docs.github.com/en/copilot/how-tos/use-copilot-agents/cloud-agent/use-cloud-agent-in-your-ide>,
  <https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions>,
  <https://code.visualstudio.com/docs/agents/agent-types/cloud-agents>
- **"Needs input" signalling:** official pages say only to open the session and answer its question
  or approval. Mentioned but not described: application icon badges (preview), a title-bar status
  indicator (experimental), the sessions welcome page, plus window notifications on confirmation
  requests *(not documented in detail)*. Third-party extensions and many feature requests (mostly
  against the Claude Code extension) ask for per-session coloured status dots for running /
  waiting / error, which suggests the gap is felt.
  Sources: <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>,
  <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>,
  <https://github.com/anthropics/claude-code/issues/26211>
- **Pull requests from sessions:** create a PR from a finished session or start a session from a PR.
  Commit and Create PR skip pre-commit hooks (docs advise running checks first).
  Source: <https://code.visualstudio.com/docs/agents/agents-window>

### 2.8 Error display

- **Human text first:** the FAQ explains rate-limit errors as temporary service throttling that can
  happen with credits left (wait and retry), quota exhaustion (separate monthly limits for completions
  and chat credits; status dashboard in the status bar; upgrade or budget), wrong account signed in
  (sign out and in via the Accounts menu), organisation-restricted models, proxy/firewall problems
  with network diagnostics.
  Source: <https://code.visualstudio.com/docs/agents/agent-troubleshooting/faq>
- **Session and weekly limits** exist in addition to monthly credits; falling back to Auto is the
  documented escape route.
  Source: <https://docs.github.com/en/copilot/concepts/usage-limits>
- **Raw detail on demand:** Agent Logs and the **Chat Debug view** show tool calls, LLM requests,
  discovered prompts and raw payloads; issue reporter for bugs.
  Source: <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>
- Autopilot retries on errors automatically.
  Source: <https://code.visualstudio.com/learn/foundations/approvals-autonomy-and-context-budget>
- Complaint: failed requests still counted against premium quota *(user report, outcome unknown)*.
  Source: <https://github.com/microsoft/vscode/issues/252030>

### 2.9 Keyboard operation

| Action | macOS | Windows/Linux |
|---|---|---|
| Open Chat view | `ctrl-cmd-i` | `Ctrl+Alt+I` |
| New chat / new session | `cmd-n` | `Ctrl+N` |
| Send | `enter` | `Enter` |
| Send in background (Agents window) | `alt-enter` | `Alt+Enter` |
| New nested session (parent focused) | `cmd-t` | `Ctrl+T` |
| New Quick Chat | `cmd-k cmd-n` | `Ctrl+K Ctrl+N` |
| Find in chat (incl. collapsed parts) | `cmd-f` | `Ctrl+F` |
| Previous / next prompt | `alt-cmd-up/down` | `Ctrl+Alt+Up/Down` |
| Previous / next code block | `alt-cmd-pageup/pagedown` | `Ctrl+Alt+PageUp/PageDown` |
| Changes panel (Agents window) | `alt-cmd-b` | `Ctrl+Alt+B` |
| Accessible View (read response) | `alt-f2` | `Alt+F2` (Linux `Shift+Alt+F2`) |
| Accessibility Help (context) | `alt-f1` | `Alt+F1` (Linux `Shift+Alt+F1`) |

Sources: <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>,
<https://code.visualstudio.com/docs/agents/agents-window>,
<https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>,
<https://code.visualstudio.com/docs/configure/accessibility/accessibility>

### 2.10 Accessibility

- **Accessible View** renders a chat response as plain navigable text (line/character); diffs
  proposed by the agent are readable through the **Accessible Diff Viewer** (unified patch).
  **Accessibility Help** exists for the Chat view and inline chat.
  Sources: <https://code.visualstudio.com/docs/configure/accessibility/accessibility>,
  <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>,
  <https://accessibility.github.com/documentation/guide/github-copilot-vsc>
- The chat input announces the active agent and model first to screen readers (1.106); edited files
  no longer steal focus by opening automatically.
  Source: <https://code.visualstudio.com/updates/v1_106>
- Signals: sound and announcement system (`accessibility.signals.*`), with "Help: List Signal
  Sounds / Announcements" to toggle each; a sound plays when a session is marked done. Which signals
  fire for request sent, progress, response and confirmation is *(not documented)* on the user
  pages.
  Source: <https://code.visualstudio.com/docs/configure/accessibility/accessibility>
- Known issue history: progress messages read out repeatedly by screen readers.
  Source: <https://github.com/microsoft/vscode/issues/211165>
- GitHub publishes an accessibility conformance report for Copilot in VS Code.
  Source: <https://accessibility.github.com/conformance/copilot-vs-code>
- VS Code's contributor guidelines require an accessible view for any feature rendering rich content
  a screen reader cannot read, naming chat responses as the example.
  Source: <https://github.com/microsoft/vscode/wiki/Accessibility-Guidelines>

### 2.11 Praise and criticism

- **Praised (by design intent and docs):** strong review model (working set, per-hunk keep/undo,
  mark-as-reviewed, comments on diffs fed back to the agent), checkpoints, scoped approvals with
  clear scope labels, find-in-chat, prompt navigation, accessible view.
- **Criticised:** issue digests from 2026 list confusing session filtering and switching, limited
  display of stored sessions, confusing tab designs and icons in the experimental UI, contrast
  problems, distracting animations, and a view toggle hidden in an overflow menu. Many parallel chat
  tabs were described as cluttering and hiding the editor.
  Sources: <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-january-25-2026>,
  <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-march-23-2026/>,
  <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-august-17-2026/>,
  <https://github.com/microsoft/vscode/issues/259935>
- **Concept overload:** a user must understand harness, agent, model, permission level, session
  target and isolation before the first prompt; several features are preview/experimental and
  available only in some harnesses (multiple chats, plan agent, steering, `!` commands). The
  deprecated Local harness is scheduled for removal in February 2027.
  Sources: <https://code.visualstudio.com/docs/agents/agents-window>,
  <https://code.visualstudio.com/docs/agents/agent-harnesses>
- **Entitlement confusion:** "Upgrade" shown for models included in the plan *(user reports)*.
  Source: <https://github.com/orgs/community/discussions/192198>
- **Untracked edits:** the working set misses terminal-made changes, so "review" is incomplete
  without Source Control.
  Source: <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>

---

## 3. Side-by-side summary

| Aspect | Zed | VS Code |
|---|---|---|
| Where | Agent Panel + Threads Sidebar (left in "Agentic" layout) | Chat view (secondary side bar), editor tab, window, inline, Quick Chat, Agents window |
| Session list | Sidebar grouped by project; History with archive | List in Chat view (workspace) and Agents window (all workspaces); Archived/Done filter; External filter |
| External agents | ACP (registry, custom command); terminal threads for CLIs | Harnesses (Copilot, Claude, Codex); external sessions shown read-in; cloud target |
| Edit review | Multibuffer, per hunk accept/reject; optional inline | Working set keep/undo per hunk/file/all; multi-diff; Changes panel with mark-reviewed and diff comments |
| Undo | Restore Checkpoint per message; edit-resend no longer reverts | Restore Checkpoint (truncates history); edit-resend reverts |
| Approvals | Allow/deny once, always per tool, always per pattern; regex policy | Allow Once/Skip, scope dropdown (command/prefix, host, file/repo), session/always; permission levels incl. Assisted, Allow all, Autopilot |
| Input while busy | Queue, Steer (own agent), Send Now | Add to Queue, Steer (default), Stop and Send |
| Needs-input signal | Sidebar status icon (partly unconfirmed), OS notification + sound | Window notification on confirmation; badges/title-bar indicator (preview) |
| Raw logs | ACP logs command, thread as Markdown | Chat Debug view, Agent Logs |
| Accessibility | Keyboard-complete; screen reader story undocumented | Accessible View, Accessible Diff Viewer, accessibility help, signals |

---

## 4. Takeaways for Ferris IDEA

### Adopt

1. **One session list, two densities.** A single list of sessions (Chat and Agents alike) with a
   compact mode (list replaces the conversation, back button) and a side-by-side mode for wide
   windows, as VS Code does; group by project like Zed. Fits the tool window's Chat/Agents tabs:
   both tabs can share one list model with different filters.
2. **Per-session status as a first-class column.** Distinct, colour-independent icons for working,
   **needs input (approval or question)**, error, finished-unseen and idle, plus a count of pending
   approvals. Neither product documents this well; feature requests show users want it. Pair it with
   an OS notification and optional sound when the window is not focused, and a tool-window stripe
   badge for "needs input".
3. **Approval cards that state their scope precisely.** Show tool, inputs and target; offer Allow
   once / Deny, and a scope menu whose labels name exactly what is remembered (this command, this
   prefix, this host, this file, this repository; this session vs always). Read never implies write.
   This matches ACP's allow/reject × once/always model, so ACP agents map onto it directly.
4. **Policy in layers with hard floors.** Zed's ordering (built-in security rules > deny > confirm >
   allow > defaults) and non-overridable blocks (recursive delete of home/root) suit our security-first
   rule; also split chained shell commands and check each part, and treat untrusted fetched content
   with a second approval before it enters context (VS Code post-approval).
5. **Review as a multi-diff with per-hunk keep/undo**, plus "mark as reviewed" per file and the
   ability to comment on a diff range and send it back to the agent. Show a changed-files pill
   (files, +/-) above the composer as the entry point. Track edits made through terminal commands too
   (via VCS status), so review is complete, which VS Code explicitly does not do.
6. **Checkpoints per user message**, restorable explicitly. Prefer Zed's later behaviour: editing an
   earlier message does not silently revert the workspace; restoring is a separate, confirmed action
   that says what it cannot undo (terminal side effects, network calls).
7. **Input while the agent works:** queue by default, with explicit Steer and Stop-and-send, editable
   and reorderable queue entries. Degrade visibly for agents that cannot steer (ACP), instead of
   hiding the option silently.
8. **Context made visible:** `@` mentions for files, folders, symbols, diagnostics, VCS diff, earlier
   sessions, URLs, images; "add selection to chat" from editor and terminal; paste of a selection
   becomes a mention chip (with a raw-paste escape). Show token usage and warn before the context is
   full, offering compaction or "new session from summary".
9. **Model picker with per-session override**, favourites, provider shown, effort submenu only for
   reasoning models, and a capability hint (no tools / no vision). Mark models outside the plan with
   the reason and the action, never a bare "Upgrade".
10. **Human error text, raw detail on demand.** Map rate limit, quota, expired sign-in, model
    unavailable, network/proxy and agent-failed-to-start to short explanations with one next action
    (retry, wait until time X, sign in, switch model). Do not auto-retry errors retrying cannot fix
    (Zed). Keep raw protocol logs in a separate log view (Zed's ACP log, VS Code's Chat Debug view)
    and allow exporting a session as Markdown.
11. **Keyboard completeness.** Every action has a bindable command: new session, pick agent, model
    picker, toggle/focus session list, switch recent sessions, search sessions, jump between prompts
    and code blocks, find in conversation, open review, accept/reject hunk, approve/deny the focused
    approval card (missing from VS Code's docs; we should define it).
12. **Accessibility from the start.** An accessible plain-text view of responses and diffs, an
    accessibility help per surface, announcements for request sent / needs input / done / error
    without repetition (VS Code had a repeat bug), focus never stolen by edited files opening, and the
    composer announcing agent and model. Zed (also GPUI) offers no model to copy here.
13. **Worktree isolation per session as an option**, with automatic save and cleanup of the worktree
    when the session is archived, and a clear warning when two sessions share a folder.
14. **External agents via ACP** as a supported path next to our own agent, rendering ACP tool kinds,
    diffs, terminals and subagent references; show per agent which features are available
    (checkpoints, steering, history) rather than letting the same panel behave differently unnoticed.

### Avoid

1. **Concept overload before the first prompt** (VS Code: harness, agent, model, permission level,
   session target, isolation). Use sensible defaults, show one line summarising the setup, and put
   the rest behind an expander.
2. **Permission levels that skip destructive confirmations by one click** ("Allow all", Autopilot
   answering its own questions). If offered at all, require an explicit, visible, per-session
   choice, keep hard floors, and show a persistent banner while active (security-first rule).
3. **Review blind spots:** a working set that ignores terminal-made edits; auto-keep timers.
4. **Silent workspace reverts** when editing an earlier message (Zed's original behaviour, VS Code's
   current one) without showing which files will be reverted.
5. **Status hidden behind clicks:** sessions whose state you only learn by opening each one (common
   complaint), and view toggles hidden in overflow menus.
6. **Unbounded tab sprawl** for parallel sessions that hides the editor (VS Code complaint). Zed's
   sidebar is calmer; we use the list plus an optional "open as editor tab" for a single session.
7. **Generic errors** such as "failed to launch / internal error" for agent start-up problems; always
   include the cause class and a link to the log.
8. **Entitlement confusion** ("Upgrade" on included models) and silent model fallback; say what
   changed and why.
9. **Feature gaps hidden per agent** (Claude via ACP lacked compaction, plan mode, slash commands at
   launch; users discovered it by trial and error).
10. **Experimental UI churn** (icons, animations, low contrast flagged in VS Code feedback): follow
    our look-and-feel ADR, keep animation minimal and respect reduced-motion.
