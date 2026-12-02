# AI Chat redesign — entry "Triage"

- **Status:** design proposal (competition entry), not a specification. Nothing here is built.
- **Date:** 2026-12-01 · **Role:** UX design of the entry "Triage"
- **Inputs:** [CURRENT_STATE.md](../../../../research/ai-chat/CURRENT_STATE.md) (CS),
  [PERSONAS.md](../../../../research/ai-chat/PERSONAS.md) (P1–P8),
  [PATTERNS.md](../../../../research/ai-chat/PATTERNS.md) (BP-nn, AP-nn),
  [COMMUNITY.md](../../../../research/ai-chat/COMMUNITY.md) (T1–T13), ADR-0008, ADR-0009,
  [APPLICATION_UI.md](../../../APPLICATION_UI.md), SPEC-0138 v7, SPEC-0357 v4, CLAUDE.md rule 12.
- **Clean room:** layout, wording and icons are our own. No other product's screens were copied;
  patterns are taken only as ideas from the public sources the research cites.

---

## 1. Core idea and why

**Every conversation is a session, and the window has two levels: an inbox of sessions sorted by
"needs you", and the detail of one session.** A plain chat with a model, a hosted ACP agent and a
Claude Code terminal session are all rows of the same inbox, with one fixed status vocabulary, the
time since their state changed, and the one thing they want from the person. Opening a row shows
the session; whatever the session needs from the person stands in one fixed place at the bottom of
the detail, the **decision dock**, where the composer otherwise is.

There are no tabs. "Chat" vs "Agents" disappears as a choice the person has to make before
knowing what they want; it becomes a choice of *what to start* in the **New** menu (BP-01, AP-02).
Configured agents and programs found on this computer live only in that menu, never among
sessions (fixes AP-01).

Why this shape:

| Need | Persona | Pattern | How Triage answers it |
|---|---|---|---|
| See at a glance which agent needs me and since when | P3 Priya | BP-02, BP-03, BP-04 | Inbox grouped *Needs you → Working → Recent*, age on every row, a counter strip in the header |
| Never miss a waiting approval while working elsewhere | P3, P4 | BP-06, AP-13 | Notifications that name the session and what it wants; stripe badge; status bar entry |
| Answer fast, by keyboard | P3, P5 Sam | BP-22, AP-12 | j/k, Enter, one "next that needs you" action, one Escape rule |
| Know exactly what Allow covers; no standing approvals | P4 Jonas | BP-07, BP-11, AP-04 | Dock card with diff/command and a sentence "Allow covers …"; only *once* and *reject* |
| The one thing to do is never buried | P8 Mei | BP-05, AP-08 | The dock: one sentence, then the controls; reasons behind Details; never clipped |
| Chat-only people are not bothered by agents | P1 Lena, P2 Martin, P7 Bernd | BP-14, AP-14 | **Calm rule:** with one session the inbox level is hidden and the window opens straight into it |
| Errors say what happened and what to do | P1, P7, P8 | BP-16, AP-06 | Error cards with one cause sentence, one action, raw text masked under Details |
| Protocol noise out of the conversation | P4, P8 | BP-17, BP-19, AP-07 | Tool rows with human labels, thoughts collapsed, stderr in an Agent log editor tab |

