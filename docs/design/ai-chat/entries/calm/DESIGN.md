# AI Chat redesign — entry "Calm"

- **Status:** design entry for the AI Chat redesign competition (not a specification, not a
  decision). Written 2026-12-01 against v1.5.1 (`947a04934`).
- **Role:** UX design. Inputs: [CURRENT_STATE](../../../../research/ai-chat/CURRENT_STATE.md),
  [PERSONAS](../../../../research/ai-chat/PERSONAS.md) (P1–P8),
  [PATTERNS](../../../../research/ai-chat/PATTERNS.md) (BP-nn, AP-nn),
  [COMMUNITY](../../../../research/ai-chat/COMMUNITY.md) (T1–T13, R1–R13), ADR-0009,
  `docs/design/APPLICATION_UI.md`, SPEC-0357 v4, SPEC-0138 v7.
- **Clean room:** no other product's look is copied. Wording, icons and layout are this entry's own;
  patterns are cited by id only. Icons are simple inline SVG drawn for this entry (§3.0).
- **Hand-off:** images in [Images](#images) are rendered from the clickable prototype in `prototype/`.

---

## 1. Core idea and why

**One input field, one conversation, one sentence of status.** The window stops being two products
(Chat tab, Agents tab) and becomes a single conversation surface. Who answers — the chat model or a
coding agent — is a choice in the composer, like choosing a recipient. Everything advanced (modes,
models, raw details, the agent log, the list of other conversations) stays out of sight until it
matters, and then appears exactly where the person is looking.

Four rules carry the design:

1. **Ask first, configure later.** The empty window is a question field with a short onboarding,
   not a configuration page. Setting things up happens through one guided step at the moment it is
   needed (S1, S7).
2. **Say it in one sentence.** Every state is one plain sentence with a subject and a verb —
   "Codex is editing 2 files…", "Gemini CLI needs you to sign in", "Codex can't use gpt-6.2-sol
   with your ChatGPT account". No state words without a subject, no protocol names (AP-07, BP-19).
3. **What needs you sits where you type.** A request (question, approval, sign-in, error fix) is a
   card pinned directly above the field, with one primary action. It is never inside a scroll box
   without a bar and never repeated elsewhere (BP-05, AP-08, AP-09).
4. **Many agents, one calm surface.** Other conversations are not drawn side by side. They live
   behind a conversation switcher in the header, and only the ones that need the person surface as
   one line under the header (BP-03). Ten agents look like one line, not ten cards.

**Why this fits the personas.**

| Persona | What Calm gives them | Patterns |
|---|---|---|
| P1 Lena (beginner) | First screen says whether AI works and the one next step; no "ACP", "mode", "context" before she needs them | BP-14, BP-16, T8, T9 |
| P2 Martin (sceptic) | The chat never shows agent machinery unless he picks an agent; nothing is sent or applied without him; Escape returns to the editor | AP-02, AP-14, BP-22 |
| P3 Priya (3 agents) | Needs-you line and a sorted switcher, status + age per conversation, stripe badge, jump key | BP-02, BP-03, BP-04, BP-06 |
| P4 Jonas (security) | Safe start mode stated once, mode chip always visible for agents, approvals once-only, honest undo scope, agent log outside the conversation | BP-07, BP-09, BP-11, BP-17, AP-04 |
| P5 Sam (screen reader) | One Escape rule, a real tab order, announcements once per event, readable requests | BP-21, BP-22 |
| P6 Aylin (SQL) | Same composer, database object as context chip, approvals show the statement and mark writes | BP-15, BP-07 |
| P7 Bernd (Ollama) | "Answers: llama3.1 · on this computer" in the composer, distinct errors for "not running" and "model missing" | BP-13, BP-16 |
| P8 Mei (from another tool) | Agent choice where she types, sign-in card first, model explained when the agent offers none | BP-01, BP-05, BP-12 |

**What Calm is not.** It is not a dashboard of agents (that would be AP-01 again) and not an
autonomy-first surface (AP-04). A person who wants a wide multi-agent overview can open the
conversation list as an editor tab (§2.4), but the tool window never turns into one by itself
(AP-14).

---

## 2. Information architecture

### 2.1 Parts, top to bottom

| # | Part | Always? | Content |
|---|---|---|---|
| A | Header (`metrics::panel_header`) | yes | Title "AI Chat"; conversation switcher (title of the current conversation, ▾, needs-you count); New conversation (+); More (⋯) |
| B | Needs-you line | only when another conversation needs the person | One line: icon, "Gemini CLI needs your approval", "+1 more", Go |
| C | Conversation | yes | Messages, answers, collapsed step groups, turn summaries; or the onboarding when empty |
| D | Status sentence | only while something happens or failed | One sentence, age, the one control (Stop) |
| E | Request card | only when the current conversation needs the person | Question, approval, sign-in or error fix; one primary action |
| F | Composer | yes (replaced by E only for sign-in, BP-14) | Context chips, field, "Answers:" chip, mode chip (agents with modes only), + attach, Send/Stop |

There are no tabs. Chat and agents share parts C–F (one conversation component, AP-02).

### 2.2 Wireframe at 400 px (agent conversation, working)

```
┌──────────────────────────────────────────────────────────┐
│ AI Chat   Fix the parser · Codex ▾  ①       [+]  [⋯]    │ A  header, ① = 1 other needs you
├──────────────────────────────────────────────────────────┤
│ ◆ Gemini CLI needs your approval              [Go] [×]   │ B  needs-you line (other convo)
├──────────────────────────────────────────────────────────┤
│                         ┌────────────────────────────┐   │
│                         │ Fix the off-by-one in the  │   │ C  your message (right)
│                         │ tokenizer      ▣ lexer.rs  │   │
│                         └────────────────────────────┘   │
│ Codex                                                    │
│ I'll look at how tokens are counted first.               │
│ ▸ Read 3 files · searched once              10:14        │    collapsed step group
│ The loop stops one character early because …            │
│                                                          │
│                                                          │
├──────────────────────────────────────────────────────────┤
│ ◌ Codex is editing src/lexer.rs…  0:42          [Stop]   │ D  status sentence
├──────────────────────────────────────────────────────────┤
│ ┌──────────────────────────────────────────────────────┐ │ F  composer
│ │ Add a follow-up for Codex… (sent after this turn)    │ │
│ │                                                      │ │
│ └──────────────────────────────────────────────────────┘ │
│ [+] [Answers: Codex ▾] [⛉ Asks before changes ▾]   [↑]   │
└──────────────────────────────────────────────────────────┘
```

### 2.3 Wireframe at 320 px (same state)

At 320 px every label keeps its words but chips shorten; nothing overlaps and nothing scrolls
sideways except code and diff lines.

```
┌──────────────────────────────────────────────┐
│ AI Chat  Fix the parser ▾ ①     [+] [⋯]      │ title ellipsised; agent name in tooltip
├──────────────────────────────────────────────┤
│ ◆ Gemini CLI needs approval      [Go]        │ × moves into the switcher
├──────────────────────────────────────────────┤
│            ┌─────────────────────────────┐   │
│            │ Fix the off-by-one in the   │   │
│            │ tokenizer       ▣ lexer.rs  │   │
│            └─────────────────────────────┘   │
│ Codex                                        │
│ I'll look at how tokens are counted first.   │
│ ▸ Read 3 files · searched once               │ time moves to tooltip
│ The loop stops one character early …         │
├──────────────────────────────────────────────┤
│ ◌ Codex is editing src/lexer.rs…   [Stop]    │ age moves to tooltip; wraps to 2 lines max
├──────────────────────────────────────────────┤
│ ┌──────────────────────────────────────────┐ │
│ │ Add a follow-up for Codex…               │ │
│ └──────────────────────────────────────────┘ │
│ [+] [Codex ▾] [⛉ Asks ▾]               [↑]   │ "Answers:" prefix and mode words shorten
└──────────────────────────────────────────────┘
```

Shortening order below 360 px (each step only when the row does not fit): drop "Answers:" prefix →
mode chip shows icon + first word ("Asks", "Read only", "No questions" never shortens below
"No questions") → the switcher drops the agent name → the needs-you line drops "your". The
accessible names never shorten.

### 2.4 Wider (≥ 640 px, or opened as an editor tab)

From 640 px the conversation switcher can be pinned open as a left column (More › Show
conversations beside), the same rows as the popover (§3, S11). In an editor tab
(More › Open in editor tab) the layout is the same as the pinned column; the tool window keeps
working independently. Neither happens unless the person chooses it (AP-14).

### 2.5 Conversation model

- A **conversation** has one answerer: the chat (with a model of the configured endpoint) or one
  agent session (hosted ACP agent or Claude Code in its terminal). The title is the first line of the
  first message (masked, ≤ 60 characters), editable by double-click.
- **Changing the chat model** inside a chat conversation continues it and leaves a line in the
  conversation: "From here on: qwen2.5-coder (on this computer)" (BP-13).
- **Choosing an agent** for a conversation that already has messages starts a new conversation; the
  popover says so on the row ("starts a new conversation"). The earlier chat can be offered as a
  context chip ("This chat (12 messages)") — offered, dashed, not sent until clicked (SPEC-0138
  behaviour 9 extended).
- **Agents are started by sending**: choosing Codex and pressing Send starts the agent (if not
  running), waits for its session and sends the message. No separate Start button exists for the
  person; the configured list is the "Answers:" popover (BP-01).
- **Where things live** (replaces the Agents tab's four lists, AP-01):

| Today (1.5.1) | In Calm |
|---|---|
| Running agents list | Conversation switcher (popover, sorted needs-you first) |
| Earlier Claude Code sessions with Continue | Switcher, section "Earlier", action Continue |
| Configured agents with Start | "Answers:" popover, section Agents |
| Claude Code (Terminal) with mode/model/Start | "Answers:" popover row "Claude Code (in terminal)"; mode chip and model in the popover |
| Found on this computer with Add | "Answers:" popover footer "Set up an agent found on this computer…" → setup card in the conversation |
| Config problem | Setup card / error card with one fix action ("Open agent-host.toml") |
| Note line | Status sentence (D) for transient facts; a line in the conversation for lasting facts |

---

## 3. States S1–S15

### 3.0 Shared vocabulary and icons

**Status vocabulary (BP-02).** Exactly these, same words in the UI, in `agent_host_list` and in
announcements. The person-facing sentence always names the answerer.

| State | Icon (own SVG, shape differs) | Sentence pattern (examples) |
|---|---|---|
| Working | open ring with a gap (static; a slow turn only when motion is allowed) | "Codex is reading files…", "Codex is editing 2 files…", "Codex is running a command…", "Llama is answering…" |
| Needs input | speech bubble with a dot | "Codex asks you a question" |
| Needs approval | diamond with a vertical bar | "Codex wants to change 2 files", "Codex wants to run a command" |
| Needs sign-in | key outline | "Gemini CLI needs you to sign in" |
| Idle | hollow circle | "Codex is ready for your next message" (shown only in the switcher, never as a status sentence) |
| Done (turn) | circle with a tick | "Codex finished · 2 files changed" |
| Failed | triangle with an exclamation bar | "Codex can't use gpt-6.2-sol…", "Gemini CLI stopped unexpectedly" |
| Stopped | filled square | "You stopped Codex" |
| Unknown | circle with a question mark | "Claude Code hasn't reported anything for 30 s" |

Example SVG (16×16, `currentColor`, 1.5 px stroke; the UI designer draws the full set in this
style):

```svg
<!-- Needs approval: diamond with bar -->
<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5">
  <path d="M8 1.75 14.25 8 8 14.25 1.75 8Z"/><path d="M8 5v3.5"/><circle cx="8" cy="11" r=".6" fill="currentColor"/>
</svg>
<!-- Working: ring with a gap -->
<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5">
  <path d="M8 2.25A5.75 5.75 0 1 1 2.25 8"/>
</svg>
<!-- Mode "asks before changes": shield outline -->
<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5">
  <path d="M8 1.75 13.25 3.5v4c0 3.2-2.3 5.6-5.25 6.75C5.05 13.1 2.75 10.7 2.75 7.5v-4Z"/>
</svg>
```

Further own icons: answerer marks (chat = two overlapping bubbles; agent = a small hex nut;
terminal agent = a prompt chevron `>_`), step kinds (read = open page, edit = pencil, run = chevron,
search = lens, think = small cloud, fetch = arrow into tray), undo (curved arrow back).

**Colours.** From the active theme (Ferris IDEA Dark/Light, ADR-0018): accent for focus, primary
buttons and the needs-you line's icon; warning for Failed and "No questions"; muted text for steps
and ages. Colour is always the third cue after shape and words (AP-16).

**Request card anatomy (part E).** One frame (island background, 1 px border, 8 px radius,
12 px padding), never taller than 50 % of the window; when its content is taller, it gets a
visible scroll bar (`scroll_bar::vertical`) and the buttons stay pinned at the card's bottom
outside the scrolling part. Order inside: icon + one-line headline · one line "why" (optional) ·
content (diff, command, question, methods) · buttons (primary first) · "Details" disclosure last.

### S1 — First run / assistant off / nothing configured

**Shown (empty conversation area becomes a welcome):**

```
  AI Chat                                   [+] [⋯]
  ─────────────────────────────────────────────────
     Ask about your code in plain words.

     Nothing is sent until you press Send, and only
     what you attach goes with it.

     ┌ Chat with a model ──────────────────────────┐
     │ Use a model on this computer (Ollama, LM     │
     │ Studio) or a service with an API key.        │
     │ [Connect a model…]                           │
     └──────────────────────────────────────────────┘
     ┌ Let an agent work on your code ─────────────┐
     │ Found on this computer:                      │
     │ >_ Claude Code             [Use in terminal] │
     │ ⬡  Codex (codex-acp)       [Set up…]         │
     │ ⬡  Gemini CLI              [Set up…]         │
     │ Agents ask you before every change.          │
     └──────────────────────────────────────────────┘
  ─────────────────────────────────────────────────
  [ Ask a question… (connect a model first)       ]
  [+] [Answers: nobody yet ▾]                  [↑ dimmed]
```

Variants:
- **AI switched off in Settings:** the welcome's first line becomes "AI help is off." with one
  primary button **Turn on in Settings…** (opens Settings › Tools › AI Assistant with the switch
  focused; the person turns it on). The agent card still lists found agents but its buttons say
  "Turn on AI help first" disabled, tooltip explains.
- **Nothing found:** the agent card says "No coding agent found on this computer." and a link-style
  button **How to install an agent…** (opens the bundled help page, not the browser).
- **Config file broken:** the agent card shows "agent-host.toml has a problem in line 12." with
  **Open agent-host.toml** as the only action.

**Actions:**
- *Connect a model…* opens a small guided card in the conversation (not a dialog): three choices
  as radio rows — "On this computer (Ollama, LM Studio…)", "A service with an API key", "Another
  address". The first does **not** probe the network by itself; it offers **Look for a model
  server on this computer** (one GET to `localhost:11434` and `localhost:1234`, nothing else), and
  lists the models it finds. Choosing one writes endpoint and model to settings; an API key is only
  ever entered on the Settings page (keychain, SPEC-0138 behaviour 13), the card opens it.
- *Set up…* (found ACP agent) shows a setup card in the conversation: what will be written
  ("Adds Codex to agent-host.toml in your settings folder: /opt/homebrew/bin/codex-acp"), and
  **Add Codex** (Trust, pointer only) and Cancel. After Add, the composer's answerer is Codex.
- *Use in terminal* (Claude Code) sets the answerer to "Claude Code (in terminal)"; it starts only
  when the person sends (S11 describes how it behaves).
- Field disabled with the reason as placeholder; Send dimmed with tooltip "Connect a model or set
  up an agent first".

### S2 — Chat only (model configured, no agents)

**Shown:** the empty conversation says "Ask about your code." plus one hint line "Attach the open
file with the chip below, or type @ to pick a file." The composer:

```
 ┌────────────────────────────────────────────────────┐
 │ [⬚ stats.py:1-16]  ← dashed: offered, not attached │
 │ Ask a question…                                    │
 └────────────────────────────────────────────────────┘
 [+] [Answers: llama3.1 · on this computer ▾]     [↑]
```

- The answerer chip shows the model and where it runs ("on this computer" for localhost and
  `.local` addresses, otherwise the host name, e.g. "api.example.com"); tooltip shows the endpoint
  (never the key) (BP-14, P7).
- No mode chip (the chat has none). No agent vocabulary anywhere. The "Answers:" popover shows the
  section "Agents" with only the footer "Set up an agent found on this computer…" when agents exist
  but none is configured, and nothing when none is found.

**Actions:** Send (Enter) sends the question with attached chips only; clicking the dashed chip
attaches it (solid); `+` opens the context popover (Current file, Selection, Files…, Symbol…,
Problems, Terminal output, Git diff, Commit…, Database object…, Project structure) — a popover now,
not an inline block (BP-15).

### S3 — Chat streaming an answer with a code block

```
 Llama · llama3.1
 Here is a shorter version:
 ┌ python ───────────────────── [Copy] [Insert] [⋯] ┐
 │ def mean(xs):                                     │
 │     return sum(xs) / len(xs)                      │
 │ ▌                                                 │
 └───────────────────────────────────────────────────┘
 ─────────────────────────────────────────────────────
 ◌ Llama is answering…  0:06                  [Stop]
 [ Ask a follow-up… ]
```

- The answer streams into the conversation; the code block appears as soon as its fence opens.
  Code-block actions (Copy, Insert at caret, Replace selection, Apply…, Insert into terminal for
  shell) show from the first line; at < 400 px only Copy stays visible, the rest are in ⋯.
- Following: the view follows new text only while the person is at the bottom. Scrolling up
  pauses it and shows a small "↓ Latest" button at the bottom edge of the conversation (BP-18).
- The field stays usable while streaming (BP-24): typing never lags; Enter on a non-empty field
  says in the placeholder line "Enter sends after this answer" and queues it as a pill above the
  field ("Queued: …  [Edit] [×]") (BP-20).
- On completion: status sentence disappears; the answer footer shows `llama3.1 · 0:09` in muted
  text and the actions Copy, Regenerate, ‹ 2/3 › variants (SPEC-0138 behaviour 12). Announcement:
  "Llama answered. 1 code block."
- **Stop** (or Esc in the field) stops; the partial answer stays with the note "Stopped by you".

### S4 — Agent working (tool calls, thoughts)

- Status sentence names the current step in words, from the newest tool call kind and title:
  "Codex is reading src/lexer.rs…", "Codex is running cargo test…", "Codex is thinking…". When a
  turn has several edits: "Codex is editing 2 files…". Age counts from the start of the step
  (`state_since`); after 60 s without any agent message the sentence adds "· no update for 1 min"
  and keeps Stop (T2, R2).
- In the conversation, the agent's messages are plain text paragraphs (masked, no links, no
  markup beyond the safe Markdown subset of SPEC-0138 behaviour 7 without links — links render as
  text). Tool calls and thoughts are grouped per stretch into one collapsed row:
  "▸ Read 3 files · searched once · ran 1 command". Expanded, each step is a row with its icon
  and a human title ("Read src/lexer.rs", "Ran cargo test — exit 0"), thoughts dimmed in italics.
  Never the protocol kind names (BP-19).
- Plans the agent reports appear as a checklist card ("Codex's plan: 3 steps") that updates in
  place, not as new entries.
- Agent log (stderr) is **not** in the conversation (§S9, BP-17).
- Composer: placeholder "Add a follow-up for Codex… (sent after this turn)"; Enter queues
  (BP-20). Mode chip visible.

**Actions:** Stop → the agent's turn is cancelled, status becomes "You stopped Codex" for 5 s,
the turn gets its summary (S10) with what changed so far. Expanding a step group scrolls it into
view and pauses following.

### S5 — Agent waits for input (question)

```
 ┌─────────────────────────────────────────────────────┐
 │ 💬 Codex asks you                                    │
 │ "Should the fix also cover the CRLF case, or only   │
 │  LF line endings?"                                  │
 │                                       [Show more]   │
 └─────────────────────────────────────────────────────┘
 ┌ Answer Codex… ─────────────────────────────────────┐
 │                                                    │  ← focus lands here
 └────────────────────────────────────────────────────┘
 [+] [Answers: Codex ▾] [⛉ Asks before changes ▾]  [↑]
```

- The question card (part E) quotes the agent's words as text (max 4 lines, then "Show more"
  expands in place; the card scrolls with a visible bar beyond 50 % of the window).
