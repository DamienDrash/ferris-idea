# Ledger — a design entry for the AI Chat tool window

- **Entry:** Ledger (deliberately radical) · **Date:** 2026-12-01 · **Status:** design proposal, not a
  specification
- **Inputs:** [CURRENT_STATE.md](../../../../research/ai-chat/CURRENT_STATE.md) (cited as CS §n),
  [PERSONAS.md](../../../../research/ai-chat/PERSONAS.md) (P1–P8),
  [PATTERNS.md](../../../../research/ai-chat/PATTERNS.md) (BP-nn, AP-nn),
  [COMMUNITY.md](../../../../research/ai-chat/COMMUNITY.md) (T1–T13), ADR-0008, ADR-0009,
  `docs/design/APPLICATION_UI.md`, SPEC-0138 v7, SPEC-0357 v4
- **Clean room:** every layout, word and icon here is our own. No other product's screen was used
  as a template; patterns are taken from the research catalogue as ideas, not as looks.
- **Wording convention:** text in "double quotes" is the exact UI wording proposed. `test-id` names
  are given where an existing one is kept (CS §3.5) or a new one is needed.

---

## 1 Core idea and why

### 1.1 The idea in four sentences

1. **One ledger, no tabs.** Chat and agents stop being two places. Every conversation, with a chat
   model or with an agent, is a *thread*, and every thread is drawn as a ledger: a column of
   *turn records*. Each record is collapsible and always has the same four parts in the same
   order — **Asked** (what you asked for) → **Did** (what the model or agent did) → **Changed**
   (which files changed, with Review and Undo) → **Decided** (what you allowed, refused or chose).
   A plain chat answer is a record with only Asked and an answer; an agent turn fills all four.
2. **One decision tray for everything that waits on you.** Every pending decision of every thread —
   an approval, a question, a sign-in, a problem that blocks an agent, a Claude Code session
   waiting in its terminal — goes into one tray docked at the bottom of the window, just above the
   composer, in arrival order. You never have to hunt through agent cards to find what blocks
   work: if something needs you, it is in the tray, and only there.
3. **Changes are reviewed where code lives.** A record's Changed part says what changed; the
   review happens in the editor, with per-turn gutter marks next to the VCS marks and a slim review
   bar at the top of the editor. The tool window stays a summary, not a second diff viewer.
4. **When nothing needs you, the window can step aside.** The person can fold the window into a
   *slim timeline* 44 px wide — one glyph per thread, ordered by last activity, with the decision
   count on top. It never folds or unfolds by itself unless the person switched that on.

### 1.2 Why these radical choices help the personas

| Choice | Who it helps | How | Patterns |
|---|---|---|---|
| No Chat/Agents tabs; one thread switcher | P1 Lena, P2 Martin, P8 Mei | Lena sees one window that talks to "the AI"; agent machinery appears only after an agent is started. Martin's chat thread contains no agent controls at all. Mei finds "start an agent" in one menu, separate from running threads. | BP-01, AP-01, AP-02 |
| Fixed record shape Asked → Did → Changed → Decided | P4 Jonas, P2 Martin, P5 Sam | Jonas reads a turn like an audit entry: what was asked, every action, every file, and every decision a person took (with the time). Sam gets the same structure every time, so a screen reader can jump by heading. Martin can collapse all records to one line each. | BP-07, BP-19, BP-21, AP-07 |
| One decision tray, all threads | P3 Priya, P8 Mei, P5 Sam | Priya answers three agents without switching three cards; the tray says which agent asks. Mei never meets a buried sign-in again. Sam reaches every pending decision with one key. | BP-03, BP-05, AP-08, AP-09 |
| Review in the editor with gutter marks | P2 Martin, P3 Priya, P6 Aylin | Review happens with the tools Martin already trusts (editor, diff viewer, undo). Priya's review burden per agent stays in the code, not in a narrow column. Aylin sees a migration in her `.sql` file, not in a chat bubble. | BP-08, BP-09, AP-10 |
| Slim timeline | P2 Martin, P3 Priya, P7 Bernd | Martin gets his editor width back without closing anything. Priya keeps the state of all threads visible in 44 px. Bernd, who uses AI a few times a week, keeps the window out of the way. | BP-02, BP-04, AP-14 |
| Agent log outside the ledger | P4 Jonas, P8 Mei | Raw stderr (ANSI, JSON, tracing lines) never reaches the ledger; it lives in a cleaned, masked log per thread, one click away. | BP-17, AP-06, AP-07 |
| The composer always says who receives Enter ("To: …") | P1 Lena, P3 Priya, P5 Sam | Nobody sends a prompt to the wrong agent; a question being answered is named. | BP-20, AP-12 |

The result is a window with **three fixed regions** — ledger, tray, composer — under the shared
header. The 1.5.1 Agents tab had seven stacked parts (list, disclosure, note, card header, needs-you
block, options, output, changes, field; CS §1.3). Ledger has three, and each has one job.

---

## 2 Information architecture

### 2.1 Regions

| Region | Job | Always present? |
|---|---|---|
| **Header** (`metrics::panel_header`) | Which thread you look at (thread switcher), New, Slim, overflow menu | yes |
| **Ledger** | The selected thread's turn records, oldest first; follows the newest only while you are at the bottom | yes (empty state in S1) |
| **Decision tray** | Every pending decision of every thread, one shown in full at a time | only while at least one decision waits; otherwise a 0 px region (absent from the layout and the semantic tree) |
| **Composer** | The field, its addressee ("To: …"), mode and model chips, context chips, Send/Stop | yes |
| **Slim timeline** | Replaces all of the above when the window is folded | only in Slim |

Popovers (anchored, `deferred(anchored())`, CS §3.3): **Thread switcher** ("Threads"), **New**
menu, **Mode** picker, **Model** picker, **Context** ("+") picker, overflow menu. Sheets (an inline
panel that replaces the ledger area until closed, with a title row and a Close button): **Details**
(raw masked text of one entry), **Agent log**, **Claude Code in a terminal** (start form).

### 2.2 Vocabulary (fixed, identical in UI and MCP)

Thread states, each with its own glyph shape (own 12 px inline SVG, stroke 1.5 px, drawn in the
current text colour; the colour is only a third cue, AP-16):

| State word | Glyph (shape) | Meaning |
|---|---|---|
| "Working" | ring with a 90° gap (rotates slowly; static when reduced motion is on) | a turn runs |
| "Needs approval" | diamond with a centre dot | a permission request waits (tray kind Approve) |
| "Needs answer" | rounded square with a question mark | the agent asks or cannot continue without words from you (tray kind Answer) |
| "Needs sign-in" | key outline | the agent needs a sign-in (tray kind Sign in) |
| "In terminal" | chevron and underscore in a square | Claude Code waits in its terminal (tray kind Terminal) |
| "Ready" | hollow circle | session open, turn ended or none yet; waits for your next prompt (not a decision) |
| "Done" | check mark | the session ended normally |
| "Failed" | triangle with a bar and dot | ended or broken with an error (tray kind Fix while the process lives and needs you) |
| "Unknown" | dashed circle | no reliable state (e.g. no hook events for 30 s) |

"Idle" (1.5.1) becomes "Ready", which says what the person can do. "Needs input" splits into
"Needs answer" and "Needs sign-in", because the action differs (BP-02). All four "Needs …" states
are the decision states; their count is the window's badge.

Tray kinds: **Approve**, **Answer**, **Sign in**, **Terminal**, **Fix**.

### 2.3 Wireframe at 400 px (default right-side width)

Agent thread, one record expanded, one approval and one other decision waiting.