**Calm rule (one agent stays calm).** The inbox level appears only when there are two or more
sessions, or none. With exactly one session the window opens on its detail, the back control is
hidden, and the counter strip shows nothing while nothing needs the person. A second session (a
second chat, or the first agent) makes the inbox appear, announced once ("2 sessions — the list is
now shown").

---

## 2. Information architecture

### 2.1 Structure

```
AI Chat tool window
├── Header (metrics::panel_header): title · counter strip · [+ New ▾] · [⋯]
├── Level 1 — Inbox (shown when sessions ≠ 1)
│   ├── Needs you  (approval, question, sign-in, error; oldest wait first)
│   ├── Working    (newest change first)
│   ├── Recent     (ready, idle, turn ended, stopped, failed-and-seen, chats; newest first, max 20)
│   └── Earlier runs (Claude Code sessions of an earlier run; collapsed)
└── Level 2 — Session detail
    ├── Session bar: ‹ back · status icon · title · state word · age
    │                agent · Mode ▾ · Model ▾ · [Stop] · [⋯]
    ├── Transcript (Feed of Articles; tool rows collapsed; follows newest only at bottom)
    ├── Changes pill ("Session changes: 4 files +22 −5 ›")  — only when there are changes
    └── Decision dock: needs-you card  OR  composer (never both)

New ▾ (popover)                       ⋯ (window menu)
├── Chat with <model>                 ├── Notifications…
├── Agents: Codex, Gemini CLI, …      ├── Show archived sessions
├── Claude Code (Terminal) ›          ├── AI Assistant settings…
├── Found on this computer: … [Add]   └── Agent configuration…
└── Configure agents…
```

Status vocabulary (one per session, same words in UI and MCP; shape first, word second, colour
third — BP-02, AP-16). Icons are our own 16×16 inline SVGs, 1.5 px stroke in `currentColor`:

| Group | State word | Icon (own SVG) | Status sentence pattern |
|---|---|---|---|
| Needs you | **Needs approval** | shield outline with a "!" | "wants to run `cargo test -p core`" / "wants to edit 2 files" |
| Needs you | **Needs answer** | speech bubble with "?" | "asks: Which test runner do you use?" |
| Needs you | **Needs sign-in** | key | "needs you to sign in" |
| Needs you | **Error** | triangle with "!" | "can't use the model gpt-6.2-sol" / "stopped unexpectedly (exit 101)" |
| Working | **Working** | ring with a gap (rotates only when motion is allowed) | "editing src/parser.rs" / "running cargo test (12 s)" / "answering…" |
| Recent | **Ready** | hollow circle | "ready for a task" |
| Recent | **Turn ended** | circle with a check; filled dot when not yet seen | "turn 3 ended · 3 files +24 −6" |
| Recent | **Stopped** | small filled square | "stopped by you" / "ended" |
| Recent | **Failed** | triangle with "!" (muted, after it was seen) | "stopped unexpectedly — seen" |
| Any | **No state** | dashed circle with "?" | "reports no state; are its hooks off?" |

Kind markers next to the agent name: a small `>_` tile for Claude Code (Terminal) ("answer in its
terminal"), a two-line bubble for a plain chat, nothing for hosted ACP agents.

Mapping from today's states (CS §2): Needs input with a sign-in → *Needs sign-in*; Needs input
after an error turn → *Error*; Needs input with an open session and no prompt yet → *Ready* (not
counted, see §10 R3); Idle → *Turn ended* or *Ready*; Done → *Stopped*; Unknown → *No state*.

### 2.2 Inbox at 400 px (S11 content)

Glyphs stand for the icons above: `⛉` approval, `?` answer, `⚿` sign-in, `△` error, `◔` working,
`○` ready, `✓` turn ended, `■` stopped. `▌` is the 2 px left bar of a needs-you row.

```
┌──────────────────────────────────────────────────┐
│ AI Chat   ⛉2  ◔1  ✓1                  [+ New ▾][⋯]│ panel_header, 28 px
├──────────────────────────────────────────────────┤
│ NEEDS YOU · 2                                    │ group label, 11 px caps-free, muted
│▌⛉ Fix flaky test                    Needs approval│ row line 1: icon · title · state word
│▌  Gemini CLI · wants to run cargo test      3 min │ row line 2: agent · sentence · age
│▌? Add DB index                       Needs answer │
│▌  >_ Claude Code · asks in its terminal     1 min │
│ WORKING · 1                                      │
│ ◔ Refactor parser                         Working │
│   Codex · editing src/parser.rs             6 min │
│ RECENT                                           │
│ ✓•Write module docs                   Turn ended │ • = not yet seen
│   Antigravity · 3 files +40 −2             12 min │
│ ○ Explain lifetimes                        Ready  │
│   Chat · qwen3-coder (local)                 1 h  │
│ ▸ Earlier runs (2)                               │
│                                                  │
├──────────────────────────────────────────────────┤
│ j k move · ↩ open · ⌃⌥⇧A next that needs you      │ hint line, muted, hides after 5 uses
└──────────────────────────────────────────────────┘
```

Rows are 44 px (two lines, fixed height, so `uniform_list` fits). A row carries no buttons: one
click or Enter opens it; the context menu (right click, ⇧F10, menu key) offers *Open*, *Stop*,
*Show terminal* (Claude Code), *Archive*, *Copy title*. Stop therefore exists once in the window
(session bar), plus the same action in menus (fixes AP-09 "Stop twice with different rules").

### 2.3 Session detail at 400 px (S6, edit approval)

```
┌──────────────────────────────────────────────────┐
│ AI Chat   ⛉2  ◔1                       [+ New ▾][⋯]│
├──────────────────────────────────────────────────┤
│ ‹  ⛉ Fix flaky test          Needs approval · 3 m│ session bar line 1
│    Gemini CLI · Mode: Asks first ▾ · Model ▾ [Stop]│ line 2 (wraps to 3 lines when narrow)
├──────────────────────────────────────────────────┤
│ You · 10:31                                      │
│ The flaky test in tests/net.rs fails on CI about │
│ one run in ten. Find out why and fix it.         │
│                                                  │
│ Gemini CLI · 10:31                               │
│ ▸ Read tests/net.rs                              │ tool row, collapsed
│ ▸ Searched for "connect_timeout" · 4 hits        │
│ ▸ Thought for 8 s                                │
│ The test races the server start. I'll wait for   │
│ the port before connecting.                      │
├─ decision dock (warning-tinted frame) ───────────┤
│ Gemini CLI wants to edit 1 file          1 of 2 ‹›│ one sentence first
│ Edit  tests/net.rs                        +3 −1   │
│ ┌──────────────────────────────────────────────┐ │
│ │ 41   let srv = spawn();                       ┃│ diff, max 40 % of window,
│ │ 42 − let c = connect(addr);                   ┃│ visible scroll bar
│ │ 42 + wait_for_port(addr, 5s)?;                ┃│
│ │ 43 + let c = connect(addr);                   ┃│
│ └──────────────────────────────────────────────┘ │
│ Allow covers this edit only. It asks again next  │
│ time.                                            │
│ [Allow once]  [Reject…]  [Open in diff viewer]   │
└──────────────────────────────────────────────────┘
```

### 2.4 Inbox and detail at 320 px (S13)

At 320 px: the counter strip drops the words and keeps icon + number; row line 1 drops the state
word (the icon and line 2 carry it; the accessible name keeps the word); the session bar wraps to
three lines; dock buttons stack two per row; New becomes an icon button "+" with tooltip
"New session (Alt+Insert)".

```
┌──────────────────────────────────────┐
│ AI Chat  ⛉2 ◔1 ✓1          [+][⋯]    │
├──────────────────────────────────────┤
│ NEEDS YOU · 2                        │
│▌⛉ Fix flaky test               3 min │
│▌  Gemini CLI · wants to run c…       │
│▌? Add DB index                 1 min │
│▌  >_ Claude Code · asks in te…       │
│ WORKING · 1                          │
│ ◔ Refactor parser              6 min │
│   Codex · editing src/parser…        │
│ RECENT                               │
│ ✓•Write module docs           12 min │
│   Antigravity · 3 files +40 −2       │
└──────────────────────────────────────┘

┌──────────────────────────────────────┐
│ AI Chat  ⛉2 ◔1             [+][⋯]    │
├──────────────────────────────────────┤
│ ‹ ⛉ Fix flaky test             3 min │
│   Gemini CLI · Needs approval        │
│   Mode: Asks first ▾  Model ▾ [Stop] │
├──────────────────────────────────────┤
│ … transcript …                       │
├─ decision dock ──────────────────────┤
│ Gemini CLI wants to run a command    │
│ ┌──────────────────────────────────┐ │
│ │ $ cargo test -p core --          │ │ mono, wraps, never cut
│ │   --test-threads 1               │ │
│ └──────────────────────────────────┘ │
│ in ~/src/demo                        │
│ Allow covers this one run only.      │
│ [Allow once]      [Reject…]          │
│ [Copy command]                       │
└──────────────────────────────────────┘
```

Below 300 px the session bar hides Model behind ⋯ and the dock's secondary actions move into a
"More ▾" button; nothing needs-you is ever hidden.

When opened wide (≥ 720 px, or as an editor tab via ⋯ › *Open in editor area*), the two levels sit
side by side: inbox 280 px on the left, detail on the right. The same components, no new states.

---

## 3. States S1–S15

Wording conventions: sentence case; the agent's name is the subject ("Codex wants…", never
"The agent is needs input"); times as "3 min", "1 h", "10:42"; agent text in the dock and
transcript is plain text, masked, never links (SPEC-0357 behaviour 6).

### S1 First run — assistant off, nothing configured

What is shown (no inbox; a centred welcome in the window body):

```
 Set up AI Chat
 Nothing is sent anywhere until you ask a question.

 Chat with a model
 Ask questions about your code through an OpenAI-compatible
 endpoint, such as Ollama on this computer.
 [Set up chat…]

 Work with a coding agent
 Found on this computer:
   Codex (codex-acp)         [Add]
   Gemini CLI (gemini)       [Add]
 Claude Code is installed.   [Start in terminal…]
 [Configure agents…]
```

- *Set up chat…* opens Settings › Tools › AI Assistant (SPEC-0138 behaviour 1) with the Enable
  box focused.
- *Add* writes the agent into `agent-host.toml` (SPEC-0357 behaviour 3); it keeps `Effect::Trust`
  (pointer only); tooltip "Adds Codex to your agents. Only you can add an agent."
- *Start in terminal…* opens the Claude Code start popover (S12).
- When nothing is found: "No coding agent was found on this computer. [How to add one]" (opens the
  local docs page, not a web link from agent text).
- When AI is switched off but an endpoint exists: "AI Chat is switched off. [Switch on in
  Settings…]".
- Header: no counter strip; New is present but its Chat entry reads "Chat — set up first" (disabled
  with reason).

