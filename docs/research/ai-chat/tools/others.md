# Other AI chat and agent surfaces: Xcode, Android Studio, Visual Studio, Warp, Amp, Augment, Antigravity

**Status:** research note, AI Chat redesign (tabs Chat, Agents) · **Accessed:** 2026-12-01 for every source
**Source type:** `DOC` (official documentation, vendor changelogs and blog posts, public forums, public
reviews). No content behind a login, no product installed or inspected. Facts are restated in our own
words; quotes are at most one short sentence and only for community sentiment, always with the link.

## Method and limits

- Each tool was researched from its official documentation first, then from vendor changelogs and
  blog posts, then from public forums and reviews. Pages were read via a web fetcher that returns a
  summary of the page; where only a search-result summary was seen, the item is marked
  *(search snippet)* and should be treated as unverified.
- Reddit could not be read directly (same limit as in [COMMUNITY.md](../COMMUNITY.md)); Reddit
  sentiment appears only where a public article or forum quotes it.
- These products change monthly. Items older than about six months, or where sources contradict each
  other, are flagged *(may be outdated)* or *(conflicting sources)*.
- Model names are reported as the vendor pages print them on the access date; they are not verified
  and will age quickly.
- Accessibility is rarely documented by these vendors. Where nothing was found, the section says so
  explicitly instead of guessing.

## Summary table

| Tool | Where the agent lives | Sessions | Approval model | Diff review | Rewind | Needs-input signal |
|---|---|---|---|---|---|---|
| Xcode 26.3+ | Coding Assistant sidebar (left navigator area) + transcript + artifacts pane | Conversation sidebar with groups and an Archive folder | Command-line tools asked in transcript, managed in settings | Artifacts pane with per-file comparison, annotations | History slider over prompts (needs Git) | Status under title in sidebar; toolbar button spins / shows warning icon |
| Android Studio | Agent tool window (Gemini) | New Chat + Recent Chats, parallel threads | Allow / Always allow per tool, settings page, shell sandbox | Changes drawer "Files to review", keep/revert per file or all | Revert per file in drawer | Not documented beyond the in-chat prompt |
| Visual Studio 2026 | Copilot Chat tool window, mode dropdown (Ask / Agent / Plan, Agent (Preview)) | Chat history panel (title, preview, last-updated) | Allow dropdown: once, session/solution, always | Total changes list, per-chunk keep/undo, multi-file summary diff (18.6+) | Restore at checkpoint before a prompt; no stepwise undo | Not documented |
| Warp | Agent conversation view inside the terminal; Agent Management Panel; notification mailbox | Conversation panel, conversation selector, fork | Profiles with per-action autonomy (Agent decides / Always ask / Always allow / Never), allow/denylists | Inline diff editor: hunks, Enter accept, R refine, E edit; Code Review panel | Discard per file in Code Review panel | Toasts, tab status icons with attention badge, mailbox with Unread/Errors filters, desktop alerts |
| Amp | CLI, web app, mobile apps (editor extensions removed March 2026) | Sidebar (pinned, by project), Activity feed, Agents Panel, states incl. snoozed/archived/unread | No approvals by default since May 2026; rules as plugin | Changes pane (commit picker, importance ordering) | File rollback removed in rebuild | Unread dot; remote control of all threads |
| Augment | Augment panel in VS Code / JetBrains; Intent desktop app; remote agents dashboard | Threads list with search/filter | Agent pauses before terminal and integrations (play / skip); Agent Auto runs freely | Expandable actions with diffs; Changes vs Tasks toggle | Checkpoints with reverse-arrow restore | Desktop notifications for remote agents |
| Antigravity | Antigravity App (successor of the Agent Manager), editor side panel, CLI | Projects with conversation threads; split view; inbox (removed and contested) | Presets Request Review / Default / Auto / Turbo + allow/ask/deny rules, editable scope on approval card | Review pane (Uncommitted / Branch / Agent Edits / per turn), inline comments | No checkpoint feature documented; discard is immediate | Inbox (when present), "Waiting" indicator in editor |

---

## 1. Xcode Intelligence (Xcode 26 to 26.3+)

Xcode 26 shipped chat with ChatGPT and Claude accounts; Xcode 26.3 (February 2026) added agentic
coding with Anthropic's Claude Agent and OpenAI's Codex, plus an MCP endpoint so external agents can
use Xcode's capabilities. The current documentation describes the agent-first coding assistant.

### Layout and information architecture

- A **Coding Assistant** button above the navigation area (shortcut Command-0) shows a **conversation
  sidebar** in the left navigator column. Selecting a conversation shows its **transcript** with the
  message field at the bottom, and an **artifacts pane** to the right of (or below) the transcript.
- A second **New Conversation** button sits in the middle of the window toolbar and opens a popover
  prompt from anywhere in the project, using the current agent.
- With more than one agent enabled, New Conversation offers a pop-up menu to pick the agent (for
  example Claude Agent, Codex, or an ACP agent). Each conversation is bound to one agent.
- Conversations can be renamed, multi-selected, dragged into user-made **groups**, dragged to an
  **Archive** folder at the bottom of the sidebar, or deleted. A context menu offers more actions.
- A **jump bar** in the toolbar navigates between conversations. Transcript, artifacts and history
  are toggled through the editor-options pop-up menu, not through tabs.
- Conversation name defaults to the first prompt.

### States

- **Empty:** a new conversation shows suggested prompts. Before any agent is enabled, the sidebar
  offers "Get Started with Agents", which opens Intelligence settings.
- **Working:** the toolbar's *Jump to Next Active Conversation* button spins while any conversation
  is running; the user can keep working elsewhere. The sidebar shows under each title whether the
  conversation is active or waiting for input.
- **Waiting for input / permission:** the same toolbar button switches to a warning icon. In the
  transcript, Xcode may ask to use a command-line tool, or show a question-and-answer interface when
  it needs a decision.
- **Done:** the button stops spinning; follow-up questions or suggested next steps may appear at the
  end of the transcript.
- **Cancelled:** a Stop button in the lower-right of the message field stops the response.
- **Plan mode:** `/plan` makes the agent propose changes in the artifacts pane instead of applying
  them; a "Implement the plan?" dialog at the bottom of the transcript applies them; `/exit-plan`
  leaves plan mode. Xcode can also enter plan mode automatically when the prompt asks for a plan.

### Approvals and diffs

- Every added or changed file gets a **comparison view or preview** in the artifacts pane, with
  multicolour change bars and a change summary next to the filename; files can be collapsed.
  Artifacts are scoped to the last turn by default; a *Scope > All Turns* option shows all.
