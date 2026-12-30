# SPEC-0393: Agents outlive the window, and the last known state of paired computers (M26.3)

- **Version:** 1.1 · **Date:** 2026-12-29 (v1.1: what cannot be found on macOS is said, behaviour 11, AK-4; before v1.1 the
  specification promised to name every program that withdrew itself)
- **Sources:** GEN (own trial of 2026-12-29, section "What happens today"), STD (POSIX process groups and signals; Windows job
  objects), [ADR-0014](../adr/0014-orchestration-principles.md) (the person's stop, limits),
  [ADR-0025](../adr/0025-network-security-for-remote-connections.md) (paired computers, no open port by itself), ADR-0007
  (nothing is sent), [SPEC-0392](SPEC-0392-overview-of-projects-and-tasks.md) (overview, states, answers), [SPEC-0348](SPEC-0348-acp-agent-host.md)
  (agent host), [SPEC-0357](SPEC-0357-agents-in-the-window.md) and [SPEC-0363](SPEC-0363-ai-chat-window.md) (agents, approvals,
  queue), [SPEC-0261](SPEC-0261-quitting.md), [SPEC-0262](SPEC-0262-state-survives-any-exit.md) (quitting, signals),
  [SPEC-0094](SPEC-0094-open-and-recent-projects.md), [SPEC-0355](SPEC-0355-welcome-window.md) (closing, Welcome window),
  [SPEC-0367](SPEC-0367-budgets-rate-limits-kill-switch.md) (limits, Stop All Agents), [SPEC-0321](SPEC-0321-every-host.md),
  [SPEC-0324](SPEC-0324-remote-control.md), [SPEC-0364](SPEC-0364-several-workspaces-per-process.md) (pairing, rights).
  No observation of the reference.
- **Feature matrix rows:** M26.3 (no reference counterpart)
- **Amends, when built:** SPEC-0357 behaviour 22 (closing ends the agents), SPEC-0261 behaviours 2, 13, 18 and 19, SPEC-0355
  behaviour 4 (closing the Welcome window quits), SPEC-0367 behaviour 10 (when running time is checked)

## Purpose

A person closes a project's window and its agents go on. It is always visible that they run, they can be stopped at once, and
nothing is allowed because nobody looks. A paired computer that cannot be reached is shown as it was last seen, with the time.

## What happens today

An agent is a child process of the program that started it: of the desktop program for its windows, of `ferris-idea serve` for a
paired computer. In it one agent host per project (`agent_host::shared`) holds the process; the host ends with its last holder.

| Case | What happens | Known from |
|---|---|---|
| The last holder of the host goes | The agent is killed, its waiting request is lost, no trace stays in the program | run |
| A window closes while an agent waits for approval | The question lists the agent as "ended when the window closes". In truth it **goes on unseen**: a settings observer still holds the host. The next change of any setting ends it | run (window test) |
| Something else holds the host (a device's tool call keeps it for the life of the program) | The agent goes on; its request still waits after 5 s and can then be answered | run; the device's hold: read |
| The last project window closes | The Welcome window comes. Closing that quits at once, without a question about agents | read |
| The program exits | Agents are not stopped, only their input ends. One that ends with its input is gone; one that does not **was still running 8 s later**, with no program to limit or stop it | run (process exit) |
| An agent is stopped | The agent ends, a program it had started **went on** | run |
| Queued messages, window closed | Not sent: the view sends them | read |
| The computer sleeps | Nothing handles it for agents: processes pause and go on after waking; no request has a time-out in the host | read, not tried |
| A paired computer is lost | The desktop shows no agents of paired computers at all. The list of paired computers has address, fingerprint and pairing date, no state and no time; an open remote project says "disconnected" or "reconnecting" | read |

"Run" means tried on macOS with a harmless test agent, "read" means taken from the code. The three faults in bold are repaired by behaviours 2, 11
and 14.

## Behaviour

### Who holds an agent

1. **The running program holds it, not the window.** A *keeper*, one in the process, holds the agent host and the session registry
   of every project in which an agent has not ended. A window only looks at them. No second program, background service, login
   item or port is made; the only process is the Ferris IDEA the person started. [rule 12]
2. **Nothing else holds one by accident.** Settings observers, tool servers and views refer to a host without keeping it. Whether an
   agent goes on is decided by the keeper alone, never by who happened to touch the project.
3. **What goes on:** agents hosted over ACP, headless and in a confined terminal (SPEC-0348). **Claude Code (Terminal)** goes on once
   the keeper holds its terminal session too (part 5 of "Parts"); until then the question of behaviour 5 names it under "Ends with the window".
   Answers of the plain chat, runs, tests, debug sessions and other terminals end with the window as before.
4. **Opening the project again** shows the same sessions with everything they said meanwhile, the same waiting requests and the queue.
   No agent is started again for it.

### Closing a window

5. **Asked, until the person decides otherwise.** Closing project windows in which agents work or wait for an answer asks "Agents are
   still working in <project>", names them, and offers **Keep Agents Running** (default), **Stop Agents and Close**, **Cancel** (Escape).
   Unsaved files and other running work are asked about first, in the question of SPEC-0261 behaviour 19, which then no longer
   lists agents that can go on. "Do this from now on" in the question, and the setting "When a window with working agents closes: Ask
   / Keep running / Stop", are the person's; no project file or agent sets them.
6. **An agent that only waits for its next message** is not asked about. It is kept with its session while the program runs.
7. **Queued messages** of a kept agent are still sent, each after the same checks as in the window. They are orders the person gave; the
   program adds none. A queue that waits or is paused stays so. For this the queue is sent by the keeper, no longer by the view.

### Seeing that agents run

8. **Never without a sign.** While an agent runs in a project without a window:
   - every other project window and the Welcome window show in the header, at the **Overview** button (SPEC-0392 behaviour 22), "2 agents
     without a window"; the overview lists them like all tasks;
   - after the last project window the Welcome window comes as before, with that button;
   - on **macOS** the Welcome window may be closed too. Ferris IDEA stays in the Dock with the number of running agents on its icon, or
     "!" when one waits for the person. A click on the icon opens the Welcome window with the overview. The Dock menu and the menu bar,
     which work without a window, have **Show Running Agents** and **Stop All Agents**;
   - on **Linux and Windows**, where a program without a window would leave no trace, the last window does not go: closing it asks the
     question of behaviour 12, and Keep Agents Running minimises it. It stays in the task bar as "Ferris IDEA, 2 agents running".
9. **Mouse alone and keyboard alone** both see, open and stop them. By mouse: Dock icon or task bar, overview, Stop. By keyboard: the
   system's program switcher, then the menu bar or the overview's key. Neither way needs Escape.
10. **Stopping.** One: Stop at the task. All: **Stop All Agents** (SPEC-0367), in the overview, the menu bar, the Dock menu and Find Action;
    it works with no window open, reaches kept agents within half a second and holds until the person chooses Resume Agents.
11. **Stopped means gone.** Stop, quitting and Stop All end the agent and what it started: on Unix its own process group and the
    processes still found below it, on Windows its job object. They are asked to end first and killed after 3 s. One that
    was found and could not be ended is named to the person with its process number.
    **(v1.1) Not found on macOS:** a program that left the agent's process group, once all its parents have ended before the agent is
    stopped. Nothing the system tells about it connects it with the agent any more, so it **goes on and is not named**. To find it, Ferris IDEA would have
    to read the environment of the person's other programs, which holds secrets, or watch all processes all the time; it does neither, and it ends
    no process on a guess. On Linux the sandbox ends such a program with the agent. On Windows no agent is hosted yet (SPEC-0347
    behaviour 6).

### Quitting

12. **Quitting ends the agents, so it asks.** With an agent that works or waits for an answer, also without any window, ⌘Q and the menu
    ask "2 agents are still working. Quitting stops them." with **Keep Agents Running** (default: the project windows close, the program
    stays as in behaviour 8), **Stop Agents and Quit**, **Cancel** (Escape). Return can thus lose no work and allow nothing. Unsaved
    files are asked about first; a file that could not be saved keeps its window open. There is no "do not ask again" here. Without a
    project window the question stands in the Welcome window, which is opened for it.
13. **`quit_ide` and `ferris-idea quit`** name kept agents under `running` like other work, with project and state. Their choices stay
    as they are; nothing pending is ended without the choice `discard` or `save_all`.
14. **Every way of ending ends the agents:** answer, command, signal, log-out, shut-down, and the deadline of SPEC-0261 behaviour 17. A signal
    or the system asks no question (SPEC-0262). Waiting requests are cancelled, never answered; all agents are stopped side by side
    within the deadline.
15. **After a crash** no agent works on unseen. For each agent process the program keeps an owner-only entry with process number, start time
    and program of the agent and of the Ferris IDEA that holds it (it extends the list of SPEC-0349 behaviour 3a). At the next start, agents whose
    Ferris IDEA has gone are ended, only if number, start time **and** program all match; otherwise only the entry is removed.
16. **Interrupted, never resumed by itself.** Agents ended by a quit, signal or crash stand in the overview as *Interrupted*, with **Resume**
    where the agent can load its session (SPEC-0348 behaviour 46). Starting Ferris IDEA starts none and sends no queued message. Kept for
    this: agent, project, working copy, start time and session id. No prompt, title, output or request.

### Approvals, rights and log

17. **Nobody looks, so it waits.** A request of a kept agent waits without limit. Closing a window, time, sleep, a lost connection or a new
    start never answers it with yes. It is answered by the person, in the overview or the session, or on a paired device with
    the rights for it (SPEC-0324 behaviour 9c), and only as it was shown (SPEC-0392 behaviour 16).
18. **Notice.** When a kept agent begins to wait, fails or finishes, the sign of behaviour 8 changes. Where system notifications are allowed,
    one says agent and project, never the command, and has no button that answers.
19. **Nothing more is allowed than with the window.** Rights, sandbox, project trust, hybrid mode, secret release and the agent log hold unchanged. A
    question that only a window can show (SPEC-0053 behaviour 8) is refused, as today, when there is none.
20. **Changes reach kept agents at once:** AI features switched off, a right taken away, a device revoked. What the window did for its project
    on such a change, the keeper does.
21. **Devices.** Closing a window ends its listener for devices (SPEC-0376) as today. Kept agents open none. A device that shall reach
    agents with no window open uses `ferris-idea serve --pair`, which the person starts.

### Limits and sleep

22. **Limits hold without a window.** Every cap of money, tokens, calls, files and running time counts on and stops as with a window. Running
    time is checked once a second by the keeper's clock, also for an agent that reports nothing; today only its reports cause the check.
23. **Sleep.** Agents do not keep the computer awake. They pause with it and go on after it wakes; time asleep is not running time. A request
    waits through it. While agents work with no window, the system is only asked not to slow the program down (macOS App Nap).

### Paired computers

24. **Asked only on the person's wish.** "Show its agents here" at a paired computer, off by default, lets the overview ask it. The connection goes
    out from here, over the paired and encrypted channel, with the rights that computer gave this one; nothing listens here. It is asked
    while the overview is visible, every 5 s at most; otherwise it is not contacted.
25. **Live or last known.** A computer is *live* only while its last complete answer is at most 15 s old. Otherwise it is *lost*, with the time of
    that answer by this computer's clock and the reason: "Not reached since 14:32 (12 min ago)", with the date from the next day on; "Not asked
    since …" when only the overview was closed. After sleep
    and after a start every computer is lost until it has answered.
26. **Never shown as current.** A lost computer's rows are SPEC-0392 behaviour 12: past wording, last, no buttons, not in the numbers for now. No row
    changes its state by time. An order given at the moment of the loss is not repeated; it reads "Unclear" until the computer says what
    became of it (SPEC-0324 behaviour 9d).
27. **Back again:** the new answer replaces the whole state; nothing is merged. A task no longer in it is gone.
28. **On disk** is kept, for each computer, one owner-only file (0600 in a folder 0700; on Windows for the user only) in the settings folder, named
    by the host key fingerprint: time of the answer, and per project its folder name and per task agent, state, since when, and cost. **Not** kept: full
    paths, titles, messages, prompts, commands, requests, branch and file names. Those stay in memory and read "not kept on this computer" after a new start.
    At most 100 projects, 500 tasks and 256 KiB; older than 30 days it is deleted.
29. **It goes with the pairing.** Forgetting a computer deletes its file and its rows at once; with several addresses for one key, when the
    last goes. If the file cannot be deleted, that is said, and it is not read again. If the other computer answers that this one is no longer paired or
    has no right to its agents, the state goes too. At each start, files without a pairing are deleted.
30. **Foreign data.** Everything from another computer is bounded, freed of control codes and drawn as plain text. No path from it is opened here.
31. **Agents on the other computer** go on there as `ferris-idea serve` holds them; a lost connection to a paired computer stops none. Over **SSH**
    the host's program ends when the window closes, or 10 minutes after a break, and its agents with it. That stays so (open point 3), and the
    question of behaviour 5 lists them under "Ends with the window".

### Agents and scripts (ADR-0008)

32. `agent_host_list` says for each agent whether its project has a window. Closing projects over MCP lists working agents like other pending work and takes
    `agents: keep` or `stop`; without it nothing closes. Showing a paired computer's agents, forgetting it, Stop All and Resume Agents stay the person's.

## Acceptance criteria

- **AK-1** Given a working agent, when its window closes with Keep, then the same process goes on, and the project opened again shows the output of
  the time between, the same request and the same queue.
- **AK-2** Given Stop Agents and Close, or a host only touched by a settings observer or a device call, then no process of the agent is left.
- **AK-3** Given a waiting request, when the window closes, 10 minutes pass on the test's clock and the settings change, then it still waits; it then takes
  exactly one answer. No path in the keeper sends an allowing option.
- **AK-4** Given an agent that ignores the end of its input and one that started another process, when it is stopped, when the program quits, gets SIGTERM and
  reaches the deadline, then neither the agent nor what it started is left, except what behaviour 11 (v1.1) says is not found.
- **AK-5** Given a killed Ferris IDEA whose agent lives on, when Ferris IDEA starts again, then the agent is ended; an unrelated process with the same number but another start
  time, and an agent of another running Ferris IDEA, are not touched.
- **AK-6** Given a quit with agents, then after the next start they are Interrupted, none runs, no queued message was sent, and the stored file holds no text of the
  session.
- **AK-7** Given a cap of running time and an agent that reports nothing, with no window, then it is stopped within 2 s of the cap; a money cap refuses the next queued message.
- **AK-8** Given a kept agent, when AI features are switched off or Stop All is chosen with no window open, then it stops.
- **AK-9** (window) Given the last project window closes with Keep, then the sign of behaviour 8 stands, and agents are found, opened and stopped once by mouse alone and once by
  keyboard alone, on macOS also with the Welcome window closed.
- **AK-10** (window) Given ⌘Q with a working agent, with and without a project window, then Return ends no agent, Escape changes nothing, and Stop Agents and Quit ends all.
- **AK-11** Given a paired computer that stops answering, then after 15 s it is lost with the time of its last answer, has no action and is in no number for now; after it
  answers, only the new state is shown.
- **AK-12** Given a stored state with marked words in title, message, command, branch and path, then none is in the file, whose mode is 0600.
- **AK-13** Given two addresses of one key, when one is forgotten the file stays, and when the second is forgotten the file and the rows are gone; a refused right deletes
  it too; a file without a pairing is gone after a start.
- **AK-14** Given kept agents, then no listening port was opened and no file was written in the folders for login items, launch agents, autostart entries or
  services.

## Parts, each a pull request of its own

1. `core`: whole process trees end (behaviour 11), ending all hosts for quit and deadline (14). Repairs the two faults found, useful alone.
2. `core`: keeper, clock for running time, queue (1, 2, 7, 20, 22). 3. `core`: entries, leftovers, Interrupted (15, 16).
4. `remote`, `core`: last known state (24 to 30). Then, in `crates/workbench` and `crates/app`: 5. closing, quitting, signs, terminal sessions (3 to 13).

Until part 5 is in, closing and quitting keep their present questions, whose words then are true.

## Out of scope

- An agent that goes on after Ferris IDEA was quit (open point 1). Requests and notices on the phone, settle, archive: M26.6.
- A tray icon: the toolkit has none, and behaviour 8 does without.

## Open points for the owner

1. **Go on after quitting?** Specified: no, quitting ends the agents after a question. Going on would need a background process that works unseen, with the
   sandbox's proxy, the limits and the log in it. Only with an explicit yes, as a part of its own.
2. **A cap of running time without a window by default?** Specified: only the caps the person has set. Without any, an agent may work, and cost, without end.
   Proposal: ask at the first Keep, with 4 hours offered.
3. **Agents over SSH:** keep them on the host after the window closed? It would leave a process on another computer. Specified: no.

## Known deviations from the reference

None: the reference was not observed for this.
