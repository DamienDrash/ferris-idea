# Cursor and Windsurf: agent chat UX research

**Status:** research input for the AI Chat tool window redesign (tabs Chat, Agents)
**Source type:** `DOC` (public vendor documentation, changelogs, blog posts) and public community
posts (forum threads, GitHub issues, press). No product was installed, decompiled or inspected
for this note, and nothing behind a login was read.
**Access date of every source:** 2026-12-01, unless a line says otherwise.
**Rules:** facts are paraphrased. Quotes are limited to one short sentence of community sentiment,
with a link. No images were copied.

## 0. Read this first: both products changed name in 2026

Both tools this note covers went through an ownership or brand change in 2026. Product names in the
sources depend on when each source was written.

- **Cursor → "Grok Build" (partly unclear).** Cursor was acquired by SpaceX (its AI arm is now
  called SpaceXAI). Press reports place the close in August 2026
  ([Engadget](https://www.engadget.com/2237655/spacex-officially-acquired-ai-coding-startup-cursor/),
  [AlternativeTo](https://alternativeto.net/news/2026/8/cursor-joins-spacex-as-part-of-spacexai-to-enhance-grok-platform/)).
  As of 2026-12-01, `cursor.com/docs/...` redirects (HTTP 308) to `docs.grok.com/build/agents-window/...`.
  Those pages call the desktop product "Grok Build" but still use Cursor file names
  (`.cursor/`, `.cursorignore`, `CURSOR_AGENT`) and link to `forum.cursor.com`. The 3.0 changelog page
  carries a "Cursor is now Grok Build" banner ([Cursor 3.0 changelog](https://cursor.com/changelog/04-02-26)).
  Press and forum posts disagree on whether the Cursor desktop app itself was renamed. Some describe
  Grok Build as a separate terminal product with its own billing
  ([forum thread](https://forum.cursor.com/t/thanks-cursor-best-of-luck-grok-build-cli/165833)).
  **Uncertain.** In this note, "Cursor" means the Cursor/Grok Build desktop app with its Editor
  and Agents Window. The current docs are cited at their `docs.grok.com` address.
- **Windsurf → "Devin Desktop" (confirmed).** Cognition renamed Windsurf to Devin Desktop on
  2026-06-02 and made the Agent Command Center the main view
  ([Devin Desktop FAQ](https://docs.devin.ai/desktop/devin-desktop-faq),
  [Cognition blog](https://devin.ai/blog/windsurf-is-now-devin-desktop)). Cascade, the original
  Windsurf agent, is now "legacy". Devin Desktop no longer starts or opens Cascade conversations,
  and Devin Local (a Rust rewrite built on the Devin CLI harness) replaces it
  ([Cascade legacy page](https://docs.devin.ai/desktop/cascade/cascade)). The Cognition blog gave
  2026-07-01 as the end of the Cascade migration window. The Windsurf JetBrains plugin is in
  maintenance mode, and the recommended replacement is Devin over ACP (Agent Client Protocol)
  ([FAQ](https://docs.devin.ai/desktop/devin-desktop-faq)).

For Ferris IDEA this history is useful in its own right. Both vendors moved from "one chat panel
beside the editor" (2024–2025) to "an agent manager with many sessions" (2026). The Windsurf section
therefore covers Cascade (the design many users know) and its Devin Desktop successor.

---

## 1. Cursor (Editor + Agents Window; docs now branded Grok Build)

### 1.1 Layout and information architecture

- **Two surfaces.**
  - The *Editor* is the classic VS Code-based IDE with the agent in a side panel. `Cmd/Ctrl+I`
    toggles the panel, and `Cmd/Ctrl+L` / `Cmd/Ctrl+K` do the same unless rebound.
  - The *Agents Window* (Cursor 3.0, 2026-04-02) is an agent-first workspace. It is opened from
    the Command Palette ("Open Agents Window"), and the reverse command is "Open IDE". Both can
    stay open side by side ([Agents Window](https://docs.grok.com/build/agents-window/agent/agents-window),
    [3.0 changelog](https://cursor.com/changelog/04-02-26)).
- **History of the layout.**
  - Cursor 2.0 (2025-10-29) introduced an agent-centred layout, with agents and plans in a sidebar
    ([2.0 changelog](https://cursor.com/changelog/2-0)). One third-party description puts that
    sidebar on the right, with running, done and waiting indicators
    ([Codecademy](https://www.codecademy.com/article/cursor-2-0-new-ai-model-explained); placement
    not verified).
  - Cursor 2.3 shipped four default layouts: agent, editor, zen and browser
    ([2.3 changelog](https://cursor.com/en-US/changelog/2-3)). `Cmd/Ctrl+E` toggles the agent
    layout ([shortcuts](https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts)).
- **Sidebar of sessions.** In the Agents Window, one sidebar lists every agent, wherever it runs:
  local, worktree, cloud or remote SSH. Agents started from mobile, web, Slack, GitHub or Linear
  appear there too ([forum announcement](https://forum.cursor.com/t/cursor-3-agents-window/156509),
  [InfoQ](https://infoq.com/news/2026/04/cursor-3-agent-first-interface/)). Frequently used chats
  can be pinned so they stay at the top
  ([multi-agent help](https://docs.grok.com/build/agents-window/help/ai-features/multi-agent)).
- **Chat tabs.** In the Editor, chats are tabs: `Cmd/Ctrl+T` opens a new chat tab, `Cmd/Ctrl+[`
  and `]` move to the previous or next chat, and `Cmd/Ctrl+W` closes one. Cursor 3.0 added
  "Agent Tabs", which show several chats side by side or in a grid
  ([shortcuts](https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts),
  [3.0 changelog](https://cursor.com/changelog/04-02-26)).
- **Other parts of the Agents Window.** These include a multi-workspace view, a Diffs view with
  commit and pull request handling, file find (`Cmd/Ctrl+P`) and full-text search
  (`Cmd/Ctrl+Shift+F`), and an embedded browser
  ([Agents Window](https://docs.grok.com/build/agents-window/agent/agents-window)).
- **Side chats.** `/side` or `/btw` (or a plus button) opens a side conversation. It has its own
  transcript and reads the parent thread as hidden context. Mentioning it with @ in the main thread
  brings its result back ([agent overview](https://docs.grok.com/build/agents-window/agent/overview)).
- **Conversation search.** Past transcripts can be searched from the Agents Window through a local
  index. `Cmd/Ctrl+K` searches conversations, and `Cmd/Ctrl+F` finds text in the open conversation
  (same source).
- **"Projects".** A coordinator agent plans a large piece of work and hands parts of it to other
  agents. It runs on a cloud machine
  ([projects](https://docs.grok.com/build/agents-window/agent/projects)).

### 1.2 States

| State | What the sources describe |
|---|---|
| Empty / onboarding | Not documented in detail. The Agents Window opens on repository open by default, which drew complaints in July 2026 ([forum](https://forum.cursor.com/t/cursor-3-agents-window/156509)). A grayed-out "New Agents Window" entry while a window is already open confused users at launch (same thread). |
| Working / thinking | The session bar shows an animated dot-matrix while an agent works. Thinking blocks can be toggled; a 3.0 fix addressed toggling them during streaming ([forum bug 164687](https://forum.cursor.com/t/glass-ui-session-bar-shows-working-dot-matrix-instead-of-orange-awaiting-confirmation-dot-when-a-subagent-needs-an-allow-confirm/164687), [3.0 changelog](https://cursor.com/changelog/04-02-26)). |
| Streaming | Edits appear in the diff view as they happen. Users are told to watch and stop early ([agent help](https://docs.grok.com/build/agents-window/help/ai-features/agent), [reviewing](https://docs.grok.com/build/agents-window/learn/reviewing-testing)). A scroll-to-bottom button arrived in 3.0. |
| Waiting for user (question) | An "Ask questions" tool lets the agent ask for clarification while it keeps working ([overview](https://docs.grok.com/build/agents-window/agent/overview)). Plan mode asks clarifying questions before it plans. |
| Approval request | An approval card for shell, MCP (Model Context Protocol) or fetch calls, or for reads outside the workspace. The card shows the full path and the reason, with an **Allow** button ([run modes](https://docs.grok.com/build/agents-window/agent/security/run-modes)). The session bar shows an **orange dot** while a session waits ([forum 164687](https://forum.cursor.com/t/glass-ui-session-bar-shows-working-dot-matrix-instead-of-orange-awaiting-confirmation-dot-when-a-subagent-needs-an-allow-confirm/164687)). |
| Error | See 1.7. |
| Done | A completion sound and system notification fire when Cursor is in the background or a different agent is in view (see 1.6). Cloud agents attach artifacts (screenshots, video, logs) to show the work ([background agents](https://docs.grok.com/build/agents-window/help/ai-features/background-agents)). |
| Cancelled | A **Stop** button or `Cmd/Ctrl+Shift+Backspace` ("Cancel generation") ([shortcuts](https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts)). No separate "cancelled" visual state is documented. |

**Known gap.** For a while a subagent waiting for approval did not show as waiting.
- Report of 2026-07-02 (v3.9.16): the session bar kept the "working" animation, so a stalled session
  in the background gave no hint that it needed the user
  ([forum 164687](https://forum.cursor.com/t/glass-ui-session-bar-shows-working-dot-matrix-instead-of-orange-awaiting-confirmation-dot-when-a-subagent-needs-an-allow-confirm/164687)).
- Report of 2026-08-22 (v3.17.8): the main chat showed only "Waiting for subagent", the Allow
  button appeared only after clicking an "N working" badge, and a fix shipped by 2026-11-28
  ([forum 169164](https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164)).
- The reporter pointed out that a global sound tells you *something* needs attention, but not
  *which* session.

### 1.3 Approvals, diffs, checkpoints, undo

- **Edits go to disk at once.** Agent edits are written to disk as soon as the agent makes them.
  "Keep" confirms an edit and "Undo" reverts it; the review step is not a gate. Staff confirmed
  this in December 2025 after a user found unreviewed code already in their build
  ([forum 145070](https://forum.cursor.com/t/why-does-cursor-apply-diffs-immediately-before-the-user-accepts-them/145070)).
  The security page also says workspace edits need no approval, except configuration files, and
  warns that auto-reload can run agent changes before review
  ([agent security](https://docs.grok.com/build/agents-window/agent/security)).
- **Per-change review in the Editor.** Each change has Keep/Undo, each file has Keep File/Undo
  File, and changes pending review carry over across follow-up turns. In the Agents Window, the
  Changes view is a git-style diff with file-level discard only. This is staff wording reported
  in forum threads; treat it as **possibly outdated**
  ([forum search summary; e.g. thread 158983](https://forum.cursor.com/t/per-change-keep-undo-buttons-missing-after-agent-edits-only-undo-all-available/158983)).
  Global Keep All / Undo All buttons were removed on purpose when auto-approve was introduced, and
  per-file controls stayed (same forum cluster). Shortcuts that still exist: `Cmd/Ctrl+Enter`
  accepts and `Cmd/Ctrl+Shift+Backspace` rejects all suggested changes
  ([shortcuts](https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts)).
- **Inline diffs setting.** Per-change buttons disappear when *Settings → Agents → Inline Diffs* is
  off. One user lost them across several versions until staff pointed at that setting
  ([forum 158983](https://forum.cursor.com/t/per-change-keep-undo-buttons-missing-after-agent-edits-only-undo-all-available/158983)).
- **Criticism of review changes.** Several threads ask for the old per-change apply and inline diff
  review to come back, or report that rejecting one edit rejects all edits in the file
  ([160856](https://forum.cursor.com/t/bring-back-per-change-apply-inline-diff-review-you-re-throwing-away-your-best-ux-advantage/160856),
  [174469](https://forum.cursor.com/t/bring-back-the-review-tool-from-earlier-cursor-ide-versions/174469),
  [138062](https://forum.cursor.com/t/rejecting-a-single-edit-rejects-all-edits-of-that-file/138062)).
  Another reports that review state is lost after a restart
  ([163021](https://forum.cursor.com/t/review-of-changes-done-in-agent-chat-window-disappears-after-cursor-restart/163021)).
- **Checkpoints.**
  - Created automatically before significant changes. They are stored locally and kept apart
    from git.
  - Clicking one in the timeline previews the files. "Restore Checkpoint" on an earlier message
    reverts every file the agent changed after that point.
  - Restoring changes **files only, not messages**. To shorten the conversation, the user forks the
    chat from an earlier message
    ([overview](https://docs.grok.com/build/agents-window/agent/overview),
    [agent help](https://docs.grok.com/build/agents-window/help/ai-features/agent),
    [troubleshooting](https://docs.grok.com/build/agents-window/help/troubleshooting/agent-issues)).
- **Agent review.** After a task, **Review → Find Issues** runs a separate review agent over the
  edits line by line. `/agent-review`, or the Source Control tab, reviews all local changes against
  main at "Quick" or "Deep" depth. It can run after every commit
  ([agent review](https://docs.grok.com/build/agents-window/agent/agent-review),
  [reviewing](https://docs.grok.com/build/agents-window/learn/reviewing-testing)).
- **Run modes for commands, MCP and fetch**
  ([run modes](https://docs.grok.com/build/agents-window/agent/security/run-modes)):
  - *Auto-review* (recommended): allowlisted calls run, other shell commands run in a sandbox where
    possible, and the rest go to a small classifier model on the vendor's servers. If the
    classifier blocks a call, the agent tries another way or asks the user. The docs say plainly
    that this is not a security boundary.
  - *Allowlist*: only allowlisted actions run without asking, with optional sandboxing.
  - *Run Everything*: no prompts.
  - Plain-English `allow_instructions` / `block_instructions` in `permissions.json` steer the
    classifier.
  - Commands that need to leave the sandbox are marked and need approval.
  - Sandbox technology: Seatbelt on macOS; Landlock and seccomp on Linux. Without kernel support,
    Cursor falls back to asking for each command.
  - MCP: every connection is approved, then every tool call, unless the tool is on an allowlist
    ([agent security](https://docs.grok.com/build/agents-window/agent/security)).
  - A *Read Access* setting ("Workspace") makes reads outside the project ask first.

### 1.4 Context attachments

- **@-mentions:** files and folders (type `/` after a folder to go deeper), `@Terminals`,
  `@Chats` (earlier conversations), `@Commit (Diff of Working State)`, `@Branch (Diff with Main)` and
  `@Browser` ([prompting](https://docs.grok.com/build/agents-window/agent/prompting)). Since 2.0,
  files show as inline pills, and several context menu items were removed because the agent now
  finds context on its own ([2.0 changelog](https://cursor.com/changelog/2-0)). The docs advise
  using @ only when you know which files matter.
- **Selection:** `Cmd/Ctrl+Shift+L` adds the selection to the current chat, and `Cmd/Ctrl+L` (or K)
  adds it to a new chat. The old inline-edit role of `Cmd/Ctrl+K` was replaced by this
  ([agent help](https://docs.grok.com/build/agents-window/help/ai-features/agent)).
- **Clipboard:** pasting code or a log adds it as a context chip, and `Cmd/Ctrl+Shift+V` pastes it as
  plain text ([shortcuts](https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts)).
- **Images:** drag and drop or paste, screenshots included
  ([prompting](https://docs.grok.com/build/agents-window/agent/prompting)).
- **Browser/DOM:** in Design Mode (3.0) the user annotates parts of the in-app browser page and sends
  them to the chat (`Cmd+L`, or `⌥`-click into the input)
  ([3.0 changelog](https://cursor.com/changelog/04-02-26)).
- **Voice:** dictation by microphone button, `Cmd/Ctrl+Shift+Space`, or holding `Ctrl M` in the
  Agents Window. A separate "voice chat" talks back.
- **Rules and skills:** rules in `.cursor/rules/` apply in every mode. Typing `/` invokes a skill
  for a single message. `Alt+Enter` (or "Use as Mode") keeps the skill active as a *Custom Mode*
  across turns, with a coloured badge
  ([prompting](https://docs.grok.com/build/agents-window/agent/prompting),
  [agent help](https://docs.grok.com/build/agents-window/help/ai-features/agent)).
- **Context ring.** A ring beside the input shows how full the context window is. Clicking it opens
  a breakdown tray by category: system prompt, tools, rules, skills, MCP, subagents, summarised
  conversation and conversation. Near the limit, older turns are summarised
  ([prompting](https://docs.grok.com/build/agents-window/agent/prompting)).
- **Ignore files:** `.cursorignore` hides files from the agent, from search and from @
  ([troubleshooting](https://docs.grok.com/build/agents-window/help/troubleshooting/agent-issues)).

### 1.5 Model and mode selection

- **Modes:** Agent (edits), Ask (read-only), Plan (researches, asks questions, writes an editable
  plan, then builds) and Debug (gathers runtime evidence). `Shift+Tab` cycles through them, and
  `Cmd/Ctrl+.` opens a mode menu. **Switching mode starts a fresh context window**
  ([agent help](https://docs.grok.com/build/agents-window/help/ai-features/agent),
  [plan mode](https://docs.grok.com/build/agents-window/agent/plan-mode)).
  - Cursor suggests Plan mode on its own when the prompt sounds complex.
  - Plans are saved in the home directory, and "Save to workspace" moves one into the repository.
  - "Build in Parallel" runs the independent steps of a plan at the same time
    ([multi-agent](https://docs.grok.com/build/agents-window/help/ai-features/multi-agent)).
- **Model picker:** a dropdown at the top of the chat input. `Cmd/Ctrl+/` cycles models, and the
  change applies to the current conversation from then on. The default model is set in
  Settings → Models ([prompting](https://docs.grok.com/build/agents-window/agent/prompting)).
  - "Auto" uses a router. The routed model is hidden by default, and admins can make it visible
    ([available models](https://docs.grok.com/build/agents-window/help/models-and-usage/available-models)).
  - Max Mode (larger context) survives only on legacy request-based plans
    ([max mode](https://docs.grok.com/build/agents-window/help/ai-features/max-mode)).
- **Model not in the plan.**
  - Free accounts see the picker locked to one model with a lock icon. Clicking it opens an
    "Upgrade to unlock more models" card.
  - A paid user who sees the same lock usually has a subscription the client cannot verify (for
    example, a network problem), so the client falls back to the free view.
  - On a paid plan, the picker can also lock once the usage limit is reached.
  - Sources: forum staff replies
    ([171805](https://forum.cursor.com/t/free-after-pro-model-picker-locked-to-grok-4-6-medium-cannot-select-auto/171805),
    [162401](https://forum.cursor.com/t/no-models-available/162401),
    [169806](https://forum.cursor.com/t/cant-switch-model/169806)). Not official docs, so
    **possibly outdated**.
  - Running out of included usage triggers a notification inside the editor. The user can then use
    credit, wait for the reset, or upgrade
    ([usage and limits](https://docs.grok.com/build/agents-window/help/models-and-usage/usage-limits)).
  - When an enterprise blocks a model, the router skips it, and Auto-review falls back from one
    classifier model to another. If both are blocked, Auto-review is grayed out in settings
    ([run modes](https://docs.grok.com/build/agents-window/agent/security/run-modes)).

### 1.6 Multiple agents, background agents, notifications

- **Parallel agents.** Cursor 2.0 could run up to eight agents on one prompt, each in its own git
  worktree or on a remote machine ([2.0 changelog](https://cursor.com/changelog/2-0)).
  - In 3.0, worktree and "best-of-n" selection moved to `/worktree` and `/best-of-n` commands in
    the editor. Best-of-n runs the same task on several models and compares the results
    ([3.0 changelog](https://cursor.com/changelog/04-02-26)).
  - The Agents Window can start an agent in a worktree or move one into it. Setup commands are
    configured in `.cursor/worktrees.json`
    ([worktrees](https://docs.grok.com/build/agents-window/configuration/worktrees)).
- **Cloud agents (formerly "Background Agents", renamed in 2.0).**
  - Each runs on its own VM with the repository, secrets and network policy. It pushes a branch or
    pull request and attaches screenshots, video and logs. The user can take over the remote
    desktop.
  - Started by choosing **Cloud** next to the input, from the web or mobile, or by @-mentioning it
    in Slack, Linear or GitHub
    ([background agents](https://docs.grok.com/build/agents-window/help/ai-features/background-agents)).
  - A local session can move to the cloud and back
    ([Agents Window](https://docs.grok.com/build/agents-window/agent/agents-window)).
  - A mobile app streams the chat live, sends a push notification when a turn finishes, and tracks
    up to eight agents as Live Activities ([mobile](https://docs.grok.com/build/agents-window/cloud-agent/mobile)).
- **Subagents.** They run in the foreground (blocking) or the background, each with its own context
  window. Background ones write their state to `~/.cursor/subagents/`. The docs warn that five
  parallel subagents cost about five times the tokens
  ([subagents](https://docs.grok.com/build/agents-window/subagents)).
  - `/multitask` runs requests as async subagents instead of queueing them.
  - A new `Await` tool lets agents wait for background shells or subagents
    ([3.0 changelog](https://cursor.com/changelog/04-02-26)).
- **Queue and steer.**
  - `Enter` while the agent works *queues* the message. Queued messages run in order and can be
    reordered by drag.
  - `Cmd/Ctrl+Enter` sends at once.
  - Pressing `Enter` twice, or "Send now", *steers*: the message is delivered at the next tool call.
  - `Tab` queues a message for after the turn
    ([overview](https://docs.grok.com/build/agents-window/agent/overview)).
- **Notifications.** Settings → General → Notifications has "Completion Sound" and "System
  Notifications".
  - Per staff, the sound plays only when Cursor is in the background or the user is looking at a
    different agent. Desktop notifications cover "done" and "needs input".
  - Users repeatedly asked for a separate sound for approvals and reported missing alerts on macOS
    ([forum cluster, e.g. 162159](https://forum.cursor.com/t/cursor-not-playing-notification-sound-when-awaiting-user-input-to-confirm-command/162159),
    [154402](https://forum.cursor.com/t/macos-no-alert-when-agent-requires-user-input/154402),
    [171672](https://forum.cursor.com/t/play-a-sound-when-the-agent-is-waiting-for-a-tool-permission/171672)).
  - A request to approve directly from the macOS notification is open
    ([164796](https://forum.cursor.com/t/accept-agent-approvals-from-macos-notifications-without-bringing-cursor-to-foreground/164796)).
  - **No official docs page found; forum-based.**
- **Needs-input signal.** An orange dot on the session, a needs-attention state on the sidebar row
  (3.17.x), and a needs-attention flag on the "Agents" badge
  ([forum 169164](https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164)).

### 1.7 Error display

- **Usage limit:** a notification in the editor (see 1.5).
- **Provider errors:** users often meet a generic "Unable to reach the model provider" style
  message, and the forum treats it as a catch-all
  ([forum 159471](https://forum.cursor.com/t/unable-to-reach-the-model-provider-v2/159471/4),
  [177479](https://forum.cursor.com/t/unable-to-reach-the-model-provider/177479)). Support asks for a
  request ID and a Network Diagnostics screenshot.
- **Request ID:** every response has a **…** menu with **Copy Request ID** for bug reports
  ([troubleshooting](https://docs.grok.com/build/agents-window/help/troubleshooting/agent-issues)).
- **Startup failure:** "Agent Execution Timed Out" means the extension host did not start within
  60 s. The documented fix is to export logs (Main, Window, Extension Host) through a palette
  command (same source). Raw logs live in IDE log exports, not in the chat.
- **Auth:** no dedicated in-chat sign-in error state is documented. A failed subscription check
  looks like a free-plan downgrade in the model picker (see 1.5), which is confusing.

### 1.8 Keyboard operation

From the [Agents Window shortcut reference](https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts).
All bindings can be remapped, and the base is VS Code.

| Action | Mac (Win/Linux: Ctrl) |
|---|---|
| Toggle agent side panel | `Cmd I` (also `Cmd L` / `Cmd K`) |
| Toggle agent layout | `Cmd E` |
| Mode menu / cycle modes | `Cmd .` / `Shift Tab` |
| Cycle models / model toggle | `Cmd /` / `Cmd Opt /` |
| Queue message / force send | `Enter` / `Cmd Enter` |
| Cancel generation | `Cmd Shift Backspace` |
| Accept all / reject all suggested changes | `Cmd Enter` / `Cmd Shift Backspace` (with changes pending) |
| Selection to chat / to new chat | `Cmd Shift L` / `Cmd L` |
| New chat / new chat tab / prev / next / close | `Cmd N` or `Cmd R` / `Cmd T` / `Cmd [` / `Cmd ]` / `Cmd W` |
| Cycle to next message | `Tab` |
| Leave the input | `Esc` |
| Find in conversation / search conversations | `Cmd F` / `Cmd K` |

The same keys mean different things depending on context: `Cmd Enter` is both "force send" and
"accept all", and `Cmd Shift Backspace` is both "cancel" and "reject all". This overloading is
worth avoiding.

### 1.9 Accessibility

- No official accessibility page for the agent UI was found.
- **NVDA, April 2026 (v3.1.17).**
  - With accessibility mode on, `Ctrl+L` closed the chat but did not return focus to the editor.
  - "Focus active editor group" did not fire either. A blind user was left stuck in the file
    explorer.
  - Staff confirmed the bug, gave no date, and suggested `Ctrl+P` as a workaround
    ([forum 158570](https://forum.cursor.com/t/accessibility-issue-cant-move-cursor-back-to-the-main-editor-from-chat-pane/158570)).
- **Older reports.**
  - NVDA and Narrator cannot read streamed answers
    ([forum 47977](https://forum.cursor.com/t/the-ctrl-l-ui-is-not-accessible-with-a-screen-reader/47977)).
  - VoiceOver does not announce the Send button and loses focus during AI interactions
    ([forum 130919](https://forum.cursor.com/t/screenreader-accessibility-of-cursor-ide-for-blind-and-visually-impaired-programmers-using-mac-os-with-voiceover-screenreader-for-python-r-and-markdown-files-cursor-code-editor-typing-and-editing-code/130919)).
  - An umbrella thread asks for improvements
    ([forum 56823](https://forum.cursor.com/t/accessibility-issues-with-screen-readers-in-cursor-can-they-be-improved/56823)).
- **Status:** accessibility of the agent panel is a known weakness, documented only through user
  reports.

### 1.10 Praised and criticised

- **Praised.**
  - Managing many agents from one sidebar.
  - Local/cloud handoff.
  - Artifacts (screenshots, video) that make review possible without checking out the branch.
  - Sources: the Agents Window launch thread and press
    ([forum](https://forum.cursor.com/t/cursor-3-agents-window/156509),
    [InfoQ](https://infoq.com/news/2026/04/cursor-3-agent-first-interface/)).
- **Criticised.**
  - **Identity shift.** Users felt the move from "developer drives" to an agent-first, chat-first
    tool. On Hacker News, one argument was that agent-first and code-first design pull against each
    other ([InfoQ](https://infoq.com/news/2026/04/cursor-3-agent-first-interface/),
    [HN](https://news.ycombinator.com/item?id=47495089)).
  - **Lost micro-management.** One user called the 3.0 update "functionally useless" for switching
    between watching an agent closely and leaving it unattended
    ([forum](https://forum.cursor.com/t/cursor-3-agents-window/156509)).
  - **Review UX regressions.** See 1.3.
  - **Cost.** Anecdotes compare Cursor's cost unfavourably with alternatives (InfoQ).
  - **Discoverability.** At launch, menu entries were missing on Linux and WSL
    ([forum](https://forum.cursor.com/t/cursor-3-agents-window/156509)).
  - **Ownership change.** Sceptical forum sentiment after the SpaceX acquisition
    ([forum](https://forum.cursor.com/t/thanks-cursor-best-of-luck-grok-build-cli/165833)).

---

## 2. Windsurf (Cascade) and its successor Devin Desktop (Devin Local, Agent Command Center)

### 2.1 Layout and information architecture

**Cascade era (2024 – mid-2026)**
([Cascade legacy page](https://docs.devin.ai/desktop/cascade/cascade),
[JetBrains Cascade overview](https://docs.devin.ai/windsurf/plugins/cascade/cascade-overview.md)):
- A *Cascade panel* beside the editor, opened with `Cmd/Ctrl+L`.
- Top left: a **conversation dropdown** to switch between simultaneous Cascades. Top right: a
  "Customizations" slider menu (rules, workflows) and a `…` menu, which includes "Download
  Diagnostics".
- The input box sits at the bottom. The **model selector** is below it, and a **Worktree toggle**
  is in the input's bottom-right corner.
- Wave 13 (around December 2025; the date is inferred from changelog order) added **multi-Cascade
  panes and tabs**, so several sessions can be watched side by side, much like a dashboard
  ([changelog](https://docs.devin.ai/desktop/changelog)).
- A **table of contents** of the conversation is used for navigation and for reverting (see 2.3).

**Windsurf 2.0 (2026-04-15) and Devin Desktop (2026-06-02 onwards)**
([changelog](https://docs.devin.ai/desktop/changelog),
[Windsurf 2.0 blog](https://devin.ai/blog/windsurf-2-0),
[Agent Command Center](https://docs.devin.ai/desktop/agent-command-center.md)):
- **Agent Command Center.**
  - A Kanban-style board of all local and cloud sessions, sorted by status. Its stated purpose is
    to show who is working on what, what is blocked, and what is ready for review. The docs do not
    name the columns.
  - **Spaces** group sessions, pull requests, files and context for one task. A new session in a
    Space inherits that context, and switching Space means switching task.
- **Agent sidebar.**
  - Lists every session of the workspace, with filtering, sorting and grouping per workspace.
  - Right-click to rename, file into folders, start child sessions, "Mark unread" or delete
    (local sessions). Double-click renames.
  - Locked (running) sessions are greyed out and read-only until they finish.
  - Shows sessions of the last 30 days by default.
- **v3.11 (2026-10-23).**
  - The Agent Window now runs the *same interface as the Devin web app*: sessions sidebar, session
    view, Automations, Review, Wiki and a `⌘K` palette.
  - Dragging a session onto another shows **up to 8 sessions side by side**.
  - Each session has a Files view, a **Changes** tab (per-file diffs with a "Since last seen"
    scope) and a Terminal tab.
- The classic editor stays available. An Agent/Editor switch sits in the title bar
  ([FAQ](https://docs.devin.ai/desktop/devin-desktop-faq)).

### 2.2 States

| State | What the sources describe |
|---|---|
| Empty / onboarding | The agent sidebar, composer and welcome page warn when a workspace is untrusted and offer a "trust workspace" prompt. Agents are disabled in Restricted Mode ([changelog](https://docs.devin.ai/desktop/changelog), [Devin Local](https://docs.devin.ai/desktop/devin-local/overview.md)). A "Connect your GitHub account" callout has "Don't notify me again". |
| Working | Session tabs carry status indicators: Devin Local tabs use the same indicators as Cascade tabs did. Running sessions are locked and greyed out ([changelog](https://docs.devin.ai/desktop/changelog)). Cascade showed a todo list in the conversation that it updated as it worked, while a background planning agent refined the plan ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)). |
| Streaming | Streaming diffs are syntax-highlighted. A 3.6 fix stopped background sessions that were streaming from slowing down typing ([changelog](https://docs.devin.ai/desktop/changelog)). |
| Waiting for approval | A request card with approve, always-allow and reject; see 2.3. Status text "Waiting for approval". One fix: a withdrawn prompt no longer leaves this status stuck ([changelog](https://docs.devin.ai/desktop/changelog)). |
| Invocation limit (Cascade) | Cascade stopped after 40 tool calls per prompt and showed a **continue** button; each continue cost a new prompt credit. An Auto-Continue setting removed the stop ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)). |
| Error | See 2.7. |
| Done | Sessions can be marked done (`Cmd/Ctrl+Shift+E`). Response cards show token counts per message ([changelog](https://docs.devin.ai/desktop/changelog)). |
| Signed out | Session tabs show a "You are signed out" prompt instead of an endless spinner (v3.6) ([changelog](https://docs.devin.ai/desktop/changelog), [ACC](https://docs.devin.ai/desktop/agent-command-center.md)). |
| Disconnected (cloud) | A Devin cloud session shows a "Remote ACP is disconnected" banner with **Reconnect** ([Devin in Devin Desktop](https://docs.devin.ai/desktop/devin.md)). |
| Prompt rejected | If a local agent rejects the first prompt, the text goes back into the composer together with the reason, so the user can fix it and resend without retyping ([changelog](https://docs.devin.ai/desktop/changelog)). |

### 2.3 Approvals, diffs, checkpoints, undo

- **Cascade checkpoints and reverts.**
  - Hovering a prompt shows a revert arrow. A revert can also start from the conversation's table
    of contents. Either way, the codebase is restored to that step.
  - The docs warn that **reverts cannot be undone**.
  - Users could also create **named checkpoints** to come back to later
    ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)).
  - After a revert, the edited prompt stays visible at the bottom (v3.6 changelog).
- **Diff zones.**
  - Cascade showed agent edits as in-editor "diff zones" with accept/reject controls per hunk and
    per file. A configurable "scroll to next hunk" option was added, default off
    ([changelog](https://docs.devin.ai/desktop/changelog)).
  - **From v3.11 (2026-10-23), diff zones are off by default and agent edits go straight to the
    files**, matching Cursor. Diff zones can be turned back on in Settings → Editor → User Interface
    (same changelog).
  - Review now happens in the per-session **Changes** tab ("Since last seen" scope) and in
    **Quick Review**, which runs a second agent over the diff and shows feedback inline. Three
    review models are on offer, one free on paid plans
    ([Quick Review](https://docs.devin.ai/desktop/quick-review.md)).
  - Exact keyboard shortcuts for per-hunk accept/reject could not be confirmed from official
    sources; third-party cheat sheets disagree. **Unverified.**
- **Cascade terminal auto-execution** had three levels
  ([JetBrains Cascade overview](https://docs.devin.ai/windsurf/plugins/cascade/cascade-overview.md)):
  - *Off*: nothing runs automatically except allowlisted commands.
  - *Auto*: the model judges whether a command is safe. Premium models only.
  - *Turbo*: everything runs automatically except denylisted commands.
  - Admins could cap the level. Package installs were approved with an **Accept** button.
- **Devin Local permissions**
  ([permissions](https://docs.devin.ai/desktop/devin-local/permissions.md),
  [terminal](https://docs.devin.ai/desktop/terminal.md),
  [modes](https://docs.devin.ai/desktop/devin-local/modes.md)):
  - **Rules.** Deny, Ask and Allow rules cover reads, writes, exec, fetch, browser tabs and MCP
    tools. Deny beats everything, and organisation rules beat user rules and bypass mode.
  - **The command card.** It lets the user run a command once, allow it for the session, or allow
    it permanently, which writes a rule. The user can **edit the command** before approving, or
    use a **"wand"** action to describe a change in words so that a fast model rewrites the
    command. Session-wide grants also apply to subagents.
  - **Keyboard on the card.** Shortcuts for approve, always-allow and reject, with hints on the
    buttons. On the editable card: Enter confirms, Shift+Enter adds a newline, Escape cancels
    (v3.11).
  - **MCP.** The user can allow one tool or a whole server, for the session or permanently.

### 2.4 Context attachments

- **@-mentions.**
  - Earlier conversations: Cascade pulls summaries, checkpoints and the relevant parts, not the
    whole thread ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)).
  - Terminals ([terminal](https://docs.devin.ai/desktop/terminal.md)), MCP servers, manual-trigger
    rules and Codemaps ([changelog](https://docs.devin.ai/desktop/changelog),
    [ACC](https://docs.devin.ai/desktop/agent-command-center.md)).
- **Selections.**
  - A terminal selection is sent to the agent with `Cmd/Ctrl+L`. Editor code is quoted into the
    chat with `Cmd/Ctrl+L`.
  - Text selected inside the transcript can be added back to the input ("Add to chat").
- **Problems panel.** "Send all to agent" or a per-file "Send to agent". In the editor,
  **Explain and Fix** works on a highlighted error.
- **Real-time awareness.** Cascade tracks the user's recent editor actions, so "continue" works
  without restating context ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)).
- **Browser.** Elements and console output captured in the in-app browser or preview become
  *pending context* in the message box ([ACP](https://docs.devin.ai/desktop/acp.md),
  [browser](https://docs.devin.ai/desktop/browser.md)).
- **Rules and customisations.**
  - `.devin/rules/` is preferred; legacy `.windsurfrules` and `.windsurf/rules/` are still read.
    `AGENTS.md` is honoured, and `.cursor/rules` can be imported.
  - Rule triggers: always-on, model-decision, glob or manual
    ([FAQ](https://docs.devin.ai/desktop/devin-desktop-faq)).
  - Workflows (Cascade only) are run as `/workflow-name`.
  - `.devinignore` (legacy `.codeiumignore`) hides paths.
- **Context window indicator** (Wave 13). Later versions add a prompt-cache timer to it
  ([changelog](https://docs.devin.ai/desktop/changelog)).

### 2.5 Model and mode selection

- **Cascade modes:**
  - Code (named "Write" in older sources) and Chat. Chat could propose code to insert.
  - Plan mode arrived in Wave 14 (2026-01-30). Typing "megaplan" opened a clarifying-question form
    ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade),
    [changelog](https://docs.devin.ai/desktop/changelog)).
- **Devin Local modes:** Code (default; workspace edits auto-approved, commands ask), Smart (a fast
  model auto-approves "safe" actions; risky classes always ask), Ask (read-only), Plan (writes a
  plan file outside the repository; **Implement** leaves the mode) and Bypass Permissions. They can
  be chosen from a selector below the input, with slash commands (`/code`, `/plan` and so on), or
  by cycling with `Cmd/Ctrl+.` ([modes](https://docs.devin.ai/desktop/devin-local/modes.md),
  [changelog](https://docs.devin.ai/desktop/changelog)).
- **Agent selector.** Bottom-right. It chooses between Devin Local, Devin Cloud and third-party ACP
  agents, and the choice applies **to new conversations only**
  ([Devin Local](https://docs.devin.ai/desktop/devin-local/overview.md),
  [ACP](https://docs.devin.ai/desktop/acp.md)).
- **Model picker.**
  - Sits below the input.
  - Since 2026-04 it shows per-model token prices and remembers the last variant per model family.
    Variants include reasoning effort and speed.
  - "Adaptive" is a router entry at the top of the list
    ([adaptive](https://docs.devin.ai/desktop/adaptive.md),
    [changelog](https://docs.devin.ai/desktop/changelog)).
  - **Arena Mode** (Wave 14) runs two Cascades side by side with the model names hidden, and the
    user votes for the better one.
- **Model unavailable.**
  - Availability depends on the plan
    ([models](https://docs.devin.ai/desktop/models.md)).
  - Models marked "Devin Local only" are shown **disabled in Cascade's picker, with a tooltip
    naming the agent that supports them**, instead of running degraded (v3.6 changelog).
  - Enterprise admins manage a model allowlist, and Adaptive is off for enterprises until an admin
    turns it on ([adaptive](https://docs.devin.ai/desktop/adaptive.md)).

### 2.6 Multiple agents, background agents, notifications

- **Simultaneous Cascades.**
  - Several Cascades can run at once. If two edit the same file, the edits can race and the second
    may fail.
  - Worktree mode isolates them. It must be picked *before* the session starts, and changes come
    back through a **merge** button. Worktrees live under `~/.windsurf/worktrees/<repo>`
    ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)).
  - A failed worktree start now shows the git error instead of silently running in the main
    workspace ([changelog](https://docs.devin.ai/desktop/changelog)).
- **Devin Cloud (since Windsurf 2.0).**
  - A plan made with a local agent can be sent to Devin, which runs on its own VM, with one click.
  - Devin cloud sessions sit beside local ones in the Command Center.
  - The send queue lives on the server, so it survives reloads
    ([Devin in Devin Desktop](https://docs.devin.ai/desktop/devin.md)).
  - Remote SSH and WSL agent hosts show status dots in the sidebar (changelog).
- **ACP agents.** Codex CLI, Claude Agent, OpenCode, Junie and Gemini CLI, or any agent that speaks
  ACP, run inside the Command Center ([ACP](https://docs.devin.ai/desktop/acp.md)).
- **Subagents** (Devin Local) run in the foreground or background, behind a preview toggle
  ([Devin Local](https://docs.devin.ai/desktop/devin-local/overview.md)).
- **Queue and steer.**
  - Cascade: Enter queues a message, Enter on an empty box sends the next queued one at once, and
    queued items can be deleted.
  - Since v3.11, Enter *steers* the running turn and `Cmd/Ctrl+Enter` queues. Queued messages can
    be edited ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade),
    [changelog](https://docs.devin.ai/desktop/changelog),
    [ACC](https://docs.devin.ai/desktop/agent-command-center.md)).
  - Note that this binding is the **opposite** of Cursor's.
- **Notifications.** One setting, `devin.agentNotifications`, **off by default**. When the app is in
  the background, it sends **one native OS notification per session** when the session finishes or
  needs input. The setting covers Devin Local and all ACP agents
  ([ACC](https://docs.devin.ai/desktop/agent-command-center.md)). "Mark unread" on sidebar rows
  supports inbox-style triage (changelog).

### 2.7 Error display

- **Rate limits.** The docs say capacity limits on premium models happen and advise waiting and
  retrying ([common issues](https://docs.devin.ai/desktop/troubleshooting/windsurf-common-issues.md)).
  One wording fix is telling: the rate-limit message was corrected to say that **no credits were
  charged** for the failed request, instead of claiming that credits had been refunded
  ([changelog](https://docs.devin.ai/desktop/changelog)). Users care whether a failure cost them
  anything.
- **Raw errors (Cascade era).** A 2025 GitHub issue shows generic "Cascade error" messages and
  technical text such as an invalid tool call, with no friendly explanation and no official reply
  ([Exafunction/codeium #236](https://github.com/Exafunction/codeium/issues/236)). Another user saw a
  raw `resource_exhausted` server error string
  ([feedback board](https://feedback.windsurf.com/feature-requests/p/cascade-isn-t-working-any-more-errorserver-encountered-error-of-type-resource-ex)).
  A provider incident was handled through a public status page
  ([status](https://status.windsurf.com/incidents/hk3dfzxss3tb)).
- **Diagnostics.** The Cascade panel `…` menu has "Download Diagnostics" (logs for support)
  ([common issues](https://docs.devin.ai/desktop/troubleshooting/windsurf-common-issues.md)).
- **Auth.** There is a signed-out prompt on session tabs, a notification when the Devin Local
  sign-in fails, and an **Authenticate** button for MCP servers that report "Needs auth"
  ([changelog](https://docs.devin.ai/desktop/changelog)).

### 2.8 Keyboard operation

Collected from the [changelog](https://docs.devin.ai/desktop/changelog),
[ACC](https://docs.devin.ai/desktop/agent-command-center.md),
[terminal](https://docs.devin.ai/desktop/terminal.md) and
[Cascade overview](https://docs.devin.ai/windsurf/plugins/cascade/cascade-overview.md).
No single official shortcut reference for the agent was found.

| Action | Mac (Win/Linux: Ctrl) |
|---|---|
| Open Cascade / agent panel | `Cmd L` |
| Selection (editor, terminal, transcript) to chat | `Cmd L` |
| Natural-language command in editor/terminal | `Cmd I` |
| Cycle agent mode | `Cmd .` |
| Back / forward between sessions | `Cmd [` / `Cmd ]` |
| Copy session link / mark session done | `Cmd Shift L` / `Cmd Shift E` |
| Steer / queue (v3.11+) | `Enter` / `Cmd Enter` |
| Permission card: approve / always-allow / reject | shortcuts with hints shown on the buttons (keys not listed in docs) |
| Palette (Agent Window) | `Cmd K` |
| Find in page (Review, web surfaces) | `Cmd F` |
| Open bottom terminal from any page | `Cmd J` |

Since v3.11, typing anywhere moves focus to the composer. This speeds up keyboard users, but it can surprise
screen reader users who navigate with letter keys. Default `Alt+Tab` bindings for tab switching
were removed on Windows because they clash with the system
([changelog](https://docs.devin.ai/desktop/changelog)).

### 2.9 Accessibility

- No documentation was found on how the Cascade or Devin Local panel works with screen readers.
- The editor base is VS Code, so the editor itself inherits the VS Code screen reader mode, but
  this says nothing about the agent panel.
- One study (16 screen reader users coding with AI assistants) gives useful general background,
  though it does not cover Windsurf ([arXiv 2506.13270](https://arxiv.org/abs/2506.13270v1)).
- **Status:** unknown, so treat it as not designed for.

### 2.10 Praised and criticised

- **Praised.**
  - Cascade's "flow" ideas: real-time awareness of the user's edits, named checkpoints, @-mention
    of past conversations, and the todo list.
  - The Command Center's mix of local, cloud and third-party agents over an open protocol (ACP)
    ([Cognition blog](https://devin.ai/blog/windsurf-is-now-devin-desktop),
    [awesomeagents review](https://awesomeagents.ai/reviews/review-devin-desktop/)).
  - Arena Mode as a way to choose models on one's own code.
- **Criticised.**
  - Forced retirement of Cascade. Teams whose tooling depended on Cascade behaviour complained most
    ([DEV post](https://dev.to/creeta/windsurf-is-devin-desktop-now-cascade-has-27-days-left-34kj)).
    This is one reviewer's observation, not a survey.
  - Opaque errors with no vendor reply in 2025 ([#236](https://github.com/Exafunction/codeium/issues/236)).
  - Credit cost of every "continue" after the 40-call limit
    ([Cascade legacy](https://docs.devin.ai/desktop/cascade/cascade)).
  - Reverts that cannot be undone.
  - Note: only limited first-hand community material was found for 2026. Several secondary blogs
    are SEO-style, so their claims are not used here.

---

## 3. Side-by-side summary

| Aspect | Cursor (2026) | Windsurf/Cascade → Devin Desktop (2026) |
|---|---|---|
| Where the agent lives | Side panel in the Editor, plus a separate Agents Window | Cascade panel, then an Agent Command Center (board + sidebar) plus the editor |
| Session list | Sidebar of all agents (local, worktree, cloud, SSH), pinning | Sidebar with filter, sort, group, folders, unread; Kanban by status; Spaces |
| Needs-input signal | Orange dot, row state, badge; sound and OS notification (forum-documented, buggy for subagents) | Status indicators on tabs, "Waiting for approval"; one OS notification per session (off by default) |
| Edits | Written to disk at once; Keep/Undo per change in the Editor, file-level in the Agents Window | Diff zones (per hunk) until v3.11, then written to disk at once with a Changes tab |
| Rewind | Restore Checkpoint (files only), fork chat for messages | Revert to a step (irreversible), named checkpoints |
| Command approval | Run modes: Auto-review classifier / Allowlist / Run Everything, plus sandbox | Deny/Ask/Allow rules plus modes (Code/Smart/Bypass); editable command card with "wand" |
| Context meter | Ring with a per-category breakdown | Context window indicator with cache timer; token counts per response |
| Enter while busy | Queue (Enter-Enter or "Send now" steers) | Steer (`Cmd+Enter` queues) |
| Unavailable model | Lock icon + upgrade card; silent downgrade when the plan check fails | Disabled entry with a tooltip naming the supporting agent |
| Accessibility | Focus-return bugs reported (NVDA), no docs | Undocumented |

---

## 4. Takeaways for Ferris IDEA

Each item names the observed pattern and the decision it suggests for the AI Chat tool window
(tabs Chat, Agents). Weaknesses go to `IMPROVEMENTS.md` as IMP candidates (rule 9) once a
specification adopts them.

### 4.1 Adopt

1. **One session list with explicit, separate states.** Both tools converged on a sidebar or board
   of sessions, whatever their origin (local, worktree, remote, cloud). For the Agents tab: one list
   with a state column. *Working*, *Needs input*, *Needs approval*, *Error*, *Done (unread)* and
   *Done (seen)* are each visually distinct, and none of them relies on colour or animation alone.
   Add "mark unread" and pinning.
2. **A needs-input signal that names the session and bubbles up from subagents.** Cursor's bug
   history (1.2) shows the failure mode: a global sound or "N working" badge that does not say
   *which* session is blocked. In Ferris IDEA, the session row, the tool-window stripe button and
   the IDE notification all name the blocked session, and an approval inside a subagent marks its
   parent session as waiting.
3. **Approval cards that can be edited and answered from the keyboard.** From Devin Local: run once,
   allow for the session, allow always (written as a visible rule), reject. Show the key hint on
   each button. Let the user edit the command before running it (Enter confirms, Shift+Enter adds a
   newline, Esc cancels). Approvals given for a session cover its subagents.
4. **Deny > ask > allow rules that the user can see, plus modes for the uncovered case.** Both tools
   end up with rule files plus a mode for everything not covered (Cursor's run modes, Devin's
   Code/Smart/Bypass). Ferris IDEA should show the deciding rule on each card ("asked because: no
   rule matches, mode Code").
5. **Checkpoints that rewind files, with forking for the conversation.** Cursor keeps files and
   messages apart (restore files; fork to cut the history). Windsurf's named checkpoints are a good
   addition. Store checkpoints outside git, as both tools do.
6. **A context meter with a breakdown.** Cursor's ring with per-category tokens, and Windsurf's
   indicator with per-response token counts, explain cost and compaction. Ferris IDEA should show the
   meter next to the input, with the breakdown reachable by keyboard.
7. **Rich context attachments.** Files and folders, terminal output, earlier chats, the working-tree
   diff and the branch diff, the browser, and Problems ("send all to agent"). Pasted code and logs
   become chips, and a plain-text paste is still possible. The IDE's existing actions (Problems
   tool window, terminal selection, editor selection) each get a "send to chat" action.
8. **Model picker hygiene.** Show models the plan does not include as disabled, with a reason and the
   alternative (Windsurf's tooltip pattern). Remember the last variant per model family. Show the
   price or quota effect in the picker.
9. **Queue *and* steer, both visible.** Queued messages are shown as editable, reorderable and
   deletable items above the input. Steering ("deliver at next tool call") is a separate, explicit
   action.
10. **Side-by-side sessions and a Changes view per session.** Up to N sessions in split panes, with
    per-session Changes (with a "since last seen" scope), Files and Terminal. In Ferris IDEA these map
    to existing tool windows filtered to the session's worktree.
11. **A review agent as an action.** "Find issues" or "Quick review" on the agent's changes, with
    results shown as inline editor annotations.
12. **An error/support path.** Every response has "Copy request ID", and the panel offers "Download
    diagnostics". Error messages say whether the failure used up quota (for example, that no credits were charged).
13. **Restricted or untrusted workspace disables agents and hooks,** with a clear "trust workspace"
    call to action in the empty state (Windsurf v3.6). This fits rule 12 (security first).

### 4.2 Avoid

1. **Edits on disk before review, with review as an afterthought** (Cursor; Windsurf since v3.11).
   This led to complaints about running unreviewed code and lost review state after restarts or
   branch switches. Ferris IDEA should keep agent edits *pending* in the IDE's change model (diff per
   hunk, accept/reject per hunk, per file and for all), persisted across restarts. Auto-apply would be
   an explicit setting. → IMP candidate.
2. **Irreversible reverts** (Cascade). A rewind must itself be undoable: take a checkpoint before
   restoring.
3. **Overloaded shortcuts** (Cursor: `Cmd+Enter` = send / accept all; `Cmd+Shift+Backspace` = cancel /
   reject all). Keep distinct actions on distinct keys. Follow IntelliJ keymap conventions
   (ADR-0009).
4. **Swapping the meaning of Enter between tools and releases.** Cursor queues on Enter, and Devin
   v3.11 steers on Enter. Pick one documented default, show it in the input's hint text, and make it
   configurable.
5. **Notifications off by default, or a single undifferentiated sound** (Devin; early Cursor). "Done"
   and "needs input" are separate notification types, the default is on for "needs input" while the
   IDE is in the background, and each notification names the session.
6. **A silent downgrade when the plan check fails** (Cursor shows a free-plan picker when the
   subscription cannot be verified). Show "could not verify plan: offline / auth error" as its own
   state with a retry. This also applies to Ferris IDEA's own provider and model configuration
   (no licence checks per ADR-0007, but provider auth can fail).
7. **Raw backend errors in the transcript** ("Cascade error", `resource_exhausted`, "invalid tool
   call"). Show a short human sentence, the likely cause (auth, rate limit, provider down, context
   full), one action (retry, switch model, re-authenticate, open settings), and a collapsible
   "details" section with the raw payload and request ID.
8. **A classifier as the security boundary** (Cursor's Auto-review admits it is not one, and it runs on
   the vendor's servers). Under rule 12, Ferris IDEA's default must be deterministic rules plus an
   explicit prompt. Any model-based auto-approval would be opt-in, local where possible, and never
   override deny rules.
9. **Losing focus on keyboard round trips** (Cursor NVDA bug). The chat-toggle shortcut must return
   focus to the editor that had it. The tool window must follow the IntelliJ focus model (Esc back to
   the editor). Streamed answers need a screen-reader-friendly "response complete" announcement
   instead of every token. Devin's rule that any typing moves focus to the composer should not take over
   letter-key navigation for screen readers.
10. **Mode switch silently resetting context** (Cursor). If changing mode starts a new context, say
    so in the UI, or keep the context.
11. **Forcing an agent-first surface on users** (Cursor 3 backlash; Agents Window opening by default).
    The Chat and Agents tabs live inside the IDE as a tool window. They must never replace the editor
    or open uninvited, and the user can switch freely between close supervision and unattended runs.
12. **Hidden routed model identity** (Cursor Auto hides which model answered). Always show which model
    produced a response, in the response footer.

### 4.3 Open questions to put in the status file

- Should the Agents tab use a Kanban board (Windsurf) or a list with state grouping (Cursor sidebar)?
  A list is easier for screen readers and keyboard use. A board may come later as an alternative view.
- Should per-hunk pending review (Avoid #1) be the default even for long unattended runs, where
  per-hunk review is tedious? A per-session choice is one option: "review before apply" or
  "apply + review after", with checkpoints in both cases.
- Should Ferris IDEA speak ACP to host third-party agents, as Devin Desktop does? This is in line with
  ADR-0008 (MCP tools) but needs a separate ADR.
