# SPEC-0363: AI Chat window — sessions, needs-you dock, queue and agent inbox

- **Version:** 1.18 · **Date:** 2027-01-01 (v1.18: Tab goes to every button of a sign-in, behaviour 69, AK-58); 2026-12-31 (v1.17: where a program moved the focus, the person's key
  decides nothing, behaviour 29, AK-57); 2026-12-30 (v1.16: the announcements are built, behaviour 68, AK-56); 2026-12-29 (v1.15: Sessions and agents applies at once, by mouse and by
  keys, and asks before the keyboard may approve, behaviour 72, AK-55, roadmap M25.3); 2026-12-25 (v1.14, hand test 223: the session switcher, Find
  Agents, the start card, Continue, Run once and Start in a confined terminal work with the
  keyboard, and Tab goes the whole round while a request waits; behaviours 3, 13, 15, 29, 57, 69,
  AK-50 to AK-54) · 2026-12-24 (v1.13, hand test 223: the message field wraps long
  lines, grows and scrolls; behaviour 48a, AK-49) · 2026-12-24 (v1.12, hand test 223: +, ⋯ and the chat's Attach list
  work with the keyboard; behaviours 3, 4, 69, AK-48) · 2026-12-24 (v1.11, hand test 223: the
  Model control works with the keyboard as the Mode control does, also where the agent sets its model itself; behaviours 38, 39,
  69, AK-47) · 2026-12-24 (v1.10, hand test 223: an agent's messages are drawn with
  their Markdown and still bring nothing to press but links to files of the project; behaviour 43,
  AK-46) · 2026-12-24 (v1.9, hand test 223: the lines that say how an agent was
  started are one closed row "Start details", and the transcript's rows open and close with the
  keyboard; behaviours 40, 69, AK-45) · 2026-12-23 (v1.8: a mode without questions is confirmed only when
  the switch is possible, else its place says why not, and the sentence says what the mode really
  does and where; the Mode control works with the keyboard; behaviours 36, 37, 69, AK-44) ·
  2026-12-14 (v1.7: AK-43 — an item that cannot be used now stays
  enabled, so choosing it can open its fix; it shows the reason as its second line) · 2026-12-13 (v1.6: the AI Chat part of the AI settings redesign
  after hand test 223, approved by the project owner 2026-12-13 — one state word in the header and no switch
  in it, a panel in place of the composer while chat is not ready, the + menu with a second line
  saying where each item runs, every unavailable item listed with its reason and opening its fix,
  AI Settings… as its last item, the sign-in token item moved to the Claude Agent session's ⋯;
  behaviours 2, 3, 4, 5, AK-42, AK-43; SPEC-0368 v2.5) · 2026-12-08 (v1.5: hand test 221 findings d, g and k — the
  question card keeps every answer the agent offers, a failed tool call reads "Could not run …",
  a Markdown link in agent text is its label and one to a file of the project opens it; behaviours
  32, 41, 43, AK-41) · 2026-12-08 (v1.4: an agent with the login keychain is warned of in
  its sign-in card and its status line, behaviours 31 and 37, AK-40, SPEC-0348 v5.4 behaviour 42)
  · 2026-12-08 (v1.3: the sign-in card shows the page the agent asks
  to open, with Open in browser and Copy link, behaviour 31, AK-39, SPEC-0348 v5.3 behaviour 44) ·
  2026-12-07 (v1.2: behaviour 20 reads the macOS permission again
  when a notification is due, after hand test 221) · 2026-12-04 (v1.1: plan sessions of SPEC-0368 — the + item "Claude
  Agent (your plan)", the kind `claude_plan`, `ai_queue` `add` refuses them; behaviours 3, 73,
  75) · 2026-12-01 (v1: the redesign of the AI Chat tool window after hand
  test 220; base design "Atlas" with the grafts of the arena verdict, plus an agent inbox linked to
  tickets, messages and decisions; the Project Owner's decisions Q1–Q5 of 2026-12-01)
- **Sources:**
  - `DOC` [REPORT.md](../research/ai-chat/REPORT.md),
    [PATTERNS.md](../research/ai-chat/PATTERNS.md) and the tool notes under
    `docs/research/ai-chat/tools/` (public vendor documentation and posts, accessed 2026-12-01,
    restated in own words): the reference's AI Chat offers per request "Allow once", a standing
    approval and "Deny", an agent's own options such as "allow for session" or "commands starting
    with …"; its chat field interrupts a running agent with a send key; its agent workspace (EAP)
    has a session list with counters and sounds, Stop on ⌃F2 and a prompt queue; ACP agent logs are
    downloaded as an archive; no accessibility of the AI surfaces is documented; other IDEs and
    agent tools for the patterns BP-01 to BP-26 and AP-01 to AP-17.
  - `GEN` [PERSONAS.md](../research/ai-chat/PERSONAS.md) (P1–P8 and their test tasks),
    [COMMUNITY.md](../research/ai-chat/COMMUNITY.md) (public community feedback, themes T1–T13,
    rules R1–R13); general knowledge of IDE tool windows (Run and Services choose their
    configuration in a header combo box; Escape returns to the editor), work queues and inboxes.
  - `OBS` OBS-0121 (the reference's agent sessions), OBS-0130 (the reference's chat and agents,
    hand test 220 on 2026-11-30 and its repetition on 2026-12-01 with release 1.5.1: the Project
    Owner found the window "absolutely confusing"; findings c–f, sign-in hard to find, a card
    staying Working).
  - `STD` Agent Client Protocol version 1 (`session/request_permission` with option kinds
    `allow_once`, `allow_always`, `reject_once`, `reject_always`; `session/cancel`; tool call kinds
    `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `switch_mode`,
    `other`; `session/set_mode`, `session/set_model`); ECMA-48 (control codes taken out of agent
    text); WAI-ARIA 1.2 roles `feed`, `article`, `status`, `log`, `alert` and live regions as
    accesskit exposes them; the freedesktop.org Desktop Notifications specification.
  - `DOC` Apple's public documentation of LocalAuthentication and UserNotifications, Microsoft's
    public documentation of Windows Hello (`UserConsentVerifier`) and toast notifications, the
    polkit manual (presence check and system notifications per platform).
  - Design inputs of this project: [ARENA.md](../design/ai-chat/ARENA.md) (verdict: Atlas as the
    base with grafts from Calm, Triage, Ledger and Fable) and the entries under
    `docs/design/ai-chat/entries/`; the Project Owner's decision of 2026-12-01 (Q1 keyboard path
    for Allow, Q2 notifications on, Q3 a mode without questions lasts for the session only, Q4
    Escape stops, Q5 a reorderable prompt queue now; an inbox for agents because people and agents
    work together with tickets and a project board).
  - Specifications built on: SPEC-0138 v7 (the chat), SPEC-0357 v4.1 (agents in the window),
    SPEC-0348 (the ACP agent host), SPEC-0313 (masking), SPEC-0319 (UI driver, effects),
    SPEC-0160 and SPEC-0358 (Claude Code and its link), SPEC-0352 (tickets and board), SPEC-0351
    (project cockpit), SPEC-0359 (task graph), SPEC-0360 (identities, messages, decisions),
    SPEC-0342 (scheduler); ADR-0008, ADR-0009, ADR-0019, ADR-0023, ADR-0027, ADR-0035; CLAUDE.md
    rules 9 and 12. IMP-0593 to IMP-0606.
- **Feature matrix rows:** F-082 (KI-Assistenz); hand test 220 (findings 1, 2a–2f, 3 and the
  overall verdict).

## Purpose
A person asks a model about code, and works with one or several coding agents, in one tool
window. Hand test 220 showed the window of release 1.5.1 as two products in one place: a Chat tab
and an Agents tab that mixed configured, found, running and finished agents, a card, a mode and an
input in one column, with the one thing the agent wanted from the person buried in it. This spec
gives every conversation — a chat with a model, a hosted ACP agent, Claude Code in its terminal —
the same shape: a session chosen in the header like a Run configuration, one transcript, one
composer, one fixed place directly above the composer where whatever the session needs from the
person waits, and a status that is always a sentence with a subject, a verb and an age. People and
agents work together on tickets and a board; what agents need from or hand to the person across
sessions and tickets is gathered in an agent inbox, without making the tool window busier.

## Behaviour

### Where
1. **One window, one conversation component.** The AI Chat tool window (`FerrisIDEA.AiChat`, id
   `ai_chat`) shows one session at a time. Chats and agent sessions are drawn by the same
   conversation component: header, optional banner, transcript, request dock, status line,
   composer, top to bottom. The Chat and Agents tabs of SPEC-0138 v7 and SPEC-0357 v4.1 are gone;
   nothing else lives in the window (no second list, no disclosure, no second input). [ARENA,
   BP-01, AP-01, AP-02, hand test 220]
2. **Header.** The shared tool window header (`metrics::panel_header`) holds, left to right: the
   title "AI Chat" (hidden below 360 px), the **session switcher** (a combo box naming the shown
   session's status icon, name and title, as the Run and Services tool windows name their
   configuration), the **needs-you count** (behaviour 16), **+** (New session), **⋯** (More) and the
   standard tool-window buttons. The switcher takes the free width and shortens the title with
   "…"; the status word of the shown session is never dropped, only the title. [ADR-0009,
   BP-02, BP-03]
   **v1.6: The chat's state in the header.** The switcher of a chat shows one state and never
   "Off" beside a connection. The plan or key badge is plain text; switching Claude's backend
   happens in Settings or in the model popup (SPEC-0368 behaviour 1), never in the header.

   | State | Switcher | Tooltip | In place of the composer |
   |---|---|---|---|
   | AI features off | "Chat · Off" | "AI features are off in Settings › Tools › AI Assistant." | **"AI features are off."** "Nothing is sent to an AI service while they are off." **Open AI Settings** |
   | not set up | "Chat · Not set up" | "Choose what chat uses." | **"Choose what chat uses."** **Open AI Settings** |
   | the plan, not signed in | "Chat · Claude ⚠" | "Claude Code is not signed in." | **"Sign in to Claude Code to chat with your Claude plan."** **Sign in…** |
   | ready, the plan | "Chat · Claude · your plan" | "Through Claude Code <version> with your Claude plan (<plan>)" | the composer |
   | ready, Anthropic API key | "Chat · <model> · API key" | the endpoint | the composer |
   | ready, another endpoint | "Chat · <model>" ("· local" for a loopback endpoint) | the endpoint | the composer |

   In the three states that are not ready the composer is replaced by the panel, so there is no
   Send that cannot send; **Open AI Settings** opens Settings › Tools › AI Assistant with the row
   that fixes it selected ("Use AI features" or "Chat uses"). [hand test 223]
3. **New session (+).** A menu: "Chat with <model>" (⌘N in the window; "Set up chat…" opening
   Settings › Tools › AI Assistant when the chat has no endpoint or model, "Switch on chat in
   Settings…" when it is off); under a separator, each configured agent of `agent-host.toml` by
   its name, which starts it at once and shows its new session (SPEC-0357 behaviour 2, moved);
   "Claude Code (Terminal)…" when `claude` is installed, which shows its start card first
   (behaviour 57); **v1.1:** "Claude Agent (your plan)" when the Claude switch is on My Claude plan
   (SPEC-0368 behaviour 5); "Find agents on this computer…" with the number found, which opens a small
   dialog listing each found ACP program with its path and **Add** (SPEC-0357 behaviour 3,
   moved; Add keeps `Effect::Trust`); "Edit agent configuration" (opens `agent-host.toml` in the
   editor). A configuration problem is a disabled line in the warning style in this menu, with
   "Edit agent configuration" as its fix. Agents are started only from this menu (or over MCP),
   never by choosing something in the composer. [BP-01, ARENA graft]
   **v1.6: Rows with a reason, grouped without headings.** The menu reads, in groups divided by
   separators and without section names: **New Chat** (⌘N; second line what chat uses, e.g.
   "Claude — your plan"); **Claude Agent** ("in this window · your Claude plan") and **Claude Code
   in Terminal…** ("Anthropic's program in a terminal tab"); each configured agent, **Find Agents
   on This Computer…** (with the number found) and **Edit Agent Configuration**; then **AI
   Settings…**. Item names are in title case as the reference's menus (ADR-0009). An item that
   cannot be used now keeps its place, is disabled, says why as its second line and, when chosen,
   opens its fix:

   | Condition | Item | Second line | Choosing it |
   |---|---|---|---|
   | AI features off | New Chat, Claude Agent, each configured agent | "AI features are off" | opens Settings › Tools › AI Assistant with "Use AI features" selected |
   | chat not set up | New Chat | "Choose what chat uses" | opens Settings › AI with "Chat uses" selected |
   | Claude not on the plan | Claude Agent | "Needs your Claude plan — Set up…" | opens Settings › AI with the Claude section selected |
   | Claude Code missing | Claude Agent | "Claude Code is not installed — Install…" | opens the install sheet (SPEC-0368 behaviour 10) |
   | signed out | Claude Agent | "Not signed in — Sign in…" | runs Sign in… (SPEC-0368 behaviour 12) |
   | no sign-in token (macOS) | Claude Agent | "Needs a sign-in token — Connect…" | opens the Connect sheet (SPEC-0368 behaviour 39a) |
   | session limit | Claude Agent | "<n> Claude Agent sessions are running" | shows them |

   "Set up chat…" and "Switch on chat in Settings…" of v1–v1.5 are replaced by New Chat with its
   reason; they showed an empty chat instead of opening Settings, contrary to this behaviour. The
   Claude Agent is listed whenever Claude Code is found (SPEC-0368 v2.5 behaviour 5); "Claude
   Agent Sign-in Token…" is no longer in this menu. "Claude Code in Terminal…" depends on no switch
   (SPEC-0368 behaviour 7). A disabled item stays reachable by the keyboard and announces its
   reason as its accessible value; its fix is an ordinary action open to UI automation (opening a
   settings page or a sheet), while the person-only controls it leads to stay reserved.
   [hand test 223]
4. **More (⋯)** of the shown session: Rename session…, Session changes (behaviour 46), Show
   agent log (behaviour 45), Show terminal (Claude Code only), Copy conversation as Markdown,
   Open inbox (behaviour 59), Close session…, then Notification settings… and AI settings….
   Stop is not in this menu: it has one place, the status line, and its key (behaviour 56).
   [BP-04, AP-09]
   **v1.6:** A Claude Agent session's ⋯ adds **Sign-in Token…** (macOS), which opens the Connect
   sheet of SPEC-0368 behaviour 39a.
   **v1.12:** +, ⋯ and the chat's Attach button have the keys of the Mode control (behaviour 36):
   Return, Space or ↓ opens the list with the focus on its first item, ↑, ↓, Tab and ⇧Tab move
   and bring the item into view, Return or Space chooses, Escape closes and goes back to the
   button. After a choice, by key or by click, the focus is in the message field or in what the
   item opened; an item added while the list is open does not move it. A key a program sent
   chooses no item that starts an agent. [GEN, CLAUDE.md rule 12]
   **v1.14:** The Find agents dialog has the same keys for its Add buttons and Close, and keeps
   Tab inside. No button has the focus when it opens or after an Add, so the Return that opened it
   adds nothing; Escape and Close as before. Run once (SPEC-0348 behaviour 59) and Start in a
   confined terminal have the same keys; in Run once the prompt has the focus first and is a stop
   beside Cancel and Run, and Return in it still sends nothing. [GEN, CLAUDE.md rule 12]
5. **Calm for chat-only use.** While no agent session exists, nothing of the agent machinery is
   drawn: no status line except while an answer streams, no mode control, no needs-you count, no
   banner; the + menu shows the chat item and, under Agents, only "Find agents on this
   computer…". With exactly one session the switcher shows it without groups and the needs-you
   count, banner and F2 are inactive. The words "agent", "mode" and "ACP" appear only once the
   person starts an agent. A freshly opened session waiting for its first prompt is Ready, not
   Needs you. [P1, P2, P7, ARENA graft from Triage]
   **v1.6:** "only Find agents on this computer…" reads: the chat item, Claude Agent when Claude
   Code is found, Claude Code in Terminal… when installed, Find Agents on This Computer… and AI
   Settings…; a Claude item's second line is not an agent word.

### Sessions and their status
6. **Session.** A session is one of: a chat with the configured endpoint (several may exist;
   ⌘N makes a new one, the earlier ones stay in the switcher); a hosted ACP agent of SPEC-0348;
   a Claude Code (Terminal) session of SPEC-0357 behaviours 13–21; an earlier Claude Code session
   that can be continued (SPEC-0357 behaviour 25). Each has an id, a **name** (the agent's entry
   name in `agent-host.toml`, else its id; "Chat · <model>" for a chat; "Claude Code" for a
   terminal session), a **title** (the first line of its first prompt, masked, at most 60
   characters, renamable), its status with the time it began, and optionally the key of a ticket
   it works on (behaviour 63). Sessions live in one registry of the workspace in `core`, shared by
   the window and the in-process MCP server (one per workspace and process, as the agent host).
   Chat sessions and queues are not kept across a restart. [SPEC-0348 behaviour 31]
7. **Status vocabulary.** Every session has exactly one status from this list, in the window, in
   announcements and over MCP alike. Each has its own icon shape (own 16 px SVG in the stroke
   style of the New UI set, `currentColor`), its word, and its group:

   | Word | Icon shape | Needs you | Group in the switcher |
   |---|---|---|---|
   | Working | circle half filled (static under reduced motion) | no | Running |
   | No sign of life | dashed circle with a question mark | no | Running, warning style |
   | Needs approval | shield with a bar | yes | Needs you |
   | Needs input | speech shape with a question mark | yes | Needs you |
   | Sign-in needed | key | yes | Needs you |
   | Error | triangle with an exclamation mark | yes, until resolved or dismissed | Needs you |
   | Ready | hollow circle | no | Chats and idle |
   | Done | circle with a check | no | Chats and idle |
   | Stopped | filled square | no | Chats and idle |

   A Claude Code session adds a terminal marker (a prompt chevron) beside its icon. [BP-02, AP-16,
   ARENA grafts, Fable]
8. **Mapping from the host.** Host states map as follows: Working → Working (also while starting
   or signing in, and a chat while an answer streams); Needs approval → Needs approval; Needs input
   with sign-in offers (SPEC-0348 behaviour 34) → Sign-in needed; Needs input after a turn that
   ended with an error, a refusal or a limit → Error; Needs input with an open session before its
   first prompt → Ready; any other Needs input → Needs input; Idle → Ready; Done → Done (the
   program ended normally) or Stopped (ended by Stop or by Escape, behaviour 55); Failed → Error;
   Unknown (SPEC-0357 behaviour 16) → No sign of life. A Claude Code turn waiting in its terminal
   for permission is Needs approval with the sentence "… is waiting for your answer in its
   terminal". [SPEC-0348, SPEC-0357 behaviour 16]
9. **Status sentences.** `core` builds for every status one sentence with the session's name as
   subject and a verb, never a bare state word: "Codex is editing src/parser.rs", "Codex is
   running cargo test -p parser", "llama3.1 is answering", "Codex is waiting for your approval to
   run a command", "Codex asks you a question", "Gemini CLI needs you to sign in", "Codex can't
   use the model gpt-6.2-sol with your ChatGPT account", "Gemini CLI stopped unexpectedly (exit
   code 1)", "Codex is ready for your next message", "Codex finished turn 3 · 2 files changed",
   "You stopped Codex", "Codex has sent nothing for 45 s". The step comes from the newest running
   tool row's human label (behaviour 41), else "thinking" or "writing". Agent words inside the
   sentence are masked and have control codes taken out (SPEC-0357 behaviour 29). The same
   sentence is used by the status line, the switcher row's tooltip and accessible name, the
   banner, the system notification, the announcements and MCP (`status_sentence`). [Calm, ARENA
   graft, BP-02]
10. **Age.** Each status carries the time it began. It is shown as "12 s", "3 min" up to an hour,
    then as the time of day ("10:15"); a status line also shows the current step's own age. A
    stale state is therefore visible as old rather than hidden. [BP-04, AP-03, hand test 220
    "card stays Working"]
11. **No sign of life.** A Working session that receives no event from its agent for N seconds
    (default 30, setting 15–600 s) shows "No sign of life" with the sentence "<name> has sent
    nothing for <age>"; the clock restarts with every event. While the agent reports a tool call as
    running (a build or a test run sends no events meanwhile), the limit is four times N. It never
    turns into Ready by itself. For Claude Code it replaces the Unknown state of SPEC-0357
    behaviour 16 with the same 30-second rule. [Fable, AP-03]
12. **Error stays until resolved.** A session in Error stays in Needs you, counted and listed,
    until the person resolves it (a successful retry, a restart, a new prompt that the agent
    accepts) or dismisses it ("Dismiss" on the error card or in the switcher's context menu,
    person only, behaviour 65). Seeing it does not clear it. [ARENA fix against Triage]

### The session switcher
13. **Popup.** The switcher (and ⌥↓ on it, and the needs-you count) opens a list anchored under
    it: groups **Needs you** (oldest wait first), **Running**, **Chats and idle** (newest first),
    **Earlier Claude Code sessions** (at most 20, collapsed when more than 3), then the items "New
    chat ⌘N", "New agent session ▸" and "Open inbox (N)". A row shows the status icon, the name,
    the title, the status word, the age, the ticket key when the session has one, and a dot for a
    finished turn not yet seen; the status sentence is the row's tooltip and accessible name.
    Typing filters by name, title and ticket key; Enter shows the session; Escape closes the
    popup. Rows do not move between groups while keyboard focus or the pointer is in the list: a
    row whose status changes updates its icon, word and sentence in place and moves when the
    focus leaves. Configured but not started agents are not rows (they are in +). At 320 px the
    popup takes the window's width minus 8 px and the age moves to the row's second line.
    [Atlas, BP-03, AP-15, ARENA graft from Triage]
    **v1.14:** Return, Space or ↓ on the switcher opens the list; ↑, ↓, Tab and ⇧Tab move in it,
    a held Return chooses nothing, Escape goes back to the switcher. After a choice, by key or by
    click, the focus is in what the session needs from the person (behaviour 21), in what the item
    opened, or in the message field. [GEN]
14. **Row actions.** The context menu of a row (right click, ⇧F10, menu key): Show, Rename…,
    Stop (while it runs), Dismiss error (Error only), Show agent log, Show terminal (Claude Code),
    Open ticket (with a ticket key), Close session…. Closing a running agent session asks first
    and names it (SPEC-0357 behaviour 22); closing a chat says that its conversation is removed;
    either question names the number of queued messages that go with it (behaviour 53).
15. **Earlier Claude Code sessions.** Enter on such a row asks "Continue this Claude Code session
    in a new terminal tab?" with Continue and Cancel, because Continue starts a program; Continue
    is SPEC-0357 behaviour 25 unchanged. **v1.14:** the question has the keys of the Find agents
    dialog (behaviour 3); Escape goes back to the switcher. [GEN]

### Needs you
16. **Count.** The header shows the number of sessions that need the person (status with "Needs
    you" = yes in behaviour 7) as a button "(2)" that opens the switcher; the tool window's stripe
    button carries the same number as a badge with the tooltip "AI Chat — 2 sessions need you".
    Nothing is shown at 0. The number never includes inbox items that do not block a session
    (behaviour 60). [BP-03, ARENA]
17. **Banner.** While a session other than the shown one needs the person, a one-line banner
    under the header names the oldest of them by its status sentence and the number of others —
    "Codex-2 is waiting for your approval to run a command · 1 more" — with **Go to** (F2). At 320
    px it says "2 sessions need you". The shown session's own request needs no banner: it stands
    in its dock. The banner leaves when no other session needs the person. [Atlas, BP-03]
18. **F2 / ⇧F2.** With focus in the window, F2 shows the next session that needs the person
    (oldest wait first, wrapping) and puts the focus on its dock — on the composer for Needs
    input; ⇧F2 goes to the previous one. Both are actions with keymap entries (`FerrisIDEA.AiNextNeedsYou`,
    `FerrisIDEA.AiPreviousNeedsYou`), bound only in the window's key context and
    unbound globally by default, so F2 in the editor keeps its meaning. Go to in the banner, the
    status bar entry and a click on a system notification do the same as F2. [Atlas, Q7 of the
    arena, BP-03]
19. **Status bar entry.** While the AI Chat window is hidden (closed, or another window in its
    place) and at least one session needs the person, the status bar shows "⛉ 2 sessions need
    you"; a click opens the window on the oldest of them. Hidden when none needs the person.
    [Triage, Fable]
20. **System notification (Q2).** When a session starts needing the person while the IDE's
    project window is not focused, Ferris IDEA posts one operating-system notification (macOS
    UserNotifications, Windows toast, freedesktop notification on Linux) titled with the session's
    name and title and saying its status sentence, e.g. "Codex · fix the parser — Codex is
    waiting for your approval to run cargo test -p parser" (agent words masked). It carries **no
    action buttons**: a click only brings the project window forward and shows that session as
    F2 does. One notification per session; a new need of the same session replaces it; it is
    withdrawn once answered. On by default; Settings › Tools › AI Assistant › Notifications has
    "Notify when a session needs me" (on) and "Notify when a turn ends" (off). When the window is
    focused, only the banner and the count tell. Notifications never contain a diff, never offer
    Allow and never answer anything. **v1.2:** The operating system asks the person at most once
    whether Ferris IDEA may notify, when the first notification is due; after an answer Ferris
    IDEA never asks again, but reads the permission again (without a dialog) whenever a
    notification is due while it is not allowed, so turning notifications on in the system's
    settings takes effect with the next one, without a restart. [Q2, BP-06, AP-13, rule 12]
21. **Focus stays with the person.** No agent event moves the keyboard focus: a new request is
    drawn in its dock and announced (behaviour 68), but the focus moves only on the person's key,
    click, F2 or Go to. [AP-12, P2]

### Status line
22. **Status line.** Directly above the composer (and below the dock) the shown session's status
    line shows the icon, the status sentence, its age and, while it runs, **Stop ⌘F2**; at 320 px
    the step moves into the tooltip and only the word and the age stay. It is drawn for agent
    sessions always and for a chat only while an answer streams ("llama3.1 is answering · 4 s").
    Stop exists only here (and in the switcher's context menu). [Atlas, BP-04, AP-09]

### The request dock
23. **Placement.** Whatever the shown session needs from the person stands in the **request dock**,
    a fixed region directly above the status line and the composer: approvals, sign-in, a
    question, an error. It never scrolls with the transcript and the composer stays visible below
    it. The dock is at most half the window's height; longer content (a diff, a long question)
    scrolls inside it with a visible scroll bar while its heading and its buttons stay in view.
    A waiting dock has a 3 px bar in the accent colour on its left (an error: in the error
    colour). With nothing waiting the dock takes no space. [Triage, Calm, ARENA graft, BP-05,
    AP-08, hand test 220 finding f]
24. **Several requests.** When a session has several waiting requests, the dock shows one at a time
    with "1 of 3" and ‹ › (⌥← / ⌥→ with focus in the dock), oldest first; each is decided on its
    own. The dock never changes the shown request while the pointer is over it or while focus is
    on one of its buttons; a new request is counted ("1 of 4") and shown after the current one is
    decided. [Triage, Ledger]
25. **Approval of an edit.** Heading in our words with the session's name and the kind from the
    ACP tool kind: "Codex wants to edit 1 file", "… to edit 3 files", "… to delete a file" (in the
    warning style), "… to move a file". Then each file with `+added −removed`, the diff of the
    first file (removed lines with `−`, added with `+`, line numbers, unchanged context dimmed; up
    to 400 lines inside the dock's scroll, then "N more lines"), **Open in diff viewer ⌘D**
    (behaviour 48), the scope sentence "Allow once covers this edit only. It asks again next
    time.", and the buttons of behaviour 27. "You refused a similar request in this turn." is
    added when SPEC-0348 behaviour 25 marks it. [BP-07, SPEC-0357 behaviour 8]
26. **Approval of a command.** Heading "Codex wants to run a command", the whole command in the
    editor font, wrapped and never shortened, with **Copy command**, the working folder ("in
    ~/demo, the project folder"), the scope sentence "Allow once runs this exact command one time.
    It asks again for the next one." and, from a fixed list of patterns of our own, warning lines
    in words, each naming the part that matched: "Deletes files: rm -r target" (`rm`, `rmdir`,
    `del`, `git clean`, `find … -delete`), "Reaches the network: curl …" (`curl`, `wget`, `ssh`,
    `scp`, `rsync` to a host, `git push`, `git fetch`, `git clone`, package installs), "Runs as
    administrator: sudo …" (`sudo`, `doas`, `runas`), "Pipes text into a shell" (`| sh`, `| bash`,
    `| zsh`, `| pwsh`), "Rewrites Git history" (`reset --hard`, `push --force`, `rebase`), "Works
    outside the project" (a path or working folder outside the project root). The lines are
    information only: no pattern allows, refuses or hides anything, and no line means "safe".
    [Calm, Ledger, AP-04]
27. **Buttons by option kind.** The buttons are named by the ACP option kind, never by the agent's
    label: `allow_once` → **Allow once** (primary); `reject_once` → **Don't allow**; and **Don't
    allow, tell why…**, which opens a one-line field "Tell Codex why (optional)" inside the dock
    with **Don't allow and send** and Cancel (Enter sends, Escape cancels). The rejection is
    answered at once; the reason is put at the head of the session's queue, marked "reason for
    Don't allow", and goes to the agent as its next prompt (behaviour 52). When the agent offers
    only `reject_always`, **Don't allow** answers it and the scope line says "Codex may not ask
    again for this." Options of kind `allow_always` are never shown and never sent; once per
    session the dock says in muted text "Codex also offers standing approvals; Ferris IDEA asks
    every time." The agent's own title of the request is a muted second line under the heading,
    "Codex calls it: Run tests" (masked, plain text), and the agent's own option labels are in
    the buttons' tooltips ("Codex's label: Approve"). No button is a default button; Enter in the
    composer never answers a request. [Calm, Ledger, ARENA grafts, IMP-0547, SPEC-0357 behaviour 8]
28. **Arming.** When the request shown in the dock changes (a new one appears, the previous one is
    decided, ‹ › is used, the session is switched, or the window is resized so that the buttons
    move), **Allow once** and the sign-in methods ignore clicks for 700 ms and show a thin filling
    bar meanwhile; the accessible state says "not yet active". This keeps a double click or a
    click meant for the previous request from approving the next. [Ledger, T1]
29. **Approving is the person's.** Allow once, the sign-in methods, Add (behaviour 3) and the switch
    to a mode without questions (behaviour 37) carry `Effect::Trust`: the UI driver and every
    agent operating the window cannot press them (SPEC-0319), nothing is answered on a timer or by
    default, and no MCP tool approves. Under every Allow once the line "Only you can approve:
    click to allow." stands visibly (with the keyboard path of behaviour 30 when it is switched on:
    "… click, or press Space twice." / "… click, or press Space and confirm with Touch ID.").
    Don't allow, Don't allow tell why, Copy command, Open in diff viewer and Stop can be pressed by
    the driver and agents. [SPEC-0349 behaviour 7, SPEC-0357 behaviour 9, rule 12, Triage]
    **v1.14:** Add, Start in terminal (behaviour 57), Continue (behaviour 15), Run of a headless CLI
    and Start in a confined terminal are pressed by the person's click or by the
    person's Return or Space on the focused button, never by a held key or a key a program sent
    (as behaviour 30 tells them apart). They answer no request of an agent, so the setting of
    behaviour 30 is not about them. [GEN, CLAUDE.md rule 12]
    **v1.17:** Nor by the person's key where a program's key moved the focus to the button: the
    person's Return or Space was then meant for something else. It does nothing and the window says
    why, until the person moves the focus themselves with Tab or an arrow key, or clicks. The same
    holds for the items of + that start an agent, for the two answers that allow a configuration
    (SPEC-0368 behaviour 23) and for behaviour 30's Space, armed or not. [GEN, CLAUDE.md rule 12]
30. **Keyboard path for Allow and Sign in (Q1).** Settings › Tools › AI Assistant › "Approve with
    the keyboard" has three values:
    - **Pointer only** (default): Allow once and the sign-in methods are focusable and named, so
      a keyboard or screen-reader user reaches and hears them, but no key presses them; a key on
      them shows and announces "Allow needs a click. Keys cannot approve in this setting."
    - **Space twice**: on a focused Allow once or sign-in method, **Space** (never Enter, never a
      shortcut) arms it — the button reads "Press Space again to allow" for 2 s and Escape
      cancels — and a second Space within those 2 s presses it. A press counts only when the
      button has been shown and focused for at least 1 s, never from key repeat, and only for a
      key event from the platform keyboard: key events the UI driver makes are tagged synthetic
      and refused for any control with `Effect::Trust`, as its clicks are; key events the
      platform marks as posted by a program (macOS: an event source other than the hardware
      state; Windows: the injected flag; X11: the send-event flag) are refused too. Where the
      platform cannot tell, the setting's description says so.
    - **System check** (offered only where the platform has one: macOS LocalAuthentication,
      Windows Hello, polkit with an authentication agent; otherwise disabled with the reason):
      Space on an armed (1 s) Allow once or sign-in method, or an assistive technology's press,
      opens the operating system's own presence check naming the action, e.g. "Ferris IDEA: allow
      Codex to run cargo test -p parser once"; only a confirmed check presses the button. The
      check is outside the semantic tree, so neither the UI driver nor an agent can answer it.

    The pointer path is the same in every setting. Changing the setting away from Pointer only is
    the person's act in Settings (`Effect::Trust`); MCP can read it and set it back to Pointer
    only (behaviour 77). F2 lands on the dock, never on Allow. Reason (rule 12): the setting only
    adds paths whose input is at least as hard to fake from inside Ferris IDEA as a pointer
    click, and it is off by default. [Q1, Atlas §4.5, Triage §4.4, rule 12]
31. **Sign-in in phases.** A session that needs a sign-in shows in its dock, as its first content:
    "Gemini CLI needs you to sign in", one sentence "Choose how. Gemini CLI opens its own sign-in;
    Ferris IDEA never sees your password or key.", then the agent's methods as buttons (the first
    primary, the others secondary; each "Sign in: <method name>"), under each the agent's
    description (`Offer.description`, masked, one line, the rest in the tooltip), at most three,
    the rest under "More ways (N)", and the agent's reason behind Details. After a click the dock
    reads "Signing in with <method>… Finish it where Gemini CLI opened it." with **Cancel**; after
    a failure "Signing in with <method> didn't work: <reason in words>." with the methods again
    as "Try again: <method>"; after success the dock leaves and the transcript says "Signed in to
    Gemini CLI". Signed in without a session becomes an Error "Gemini CLI signed in but did not
    open a session." with **Restart session** (SPEC-0348 v3.1). [Atlas S7, Triage, BP-14, AP-08]
    **v1.3:** while signing in, when the agent asked to open a page (SPEC-0348 v5.3 behaviour 44),
    the dock adds "Antigravity wants to open: <host>" with **Open in browser** (primary,
    `Effect::Trust`, armed like the methods, behaviour 28), **Copy link** and Details, which shows
    the whole address. Only the person's click opens it in the system browser; a new address arms
    the buttons again. [SPEC-0348 v5.3]
32. **Question.** A session that ended its turn with a question shows it in its dock: "Codex asks
    you", the question as plain text (three lines, the rest behind Details, which replaces the
    three lines with the full text in place). **v1.5 (hand test 221 finding k):** the line that
    asks and every answer offered after it ("[1] …", "2. …", "- …") are never behind Details; the
    three lines are filled from the start of the text only with what room they leave. The composer's frame takes the accent colour and its
    placeholder says "Answer Codex…"; Enter sends the answer. The queue waits (behaviour 52).
    [Atlas S5, BP-05]
33. **Error.** An error shows in the dock as: a heading that names the session and what happened
    in words, one line what to do, **one primary fix**, at most one secondary action, and
    **Details**. Known kinds are mapped in `core`, each to a sentence and a fix: model not in the
    person's plan (Codex's `model_not_in_accessible_catalog` or "not supported when using …";
    SPEC-0357 behaviour 33) → "Codex can't use gpt-6.2-sol with your ChatGPT account" with
    **Open Codex settings** (opens the agent's own settings file in the editor, which Ferris IDEA
    never parses or changes) or, for an agent with a model list, **Choose another model**; unknown
    model; quota with its reset time when given; rate limit (a neutral status with a countdown, not
    an error); not signed in (→ behaviour 31); endpoint not reachable ("Nothing answers at
    localhost:11434. Is the model server running?" → **Try again**); model not found on a local
    endpoint ("localhost:11434 has no model named llama3.2" → **Choose a model**); agent crashed
    (exit code, the newest ERROR line of its log, cleaned, as one line → **Restart session**,
    secondary **Show agent log**); any other → "<name> stopped this turn with an error." plus the
    first sentence of its message. **Details** puts the raw text — control codes taken out, JSON
    laid out, masked — in place of the explanation (not below it), in the editor font with Copy
    and **Hide details**, and brings it into view; following the newest entry pauses while it is
    open (behaviour 44). On an error the failed prompt goes back into the composer, visible and
    not sent, and the transcript keeps a muted line "Codex couldn't answer (model not
    available)". A crashed session's composer is replaced by one line "This session has ended.
    Restart it to go on." with **Restart session**, which starts the same configured agent in its
    safest mode as a new session; the old one stays readable. [Calm, Atlas S8, S9, BP-16, AP-06,
    hand test 220 findings c, e]
34. **After a decision.** When a request is decided, it leaves the dock and the transcript keeps one
    line: "You allowed once: edit src/parser.rs", "You didn't allow: cargo test … — reason: run
    only the unit tests", "Signed in to Gemini CLI", "You dismissed the error". [Calm, ARENA]
35. **Claude Code requests.** A Claude Code session that waits for permission in its terminal
    shows in its dock "Claude Code is waiting for your answer in its terminal", Claude Code's
    message (masked) and **Show terminal** (primary); there is no Allow, because the answer is
    given in Claude Code. A change it proposed through the IDE link (SPEC-0358) shows "Claude Code
    proposes a change — review it in the diff viewer" with **Open in diff viewer**. [SPEC-0357
    behaviour 16, AP-17]

### Mode and model
36. **Mode picker.** For an agent that offers modes, the composer's toolbar has a Mode control
    that opens a list (never a cycling button): each mode with our normalised label first — "Asks
    before changes", "Read only", "Plans only", "Edits without asking", "Edits and commands without
    asking" — the agent's own name in parentheses, and one line what it means. Unknown modes show
    the agent's name and description. Modes without questions carry the warning icon and the
    words "no questions" in the list, in the toolbar label ("⚠ No questions") and in the accessible
    value. A session starts in the agent's safest mode (SPEC-0357 behaviour 30) and the transcript
    says once "Codex started in Asks before changes (Default)." Every later mode change, by
    anyone, is a transcript line naming who changed it. [BP-11, BP-12, AP-05, AP-11]
    **v1.8:** With the keyboard: Return, Space or ↓ on the control opens the list with the focus on
    the mode in force, ↑, ↓, Tab and ⇧Tab move, Return or Space chooses, Escape goes back one step
    (from the confirmation to the list, from the list to the control). A click in the control or
    its list leaves the focus in the composer. [GEN]
37. **A mode without questions (Q3).** Choosing such a mode does not switch at once: the list
    shows inside itself "Codex will change files and run commands in ~/demo without asking you,
    until you switch back or this session ends." with **Switch to No questions**
    (`Effect::Trust`, pointer only in every keyboard setting) and Cancel. It lasts only for this
    session: a new session, a restart of the session and a session continued after a restart start
    in the safest mode again; no setting remembers it. The switch is written into the transcript,
    announced, and shown in the warning style in the status line ("Codex · no questions"). The MCP
    tool `agent_host_configure` refuses to switch a session to a mode without questions.
    **v1.8: Possible first.** What Ferris IDEA knows to be impossible is not asked about: the list
    shows the reason in place of the question, with **Close** and no Switch, and the mode stays
    (SPEC-0368 behaviour 19a: a Claude Agent without the edit right). The question names what the
    mode really does and the folder the session works in, which can be its own worktree: a mode
    that only edits without asking ("Edits without asking") reads "Claude Agent will change files
    in … without asking you, until you switch back or this session ends. It may still ask before it
    runs a command." The keyboard reaches Cancel and Close; Switch stays pointer only. An open
    list, question or reason closes when another session is shown. [hand test 223, GEN]
    **v1.4:** an agent the person gave the login keychain (`keychain = true`, SPEC-0348 v5.4
    behaviour 42) is warned of the same way, for as long as it is shown: "Antigravity · may read
    your login keychain" in the warning style in the status line, and "Antigravity may read your
    login keychain." in the warning style in its sign-in card (behaviour 31).
    [Q3, rule 12, Calm, Triage, ARENA graft]
38. **Model picker.** A chat's model control lists the endpoint's models (fetched as in SPEC-0138),
    the configured one first, "on this computer" beside models of a loopback endpoint, with a
    filter field above eight entries; a choice changes the model for this chat session only and
    leaves a line "From here on: qwen2.5-coder (on this computer)"; Settings keeps the default for
    new chats. For an agent that offers models, the same list with the agent's models; a choice is
    a transcript line. Models the agent marks unavailable are disabled with its reason. [BP-12,
    BP-13]
    **v1.11:** An agent's Model control has the keys of the Mode control (behaviour 36): Return,
    Space or ↓ opens the list with the focus on the model in force, ↑, ↓, Tab and ⇧Tab move, Return
    or Space chooses, Escape closes; the focus is then on the control. A click leaves the focus in
    the composer. [GEN]
39. **Model chosen by the agent.** For an agent that offers no model list, the control reads
    "Model: set by Codex ⓘ" and opens an explanation: the agent does not offer a model choice to
    Ferris IDEA; it uses the model from its own settings (with the path when the agent is known,
    e.g. `~/.codex/config.toml`); the model it reported last, when it reported one; **Open Codex
    settings** and **Copy path**; a change there applies to the next session. For agents not known
    by name the text has no path. This replaces the row and Why? of SPEC-0357 behaviour 32 with the
    same content. [SPEC-0357 behaviour 32, hand test 220 finding c]
    **v1.11:** With the keyboard: Return or Space on the control opens the explanation and closes
    it, ↓ opens it too and goes to its first button; ↑, ↓, Tab and ⇧Tab move between the control and
    the buttons, Return or Space presses one, Escape closes the explanation. [GEN]

### The transcript
40. **Turn structure.** The transcript is a feed of entries, oldest first: the person's prompt
    ("You", time, its chips), then the agent's entries in order (thoughts, tool rows, plan,
    messages under the speaker line with the session's name), then — for a turn that changed files —
    the turn card (behaviour 46). A chat answer is an entry under "Assistant · <model>" with the
    actions of SPEC-0138 behaviours 7, 8 and 12 (Markdown, code blocks, Copy, Regenerate, variants).
    Mode, model, sign-in and decision lines are one muted line each. The transcript is a list with
    variable row heights whose drawing cost does not grow with its length. [BP-21, BP-24]
    **v1.9:** The host's lines that say how the agent was started — program, folder, sandbox and
    names of the environment, worktree, vault entries by name, the shared configuration, "session
    open" — are one row "Start details", closed at first, in the place of the first of them. Open
    it shows them all as they were. A refusal, a failed sign-in, a mode or model that was not
    changed and every later line stay lines of their own, never in this row. [GEN, hand test 223]
41. **Tool rows.** A tool call is one row with an icon by its ACP kind and a label in our words,
    never the protocol's name: "Read src/parser.rs", "Searched "parse_list" · 4 matches", "Edited
    src/parser.rs +6 −2", "Ran cargo test -p parser", "Fetched docs.rs/…", "Deleted …", "Moved …".
    On the right: the running time while it runs, a check when done, "failed" with the warning icon
    when it failed. Enter or a click expands the row to its output, cut at 40 lines with "Show all
    in agent log". **v1.5 (hand test 221 finding g):** the label follows the call's ACP status:
    "Running sleep 60" while pending or in progress, "Ran sleep 60" with the check only when
    completed, "Could not run sleep 60" ("Could not read …", "Could not edit …") with "failed"
    when failed. A call the agent reports as completed is shown as completed. [BP-19]
42. **Thoughts and plan.** Thoughts are collapsed rows "Thought for 6 s" that expand to the text
    dimmed, in the UI font, not italic; a plan is a checklist entry "Plan · 2 of 4 done" whose items
    tick as the agent reports them. [BP-19]
43. **Agent text.** All agent text — messages, thoughts, tool titles, commands, reasons,
    descriptions, errors, log lines — is plain text, never Markdown, links or markup; web addresses
    in it are not clickable; secrets are masked (SPEC-0313 behaviour 6); control codes are taken out
    and Rust log lines summarised (SPEC-0357 behaviour 29, kept). Show full text and Show less
    (SPEC-0357 behaviour 29) keep their behaviour inside entries: the full text replaces the summary
    in place. Answers of the person's chat model stay Markdown with links behind the existing
    confirmation (SPEC-0138). **v1.5 (hand test 221 finding d):** a Markdown link
    `[label](address)` in agent text is never shown raw: a `file://` address of an existing file
    inside the project (after `..` and symbolic links are resolved) is a link with its label that
    opens the file in the editor on click; any other address is plain text "label (address)",
    not clickable — web addresses stay unclickable, files outside the project never open. Other
    Markdown stays plain text. [rule 12, SPEC-0357 behaviour 29, SPEC-0138 v8.1] **v1.10:** An
    agent's **messages** are drawn with their Markdown: headings, bold, italic, inline code, lists,
    quotes, rules, tables and fenced code in the editors' font and colours; a line break of the
    agent stays one. Thoughts, tool rows, commands, reasons, descriptions, errors and log lines stay
    plain. The text is untrusted, so the formatting brings nothing to press and nothing from
    outside: the rule for links above holds inside it, a picture is its words and address and is
    never loaded, HTML is shown as written, and a code block has no Insert, Replace, Run or Apply;
    its long lines wrap. Secrets are masked before the Markdown is read and again in the words that
    result, so marks cannot split one. Show full text shows the message formatted too; only one
    with JSON outside a code block is laid out as data, in the editors' font. [GEN, rule 12, hand
    test 223]
44. **Following.** The transcript follows the newest entry only while the person is at its bottom.
    Scrolling up stops following and shows a small **Newest ↓** button above the dock; opening a
    Details or a full text also pauses following until every opened text is closed or the person
    scrolls to the bottom. [BP-18, hand test 220 finding e]
45. **Agent log.** An agent's standard error never appears in the transcript. It goes to the
    session's **agent log**, opened as a read-only editor tab "Agent log — <name>" from ⋯, from an
    error card or from a tool row's "Show all in agent log": every line cleaned at intake (control
    codes taken out, a Rust log line shown as time, level and message, JSON laid out on demand per
    line), masked, with a level filter (All / Warnings and errors), Copy and Copy all (masked). It
    keeps the newest 5,000 lines of the session; the transcript holds only the one ERROR line lifted
    into an error card. [BP-17, AP-07, hand test 220 findings d, e]

