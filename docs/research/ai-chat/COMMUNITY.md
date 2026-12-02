# Community feedback on AI chat and agent UIs in editors

**Status:** research note, AI Chat redesign (tabs Chat, Agents) · **Accessed:** 2026-12-01 for every source
**Source type:** `DOC` (public forums, public issue trackers, public blog posts, Hacker News). No content
behind a login, no product inspected. Facts are restated in our own words; quotes are at most one
short sentence and only for community sentiment, always with the link.

## Method and limits

- Searched public forums (Cursor community forum, OpenAI developer community, JetBrains support
  community, Apple developer forums), Hacker News threads, GitHub issues of open-source agents and
  editors, vendor changelogs and engineering posts.
- **Reddit could not be read:** the research tooling is blocked from reddit.com, so r/cursor,
  r/ChatGPTCoding, r/ClaudeAI, r/Jetbrains, r/ZedEditor and r/vscode are covered only where a public
  article quotes them (marked). This is the largest gap of this note; a manual pass over those
  subreddits would strengthen the frequency estimates.
- **YouTrack:** only two `LLM-*` tickets surfaced via a support-forum reply; their contents were not
  opened (marked unverified). JetBrains support-community threads returned HTTP 403 to the fetcher.
- **Frequency estimate** is qualitative: *High* = many independent threads across several tools and
  vendors; *Medium* = repeated threads for one or two tools; *Low* = few reports but high severity.
- Sources marked *(search snippet)* were seen only as a search-result summary, not opened; treat them
  as unverified. `claudeissues.com` pages are third-party mirrors of `anthropics/claude-code` issues;
  their state may differ from GitHub.
- Tools change fast. Items older than about six months are flagged *(may be outdated)*.

## Summary table

| # | Theme | Frequency | Tools seen | Mood |
|---|---|---|---|---|
| T1 | Approval spam vs. YOLO, and agents acting beyond scope | High | Cursor, Claude Code, Codex | hate |
| T2 | Unclear run state: "is it still working?", hangs, invisible prompts | High | Cursor, Copilot, Windsurf, JetBrains | hate |
| T3 | Diff review, keep/undo and checkpoints | High | Copilot/VS Code, Codex, Zed, Cursor, Windsurf, Aider, Cline | mixed (strong praise when it works) |
| T4 | Losing context: compaction, long sessions, new-chat resets | High | Claude Code, Cursor | hate |
| T5 | Performance of long transcripts and input lag | Medium–High | Cursor, Zed (praise), JetBrains AI | hate / praise for native speed |
| T6 | Model picker overload and cost or credit anxiety | Medium–High | Cursor, JetBrains AI/Junie | hate |
| T7 | Generic, unactionable error messages | Medium | Cursor, Windsurf | hate |
| T8 | Sign-in, subscription and plugin lifecycle confusion | Medium | Copilot for JetBrains, Xcode, JetBrains AI | hate |
| T9 | Forced layout changes, clutter, two UIs for one job | Medium | Zed, JetBrains (Junie vs. AI Chat), Cursor | mixed |
| T10 | Multi-agent overview and parallel sessions | Medium, rising | Cursor 2/3, Zed, Copilot, Claude Code | mixed: wanted, but review burden |
| T11 | Notifications when an agent needs input or is done | Medium | Claude Code, Codex, Cursor CLI | want |
| T12 | Keyboard shortcuts hijacked or not rebindable | Low–Medium | Cursor | hate |
| T13 | Accessibility of the agent transcript | Low (but blocking) | Cursor, Copilot for JetBrains | hate |

---

## T1 Approval spam vs. YOLO, and agents acting beyond scope (High)

**What users hate.** Asking for approval on every edit or every harmless command breaks flow; users then
either rubber-stamp or turn approvals off entirely. Allowlists that are ignored make it worse. The
opposite failure is just as disliked: an agent that silently widens its scope (edits outside the
repo, unrequested refactors) and leaves the user to audit it afterwards.

