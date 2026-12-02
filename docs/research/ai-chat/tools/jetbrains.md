# JetBrains AI Assistant, its agents (Claude Agent, Codex, ACP) and Junie: public-source research

**Purpose:** input for the redesign of the Ferris IDEA "AI Chat" tool window (tabs Chat, Agents).
**Source type:** `DOC` (public vendor documentation and blog posts) and public community posts only
(see `docs/legal/RESEARCH_BOUNDARIES.md`). No observation of the reference installation, nothing
behind a login, no images copied. All facts are restated in our own words.
**Access date of every source:** 2026-12-01.
**Versions covered:** AI Assistant help for 2025.2, 2025.3 and 2026.3; Junie help and blog up to
June 2026; the "Air in IDEs" plugin (agent workspace) as documented for 2026.2/2026.3 EAP.

**Reading notes and caveats**

- JetBrains has three overlapping agent surfaces in late 2026:
  1. **AI Chat** (AI Assistant plugin, right-hand tool window) with a Chat mode and an agent picker
     (Junie, Claude Agent, Codex, GitHub Copilot, any ACP agent).
  2. **Junie's own tool window** (separate plugin), which JetBrains says it intends to fold into
     AI Chat.
  3. **Agent workspace / "Air in IDEs"** (bundled plugin in 2026.3 EAP): an "Agent Sessions" tool
     window with a session tree, parallel sessions, worktrees, cloud runs and a code-review flow.
  This file covers all three, because the multi-session ideas mostly live in the third.
- Several `blog.jetbrains.com` pages answered HTTP 403 to our fetcher. Facts taken from them come
  from search-result summaries only and are marked **(blog, not read in full)**.
- Docs and product names change quickly here (Air is EAP, Junie-in-chat was Beta in Dec 2025).
  Treat anything marked **(EAP)** or **(may be outdated)** accordingly.
- Where the docs are silent on an aspect we say so explicitly instead of guessing.

---

## 1. JetBrains AI Assistant: AI Chat tool window

### 1.1 Layout and information architecture