- **Annotations:** hovering a file or a line number shows an `@` control; the typed note is inserted
  into the message field with file and line reference, and several annotations are sent together.
  The same works on plans.
- File references in the transcript have an arrow button that opens the file in the editor with
  change bars.
- **Rollback:** a **History** view lists the prompts chronologically with a vertical **slider**;
  moving it up unwinds changes prompt by prompt, moving it down re-adds them; **Restore** applies,
  **Cancel** discards. Later edits stay in history so they can be reapplied. History requires a Git
  repository; Xcode offers to create one. There is no per-hunk accept/reject documented; the model is
  "apply, then roll back".
- TechCrunch's launch report describes this as Xcode creating milestones at each agent change
  (journalistic description, not documentation).

### Context attachments

- Implicit context is gathered from the prompt and conversation history.
- `@` in the message field completes **symbols and files**.
- An **Attachments** pop-up (lower-left) offers "Add content from project" and "Upload files"
  (files from outside the project).
- `/` lists built-in **skills** (for example plan mode, localization with translation subagents).
- Per-agent configuration folders under `~/Library/Developer/Xcode/CodingAssistant/` hold default
  model, extra MCP servers and custom skills; plug-ins can add subagents, MCP servers and skills.

### Model and mode selection

- A **Model** pop-up in the lower-left of the message field switches the agent's model; some models
  show an extra **Reasoning** pop-up.
- Providers: built-in ChatGPT (works without account, sign-in for higher limits, upgrade link in
  settings), Claude Sonnet & Opus (sign-in), agents installed via "Get" (Claude Agent, Codex,
  Gemini config folder mentioned), any ACP agent ("Add an Agent"), and any Chat Completions provider
  hosted on the internet or locally (needs `/v1/models` and `/v1/chat/completions`).
- MDM can turn the assistant off (`CodingAssistantAllowExternalIntegrations`).
- **Unavailable model / plan:** not documented. Forum reports show an "Over daily limit" or "Limit
  Reached" message even for paid ChatGPT accounts in Xcode 26.0/26.0.1; Apple staff attributed part
  of this to misleading wording of the message *(may be outdated)*.

### Multiple agents and notifications

- Multiple conversations can run at once; switching does not lose context.
- One shared toolbar button aggregates "something is running" and "something needs you", and jumps
  to the next active conversation. No system notification is documented.

### Error display

- Not covered by the documentation. Forum threads report: Claude Agent OAuth token silently expiring
  in 26.4 and needing manual re-sign-in every 12-24 hours, surfacing as a 401 / "OAuth token has
  expired"; Claude Agent and Codex returning a generic "Your request couldn't be completed" in the
  26.3 RC; a regressions thread for 26.4. These are user reports, not confirmed by Apple.

### Keyboard

- Command-0 toggles the coding assistant; Return submits; Delete removes selected conversations;
  Command-click multi-selects. No further shortcut list is documented.

### Accessibility

- A VoiceOver user's teardown of the 26.4 RC (March 2026) reports: Command-0 shows the sidebar but
  does not move focus into it; several controls are unlabeled or mislabeled (a history control
  announced by its icon name, the prompt field announced as a source editor); the response area is
  announced only as a list and can read on without stopping; no announcement when a response
  completes; long responses cannot be copied in full. These are one tester's findings.

### Praised / criticised

- Praised: the History slider as a simple mental model for rollback; annotations on artifacts.
- Criticised: sign-in and quota messages that blame the wrong cause; token expiry; accessibility gaps.

**Sources**
- Apple, Writing code with intelligence in Xcode: https://developer.apple.com/documentation/xcode/writing-code-with-intelligence-in-xcode (read via https://developer.apple.com/tutorials/data/documentation/xcode/writing-code-with-intelligence-in-xcode.md)
- Apple, Setting up coding intelligence: https://developer.apple.com/tutorials/data/documentation/xcode/setting-up-coding-intelligence.md
- Apple, Extending and customizing agents: https://developer.apple.com/tutorials/data/documentation/xcode/extending-and-customizing-agents.md
- Apple Newsroom, Xcode 26.3 agentic coding (2026-02-03): https://www.apple.com/uk/newsroom/2026/02/xcode-26-point-3-unlocks-the-power-of-agentic-coding/
- TechCrunch (2026-02-03): https://techcrunch.com/2026/02/03/agentic-coding-comes-to-apples-xcode-26-3-with-agents-from-anthropic-and-openai/
- Forum, Claude Agent OAuth token expiry 26.4: https://developer.apple.com/forums/thread/821662 *(search snippet)*
- Forum, Claude 401 in 26.4: https://developer.apple.com/forums/thread/821766 *(search snippet)*
- Forum, 26.3 RC "request couldn't be completed": https://developer.apple.com/forums/thread/816369 *(search snippet)*
- Forum, ChatGPT Plus not recognised / daily limit: https://developer.apple.com/forums/thread/797992 *(search snippet)*
- Forum, 26.4 regressions: https://developer.apple.com/forums/thread/819972 *(not readable, HTTP 502; title only)*
- Taylor Arndt, Taylor's Teardowns: Xcode Intelligence (2026-03-21): https://taylorarndt.substack.com/p/taylors-teardowns-xcode-intelligence

---

## 2. Android Studio: Gemini / AI agent mode

### Layout and information architecture

- The agent lives in an **Agent** tool window opened from the tool window bar; sign-in and onboarding
  happen there on first use.
- **New Chat** (plus icon) in the Agent pane starts a new thread; several threads can run **in
  parallel**, and a **Recent Chats** panel/tab switches between them and shows progress. History is
  stored with the Google account, so it survives signing out or switching accounts (January 2026).
- AI features also appear in context: "Fix with AI" links in Build output, Logcat and Compose Preview
  render errors; Transform UI from the Compose preview; App Quality Insights crash analysis.

### States

- Documented: working on a plan with tool calls; **waiting for acceptance of a change** (each edit
  must be accepted by default); permission prompt for tools; done.
- Empty/onboarding: sign-in inside the tool window. No dedicated documentation of streaming,
  cancelled or error states was found.

### Approvals and diffs

- **Permissions** (2026 model): in-chat prompt with **Allow** (once) and **Always allow**. Granting a
  high-level permission (for example write files) authorises related sub-tools; common read commands
  such as `ls` or `grep` pass silently under existing read access. Sensitive files (SSH keys, password
  files, `.aiexclude`) always need separate authorisation.
