# Entry "Atlas": one conversation, a session switcher, the IDE does the rest

- **Status:** design entry for the AI Chat redesign. Not a specification. Not a decision.
- **Date:** 2026-12-01 · **Base:** `947a04934` (v1.5.1)
- **Character:** evolutionary and IDE-native. The window keeps working the way a tool window in an
  IntelliJ-style IDE works; nothing new needs to be learnt that the IDE does not already teach.
- **Inputs:** [CURRENT_STATE.md](../../../../research/ai-chat/CURRENT_STATE.md),
  [PERSONAS.md](../../../../research/ai-chat/PERSONAS.md),
  [PATTERNS.md](../../../../research/ai-chat/PATTERNS.md),
  [COMMUNITY.md](../../../../research/ai-chat/COMMUNITY.md), ADR-0009, ADR-0008,
  `docs/design/APPLICATION_UI.md`, SPEC-0357 v4, SPEC-0138 v7, CLAUDE.md rule 12.
- **Clean room:** no other product's look is copied. Icons are our own simple inline SVGs in the
  stroke style of the New UI set (§9.4); wording is our own. Patterns are referred to by their IDs
  (BP-nn, AP-nn); personas by P1–P8; hand-test 220 findings by the letters of CURRENT_STATE §4.

---

## 1. Core idea and why

**Every conversation is a session. One window shows one session at a time. A compact switcher in
the header chooses the session, exactly as the Run or Services tool window chooses its
configuration.** A plain chat with a model and a working agent are the same kind of thing for the
person: a conversation with a header, a transcript and a composer. They differ only in which
entries appear (an agent also has tool rows, thoughts, approvals and turns) and in what the
composer can choose (a chat picks a model; an agent shows its mode and model).

What disappears compared to v1.5.1:

- The **Chat / Agents tabs**. They were two products in one window (AP-02) and the Agents tab put
  configured, found, running and finished agents in one column (AP-01, finding "overall").
- The **disclosure "Add or start an agent"**. Starting is a `+` menu (BP-01); adding a found
  program is a small dialog reached from that menu.
- The **separate card with its own needs-you block, note line and task field**. The request
  becomes an entry in the conversation (an inline card); the composer is the only input.

What is added:

- A **session switcher** in the header with every session, "needs you" first (BP-03), each with a
  status icon of its own shape plus the word and the age (BP-02, BP-04).
- A **needs-you banner** under the header whenever a session *other than the shown one* waits for
  the person, with "Go to" and the count (BP-03). The shown session's request needs no banner: it
  is the newest entry of its own conversation, in view.
- A **status line** above the composer: the shown session's state, age, current step and the only
  Stop (BP-04).
- Diffs open in the **IDE's own diff viewer** (BP-08), the raw agent output opens as an **agent
  log** editor tab like a Run console (BP-17), the agent's settings file opens in the editor.
  The tool window stays narrow and calm; heavy views go where the IDE already shows heavy views.

### Why this, for whom

| Persona | What Atlas gives them |
|---|---|
| P1 Lena (beginner, chat only) | One window, one field. First run names the single next step (S1). No word "agent", "ACP" or "mode" until she starts an agent. |
| P2 Martin (sceptical expert) | The default session is a chat; agents never appear unless started. Escape returns to the editor, everywhere (§4.3). Apply stays a reviewed diff. |
| P3 Priya (three agents) | Switcher sorted by "needs you", with age; stripe-button badge; banner; F2 jumps to the next session that needs her; one changes view per session in the diff viewer. |
| P4 Jonas (security lead) | Safest mode on start, said once; modes with fewer questions marked everywhere; approval card says what "Allow once" covers; no "always"; reject with a note; agent log masked and outside the conversation. |
| P5 Sam (keyboard, screen reader) | One focus order for all sessions; tab-free structure; transcript as a feed of articles; one announcement per state change; a proposed keyboard path for Allow and Sign in (§4.5). |
| P6 Aylin (SQL) | Same chat she knows; database objects in the `+` context menu (BP-15) as a later step; agent shell commands that touch a database are shown in full before she decides. |
| P7 Bernd (Ollama) | Model picker in the composer with a "local" marker; "server not reachable" and "model not found" are different errors with one action each. |
| P8 Mei (from another agent IDE) | `+` → agent → it starts; sign-in is the first thing she sees and the primary button; "Model: set by Codex" explains where the model lives. |

Patterns adopted: BP-01 to BP-05, BP-07, BP-08, BP-11 to BP-22, BP-25, BP-26 fully; BP-09 and
BP-20 partly (§10); BP-10 and BP-23 left for later (they fit the frame: a plan opens as an editor
tab, a worktree is a start option). Anti-patterns avoided: AP-01 to AP-09, AP-11 to AP-17;
AP-10 is avoided as far as the host allows (agents write to disk before review for edits they
are allowed to make; Atlas puts every write that needs approval *before* the write, and Undo turn
after it).

---

## 2. Information architecture

### 2.1 Parts, top to bottom

1. **Header** (`metrics::panel_header`): title "AI Chat" (hidden below 360 px), the **session
   switcher**, the **needs-you count**, `+` **New session**, `⋯` **More**, and the standard
   tool-window buttons (hide `—`).
2. **Needs-you banner** (only while another session waits): one line, `Go to` button.
3. **Transcript** of the shown session: a feed of entries, follows the newest entry only while the
   person is at the bottom (BP-18). Inline cards for approvals, questions, sign-in, errors and
   turn results.
4. **Status line** (only for agent sessions and while a chat answer streams): status icon + word,
   age, current step, Stop.
5. **Composer**: context chips and `+`, the field, and one toolbar row with mode, model and Send.

Nothing else. No second list, no disclosure, no note line, no second field.

### 2.2 At 400 px (agent session, working, another session needs you)

```
┌──────────────────────────────────────────────────────────────┐
│ AI Chat  [◐ codex-1 · fix the parser      ▾] (2)   +  ⋯  —   │ header
├──────────────────────────────────────────────────────────────┤
│ ⚠ gemini-2 needs you to sign in · 1 more            Go to F2 │ banner
├──────────────────────────────────────────────────────────────┤
│ You                                                    10:41 │
│ Accept trailing commas in lists. Add a test.                 │
│                                                              │
│ ◇ Thought for 6 s                                         ▸  │ collapsed
│ ▤ Read  src/parser.rs                                     ✓  │ tool rows
│ ⌕ Search  "parse_list" · 4 matches                        ✓  │
│ ▶ Run  cargo test -p parser                           ◐ 0:08 │
│                                                              │
│ codex-1                                                      │
│ The list parser stops at the closing bracket only when the   │
│ last item has no comma. I'll change `parse_list` to …        │
│                                                              │
├──────────────────────────────────────────────────────────────┤
│ ◐ Working · 1 min 12 s · running cargo test       Stop ⌘F2  │ status line
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ ◌ parser.rs:1-80   +                                     │ │ chips
│ │ Message codex-1 (sent when this turn ends)               │ │ field
│ │                                                          │ │
│ │ ⛨ Asks before changes ▾   ◈ Model: set by Codex ⓘ   Send │ │ toolbar
│ └──────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘
```

Legend for the icons used in the wireframes (drawn as own SVGs, §9.4): `◐` working (a circle
half filled, static; no spinner when the OS asks for reduced motion), `⛉` needs approval
(shield with a bar), `?` in a speech shape: needs input, `⚿` needs sign-in (key), `⚠` failed
(triangle), `✓` done (check in a circle), `○` idle (hollow circle), `■` stopped (square),
`⌨` terminal-backed session (Claude Code), `◇` thought, `▤` read, `⌕` search, `✎` edit,
`▶` run command, `⇣` fetch, `◌` offered context chip (dashed).

### 2.3 At 320 px (same moment)

```
┌────────────────────────────────────────┐
│ [◐ codex-1 · fix the pa…  ▾] (2) + ⋯ — │ title hidden, switcher flexes
├────────────────────────────────────────┤
│ ⚠ 2 sessions need you        Go to F2  │ banner names count only
├────────────────────────────────────────┤
│ You                              10:41 │
│ Accept trailing commas in lists.       │
│ Add a test.                            │
│                                        │
│ ◇ Thought for 6 s                   ▸  │
│ ▤ Read  src/parser.rs               ✓  │
│ ⌕ Search  "parse_list" · 4          ✓  │
│ ▶ Run  cargo test -p pa…        ◐ 0:08 │
│                                        │
│ codex-1                                │
│ The list parser stops at the closing   │
│ bracket only when …                    │
├────────────────────────────────────────┤
│ ◐ Working · 1:12             Stop ⌘F2 │ step text moves to tooltip
│ ┌────────────────────────────────────┐ │
│ │ ◌ parser.rs  +                     │ │
│ │ Message codex-1 …                  │ │
│ │ ⛨ Asks first ▾  ◈ Codex ⓘ   [Send] │ │ short labels
│ └────────────────────────────────────┘ │
└────────────────────────────────────────┘
```