```
┌─ header ───────────────────────────────────────────────┐
│ AI Chat  [◇ codex-1 · Add lexer tests ▾]  [+] [⇥] [⋯]  │
│           └ thread switcher (glyph = state)   │   │   │
│                                 New ──────────┘   │   │
│                                 Slim ─────────────┘   │
├─ ledger (scrolls; visible scroll bar) ─────────────────┤
│ ▸ 1  Explain the tokenizer          ✓ 10:02  answer    │
│ ▸ 2  Fix the off-by-one in peek()   ✓ 10:09  2 files   │
│ ▾ 3  Add tests for numbers          ◇ Needs approval   │
│   ASKED                                    10:14       │
│     Add tests for numbers, incl. hex and exponents.    │
│     [lexer.rs:1-80]                                    │
│   DID                                                  │
│     ⌕ Read  src/lexer.rs                               │
│     ✎ Edit  tests/lexer_numbers.rs        +42 −0      │
│     ▸ Thought for 6 s                                  │
│     ▶ Run   cargo test -p lexer   waits for you ↓      │
│   CHANGED   so far: 1 file +42 −0   [Review in editor] │
│   DECIDED                                              │
│     10:15  You allowed: edit tests/lexer_numbers.rs    │
│                                                        │
│                               [↓ Latest]  (only when   │
│                                scrolled up)            │
├─ decision tray ────────────────────────────────────────┤
│ 2 decisions wait            ‹  1 of 2  ›     [▾ fold]  │
│ ◆ codex-1 · Approve a command                          │
│ ┌────────────────────────────────────────────────────┐ │
│ │ $ cargo test -p lexer                              │ │
│ │ in ~/proj/lexer                                    │ │
│ └────────────────────────────────────────────────────┘ │
│ Runs once. Nothing else is allowed by this.            │
│ [Allow once]  [Reject]  [Reject with a reason…]        │
├─ composer ─────────────────────────────────────────────┤
│ To: codex-1 ▾  ·  ◇ Asks first ▾  ·  Model: gpt-5 ▾    │
│ [◌ lexer.rs:1-80] [+]                                  │
│ ┌────────────────────────────────────────────────────┐ │
│ │ Message codex-1…                                   │ │
│ └────────────────────────────────────────────────────┘ │
│ codex-1 is working; ↩ sends when this turn ends [Send] │
└────────────────────────────────────────────────────────┘
```

Size rules at 400 px: header 40 px; tray at most 45 % of the window height, with a visible scroll
bar when its content is taller (never a hidden clip; finding f); composer grows 1–8 lines; the
ledger takes the rest with a minimum of 120 px; when the window is too short for that, the tray
folds to its one-line strip ("2 decisions wait · Show") and says so.

### 2.4 Wireframe at 320 px (narrowest supported)

```
┌─ header ─────────────────────────────┐
│ [◇ codex-1 · Add lexe… ▾]  [+][⇥][⋯] │  title "AI Chat" hidden;
├─ ledger ─────────────────────────────┤  stripe name stays
│ ▸ 1 Explain the tokenizer  ✓ answer  │
│ ▸ 2 Fix the off-by-one…    ✓ 2 files │
│ ▾ 3 Add tests for numbers  ◆         │
│   Asked 10:14                        │
│   Add tests for numbers, incl. hex…  │
│   Did                                │
│   ⌕ Read src/lexer.rs                │
│   ✎ Edit tests/lexer_numb… +42       │
│   ▸ Thought for 6 s                  │
│   ▶ Run cargo test -p lexer  ↓       │
│   Changed 1 file +42 −0  [Review]    │
│   Decided                            │
│   10:15 Allowed: edit tests/lexer_…  │
├─ tray ───────────────────────────────┤
│ 2 wait  ‹ 1/2 ›               [▾]    │
│ ◆ codex-1 · Approve a command        │
│ ┌──────────────────────────────────┐ │
│ │ $ cargo test -p lexer            │ │
│ └──────────────────────────────────┘ │
│ Runs once; nothing else allowed.     │
│ [Allow once]  [Reject]  [⋯]          │
├─ composer ───────────────────────────┤
│ To: codex-1 ▾ · [◇ Asks first·gpt-5▾]│
│ [◌ lexer.rs:1-80] [+]                │
│ ┌──────────────────────────────────┐ │
│ │ Message codex-1…                 │ │
│ └──────────────────────────────────┘ │
│ Sends when the turn ends     [Send]  │
└──────────────────────────────────────┘
```

What changes below 360 px: the "AI Chat" title is hidden (the stripe button still names the window);
section labels become sentence case words on the same line as their first item; mode and model
merge into one chip that opens a popover with both pickers; "Reject with a reason…" moves into the
tray's "⋯"; the tray counter shortens to "2 wait". No control is removed, only regrouped; nothing
scrolls sideways except code and command blocks (with fade and thin bar, CS §3.1).

### 2.5 Slim timeline (44 px)

```
┌────┐
│ ②  │  decision count (filled badge, number); click: unfold at the tray
│────│
│ ◆  │  codex-1        (tooltip: "codex-1 · Add lexer tests · Needs approval · 1 min")
│ ▣  │  Claude Code    (In terminal)
│ ◇  │  gemini-2       (Working)
│ ○  │  Chat           (Ready)
│ ✓  │  codex-0        (Done)
│    │
│ ⇤  │  unfold
└────┘
```

Each glyph is a button named "<thread> — <state>, <age>"; clicking unfolds the window on that
thread. Order: decision states first (oldest decision on top), then Working, then by last activity.
At most 12 glyphs; more collapse into "+N". The tool-window stripe button carries the same count
badge (BP-03) in every mode.

### 2.6 Wide (≥ 640 px, or opened in an editor tab)

The thread switcher becomes a permanent left column ("Threads", 200–240 px) with the same groups as
the popover; the tray moves to the right of the ledger as a column of 280 px and shows up to three
decisions at once, each complete. Nothing else changes. "Open in editor tab" is in the overflow
menu; the editor-tab instance is the same view (one ledger state per workspace).

### 2.7 Thread switcher popover ("Threads")

```
┌ Threads ─────────────────────────── [Filter…] ┐
│ NEEDS YOU (2)                                  │
│  ◆ codex-1 · Add lexer tests      approve 1 m │
│  ▣ Claude Code · Refactor peek    terminal 4 m│
│ WORKING (1)                                    │
│  ◌ gemini-2 · Docs for lexer      for 3 m     │
│ READY AND DONE                                 │
│  ○ Chat · llama3.1 (local)        10:02        │
│  ✓ codex-0 · Bump deps            ended 09:40  │
│ EARLIER CLAUDE CODE SESSIONS                   │
│  ⟲ Fix CI flake                   [Continue]   │
├────────────────────────────────────────────────┤
│ + New chat   ▸ Start an agent   ⚙ Set up agents│
└────────────────────────────────────────────────┘
```

Configured-but-not-started agents never appear here (P3, BP-01); they are in **New ▸ Start an
agent**. Found-but-not-configured programs are in **Set up agents** (a sheet, §3 S1).

### 2.8 The record in detail

Collapsed (one line, 24 px): disclosure, turn number, the first line of Asked (masked, truncated),
the state glyph, and a one-word outcome: "answer", "N files", "stopped", "failed", "undone".

Expanded parts, always in this order, each a heading (`Role::Heading`, level 4) so a screen reader
can jump:

- **Asked** — the prompt (masked), its context chips, the time. For a chat thread this is your
  question bubble.
- **Did** — for chat: the answer as Markdown (SPEC-0138 behaviours 7–8 unchanged, incl. code block
  actions). For agents: one row per action with a glyph by ACP kind (read ⌕, edit ✎, delete ⌫,
  move ⇄, search ⌕, run ▶, fetch ⇣, think ☁) and a human title; thoughts are folded into "Thought
  for N s"; the agent's messages as plain text (never links or markup; SPEC-0357 behaviour 6); a
  plan as a checklist. Long action output is folded ("Output, 214 lines · Show").
- **Changed** — files of this turn with kind and `+a −r`, "Review in editor", "Undo turn N…".
  Includes files changed through the shell (VCS status before/after), marked "changed by a command".