- Permissions are audited in Settings > Tools > AI > **Agent Permissions**; a separate **Agent Shell
  Sandbox** page limits network access and file writes.
- **Changes drawer** (Otter 3 Feature Drop, January 2026): edited files appear under **Files to
  review**; keep or revert per file or all at once; clicking a file opens its diff in the editor where
  it can be refined. An "Don't ask to edit files" option in Agent Options lets several edits land in
  the drawer without per-edit confirmation.
- The June 2025 launch described an **Auto-approve** toggle for fast iteration *(may be outdated;
  apparently superseded by the permissions model)*.
- No per-hunk accept/reject and no checkpoint/rewind beyond per-file revert are documented.

### Context attachments

- `@` in the chat input opens a file completion menu; multiple files per query; an "x" removes an
  attachment.
- Image attachments for generating UI from a mock or matching a target image.
- **Rules** (Prompt Library, IDE-level or project-level in `.idea/project.prompts.xml`), applied to
  every prompt and de-selectable per prompt via a **Context** control; `AGENTS.md` files;
  `.aiexclude` to keep files out of context; skills; MCP servers including remote ones.
- Agent tools include deploying to a connected device, screenshots, Logcat and `adb shell input`.

### Model and mode selection

- A **model picker** in the AI chat window. The default Gemini model is free with a limited context
  window; adding a Gemini API key unlocks newer models and larger windows.
- Since January 2026, remote providers (OpenAI-compatible URL + API key, Anthropic, OpenRouter) and
  local models (LM Studio, Ollama) can be added under Settings > Tools > AI > **Model Providers**,
  with Refresh to list models and checkboxes to choose which appear in the picker.
- Third-party models carry a warning that some Studio AI features may not work; chat and agent are
  supported. How the UI marks an unsupported feature is not documented.

### Multiple agents and notifications

- Parallel threads, monitored via Recent Chats. No documented notification or needs-input badge.

### Error display

