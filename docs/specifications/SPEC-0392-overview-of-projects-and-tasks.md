# SPEC-0392: Overview of all projects and tasks (M26.1, M26.2)

- **Version:** 4 · **Date:** 2026-12-29 (v4: where the choice is kept, behaviour 21, AK-18; v3: what a row may allow and when, behaviours 13 to 15, AK-17; v2: the key,
  behaviour 22)
- **Sources:** DOC (public documentation, read 2026-12-29, ideas in own words: herdr's concepts and "Connecting machines";
  T3 Code's "Working with threads", "Permission modes" and "Usage"; Cursor's "Agents Window"), GEN,
  [ADR-0023](../adr/0023-ferris-idea-as-agent-harness.md) (foreign text is data, the person approves),
  [ADR-0025](../adr/0025-network-security-for-remote-connections.md) (rights of paired devices), ADR-0007 (nothing is sent),
  [SPEC-0363](SPEC-0363-ai-chat-window.md) (sessions, states, approvals), [SPEC-0351](SPEC-0351-project-cockpit.md)
  (portfolio, costs), [SPEC-0344](SPEC-0344-session-history.md) (cost and check events), [SPEC-0365](SPEC-0365-agent-session-worktree.md)
  (own working copies), [SPEC-0381](SPEC-0381-agent-merge-queue.md) (recorded checks), [SPEC-0364](SPEC-0364-several-workspaces-per-process.md)
  and [SPEC-0324](SPEC-0324-remote-control.md) (devices), [SPEC-0278](SPEC-0278-project-trust-and-safe-mode.md) (trust),
  [SPEC-0094](SPEC-0094-open-and-recent-projects.md) (project windows). No observation of the reference.
- **Feature matrix rows:** M26.1, M26.2 (no reference counterpart)

## Purpose

A person has agents at work in several projects, perhaps on several computers. One place answers: what waits for me, what
runs, what is finished and not looked at, what did it change, was it checked, what did it cost. What waits can be answered
there, across projects, and going into one project stops nothing in another.

## What one would still open another tool for