- The composer stays, placeholder "Answer Codex…", framed in the accent colour; no second copy of
  the question anywhere (AP-09).
- When the turn ended with an error or a limit, this is not a "question": it is S8/S9 instead.
- Announcement once: "Codex asks you a question."

**Actions:** Enter sends the answer, the card collapses into the conversation as "Codex asked: …"
followed by "You: …". Stop is still available on the status line ("Codex is waiting for your
answer" with Stop).

### S6 — Approval with a diff (edit) and with a shell command

**Edit:**

```
 ┌─────────────────────────────────────────────────────┐
 │ ◆ Codex wants to change src/lexer.rs   +3 −1        │
 │ ┌ src/lexer.rs ───────────────────────────────────┐ │
 │ │ 41   while i < len - 1 {                        │ │  context dimmed
 │ │ 41 − while i < len - 1 {                        │ │
 │ │ 41 + while i < len {                            │ │
 │ │ …                                               │ │
 │ └─────────────────────────────── [Open in diff] ──┘ │
 │ Allow once covers this change only.                 │
 │ [Allow once]  [Don't allow]  [Don't allow, tell why…]│
 └─────────────────────────────────────────────────────┘
```

**Shell command:**

```
 ┌─────────────────────────────────────────────────────┐
 │ ◆ Codex wants to run a command                      │
 │ ┌───────────────────────────────────────────────┐   │
 │ │ cargo test -p lexer                            │   │  JetBrains Mono, wraps, copyable
 │ └───────────────────────────────────────────────┘   │
 │ in ~/proj/ferris (your project) · may change files  │
 │ Allow once runs this exact command one time.        │
 │ [Allow once]  [Don't allow]  [Don't allow, tell why…]│
 └─────────────────────────────────────────────────────┘
```

- Headline names the agent and what it wants in our words; the agent's own title for the request
  is a muted second line "Codex calls it: 'Run tests'" (agent text, untrusted, masked).
- Diff: from `diff_lines()`, at most 400 lines (then "120 more lines — Open in diff"); **Open in
  diff** shows the IDE diff viewer read-only. Several requests at once are stacked cards with
  "1 of 3" and ‹ › (one card visible at a time, so the buttons never move away).
- Buttons are labelled by the option **kind**, never by the agent's label (a misleading agent label
  cannot turn Allow into something that reads like Reject): `allow_once` → **Allow once**
  (primary, pointer only, `Effect::Trust`), `reject_once` → **Don't allow**, plus **Don't allow,
  tell why…** which opens a one-line field inside the card; Enter sends the rejection with the
  reason (BP-07). `allow_always` is never shown (SPEC-0357 behaviour 8).