- Official troubleshooting covers only "no AI features" (version, sign-in) and response quality.
- A March 2026 forum report shows the agent stopping with a generic "resource exhausted ... quota"
  message, while the IDE log shows HTTP 429 naming a different model than the one selected and a
  reset time of about ten hours; the user saw no matching limit on any quota page. Sentiment:
  "How is this so broken?"
  ([forum](https://discuss.ai.google.dev/t/android-studio-gemini-usage-almost-useless-due-to-resource-exhausted-errors/135792)).
  The useful facts (which model, when it resets) were only in the log, not in the chat.

### Keyboard and accessibility

- No agent-specific shortcuts or accessibility notes were found in the documentation.

**Sources**
- Agent Mode: https://developer.android.com/studio/gemini/agent-mode
- Manage permissions: https://developer.android.com/studio/gemini/permissions
- Attach files: https://developer.android.com/studio/gemini/attach-file
- Use a remote LLM: https://developer.android.com/studio/gemini/use-a-remote-model
- Features overview: https://developer.android.com/studio/gemini/features
- Rules: https://developer.android.com/studio/gemini/rules *(search snippet)*
- Troubleshooting: https://developer.android.com/studio/gemini/troubleshooting
- Android Developers Blog, Otter 3 Feature Drop (2026-01-15): https://android-developers.googleblog.com/2026/01/llm-flexibility-agent-mode-improvements.html
- Android Developers Blog, agent mode launch (June 2025, may be outdated): https://android-developers.googleblog.com/2025/06/agentic-ai-takes-gemini-in-android-studio-to-next-level.html
- Forum, resource exhausted (2026-03-24): https://discuss.ai.google.dev/t/android-studio-gemini-usage-almost-useless-due-to-resource-exhausted-errors/135792

---

## 3. Visual Studio (2022 17.14+ / 2026 18.x): GitHub Copilot Chat and agent mode

### Layout and information architecture

- **GitHub Copilot Chat** tool window (View > GitHub Copilot Chat) plus **inline chat** in the editor
  (context menu > Chat); inline chat can be promoted to the window ("Add to Chat" / "Continue in chat
  window").
- A **mode/agent picker** at the bottom of the chat: Ask, Agent, Plan, and IDE agents (Debugger, Git,
  Modernize, Profiler, Test; also addressable as `@debug`, `@profiler`, `@test`, `@vs`). Since July
  2026 an **Agent (Preview)** built on the Copilot SDK; since 18.12 the "new Copilot chat experience"
  is on by default (opt-in in 18.11).
- A **Tools** icon opens a checklist of built-in tools, MCP tools (off by default) and skills.
- A **chat history panel** (2026) lists sessions with title, preview of last message and last-updated
  time. VS 2022 used a thread dropdown instead.
- A **context window indicator** (donut) in the input shows usage; selecting it shows a breakdown and
  offers **Summarize conversation**; `/compact` does the same.

### States

- **Working:** agent mode keeps iterating until the goal is met or it needs input; the new experience
  shows step-by-step progress including commands and their output, and **live subagent cards** with
  each subagent's model and steps.
- **Steering:** the new experience lets the user steer a running task or cancel a queued message.
- **Waiting for approval:** confirmation card before a terminal command or a non-built-in tool.
- **Cancelled:** cancelling stops all running tools and terminal commands.
- **Done:** responses list a **References** dropdown showing what context was used; the new
  experience shows the credit cost per request.
- **Planning:** an optional planning tool set writes a visible Markdown plan and a hidden JSON plan;
  the separate **Plan** agent drafts a plan with read-only tools and hands off with **Implement plan**.

### Approvals and diffs

- Tool confirmation with an **Allow** dropdown: this time, for the session or solution, or always;
  reset in Tools > Options > GitHub > Copilot > Tools. Docs warn that terminal commands run with the
  IDE's own permissions and should be read before approval.
- Edits stream directly into the editor. A **Total changes** list in the chat window shows edited
  files; each file can be reviewed with **keep/undo per chunk**; Keep/Undo for all edits since the last
  decision. Since 18.6 a **multi-file summary diff** shows all changes in one tab with granular
  accept/undo.
- **Checkpoints:** a Restore control next to the checkpoint before a prompt reverts everything after
  it. Stepwise undo/redo is explicitly not supported.
- In Ask mode, code blocks offer Copy, Add to new file, and Apply (diff preview; Tab applies, Esc
  discards).

### Context attachments

- Implicit: active file and selection. `+` button to add attachments.
- `#` references for files, line ranges (`#File.cs: 66-72`), methods/classes, `#changes`
  (uncommitted), `#commit:` (with a recent-commit picker), `#output` (Build, Debug, Tests and other
  output panes); `@workspace` for the solution; URLs (static public HTML only).
- **Add to Chat** from Git History, File History, Blame and the Git Repository window (branches);
  multi-select commits.
- Up to three images per prompt (PNG, JPEG, single-frame GIF), via paste or upload.
- Custom instructions including organisation-wide ones (July 2026), custom agents in
  `.github/agents/*.agent.md`.

### Model and mode selection

- **Model picker** with pinned models; selection persists across threads; **Manage models** view
  compares cost, capabilities and context window; per-model **thinking effort** (Low/Medium/High).
- Availability depends on subscription and model status; Business/Enterprise need an admin policy
  for preview models. BYOK (18.10+, preview): Foundry, OpenAI, Anthropic, Ollama; the UI "indicates"
  when a capability is not supported by a BYOK model.
- Admins can disable agent mode entirely via a GitHub policy.
- What happens when a model is not in the plan is not described in the Visual Studio docs.

### Multiple agents and notifications

- One chat window with history; subagent cards inside a session. The April 2026 update introduced
  cloud agent integration and the July 2026 update a handoff of work started in the CLI, GitHub app or
  VS Code into Visual Studio *(details not documented in the pages read)*. No needs-input notification
  is documented.

### Error display

- Not covered in the docs. Community reports: agent mode "erroring out in almost every chat thread"
  and being slow compared with VS Code (GitHub discussion, October 2025 with replies into 2026); an
  Enterprise user seeing every request fail instantly with a bare `rate_limited` *(search snippet)*;
  billing complaints after the June 2026 move to AI credits, including a request for per-session usage
  visibility (Visual Studio Magazine, August 2026).

### Keyboard

- Enter sends; Ctrl+N new thread; in VS 2022, Ctrl+PgUp/PgDown switch threads and Ctrl+Shift+T
  expands the thread dropdown *(may be outdated for 2026)*; Tab/Esc apply or discard inline diffs;
  Ctrl+Break cancels a build.

### Accessibility

- GitHub publishes an Accessibility Conformance Report for Copilot in Visual Studio (updated
  2026-09-08), but the detailed findings live on Microsoft's ACR site and were not read. No
  chat-specific screen-reader guidance was found for Visual Studio.

**Sources**
- Use Agent Mode (updated 2026-10-13): https://learn.microsoft.com/visualstudio/ide/copilot-agent-mode
- About Copilot Chat (updated 2026-11-12): https://learn.microsoft.com/en-us/visualstudio/ide/visual-studio-github-copilot-chat
- Manage chat context (updated 2026-10-08): https://learn.microsoft.com/en-us/visualstudio/ide/copilot-chat-context-references
- Using AI models (updated 2026-10-14): https://learn.microsoft.com/en-us/visualstudio/ide/copilot-select-add-models
- Copilot Edits / summary diff: https://learn.microsoft.com/visualstudio/ide/copilot-edits *(search snippet)*
- VS July 2026 update: https://devblogs.microsoft.com/visualstudio/visual-studio-july-update-meet-the-new-agent-powered-by-copilot-sdk
- VS April 2026 update (cloud agent): https://devblogs.microsoft.com/visualstudio/visual-studio-april-update-cloud-agent-integration/ *(search snippet)*
- GitHub discussion #176936: https://github.com/orgs/community/discussions/176936
- Visual Studio Magazine (2026-08-07): https://visualstudiomagazine.com/articles/2026/08/07/copilot-credit-complaints-keep-coming-too-expensive-to-use.aspx *(search snippet)*
- ACR Copilot for Visual Studio: https://accessibility.github.com/conformance/copilot-vs

---

## 4. Warp (agentic terminal)

### Layout and information architecture

- Two input modalities in each terminal pane: **terminal mode** (plain shell input, hint bar such as
  "⌘↩ new agent") and an **agent conversation view** with a different background colour and an
  **input toolbelt**: model selector, auto-detection toggle, context usage, fast-forward
  (auto-approve) toggle, voice, file/image attachment, context chips. The toolbelt is user-editable
  (reorder, hide, move left/right) and persists.
- Natural-language **auto-detection** labels input as agent or shell before sending, marked
  "(autodetected)"; it runs locally; ⌘I overrides; `!` forces shell; a denylist stops commands being
  misread as prose.
- A **Conversation Panel** lists conversations (⌘⇧H), a **conversation selector** (⌘Y), `/fork`
  variants, and cloud conversations shown alongside local ones.
- The **Agent Management Panel** lists every interactive conversation and cloud run in one list with
  tabs Personal / All and filters for source (interactive, CLI, API, Slack/Linear, scheduled), day,
  creator, status. Orchestrated local child agents appear as **pills** above the agent header.
- A **plan panel** (⌘⌥P) and a **Code Review panel** (⌘⇧+).

### States

- Run states (Management Panel): **Working** (queued or running), **Blocked** (waiting for input or a
  required step), **Canceled** (interactive only), **Failed/Errored**, **Success**.
- Notification kinds: **Complete**, **Request** (blocked on command approval, permission or idle
  prompt), **Error**.
- Paused or cancelled conversations can be resumed (⌘⇧R).

### Approvals and diffs

- **Agent Profiles** set per-action autonomy for: apply code diffs, read files, create plans,
  execute commands, interact with running commands, ask clarifying questions, and MCP calls. Levels:
  **Agent decides / Always ask / Always allow / Never** (for diffs, "Agent decides" behaves like
  "Always ask").
- **Command allowlist** (regex, empty by default) and **denylist** (defaults include `rm`, `curl`,
  `wget`, `eval`); denylist wins over everything except "Run until completion", which bypasses it by
  default unless a setting is turned off; team denylists from the admin panel are never bypassed.
- **Run until completion** (⌘⇧I) auto-approves the rest of the task; a button overlay in the corner
  enables auto-approve or ends the interaction.
- **Diffs** open in an inline editor before anything touches disk: changes grouped in **hunks**,
  ↑/↓ between hunks, ←/→ between files, **Enter** accept, **R** refine with natural language (agent
  regenerates), **E** edit manually, Esc exit, Ctrl+C cancel. With "Always allow" diffs apply without
  review.
- The **Code Review panel** (needs a Git directory) shows accumulated changes; per file: attach the
  diff as context, discard the file's changes, open in editor; inline comments batched and sent back to
  the agent ("Interactive Code Review"), also for third-party CLI agents.

### Context attachments

- Terminal **blocks** (command + output) attach to a conversation; commands run inside a conversation
  are scoped to it and automatically in context; text selections; `@` menu for files and symbols;
  images; rules, skills, MCP servers and codebase context shared across app, CLI and cloud.

### Model and mode selection

- Model selector chip and `/model`; each profile has a **base model** and an optional separate
  **planning model**.
- **Fallback:** if the selected model is temporarily unavailable (outage, capacity), Warp falls back
  automatically and switches back when the model returns. Exhausted quotas instead pause
  Warp-provided inference with "Monthly request/credit limit exceeded"; balance under Settings >
  Billing and usage. Whether fallback also applies to quota exhaustion is not stated.

### Multiple agents and notifications (strongest of this set)

- **Toasts** in the window corner when an agent in another tab needs attention: auto-dismiss after a
  few seconds, hover pauses, click jumps to the session, at most two at once.
- **Tab status icons** (working, blocked, completed, errored) and an **attention badge** for unread.
- **Notification mailbox** (bell icon): filters All tabs / Unread / Errors (filters appear only when
  relevant), Mark all as read, click opens the tab; items become read when the tab is visited.
- **Desktop notifications** when Warp is in the background (needs OS permission).
- Third-party CLI agents (Claude Code, Codex, OpenCode) report into the same system after a one-time
  plugin setup.
- In orchestrated runs only the parent conversation notifies; blocked children must be opened from the
  pill bar *(a known gap)*.

### Error display

- Errors are a first-class notification kind with their own mailbox filter. Quota errors have named
  messages and point to the billing page. A separate 403 "account blocked from AI features" exists.

### Keyboard

- Fully keyboard-driven: ⌘↩ new conversation / send with attached blocks, ⌥⌘↩ cloud conversation, Esc
  back to terminal, Ctrl+C stop, ⌘Y selector, ⌘⇧H list, ⌘I toggle, ⌘⇧R resume, ⌘⇧I auto-accept,
  ⌘⇧+ code review, ⌘⌥P plan; `/`, `@`, `!`, `?` prefixes. Mailbox: ↑/↓, Enter, Shift+Tab cycles
  filters, Esc closes.

### Accessibility

- Not documented in the pages read.

**Sources**
- Terminal and agent modes: https://docs.warp.dev/agent-platform/local-agents/interacting-with-agents/terminal-and-agent-modes/
- Agent notifications: https://docs.warp.dev/agents/capabilities/agent-notifications/
- Managing agents: https://docs.warp.dev/agents/using-agents/managing-agents
- Agent profiles and permissions: https://docs.warp.dev/agent-platform/capabilities/agent-profiles-permissions
- Code diffs: https://docs.warp.dev/agent-platform/local-agents/code-diffs/
- Code review: https://docs.warp.dev/code/code-review/ *(search snippet)*
- Warp Agents overview: https://docs.warp.dev/agent-platform/warp-agents
- FAQs (quota messages): https://docs.warp.dev/agents/getting-started/faqs/ *(search snippet)*
- Model choice (fallback): https://docs.warp.dev/agents/inference/model-choice/ *(search snippet)*

---

## 5. Amp (Sourcegraph spin-off)

Amp changed shape repeatedly during 2026; facts below are dated.

### Layout and information architecture

- **Surfaces:** web app (ampcode.com), desktop and mobile apps, and the CLI. The **VS Code and Cursor
  extensions were removed** (announced 2026-02-19, switched off around 2026-03-05 per secondary
  sources); a January 2026 **Agents Panel** in the extension is therefore historical.
- **Threads** are server-side and shared across all clients ("same agent, same threads everywhere").
  A **sidebar** shows recent threads (pinned first, then grouped by project, "Show Older");
  **Activity** lists all visible threads including teammates', with filters (time, status, author,
  project) stored in the URL; each project page lists its threads.
- The June 2026 UI redesign targets "watching and driving" many long-running agents from one place;
  every active thread is remote-controllable from web or phone (send, queue/dequeue, cancel), with
  optional passkey for remote control. The TUI sidebar was later removed again (August 2026).
- **Artifacts** (November 2026): documents owned by a thread, opened in a pane next to it; the agent
  writes plans and reports there instead of long replies; user edits are read and respected by the
  agent on its next pass.

### States

- Thread list states: active, **pinned**, **snoozed** (hidden and muted until a time, a new message,
  or the agent's reply), **archived** (readable by URL, unarchive within limits), **unread** (dot;
  "Mark as Unread"), **multiplayer** (contributors can prompt, viewers read), read-only.
- In-turn: **queuing** is default (messages sent while busy join a queue); **steering** delivers a
  queued message at the next tool result. ↑ selects a queued message, Enter steers it, Esc twice
  interrupts and sends immediately.
- **Compaction:** at 90 % context the thread is summarised and continues (this replaced "handoff").
- An `ask_user_choice` tool (built-in since September 2026) lets the agent ask a multiple-choice
  question.

### Approvals and diffs

- Since the May 2026 rebuild Amp **does not ask before running tools** by default (formerly the
  `--dangerously-allow-all` flag). The old rule system (ask/allow/reject/delegate per tool with
  argument patterns, `amp permissions test`) survives as a built-in plugin; policy moved to the plugin
  API, which can show confirm/select/input UI. Amp's stated reasoning: git makes edits cheap to undo,
  agents need feedback from real tools, and string-based checks are brittle.
- **Changes pane:** committed and uncommitted changes, files ordered by importance with generated
  files de-emphasised (alphabetical over 500 files), commit picker (all since merge base, uncommitted
  only, single commit, compare with a remote branch), Ship/Review/Sync actions for remote runs.
- **Rollback of file changes when editing or restoring a message was removed** in the rebuild.
- Agent commits carry an `Amp-Thread-ID` trailer linking git history to the conversation.

### Context attachments

- Thread references by URL or `@T-…` (CLI `@@` to search); `AGENTS.md`; skills; plugins.

### Model and mode selection

- 2025: modes smart / rush / deep / large. July 2026: a four-step **dial** (low/medium/high/ultra)
  by task difficulty, mapped to model pairs (writer + "oracle" reviewer), Ctrl+S in the CLI.
  November 2026: **dial removed**, replaced by a **model selector** below the prompt box with an
  effort level per thread, switchable mid-thread (takes effect on the next message, the switch is
  recorded in the transcript, and the vendor warns the first message after a switch costs more
  because caches are per model). Each row shows an icon for who bills it (Claude plan, ChatGPT plan,
  Amp credits); a side card explains the highlighted model. New threads start on a "Staff Pick" or a
  user default.
- Unavailable/not-in-plan behaviour is not documented. Free use was capped at $10/day (January 2026).

### Multiple agents and notifications

- Many concurrent threads; Puck (an orchestrating agent, voice control since August 2026); mobile and
  desktop apps advertise notifications. Unread dots are the documented signal; snooze mutes.

### Error display, keyboard, accessibility

- No documentation of rate-limit or auth error presentation was found.
- Keyboard (CLI): Ctrl+\ thread sidebar (later removed), Ctrl+O command palette, queue/steer keys as
  above; former extension panel: j/k, Space expand, Enter open, e archive, Esc toggles list/input.
- No accessibility documentation found; voice operation ("Puck in the Car") is the closest.

### Praised / criticised

- A conference talk notes concurrent threads create an attention problem for developers used to
  uninterrupted flow; a commenter praises the subagent display and inline comments *(search
  snippets)*. Removing the editor extension drew criticism and competitor marketing.

**Sources**
- Manual: https://ampcode.com/manual
- Threads: https://ampcode.com/docs/threads
- Amp, Rebuilt (2026-05-06): https://ampcode.com/news/neo
- Agents, Everywhere (2026-06-04): https://ampcode.com/news/agents-everywhere
- Agents Panel (2026-01-09): https://ampcode.com/news/agents-panel
- The Dial (2026-07-09): https://ampcode.com/news/the-dial
- Bye Bye, Dial (2026-11-12): https://ampcode.com/news/bye-bye-dial
- Artifacts (2026-11-02): https://ampcode.com/news/artifacts
- Chronicle (changelog): https://ampcode.com/chronicle
- Permissions: https://ampcode.com/permissions
- The Coding Agent Is Dead (2026-02-19): https://ampcode.com/news/the-coding-agent-is-dead *(search snippet)*
- Kilo blog on the extension removal: https://blog.kilo.ai/p/amp-code-shuts-down-vs-code-extension *(search snippet, competitor)*

---

## 6. Augment Code (IDE extensions, Intent, remote agents)

### Layout and information architecture

- **Augment panel** in VS Code and JetBrains IDEs (JetBrains default Cmd+Option+I / Ctrl+Alt+I opens
  the panel and focuses chat). A mode dropdown in the input box: **Chat**, **Agent**, **Agent Auto**,
  plus a **Quick Ask** toggle that limits the agent to read-only tools.
- A **threads list** (redesigned 2025 with filter and search; `/threads` command for bulk management
  in late 2025).
- Inside a thread, a toggle between **Changes** and **Tasklist** views.
- **Remote agents:** cloud agents each in an isolated environment and branch, with a dashboard of
  status and progress; SSH in or open the environment in a full VS Code instance; pause, resume, stop.
- **Intent** (desktop app, public beta for macOS since February 2026; *conflicting sources* call it
  "Research Preview"): workspaces each backed by a git worktree; a **coordinator** agent drafts a
  **spec** that the user approves before code is written; **implementor** agents run in waves; a
  **verifier** checks results against the spec; the spec is a living document updated by agents;
  agents, terminals, diffs, browser and git in one window; Claude Code, Codex and OpenCode can run
  inside it.

### States

- Agent pauses with an approval affordance before terminal commands and external integrations.
- **Tasklist** states: empty circle (not started), blue half circle (in progress), green check
  (completed, ready for review). Play triangle runs one task or all sequentially; red square stops.
- **Stop** pauses the agent; sending a new prompt while it works stops it and changes course.
- **Errors** (2025-2026 changelogs): stalled responses end with a timeout message and a **retry**
  action (JetBrains); truncated responses now show an explicit failure instead of looking complete;
  interrupted streams retry automatically; Markdown parse failures show an inline notice; history
  writes retry with backoff.

### Approvals and diffs

- Default Agent: blue **play** button approves a pending command; overflow menu offers **Skip**.
  Agent Auto: edits, commands and MCP calls run without asking.
- Since September 2026 the agent asks before reading sensitive files (`.env`, keys) or files excluded
  by `.augmentignore`; workspace hooks run only in trusted workspaces.
- Every agent action expands to show file diffs, full terminal command and output, and integration
  results. Per-file accept/reject is not documented.
- **Checkpoints:** workspace snapshots saved automatically; a reverse-arrow icon restores a step; the
  agent can keep working while the user reviews.
- After each Tasklist task, the Changes view shows that task's diffs.

### Context attachments

- Default context: workspace and open file; add files/folders; images via paperclip; **Enhance
  Prompt** button rewrites the prompt with codebase references for review before sending; Context
  Engine (semantic index); Memories; MCP; Tasklists from Jira or Linear tickets.

### Model and mode selection

- Model dropdown in the panel, scoped to Agent in the current workspace. Credit-based pricing since
  October 2025 (later relabelled dollar-usage billing, *single source*). Behaviour for models outside
  the plan is not documented.

### Multiple agents and notifications

- Remote agents notify when they finish or need attention; desktop notifications focus the correct
  VS Code window and include the agent name. Intent runs several agents per workspace.

### Keyboard and accessibility

- Enter submits; Ctrl/Cmd+Enter "submit immediately"; both rebindable (September 2026); shortcuts
  scoped to the focused context (JetBrains). Auggie CLI: Option/Alt+Enter queues a follow-up.
- No accessibility documentation found.

### Praised / criticised

- Strong backlash over the October 2025 move from per-message to credit pricing (The Register,
  user reports of large bill increases). Not a UI issue, but it drove requests for visible per-user
  usage dashboards, which Augment then added.

**Sources**
- Using Agent: https://docs.augmentcode.com/using-augment/agent
- Tasklist: https://docs.augmentcode.com/using-augment/tasklist
- Changelog: https://augmentcode.com/changelog
- JetBrains shortcuts: https://docs.augmentcode.com/jetbrains/setup-augment/jetbrains-keyboard-shortcuts *(search snippet)*
- Remote agents product page: https://www.augmentcode.com/product/remote-agents *(search snippet)*
- VS Code 0.521.1 notes (threads list): https://www.augmentcode.com/changelog/vs-code-0-521-1-release-notes *(search snippet)*
- Intent blog (2026-02-10, updated 2026-06-18): https://augmentcode.com/blog/intent-a-workspace-for-agent-orchestration
- The Register on pricing (2025-10-15): https://www.theregister.com/2025/10/15/augment_pricing_model/ *(search snippet)*

---

## 7. Google Antigravity (Agent Manager, now Antigravity App)

Launched November 2025 as an editor plus an **Agent Manager**; by late 2026 the docs describe the
Agent Manager as having evolved into a standalone **Antigravity App**, with IDE extensions (VS Code,
JetBrains, Android Studio, Xcode, Zed and others), an Antigravity IDE and a CLI.

### Layout and information architecture

- **2025 Agent Manager** (third-party guide, November 2025, *may be outdated*): three columns:
  workspaces plus a **Playground** (isolated scratch area) on the left, an **Inbox** in the middle
  listing each task with status **Idle / Running / Blocked**, the work area on the right. Editor
  View and Manager were two windows; a Google tip advised keeping both open.
- **2026 App:** left navigation with **Projects** (one or more folders, local, Git, or SSH remote; per
  project settings and permission preset) and their conversation threads; Conversation History;
  conversations in **Local mode** or **New worktree mode**.
- A per-conversation **Overview panel** (top right) lists what the conversation produced: rows
  Review, Files, Terminal, Plugins; sections Subagents, Goals, Background Tasks (cancellable),
  Documents, Artifacts, Links, Modified Files, Uploads; empty sections hidden; sections customisable.
- A **side panel** opens artifacts, files, diffs, terminals, subagent conversations and web pages as
  tabs (preview tabs in italics); conversations can be **split** right or down.
- A "Knowledge Work" layout (v2.30+) hides Review and Terminal for non-coding work.

### States

- Inbox statuses Idle / Running / **Blocked** (2025). The editor showed a "Waiting" indicator that
  pointed users to pending inbox items.
- **Inbox removal:** forum posts from around March 2026 report the Inbox tab disappeared without a
  changelog note; one critical post calls the loss of central visibility a big usability regression
  and reports parallel agents crashing without clear cause; users requested a cross-project
  "action required" list. Whether the 2026 App has an equivalent is not documented in the pages read
  *(conflicting sources)*.
- Errors: widespread 2026 forum reports of "Agent execution terminated due to error" and HTTP 429
  RESOURCE_EXHAUSTED while the usage panel showed quota available; some users worked around it by
  switching model family *(user reports)*.

### Approvals and diffs

- **Review policy** for artifacts (2025 codelab): Always Proceed / Agent Decides / Request Review.
- **Permissions** (2026): each sensitive action is `action(target)` (files, commands, browser URLs,
  MCP `server/tool`) in **Deny > Ask > Allow** lists. Presets: **Request Review** (no sandbox, always
  ask), **Default** (sandboxed commands allowed, ask outside), **Auto** (risky commands outside the
  sandbox ask; unavailable for business accounts), **Turbo** (unrestricted). Preset switchable from the
  message box. The terminal **sandbox** limits writes to workspace and temp dirs and has no network by
  default; grants widen it.
- The **approval card** lets the user **edit the scope before allowing** (for example widen a single
  file to its directory), and the grant covers related operations for the rest of the turn; not for
  terminal commands. Browser file uploads always need one-time approval.
- **Artifacts** (implementation plan, task list, walkthrough, screenshots, browser recordings,
  diagrams, interactive HTML) are the review objects; the user comments on them like a document and the
  agent incorporates feedback without stopping.
- **Review pane:** changed files with status letters; compare **Uncommitted**, **Branch**, or **Agent
  Edits** only, or a single turn; split/stacked, whitespace, search; stage/unstage/discard per file;
  **discarding is immediate without confirmation** and deletes untracked files; inline comments on
  lines or ranges attach to the next message; unsent comments prompt before exit; commit with
  agent-written message, amend, push.
- No checkpoint/rewind feature is documented.

### Context attachments

- `+`, `@` and `/` in the chat input; rules, skills, hooks, plugins, MCP, knowledge base (agent saves
  learnings), browser sub-agent (asks permission, needs Chrome), voice mode.

### Model and mode selection

- Selector under the prompt box; choice persists per conversation; switching mid-run takes effect
  after the current turn. Reasoning levels Low/Medium/High (+Extra on some); an **Orchestrator**
  option pairs a planner with a faster executor.
- **Models outside the plan appear greyed out** in the selector with a note that a paid plan is
  required. A View Usage panel shows weekly and five-hour remaining values per model family. What
  happens at exhaustion is not documented (forum reports above suggest it is poorly communicated).
- `/plan` produces an implementation plan to approve before execution.

### Keyboard

- App: Cmd+Option+O Overview panel, Cmd+Shift+B side panel, Cmd+T new tab, Cmd+P find file, Cmd+W
  close tab, Cmd+Shift+T reopen, Ctrl+Tab cycle, Cmd+Shift+M maximise side panel, Cmd+D / Cmd+Shift+D
  split; full list under Settings > Shortcuts. CLI review: C comments on a diff line.

### Accessibility

- Not documented in the pages read.

### Praised / criticised

- Praised: artifacts and document-style comments as a review medium; inbox as one place to answer
  blocked agents (while it existed).
- Criticised (2025-2026): instability and slowdown, aggressive rate limits, a reported prompt-injection
  data-exfiltration path when auto-approval is on, inbox removal, opaque quota errors.

**Sources**
- Google Developers Blog launch (2025-11-20): https://developers.googleblog.com/en/build-with-google-antigravity-our-new-agentic-development-platform/
- Codelab, Getting started: https://codelabs.developers.google.com/getting-started-google-antigravity?hl=en
- Docs overview: https://antigravity.google/docs/overview
- Artifacts: https://antigravity.google/docs/artifacts
- Review changes: https://antigravity.google/docs/review-changes
- Permissions: https://antigravity.google/docs/permissions
- Projects: https://antigravity.google/docs/projects
- Models: https://antigravity.google/docs/models
- Side panel: https://antigravity.google/docs/side-panel
- Better Stack guide (2025-11-25, may be outdated): https://betterstack.com/community/guides/ai/antigravity-ai-ide/
- Forum, inbox removed: https://discuss.ai.google.dev/t/did-they-remove-the-inbox-in-agent-manager/126943 *(search snippet)*
- Forum, critical feedback on Agent Manager UX: https://discuss.ai.google.dev/t/critical-feedback-gemini-3-1-instability-agent-manager-ux-downgrade-and-vague-changelogs/127360 *(search snippet)*
- Forum, cross-project action-required inbox request: https://discuss.ai.google.dev/t/feature-request-cross-project-action-required-inbox-quick-access-list/169962 *(search snippet)*
- Forum, "Agent execution terminated due to error": https://discuss.ai.google.dev/t/antigravity-agent-execution-terminated-due-to-error/181727 *(search snippet)*
- Forum, 429 despite quota: https://discuss.ai.google.dev/t/persistent-http-429-resource-exhausted-across-all-models/182741 *(search snippet)*

---

## Takeaways for Ferris IDEA

### Adopt

1. **One aggregated "needs you" signal, plus a list to act on it.** Xcode's single toolbar button
   (spinning = working, warning = needs input, click = jump to next) and Warp's tab badges, toasts and
   mailbox with Unread/Errors filters show the pattern: a global indicator in the status bar or tool
   window stripe, and in the Agents tab a list sortable by "needs input first". Antigravity users
   explicitly missed it when the Inbox vanished, and asked for it across projects.
2. **Explicit run states in the Agents tab:** Working, Waiting for input, Waiting for approval,
   Failed, Done, Cancelled (Warp's Working/Blocked/Canceled/Failed/Success is a good minimal set;
   split "blocked" into question vs approval because the action differs).
3. **Approval cards that show the exact command or diff and offer scoped grants:** once / this
   session / this project / always (Visual Studio, Android Studio). Borrow Antigravity's **editable
   scope** (widen a file grant to its directory before allowing) and keep a settings page that lists
   and revokes every grant (Xcode, Android Studio, Visual Studio all have one).
4. **Deny always beats allow, and sensitive files always ask** (Warp denylist, Antigravity
   Deny > Ask > Allow, Android Studio and Augment asking for `.env`/keys separately). Fits rule 12
   (security first).
5. **A changes surface separate from the transcript:** Android Studio's "Files to review" drawer,
   Visual Studio's Total changes list, Warp's Code Review panel. Per-file keep/revert, per-hunk
   keep/undo in the editor diff, and "keep all since last decision".
6. **Keyboard-complete diff review:** Warp's hunk navigation (↑/↓ hunks, ←/→ files, Enter accept,
   R refine, E edit, Esc leave) maps well onto IntelliJ-style diff viewer actions.
7. **Rewind by prompt:** Xcode's history slider (move to a prompt, preview, Restore/Cancel, later
   steps kept for re-apply) and Visual Studio's "Restore at checkpoint" give a clear mental model.
   Prefer our own snapshot store over requiring Git (Xcode needs a repository).