### S2 Chat only (model configured, no agents)

Calm rule: one session (the chat) — the window opens on its detail.

```
│ AI Chat                                [+ New ▾][⋯]│
├──────────────────────────────────────────────────┤
│ ○ New chat · qwen3-coder (local) ▾               │ session bar, one line; no back, no Stop
├──────────────────────────────────────────────────┤
│ Ask about your code.                             │
│ The open file is offered below; click it to      │
│ include it. + adds more, @ picks a file.         │
├──────────────────────────────────────────────────┤
│ [+] [ stats.py:1-16 ] (dashed = not included)    │
│ Ask a question…                                  │
│ ↩ sends · ⇧↩ new line                    [Send]  │
└──────────────────────────────────────────────────┘
```

- Model chip ▾ opens the model list of the endpoint (S12); "(local)" when the endpoint is on
  localhost, tooltip shows the endpoint (never the key).
- Offered file chip behaves as SPEC-0138 behaviour 9 (dashed until clicked, nothing sent unasked).
- New › *Chat with qwen3-coder* starts a second chat; the old one stays as a Recent row (fixes P1's
  "New Chat clears silently").

### S3 Chat streaming an answer with a code block

- Session bar state: "◔ Answering · 6 s". Composer: field stays editable; button reads **Stop**
  (⌘F2 / Ctrl+F2); hint "Stop: ⌘F2".
- The answer streams under "Assistant · qwen3-coder". A code block shows its header as soon as the
  fence opens: "rust · writing…"; its actions (*Copy*, *Insert at caret*, *Apply…*) appear when the
  block closes, so nothing half-written can be applied.
- Following: the view follows the newest text only while it is at the bottom. If the person
  scrolls up, following pauses and a pill "↓ Latest" appears above the composer (BP-18).
- Screen readers: "Answering" is announced once when it starts, the whole answer once when it is
  complete ("Answer complete, 14 lines, 1 code block"); never per token (BP-21).
- Stop keeps what arrived (SPEC-0138 behaviour 11) and ends with "Stopped by you".

### S4 Agent working (tool calls, thoughts)

```
│ ‹  ◔ Refactor parser                 Working · 6 m│
│    Codex · Mode: Asks first ▾ · Model: set by Codex ⓘ [Stop]│
├──────────────────────────────────────────────────┤
│ Codex · 10:20                                    │
│ ▸ Read src/parser.rs                             │
│ ▸ Edited src/parser.rs                  +12 −4   │ click: opens diff of this edit
│ ▸ Ran cargo check · exit 0 · 9 s                 │
│ ▸ Thought for 14 s                               │
│ Plan  ☑ split tokenizer  ☐ move tests  ☐ docs    │
├──────────────────────────────────────────────────┤
│ ◔ Codex is running cargo test · 12 s             │ progress line (role Status)
│ Ask Codex something…                             │
│ ↩ queues for after this turn · ⌘F2 stops  [Queue]│
└──────────────────────────────────────────────────┘
```

- Tool rows: own icon by ACP kind (read, edit, delete, move, search, run, think, fetch), a human
  title, and a result fragment; expanding shows the tool's input and output (masked, mono,
  collapsed again by Escape) and scrolls it into view while pausing follow (fixes finding e).
- Thoughts are collapsed to "Thought for N s"; a ⋯ › *Show thoughts expanded* view switch exists.
- stderr never appears here; the transcript ends with nothing protocol-like (`tool_call`, `host`
  are never shown as labels).
- The composer stays usable: Enter **queues** one message, shown above the field as "Queued — sends
  when this turn ends · Edit · Remove" (BP-20). Steering is shown disabled with "Codex can't take
  messages during a turn" when the agent does not support it.
- Inbox row: "◔ Refactor parser — Codex · running cargo test · 6 min" (age = time since the state
  became Working; the sentence follows the newest tool row).

### S5 Agent waits for an answer (question)

Dock (replaces nothing — the composer *is* the answer field here, with the question above it):

```
├─ decision dock ──────────────────────────────────┤
│ ? Codex asks                              2 min  │
│ Should the old parse_expr stay as a deprecated   │
│ wrapper, or can I remove it?                     │
│ ┌──────────────────────────────────────────────┐ │
│ │ Your answer…                                 │ │ focused on arrival
│ └──────────────────────────────────────────────┘ │
│ ↩ sends the answer                      [Answer] │
└──────────────────────────────────────────────────┘
```

- Questions longer than 3 lines show the first 3 and *Show all* (expands in place, scrolls into
  view, the dock grows up to 50 % of the window and then scrolls with a visible bar).
- A turn that ended with a refusal or a token limit reads "Codex stopped: it reached its token
  limit for this turn. Ask it to continue or start a new task." with the same field.
- Claude Code (Terminal) variant:
  "**? Claude Code is asking in its terminal** — <its message, masked> · [Show terminal]".
  Show terminal is the primary button and keyboard-reachable (it only shows the terminal tab; the
  answer is given there). The composer is replaced by "Claude Code takes your messages in its
  terminal."
- A Claude Code idle reminder (Notification not of type `permission_prompt`) while the session is
  Ready or Turn ended adds a quiet line to the transcript and does **not** move the row to Needs you
  (fixes CS §4.6 remaining risk 1).

### S6 Approval with diff (edit) and with a shell command

Edit: see wireframe §2.3. Shell command: see §2.4. Rules for both:

- First line: "<Agent> wants to edit N file(s)" / "<Agent> wants to run a command" / "…wants to
  fetch <host>" etc., from the ACP tool kind; then the tool's own title as secondary text, masked.
- The exact object: file path and diff (`diff_lines()`, line numbers, −/+ with both sign and
  colour), or the command in mono with its working folder. Long commands wrap; they are never cut.
- "Allow covers this edit only. It asks again next time." — always present; no other scope exists
  (rule 12; `allow_always` options are never shown, SPEC-0357 behaviour 8).
- "You refused a similar request in this turn." — when SPEC-0348 behaviour 25 marks it.
- Several requests: "1 of 2" with ‹ › (Alt+← / Alt+→); each request is decided separately.
- **Allow once** — primary button, `Effect::Trust`, pointer only (see §4.4). Tooltip: "Only you can
  approve. Click to allow this edit once."
- **Reject…** — opens an inline field "Tell Gemini CLI why (optional)" with [Reject] and
  [Cancel]; Enter rejects. The reason goes to the agent as the reject message (BP-07, IMP
  candidate). Plain *Reject* without reason: ⌥↩ in the field, or Reject with an empty field.
- **Open in diff viewer** — opens the full diff in an editor tab, read-only, so long diffs are
  read at full width; the dock stays.
- **Copy command** — for shell requests.
- After Allow: dock collapses to "Allowed: edit tests/net.rs" for 2 s (announced), the row moves
  to Working. After Reject: "Rejected — reason sent to Gemini CLI".

### S7 Sign-in needed (agent offers methods)