Rules for narrow widths (S13 gives the details): the switcher takes the free space and truncates
the title with "…"; the status word is never dropped (the shape alone is not enough, BP-02), only
the step text; toolbar labels switch to their short form; card buttons wrap onto a second line
instead of shrinking; nothing scrolls sideways except code and diff lines, which keep the existing
fade and thin bar (CURRENT_STATE §3.1).

### 2.4 Session switcher (popup, anchored under the switcher)

```
┌ Sessions ───────────────────────────── [Filter…    ] ┐
│ NEEDS YOU                                            │
│ ⚿ gemini-2 · Gemini CLI            Needs sign-in  3m │
│ ⛉ codex-2 · add an index           Needs approval 40s│
│ ⌨ Claude Code · add a test    Answer in terminal  1m │
│ RUNNING                                              │
│ ◐ codex-1 · fix the parser  (shown)   Working   1m   │
│ CHATS AND IDLE                                       │
│ ○ Chat · llama3.1 · local             Idle           │
│ ✓ codex-3 · rename module             Done 10:15  •  │ • = not seen
│ EARLIER CLAUDE CODE SESSIONS                         │
│ ↻ Claude Code · refactor the io layer   Continue…    │
├──────────────────────────────────────────────────────┤
│ New chat                                        ⌘N   │
│ New agent session                                 ▸  │
└──────────────────────────────────────────────────────┘
```

- Groups in this order: **Needs you**, **Running**, **Chats and idle** (Idle, Done, Failed,
  Stopped, newest first), **Earlier Claude Code sessions** (resumable, at most 20 as today).
  A session that needs the person is never only in a lower group (BP-03, AP-15).
- Each row: status icon, session name (agent id or "Chat"), the title (first line of the first
  prompt, masked, at most 60 characters), the status word, the age ("3m", "10:15" for a time of
  day once older than an hour). A dot marks a finished session whose result the person has not
  seen yet.
- The configured-but-not-started agents are **not** rows here. They are in `+ New agent session`
  (BP-01).
- Typing filters by name and title. Enter shows the session; for an earlier Claude Code session
  Enter asks "Continue this Claude Code session in a new terminal tab?" (Continue / Cancel),
  because Continue starts a program.
- Right-click (or the context-menu key) on a row: Show, Rename…, Stop (while running), Close
  session…, Show agent log, Show terminal (Claude Code).

### 2.5 New session (`+` menu)

```
┌ New session ───────────────────────────────┐
│ Chat with llama3.1 (local)            ⌘N   │
│ ─ Agents ─                                 │
│ Codex                                      │
│ Gemini CLI                                 │
│ Claude Code (Terminal)…                    │
│ ─────────────────────────────────────────  │
│ Find agents on this computer…  (2 found)   │
│ Edit agent configuration                   │
└────────────────────────────────────────────┘
```

- **Chat with <model>** opens a new empty chat with the chat's configured model (S2). When the
  chat is not set up, the item reads "Set up chat…" and opens Settings › Tools › AI Assistant.
- An **agent** item starts that configured agent at once and shows its new session (S4 begins
  with "Starting Codex…"). Starting a program on the person's click is what Start does today
  (SPEC-0357 behaviour 2); the menu changes only where Start lives.
- **Claude Code (Terminal)…** ends with "…" because it asks first: the new session shows a start
  card with mode and model (S12), and only **Start in terminal** opens the terminal tab.
- **Find agents on this computer…** opens a small dialog (IDE dialog, not a tool window part):
  each found program with its path and an **Add** button. Add keeps `Effect::Trust` and stays
  pointer-only (it writes the person's configuration; §4.5 explains why no key path is proposed
  for it). After Add the agent appears in this menu.
- **Edit agent configuration** opens `agent-host.toml` in the editor; a configuration problem is
  shown in this menu as a disabled line in the warning style with "Edit agent configuration" as
  its fix (instead of a red block in the window).

### 2.6 More (`⋯` menu) of the shown session

Rename session…, Session changes (opens the diff viewer with all turns), Show agent log, Show
terminal (Claude Code only), Copy conversation as Markdown, Close session…, then a separator and
Notification settings…, AI settings…. Stop is deliberately **not** in this menu: it has one place,
the status line (BP-04, AP-09).

---

## 3. States S1–S15

Wording rules for every state: sentence case; status words from the fixed vocabulary — Working,
Needs input, Needs approval, Needs sign-in, Failed, Done, Idle, Stopped; every error says what
happened, then what to do; agent text is shown as plain text, masked; times are relative ("2 min")
up to an hour, then the time of day.

### S1 First run: assistant off, nothing configured

Shown when the chat is switched off or has no endpoint *and* no agent is configured. The
transcript area holds a short start page; the switcher reads "No session" and is disabled; the
composer is hidden (there is nothing it could send to).

```
┌──────────────────────────────────────────┐
│ AI Chat  [No session          ▾]   +  —  │
├──────────────────────────────────────────┤
│                                          │
│  AI help is not set up yet               │
│  Nothing is sent anywhere until you      │
│  set it up and ask.                      │
│                                          │
│  ┌ Chat with a model ─────────────────┐  │
│  │ Ask about code using a model you   │  │
│  │ choose: a local server such as     │  │
│  │ Ollama, or any OpenAI-compatible   │  │
│  │ endpoint.                          │  │
│  │                    [Set up chat…]  │  │ primary
│  └────────────────────────────────────┘  │
│  ┌ Work with an agent ────────────────┐  │
│  │ Found on this computer: Codex,     │  │
│  │ Gemini CLI.                        │  │
│  │ Claude Code is installed.          │  │
│  │      [Add agents…]  [Claude Code…] │  │
│  └────────────────────────────────────┘  │
│                                          │
└──────────────────────────────────────────┘
```

- **Set up chat…** opens Settings › Tools › AI Assistant with the Endpoint field focused.
  When the chat is configured but switched off, the first card instead says "The chat is
  switched off in Settings." with **Switch on in Settings…** (switching on stays in Settings,
  SPEC-0138 behaviour 1).
- **Add agents…** opens the Find agents dialog (§2.5). When nothing is found the card says "No
  agent program was found on this computer. Codex, Gemini CLI, Antigravity and the Claude Code
  adapter can be added once installed." with **Edit agent configuration** as a secondary link.
- **Claude Code…** appears only when `claude` is installed; it opens the Claude Code start card
  (S12).
- Persona check (P1 task 1): the page names the one next step per path within one screen; no
  term is used before it is explained.

### S2 Chat only (a model, no agents)