- **Decided** — every decision a person took in this turn, with time: allowed, rejected (with
  reason), answered, signed in, switched mode, chose a model, undid. Also decisions *not* taken
  ("Turn stopped while 1 request waited; it was not answered").

---

## 3 States S1–S15

Each state: what is shown, exact wording, and what each action does.

### S1 First run — assistant off, nothing configured

**Shown.** Header: switcher reads "No thread"; New and Slim are present, Slim disabled ("Nothing
to fold yet"). The ledger shows a **setup record** (same frame as a turn record, so the first thing
the person meets is the ledger's shape):

```
Get started
AI in Ferris IDEA is off. Nothing is sent anywhere until you set it up.

Chat with a model
  Ask about your code with a model you choose: a local one (Ollama, LM Studio)
  or a hosted endpoint.                                   [Set up chat…]

Work with an agent
  Found on this computer:
  Gemini CLI    /opt/homebrew/bin/gemini                  [Add]
  Codex (codex-acp)  ~/.local/bin/codex-acp               [Add]
  Claude Code   runs in a terminal; signs in on its own   [Start in terminal…]
  None found? See which agents work with Ferris IDEA.     [Agent list]
```

Composer: field disabled with placeholder "Set up chat or add an agent to start"; Send disabled;
no "To:" chip.

**Actions.**
- "Set up chat…" opens Settings › Tools › AI Assistant (SPEC-0138 behaviour 1); on return with a
  ready endpoint, a Chat thread is created and selected (S2). Nothing is switched on by the window.
- "Add" (Trust, pointer only; tooltip "Adds Gemini CLI to agent-host.toml. Only you can add an
  agent.") writes the `[[agent]]` table (SPEC-0357 behaviour 3); the row becomes "Gemini CLI ·
  added · [Start]".
- "Start in terminal…" opens the **Claude Code in a terminal** sheet: Mode ("Asks first (Manual)",
  "Accepts edits", "Plans only"), Model (empty: Claude Code's default), [Start]. Modes without
  questions are not offered (SPEC-0357 behaviour 13).
- "Agent list" opens the bundled document of supported agents in an editor tab (no web request).
- With a broken `agent-host.toml`: a line above "Found on this computer" in the warning colour with
  the failed-triangle glyph: "agent-host.toml has a problem: <problem>. Nothing can be started
  until it is fixed." [Open agent-host.toml].

### S2 Chat only (model configured, no agents)

**Shown.** Switcher: "○ Chat · llama3.1 (local)". Ledger empty state: "Ask about your code. The
open file is offered below; it is only sent if you switch it on." Composer: "To: Chat ▾", model
chip "llama3.1 · local ▾" (tooltip: endpoint `http://localhost:11434/v1`; never a key), no mode
chip (chat has no modes), offered file chip dashed "◌ stats.py:1-16", [+], field "Ask a
question…", hint "↩ sends · ⇧↩ new line", [Send] (primary, dimmed while empty).

No agent wording anywhere: the switcher's popover shows only "Chat" and the footer "+ New chat",
"▸ Start an agent", "⚙ Set up agents" (Martin can ignore it; P2).

**Actions.** Enter or Send creates record 1 (Asked + streaming answer). The model chip opens the
model picker (list from the endpoint, recent first, filterable). "+ New chat" (header "+" menu or
the action `FerrisIDEA.Ai.NewChat`; ⌘N is left to the IDE) starts an empty chat thread; the old
one stays in Threads as "Ready" (P1 task 3: nothing is lost silently).

### S3 Chat streaming an answer with a code block

**Shown.** Record 3 expanded. Asked: the question bubble with its chips. Did: the answer as it
arrives (Markdown); an open fence is already a code block with its header "rust [Copy] [Insert at
caret] [Replace selection] [Apply…]" (SPEC-0138 behaviour 8; actions enabled once the block's fence
closes). Record status line: "◌ Writing… 12 s · Esc stops". Under the answer, once done: "Answer
from llama3.1 (local) · 10:21 · [Copy] [Regenerate] ‹ 1 / 2 ›" (BP-13). Composer: Send becomes
[Stop]; the field stays editable (typing never waits on the stream, BP-24).

**Following:** the ledger follows the stream only while its bottom is in view. If the person
scrolls up, following stops and a pill "↓ Latest" appears at the ledger's bottom edge (BP-18).

**Actions.** Esc or Stop: keeps what came, status "Stopped after 12 s". Apply…: shows the inline
diff preview inside the code block ("+2 −0 [Cancel] [Apply changes]"), as today; Apply writes one
undo step and adds to Decided: "10:22 You applied the block to stats.py". Copy copies the block.

### S4 Agent working (tool calls, thoughts)

**Shown.** Switcher: "◌ gemini-2 · Docs for lexer ▾". Record status: "◌ Working · 3 min · 7
actions". Did grows one row per tool call; a row in progress shows a small ring at its end; a
finished one its outcome ("ok", "failed: <one line>"). Thoughts: "▸ Thought for 8 s" (expand
shows the text, dimmed, as plain text). A plan shows as a checklist "Plan · 2 of 5 done".
Composer: "To: gemini-2 ▾ · ◇ Asks first ▾ · Model: gemini-2.5-pro ▾"; hint "gemini-2 is
working; ↩ sends when this turn ends" (queue of one message, BP-20); [Stop turn] beside Send.

**Actions.** Stop turn (also `Stop` action ⌘F2 / Ctrl+F2 while focus is in the window) stops the
turn through the host; the record says "Stopped by you at 10:31". Enter queues the message: a line
"Queued for after this turn: <first line> [Edit] [Remove]" stands under the record; it is sent when
the state becomes Ready, never while a decision waits. A row's "Show" opens its full output in the
Details sheet.

### S5 Agent waits for input (a question)

**Shown.** Thread glyph "Needs answer". The record's last Did entry is the agent's message (plain
text). The tray holds a decision of kind **Answer**:

```
? gemini-2 · Answer a question
"Should the docs cover the deprecated hex syntax, or only the current one?"
(agent text, shown as plain text; 3 lines max · Show all)
[Answer…]   [Open thread]
```

**Actions.** "Answer…" selects the thread and moves focus into the composer, whose addressee line
changes to "Answering gemini-2's question" (in the focus colour, with a ✕ to cancel back to a
normal message). Enter sends the answer; the tray item leaves; Decided gets "10:40 You answered
gemini-2". If the person types into the composer while another thread is selected, the answer is
never sent there: the composer's "To:" is always explicit.

When the agent's turn ended with an error or a limit (host state Needs input with a reason), the
tray kind is **Fix** instead (S8).

### S6 Approval — an edit with its diff, and a shell command

**Edit approval in the tray:**

```
2 decisions wait                               ‹ 1 of 2 ›   [▾]
◆ codex-1 · Approve an edit
src/lexer.rs   +6 −2                         [Open as diff ⧉]
┌──────────────────────────────────────────────────────────┐
│ 41   fn peek(&self) -> Option<char> {                   │
│ 42 − self.src[self.pos..].chars().nth(1)                │
│ 42 + self.src.get(self.pos..)?.chars().next()           │
│ …  (scrolls; visible bar; 400 lines max, then "N more") │
└──────────────────────────────────────────────────────────┘
Writes this file once. Nothing else is allowed by this.
You refused a similar request in this turn.   (when it applies)
[Allow once]  [Reject]  [Reject with a reason…]
```

**Shell command approval:** as in the 400 px wireframe: the exact command in the editor font, the
working folder, and a plain-language line from our own analysis, never from the agent: "Runs a
program on your computer with your rights." When the command contains a pipe to a shell, `sudo`,
`rm -r`, `curl`/`wget`, or a write outside the project, an extra warning line in the warning
colour names which ("Deletes files: `rm -r target`"). The command block can be copied but not
edited in phase 1 (editing a command before running is BP-07, but ACP gives no way to send an edited
command back [to verify]).

**Actions.**
- "Allow once" (Trust; pointer only today, see §4.4): answers `allow_once`; the tray moves to the
  next decision; Decided gets "10:15 You allowed: run `cargo test -p lexer`".
- "Reject": answers the agent's `reject_once` option. "Reject with a reason…" opens a one-line
  field under the buttons ("Tell codex-1 why (sent as your next message)") — the rejection is sent
  at once, the reason is queued as the next prompt (no ACP field for a reason exists [to verify]).
- "Open as diff ⧉" opens the proposed edit in the IDE diff viewer, read-only, title "Proposed by
  codex-1 — not applied". Allow stays in the tray only (never in the diff viewer), so there is one
  place to approve.
- "‹ ›" step between decisions; the tray never reorders while the pointer is over it.
- Options of kind `allow_always` are never shown. A muted footnote appears once per agent: "codex-1
  also offers standing approvals; Ferris IDEA asks every time."

### S7 Sign-in needed (agent offers methods)

**Tray item, kind Sign in:**

```
⚿ gemini-2 · Sign in to start
Gemini CLI needs you to sign in before it can open a session.
Pick how; the sign-in happens in Gemini CLI or your browser,
Ferris IDEA never sees your password or key.
[Log in with Google]                     ← primary (agent's first method)
[Use a Gemini API key]  [Vertex AI]  [AI API Gateway]
ⓘ per method: the agent's own description as tooltip and as a second
  muted line at ≥ 400 px
Why: <reason, 2 lines>  · Show all
```

The methods stand **first**, before any reason text, never inside a scroll box (finding: sign-in
hard to find, BP-05, BP-14).

**Actions.** A method button (Trust, pointer only): the host starts that sign-in; the item becomes
"Finishing sign-in with Google… complete it in the browser window Gemini CLI opened. [Cancel]"
(Cancel stops the agent; no other way to abort a provider sign-in exists). Success: the item leaves,
Decided records "10:50 You signed in gemini-2 (Log in with Google)" — the method name only, never
an account, token or key. Failure: "Sign-in with Google failed: <reason>. Try again or pick another
way." with the method buttons again ("Try again: Log in with Google" primary). "Signed in, but no
session opened" makes the thread Failed with Fix (S9 shape).

### S8 Error — model not in plan

Codex answers `model_not_in_accessible_catalog` / "gpt-6.2-sol is not supported when using Codex
with a ChatGPT account".

**Record:** status "▲ Turn failed". Did ends with a problem row, our sentence first:

```
▲ Codex can't use the model gpt-6.2-sol with a ChatGPT account.
  The model comes from Codex's own settings, not from Ferris IDEA:
  ~/.codex/config.toml (model = …) or "-c model=…" in agent-host.toml.
  [Choose a model…]  [Open agent-host.toml]  [Retry turn]  [Details]
```

**Tray item, kind Fix:** "▲ codex-1 · Can't continue: model not available with your plan
[Show in thread]". (Only while the session lives and waits; a fix is a decision because nothing
moves until the person acts.)

