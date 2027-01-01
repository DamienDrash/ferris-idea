# SPEC-0261: Quitting with unsaved files

- **Version:** 13 · **Date:** 2026-12-30 (v13: agents at work are asked about apart from other running work, also without a project window, behaviours 6, 18 and 19, SPEC-0393); 2026-12-26 (v12: the drawn question is answered with the keyboard alone, every answer of it: Tab, Shift+Tab, Left and Right move a focus ring, Return gives the answer with the ring; until v11 Return gave the default whatever was pressed before, so Quit Without Saving, Close Without Saving and Don't Save needed the mouse, seen on Windows and the same on macOS and Linux; behaviour 5a, AK-16); 2026-12-03 (v11: on Windows the process group of behaviour 13 is a job object, behaviour 13a, AK-15; ADR-0036 phase W2, decision E1 of 2026-12-03); 2026-11-23 (v10: `ferris-idea quit` answers within 10 s, a call the window does not answer in time is withdrawn and named with what to do, behaviour 11, AK-14; OBS-0116, where `quit --discard --pid` waited 120 s without a word); 2026-11-14 (v9: the user may ask for a question also with nothing pending, behaviour 1, SPEC-0337 behaviour 2; v8: quitting through MCP always needs the right `quit`, also with nothing pending, behaviours 7 and 8 — SPEC-0053 v8 behaviour 13; v7: the close button of a project window asks it too,
  behaviour 19; v6: closing project windows asks the same question with the
  words of closing, behaviour 19; v5: the drawn question is sized to its content,
  behaviour 5; v4 after the coordinator's window run of 2026-11-10,
  macOS 27 with Stage Manager on, release bundle of `main` @ d87a477f: with a browser debug session
  or `npm run dev` running, ⌘Q, the menu item and `SIGTERM` showed no question and did not quit; the
  question is now drawn in the window, quitting has a deadline, behaviours 2, 5, 15 changed, 16–18
  new; v1 2026-11-03: the question in the window; v2: quitting through
  MCP and the command line, running programs named, behaviours 6–12; v3 after hand-test round 5
  defects D51, D57, D58: running work asked about and ended, one shared step for every way of
  quitting, every project window counted, behaviours 13–15)
- **Sources:** OBS-0002 (the reference always asks before quitting, in a dialog automation could not
  answer → IMP-0002), GEN (editors ask before discarding unsaved text; command-line tools ask on a
  terminal and take flags otherwise), STD (macOS: native alerts are exposed to accessibility clients
  with their buttons; MCP tool calls), ADR-0008, SPEC-0220, SPEC-0221, SPEC-0053, SPEC-0124
- **Feature matrix rows:** F-087, F-084

## Purpose
Quitting never loses typed text or running work silently, never asks when there is nothing to lose, and
can be done by a script or an agent as well as by the user.

## Behaviour
1. **Nothing pending:** Quit Ferris IDEA (⌘Q, application menu) quits at once, without a question, when
   no file is unsaved and nothing runs (behaviour 6). [IMP-0002] (v9) With the user's setting
   "Confirm before quitting" on (Settings › Appearance & Behavior › System Settings, off by
   default), ⌘Q and the menu item ask "Quit Ferris IDEA?" first (SPEC-0337 behaviour 2);
   `quit_ide`, `ferris-idea quit` and signals still quit without it.
2. **Unsaved files:** when any open file in any project window has unsaved changes, Ferris IDEA asks
   first in a question drawn in the window in front (behaviour 5): "Save changes before quitting?", with the files
   named (relative to their project, at most 10, then "and n more") and the buttons "Save All and
   Quit" (default), "Quit Without Saving" and "Cancel". Running work (behaviour 6) is named below the
   files under "Still running, ended when Ferris IDEA quits:". With running work but no unsaved file the
   question asks "Stop running processes and quit?" with "Stop and Quit" (default) and "Cancel".
   Return chooses the default answer, or the one the keyboard moved to (behaviour 5a), Escape
   cancels; each button can be clicked. [GEN, IMP-0002]
3. **Save All and Quit** saves every editor of every project window the way Save does (EditorConfig
   tidying, local history, the changed-on-disk check) and quits. If a file could not be saved, or
   changed on disk meanwhile, Ferris IDEA does not quit; the editor says why. [GEN]