- "You refused a similar request in this turn" appears as a muted line when the host marks it.
- Commands that look like writes outside the project, network access or deletion get a warning
  line in words ("deletes files", "reaches the network") from a fixed list of patterns; this is
  information, not a gate (AP-04: never a classifier that answers).
- Allow once has the tooltip "Only you can allow this. Click Allow once." (BP-05) and no keyboard
  default; the card is focusable for reading (§4).
- For Claude Code (in terminal) an approval is answered in its terminal: the card reads
  "Claude Code wants your approval in its terminal" with Claude Code's words and **Show terminal**
  (primary). If a proposed change waits in the diff viewer (SPEC-0358): "Claude Code proposes a
  change — review it in the diff viewer" with **Open diff**.

**Actions:** Allow once → card collapses into a conversation line "You allowed: change
src/lexer.rs" and work continues; Don't allow → "You didn't allow: cargo test -p lexer" (+ reason).
Announcement once: "Codex wants to run a command. Approval needed."

### S7 — Sign-in needed (agent offers methods)

Sign-in replaces the composer (BP-14), because nothing can be typed until it is done.

```
 ┌─────────────────────────────────────────────────────┐
 │ ⚿ Gemini CLI needs you to sign in                   │
 │ Choose how. Gemini CLI opens the sign-in itself;    │
 │ Ferris IDEA never sees your password or key.        │
 │                                                     │
 │ [Sign in with Google]          for a personal account│ primary = agent's first method
 │ [Use a Gemini API key]         key set in Gemini's own settings │
 │ [Use Vertex AI]                for Google Cloud projects│
 │ ▸ More ways (1)                                     │
 │ ▸ Details                                           │
 └─────────────────────────────────────────────────────┘
 (composer hidden; Answers chip stays above the card so the person can pick another answerer)
```

