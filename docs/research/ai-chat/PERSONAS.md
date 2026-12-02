# Personas for the AI Chat tool window

- **Status:** research input for the redesign of the Ferris IDEA **AI Chat** tool window (tabs
  Chat, Agents). Not a specification.
- **Date:** 2026-12-01 · **Access date of every linked source:** 2026-12-01
- **Basis:** the community themes T1–T13 in [COMMUNITY.md](COMMUNITY.md), the per-tool notes in
  [`tools/`](tools/), and the window as it is in v1.5.1 ([CURRENT_STATE.md](CURRENT_STATE.md)).
  Patterns are referred to by their IDs in [PATTERNS.md](PATTERNS.md).
- **Fictional people.** The personas are composites; no real person is described. Their frustrations
  are tied to *sourced* community themes, not invented.

## How a tester agent plays these personas

- Drive the real window through the UI driver (`ui_snapshot`, `ui_find`, `ui_act`, `ui_expect`,
  `ui_screenshot`) and the `agent_host_*` / `ai_assistant` MCP tools; use the test ids listed in
  [CURRENT_STATE.md §3.5](CURRENT_STATE.md).
- **Never press a control with the `Trust` effect** (Allow, Sign in, Add): the UI driver refuses them
  by design and they are reserved for the person (SPEC-0357). Where a task reaches such a step, the
  tester records what the window shows and hands the step to a person (mark it "person step" in the
  hand-test record).
- Use only throwaway projects and local test databases; never real credentials (rule 5). A provider
  sign-in is a person step.
- For every task record: time to the first correct action, number of wrong turns, whether the
  persona's success criteria hold, and screenshots. Each task names the hand-test 220 finding or
  pattern it checks, so results can be compared before and after the redesign.

## Coverage

| # | Persona | Skill with AI tools | Chat ↔ agent use | Main themes |
|---|---|---|---|---|
| P1 | Lena, student new to AI help | beginner | chat only | T7, T8, T9 |
| P2 | Martin, senior developer who distrusts agents | expert developer, sceptical AI user | chat only, Apply by hand | T1, T3, T5 |
| P3 | Priya, agent power user with three agents in parallel | power user | agents first | T2, T10, T11, T4 |
| P4 | Jonas, security-conscious team lead | expert | agents under control | T1, T3, T7 |
| P5 | Sam, keyboard-only and screen-reader user | expert developer | both | T13, T12, T2 |
| P6 | Aylin, SQL and data analyst using the database tools | intermediate | chat mostly, light agent use | T6, T7, T4 |
| P7 | Bernd, occasional user on a local model via Ollama | intermediate developer, occasional AI user | chat only | T6, T7, T8 |
| P8 | Mei, first-time agent user switching from Cursor | intermediate | moving from chat to agents | T9, T1, T2 |

---

## P1 Lena, student new to AI help

**Context.** Second-year computer science student. Uses Ferris IDEA for a Python course on a laptop.
Has used a general chatbot in the browser, never an assistant inside an IDE. Free or student plan,
no API key of her own yet.

**Skill level.** Beginner programmer, beginner with AI tools. Does not know what "ACP", "mode" or
"context" mean.

**Goals.** Understand an error message; get an explanation of a function she did not write; learn,
not just copy.

**Top tasks in the AI window.** Ask about the open file; ask about a selection; paste an error;
copy a code block; start a new chat for a new exercise.

**Frustrations (sourced).**
- Sign-in and plan confusion: she cannot tell why the chat does not answer (T8; e.g. Copilot
  plugin stuck on a device code, <https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/28905779477394/comments/28913403752210>,
  *(search snippet)*).