**Actions.**
- "Choose a model…" opens the model picker if Codex offers a list; when it offers none (S12) the
  picker explains where the model is set.
- "Open agent-host.toml" opens the file in the editor at this agent's table (the person edits; the
  window never writes the model for them).
- "Retry turn" sends the same prompt again (a new record, "Retry of turn 3").
- "Details" replaces the problem text **in place** with the raw masked message in the editor font
  on the island background (the summary is hidden while Details is open, so the change is
  visible), scrolls it into view, pauses following, and turns the button into "Hide details" (fixes
  finding e). The raw text has [Copy] — copies the masked text only.

Known error classes mapped to one sentence and one action (BP-16): not signed in, quota with reset
time, rate limit (neutral wait row with countdown, not an error), model not available, endpoint
unreachable ("Nothing answers at localhost:11434. Is Ollama running?" [Retry]), model not found on
the endpoint ("llama3.2 is not available at localhost:11434. Pull it or pick another model." [Choose
a model…]), context full, agent program not found. Unknown errors: "codex-1 reported an error it
did not explain." + the first line of its message (masked) + Details.

### S9 Error — agent crashed / stderr

**Shown.** Thread glyph Failed; switcher "▲ codex-1 · Add lexer tests". The open record closes
with:

```
▲ codex-1 stopped unexpectedly (exit code 101) at 11:02.
  Last error in its log: "panicked at src/session.rs:212: index out of bounds"
  [Restart]  [Open agent log (214 lines, 3 errors)]  [Copy details]
```

stderr lines never become ledger entries. The **Agent log** sheet (overflow ⋯ › "Agent log", or
the button) shows the thread's log: ANSI/OSC stripped, tracing lines reduced to time · level ·
message, key=value pairs folded, JSON pretty on "Show", masked; filter "Errors and warnings / All";
[Copy all]. The highest level is in its title: "Agent log · 214 lines · 3 errors". The error line is
lifted into the record only because the agent failed (BP-17).

**Actions.** "Restart" starts the same configured agent again in a new thread ("codex-1 (2)"),
safe mode check included (SPEC-0357 behaviour 30); the failed thread stays readable. If the process
still lives but is broken (protocol failure), the tray carries a Fix item "codex-1 is not responding
correctly [Stop] [Open agent log]".

### S10 Turn done with changed files and Undo turn

**Record collapsed:** "▸ 3 Add tests for numbers ✓ 10:18 · 2 files". Expanded Changed:

```
CHANGED   2 files  +48 −2                       [Review in editor]
  ✎ tests/lexer_numbers.rs       added     +42
  ✎ src/lexer.rs                 modified  +6 −2
  ▶ target/ (changed by a command; not undone by Undo)
                                                [Undo turn 3…]
```

Footer: "Done in 4 min 12 s · 9 actions · 2 files · 2 decisions by you".