- Method names and descriptions come from the agent (`Offer.description`), shown as text; the
  first method is primary, at most three visible, the rest under "More ways". The reason text the
  agent gave is under Details (masked).
- While signing in: status "Gemini CLI is waiting for the sign-in to finish (browser opened by
  Gemini CLI)…" with **Cancel**; after success: card disappears, composer returns, conversation
  line "Signed in to Gemini CLI". After failure: headline "Signing in didn't work" with the
  agent's reason in one sentence and **Try again: Sign in with Google** primary.
- Signed in but no session (SPEC-0348 v3.1 Failed case) becomes S9-style: "Gemini CLI signed in
  but didn't open a session" with **Start again** and Show agent log.
- Sign-in buttons carry `Effect::Trust` (pointer only, §4.4).

### S8 — Error: model not in plan (Codex)

Raw text from Codex (example): `model_not_in_accessible_catalog: The 'gpt-6.2-sol' model is not
supported when using Codex with a ChatGPT account.`

```
 ┌─────────────────────────────────────────────────────┐
 │ ▲ Codex can't use gpt-6.2-sol with your ChatGPT     │
 │   account.                                          │
 │ Codex takes its model from its own settings file.   │
 │ Pick a model your plan includes there, then send    │
 │ again.                                              │
 │ [Open Codex settings]   [Send again]                │
 │ ▸ Details from Codex                                │
 └─────────────────────────────────────────────────────┘
 [ Fix the off-by-one in the tokenizer ]   ← your message restored in the field
```

- Known error classes map to one headline + one "what to do" line + one primary action (BP-16):
  model not available (here), not signed in (→ S7), quota/limit with reset time if known, rate
  limit (neutral status row with countdown, not an error), endpoint unreachable ("Nothing answers
  at localhost:11434. Is Ollama running?" → **Retry**), model missing on the endpoint ("localhost
  has no model named llama3.2" → **Choose a model**), context full, agent not found.
- **Open Codex settings** opens `~/.codex/config.toml` in an editor tab (a file the person owns;
  the IDE never edits it itself); for agents that offer models, the primary action is **Choose
  another model** (opens the model list, S12). Codex's documented `-c model=` route is mentioned in
  Details for people who start Codex with arguments.
- **Details from Codex** expands **in place of** the explanation (not under it), shows the raw
  text masked, ANSI-stripped, JSON pretty-printed, in JetBrains Mono, with **Copy**; expanding
  scrolls the card into view and pauses following (fixes finding e).
- The failed message goes back into the field so nothing is lost; the conversation keeps a muted
  line "Codex couldn't answer (model not available)".
- The error state also reaches the switcher row and `agent_host_list` as `error: {class, sentence,
  action}`.

### S9 — Error: agent crashed / stderr

```
 ┌─────────────────────────────────────────────────────┐
 │ ▲ Gemini CLI stopped unexpectedly.                  │
 │ It ended with exit code 1 while starting. Its last  │
 │ message: "could not read settings.json: line 30     │
 │ column 25".                                         │
 │ [Start again]   [Show agent log]                    │
 │ ▸ Details                                           │
 └─────────────────────────────────────────────────────┘
```

- The last ERROR line of the cleaned log is lifted into the card only because the agent failed
  (BP-17). If it names a file and position, the card offers **Open settings.json at line 30**
  instead of Start again as the primary action when the file is a known agent settings file;
  otherwise Start again is primary.
- **Agent log** is one place per conversation, never entries in the conversation: More › Agent
  log, or the button. It opens as a read-only editor tab "Gemini CLI — agent log" (or a panel in
  the card at ≥ 560 px): ANSI/OSC stripped, `tracing` lines reduced to time · level · message,
  JSON pretty-printed on demand per line, secrets masked, filter by level, Copy all. While the agent
  runs normally, its log is silent in the window; the switcher row shows a small "log: 2 warnings"
  only in its tooltip.
- Status line: none (the card says it). The composer stays usable to write the next message, Send
  is replaced by **Start again and send** when the field has text.

### S10 — Turn done with changed files and Undo turn

```
 Codex
 Fixed: the loop now includes the last character. I added a test.
 ┌─────────────────────────────────────────────────────┐
 │ ✓ Turn 2 · Codex changed 2 files            10:21   │
 │   src/lexer.rs            modified   +3 −1          │
 │   tests/lexer_test.rs     added      +18            │
 │   [Review changes]   [Undo this turn]               │
 └─────────────────────────────────────────────────────┘
 ─────────────────────────────────────────────────────
 [ Reply to Codex… ]
```

- Every kept turn (up to 8) gets this summary card at its place in the conversation, not only the
  newest (BP-08). Clicking a file opens the IDE diff viewer for that file and turn; **Review
  changes** opens all files of the turn in the diff viewer.
- **Undo this turn** asks in place (an inline confirmation in the card, not a dialog):
  "Put back src/lexer.rs and remove tests/lexer_test.rs as before turn 2? Commands Codex ran
  (cargo test) are not undone." **Undo turn 2** / Cancel. A refusal names the files changed again
  after the turn: "Can't undo: src/lexer.rs was changed after turn 2 (by you or another agent)."
  After undo the card says "Undone · [Redo]" when the host can restore (BP-09; Redo depends on a
  host change, §10).
- Undo of an older turn when later turns exist: offered only if the host allows it (today newest
  only: older cards show Undo disabled with tooltip "Undo the later turns first").
- Status sentence after the turn: gone; switcher row "Codex finished · 2 files changed · 10:21".
  Announcement once: "Codex finished. 2 files changed."

### S11 — Several agents in parallel

Situation: Codex working (current conversation), Gemini CLI needs approval, Antigravity done,
Claude Code (in terminal) needs input.

**Needs-you line (part B), current conversation is Codex:**

```
 ◆ Gemini CLI needs your approval · +1 more          [Go]
```

- Shows the oldest waiting item first; "+1 more" names the count. **Go** switches to that
  conversation and puts focus on its request card (or, for Claude Code, shows its terminal).
  At 320 px the × (hide until something new) moves into the switcher.

**Conversation switcher (header button "Fix the parser · Codex ▾ ②", opens a popover):**

```
 ┌ Conversations ─────────────────────────── [Search] ┐
 │ Needs you                                           │
 │ ◆ Gemini CLI — Add retry to fetch     approval · 2m │
 │ 💬 Claude Code — Write the README  in terminal · 5m │
 │ Working                                             │
 │ ◌ Codex — Fix the parser (current)      editing · 0:42│
 │ Recent                                              │
 │ ✓ Antigravity — Rename module      done · 2 files · 10:05│
 │ ✓ Chat — What does mean() do?                 09:40 │
 │ Earlier (Claude Code)                               │
 │ ○ Claude Code — Refactor imports      [Continue]    │
 │ ─────────────────────────────────────────────────── │
 │ Show conversations beside (≥ 640 px)  · Open in tab │
 └─────────────────────────────────────────────────────┘
```

- Rows: status icon (shape) + answerer + title + state word + age; sorted Needs you → Working →
  Recent → Earlier (BP-03, BP-04). Up/Down move, Enter opens, Delete on a finished conversation
  asks "Remove from the list? The conversation's files are not touched."
- Each row has at most one inline action: Continue (earlier Claude Code), Stop (via context menu
  only, so a stray click never stops an agent).
- **Claude Code (in terminal)** conversations show what the window knows: prompts, mode in force
  (reported, with a warning line when it differs from the chosen one), notifications, turn ends
  with the last answer, changes and Undo. The composer for it reads "Type in Claude Code's
  terminal" and its Send is replaced by **Show terminal** (primary). Its needs-input row says "in
  terminal" so it is clear where to answer (AP-17 handled: native state, terminal one click away).
- The tool-window stripe button shows a badge with the needs-you count (BP-03). When the IDE is not
  focused, a system notification names the agent and what it needs, without any action button
  (BP-06; never Allow from outside).
- Two agents on the same project folder: the second's first send shows a one-time line "Codex is
  also working in this folder; changes may overlap." (BP-23 as information; worktrees are §10.)

### S12 — Mode and model choice

**Mode chip** (only when the agent offers modes, or for Claude Code): `[⛉ Asks before changes ▾]`.
Opens a popover list (never a cycling button, AP-05):

```
 ┌ How Codex works ───────────────────────────────────┐
 │ ● Asks before changes          Codex: "Default"     │
 │   Asks before each edit and command.                │
 │ ○ Read only                    Codex: "Read Only"   │
 │   Reads and answers; changes nothing.               │
 │ ○ No questions ⚠               Codex: "Full Access" │
 │   Edits files and runs commands without asking.     │
 └─────────────────────────────────────────────────────┘
```

- Our normalised label first, the agent's own mode name second (BP-11). Sessions start in the
  safest mode; the first line of an agent conversation says once: "Codex starts in Asks before
  changes." (SPEC-0357 behaviour 30 kept.)
- Choosing **No questions** does not switch at once: the row expands into a confirmation inside
  the popover — "Codex will change files and run commands in ~/proj/ferris without asking you,
  until you switch back or the conversation ends." **Switch to No questions** (Trust, pointer
  only) / Cancel. After switching, the chip turns to `[⚠ No questions ▾]` in the warning colour
  with the word, and a conversation line records it. The mode lasts for this conversation only;
  a new conversation starts safe again (rule 12).