```
├─ decision dock ──────────────────────────────────┤
│ ⚿ Gemini CLI needs you to sign in                │
│ Choose how. Signing in happens in Gemini CLI's   │
│ own browser window; Ferris IDEA never sees your  │
│ password or key.                                 │
│ [Log in with Google]  personal Google account    │ primary = agent's first method
│ [Gemini API key]      key from AI Studio         │ secondary; text = agent's description
│ [Vertex AI]           Google Cloud project       │
│ [AI API Gateway]      your organisation's gateway│
│ ▸ Details (why)                                  │
└──────────────────────────────────────────────────┘
```

- The sentence and the buttons come first; the agent's reason is under Details (collapsed). The
  block is never inside a scroll box; with many methods the list scrolls with a visible bar while the
  sentence stays.
- Each method button: `Effect::Trust`, pointer only; tooltip "Only you can sign in. Click to start
  signing in with Google." The method description is the agent's text (`Offer.description`),
  masked, shown as plain text.
- After a click: state *Working*, dock: "Finish signing in where Gemini CLI opened it. · [Stop]".
  Failed: "Signing in with Google didn't finish: <cause sentence>. Try again or pick another way."
  with the same buttons labelled "Try again: Log in with Google" for the one tried.
- Signed in but no session (SPEC-0348 v3.1): *Error* "Gemini CLI signed in but opened no session.
  [Restart session] ▸ Details".

### S8 Error: model not in plan

Codex answered `gpt-6.2-sol` with "not supported with a ChatGPT account":

```
├─ decision dock ──────────────────────────────────┤
│ △ Codex can't use the model gpt-6.2-sol          │
│ Your ChatGPT account doesn't include it. Codex   │
│ takes its model from its own settings, not from  │
│ Ferris IDEA.                                     │
│ [Open Codex settings]  [Retry with prompt]       │
│ ▸ Details                                        │
└──────────────────────────────────────────────────┘
```

- *Open Codex settings* opens `~/.codex/config.toml` in an editor tab at the `model` key (only for
  known adapters; others get "Change the model in <agent>'s own settings"). If the agent offers a
  model list, the first button is *Choose another model* (opens the Model picker, S12).
- *Retry with prompt* puts the failed prompt back into the composer (not resent automatically).
- *Details* expands **in place of** the explanation (not under it), shows the raw message cleaned of
  ANSI codes and masked, mono, with *Copy*; it scrolls into view; Escape or *Hide details* restores
  the sentence (fixes finding e). Nothing raw is visible before Details is opened.
- Inbox row: "△ Refactor parser — Codex · can't use the model gpt-6.2-sol · 1 min", in Needs you
  until the session is opened once; afterwards it stays visible as Error in the dock but the row
  moves to Recent ("seen").
- The same pattern serves the chat: "qwen3-coder isn't available on localhost:11434. Pull it with
  Ollama or choose another model. [Choose model]"; "Nothing answers at localhost:11434. Is Ollama
  running? [Retry] [Settings…]" (P7).

### S9 Error: agent crashed / stderr

```
├─ decision dock ──────────────────────────────────┤
│ △ Codex stopped unexpectedly                     │
│ The program ended with exit code 101 during      │
│ turn 2. Last error: "panicked at src/conn.rs".   │ one lifted line, masked
│ [Restart session]  [Open agent log]              │
│ ▸ Details                                        │
└──────────────────────────────────────────────────┘
```