4. **Quit Without Saving** quits; **Cancel** (and Escape) keeps everything open. [GEN]
5. **Drawn, not a system alert.** The question is drawn by Ferris IDEA inside the window in front (the
   project window that is active, else the first project window), above everything else in it,
   with the message, the detail and the buttons of behaviour 2; the window is brought to the front.
   v3 asked in a native alert (a system sheet on the window). In the coordinator's window run of
   2026-11-10 (macOS 27, Stage Manager on) no sheet appeared and nothing quit, and an unanswerable
   alert keeps Ferris IDEA open with no way out; the window self-test could never answer it either.
   A decision that keeps Ferris IDEA from quitting or a window from closing is therefore never left to
   a sheet that may not appear (SPEC-0281 v2 behaviour 6). Screen readers do not see a drawn
   question yet (ADR-0019); every answer stays available through `quit_ide` and `ferris-idea quit`
   (behaviours 7, 11). v5: the frame is as tall as its content (message, detail, buttons and its
   padding, at most 560 px); it no longer stretches to the window and leaves an empty area below
   the buttons. The same frame draws every drawn confirmation (delete, close, discard).
   [GEN, IMP-0002]
   5a. **Every answer by the keyboard (v12),** in every question drawn in this frame and on every
   platform:
   - A focus ring, a 2-pixel frame in the theme's focus colour, stands around one answer; that
     button is filled with the accent. It starts on the default answer of the question, and a new
     question starts anew. **Return** gives the answer with the ring, **Escape** the cancel answer.
   - **Tab** and **Right** move the ring to the next button to the right, **Shift+Tab** and **Left**
     to the one on the left; both wrap around.
   - **Space** gives the answer with the ring once it was moved, and the cancel answer; on a default
     answer nobody chose it does nothing, so a stray Space neither quits nor closes.
   - As in SPEC-0281 behaviour 9.4: in the first half second after the question is drawn no key
     moves the ring, a key that types a character moves it back to the default answer, and a held
     key or one with Control, Alt, the platform key or Fn does nothing.
   - Text is therefore thrown away only by the button that says so: clicked, or chosen with the ring.
   [STD (WAI-ARIA Authoring Practices, alert dialog pattern), GEN, rule 12]
6. **Pending work** is what quitting would lose: unsaved files (as in behaviour 2) and running work —
   run configurations and tests still running in the Run window, debug sessions, and a database console
   statement still running — each named with its project. Terminals are not counted (their tabs are
   restored, SPEC-0205). [GEN, IMP-0002]
   **v13:** hosted agents that work or wait for an answer are pending work too, also those without a window. The
   question of behaviour 2 does not list them; the question of SPEC-0393 behaviour 12 follows it. [SPEC-0393]
7. **MCP tool `quit_ide`** (served by the window over HTTP, SPEC-0221 v2) with `pending` = `ask`
   (default), `save_all`, `discard` or `cancel`, and `check_only`:
   - with no pending work it quits at once, whatever `pending` says (v8: with the right `quit`);
   - with pending work and `ask` (or `check_only`) nothing happens; the result lists `unsaved` and
     `running` and the `options` `save_all`, `discard` and `cancel`;
   - `save_all` saves every editor as behaviour 3 and then quits; a file that could not be saved is
     named and nothing quits;
   - `discard` quits without saving; `cancel` does nothing and reports the pending work.
   The answer is sent before the window quits. [GEN, IMP-0002, ADR-0008]
8. **Right:** quitting needs the `quit` right (v8: also with nothing pending — closing the user's
   windows changes the state of the IDE, SPEC-0053 v8 behaviour 13); `save_all` also needs `write`
   (SPEC-0053 v4). Over HTTP a missing right is asked in the window (SPEC-0053 v4 behaviour 8), so an
   agent cannot discard the user's work unless the user grants it. [GEN, IMP-0002, IMP-0007]
9. Quitting through MCP is checked again in the window: if work became pending between the check and
   the quit of behaviour 7's first case, nothing quits and the result names it. [GEN]
10. A server without a window (stdio, `ferris-idea mcp`) answers `quit_ide` with an error that names
    `ferris-idea quit`. [GEN]
11. **Command `ferris-idea quit [--save-all | --discard | --force] [--pid <pid>]`** finds the running window
    through the discovery files of SPEC-0221 and calls `quit_ide` as MCP client `ferris-idea-cli`. `--force`
    is `--discard`. Without a flag and with pending work it prints the unsaved files and running work;
    on a terminal it asks "[s]ave all and quit, [d]iscard and quit, [c]ancel" and repeats the call with
    the answer; without a terminal it exits with status 2 and names the flags. With several running
    windows it needs `--pid`; without a running window (or with `mcp.http` off) it says so and exits
    with status 1. Exit status 0 when the window quits. [GEN, IMP-0002]
    **v10:** the command never waits without a word: it has a result or an error within 10 s. It
    connects within 2 s and gives each `quit_ide` call 8 s; a call the window has not answered by
    then — it is asking for the `quit` right and nobody answers, or its thread does not respond — is
    withdrawn (the connection closes and `notifications/cancelled` is sent, so the question goes away
    and nothing happens later, SPEC-0053 v12 behaviour 8), and the command exits with status 1 and
    says that nothing was done, that the window may be asking for the right (answer it and run the
    command again), and that `kill <pid>` ends a window that does not respond within 5 s
    (SPEC-0262 v3 behaviour 3). Until v9 the command waited up to 3 minutes in silence.