**Review in editor:** opens the first file; the gutter shows **turn marks** — a bar in its own
pattern (diagonal hatch, not a VCS colour) with the turn number on hover ("codex-1 · turn 3:
added 6 lines"), beside the VCS change bar. A **review bar** sits at the top of the editor (the
editor's inline notification strip): "codex-1 · turn 3 · 2 of 2 changes in this file · [‹] [›]
[Next file] [Done]". ⌥F7-style next/previous use the existing change-marker actions extended to
turn marks (to check against the keymap). Clicking a turn mark shows the before text like the VCS
change bar (SPEC-0064) with "Undo this change" (phase 2; see §10).

**Undo turn 3…** asks first, inline in the record (no modal): "Undo turn 3? Restores 2 files to how
they were before the turn: tests/lexer_numbers.rs (deleted again), src/lexer.rs. Commands the agent
ran are not undone (target/). [Undo turn] [Cancel]". Refusal names the files changed since ("src/
lexer.rs was changed after the turn; undo would overwrite it. Nothing was undone."). Success:
record outcome "undone", Decided "11:05 You undid turn 3 (2 files)". Every kept turn (8) has its
own Changed part and Undo when it is the newest not-undone turn (the host's all-or-nothing rule,
SPEC-0348 behaviour 28); older turns show "Undo the later turns first" in the button's tooltip.

For Claude Code (Terminal) threads the same Changed part comes from the hook-based recording
(SPEC-0357 behaviour 19).

### S11 Several agents in parallel

Four threads: codex-1 Working, gemini-2 Needs approval, codex-0 Done, Claude Code needs input in
its terminal.

**Shown.** Stripe badge "2". Header switcher shows the *selected* thread (codex-1, Working). Tray:
"2 decisions wait ‹ 1 of 2 ›", item 1 "◆ gemini-2 · Approve an edit" (complete card), item 2 (on
›): 

```
▣ Claude Code · Refactor peek · Waits in its terminal
"Claude needs your permission to use Bash"   (Claude Code's own words)
Claude Code asks for approvals in its terminal; answer it there.
[Show terminal]
```

The tray header names the agents when folded: "2 wait: gemini-2, Claude Code". Each tray item has
its thread's name **first** and a thread colour-independent identity: the agent's kind icon plus its
id. Threads popover: Needs you (2), Working (1), Ready and done (1) with ages.

**Actions.** "Show terminal" brings Claude Code's terminal tab forward and focuses it; the item
leaves when the next hook event arrives. Approving gemini-2's edit never changes the selected
thread. A new decision arriving appends at the end; the one in view never changes under the
pointer (§6 arming rule). The next-decision action (`FerrisIDEA.Ai.NextDecision`) cycles items;
from outside the window it opens the window at the tray.

Notifications (BP-06): when the IDE is not focused, an OS notification "gemini-2 needs approval:
edit src/lexer.rs" (no buttons, never Allow); when the IDE is focused but the window hidden or
slim, an IDE balloon with [Show]. Cleared when the decision is answered. Separate settings for
"needs you" (on) and "done" (off).

### S12 Mode and model choice, incl. "agent offers no model choice"

**Mode chip** in the composer: our normalised label first, the agent's own name second:
"◇ Asks first (Default) ▾". The picker:

```
Mode for codex-1
  ◉ Asks first        Default         asks before every edit and command
  ○ Read only         Read Only       looks, never changes
  ○ No questions ⚠    Full Access     edits and runs commands without asking
──────────────────────────────────────────────────────────────
  Ferris IDEA started codex-1 in "Asks first".
```

Choosing a no-questions mode expands the row in place: "codex-1 will edit files and run commands
without asking you. Every action still appears in the ledger. [Switch to No questions] [Keep Asks
first]". Only the pointer can confirm it (Trust, §6). Afterwards the chip reads "⚠ No questions
(Full Access)" in the warning colour with the triangle glyph, the composer gets a thin warning rule
on top, and Decided records "11:10 You switched codex-1 to No questions". The mode in force is
always the one the agent reports; a mismatch says "asked for Asks first; codex-1 reports Full
Access" in the warning colour.

**Model chip:** "Model: gpt-5 ▾" when the agent reports models (popover list, filterable,
unavailable ones disabled with the reason). When the agent offers **no** model choice:

```
Model: set by Codex ▾   →   popover:
  codex-1 does not let Ferris IDEA choose its model.
  Codex reads it from its own settings: ~/.codex/config.toml
  (model = "…"), or from "-c model=…" in agent-host.toml.
  Model in use: unknown until Codex says.         [Open agent-host.toml]
```

For Gemini CLI the text names its settings file; for unknown agents: "<agent> chooses its model in
its own settings." Claude Code (Terminal): the mode chip shows the reported mode ("Asks first
(default) · confirmed" / "asked for Accepts edits, not yet confirmed"); mode changes happen in
Claude Code (Shift+Tab there), the chip explains that in its popover; model as chosen at start.
Chat threads: model chip only.

### S13 Narrow 320 px

See §2.4. Additional rules: record titles truncate with "…" and show the full text in a tooltip and
in the accessible name; Did rows keep glyph + verb + target, outcome counts move to the row's
tooltip; tray buttons wrap to a second line rather than shrink below 64 px; the tray's diff and
command blocks keep the editor font and scroll sideways; the composer's chips row wraps to two
lines at most and then shows "+N more" opening the context popover. Tested by bounds checks: no
control's bounds leave the window or overlap a sibling (as SPEC-0138 AK-9a).

### S14 Keyboard focus visible

Every focusable element draws a 2 px focus ring in the theme's focus colour with 1 px offset,
inside the element's rounded frame (never clipped by a scroll area: scroll areas get 3 px inner
padding). A focused record draws the ring around its header row only, plus a 2 px focus-coloured
bar on its left edge while focus is anywhere inside it, so the person knows which record the keys
act on. The tray's current item, when focused, shows the ring around the whole item; Allow buttons
show a ring when reached for reading (§4.4) with the tooltip visible. Focus never moves on its own
when a decision arrives (no focus theft; P2, P5).

### S15 Light and dark themes

All colours come from theme tokens of `Ferris IDEA Dark` / `Ferris IDEA Light` (ADR-0018): text,
muted text, island background (records, code, tray), panel background, focus, accent (primary
buttons), warning (needs-you, no-questions), error (failed), success (done). No hard-coded colour.
Glyphs are stroked in the text colour of their row; the state colour is an optional tint of the
glyph's fill at ≥ 3:1 against the background. The turn gutter mark uses a hatch pattern in the
muted text colour so it differs from VCS bars in both themes. Images 15a/15b show the same S11
screen in both themes.

---

## 4 Keyboard paths

### 4.1 Actions (all IDE actions, rebindable; defaults to be checked against the ported keymap)

| Action id | Proposed default (macOS / others) | What it does |
|---|---|---|
| `FerrisIDEA.AiChat` (exists) | none (as today) | show and focus the window |
| `FerrisIDEA.Ai.NextDecision` | ⌃⌥D / Ctrl+Alt+D [check] | open the window if needed, unfold Slim, focus the next tray item |
| `FerrisIDEA.Ai.SwitchThread` | ⌃⌥T / Ctrl+Alt+Y [check] | open the Threads popover with the filter focused |
| `FerrisIDEA.Ai.NewChat` | none | new chat thread |
| `FerrisIDEA.Ai.StartAgent` | none | New ▸ Start an agent menu |
| `FerrisIDEA.Ai.ToggleSlim` | none | fold/unfold the timeline |
| `FerrisIDEA.Ai.FocusComposer` | none (Tab path exists) | focus the field |
| `FerrisIDEA.Ai.PreviousRecord` / `NextRecord` | ⌥↑ / ⌥↓ in the ledger | move between records |
| `FerrisIDEA.Ai.ReviewTurn` | none | Review in editor for the focused record |
| `FerrisIDEA.Ai.OpenAgentLog` | none | Agent log sheet of the selected thread |
| Stop (existing `Stop`) | ⌘F2 / Ctrl+F2 | stop the selected thread's turn or the chat answer, when focus is in the window |

Only two new default bindings are proposed; everything else is reachable by Find Action and the
Tab order, so we do not take keys the reference uses (T12, AP-12).

### 4.2 Focus order (Tab / Shift+Tab), one stop per region plus arrows inside

1. Header: thread switcher → New → Slim → overflow (arrows move between them).
2. Ledger: one Tab stop (the focused record, last used or newest). Inside: ↑/↓ previous/next
   record header, → or Enter expands, ← collapses or goes to the header, Tab moves into the expanded
   record's controls (Review, Undo, Details, code block actions) in reading order, Home/End first/
   last record (`list_nav` helpers, CS §3.4).
3. Tray (only when present): one Tab stop on the current item; ←/→ or `[`/`]` previous/next item;
   Tab moves through the item's controls in order: content block (focusable for reading, ↑/↓
   scrolls it line by line, each diff line announced with "added"/"removed"), Open as diff, Allow
   (focusable for reading, see §4.4), Reject, Reject with a reason, Open thread.
4. Composer: To chip → mode chip → model chip → context chips → [+] → field → Send/Stop. The field
   is the composer's default focus when the window gains focus with no decision waiting.

### 4.3 The Escape rule (the same everywhere in the window)

1. Close the innermost transient thing: popover, inline confirmation (Undo, No questions), the
   Reject reason field, an open Details (back to the summary), a sheet (Agent log, Claude Code
   start).
2. Else, if a **chat** answer is streaming and focus is in the composer: stop it (as today,
   SPEC-0138 behaviour 11). Agent turns are never stopped by Escape (they may be mid-command);
   Stop is ⌘F2.
3. Else return focus to the editor; the window stays visible (as other tool windows). ⇧Esc hides
   it (existing tool-window behaviour). This replaces the 1.5.1 Chat rule "otherwise it hides the
   window" and gives the Agents part the same rule it lacked (CS §1.3).

### 4.4 Reaching every needs-you control — and Allow / Sign in

