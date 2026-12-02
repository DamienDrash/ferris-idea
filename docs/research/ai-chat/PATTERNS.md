# Patterns for AI chat and agent UIs: best practices and anti-patterns

- **Status:** research catalogue, input for the redesign of the Ferris IDEA **AI Chat** tool window
  (tabs Chat, Agents). Not a specification; each entry is a candidate for the spec to accept,
  adapt or reject.
- **Date:** 2026-12-01 · **Access date of every source:** 2026-12-01
- **Evidence:** per-tool notes in [`tools/`](tools/), community themes T1–T13 in
  [COMMUNITY.md](COMMUNITY.md), our window in [CURRENT_STATE.md](CURRENT_STATE.md). Personas
  P1–P8 are in [PERSONAS.md](PERSONAS.md).
- **Source type:** `DOC`, public sources only; facts restated in our own words.

## How to read an entry

Each entry has:

- **What:** the pattern in one or two sentences.
- **Seen in:** tools that do it, with sources (more in the linked tool note).
- **Why:** community evidence (theme T-nn, link).
- **Ferris IDEA:** how it maps to our rules:
  - **ADR-0009** ([look and feel](../../adr/0009-look-and-feel.md)): tool window with the shared
    header (`metrics::panel_header`), Jewel metrics, New UI style icons, IntelliJ keymap, brand
    palette only for colours (ADR-0018).
  - **Rule 12** (security first, CLAUDE.md): the secure option by default; **no standing approvals
    by default**; approving and signing in are the person's decision (`Effect::Trust`, SPEC-0357);
    anything weaker needs the Project Owner's decision.
  - **ADR-0008** ([MCP server](../../adr/0008-mcp-server.md)): every feature gets an MCP tool (or an
    explicit statement that an existing tool covers it).
  - **Rule 9:** a deliberate deviation from the reference becomes an `IMP-nnnn` entry.
- **Fixes:** the hand-test 220 finding or structural gap it addresses
  ([REPORT.md §4](REPORT.md), [CURRENT_STATE.md §4](CURRENT_STATE.md)).