**What users praise.** A single approval of a plan instead of each step; allowlists that stick;
sandboxes that remove the need to ask; a classifier-style "auto" mode.

- After an update, Cursor's agent mode asked users to accept or skip every single edit; a long
  thread followed (Dec 2025). https://forum.cursor.com/t/agent-mode-keeps-asking-approval-for-changes/145341
- Users report commands blocked although they are on the allowlist, and benign commands needing
  approval. https://forum.cursor.com/t/cursor-arbitrarily-blocking-commands-and-not-allowing-them-to-be-added-to-allowlist/146678
  *(search snippet)*
- Anthropic states that approve-by-default leads to approval fatigue and that users accept 93 % of
  manual prompts anyway; its auto mode escalates to the human after repeated classifier denials
  (Mar 2026). https://www.anthropic.com/research/claude-code-auto-mode — a launch post gives 97 %;
  the figures differ between Anthropic pages. https://claude.com/blog/auto-mode *(search snippet)*
- Counter-sentiment on autonomy without consent: "Autonomous agents that silently make decisions do not
  save time." (Cursor forum, Aug 2026)
  https://forum.cursor.com/t/autonomous-agents-that-just-handle-it-create-more-work-not-less/170016
- Practitioner view that permission fatigue is itself a security risk:
  https://spin.atomicobject.com/permission-fatigue-claude-code/

## T2 Unclear run state: "is it still working?" (High)

**What users hate.** Spinners labelled "Generating…" or "Planning next moves…" that never end, with
no elapsed time, no last action, and no way to tell a slow model from a dead connection. Worst case:
the agent waits for an approval whose buttons never render, so the session silently blocks.

- Many Cursor threads about agents stuck on "Generating" for minutes to hours, with no feedback;
  staff call it a known issue in 2026 threads.
  https://forum.cursor.com/t/constantly-stuck-in-planning-next-moves-or-generating/149407 ,
  https://forum.cursor.com/t/agent-stuck-in-planning-generating/151355/3
- Chat shows it is waiting for approval but "the approval buttons Run, Skip, Allowlist sometimes don't
  render" (Cursor, Mar 2026).
  https://forum.cursor.com/t/cannot-see-or-approve-agent-requested-commands-requiring-approval/156169
- JetBrains Rider users report the agent stuck "thinking" after plugin updates, plus freezes
  *(search snippet)*. https://rider-support.jetbrains.com/hc/en-us/community/posts/35377011183762/comments/35417759932946
- Copilot coding-agent docs concede sessions can look stuck for a while and time out after an hour.
  https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/troubleshoot-coding-agent

## T3 Diff review, keep/undo and checkpoints (High)

**What users praise.** Reviewing all agent edits in one place with per-hunk accept/reject; "follow the
agent" while it edits; checkpoints to roll back a whole step; Aider's commit-per-change as a reliable
undo.

**What users hate.** Agents that write directly to disk without a preview; undo that does not match
what the agent did (editor undo does not cover agent edits, or undoes the wrong thing); overlapping
keep/undo widgets; linear, hard-to-follow checkpoint history; buffers that go stale after an agent
edit.

- Codex VS Code extension: request for a diff preview and per-hunk accept/reject before applying;
  17 replies, vendor had no timeline (Feb–Sep 2026).
  https://community.openai.com/t/feature-request-diff-preview-granular-accept-reject-workflow-in-openai-codex-vs-code-extension/1375304