**From anywhere:** `NextDecision` lands on the tray item; Tab reaches each of its controls.
**Answer:** "Answer…" is a normal button (Enter) that focuses the composer. **Terminal:** "Show
terminal" is a normal button. **Fix:** its actions are normal buttons, except none that grants
anything.

**Allow, Sign in, Add, and switching to No questions** carry `Effect::Trust`. Today they are
pointer-only (SPEC-0357 behaviour 28). This entry keeps that as the default and makes the gap
honest and less excluding:

- They are **focusable for reading** (Tab stops on them, focus ring, accessible name "Allow once —
  only you can approve; click with the pointer"), but Enter/Space do not press them; pressing a
  key there shows the tooltip "Approving needs a click. This keeps agents and scripts from
  approving for you." So the missing key is explained, not a mystery (BP-05).
- **Proposal K-1 (needs the Project Owner's decision, rule 12):** accept the platform
  accessibility "press" (VoiceOver VO-Space, Switch Control) for Trust controls, while still
  refusing presses from the in-process UI driver, `ui_act`, `ui_command` and every MCP tool.
  Reasoning: the pointer-only rule today already accepts any OS-level click, including synthetic
  ones from other local programs with accessibility rights; an OS accessibility press is the same
  trust level, so P5 Sam gains a path without lowering the barrier against our own agents. Both
  gates stay: no timer, no default, only the focused item.
- **Proposal K-2 (alternative, also the Project Owner's decision):** a deliberate key chord on the
  focused Allow — ⌘⌥↩ / Ctrl+Alt+Enter, held for 600 ms with a visible fill — accepted only from
  platform key events (not from the UI driver's synthetic keys), only after the item has been on
  screen and unchanged for 1 s, never from inside the composer. It gives no more protection than
  K-1 against OS-level automation and it invites muscle-memory approvals (T1), so this entry
  recommends **K-1** and keeps K-2 as a fallback.

Until a decision is taken: pointer-only, as specified.

---

## 5 Accessibility

### 5.1 Roles and names (semantic tree, ADR-0027)

| Element | Role | Name / value | Test id |
|---|---|---|---|
| Window content | `Region` | "AI Chat" | `ai-window` (new) |
| Thread switcher | `Button` with popup; popover `Menu`, items `MenuItem` | "Thread: codex-1, Add lexer tests, needs approval" | `ai-thread-switcher`, `ai-thread-<id>` |
| Ledger | `Feed` | "Turns of codex-1, 3 turns" | `ai-ledger` |
| Record | `Article`, expanded state | "Turn 3, Add tests for numbers, needs approval, 10:14" | `ai-record-<n>` |
| Record parts | `Heading` level 4 + `Group` | "Asked", "Did", "Changed", "Decided" | `ai-record-<n>-asked` etc. |
| Did row | `ListItem` in `List` | "Edit tests/lexer_numbers.rs, 42 added" | `agents-entry-<seq>` (kept) |
| Details | `Button` expanded; raw text `Code` | "Details of the error" | `agents-details-<seq>`, `agents-raw-<seq>` (kept) |
| Tray | `Region` with live polite | "Decisions waiting, 2" | `ai-tray` |
| Tray item | `Group` | "Decision 1 of 2: codex-1 asks to run a command" | `ai-decision-<k>` |
| Command / diff block | `Code`, lines `ListItem` | "cargo test -p lexer" / "Line 42 removed: …" | `agents-card-<request>` (kept) |
| Allow / Reject | `Button`, Effect Trust / Run | "Allow once: run cargo test -p lexer for codex-1" | `agents-allow-…`, `agents-reject-…` (kept) |
| Sign-in method | `Button`, Effect Trust | "Sign in gemini-2: Log in with Google" | `agents-sign-in-<i>` (kept) |
| Status lines | `Status` | "Working, 3 minutes, 7 actions" | `ai-record-<n>-status` |
| Composer field | `MultilineTextInput` | "Message to codex-1" | `agents-prompt` → `ai-question` (one id, §9) |
| To / Mode / Model chips | `Button` with popup | "Send to: codex-1", "Mode: Asks first (Default)", "Model: set by Codex, no choice offered" | `ai-to`, `agents-mode`, `agents-model` (kept) |
| Slim glyph | `Button` | "codex-1, needs approval, 1 minute" | `ai-slim-<id>` |

### 5.2 Live announcements (once each, never per token)

- Answer complete: "Answer complete, 214 words" (polite).
- Decision arrives: "gemini-2 needs approval: edit src/lexer.rs" (polite; assertive only when
  focus is already in the tray).
- Thread state change of the selected thread: "codex-1 ready" / "codex-1 failed: exit code 101".
- Undo, Apply, Allow outcomes: the sentence written into Decided.
- Progress: "Working" is announced once when the turn starts and not again (CS P5 frustration).

### 5.3 Contrast and not-colour-only

Text ≥ 4.5:1, glyphs, focus ring and turn gutter hatch ≥ 3:1 against their background in both
themes (figures computed with the SPEC-0060 tokens before adoption). Every state has a glyph shape
**and** a word; the tray's kind is in words ("Approve a command"); no-questions modes have the ⚠
glyph and the words "No questions"; diff lines have − / + signs, not only red/green. Reduced motion
stops the Working ring rotation. A greyscale screenshot test (P3 task 1) checks S11.

---

## 6 Security behaviours (rule 12)

1. **Only once, only by the person.** Approval options are `allow_once` and `reject_*`; options of
   kind `allow_always` are filtered and never shown; no setting turns them on (a standing-approval
   feature would be the Project Owner's decision and is not part of this entry). Allow, Sign in,
   Add and the No-questions confirmation carry `Effect::Trust`: pointer only (and K-1 if accepted).
2. **No timers, no defaults.** Nothing is answered after a delay; no button is the default button
   of the tray; Enter in the composer never answers a decision (the composer only sends prompts or
   answers to a question, which grant nothing).
3. **Arming rule against click-through.** When the tray's visible item changes (answered, a new one
   comes to the front, ‹ › pressed, the window resized), its Allow and Sign-in buttons stay
   disabled for 700 ms and show a thin filling bar; a click during that time does nothing. The tray
   never reorders or replaces the item under a hovering pointer. This stops a double click from
   approving the next agent's request.
4. **Identity before content.** Every tray item starts with the thread's agent and id; approving
   never depends on which thread is selected. The diff/command shown is exactly what the request
   covers; the scope sentence ("Runs once. Nothing else is allowed by this.") is ours, never the
   agent's.
5. **Safe start mode stays.** Sessions start in the safest mode (SPEC-0357 behaviour 30) and say so
   in the mode picker and once in Decided ("Started in Asks first"). A no-questions mode is only the
   person's explicit choice with an inline confirmation; over MCP, `agent_host_configure` should
   refuse switching *to* a no-questions mode (new; today it allows any offered mode) — proposed
   IMP entry.
6. **Agent text is untrusted.** Agent messages, thoughts, tool titles, sign-in reasons, method
   descriptions and log lines are drawn as plain text: no Markdown, no links, no images, masked
   (SPEC-0313 behaviour 6). Only answers of the person's chat model are Markdown, with links behind
   a confirmation (SPEC-0138 behaviour 7). Agent text is never placed in a position that looks like
   our UI: it is always inside a quote frame or the Did list, never in a button label except a
   sign-in method's name (shown as "Sign in: <name>" with our prefix).
7. **Secrets never shown.** Keys, tokens and account names are never drawn, announced, copied or
   sent over MCP; "Copy details" copies masked text; the model chip's tooltip shows the endpoint,
   never a key; sign-in records name only the method.
8. **Nothing sent unasked.** The offered file stays a dashed suggestion (SPEC-0138 behaviour 9); a
   queued prompt is visible and removable; a decision never sends context.
9. **Destructive actions ask.** Undo turn lists files and limits; Stop asks nothing (it only
   stops) but records itself; closing threads with a running agent follows SPEC-0357 behaviour 22.
10. **Review is complete.** Changed includes files changed by commands (VCS status), so an agent
    cannot hide an edit behind a shell call.
11. **Notifications grant nothing.** OS and IDE notifications never carry Allow.

---

## 7 MCP tools needed (ADR-0008)

Existing tools that stay as they are: `ai_assistant`, `agent_host_list`, `agent_host_detect`,
`agent_host_start`, `agent_host_read`, `agent_host_respond` (still refuses `allow_always` and Trust
options), `agent_host_stop`, `tool_windows`, `ui_*` (still refuse Trust).

| Tool | New / extended | What it covers | Right / effect |
|---|---|---|---|
| `ai_window` | new | Read the view state: threads (id, kind, state, since, title masked), selected thread, records with expanded flags, tray items in order (kind, thread, request id — no Allow), Slim on/off, open sheet. Change view state: select thread, expand/collapse record, fold/unfold Slim, open/close Agent log or Details, move tray to item k. | read: none; view changes: none (UI state only) |
| `agent_host_read` | extended | `channel: "conversation" \| "log"`; log entries cleaned (ANSI stripped, level, message), masked; filter by level | `agents` |
| `agent_host_list` | extended | per agent: `state` with the new words ("Needs answer", "Needs sign-in", "Ready"), `mode_label` (normalised) and `mode_native`, `no_questions` flag, `model_source` sentence when no choice is offered, `error_class` + `error_sentence` + `error_action` | none |
| `agent_host_respond` | extended | optional `reason` on reject (queued as next prompt) | `agents` (reject only) |
| `agent_host_configure` | changed | refuses a switch *to* a no-questions mode (person only, Trust) | `agents` |
| `agent_host_prompt` | extended | `queue: true` while Working; `remove_queued` | `agents` |
| `agent_host_changes` | extended | `turn` for any kept turn; `include_command_changes`; `open_review` (opens the review bar in the editor, no write) | `agents` for undo |
| `terminal_agent_start` | new | start Claude Code in a terminal (mode from the three safe ones, model), or continue an earlier session; dry run by default | `agents` |
| `terminal_agent_stop` | new | Stop (Escape to its terminal) | `agents` |
| `terminal_agent_changes` | new | files of a turn, undo of the newest turn (same rules as hosted) | `agents` for undo |
| `ai_notifications` | new | read the two notification switches (needs you / done); changing them is a settings change by the person | none (read) |

Controls and their route: thread switcher, record expand, Slim, Agent log → `ai_window`; Allow,
Sign in, Add, No-questions confirm → none (person only, stated); Reject (+reason) →
`agent_host_respond`; Answer → `agent_host_prompt`; Show terminal → `ai_window` (focus thread) +
existing terminal tool; Mode/Model pickers → `agent_host_configure`; Review in editor / Undo turn →
`agent_host_changes` / `terminal_agent_changes`; Chat Send/Regenerate → none by design (SPEC-0138
behaviour 6, stated).

---

## 8 Hand-test 220 findings and how Ledger solves them

| Finding (CS §4) | Ledger's answer |
|---|---|
| Overall: window confusing; Agents tab mixes configured, found, running, finished; card, mode and input in one column | No tabs. Running threads only in Threads; configured agents only in New ▸ Start; found programs only in Set up agents / the S1 setup record. Each region has one job; decisions in one tray. |
| (e) Details only changes the label | Details **replaces** the summary in place, scrolls into view and pauses following; window test compares bounds (visible) and text (differs). |
| (d) raw stderr with ANSI and JSON | stderr never in the ledger; cleaned, masked Agent log per thread; only a failed or blocked thread lifts one error line. |
| (c) no model choice when the adapter lists none, no explanation | Model chip always present: "set by Codex" with a popover saying where; error S8 maps the model error to a sentence and actions. |
| (f) "30 column 25" overlapping "Mode: Default" | The reason is never in a clipped box above controls: problems are ledger rows (flow layout, no max height); the tray has a visible scroll bar and a real gap to the composer; mode lives in the composer, far from agent text; bounds tests (tray text inside tray, tray not intersecting composer). |
| Sign-in buttons hard to find | Sign-in is a tray item with methods first, primary button for the agent's first method, descriptions shown, reason after. |
| Card stays on "Working" (Claude Code) | Ages everywhere ("Working · 3 min", "turn ended 10:15") make stale states visible; Claude Code's informational notifications become a Did row, not a decision; the state machine polled by the workbench, not by the view (needed because the slim timeline must update without the ledger) — implementation note. |
| Codex started in Full Access (fixed) | Kept; the start mode is written into Decided and shown in the mode picker. |
| Mode/Model cycle through values | Pickers are lists with descriptions; no-questions marked. |
| Stop drawn twice with different rules | One Stop: composer's "Stop turn" (and ⌘F2); rows in Threads have none. |
| Reason shown three times | Once: in the tray item (decision) or the record (problem), never in the field hint. |
| Escape differs between tabs | One Escape rule (§4.3). |
| No tooltips, all buttons alike in Agents tab | Primary buttons for the one action per tray item; glyphs plus tooltips with action names and shortcuts (`Tipped`). |

---

## 9 GPUI feasibility notes

**Reused building blocks (CS §3):**
- Layout and scroll: flex columns, `ScrollHandle` with `scroll_to_item`/explicit offsets for "Latest"
  and Details-into-view; `scroll_bar::vertical` for ledger and tray; sideways code blocks from
  `ai_chat_view.rs:1147-1228`.
- Markdown and code blocks: `ai_markdown`, `AiChatView::blocks/flow/code_block` unchanged for chat
  answers; `diff_lines()` for the tray's diff.
- Controls: `metrics::button(.., primary)` for Allow-once/first sign-in method/Send;
  `metrics::panel_header`, `header_button`; `menu_frame`/`menu_item` for popovers; `Tipped` tooltips.
- Popovers: `deferred(anchored().snap_to_window_with_margin(..))` with `popup_place` helpers for
  Threads, New, Mode, Model, "+".
- Focus/keys: focus handles per region, `capture_key_down` for the Escape rule, `list_nav` for
  records and tray items, `Semantics::handles_keys`.
- Semantics: roles `Feed`, `Article`, `Region`, `Menu`, `Status`, `Heading` exist in accesskit;
  Trust effect already enforced by the driver.
- Data: host snapshots already carry `state_since`, `started_at`, `turns`, notices and changes of
  eight turns (CS §3.6).
- Gutter: the VCS change bar model (`change_bar_model.rs`, SPEC-0064) works on `LineChange`; turn
  marks can be computed the same way from the turn's recorded before-text.

**New work:**
1. `Ledger` view entity shared by chat and agent threads (replaces `AiChatView`'s tab switch and
   `AgentsView`'s card; the chat's message rendering moves into the record's Did part). Records
   have variable height: use GPUI's `list`/`ListState` (present in `vendor/gpui/src/elements/
   list.rs`, not yet used in the workbench) for virtualisation, or plain children up to a cap with
   older records collapsed [to verify performance with 500 records, BP-24].
2. `DecisionTray` entity fed by a workbench-level `Decisions` model that subscribes to the agent
   host and the terminal-agent registry (moving the registry poll out of the view, CS §4.6).
3. Thread model: chat conversations become threads (several chats instead of one per workspace);
   SPEC-0138's single conversation becomes a list. Persistence of chat threads is out of scope here.
4. Slim rendering: the view renders the timeline when its width < 120 px; Fold/Unfold set the tool
   window width through the existing layout (`tool_windows`); the previous width is remembered.
5. Agent log sheet with stripped ANSI (shared `strip_ansi` moved from `build_errors.rs`) and a
   tracing-line parser.
6. Editor: turn marks in the gutter (own hatch pattern) and the review bar (editor notification
   strip, as used for other file banners [to verify which component exists]).
7. Error-class mapping table in `agents_text.rs`-like pure code, unit-tested.
8. Arming rule (700 ms) as a small timer in the tray item state.
9. Glyph set: 12 own inline SVGs under `crates/ui` icons, own design (no reference icons for these).

---

## 10 Risks and open questions

1. **Slim may feel like a forced layout (AP-14).** Mitigation: Slim only on the person's action;
   the optional "Fold when nothing needs me" setting is off by default and never unfolds by itself.
   Open: do we want auto-fold at all?
2. **Cross-thread tray could lead to approving the wrong agent.** Mitigation: identity first, the
   arming rule, no reordering under the pointer, Open thread. Needs a usability test with P3 tasks.
3. **No tabs is a break from 1.5.1 and from the reference's AI window.** Users who knew the Agents
   tab must find threads in the switcher. Rule 9: record the deviation as an IMP entry (one surface,
   decisions tray).
4. **Detecting "a question" from ACP agents.** ACP ends a turn with a message; only errors, limits
   and host states are reliable "Needs answer". Should a Ready thread whose last message ends with a
   question count? This entry says no (no guessing); open whether ACP elicitation/requests for input
   exist or are coming [to verify against the protocol].
5. **Reject with a reason** has no protocol field [to verify]; sent as the next prompt, which
   starts a new turn — acceptable?
6. **K-1 / K-2 keyboard approval** needs the Project Owner's decision (changes SPEC-0357
   behaviour 28).
7. **Per-hunk undo from the gutter** conflicts with the host's all-or-nothing undo; phase 2 needs a
   host change with the same "refuse if changed since" rule.
8. **Several chat threads** change SPEC-0138's one-conversation model and the `ai_assistant` tool
   (answers per thread).
9. **Window tests and ids.** Most `agents-*` ids are kept on the moved controls; `ai-tab-chat` and
   `ai-tab-agents` disappear, `agents-list`/`agents-add-area` become `ai-thread-switcher` and
   the setup record. `agents_window.rs` and `ai_assistant_handtests.rs` need rewriting.
10. **Shell-change detection** (VCS status before/after a turn) costs time on large repos; cap and
    say so ("changes by commands not checked: repository too large").
11. **Keymap defaults** ⌃⌥D and ⌃⌥T / Ctrl+Alt+D, Ctrl+Alt+Y must be checked against the ported
    default and macOS keymaps before adoption.

---

## Images

Rendered from the clickable prototype [`prototype/index.html`](prototype/index.html) (open it in a browser; every state is reachable from the switcher bar or by URL hash `#s=<state>&t=light|dark&w=<px>`). Images are 1280 × 800 at 2×, tool window 400 px wide and dark unless named otherwise. They show a design prototype, not the product.

*Rendering `images/01-first-run.png` (local, not in git; regenerate from the prototype): S1*
*S1 — first run: the setup record in the ledger, AI off, Gemini CLI and Codex found, Claude Code offered; composer disabled.*

*Rendering `images/02-chat-only.png` (local, not in git; regenerate from the prototype): S2*
*S2 — chat thread with a local model, empty ledger, offered file chip (dashed, not sent), no agent controls.*

*Rendering `images/03-chat-streaming.png` (local, not in git; regenerate from the prototype): S3*
*S3 — answer streaming into record 3 with an open Rust code block (actions enabled once the fence closes), "writing" state, Stop in the composer, "Latest" strip because the person scrolled up and following paused.*

*Rendering `images/04-agent-working.png` (local, not in git; regenerate from the prototype): S4*
*S4 — gemini-2 working: Did rows with outcomes, folded thought, plan checklist 2 of 5, Changed so far, queued message, Stop turn.*

*Rendering `images/05-agent-question.png` (local, not in git; regenerate from the prototype): S5*
*S5 — Answer item in the tray; composer switched to "Answering gemini-2's question" with focus in the field.*

*Rendering `images/06a-approval-edit.png` (local, not in git; regenerate from the prototype): S6*
*S6 — tray 1 of 2: codex-1 asks to edit src/lexer.rs, diff with +/− signs, scope sentence, sticky Allow once / Reject row.*

*Rendering `images/06b-approval-command.png` (local, not in git; regenerate from the prototype): S6*
*S6 — command approval: exact command and folder, our own risk line "Deletes files: rm -r target", standing-approval footnote.*

*Rendering `images/07-sign-in.png` (local, not in git; regenerate from the prototype): S7*
*S7 — Sign-in item: methods first (first one primary, descriptions beside), reason last in Gemini CLI's words, clamped to two lines.*

*Rendering `images/08-error-model.png` (local, not in git; regenerate from the prototype): S8*
*S8 — codex-1 turn failed: our sentence for gpt-6.2-sol, where the model is set, Choose a model / Open agent-host.toml / Retry / Details; Fix item in the tray.*

*Rendering `images/08b-error-model-details.png` (local, not in git; regenerate from the prototype): S8*
*S8 — Details open in place: the raw message (masked) replaces the summary and is scrolled into view; button reads "Hide details".*

*Rendering `images/09-agent-crashed.png` (local, not in git; regenerate from the prototype): S9*
*S9 — codex-1 stopped (exit 101): one lifted log line, Restart / Open agent log / Copy details; composer explains the agent has stopped.*

*Rendering `images/09b-agent-log.png` (local, not in git; regenerate from the prototype): S9*
*S9 — Agent log sheet: cleaned and masked lines, filter "Errors and warnings / All", Copy all.*

*Rendering `images/10-turn-done.png` (local, not in git; regenerate from the prototype): S10*
*S10 — turn done: Changed with files, command-changed target/, inline "Undo turn 3?" confirmation listing files and limits; footer totals.*

*Rendering `images/10b-review-in-editor.png` (local, not in git; regenerate from the prototype): S10*
*S10 — Review in editor: review bar on top of lexer.rs and hatched turn marks beside the VCS change bars.*

*Rendering `images/11-parallel.png` (local, not in git; regenerate from the prototype): S11*
*S11 — four threads plus chat; Threads popover grouped Needs you / Working / Ready and done / Earlier Claude Code sessions; stripe badge 2.*

*Rendering `images/11b-slim.png` (local, not in git; regenerate from the prototype): S11*
*S11 — slim timeline (44 px): decision count on top, one glyph per thread ordered by urgency, unfold at the bottom.*

*Rendering `images/12a-mode-picker.png` (local, not in git; regenerate from the prototype): S12*
*S12 — mode picker for codex-1 with our label and the agent's name, No questions marked, inline confirmation (pointer only).*

*Rendering `images/12b-model-no-choice.png` (local, not in git; regenerate from the prototype): S12*
*S12 — model popover when Codex offers no model choice: where the model is set and an "Open agent-host.toml" action.*

*Rendering `images/13-narrow-320.png` (local, not in git; regenerate from the prototype): S13*
*S13 — S6 at 320 px: title hidden, sentence-case section labels, "2 wait 1/2", Reject with a reason in "⋯", mode and model merged into one chip.*

*Rendering `images/14-focus-record.png` (local, not in git; regenerate from the prototype): S14*
*S14 — keyboard focus on record 3's header: 2 px focus ring plus the focus bar on the record's left edge.*

*Rendering `images/14b-focus-allow.png` (local, not in git; regenerate from the prototype): S14*
*S14 — focus on Allow once: ring visible, tooltip explains that approving needs a pointer click (Enter/Space refused).*

*Rendering `images/15a-light.png` (local, not in git; regenerate from the prototype): S15*
*S15 — the S11 screen in the light theme.*

*Rendering `images/15b-dark.png` (local, not in git; regenerate from the prototype): S15*
*S15 — the same S11 screen in the dark theme.*

*Rendering `images/16-wide-editor-tab.png` (local, not in git; regenerate from the prototype): §2.6*
*§2.6 — wide layout opened in an editor tab: permanent Threads column, ledger, and the tray as a right column showing both decisions complete.*