8. **Comments on diffs and plans that flow into the next message** (Xcode annotations, Antigravity
   inline comments with unsent-comment warning, Warp interactive review). Batch them in the input as
   chips.
9. **Plan as a reviewable artifact with an explicit "Implement" step** (Xcode `/plan`, Visual Studio
   Plan agent, Antigravity implementation plan, Augment Intent spec). Show it in the editor area, not
   only inline in chat.
10. **Context window meter with compaction** (Visual Studio donut + Summarize conversation; Amp
    automatic compaction at 90 %), and a References/"sources used" disclosure under each answer.
11. **Queue and steer while the agent works** (Amp, Visual Studio new experience, Augment): typed
    messages queue by default; a separate action delivers one at the next tool boundary; a double
    Escape interrupts.
12. **Model picker that explains itself:** greyed-out entries for models outside the plan with the
    reason (Antigravity), per-row billing source (Amp), capability warnings for BYOK models (Visual
    Studio, Android Studio), and a transcript entry when the model changes mid-thread (Amp). Fall
    back automatically on provider outage and say so (Warp), but never silently on quota.
13. **Rich IDE context sources** via `@`/`#`: files, line ranges, symbols, uncommitted changes,
    commits, branches, build/test output panes, terminal blocks, images (Visual Studio, Warp). Our
    IDE already owns all of these; "Add to Chat" from VCS log, blame and run consoles is cheap.