- VS Code (Jan 2026 issue digest): undo not working as expected, overlapping keep/undo widgets, and
  a request for one atomic undo per AI session (#290342).
  https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-january-25-2026-3324/
- Zed on HN: agent changes "can be individually reviewed and accepted or rejected" (praise); another
  user found undo/redo hard to follow mid-review and wanted a tree history (May 2025).
  https://news.ycombinator.com/item?id=43912844 *(may be outdated)*
- Aider commits after every change so undo is reliable; outside the editor, editor undo does not
  reverse it (HN, Mar 2025). https://news.ycombinator.com/item?id=43312211
- Windsurf changelog fixes for "Reject All", repeated accept/reject, and lingering accept/reject
  buttons, showing these paths break in practice. https://windsurf.com/changelog/jetbrains
  *(search snippet)*
- Cline documents checkpoints and a read-only plan mode before acting as headline features.
  https://docs.cline.bot/core-workflows/plan-and-act

## T4 Losing context: compaction, long sessions, resets (High)

**What users hate.** Automatic summarisation ("compaction") that fires mid-task without warning and
drops instructions or the current plan; the standard workaround for a hung or slow chat is "start a
new chat", which throws away context.

- Many Claude Code issues report context loss after auto-compact: forgotten instructions, repeated
  actions, hallucinated progress; one asks never to compact without explicit consent.
  https://claudeissues.com/issue/10948-auto-compact-triggers-mid-task-causing-context-loss-and-hallucinations ,
  https://claudeissues.com/issue/47145-autocompact-silently-destroys-active-session-work-without-user-consent
  (mirrors)
- Cursor: starting a new chat fixed a hang but lost the earlier context.
  https://forum.cursor.com/t/issues-since-last-update-1-1-4/107151 *(search snippet)*
- Copilot for JetBrains added a context-window usage indicator in the chat panel (Mar 2026), a sign
  vendors respond with visibility. https://github.blog/changelog/2026-03-11-major-agentic-capabilities-improvements-in-github-copilot-for-jetbrains-ides/
  *(search snippet)*

## T5 Performance of long transcripts and input lag (Medium–High)

**What users hate.** The whole IDE slows down as a transcript grows; typing in the chat input lags
while the agent streams.

**What users praise.** Native, GPU-rendered panels (Zed) that stay fast.

- Whole Cursor IDE stutters once a chat reaches a few hundred messages; closing the chat pane
  restores speed (Aug 2025). https://forum.cursor.com/t/entire-cursor-ide-slows-down-when-chat-transcript-gets-long/126225
- Laggy typing in Cursor's agents window, even in a fresh chat (2026).
  https://forum.cursor.com/t/laggy-typing-in-agents-window/161639
- Chat box lags or blocks typing while the agent works.
  https://forum.cursor.com/t/the-chat-box-is-either-lagging-or-blocking-the-typing-when-cursor-is-doing-stuff/126852
- Zed praised as an agent UI not "heavy, buggy, and built on electron" (HN, 2026).
  https://news.ycombinator.com/item?id=47866750
- JetBrains AI Assistant reviewers describe latency and slowness; the plugin averaged 2.3/5 in
  Apr 2025. https://devclass.com/2025/04/30/jetbrains-defends-removal-of-negative-reviews-for-unpopular-ai-assistant
  *(may be outdated)*

## T6 Model picker overload and cost or credit anxiety (Medium–High)

**What users hate.** Long, unsorted model lists; extra clicks for frequently used models; an "Auto"
choice that hides which model ran; credit consumption that is not visible before the run.

- A solo developer describes growing "mental overhead around model selection and usage limits"
  (Cursor, Feb 2026). https://forum.cursor.com/t/model-selection-usage-limits-are-becoming-stressful/151100
- New Cursor picker needs two clicks for "other models"; requests to sort the list.
  https://forum.cursor.com/t/model-picker-switching-to-models-under-other-models-requires-two-clicks-regression/166918 ,
  https://forum.cursor.com/t/model-list-is-unsorted/167758 *(search snippet)*
- Users ask why "Auto" does not reveal the chosen model.
  https://forum.cursor.com/t/why-does-cursor-still-have-an-auto-model/161841 *(search snippet)*
- JetBrains users report non-transparent Junie credit use.
  https://intellij-support.jetbrains.com/hc/en-us/community/posts/26179850596882/comments/26251610729490
  *(search snippet)*

## T7 Generic, unactionable error messages (Medium)

**What users hate.** One message ("Connection failed… check your VPN") for many different causes,
including server-side ones; "Try again" and "Resume" that do nothing; request IDs hidden in a menu.

- Cursor: the same connection-failed message covers keepalive timeouts, serialization errors and
  HTTP 502; staff note it is sometimes not a network problem at all.
  https://forum.cursor.com/t/incessant-connection-failed-if-the-problem-persists-please-check-your-internet-connection-or-vpn/143736 ,
  https://forum.cursor.com/t/connection-error-connection-failed-please-try-again-or-contact-support-if-the-issue-persists/162561
  *(search snippet)*
- Windsurf: "Cascade has encountered an internal error in this step" with refresh or new chat as the
  only advice; users request credit refunds for failed requests.
  https://feedback.windsurf.com/feature-requests/p/credit-refunds-for-failed-requests *(search snippet)*

## T8 Sign-in, subscription and plugin lifecycle confusion (Medium)

**What users hate.** Device-code logins that hang; a paid subscription the IDE does not recognise;
sign-in options that disappear after an update; AI plugins that reinstall themselves.

- Copilot for IntelliJ stuck at "Retrieving GitHub Device Code" after a plugin update.
  https://intellij-support.jetbrains.com/hc/zh-cn/community/posts/28905779477394/comments/28913403752210
  *(search snippet)*
- Copilot Pro active but the IDE plugin does not see it.
  https://intellij-support.jetbrains.com/hc/en-us/community/posts/26936361260562/comments/27127732429586
  *(search snippet)*
- Xcode 26.4: account sign-in for the Codex agent gone, only API key left; an account row spinning
  forever on a later beta. https://developer.apple.com/forums/thread/819972?page=2 *(search snippet)*
- JetBrains AI Assistant reported to reinstall itself without permission (Apr 2025, Reddit quoted
  by DevClass). https://devclass.com/2025/04/30/jetbrains-defends-removal-of-negative-reviews-for-unpopular-ai-assistant
  *(may be outdated)*

## T9 Forced layout changes, clutter, two UIs for one job (Medium)

**What users hate.** A new default layout that pushes code and file tree aside; panels that vanish;
two separate surfaces (assistant chat vs. agent) for related work; lost space efficiency.

- Zed's parallel-agents layout: "The new default layout is exactly backwards of what I want."; a file
  tree that disappeared; others note it is easy to change but unintuitive (HN, 2026).
  https://news.ycombinator.com/item?id=47866750
- Zed's 2025 agent panel: some hated losing the editable transcript and slash commands, others
  welcomed it. https://news.ycombinator.com/item?id=43915023 *(may be outdated)*
- JetBrains merged Junie into AI Chat (Dec 2025), explaining it as a response to users finding two
  separate interfaces confusing, and plans to retire the standalone Junie UI.
  https://blog.jetbrains.com/ai/2025/12/junie-now-integrated-into-the-ai-chat/ *(search snippet;
  page returned 403 to the fetcher)*