### What a turn changed
46. **Turn card.** A turn that changed files ends with a card "Turn 3 done · 10:52 · 2 files
    changed" listing each file with its kind (added, modified, deleted) and `+added −removed`; files
    that changed on disk during the turn without an edit request of the agent (for example by a
    command it ran) are listed too, marked "changed by a command" (the host compares the workspace
    at the turn's start and end, SPEC-0348 behaviour 26). A file row opens that file's diff in the
    diff viewer; **Review changes ⌘D** opens all files of the turn there. Every kept turn (the
    host keeps 8) has its card, not only the newest. "Session changes" (⋯, and a link "N files
    changed in this session" above the composer while any exist) opens the diff viewer over all
    kept turns, one group per turn. Claude Code turns get the same card. [BP-08, Ledger, IMP-0548]
47. **Undo turn.** The newest not-undone turn's card has **Undo turn N…**, which asks inside the
    card, naming the files it puts back ("tests/trailing_comma.rs will be deleted"), the files it
    cannot (outside the recorded workspace) and that commands the agent ran are not undone (their
    effects on the network, databases or other programs stay). Undo is all or nothing and refuses,
    naming the files, when one changed again after the turn (SPEC-0348 behaviour 28, SPEC-0357
    behaviour 19). After undo the card reads "Turn 3 undone · 2 files put back" and the next older
    card offers Undo. Older cards say in Undo's tooltip "Undo the later turns first". [BP-09]
48. **Diff viewer.** A request or turn opened in the IDE's diff viewer is read-only and carries a
    banner "Proposed by codex-1 — decide in AI Chat" with **Back to the request** (shows the
    session with focus on its dock); the decision is never offered in the diff viewer. Turn diffs
    carry "Changed by codex-1 in turn 3". [Atlas, AP-09]

### The message field
48a. **Wrapping (v1.13).** A line wider than the field goes on in the next row, broken after a space
    where the row has one, else between two characters; nothing is written into the text. The field
    is as high as its rows, up to 8, and scrolls beyond that, by wheel and so that the caret is in
    view after every key, click and paste and after a change of the window's width. ↑ and ↓ go by
    rows and keep their column, with ⇧ they select. A click sets the caret in the row clicked,
    past its end at the row's last place. Return sends the whole text; ⇧Return breaks the line at
    the caret; pasted lines stay lines and send nothing. The same field serves chats and agent
    sessions. [GEN]

### The prompt queue (Q5)
49. **Queueing.** While the shown session's answerer is busy (Working, No sign of life, or a chat
    answer streaming), the composer stays editable and Enter (or Send, then labelled "Queue")
    puts its text and its chips into the session's **queue** instead of sending; the field empties
    and the placeholder says "Queued messages go when Codex is ready". The composer's hint says
    what Enter does now ("↩ queues · ⇧↩ new line"). Claude Code sessions have no queue (their
    composer does not send, behaviour 58). [Q5, BP-20]
50. **Queue display.** The queue stands as a list directly above the composer (below the status
    line), each item one line: its position, the first line of its text (masked), the number of its
    chips, and its actions **Edit**, **Remove** and a drag handle. It shows at most three items and
    scrolls with a visible bar beyond that; its heading says "Queued (5) · sends in this order".
    The reason item of behaviour 27 is marked "reason for Don't allow". [Q5]
51. **Reorder, edit, remove.** The person can change the order at any time, also while the agent
    works: by dragging an item by its handle, or with the item focused by **⌥↑ / ⌥↓** (one place
    up or down) and **⌥⇧↑ / ⌥⇧↓** (to the top or the bottom). **Edit** (or Enter on a focused item)
    loads the item into an inline field in its place with its chips; Enter keeps the change, Escape
    cancels; an item being edited is never sent. **Remove** (or ⌫ / Delete on a focused item)
    removes it at once and the transcript does not record it; ⌘Z in the queue puts the last removed
    item back in its place. Every change is announced once ("Moved to position 1 of 3"). [Q5]
52. **When queued items go.** When the session becomes **Ready** (a turn ended normally, or a chat
    answer is complete), the first item that is not being edited is sent as the next prompt, and
    the rest wait for the next Ready. The queue **waits** while the session needs the person
    (Needs approval, Needs input, Sign-in needed, Error): a question is answered from the composer,
    not by a queued item; the queue's heading then says "Waiting until you answer Codex". After
    Stop or Escape (behaviours 55, 56) the queue is **paused**: the heading says "Paused after
    Stop" with **Resume** (sends the first item if the session is Ready) — nothing is sent after a
    stop without the person's word. When the session is Ready and the queue is empty, Enter sends
    at once as before; when the session is Ready and the queue is paused, Enter sends the field's
    text at once and leaves the queue paused. A chip's file content is read when its item is sent,
    masked and within the budget like every chip (SPEC-0313 behaviours 6, 7). [Q5, BP-20,
    AP-12]
53. **Only for the session.** The queue belongs to its session and lives in memory: closing the
    session, quitting the IDE or a crash discards it. Closing a session or quitting with queued
    items asks first and names the number ("codex-1: 2 queued messages will not be sent"); a
    session that ends (Done, Error after a crash) keeps its queue visible and paused until the
    person removes the items or restarts the session, which takes the queue over. [Q5]
54. **Bounds.** At most 20 items per session; each item holds at most the composer's maximum text
    and its chips. The 21st is refused with "The queue is full (20)". Queued items are the
    person's: only the person and MCP clients with the `agents` right can add, move or remove them,
    and an MCP client may edit only items it added itself (behaviour 76). [rule 12]

### Escape and Stop (Q4)
55. **The one Escape rule.** With the keyboard focus anywhere in the AI Chat window, Escape does the
    first of these that applies:
    1. closes the innermost popup — switcher, picker, +, ⋯, an explanation — and returns focus to
       the control that opened it;
    2. cancels the innermost inline step — Don't allow tell why, an undo or mode confirmation, a
       queue item being edited, an armed "Press Space again", an opened Details — and returns focus
       to the button that opened it;
    3. **stops** the shown session's running work — a streaming chat answer or an agent turn that
       is Working or No sign of life — exactly as Stop does (behaviour 56);
    4. in an empty composer with attached chips, removes the newest chip (SPEC-0138 behaviour 3);
    5. otherwise returns the focus to the editor; the window stays open (⇧Escape hides it).

    Escape does not stop a session that waits for the person (Needs approval, Needs input,
    Sign-in needed): there the work is not running, and its request stays until decided or
    stopped with ⌘F2. The same rule holds in every kind of session. [Q4, SPEC-0138 behaviour 11,
    IMP-0582, BP-22, AP-12]
56. **Stop.** Stop (button in the status line, ⌘F2 / Ctrl+F2 with focus in the window, the
    switcher's context menu, Escape by behaviour 55) ends the running turn: `session/cancel` for a
    hosted agent, Escape into its terminal for Claude Code (SPEC-0357 behaviour 18), closing the
    stream for a chat (what came so far is kept, SPEC-0138 behaviour 11). The session becomes
    Stopped ("You stopped Codex"), then Ready once the agent confirms; the transcript says
    "Stopped by you"; the queue is paused (behaviour 52). Stop never closes the session. [Q4,
    Atlas, BP-04]

### Claude Code (Terminal)
57. **Start card.** "Claude Code (Terminal)…" in + shows, as the new session's content, a start
    card: one sentence (Claude Code runs in a terminal tab of this project with your own Claude Code
    sign-in), **Mode** (Asks before changes (Manual), Edits without asking (Accept edits, warning
    marker), Plans only (Plan)), **Model** (empty = Claude Code's default; SPEC-0357 behaviour 14's
    characters only) and **Start in terminal**. Start is SPEC-0357 behaviour 14 unchanged. [Atlas
    S12]
    **v1.14:** Tab goes to Mode, Model and Start; Return or Space on Mode takes the next mode, on
    Start it starts (behaviour 29). [GEN]
58. **In the window.** A Claude Code session is a row of the switcher like any other and shows
    what the window knows: prompts, the reported mode (read-only in the toolbar, warning style when
    it differs from the one asked for, SPEC-0357 behaviour 17), notifications, turn ends with the
    last answer, turn cards with Undo. Its composer is replaced by one line "Type in Claude Code's
    terminal" with **Show terminal**. Stop and Escape send Escape to its terminal as behaviour 56
    says. [SPEC-0357 behaviours 16–20, AP-17]

### The agent inbox
59. **What and where.** The **agent inbox** gathers, across sessions and tickets, everything agents
    need from the person or hand to the person. It is an editor tab "Inbox" (one per project
    window), opened from the switcher's last item "Open inbox (N)", from ⋯, from the cockpit
    (behaviour 64), from the Tickets window's toolbar, from Find Action (`FerrisIDEA.AgentInbox`)
    and over MCP. In the AI Chat tool window at a width of at least 640 px, the person may pin the
    inbox as a left column (⋯ › Show inbox beside, off by default); the tool window otherwise shows
    only the switcher, the banner and the count. N is the number of open inbox items. [owner
    decision, Triage, Calm §2.4, AP-14]
60. **Sources and groups.** The inbox lists, grouped in this order, each group with its count and
    newest-wait-first inside except where said:
    - **Decide now** (oldest first): sessions that need the person — approvals, questions,
      sign-ins, errors — as in behaviour 7; and open confirmations an agent's MCP call waits for in
      this window (SPEC-0352 behaviour 19, SPEC-0359, SPEC-0360 behaviour 16), while they wait.
    - **Messages to you**: messages of SPEC-0360 whose `to` is the person's actor
      (`person:<login name>`, SPEC-0352 behaviour 38) or `owners` while the person's role is
      `owner`: open questions (no answer yet), escalations, and handoffs.
    - **To review**: turns of agent sessions that ended with changes the person has not seen;
      work items in `in_review` that the review gate (SPEC-0360 behaviour 11) needs a person's
      review for, or whose reviewer is the person.
    - **Assigned to you by an agent**: work items whose assignee is the person and whose last
      assignment was made by an `agent:` actor, until the person opens them.
    - **Decisions by agents**: current decisions of SPEC-0360 behaviour 17 written by an agent since
      the person last looked, to read; a decision that supersedes a person's decision appears here
      only after the person confirmed it.
    Messages to `team` and the board's other items are not listed. The inbox reads the ticket
    store in the background, never on the UI thread, when it is shown and every five seconds while
    it is shown (as the Tickets window, SPEC-0352 behaviour 31). [owner decision, SPEC-0352,
    SPEC-0360]
61. **Rows.** One row per item, two lines of fixed height: the source icon (session status icon,
    message kind, ticket), who (the agent's name, with its identity's role when the team names one),
    what in one sentence (a session's status sentence; a message's kind and first line, masked; a
    work item's key, title and state), the age, and the target: session name or ticket key. Enter or
    a click opens the target: a session in the AI Chat window with focus on its dock; a message in
    the Tickets window on its item (or the project messages); a work item in the Tickets window
    selected; a turn in the diff viewer. An answer to a message is written from the opened item, not
    from the inbox. Rows carry no Allow, no sign-in and no other decision: deciding happens only in
    the session's dock. All agent and ticket text is plain text, masked. [SPEC-0352 behaviour 34,
    SPEC-0360 behaviour 18, AP-09]
62. **Messages and decisions.** Opening a message row marks it seen; a question stays in **Messages
    to you** until it has an answer in the store, an escalation until the person answers it or moves
    its item, a handoff until opened. The inbox never writes messages, answers, reviews or
    confirmations itself; those stay the actions of SPEC-0360 in the Tickets window and its MCP
    tools. [SPEC-0360 behaviours 12–18]
63. **Tickets and sessions.** A session may work on a work item: it carries the item's key when it
    was started from the item (Tickets window detail › "Work on this with an agent ▸", which lists
    the configured agents, or `agent_host_start` with `ticket`). Such a session shows the key in the
    switcher and the inbox, and its composer starts with the item offered as a dashed chip
    "Ticket FI-12" (its key, title, description and criteria as untrusted text, sent only when the
    person includes it, SPEC-0138 behaviour 9). The item's detail in the Tickets window and its card
    on the board show the linked sessions' status icon and word, with "Show session"; nothing in a
    session changes the item's state, assignee or fields: moving work along stays SPEC-0352 with
    its rights and confirmations. [SPEC-0352, SPEC-0359, ADR-0023 rule 12]
64. **Cockpit.** The cockpit's `agents` tile (SPEC-0351 behaviour 14) shows besides
    `waiting_approvals` the number of open inbox items, and selecting it offers **Open inbox**.
    [SPEC-0351]
65. **Seen and dismiss.** Items of **Decide now** leave only when decided, answered, resolved or —
    for an Error — dismissed by the person (behaviour 12); they cannot be dismissed otherwise.
    Items of the other groups leave when opened or with **Dismiss** (⌫ on a focused row; the
    context menu), which hides that one item for this person on this machine; dismissed items are
    kept in a "Dismissed" section for 7 days, collapsed, from which they can be restored. The seen
    and dismissed marks are local state of the user in the project's `.ferris-idea/` folder,
    listed in the generated ignore file (SPEC-0069 behaviour 3a); they never change the ticket
    store. [rule 12]
66. **Calm tool window.** The inbox adds nothing to the AI Chat tool window but the switcher's last
    item, ⋯ › Open inbox and the optional pinned column of behaviour 59. The needs-you count, the
    stripe badge, the banner, F2, the status bar entry and notifications count only sessions that
    need the person; inbox items that do not block a session raise no badge, no banner and no
    notification. [ARENA, Atlas, owner decision]

### Accessibility
67. **Roles and names** (semantic tree, ADR-0027, ADR-0019):

    | Element | Role | Accessible name or value |
    |---|---|---|
    | Session switcher | `ComboBox`, expanded state | "Session: codex-1, fix the parser. Codex is running cargo test, 1 minute" |
    | Needs-you count | `Button` | "2 sessions need you; show them" |
    | Switcher popup | `ListBox`, groups `Group` + `Heading` | rows `ListBoxOption`: the status sentence, the title, the age, "not seen" |
    | +, ⋯ | `Button` with `MenuListPopup` / `MenuItem` | "New session", "More for this session" |
    | Banner | `Status` (polite) in a `Region` "Sessions that need you" | its sentence |
    | Transcript | `Feed` | "Conversation with codex-1" |
    | Entry | `Article` | "You, 10:41" / "codex-1" / "Assistant, llama3.1" |
    | Tool row, thought | `Group` with `DisclosureTriangle` | "Ran cargo test, done, 9 seconds" / "Thought for 6 seconds, collapsed" |
    | Request dock | `Region` named by its heading; heading `Heading` level 3 | "Codex wants to run a command" |
    | Diff in the dock | `Table`, rows | "line 42, removed: …", "line 42, added: …" |
    | Allow once | `Button`, effect `Trust` | "Allow once — only you can approve; click" (with the keyboard path when on) |
    | Status line | `Status` | the status sentence and age |
    | Queue | `List` "Queued messages, 3" | items `ListItem`: "1 of 3: <first line>, 1 chip" |
    | Mode / Model | `ComboBox` / `Button` | value "Edits and commands without asking — no questions" |
    | Composer field | `MultilineTextInput` | "Message to codex-1" / "Answer codex-1" |
    | Inbox | `List` with `Heading` per group | rows: who, sentence, age, target |
    | Agent log | read-only editor, `Log` | "Agent log — codex-1" |
68. **Live announcements, once per change, never per token:** a chat answer complete ("Answer
    complete, 14 lines, 1 code block"); a turn ended ("codex-1 finished turn 3, 2 files changed");
    a session starts needing the person (polite; assertive only when it is the shown session and
    focus is in the window); an error appears (its heading); a mode without questions is switched on
    (assertive); No sign of life (once per stall); the dock's arming has passed ("Allow once is
    active"); a queue change (behaviour 51). Ages ticking and Working steps are never announced;
    they are in the names on demand. This needs a live-region property in the semantic builder and
    an announcement queue per window. [BP-21, ADR-0019]
    **v1.16:** The window's announcer (SPEC-0319 behaviour 45e) speaks them, whether the AI Chat window
    is open or not. A turn is said once its changed files are counted, and without a number when it changed none; an answer the
    person stopped is not said to be complete; "Allow once is active" is said once for each request and
    only while the keyboard is in the window. An error of a session is said with its status sentence,
    one of a chat with its text.
69. **Focus order** (Tab, ⇧Tab reverses): switcher → needs-you count → + → ⋯ → banner's Go to →
    transcript (one stop; ↑/↓ between entries, Home/End, Tab into a focused entry's buttons) →
    Newest ↓ → the dock (heading, then Details, Copy command, Open in diff viewer, Don't allow tell
    why, Don't allow, Allow once — the last a Tab stop in every setting, behaviour 30) → Stop → the
    queue (one stop; ↑/↓ between items) → the composer's chips → + → field → Mode → Model → Send.
    **v1.8:** With nothing waiting, Tab and ⇧Tab go between the field and Mode; while a request
    waits they go between the field and the request's buttons, and Mode follows once it is answered.
    **v1.9:** ⇧Tab from the field goes to the transcript's newest row that opens (Start details, a
    thought, Show full text): ↑/↓ and Home/End go between such rows and bring them into view,
    Return or Space opens or closes the row, Tab goes back to the field and ⇧Tab on to Mode.
    **v1.11:** Model is the stop after Mode: Tab goes field → Mode → Model → field, ⇧Tab the other
    way; a control the session does not have is left out.
    **v1.12:** The round goes on to the header: field → Mode → Model → + → ⋯ → the transcript's
    newest row that opens → field, in a chat field → + → ⋯ → Attach → field; ⇧Tab the other way.
    Where no field is drawn the window itself is the first stop.
    **v1.14:** The switcher is the stop before +; on the start card its controls stand in the place
    of Mode and Model. While a request waits the round is the same, with the request's buttons in
    the place of the transcript's rows: field → Mode → Model → switcher → + → ⋯ → the request's
    buttons → field. This replaces v1.8.
    **v1.18:** A waiting sign-in counts as a request: its methods, Details and More ways are stops, and while
    it signs in Open in browser, Copy link, Details and Cancel. Where the chat cannot answer yet, its one
    button (Open Settings or Sign in) is the last stop; Return and Space press it.
    The field is the default focus when the window is shown by its action. Every focusable element
    draws the IDE's focus ring. [BP-22, S14 of the entries]
70. **Not colour only.** Every status is told by icon shape and word; colour only supports it.
    Diffs by `+`/`−` signs and line numbers; offered and included chips by dashed or solid border
    and a check; unseen by a dot and "not seen" in the name; the dock by its bar, heading and
    region. Text has at least 4.5:1 contrast and icons, bars and focus rings at least 3:1 in Ferris
    IDEA Dark and Light (SPEC-0060 contrast figures). Under reduced motion nothing turns or fades.
    [AP-16, ADR-0009, ADR-0018]

### Keyboard map
71. **Keys.** All are IDE actions with keymap entries and can be rebound; the defaults below are for
    the macOS keymap (Ctrl for ⌘ elsewhere) and apply only with the focus in the AI Chat window
    unless said otherwise. Each default is checked against the ported keymaps before it is taken
    (an AK of the first implementation PR):

    | Action | Default |
    |---|---|
    | Show AI Chat (`FerrisIDEA.AiChat`) | as today, everywhere |
    | New chat (`FerrisIDEA.AiNewChat`) | ⌘N |
    | New agent session… (`FerrisIDEA.AiNewSession`) | ⌘⇧N |
    | Open the switcher | ⌥↓ on it; the count |
    | Previous / next session | ⌘⇧[ / ⌘⇧] |
    | Next / previous session that needs you | F2 / ⇧F2 |
    | Stop (`FerrisIDEA.AiStop`) | ⌘F2, and Escape by behaviour 55 |
    | Send, or queue while busy | ↩ in the field |
    | New line | ⇧↩ |
    | Previous prompt into an empty field | ↑ |
    | Previous / next request in the dock | ⌥← / ⌥→ |
    | Move a queued item up / down; to top / bottom | ⌥↑ / ⌥↓; ⌥⇧↑ / ⌥⇧↓ |
    | Edit / remove a queued item; restore the removed one | ↩ / ⌫; ⌘Z |
    | Show diff of the focused card or file | ⌘D |
    | Undo turn… on a focused turn card | ⌘⌥Z |
    | Expand / collapse an entry or Details | → / ← or ↩ on its toggle |
    | Jump to the newest entry | ⌘End |
    | Allow once, sign-in method (keyboard setting on) | Space twice, or Space and the system check |
    | Focus the editor / hide the window | Escape (behaviour 55) / ⇧Escape |
    | Open inbox (`FerrisIDEA.AgentInbox`) | unbound; Find Action |

### Settings
72. **Settings › Tools › AI Assistant** gains a section "Sessions and agents": "Notify when a
    session needs me" (on), "Notify when a turn ends" (off), "Approve with the keyboard" (Pointer
    only / Space twice / System check, behaviour 30), "Show No sign of life after" (30 s, 15–600).
    **v1.15:** each is a row of the page, reached with ↑ and ↓, and applies at once (SPEC-0388
    behaviours 17 and 68); until v1.14 the section was a draft with Apply and Revert. Space or Enter
    switches a notice, ← and → choose the approval and step the seconds by 15. A choice other than
    Pointer only asks in the row first (SPEC-0388 behaviours 48 and 51): the sentence "Exposes: …",
    Keep Off, which has the keys, and Turn On; Escape keeps it off. These choices and Turn On carry
    `Effect::Trust`, Turn On is reserved for the person. [Q1, Q2, rule 12]

### MCP (ADR-0008)
73. **`ai_sessions`** (reads, no right): every session of the workspace with `id`, `kind` (`chat`,
    `agent`, `claude_code`, `claude_code_earlier`, **v1.1:** `claude_plan`), `name`, `title` (masked), `status` (the word of
    behaviour 7), `status_sentence`, `since`, `step`, `step_since`, `needs_you`, `unseen`,
    `ticket`, `mode` with `no_questions`, `model` with `model_source` (`agent_list`,
    `agent_settings`, `endpoint`), `error` (`kind`, `sentence`, `fix`), `queue_length`,
    `queue_paused`; and the window's view state: the shown session, the banner text, the open
    popup, the dock's content (kind, request id, "1 of N", armed or not), the queue items' order and
    first lines (masked), the needs-you count and the inbox count. Never a secret, never the text of
    a prompt beyond its first line. [BP-25]
74. **`ai_session_focus`** (no right, effect `None`): `show` (a session id), `next_needs_you`,
    `previous_needs_you`, `open_switcher`, `close_popup`. It changes only the view; it never
    answers, starts, stops or sends.
75. **`ai_queue`** (needs `agents`): `list` (a session's items with id, position, origin, first
    line masked, chips by label), `add` (text and chip labels; refused for a chat session — agents
    cannot send through the chat, SPEC-0138 behaviour 6 — for a Claude Code session, and **v1.1:**
    for a plan session of SPEC-0368), `move`
    (an item to a position), `edit` (only items this client added), `remove`, `pause`, `resume`.
    Each write is a line of the agent log; the window shows the item's origin ("added by
    <client>") on items not added by the person.
76. **Rule for queue items.** An MCP client never edits an item the person or another client added
    and never sends a queued item ahead of the queue; `resume` sends nothing while the session needs
    the person.
77. **`ai_settings_sessions`** (reads with no right; writes with `settings`): the notification
    switches, the No sign of life seconds, and the keyboard approval setting. Writes of the
    notification switches and the seconds are dry runs unless `dry_run: false`. The keyboard
    approval setting can be set over MCP only to `pointer`; any other value is refused as reserved
    for the person.
78. **`ai_inbox`** (reads with no right): `list` (groups and items with source, who, sentence
    masked, age, target, seen), `open` (an item: shows its target as behaviour 61 does; effect
    `None`), `dismiss` (needs `agents`; only items outside **Decide now**; refused for Decide now and
    for Error sessions, which only the person dismisses), `restore`.
79. **Changes to existing tools.** `agent_host_list` answers per session `status`,
    `status_sentence`, `since` and `error` as `ai_sessions` does, and `model_source` with the
    settings path hint; `agent_host_configure` refuses a mode without questions (behaviour 37);
    `agent_host_respond` answers `reject_*` options and takes an optional `reason`, which is queued
    as behaviour 27 says; approving options and `allow_always` stay refused; `agent_host_read` takes
    `channel` = `conversation` (default) or `log` with `min_level`; `agent_host_stop` also stops a
    Claude Code session by its id (Escape into its terminal); `agent_host_start` takes `ticket` (a
    work item key of the workspace's store) and `restart_of` (a session id; always the safest
    mode).
80. **Effects table.** Each new tool lives in its own module, declares its router with
    `vis = "pub(crate)"` and its rows as `TOOL_EFFECTS` (ADR-0035):

    | Tool | Action | Right | Effect | Refused when |
    |---|---|---|---|---|
    | `ai_sessions` | read | — | None | — |
    | `ai_session_focus` | show, next, previous, popups | — | None | unknown session |
    | `ai_queue` | list | `agents` | None | — |
    | `ai_queue` | add, move, remove, pause, resume | `agents` | Write | chat or Claude Code session (add); queue full |
    | `ai_queue` | edit | `agents` | Write | the item was not added by this client |
    | `ai_settings_sessions` | read | — | None | — |
    | `ai_settings_sessions` | notifications, seconds | `settings` | Write | out of range |
    | `ai_settings_sessions` | keyboard approval | `settings` | Write | any value but `pointer` (Trust) |
    | `ai_inbox` | list, open | — | None | — |
    | `ai_inbox` | dismiss, restore | `agents` | Write | a Decide now item |
    | `agent_host_configure` | mode | `agents` | Write | a mode without questions |
    | `agent_host_respond` | reject with reason | `agents` | Write | an approving option |
    | `agent_host_stop` | Claude Code session | `agents` | Run | — |

81. **Test ids.** Existing ids are kept where the control survives (`ai-send`, `ai-stop`,
    `ai-question`, `ai-error`, `ai-model`, `ai-code-<action>-<n>`, `ai-add`, `ai-chip-remove-<i>`,
    …); agent controls move to `ai-` ids: `ai-session-switcher`, `ai-session-<id>`,
    `ai-needs-count`, `ai-needs-banner`, `ai-needs-go`, `ai-new`, `ai-new-<kind>`, `ai-more`,
    `ai-dock`, `ai-dock-heading`, `ai-dock-pager`, `ai-allow-<request>` (was `agents-allow-…`),
    `ai-dont-allow-<request>` (was `agents-reject-…`), `ai-dont-allow-why-<request>`,
    `ai-sign-in-<i>` (was `agents-sign-in-<i>`), `ai-details-<seq>` (was `agents-details-<seq>`),
    `ai-status-line`, `ai-mode` (was `agents-mode`), `ai-model`, `ai-queue`, `ai-queue-item-<n>`,
    `ai-queue-edit-<n>`, `ai-queue-remove-<n>`, `ai-turn-<n>`, `ai-undo-<n>` (was `agents-undo`),
    `ai-change-file-<n>-<i>`, `ai-agent-log`, `ai-inbox`, `ai-inbox-row-<id>`. The ids
    `ai-tab-chat`, `ai-tab-agents`, `agents-list`, `agents-row-*`, `agents-add-area`, `agents-note`
    and `agents-needed*` are retired with their controls.

## Changes to other specifications
- **SPEC-0138 → v8** (applied with this spec): behaviour 4 (Escape and ⇧Esc hide the window) is
  replaced by behaviour 55 (Escape stops a streaming answer, else returns to the editor; ⇧Escape
  hides); behaviour 10 (header with model name and New Chat) by behaviours 2, 3 and 38; behaviour 11
  (Enter disabled while an answer arrives) by behaviours 49–52 (Enter queues), the Stop and "Esc
  stops" parts staying; behaviours 1–3, 5–9, 12, 13 stay.
- **SPEC-0357 → v5** (to be applied by the coordinator once v4.1 of PR #1323 is on main; v4.1's text
  is the base): behaviour 1 (two tabs) is replaced by behaviour 1 here; behaviours 2 and 3 move into
  + (behaviour 3 here) with unchanged content; behaviour 5 (rows with state words) by behaviours
  6–13; behaviour 6 (stderr dimmed in the output) by behaviours 43 and 45; behaviour 7 (prompt only
  while waiting) by behaviours 49–52; behaviour 8 (the agent's labels on the buttons) by behaviours
  25–27; behaviour 10 (tab title count) by behaviour 16; behaviour 11 (newest turn only) by
  behaviours 46 and 47; behaviour 16 (Unknown) by behaviour 11 here for the state word, the event
  rules staying; behaviour 20's prompt field by behaviour 58; behaviour 21 by behaviour 16;
  behaviours 26, 27 and 28 (the tab's layout, the Needs you block, Going there) by behaviours 1–5,
  13–24 and 30; behaviour 31 by behaviour 36; behaviour 32 by behaviour 39; behaviour 33 by
  behaviour 33 here; behaviour 34 holds for the dock and the transcript. Behaviours 4, 9, 12–15,
  17–19, 22–25, 29 and 30 stay. Its AK-12 and AK-13 are replaced by AK-1, AK-9 and AK-10 here; the
  window tests in `agents_window.rs` move to the ids of behaviour 81. Its version line gets: "v5:
  the Agents tab is replaced by the session window of SPEC-0363".
- **SPEC-0319 → next version:** key events made by the UI driver are tagged synthetic and refused for
  controls with `Effect::Trust` (behaviour 30); a new semantic property for live regions
  (behaviour 68).
- **SPEC-0348 / SPEC-0357 MCP:** the tool changes of behaviour 79.
- **SPEC-0351 → v3:** the `agents` tile answers `inbox_open` and offers Open inbox (behaviour 64).
- **SPEC-0352 → v5:** "Work on this with an agent" in the item detail, linked sessions on the detail
  and the board card, Open inbox in the toolbar (behaviour 63).
- SPEC-0360, SPEC-0359 and SPEC-0342 are read, not changed.

## Acceptance criteria
- **AK-1** Given a chat endpoint and two configured agents, when the person opens AI Chat, then the
  window has no tabs, the switcher shows "Chat", + lists the chat, both agents, Claude Code
  (Terminal)… when installed and Find agents…; starting an agent from + shows its session in the
  same component; the + menu is the only place that starts an agent (behaviours 1–3; window test
  `ai_window::one_window_with_a_switcher_starts_agents_from_new`).
- **AK-2** Given only a chat and no agent, the window draws no status line while idle, no mode
  control, no count and no banner, and no drawn text contains "agent", "mode" or "ACP" except the
  + menu's Find item; with one session the switcher has no groups (behaviour 5; window test
  `ai_window::chat_only_shows_no_agent_machinery`).
- **AK-3** Every host state maps to the status of behaviour 8; each status word has its own icon
  name; a fresh hosted session before its first prompt is Ready and not needs-you; an error turn is
  Error (behaviours 7, 8; unit `ai_sessions::tests::host_states_map_to_the_vocabulary`).
- **AK-4** Status sentences have the session's name as subject and a verb for every status and step,
  mask secrets and drop control codes in agent words, and `agent_host_list` and `ai_sessions` answer
  the same sentence the status line draws (behaviour 9; unit
  `ai_sessions::tests::every_status_is_a_sentence`, MCP `ai_sessions_answers_status_sentences`).
- **AK-5** Ages read "12 s", "3 min" and the time of day after an hour; a Working session without an
  event for 30 s becomes No sign of life with "has sent nothing for 30 s", and the next event makes
  it Working; while a reported tool call runs it comes only after 120 s (behaviours 10, 11; unit
  `ai_sessions::tests::ages_and_no_sign_of_life`).
- **AK-6** An Error stays counted as needs-you after the session was shown and leaves only after a
  successful retry, a restart or the person's Dismiss; `ai_inbox` `dismiss` of it is refused
  (behaviours 12, 65, 78; unit `ai_sessions::tests::an_error_stays_until_resolved_or_dismissed`).
- **AK-7** Given sessions in every group, the switcher lists Needs you (oldest first), Running,
  Chats and idle and Earlier with icon, word, age and unseen dot; a status change while focus is in
  the list does not move a row until focus leaves; typing filters (behaviour 13; window test
  `ai_window::switcher_groups_rows_and_holds_them_under_focus`).
- **AK-8** With two other sessions needing the person, the header count says 2, the stripe button
  has the badge 2, the banner names the oldest by its sentence and "1 more"; F2 shows it with focus
  on its dock, F2 again the other, ⇧F2 back; F2 in the editor is not taken (behaviours 16–18;
  window test `ai_window::needs_you_count_banner_and_f2`).
- **AK-9** With the window hidden and one session needing the person, the status bar entry says
  "1 session needs you" and a click opens the window on it (behaviour 19; window test
  `ai_window::status_bar_entry_while_hidden`).
- **AK-10** With the project window not focused, a session starting to need the person posts one
  notification through the notifier with the session's name, title and sentence, no actions; a
  second need of the same session replaces it; answering withdraws it; with the setting off nothing
  is posted; a turn end posts nothing by default (behaviour 20; unit
  `ai_notify::tests::one_named_notification_per_session_without_actions` with a recording notifier).
- **AK-11** No agent event moves the keyboard focus: with focus in the editor and in the composer, a
  new approval, question and error leave the focus where it was (behaviour 21; window test
  `ai_window::agent_events_never_move_the_focus`).
- **AK-12** Given an approval while the transcript holds 200 entries scrolled to the top, the dock
  is drawn directly above the status line and the composer, inside the window, not overlapping
  either; a diff of 300 lines scrolls inside the dock with its buttons in view; with nothing waiting
  the dock has no height (behaviour 23; window test `ai_window::the_dock_stays_above_the_composer`).
- **AK-13** Given two requests of one session, the dock shows "1 of 2", ⌥→ shows the second, each is
  decided alone; a third request arriving while the pointer is over the dock changes the count but
  not the shown request (behaviour 24; window test `ai_window::several_requests_page_and_hold`).
- **AK-14** An edit request shows the heading in our words, files with counts, the diff with signs,
  the scope sentence, "Codex calls it: …" from the request title, the buttons Allow once, Don't
  allow and Don't allow, tell why… whatever the agent's labels say, and never an `allow_always`
  option; the standing-approval note appears once per session (behaviours 25, 27; window test
  `ai_window::buttons_are_named_by_option_kind`).
- **AK-15** A command request shows the whole command unshortened, the folder and Copy command; the
  patterns give "Deletes files: rm -r target", "Reaches the network: curl …", "Runs as
  administrator", "Pipes text into a shell", "Rewrites Git history" and "Works outside the project"
  for their examples and no line for `cargo test -p parser` (behaviour 26; unit
  `ai_sessions::command_warnings::tests::fixed_patterns_name_what_matched`).
- **AK-16** Don't allow, tell why… answers the rejection at once and puts the reason at the head of
  the queue marked as the reason; it is the next prompt the agent gets (behaviours 27, 52; window
  test `ai_window::a_reason_goes_after_the_rejection`).
- **AK-17** A click on Allow once within 700 ms after the shown request changed (new request,
  previous decided, pager, session switch, resize that moves the buttons) does nothing and the
  request stays; after 700 ms a click allows (behaviour 28; window test
  `ai_window::allow_is_armed_after_the_request_changes`).
- **AK-18** The UI driver's press of Allow once, a sign-in method and Switch to No questions is
  refused as reserved for the person, also as a key press; its press of Don't allow, Copy command,
  Open in diff viewer and Stop works; the line "Only you can approve: click to allow." is drawn
  under Allow once (behaviour 29; window test `ai_window::approving_stays_the_persons`; driver
  `ferris-idea drive run tests/drive/ai_trust.json` expecting `reserved`).
- **AK-19** Keyboard setting: under Pointer only, Space and Enter on Allow once do nothing and the
  hint is announced; under Space twice, a real Space after 1 s arms, a second within 2 s allows,
  Enter never allows, key repeat and a Space within the first second do nothing, Escape disarms, and
  a synthetic Space from the UI driver is refused; under System check, Space opens the presence
  check through the platform port and only a confirmed check allows; MCP can set the setting only
  to `pointer` (behaviours 30, 77; window test `ai_window::keyboard_approval_settings` with a test
  presence-check port; unit `uidriver::tests::synthetic_keys_are_refused_on_trust`; MCP
  `ai_settings_sessions_keyboard_only_back_to_pointer`).
- **AK-20** Sign-in shows the sentence, the methods as buttons with the first primary and the
  descriptions, the reason behind Details; a click shows the waiting phase with Cancel, a failure
  "didn't work" with Try again, success leaves the dock and a transcript line (behaviour 31; window
  test `ai_window::sign_in_in_phases`).
- **AK-21** Codex's `model_not_in_accessible_catalog` error shows "Codex can't use gpt-6.2-sol with
  your ChatGPT account", Open Codex settings as the one primary fix, the failed prompt back in the
  composer unsent, and a muted transcript line; Details replaces the explanation with the masked raw
  text, which is inside the visible window and differs from the explanation, and Hide details
  brings it back; an unreachable local endpoint and a missing local model give two different
  sentences and fixes; a crash shows the cleaned ERROR line and Restart session (behaviour 33; unit
  `ai_sessions::errors::tests::known_errors_map_to_a_sentence_and_one_fix`; window test
  `ai_window::errors_name_one_fix_and_details_replace_in_place`).
- **AK-22** The mode list shows our labels with the agent's names; choosing Full Access shows the
  confirmation naming the project folder; only Switch (by a person) switches; the transcript and
  status line say it; a restart and a new session of the same agent start in the safest mode;
  `agent_host_configure` to Full Access is refused (behaviours 36, 37; window test
  `ai_window::no_questions_lasts_for_the_session`; MCP
  `agent_host_configure_refuses_no_questions_modes`).
- **AK-23** An agent without a model list shows "Model: set by Codex ⓘ" whose explanation names
  `~/.codex/config.toml` and Open Codex settings; a chat's model choice holds for that chat only
  and leaves a transcript line (behaviours 38, 39; window test `ai_window::model_pickers`).
- **AK-24** A turn's entries draw tool rows with our labels by ACP kind and no protocol names,
  thoughts collapsed, no entry of standard error; the agent's stderr lines with colour codes appear
  in the agent log tab cleaned, masked and filterable by level (behaviours 40–43, 45; window test
  `ai_window::transcript_rows_and_agent_log`).
- **AK-25** Scrolled up, new entries do not move the view and Newest ↓ appears; with a Details open,
  new output does not move it; at the bottom the view follows (behaviour 44; window test
  `ai_window::following_yields_to_the_reader`).
- **AK-26** A turn that edits one file through an approved edit and creates another by a command
  shows both, the second marked "changed by a command"; every kept turn has its card; Undo names the
  files and what it cannot undo and refuses when a file changed again; the diff viewer shows the
  banner "Proposed by codex-1 — decide in AI Chat" with Back to the request and no Allow
  (behaviours 46–48; window test `ai_window::turn_cards_undo_and_diff_banner`).
- **AK-27** While an agent works, Enter queues three prompts in order; ⌥↑ on the third moves it to
  position 2, a drag moves the first to the end, Edit changes an item, ⌫ removes one and ⌘Z puts it
  back; at Ready the first item is sent and the rest wait; while the session needs approval nothing
  is sent; after Escape the queue is paused until Resume (behaviours 49–52; window test
  `ai_window::the_queue_reorders_edits_and_waits`; unit `ai_sessions::queue::tests`).
- **AK-28** Closing a session with two queued items asks and names "2 queued messages"; quitting
  names them too; the queue does not come back after a restart; the 21st item is refused
  (behaviours 53, 54; unit `ai_sessions::queue::tests::bounds_and_session_life`; window test
  `ai_window::closing_names_queued_messages`).
- **AK-29** Escape closes an open switcher first, then cancels an open tell-why field, then stops a
  streaming chat answer and an agent turn (Stopped, "You stopped …"), then with an empty field and a
  chip removes the chip, then moves focus to the editor with the window still shown; Escape on a
  session in Needs approval does not stop it; ⌘F2 stops in every running state; ⇧Escape hides
  (behaviours 55, 56; window test `ai_window::one_escape_rule`).
- **AK-30** A Claude Code session is listed in the switcher with the terminal marker; its composer
  says "Type in Claude Code's terminal" with Show terminal; its permission prompt shows the dock
  without Allow; Stop and Escape send Escape to its terminal (behaviours 35, 57, 58; window test
  `ai_window::claude_code_sessions_in_the_switcher`).
- **AK-31** Given a store with a question to the person, an escalation to owners (the person an
  owner), a handoff, an item assigned to the person by an agent, an item waiting for the person's
  review, an agent's decision and two sessions needing the person, the inbox lists each in its group
  with who, sentence, age and target; a message to `team` is not listed; opening a row shows its
  target; Dismiss hides an informational row and Restore brings it back; a Decide now row cannot be
  dismissed; the AI Chat count stays 2 (behaviours 59–62, 65, 66; unit
  `ai_inbox::tests::sources_groups_and_dismiss`; window test `ai_window::inbox_lists_and_opens`).
- **AK-32** "Work on this with an agent" on an item starts the chosen agent with the item's key; the
  switcher and inbox show the key; the composer offers the ticket as a dashed chip not sent until
  included; the item's detail and board card show the session's status; nothing in the session
  changes the item (behaviour 63; window test `ai_window::a_session_works_on_a_ticket`).
- **AK-33** `project_cockpit`'s `agents` tile answers `inbox_open` (behaviour 64; MCP
  `cockpit_agents_tile_counts_the_inbox`).
- **AK-34** The semantic tree has the roles and names of behaviour 67 and the test ids of behaviour
  81; each change of behaviour 68 is announced exactly once and no announcement repeats while text
  streams; the focus order is the one of behaviour 69 (behaviours 67–69, 81; window test
  `ai_window::roles_announcements_and_focus_order`).
- **AK-35** Every state image renders in greyscale with its word; text and icon contrast meet
  behaviour 70 in both themes; nothing animates under reduced motion (behaviour 70; window test
  `ai_window::not_colour_only_and_contrast`).
- **AK-36** `ai_sessions`, `ai_session_focus`, `ai_queue`, `ai_inbox` and `ai_settings_sessions`
  answer and refuse as the effects table says, each with its rows in `TOOL_EFFECTS` (behaviours
  73–80; MCP `crates/mcp/tests/it/ai_sessions.rs`).
- **AK-37** The default keys of behaviour 71 are bound only in the window's key context and clash
  with no binding of the ported keymaps in that context (behaviour 71; unit
  `keymaps::tests::ai_window_keys_do_not_clash`).
- **AK-39** v1.3: while the fake agent signs in and has asked to open a page, the dock shows
  "Dock wants to open: example.test", Open in browser with `Effect::Trust`, Copy link, and under
  Details the whole address (`ai_window::sign_in_in_phases`).
- **AK-40** v1.4 (macOS): an agent with `keychain = true` shows "Dock may read your login
  keychain." in its sign-in card and its status line starts with "Dock · may read your login
  keychain · " (`ai_window::keychain_is_warned_in_the_card_and_the_status_line`).
- **AK-41** v1.5 (macOS, hand test 221 findings d, g, k): a question with three answers shows all
  three in the dock without Details; a failed command row reads "Could not run cargo test -p
  parser" with "failed"; an agent answer with Markdown links shows their labels, never "](", the
  link to a project file opens it in the editor, a web address and `file:///etc/hosts` are plain
  text and no link (`ai_window::question_options_and_links_of_an_agent`,
  `ai_window::one_window_with_a_switcher_starts_agents_from_new`; units
  `tool_rows::tests::a_failed_call_never_reads_as_done`,
  `dock::question_tests::every_option_is_shown`,
  `ai_markdown::tests::agent_links_open_only_project_files`).
- **AK-42** v1.6: for each state of behaviour 2's table the switcher label and tooltip are the
  table's; in the three states that are not ready the window has no `ai-chat-send` node and the
  panel's button opens Settings › AI with the named row selected; no header node carries a
  `trust` switch (window test `ai_window::header_states`; `chat_only_shows_no_agent_machinery`
  stays green).
- **AK-43** v1.7: for each condition of behaviour 3's table the item is present, stays enabled (v1.6
  said disabled, which would keep it from opening its fix), has the second line as its accessible
  value, and choosing it opens the named fix; the menu ends with AI
  Settings… and has no "Sign-in Token" item (window test
  `ai_window::plus_menu_reasons_open_their_fix`).
- **AK-44** v1.8 (macOS): with the keyboard alone the Mode control is reached from the composer, its
  list opened, moved in and left; a mode without questions shows its question, no key presses
  Switch, and a mode that asks is switched to; a switch known to be impossible shows its reason and
  no Switch (behaviours 36, 37, 69).
- **AK-38** Hand test 220 repeated with the Project Owner on the release that carries this spec's
  last PR: the window is understandable, every finding of hand test 220 is resolved (hand test 220).
- **AK-45 (v1.9)** After an agent's start the transcript shows one closed row "Start details" and
  no line of the start; it opens and closes with the mouse alone and with the keyboard alone, as
  do a thought and a shortened text; a refusal stays visible (behaviours 40, 69).
- **AK-46 (v1.10)** An agent's message with a heading, bold text, a list and a fenced block is drawn
  without its marks, shortened and in full; a web link in it is no link, a code block has no button,
  a secret split by marks is masked (behaviour 43).
- **AK-47 (v1.11)** With the keyboard alone the Model control is reached from the composer through
  Mode, its list opened, moved in, left without a choice and used to change the model; the
  explanation of an agent that sets its model itself opens, its buttons are reached and it closes;
  the same with the mouse alone (behaviours 38, 39, 69).
- **AK-48 (v1.12)** With the keyboard alone + is reached from the message field, its list opened,
  moved in and left, an agent started from it and the message typed without a click; the session is
  closed from ⋯; in the chat Attach is reached, its list opened and an item chosen; Return in an
  open list never sends the question; a program's Return starts no agent; the same with the mouse
  alone (behaviours 3, 4, 69).
- **AK-49 (v1.13)** A long line is drawn in several rows in a wide and in more rows in a narrow
  window; the field grows to 8 rows and then scrolls with the caret in view; ↑ and ↓ go by rows; a
  click reaches a lower row; ⇧Return and a paste of several lines keep the lines and send nothing;
  Return sends the text unchanged (behaviour 48a).
- **AK-50 (v1.14)** With the keyboard alone the switcher is reached from the message field, its list
  opened, left, filtered and used to show another session, whose message is typed without a click;
  its New agent session goes on in +; the same with the mouse alone (behaviours 13, 69).
- **AK-51 (v1.14)** With the keyboard alone Find Agents is opened, a program added and the dialog
  closed; the Return that opened it, a held one and one a program sent add nothing; the same with
  the mouse alone (behaviours 3, 29).
- **AK-52 (v1.14)** With the keyboard alone the start card's mode and model are set and Claude Code
  is started; a held Return and one a program sent start nothing; the same with the mouse alone
  (behaviours 29, 57).
- **AK-53 (v1.14)** While a request waits, Tab goes from the message field through Model, the
  switcher, + and ⋯ to the request's buttons and back; nothing on the way answers the request
  (behaviours 30, 69).
- **AK-54 (v1.14)** With the keyboard alone an earlier Claude Code session is continued, a headless
  CLI run once and a confined terminal started, and each of the three dialogs is cancelled; a held
  Return and one a program sent start nothing; the same with the mouse alone (behaviours 3, 15, 29).
- **AK-55 (v1.15, behaviour 72)** By clicks alone and by keys alone: both notices and the seconds are
  changed and saved at once; Space twice only asks, Keep Off, a repeated Enter and Escape leave
  Pointer only, Turn On switches it, back to Pointer only asks nothing
  (`crates/workbench/tests/it/ai_settings_apply.rs`).
- **AK-56 (v1.16, behaviour 68)** In a window of the test harness with a fake agent: a request is said
  once and at once while the keyboard is in the window, then once that Allow once is active; with the
  window closed a finished turn is said once, with the number of files it changed, and work in progress never
  (`crates/workbench/tests/it/ai_spoken.rs`; the sentences of an answer in `ai_chat_view/speaking.rs`).
- **AK-57 (v1.17, behaviour 29)** A program moves the focus with Tab or ↓ to an agent in +, to Add, to
  Start in terminal, to "Use mine and the project's" and, under Space twice, to Allow once: the person's
  Return or Space starts, adds and allows nothing and the window says why; after the person's own Tab it
  does (`crates/workbench/tests/it/ai_window.rs`, `crates/workbench/tests/it/ai_assistant_handtests.rs`).
- **AK-58 (v1.18, behaviour 69)** With a session that needs a sign-in, Tab and ⇧Tab alone go to each method,
  Details and More ways and back to the field; Return opens Details, and under Space twice two Spaces sign
  in. In a chat that cannot answer yet Tab reaches its button, and Return and Space press it
  (`crates/workbench/tests/it/ai_window.rs`, `crates/workbench/tests/it/ai_assistant_handtests.rs`).

## Out of scope
- Chat sessions and queues kept across a restart; searching across sessions.
- Steering a running turn (sending into it without stopping); "send now" that interrupts.
- Showing two sessions side by side (an editor tab per session is a later step).
- Session-scoped standing approvals; a setting for them does not exist.
- Plans as reviewable documents (BP-10) and worktrees per agent (BP-23).
- Scheduled runs of SPEC-0342 and failed check gates in the inbox (a later version may add them as a
  group); messages to `team` in the inbox.
- Answering messages, reviewing or confirming from inside the inbox (done in the Tickets window).
- Database objects as context chips (BP-15 for P6).

## Known deviations from the reference
- **D-1** The reference's agent workspace signals a session that needs input by counters and a sound,
  and its chat by nothing outside the session. Here the count, a banner naming the session, F2/⇧F2,
  a status bar entry and a system notification naming the session and what it wants, without action
  buttons, lead to it (behaviours 16–20; IMP-0593).
- **D-2** The reference shows permission prompts inline in the conversation, where they scroll away.
  Here the request stands in a dock above the composer that never scrolls away (behaviours 23, 24;
  IMP-0594).
- **D-3** The reference offers standing approvals ("Always allow", "allow for session", "commands
  starting with …") with the agent's own labels. Here buttons are named by option kind, standing
  approvals are never offered and a note says the agent offers them (behaviour 27; IMP-0595,
  IMP-0547).
- **D-4** Approval buttons here ignore clicks for 700 ms after the shown request changed (behaviour
  28; IMP-0596).
- **D-5** The reference shows vague or raw errors in the chat. Here an error has one sentence, one fix
  and Details that replace the text in place, and the failed prompt comes back (behaviour 33;
  IMP-0597).
- **D-6** The reference's ACP logs are an archive to download, and raw process errors reach the chat.
  Here standard error is never in the conversation and lives in a cleaned, masked agent log tab
  (behaviour 45; IMP-0598).
- **D-7** The reference's chat interrupts a running agent to send a new prompt; a queue exists only in
  its preview agent workspace. Here prompts queue while the agent works, in an order the person
  changes by drag or keys, held while the session needs the person, paused after Stop, with an MCP
  tool (behaviours 49–54; IMP-0599).
- **D-8** The reference has no place where what agents need from or hand to a person is gathered with
  work items and decisions. Here the agent inbox links sessions, messages, reviews, assigned items
  and decisions (behaviours 59–66; IMP-0600).
- **D-9** Status in the reference is an icon or a word, without an error status in its session list.
  Here every status is a sentence with a subject, a verb and an age, Error stays until resolved, and
  silence shows as No sign of life (behaviours 7–12; IMP-0601).
- **D-10** The reference documents no accessibility of its AI surfaces; its approval buttons are
  ordinary controls. Here keyboard approval is off by default and, when switched on, needs two
  armed presses of a real key or the system's presence check (behaviour 30; IMP-0602).
- **D-11** A mode without questions here needs a confirmation naming the folder, is the person's
  pointer action, lasts only for the session and cannot be chosen over MCP (behaviour 37; IMP-0603,
  IMP-0590).
- **D-12** Escape in the reference's chat only moves the focus. Here one Escape rule closes, cancels,
  then stops running work in chats and agents alike, and returns to the editor otherwise (behaviour
  55; IMP-0604, IMP-0582).
- **D-13** A proposal opened in the diff viewer here carries "decide in AI Chat" with a way back and
  no decision; turn cards include files changed by commands (behaviours 46, 48; IMP-0605, IMP-0548).
- **D-14** The reference shows a command with a way to open it in the editor; here the command is
  shown whole with warning lines in words for deleting, network, administrator rights, shell pipes,
  history rewrites and work outside the project, as information only (behaviour 26; IMP-0606).

## Open points
- Whether accesskit lets an assistive-technology press be told apart from the UI driver's press, so
  that under Space twice a screen reader's press could count; until verified it is refused there and
  counts only under System check (behaviour 30).
- Wayland gives no reliable sign of injected key events; whether Space twice is offered on Wayland or
  shown with the limit stated (behaviour 30).
- Whether Escape should also stop a session that waits for an approval (behaviour 55 keeps it running
  so that a decision is not lost by accident).