- Any mode change from any source (agent, MCP, the person) is a line in the conversation
  ("Mode changed to Read only by Codex") (BP-11, AP-11).

**Model** is chosen in the "Answers:" popover, as a second level of the answerer:

```
 ┌ Who answers ───────────────────────────────────────┐
 │ Chat                                                │
 │ ● llama3.1               on this computer           │
 │ ○ qwen2.5-coder          on this computer           │
 │ Agents                                              │
 │ ○ Codex                  model: set by Codex  ⓘ     │
 │ ○ Gemini CLI             model: gemini-2.5-pro ▸    │
 │ ○ Claude Code (in terminal)  model: its default ▸   │
 │ ─────────────────────────────────────────────────── │
 │ Set up an agent found on this computer…  (2)        │
 │ AI settings…                                        │
 └─────────────────────────────────────────────────────┘
```

- Agents with a model list: ▸ opens a filterable sub-list with the current model checked;
  unavailable models disabled with the reason when the agent gives one (BP-12).
- **Agent offers no model choice** (Codex via codex-acp today): the row says "model: set by Codex"
  with ⓘ; hovering or focusing ⓘ (or pressing → on the row) shows: "Codex doesn't let other
  programs choose its model. It uses the model in ~/.codex/config.toml. [Open that file]". When
  Codex reports the model in force, the row shows it: "model: gpt-5 (set by Codex)".
- Claude Code (in terminal): free-text model field in the sub-list (letters, digits, `.-_[]`,
  SPEC-0357 behaviour 14), empty = "its default".
- Switching between agents while a conversation has messages: rows say "starts a new
  conversation" in muted text (§2.5).

### S13 — Narrow 320 px

Rules (see §2.3 wireframe):
- Minimum width 300 px; below that the window shows a single line "Make the window wider to use
  AI Chat" (tool windows can be squeezed by the person).
- Text wraps between words; code, commands and diffs scroll sideways with a fade and a thin bar
  (existing chat block behaviour). Your-message bubbles use up to 92 % width.
- Request cards: buttons wrap onto two rows rather than shrink; the primary action stays first.
  "Don't allow, tell why…" becomes "Tell why…".
- Header: title ellipsised first; the needs-you count never disappears.
- Popovers are as wide as the window minus 16 px and open upward from the composer.
- A layout window test asserts at 320 px: no two semantic nodes of parts A–F intersect, every
  node lies inside the window, no button narrower than its label (extends SPEC-0138 AK-9a).

### S14 — Keyboard focus visible

- Focus ring: 2 px accent outline, 2 px offset, on every focusable element including chips,
  step-group rows, request cards (as a group), switcher rows and popover items; never removed for
  mouse users on focusable fields (the field shows the ring while it has focus).
- Focused but pointer-only buttons (Allow once, Sign in…, Add, Switch to No questions) show the
  ring plus a hint under the card: "Only you can allow this — click Allow once." (see §4.4).
- The image for S14 shows the focus on the request card's diff (reading), then on "Don't allow".

### S15 — Light and dark theme

- Both themes from the same tokens (ADR-0018): Ferris IDEA Dark/Light, and the bundled Islands
  themes. Request cards use the island background one step lighter (dark) / one step darker
  (light) than the conversation; the needs-you line uses the accent at 12 % as background with
  full-contrast text.
- Warning (Failed, "No questions") uses the theme's warning colour for icon and border only; text
  stays the normal foreground so contrast holds (§5.4).
- Diff colours come from the editor scheme (added/removed backgrounds), not new colours.

---

## 4. Keyboard paths

### 4.1 Focus order inside the window (Tab / Shift+Tab)

1. Header: conversation switcher → New conversation → More.
2. Needs-you line: Go (when present).
3. Conversation: one stop for the whole conversation (role Feed); inside it ↑/↓ move between
   messages, → / ← into a message's parts (code blocks, step group, turn card), Enter acts on the
   focused part (expand, open file), Home/End first/last message.
4. Status sentence: Stop (when present).
5. Request card: the card itself (a focusable group read as a whole), then its focusable parts
   (diff, command — readable line by line), then its keyboard-operable buttons (Don't allow, Tell
   why, Show terminal, Open in diff, Details). Pointer-only buttons are focusable for reading but
   do not act on keys (§4.4).
6. Composer: chips → field → Answers chip → Mode chip → + → Send/Stop.

When the window gains focus it lands on the request card if one is pending, else on the field.

### 4.2 Shortcuts

All are IDE actions with keymap entries (rebindable, findable by Find Action). Defaults are
proposals and must be checked against the ported default and macOS keymaps before they are
assigned (open question Q3); in-window keys only act while focus is inside AI Chat.

| Action | Proposed default | Scope |
|---|---|---|
| Activate AI Chat (focus field or pending card) / back to editor | existing tool-window activation; pressing it again in the window returns to the editor | global |
| Go to what needs me (next conversation needing the person, focus its card) | no default; bound by the person; listed in the stripe badge tooltip | global |
| New conversation | ⌘N / Ctrl+N | in window |
| Open conversation switcher | ⌘E / Ctrl+E inside the window ("recent" feel) | in window |
| Who answers popover | ⌘/ … to verify; otherwise Tab to the chip, Enter | in window |
| Mode popover | Tab to the chip, Enter | in window |
| Send / new line | Enter / Shift+Enter | field |
| Stop | Esc (rule below) or ⌘. / Ctrl+F2 to verify | in window |
| Previous question into field | ↑ in an empty field | field |
| Copy focused code block | ⌘C on the focused block | conversation |
| Open agent log | via More menu; action without default | in window |

### 4.3 The Escape rule (same in every conversation)

1. If a popover, inline confirmation, expanded Details or "Tell why" field is open: close the
   innermost one.
2. Else, if the focus is in the composer and something in this conversation is answering:
   - chat: stop the answer (as today);
   - agent: the first Esc shows "Press Esc again to stop Codex" in the status line; a second Esc
     within 2 s stops it (an agent turn is more costly to lose than a chat answer).
3. Else: return focus to the editor (the window stays open), as IntelliJ tool windows do.
   **⇧Esc** hides the window.

The request card never consumes Escape to answer anything; Escape on a card goes to step 3.

### 4.4 Allow and Sign in: keep pointer-only, with a safe keyboard path proposed

**Today:** Allow, Sign in and Add carry `Effect::Trust`; the UI driver and agents cannot press
them; keys never answer a permission (SPEC-0357 behaviours 9, 28).

**Decision in this entry: keep them pointer-only for the first release**, because
- the keyboard is exactly what an agent with UI-driver or computer-use access can synthesise; a key
  path would need a way to tell a person's key from a synthesised one, which GPUI does not provide
  today;