- JetBrains help (2026.2) says the AI Chat tool window now opens with an agent selected by default.
  https://www.jetbrains.com/help/ai-assistant/2026.2/chat-mode.html *(search snippet)*

## T10 Multi-agent overview and parallel sessions (Medium, rising)

**What users praise.** Quick switching between threads; a sidebar of agents and plans; isolated
worktrees per agent.

**What users hate.** Review burden multiplied by the number of agents; no single source of truth;
opaque cloud-agent cost; no way to jump from an agent to the code it is editing.

- Zed thread: the value is being "able to easily jump between threads"; but also no jump from the agent
  to the code it edits (HN, 2026). https://news.ycombinator.com/item?id=47866750
- Cursor 2.0 added an agents sidebar and parallel agents in worktrees (Oct 2025).
  https://cursor.com/en-US/changelog/2-0
- Cursor 3 agents window: HN users split between parallel fleets and wanting the developer to drive;
  reports of very high cloud-agent spend (secondary source, Apr 2026).
  https://dev.to/onepizzateam/cursor-3-shipped-parallel-agents-and-the-community-cant-agree-on-whether-thats-good-1p3n
- VS Code request for several named, concurrent Copilot chat tabs, each with its own context; closed
  by a bot for too few votes (Aug–Oct 2025). https://github.com/microsoft/vscode/issues/259935