- *Restart session* starts a new session of the same agent in its safest mode (never in the mode
  the crashed one had if that was a no-questions mode), links it to this transcript ("Continued
  from Refactor parser") and leaves this transcript readable.
- *Open agent log* opens the **Agent log** of the session as a read-only editor tab
  ("Codex — agent log"): stderr lines with ANSI/OSC stripped, `tracing` lines reduced to time,
  level and message, levels in their own column, JSON pretty-printed on demand, masked, searchable
  with the editor's find. It is also reachable from ⋯ › *Agent log (214 lines, 3 warnings)* for any
  session (BP-17).
- Details: the last 20 cleaned log lines in place of the explanation.
- Changes made before the crash stay listed (S10 card for the interrupted turn, "Turn 2
  interrupted").

### S10 Turn done with changed files and Undo turn

In the transcript, at the end of the turn:

```
│ ✓ Turn 3 ended · 10:42 · 3 files +24 −6          │
│   src/parser.rs              modified  +18 −5    │ click opens diff of the file for this turn
│   src/lexer.rs               modified   +4 −1    │
│   tests/parser_split.rs      added      +2       │
│   [Review changes]  [Undo turn 3…]               │
```

- Above the composer a pill: "Session changes: 4 files +30 −7 ›" opens the IDE diff viewer with
  all changes of the session; a scope switch there: *Turn 3 · Any turn · Whole session* (BP-08).
- *Undo turn 3…* opens an inline confirmation (not a modal):
  "Undo turn 3? Restores 3 files: src/parser.rs, src/lexer.rs, removes tests/parser_split.rs.
  Not undone: commands that ran (cargo test). [Undo turn] [Cancel]". After: "Turn 3 undone — 3
  files restored." When the host refuses: "Can't undo turn 3: src/lexer.rs changed after the turn.
  Nothing was restored."
- Only the newest turn has Undo (host rule, SPEC-0348 behaviour 28); earlier turns have
  *Review changes* only, with the tooltip "Only the newest turn can be undone."
- Inbox row: "✓• Refactor parser — Codex · turn 3 ended · 3 files +24 −6 · 2 min"; the dot (not
  seen) goes when the session is opened. Turn ended is **not** counted as needs you.

### S11 Several agents in parallel

Inbox wireframe §2.2: one working (Codex), one needs approval (Gemini CLI), one turn ended
(Antigravity), one Claude Code terminal session that needs an answer. Additional behaviour:

- Order inside Needs you: oldest wait first, so the most blocked session is answered first and
  "next that needs you" walks the list top to bottom.
- Rows do not jump while the person's focus is in the list: a session that changes group is moved
  only when focus leaves the list or after Enter; meanwhile its icon and sentence update in place
  and a thin "moved" marker shows (prevents mis-opening). Announced: "Fix flaky test needs approval".
- Counter strip: `⛉2 ◔1 ✓1` = needs you, working, turn ended not yet seen. Accessible name:
  "2 sessions need you, 1 working, 1 finished not seen". Clicking the needs-you counter runs
  *Next that needs you*.
- Tool-window stripe button: badge with the needs-you number (warning colour plus the number; no
  badge at 0).
- Status bar entry, only while the AI Chat window is hidden and ≥1 session needs you:
  "⛉ 2 sessions need you" — click opens the window on the next one.
- Notifications (see §5.4): "Gemini CLI · Fix flaky test — wants to run cargo test". One per
  session, replaced on change, removed when answered. Action: *Show* only.

### S12 Mode and model choice

Mode ▾ opens a popover list (not a cycling button; BP-12, AP-05). Our label first, the agent's
own name second:

```
┌ Mode for Codex ─────────────────────────────────┐
│ ✓ Asks first                     Default        │
│   Asks before every edit and command            │
│   Read only                      Read Only      │
│   Looks, never changes anything                 │
│   ⚠ No questions                 Full Access    │
│   Edits and runs commands without asking        │
└─────────────────────────────────────────────────┘
```

- Choosing a mode with fewer questions shows an inline step inside the popover: "Full Access lets
  Codex edit files and run commands without asking you, for this session only. [Switch to Full
  Access] [Cancel]". *Switch* carries `Effect::Trust` (pointer only). The session bar then reads
  "Mode: ⚠ No questions" in the warning colour with the word, and the transcript records "You
  switched Codex to Full Access (no questions)". Never remembered for the next session.
- Sessions start in the agent's safest mode (SPEC-0357 behaviour 30); the transcript says once:
  "Codex started in Default — it asks before changes."
- Claude Code (Terminal): the bar shows the mode Claude Code **reports** ("Mode: Manual"); when it
  differs from the chosen one: "⚠ Mode: Accept edits (you chose Manual)". Mode changes happen in
  Claude Code (Shift+Tab); the popover says so and lists the start modes only for New.
- Model ▾ when the agent offers models: a filterable list (type to filter), current one checked,
  unavailable ones disabled with the reason.
- **Agent offers no model choice:** the bar shows "Model: set by Codex ⓘ" (not a button). Tooltip
  and the popover (Enter/click on it) say: "Codex offers no model choice here. It uses the model in
  its own settings: ~/.codex/config.toml (key model). [Open Codex settings]". For unknown agents:
  "<agent> offers no model choice here. Change it in <agent>'s own settings."
- Chat: Model ▾ lists the endpoint's models, local ones tagged "local"; a change is recorded in
  the transcript ("Now answering with llama3.2"); each answer names its model (BP-13).
- New › *Claude Code (Terminal)* › popover: Mode (Manual — default, Accept edits, Plan), Model
  (optional text field: "empty = Claude Code's default"), [Start in terminal]. No no-questions
  modes are offered (SPEC-0357 behaviour 13).

### S13 Narrow 320 px

See §2.4. Rules: nothing needs-you is truncated without a way to read it in full (rows truncate
line 2 with "…", the dock never truncates); buttons wrap instead of shrinking below 24 px height;
the counter strip keeps icon + number; minimum target 24 × 24 px; no horizontal scroll except
inside code and diff blocks (which show a thin bar and a fade).

### S14 Keyboard focus visible

- Focus ring: 2 px in the theme's focus colour, 1 px inset gap, on buttons, chips, rows, tool rows
  and the dock card. List rows additionally get the selection background, so focus is shape +
  colour (the ring), not colour alone.
- The focused region is named in the hint line ("Inbox", "Transcript", "Decision") for 2 s after a
  region change by key, and announced.
- Allow and Sign-in buttons are focusable for reading (see §4.4); when focused they show the ring
  and the inline text "Click to allow — only you can approve".
- Image S14 shows: inbox row focused, then the dock's Reject… focused with the reason field open.

### S15 Light and dark theme

- All colours from theme tokens (`Ferris IDEA Dark` / `Ferris IDEA Light`, ADR-0018): island
  backgrounds for the session bar and dock, the warning token for needs-you bars and the
  no-questions mode, the error token for Error, the accent for the primary button and focus ring.
- Every status has icon + word, so greyscale still reads (P3 task 1).
- Diff lines: added/removed backgrounds at low alpha plus the + / − sign in the gutter.
- Image pairs for S6 and S11 in both themes.

---

## 4. Keyboard paths

### 4.1 Actions and default shortcuts

All are IDE actions with keymap entries, rebindable; defaults checked as free in the bundled
keymaps (`crates/ui/keymaps`, upstream `d4018fb`) — to be rechecked by the spec.

| Action id (proposed) | Default (Win/Linux · macOS) | Where |
|---|---|---|
| `FerrisIDEA.AiChat` (exists) | unchanged, rebindable | anywhere: open/focus the window |
| `FerrisIDEA.AiNextNeedsYou` | Ctrl+Alt+Shift+A · ⌃⌥⇧A | anywhere in the IDE: opens the window on the oldest session that needs you and focuses its dock |
| `FerrisIDEA.AiNewSession` | Alt+Insert · ⌘N (the IDE's "New…" in a tool window) | in the window: New popover |
| `Stop` (IDE action, reused) | Ctrl+F2 · ⌘F2 | in a session: stops the agent / the answer |
| `FerrisIDEA.AiBackToInbox` | Alt+← · ⌘[ | in a detail |
| `FerrisIDEA.AiPrevNextSession` | Alt+↑ / Alt+↓ · ⌥↑ / ⌥↓ | in a detail: previous/next session in inbox order, without going back |
| `FerrisIDEA.AiOpenChanges` | Ctrl+Alt+D · ⌘⌥D (to verify) | in a session: Session changes |
| `FerrisIDEA.AiFocusComposer` | Tab from the transcript; `/` in inbox/transcript | |
| `FerrisIDEA.AiShowShortcuts` | `?` in inbox/transcript | overlay listing these keys |

Single-letter keys work only where no text field has focus (inbox list, transcript):

| Key | Inbox | Transcript |
|---|---|---|
| j / ↓ , k / ↑ | next / previous row | next / previous entry |
| Enter | open session | expand/collapse entry |
| n | next row that needs you | next session that needs you |
| o | — | open the entry's file or diff |
| Home / End | first / last row | first / newest entry |

### 4.2 Focus order

- Inbox: header (New, ⋯, counters) → list (one Tab stop; arrows/j/k inside) → hint line (not
  focusable).
- Detail: session bar (back, Mode, Model, Stop, ⋯) → transcript (one Tab stop; arrows inside) →
  changes pill → dock or composer.
- On opening a session the focus goes to: the dock's first control for approval (the card itself,
  so it is read first), the answer field for a question, the first sign-in method's *label*
  for a sign-in (read, not pressed), the first action for an error, the composer otherwise.
- After an approval is decided, focus moves to the next request of the same session, else to the
  composer; *Next that needs you* (n / ⌃⌥⇧A) then moves on.

### 4.3 The one Escape rule

Escape does exactly one of these, the first that applies, in every part of the window:

1. close the innermost transient thing: popover, menu, reject-reason field, inline confirmation,
   expanded Details/tool row, shortcuts overlay;
2. in a detail while the inbox exists: go back to the inbox with the session's row focused;
3. otherwise: return focus to the editor (the window stays open; Shift+Escape hides it, as for every
   tool window).

Escape **never stops** an agent or an answer — that is Stop (⌘F2 / Ctrl+F2). This changes today's
chat ("Esc stops", SPEC-0138 behaviour 11) on purpose: one key that means both "stop the work" and
"go back" costs work by accident (AP-12; P2 task 2).

### 4.4 Allow and Sign in by keyboard

Today Allow, Sign in, Add and the switch to a no-questions mode carry `Effect::Trust`: pointer
only, refused to the UI driver and agents (SPEC-0357 behaviours 9, 28). Triage keeps this as the
default and makes the gap honest and navigable:

- The buttons **are** focusable, so a keyboard or screen-reader user reaches them, hears the name,
  and hears "only you can approve; activate with a click". Enter or Space on them does not
  approve; it shows the inline hint "Allow needs a click — keys can't approve." (announced).
- Everything around them is keyboard-complete: reading the diff line by line, Reject with reason,
  Open in diff viewer, Copy command, Stop.

Why not simply allow Enter: a key event in the window cannot be told apart from one an agent sends
through the UI driver or the OS; a pointer-only rule at least keeps the in-process driver out.
(Note: a computer-use agent can still click; that is a limit of the pointer rule too.)

**Proposal for the Project Owner (open question Q1):** an opt-in *presence-checked approval*
for keyboard and screen-reader users. ⌥↩ on a focused Allow/Sign-in opens the operating system's
own authentication prompt (macOS LocalAuthentication: Touch ID or account password; Windows Hello;
on Linux polkit), naming the action: "Ferris IDEA: allow Gemini CLI to run `cargo test -p core`
once". Only after the OS confirms is the request allowed. The prompt is outside the GPUI semantic
tree, so neither the UI driver nor an agent can answer it. This is *stronger* than a click, and it
serves P5. Off by default; switched on only in Settings by the person (Trust). Until decided,
Allow stays pointer-only.

---

## 5. Accessibility

### 5.1 Roles and names (semantic tree, ADR-0027)

| Element | Role | Accessible name / value |
|---|---|---|
| Counter strip | `Status` | "2 sessions need you, 1 working, 1 finished not seen" |
| Inbox | `List`, name "Sessions, 2 need you" | |
| Group label | `Heading` level 3 | "Needs you, 2" |
| Row | `ListItem`, `.selected()` | "Fix flaky test, Gemini CLI, needs approval, wants to run cargo test, 3 minutes" |
| Back | `Button` | "Back to sessions" |
| Session bar | `Toolbar` | "Fix flaky test" |
| Mode / Model | `Button` + `.expanded()`; popover `MenuListPopup` of `MenuItem`s | value "Asks first (Default)"; "No questions (Full Access), warning" |
| Transcript | `Feed` | "Conversation with Gemini CLI" |
| Message | `Article` | "You, 10:31" / "Gemini CLI, 10:31" |
| Tool row | `Button` + `.expanded()` inside the article | "Ran cargo check, exit 0, 9 seconds" |
| Decision dock | `Region` named by its first sentence, `.alert` on arrival | "Gemini CLI wants to edit 1 file" |
| Diff | `Table` of rows; each row "line 42, removed: let c = connect…" | |
| Allow once | `Button`, effect `Trust` | "Allow once — only you can approve" |
| Agent log tab | editor, read-only | "Codex — agent log" |

Test ids: existing `agents-*`/`ai-*` ids are kept where the element survives (CS §3.5) —
`agents-allow-…`, `agents-reject-…`, `agents-sign-in-<i>`, `agents-mode`, `agents-model`,
`agents-undo`, `ai-question`, `ai-send`, `ai-stop`, `ai-error`. New: `ai-inbox`,
`ai-inbox-row-<session>`, `ai-counter-needs`, `ai-back`, `ai-dock`, `ai-dock-text`,
`ai-new`, `ai-new-<kind>`, `ai-changes-pill`, `ai-agent-log`.

### 5.2 Live announcements (each once)

- A session enters Needs you while not visible: "Gemini CLI, Fix flaky test, needs approval"
  (polite). While the session is open: the dock region is an alert (assertive) once.
- Chat answer complete: "Answer complete" + length summary. Error: the first sentence of the error.
- Turn ended: "Codex turn 3 ended, 3 files changed" (polite, only when the session is open or the
  setting "announce finished turns" is on).
- Never announced: tokens, ages ticking, Working sub-steps (available on demand in the row name).

### 5.3 Contrast and not colour-only

- Text ≥ 4.5:1, icons and focus ring ≥ 3:1 against island backgrounds in both themes (values to be
  measured with the SPEC-0060 contrast tool).
- Status = icon shape + word (+ colour). Needs-you = left bar + group heading + icon. No-questions
  mode = ⚠ + words "No questions". Diff = sign + colour. Unread = dot + bold title.
- Motion: the Working ring rotates only when the OS does not ask for reduced motion; otherwise it
  is static with the word.

### 5.4 Notifications (BP-06)

| Event | IDE focused, session visible | IDE focused, session not visible | IDE not focused |
|---|---|---|---|
| Needs you (approval, answer, sign-in, error) | dock only | IDE balloon "Gemini CLI · Fix flaky test — wants to run cargo test" [Show] | OS notification, same text, click opens the session |
| Turn ended | transcript | badge/dot only | OS notification if "turn ended" switch is on (off by default) |

Settings (⋯ › Notifications…): *Needs you* on/off (default on), *Turn ended* (default off),
*Sound* (default off). Notifications never contain Allow, never the diff, and mask the command
like the dock.

---

## 6. Security behaviours (rule 12)

1. **Approvals are once or reject.** No "always", no "this session", no timer, no default button
   that Enter would press. `allow_always` options are never shown or sent (SPEC-0357 behaviour 8).
2. **Person-only controls** keep `Effect::Trust`: Allow once, sign-in methods, Add (found agent),
   switching to a mode without questions, and the presence-check setting of §4.4. Notifications,
   the counter strip and *Next that needs you* only navigate; they never answer.
3. **Safe start:** every hosted session starts in the agent's safest mode (SPEC-0357 behaviour 30);
   Restart after a crash also starts safe; Claude Code is started only in Manual, Accept edits or
   Plan.
4. **Fewer-questions modes are explicit and loud:** chosen only through the Mode list with an
   inline confirmation, labelled "⚠ No questions" wherever the mode is shown (bar, row line 2,
   MCP), recorded in the transcript, never remembered.
5. **Agent text is untrusted:** shown as plain text, never links or markup, secrets masked
   (SPEC-0313 behaviour 6) — in the transcript, dock, row sentences, notifications, Details and the
   agent log. A path in agent text opens a file only when it resolves inside the project.
6. **Secrets never shown:** endpoint tooltips show host and port only; keys only as "key stored";
   sign-in says Ferris IDEA never sees the password.
7. **Approval shows exactly what is approved:** full command (never cut), working folder, full diff
   reachable (Open in diff viewer), and a "covers" sentence.
8. **Undo is confirmed and honest:** lists what it restores and what it can't.
9. **The chat sends nothing unasked:** offered file chip stays dashed until clicked; queued
   messages are visible and removable before they are sent.
10. **Notifications leak little:** the command is masked as in the window; the OS notification
    text can be shortened to "needs approval" by setting (open question Q5).

---

## 7. MCP tools (ADR-0008)

Every new control maps to a tool; person-only actions stay refused over MCP.

| Control / need | Tool | New or existing | Right / effect |
|---|---|---|---|
| Inbox: sessions of all kinds with state, needs-you kind, sentence, since, seen, order; counters | **`ai_sessions`** (read) | new | none |
| View state: level, selected session, open popover, expanded entries, follow paused | `ai_sessions` (`view: true`) | new | none |
| Open a session, back to inbox, next that needs you, archive, mark seen | **`ai_session_navigate`** | new | none (view only; never answers) |
| New › Chat with model | `ai_sessions` lists chats; starting a chat by MCP stays refused (SPEC-0138 behaviour 6) | existing rule | — |
| New › agent / Restart session | `agent_host_start` (+ `restart_of: <id>`, always safe mode) | extend | `agents` |
| New › Claude Code (Terminal), Continue, Stop, Undo turn | **`terminal_agent`** (`start`, `continue`, `stop`, `undo_turn`, `show`) | new (closes CS §5 gap) | `agents`, `Run` effect for start/continue |
| Composer prompt and queue | `agent_host_prompt` (+ `queue: true`, list/remove queued) | extend | `agents` |
| Reject with reason | `agent_host_respond` (+ `reason`) ; Allow stays refused | extend | `agents` |
| Mode list / Model list, "set by agent" explanation | `agent_host_list` (+ `model_source`: `agent_list` \| `agent_settings` with `settings_hint`) ; `agent_host_configure` | extend | `agents`; switching **to** a no-questions mode refused (Trust) |
| Session changes, any turn | `agent_host_changes` (+ `turn`, `scope: turn\|session`) | extend | `agents` for undo |
| Agent log | `agent_host_read` (+ `stream: conversation\|log`, cleaned, masked) | extend | `agents` |
| Error class and action (S8, S9) | `agent_host_list` / `ai_assistant` (+ `error: {class, sentence, action}`) | extend | none |
| Notifications settings | **`ai_notifications`** (read; write needs `settings`) | new | `settings` |
| Presence-checked approval setting | readable in `ai_notifications`/`ai_assistant`; not writable over MCP | new (if Q1 accepted) | Trust |
| Window show/move | `tool_windows` | existing | per change |

---

## 8. Hand test 220 findings — how each is solved

| Finding (CS §4) | Triage solution |
|---|---|
| **Overall:** window "absolutely confusing", Agents tab mixes configured, found, running, finished | No tabs. Inbox holds only sessions, grouped by what they need; configured and found agents live only in New; one detail per session with one place for decisions. |
| **(e)** Details only changes the label | Details replaces the summary in place, scrolls into view and pauses following; stderr is not in the transcript, so there are no rows of near-identical Details. Window test: raw node inside the visible bounds and text differs from summary. |
| **(d)** raw stderr with ANSI and JSON | stderr goes to the Agent log editor tab, cleaned (ANSI/OSC stripped, `tracing` lines reduced), masked; only an ERROR line is lifted into an Error dock (S9). |
| **(c)** no model choice, no explanation | Model line always present: list when offered, else "Model: set by Codex ⓘ" with where and *Open Codex settings*; S8 maps the plan error to a sentence and that action. |
| **(f)** "30 column 25" overlapping "Mode: Default" | Mode/Model moved into the session bar at the top; the dock is at the bottom, grows to a cap and then scrolls with a visible bar; reasons are 2–3 lines with Details; nothing clips. Bounds test: dock text inside dock, dock not intersecting the bar. |
| Sign-in buttons hard to find | Dock sentence "Gemini CLI needs you to sign in" first, methods as primary/secondary buttons with descriptions, reason under Details, never in a scroll box; *Next that needs you* lands there; tooltip explains the click. |
| Card stays "Working" (Claude Code) | Age on every row and in the bar ("Working · 42 min") makes staleness visible; Idle reminders don't promote to Needs you; the registry is polled by the workbench, not the view (§9). |
| Codex started in Full Access (fixed) | Kept: safe start, also on Restart; no-questions only via the confirmed Mode list. |
| Raw JSON in the card | All row sentences, dock text and transcript go through `readable()`; raw only under Details. |
| Escape differs between tabs (CS §1.3) | One Escape rule (§4.3) everywhere; Stop moved to ⌘F2. |
| Same-looking buttons (Allow looks like Start) | Primary button for the dock's main action; Allow has the Trust tooltip; Start lives only in New. |
| Reason shown three times | Reason once, in the dock; the row has a sentence of ≤ 60 chars; the transcript no longer repeats the state. |

---

## 9. GPUI feasibility notes

Reused (CS §3):

| Part | Building block |
|---|---|
| Header with counters | `metrics::panel_header`, `panel_title`, `header_button`; counters as small icon+text buttons with `Tipped` |
| Inbox | `gpui::uniform_list` (fixed 44 px rows) + `list_nav.rs` for arrows/Home/End/Page; j/k/n added in the list's `on_key_down` |
| New, Mode, Model popovers | `deferred(anchored())` + `metrics::menu_frame`/`menu_item`, `popup_place` helpers |
| Session bar | flex row; `metrics::button` (primary for dock actions) |
| Transcript | existing Markdown renderer (`ai_markdown`, `code_block`), chat bubbles; `ScrollHandle::scroll_to_item` for "scroll into view" and follow pause |
| Diff in dock | `diff_lines()` + `scroll_bar::vertical` for the visible bar |
| Tooltips | `Tipped` (`tip`, `tip_text`) — finally used in the agent views |
| Semantics | `Semantics::new(Role::…)`, roles `Feed`, `Article`, `Region`, `Toolbar`, `Status`, `MenuListPopup` exist in accesskit |
| Changes | IDE diff viewer (`diff_view.rs`), `agent_host_changes` |
| Agent log | read-only editor tab (as other consoles), `strip_ansi` moved from `build_errors.rs` into a shared helper |

New work:

- **One session model** over chat conversations, hosted agents and terminal sessions
  (a `Session` enum with a common `state()`, `since()`, `sentence()`, `seen`), and a workbench-level
  poller for the terminal registry (fixes CS §4.6 risk 3).
- **Own status icons** (10 SVGs, 16 px, `currentColor`) under `assets/icons/ferris-idea/ai/`,
  recorded as own work.
- **Age ticker:** a `cx.spawn` timer every 15 s that re-renders ages only (no announcements).
- **Stripe badge** on the tool-window button and a **status bar entry** — to verify whether
  `tool_windows.rs` supports badges; if not, a small addition to the stripe button render.
- **Notifications:** IDE balloon exists in the workbench (to verify the API); OS notifications per
  platform are new.
- **Variable-height transcript virtualisation** for long sessions (BP-24); `uniform_list` does not
  fit; a first version can stay non-virtualised with collapsed tool rows.
- **Queue** of one or more prompts per session in the host.
- **Presence-checked approval** (only if Q1 is accepted): native LocalAuthentication / Windows
  Hello / polkit call outside GPUI.
- **Side-by-side wide layout** (≥ 720 px): a flex row switch on the measured width.

---

## 10. Risks and open questions

Risks:

- **R1 Two levels cost a click** for people who live in one agent. Mitigation: calm rule, Alt+↑/↓
  between sessions without going back, side-by-side when wide.
- **R2 Rows moving while reading** (re-sorting). Mitigation: no re-sort while focus is in the list
  (S11).
- **R3 "Ready" not counted as needs you** deviates from SPEC-0357 behaviour 10 (a fresh session
  waiting for its first prompt counts today). Reason: the person just started it; counting it
  trains people to ignore the badge. Needs a spec change and an IMP entry.
- **R4 Escape no longer stops the chat answer** — a change of SPEC-0138 behaviour 11; users of the
  old chat may press Escape and see the answer continue. Mitigation: hint "Stop: ⌘F2" in the
  composer while answering, for the first weeks also a one-time hint when Escape is pressed while
  answering.
- **R5 Agent log in an editor tab** opens a tab the person did not ask for in their editor area
  (AP-14 risk). It opens only on explicit click.
- **R6 Error "seen" semantics:** an Error leaves the Needs you group after the session was opened,
  even if not fixed. Acceptable because the dock still shows it; to be checked in a hand test with
  P3.
- **R7 Shortcut defaults** may collide with plugins or future keymap ports.

Open questions (for PO-STATUS):

- **Q1** Presence-checked keyboard approval (§4.4): accept as opt-in, or keep pointer-only?
- **Q2** Default for OS notifications for *Needs you* while the IDE is not focused: on (proposed)
  or off?
- **Q3** Should earlier turns get Undo (needs host support for restoring non-newest turns)?
- **Q4** Archive policy: keep Recent at 20 rows and archive older automatically, or keep everything
  until the person archives?
- **Q5** OS notification content: full sentence (proposed) or only "needs approval" for privacy on
  shared screens?
- **Q6** Does ACP offer models in fields other than `availableModels` (session configuration
  options)? CS §4.3 marks this to verify.
- **Q7** Queue while working: one queued message, or a list?

IMP candidates (rule 9): needs-you inbox with jump action and named notifications; reject with
reason; agent log out of the conversation; honest undo scope; one Escape rule separate from Stop;
presence-checked approval (if Q1 accepted).

---

## Images

Rendered from the clickable prototype [`prototype/index.html`](prototype/index.html) (one
self-contained file, no network; every state by button or URL hash `#s=<state>&t=light|dark&w=<px>`)
with headless Chrome at 1280 × 800, scale 2. They are design mock-ups, not screenshots of the
product. The tool window is 400 px wide unless stated.

*Rendering `images/01-first-run-off.png` (local, not in git; regenerate from the prototype): S1 first run*
S1 — nothing configured: chat set-up, agents found on this computer with *Add* (person only), Claude Code start.

*Rendering `images/02-chat-only-calm.png` (local, not in git; regenerate from the prototype): S2 chat only*
S2 — calm rule: one chat session opens straight into its detail; no back, no counters; the offered file chip is dashed.

*Rendering `images/03-chat-streaming-code.png` (local, not in git; regenerate from the prototype): S3 streaming*
S3 — answer streaming: "Answering · 6 s", code block header "rust · writing…" without actions, composer button is Stop (⌘F2).

*Rendering `images/04-agent-working.png` (local, not in git; regenerate from the prototype): S4 agent working*
S4 — Codex working: collapsed tool rows with human labels, thought collapsed, plan, progress line and one queued message.

*Rendering `images/05-agent-question.png` (local, not in git; regenerate from the prototype): S5 question*
S5 — Codex asks: the question and the answer field form the decision dock.

*Rendering `images/05b-claude-code-asks-in-terminal.png` (local, not in git; regenerate from the prototype): S5b Claude Code asks*
S5 variant — Claude Code asks in its terminal: *Show terminal* is the primary action; the composer is replaced.

*Rendering `images/06a-approval-edit-diff.png` (local, not in git; regenerate from the prototype): S6 edit approval*
S6 edit — "Gemini CLI wants to edit 1 file", diff with signs and colours, "Allow covers this edit only", 1 of 2.

*Rendering `images/06b-approval-shell-command.png` (local, not in git; regenerate from the prototype): S6 command approval*
S6 command — full command wrapped between arguments, working folder, Reject… reason field open.

*Rendering `images/07-sign-in-methods.png` (local, not in git; regenerate from the prototype): S7 sign-in*
S7 — sign-in sentence first, the agent's four methods as buttons with their descriptions, reason under Details.

*Rendering `images/08-error-model-not-in-plan.png` (local, not in git; regenerate from the prototype): S8 model error*
S8 — "Codex can't use the model gpt-6.2-sol": cause sentence, *Open Codex settings*, *Retry with prompt*; raw text hidden.

*Rendering `images/08b-error-model-details-open.png` (local, not in git; regenerate from the prototype): S8 details open*
S8 Details — the raw message (masked) replaces the explanation in place, with Copy and Hide details.

*Rendering `images/09-agent-crashed.png` (local, not in git; regenerate from the prototype): S9 crash*
S9 — "Codex stopped unexpectedly", exit code and one lifted line; the cleaned agent log opens as a read-only editor tab.

*Rendering `images/10-turn-done-undo.png` (local, not in git; regenerate from the prototype): S10 turn ended*
S10 — turn card with changed files, inline Undo confirmation naming what is restored and what is not; Session changes pill.

*Rendering `images/11-parallel-inbox.png` (local, not in git; regenerate from the prototype): S11 inbox*
S11 — inbox grouped Needs you / Working / Recent with age and one sentence per row; counter strip and stripe badge.

*Rendering `images/11b-parallel-wide.png` (local, not in git; regenerate from the prototype): S11 wide*
S11 at 800 px — inbox and detail side by side, same components.

*Rendering `images/12a-mode-picker.png` (local, not in git; regenerate from the prototype): S12 mode*
S12 mode — list with our label and the agent's name; "No questions" needs an inline confirmation for this session only.

*Rendering `images/12b-model-set-by-agent.png` (local, not in git; regenerate from the prototype): S12 model set by agent*
S12 model — "Model: set by Codex ⓘ" explains where the model is set and offers *Open Codex settings*.

*Rendering `images/13-narrow-320.png` (local, not in git; regenerate from the prototype): S13 320 px inbox*
S13 inbox at 320 px — state words drop from line 1, New becomes "+", nothing needs-you is hidden.

*Rendering `images/13b-narrow-320-command.png` (local, not in git; regenerate from the prototype): S13 320 px approval*
S13 approval at 320 px — session bar on three lines, dock buttons two per row, command never cut.

*Rendering `images/14-keyboard-focus-row.png` (local, not in git; regenerate from the prototype): S14 focused row*
S14 — focused inbox row: ring plus selection background; the hint line names the region ("Inbox").

*Rendering `images/14b-keyboard-focus-allow.png` (local, not in git; regenerate from the prototype): S14 focused Allow*
S14 — focused Allow once: ring and the inline text that only a click approves.

*Rendering `images/15a-light-approval.png` (local, not in git; regenerate from the prototype): S15 light approval*
S15 — edit approval in the light theme.

*Rendering `images/15b-light-inbox.png` (local, not in git; regenerate from the prototype): S15 light inbox*
S15 — inbox in the light theme.

*Rendering `images/icons-status-set.png` (local, not in git; regenerate from the prototype): Status icons*
The ten own status icons at 16 and 32 px in both themes.