14. **Conversation organisation:** rename, groups/folders, archive, pin, unread, snooze (Xcode, Amp).
    Keep it light: pin + archive + unread are the essentials.

### Avoid

1. **Generic or misleading error text.** Android Studio's "resource exhausted" message hid the real
   model and reset time in the log; Xcode's daily-limit wording blamed sign-in; Antigravity's
   "terminated due to error" and Visual Studio's bare `rate_limited` gave no next step. Every error
   card should state cause, affected model/account, when it clears, and one action (retry, switch
   model, re-sign-in), with raw details collapsed.
2. **Silent auth expiry.** Xcode's Claude token expired without refresh and surfaced as a 401.
   Detect expiry proactively and show a re-authenticate action before a run fails.
3. **No-approval defaults.** Amp's switch to "never ask" and Antigravity's Turbo preset trade safety
   for speed; Antigravity's reported exfiltration path with auto-approve on shows the risk. Rule 12
   requires the secure default; auto modes must be opt-in, visible in the input, and still honour the
   denylist (unlike Warp's "Run until completion" default bypass).
4. **Irreversible actions without confirmation.** Antigravity's discard deletes untracked files with
   no prompt; Amp removed message-level rollback. Destructive review actions need undo or a confirm.
5. **Removing a coordination surface without notice** (Antigravity Inbox, Amp's TUI sidebar).
   Treat the Agents list as a stable contract.
6. **Hiding child agents from notifications** (Warp only notifies for the parent). Sub-agents that
   block must bubble up to the global signal.
7. **Accessibility as an afterthought.** The Xcode teardown lists exactly what to test: focus moves
   into the tool window when opened by shortcut; every control has an accessible name (no icon names);
   the prompt field is announced as a chat input, not an editor; responses are a navigable structure,
   not one endless list; completion and "needs input" are announced; full responses can be copied.
   None of the seven vendors documents screen-reader behaviour for their agent UI, so this is a place
   to lead.
8. **Paying-per-switch surprises and opaque usage.** Amp warns that switching models mid-thread
   costs more; Augment and Copilot users demanded per-session usage. Show cost/usage per request or
   session where the provider reports it (Visual Studio shows credit cost per request).

### Open questions for the spec

- Should the Agents tab be a list inside the tool window (Visual Studio, Android Studio) or a
  separate manager view (Antigravity App, Warp Management Panel, Amp Activity)? The evidence favours
  both: a compact list in the tool window plus a global indicator, with a larger view optional.
- Per-hunk acceptance during the run (Warp, before write) versus apply-then-review (Xcode, Android
  Studio drawer, Visual Studio). The latter keeps the agent moving; the former is safer for
  unattended runs. A per-profile choice like Warp's "Apply code diffs" permission may resolve it.