Index: [best practices](#best-practices) BP-01 to BP-26 · [anti-patterns](#anti-patterns) AP-01 to
AP-17 · [mapping table](#mapping-to-hand-test-findings).

---

## Best practices

### Structure

#### BP-01 Separate "start an agent" from "sessions"

- **What:** the session list shows only sessions (running, waiting, finished, earlier). Starting a
  new session is a `+`/New menu that lists configured agents; adding a found program and editing the
  configuration live in that menu's footer or in settings.
- **Seen in:** Zed New Thread menu chooses the agent per thread ([agent panel](https://zed.dev/docs/ai/agent-panel));
  Xcode New Conversation pop-up per agent ([Xcode](https://developer.apple.com/documentation/xcode/writing-code-with-intelligence-in-xcode));
  Devin agent selector applies to new conversations only ([Devin Local](https://docs.devin.ai/desktop/devin-local/overview.md));
  JetBrains ACP "Install From ACP Registry…" in the picker ([ACP](https://www.jetbrains.com/help/ai-assistant/acp.html)).
- **Why:** T9: two surfaces or mixed surfaces confuse; JetBrains merged Junie into AI Chat for this
  reason ([blog, not read in full](https://blog.jetbrains.com/ai/2025/12/junie-now-integrated-into-the-ai-chat/)).
- **Ferris IDEA:** ADR-0009 (menu via `metrics::menu_frame`/`menu_item`, popover with `deferred(anchored())`,
  CURRENT_STATE §3.3). Rule 12: Add keeps `Effect::Trust`. ADR-0008: `agent_host_detect`,
  `agent_host_start` already cover it; starting Claude Code (Terminal) has no tool yet (gap).
- **Fixes:** finding "overall" (Agents tab mixes configured, found, running, finished).

#### BP-02 A small, fixed status vocabulary, shown by shape and text

- **What:** every session has exactly one status from a fixed set: *Working*, *Needs input*
  (question), *Needs approval*, *Failed*, *Done* (unread / seen), *Idle*, *Stopped*. Each has an icon
  whose shape differs, plus the word; colour is only a third cue.
- **Seen in:** Claude Code agent view groups and glyphs ([agent view](https://code.claude.com/docs/en/agent-view));
  Warp run states ([managing agents](https://docs.warp.dev/agents/using-agents/managing-agents));
  Goose sidebar icons ([navigation](https://goose-docs.ai/docs/guides/desktop-navigation));
  OpenCode Inbox "Needs attention" ([changelog](https://opencode.ai/changelog));
  JetBrains Air filters ([manage sessions](https://www.jetbrains.com/help/air/air-in-ides-manage-sessions.html), EAP).
- **Why:** T2 is a top complaint ("is it still working?",
  [Cursor forum](https://forum.cursor.com/t/constantly-stuck-in-planning-next-moves-or-generating/149407)).
  Split question vs approval because the action differs ([tools/others.md takeaways](tools/others.md)).
- **Ferris IDEA:** ADR-0009 New UI icons in the reference style (own icons where none exist).
  `state_words` and `Facts::derive` already produce the states; the redesign maps them to icons.
  ADR-0008: `agent_host_list` returns state; keep words identical in UI and MCP.
- **Fixes:** finding "overall"; "card stays Working" (with BP-04).

#### BP-03 "Needs you" first: sort, count, jump

- **What:** sessions that wait for the person sort to the top; the tool-window stripe button shows a
  count; an action with a shortcut jumps to the next session needing attention; a waiting session
  never hides in an archive.
- **Seen in:** Codex desktop "next chat needing attention" Cmd+Option+A and Activity view
  ([notifications](https://learn.chatgpt.com/docs/notifications)); Xcode one toolbar button that jumps
  to the next active conversation (Xcode docs above); OpenCode Inbox catches archived sessions that
  wait (changelog above); Air counters (EAP).
- **Why:** T10/T11; Antigravity users asked for a cross-project "action required" list after the
  Inbox vanished ([forum](https://discuss.ai.google.dev/t/feature-request-cross-project-action-required-inbox-quick-access-list/169962), search snippet).
- **Ferris IDEA:** ADR-0009 stripe badge on the tool-window button (reference tool windows carry
  badges). Rule 12: jumping focuses the request but never answers it. ADR-0008: count already in
  `agent_host_list`; a `jump to next` UI action is covered by `ui_command` if bound as an action.
- **Fixes:** "Agents (n)" exists only in the tab title today.

#### BP-04 One session header: status, since when, one Stop

- **What:** the selected session's header shows title, agent, status icon + word, time in that
  state ("waiting 2 min", "turn ended 10:15"), and the only Stop (with a shortcut). Rows show the
  same status and age.
- **Seen in:** Claude Code agent view rows with age and one-line summary (agent view above); Air
  rows with time since activity (EAP); JetBrains Air Stop Ctrl+F2
  ([interact](https://www.jetbrains.com/help/air/air-in-ides-interact-with-the-agent.html)).
- **Why:** T2; a visible age makes a stale state obvious (CURRENT_STATE §4.6 fix sketch).
- **Ferris IDEA:** data exists (`started_at`, `state_since`, `turns`, CURRENT_STATE §3.6).
  ADR-0009 header metrics. ADR-0008: `agent_host_stop` (hosted); **Stop for Claude Code (Terminal)
  has no tool** (gap).
- **Fixes:** Stop drawn twice with different rules; "card stays Working".

#### BP-05 One call to action, first, in a pinned block

- **What:** when a session needs the person, a compact block at the top of the session (or pinned
  above the composer) says in one line what is needed, then shows the controls (answer field,
  approval card, sign-in methods) as the primary action; long reasons go behind Details. The block
  never clips content without a scroll bar.
- **Seen in:** Air "Choose AI Provider" list at session start ([authorization](https://www.jetbrains.com/help/air/air-in-ides-authorization.html));
  Air agent questions as keyboard forms (interact page above); VS Code questions carousel
  ([cheat sheet](https://code.visualstudio.com/docs/agents/reference/ai-features-cheat-sheet));
  Devin signed-out prompt instead of a spinner ([changelog](https://docs.devin.ai/desktop/changelog)).
- **Why:** approval buttons that do not render or hide block sessions silently
  ([Cursor forum](https://forum.cursor.com/t/cannot-see-or-approve-agent-requested-commands-requiring-approval/156169));
  Codex troubleshooting must tell users to check for a silent approval wait
  ([troubleshooting](https://learn.chatgpt.com/docs/reference/troubleshooting)).
- **Ferris IDEA:** ADR-0009 primary button (`metrics::button(.., primary)`); visible scroll bar
  (`scroll_bar::vertical`). Rule 12: Allow and Sign in stay `Trust` (pointer only); say so in a
  tooltip ("only you can approve; click to allow") so the missing Tab stop is not a mystery.
  ADR-0008: `agent_host_read` exposes waiting requests.
- **Fixes:** findings (f) overlap and sign-in hard to find.

#### BP-06 Named, focus-aware notifications; "done" and "needs input" separate

- **What:** an OS notification only when the IDE is not focused, an IDE notification only when the
  session is not visible; each names the session and what it asks; separate switches for "done"
  and "needs input"; cleared once answered.
- **Seen in:** Kilo (three channels decided by focus and visibility,
  [notifications](https://kilo.ai/docs/getting-started/settings/notifications)); Codex separate
  switches (notifications above); VS Code `windowNotFocused` default
  ([chat](https://code.visualstudio.com/docs/copilot/chat/copilot-chat)); OpenCode notifications say
  what is asked and clear when answered (changelog above).
- **Why:** T11; requests for distinct signals
  ([claude-code #36850](https://github.com/anthropics/claude-code/issues/36850)); a global sound does
  not say which session ([Cursor forum 169164](https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164)).
- **Ferris IDEA:** ADR-0009 IDE notification balloons as in the reference. Rule 12: a notification
  never offers Allow (no approving from outside the window). ADR-0008: notification settings
  readable over MCP. Default for "needs input" while unfocused is an open question (REPORT §8).
- **Fixes:** structural gap (needs-you only as a tab-title count).

### Approvals, review, undo

#### BP-07 Approval cards say exactly what a yes covers

- **What:** title naming the tool; one-line purpose; the exact command, path, host or diff; the
  scope of each option in words; Reject with an optional reason sent to the agent; option to edit the
  command before running it; read never implies write.
- **Seen in:** VS Code Allow Once / Skip with a scope menu naming command, prefix, host, file or repo
  ([approvals](https://code.visualstudio.com/docs/agents/run/approvals)); Claude Code titled prompt,
  comment on Yes/No, broad scopes only when fully shown ([permissions](https://code.claude.com/docs/en/permissions));
  Devin editable command card with key hints ([permissions](https://docs.devin.ai/desktop/devin-local/permissions.md));
  Kilo diff inside the approval ([blog](https://blog.kilo.ai/p/we-are-so-back-human-in-the-loop)).
- **Why:** T1: approval fatigue and rubber-stamping
  ([Atomic Object](https://spin.atomicobject.com/permission-fatigue-claude-code/)); precise prompts
  are the alternative to "approve everything".
- **Ferris IDEA:** rule 12 sets the frame: **options are once / reject only by default**; any
  "for this session" or "always" scope is a Project Owner decision and, if allowed, opt-in in
  settings with a visible, revocable list, never grantable over MCP (`agent_host_respond` refuses
  `allow_always` today). Allow stays `Trust`. ADR-0009 card with Jewel metrics, diff with the
  existing `diff_lines()`. IMP candidate: reason on Reject.
- **Fixes:** P4 tasks; same-looking buttons (Allow looks like Start).

#### BP-08 One changes view per session, hunk-level, in the IDE diff viewer

- **What:** a pill or card above the composer: "N files +a −b", opening the IDE diff viewer with all
  changes of the session; scopes *last turn*, *any turn*, *session*; keep/undo per hunk, per file and
  all; line comments collected and sent back to the agent in one batch; edits made through the shell
  included (VCS status), not just tool edits.
- **Seen in:** Codex review pane with Last-turn scope and hunk revert ([code review](https://learn.chatgpt.com/docs/code-review));
  VS Code working set and Changes panel ([review](https://code.visualstudio.com/docs/copilot/chat/review-code-edits));
  Zed multibuffer review per hunk (agent panel above); Air code notes sent in bulk
  ([review](https://www.jetbrains.com/help/air/air-in-ides-review-changes.html), EAP); Kilo Agent
  Manager review ([agent manager](https://kilo.ai/docs/automate/agent-manager)).
- **Why:** T3: strong praise for one review surface; complaints when it is missing or loses state
  ([Codex request](https://community.openai.com/t/feature-request-diff-preview-granular-accept-reject-workflow-in-openai-codex-vs-code-extension/1375304),
  [Cursor 163021](https://forum.cursor.com/t/review-of-changes-done-in-agent-chat-window-disappears-after-cursor-restart/163021)).
- **Ferris IDEA:** ADR-0009 the reference's diff viewer and change model. ADR-0008:
  `agent_host_changes` gives files and unified diff of a turn; comments-to-agent need a tool or an
  extension of `agent_host_prompt`. Rule 12: VCS-detected changes the agent did through the shell
  are shown so review is complete. IMP candidate: VS Code explicitly omits shell edits.
- **Fixes:** only the newest turn's changes drawn although eight are kept.

#### BP-09 Restore with an honest scope

- **What:** from any earlier turn: restore code, conversation, or both; fork from a message; before
  restoring, list the files; afterwards say what could not be restored (shell side effects, external
  edits, skipped files); the restore itself is undoable; the old prompt goes back into the composer.
- **Seen in:** Claude Code `/rewind` and documented limits ([checkpointing](https://code.claude.com/docs/en/checkpointing));
  Cline Restore files / task / both ([checkpoints](https://docs.cline.bot/core-workflows/checkpoints));
  Kilo revert banner with Redo ([checkpoints](https://kilo.ai/docs/code-with-ai/features/checkpoints));
  Xcode history slider (Xcode docs above).
- **Why:** T3: reliable rollback is praised; irreversible reverts (Cascade,
  [legacy page](https://docs.devin.ai/desktop/cascade/cascade)) and silent reverts on edit-and-resend
  (Zed changed this, [PR mirror](https://git.secluded.site/zed/commit/96c429d2c3b09739eda0a5acd3fe34c4321a7dbf)) are criticised.
- **Ferris IDEA:** we have Undo of the newest turn (`agent_host_changes` undo). Rule 12: a restore
  that deletes is confirmed. ADR-0009: Local History exists in the reference and can hold the
  snapshots. ADR-0008: restore per turn needs the tool to accept a turn number.
- **Fixes:** structural gap (no checkpoints beyond newest turn).

#### BP-10 Plan as a reviewable document with an explicit Implement gate

- **What:** a read-only plan mode whose output is a document (editor tab or pane) the person can
  comment on; nothing is edited until "Implement" is pressed; plan mode lasts one prompt unless
  pinned.
- **Seen in:** Junie plan mode (Requirements, design, testing, steps; confirm / save and stop,
  [CLI plan mode](https://junie.jetbrains.com/docs/junie-cli-plan-mode.html)); Claude Code plan as
  Markdown with inline comments (VS Code page, [vs-code](https://code.claude.com/docs/en/vs-code));
  Xcode `/plan` with "Implement the plan?"; Cline Plan/Act ([plan and act](https://docs.cline.bot/core-workflows/plan-and-act)).
- **Why:** T1: approving a plan once is the community's preferred answer to approval spam
  (COMMUNITY "what users praise").
- **Ferris IDEA:** fits rule 12 better than auto modes: one decision by the person with full
  information. ADR-0009 plan opens in an editor tab. ADR-0008: plan readable over MCP; Implement is a
  person action (candidate for `Trust`).
- **Fixes:** P2, P4 needs.

#### BP-11 The mode in force is always visible, safest by default

- **What:** the composer shows the session's effective mode; sessions start in the agent's safest
  mode and say so once; modes with fewer questions carry a marker wherever shown; our own normalised
  autonomy label ("asks before edits and commands") with the agent's native name as secondary text;
  every mode change, however triggered, appears in the transcript.
- **Seen in:** Claude Code mode indicator in the prompt box; Codex permissions control below the
  composer with disabled modes explained ([permission modes](https://learn.chatgpt.com/docs/permission-modes));
  ACP spec asks agents not to reduce oversight without user action ([tool calls](https://agentclientprotocol.com/protocol/tool-calls)).
- **Why:** vocabularies differ per agent (Manual/Default/Bypass/Full access/Brave/Autopilot,
  [tools/jetbrains.md §2.2](tools/jetbrains.md)); mode changes without feedback ([tools/claude-codex.md Avoid 9](tools/claude-codex.md)).
- **Ferris IDEA:** rule 12: v4 already switches to the safest mode on start; keep. Show Claude Code
  (Terminal)'s reported mode, today only over MCP (CURRENT_STATE §2.2). ADR-0008:
  `agent_host_configure`.
- **Fixes:** mode cycling; Claude Code mode not drawn; Codex started in Full Access (fixed, keep).

### Model, context, errors

#### BP-12 Pickers are lists with reasons, never cycling buttons

- **What:** mode and model open a popover list (keyboard-filterable), favourites or recent first,
  capability and cost hints, unavailable entries disabled with the reason and the alternative; when
  the agent offers no choice, a line says where the setting lives.
- **Seen in:** Devin disabled entries with a tooltip naming the supporting agent ([changelog](https://docs.devin.ai/desktop/changelog));
  Antigravity greyed-out with "paid plan required" ([models](https://antigravity.google/docs/models));
  Zed favourites and per-thread override (agent panel above); VS Code pinned section and Language
  Models editor ([language models](https://code.visualstudio.com/docs/agent-customization/language-models)).
- **Why:** T6 picker overload ([Cursor forum](https://forum.cursor.com/t/model-selection-usage-limits-are-becoming-stressful/151100));
  entitlement confusion ([GitHub discussion](https://github.com/orgs/community/discussions/192198)).
- **Ferris IDEA:** ADR-0009 popup look (`menu_frame`), placement helpers exist. ADR-0008:
  `agent_host_configure` covers switching; a "where is the model set" text needs no new tool but must
  be in `agent_host_list`.
- **Fixes:** finding (c); mode/model cycling.

#### BP-13 Show which model answered; record changes; no silent fallback

- **What:** each answer names its model (footer or hover); a model change mid-session is a line in
  the transcript; any fallback (outage, missing model) is announced as a warning, never silent,
  never to a model that costs more.
- **Seen in:** VS Code hover shows the model (language models page); Amp records the switch in the
  transcript ([Bye Bye, Dial](https://ampcode.com/news/bye-bye-dial)); Claude Code announces fallback
  ([model config](https://code.claude.com/docs/en/model-config)); Warp falls back on outage and says so
  ([model choice](https://docs.warp.dev/agents/inference/model-choice/), search snippet).
- **Why:** T6 "Auto" hiding the model ([Cursor forum](https://forum.cursor.com/t/why-does-cursor-still-have-an-auto-model/161841), search snippet);
  silent cost fallbacks ([tools/oss-agents.md Avoid 11](tools/oss-agents.md)).
- **Ferris IDEA:** ADR-0008: `ai_assistant` lists `answers`; add the model per answer. Rule 12 by
  analogy: no silent widening of cost or data flow.
- **Fixes:** P7 tasks.

#### BP-14 Provider and sign-in state visible where you ask

- **What:** the header or composer shows the provider/model and whether it is ready; when not
  signed in, the composer area is replaced by the sign-in call to action with one line per method;
  token expiry is detected before a run fails.
- **Seen in:** Claude Code sign-in instead of the composer ([vs-code](https://code.claude.com/docs/en/vs-code));
  Air source switcher with Test Connection (authorization page above); Devin signed-out prompt.
- **Why:** T8 sign-in confusion ([Copilot device code](https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/28905779477394/comments/28913403752210), search snippet);
  Xcode token expiry surfacing as 401 ([forum](https://developer.apple.com/forums/thread/821662), search snippet).
- **Ferris IDEA:** rule 12: Sign in is `Trust`; credentials only in the keychain/secret store, never
  shown. ADR-0009 header (`panel_header`) already carries the model with an endpoint tooltip.
  ADR-0008: `ai_assistant` (`key_stored`, never the key), `agent_host_list` (`needs_sign_in`).
- **Fixes:** sign-in finding.

#### BP-15 Context you can see: chips, a typed `@` family, a meter

- **What:** automatic editor context shown as a switchable chip (offered, not sent, until accepted);
  `@`/`+` popover with files and line ranges, folders, symbols, problems, terminal and run output,
  VCS diff and commits, earlier chats, **database objects**; trimmed content marked; a context meter
  with a breakdown; compaction announced before it happens and shown as an entry.
- **Seen in:** JetBrains `@` family incl. `@dbObject`, scissors marker ([chat mode](https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html));
  Cursor context ring with categories ([prompting](https://docs.grok.com/build/agents-window/agent/prompting));
  Visual Studio donut + Summarize ([context](https://learn.microsoft.com/en-us/visualstudio/ide/copilot-chat-context-references));
  Zed "Context Compacted" entry (agent panel above).
- **Why:** T4 silent compaction ([claudeissues mirror](https://claudeissues.com/issue/47145-autocompact-silently-destroys-active-session-work-without-user-consent));
  context indicators as a vendor response ([GitHub changelog](https://github.blog/changelog/2026-03-11-major-agentic-capabilities-improvements-in-github-copilot-for-jetbrains-ides/), search snippet).
- **Ferris IDEA:** SPEC-0138 behaviour 9 (offered, not sent) is already this pattern; keep. Rule 12:
  deny rules for secrets apply to automatic context too; DB objects only from the person's own
  connection, no data rows without asking. ADR-0009: `+` list becomes a popover. ADR-0008:
  `ai_assistant` shows waiting chips; add DB-object chips.
- **Fixes:** inline "+" list; no meter; DB gap (P6).

#### BP-16 Errors: what happened · what to do; waits are status, not errors

- **What:** known causes (not signed in, quota with reset time, rate limit, model not available,
  endpoint unreachable, agent not found, context full) mapped to one line plus one action; raw text
  under Details with a copy action; rate-limit waits shown as one neutral row with countdown and
  attempt number; the submitted prompt is restored when a request fails; say whether a failure used
  quota.
- **Seen in:** Claude Code errors ([errors](https://code.claude.com/docs/en/errors)); Aider token-limit
  numbers ([token limits](https://aider.chat/docs/troubleshooting/token-limits.html)); Roo countdown row
  ([#7922](https://github.com/RooCodeInc/Roo-Code/issues/7922)); OpenCode prompt restore (changelog
  above); Devin "no credits were charged" (changelog above); VS Code FAQ by cause
  ([FAQ](https://code.visualstudio.com/docs/agents/agent-troubleshooting/faq)).
- **Why:** T7 ([Cursor catch-all](https://forum.cursor.com/t/incessant-connection-failed-if-the-problem-persists-please-check-your-internet-connection-or-vpn/143736));
  Android Studio hid model and reset time in the log ([forum](https://discuss.ai.google.dev/t/android-studio-gemini-usage-almost-useless-due-to-resource-exhausted-errors/135792)).
- **Ferris IDEA:** ADR-0009 status line role `Status`, warning colour from the palette. Rule 12: raw
  details masked (SPEC-0313 behaviour 6). ADR-0008: error class readable in `agent_host_list` /
  `ai_assistant`.
- **Fixes:** finding (c) `model_not_in_accessible_catalog` unmapped; P1, P7.

### Transcript and log

#### BP-17 Raw output lives in a log view, cleaned and masked

- **What:** agent stderr and protocol traffic go to one collapsed "Agent log (N lines, highest
  level)" per session, ANSI/OSC stripped, `tracing`-style lines reduced to level + message, JSON
  pretty-printed on demand; an ERROR lifts into the status line only when the session failed or needs
  the person; copy and export available.
- **Seen in:** Zed `dev: open acp logs` ([external agents](https://zed.dev/docs/ai/external-agents));
  VS Code Chat Debug view (chat page above); Claude Code Show Logs (errors page above); JetBrains Get ACP
  Logs ([ACP](https://www.jetbrains.com/help/ai-assistant/acp.html)).
- **Why:** raw process errors in the chat are a JetBrains ACP complaint
  ([Cursor forum](https://forum.cursor.com/t/jetbrains-acp-can-not-login/154803)); raw backend strings
  ([Exafunction/codeium #236](https://github.com/Exafunction/codeium/issues/236)).
- **Ferris IDEA:** move `strip_ansi` to a shared helper (CURRENT_STATE §4.2). Rule 12: masking stays.
  ADR-0009: log in editor font on the island background, like other consoles. ADR-0008:
  `agent_host_read` returns entries; add a filter for log vs conversation.
- **Fixes:** findings (d), (e), raw JSON.

#### BP-18 Following the newest entry yields to the reader

- **What:** the transcript follows new output only while the person is at the bottom; scrolling up
  pauses it and shows a "jump to latest" button; expanding an entry scrolls it into view and pauses
  following.
- **Seen in:** Cursor scroll-to-bottom button ([3.0 changelog](https://cursor.com/changelog/04-02-26));
  Zed keys to scroll the thread from the composer (agent panel above).
- **Why:** T5 jumpy views; VS Code digest names jumpy session transitions
  ([digest](https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-january-25-2026-3324/)).
- **Ferris IDEA:** `ScrollHandle::scroll_to_item` exists (CURRENT_STATE §4.1). ADR-0009 no new
  visuals needed. ADR-0008: UI state only; covered by `ui_*`.
- **Fixes:** finding (e).

#### BP-19 Human labels and collapsible tool rows

- **What:** tool calls shown with an icon by ACP kind (read, edit, delete, move, search, execute,
  think, fetch) and a human title; thinking and tool detail collapsed by default with a view switch
  (compact / detailed); never protocol kind names as labels.
- **Seen in:** ACP tool-call kinds meant for icons ([tool calls](https://agentclientprotocol.com/protocol/tool-calls));
  Claude Code Focus view (vs-code page above); VS Code View Mode (chat page above).
- **Why:** verbose tool output criticised in Zed's Claude Code beta ([HN](https://news.ycombinator.com/item?id=45116688));
  JetBrains replaced "playful" words with "Running" by setting ([Air settings](https://www.jetbrains.com/help/air/air-in-ides-settings.html), EAP).
- **Ferris IDEA:** ADR-0009 New UI icons. ADR-0008: `agent_host_read` keeps kinds for agents; only
  the view changes.
- **Fixes:** `stderr`, `tool_call`, `host` as labels.

#### BP-20 Queue and steer, both visible

- **What:** while the agent works the field stays usable; Enter queues (shown above the composer,
  editable, reorderable, removable); a second key sends now/steers where the agent supports it, and
  the hint text says what Enter will do; Esc stops without losing the queue; a session waiting for
  an answer takes the answer instead of a new prompt.
- **Seen in:** Zed queue / Send Now / Steer (agent panel above); VS Code Add to Queue / Steer / Stop
  and Send (chat page above); Claude Code queued messages (interactive mode,
  [interactive mode](https://code.claude.com/docs/en/interactive-mode)); Kilo blocks prompts while
  waiting (whats-new, [kilo](https://kilo.ai/docs/code-with-ai/platforms/vscode/whats-new)).
- **Why:** Codex users lost prompts or steered by accident
  ([forum](https://community.openai.com/t/codex-vscode-extension-issues/1388623));
  Enter means queue in Cursor and steer in Devin v3.11 ([tools/cursor-windsurf.md](tools/cursor-windsurf.md)).
- **Ferris IDEA:** ADR-0009 keymap: send actions rebindable as in the reference. ADR-0008:
  `agent_host_prompt` accepts only Needs input/Idle today; a queue needs a tool or an extension.
  Steering for ACP depends on the agent; show it disabled with a reason otherwise.
- **Fixes:** task field disabled while the agent works.

### Accessibility, keyboard, performance, parallel work

#### BP-21 The transcript is an accessible document

- **What:** correct roles (TabList/Tab, Log or Feed for the transcript, Article per message, Status
  for state); speaker labels ("You", "Agent", "Agent, shell"); completed answers announced, not each
  token; "needs input", errors and state changes announced once; an action that moves focus to the
  newest message or pending request; an accessible plain-text view of answers and diffs.
- **Seen in:** VS Code Accessible View and Diff Viewer ([accessibility](https://code.visualstudio.com/docs/configure/accessibility/accessibility));
  Claude Code VS Code announcements and TUI screen reader mode ([accessibility](https://code.claude.com/docs/en/accessibility));
  OpenCode 2.2–2.4 fixes (changelog above).
- **Why:** T13 ([Cursor forum](https://forum.cursor.com/t/accessibility-issues-with-screen-readers-in-cursor-can-they-be-improved/56823));
  Xcode teardown checklist ([teardown](https://taylorarndt.substack.com/p/taylors-teardowns-xcode-intelligence));
  Continue #12326 ([issue](https://github.com/continuedev/continue/issues/12326)).
- **Ferris IDEA:** semantic tree (ADR-0027) already gives roles and names; switch the tabs to
  `TabList`/`Tab`. ADR-0009 unchanged visuals. ADR-0008: `ui_snapshot` makes this testable (P5).
  VoiceOver tests only while the person is away.
- **Fixes:** tabs declared as Buttons; no tooltips in the Agents tab.

#### BP-22 Keyboard-complete, rebindable, one Escape rule

- **What:** every action is an IDE action with a keymap entry (focus chat ↔ editor, new chat/session,
  pick agent, mode, model, stop, next needing attention, previous/next prompt and code block, open
  changes, keep/undo hunk); a shortcut overlay; Escape: closes the innermost popover, else stops a
  running answer, else returns to the editor, in both tabs.
- **Seen in:** Zed every agent action bindable (agent panel above); Kilo Cmd+Shift+/ shortcut overlay
  ([agent manager](https://kilo.ai/docs/automate/agent-manager)); Warp diff keys
  ([code diffs](https://docs.warp.dev/agent-platform/local-agents/code-diffs/)); Codex desktop Cmd+/.
- **Why:** T12 hijacked shortcuts ([Cursor forum](https://forum.cursor.com/t/please-stop-hijacking-my-keybindings/155179), search snippet);
  focus-return bug ([forum 158570](https://forum.cursor.com/t/accessibility-issue-cant-move-cursor-back-to-the-main-editor-from-chat-pane/158570)).
- **Ferris IDEA:** ADR-0009 IntelliJ keymap port; check new defaults against it. Rule 12: Allow and
  Sign in get no key (Trust); the request is focusable for reading. ADR-0008: actions reachable via
  `ui_command`.
- **Fixes:** Escape differs between tabs; few keys in the Agents tab.

#### BP-23 Parallel agents isolated in worktrees (as an option)

- **What:** a session can run in its own Git worktree; the row shows the worktree; two sessions in one
  folder get a warning; archiving cleans up the worktree after saving its state.
- **Seen in:** Zed worktree picker ([parallel agents](https://zed.dev/docs/ai/parallel-agents)); VS Code
  New Worktree ([agents window](https://code.visualstudio.com/docs/agents/agents-window)); Kilo Agent
  Manager; Claude Desktop worktrees ([desktop](https://code.claude.com/docs/en/desktop)).
- **Why:** T10 parallel agents editing the same files; Cline Kanban's symlinked folders show the
  shared-folder risk ([kanban](https://docs.cline.bot/kanban)).
- **Ferris IDEA:** rule 12: parallel agents use the same permission engine and approval surface (no
  bypass flags). ADR-0008: a worktree parameter for `agent_host_start`.
- **Fixes:** P3 needs (later step; not a hand-test finding).

#### BP-24 Transcript cost independent of length

- **What:** virtualised transcript; streaming never blocks typing; large tool outputs collapsed;
  a performance test with a very long synthetic session.
- **Seen in:** Zed praised for native speed ([HN](https://news.ycombinator.com/item?id=47866750)); Devin
  fix for background streaming slowing typing (changelog above).
- **Why:** T5 ([Cursor](https://forum.cursor.com/t/entire-cursor-ide-slows-down-when-chat-transcript-gets-long/126225),
  [Rider](https://rider-support.jetbrains.com/hc/en-us/community/posts/36125443356818/comments/36231196321170)).
- **Ferris IDEA:** `uniform_list` exists (fixed row height; variable heights need a different list).
  ADR-0009 unaffected.
- **Fixes:** P2 task 3.

#### BP-25 Every control has an MCP route; the view state is readable

- **What:** each new control maps to an MCP tool or a stated existing one; the window's view state
  (selected session, open areas, expanded entries) is readable for tests and agents; actions reserved
  for the person stay refused over MCP.
- **Seen in:** Ferris IDEA's own `agent_host_*` family; Claude Code hook events for "needs input" /
  "completed" ([agent view](https://code.claude.com/docs/en/agent-view)).
- **Why:** autonomous operation and window tests depend on it (memory: operate the IDE via MCP).
- **Ferris IDEA:** ADR-0008 directly; gaps today: Claude Code start, Continue, Stop, Undo (CURRENT_STATE
  §5). Rule 12: `Trust` stays person-only.
- **Fixes:** ADR-0008 gaps.

#### BP-26 Children bubble up to the parent

- **What:** a subagent that waits marks its parent session as waiting; its request is shown in the
  parent's context; child transcripts are reachable read-only.
- **Seen in:** Claude Code "N agents" with wait state ([vs-code](https://code.claude.com/docs/en/vs-code));
  OpenCode child permissions in parent context (changelog above); Kilo Subagents inspector (agent
  manager above).
- **Why:** Cursor's hidden subagent approval ([forum 169164](https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164));
  Warp notifies only for the parent ([notifications](https://docs.warp.dev/agents/capabilities/agent-notifications/)).
- **Ferris IDEA:** relevant for Claude Code background agents (CURRENT_STATE §2.2, `agent_id`).
  ADR-0008: `terminal_sessions` should carry child state.
- **Fixes:** "card stays Working" class of bugs.

---

## Anti-patterns

#### AP-01 One column for unlike things

- **What:** configured agents, found programs, running sessions and earlier sessions in one list with
  one row style; card, mode, output and input stacked below.
- **Seen in:** Ferris IDEA 1.5.1 Agents tab (CURRENT_STATE §1.3); JetBrains AI Chat vs Junie window as
  the cross-product version (T9).
- **Why it hurts:** the person cannot tell what exists, what runs and what needs them (hand test 220
  verdict).
- **Instead:** BP-01, BP-02. **Rules:** ADR-0009 list/detail like other tool windows.

#### AP-02 Two UIs for one job

- **What:** separate windows or tabs with overlapping conversation features (JetBrains AI Chat and
  Junie; Cursor Editor panel and Agents Window; Codex inside a general desktop app).
- **Evidence:** T9; JetBrains merge ([blog, not read in full](https://blog.jetbrains.com/ai/2025/12/junie-now-integrated-into-the-ai-chat/));
  concept overload in VS Code ([agents window](https://code.visualstudio.com/docs/agents/agents-window)).
- **Instead:** one conversation component shared by Chat and Agents; tabs differ by list and
  capabilities. **Rules:** ADR-0009 one tool window.

#### AP-03 A status that lies or goes stale

- **What:** "Working" while waiting for approval; Idle sessions flipping to "Needs input" on an
  informational notification; state advanced only while a view polls.
- **Evidence:** Cursor subagent bug ([164687](https://forum.cursor.com/t/glass-ui-session-bar-shows-working-dot-matrix-instead-of-orange-awaiting-confirmation-dot-when-a-subagent-needs-an-allow-confirm/164687));
  our "card stays Working" (CURRENT_STATE §4.6).
- **Instead:** BP-02, BP-04, BP-26; state machine owned by the workbench, not the view.

#### AP-04 Standing approvals, autonomous defaults, classifiers as gates

- **What:** "always allow" as a default option; autonomous or "never ask" defaults; model-judged risk
  as the deciding gate; bypass toggles without friction; denylists bypassed by "run until done".
- **Seen in:** Goose autonomous default ([permissions](https://goose-docs.ai/docs/guides/managing-tools/goose-permissions));
  Amp no prompts since May 2026 ([Amp, Rebuilt](https://ampcode.com/news/neo)); Cursor Auto-review "not a
  security boundary" ([run modes](https://docs.grok.com/build/agents-window/agent/security/run-modes));
  Warp "Run until completion" bypasses the denylist by default ([profiles](https://docs.warp.dev/agent-platform/capabilities/agent-profiles-permissions));
  Antigravity prompt-injection exfiltration report with auto-approve on ([tools/others.md §7](tools/others.md)).
- **Why it hurts:** T1 counter-sentiment ([Cursor forum](https://forum.cursor.com/t/autonomous-agents-that-just-handle-it-create-more-work-not-less/170016)).
- **Instead:** BP-07, BP-10, BP-11. **Rules:** rule 12 forbids it by default; any weaker option is the
  Project Owner's decision.

#### AP-05 Cycling buttons and silent capability loss

- **What:** a button that steps to the next mode or model on each click; a control that disappears
  when the agent offers no list; modes or models hidden without a reason; per-agent mode names shown
  raw.
- **Seen in:** Ferris IDEA 1.5.1 Mode/Model (CURRENT_STATE §1.3, §4.3); Codex "Approve for me missing"
  needing a troubleshooting entry ([troubleshooting](https://learn.chatgpt.com/docs/reference/troubleshooting)).
- **Why it hurts:** reaching Default from Full Access passes through every other mode (hand test 220).
- **Instead:** BP-11, BP-12.

#### AP-06 Generic, misleading or raw errors

- **What:** one message for many causes; raw provider strings (`resource_exhausted`, "stream
  disconnected before completion"); limit messages that blame the wrong cause; useful facts only in
  the log.
- **Evidence:** T7; [Cursor](https://forum.cursor.com/t/unable-to-reach-the-model-provider/177479);
  [Codex forum](https://community.openai.com/t/stream-disconnected-before-completion-stream-closed-before-response-completed/1342139);
  [Xcode limit wording](https://developer.apple.com/forums/thread/797992) (search snippet).
- **Instead:** BP-16, BP-17.

#### AP-07 Protocol noise in the conversation

- **What:** every stderr line as its own entry, ANSI codes and JSON in the card, protocol kind names
  as labels, view jumping to the newest entry while the person reads.
- **Seen in:** Ferris IDEA 1.5.1 (findings d, e); JetBrains UI stalls when agents stream large output
  ([Rider thread](https://rider-support.jetbrains.com/hc/en-us/community/posts/33480587217170/comments/33597890710674)).
- **Instead:** BP-17, BP-18, BP-19.

#### AP-08 The call to action is buried

- **What:** the one thing the person must do sits after a long reason, inside a scroll box without a
  bar, styled like every other button, with two competing accents.
- **Seen in:** Ferris IDEA 1.5.1 sign-in and needs-you block (CURRENT_STATE §4.4, §4.5); Cursor
  approval visible only after clicking an "N working" badge ([169164](https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164)).
- **Instead:** BP-05.

#### AP-09 Saying the same thing several times

- **What:** the reason in the block, above the field and in the output; Stop in the row and the card
  with different rules.
- **Seen in:** Ferris IDEA 1.5.1 (CURRENT_STATE §1.3).
- **Why it hurts:** more text to read, more places to disagree; contributes to finding (f).
- **Instead:** BP-04, BP-05.

#### AP-10 Review after the fact, irreversible restore, destructive discard

- **What:** agent edits on disk before review with review as an afterthought; review state lost on
  restart; reverts that cannot be undone; discard that deletes untracked files without confirmation.
- **Evidence:** [Cursor 145070](https://forum.cursor.com/t/why-does-cursor-apply-diffs-immediately-before-the-user-accepts-them/145070);
  Devin v3.11 diff zones off by default ([changelog](https://docs.devin.ai/desktop/changelog));
  Cascade reverts irreversible ([legacy](https://docs.devin.ai/desktop/cascade/cascade));
  Antigravity immediate discard ([review changes](https://antigravity.google/docs/review-changes)).
- **Instead:** BP-08, BP-09. **Rules:** rule 12 (confirm destructive actions).

#### AP-11 Silent context and model changes

- **What:** compaction without warning; a mode switch that starts a new context unannounced; routed or
  fallback models not shown; paid fallbacks.
- **Evidence:** T4 ([mirror](https://claudeissues.com/issue/10948-auto-compact-triggers-mid-task-causing-context-loss-and-hallucinations));
  Cursor mode switch resets context ([agent help](https://docs.grok.com/build/agents-window/help/ai-features/agent));
  Kilo paid fallback ([tools/oss-agents.md §5.6](tools/oss-agents.md)).
- **Instead:** BP-13, BP-15.

#### AP-12 Inconsistent keys and stolen focus

- **What:** Escape meaning different things per tab; one shortcut for two actions (Cursor `Cmd+Enter`
  send / accept all); Enter meaning swapped between releases; typing anywhere stealing focus to the
  composer; focus not returned to the editor.
- **Evidence:** T12; [tools/cursor-windsurf.md §1.8, §2.8](tools/cursor-windsurf.md);
  [forum 158570](https://forum.cursor.com/t/accessibility-issue-cant-move-cursor-back-to-the-main-editor-from-chat-pane/158570).
- **Instead:** BP-22. **Rules:** ADR-0009 keymap.

#### AP-13 Undifferentiated or absent notifications

- **What:** one sound for everything; notifications off by default; no name of the session; the IDE
  surface without notification controls.
- **Evidence:** Devin `devin.agentNotifications` off by default ([ACC](https://docs.devin.ai/desktop/agent-command-center.md));
  Codex IDE extension without notification controls ([IDE](https://learn.chatgpt.com/docs/codex/ide));
  [Cursor 162159](https://forum.cursor.com/t/cursor-not-playing-notification-sound-when-awaiting-user-input-to-confirm-command/162159).
- **Instead:** BP-06.

#### AP-14 Forced layouts and uninvited surfaces

- **What:** a new default layout that moves the editor and file tree; an agent window that opens on
  repository open.
- **Evidence:** Zed agentic layout ([HN](https://news.ycombinator.com/item?id=47866750)); Cursor 3
  Agents Window by default ([forum](https://forum.cursor.com/t/cursor-3-agents-window/156509)).
- **Instead:** the AI Chat tool window stays a tool window; larger views opt-in. **Rules:** ADR-0009.

#### AP-15 Coordination surfaces that vanish or cap out

- **What:** removing the inbox or sidebar without notice; history capped at a small number.
- **Evidence:** Antigravity Inbox removal ([forum](https://discuss.ai.google.dev/t/did-they-remove-the-inbox-in-agent-manager/126943), search snippet);
  Goose 10 recent sessions ([session management](https://goose-docs.ai/docs/guides/sessions/session-management)).
- **Instead:** treat the session list as a stable contract; searchable, paged history.

#### AP-16 Status by animation, colour or whimsy

- **What:** animated dots or colour as the only status cue; "playful" status words.
- **Evidence:** Cursor dot-matrix vs orange dot (forum 164687 above); JetBrains needed a setting for
  plain "Running" ([Air settings](https://www.jetbrains.com/help/air/air-in-ides-settings.html), EAP);
  Codex TUI made spinners respect "animations off" ([PR #20564](https://github.com/openai/codex/pull/20564)).
- **Instead:** BP-02; respect reduced motion.

#### AP-17 A terminal wrapped in the IDE as the only UI

- **What:** the agent conversation is a terminal session inside the IDE; input, focus and Escape
  fight the IDE.
- **Evidence:** Claude Code JetBrains plugin; repeated requests for a native tool window
  ([#13120](https://github.com/anthropics/claude-code/issues/13120)); Esc moves focus out of the
  terminal ([jetbrains](https://code.claude.com/docs/en/jetbrains)).
- **Instead:** Ferris IDEA keeps Claude Code (Terminal) as one session kind in the list, with state,
  mode and changes drawn natively, and the terminal one click away ("Show terminal").

---

## Mapping to hand-test findings

| Hand test 220 finding ([CURRENT_STATE §4](CURRENT_STATE.md)) | Patterns that address it | Anti-pattern it shows |
|---|---|---|
| Overall: window confusing, Agents tab mixes everything | BP-01, BP-02, BP-03, BP-04 | AP-01, AP-02 |
| (e) Details only changes the label | BP-17, BP-18 | AP-07 |
| (d) raw stderr with ANSI and JSON | BP-17, BP-19 | AP-07, AP-06 |
| (c) no model choice, no explanation | BP-12, BP-13, BP-16 | AP-05 |
| (f) text overlaps "Mode: Default" | BP-05 | AP-08, AP-09 |
| Sign-in buttons hard to find | BP-05, BP-14 | AP-08 |
| Card stays Working (Claude Code) | BP-02, BP-04, BP-26 | AP-03 |
| Codex started in Full Access (fixed) | BP-11 | AP-04 |

## IMP candidates (rule 9)

Deviations the spec may record against the reference if adopted (to be checked against the
reference's behaviour first, which this research did not observe):

- needs-you signal by focus and visibility, with a stripe badge and a jump action (BP-03, BP-06);
- agent log separate from the conversation, cleaned and masked (BP-17);
- restore with honest scope and an undoable restore (BP-09);
- reject with a reason sent to the agent (BP-07);
- changes view that includes shell-made edits (BP-08);
- neutral rate-limit row with countdown and restored prompt (BP-16);
- normalised autonomy labels with the agent's native name secondary (BP-11).