| Question | herdr | T3 Code | Cursor | Ferris IDEA before this | This specification |
|---|---|---|---|---|---|
| State of all agents across projects | states roll up to the workspace | one list of threads | Agents Window over all workspaces | per project window only | behaviours 1 to 12 |
| "Finished, not looked at" as a state | yes | not checked | not checked | only a dot in the switcher | behaviour 6 |
| Approve without changing the project | no (in the agent's terminal) | in the thread, also by phone | not checked | in the session's dock | behaviours 13 to 19 |
| Several computers in one list | yes, over SSH | yes ("environments") | own machine, SSH, cloud | no | model here, connection M26.3 |
| Agents go on without the window | yes | yes (server) | in the cloud | no | M26.3 |
| Changes and checks of each task in the list | no statement found | in the thread | in the diff view | in several places | behaviours 8, 9 |
| Commit to pull request from the task | no statement found | yes | yes | partly | M26.4 |
| Change the model, several models for one task | no statement found | yes | yes | partly | M26.5 |
| Settle, snooze, archive | no statement found | yes | not checked | no | M26.6 |

Ideas only. No code, name, logo, text or layout of these tools is used.

## Behaviour

### Data model

1. **Computer → project → task.** A computer is this one or a paired one, named by its host key fingerprint, with a link:
   live, or lost since a time (by this computer's clock) with a reason. A project is a computer and the canonical root
   there; it needs no window. A task is one agent session of that project (SPEC-0363 behaviour 6) with its working copy: the
   project folder or an own one with name, branch and folder. Chats without an agent are not tasks. [GEN]
2. **Which projects are listed:** those with an open window; those with a task that runs, waits, was interrupted or is
   finished and not looked at; those of the person's portfolio (SPEC-0351 behaviour 37). There is no list of its own, and
   no project file adds a project. [ADR-0031]
3. **Listing does nothing.** To list a project nothing of it is started and no program is run in its folder. The overview
   shows what the process already holds or what a paired computer answers. Only for a trusted project does it ask Git for
   the changes (behaviour 8). It gives no trust and asks no trust question. [SPEC-0278, rule 12]
4. **One source.** States come from the session registry in `core`, never from a view; the overview, the AI Chat window and
   MCP cannot differ. [GEN]
5. **Unknown is not zero.** A value that is not known is left out with its reason ("Safe mode: not read"). [SPEC-0351]

### State, numbers and what a task shows

6. **States by urgency:** Needs approval, Needs input, Sign-in needed, Error (these four *wait for the person*); No sign of
   life, Interrupted (ended with Ferris IDEA, M26.3), Finished, not looked at; Working, Ready, Done, Stopped. *Finished, not
   looked at* is a Ready or Done session with a finished turn the person has not seen; showing the session ends it, the
   list alone does not. An Error the person dismissed no longer waits. Each state has an icon and a word. [SPEC-0363
   behaviours 7, 12]
7. **A project** shows its most urgent state, how many tasks wait, run (No sign of life included) and are finished and not
   looked at, and its cost. Projects stand by most urgent state, then by name.
8. **Changes:** files, lines added and removed and commits of the task's own working copy since it was made. In the project
   folder, where the person's changes would mix in, it is the sum of the turns' recorded changes. Git runs as in SPEC-0365
   behaviour 3, in the background, at most once in 5 s for each task and only while the overview is visible.
9. **Checks:** the newest recorded run for the working copy (merge queue, else check gates of the session): Not run, Passed,
   Failed with the gate, each with its time; Out of date when the working copy changed since. What the agent says about
   tests is never shown as a check. The overview starts no check. [ADR-0023]
10. **Cost** since the session began, per currency; currencies are never added up. "≈" marks the agent's own estimate, "not
    billed" a plan, and turns of unknown cost are said. [SPEC-0351 behaviour 29]
11. **Last message:** the agent's newest message, one line; while it works, its present step. Agent words are masked, freed
    of control codes, drawn as plain text and marked as the agent's own. They bring nothing to press. [SPEC-0363]
12. **A lost computer:** its projects stand last with their last known state and its time, worded as past ("Was: working").
    They have no buttons and are not in the numbers for now. Requests can be read, not answered.

### "Waiting for you" with the answer in the row

13. **On top, across projects,** every task that waits, longest wait first, so a new one comes last and moves none. Grouping
    and filter never hide or shorten this list. A row names agent, project, computer, task and age.
    **v3:** a task has one row, for its oldest request; the next one comes after the answer, as the last row.
14. **A command** stands there as in the dock: the whole command and the whole folder, wrapped, never shortened, the
    computer if it is another one, and the warning lines of SPEC-0363 behaviour 26. Of a command longer than six lines the
    first three are shown and **Show All n Lines** stands in the place of Allow Once. [rule 12]
    **v3:**
    - every 80 characters count as a line, so one long line folds too;
    - only what stands there as it was sent can be allowed: with a masked secret, a control code or a character
      nobody sees (direction marks, joiners, unusual spaces) in command or folder the row has no Allow Once,
      says so and leads to the task;
    - "You refused a similar request in this turn" stands there as in the dock;
    - every text of these rows is protected (SPEC-0369 behaviour 33).
15. **Allow Once** in the row follows SPEC-0363 behaviours 26 to 30 unchanged: the person's act (`Effect::Trust`), the same
    keyboard setting, never Return, never a held key or one a program sent, no standing approval, no time-out, no answer
    for several rows at once. In addition:
    - it acts only while the whole row, command, folder and buttons, is in view and uncovered. Otherwise nothing is allowed,
      the row is scrolled in and says so. A command taller than the view is allowed in the task only;
    - it ignores clicks for 700 ms after anything in the list moved, appeared, was opened or scrolled by the program.
      **v3:** also after the person scrolled, the window came to the front, or something that lay over the button
      went; and the press must begin after that time, not only end. The keyboard's second (SPEC-0363 behaviour 30)
      begins again with each of these.
16. **Only what was shown.** The answer carries computer, project, session, request number and the mark of the shown request
    (SPEC-0324 behaviour 9c, over its content and the time it was asked). If the request that waits now has another mark,
    nothing is answered and the row says "This request has gone".
17. **Edits, questions, sign-ins, errors** are not answered in the row: Review the Change, Answer in the Task, Sign In in the
    Task and Open Task lead to the session's dock. Every request can be refused in the row, by click or key.
18. **After an answer** the row stays in its place as one line ("You allowed once: …") while the pointer or the focus is in the
    list, so no button moves under the hand.
19. **A message never allows anything:** no agent text, notification, ticket, chat message or MCP call. A row of a paired
    computer is answered through `agent.answer` with that computer's rights for this one (`agents`; to allow also `edit` and
    `run`); without them it has no Allow Once and says why.

### Going there

20. **Go to Project / Open Project** brings the project's window to the front or opens one (SPEC-0094), with its trust question
    if it was never answered. **A task** opens its project's window with that session shown and the focus as after F2. No
    session, run or window of another project is stopped, paused or closed by it.
21. **Grouping:** by project (the default), state, computer or agent; the other three name the project in each row. The
    choice and folded groups are the person's and are kept. A row does not change its group while the pointer or the
    focus is in the list. **Filter** by words of task, agent, project, computer and state.
    **v4:** the choice stands in `overview.json` of the settings folder, without any word of an agent. Projects without a
    task stay below the other groups. Every word of the filter has to be in a row, in any case; while it is set
    nothing is folded, and it ends with the tab.

### The view

22. **Where.** An editor tab "Overview", one in each window, opened by a button of that name with the number that waits, left of
    the project's name in the header, by Find Action, the View menu and Ctrl+Shift+Y, on macOS ⌥⌘9
    (SPEC-0028 behaviour 21). The same button and key lead back. The Welcome window has it too.
23. **Mouse alone and keyboard alone** open, use and leave it. *Waiting for you* and the groups are one Tab stop each, arrows go
    through both, Tab goes on to the buttons of the row; Return on a row opens the task, on a project the project; ←/→ fold.
    Return on a row never answers a request.
24. **For screen readers** a row is one name: state, task, agent, project, age, changes, checks, cost. A new wait is announced
    once, politely; ages and steps are not.
25. **Sizes:** from 1100x760, dark and light, nothing is cut that is needed to decide; paths and last messages shorten first,
    whole in the tooltip.

### Agents and devices

26. **MCP `projects_overview`** (reads): numbers, projects and tasks of this specification. By default only the server's own
    project. `scope: all` needs the right `portfolio` and then gives other projects by folder name with numbers only: no
    paths, titles, messages, commands or folders. It answers no request.
27. **A paired device** sees only projects granted to it, and their tasks only with `agents`; a task that another device
    started shows its state only (SPEC-0324 behaviour 9b). Without `agents` the answer says that tasks are not shown and
    gives no count. Nothing says that a project exists which the device may not open. [SPEC-0364 behaviours 6, 8]
28. **Speed:** 50 projects with 200 tasks are put together in under 10 ms from sources in memory; nothing is read from disk
    or a network on the UI thread.

## Acceptance criteria

- **AK-1** Given sessions in every state, then each task has the state of behaviour 6 and the project the most urgent one; a
  finished turn not seen is *Finished, not looked at*, and *Ready* after it was shown; a dismissed Error does not wait.
- **AK-2** Given open, portfolio and window-less projects with and without tasks, then exactly those of behaviour 2 are
  listed, each once, also when a folder is named by two paths.
- **AK-3** Given an untrusted project whose Git configuration, hooks and build files would each write a file, when it is listed
  and refreshed, then no such file exists, no program ran there, and its changes read "Safe mode: not read".
- **AK-4** Given a working copy with changes and commits, then the numbers are Git's; without one they are the turns' sums and
  a change of the person's is not among them.
- **AK-5** Given recorded runs, then Passed, Failed with its gate, Out of date after a further change, and Not run are told
  apart; a message "all tests pass" leaves Not run.
- **AK-6** Given costs in two currencies, estimates, unbilled and unknown turns, then no sum mixes currencies and each is named.
- **AK-7** Given a lost computer, then its rows carry the time, count in no number for now, stand last and have no action.
- **AK-8** Given a request replaced by another with the same number, also after a restart, when the old row is answered, then
  nothing is answered.
- **AK-9** (window) Given a waiting command, then a scripted click, Return, a held key, a click within 700 ms and a click with part
  of the row out of view allow nothing; a click with all of it in view allows exactly this request once.
- **AK-10** (window) Given a command of more than six lines, then there is no Allow Once before all of it is shown.
- **AK-11** (window) Given "Space twice", then the keyboard alone allows; with "Pointer only" it does not and says so.
- **AK-12** (window) Given agents at work in two projects, when the person goes to one of them and back, then the other's session
  still runs and has lost no output.
- **AK-13** (window) Every step is done once by mouse alone and once by keyboard alone, at 1100x760 and 1440x900, dark and light.
- **AK-14** Given an MCP client without `portfolio`, then `scope: all` is refused; with it, no path, title, message or command of
  another project is in the answer.
- **AK-15** Given a device with `view` only, with `agents`, and one that did not start the task, then each gets what behaviour 27 says.
- **AK-17 (v3)** Given a command with a hidden character or a masked secret, then its row has no Allow Once and says why; the
  UI driver may press Don't Allow, never Allow Once.
- **AK-18 (v4, window)** Given a grouping by agent with a folded group, then the next tab shows it so again; given a filter, then
  only tasks with all its words are listed and *Waiting for you* is unchanged; both by mouse alone and by keyboard alone.
- **AK-16** Given 50 projects with 200 tasks, then behaviour 28 holds.

## Out of scope

- Agents that outlive the window, the connection to paired computers and storing the last known state: M26.3 (SPEC-0393).
- Diff, terminal and preview beside the agent, commit to pull request: M26.4. Several models: M26.5. Settle, snooze, archive
  and requests on the phone: M26.6. Starting a task from the overview comes with M26.4.

## Notes for the implementation

- The model is pure code in `crates/core` (`overview.rs`): sources and time come in, rows go out. The view comes after it.
- What exists: `ai_sessions` (states, unseen, sentences), `agent_host` (requests, last output), `agent_worktree`
  (`changes_since`, which refuses untrusted folders), `agent_worktree::queue` (recorded tests), `session_history` (costs, gates),
  `cockpit_settings` (portfolio), `project_windows` in `crates/workbench`. The mark of a request is made in `crates/mcp`
  (`agent_host/device.rs`) and moves to `core`, so that window and devices use one.
- The check of a run against the present working copy compares commit and changed files, not times.

## Known deviations from the reference

None: the reference was not observed for this. **Deviation from SPEC-0363 behaviour 61:** rows of the agent inbox carry no
Allow; the owner asked for the approval in the row of the overview (ROADMAP M26.2). Behaviours 14 to 18 keep its
protection. The inbox itself is unchanged.