- VS Code Jan 2026 digest lists confusing session filters and jumpy session-view transitions.
  https://buttondown.com/weekly-project-news/archive/weekly-github-report-for-vscode-january-25-2026-3324/

## T11 Notifications when an agent needs input or is done (Medium)

**What users want.** A signal when the agent is blocked on them, distinct from "finished"; no noise
while they are typing or when nothing waits on them.

- Claude Code issue for a terminal bell when waiting for tool approval (9 👍); closed by pointing to a
  built-in notification setting; follow-ups ask for focus-aware and mode-aware behaviour (Mar–Oct 2026).
  https://github.com/anthropics/claude-code/issues/36850
- Request for distinct sounds for "needs input" vs. "done".
  https://claudeissues.com/issue/73384-feature-request-built-in-distinct-notification-sounds-for-needs-input-vs-done
  (mirror)
- Codex users ask for notifications when a task is done.
  https://community.openai.com/t/feature-request-notifications-when-codex-is-done-with-a-task/1269665
  *(search snippet)*
- Cursor CLI users ask for OS notifications on par with Claude Code.
  https://forum.cursor.com/t/os-notifications-for-cli-claude-code-parity/155106 *(search snippet)*

## T12 Keyboard shortcuts hijacked or not rebindable (Low–Medium)

- Cursor's Cmd+K and Cmd+L collide with terminal clear and VS Code chords; users ask it to stop
  "hijacking" bindings. https://forum.cursor.com/t/please-stop-hijacking-my-keybindings/155179 ,
  https://forum.cursor.com/t/shortcut-conflict-for-cmd-k-terminal-clear-and-ai-window/22693
  *(search snippet; partly may be outdated)*
- The chat panel ignores user keybindings. https://forum.cursor.com/t/vscode-chat-panel-ignores-key-bindings/148134/2
  *(search snippet)*
- Cmd+N for "new chat" conflicts with "new file"; in VS Code Ctrl+N once triggered the pending-edit
  undo. https://forum.cursor.com/t/cursor-new-chat-shortcut-cmd-n-conflict/96092 ,
  https://learn.microsoft.com/en-ca/answers/questions/5768240/ctrl-n-undo-behavior-destroys-in-progress-copilot
  *(search snippet)*

## T13 Accessibility of the agent transcript (Low frequency, blocking)

- A blind NVDA/JAWS user cannot read AI suggestions in Cursor; a 2026 reply says the agent dialogue
  is "completely opaque" to screen readers; a team declined Cursor for this reason.
  https://forum.cursor.com/t/accessibility-issues-with-screen-readers-in-cursor-can-they-be-improved/56823
- GitHub's conformance report for Copilot in IntelliJ lists unannounced suggestions and a chat
  control not reachable by keyboard. https://accessibility.github.com/conformance/copilot-intellij
  *(search snippet)*
- Study of 16 blind and low-vision programmers (Copilot, Cursor): helpful overall, but switching
  between editor, chat and terminal breaks concentration. https://arxiv.org/abs/2506.13270v2

---

## What users consistently praise (cross-theme)

1. **One review surface** for everything the agent changed, with per-hunk accept/reject (Zed, VS Code,
   Cursor) — T3.
2. **Reliable rollback**: checkpoints (Cline), commit-per-change (Aider) — T3.
3. **Plan first, act second**: a read-only plan the user approves once (Cline plan/act, Cursor plan
   mode as workaround for approval spam) — T1.
4. **Speed**: native rendering that stays fast with long transcripts (Zed) — T5.
5. **Visibility**: context-usage indicators, thinking panels, request IDs (Copilot for JetBrains) — T4, T7.
6. **Easy thread switching** and a sidebar of sessions — T10.

## Implications

Each theme maps to a design rule for the Ferris IDEA AI Chat tool window (tabs Chat, Agents). These
are inputs for the specification, not decisions; deviations from the reference IDE are to be recorded
as `IMP-nnnn` per project rule 9.

