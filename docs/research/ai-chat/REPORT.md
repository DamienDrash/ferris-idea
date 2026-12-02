# AI chat and agent UIs in IDEs: research report

- **Status:** research report, input for the redesign of the Ferris IDEA **AI Chat** tool window
  (tabs Chat, Agents). Not a specification and not a decision.
- **Date:** 2026-12-01 · **Access date of every source:** 2026-12-01
- **Source type:** `DOC`, public sources only (`docs/legal/RESEARCH_BOUNDARIES.md`). No product was
  installed, inspected or decompiled; nothing behind a login was read. Facts are restated in our own
  words.
- **Built from:** the per-tool notes in [tools/](tools/), [COMMUNITY.md](COMMUNITY.md),
  [CURRENT_STATE.md](CURRENT_STATE.md), [PATTERNS.md](PATTERNS.md), [PERSONAS.md](PERSONAS.md).
  Every claim below has its source in one of those files; this report only condenses them.
- **Uncertainty marks** are kept from the inputs: **(EAP)** early access, *(may be outdated)*,
  *(search snippet)* seen only as a search summary, **[uncertain]** single or conflicting source.

Contents: [1 Executive summary](#1-executive-summary) ·
[2 Comparison](#2-comparison-of-the-tools) · [3 Community themes](#3-community-themes-in-brief) ·
[4 Ferris IDEA against the field](#4-ferris-idea-151-against-the-field) ·
[5 Where Ferris IDEA is ahead](#5-where-ferris-idea-is-already-ahead) ·
[6 Top 10 design principles](#6-top-10-design-principles) · [7 Sources](#7-sources) ·
[8 Open questions](#8-open-questions)

---

## 1. Executive summary

In late 2026 every major vendor has moved from "one chat panel beside the editor" to "a list of
agent sessions plus one conversation view". Cursor added a separate Agents Window (3.0), Windsurf
became Devin Desktop with an Agent Command Center, VS Code added an Agents window, JetBrains built an
agent workspace (Air in IDEs, **(EAP)**) next to AI Chat, Zed added a Threads Sidebar, and Claude Code
and Codex ship desktop apps with session sidebars. The best of them share a recognisable shape:

1. **Sessions, not panels.** A session list shows every conversation with one status from a small
   fixed set (working, needs input, needs approval, failed, done) and its age; starting a new
   session is a separate `+`/New menu that picks the agent (Zed, Xcode, VS Code, JetBrains ACP
   picker). Sessions that wait for the person are sorted, counted and reachable by one jump action
   (Codex desktop, Xcode toolbar button, OpenCode Inbox, Air counters **(EAP)**).
2. **One call to action when blocked.** Approval prompts name the tool, show the exact command,
   path or diff, and state the scope of each option in words (VS Code, Claude Code, Devin). Plan
   modes turn many small approvals into one reviewed plan (Junie, Claude Code, Cline, Xcode).
3. **One review surface.** All changes of a session or turn open in the editor's own diff view with
   keep/undo per hunk, file and all; line comments go back to the agent in one batch (Codex review
   pane, VS Code working set, Zed multibuffer, Air code notes **(EAP)**). Checkpoints restore code,
   conversation or both (Claude Code, Cline, Kilo).
4. **Mode and model always visible, chosen from lists.** The composer shows the mode in force and
   the model; pickers are popover lists with favourites, hints and disabled entries that say why
   (Zed, VS Code, Devin, Antigravity).
5. **Errors as "what happened · what to do".** Claude Code and VS Code map known causes (not signed
   in, quota, rate limit, model unavailable) to one line and one action; raw protocol traffic lives
   in a separate log view (Zed ACP logs, VS Code Chat Debug view, JetBrains Get ACP Logs).
6. **Keyboard and accessibility as features.** VS Code (Accessible View, Accessible Diff Viewer) and
   Claude Code (announcements, speaker labels, TUI screen reader mode) lead; OpenCode shipped many
   fixes in 2.2–2.4. Most other vendors document nothing.

At the same time the field drifts toward fewer questions: classifier approvals (Cursor Auto-review,
Claude Code Auto, Codex Approve for me), autonomous defaults (Goose) and no prompts at all (Amp since
May 2026). The community is split: approval spam is a top complaint (T1), but so are agents acting
beyond scope. For Ferris IDEA, whose rule 12 keeps approvals with the person, the lesson is to make
each approval precise and rare (plan once, exact scope) rather than to remove it.

Ferris IDEA 1.5.1's Agents tab breaks most of these patterns at once: four kinds of things in one
column, protocol noise in the conversation, a buried call to action, cycling mode and model buttons
(§4). Its foundations are strong, though: person-only approvals, safest mode on start, offered (not
sent) context, masking, and an MCP route plus semantic tree for almost every control (§5). The
redesign is mainly a matter of structure and presentation, not of missing machinery.

---

## 2. Comparison of the tools

Compact cells; "—" means the public sources say nothing. Details and per-claim sources are in the
linked tool note. The table is split in two halves for width.

### 2.1 Layout, states, approvals and diffs, context, model and mode

| Tool (note) | Layout | States | Approvals / diffs | Context | Model / mode |
|---|---|---|---|---|---|
| JetBrains AI Chat + agents ([jetbrains](tools/jetbrains.md)) | Right tool window or editor tab; agent picker (Junie, Claude Agent, Codex, Copilot, ACP) | Yellow dot = waiting; progress indicator not described | Chat: Apply steps through hunks, Accept/Discard All, gutter revert. Agents: once/always/deny (Codex adds session and prefix), per-file diff, Rollback all; no checkpoints | Codebase Mode, `@` family incl. `@dbObject`, IDE-context toggle, usage % | Chevron picker, Auto, hint icons (reasoning, image, high cost, beta); mode names differ per agent |
| Junie ([jetbrains](tools/jetbrains.md)) | In AI Chat or own tool window (to be merged into AI Chat) | — | Yes/No/Always + allowlist; Brave selector Safe/Auto/Brave; per-file revert, `/review` | Active file + selection, `@`, AGENTS.md, context warning | Default/Plan/Goal in AI Chat |
| JetBrains Air in IDEs **(EAP)** ([jetbrains](tools/jetbrains.md)) | Agent Sessions tool window + session in editor tab; global prompt | Tree with In Progress / Input Required / Unread / Draft, time since activity; Done = archive | Per agent (ACP); Review Code tab, gutter notes sent in bulk | `@`, `$skills`, Add to Agent Context | Source switcher; "Choose AI Provider" at start |
| Cursor ([cursor-windsurf](tools/cursor-windsurf.md)) | Editor side panel + separate Agents Window (opens on repo open by default) | Animated dot-matrix; orange dot waiting (buggy for subagents) | Edits on disk at once, Keep/Undo; Auto-review classifier / Allowlist / Run Everything + sandbox; checkpoints restore files only | Context ring with category breakdown | Lock icon + upgrade card; silent downgrade reported; mode switch resets context |
| Windsurf → Devin Desktop ([cursor-windsurf](tools/cursor-windsurf.md)) | Cascade panel → Agent Command Center (board + sidebar) | Tab status indicators, "Waiting for approval" | Deny/Ask/Allow rules + modes; editable command card; diff zones until v3.11, then on disk + Changes tab; Cascade revert irreversible | Context indicator with cache timer | Disabled entries with tooltip naming the supporting agent |
| Zed ([zed-vscode](tools/zed-vscode.md)) | Dockable Agent Panel + Threads Sidebar; `+` menu picks agent per thread | Sidebar status icons (partly unconfirmed); "Context Compacted" entry | Once / always per tool or pattern, regex policy; edits reviewed after, per hunk in a multibuffer; Restore Checkpoint per message | `@` files, symbols, threads, diagnostics, diffs, URLs | Favourites; per-thread override marked with a dot |
| VS Code Copilot ([zed-vscode](tools/zed-vscode.md)) | Chat view in secondary side bar + Agents window; target, agent, model, permissions in the input | Session status + change stats; badges in title bar (preview) | Allow Once / Skip + scope menu (command, prefix, host, file, repo); levels up to Autopilot; keep/undo per hunk, file, all | `#` files, folders, symbols, codebase, terminal; images; browser elements | Pinned models, effort submenu; hover shows the model of an answer |
| Claude Code ([claude-codex](tools/claude-codex.md)) | VS Code panel; JetBrains plugin = terminal; Desktop sidebar + split view; TUI | Dots (blue pending, orange done); agent view Working / Needs input / Completed | Manual / Accept edits / Plan / Auto (classifier) / Bypass (opt-in); titled prompt, comment on yes/no, broad scope only when fully shown; `/rewind` code, conversation or both | `@` files, folders, line ranges, terminals; selection auto-attached (switchable) | Model button + effort; mode indicator in the prompt box |
| OpenAI Codex ([claude-codex](tools/claude-codex.md)) | IDE sidebar with edit cards; desktop (part of ChatGPT app), CLI, cloud | Activity view, Needs input; queued vs steering shown above the composer | Sandbox and approval policy separate; Ask / Approve for me (reviewer agent) / Full access; review pane with Last-turn scope and hunk revert | Open files + selection auto (`/ide-context` off), `@` | Model and mode dropdowns; disabled modes explained |
| Continue ([oss-agents](tools/oss-agents.md)) | Sidebar / tool window (extension frozen at 2.0.0) | Continue / Cancel on tool calls | Ask First; inline diff, accept/reject all; no rewind | `@Files`, `@Terminal`, `@Git Diff` … | Model dropdown |
| Cline ([oss-agents](tools/oss-agents.md)) | Sidebar or editor tab; JetBrains tool window | Every edit and command waits for approval | Per category; checkpoint restores files, task or both | `@` file, folder, problems, terminal, git changes, URL | Plan / Act toggle, model per mode |
| Roo Code, historical ([oss-agents](tools/oss-agents.md)) | Sidebar (shut down 2026-05-15) | Spinner, red error, green success | Per category + prefix allow/deny; checkpoints | as Cline | Code / Ask / Architect / Debug / Orchestrator |
| Aider ([oss-agents](tools/oss-agents.md)) | Terminal REPL (maintenance mode) | Streaming; inline y/n prompts | No approvals; one Git commit per edit, `/undo` | `/add`, `/drop`, `/read-only`, repo map | code / ask / architect |
| Kilo Code ([oss-agents](tools/oss-agents.md)) | Sidebar tabs + Agent Manager | Busy, retrying, waiting, stopped | Once / always / deny per tool; diff inside approval; revert per message + redo | `@file`, `@terminal`, past chats, worktrees; context graph | Per agent default |
| OpenCode ([oss-agents](tools/oss-agents.md)) | TUI with tabs, desktop, web, mobile | Activity pulse; questions answerable by number keys | Allow by default except `.env` reads; pattern rules; undo/redo, fork | `@` with line ranges, `!` shell | Build / Plan agents |
| Goose ([oss-agents](tools/oss-agents.md)) | Desktop sidebar (configurable) | Blue / green / red sidebar dots | Autonomous default; per-tool modes | Drag and drop, `@`, voice | Model applies to new sessions |
| Xcode 26.3+ ([others](tools/others.md)) | Conversation sidebar in the navigator + transcript + artifacts pane | Status under title; toolbar button spins or warns | Commands asked in transcript; per-file comparison with annotations; history slider (needs Git) | Implicit, `@` symbols and files, Attachments pop-up | Model pop-up + Reasoning pop-up |
| Android Studio ([others](tools/others.md)) | Agent tool window | Plan with tool calls, waiting for acceptance | Allow / Always allow; changes drawer, keep/revert per file | `@` files, images, rules | Model picker; own providers since Jan 2026 |
| Visual Studio ([others](tools/others.md)) | Copilot Chat tool window, mode dropdown | Step progress, live subagent cards | Allow once / session / always; per-chunk keep/undo; checkpoint before a prompt | `#` files, ranges, symbols, changes, commits, output panes | Pinned models, Manage models view |
| Warp ([others](tools/others.md)) | Agent view inside the terminal + Management Panel | Working / Blocked / Canceled / Failed / Success | Profiles per action (Agent decides / Always ask / Always allow / Never); inline hunk diff | Terminal blocks, `@`, images | Base + planning model; automatic fallback on outage |
| Amp ([others](tools/others.md)) | CLI, web, desktop, mobile (editor extensions removed) | Pinned, snoozed, archived, unread | No approvals by default since May 2026; Changes pane | Thread references, AGENTS.md | Dial removed (Nov 2026) → model selector |
| Augment ([others](tools/others.md)) | Panel in VS Code / JetBrains; Intent app | Tasklist states with icons | Play / Skip before commands; Agent Auto runs freely; checkpoints | Workspace + open file, Enhance Prompt | Chat / Agent / Agent Auto |
| Antigravity ([others](tools/others.md)) | Antigravity App (was Agent Manager), editor side panel | Idle / Running / Blocked (Inbox removed, contested) | Request Review / Default / Auto / Turbo + rules; review pane per turn; discard immediate | `+`, `@`, `/`, knowledge base | Greyed-out models with "paid plan required" |

### 2.2 Multi-agent, errors, keyboard, accessibility

| Tool | Multi-agent | Errors | Keyboard | Accessibility |
|---|---|---|---|---|
| JetBrains AI Chat + agents | Several chats; parallel agents in Air | Vague chat errors (quota found only in logs); raw ACP process text; Get ACP Logs | Documented shortcut list; Ctrl+Enter interrupts and sends | Platform screen-reader support; nothing AI-Chat-specific |
| Junie | Async / remote; no multi-session view | MCP status tooltip only | CLI best documented (Esc, Shift+Tab modes) | — |
| JetBrains Air **(EAP)** | First-class: tree, groups, worktrees, cost, sub-agents | Error sound only | Alt+2, double Ctrl global prompt, Stop Ctrl+F2 | — |
| Cursor | Sidebar of local, worktree, cloud, SSH agents | Generic "unable to reach the model provider" | Remappable, VS Code base; send / accept-all key clash reported | Focus-return bugs with NVDA; no docs |
| Devin Desktop | Board + sidebar, Spaces; one OS notification per session, off by default | "No credits were charged" wording fix | No single reference | Undocumented |
| Zed | Parallel threads, worktree picker, `ctrl-tab` switching | Inline; raw traffic in `dev: open acp logs` | Keyboard-complete, every action bindable | Screen-reader story undocumented |
| VS Code Copilot | Sessions list + Agents window, External filter (Claude, Codex …), cloud | FAQ by cause (rate limit vs quota vs account) | Full keymap | Accessible View, Accessible Diff Viewer, signals |
| Claude Code | Subagent map, background sessions, Desktop worktrees | "What happened · what to do" lines; silent retries first | Esc stops, Cmd/Ctrl+Esc focus toggle | Announcements, speaker labels, TUI screen reader mode |
| OpenAI Codex | Parallel chats with worktrees; "next chat needing attention" Cmd+Option+A | Troubleshooting by symptom; logs on disk | Desktop Enter approves, Esc declines; CLI Enter steers, Tab queues | No IDE page **[uncertain]**; TUI honours "animations off" |
| Continue | None in IDE (cloud) | FAQ, config edits | Cmd/Ctrl+L, Cmd/Ctrl+. | NVDA issue #12326 open |
| Cline | Kanban with worktrees | Retry with backoff | Few documented | Nothing documented |
| Roo Code | Orchestrator subtasks | Countdown row fix (#7922) | Cmd/Ctrl+. modes | `@` menu not announced |
| Aider | None | Token-limit numbers shown | Emacs / vim line editing | Nothing documented |
| Kilo Code | Agent Manager, worktrees, multi-version | Little documented | Full set + Cmd+Shift+/ overlay | Nothing documented |
| OpenCode | Tabs, background subagents, Inbox "Needs attention" | `retryAfterMs` in structured errors | Leader key, all remappable | Many fixes 2.2–2.4, reduce motion |
| Goose | Parallel sessions, ≤10 subagents | Red sidebar dot | Rebindable | Nothing documented |
| Xcode | Parallel conversations; one jump button | User reports: 401, generic failures | Cmd-0, Return | VoiceOver teardown lists gaps |
| Android Studio | Parallel threads via Recent Chats | Generic quota message, facts only in log | — | — |
| Visual Studio | Subagent cards, cloud handoff | Bare `rate_limited` *(search snippet)* | Enter, Ctrl+N *(may be outdated)* | ACR exists, not read |
| Warp | Strongest: toasts, tab icons, mailbox with filters | Errors a notification kind | Fully keyboard-driven | Not documented |
| Amp | Many threads, remote control | Not documented | CLI keys | Not documented |
| Augment | Remote agents notify with agent name | — | Enter / Cmd+Enter, rebindable | Not documented |
| Antigravity | Projects, split view; Inbox removed | — | App shortcut list | Not documented |

**Reading across:** list + detail with a status vocabulary is universal; precise approval cards
with scope (VS Code, Claude Code, Devin) and one review surface (Codex, VS Code, Zed) are the most
praised; notifications are best in Warp, Codex desktop and Kilo; accessibility is documented
seriously only by VS Code, Claude Code and OpenCode.

---

## 3. Community themes in brief

Full evidence, frequency method and design rules R1–R13: [COMMUNITY.md](COMMUNITY.md). Reddit could
not be read, which is the largest gap.

| # | Theme | Frequency | Short version |
|---|---|---|---|
| T1 | Approval spam vs. YOLO | High | Too many prompts lead to rubber-stamping; autonomous modes lead to agents acting beyond scope. Plan-then-act is the preferred middle. |
| T2 | Unclear run state | High | "Is it still working?"; hidden prompts and stale states block sessions silently. |
| T3 | Diff review and undo | High | Strong praise for one review surface and reliable checkpoints; anger when review state is lost or reverts are irreversible. |
| T4 | Losing context | High | Silent compaction and resets destroy work. |
| T5 | Long-transcript performance | Medium–High | Slow panels and input lag; Zed praised for native speed. |
| T6 | Model picker and cost anxiety | Medium–High | Too many models, unclear entitlement, hidden "Auto" choices. |
| T7 | Generic errors | Medium | One catch-all message for many causes. |
| T8 | Sign-in and subscriptions | Medium | Device codes, expired tokens, unclear plan rules. |
| T9 | Forced layouts, two UIs | Medium | Uninvited layouts; two products for one job (JetBrains AI Chat vs Junie). |
| T10 | Multi-agent overview | Medium, rising | Wanted, but review burden grows. |
| T11 | Notifications | Medium | Distinct "needs you" vs "done", naming the session. |
| T12 | Keyboard | Low–Medium | Hijacked or non-rebindable shortcuts. |
| T13 | Accessibility | Low, blocking | Unlabelled controls, unannounced output, lost focus. |

Consistent praise across tools: one review surface, reliable rollback, plan first, native speed,
visible context use, easy thread switching.

---

## 4. Ferris IDEA 1.5.1 against the field

The window as it is at `947a04934`: [CURRENT_STATE.md](CURRENT_STATE.md). Pattern ids (BP-nn best
practice, AP-nn anti-pattern): [PATTERNS.md](PATTERNS.md).

### 4.1 Hand test 220 findings

| Finding (hand test 220) | Root cause in the code ([CURRENT_STATE §4](CURRENT_STATE.md)) | What the field does | Fixing patterns | Anti-pattern shown |
|---|---|---|---|---|
| Overall: window "absolutely confusing"; Agents tab mixes configured, found, running and finished agents, card, mode and input in one column | One column holds four unlike lists with one row style; Stop drawn twice with different rules; reason shown up to three times; no tooltips or icons; every button looks the same (§1.3) | Session list separate from a `+`/New menu that picks the agent (Zed, Xcode, Devin, JetBrains); fixed status vocabulary with icons (Claude Code, Warp, Goose) | BP-01, BP-02, BP-03, BP-04 | AP-01, AP-02, AP-09 |
| (e) Details / Hide details only changes the label | Raw text appended under the summary, not replacing it; never scrolled into view while the output follows the newest entry; one Details per stderr line (§4.1; not reproduced on screen) | Raw traffic in a separate log view (Zed ACP logs, VS Code Chat Debug); follow-newest pauses while reading (Cursor) | BP-17, BP-18 | AP-07 |
| (d) stderr raw with ANSI colour codes and JSON | Each stderr line pushed verbatim, no escape stripping; `readable()` knows only JSON; a stripper exists but is private to the build-output parser (§4.2) | Logs kept out of the conversation; human tool labels by ACP kind | BP-17, BP-19 | AP-07, AP-06 |
| (c) No model choice when the adapter lists none, no explanation | Model button drawn only when `session/new` lists models; no free-text model for ACP agents; `model_not_in_accessible_catalog` not mapped to a sentence (§4.3; whether newer ACP versions offer models elsewhere is [to verify]) | Disabled entries with the reason (Devin, Antigravity); errors as one line plus action (Claude Code, VS Code) | BP-12, BP-13, BP-16 | AP-05 |
| (f) Text fragment "30 column 25" overlaps "Mode: Default" | Most likely: the 240 px needs-you block clips without a scroll bar 4 px above the Mode row, so a half line of the reason sits on it; a wrap-width mismatch is a second candidate (§4.4; not reproduced) | Short call to action first, long reason behind Details (Air, VS Code questions) | BP-05 | AP-08, AP-09 |
| Sign-in buttons hard to find (Gemini CLI) | Improved in v4 (block under the header, badge jumps there); still after the reason inside the same scroll box, neutral button style, two competing accents, no hint that Trust buttons are pointer-only (§4.5) | Sign-in replaces the composer (Claude Code); "Choose AI Provider" list at start (Air **(EAP)**) | BP-05, BP-14 | AP-08 |
| Card stays on "Working" (Claude Code (Terminal)) | Background hook events after `Stop` set Working; fixed in v3.1 (#1279) but not yet confirmed by a person; remaining: idle notifications flip Idle to Needs input, state advanced only by the view's poll, reported mode not drawn (§4.6) | Truthful status with age; subagent waits bubble to the parent (Claude Code, OpenCode) | BP-02, BP-04, BP-26 | AP-03 |
| Codex started in "Full Access" (fixed, confirmed 2026-12-01) | v4 behaviour 30 switches to the agent's safest mode on start (§4.7) | Ask-for-approval as recommended start (Codex); ACP asks agents not to reduce oversight | BP-11 | AP-04 |
| Raw JSON (model list, error object) in the card (partly fixed) | `readable()` covers output entries, reason and field line; stderr and Details remain (§4.7) | as (d) | BP-17, BP-19 | AP-07 |
| Gemini kept "Needs input" with the same sign-in buttons after signing in (fixed) | SPEC-0348 v3.1: signed in but no session → Failed, no buttons (§4.7) | — | BP-02 | AP-03 |

The inline-completion finding (Markdown fence and extra `}`) and two settings-page wording
differences are outside this window.

### 4.2 Structural gaps found while comparing

- **Mode and Model cycle on click** instead of opening a list (AP-05 → BP-11, BP-12).
- **Only the newest turn's changes are drawn** although eight are kept; no restore beyond the newest
  turn (→ BP-08, BP-09).
- **No context meter, `+` list is an inline block,** and no database objects as context, which the
  SQL persona P6 needs and JetBrains offers with `@dbObject` (→ BP-15).
- **Task field disabled while the agent works**; no queue or steer (→ BP-20).
- **Needs-you signal only as a count in the tab title**; no stripe badge, jump action or
  notification (→ BP-03, BP-06).
- **Accessibility and keys:** Chat/Agents declared as Buttons, not `TabList`/`Tab`; Escape differs
  between the tabs; few keys in the Agents tab (→ BP-21, BP-22).
- **No times drawn** although `started_at`, `state_since` and `turns` exist (→ BP-04).
- **MCP gaps (ADR-0008):** starting Claude Code (Terminal) and Continue, Stop and Undo of a Claude
  Code session, and the tab's view state have no tool (→ BP-25).

---

## 5. Where Ferris IDEA is already ahead

These are strengths of 1.5.1 against the field as documented; keep them through the redesign.

1. **Approvals stay with the person by construction.** Allow, Sign in and Add carry `Effect::Trust`:
   the UI driver and agents cannot press them, there is no "always allow" and no timer, and
   `agent_host_respond` refuses `allow_always`. Much of the field is moving the other way
   (classifier gates in Cursor, Claude Code and Codex; Goose autonomous by default; Amp without
   prompts), and the community's counter-sentiment (T1) supports our stance.
2. **Safest mode on start, said once.** Hosted agents are switched to their safest mode when the
   session opens and the note says so; modes with fewer questions carry a "(no questions)" marker.
   Codex documents Ask for approval only as a recommended start; ACP merely asks agents not to
   reduce oversight.
3. **Context is offered, not sent.** The open file is a dashed chip until clicked (SPEC-0138
   behaviour 9). Claude Code, Codex and the JetBrains IDE-context indicator attach file and
   selection automatically unless switched off.
4. **Agent text is untrusted and masked.** Agent output is shown as text, never as links or markup;
   secrets are masked; links in chat answers need a confirmation before the browser opens.
5. **An MCP route and a semantic tree for almost everything.** The `agent_host_*` family covers list,
   detect, start, prompt, read, respond, changes with undo, configure and stop; every control
   declares role, name, test id and effects, so window tests can check bounds and agents can operate
   the window. No other tool in this study documents an equivalent for its own chat UI.
6. **One host for unlike agents.** ACP agents (Codex, Gemini CLI, Antigravity, Claude ACP adapter)
   and Claude Code in the terminal share one list with derived states, per-turn changes and undo of
   the newest turn. JetBrains needs AI Chat, Junie and Air for comparable coverage; Claude Code's
   JetBrains plugin is a terminal only (AP-17).
7. **Native GPUI rendering.** The building blocks for a fast, keyboard-complete window exist
   (popovers, tooltips, scroll bars, `uniform_list`, list navigation), the same class of native
   rendering for which Zed is praised (T5). A long-session performance test is still missing (BP-24).

---

## 6. Top 10 design principles

Derived from [PATTERNS.md](PATTERNS.md); each names the patterns it condenses. They are proposals for
the specification, bounded by rule 12 (security first), ADR-0009 (look and feel) and ADR-0008 (MCP).

1. **List, then detail.** The Agents tab shows sessions only; starting an agent is a `+` menu;
   configured and found agents live in that menu's footer or in settings (BP-01, AP-01).
2. **One status, told truthfully.** A fixed vocabulary (Working, Needs input, Needs approval, Failed,
   Done, Idle, Stopped) by icon shape and word, with time in state; the state machine is owned by the
   workbench, not by a view's poll (BP-02, BP-04, AP-03, AP-16).
3. **Needs-you first.** Waiting sessions sort to the top, show on the tool-window stripe and are one
   shortcut away; notifications name the session and never offer Allow (BP-03, BP-06).
4. **One call to action, first, never clipped.** One sentence of what is needed, then the primary
   control; long reasons behind Details; every scrolling area shows a scroll bar; each fact drawn
   once (BP-05, AP-08, AP-09).
5. **Approvals precise and rare, never standing.** Cards state exactly what a yes covers; options
   once and reject by default; plan-then-implement reduces the number of questions instead of
   automation removing them (BP-07, BP-10, AP-04).
6. **The mode in force is visible and safest by default.** Normalised autonomy labels with the
   agent's own name secondary; every mode change is a transcript line (BP-11).
7. **Pickers are lists with reasons.** Mode and model open popovers; unavailable entries are
   disabled with why; when the agent offers no choice, say where the setting lives; show which model
   answered (BP-12, BP-13, AP-05).
8. **Conversation clean, log separate.** stderr and protocol traffic go to one collapsed, cleaned,
   masked Agent log; tool rows carry human labels; following the newest entry yields to the reader
   (BP-17, BP-18, BP-19, AP-07).
9. **One review surface with honest undo.** All changes of a turn or session in the IDE diff viewer,
   keep/undo per hunk, file and all; restore names what it cannot restore; errors read "what
   happened · what to do" (BP-08, BP-09, BP-16, AP-06, AP-10).
10. **Keyboard, screen reader and MCP complete.** Every action is a rebindable IDE action with one
    Escape rule in both tabs; correct roles and polite announcements; every new control has an MCP
    route while `Trust` stays person-only (BP-21, BP-22, BP-25, AP-12).

---

## 7. Sources

**Per-claim sources** are in the tool notes, next to each fact:
[jetbrains.md](tools/jetbrains.md) · [zed-vscode.md](tools/zed-vscode.md) ·
[cursor-windsurf.md](tools/cursor-windsurf.md) · [claude-codex.md](tools/claude-codex.md) ·
[others.md](tools/others.md) · [oss-agents.md](tools/oss-agents.md); community evidence in
[COMMUNITY.md](COMMUNITY.md); the code facts in [CURRENT_STATE.md](CURRENT_STATE.md).

**Deduplicated URL list**, grouped by tool. All accessed on 2026-12-01. Some JetBrains blog and
support pages answered HTTP 403 and are cited from search summaries; see the tool notes for which.

### JetBrains (AI Assistant, Junie, Air, support forums, YouTrack)

- <https://blog.jetbrains.com/ai/2025/09/faq-new-ai-quota/>
- <https://blog.jetbrains.com/ai/2025/09/introducing-claude-agent-in-jetbrains-ides/>
- <https://blog.jetbrains.com/ai/2025/12/junie-now-integrated-into-the-ai-chat/>
- <https://blog.jetbrains.com/ai/2026/01/acp-agent-registry/>
- <https://blog.jetbrains.com/ai/2026/06/codex-is-now-the-recommended-agent-in-jetbrains-ai/>
- <https://blog.jetbrains.com/junie/2025/05/what-s-next-for-junie-building-a-smart-and-controllable-ai-coding-agent/>
- <https://blog.jetbrains.com/platform/2026/05/improving-accessibility-in-jetbrains-ides-what-s-new-and-what-s-next-in-2026/>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/15697134647698/comments/16030460983058>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/16664277819538/comments/30587288578322>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/26179850596882/comments/26251610729490>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/26936361260562/comments/27127732429586>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/29142783285266>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/32235688211346/comments/32290115586578>
- <https://intellij-support.jetbrains.com/hc/en-us/community/posts/33798927441938/comments/33909953405458>
- <https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/28905779477394/comments/28913403752210>
- <https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/35370095574418/comments/35489499745938>
- <https://jetbrains.com/idea/whatsnew>
- <https://junie.jetbrains.com/blog/junie-coding-agent-out-of-beta>
- <https://junie.jetbrains.com/docs/action-allowlist.html>
- <https://junie.jetbrains.com/docs/junie-cli-plan-mode.html>
- <https://junie.jetbrains.com/docs/junie-ide-plugin.html>
- <https://junie.jetbrains.com/docs/slash-commands.html>
- <https://rider-support.jetbrains.com/hc/en-us/community/posts/15763721072018-keyboard-Shortcuts-for-AI-Actions>
- <https://rider-support.jetbrains.com/hc/en-us/community/posts/28788804749970-AI-chat-is-slow>
- <https://rider-support.jetbrains.com/hc/en-us/community/posts/33480587217170/comments/33597890710674>
- <https://rider-support.jetbrains.com/hc/en-us/community/posts/35377011183762/comments/35417759932946>
- <https://rider-support.jetbrains.com/hc/en-us/community/posts/36125443356818/comments/36231196321170>
- <https://www.jetbrains.com/guide/ai/links/experience-using-junie/>
- <https://www.jetbrains.com/help/ai-assistant/2025.2/ai-chat.html>
- <https://www.jetbrains.com/help/ai-assistant/2026.1/licensing-and-subscriptions.html>
- <https://www.jetbrains.com/help/ai-assistant/2026.2/chat-mode.html>
- <https://www.jetbrains.com/help/ai-assistant/2026.3/agents.html>
- <https://www.jetbrains.com/help/ai-assistant/2026.3/chat-mode.html>
- <https://www.jetbrains.com/help/ai-assistant/2026.3/codex-agent.html>
- <https://www.jetbrains.com/help/ai-assistant/2026.3/customize-ai-chat.html>
- <https://www.jetbrains.com/help/ai-assistant/acp.html>
- <https://www.jetbrains.com/help/ai-assistant/ai-chat.html>
- <https://www.jetbrains.com/help/ai-assistant/ai-keyboard-shortcuts.html>
- <https://www.jetbrains.com/help/ai-assistant/claude-agent.html>
- <https://www.jetbrains.com/help/ai-assistant/codex-agent.html>
- <https://www.jetbrains.com/help/ai-assistant/junie-agent.html>
- <https://www.jetbrains.com/help/ai-assistant/product-versions.html>
- <https://www.jetbrains.com/help/air-ides/air-overview.html>
- <https://www.jetbrains.com/help/air/air-in-ides-authorization.html>
- <https://www.jetbrains.com/help/air/air-in-ides-interact-with-the-agent.html>
- <https://www.jetbrains.com/help/air/air-in-ides-key-concepts.html>
- <https://www.jetbrains.com/help/air/air-in-ides-manage-sessions.html>
- <https://www.jetbrains.com/help/air/air-in-ides-review-changes.html>
- <https://www.jetbrains.com/help/air/air-in-ides-settings.html>
- <https://www.jetbrains.com/help/air/air-in-ides-start-a-session.html>
- <https://www.jetbrains.com/help/idea/2026.3/accessibility.html>
- <https://www.jetbrains.com/help/idea/agents-in-ide.html>
- <https://youtrack.jetbrains.com/projects/LLM/issues/LLM-16786/Add-keyboard-shortcut-to-open-new-chat-with-highlighted-text>

### Zed and the Agent Client Protocol

- <https://agentclientprotocol.com/protocol/tool-calls>
- <https://docs.rs/crate/open-gpui/0.1.0/source/src/_accessibility.rs>
- <https://git.secluded.site/zed/blob/v0.203.4/docs/src/ai/agent-panel.md>
- <https://git.secluded.site/zed/commit/71a6d0005a911e4db66b20fb0f580f54dd229c6e.patch>
- <https://git.secluded.site/zed/commit/96c429d2c3b09739eda0a5acd3fe34c4321a7dbf>
- <https://zed.dev/blog/acp-registry>
- <https://zed.dev/blog/anthropic-subscription-changes>
- <https://zed.dev/blog/bring-your-own-agent-to-zed>
- <https://zed.dev/blog/claude-code-via-acp>
- <https://zed.dev/blog/codex-is-live-in-zed>
- <https://zed.dev/blog/parallel-agents>
- <https://zed.dev/blog/terminal-threads>
- <https://zed.dev/docs/ai/agent-panel>
- <https://zed.dev/docs/ai/external-agents>
- <https://zed.dev/docs/ai/parallel-agents>
- <https://zed.dev/docs/ai/plans-and-usage>
- <https://zed.dev/docs/ai/tool-permissions>
- <https://zed.dev/docs/development/ui-checklist>
- <https://zed.dev/pricing>
- <https://zed.dev/releases/preview>
- <https://zed.dev/releases/stable>

### VS Code, GitHub Copilot, Visual Studio

- <https://accessibility.github.com/conformance/copilot-intellij>
- <https://accessibility.github.com/conformance/copilot-vs>
- <https://accessibility.github.com/conformance/copilot-vs-code>
- <https://accessibility.github.com/documentation/guide/github-copilot-vsc>
- <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-august-17-2026/>
- <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-january-25-2026>
- <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-january-25-2026-3324/>
- <https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-march-23-2026/>
- <https://code.visualstudio.com/blogs/2025/10/22/bring-your-own-key>
- <https://code.visualstudio.com/docs/agent-customization/language-models>
- <https://code.visualstudio.com/docs/agents/agent-harnesses>
- <https://code.visualstudio.com/docs/agents/agent-troubleshooting/faq>
- <https://code.visualstudio.com/docs/agents/agent-types/cloud-agents>
- <https://code.visualstudio.com/docs/agents/agents-window>
- <https://code.visualstudio.com/docs/agents/reference/ai-features-cheat-sheet>
- <https://code.visualstudio.com/docs/agents/run/approvals>
- <https://code.visualstudio.com/docs/agents/run/chat-view>
- <https://code.visualstudio.com/docs/agents/run/planning>
- <https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions>
- <https://code.visualstudio.com/docs/configure/accessibility/accessibility>
- <https://code.visualstudio.com/docs/copilot/chat/copilot-chat>
- <https://code.visualstudio.com/docs/copilot/chat/review-code-edits>
- <https://code.visualstudio.com/learn/foundations/approvals-autonomy-and-context-budget>
- <https://code.visualstudio.com/updates/v1_106>
- <https://devblogs.microsoft.com/visualstudio/visual-studio-april-update-cloud-agent-integration/>
- <https://devblogs.microsoft.com/visualstudio/visual-studio-july-update-meet-the-new-agent-powered-by-copilot-sdk>
- <https://docs.github.com/en/copilot/concepts/auto-model-selection>
- <https://docs.github.com/en/copilot/concepts/usage-limits>
- <https://docs.github.com/en/copilot/how-tos/use-copilot-agents/cloud-agent/use-cloud-agent-in-your-ide>
- <https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions>
- <https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/troubleshoot-coding-agent>
- <https://github.blog/changelog/2025-12-10-auto-model-selection-is-generally-available-in-github-copilot-in-visual-studio-code/>
- <https://github.blog/changelog/2026-03-11-major-agentic-capabilities-improvements-in-github-copilot-for-jetbrains-ides/>
- <https://github.blog/changelog/2026-07-07-codex-as-agent-provider-and-agentic-enhancements-in-jetbrains-ides/>
- <https://learn.microsoft.com/en-ca/answers/questions/5768240/ctrl-n-undo-behavior-destroys-in-progress-copilot>
- <https://learn.microsoft.com/en-us/visualstudio/ide/copilot-chat-context-references>
- <https://learn.microsoft.com/en-us/visualstudio/ide/copilot-select-add-models>
- <https://learn.microsoft.com/en-us/visualstudio/ide/visual-studio-github-copilot-chat>
- <https://learn.microsoft.com/visualstudio/ide/copilot-agent-mode>
- <https://learn.microsoft.com/visualstudio/ide/copilot-edits>
- <https://visualstudiomagazine.com/Articles/2026/03/12/Hands-On-with-VS-Code-1-111-Autopilot-Preview.aspx>
- <https://visualstudiomagazine.com/articles/2026/08/07/copilot-credit-complaints-keep-coming-too-expensive-to-use.aspx>
- <https://www.gitclear.com/open_repos/Microsoft/vscode/pull_requests/10770061/review_code>

### Cursor

- <https://cursor.com/changelog/04-02-26>
- <https://cursor.com/changelog/2-0>
- <https://cursor.com/en-US/changelog/2-0>
- <https://cursor.com/en-US/changelog/2-3>
- <https://docs.grok.com/build/agents-window/agent/agent-review>
- <https://docs.grok.com/build/agents-window/agent/agents-window>
- <https://docs.grok.com/build/agents-window/agent/overview>
- <https://docs.grok.com/build/agents-window/agent/plan-mode>
- <https://docs.grok.com/build/agents-window/agent/projects>
- <https://docs.grok.com/build/agents-window/agent/prompting>
- <https://docs.grok.com/build/agents-window/agent/security>
- <https://docs.grok.com/build/agents-window/agent/security/run-modes>
- <https://docs.grok.com/build/agents-window/cloud-agent/mobile>
- <https://docs.grok.com/build/agents-window/configuration/worktrees>
- <https://docs.grok.com/build/agents-window/help/ai-features/agent>
- <https://docs.grok.com/build/agents-window/help/ai-features/background-agents>
- <https://docs.grok.com/build/agents-window/help/ai-features/max-mode>
- <https://docs.grok.com/build/agents-window/help/ai-features/multi-agent>
- <https://docs.grok.com/build/agents-window/help/models-and-usage/available-models>
- <https://docs.grok.com/build/agents-window/help/models-and-usage/usage-limits>
- <https://docs.grok.com/build/agents-window/help/troubleshooting/agent-issues>
- <https://docs.grok.com/build/agents-window/learn/reviewing-testing>
- <https://docs.grok.com/build/agents-window/reference/keyboard-shortcuts>
- <https://docs.grok.com/build/agents-window/subagents>
- <https://forum.cursor.com/t/accept-agent-approvals-from-macos-notifications-without-bringing-cursor-to-foreground/164796>
- <https://forum.cursor.com/t/accessibility-issue-cant-move-cursor-back-to-the-main-editor-from-chat-pane/158570>
- <https://forum.cursor.com/t/accessibility-issues-with-screen-readers-in-cursor-can-they-be-improved/56823>
- <https://forum.cursor.com/t/agent-mode-keeps-asking-approval-for-changes/145341>
- <https://forum.cursor.com/t/agent-stuck-in-planning-generating/151355/3>
- <https://forum.cursor.com/t/autonomous-agents-that-just-handle-it-create-more-work-not-less/170016>
- <https://forum.cursor.com/t/bring-back-per-change-apply-inline-diff-review-you-re-throwing-away-your-best-ux-advantage/160856>
- <https://forum.cursor.com/t/bring-back-the-review-tool-from-earlier-cursor-ide-versions/174469>
- <https://forum.cursor.com/t/cannot-see-or-approve-agent-requested-commands-requiring-approval/156169>
- <https://forum.cursor.com/t/cant-switch-model/169806>
- <https://forum.cursor.com/t/connection-error-connection-failed-please-try-again-or-contact-support-if-the-issue-persists/162561>
- <https://forum.cursor.com/t/constantly-stuck-in-planning-next-moves-or-generating/149407>
- <https://forum.cursor.com/t/cursor-3-agents-window/156509>
- <https://forum.cursor.com/t/cursor-arbitrarily-blocking-commands-and-not-allowing-them-to-be-added-to-allowlist/146678>
- <https://forum.cursor.com/t/cursor-new-chat-shortcut-cmd-n-conflict/96092>
- <https://forum.cursor.com/t/cursor-not-playing-notification-sound-when-awaiting-user-input-to-confirm-command/162159>
- <https://forum.cursor.com/t/entire-cursor-ide-slows-down-when-chat-transcript-gets-long/126225>
- <https://forum.cursor.com/t/free-after-pro-model-picker-locked-to-grok-4-6-medium-cannot-select-auto/171805>
- <https://forum.cursor.com/t/glass-ui-session-bar-shows-working-dot-matrix-instead-of-orange-awaiting-confirmation-dot-when-a-subagent-needs-an-allow-confirm/164687>
- <https://forum.cursor.com/t/idea-2025-3-3-cursor-acp-doesnt-work/153819>
- <https://forum.cursor.com/t/incessant-connection-failed-if-the-problem-persists-please-check-your-internet-connection-or-vpn/143736>
- <https://forum.cursor.com/t/issues-since-last-update-1-1-4/107151>
- <https://forum.cursor.com/t/jetbrains-acp-can-not-login/154803>
- <https://forum.cursor.com/t/laggy-typing-in-agents-window/161639>
- <https://forum.cursor.com/t/macos-no-alert-when-agent-requires-user-input/154402>
- <https://forum.cursor.com/t/model-list-is-unsorted/167758>
- <https://forum.cursor.com/t/model-picker-switching-to-models-under-other-models-requires-two-clicks-regression/166918>
- <https://forum.cursor.com/t/model-selection-usage-limits-are-becoming-stressful/151100>
- <https://forum.cursor.com/t/no-models-available/162401>
- <https://forum.cursor.com/t/os-notifications-for-cli-claude-code-parity/155106>
- <https://forum.cursor.com/t/per-change-keep-undo-buttons-missing-after-agent-edits-only-undo-all-available/158983>
- <https://forum.cursor.com/t/play-a-sound-when-the-agent-is-waiting-for-a-tool-permission/171672>
- <https://forum.cursor.com/t/please-stop-hijacking-my-keybindings/155179>
- <https://forum.cursor.com/t/rejecting-a-single-edit-rejects-all-edits-of-that-file/138062>
- <https://forum.cursor.com/t/review-of-changes-done-in-agent-chat-window-disappears-after-cursor-restart/163021>
- <https://forum.cursor.com/t/screenreader-accessibility-of-cursor-ide-for-blind-and-visually-impaired-programmers-using-mac-os-with-voiceover-screenreader-for-python-r-and-markdown-files-cursor-code-editor-typing-and-editing-code/130919>
- <https://forum.cursor.com/t/shortcut-conflict-for-cmd-k-terminal-clear-and-ai-window/22693>
- <https://forum.cursor.com/t/subagent-waiting-for-user-action-is-hidden/169164>
- <https://forum.cursor.com/t/thanks-cursor-best-of-luck-grok-build-cli/165833>
- <https://forum.cursor.com/t/the-chat-box-is-either-lagging-or-blocking-the-typing-when-cursor-is-doing-stuff/126852>
- <https://forum.cursor.com/t/the-ctrl-l-ui-is-not-accessible-with-a-screen-reader/47977>
- <https://forum.cursor.com/t/unable-to-reach-the-model-provider-v2/159471/4>
- <https://forum.cursor.com/t/unable-to-reach-the-model-provider/177479>
- <https://forum.cursor.com/t/vscode-chat-panel-ignores-key-bindings/148134/2>
- <https://forum.cursor.com/t/why-does-cursor-apply-diffs-immediately-before-the-user-accepts-them/145070>
- <https://forum.cursor.com/t/why-does-cursor-still-have-an-auto-model/161841>
- <https://infoq.com/news/2026/04/cursor-3-agent-first-interface/>
- <https://www.codecademy.com/article/cursor-2-0-new-ai-model-explained>
- <https://www.engadget.com/2237655/spacex-officially-acquired-ai-coding-startup-cursor/>

### Windsurf / Devin Desktop

- <https://awesomeagents.ai/reviews/review-devin-desktop/>
- <https://devin.ai/blog/windsurf-2-0>
- <https://devin.ai/blog/windsurf-is-now-devin-desktop>
- <https://docs.devin.ai/desktop/acp.md>
- <https://docs.devin.ai/desktop/adaptive.md>
- <https://docs.devin.ai/desktop/agent-command-center.md>
- <https://docs.devin.ai/desktop/browser.md>
- <https://docs.devin.ai/desktop/cascade/cascade>
- <https://docs.devin.ai/desktop/changelog>
- <https://docs.devin.ai/desktop/devin-desktop-faq>
- <https://docs.devin.ai/desktop/devin-local/modes.md>
- <https://docs.devin.ai/desktop/devin-local/overview.md>
- <https://docs.devin.ai/desktop/devin-local/permissions.md>
- <https://docs.devin.ai/desktop/devin.md>
- <https://docs.devin.ai/desktop/models.md>
- <https://docs.devin.ai/desktop/quick-review.md>
- <https://docs.devin.ai/desktop/terminal.md>
- <https://docs.devin.ai/desktop/troubleshooting/windsurf-common-issues.md>
- <https://docs.devin.ai/windsurf/plugins/cascade/cascade-overview.md>
- <https://feedback.windsurf.com/feature-requests/p/cascade-isn-t-working-any-more-errorserver-encountered-error-of-type-resource-ex>
- <https://feedback.windsurf.com/feature-requests/p/credit-refunds-for-failed-requests>
- <https://status.windsurf.com/incidents/hk3dfzxss3tb>
- <https://windsurf.com/changelog/jetbrains>

### Claude Code

- <https://claude.com/blog/auto-mode>
- <https://claudeissues.com/issue/10948-auto-compact-triggers-mid-task-causing-context-loss-and-hallucinations>
- <https://claudeissues.com/issue/47145-autocompact-silently-destroys-active-session-work-without-user-consent>
- <https://claudeissues.com/issue/73384-feature-request-built-in-distinct-notification-sounds-for-needs-input-vs-done>
- <https://claudeissues.com/issue/75425-feature-native-gui-for-jetbrains-plugin-without-cli-dependency-or-additional-ins>
- <https://code.claude.com/docs/en/accessibility>
- <https://code.claude.com/docs/en/agent-view>
- <https://code.claude.com/docs/en/checkpointing>
- <https://code.claude.com/docs/en/desktop>
- <https://code.claude.com/docs/en/errors>
- <https://code.claude.com/docs/en/interactive-mode>
- <https://code.claude.com/docs/en/jetbrains>
- <https://code.claude.com/docs/en/model-config>
- <https://code.claude.com/docs/en/permissions>
- <https://code.claude.com/docs/en/vs-code>
- <https://spin.atomicobject.com/permission-fatigue-claude-code/>
- <https://www.anthropic.com/research/claude-code-auto-mode>
- <https://www.datacamp.com/tutorial/claude-code-in-vs-code>
- <https://www.eesel.ai/blog/claude-code-jetbrains-integration>
- <https://www.eesel.ai/blog/claude-code-vs-code-extension>

### OpenAI Codex

- <https://community.openai.com/t/add-read-aloud-text-to-speech-support-to-codex-desktop-and-codex-mobile/1382393>
- <https://community.openai.com/t/codex-vscode-extension-has-serious-issues/1386820>
- <https://community.openai.com/t/codex-vscode-extension-issues/1388623>
- <https://community.openai.com/t/feature-request-diff-preview-granular-accept-reject-workflow-in-openai-codex-vs-code-extension/1375304>
- <https://community.openai.com/t/feature-request-notifications-when-codex-is-done-with-a-task/1269665>
- <https://community.openai.com/t/stream-disconnected-before-completion-stream-closed-before-response-completed/1342139>
- <https://developers.openai.com/codex/codex-manual.md>
- <https://groups.google.com/a/nvaccess.org/g/nvda-users/c/I_ZVXcahlvg>
- <https://learn.chatgpt.com/docs/agent-approvals-security>
- <https://learn.chatgpt.com/docs/cloud>
- <https://learn.chatgpt.com/docs/code-review>
- <https://learn.chatgpt.com/docs/codex/cli>
- <https://learn.chatgpt.com/docs/codex/ide>
- <https://learn.chatgpt.com/docs/developer-commands?surface=cli>
- <https://learn.chatgpt.com/docs/developer-commands?surface=ide>
- <https://learn.chatgpt.com/docs/developer-settings?surface=ide>
- <https://learn.chatgpt.com/docs/long-running-work>
- <https://learn.chatgpt.com/docs/notifications>
- <https://learn.chatgpt.com/docs/permission-modes>
- <https://learn.chatgpt.com/docs/pricing>
- <https://learn.chatgpt.com/docs/projects>
- <https://learn.chatgpt.com/docs/prompting>
- <https://learn.chatgpt.com/docs/reference/commands>
- <https://learn.chatgpt.com/docs/reference/troubleshooting>
- <https://learn.chatgpt.com/docs/sandboxing>

### Xcode

- <https://applevis.com/comment/214183>
- <https://developer.apple.com/documentation/xcode/writing-code-with-intelligence-in-xcode>
- <https://developer.apple.com/forums/thread/797992>
- <https://developer.apple.com/forums/thread/816369>
- <https://developer.apple.com/forums/thread/819972>
- <https://developer.apple.com/forums/thread/819972?page=2>
- <https://developer.apple.com/forums/thread/821662>
- <https://developer.apple.com/forums/thread/821766>
- <https://developer.apple.com/tutorials/data/documentation/xcode/extending-and-customizing-agents.md>
- <https://developer.apple.com/tutorials/data/documentation/xcode/setting-up-coding-intelligence.md>
- <https://developer.apple.com/tutorials/data/documentation/xcode/writing-code-with-intelligence-in-xcode.md>
- <https://taylorarndt.substack.com/p/taylors-teardowns-xcode-intelligence>
- <https://techcrunch.com/2026/02/03/agentic-coding-comes-to-apples-xcode-26-3-with-agents-from-anthropic-and-openai/>
- <https://www.apple.com/uk/newsroom/2026/02/xcode-26-point-3-unlocks-the-power-of-agentic-coding/>

### Android Studio and Google Antigravity

- <https://android-developers.googleblog.com/2025/06/agentic-ai-takes-gemini-in-android-studio-to-next-level.html>
- <https://android-developers.googleblog.com/2026/01/llm-flexibility-agent-mode-improvements.html>
- <https://antigravity.google/docs/artifacts>
- <https://antigravity.google/docs/models>
- <https://antigravity.google/docs/overview>
- <https://antigravity.google/docs/permissions>
- <https://antigravity.google/docs/projects>
- <https://antigravity.google/docs/review-changes>
- <https://antigravity.google/docs/side-panel>
- <https://betterstack.com/community/guides/ai/antigravity-ai-ide/>
- <https://developer.android.com/studio/gemini/agent-mode>
- <https://developer.android.com/studio/gemini/attach-file>
- <https://developer.android.com/studio/gemini/features>
- <https://developer.android.com/studio/gemini/permissions>
- <https://developer.android.com/studio/gemini/rules>
- <https://developer.android.com/studio/gemini/troubleshooting>
- <https://developer.android.com/studio/gemini/use-a-remote-model>
- <https://developers.googleblog.com/en/build-with-google-antigravity-our-new-agentic-development-platform/>
- <https://discuss.ai.google.dev/t/android-studio-gemini-usage-almost-useless-due-to-resource-exhausted-errors/135792>
- <https://discuss.ai.google.dev/t/antigravity-agent-execution-terminated-due-to-error/181727>
- <https://discuss.ai.google.dev/t/critical-feedback-gemini-3-1-instability-agent-manager-ux-downgrade-and-vague-changelogs/127360>
- <https://discuss.ai.google.dev/t/did-they-remove-the-inbox-in-agent-manager/126943>
- <https://discuss.ai.google.dev/t/feature-request-cross-project-action-required-inbox-quick-access-list/169962>
- <https://discuss.ai.google.dev/t/persistent-http-429-resource-exhausted-across-all-models/182741>

### Warp, Amp, Augment

- <https://ampcode.com/chronicle>
- <https://ampcode.com/docs/threads>
- <https://ampcode.com/manual>
- <https://ampcode.com/news/agents-everywhere>
- <https://ampcode.com/news/agents-panel>
- <https://ampcode.com/news/artifacts>
- <https://ampcode.com/news/bye-bye-dial>
- <https://ampcode.com/news/neo>
- <https://ampcode.com/news/the-coding-agent-is-dead>
- <https://ampcode.com/news/the-dial>
- <https://ampcode.com/permissions>
- <https://augmentcode.com/blog/intent-a-workspace-for-agent-orchestration>
- <https://augmentcode.com/changelog>
- <https://docs.augmentcode.com/jetbrains/setup-augment/jetbrains-keyboard-shortcuts>
- <https://docs.augmentcode.com/using-augment/agent>
- <https://docs.augmentcode.com/using-augment/tasklist>
- <https://docs.warp.dev/agent-platform/capabilities/agent-profiles-permissions>
- <https://docs.warp.dev/agent-platform/local-agents/code-diffs/>
- <https://docs.warp.dev/agent-platform/local-agents/interacting-with-agents/terminal-and-agent-modes/>
- <https://docs.warp.dev/agent-platform/warp-agents>
- <https://docs.warp.dev/agents/capabilities/agent-notifications/>
- <https://docs.warp.dev/agents/getting-started/faqs/>
- <https://docs.warp.dev/agents/inference/model-choice/>
- <https://docs.warp.dev/agents/using-agents/managing-agents>
- <https://docs.warp.dev/code/code-review/>
- <https://www.augmentcode.com/changelog/vs-code-0-521-1-release-notes>
- <https://www.augmentcode.com/product/remote-agents>
- <https://www.theregister.com/2025/10/15/augment_pricing_model/>

### Continue, Cline, Roo Code, Aider, Kilo Code, OpenCode, Goose

- <https://aider.chat/docs/faq>
- <https://aider.chat/docs/git.html>
- <https://aider.chat/docs/troubleshooting/edit-errors.html>
- <https://aider.chat/docs/troubleshooting/token-limits.html>
- <https://aider.chat/docs/usage/browser.html>
- <https://aider.chat/docs/usage/commands.html>
- <https://aider.chat/docs/usage/modes.html>
- <https://aider.chat/docs/usage/notifications.html>
- <https://aider.chat/docs/usage/watch.html>
- <https://axebps-redlib.hf.space/r/CLine/comments/1k24lvx/switched_from_roo_code_to_cline/>
- <https://block.github.io/goose/docs/guides/goose-permissions>
- <https://blog.continue.dev/from-extension-to-mission-control>
- <https://blog.kilo.ai/p/amp-code-shuts-down-vs-code-extension>
- <https://blog.kilo.ai/p/kilo-for-jetbrains-a-multi-agent-control-room>
- <https://blog.kilo.ai/p/new-vs-code-week-three>
- <https://blog.kilo.ai/p/new-vs-code-week-two>
- <https://blog.kilo.ai/p/thank-you-roo>
- <https://blog.kilo.ai/p/we-are-so-back-human-in-the-loop>
- <https://blog.kilo.ai/p/we-completely-rebuilt-the-kilo-vs-code-extension/comments>
- <https://cline.bot/blog/announcing-kanban>
- <https://cline.bot/blog/cline-for-jetbrains>
- <https://cline.bot/blog/how-we-migrated-11-million-users-to-clines-biggest-refactor>
- <https://cline.bot/blog/introducing-cline-sdk-the-upgraded-agent-runtime>
- <https://cline.bot/blog/understanding-the-new-context-window-progress-bar-in-cline>
- <https://docs.cline.bot/api/errors>
- <https://docs.cline.bot/cline-cli/interactive-mode.md>
- <https://docs.cline.bot/core-workflows/checkpoints>
- <https://docs.cline.bot/core-workflows/plan-and-act>
- <https://docs.cline.bot/core-workflows/plan-and-act.md>
- <https://docs.cline.bot/core-workflows/task-management.md>
- <https://docs.cline.bot/core-workflows/working-with-files.md>
- <https://docs.cline.bot/features/at-mentions/git-mentions>
- <https://docs.cline.bot/features/at-mentions/overview>
- <https://docs.cline.bot/features/at-mentions/terminal-mentions>
- <https://docs.cline.bot/features/auto-approve.md>
- <https://docs.cline.bot/features/auto-compact>
- <https://docs.cline.bot/features/yolo-mode>
- <https://docs.cline.bot/getting-started/installing-cline-jetbrains>
- <https://docs.cline.bot/kanban>
- <https://docs.cline.bot/resources/deprecations>
- <https://docs.cline.bot/troubleshooting/terminal-integration-guide>
- <https://docs.cline.bot/usage/ide.md>
- <https://docs.continue.dev/cli/tool-permissions>
- <https://docs.continue.dev/edit/how-to-use-it>
- <https://docs.continue.dev/faqs>
- <https://docs.continue.dev/ide-extensions/agent/how-it-works>
- <https://docs.continue.dev/ide-extensions/agent/how-to-customize>
- <https://docs.continue.dev/ide-extensions/agent/quick-start>
- <https://docs.continue.dev/ide-extensions/chat/context-selection>
- <https://docs.continue.dev/ide-extensions/edit/quick-start>
- <https://docs.continue.dev/mission-control>
- <https://docs.continue.dev/reference/deprecated-codebase>
- <https://docs.roocode.com/features/enhance-prompt>
- <https://github.com/aaif-goose/goose/releases>
- <https://goose-docs.ai/blog/2025/09/26/subagents-vs-subrecipes>
- <https://goose-docs.ai/docs/guides/context-engineering/subagents>
- <https://goose-docs.ai/docs/guides/desktop-navigation>
- <https://goose-docs.ai/docs/guides/handling-llm-rate-limits-with-goose>
- <https://goose-docs.ai/docs/guides/managing-tools/goose-permissions>
- <https://goose-docs.ai/docs/guides/managing-tools/tool-permissions>
- <https://goose-docs.ai/docs/guides/sessions/in-session-actions>
- <https://goose-docs.ai/docs/guides/sessions/session-management>
- <https://goose-docs.ai/docs/troubleshooting/known-issues>
- <https://goose-docs.ai/docs/tutorials/subrecipes-in-parallel>
- <https://hacker-news-nextjs.vercel.app/item/47460525>
- <https://kilo.ai/docs/automate/agent-manager>
- <https://kilo.ai/docs/code-with-ai/agents/context-mentions>
- <https://kilo.ai/docs/code-with-ai/agents/free-and-budget-models>
- <https://kilo.ai/docs/code-with-ai/features/checkpoints>
- <https://kilo.ai/docs/code-with-ai/platforms/vscode/whats-new>
- <https://kilo.ai/docs/customize/agent-permissions>
- <https://kilo.ai/docs/getting-started/faq/credits-and-billing>
- <https://kilo.ai/docs/getting-started/settings/notifications>
- <https://latent.space/wiki/aaif/>
- <https://linuxfoundation.org/press/linux-foundation-announces-the-formation-of-the-agentic-ai-foundation>
- <https://nextfuture.io.vn/blog/aider-chay-lenh-shell-khong-can-xac-nhan-khi-stdin-dong>
- <https://opencode.ai/changelog>
- <https://opencode.ai/docs/agents/>
- <https://opencode.ai/docs/cli/keybinds/>
- <https://opencode.ai/docs/cli/tui/>
- <https://opencode.ai/docs/permissions/>
- <https://opencode.ai/v1/docs/tui/>
- <https://opencode.ai/v2/docs/cli/tui/>
- <https://pypi.org/project/aider-ce/0.93.2.dev0/>
- <https://roocodeinc.github.io/Roo-Code/>
- <https://roocodeinc.github.io/Roo-Code/basic-usage/context-mentions>
- <https://roocodeinc.github.io/Roo-Code/basic-usage/the-chat-interface>
- <https://roocodeinc.github.io/Roo-Code/basic-usage/using-modes>
- <https://roocodeinc.github.io/Roo-Code/features/auto-approving-actions>
- <https://roocodeinc.github.io/Roo-Code/features/boomerang-tasks>
- <https://roocodeinc.github.io/Roo-Code/features/checkpoints>
- <https://rywalker.com/research/aider>
- <https://thenewstack.io/opencode-2-shared-service/>
- <https://www.morphllm.com/roo-code>
- <https://www.producthunt.com/p/kilocode/kilo-code-v7-for-vs-code>
- <https://www.testingcatalog.com/cline-debuts-kanban-for-local-parallel-cli-coding-agents/>

### GitHub issues and discussions (various projects)

- <https://github.com/Exafunction/codeium/issues/236>
- <https://github.com/RooCodeInc/Roo-Code/issues/3186>
- <https://github.com/RooCodeInc/Roo-Code/issues/7922>
- <https://github.com/adobe/clawdea>
- <https://github.com/anomalyco/opencode/issues/13015>
- <https://github.com/anomalyco/opencode/issues/32391>
- <https://github.com/anomalyco/opencode/pull/15858>
- <https://github.com/anthropics/claude-code/issues/11002>
- <https://github.com/anthropics/claude-code/issues/13120>
- <https://github.com/anthropics/claude-code/issues/26211>
- <https://github.com/anthropics/claude-code/issues/36850>
- <https://github.com/cline/kanban>
- <https://github.com/continuedev/continue>
- <https://github.com/continuedev/continue/issues/12326>
- <https://github.com/microsoft/vscode/issues/211165>
- <https://github.com/microsoft/vscode/issues/252030>
- <https://github.com/microsoft/vscode/issues/259935>
- <https://github.com/microsoft/vscode/wiki/Accessibility-Guidelines>
- <https://github.com/openai/codex/pull/20564>
- <https://github.com/orgs/community/discussions/161595>
- <https://github.com/orgs/community/discussions/176936>
- <https://github.com/orgs/community/discussions/192198>
- <https://github.com/zed-industries/zed/discussions/42381>
- <https://github.com/zed-industries/zed/discussions/52293>
- <https://github.com/zed-industries/zed/discussions/58338>
- <https://github.com/zed-industries/zed/issues/30784>
- <https://github.com/zed-industries/zed/issues/37463>
- <https://raw.githubusercontent.com/sst/opencode/dev/CHANGELOG.md>

### Community, press and research (cross-tool)

- <https://alternativeto.net/news/2026/10/opencode-2-0-officially-launches-with-background-agents-code-mode-and-a-rebuilt-api/>
- <https://alternativeto.net/news/2026/8/cursor-joins-spacex-as-part-of-spacexai-to-enhance-grok-platform/>
- <https://arxiv.org/abs/2506.13270v1>
- <https://arxiv.org/abs/2506.13270v2>
- <https://codelabs.developers.google.com/getting-started-google-antigravity?hl=en>
- <https://dev.to/creeta/windsurf-is-devin-desktop-now-cascade-has-27-days-left-34kj>
- <https://dev.to/kilocode/completely-rebuilt-the-kilo-code-extension-for-vs-code-join-the-beta-test-11g7>
- <https://dev.to/onepizzateam/cursor-3-shipped-parallel-agents-and-the-community-cant-agree-on-whether-thats-good-1p3n>
- <https://dev.to/recca0120/jetbrains-air-an-agentic-ide-that-runs-multiple-ai-agents-in-parallel-jo5>
- <https://devclass.com/2024/03/11/jetbrains-bows-to-user-pressure-and-unbundles-ai-assistant-in-new-intellij-idea-beta/>
- <https://devclass.com/2025/04/30/jetbrains-defends-removal-of-negative-reviews-for-unpopular-ai-assistant>
- <https://hn.svelte.dev/item/45679709>
- <https://news.ycombinator.com/item?id=43312211>
- <https://news.ycombinator.com/item?id=43912844>
- <https://news.ycombinator.com/item?id=43915023>
- <https://news.ycombinator.com/item?id=44482504>
- <https://news.ycombinator.com/item?id=45116688>
- <https://news.ycombinator.com/item?id=47495089>
- <https://news.ycombinator.com/item?id=47866750>
- <https://slashdot.org/submission/17335679/jetbrains-ai-assistant-panned-in-jetbrains-marketplace>
- <https://thenewstack.io/jetbrains-air-agents-ide/>
- <https://www.gartner.com/reviews/market/ai-code-assistants/vendor/jetbrains/product/jetbrains-ai-assistant>

---

## 8. Open questions

Collected from the inputs; each needs the Project Owner or the spec author.

- **Classifier or "auto within sandbox" approvals:** offer them at all under rule 12? If yes, only
  as explicit opt-in per project with a visible verdict (COMMUNITY R1, claude-codex open questions).
- **Wider approval scopes** ("for this session", "always"): Project Owner decision; if allowed,
  opt-in with a visible, revocable list, never grantable over MCP (BP-07).
- **Notification default** for "needs input" while the IDE is not focused, and whether a
  non-visible session needing approval may raise an OS notification (BP-06, jetbrains open
  questions).
- **Review timing:** per-hunk review before apply vs apply-then-review, possibly per session
  (cursor-windsurf and others open questions).
- **Checkpoint storage:** own snapshots, Git, or the IDE's Local History (BP-09).
- **List in the tool window vs a larger manager view;** list with state grouping vs a board
  (others, cursor-windsurf open questions). Evidence favours a compact list plus an optional larger
  view.
- **"Done":** a status or an archive action (JetBrains Air archives).
- **Where cloud or remote sessions appear** if they come: same list with an environment column or a
  separate group.
- **ACP model selection:** whether newer protocol versions offer models through other fields
  [to verify] (CURRENT_STATE §4.3).
- **Reddit coverage:** a manual pass over the relevant subreddits, or is the current evidence
  enough for the spec?
- **IMP entries (rule 9):** the candidates listed in [PATTERNS.md](PATTERNS.md#imp-candidates-rule-9)
  must first be checked against the reference's behaviour, which this research did not observe.