12. Rights asked for the command are asked in the window like for any client (behaviour 8). [GEN]
13. **Running programs end with Ferris IDEA:** when Ferris IDEA quits — by any way of behaviours 1–4, 7, 11
    or a termination signal (SPEC-0262) — every program started by a run configuration (Run window, MCP
    `run_configuration`) is ended with its whole process group: first asked to end (SIGTERM), killed
    after half a second (SIGKILL); a before-launch chain does not go on. `quit_ide` lists them as
    `stopped`, `ferris-idea quit` prints "Saved:" and "Stopped:". [GEN, IMP-0002]
13a. **Windows: a job object instead of a process group (v11):** Windows has no process groups and no
    SIGTERM. Each program started by a run configuration is put into a job object of its own right
    after it starts (`ferris_idea_win_acl::Job`); every process it starts joins that job. Ending all
    runs, stopping a run and its timeout end the whole job at once (`TerminateJobObject`, exit code 1),
    and a run ended so counts as `stopped`. When the program itself ends, its job is closed and what it
    left running ends with it, so no run leaves processes behind. The job is made to end its processes
    when its last handle closes: when Ferris IDEA ends in any other way, a crash included, Windows ends
    them. A process the program starts in the first moment, before it joined the job, stays outside
    (the standard library cannot start a process suspended). [GEN, IMP-0002]