| Theme | Design rule |
|---|---|
| T1 Approvals | **R1 Graded permission, never all-or-nothing.** Per-session mode (ask / plan-then-act / auto within sandbox) visible in the composer. Approve a plan once; remember "always allow" per command pattern and show the allowlist in one click. Default stays the secure option (rule 12); widening scope beyond the plan (other paths, network, out-of-repo files) always asks. Prompts batch where safe instead of one dialog per edit. |
| T2 Run state | **R2 Truthful, specific status.** Every running session shows: state (thinking / running tool / waiting for you / failed / done), the current step in words, elapsed time and time since the last token. A stall beyond a threshold changes the label ("no response for 60 s") and offers Stop / Retry. A pending approval is never only inline: it is pinned at the bottom of the transcript, shown as a badge on the tab and in the Agents list, and reachable by keyboard. |
| T3 Diff review | **R3 Review before trust, undo that matches the step.** All edits of a turn are collected in one change set with per-file and per-hunk keep/undo, opened in the IDE's own diff viewer. One action undoes a whole turn or session atomically (checkpoint), independent of editor undo. Open editors refresh immediately on agent edits. Preview-before-apply is available as a setting. |
| T4 Context | **R4 Context is visible and never silently lost.** Show context usage as a meter in the composer. Summarisation/compaction is announced before it happens, shows what was kept, and can be deferred. "New chat" offers to carry over a summary. Restarting after an error resumes the same session rather than forcing a fresh one. |
| T5 Performance | **R5 Transcript cost independent of length.** Virtualised transcript rendering, streaming that never blocks the input field, a budget (e.g. input latency under one frame) checked by a test with a very long synthetic session. |
| T6 Model picker | **R6 Short, honest model picker.** Pinned favourites first, the rest searchable by keyboard; the model that actually ran is shown on each answer, including when "auto" chose it; expected and spent cost or quota shown before and after a run where the provider exposes it. |
| T7 Errors | **R7 Errors say what, why and what next.** Distinguish network, authentication, quota, provider outage and tool failure; show the provider's code and a copyable request ID inline; offer the one action that fixes it (sign in, switch model, retry with backoff). No generic "check your VPN". |
| T8 Sign-in | **R8 One place for accounts and providers.** Signed-in state and plan are visible in the tool window header; sign-in failures name the step that failed; API-key and account sign-in are both supported; nothing installs or enables itself (no telemetry, rule 8). |
| T9 Layout | **R9 Respect the user's layout.** The tool window never rearranges editor, file tree or other tool windows by itself; new layouts are opt-in. Chat and agent sessions live in one tool window (tabs Chat, Agents) with one composer, not two products. Density is configurable. |
| T10 Multi-agent | **R10 Agents tab as an inbox, not a wall of streams.** One row per session: title, state (R2), changed-file count, needs-you badge, cost; sortable by "needs me first". Each row jumps to its transcript, its change set (R3) and the code it is editing. Parallel agents run in isolated worktrees; their diffs are reviewed one session at a time. |
| T11 Notifications | **R11 Notify on "needs you", quietly on "done".** Distinct signals for blocked-on-user vs. finished; only when the IDE or the session is not focused; no signal in modes where nothing can block; configurable per kind; exposed via MCP (rule 8, ADR-0008). |
| T12 Keyboard | **R12 Every action has a rebindable shortcut, none steals an existing one.** Use the IDE keymap system; check new defaults against the existing keymap; full keyboard path for send, stop, approve, deny, keep, undo and switching sessions. |
| T13 Accessibility | **R13 Transcript is an accessible document.** Messages, tool calls and approvals have roles and labels; new output is announced politely without flooding; approvals and diffs are operable by keyboard and screen reader; tested with VoiceOver on macOS (see memory note on VoiceOver tests). |

### Open questions for the status file

- Reddit coverage is missing (tooling blocked); should a person do a manual pass over the listed
  subreddits, or is this note sufficient for the spec?
- Should R1's "auto within sandbox" mode be offered at all, given rule 12 (security first)? This
  needs the Project Owner's decision.