- AI Chat is a **tool window on the right toolbar**, opened by its toolbar button; it can also be
  assigned a keymap shortcut under Keymap > Tool Windows. Ctrl+Shift+' maximises/restores it.
  [AI Chat 2026.3](https://www.jetbrains.com/help/ai-assistant/ai-chat.html),
  [Keyboard shortcuts](https://www.jetbrains.com/help/ai-assistant/ai-keyboard-shortcuts.html)
- The documented elements of the window (numbered in the help page) are, roughly top to bottom:
  - a **chat mode selector** that switches between plain Chat and an agent;
  - a **model selector**;
  - an **Add attachment** button;
  - a **Send** button that also offers alternative send actions and an "edit shortcuts" entry;
  - a **Chat History** list (all chats, manageable);
  - a **New Chat** button;
  - **Show Chats in Editor Tabs**, which moves the current conversation into an editor tab;
  - an **Options** button for layout and a jump into AI Assistant settings.
  [AI Chat 2026.3](https://www.jetbrains.com/help/ai-assistant/ai-chat.html)
- **One surface, two kinds of conversation.** "Chat" answers and suggests but never edits the
  project; "Agents" do multi-step, multi-file work, report progress and leave changes that the user
  keeps or rolls back. Ctrl+\ toggles between Chat and the last selected agent (2025.2 docs).
  [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html)
- **Default agent:** since 2026.x AI Chat opens on a **"Recommended"** agent that JetBrains picks
  from benchmark runs of agent/model/reasoning-level combinations; the pick may change over time.
  [AI Chat 2026.3](https://www.jetbrains.com/help/ai-assistant/ai-chat.html)
- **Editor tabs:** when chats are moved into editor tabs, the tool window shows the history list
  instead, and several chats can be open side by side with code.
  [Customize AI Chat](https://www.jetbrains.com/help/ai-assistant/2026.3/customize-ai-chat.html)
- **History:** chats are saved **per project**, titles are generated automatically, entries can be
  renamed or deleted from the context menu, and Ctrl+F searches the list of chat names (and inside a
  chat, searches the conversation). **Chats waiting for user input carry a yellow dot** in the history
  list (2026.3).
  [Chat with AI 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html),
  [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html)
- Response language can be set globally; existing chats keep their language.
  [Customize AI Chat](https://www.jetbrains.com/help/ai-assistant/2026.3/customize-ai-chat.html)

### 1.2 States

| State | What the docs say |
|---|---|
| Empty / onboarding | Not described in the 2026.3 help beyond the element list. Activation is a prerequisite: JetBrains AI subscription, own API keys, provider account for an integrated agent, or an external ACP agent. [Product versions](https://www.jetbrains.com/help/ai-assistant/product-versions.html) |
| Thinking / working | Agents "report progress"; no detailed description of the indicator. [AI Chat](https://www.jetbrains.com/help/ai-assistant/ai-chat.html) |
| Streaming | Not described. Ctrl+Enter **interrupts** the running model/agent and sends the new prompt at once. [Keyboard shortcuts](https://www.jetbrains.com/help/ai-assistant/ai-keyboard-shortcuts.html) |
| Waiting for input | Yellow dot on the chat in history. [Chat with AI 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html) |
| Permission request | Agent-specific (see 2.x); command widgets have **Open in editor**, file entries open a diff. [Claude Agent](https://www.jetbrains.com/help/ai-assistant/claude-agent.html) |
| Error | No dedicated error section. The only documented error cause is exceeding the context window (errors or truncated answers, earlier turns dropped). [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html) |
| Done | Chat: answer with snippet actions. Agent: changed-files pane with keep / rollback. |
| Cancelled | Not described beyond "interrupt and send" (Ctrl+Enter). |

### 1.3 Applying code, approvals, diffs, undo

- **Chat mode snippets** carry actions: **Apply**, Copy, **Insert at Caret**, **Create File from
  Snippet**, and **Run** for terminal commands. Apply opens the change in the editor; the user steps
  through hunks with Next/Previous Change, then **Accept All** or **Discard All**; individual hunks
  can be reverted from the **gutter**.
  [Chat with AI 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html)
- **Agent mode** shows a diff view listing affected files; the user accepts or discards **all or per
  file**, opens a diff, groups files, or exports a **.patch** (2025.2 wording).
  [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html)
- In 2026.x the shared agent pattern (Junie, Claude Agent, Codex) is a **changed-files pane**: hover a
  file for a revert icon, or press **Rollback** to undo all.
  [Claude Agent](https://www.jetbrains.com/help/ai-assistant/claude-agent.html),
  [Codex](https://www.jetbrains.com/help/ai-assistant/codex-agent.html)
- **No named checkpoints / rewind-to-message** feature is documented for AI Chat (search across the
  2026 help found none). Per-hunk granularity exists only for Chat-mode Apply (gutter revert), not for
  agent file lists. The agent workspace relies on IDE **Local History** to compare and restore
  intermediate states. [Agents in IntelliJ IDEA](https://www.jetbrains.com/help/idea/agents-in-ide.html)
- **Regenerate this response** sits at the end of each answer. Editing a previous message is not
  documented. [Chat with AI 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html)

### 1.4 Context attachments

- **Codebase Mode** gathers project context automatically; it can be switched off so the user adds
  context manually. It ignores `.gitignore`/`.aiignore` files, but **manual attachments bypass
  `.aiignore`**. [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html)
- `@` mentions: `@thisFile`, `@selection`, `@projectStructure`, `@localChanges`, `@problems`,
  `@file:`, `@folder:`, `@rule:`, `@commit:`, `@symbol:`, `@dbObject:` (database IDEs; first use may
  ask for confirmation), `@jupyter:` (PyCharm/DataSpell).
  [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html),
  [Chat with AI 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html)
- **Add attachment** offers the same items plus **"Add context from UI"**: terminal output, console
  logs, other tool-window content. Drag-and-drop and paste also work.
- **Images:** only for models flagged as image-capable; ≤ 20 MB each; via attachment, `@file:`, paste
  or drag-and-drop.
- **Selected text** (editor or console) is attached automatically.
- **Slash commands** in chat: `/explain`, `/refactor`, `/docs`, `/web` (2025.2).
- **Trimming:** attachments larger than a configurable share of the context window are cut; trimmed
  content is marked with a **scissors icon**. Tool (MCP) responses can be trimmed the same way.
  [Chat with AI 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html)

### 1.5 Model and mode selection

- Model picker = chevron next to the model name; **Auto** balances quality and cost. Hint icons mark
  **reasoning**, **image support**, **high cost** (uses more quota) and **beta** models.
  Local models (Ollama, LM Studio, OpenAI-compatible) are added in settings.
  [AI Chat 2025.2](https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html)
- **Quota model:** monthly AI Credits; top-up credits are used once the monthly quota is gone; when
  both are exhausted cloud features stop until renewal. AI Assistant and Junie share credits. A
  credit widget in the IDE header shows the remaining balance.
  [Licensing 2026.1](https://www.jetbrains.com/help/ai-assistant/2026.1/licensing-and-subscriptions.html),
  [FAQ new AI quota (blog, not read in full)](https://blog.jetbrains.com/ai/2025/09/faq-new-ai-quota/)
- **Model not in plan / unavailable:** not described for AI Chat. In the agent workspace, the free
  "Junie Lite" tier pre-selects the Lite model and shows an **Upgrade Subscription** link for others.
  [Air authorization](https://www.jetbrains.com/help/air/air-in-ides-authorization.html)

### 1.6 Multiple chats / parallel work

- AI Chat itself documents **multiple saved chats** and editor-tab chats, plus the yellow
  "waiting for input" dot. It does **not** document running several agents concurrently with
  notifications; JetBrains positions that in the agent workspace (section 4).
  [Agents in IntelliJ IDEA](https://www.jetbrains.com/help/idea/agents-in-ide.html)

### 1.7 Error display

- No error catalogue in the docs. Community reports show the typical failure modes:
  - Quota/fair-use exhaustion surfacing as a **vague chat error**, confirmed by support only after
    reading logs.
    [Support thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/15697134647698/comments/16030460983058),
    [Fair-use thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/16664277819538/comments/30587288578322)
  - Credits burning faster than expected and no transparency about cost per request.
    [Credits thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/29142783285266),
    [Junie credits thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/26179850596882/comments/26251610729490)
  - Login failing with **HTTP 500**.
    [Login thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/32235688211346/comments/32290115586578)
- Diagnostics route: Help > Collect Logs; for ACP agents a dedicated **Get ACP Logs** action
  (section 2.3).

### 1.8 Keyboard operation

From [Keyboard shortcuts](https://www.jetbrains.com/help/ai-assistant/ai-keyboard-shortcuts.html)
(Windows/Linux keymap; macOS equivalents not listed on the page):

| Action | Shortcut |
|---|---|
| New chat | Alt+Insert |
| Send / newline | Enter / Shift+Enter |
| Send to a **new** chat | Ctrl+Shift+Enter |
| **Interrupt and send now** | Ctrl+Enter |
| Search in chat / in history | Ctrl+F |
| Maximise tool window | Ctrl+Shift+' |
| Toggle Chat ↔ last agent | Ctrl+\ (2025.2 docs; Ctrl+\ is also the in-editor generate prompt) |
| AI actions on code | Alt+Enter |

Send, New Line, Send to New Chat and Send Now are rebindable in Keymap; the Send button links there.
A community thread notes there is no keymap action for an inline chat on a selection (tracked as
LLM-22968) **(may be outdated)**.
[Shortcut thread](https://rider-support.jetbrains.com/hc/en-us/community/posts/15763721072018-keyboard-Shortcuts-for-AI-Actions),
[LLM-16786](https://youtrack.jetbrains.com/projects/LLM/issues/LLM-16786/Add-keyboard-shortcut-to-open-new-chat-with-highlighted-text)

### 1.9 Accessibility

- No AI-Chat-specific accessibility documentation found. The IDE platform supports screen readers
  on Windows/macOS (Linux/Orca from 2026.2), with known gaps such as editor diagnostics and the
  terminal not being announced; JetBrains published an accessibility roadmap in May 2026.
  [Accessibility help](https://www.jetbrains.com/help/idea/2026.3/accessibility.html),
  [Accessibility 2026 (blog, not read in full)](https://blog.jetbrains.com/platform/2026/05/improving-accessibility-in-jetbrains-ides-what-s-new-and-what-s-next-in-2026/),
  [AppleVis thread on terminal](https://applevis.com/comment/214183)
- For comparison, GitHub's own conformance report for Copilot Chat **in IntelliJ** lists a control
  that cannot be reached by keyboard (date unknown; a different product in the same host).
  [Copilot IntelliJ ACR](https://accessibility.github.com/conformance/copilot-intellij)

### 1.10 Praise and criticism

- **Criticism**
  - Marketplace rating around 2.3/5 in spring 2025 and a controversy over removed negative reviews.
    [DevClass](https://devclass.com/2025/04/30/jetbrains-defends-removal-of-negative-reviews-for-unpopular-ai-assistant),
    [Slashdot](https://slashdot.org/submission/17335679/jetbrains-ai-assistant-panned-in-jetbrains-marketplace)
    **(may be outdated)**
  - Slow chat start because Codebase Mode re-collects context for each new chat (LLM-3570);
    switching it off made chat fast again.
    [Rider thread](https://rider-support.jetbrains.com/hc/en-us/community/posts/28788804749970-AI-chat-is-slow)
  - Long conversations get laggy; UI stalls while agents stream large outputs (Codex) into the chat.
    [Long-session thread](https://rider-support.jetbrains.com/hc/en-us/community/posts/36125443356818/comments/36231196321170),
    [Grinding halt thread](https://rider-support.jetbrains.com/hc/en-us/community/posts/33480587217170/comments/33597890710674)
  - Two separate UIs (AI Chat vs Junie) were a known pain point, acknowledged by JetBrains.
    [Junie in AI chat (blog, not read in full)](https://blog.jetbrains.com/ai/2025/12/junie-now-integrated-into-the-ai-chat/)
  - Earlier: AI Assistant was bundled and could not be removed (2024), later unbundled.
    [DevClass 2024](https://devclass.com/2024/03/11/jetbrains-bows-to-user-pressure-and-unbundles-ai-assistant-in-new-intellij-idea-beta/)
- **Praise:** deep IDE context (symbols, DB objects, local changes, UI content as context) and
  multi-vendor choice (BYOK, local models, ACP agents) are the features JetBrains itself leads with;
  independent praise in our sample is thin.
  [Gartner listing](https://www.gartner.com/reviews/market/ai-code-assistants/vendor/jetbrains/product/jetbrains-ai-assistant)

---

## 2. Agents inside AI Chat: Claude Agent, Codex, GitHub Copilot, ACP agents

### 2.1 Placement

- All agents are chosen from the **agent/mode picker** of AI Chat. A typical flow per JetBrains:
  pick agent → pick operation mode and model → optionally add instructions/skills/MCP tools → prompt
  → approve/deny/auto-allow → review, keep, roll back or follow up.
  [Agents 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/agents.html)
- Claude Agent first appeared in 2025.2/2025.3 as the first third-party agent, built on Anthropic's
  Agent SDK and reaching IDE features through the JetBrains MCP server.
  [Claude Agent blog (blog, not read in full)](https://blog.jetbrains.com/ai/2025/09/introducing-claude-agent-in-jetbrains-ides/),
  [What's new IDEA 2025.3](https://jetbrains.com/idea/whatsnew)

### 2.2 Operation modes per agent (how much autonomy)

| Agent | Modes (2026.3 docs) |
|---|---|
| Claude Agent | Auto (model decides on prompts), Manual/Default (asks for sensitive ops), Accept edits, Plan (no actions), Bypass permissions; the overview page also lists "Don't Ask" – the two pages disagree on names. |
| Codex | Operation: Read-only, Workspace access, Auto review, Full access. Collaboration: Default, Plan. |
| GitHub Copilot | Agent, Plan, Autopilot. |
| Junie | Default, Plan, Goal + separate Brave selector Safe/Auto/Brave (section 3). |

Sources: [Claude Agent](https://www.jetbrains.com/help/ai-assistant/claude-agent.html),
[Codex](https://www.jetbrains.com/help/ai-assistant/codex-agent.html),
[Agents 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/agents.html).
Modes, model, **reasoning level** and a **Fast mode** toggle (faster, costlier, not every model) all
sit behind a chevron next to the chat input. Effect: the vocabulary of autonomy differs per agent,
because the IDE passes through each agent's own modes.

### 2.3 Approvals and diffs

- Permission prompts appear inline for bash commands, edits, file operations and external tools.
  - Claude Agent: **Allow once / Always allow / Deny**.
  - Codex: **Allow once / Allow for session / Allow commands starting with … / Reject**.
  - Junie: **Yes / No / Always allow** (plus allowlist actions, section 3).
- For review before deciding: click a changed file to open its **diff**; command widgets have
  **Open in editor** to see the full command.
- After the run: changed-files pane, per-file revert icon on hover, **Rollback** for all.
  [Claude Agent](https://www.jetbrains.com/help/ai-assistant/claude-agent.html),
  [Codex](https://www.jetbrains.com/help/ai-assistant/codex-agent.html)
- No per-hunk accept/reject in the agent pane is documented. The Junie GA post mentions a review mode
  with **inline accept/reject per change** (June 2026). [Junie out of Beta](https://junie.jetbrains.com/blog/junie-coding-agent-out-of-beta)

### 2.4 Context

- An **IDE-context indicator** in the input toggles automatic context: on = active file name and
  selected text are attached to each prompt; off = nothing. Other open files are **not** included –
  use `@`. [Claude Agent](https://www.jetbrains.com/help/ai-assistant/claude-agent.html)
- A **context-usage indicator** appears after the first answer: percentage of the window plus token
  count; it survives reopening the session and changes when the model changes.
- `/` opens the agent's own commands (MCP tools are not listed there).
- Instruction files: Claude Agent reads `CLAUDE.md`; Junie/Codex read `AGENTS.md`; Copilot reads both.
  **Claude Agent, Codex and Copilot ignore `.aiignore`**, Junie honours it – a privacy difference
  that the UI does not surface per agent. [Agents 2026.3](https://www.jetbrains.com/help/ai-assistant/2026.3/agents.html)
- MCP: "Pass custom MCP servers" and "Pass IntelliJ MCP server" switches per agent (the latter needed
  for database tools in DataGrip).

### 2.5 ACP agents (Agent Client Protocol)

- **Registry** (launched January 2026 with Zed): install from the picker entry "Install From ACP
  Registry…" or Settings | Tools | AI Assistant | Agents. The IDE downloads the agent and prepares a
  Node.js/Python runtime. Updates show a **blue dot** and an Update button. No JetBrains AI
  subscription needed; admins can restrict the registry.
  [ACP](https://www.jetbrains.com/help/ai-assistant/acp.html),
  [ACP registry (blog, not read in full)](https://blog.jetbrains.com/ai/2026/01/acp-agent-registry/),
  [Zed: ACP Registry is live](https://zed.dev/blog/acp-registry)
- **Custom agents:** "Add Custom Agent" opens `~/.jetbrains/acp.json` (`agent_servers` with command,
  args, env; `default_mcp_settings`). Detected local agents are offered via "Add to configuration".
  Custom agents have a distinguishing icon in the picker.
- **Auth:** registry agents may ask for an API key on first use; custom agents usually expect a
  terminal login. Credentials are stored in the user configuration.
- **Errors and logs:** troubleshooting is manual (validate JSON, restart IDE, use full executable
  path, try the agent in a terminal). **Get ACP Logs** downloads an archive; an extended-logging
  registry key adds full request/response logs with a warning that they may contain chat content.
  Not supported under WSL. [ACP](https://www.jetbrains.com/help/ai-assistant/acp.html)
- Community reports show **raw process errors surfaced as text** ("Failed to initialize ACP process
  … exit code 1 … [unauthenticated]"), login not possible in Remote Development because the agent
  cannot open a browser on the remote host, and auth loops (LLM-27896) or "Authentication Required"
  regressions (LLM-27585).
  [Cursor forum: cannot login](https://forum.cursor.com/t/jetbrains-acp-can-not-login/154803),
  [Cursor forum: 2025.3.3](https://forum.cursor.com/t/idea-2025-3-3-cursor-acp-doesnt-work/153819),
  [Junie auth thread](https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/35370095574418/comments/35489499745938)

### 2.6 Authentication and plan constraints

- Claude Agent: JetBrains AI subscription, Anthropic API key, or Anthropic Console. A **Claude
  consumer subscription cannot authorise Claude Agent in the chat surface**; it works only by running
  Claude Code in a terminal session of the agent workspace.
  [Claude Agent](https://www.jetbrains.com/help/ai-assistant/claude-agent.html),
  [Air authorization](https://www.jetbrains.com/help/air/air-in-ides-authorization.html)
- Codex: JetBrains AI, OpenAI API key, or ChatGPT account.

---

## 3. Junie (JetBrains' own coding agent)

### 3.1 Layout and information architecture

- Two homes: **inside AI Chat** (recommended; selected via the Junie logo in the picker) and a
  **standalone Junie tool window** on the right sidebar (separate plugin). JetBrains announced in
  Dec 2025 that the separate UI will be deprecated and merged into AI Chat.
  [Junie IDE plugin](https://junie.jetbrains.com/docs/junie-ide-plugin.html),
  [Junie agent](https://www.jetbrains.com/help/ai-assistant/junie-agent.html)
- The same agent powers AI Chat, the Junie tool window and Junie CLI; the IDE integration talks to it
  over ACP. [Junie out of Beta, 2026-06-17](https://junie.jetbrains.com/blog/junie-coding-agent-out-of-beta)
- Standalone-window structure: a **prompt window with a mode picker**, a **multi-step plan** with
  progress, a **Junie terminal** pane for command output (where the user can type input if a command
  waits), and a **Done panel** listing changed/added files after the task.
  [Junie IDE plugin](https://junie.jetbrains.com/docs/junie-ide-plugin.html)
- 2025 design intent: the plan view used a **two-column layout** – high-level direction and the
  concrete steps being executed.
  [What's next for Junie, May 2025 (blog, not read in full)](https://blog.jetbrains.com/junie/2025/05/what-s-next-for-junie-building-a-smart-and-controllable-ai-coding-agent/)

### 3.2 Modes

- Standalone plugin: **Code** (plans, edits, runs tests and commands, verifies) and **Ask**
  (read-only exploration, planning), plus **Auto** where Junie picks.
- In AI Chat (2026.3): **Default**, **Plan** (prepares a plan and waits for approval) and **Goal**
  (works autonomously toward a configured goal). **Debug mode** (IDEA Ultimate) uses debugger MCP
  tools to set breakpoints and inspect state.
  [Junie agent](https://www.jetbrains.com/help/ai-assistant/junie-agent.html)
- **Plan mode as a document:** tabs Requirements / Technical design / Testing / Delivery steps;
  stored as Markdown in `.junie/plans`; Junie asks multiple-choice or free-form questions when the
  request is unclear; the session pauses with options *confirm and implement / view full plan / open
  the plan file / save and stop*. Plan mode applies only to the next prompt.
  [Junie CLI plan mode](https://junie.jetbrains.com/docs/junie-cli-plan-mode.html),
  [Junie out of Beta](https://junie.jetbrains.com/blog/junie-coding-agent-out-of-beta)
- "Eco mode" (agent workspace): routine work goes to a cheaper companion model while the chosen
  model plans. [Air: interact](https://www.jetbrains.com/help/air/air-in-ides-interact-with-the-agent.html)

### 3.3 Approvals, Brave mode, allowlist

- Default: approval before terminal commands, code execution, MCP calls, file ops outside the
  project. Reading and editing project code needs no approval.
- **Brave selector** next to the input in AI Chat: **Safe** (confirm every command), **Auto** (run
  safe commands, confirm the rest), **Brave** (no confirmation). The docs warn of data loss and
  security risk and recommend the allowlist instead. Standalone plugin: a Brave checkbox. CLI:
  Off/Auto/On via `/brave` or Ctrl+B.
  [Junie agent](https://www.jetbrains.com/help/ai-assistant/junie-agent.html),
  [Junie slash commands](https://junie.jetbrains.com/docs/slash-commands.html)
- **Approval affordances at the pending action:** a *More actions* menu offers: allow this exact
  command / **allow similar commands** (Junie proposes a regex) / allow all actions of this type /
  open allowlist settings. [Junie IDE plugin](https://junie.jetbrains.com/docs/junie-ide-plugin.html)
- **Action Allowlist** rule types: Terminal (exact, Java regex preferred; `ls`/`cd`/`pwd` allowed by
  default, but chained commands still ask), RunTest/Build, Preview, MCP (all-or-nothing for now),
  read/write outside project, edit build scripts (risky edits still ask), edit config/hidden files
  (`.idea/`, `.env`, `.claude/` ask by default), **read files with secrets** (`.env`, `.pem`,
  `credentials` ask). A **Check Command** button tests a command against the rules. The documented
  regex patterns exclude `; & | < > @ $` to block chaining, redirection and expansion.
  [Action allowlist](https://junie.jetbrains.com/docs/action-allowlist.html)
- `.aiignore` makes Junie ask before reading/editing listed paths (names remain visible).
- CLI has a **sandbox mode** limiting filesystem access even in brave mode (EAP, macOS/Linux).

### 3.4 Diffs, review, rollback

- Reported changes link to the **diff viewer**; the **Done panel** allows per-file revert, then
  accept or reject the whole result; in AI Chat the changed-files pane offers per-file revert and
  **Rollback** all. [Junie IDE plugin](https://junie.jetbrains.com/docs/junie-ide-plugin.html),
  [Junie agent](https://www.jetbrains.com/help/ai-assistant/junie-agent.html)
- `/review` (plugin and CLI): scope unstaged / staged / diff against main; an interactive walkthrough
  explains each change and its rationale; review mode has inline accept/reject per change.
  [Junie out of Beta](https://junie.jetbrains.com/blog/junie-coding-agent-out-of-beta)
- CLI `/revert` exists; no named checkpoints documented.

### 3.5 Context

- Active file + selection with IDE context on; `@` for other files; context indicator with the
  explicit warning that a full window makes Junie lose track of earlier parts.
  [Junie agent](https://www.jetbrains.com/help/ai-assistant/junie-agent.html)
- Persistent guidelines in `.junie/AGENTS.md` (path configurable); MCP servers in
  `.junie/mcp/mcp.json`, at most 100 tools in total; the MCP settings table has a **Status column whose
  icon tooltip shows the connection error**, and expanding a row lists the server's tools.
  [Junie IDE plugin](https://junie.jetbrains.com/docs/junie-ide-plugin.html)

### 3.6 Sessions, background work, notifications

- CLI: `/history` (search, delete, switch, resume), `/branch` (fork conversation), `/new`, `/title`;
  `/stats` with aliases `/usage /cost /quota /balance /credits`; `/context`; Ctrl+T for subagent
  tasks; Ctrl+N toggles notifications. [Junie slash commands](https://junie.jetbrains.com/docs/slash-commands.html)
- Long tasks can run asynchronously and be followed from another device (GA post). Parallel tasks and
  a multi-session view are not described for Junie itself – they live in the agent workspace.
  [Junie out of Beta](https://junie.jetbrains.com/blog/junie-coding-agent-out-of-beta)

### 3.7 Errors

- Docs describe only the MCP status tooltip. Community: "Authentication Required" regression after an
  update (LLM-27585); credit consumption without transparency.
  [Junie auth thread](https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/35370095574418/comments/35489499745938),
  [Junie credits thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/26179850596882/comments/26251610729490)

### 3.8 Keyboard (CLI is the best-documented surface)

| Action | Junie CLI |
|---|---|
| Cancel running task | Esc; Ctrl+C (twice quits) |
| Cycle brave mode | Ctrl+B |
| Cycle default/Plan/Debug | Shift+Tab |
| Task ↔ plan view | Ctrl+P |
| Full session log | Ctrl+O |
| Subagent tasks | Ctrl+T |
| Search previous prompts | Ctrl+R |
| Model picker / effort | Alt+P / Alt+E |
| Prompt prefixes | `!` shell, `@` file, `/` commands, `?` help |

Source: [Junie slash commands](https://junie.jetbrains.com/docs/slash-commands.html). The IDE plugin
docs list no Junie-specific shortcuts.

### 3.9 Praise and criticism

- Criticised as slow and clunky compared with Cursor; JetBrains acknowledged and said it was
  working on speed. [Experience using Junie](https://www.jetbrains.com/guide/ai/links/experience-using-junie/),
  [Support thread](https://intellij-support.jetbrains.com/hc/en-us/community/posts/33798927441938/comments/33909953405458)
- Cost/quota burn is a recurring complaint.
  [DevClass](https://devclass.com/2025/04/30/jetbrains-defends-removal-of-negative-reviews-for-unpopular-ai-assistant)
- HN: no local models in Junie at the time, so users fell back to AI Assistant; one commenter felt
  JetBrains "fumbled" its AI strategy. [HN mirror](https://hn.svelte.dev/item/45679709)
- Praised (vendor + reviewers): visible plan before coding, IDE-native verification (tests,
  inspections, debugger), fine-grained allowlist rather than a single yolo switch.

---

## 4. Agent workspace ("Air in IDEs", 2026.2 plugin / 2026.3 EAP bundled) **(EAP)**

Included because this is where JetBrains put parallel agents, status signalling and review.

### 4.1 Layout and information architecture

- **Agent Sessions tool window** (left toolbar, Alt+2) plus an **agent widget in the main toolbar**,
  a **global prompt** (press Ctrl twice anywhere) and a prompt on the **empty editor area**.
  [Air: start a session](https://www.jetbrains.com/help/air/air-in-ides-start-a-session.html)
- Each conversation is an **Agent Session View**, opening in an **editor tab** by default (or inside
  the tool window); optional separate window per session.
  [Air: interact](https://www.jetbrains.com/help/air/air-in-ides-interact-with-the-agent.html),
  [Air settings](https://www.jetbrains.com/help/air/air-in-ides-settings.html)
- Sessions are either **structured chat** (ACP agents: progress and permission requests rendered as
  UI) or the agent's **terminal UI** (CLI agents such as Claude Code, full-screen in an editor tab).
  [Air key concepts](https://www.jetbrains.com/help/air/air-in-ides-key-concepts.html)
- **Presets** bundle agent + model + effort + operation mode under a name.
- **Run mode** above the input: **Local / New Local Worktree / Cloud**. Worktree sessions keep the
  user's checkout untouched; cloud runs need an eligible organisation and a pushed branch, the
  environment is fixed after the first request, and they continue after the IDE closes.
  [Air: start a session](https://www.jetbrains.com/help/air/air-in-ides-start-a-session.html)

### 4.2 Session list and "needs input" signalling

- Session **tree grouped by project**, newest first; rows show agent icon, title (from first
  prompt), time since activity, and running / waiting-for-input. Group by Date, Status, Unread,
  Project (incl. worktree). Filters Active / Done / All; optional row details Time, **Cost**,
  **Sub-agents**. Status filter values: **In Progress, Input Required, Unread, Draft**.
- "Done" is not a status but an **archive action** (Mark as Done). Context menu: Mark Read/Unread,
  colour label, **Pin** (pinned group on top, locks the tab), Rename (Shift+F6), Copy Session Info,
  Report a Problem. Ctrl+F searches the text of active and archived conversations.
- **Counters** in the tool-window toolbar and/or main toolbar: sessions needing input or review,
  processing, recently completed.
- **Sounds** (only when that session is not in view) for finished, **stopped with error**, needs
  input, dictation start/stop.
- macOS **Caps Lock LED**: slow blink = working, fast blink = input/review needed, solid = unread
  results. A mobile app can notify when an agent finishes or needs input.
  [Air: manage sessions](https://www.jetbrains.com/help/air/air-in-ides-manage-sessions.html),
  [Air settings](https://www.jetbrains.com/help/air/air-in-ides-settings.html)
- No **error** status icon is documented in the list (only the error sound).

### 4.3 Interaction details

- Shift+Enter newline; `@file:`, `@folder:`, `@commit:`; skills via `$`; **dictation**; suggested
  follow-up prompts insertable with Tab; **Reply** to a selected passage of an answer (quoted).
- **Add to Agent Context** from context menus of selections, files, consoles, tests, changes.
  Attachments are deleted 30 days after last use.
- **Prompt library** of past prompts with pinning; Up Arrow in an empty input recalls the last prompt.
- **Agent questions as forms:** the session pauses on an interactive form; Up/Down, Enter, Esc;
  "Other" for free text plus an optional note.
- **Stop** = button or Ctrl+F2. **Queue** prompts while the agent works: Ctrl+Enter sends the first
  queued prompt now, Ctrl+Z pulls back the last; queue items can be edited, reordered, merged
  ("Merge All") or paused.
- Model picker Ctrl+Shift+M with effort slider and Fast mode; inline images and Mermaid diagrams with
  a zoomable preview; Ctrl+F / F3 / Shift+F3 to search in the chat.
- Chat display settings: font size relative to IDE, **own messages left or right**, maximum message
  width in characters, and an option to replace "playful" status words (e.g. "Pondering") with a
  plain "Running". Links open in a new tab or a split beside the chat; Alt+click inverts.
  [Air: interact](https://www.jetbrains.com/help/air/air-in-ides-interact-with-the-agent.html),
  [Air settings](https://www.jetbrains.com/help/air/air-in-ides-settings.html)

### 4.4 Review

- **Review Code** in the session header with scope Local changes / up to a commit. Diffs open in a
  **Code Review** editor tab; a "Review in progress" list marks viewed files.
- **Code notes** in the gutter (typed or dictated) are attached back to the session in bulk
  ("Finish & Attach Comments"); the agent answers or reworks. Notes can be detached and re-attached.
  Only one session can be under review at a time; not for terminal sessions.
- Generate commit message; **Resolve with Agent** for merge conflicts starts a session scoped to
  the conflicting files.
  [Air: review changes](https://www.jetbrains.com/help/air/air-in-ides-review-changes.html)
- Per-hunk keep/revert is not described on the review page; the overview page mentions keep, edit or
  revert per change. [Air overview](https://www.jetbrains.com/help/air-ides/air-overview.html)

### 4.5 Authorization and plan limits

- Source switcher (user icon below the prompt): agent login, JetBrains AI, Junie Lite, configured
  providers; switching applies from the next request. **If an agent is not authorised, a "Choose AI
  Provider" list appears when the session starts**, offering the agent's login methods and alternatives.
  Provider dialog has **Test Connection**. Remaining credits shown on the account entry and in the
  Agent Sessions window; exhausted-quota behaviour not described.
  [Air authorization](https://www.jetbrains.com/help/air/air-in-ides-authorization.html)

### 4.6 Sentiment

- Third-party write-ups present it as JetBrains' answer to multi-agent tools; pricing after EAP was
  unclear at the time. [The New Stack](https://thenewstack.io/jetbrains-air-agents-ide/),
  [DEV Community](https://dev.to/recca0120/jetbrains-air-an-agentic-ide-that-runs-multiple-ai-agents-in-parallel-jo5)
  **(EAP, details may change)**

---

## 5. Cross-tool summary

| Aspect | AI Chat (Chat) | AI Chat (agents) | Junie | Agent workspace |
|---|---|---|---|---|
| Home | right tool window or editor tab | same | AI Chat or own tool window | Agent Sessions (left) + editor tabs |
| Session list | per-project history, yellow dot = waiting | same | CLI `/history` | tree, groups, filters, counters, pin, unread |
| Approval options | n/a | once / always / deny (+ session, prefix for Codex) | yes / no / always + "allow similar" regex | per agent (ACP structured) |
| Diff granularity | per hunk (gutter) | per file + rollback all | per file; review mode per change | review tab + notes |
| Checkpoints | none | none | none (CLI `/revert`) | Local History |
| Context | Codebase Mode, `@` family, UI context, images | IDE-context toggle, `@`, usage % | same + AGENTS.md | `@`, `$skills`, Add to Agent Context |
| Errors | vague, logs | raw ACP process text, Get ACP Logs | MCP tooltip | error sound only |
| Parallel | several chats | several chats | async/remote | first-class |

---

## 6. Takeaways for Ferris IDEA

### Adopt

1. **One chat surface, explicit agent picker, separate session overview.** JetBrains needed two years
   and two UIs to converge; start converged: the *Chat* tab and the *Agents* tab share one
   conversation component, while the Agents tab adds a session list like Agent Sessions (grouping,
   filters, pin, unread, rename, search across sessions).
2. **First-class "needs input" signalling.** A per-session status set of *Working, Needs input,
   Needs review, Unread result, Error, Draft* (JetBrains omits Error in the list – we should not),
   with toolbar counters and a yellow/attention dot on the tab and in history. Optional sound only
   when the session is not visible. (The Caps Lock LED trick is cute but OS-specific; keep it out of
   scope.)
3. **Rich approval affordances at the point of decision:** allow once / allow for session / allow
   similar (show the generated pattern and let the user edit it before saving) / always for this
   type / deny, plus "open in editor" for long commands and a diff link for edits. Back it with a
   persistent allowlist and a **Check command** tester; default-deny chaining, redirection and
   expansion, as Junie's documented patterns do. Fits our security-first rule.
4. **Sensitive-file categories that always ask** (secrets, `.env`, keys, IDE config, build scripts
   with execution risk), independent of mode.
5. **Plan as a document** with sections and an explicit *Confirm and implement / Save and stop*
   gate; agent clarifying questions as **keyboard-operable forms** (arrows, Enter, Esc, "Other").
6. **Prompt queue while the agent works** with send-now, pull-back, edit, reorder; **Stop** with a
   dedicated shortcut and Up-arrow prompt recall.
7. **Context transparency:** visible IDE-context chip (on/off), context-usage meter (% and tokens)
   that persists with the session, scissors marker for trimmed content, and "Add to agent context"
   on consoles, tests, changes and selections.
8. **Review loop with code notes** sent back to the agent in bulk, and per-hunk accept/reject (JetBrains
   has per-hunk only for chat Apply; we should have it for agent edits too).
9. **Worktree run mode** for parallel agents so sessions don't fight over one checkout; show the
   worktree in the session row.
10. **Model picker hints** (reasoning, images, cost, beta) and a cost column per session.
11. **Rebindable chat actions** (send, newline, send to new chat, send now) exposed via the keymap,
    and every element reachable by keyboard; tie this to an MCP tool per ADR-0008.

### Avoid

1. **Two parallel UIs for the same agent** (Junie window vs AI Chat) – the main documented pain point.
2. **Vague or raw errors.** Quota exhaustion shown as a generic failure, and ACP start-up failures shown
   as process output ("exit code 1 … [unauthenticated]"). Map known causes (not signed in, quota/rate
   limit with reset time, model not in plan, agent binary missing, remote host cannot open browser)
   to human text with one primary action; keep raw logs behind a "Details / Copy log" disclosure.
3. **Per-agent mode vocabularies leaking unexplained** (Manual vs Default, Bypass vs Full access vs
   Autopilot vs Brave). Show our own normalised autonomy scale with the agent's native name as
   secondary text.
4. **Silent privacy differences between agents** (`.aiignore` honoured by one agent and ignored by
   others; manual attachments bypassing it). Surface it in the picker and enforce our ignore rules
   in the host where the protocol allows.
5. **"Bypass / Brave" as a casual toggle.** Keep it behind an explicit, visible, per-session
   confirmation with a persistent warning banner; prefer allowlist growth.
6. **No checkpoints.** JetBrains relies on per-file rollback and Local History; offer
   rewind-to-message (restore files to the state before a turn) as an improvement (IMP candidate).
7. **Chat slowness from re-gathering context on every new chat and from rendering huge streamed
   tool output.** Virtualise long transcripts, collapse large tool outputs by default, and cache
   project context (performance budgets for long sessions).
8. **"Playful" status words by default** – JetBrains needed a setting to turn them into "Running";
   use plain, screen-reader-friendly status text.
9. **Undocumented accessibility.** None of the JetBrains AI surfaces document screen-reader behaviour;
   we should specify announcements for streaming start/end, approval requests (assertive), status
   changes, and focus rules (focus moves to an approval only on explicit user action or when the
   visible session requests it; never stealing focus from the editor for background sessions).

### Open questions (for the spec author)

- Which status set and colours for the session list, and whether "Done" is a status or an archive
  action (JetBrains: archive).
- Whether chats open in the tool window or editor tabs by default (JetBrains AI Chat: tool window;
  agent workspace: editor tab).
- Whether a non-visible session needing approval may raise an OS notification (security vs
  interruption trade-off).