- the main risk of approval UIs is rubber-stamping (T1); a pointer click on a named button at the
  end of a card is a small but real moment of attention.

**But** this excludes P5 (Sam). So the entry proposes, as an owner decision (Q1), a **safe keyboard
path** for a later release:
- The card is focusable and fully readable by keyboard and screen reader (already in this design).
- When focus is on **Allow once**, the hint reads "Hold ⌥⏎ for one second to allow once"; the
  press-and-hold must come from the platform's hardware key events (GPUI marks events injected by
  the UI driver as synthetic; such events are refused for Trust handlers, just like `ui_act`).
- The hold shows a progress ring on the button and is announced ("Allowing… release to cancel").
- It is off by default and switched on by the person in Settings › Tools › AI Assistant ›
  "Allow with the keyboard" (the switch itself is Trust).
- Residual risk, stated plainly: OS-level automation that synthesises hardware events (for example a
  computer-use agent with full control) could still trigger it; the same is true for the pointer
  today, so the path does not widen the attack surface beyond the pointer.
- VoiceOver's "press" (an accessibility action) is the same channel automation uses, so it does
  **not** activate Allow; Sam uses the hold key instead.

Sign in follows the same rule: pointer-only now, same hold path when switched on.

### 4.5 Reaching every needs-you control

- From anywhere: "Go to what needs me" (bound) or the stripe badge → the oldest waiting
  conversation, focus on its card.
- From the window: Tab to Go on the needs-you line, Enter.
- In the switcher: rows in "Needs you" first; Enter opens the conversation with focus on its card.
- A question (S5) puts focus in the field; an approval (S6) on the card; a sign-in (S7) on the
  card; an error (S8/S9) on its primary button (all keyboard-operable there).

---

## 5. Accessibility

### 5.1 Roles and names (semantic tree, ADR-0027)

| Element | Role | Accessible name / value |
|---|---|---|
| Header | `Toolbar` | "AI Chat" |
| Conversation switcher | `Button` with `expanded` | "Conversation: Fix the parser, Codex. 2 others need you" |
| Switcher popover | `MenuListPopup` / `ListBox` with groups | rows "Gemini CLI, Add retry to fetch, needs approval, 2 minutes" |
| Needs-you line | `Region` "Needs you" with `Button` Go | "Go to Gemini CLI, needs approval" |
| Conversation | `Feed` (each message an `Article`) | "Conversation with Codex"; articles "You", "Codex", "Codex, steps", "Turn 2, 2 files changed" |
| Step group | `DisclosureTriangle` + `Group` | "Read 3 files, searched once, collapsed" |
| Status sentence | `Status` (polite) | the sentence; Stop "Stop Codex" |
| Request card | `Region` named by headline; diff as `Table`/`Code` lines with "+"/"−" spoken as "added"/"removed" | "Codex wants to change src/lexer.rs, 3 added, 1 removed" |
| Allow once | `Button`, `Effect::Trust` | "Allow once: change src/lexer.rs. Only you can allow; click with the pointer" |
| Composer field | `MultilineTextInput` | "Message to Codex" (not "editor") |
| Answers chip | `Button` (popup) | "Answers: Codex. Model set by Codex" |
| Mode chip | `Button` (popup) | "Mode: Asks before changes (Codex: Default)"; for No questions "Mode: No questions, Codex changes files and runs commands without asking" |
| Context chip offered | `CheckBox` unchecked | "Offer stats.py lines 1 to 16, not attached" |

Test ids: existing ids are kept where the element survives (`ai-question`, `ai-send`, `ai-stop`,
`ai-error`, `agents-allow-…`, `agents-reject-…`, `agents-sign-in-<i>`, `agents-undo`,
`agents-change-file-<i>`, `agents-mode`, `agents-model`); new ones: `ai-switcher`,
`ai-needs-line`, `ai-needs-go`, `ai-status`, `ai-card`, `ai-answerer`, `ai-answerer-<id>`,
`ai-mode-<id>`, `ai-steps-<n>`, `ai-turn-<n>`, `ai-log-open`.

### 5.2 Live announcements (once per event, never per token)

| Event | Announcement | Politeness |
|---|---|---|
| Chat answer complete | "Llama answered. 1 code block." | polite |
| Agent needs input / approval / sign-in (current or other conversation) | "Codex asks you a question." / "Gemini CLI needs your approval to run a command." | assertive once |
| Turn done | "Codex finished. 2 files changed." | polite |
| Error | the headline sentence | assertive |
| Step changes while working | not announced (the status is readable on demand); every 60 s without update: "Codex: no update for 1 minute" once | polite |
| Mode changed | "Mode is now No questions." | assertive |

Implementation needs live-region support in the vendored accesskit path (§9, risk R4).

### 5.3 Not colour-only

Every state has a distinct icon shape and a word (§3.0); the "No questions" mode always carries
the word and ⚠; diff lines carry "+"/"−" glyphs as well as background; focus is an outline, not a
colour change; the needs-you line has an icon and words. A greyscale screenshot test (P3 task 1)
must still tell all states apart.

### 5.4 Contrast

- Text ≥ 4.5:1 against its background in both themes (muted text included: muted is chosen from the
  theme's secondary foreground that already meets 4.5:1 on the island background, SPEC-0060).
- Icons, borders of request cards and the focus ring ≥ 3:1.
- Warning colour is never used for body text; the warning sentence is normal foreground with a
  warning icon.

### 5.5 Motion

The Working icon is static unless the system allows motion; then it turns slowly (one turn per
2 s). No blinking. The hold-to-allow ring (§4.4) animates only its progress.

---

## 6. Security behaviours (rule 12)

1. **Approvals are once and by the person.** Only `allow_once` and `reject_*` are shown; no
   "always", no "for this session", no timer, no default button. Allow once is `Effect::Trust`
   (pointer only; §4.4). Buttons are labelled by option kind, not by agent text.
2. **Sign-in is the person's and the agent's.** Ferris IDEA never asks for, shows, stores or
   forwards passwords or keys for agents; sign-in buttons are Trust; the card says so.
3. **Safe start.** Every agent conversation starts in the agent's safest mode (SPEC-0357
   behaviour 30) and says so once. A new conversation never inherits "No questions".
4. **No-questions mode is an explicit, informed, per-conversation choice**: inline confirmation
   naming the folder and what will happen, Trust button, persistent warning chip, a conversation
   line, refused over MCP.
5. **Agent text is untrusted.** Shown as text; links not clickable; no Markdown links or images
   from agents; secrets masked (SPEC-0313 behaviour 6) in the conversation, cards, Details, the
   agent log, titles, switcher rows, notifications and accessibility names. Agent-provided labels
   (request titles, method names) are secondary text beside our own words.
6. **Nothing is sent unasked.** The open file is offered (dashed) until clicked; switching to an
   agent offers the earlier chat as a chip, never sends it; the network probe for local model
   servers runs only on the person's click and only to localhost.
7. **Secrets never shown.** The API key appears only masked on the Settings page (SPEC-0138
   behaviour 13); the answerer tooltip shows the endpoint, never the key; error details are
   masked before display and before Copy.
8. **Honest undo.** Undo lists what it puts back and what it cannot (commands, network effects);
   refuses when files changed after the turn; deleting conversations never touches files.
9. **Notifications never act.** System notifications name the agent and the need, with no Allow
   button; clicking one only opens the conversation.
10. **Commands are shown exactly.** The approval shows the full command and working directory in
    a monospace block; long commands wrap, never truncate silently; a "more" view shows all.
11. **Adding an agent writes only on the person's click** (Trust), shows the exact path to be
    written, creates `agent-host.toml` with mode 0600.
12. **Warnings are information, not gates.** Pattern hints ("deletes files") never auto-reject or
    auto-allow (AP-04).

---

## 7. MCP tools (ADR-0008)