The default session is "Chat". Empty conversation text: "Ask about your code. The open file is
offered below; click it to include it. `+` adds more context, `@` picks a file." The `+ New
session` menu shows the chat item and, under Agents, one disabled line "No agents set up" plus
the Find item.

- Switcher: `○ Chat · llama3.1 · local ▾`. "local" appears when the endpoint host is a loopback
  address; the tooltip names the endpoint (never the key, SPEC-0138 behaviour 6).
- Composer toolbar: `◈ llama3.1 ▾` (model picker, S12) and **Send** (dimmed while empty). No mode
  control in a chat (a chat cannot act).
- Each answer has a footer line: the model that answered, Copy, Regenerate and the variant
  stepper "‹ 2 / 3 ›" with the accessible name "Answer 2 of 3; previous; next" (BP-13, SPEC-0138
  behaviour 12).
- Several chats are possible: `⌘N` makes a new one; the old one stays in the switcher under
  "Chats and idle" (instead of being dropped, P1 task 3). Closing a chat says "Close this chat?
  Its conversation is removed." (Close / Cancel).

### S3 Chat streaming an answer with a code block

- The answer streams under the speaker line "Assistant · llama3.1". Markdown is drawn as today
  (`ai_markdown`); an unfinished code fence is drawn as a code block whose header says the
  language and "writing…" in place of its actions; the actions (Copy, Insert at Caret, Replace
  Selection, Apply…; Insert into Terminal for shell) appear when the fence closes.
- Status line: `◐ Answering · 4 s   Stop ⌘F2` (Esc also stops while the field is focused, as
  today).
- The field stays editable while the answer streams (no input lag, P2 task 3); Enter is disabled
  until the answer ends and the hint says "Enter sends when the answer is done".
- Following: the view follows the stream only while the person is at the bottom; scrolling up
  stops it and shows a small "Newest ↓" button above the status line (BP-18).
- Apply… shows the inline diff preview as today ("+2 −0", Cancel, Apply Changes), now with
  **Open in diff viewer ⌘D** beside it for long diffs.
- Screen reader: one announcement when the answer is complete: "Answer complete, 14 lines, 1 code
  block" (BP-21); nothing per token.

### S4 Agent working (tool calls, thoughts)

The transcript shows the turn as it happens:

- **Prompt** as "You" with its chips.
- **Thought** rows collapsed by default: "◇ Thought for 6 s ▸"; expanding shows the text dimmed,
  in the UI font (not italic), masked.
- **Tool rows** with an icon by the ACP kind and a human title, never the protocol name
  (BP-19): "▤ Read src/parser.rs", "⌕ Search "parse_list" · 4 matches", "✎ Edit src/parser.rs
  +6 −2", "▶ Run cargo test -p parser", "⇣ Fetch docs.rs/…". Right side: ◐ with elapsed time
  while running, ✓ when done, ⚠ "failed" when the tool failed. Enter or click expands the row
  to its output (cut at 40 lines, "Show all in agent log").
- **Plan** as a checklist entry ("Plan · 2 of 4 done") whose items tick as the agent reports them.
- **Agent messages** under the speaker line "codex-1".
- **No stderr** in the transcript. stderr goes to the agent log (§S9); only when the session
  fails or needs the person does the newest ERROR line of the log appear as one line in the
  error card (BP-17, finding d).
- Status line: `◐ Working · 1 min 12 s · running cargo test   Stop ⌘F2`. The step text is the
  title of the newest running tool row, or "thinking" or "writing". After 60 s without any event
  from the agent the line adds "· no news for 1 min" in the warning style, and the row in the
  switcher shows the same (COMMUNITY R2, AP-03).
- Composer: the field stays usable; Enter **queues** the text ("Queued · sends when this turn
  ends", shown as a removable chip above the field). This needs a host change (§10); until then
  the field says "codex-1 is working. You can write now; Send waits for the turn to end." and Send
  is disabled.
- Mode change during a turn (by the agent or the person) appears as a one-line entry: "Mode
  changed to Edits without asking (by codex-1)" in the warning style when it reduces questions
  (BP-11, AP-11).

### S5 Agent waits for input (a question)

The agent ended its turn with a question, or a turn ended with a refusal or limit.

- The agent's message is the last entry. Under it a **question card**:

```
┌ ? codex-1 asks you ────────────────────────────┐
│ Should the trailing comma also be allowed in   │
│ function arguments, or only in list literals?  │
│                                     Details ▸  │  only when shortened
└────────────────────────────────────────────────┘
```

- The card holds at most three lines of the question; the rest is behind **Details**, which
  *replaces* the three lines with the full text in place and scrolls the card into view
  (finding e).
- Focus does **not** jump on its own (the person might be typing in the editor). The composer
  frame takes the accent colour and the placeholder reads "Answer codex-1…". Enter sends the
  answer as the next prompt.
- Status line: `? Needs input · since 0:40`. Switcher row and stripe-button badge count it.
- For a hosted agent whose session just opened and waits for its first prompt, no card is shown;
  the status line says `○ Ready · waits for your first task` (Idle in the vocabulary, counted as
  needing the person only when SPEC-0348 says Needs input — see §10, Q3).

### S6 Approval with a diff (edit) and with a shell command

The request is an **inline card at the end of the conversation**. The composer stays below it.
While a card waits, the status line says `⛉ Needs approval · since 0:12` and the composer
placeholder says "Decide on the request above. A message here goes with Reject."

**Edit:**

```
┌ ⛉ codex-1 wants to edit 1 file ───────────────────────────┐
│ ✎ src/parser.rs                               +6 −2       │
│ ┌──────────────────────────────────────────────────────┐  │
│ │ 41   fn parse_list(&mut self) -> Result<List> {     │  │
│ │ 42 −     if self.peek() == Token::Comma {           │  │
│ │ 42 +     while self.peek() == Token::Comma {        │  │
│ │ …  9 more lines                                     │  │
│ └──────────────────────────────────────────────────────┘  │
│ [Open in diff viewer ⌘D]                                  │
│ Allow once lets codex-1 make exactly these changes now.   │
│ It will ask again for the next change.                    │
│                    [Reject…]  [Reject]  [Allow once]      │
└───────────────────────────────────────────────────────────┘
```

**Shell command:**

```
┌ ⛉ codex-1 wants to run a command ─────────────────────────┐
│ ▶ cargo test -p parser -- --nocapture                     │
│   in  ~/demo  (the project folder)                        │
│ Allow once runs this command one time, as written.        │
│ It will ask again for the next command.                   │
│                    [Reject…]  [Reject]  [Allow once]      │
└───────────────────────────────────────────────────────────┘
```

- Title names the agent and the kind ("wants to edit 1 file", "wants to edit 3 files", "wants to
  run a command", "wants to fetch a web address", "wants to delete a file" — delete in the
  warning style). The agent's own title of the request is the tooltip of the heading.
- **Edit:** each file with +/− counts; the first file's diff is previewed (at most 12 lines, then
  "N more lines"); **Open in diff viewer ⌘D** opens all files of the request in the IDE diff
  viewer, read-only, with the banner "Proposed by codex-1 — decide in AI Chat" and a **Back to
  the request** link (the decision stays in one place, AP-09).
- **Command:** the full command in the editor font, never shortened (wraps instead); the
  working folder; if the command leaves the project folder or names a network address the card
  adds "This command reaches outside the project." with the warning icon. Our app does not judge
  risk beyond these facts (AP-04: no classifier as a gate).
- **Buttons:** the agent's `allow_once` option is shown as **Allow once** (primary style, pointer
  only today, §4.5); every `reject_*` option as **Reject**; **Reject…** opens a one-line field
  "Tell codex-1 why (optional)" with **Reject and send** — the note goes to the agent as the next
  prompt after the rejection (needs the host, §7). An `allow_always` option is never shown
  (SPEC-0357 behaviour 8).
- When the person refused a similar request earlier in this turn, the card says "You rejected a
  similar request in this turn." above the buttons.
- Several waiting requests are several cards, in order; the status line says "Needs approval · 2
  requests".
- After the answer the card collapses to one line: "✓ Allowed once: edit src/parser.rs" or
  "✕ Rejected: cargo test … — 'run only the unit tests'", and the transcript goes on.
- Claude Code (Terminal) approvals happen in its terminal: the card reads "⌨ Claude Code asks for
  permission in its terminal" with **Show terminal** (primary) and no Allow (we cannot answer for
  it, SPEC-0357 behaviour 15). A change proposed through the IDE link waits in the diff viewer as
  today: the card says "Claude Code proposes a change; review it in the diff viewer" with **Open
  in diff viewer**.

### S7 Sign-in needed (the agent offers methods)

```
┌ ⚿ Gemini CLI needs you to sign in ────────────────────────┐
│ Choose how. The agent opens your browser or its own       │
│ window; Ferris IDEA never sees your password or key.      │
│                                                           │
│ [Log in with Google]                                      │ primary (first method)
│   Use your personal Google account.                       │
│ [Gemini API key]                                          │
│   Use a key from your environment or the agent's config.  │
│ [Vertex AI]                                               │
│   Use a Google Cloud project.                             │
│                                              Details ▸    │ agent's reason
└───────────────────────────────────────────────────────────┘
```

- The card is the **first** thing of the session (the session has no transcript yet) and is never
  inside a scroll box of its own (finding "sign-in hard to find", AP-08).
- One sentence of call to action, then the methods as buttons, the agent's first method in the
  primary style, the others secondary. Under each, the agent's description of the method
  (`Offer.description`), as text, masked, at most one line (tooltip for the rest). Without a
  description, no line.
- The agent's reason ("sign in through the agent to open the session: …") is behind **Details**.
- Pressing a method: the card changes to "Signing in with Log in with Google… Finish it in the
  window the agent opened." with **Cancel** (stops the attempt) — status `◐ Working · signing
  in`. On failure: "Signing in with Log in with Google did not work: <reason in words>." with the
  methods again as **Try again: …**.
- Signed in but no session opens: the card is replaced by an error card (S9 shape) "Gemini CLI
  signed in but did not open a session." with **Restart session** and Details (SPEC-0348 v3.1).
- Status line `⚿ Needs sign-in · since 3 min`; switcher and banner use "needs you to sign in".

### S8 Error: model not in plan

Codex answers the prompt with an error whose message is (raw, masked) "gpt-6.2-sol is not
supported when using Codex with a ChatGPT account".

```
┌ ⚠ Codex can't use the model gpt-6.2-sol ──────────────────┐
│ Your ChatGPT account does not include this model.         │
│ Choose a model your plan includes in Codex's settings,    │
│ or have Codex use an API key instead.                     │
│                                                           │
│ The model is set in ~/.codex/config.toml (model = …).     │
│ [Open Codex settings]  [Try again]          Details ▸     │
└───────────────────────────────────────────────────────────┘
```

- **Mapping:** known error shapes are mapped to a sentence that names the agent, the model and
  the fix (`model_not_in_accessible_catalog`, "not supported when using Codex with a ChatGPT
  account", unknown model, quota with a reset time, rate limit, not signed in, endpoint not
  reachable). Unknown errors show "codex-1 stopped this turn with an error." plus the agent's
  message cleaned to its first sentence (BP-16, AP-06).
- **Open Codex settings** opens the file in the editor (a person's action, `Effect::None` on our
  side; the file is the person's own). If the file does not exist the button reads **Show where
  the model is set** and opens a tooltip-sized popover with the path and Copy path.
- **Try again** puts the failed prompt back into the composer (not sent) so the person can send it
  after changing the model; it does not resend by itself.
- **Details ▸** replaces the summary *in place* with the raw text — cleaned of ANSI, JSON
  pretty-printed, masked — in the editor font on the island background, with **Copy** and
  **Hide details**; the card is scrolled into view and following the newest entry pauses until
  the person scrolls to the bottom again (finding e, BP-18). The raw text is never shown by
  default.
- Status line `? Needs input · turn ended with an error`; the session stays usable.
- The same card shape serves the chat: "llama3.1 is not available on localhost:11434" (model
  missing) vs "Nothing answers at localhost:11434. Is Ollama running?" (server down), each with
  one action (**Open AI settings** / **Try again**) (P7).

### S9 Error: agent crashed, stderr

```
┌ ⚠ codex-1 stopped unexpectedly ───────────────────────────┐
│ The program ended with exit code 101 during the turn.     │
│ Last error in its log:                                    │
│   ERROR codex_core: failed to read config: line 30 …      │ one line, cleaned
│ [Restart session]  [Show agent log]          Details ▸    │
└───────────────────────────────────────────────────────────┘
```

- The status becomes `⚠ Failed · 10:47`; the composer is replaced by one line "This session has
  ended. Restart it to go on." with **Restart session** (starts the same configured agent in a
  new session; the old one stays readable).
- **Show agent log** opens (or focuses) the editor tab "Agent log — codex-1": read-only, ANSI
  stripped at ingest, `tracing` lines reduced to time, level and message, JSON pretty-printed on
  demand per line, masked, with a level filter (All / Warnings and errors) and Copy. It is the
  place for every stderr line of the session; the transcript never holds them (BP-17, findings d
  and e). The `⋯` menu reaches the same tab at any time.
- **Details** shows the last 20 log lines in place (cleaned, masked), with the same in-place rule
  as S8.
- An exit by Stop is not a crash: "■ Stopped by you · 10:47", no error card.

### S10 Turn done with changed files and Undo turn

```
┌ ✓ Turn 3 done · 10:52 · 2 files changed ──────────────────┐
│ ✎ src/parser.rs                      modified   +6 −2     │
│ ＋ tests/trailing_comma.rs            added     +24        │
│ [Review changes ⌘D]                  [Undo turn 3…]       │
└───────────────────────────────────────────────────────────┘
```

- One card per turn with changes, at the end of the turn; a file row opens that file's diff in the
  diff viewer; **Review changes** opens all files of the turn there.
- **Session changes** (`⋯` menu, and a small "4 files changed in this session ⌘D" link at the top
  of the composer while any exist) opens the diff viewer over all kept turns, one group per turn
  (BP-08). Files changed by shell commands are included as far as the host sees them (§10, Q5).
- **Undo turn 3…** opens an inline confirmation in the card:
  "Undo turn 3 puts back 2 files as they were before the turn: src/parser.rs, tests/
  trailing_comma.rs (it will be deleted). Commands the agent ran are not undone." with **Undo
  turn 3** and **Cancel**. On a refusal: "Can't undo turn 3: src/parser.rs changed again after
  the turn. Undo would overwrite that change." (SPEC-0357 behaviour 19). After undo the card
  reads "↶ Turn 3 undone · 2 files put back" and the next older turn's card offers Undo (newest
  first only, as the host supports today).
- Status line `○ Idle · turn ended 10:52`; composer ready ("Message codex-1…").
- Claude Code turns get the same card (from its `Stop` hook), with Undo through the host.

### S11 Several agents in parallel

Situation: codex-1 working (shown), codex-2 needs approval, codex-3 done (not seen), a Claude Code
session needs input in its terminal.

- **Header:** switcher shows the shown session; beside it the count `(2)` = sessions that need the
  person (codex-2, Claude Code). The count is a button: it opens the switcher.
- **Stripe button** of the tool window carries the same number as a small badge (new, §9);
  tooltip "AI Chat — 2 sessions need you".
- **Banner** (shown session is not one of them): "⛉ codex-2 needs your approval · 1 more" with
  **Go to F2**. At 320 px: "2 sessions need you · Go to F2". Go to shows the oldest waiting
  session; F2 again goes to the next one. The banner disappears when none waits other than the
  shown one.
- **Switcher** as in §2.4: Needs you group first, oldest wait first, each with its age.
- **Notifications** (BP-06): when the IDE window is not focused, an OS notification "codex-2
  needs your approval: run cargo test" (no Allow button in it, ever); when the IDE is focused but
  the session is not shown, only the banner and badge. "Done" is quiet by default (a dot in the
  switcher); a setting can turn on a notification for it.
- **Claude Code row:** "⌨ Claude Code · add a test — Answer in terminal". Going to it shows its
  session: the card "⌨ Claude Code is waiting for you in its terminal: <its message, masked>"
  with **Show terminal** (primary). Its status line also shows the mode it reports (S12).
- Quitting while sessions work asks as today (SPEC-0357 behaviour 22), naming each.

### S12 Mode and model choice, including "the agent offers no model choice"

The composer toolbar has, from left: **Mode**, **Model**, then **Send**.

**Mode** (agents only) is a picker, never a cycling button (AP-05):

```
┌ Mode for codex-1 ────────────────────────────────┐
│ ● Asks before changes            (Default)    ✓  │
│ ○ Read only                      (Read Only)     │
│ ⚠ Edits and commands without asking              │
│                                  (Full Access)   │
│   You will not be asked before changes.          │
└──────────────────────────────────────────────────┘
```

- Each mode shows **our normalised label** first and the agent's own name in parentheses
  (BP-11): "Asks before changes", "Read only", "Plans only", "Edits without asking",
  "Edits and commands without asking". Unknown modes show the agent's name with its description.
- Modes without questions carry the warning icon and the sentence "You will not be asked before
  changes." in the list *and* in the toolbar label ("⚠ No questions ▾"), and the accessible value
  says so (SPEC-0357 behaviour 31).
- Choosing a mode without questions asks once inline under the list: "codex-1 will change files
  and run commands without asking until you change the mode. Switch?" (**Switch** / **Cancel**).
  This is the "explicit choice" rule 12 asks for; Switch is a normal button (choosing a mode is
  not approving an action), but the agent-facing MCP tool may not choose it (§6).
- At session start the safest mode is taken as today (SPEC-0357 behaviour 30) and the transcript
  says once: "codex-1 started in Asks before changes (Default)." (replaces the note line).
- Agents that offer no modes: the Mode control is absent and the toolbar shows nothing there.

**Model:**

- Chat: a picker of the endpoint's models (fetched as today), the configured one first, a
  "local" marker for loopback endpoints, a filter field when more than 8. Choosing one changes
  the model for this chat session only; the setting in Settings stays the default for new chats.
- Agent that offers models: the same picker with the agent's list; the change is a transcript
  line "Model changed to gpt-5 (by you)".
- **Agent that offers no model choice** (codex-acp today): the toolbar shows "◈ Model: set by
  Codex ⓘ" as a button that opens an explanation popover:

```
┌ Model for codex-1 ───────────────────────────────┐
│ Codex does not offer a model choice to Ferris    │
│ IDEA. It uses the model from its own settings:   │
│   ~/.codex/config.toml   (model = "…")           │
│ The model it reported last: gpt-5.               │  only when reported
│ [Open Codex settings]   [Copy path]              │
│ A change there applies to the next session.      │
└──────────────────────────────────────────────────┘
```

  For agents we do not know, the text reads "<agent> does not offer a model choice here; it uses
  the model from its own settings." without a path (finding c).
- **Claude Code (Terminal):** mode and model are chosen in the **start card** before the terminal
  opens:

```
┌ ⌨ Start Claude Code in a terminal ────────────────────────┐
│ Claude Code runs in a terminal tab of this project and    │
│ uses your own Claude Code sign-in.                        │
│ Mode   [Asks before changes (Manual) ▾]                   │
│ Model  [Claude Code's default          ]                  │
│                               [Start in terminal]         │
└───────────────────────────────────────────────────────────┘
```

  Only Manual, Accept edits ("Edits without asking", warning marker) and Plan are offered (as
  today). After start the toolbar shows the **reported** mode, read-only, with the tooltip
  "Change the mode in Claude Code's terminal (Shift+Tab)"; before the first event "asked for:
  Manual, not confirmed yet"; a mismatch is shown in the warning style with both modes
  (SPEC-0357 behaviour 17, finally drawn). The composer field is replaced by one line "Type in
  Claude Code's terminal" with **Show terminal**.

### S13 Narrow, 320 px

Covered in §2.3; additionally:

- Cards keep their full text and wrap; button rows wrap to two lines right-aligned; the primary
  button is always last in reading order and first in the wrapped row's right edge.
- Diff previews in cards keep line numbers, wrap no code (scroll sideways with fade), max 8
  preview lines.
- The switcher popup takes the window's width minus 8 px and drops the age column into the
  row's second line.
- Toolbar short labels: "Asks first", "No questions", "Read only", model name only, "Codex ⓘ".
  The full label is the tooltip and the accessible name.
- Minimum supported width: 280 px (the tool window's own minimum); below 320 px the title of
  the shown session in the switcher may shrink to the agent id.

### S14 Keyboard focus visible

- Every focusable element draws the IDE's focus ring: 2 px in the accent colour, 2 px outside the
  element's frame, round to its radius. Focused rows in lists and the switcher additionally get the
  selection background.
- Cards in the transcript are focusable as a whole (for reading); the ring goes round the card.
- Pointer-only buttons (Allow once, sign-in methods, Add) show the ring too when focused under
  the proposal of §4.5; under the current rule they are skipped by Tab, and the card's focus ring
  and its accessible description say "Only you can allow this, with the pointer".
- Focus moves only on the person's key or click, never on an agent event (S5).

### S15 Light and dark

- Colours come from the theme tokens of `Ferris IDEA Dark` / `Ferris IDEA Light` (ADR-0018);
  no colour is defined in the window itself. Roles used: panel background, island background
  (cards, code, diff, log), border, foreground, muted foreground, accent (primary button,
  focus, selection), warning, error, success, diff added/removed backgrounds.
- Cards: island background with a 1 px border; a waiting card adds a 3 px left bar in the accent
  colour (not the warning colour: waiting is not wrong). Error cards use the warning/error icon
  and a 3 px bar in that colour; their text stays in the normal foreground for contrast.
- Every state is told by icon shape *and* word; colour only supports (S1–S12 work in greyscale,
  P3 task 1).
- The UI designer renders each state image in both themes (§Images).

---

## 4. Keyboard paths

All shortcuts are IDE actions with keymap entries, rebindable (BP-22). The keys proposed here
are defaults for the macOS keymap; the Windows/Linux defaults use Ctrl for ⌘. **Every proposed
default must be checked against the ported keymaps before it is taken** (COMMUNITY R12); the
ones below were chosen to mirror the meaning the same key already has elsewhere in the IDE.

### 4.1 Actions and default keys

| Action (id) | Default | Where it works | Meaning mirrored |
|---|---|---|---|
| Show AI Chat (`FerrisIDEA.AiChat`) | as today | everywhere | tool-window toggle |
| Focus editor / back | Esc (see §4.3) | in the window | tool windows |
| Hide window | ⇧Esc | in the window | tool windows |
| New chat (`FerrisIDEA.AiNewChat`) | ⌘N | in the window | "New…" in a tool window |
| New agent session… (`FerrisIDEA.AiNewSession`) | ⌘⇧N in the window; unbound globally | in the window | |
| Switch session… (`FerrisIDEA.AiSwitchSession`) | ⌥↓ on the switcher; ⌘E-style popup via Find Action | header | combo box |
| Previous / next session | ⌘⇧[ / ⌘⇧] | in the window | previous/next tab |
| Go to next session that needs you (`FerrisIDEA.AiNextNeedsYou`) | F2 / ⇧F2 in the window; unbound globally (proposal: offer one in Settings) | in the window | next highlighted problem |
| Stop (`FerrisIDEA.AiStop`) | ⌘F2 | in the window | Stop in Run |
| Send | ↩ in the field | composer | as today |
| New line | ⇧↩ | composer | as today |
| Previous prompt into the field | ↑ in an empty field | composer | console history |
| Mode picker / Model picker | ⌥↓ when the control is focused | composer toolbar | combo box |
| Context `+` | ⌘/ in the field (proposal; check) ; `@` types a file | composer | |
| Show diff of the focused card or file row | ⌘D | transcript | Show Diff |
| Undo turn… (focused turn card) | ⌘⌥Z | transcript | Rollback |
| Expand / collapse focused entry, Details | → / ← , or ↩ on the toggle | transcript | tree |
| Move between entries | ↑ / ↓ when the transcript has focus; Home / End | transcript | list |
| Jump to newest | ⌘End | transcript | end of document |
| Show agent log | unbound; `⋯` menu | | |
| Show terminal (Claude Code) | ↩ on the card's Show terminal; unbound action | | |

### 4.2 Focus order (Tab / ⇧Tab)

1. Switcher → needs-you count → `+` → `⋯` (header, left to right).
2. Banner's **Go to** (when shown).
3. Transcript (one stop; inside, ↑/↓ move between entries, Tab inside a focused entry reaches its
   buttons: Details, Copy, Open in diff viewer, Reject…, Reject; then Tab leaves the entry).
4. "Newest ↓" (when shown).
5. Stop (status line).
6. Composer: chips (each chip a stop; ⌫ removes, Space toggles the offered chip) → `+` → field →
   Mode → Model → Send.

⇧Tab reverses. The field is the default focus when the window is shown by its action.

### 4.3 The one Escape rule (same for every session kind)

Escape does the first of these that applies, from the innermost:

1. closes an open popup (switcher, picker, `+`, `⋯`, explanation popover) and returns focus to
   its control;
2. cancels an inline sub-step (Reject… note field, Undo confirmation, Details opened from the
   keyboard) and returns focus to the button that opened it;
3. in the field: stops a streaming chat answer (as today); in an empty field with chips, removes
   the last chip (as today);
4. otherwise returns focus to the editor, **without hiding the window** (IntelliJ tool-window
   behaviour). ⇧Esc hides.

Escape **never stops an agent** (an agent turn can be expensive to lose; Stop is ⌘F2 or the
button). This removes today's difference between the tabs (AP-12, P2 task 2).

### 4.4 Reaching every needs-you control

- From anywhere in the window: **F2** shows the oldest waiting session and puts focus on its
  waiting card (or the field for a question). Repeated F2 goes to the next. From the editor the
  same with the global binding if the person sets one, or with Show AI Chat then F2.
- On the card: Tab reaches Details, Open in diff viewer, Reject…, Reject (and, under §4.5, Allow
  once / sign-in methods).
- Question: the field is reached by F2 directly; Enter answers.
- Claude Code: Enter on **Show terminal** brings its terminal tab to the front with focus in it.
- Screen readers: F2 announces "codex-2, needs approval: wants to run a command, cargo test".

### 4.5 Allow and Sign in: keep pointer-only, or a safe keyboard path?

**Today:** Allow, the sign-in methods and Add carry `Effect::Trust` and can be pressed only with
the pointer, so neither the UI driver nor an agent operating the window can press them
(SPEC-0357 behaviours 9, 28). The cost: P5 (keyboard-only, screen reader) cannot approve at all.
That excludes a group of people from the agent feature, which ADR-0009's accessibility promise
and COMMUNITY R12/R13 do not accept long-term.

**What the rule protects against:** the in-process UI driver and MCP clients pressing person
actions. It does not (and cannot) protect against OS-level input: a real pointer click from an
OS automation tool already counts as the person today. A real key press from the OS keyboard is
the same class of input as a real pointer click.

**Proposal (needs the Project Owner's decision, since it changes SPEC-0357 behaviour 28):**
a keyboard path that is *at least as safe* as the pointer path.

1. Trust buttons become Tab stops and accept **Space** only (never Enter, so a person typing a
   message and pressing Enter cannot approve; never a default button; no global shortcut).
2. The press counts only when the key event comes from the platform keyboard. Key events made
   by the UI driver are tagged as synthetic and refused for any element with `Effect::Trust`,
   exactly like its clicks (needs a uidriver change, §9).
3. **Arming:** a Trust button ignores key presses for 1 s after its card appeared or after focus
   arrived on it, and ignores key repeat; the focus never lands on it by itself (F2 lands on the
   card, not on Allow).
4. **Two steps:** Space on Allow once turns the button into "Press Space again to allow"
   (2 s window, Escape cancels); the accessible name changes accordingly. The pointer path stays
   one click.
5. Assistive technology "press" actions (VoiceOver activate) go through the same check as a
   keyboard press: allowed only when the action request arrives from the OS accessibility layer,
   not from the UI driver. Whether accesskit lets us tell these apart must be verified first; if
   not, assistive-technology press stays refused and only the keyboard path is added.

**If the owner declines:** keep pointer-only, but make it visible: the card's accessible
description and a tooltip on Allow say "Only you can allow this, with the pointer"; F2 still
brings the card into view and announces it; the keyboard user can always Reject or Stop. Add
(writing the configuration) stays pointer-only in either case: it is rare, happens in a dialog,
and a keyboard path buys little.

---

## 5. Accessibility

### 5.1 Roles and names (semantic tree, ADR-0027)

| Element | Role | Accessible name / value |
|---|---|---|
| Session switcher | `ComboBox` (expanded state) | "Session: codex-1, fix the parser, Working for 1 minute" |
| Needs-you count | `Button` | "2 sessions need you; show them" |
| Switcher popup | `ListBox` with group headings (`Group` + `Heading`) | rows `ListBoxOption`: "gemini-2, Gemini CLI, needs sign-in, waiting 3 minutes" |
| `+`, `⋯` | `Button` + `MenuListPopup` / `MenuItem` | "New session", "More for this session" |
| Banner | `Status` (polite) inside a `Region` named "Sessions that need you" | "codex-2 needs your approval, and 1 more" |
| Transcript | `Feed` | "Conversation with codex-1" |
| Message | `Article` | "You, 10:41" / "codex-1" / "Assistant, llama3.1" |
| Tool row | `Group` with `DisclosureTriangle` | "Ran command cargo test, done" |
| Thought | `Group` with `DisclosureTriangle` | "Thought for 6 seconds, collapsed" |
| Approval / question / sign-in / error / turn card | `Group` named by its heading; heading `Heading` level 3 | "codex-1 wants to run a command" |
| Diff preview | `Code` with line items "added line 42: …", "removed line 42: …" | +/− spoken as "added"/"removed" |
| Status line | `Status` | "Working, 1 minute 12 seconds, running cargo test" |
| Mode / Model | `ComboBox` / `Button` | value "Edits and commands without asking — no questions" |
| Composer field | `MultilineTextInput` | "Message to codex-1" (not "editor") |

Test ids: the existing `ai-*` ids are kept where the control survives (`ai-question`, `ai-send`,
`ai-stop`, `ai-error`, `ai-code-<action>-<n>`, …); agent controls move to `ai-` ids with the
session id (`ai-card-<request>`, `ai-allow-<request>`, `ai-reject-<request>`,
`ai-sign-in-<i>`, `ai-turn-<n>`, `ai-undo-<n>`, `ai-details-<seq>`, `ai-session-switcher`,
`ai-session-<id>`, `ai-needs-banner`, `ai-mode`, `ai-model`); a mapping table goes into the spec
so `agents_window.rs` tests move cheaply.

### 5.2 Live announcements (each once, never per token)

| Event | Announced (polite unless noted) |
|---|---|
| Chat answer complete | "Answer complete, N lines, K code blocks" |
| Agent turn ended | "codex-1 finished turn 3, 2 files changed" |
| A session starts needing the person | "codex-2 needs your approval" (assertive only when the shown session is the one waiting and focus is in the window) |
| Error card appears | "codex-1: can't use the model gpt-6.2-sol" |
| Mode changed to one without questions | "codex-1 now changes files without asking" (assertive) |
| Stall | "codex-1: no news for 1 minute" (once per stall) |

GPUI has no live regions today; announcements need a small new piece (§9.3).

### 5.3 Contrast and not-colour-only

- Text ≥ 4.5:1 against its background in both themes, including muted text on the island
  background and text in diff rows on the added/removed tints; icons, card bars and focus rings
  ≥ 3:1 (WCAG 1.4.11). The UI designer checks each image with the figures of SPEC-0060.
- Warning and error cards keep body text in the normal foreground; only icon and bar take the
  colour.
- Status = icon shape + word (+ colour). Diff = `+`/`−` signs and line numbers (+ tint).
  Offered vs included chip = dashed vs solid border and ✓ (+ tint). Unread = dot + "not seen"
  in the accessible name.
- Reduced motion: the working icon is static; streaming text appears without fade.

---

## 6. Security behaviours (rule 12)

1. **No standing approvals.** Only "Allow once" and "Reject" exist. `allow_always` options are
   never shown, never selectable over MCP, and there is no setting for them in this entry. If the
   owner ever allows a session-scoped grant, it is opt-in in Settings with a visible, revocable
   list (BP-07) — not part of Atlas.
2. **Approving and signing in are the person's.** Allow once, sign-in methods and Add carry
   `Effect::Trust`; the UI driver and agents cannot press them; nothing is answered on a timer or
   by default; notifications never carry an Allow. §4.5 proposes a keyboard path that keeps this
   property; without the owner's decision it stays pointer-only.
3. **Safe start mode.** Every hosted session starts in the agent's safest mode (SPEC-0357
   behaviour 30) and says so once. Claude Code (Terminal) is offered only with Manual, Accept
   edits and Plan.
4. **Mode without questions only as an explicit choice.** Reachable only through the Mode picker,
   with a confirmation sentence that says what it means; marked with icon and words wherever the
   mode is shown; announced; written into the transcript. The MCP tool `agent_host_configure`
   refuses to choose a mode without questions (new restriction, §7) so an agent cannot widen its
   own rights.
5. **Agent text is untrusted.** Every text from an agent (messages, thoughts, tool titles,
   command lines, reasons, sign-in descriptions, log lines, error messages) is drawn as plain
   text, never as Markdown links or markup, with secrets masked (SPEC-0313 behaviour 6). A web
   address in agent text is not clickable. Model answers in the chat keep the existing
   link-confirmation ("Open this address in the browser?").
6. **Secrets are never shown.** The chat's key is shown only masked in Settings (SPEC-0138 v7);
   the tooltip of the model shows the endpoint, never the key; Details and the agent log are
   masked; Copy copies the masked text. Opening an agent's own settings file is a person's
   action that shows the person's own file — Atlas does not read or parse it.
7. **Nothing is sent unasked.** The open file is only offered (dashed chip) until clicked
   (SPEC-0138 behaviour 9). A queued message (S4) is visible and removable before it goes.
8. **The command is shown as it will run.** Approval cards show the whole command and folder,
   never shortened; a request to delete is marked; reaching outside the project is said in words.
   No classifier decides for the person (AP-04).
9. **Undo is honest.** It names the files it restores, what it cannot restore, and refuses
   rather than overwrite later changes (SPEC-0357 behaviour 19).
10. **Configuration changes are explicit.** Add writes `agent-host.toml` only on the person's
    click (0600 as today); no MCP tool adds an agent.

---

## 7. MCP tools needed (ADR-0008)

Every control in Atlas maps to a tool or a stated existing one. Person-only actions are listed so
their absence is deliberate.

| Control / behaviour | Tool | Status | Right |
|---|---|---|---|
| Session list, states, ages, needs-you count, shown session, banner, expanded entries | **`ai_sessions`** (new): all sessions — chat, hosted, Claude Code, earlier — with id, kind, title (masked), state word, `state_since`, `needs_you`, unread, plus the window's view state (shown session, banner text, open popups, expanded entry ids) | new | none (read) |
| Show a session (switcher, F2, Go to) | **`ai_sessions`** action `show` (view state only, no effect on agents) | new | none |
| New chat | `ai_sessions` action `new_chat` (creates an empty chat; sending stays person-only, SPEC-0138 behaviour 6) | new | none |
| Start a configured agent (`+` menu) | `agent_host_start` | exists | `agents` |
| Start Claude Code (Terminal) with mode and model | `agent_host_start` with `kind: "claude_code_terminal"`, `mode` (Manual, Accept edits, Plan only), `model` | extend (closes CURRENT_STATE §5 gap) | `agents` |
| Continue an earlier Claude Code session | `agent_host_start` with `resume: <session id>` | extend (gap) | `agents` |
| Stop (status line, ⌘F2) for hosted and Claude Code | `agent_host_stop` accepting terminal session ids | extend (gap) | `agents` |
| Send / answer a question | `agent_host_prompt` | exists | `agents` |
| Queue while working | `agent_host_prompt` with `queue: true`; `ai_sessions` lists the queue | extend (host change) | `agents` |
| Read transcript entries | `agent_host_read` with `channel: "conversation" | "log"` | extend (BP-17) | `agents` |
| Agent log (cleaned, masked, level filter) | `agent_host_read` `channel: "log"`, `min_level` | extend | `agents` |
| Reject / Reject with note | `agent_host_respond` with `reject_*` and optional `note` | extend | `agents` |
| Allow once | — | person only (`Trust`); `agent_host_respond` keeps refusing approving options | — |
| Sign-in methods, Add | — | person only (`Trust`) | — |
| Mode picker | `agent_host_configure`; **refuses modes without questions** (new restriction) | change | `agents` |
| Model picker (agent) | `agent_host_configure` | exists | `agents` |
| "Model: set by <agent>" explanation | `agent_host_list` adds `model_source` ("agent offers list" / "agent's own settings") and `model_settings_hint` (path text) | extend | none |
| Model picker (chat session) | `ai_assistant` reports per chat session the model and available models; choosing stays in the window (`ui_act` covers it). Rationale: SPEC-0138 behaviour 6 keeps agents out of the chat's configuration | statement | — |
| Error card class and action | `agent_host_list` / `ai_assistant` add `error_kind` (`model_not_in_plan`, `not_signed_in`, `quota`, `rate_limit`, `unreachable`, `crashed`, `unknown`) and `error_action` | extend | none |
| Turn cards, Review changes, Undo turn N | `agent_host_changes` for hosted **and** Claude Code sessions, `turn` parameter | extend (gap for Claude Code) | `agents` for undo |
| Open in diff viewer (approval preview, turn) | `agent_host_changes` gives the diff; opening the viewer is `ui_command` of the IDE action | statement | — |
| Show terminal | `tool_windows` / existing terminal tools bring the tab forward | statement | — |
| Notifications (needs you / done) settings | **`ai_notifications`** (new, read) or a section in `ai_assistant` | new | none |
| Rename / close session | `ai_sessions` actions `rename`, `close` (close of a working agent = stop, with the `agents` right) | new | `agents` for close |
| Find agents dialog | `agent_host_detect` | exists | none |

Every new or extended tool declares its rows in `TOOL_EFFECTS` in its own module (rule 13).

---

## 8. How each hand-test 220 finding is solved

| Finding | Root cause (CURRENT_STATE §4) | Atlas answer |
|---|---|---|
| **Overall:** window confusing; Agents tab mixes configured, found, running, finished; card, mode, input in one column | Four lists in one column; two tabs; Stop twice; reason three times | No tabs: one conversation component for chat and agents. Sessions only in the switcher, grouped by state, needs-you first. Configured agents in `+`; found programs in a dialog. One Stop (status line). Reason once (card). One input (composer). |
| **(e)** Details only changes the label | Raw text appended under the summary; not scrolled into view; follow-newest moves it away; many near-identical stderr entries | Details *replaces* the summary in place, scrolls the card into view and pauses following; stderr is not in the transcript at all but in one agent-log tab. Window test: the opened text's bounds lie inside the visible transcript and its text differs from the summary. |
| **(d)** stderr raw with ANSI and JSON | No stripping at ingest; each line an entry | ANSI/OSC stripped at ingest (shared helper); `tracing` lines reduced to level and message; log in its own tab with level filter; only one cleaned ERROR line lifted into a crash or error card. |
| **(c)** No model choice when the adapter lists none, no explanation | Model control drawn only for a non-empty list | Model control always present for agents: a picker when offered, else "Model: set by Codex ⓘ" with the path and Open settings; error mapping names the model and the fix (S8). |
| **(f)** Fragment "30 column 25" overlaps "Mode: Default" | 240 px block clips without bar or gap, right above the Mode row | No clipping boxes: cards grow with their content and have at most three lines of reason plus Details; the Mode control is in the composer toolbar, far from any card. Window test: no card's bounds intersect the composer's. |
| **Sign-in buttons hard to find** | Buttons after a long reason in a scroll box, neutral style, pointer-only without a word | Sign-in card is the session's first content: one sentence, methods as buttons with the first primary, a line of description each, reason behind Details; the pointer-only rule is said in the tooltip; §4.5 proposes a keyboard path. |
| **Card stays on "Working"** (Claude Code) | Background events after Stop (fixed in v3.1); non-permission notifications flip Idle to Needs input; state polled by the view | Status line and switcher show the age ("turn ended 10:52"), so a stale state is visible; non-permission notifications become a transcript line, not a state; the registry is polled by the workbench, not the view (needed because Atlas has no "Agents tab" that could do the polling). |
| **Codex started in Full Access** (fixed) | — | Kept: safest mode at start, said once in the transcript; modes without questions marked everywhere and only by the person's explicit choice. |
| Escape differs between tabs (P2 task 2) | Chat hides, Agents does nothing | One Escape rule (§4.3). |
| Mode/model cycling (Full Access → Read Only → Default) | Buttons step to the next value | Pickers with all values (S12). |

---

## 9. GPUI feasibility

### 9.1 Reused building blocks (CURRENT_STATE §3)

| Atlas part | Building block |
|---|---|
| Header, title, header buttons | `metrics::panel_header`, `panel_title`, `header_button` |
| Switcher popup, `+`, `⋯`, Mode and Model pickers, model explanation | `gpui::deferred(gpui::anchored()…)` + `metrics::menu_frame` / `menu_item`; placement `popup_place::*`; keyboard nav `list_nav.rs` |
| Primary buttons (Allow once, first sign-in method, Set up chat…, Show terminal) | `metrics::button(id, label, true)` |
| Tooltips everywhere (status words, short labels, pointer-only note) | `Tipped` (`.tip`, `.tip_text`, `.tip_with`) |
| Transcript Markdown and code blocks, Apply preview | `ai_markdown`, `AiChatView::blocks/flow/code_block` |
| Diff preview in cards | `diff_lines()` |
| Diff viewer for approvals and turns | `diff_view.rs` (already used for Claude Code's link proposals) |
| Visible scroll bar in the transcript and log | `scroll_bar::vertical` |
| Scroll into view for Details, pause following | `ScrollHandle` + `scroll_to_item` |
| Field, chips, offered chip | `EditorView::field`, `metrics::field_frame`, the chat's chip code |
| Focus, keys, handled-key declaration | focus handles, `capture_key_down`, `key_context`, `Semantics::handles_keys` |
| Semantics, `Effect::Trust` | `semantics.rs`, `uidriver/src/tree.rs` |
| State and data | `agent_host` snapshots (`state_since`, turns, mode/model descriptions, `Offer.description`), `terminal_agents` registry, all kept turns' changes |

### 9.2 Variable-height transcript

`uniform_list` needs fixed heights; the vendored GPUI has `elements/list.rs` (`list` +
`ListState`, variable heights with `splice`/`reset`). Moving the transcript to it gives BP-24
(cost independent of length) and `scroll_to` for Details. Needs a spike: streaming Markdown
re-measures the last item on every chunk; text-measurement caching issue noted in CURRENT_STATE
§4.4 must be checked in this list too.

### 9.3 New pieces

1. **Session model** in the workbench: one list of sessions (chat sessions, hosted agents,
   Claude Code sessions, earlier sessions) with a shown-session pointer; chat sessions become
   objects (today one conversation per window). Moves Claude Code polling from the view to the
   workbench (finding "card stays Working").
2. **One conversation component** that renders both chat messages and agent entries (tool rows,
   thoughts, plan, cards). The two current views (`ai_chat_view.rs`, `agents_view/*`) are folded
   into it; the agent's entry mapping replaces protocol kind labels.
3. **Status icons**: eight own SVG icons (§9.4) and a ComboBox-style header control.
4. **Stripe-button badge** with a number: not present in `tool_windows.rs` today; new in `ui`.
5. **Live announcements**: GPUI and our semantics have no live-region property; needs an
   accesskit `Live` attribute in the semantic builder and a small "announce" queue per window.
6. **Agent log editor tab**: a read-only buffer fed from the host's stderr ring, cleaned at
   ingest (`strip_ansi` moved from `build_errors.rs` to a shared helper, plus OSC).
7. **Error mapping** table for known agent and endpoint errors.
8. **Find agents dialog** (small modal with Add buttons).
9. **Synthetic-key tag** in the UI driver and a Trust check for key presses (only if §4.5 is
   accepted).
10. **Queue** for prompts while working (host + view).

### 9.4 Icons

Own 16 px SVGs, 1.5 px stroke, round caps, in the New UI stroke style, using `currentColor` so
both themes work: working (half-filled circle), needs approval (shield + bar), needs input
(speech shape + "?"), needs sign-in (key), failed (triangle + "!"), done (circle + check), idle
(hollow circle), stopped (square), terminal session (rectangle with a prompt chevron), thought
(diamond), read (page lines), search (lens), edit (pencil), run (triangle), fetch (arrow into a
tray), delete (bin). No icon is taken from another product.

---

## 10. Risks and open questions

**Risks**

1. **Hidden parallel work.** A switcher shows one session at a time; Priya (P3) may want to see
   two at once. Mitigation: banner, badge, F2, notifications; "Open in editor tab" (`⋯`) can
   show a session as an editor tab beside another (same component) — feasibility to check.
2. **Bigger refactor than it looks.** Folding two views into one component and making chat
   sessions objects touches `ai_chat_view.rs` (2504 lines) and the agents view (≈2600 lines). The
   PR size rule (rule 14) needs a split: (a) session model + switcher with the old views inside,
   (b) shared conversation component, (c) cards, (d) log tab, (e) error mapping.
3. **Claude Code sessions feel thin.** Its conversation lives in its terminal; the window shows
   prompts, notifications, turn ends and changes. Atlas keeps it honest ("Type in Claude Code's
   terminal") rather than pretending (AP-17), but it is a second kind of session in one list.
4. **Decision in one place vs diff viewer convenience.** Long diffs are reviewed in the diff
   viewer, but Allow is only on the card. A person might expect to decide there.
5. **Escape no longer hides the window.** P2's muscle memory from v1.5 (Esc hides) changes to the
   IDE's standard (Esc → editor, ⇧Esc hides). Matches the reference but is a visible change.
6. **Keymap clashes** for ⌘N, ⌘⇧[ ], F2, ⌘D, ⌘⌥Z inside the window's key context must be checked
   against the ported keymaps and the editor's context precedence.

**Open questions (for the Project Owner unless noted)**

- **Q1** Keyboard path for Allow once and sign-in methods (§4.5): accept the safe keyboard path,
  or keep pointer-only with the explanation?
- **Q2** Queue while working (S4): build the host-side queue, or keep Send disabled while an agent
  works?
- **Q3** Is a freshly opened hosted session that waits for its first prompt "needs you"? Today it
  counts; Atlas proposes "Idle · ready" so the badge means "something waits on you".
- **Q4** Notification default for "needs you" while the IDE is unfocused: on (Atlas proposal) or
  off?
- **Q5** Shell-made edits in the changes view (BP-08): include files changed by agent commands
  (VCS status between turn start and end) in turn cards? Undo for them is riskier.
- **Q6** Undo of older turns (BP-09): newest-first chain only (as the host does), or per-turn
  restore with a list of conflicts?
- **Q7** Chat history persistence: chat sessions survive a restart (as Claude Code sessions do)?
  Where, and with what masking?
- **Q8** (designer/spec) Does accesskit let us tell an OS accessibility press from a UI-driver
  action? Decides point 5 of §4.5.
- **Q9** (spec) New IMP entries this entry would need: one conversation component instead of the
  reference's split surfaces; agent log tab; reject with note; mode-without-questions confirm;
  model-source explanation; needs-you banner and badge.

---

## Images

Rendered from the clickable prototype [`prototype/index.html`](prototype/index.html) (one
self-contained file, no network) with headless Chrome at 1280 × 800, device scale 2, tool window
400 px unless the name says otherwise. Every state can be opened directly as
`prototype/index.html#s=<state>&t=light|dark&w=<px>` (for example `#s=6a&t=light&w=320`); the bar
above the IDE frame is part of the prototype, not of the product. These are design mock-ups, not
screenshots of the application.

**S1 — nothing configured: one card per path, one next step each; switcher disabled, no composer.**

*Rendering `images/01-first-run.png` (local, not in git; regenerate from the prototype): S1*

**S1 variant — chat configured but switched off; no agent found, configuration link only.**

*Rendering `images/01b-chat-switched-off.png` (local, not in git; regenerate from the prototype): S1 variant*

**S2 — empty chat with a local model; the open file is offered (dashed chip), not sent.**

*Rendering `images/02-chat-empty.png` (local, not in git; regenerate from the prototype): S2*

**S2 — `+` menu without agents: disabled "No agents set up" and the Find item.**

*Rendering `images/02b-new-session-menu-chat-only.png` (local, not in git; regenerate from the prototype): S2*

**S3 — answer streaming; the unfinished code block says "writing…", Stop in the status line.**

*Rendering `images/03-chat-streaming-code.png` (local, not in git; regenerate from the prototype): S3*

**S4 — collapsed thought, tool rows by kind, plan, status line with the only Stop, queued message chip.**

*Rendering `images/04-agent-working.png` (local, not in git; regenerate from the prototype): S4*

**S4 variant — "no news for 1 min" in the warning style in the status line.**

*Rendering `images/04b-agent-stalled.png` (local, not in git; regenerate from the prototype): S4 variant*

**S5 — question card clamped to three lines with Details; composer accented, focus not moved.**

*Rendering `images/05-agent-question.png` (local, not in git; regenerate from the prototype): S5*

**S6 — edit request with diff preview, Open in diff viewer, scope sentence; Allow once is pointer-only.**

*Rendering `images/06a-approval-edit.png` (local, not in git; regenerate from the prototype): S6*

**S6 — command shown in full with its folder; Allow once runs it one time, as written.**

*Rendering `images/06b-approval-command.png` (local, not in git; regenerate from the prototype): S6*

**S6 — Reject… opens a one-line note that goes to the agent with the rejection.**

*Rendering `images/06c-reject-with-note.png` (local, not in git; regenerate from the prototype): S6*

**S6 — the proposal in the IDE diff viewer, read-only, "decide in AI Chat", Back to the request.**

*Rendering `images/06d-diff-viewer-proposal.png` (local, not in git; regenerate from the prototype): S6*

**S7 — sign-in card as the session's first content: first method primary, one line of description each, reason behind Details.**

*Rendering `images/07a-sign-in.png` (local, not in git; regenerate from the prototype): S7*

**S7 — waiting for the agent's browser window, with Cancel.**

*Rendering `images/07b-signing-in.png` (local, not in git; regenerate from the prototype): S7*

**S8 — "Codex can't use the model gpt-6.2-sol": cause, fix, where the model is set; raw text hidden.**

*Rendering `images/08a-error-model-not-in-plan.png` (local, not in git; regenerate from the prototype): S8*

**S8 — Details replaces the summary in place with the masked raw message and Copy.**

*Rendering `images/08b-error-details-open.png` (local, not in git; regenerate from the prototype): S8*

**S9 — crash card with one cleaned log line; composer replaced by Restart session.**

*Rendering `images/09a-agent-crashed.png` (local, not in git; regenerate from the prototype): S9*

**S9 — stderr in the "Agent log — codex-1" editor tab: levels, filter, masked, ANSI removed.**

*Rendering `images/09b-agent-log-tab.png` (local, not in git; regenerate from the prototype): S9*

**S10 — turn card with changed files, Review changes and Undo turn; session changes link above the field.**

*Rendering `images/10a-turn-done.png` (local, not in git; regenerate from the prototype): S10*

**S10 — inline undo confirmation naming the files and what is not undone.**

*Rendering `images/10b-undo-confirm.png` (local, not in git; regenerate from the prototype): S10*

**S11 — four sessions: count 2 in the header, stripe badge, banner "codex-2 needs your approval · 1 more".**

*Rendering `images/11a-parallel-banner.png` (local, not in git; regenerate from the prototype): S11*

**S11 — switcher grouped Needs you / Running / Chats and idle / Earlier, with status word, age and unseen dot.**

*Rendering `images/11b-session-switcher.png` (local, not in git; regenerate from the prototype): S11*

**S11 — Claude Code terminal session: card with Show terminal; composer says to type in its terminal.**

*Rendering `images/11c-claude-code-needs-input.png` (local, not in git; regenerate from the prototype): S11*

**S12 — mode list: our label, the agent's name in parentheses, "no questions" mode marked.**

*Rendering `images/12a-mode-picker.png` (local, not in git; regenerate from the prototype): S12*

**S12 — a mode without questions needs an explicit Switch.**

*Rendering `images/12b-mode-confirm.png` (local, not in git; regenerate from the prototype): S12*

**S12 — "Model: set by Codex": where the model lives, last reported model, Open Codex settings.**

*Rendering `images/12c-model-set-by-agent.png` (local, not in git; regenerate from the prototype): S12*

**S12 — Claude Code start card: mode and model before the terminal opens.**

*Rendering `images/12d-claude-code-start.png` (local, not in git; regenerate from the prototype): S12*

**S12 — chat model picker for this chat only, local endpoint marked.**

*Rendering `images/12e-chat-model-picker.png` (local, not in git; regenerate from the prototype): S12*

**S13 — 320 px: title hidden, banner names the count, short toolbar labels, step text in the tooltip.**

*Rendering `images/13a-narrow-320-working.png` (local, not in git; regenerate from the prototype): S13*

**S13 — 320 px approval card: full text, 8 preview lines, buttons wrap only when they do not fit.**

*Rendering `images/13b-narrow-320-approval.png` (local, not in git; regenerate from the prototype): S13*

**S14 — focus rings on the switcher, the waiting card and Mode; Allow once is skipped by Tab (pointer-only).**

*Rendering `images/14-focus-visible.png` (local, not in git; regenerate from the prototype): S14*

**S15 — edit approval in Ferris IDEA Light (dark pair: 06a).**

*Rendering `images/15a-light-approval.png` (local, not in git; regenerate from the prototype): S15*

**S15 — switcher popup in light (dark pair: 11b).**

*Rendering `images/15b-light-parallel.png` (local, not in git; regenerate from the prototype): S15*

**S15 / BP-02 — switcher in greyscale: shapes and words alone carry the state.**

*Rendering `images/15c-greyscale-switcher.png` (local, not in git; regenerate from the prototype): S15 / BP-02*