14. **Every project window counts:** the unsaved files, the running work and Save All cover every
    project window of the process, whatever view the window has at its root (the first window
    wraps the workbench in the self-test's view). [GEN]
15. **One step for every way of quitting:** ⌘Q, the menu item, `quit_ide` and `ferris-idea quit` all
    go through the same step: check (nothing pending), save every editor (Save All; nothing quits if a
    file stays unsaved) or discard; then the application quits and behaviour 13 ends the programs. If
    Save All in the question leaves a file unsaved, a second drawn notice "Ferris IDEA did not quit"
    names it, with the button "OK". [GEN]
16. **The question is asked whatever asked to quit.** ⌘Q, the menu item and `quit_ide` ask or
    quit the same way whether the window is busy handling the key or the menu click: the quit step
    runs after that handling, never inside it. (v3 asked from within the handling of ⌘Q and the
    menu item, where the window in front could not be reached, so nothing was asked and nothing
    quit as soon as anything was pending; with nothing pending it quit at once.) [GEN]
17. **Quitting never hangs.** Once quitting is decided — no pending work, an answer to the
    question, `quit_ide`, `ferris-idea quit` or a termination signal (SPEC-0262 v2 behaviour 3) —
    Ferris IDEA has ended at the latest 5 s later: if the normal quit has not finished by then (the
    platform refused it, or ending debug sessions and their browsers takes longer), the programs
    of behaviour 13 are ended as described there and the process exits. (In the same window run,
    five windows sent `SIGTERM` took about two minutes to end.) Debug adapters and browsers end
    through their own exit guards when the process is gone (SPEC-0263 v2). [GEN, IMP-0004]
18. **No window, no question.** Without a project window (no window open, or only the folder
    chooser) nothing can hold unsaved text, so quitting quits at once. [GEN]
    **v13:** except while an agent works or waits for an answer: then the Welcome window opens and asks. [SPEC-0393]

19. **Closing project windows (v6, v7):** closing one or more project windows (SPEC-0094 v3 behaviour 7;
    v7: also with a local window's close button, SPEC-0094 v4 behaviour 11)
    asks this question for the files and the running work of the windows that close, in the window
    the close was asked in, drawn as behaviour 5. Its words are those of closing: "Save changes
    before closing <project>?" (or "… the <n> projects?"), Save All and Close, Close Without Saving,
    Cancel; for running work alone "Stop running processes and close?", Stop and Close, Cancel; the
    running work is listed as "Still running, ended when the window closes". [GEN]
    **v13:** agents at work are not listed there; the question of SPEC-0393 behaviour 5 follows it. [SPEC-0393]

## Acceptance criteria
- **AK-1** The question names the files and the running work, cuts lists after 10, offers "Stop and
  Quit" for running work alone and is not asked without pending work (`quit_model::tests`).
- **AK-2** Hand test (round 4, no. 190): edit a file, ⌘Q, each of the three answers.
- **AK-3** MCP with a stand-in window: nothing pending → quits without a right; pending → lists files
  and running work and does not quit; `discard` without `quit` → refused, not quit; with `quit` → quits
  discarding; `save_all` needs `write` too; work that appears before the quit → not quit; stdio →
  error naming `ferris-idea quit`.
- **AK-4** `ferris-idea quit` against a running server: nothing pending → status 0 and the window quit;
  pending without a terminal → status 2, files listed; `--discard` → quit; no running window → status 1.
- **AK-5** Hand test: with an unsaved file, `ferris-idea quit` in a terminal, then each answer.
- **AK-6** Ending all runs ends a running program, its child in the process group (also one that
  ignores SIGTERM) and stops its before-launch chain (`crates/core/tests/run_quit.rs`).
- **AK-7** Self-test in the first window (root view: the self-test's): with an unsaved file the
  pending work names it and the question is asked; a running configuration is listed; the shared save
  step saves the file (`ferris-idea ui --selftest`). MCP with a stand-in window: running work alone is
  pending and is reported as `stopped` after `discard` and `save_all`
  (`quit_ide_counts_running_work_and_reports_it_stopped`).
- **AK-8** Hand tests (round 5, no. 190, 203, 204) again after the fix of D51, D57, D58.
- **AK-9** The drawn question: message, detail and buttons as behaviour 2, Return the default,
  Escape cancels, the "did not quit" notice has only OK (`dialogs::tests`, `quit_model::tests`).
- **AK-10** The deadline: a quit that does not finish in time ends the process; one that finishes
  first is not cut (`lifecycle::tests`).
- **AK-11** Self-test in the first window: with a long-running configuration running, a quit request
  draws "Stop running processes and quit?" in the window; Escape (Cancel) keeps the window and the
  run (`ferris-idea ui --selftest`). v5: the frame ends at most 20 px below its buttons and is less
  than 300 px tall.
- **AK-12** Window check (coordinator, macOS with Stage Manager on): with a browser debug session and
  `npm run dev` running, ⌘Q and the menu item each draw the question; Cancel keeps everything;
  Stop and Quit ends Ferris IDEA, Chrome and `npm run dev` within 5 s; `kill <pid>` ends Ferris IDEA
  within 5 s without a question.

- **AK-13 (v6, behaviour 19)** Unit tests `close_model::tests::the_question_uses_the_words_of_closing`
  and `quit_model::tests` (unchanged words of quitting).
- **AK-14 (v10, behaviour 11)** Over HTTP with a stand-in window that never answers the question
  for `quit` (`crates/mcp/tests/it/http.rs`: `a_quit_the_window_does_not_answer_is_withdrawn`): the
  client's call with an 8 s limit returns a timeout within 10 s, the question is withdrawn and the
  window never quits; unit test `tests::quit_reports_a_silent_window_within_the_budget`
  (`crates/app/src/main.rs`): `ferris-idea quit --discard --pid` against that server exits with status 1
  within 10 s and names the right, the withdrawal and `kill <pid>`.
- **AK-15 (v11, behaviour 13a)** On Windows (the nightly run in the test VM, `cargo test -p
  ferris-idea-win-acl`): ending a job ends the program and the process it started; dropping the job
  ends them too (`job::tests`). Compile check of `run.rs` for Windows: `scripts/windows-check.sh
  ferris-idea-core`.
- **AK-16 (v12, behaviour 5a)** In a window of the test harness with unsaved text, for the close
  button of the window, Close Project and quitting: Tab Tab Return and Shift+Tab Space close without
  saving, Return alone saves, Tab Return and Escape after Left keep window and text; Tab in the first
  half second moves nothing, and another question starts on its own default. Unit test: every answer
  is reached in both directions; a stray Space, a held key, a key with Control, Alt or the platform
  key and typing give nothing.

## Out of scope
Quitting several windows with one command (v6: closing them is SPEC-0094 v3).

## Known deviations from the reference
No question when nothing is unsaved or running; the question names the unsaved files and the running
work and offers to save them; running programs end with their whole process group instead of being
left behind; the same decision is available to scripts and agents with explicit options and a right
(IMP-0002); quitting is bounded by a 5 s deadline (IMP-0004).