| Control / data | Tool | New or existing | Right / effect |
|---|---|---|---|
| Chat state, answers, model per answer, error class | `ai_assistant` | existing; **extend** with `answers[].model`, `error {class, sentence, action}` | none (read) |
| Configured/hosted agents, state, step sentence, `state_since`, requests, modes (normalised + native), models, `model_source` ("agent settings", path hint), `error`, `needs_sign_in`, terminal sessions, resumable sessions | `agent_host_list` | existing; **extend** with `status_sentence`, `model_source`, `error`, normalised mode labels | none |
| Start a configured agent | `agent_host_start` | existing | `agents` |
| Send a message to an agent (and queue) | `agent_host_prompt` | existing; **extend** with `queue: true` | `agents` |
| Read the conversation (without log entries by default) | `agent_host_read` | existing; **extend** with `include: conversation|log|all` | `agents` |
| Agent log (cleaned, masked, by level) | `agent_host_log` | **new** | `agents` (read) |
| Answer a request: reject (with reason) | `agent_host_respond` | existing; **extend** with `reason` | `agents`; allow options stay refused (person only) |
| Changes per turn, undo of turn N | `agent_host_changes` | existing; **extend** with `turn` for undo when the host allows | `agents` for undo |
| Mode / model | `agent_host_configure` | existing; **refuse** switching to a mode without questions (person only, Trust) | `agents` |
| Stop | `agent_host_stop` | existing | `agents` |
| Claude Code (in terminal): start, continue, stop, undo turn, show terminal | `terminal_agent` (actions `start`, `continue`, `stop`, `undo`, `show`) | **new** (closes the ADR-0008 gap in CURRENT_STATE §5) | `agents`; start/continue dry run by default like `agent_host_start` |
| Found programs; Add | `agent_host_detect` | existing; Add stays window-only (Trust) | none |
| Window view state: current conversation, answerer, mode chip, needs-you list, open card, expanded details, follow paused, width class | `ai_chat_view` | **new**, read | none |
| Select a conversation, new conversation, choose answerer for the next conversation, open agent log tab, rename conversation | `ai_chat_view` (actions `select`, `new`, `set_answerer`, `open_log`, `rename`) | **new**; never sends, never answers a request | none / `agents` for `set_answerer` to an agent (it may start one on send only) |
| Conversations list (titles masked, state, age, files changed) | `ai_conversations` | **new**, read | none |
| Notification settings ("needs you", "done") | `ai_assistant` | **extend** (read only) | none |
| Keyboard allow switch | — | not exposed (Trust setting) | — |
| Local model server probe | — | window only (person's click) | — |
| Window placement | `tool_windows` | existing | per change |
| Operating and checking the window | `ui_*` | existing; Trust refusals unchanged | declared effects |

---

## 8. How each hand-test-220 finding is solved

| Finding | Root cause (CURRENT_STATE §) | Calm's answer |
|---|---|---|
| Overall: window "absolutely confusing"; Agents tab mixes configured, found, running, finished, card, mode, input | §1.3, AP-01, AP-02 | No tabs; one conversation surface; configured agents live in the "Answers:" popover, found programs in its footer, running/finished/earlier in the switcher sorted by need; one status sentence; one request card (§2.5 table) |
| (e) Details only changes the label | §4.1: raw appended below summary, not scrolled into view, many identical entries | Details replaces the explanation in place, scrolls into view, pauses following; stderr not in the conversation at all; window test compares bounds and text |
| (d) raw stderr with ANSI codes and JSON | §4.2: no stripping, one entry per line | Agent log separate (editor tab), ANSI/OSC stripped at ingest, `tracing` lines reduced, JSON pretty on demand; only a failure lifts one cleaned line into the error card |
| (c) no model choice, no explanation | §4.3: model list empty, control hidden | "model: set by Codex" always present with ⓘ explanation and Open that file; S8 maps the plan error to a sentence and fix |
| (f) "30 column 25" overlaps "Mode: Default" | §4.4: 240 px clip without bar, 4 px gap, reason repeated | Request card never clips without a visible bar, buttons pinned outside the scrolling part, reason in ≤ 2 lines + Details; mode lives in the composer chip far from the card; no repeated reason; bounds test |
| Sign-in buttons hard to find | §4.5: after reason, same style, in a scroll box | Sign-in replaces the composer, headline first, first method primary with description, max three visible, reason under Details; tooltip explains pointer-only |
| Card stays "Working" (Claude Code) | §4.6 | Status sentence shows age ("since 10:15", "no update for 1 min"), so a stale state is visible; recommends the state machine move to the workbench (AP-03) and idle notifications become conversation lines, not Needs input |
| Codex started in Full Access (fixed) | §4.7 | Kept: safe start stated once; "No questions" needs informed confirmation and stays visible |
| Raw JSON in the card | §4.7 | Agent text summarised as today (`readable()`), raw only under Details |
| Escape differs between tabs | §1.3 | One Escape rule (§4.3) for every conversation |
| Mode/Model cycle on click | §1.3 | Popover lists with descriptions (S12) |
| Stop twice with different rules | §1.3 | One Stop, in the status sentence; switcher stop only via context menu |
| No tooltips, all buttons alike in the Agents tab | §1.3 | Primary/secondary buttons, tooltips on every chip and pointer-only button, own icons |

---

## 9. GPUI feasibility notes

**Reused building blocks (CURRENT_STATE §3):**
- Header: `metrics::panel_header`, `panel_title`, `header_button` (switcher, +, ⋯).
- Popovers (switcher, Answers, Mode, context +): `gpui::deferred(gpui::anchored()…)` with
  `metrics::menu_frame` / `menu_item`, `popup_place::rows_that_fit`, `list_nav` for keys.
- Buttons: `metrics::button(id, label, primary)` everywhere (retire `agents_view::button` and
  most of `small_button`).
- Tooltips: `Tipped` (`.tip_text`, `.tip_with`) on chips, ⓘ, pointer-only buttons.
- Scrolling: `ScrollHandle` with `scroll_to_item` for Details and Go; `scroll_bar::vertical` for
  request cards and the conversation.
- Field: `EditorView::field` in `metrics::field_frame`; chips from the chat (`Role::CheckBox`).
- Markdown and code blocks: `ai_markdown`, `AiChatView::blocks/flow/code_block` — become the
  shared answer renderer for chat and agents; agent messages use the same renderer with links and
  images disabled.
- Diff: `diff_lines()`; the IDE diff viewer for Review changes / Open in diff.
- Semantics: roles listed in §5.1 exist in accesskit (`Feed`, `Region`, `Status`,
  `DisclosureTriangle`, `MenuListPopup`).
- Data: `state_since`, `turns`, per-turn changes (8 kept), mode/model descriptions, `Offer.description`.

**New work:**
1. **One conversation component** shared by chat and agents (merging `ai_chat_view.rs` rendering
   with the agents card); the largest change. Split into PRs: component + chat; agents;
   switcher + needs-you line; log tab.
2. **Status sentence builder** (core, not view): maps state + newest tool call kind/title to a
   sentence; same function feeds `agent_host_list.status_sentence`.
3. **Error classifier** for known chat and agent errors (class, sentence, action), core-side, unit
   tested with recorded messages (Codex plan error, Ollama connection refused, model missing).
4. **Agent log**: shared `strip_ansi` (moved from `build_errors.rs`) + OSC stripping at ingest,
   `tracing` line parser, read-only editor tab buffer.
5. **Step grouping** in the transcript (collapse consecutive tool calls/thoughts).
6. **Follow-newest pause** + "↓ Latest" button.
7. **Stripe badge** on the tool-window button (check `tool_windows.rs` supports a badge; else new).
8. **Own SVG icons** (status, answerer, steps, mode) in `crates/ui` assets with PROVENANCE note
   "own work".
9. **Variable-height virtualisation** for long conversations (`uniform_list` is fixed-height) —
   GPUI's `list` element with measured items, to verify in the vendored version (R3).
10. **Live announcements**: accesskit live regions through the vendored GPUI platform layer (R4).
11. **Hardware-vs-synthetic key flag** for the optional keyboard allow (only if Q1 is approved).
12. Queue pill and `agent_host_prompt` queue extension.

---

## 10. Risks and open questions

**Risks**
- **R1 Hiding too much.** Power users (P3, P4) may find mode/log/model two clicks away. Mitigation:
  mode chip is always visible for agents; "Show conversations beside" at ≥ 640 px; agent log one
  click from More. Test with P3/P4 tasks.
- **R2 One conversation per agent session** may surprise people who expect to switch the agent
  mid-thread. Mitigation: the popover says "starts a new conversation" and offers the old chat as a
  chip.
- **R3 Performance** of a merged transcript with variable heights (BP-24) — needs a measured list.
- **R4 Live regions** may not be wired through the vendored GPUI/accesskit on macOS; without them
  §5.2 falls back to focus moves, which is worse for P5.
- **R5 Status sentences need good tool-call titles**; agents that send vague titles produce vague
  sentences ("Codex is working…"). Fallback words must still be truthful.
- **R6 Merge size**: the component merge is large; rule 14 (≤ 2000 lines per PR) forces the split
  in §9.
- **R7 Claude Code (in terminal)** stays a hybrid: approvals happen in its terminal; the card can
  only point there.

**Open questions (for the status file)**
- **Q1** Keyboard allow by press-and-hold of hardware keys, opt-in (§4.4): approve, reject, or keep
  pointer-only? (Changes SPEC-0357 behaviour 28; affects P5.)
- **Q2** Should "Look for a model server on this computer" exist at all, or only the Settings page?
  (One localhost request on click.)
- **Q3** Default shortcuts in §4.2 need checking against the ported keymaps; which ones may we take?
- **Q4** Default for system notifications on "needs you" while the IDE is unfocused: on or off?
- **Q5** Undo of older turns and Redo after undo need host support (SPEC-0348); in scope of the
  redesign or later?
- **Q6** Are chat conversations kept across restarts (history in the switcher), and where
  (project-local, ignored like Claude Code sessions)?
- **Q7** Worktree per agent conversation (BP-23): later step, or offer at first send when another
  agent already works in the folder?
- **Q8** Whether newer ACP versions expose models through session configuration options (CURRENT_STATE
  §4.3 [to verify]) — changes S12 for Codex.

**IMP candidates (rule 9, to record if adopted):** buttons labelled by option kind instead of agent
labels; reject with a reason; agent log outside the conversation; needs-you line + stripe badge;
normalised mode labels with native name secondary; informed confirmation for no-questions mode;
honest undo scope; error classes with one fix action.

---

## Images

Design images rendered from the clickable prototype
[`prototype/index.html`](prototype/index.html) with headless Chrome at 1280×800, 2× scale (light
theme and a 400 px tool window unless named). They are design images, not screenshots of the
application. Every state is also reachable in the prototype by its bar button or by URL hash
`#s=<state>&t=light|dark&w=<px>` (states `s1`, `s1off`, `s2`, `s3`, `s4`, `s5`, `s6e`, `s6c`,
`s7`, `s8`, `s8d`, `s9`, `s9log`, `s10`, `s10u`, `s11`, `s11sw`, `s11cc`, `s12m`, `s12q`, `s12a`,
`s13`, `s14`, `s15`, `wide`).

*Rendering `images/01-first-run.png` (local, not in git; regenerate from the prototype): S1 first run*
S1 — first run: one question field, "Connect a model…" and the agents found on this computer; nothing is sent until Send.

*Rendering `images/02-assistant-off.png` (local, not in git; regenerate from the prototype): S1 AI help off*
S1 variant — AI help is off: one primary action to Settings; agent buttons disabled with the reason.

*Rendering `images/03-chat-only.png` (local, not in git; regenerate from the prototype): S2 chat only*
S2 — chat with a local model: "Answers: llama3.1 · on this computer", the open file offered as a dashed chip, no agent vocabulary.

*Rendering `images/04-chat-streaming.png` (local, not in git; regenerate from the prototype): S3 streaming*
S3 — answer streaming into a code block; status sentence with Stop; a follow-up queued as a pill above the field.

*Rendering `images/05-agent-working.png` (local, not in git; regenerate from the prototype): S4 agent working*
S4 — Codex working: steps collapsed into one row, the plan as a checklist, one status sentence naming the step.

*Rendering `images/06-agent-question.png` (local, not in git; regenerate from the prototype): S5 agent asks*
S5 — Codex asks: question card above the field (clamped, Show more), the field framed in the accent and focused.

*Rendering `images/07-approval-edit.png` (local, not in git; regenerate from the prototype): S6 edit approval*
S6 — edit approval: our headline, agent's title secondary, diff, Allow once (pointer only), Don't allow, Don't allow and tell why; never "always".

*Rendering `images/08-approval-command.png` (local, not in git; regenerate from the prototype): S6 command approval*
S6 — command approval: exact command in monospace, working folder, "1 of 2" for stacked requests.

*Rendering `images/09-sign-in.png` (local, not in git; regenerate from the prototype): S7 sign-in*
S7 — Gemini CLI sign-in replaces the composer; first method primary, descriptions from the agent, "Answers:" stays reachable.

*Rendering `images/10-error-model-plan.png` (local, not in git; regenerate from the prototype): S8 model not in plan*
S8 — Codex can't use gpt-6.2-sol: one sentence, one fix ("Open Codex settings"), the failed message restored in the field.

*Rendering `images/11-error-model-plan-details.png` (local, not in git; regenerate from the prototype): S8 details*
S8 — Details from Codex open in place of the explanation: masked, pretty-printed, with Copy; card scrolls with a visible bar, buttons pinned.

*Rendering `images/12-agent-crashed.png` (local, not in git; regenerate from the prototype): S9 agent crashed*
S9 — Gemini CLI stopped unexpectedly: the last cleaned log line lifted into the card, file-and-line fix as primary action.

*Rendering `images/13-agent-log-tab.png` (local, not in git; regenerate from the prototype): S9 agent log tab*
S9 — agent log as a read-only editor tab: ANSI removed, level filter, JSON pretty on demand, secrets masked.

*Rendering `images/14-turn-done.png` (local, not in git; regenerate from the prototype): S10 turn done*
S10 — turn summary card: changed files with counts, Review changes, Undo this turn.

*Rendering `images/15-undo-confirm.png` (local, not in git; regenerate from the prototype): S10 undo confirm*
S10 — inline undo confirmation naming what is put back and what is not (commands).

*Rendering `images/16-parallel-needs-line.png` (local, not in git; regenerate from the prototype): S11 needs-you line*
S11 — while Codex works, one line says Gemini CLI needs approval (+1 more) with Go; badge on the header and stripe.

*Rendering `images/17-parallel-switcher.png` (local, not in git; regenerate from the prototype): S11 switcher*
S11 — conversation switcher: Needs you → Working → Recent → Earlier, shape + word + age per row.

*Rendering `images/18-claude-code-terminal.png` (local, not in git; regenerate from the prototype): S11 Claude Code in terminal*
S11 — Claude Code (in terminal): its question is answered in its terminal; the card and the composer point there.

*Rendering `images/19-mode-popover.png` (local, not in git; regenerate from the prototype): S12 mode list*
S12 — mode list with our label first and the agent's own name second; never a cycling button.

*Rendering `images/20-no-questions-confirm.png` (local, not in git; regenerate from the prototype): S12 no questions confirmation*
S12 — "No questions" asks an informed confirmation naming the folder; pointer-only switch; Cancel focused.

*Rendering `images/21-answers-popover-no-model.png` (local, not in git; regenerate from the prototype): S12 who answers*
S12 — "Who answers": Codex shows "model: set by Codex" with the explanation and "Open that file".

*Rendering `images/22-narrow-320.png` (local, not in git; regenerate from the prototype): S13 narrow*
S13 — 320 px: switcher drops the agent name, chips shorten ("Codex", "Asks"), buttons wrap ("Tell why…"), nothing overlaps.

*Rendering `images/23-keyboard-focus.png` (local, not in git; regenerate from the prototype): S14 keyboard focus*
S14 — keyboard focus ring (2 px accent, 2 px offset) on "Don't allow" in the approval card.

*Rendering `images/24-dark-approval.png` (local, not in git; regenerate from the prototype): S15 dark approval*
S15 — dark theme, the same edit approval as image 07 (light/dark pair).

*Rendering `images/25-dark-parallel.png` (local, not in git; regenerate from the prototype): S15 dark switcher*
S15 — dark theme, conversation switcher.

*Rendering `images/26-wide-pinned-list.png` (local, not in git; regenerate from the prototype): Wide pinned list*
§2.4 — at 760 px the conversations can be pinned beside the conversation (chosen by the person).