- Generic errors that blame the network for anything (T7;
  <https://forum.cursor.com/t/incessant-connection-failed-if-the-problem-persists-please-check-your-internet-connection-or-vpn/143736>).
- Too many concepts before the first question (VS Code concept overload,
  <https://code.visualstudio.com/docs/agents/agents-window>).

**Success criteria.**
- Within one minute of opening the window she knows whether AI is usable and, if not, the one step
  to make it usable.
- She can see what the question will include (the offered file) before sending.
- Every error she meets says what happened and what to do, in plain words.
- The Agents tab never gets in her way.

**Test tasks.**
1. *First contact.* With AI switched off in settings, open AI Chat (Tools › AI Assistant). Report
   what the window says and whether it names the single next step. Then switch AI on with a local test
   endpoint (person step if a key is needed) and ask "What does this function do?" about a selected
   function in a small Python file. Check: the offered file chip is visible and dashed until clicked;
   the answer arrives; the model in use is visible. (Checks BP-14, BP-15.)
2. *Error wording.* Point the endpoint at an address where nothing listens and ask a question. Record
   the error text (`ai-error`). Pass if it names the cause class (not reachable) and an action (check
   endpoint in Settings), and does not show a raw stack or JSON. (Checks BP-16, AP-06.)
3. *Learning flow.* Ask for an explanation, then press Copy on a code block and Regenerate. Check
   that the variants navigation (‹ 2 / 3 ›) is understandable without a tooltip, and that New Chat
   clears the conversation without losing the earlier one silently (record what happens to it).

---

## P2 Martin, senior developer who distrusts agents

**Context.** Backend developer, 18 years of experience, Rust and Java. Uses AI only as a chat
partner; never lets an agent edit files. Reads every diff. Uses the IntelliJ keymap.

**Skill level.** Expert developer; sceptical but competent AI user.

**Goals.** Ask focused questions about code he selects; apply a suggestion himself after reviewing
it; keep his flow and layout untouched.

**Top tasks.** Ask about a selection or a Git diff; Apply… a code block with diff preview; Insert at
Caret; ask about Problems; shut the window with Escape and get back to the editor.

**Frustrations (sourced).**
- Agents that act beyond the request and leave him to audit (T1;
  <https://forum.cursor.com/t/autonomous-agents-that-just-handle-it-create-more-work-not-less/170016>).
- Edits written to disk before review (T3;
  <https://forum.cursor.com/t/why-does-cursor-apply-diffs-immediately-before-the-user-accepts-them/145070>).
- Layout changes forced on him (T9; Zed's agentic default layout criticised,
  <https://news.ycombinator.com/item?id=47866750>); agent-first surfaces opening uninvited (Cursor 3,
  <https://forum.cursor.com/t/cursor-3-agents-window/156509>).
- Slow chat and input lag (T5;
  <https://forum.cursor.com/t/the-chat-box-is-either-lagging-or-blocking-the-typing-when-cursor-is-doing-stuff/126852>).

**Success criteria.**
- Nothing is sent, applied or started without his action.
- Apply shows a diff he can cancel; nothing is written before he confirms.
- The Chat tab never shows agent machinery; the Agents tab can be ignored entirely.
- Escape always returns focus to the editor.
- Typing in the field never lags while an answer streams.

**Test tasks.**
1. *Review before apply.* Select a function, ask for a refactoring, press Apply… on the answer's code
   block. Check: an inline diff preview with +/− counts appears; Cancel leaves the file unchanged
   (compare file content before/after); Apply Changes writes it and editor undo reverts it.
2. *Flow and focus.* With the editor focused, open AI Chat by its action, ask a question, then press
   Escape twice. Check focus is back in the editor and the window is hidden, and that no other tool
   window moved. Repeat from the Agents tab and record whether Escape behaves the same (it does not in
   1.5.1; CURRENT_STATE §1.3). (Checks BP-22, AP-12.)
3. *Long transcript.* Ask 30 questions in one chat (scripted, short answers), then type a sentence
   while an answer streams. Record input latency and scroll behaviour (does the view jump while he
   reads older answers?). (Checks BP-24, AP-07.)

---

## P3 Priya, agent power user running three agents in parallel

**Context.** Staff engineer on a monorepo. Runs Codex, Gemini CLI and Claude Code (Terminal) at the
same time on separate tasks, each ideally in its own worktree. Switches between them while reviewing
code. Has used Cursor's Agents Window and Claude Code's agent view.

**Skill level.** Power user of both the IDE and agents.

**Goals.** See at a glance which agent needs her, answer it fast, review each agent's changes per
turn, and never lose track of a stalled agent.

**Top tasks.** Start agents; triage the session list by "needs me"; answer questions and approvals;
review and undo changes per turn; stop a stuck agent; continue an earlier Claude Code session.

**Frustrations (sourced).**
- Not knowing whether an agent still works or is stuck (T2;
  <https://forum.cursor.com/t/constantly-stuck-in-planning-next-moves-or-generating/149407>).
- A session waiting for approval while its row says "working", especially for subagents
  (<https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164>).
- A global sound that does not say which session needs her (same thread; T11).
- Review burden multiplied by the number of agents and no jump from agent to code (T10;
  <https://news.ycombinator.com/item?id=47866750>).
- Silent context compaction mid-task (T4;
  <https://claudeissues.com/issue/10948-auto-compact-triggers-mid-task-causing-context-loss-and-hallucinations>).

**Success criteria.**
- One glance at the session list shows every session's state, with "needs you" first, and how long
  it has been in that state.
- The tool-window button shows how many sessions need her; a notification names the session when
  the IDE is not focused.
- From a row she can answer, review the changes of any turn, or stop it, each in at most two actions.
- Configured-but-not-started agents never appear among running sessions.

**Test tasks.**
1. *Triage.* Start two hosted agents (Codex and a test ACP agent) and one Claude Code (Terminal)
   session; give each a task that ends in a question or approval. Without opening any card, record
   from the list alone: which sessions need her, which work, which are idle, and since when. Pass if
   all three are correct and distinguishable without colour (compare a greyscale screenshot).
   Approval itself is a person step. (Checks BP-02, BP-03, BP-04; finding "overall".)
2. *Stale state.* Let the Claude Code session finish a turn that spawns a background subagent; wait
   60 s. Check the row says Idle (not Working) and shows when the turn ended; then trigger Claude
   Code's idle notification and check the row does not jump to "Needs input" without a question.
   (Checks the v3.1 fix and CURRENT_STATE §4.6 remaining risks.)
3. *Per-turn review.* Let one agent make changes in three turns. Open its changes and try to review
   and undo turn 2 only. Record whether turns 1 and 2 are reachable at all (1.5.1 draws only the
   newest turn) and whether undo says what it cannot restore. (Checks BP-08, BP-09.)

---

## P4 Jonas, security-conscious team lead

**Context.** Leads a team handling customer data. Allows agents only under supervision. Wants every
command and every edit decided by a person, and an audit of what happened. Reviews the team's agent
configuration (`agent-host.toml`).

**Skill level.** Expert developer and reviewer; knows the risks of prompt injection.

**Goals.** Keep agents in the safest mode; see exactly what an approval covers; reject with a reason;
know when a mode with fewer questions is active; undo a turn completely.

**Top tasks.** Start an agent and check its mode; read a permission request with its diff; allow
once or reject; watch for mode changes; undo a turn; read the agent log for an audit.

**Frustrations (sourced).**
- Approval fatigue leading to rubber-stamping, which he sees as a risk itself (T1;
  <https://spin.atomicobject.com/permission-fatigue-claude-code/>).
- "Auto" classifier modes presented as safety (Cursor says its classifier is not a security
  boundary, <https://docs.grok.com/build/agents-window/agent/security/run-modes>).
- Autonomous defaults (<https://goose-docs.ai/docs/guides/managing-tools/goose-permissions>,
  <https://ampcode.com/news/neo>).
- Silent privacy differences between agents (`.aiignore` honoured by one, ignored by others,
  <https://www.jetbrains.com/help/ai-assistant/2026.3/agents.html>).
- Errors that hide what failed (T7).

**Success criteria.**
- Every session starts in the agent's safest mode and says so once.
- A permission request shows tool, target, exact command or diff, and what "allow" covers; there is
  no "always" option unless the person enabled standing grants in settings (and then a visible list).
- Modes with fewer questions are labelled as such wherever the mode is shown.
- Undo of a turn lists the files it restores and what it cannot restore.
- The raw agent log is available, masked, outside the conversation.

**Test tasks.**
1. *Mode on start.* Configure a test ACP agent whose default mode is a full-access mode; start it.
   Check the session switches to its safest mode, the note says so once, the mode control lists the
   modes (not a cycle) and marks the full-access one with "no questions". (Checks BP-11, AP-05.)
2. *Approval anatomy.* Give the agent a task that requests a shell command and an edit. Without
   pressing Allow (person step), record what the request shows: tool, command, file, diff, the scope
   of each option, and whether Reject can carry a reason. Check the request is keyboard-reachable for
   reading and that Allow is visibly the person's (no keyboard default). (Checks BP-05, BP-07.)
3. *Audit.* After a turn with changes, use `agent_host_changes` and the window to compare: do both
   show the same files and line counts, and does the window offer the agent log (stderr) outside the
   conversation, masked and readable without ANSI codes? (Checks findings d, e; BP-17, BP-25.)

---

## P5 Sam, keyboard-only and screen-reader user

**Context.** Blind developer using VoiceOver on macOS and the keyboard only. Uses the IDE daily;
relies on predictable focus and announcements. Has given up on tools whose agent transcript is
opaque.

**Skill level.** Expert developer, expert assistive-technology user.

**Goals.** Ask a question and hear the answer once it is complete; know when an agent needs input;
read a diff line by line before a person-only approval; move between editor and chat without
getting lost.

**Top tasks.** Toggle focus editor ↔ chat; send; stop; navigate answers and code blocks; open the
Agents tab and move through sessions; read a pending request; return to the editor.

**Frustrations (sourced).**
- Agent dialogue opaque to screen readers (T13;
  <https://forum.cursor.com/t/accessibility-issues-with-screen-readers-in-cursor-can-they-be-improved/56823>).
- Focus not returning to the editor after closing the chat
  (<https://forum.cursor.com/t/accessibility-issue-cant-move-cursor-back-to-the-main-editor-from-chat-pane/158570>).
- Unlabeled controls, no completion announcement, prompt field announced as an editor (Xcode
  teardown, <https://taylorarndt.substack.com/p/taylors-teardowns-xcode-intelligence>).
- Progress read out repeatedly (<https://github.com/microsoft/vscode/issues/211165>); popups not
  announced (<https://github.com/RooCodeInc/Roo-Code/issues/3186>).
- Switching between editor, chat and terminal breaks concentration
  (<https://arxiv.org/abs/2506.13270v2>).

**Success criteria.**
- Every control has an accessible name and role; the Chat/Agents switch is a tab list.
- Completed answers, "needs input", errors and state changes are announced once, not per token.
- Every action, including opening a session, moving between turns and reading a request, has a
  key; Escape has one documented meaning per focus area and returns to the editor.
- Diffs in requests are readable line by line with +/− announced.

**Test tasks.**
1. *Semantic audit.* Take `ui_snapshot` of both tabs with one agent in Needs approval. Pass if: no
   interactive node lacks a name; the tab switch uses `TabList`/`Tab` roles (1.5.1 uses two
   Buttons); the approval block is reachable by Tab for reading; the status line has role `Status`.
   (Checks BP-21.)
2. *Keyboard round trip.* Without the pointer: open AI Chat from the editor, send a question, stop
   it, send again, move to the answer's first code block, copy it, return to the editor. Count key
   presses and record any dead end. Repeat in the Agents tab: select the second session, read its
   request, return. (Checks BP-22, AP-12.)
3. *Announcements (run only when the person is away, per the VoiceOver note).* With VoiceOver on,
   ask a question with a long answer; record what is spoken during streaming and at completion; then
   let an agent move to Needs input while focus is in the editor and record whether and how it is
   announced. Always restore VoiceOver off. (Checks BP-21, BP-06.)

---

## P6 Aylin, SQL and data analyst using the database tools

**Context.** Data analyst who uses Ferris IDEA mainly for SQL against a local PostgreSQL test
database through the database tools. Writes queries, reads query plans, rarely writes application
code.

**Skill level.** Intermediate developer, expert in SQL; moderate AI experience (chat).

**Goals.** Ask why a query is slow; get a query written against the real schema; have a query fixed
from an error message; never let an agent run a write statement without her decision.

**Top tasks.** Attach the open `.sql` file or a selection; attach a result or error; ask about
tables and columns; Apply a corrected query; occasionally ask an agent to write a migration.

**Frustrations (sourced).**
- Assistants without schema context invent columns; JetBrains answers this with `@dbObject`
  (<https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html>); our "+" list has no
  database entry ([CURRENT_STATE §1.2](CURRENT_STATE.md)).
- Quota and limit errors that do not say which model or when it resets (T6, T7;
  <https://discuss.ai.google.dev/t/android-studio-gemini-usage-almost-useless-due-to-resource-exhausted-errors/135792>).
- Losing context in long analysis sessions (T4).

**Success criteria.**
- She can attach a table, view or query result as context and see it as a chip before sending.
- Apply on a SQL answer shows a diff in the `.sql` file; nothing runs against the database from the
  chat.
- An agent that wants to run SQL asks, shows the statement, and marks writes.

**Test tasks.**
1. *Schema context.* Open a `.sql` file connected to a local test database; select a query and ask
   "Why is this slow?". Record which context she could attach (Current File, Selection, Problems…)
   and whether any route offers the schema or a table; pass for the redesign if a database object
   can be attached and shows as a chip. (Checks BP-15; gap in REPORT §4.2.)
2. *Error to fix.* Run a query with a typo, then attach the error (Problems or Terminal/Run output)
   and ask for a fix; Apply it. Check that the diff preview targets the `.sql` file and that nothing
   is executed. (Checks BP-08.)
3. *Agent and SQL.* Ask a hosted test agent to "add an index for this query". Record whether the
   request shows the statement, whether a write is distinguishable from a read, and that execution
   waits for the person (person step).

---

## P7 Bernd, occasional user on a local model via Ollama

**Context.** Freelancer on an older laptop; uses AI a few times a week. Runs a local model through
Ollama for privacy and cost; sometimes forgets to start Ollama. No cloud account.

**Skill level.** Intermediate developer; occasional AI user; knows Ollama basics.

**Goals.** Quick questions without sending code to the cloud; know which model answers; get a clear
message when the local server is not running or the model is not pulled.

**Top tasks.** Ask about the open file; switch between two local models; read why a question failed.

**Frustrations (sourced).**
- Model pickers that hide which model ran or show long unsorted lists (T6;
  <https://forum.cursor.com/t/why-does-cursor-still-have-an-auto-model/161841> *(search snippet)*).
- Local models as an afterthought; Junie had none at one point (<https://hn.svelte.dev/item/45679709>).
- Errors that do not distinguish "server not running" from "model missing" (T7).
- Tools that do not say when a model cannot do tools or images (Zed "No tools" label is the
  counter-example, <https://zed.dev/docs/ai/agent-panel>).

**Success criteria.**
- The header (or composer) shows the model and that it is local, with the endpoint in a tooltip.
- Switching models is a list, not a settings trip.
- "Ollama not running" and "model not found" are different messages, each with one action.
- Nothing is sent anywhere else.

**Test tasks.**
1. *Server down.* With a local endpoint configured and nothing listening, ask a question. Pass if the
   error names the endpoint as unreachable and points to starting the server or Settings. Then start
   a local stub endpoint and retry with Regenerate. (Checks BP-16.)
2. *Model missing.* Configure a model name the stub does not serve. Record the message; pass if it
   names the model and says it is not available on that endpoint. (Checks BP-13, BP-16.)
3. *What is sent.* Ask a question with the offered file *not* clicked; use `ai_assistant` (metadata
   only) and the stub's request log to confirm no file content was sent. (Checks SPEC-0138
   behaviour 9; BP-15.)

---

## P8 Mei, first-time agent user switching from Cursor

**Context.** Product engineer moving her team from Cursor to Ferris IDEA. Used Cursor's agent panel
daily, with checkpoints and Keep/Undo. Has Codex and Gemini CLI installed; never configured ACP by
hand.

**Skill level.** Intermediate developer; experienced with one agent UI, new to ours.

**Goals.** Get an installed agent running without editing files by hand; understand its states;
find the sign-in; recover from a bad turn.

**Top tasks.** Find agents on this computer and add one; start it; sign in; give a task; undo a turn;
understand why a model cannot be chosen.

**Frustrations (sourced).**
- Two surfaces for one job and agent-first layouts (T9;
  <https://www.jetbrains.com/help/ai-assistant/2026.2/chat-mode.html> *(search snippet)*).
- Approval buttons that do not render or are hard to find
  (<https://forum.cursor.com/t/cannot-see-or-approve-agent-requested-commands-requiring-approval/156169>).
- Raw ACP process errors (<https://forum.cursor.com/t/jetbrains-acp-can-not-login/154803>).
- Mode vocabularies that differ per agent ([tools/jetbrains.md §2.2](tools/jetbrains.md)).

**Success criteria.**
- "Agents I can start" and "sessions" are visibly different places.
- After Add and Start, the sign-in call to action is the first thing in the card, as a primary
  button with a one-line explanation per method (person step to press).
- When the agent offers no model choice, the window says where the model is set.
- No raw ANSI or JSON text appears in the conversation.

**Test tasks.**
1. *From found to running.* With Gemini CLI and Codex installed and no `agent-host.toml`, open the
   Agents tab. Record the path to a running Codex session and every place she could get lost (1.5.1:
   disclosure "Add or start an agent", same row style for found/configured/running). Add is a person
   step. (Checks finding "overall"; BP-01.)
2. *Sign-in.* Start Gemini CLI unsigned. Record where the sign-in methods appear, whether they are
   above any scrolling reason text, styled as the primary action, and explained (tooltip from the
   agent's description). Do not press Sign in (person step). (Checks the sign-in finding; BP-05,
   BP-14.)
3. *Model and errors.* Start Codex through `codex-acp` that offers no model list, send a prompt that
   fails with a model error. Record: is there a Model line saying the model is set by Codex's own
   settings; is the error mapped to a sentence naming the model and the fix; did ANSI/JSON stderr reach
   the card; does Details show something different from the summary and scroll into view? (Checks
   findings c, d, e, f.)
