# AI Chat tool window — current state (input for the redesign)

- **Date:** 2026-12-01 · **Code state:** branch `ai-chat-redesign` at `947a04934` (workspace version
  1.5.1; the Agents tab code is unchanged since #1284, which is in v1.5.0 and v1.5.1)
- **Read:** SPEC-0138 v7, SPEC-0357 v4, SPEC-0348 v3.1 (skimmed), SPEC-0313 v3, OBS-0130,
  ADR-0009, `docs/design/APPLICATION_UI.md`, hand test 220 (agent run 2026-11-30 and the repeat
  on 2026-12-01 with the 1.5.1 release build)
- **Code:** `crates/workbench/src/ai_chat_view.rs` (2504 lines), `agents_view.rs` (1345),
  `agents_view/sections.rs` (878), `agents_view/agents_text.rs` (365), `crates/core/src/agent_host.rs`,
  `crates/core/src/terminal_agents.rs`, `crates/ui/src/tool_windows.rs`
- **Purpose:** what the window holds today, every state an agent can be in, which building blocks
  exist, and why each finding of hand test 220 happens in the code, so the redesign starts from
  facts. Line numbers refer to the files at this commit.

The project owner's verdict that started the redesign (hand test 220, 2026-11-30): the whole AI
Chat window is "absolutely confusing"; the Agents tab mixes configured, found, running and
finished agents, card content, mode and input in one column. On 2026-12-01 with 1.5.1 he was
"not at all satisfied" with the AI Chat UI.

---

## 1. Information architecture

### 1.1 The tool window

| Property | Value | Where |
|---|---|---|
| Id / title | `ai_chat` / "AI Chat" | `crates/ui/src/tool_windows.rs:314`, `:353` |
| Action | `FerrisIDEA.AiChat` (Tools › AI Assistant, View › Tool Windows) | `tool_windows.rs:385` |
| Icon | `ferris-idea/chat` | `tool_windows.rs:417` |
| Default side | right (where the reference has its AI window); bottom before SPEC-0061 v10 | `tool_windows.rs:455-467`, `:502` |
| View | one `AiChatView` per workspace; `tab: AiTab` chooses Chat or Agents; the Agents tab is an `AgentsView` entity made on first use | `ai_chat_view.rs:245-249`, `:325-352` |

Both tabs share one header row. Everything below the header is either the Chat tab or the Agents
tab; nothing is shared between them except the header.

### 1.2 Chat tab (top to bottom)

`AiChatView::render`, `ai_chat_view.rs:2033-2503`; header `:1695-1774`; tabs `:1778-1832`.

```
┌─ header (metrics::panel_header) ─────────────────────────────────────────┐
│ AI Chat   [Chat] [Agents (n)]   <model name …truncated>      [New Chat] │  :1733-1773
│                                  └ tooltip: endpoint / "Through Codex" / │  :1755-1763
│                                    "Switch it on in Settings…"           │
├─ conversation (scroll, follows newest message) ──────────────────────────┤  :2238-2324
│ (empty) "Ask about your code."                                           │  :2249-2265
│         "The open file is offered below … + attaches … @ chooses a file" │
│                                                                          │
│                          ┌ You (bubble, right, ≤88 % wide) ──────────┐   │  :2083-2121
│                          │ 📎 chip  📎 chip                           │   │
│                          │ question as Markdown                       │   │
│                          └────────────────────────────────────────────┘   │
│ Assistant                    [Copy] [‹] 2 / 3 [›] [Regenerate]           │  :2134-2226
│ answer as Markdown: headings, lists, tables, quotes, links (confirm),    │  :1536-1694
│ inline code chips                                                        │  :1066-1146
│ ┌ code block header: python   [Copy][Insert at Caret][Replace Sel.][Apply…]│ :1229-1395
│ │ lines in syntax colours, scroll sideways, fade + thin bar when wider   │  :1147-1228
│ │ (shell block: [Insert into Terminal])                                  │
│ │ Apply… → inline diff preview "+2 −0" [Cancel] [Apply Changes]          │  :1396-1535
│ └                                                                        │
│ <error in red> (role Status)                                             │  :2266-2274
│ [Regenerate]   (when the newest question got no answer)                  │  :2277-2279
│ [Use the Anthropic API…] [Open Claude Code in the Terminal]              │  :2280-2324
│   (only for the "Claude plan in the Terminal" refusal)                   │
├─ link confirmation (only after clicking a link) ─────────────────────────┤  :2326-2389
│ "Open this address in the browser?"  <url>          [Cancel] [Open]      │
├─ "Sharing: "zsh" — its last command goes with each question …"  (opt.) ──┤  :2390-2405
├─ "+" list (inline block, not a popover; only while open) ────────────────┤  :1958-2030, :2406
│ Current File · Selection · Files… · Symbol… · Problems · Terminal (last  │
│ command) · Git Diff · Commit… · Project Structure   (Commit… → commits)  │
├─ field (framed, rounded 8) ──────────────────────────────────────────────┤  :2407-2501
│ [+] [✓/+ stats.py:1-16 (offered file, dashed until clicked)] [chip ×]…   │  :1836-1956
│ Ask a question…   (1–8 lines, then scrolls; ↩ sends, ⇧↩ new line, @ file) │  :2421-2448
│ ↩ sends · ⇧↩ new line   |  ● Answering… 12 s — Esc stops  |  <info>  [Send|Stop]│ :2449-2499
└──────────────────────────────────────────────────────────────────────────┘
```

Keys (`ai_chat_view.rs:958-981`): Enter asks; Escape closes the link question, the "+" list or the
Apply preview; in an empty field it removes the last chip; while answering it stops; otherwise it
hides the window.

### 1.3 Agents tab (top to bottom)

`AgentsView::render`, `agents_view.rs:1275-1320`; parts in `agents_view/sections.rs`. The tab
replaces the whole area under the header; the header shows only the title, the two tabs and an
empty spacer (`ai_chat_view.rs:1773`, `:2035-2046`).

```
┌─ header ─────────────────────────────────────────────────────────────────┐
│ AI Chat   [Chat] [Agents (1)]                                            │
├─ A. Agent list (max 150 px, scrolls; role List "Agents, N need you") ────┤  sections.rs:192-254
│ Agents                                                                   │
│ (empty) "No agent yet. Start one under Add or start an agent."           │  :239-246
│ codex-1 — fix the parser             [Needs input]  (badge = button)     │  :114-175
│ gemini-2                             [Needs input]                       │
│ Claude Code — add a test             Working        [Stop]               │
│ Claude Code — earlier task           finished earlier   [Continue]       │  agents_view.rs:1139-1181
├─ B. "▸ Add or start an agent (5)" disclosure (closed while a row exists) ┤  sections.rs:257-316
│ ▾ open (max 220 px, scrolls):                                            │  :320-412
│   <config problem in red>                                                │
│   "No agent is configured. Add one found on this computer, or write it   │
│    into agent-host.toml in your settings folder."                        │
│   Codex (codex-acp)                                        [Start]       │  :348-364
│   Claude Code (Terminal)  [Mode: Manual] [model____] [Start]             │  agents_view.rs:1085-1136
│   Found on this computer                                                 │
│   Gemini CLI — /opt/homebrew/bin/gemini --acp              [Add]         │  sections.rs:375-410
├─ note (role Status, muted, one line or more) ────────────────────────────┤  agents_view.rs:1301-1317
│ "codex-1 started in Default, which asks before changes; choose another…" │
├─ 1 px separator ─────────────────────────────────────────────────────────┤
├─ C. Card of the selected agent ──────────────────────────────────────────┤  sections.rs:559-626
│ codex-1 — fix the parser                    Needs input  [Stop] [Show terminal]│ :629-688
│ ┌ needs-you block (2 px focus border, max 240 px, scrolls, no bar) ─────┐ │  :473-555
│ │ The agent waits for your answer          (heading, warning colour)   │ │
│ │ <agent's reason, summary up to 12 lines / 800 chars>                 │ │
│ │ "Type your answer in the task field below."                          │ │
│ │  — or: permission cards with diff and [Allow once] [Reject]          │ │  agents_view.rs:950-1082
│ │  — or: "Choose how to sign in…" [Sign in: Log in with Google] […]    │ │  sections.rs:416-439
│ │  — or: Claude Code's words + [Show terminal]                         │ │
│ └──────────────────────────────────────────────────────────────────────┘ │
│ [Mode: Default] [Model: gpt-x]  Ferris IDEA tools: on (your agent rights)│  agents_view.rs:687-758
│ ┌ output (flex, scrolls, follows newest entry) ─────────────────────────┐ │  sections.rs:605-624
│ │ prompt                                                               │ │  :691-764
│ │ fix the parser            (semibold)                                 │ │
│ │ stderr  [Details]                                                    │ │
│ │ <summary, dimmed>                                                    │ │
│ │ (Details open: raw masked text in editor font on island background)  │ │
│ │ message / thought / tool_call / plan / permission / host / changes … │ │
│ │ ┌ Turn 1 changed 2 file(s)                    [Undo turn 1] ┐        │ │  agents_view.rs:1183-1272
│ │ │ src/a.rs                     modified +3 −1 (click opens)  │        │ │
│ │ └───────────────────────────────────────────────────────────┘        │ │
│ └──────────────────────────────────────────────────────────────────────┘ │
│ [file.rs (1200 chars) ×]  (attachments)                                  │  sections.rs:782-812
│ "Describe the task for the agent (Enter sends, Shift+Enter: new line)"   │  :574-585, :813
│ ┌ task field (min 44 px; 2 px focus border while it waits for an answer)┐│  :814-837
│ └──────────────────────────────────────────────────────────────────────┘ │
│                                   [+ File] [+ Selection] [Send]          │  :838-876
└──────────────────────────────────────────────────────────────────────────┘
```

Observations on the structure (not bugs, but what makes it hard to read):

- Four lists of different things share one column: running agents, earlier Claude Code sessions
  (in the same list, with another action), configured agents and found programs (in the
  disclosure). Configured, found and started agents use the same visual row.
- Stop exists twice for the selected agent: in its list row (`sections.rs:159-174`, only for
  Working/Idle/Unknown) and in the card header (`:666-676`, whenever the process runs, including
  Needs input and Failed-but-alive). The two rules differ.
- The agent's reason is shown up to three times: in the needs-you block (`:521`, `:528`), in the
  line above the task field ("The agent is needs input: …", `:580-584`, also ungrammatical) and
  in the state entry of the output (filtered out, `:620`, but kept in `texts()`).
- Mode and Model are buttons that **cycle** to the next offered value on click
  (`agents_view.rs:647-673`); there is no list to choose from, so reaching "Default" from "Full
  Access" goes through every other mode (hand test 220: Full Access → Read Only → Default).
- The output shows every protocol entry kind with its raw kind name (`stderr`, `tool_call`,
  `host`, `changes`) as a label (`sections.rs:707-712`). Each line of the agent's stderr is its
  own entry (`agent_host.rs:1500-1510`).
- No tooltip exists anywhere in the Agents tab (`agents_view.rs` and `sections.rs` use no
  `Tipped`), and no element has an icon; every button is the same small framed text button
  (`agents_view.rs:229-247`), so Allow, Sign in, Stop, Start and Add look alike.
- The Agents tab has no key handling of its own beyond the list (Up, Down, Enter), the
  needs-you block (Enter, Escape) and Enter in the task field; Escape in the tab does not hide the
  window as it does in the Chat tab.

---

## 2. States of an agent row and card

The state words come from `state_words` (`agents_view.rs:213-223`); what an agent "needs" from
`needed_of` (`agents_view.rs:771-791`). The tab title counts hosted agents in Needs approval or
Needs input plus terminal sessions that need the person (`agents_view.rs:401-418`,
`ai_chat_view.rs:1780-1785`).

### 2.1 Hosted ACP agents (Codex, Gemini CLI, Antigravity, Claude ACP adapter)

State derivation: `Facts::derive`, `agent_host.rs:835-927` (first matching rule wins, SPEC-0348
behaviour 7).

| Situation (detail text) | State | List row: badge · action | Needs-you block | Task field line | Counted |
|---|---|---|---|---|---|
| Starting ("starting: initialize and open the session") | Working | "Working" dim · Stop | — | "The agent is working: …" (disabled) | no |
| Sign-in needed ("sign in through the agent to open the session: <reason>") | Needs input | **Needs input** button → sign-in | "Sign in to continue": reason, hint, `Sign in: <method>` per method | "The agent is needs input: …" | yes |
| Sign-in running ("signing in through `m`: finish it where the agent opened it…") | Working | "Working" · Stop | — | working | no |
| Sign-in failed ("signing in through `m` failed: …; try again…") | Needs input | **Needs input** → sign-in | same block, buttons `Try again: <method>` | needs input | yes |
| Signed in but no session ("signed in through `m`, but the agent opens no session: …") | Failed | "Failed" warning · none | — | "The agent is failed: …" | no |
| Session open, no prompt yet ("the session is open and waits for the first prompt") | Needs input | **Needs input** → task field | "The agent waits for your answer": reason + "Type your answer in the task field below." | enabled; field framed in focus colour | yes |
| Prompt running ("a prompt is running") | Working | "Working" · Stop | — | disabled with reason | no |
| Recording changes ("recording what the turn changed…") | Working | as above | — | disabled | no |
| Permission requests wait ("N permission request(s) wait; the first: request k") | Needs approval | **Needs approval** → approval | "Needs your approval": one card per request: kind, title, "You refused a similar request…", file + diff (≤400 lines), `allow_once` and `reject_*` buttons (Allow reserved for the person) | disabled | yes |
| Turn ended with an error ("the agent answered the prompt with an error: …") | Needs input | **Needs input** → task field | "The agent waits for your answer" + summary of the error | enabled, framed | yes |
| Turn stopped at token / request limit, refusal | Needs input | as above | as above | enabled | yes |
| Turn ended normally ("the last turn ended; waits for the next prompt") | Idle | "Idle" dim · Stop | — | enabled | no |
| Unknown stop reason / unreadable line / output closed | Unknown | "Unknown" warning · Stop | — | disabled | no |
| Stop in progress ("stopping") | Working | "Working" · Stop | — | disabled | no |
| Ended, stopped by the host ("stopped (exit code …)") | Done | "Done" dim · none | — | "The agent is done: …" | no |
| Ended with exit code 0 / other code or signal | Done / Failed | "Done" / "Failed" | — | disabled | no |
| Protocol failed (`fatal`) | Failed | "Failed" warning · none (card header still offers Stop while the process lives) | — | disabled | no |

Card header for every hosted agent: label `<id> — <title>`, state word (warning colour when it
needs the person), Stop while the process runs (`sections.rs:629-688`). Under it: Mode (only if
the agent offers modes; "(no questions)" in warning colour for Full Access, YOLO, Bypass, Auto
Edit, Accept Edits, `agents_text.rs:196-208`), Model (only if the agent offers models), and
"Ferris IDEA tools: on (your agent rights)" when `ide_tools` lists the agent
(`agents_view.rs:687-758`). After the session opens, the tab switches it once to the agent's
safest mode and says so in the note (`agents_view.rs:375-398`, `agents_text.rs:233-247`).

### 2.2 Claude Code (Terminal) sessions

State machine: `Registry::apply`, `terminal_agents.rs:593-675`; polled four times a second by the
Agents tab (`agents_view.rs:347-371`); the diff-viewer override in `list()` (`:713-738`).

| Event / situation | State | Detail shown | Row action |
|---|---|---|---|
| Started, no event yet | Needs input | "Claude Code is starting; answer it in its terminal if it asks" | badge → terminal block |
| 30 s without any event | Unknown | "Claude Code reports no state; are its hooks switched off?" (`:530-537`) | Stop |
| `SessionStart` | Needs input | "waits for your first prompt" | badge |
| `UserPromptSubmit` | Working | "works on your prompt"; output gets the prompt; title = first line | Stop |
| `PreToolUse` / `PostToolUse` (main agent, or subagent inside the turn) | Working | "works on your prompt" | Stop |
| same with `agent_id` after `Stop` (background agent) | Idle | "the turn ended; a background agent of Claude Code still works" (v3.1) | Stop |
| `Notification` `permission_prompt` | Needs approval | "answer Claude Code in its terminal" | badge → block with Show terminal |
| `Notification` other types (e.g. idle) | Needs input | Claude Code's message | badge |
| Working while a link proposal waits in the diff viewer | Needs approval | "review the proposed change in the diff viewer" | badge |
| `Stop` | Idle | "the turn ended; waits for your next prompt"; output gets the last answer and "Turn N ended, k file(s) changed" | Stop |
| Stop pressed in the tab (Escape sent) | Needs input | "interrupted; waits for your next prompt"; turn closed as interrupted (`:695-711`) | badge |
| `SessionEnd` or terminal tab closed | Done | "Claude Code ended" / "the terminal of Claude Code was closed" | none |
| Session of an earlier run | (row "finished earlier") | title masked | Continue |

Card header: label "Claude Code — <title>", state word, Stop and Show terminal while it runs
(`sections.rs:666-687`). The mode line of the session (`terminal_agents.rs:239-257`: "asked for:
<mode>, not yet confirmed", "Mode: …", "Mode in force: … (you chose …)") is available in
`terminal_rows()` (`agents_view.rs:476-490`) but **is not drawn** in the v4 card: the options row
is drawn only for hosted agents (`sections.rs:596-604`), so SPEC-0357 behaviour 17 is visible only
over MCP. The task field says "Type in Claude Code's terminal" and Send only sets the note
(`agents_view.rs:545-549`).

### 2.3 Empty and transitional states of the tab

| Situation | What the tab shows |
|---|---|
| No agent configured, nothing found, no Claude Code | list: "No agent yet…"; disclosure open with "No agent is configured…" |
| `agent-host.toml` broken | disclosure open with the problem in red; Start refused with "Nothing can be started: …" |
| No settings folder | problem "no settings folder is known, so no agent is configured" (`agents_view.rs:330-333`) |
| No agent selected | card without header; field line "Start an agent, then describe the task here" |
| A row exists | disclosure closed unless the person opened it (`agents_view.rs:827-835`) |

---

## 3. Components and GPUI building blocks available

GPUI is vendored (`vendor/gpui`, 0.2.2 plus local changes). Everything below exists in the code
today and can be reused; a designer can assume these are cheap.

### 3.1 Layout, scrolling, lists

| Block | How | Pointer |
|---|---|---|
| Flex rows and columns, gaps, padding, rounded frames, borders | `div().flex().flex_col().gap_2().p_2().rounded(px(6.)).border_1()` | everywhere, e.g. `sections.rs:473-513` |
| Scroll area with programmatic scroll | `.id(..).overflow_y_scroll().track_scroll(&ScrollHandle)`, `scroll_to_bottom()` | `sections.rs:605-611`, `agents_view.rs:368`, `:1289`; chat `ai_chat_view.rs:2238-2248` |
| Max-height area that scrolls | `.max_h(px(..)).overflow_y_scroll()` (no visible bar by itself) | `sections.rs:223-225`, `:322-323`, `:498-499` |
| Visible vertical scroll bar (draggable, page click, semantic node) | `crate::scroll_bar::vertical(id, name, &handle, colour)` | `crates/workbench/src/scroll_bar.rs:88`, used in `services_view.rs:4233` |
| Sideways overflow with fade and thin bar | chat code blocks | `ai_chat_view.rs:1147-1228` |
| Virtualised list (fixed row height) | `gpui::uniform_list` + `UniformListScrollHandle` | `bookmarks_view.rs:558`, `branches_view.rs:567`, `diff_view.rs:558` |
| Truncation with "…" | `.truncate()` / `.whitespace_nowrap().overflow_hidden()` | `ai_chat_view.rs:1747`, `sections.rs:151-157` |
| Markdown renderer (headings, lists, tables, quotes, links, code chips, code blocks) | `crate::ai_markdown` + `AiChatView::blocks/flow/code_block` | `ai_chat_view.rs:1066`, `:1229`, `:1536` |
| Diff lines of a proposed edit | `diff_lines()` | `agents_view.rs:258-267` |

### 3.2 Controls

| Block | Pointer | Notes |
|---|---|---|
| Standard button with **primary** variant | `crate::metrics::button(id, label, primary)` | `metrics.rs:150`; used for Send and link Open (`ai_chat_view.rs:2480`, `:2375`; Apply Changes `:1516`). The Agents tab does not use it. |
| Agents' small button (one style only) | `agents_view::button` | `agents_view.rs:229-247` |
| Chat's small button (with pressed state) | `small_button` | `ai_chat_view.rs:1003-1028` |
| Tool window header, title, header buttons, header tabs | `metrics::panel_header`, `panel_title`, `header_button`, `header_tab` | `metrics.rs:259`, `:273`, `:284`, `:196`; the Chat/Agents tabs are hand-made (`ai_chat_view.rs:1786-1817`) and not `header_tab` |
| Menu frame and item (popup look) | `metrics::menu_frame`, `metrics::menu_item` | `metrics.rs:122`, `:134` |
| Text field / multi-line field | `EditorView::field` inside a framed `div` | `editor_view.rs:1259`; agents `agents_view.rs:293`, `:300`; chat `ai_chat_view.rs:2421-2448` |
| Field frame | `metrics::field_frame` | `metrics.rs:176` |
| Checkbox-like chip (offered file) | `Role::CheckBox` with dashed/solid border | `ai_chat_view.rs:1876-1922` |
| Disclosure | hand-made header row with ▸/▾, `Role::Button` + `.expanded(open)` | `sections.rs:285-316` (no shared component) |

### 3.3 Popovers, menus, tooltips

| Block | Pointer | Notes |
|---|---|---|
| Popover / dropdown anchored to a point, drawn above everything | `gpui::deferred(gpui::anchored().position(..).snap_to_window_with_margin(..).child(frame))` | `git_log_view.rs:1914-1915`, `:2668-2672`; `run_view.rs:1000-1001`; `services_view.rs:5756` |
| Placement helpers (below/above caret, submenu side, rows that fit) | `popup_place::place_at_caret`, `place_over_caret`, `submenu_left`, `rows_that_fit` | `popup_place.rs:50`, `:59`, `:91`, `:99` |
| Context menu model (items, shortcuts, enabled state) | `context_menu.rs` (`MenuItem`, `MenuEntry`, builders per area) | `context_menu.rs:44`, `:1119-1132`; workbench rendering `workbench_menus.rs:376-479` |
| Tooltips (title, shortcut from the keymap, details; declared for the UI driver) | trait `Tipped`: `.tip(control)`, `.tip_text(name, Tip)`, `.tip_with(name, make)` | `tips.rs:45-90`; used in the chat header (`ai_chat_view.rs:1755`) and code blocks (`:1338`); none in the Agents tab |
| Modal question (alert dialog in the semantic tree) | `semantics.rs:250` (`Role::AlertDialog`) | used by window dialogs |

The chat's "+" list (`ai_chat_view.rs:1958-2030`) is an inline block that pushes the field down,
not a popover; a popover is feasible with the blocks above.

### 3.4 Focus and keys

| Block | Pointer |
|---|---|
| Focus handles per region, `track_focus`, `window.focus(&handle)`, `is_focused` | `agents_view.rs:187`, `:205-207`, `:799-814`; `sections.rs:210`, `:484` |
| Key handlers: `on_key_down` (bubble), `capture_key_down` (before children), `key_context` | `sections.rs:211`, `:485`, `:817`; `ai_chat_view.rs:2231-2233` |
| List keyboard navigation helpers (Up/Down/Home/End/Page, keymap-aware) | `list_nav.rs:44-200` |
| Declaring handled keys for the UI driver | `Semantics::handles_keys(&[..])` (`sections.rs:221`, `:492`) |

### 3.5 Semantic tree for the UI driver (SPEC-0319, ADR-0027)

Every interactive element declares itself with `.semantics(Semantics::new(Role::…).name(..)
.test_id(..).action(AxAction::Click).effects(&[Effect::…]))` (`crates/workbench/src/semantics.rs`,
builder in `crates/uidriver/src/tree.rs:272-446`). Roles are accesskit's (`uidriver/src/lib.rs:32`);
the full set includes `Tab`, `TabList`, `TabPanel`, `Menu`, `MenuItem`, `MenuListPopup`,
`Tooltip`, `DisclosureTriangle`, `Details`, `Alert`, `Log`, `Feed`, `Region`, `Toolbar`, `Status`.
In use in this window: `Button`, `List`, `ListItem`, `Group`, `Label`, `Status`, `Article`,
`MultilineTextInput`, `TextInput`, `CheckBox`, `MenuItem`, `Code`, `Link`, `Heading`,
`Paragraph`, `Table`, `Cell`, `ScrollBar`, `ProgressIndicator`. The Chat/Agents switch is
declared as two `Button`s with `.selected()`, not as `TabList`/`Tab` (`ai_chat_view.rs:1804-1811`).

States: `.selected()`, `.expanded()`, `.checked()`, `.enabled()`, `.busy()`, `.secret()`
(`tree.rs:334-376`). Effects (`tree.rs:88-113`): `None`, `Write`, `Run`, `Http`, `Trust`, … —
**`Effect::Trust` is reserved for the person**: the UI driver and agents cannot press it. In this
window it is on Allow (`agents_view.rs:1013`), Sign in (`sections.rs:434`) and Add
(`sections.rs:405`). Bounds of every node are recorded, so layout checks (no overlap, inside a
parent) can be written as window tests, as SPEC-0138 AK-9a does.

Test ids of the Agents tab: `agents-list`, `agents-row-<id>`, `agents-row-stop-<id>`,
`agents-badge-<id>`, `agents-add-area`, `agents-start-<id>`, `agents-start-claude-code`,
`agents-claude-mode`, `agents-claude-model`, `agents-add-<id>`, `agents-continue-<i>`,
`agents-earlier-<i>`, `agents-note`, `agents-card-state`, `agents-stop-<id>`, `agents-show-<id>`,
`agents-needed`, `agents-needed-text`, `agents-needed-show`, `agents-card-<request>`,
`agents-allow-…`, `agents-reject-…`, `agents-sign-in-<i>`, `agents-mode`, `agents-model`,
`agents-entry-<seq>`, `agents-details-<seq>`, `agents-raw-<seq>`, `agents-changes`,
`agents-undo`, `agents-change-file-<i>`, `agents-context-<i>`, `agents-prompt`,
`agents-attach-file`, `agents-attach-selection`, `agents-send`, `agents-config-problem`.
Chat: `ai-tab-chat`, `ai-tab-agents`, `ai-model`, `ai-new`, `ai-message-<i>`, `ai-copy-answer-<i>`,
`ai-answer-previous/next/variant`, `ai-regenerate`, `ai-code-<action>-<n>`, `ai-add`,
`ai-add-<kind>`, `ai-context`, `ai-chip-remove-<i>`, `ai-question`, `ai-send`, `ai-stop`,
`ai-progress`, `ai-error`, `ai-link-confirm`, `ai-link-open/cancel`, `ai-plan-api`,
`ai-plan-terminal`. A redesign that keeps these ids keeps the window tests
(`crates/workbench/tests/it/agents_window.rs`, `ai_assistant_handtests.rs`) cheap to update.

### 3.6 Data the views can show (already available, not drawn)

- Hosted agent snapshot (`agent_host.rs:678-728`): `started_at`, `state_since`, `turns`,
  `last_stop_reason`, `exit_code`, `notices` (newest 20), mode/model descriptions, `pid`,
  `protocol_version`. None of the times are drawn (no "for 2 min", no "last turn 10:15").
- Terminal session snapshot: chosen and reported mode, model, turns (`terminal_agents.rs:239-257`).
- Changes of every kept turn (8), not only the newest (`agents_view.rs:932-940` draws only the newest
  with files).

---

## 4. Hand test 220 findings: root cause and fix sketch

### 4.1 "Details" / "Hide details" only changes the label (2026-12-01, finding e)

**What the code does.** `entry()` draws the kind, a Details toggle when `readable()` shortened or
replaced something, the summary, and — while open — the raw masked text **below** the summary
(`sections.rs:691-764`). The toggle flips `self.details` and calls `cx.notify()`
(`sections.rs:721-728`). The window test passes because it checks only that the node
`agents-raw-<seq>` exists in the semantic tree (`tests/it/agents_window.rs:639-646`), not that it
is in view or differs visibly.

**Root cause (from the code; not reproduced on screen):**
1. The raw block is **appended under the summary instead of replacing it**
   (`sections.rs:732-763`). For a stderr line the summary is the same line with only the JSON part
   replaced, so the visible top of the opened entry reads the same as before. When the entry was
   shortened by length (12 lines / 800 chars, `agents_text.rs:9-11`, `:164-179`), the raw text
   starts with exactly the summary's characters.
2. The raw block is **never scrolled into view.** The output follows the end only when a new
   entry or change arrives (`agents_view.rs:1281-1290`); a toggle changes neither, so for the
   entries at the bottom (which is where the view sits, since it follows the newest entry) the
   opened text lands below the visible area. While the agent writes to stderr, every new line
   scrolls to the bottom again (`agents_view.rs:363-369`), moving an opened entry away.
3. Codex writes one log line per stderr entry (`agent_host.rs:1500-1510`), so there are many
   Details buttons on near-identical entries; which one was opened is not obvious.

**Fix sketch.** Show Details **in place of** the summary (or in a popover/expander that pushes
the rest down and is scrolled into view with `ScrollHandle::scroll_to_item`/an explicit offset);
pause "follow newest" while an entry is open or while the person has scrolled up; group stderr
into one collapsed "Agent log (N lines)" entry; add a window test that compares the drawn bounds
of `agents-raw-<seq>` with the output's bounds (visible) and its text with the summary
(different).

### 4.2 stderr raw with ANSI colour codes and JSON (finding d)

**Root cause.** `read_stderr` pushes each stderr line verbatim, cut at 2000 characters, with no
escape-sequence removal (`agent_host.rs:1500-1510`). `readable()` only replaces JSON objects and
arrays and shortens; it knows nothing of ANSI (`agents_text.rs:25-42`). `next_json` tries every
`[`, including the `[` of each `ESC[2m` sequence, and skips them only because they fail to parse
(`agents_text.rs:46-65`). A stripper exists elsewhere but is private to the build-output parser
(`crates/core/src/build_errors.rs:36-60`). Codex (`codex-acp`) logs through `tracing` with colours
and JSON payloads on stderr, so the card shows `␛[2m2026-…␛[0m ␛[31mERROR␛[0m …` and, where the
JSON was not parsable (cut at 2000 chars, escaped inside a string), the JSON itself. stderr
entries are drawn as normal output entries, only dimmed (`sections.rs:693`, `:741`).

**Fix sketch.** Strip CSI/OSC sequences at ingest in `agent_host` (move `strip_ansi` to a shared
helper and also drop OSC `ESC]…BEL`); recognise `tracing`-style lines (`<time> <LEVEL> <target>:
<message> key=value`) and keep level + message; show stderr not in the conversation but in one
collapsed "Agent log" with a count and the highest level (ERROR/WARN in the warning colour), and
lift an ERROR line's message into the card's status only when the agent has failed or needs the
person. Keep the raw text reachable (Details / copy), masked.

### 4.3 No model choice when the adapter lists none, and no explanation (finding c)

**Root cause.** The host reads models only from `session/new`'s
`result.models.availableModels` (`agent_host.rs:1346-1349`); `codex-acp` 0.16.0 answered none in
the hand test. The card draws the Model button only when that list is non-empty
(`agents_view.rs:731-749`) and says nothing otherwise. The model can only be switched to one the
agent offers (`agent_host.rs:1966-2000`, SPEC-0348 behaviour 33); there is no free-text model for
ACP agents (Claude Code (Terminal) has one, `agents_view.rs:1106-1123`). The only way left is to
put agent-specific arguments into `agent-host.toml` by hand (`-c model="…"` in the hand test),
which the window neither offers nor explains. When the turn then fails with
`model_not_in_accessible_catalog`, the error does not connect to "the model comes from
`~/.codex/config.toml`".

**Fix sketch.** Always show a Model line for a hosted agent: the model in force when the agent
reports one, else "set by <agent>'s own settings (it offers no choice here)" with a tooltip that
says where (for known adapters: Codex `~/.codex/config.toml` or `-c model=`; Gemini settings);
when the agent reports models, a dropdown (popover, §3.3) instead of a cycling button; for known
adapters an optional "model" per configured agent in the Start area that becomes the adapter's
argument; map known errors (`model_not_in_accessible_catalog`, "not supported when using Codex
with a ChatGPT account") to a sentence naming the model and the fix. Whether newer ACP versions
offer models through other fields (for example session configuration options) should be checked
against the protocol before relying on it [to verify].

### 4.4 Text fragment "30 column 25" overlaps the "Mode: Default" line (finding f)

**What is drawn there.** After Codex's failed turn the agent is Needs input with the detail "the
agent answered the prompt with an error: <message>" (`agent_host.rs:1356-1360`, message up to 500
characters). The card draws, directly above the Mode row: the needs-you block with that reason
as summary (up to 12 lines / 800 chars) and a hint (`sections.rs:527-533`, `:457-470`). The
block is `flex_none`, at most 240 px high and scrolls inside without a visible scroll bar
(`sections.rs:494-499`, `NEEDED_HEIGHT` `:25`); the Mode row follows with only 4 px top padding
(`sections.rs:596-604`). "…line 30 column 25" is the shape of a parse-error position in the
agent's message (TOML or JSON) that wrapped onto its own line.

**Root cause (most likely; not reproduced on screen, no screenshot in the record):** the block
clips its content at 240 px with no scroll bar, fade or gap, so the last visible line is cut
mid-height at the block's bottom border, 4 px above the Mode button: a half-drawn line of the
reason sits on top of the "Mode: Default" line. The block's content can exceed 240 px easily:
heading + up to 12 lines of summary at `text_sm` + hint + gaps + padding. The same reason is
also repeated in the line above the task field (`sections.rs:580-584`). A second candidate, to be
excluded by a bounds test, is text measured at one wrap width and painted at another in this
nested flex/scroll layout (`vendor/gpui/src/elements/text.rs:344-377` caches the measured size
and reuses it when a later pass has no definite width); a similar layout problem with chips is
documented in `ai_chat_view.rs:1091-1093` (window check C1).

**Fix sketch.** Keep the reason in the block to 2–3 lines with Details for the rest; give any
scrolling block a visible scroll bar (`scroll_bar::vertical`) or a fade; separate the block
and the options row with a real gap; draw the reason once. Add a window test from the semantic
bounds: `agents-needed-text` lies inside `agents-needed`, and `agents-needed` does not intersect
`agents-mode` (as SPEC-0138 AK-9a checks chips).

### 4.5 Sign-in buttons hard to find (2026-11-30, Gemini CLI)

**Root cause at the time.** Up to #1175 the sign-in buttons were part of the options row,
drawn after mode/model, below the state line and above a long output, with the same look as every
other button (the v3 layout, commit `4a93cbbb7`). The card said "Needs input" without saying
where.

**Since v4 (#1284).** The buttons stand only in the framed "Sign in to continue" block right under
the card header, the badge in the list is a button that selects the agent and moves the focus
there, and the block is tinted after the jump (`sections.rs:80-111`, `:473-525`,
`agents_view.rs:799-814`). The repeat on 2026-12-01 confirmed "Needs input" at the top and
highlighted for Codex; the Gemini sign-in itself was not repeated.

**What still works against finding them (from the code):**
- The buttons come **after** the reason text inside the same 240 px scroll box; a reason of 8–12
  lines pushes them below the box's edge, and the box shows no scroll bar (`sections.rs:518-525`).
- They use the same neutral small button as everything else (`agents_view.rs:229-247`), not the
  primary button (`metrics.rs:150`); the block's heading is in the warning colour, the frame in
  the focus colour: two accents, no clear call to action.
- They cannot be reached by keyboard by design (Trust effect, SPEC-0357 behaviour 28), so Tab does
  not land on them either; nothing says "click one of these".
- A row of four methods ("Log in with Google", "Gemini API key", "Vertex AI", "AI API Gateway")
  has no explanation of which one fits an individual account.

**Fix sketch.** Put the call to action first: one short sentence ("Gemini CLI needs you to sign
in"), then the methods as primary/secondary buttons (the agent's first method primary), the
reason under Details; methods with a description from the agent (`Offer.description` is already
kept, `agent_host.rs:519-528`) as a tooltip; never inside a scroll box.

### 4.6 Card stays on "Working" (2026-11-30, Claude Code (Terminal))

**Root cause.** Claude Code's background and subagent hook events (`PreToolUse`, `PostToolUse`,
carrying `agent_id`) arrive after the main turn's `Stop`; until v3.1 every such event set the
session back to Working (`terminal_agents.rs:629-632` without the guard), so the card stayed on
Working and quitting named the agent as running work (`agents_view.rs:73-94`,
`workbench_view.rs:5106-5109`).

**Status.** Fixed in v3.1 (#1279, `75381f2fe`): the turn is open from `UserPromptSubmit` to
`Stop` (`terminal_agents.rs:298-299`, `:620`, `:667`), and a background event after the turn
leaves the session Idle (`:625-628`); unit test
`background_agent_events_after_the_turn_keep_it_idle` (`:1254`). The 2026-12-01 repeat did not
re-run step 1, so it is **not yet confirmed by a person**.

**Remaining risks in the code.**
- A `Notification` that is not a permission prompt (Claude Code's idle reminder after a finished
  turn) turns an Idle session into **Needs input** and counts it in "Agents (n)"
  (`terminal_agents.rs:633-656`): the card changes state without anything to do.
- `PreToolUse`/`PostToolUse` **without** `agent_id` after `Stop` still set Working
  (`:629-632`); background shell commands of the main agent are not agents and are not marked.
- The state is advanced only by the Agents tab's poll (`agents_view.rs:347-350`); the registry
  itself does not poll, and the quit question reads it without polling first
  (`workbench_view.rs:5106-5109`). The state machine depends on a view existing.
- The card does not show the mode Claude Code reports (§2.2), so a mode mismatch is invisible in
  the window.

**Fix sketch.** Treat non-permission notifications as information (a line in the output) unless
the session is already waiting; poll the registry from the workbench, not the view; show the
reported mode in the card; the redesign should show "turn ended 10:15" so a stale state is easy
to spot.

### 4.7 Other findings of hand test 220 that touch this window

- **Codex started in "Full Access"** (2026-11-30, finding 2b): fixed by v4 behaviour 30
  (`agents_view.rs:375-398`); confirmed on 2026-12-01 ("starts in Default").
- **Raw JSON (model list, error object) in the card** (finding 2a): addressed by `readable()`
  (`agents_text.rs:25-161`) for output entries, the needs-you reason and the field line; stderr
  (§4.2) and Details (§4.1) remain.
- **Gemini card kept "Needs input" with the same sign-in buttons after signing in**: fixed by
  SPEC-0348 v3.1 (`agent_host.rs:1316-1322`: signed in but no session → Failed, no buttons).
- **Inline completion inserted a Markdown fence and an extra `}`** and two wording differences on
  the settings page: outside this window (SPEC-0157, SPEC-0162, SPEC-0138 behaviour 13).

---

## 5. MCP tools for this window (ADR-0008)

| Tool | What it covers | Right | Pointer |
|---|---|---|---|
| `ai_assistant` | Chat state: on/off, endpoint, model or subscription, Claude plan mode, `key_stored` (never the key), completion settings, attachment budgets, waiting chips (metadata only), shared tabs, `answers`, `answer_variants`. Read-only; agents cannot switch it on, send, attach or regenerate. | none | `crates/mcp/src/lib.rs:8598-8603`; effects `effects.rs:219` |
| `terminal_read`, `run_output` | What the chat could attach from terminals and the Run window (masked, budgeted) | `terminal-read` / none | SPEC-0313 behaviour 9 |
| `agent_host_list` | Configuration file, problems, configured agents, hosted agents with state, detail, approvals, modes, models, `needs_sign_in`, `sign_in_retry`, notices; `terminal_sessions` (Claude Code in the window); `resumable_sessions` | none | `crates/mcp/src/agent_host.rs:263-346` |
| `agent_host_detect` | ACP programs found on this computer; never adds one | none | `agent_host.rs:563-580` |
| `agent_host_start` | Start a configured agent (dry run by default) | `agents` | `agent_host.rs:347-432` |
| `agent_host_prompt` | Send a prompt while Needs input / Idle | `agents` | `agent_host.rs:434-450` |
| `agent_host_read` | Output entries and waiting requests, with wait | `agents` | `agent_host.rs:452-502` |
| `agent_host_respond` | Answer a permission request; `allow_always` refused; approving options reserved for the person | `agents` | `agent_host.rs:504-561` |
| `agent_host_changes` | Files of a turn, unified diff, undo of the newest turn | `agents` for undo | `agent_host.rs:582-655` |
| `agent_host_configure` | Switch mode and/or model to one the agent offers | `agents` | `agent_host.rs:657-691` |
| `agent_host_stop` | Stop a hosted agent | `agents` | `agent_host.rs:693-` |
| `tool_windows` | Show, move, set the mode of the AI Chat tool window | per change | `crates/mcp/src/window_tools.rs:202` |
| `ui_snapshot`, `ui_find`, `ui_act`, `ui_expect`, `ui_screenshot`, `ui_tooltips`, `ui_trace`, `ui_command`, `ui_driver_status`, `ui_driver_stop` | Operate and check the window through its semantic tree; refuse Trust effects (Allow, Sign in, Add) | declared effects | SPEC-0319; `crates/mcp/src/groups.rs` |

**Gaps against ADR-0008 for the redesign to keep in mind:** starting Claude Code (Terminal) and
Continue exist only in the window (`agent_host_list` only reads `terminal_sessions` and
`resumable_sessions`); Stop and Undo turn of a Claude Code session have no tool; the Agents tab's
own view state (selected agent, open area, note, which entries are expanded) is not readable over
MCP except through the UI driver; there is no tool to send a question to the chat by design
(SPEC-0138 behaviour 6). A new control in the redesign (e.g. a model dropdown, an agent log view)
needs either a tool or an explicit statement that the existing one covers it.

---

## 6. Constraints the redesign must keep

- Approving and signing in stay the person's (Effect `Trust`, pointer only, no "always allow",
  no timer) — SPEC-0357 behaviours 8, 9, 28; SPEC-0349 behaviour 7.
- Agent text is untrusted: shown as text, never as links or markup, secrets masked — SPEC-0357
  behaviour 6, SPEC-0313 behaviour 6.
- The chat sends nothing unasked; the open file is only offered — SPEC-0138 behaviour 9.
- Look and feel close to the reference's tool windows (ADR-0009): Jewel metrics, the shared
  header (`metrics::panel_header`), the brand palette only for colours (ADR-0018); brand rules
  for docs do not apply to the application UI (`docs/design/APPLICATION_UI.md`).
- Weaknesses of the reference are not copied (CLAUDE.md rule 9): new deviations go to
  `IMPROVEMENTS.md` (open items here: IMP-0588, IMP-0589, IMP-0590).
