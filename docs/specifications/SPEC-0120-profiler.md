# SPEC-0120: Profiler

- **Version:** 9 · **Date:** 2026-12-03 (v9: memory allocations from the same Java recording as
  a third time choice, in the window and over MCP `profile_recording` (`view: allocations`),
  behaviours 13 and 20, third named deviation of OBS-0113); 2026-12-03 (v8: every event type of a
  Java recording by category with its properties, in the window and over MCP `profile_recording`
  (`view: events`), behaviours 18 and 19, second
  named deviation of OBS-0113); 2026-12-03 (v7: the Timeline zooms and draws the CPU load above
  the threads, in the window and over MCP `profile_recording`, behaviours 14 and 17, first named
  deviation of OBS-0113); 2026-11-24 (v6: CPU or total time, a timeline per thread and the
  recording's events for Java profiles, in the window and over MCP, behaviours 13–15, gap P2 of
  OBS-0113); 2026-11-19 (v5: costs per line in the editor's gutter, frames outside the
  project set apart and an "Only project code" filter, both also over MCP, behaviours 10–12, gaps P1 and P3 of
  OBS-0113); 2026-11-09 (v4: gaps from OBS-0029; v2: memory, attaching, Linux and Gradle moved to
  SPEC-0250–SPEC-0252; v3: hot spots per function, time as share of the run)
- **Sources:** GEN (IDEs run a program under a CPU profiler and show the result as call tree,
  hot spots and flame graph, with a jump to the source; F-083), STD (macOS `/usr/bin/sample`:
  `sample <pid> <seconds> <interval_ms> -mayDie -f <file>` and its report's "Call graph" section;
  Python's `cProfile` (`python -m cProfile -o <file>`) and `pstats.Stats(...).stats` with callers),
  SPEC-0047/SPEC-0087 (run configurations), SPEC-0053 (agent `run` right and log), ADR-0008,
  ADR-0009 (secondary text colour), OBS-0113 (side by side with the reference, gaps P1–P3; v5,
  v6), STD (SHA-256, FIPS 180-4; v5), SPEC-0136 v4 (the recording's events; v6)
- **Feature matrix rows:** F-083

## Purpose
Find out where a program spends its time without leaving the IDE and without installing a
profiler: run it once, see the expensive call paths and functions, and jump to their code.

## Behaviour
1. **Native programs (macOS):** the program is started and `/usr/bin/sample` attaches to it at
   once with one sample per millisecond until the program ends or the time limit passes. The
   report's call graph becomes one tree per thread; each frame keeps its function, library and,
   where debug information has it, source file and line. Self cost is a frame's samples minus its
   callees'. Elsewhere native programs are refused with the reason. [STD]
2. **Python programs:** a configuration whose program is a Python interpreter (`python`,
   `python3…`, `pypy3`) runs under `-m cProfile -o <file>` of that interpreter; interpreter options
   (`-u`, `-X dev`, `-W …`) stay in front, scripts and `-m` modules both work; `-c` and a call
   without script are refused. The same interpreter turns the statistics into JSON with `pstats`
   (run isolated, `-I`), so file format and Python version always match. Caller edges become a
   tree from the functions nobody called; the profiler's own frames are left out; recursion is
   not repeated below itself; built-ins read as `builtins.sum`. [STD]
3. **Profile:** engine, unit (samples, one per millisecond, or seconds), total cost, the roots
   with total, self cost, calls (cProfile) and callees sorted by cost, plus notes such as "the
   program ended before the sampler could attach". [GEN]
4. **Hot spots:** every function (by name and location) with its self cost summed over all call
   paths and its total counted once per stack, so recursion is not counted twice; sorted by self
   cost; functions without self cost are left out. [GEN]
5. **Profiling a run configuration:** `Profiler.ProfileSelected` profiles the selected
   configuration: its before-launch configurations run normally first, each once (a failing one
   stops with its name); then the configuration runs under its profiler with its own environment,
   working directory and time limit (the program is killed at the limit). Output goes to a log;
   the last 40 lines are kept with the run. Profiling runs in the background; a second request
   while one runs is refused. [GEN]
6. **Kept:** the run (command, exit code, time-limit flag, duration, output, profile) is stored
   as `.ferris-idea/profiles/last.json` with the raw profiler output next to it; opening the window
   shows the last stored profile. [GEN]
7. **Source:** Enter (or a double click) on a call tree row, a hot spot or a flame graph frame
   opens its file at its line: an existing absolute path as it is, else the workspace file at that
   relative path, else the only workspace file with that name (`sample` reports bare names);
   otherwise the status bar says the file is not in the workspace. [GEN]
8. **Window:** `Profiler.ToolWindow` opens "Profiler" at the bottom with three views — Call Tree,
   Hot Spots, Flame Graph — switched by Tab, `1`/`2`/`3` or clicking the view's name. A summary
   line names configuration, engine, duration, samples or measured time and how the program
   ended. The call tree opens the most expensive path down to the first function that spends
   most of its time itself; → opens, ← closes or goes to the caller; rows show total and self
   share and `file:line`. Hot spots show self share and time, total share and `file:line`: one row
   per function and file at its costliest line, the time being the share of the run's wall time
   for sampled profiles (v3, hand tests 47 and 62, D37: a C function came once per line, and JFR's
   samples were read as milliseconds). The
   flame graph draws callers above callees, width = share of the run, frames under 0.5 % and
   below level 32 left out, colours by function name. F5 profiles again; Escape and ⇧Esc hide
   it. [GEN]
9. **MCP:** `profile_run` (`name`, `dry_run` default true: before-launch names, engine, command,
   timeout) — a real run needs the user-granted `run` right, is logged in
   `.ferris-idea/agent-log.jsonl` and returns exit code, duration, notes, output, the 25 hottest
   functions and the call tree pruned to 1 % and 16 levels; `profile_last` (`min_percent`,
   `max_depth`) returns the stored profile the same way without running anything. [ADR-0008,
   SPEC-0053] **v5:** `profile_run`, `profile_last` and `profile_attach` (SPEC-0251) also take
   `only_project` (default false) and `file`. Every call tree node and every hot spot carries
   `in_project` (behaviour 11); with `only_project` the hot spots and the call tree are those of
   behaviour 12. The window's toggle does not apply to agents: they say what they want. With `file`
   (a workspace-relative path) the answer has `lines`: the file, `granularity` (`line`, or
   `function` for cProfile), `matches` (whether the file's text on disk still has the digest kept
   with the profile, behaviour 10) and `costs` sorted by line, each with line, function, total,
   self, both as percent of the run and, for CPU profiles, `time_ms` (the total as share of the
   run's wall time, as in the window). A file without costs answers an empty list; a path outside
   the workspace is refused. [ADR-0008]
10. **Costs per line (v5, OBS-0113 P1):** a line's total cost is what the samples (or measured
    time, or bytes) count whose stack has a frame at that line — once per sample, also when
    recursion puts the line on the stack twice; its self cost is what the innermost frame spends
    there. What each engine gives:
    - `sample` with debug information, JFR (SPEC-0136 v3), tracemalloc, `leaks`/`malloc_history`
      with debug information and Massif: per line;
    - cProfile: only the line of each function's `def`, with the function's total and self time
      (granularity `function`): cProfile does not record lines inside a function;
    - Linux `perf` (its script output has no lines), `heap` snapshots and frames without a line:
      nothing.

    **Gutter:** while a profile is shown in the Profiler window, every editor of a project file it
    has costs for shows them in a column at the left of the gutter, right of the Git annotations
    when those are shown too: the line's total as time (for sampled profiles its share of the run's
    wall time, like hot spots in behaviour 8) or as a size for memory profiles; lines without
    cost stay empty. The column's accessible name per line, also the hover text, says total and
    self as share and time and the function. A click on a line's cost shows the Profiler window
    with its Call Tree, opens the path to the costliest call of that line's function in that file
    and selects it (with "Only project code" on, in the folded tree), and moves the focus there.

    **When they go:** the annotations belong to the profile shown. They go when it is closed (the
    window's Close control, or Backspace in the window), and when another profile, or the error
    of a failed run, replaces it; hiding the window keeps them. Opening the window shows the stored
    profile (behaviour 6) and with it the annotations again.

    **When lines no longer match:** a profile is stored with the SHA-256 digest of each project
    source file it has costs for, read when the profile is stored. An editor shows a file's
    costs only while its text has exactly that digest: any edit — typed, reloaded from disk or
    written by an agent — hides them, and undoing back to the recorded text shows them again.
    Profiles stored before v5 have no digests and show no costs in the gutter. [GEN]
11. **Frames in the project (v5, OBS-0113 P3):** a frame is in the project when its reported
    source file resolves to one of the workspace's files as the project view lists them (without
    version control, Ferris IDEA, build output and dependency folders such as `target`,
    `node_modules`, `__pycache__`), and not inside a `site-packages` or `dist-packages` folder (a
    virtual environment in the project holds libraries): an absolute path of such a file (links
    resolved), a relative path that is one, a relative path with folders that is the end of
    exactly one such file's path (`demo/Busy.java`), or a bare file name that exactly one such
    file has (`sample` reports bare names). Everything else is outside: a
    frame without a file (a library function, a built-in, a native method), a file outside the
    workspace (the JDK, installed libraries, the Python standard library) and a name several
    workspace files share. Unlike the jump to the source (behaviour 7), a path with folders does
    not fall back to its bare name, so `java/util/Objects.java` is not taken for a project file
    named `Objects.java`. The marks are set when the profile is stored; a profile stored before v5
    gets them when it is read. In Call Tree, Hot Spots and Flame Graph the frames outside the
    project are set apart: their text in the secondary text colour (ADR-0009), their flame graph
    bars paler; the project's frames look as before. [GEN]
12. **Only project code (v5, OBS-0113 P3):** a check box "Only project code" in the window's header,
    also `P` in the window, filters the profile; it is stored per project in
    `.ferris-idea/profiles/view.json` (what counts as project code is a property of the project, so
    the choice is not a user-wide setting) and is off by default. When on, Hot Spots lists only
    the project's functions, with shares still of the whole run; Call Tree and Flame Graph show the
    folded tree: every frame outside the project is left out, its callees in the project move up to
    the nearest kept caller (merged with the same function there), and its own cost is added to
    that caller's self cost, so the totals of the kept frames do not change. Threads and the entry
    points of cProfile stay as roots. [GEN]
13. **CPU time or total time (v6, OBS-0113 P2):** a Java profile (JFR, SPEC-0136 v4 behaviour 8)
    carries two profiles of the same run. **CPU time** is the profile of behaviour 3: a thread
    counts only while the recorder finds it running Java code. **Total time** counts wall time in
    seconds: per thread, every waiting event (sleep, park, monitor wait, monitor enter, file and
    socket read or write) adds its duration at its own stack, and the rest of the thread's life —
    from its start event to its end event, else from the recording's first to its last record —
    is shared equally among the thread's execution samples, at their stacks. Each thread's total
    is then its life, and a method that waits (`Thread.sleep`, `Thread.join`) shows the time it
    waited; waits shorter than the recorder's threshold are not recorded and count as running. A
    thread with neither samples nor waiting events is left out; one with waits only counts its
    waits. The window's header has "CPU time" and "Total time" (`T` switches), kept per project
    in `.ferris-idea/profiles/view.json` next to "Only project code"; CPU time by default. Call
    Tree, Hot Spots, Flame Graph, "Only project code" and the jump to the source work the same on
    either, and so does the gutter (behaviour 10): its line costs are counted the same way in
    either time, so under total time the line that sleeps or waits shows the time it waited, as
    in the reference (OBS-0113 addendum). Other engines have one kind of time and
    show no choice: `sample` counts every thread whether it runs or waits, cProfile measures wall
    time, memory profiles count bytes. [GEN]
    **Allocations (v9, OBS-0113 T1):** a Java recording also has the JDK's allocation samples
    (`jdk.ObjectAllocationSample`, SPEC-0136 v7 behaviour 8): each stands for the bytes its thread
    allocated since the one before (`weight`, `12,0 kB`, units of 1024). They become a third
    profile of the same run in bytes, one root per thread, each sample's weight at its stack.
    Where it has any, the header offers a third choice "Allocations" after "CPU time" and "Total
    time", and `T` goes CPU time → total time → allocations → CPU time; the choice is kept in
    `view.json` next to the others. Under it Call Tree, Hot Spots and Flame Graph read bytes, the
    summary ends with "· allocations", "Only project code" and the jump to the source work as
    before; Timeline and Events stay as they are, and the gutter keeps CPU time (no line costs for
    allocations). A profile without allocation samples offers no third choice. [GEN]
14. **Timeline (v6, OBS-0113 P2):** for a Java profile a fourth view, Timeline (`4`), draws one
    lane per thread that has samples or waiting events, ordered by when it started, over the
    recording from its first to its last record: the thread's life as a thin line, its execution
    samples in 200 equal slices filled by how many fell in each, its waiting events as bars in a
    second colour; a lane "GC" above them marks every garbage collection pause. Each lane reads
    name, life (start and end from the recording's start), share of the CPU samples and time
    waited, which is also its accessible name. ↑↓ select a lane; Enter shows the Call Tree with
    that thread's root selected and opened. [GEN]
    **Zoom and CPU load (v7, OBS-0113 T4):** `=` (also `+`) halves the part of the recording shown
    around its middle, down to a sixteenth of it; `-` doubles it, never beyond the recording; ←→
    move it by a quarter of its width, never past the recording's start or end; `0` shows the
    whole recording again. A new profile shows the whole recording. Lanes count their execution
    samples in 200 equal columns of the part shown, from 3200 equal slices of the recording kept
    with the profile (profiles before v7 have only the 200 slices of v6 and get coarser when
    zoomed); waits, GC pauses and life are clipped to the part. Above the GC lane a CPU lane draws
    the JDK's CPU load (`jdk.CPULoad`, SPEC-0136 v5 behaviour 8) per column: the machine's load
    pale behind the JVM's (user and system), each the highest measured in the column, else the
    last measured before it, nothing before the first. Its text, also its accessible name, reads
    the part shown, the zoom (`×4`) and the highest JVM and machine load in the part, or "no CPU
    load recorded". [GEN]
15. **Events (v6, OBS-0113 P2):** for a Java profile a fifth view, Events (`5`), lists the
    recording's events by start: garbage collections (collector, cause, pause), thread start and
    end, and the waiting events of behaviour 13; a row reads time from the recording's start,
    duration, kind, thread, detail (collector and cause, the monitor's class, the file or host)
    and the event's innermost project frame as `file:line` (else its innermost frame with a
    line). Rows whose stack has no project frame are dimmed like frames outside the project
    (behaviour 11). At most 5000 events are kept, the first by start; the summary says how many
    more there were. Enter opens the frame (behaviour 7). [GEN]
16. **MCP (v6):** `profile_run`, `profile_last` and `profile_attach` take `time` (`cpu`, the
    default, or `total`): hot spots, call tree, `only_project` and the line costs of `file` then
    read that profile; `total` for a profile without total time is refused and
    names the engine. Every answer lists `times` (`["cpu", "total"]` for JFR, else `["cpu"]`);
    a Java profile's answer has `timeline` (per thread: name, `start_ms`, `end_ms`, `samples`,
    `waited_ms`) and `events_count`, and with `events: true` (default false) `events`, at most
    500 of them, each with kind, thread, `start_ms`, `duration_ms`, detail and its frame (function,
    file, line, `in_project`). [ADR-0008]
17. **MCP `profile_recording` (v7):** the last profile's timeline over a part of the recording
    (`from_ms`, `to_ms`, default all; `to_ms` not after `from_ms` is refused) in `columns` equal
    columns (default 40, 1–200): per column `cpu` with the JVM's and the machine's load in percent
    (null before the first measured), per thread `counts` of execution samples, `samples` and
    `waited_ms` inside the part, and the GC pauses that overlap it. A profile without timeline is
    refused and names its engine. It reads `.ferris-idea/profiles/last.json` and runs nothing.
    [ADR-0008]
18. **Event types and properties (v8, OBS-0113 T5):** a Java profile keeps every event type of
    its recording (SPEC-0136 v6 behaviour 8) with its count, its label and its category as the
    JDK's `jfr metadata` names them (`Java Virtual Machine › GC › Collector`; a type the metadata
    does not name keeps its name under "Other"). Besides the events of behaviour 15 it keeps, of
    every other type except the execution samples, the first 200 events by start. Every event
    keeps its type and its other fields as properties, as `jfr print` writes them, except values
    that may hold secrets (IMP-0607): environment variables' and system properties' values, the
    JVM's and the program's arguments and flags (`jdk.JVMInformation`), and any field whose name
    has `pass`, `secret`, `token`, `credential`, `auth` or `key` in it (the field `key` itself,
    which names a variable or property, is shown) read "(hidden)"; another process's command line
    (`jdk.SystemProcess`) is cut to its program with "(arguments hidden)". A sixth view, Event
    Types (`6`), lists the types by category and label, each as `category  ›  label  count`;
    Enter lists that type's kept events in Events. Under the Events list a pane shows the
    selected event's type, properties (`name = value`) and stack. `5` lists the events of
    behaviour 15 again. A profile stored before v8 lists no types. [GEN]
19. **MCP `profile_recording` with `view: events` (v8):** without `type`, the last profile's event types with `type`,
    `label`, `category`, `count` and `kept`; with `type`, that type's kept events by start
    (`limit`, default 50, 1–200), each with thread, `start_ms`, `duration_ms`, `properties`
    (hidden as in behaviour 18) and `frames`. An unknown type is refused; a profile stored
    before v8 lists no types. `view: timeline` (the default) answers behaviour 17. It reads `.ferris-idea/profiles/last.json` and runs nothing. [ADR-0008]
20. **MCP `profile_recording` with `view: allocations` (v9):** the last profile's allocations:
    `unit` (`bytes`), `total`, `notes`, the 25 functions that allocated most themselves
    (`hot_spots` with file, line and `in_project`) and the call tree pruned to nodes of at least
    1 % and 16 levels. A profile without allocations is refused and names its engine. It reads
    `.ferris-idea/profiles/last.json` and runs nothing. [ADR-0008]

## Acceptance criteria
- **AK-1** `sample` report: threads, nesting by column, library, file and line, self samples, a
  report without call graph; cProfile JSON: tree from caller edges, profiler frames left out,
  recursion, built-in labels; self cost, hot spots with recursion, pruning; Python rewrite with
  options and `-m`, refusals; source lookup (unit tests in `crates/profiler`, `profiler_view::tests`).
- **AK-2** Real runs: a C program built with `cc -g` under `sample` has `inner` (busy.c) as the
  hottest function; a Python script under cProfile has `outer` at `app.py:4`; the time limit ends
  an endless script; a configuration with a before-launch step and an environment variable
  (`crates/profiler/tests/real.rs`).
- **AK-3** MCP: no profile yet, dry run, refusal without the `run` right, a real run with hot
  spots, `profile_last`, the log entry (`crates/mcp/tests/it/protocol.rs`:
  `profiles_a_python_configuration`).
- **AK-4** Window self-test: the selected Python configuration is profiled, the call tree opens
  `main`, Hot Spots lists the busy function first, Enter opens `prof.py` line 2, the flame graph
  draws `main` above `crunch`, Escape hides, the profile is kept.
- **AK-5** Hand test (round 4): profile a C/C++ and a Python configuration in a real project,
  read all three views and jump to the source; compare with the reference's profiler.
- **AK-6 (v5)** Model: line costs from stacks (recursion once, self at the innermost frame), from a
  `sample` tree and at cProfile's `def` lines; the rule of behaviour 11 for absolute, relative,
  path-end, bare and ambiguous names and frames without a file; the folded tree keeps totals and
  moves the cost of frames outside into their caller's self cost; hot spots carry `in_project`;
  digests and marks kept with a stored profile, marks set when an older one is read; the stored
  filter choice (unit tests `model::tests`, `run::tests` in `crates/profiler`).
- **AK-7 (v5)** Window model: the gutter label and hover text per unit, lines of a file found
  through the source rule; dimmed rows in all three views, the filter in Hot Spots and the folded
  call tree, the click on a line's cost selecting its function's costliest call, Close emptying
  the window (`profiler_view::tests`, `profile_lines_model::tests`).
- **AK-8 (v5)** MCP: `in_project` on hot spots and call tree nodes, `only_project`, `file` with
  `lines` and `matches` before and after the file changes, a path outside refused
  (`crates/mcp/tests/it/protocol.rs`: `profile_lines_and_project_code`).
- **AK-9 (v5)** Window test with real keys and a real JDK (`crates/workbench/tests/it/f083_handtests.rs`:
  `profile_costs_in_the_gutter_and_project_code`; skipped without `java`): after profiling a Java
  file, its editor shows costs at the hot loop's line and at the line that calls it, a click on
  the loop's cost selects `Rechen.teuer` in the Call Tree, JDK frames are dimmed and `P` leaves
  only project functions in Hot Spots (kept after the window is opened again), typing in the
  file hides the costs and undo shows them, Close removes them.
- **AK-10 (v6)** Model: the text of `jfr print` with execution samples, sleep, monitor wait, GC and
  thread start/end events, durations in both decimal separators and in ns, us, ms, s and min:
  total time per thread equals its life, a waiting method carries its wait, the rest shared over
  the samples, the same for the line costs; lanes with start, end, samples, slices and time waited; events by start with
  detail and frame; the cap of 5000 with the count left out; marks on event frames; a profile
  without timeline reads as before (unit tests `jfr::tests`, `timeline::tests`).
- **AK-11 (v6)** Window model: `T` switches to total time and back and is kept per project; Hot
  Spots under total time lists the waiting method; Timeline lists the lanes with GC and Enter
  selects the thread's root in the Call Tree; Events lists the events, dims those without project
  frames and Enter opens the frame; a profile without timeline shows three views and no time
  choice (`profiler_view::tests`).
- **AK-12 (v6)** MCP: `times`, `timeline`, `events_count`, `events`, `time: total` with the waiting
  method among the hot spots and the sleeping line among the line costs, `time: total` refused for a cProfile profile
  (`crates/mcp/tests/it/protocol.rs`: `profile_total_time_timeline_and_events`).
- **AK-13 (v6)** Real run and window test with real keys and a real JDK (skipped without `java`):
  a Java program whose worker thread sleeps records waits, its total time has `Thread.sleep`'s
  caller with about the slept time, its timeline has both threads (`crates/profiler/tests/real.rs`:
  `java_total_time_timeline_and_events`); in a window, `T`, `4`, `5`, ↓ and Enter do what
  behaviours 13–15 say (`crates/workbench/tests/it/f083_handtests.rs`:
  `profile_total_time_timeline_and_events_with_keys`).

- **AK-14 (v7)** Model: the part shown zooms by halves around its middle down to a sixteenth,
  moves by quarters within the recording and goes back to the whole; lanes count in the part from
  the fine slices, profiles before v7 from the coarse ones; the CPU curve takes each column's
  highest load, carries the last one on and is empty before the first; `jdk.CPULoad` read in both
  decimal separators (`timeline::tests`, `jfr::tests`). Window model: `=`, ←→, `-`, `0` and the CPU
  row's text (`profiler_view::tests`). MCP: columns, CPU load, the waits and GC pauses of a part
  (`run_tools::profile_recording::tests`).

- **AK-15 (v8)** Model: every type counted, other types' events kept with their properties,
  categories and labels from `jfr metadata`, unnamed types under "Other", secrets hidden
  (`timeline::tests`, `jfr::tests`). Window model: `6` lists the types, Enter lists one type's
  events with the properties pane, hidden arguments, `5` back (`profiler_view::tests`). MCP: types,
  one type's events with properties and frames, a hidden value, an unknown type refused
  (`run_tools::profile_recording::tests`).

- **AK-16 (v9)** Model: allocation samples become bytes per thread and stack, weights in kB, MB
  and bytes in both decimal separators (`jfr::tests`, `timeline::tests`). Window model: `T` reaches
  allocations and back to CPU time, the summary says so, Hot Spots lists the allocating function
  (`profiler_view::tests`). MCP: bytes, hot spots, the tree
  (`run_tools::profile_recording::tests`).

## Out of scope
Java profiling (now SPEC-0136, JDK Flight Recorder), memory and
allocation profiles (now SPEC-0250), attaching to an already running process (now SPEC-0251),
Linux `perf` and Gradle `run` (now SPEC-0252), Windows ETW (refused, SPEC-0252 behaviour 4),
comparing two profiles, costs per line for Linux `perf` and heap snapshots (behaviour 10),
exporting to other formats, a timeline and events for engines other than JFR (`sample`, cProfile,
`perf` and the memory engines record no thread states or events), dragging or scrolling to zoom
the timeline (keys only), and
allocation, lock-contention and I/O views beyond the event list.

## Known deviations from the reference
(v6, OBS-0113 addendum) Its total time leaves out threads the
recorder has neither samples nor waiting events for (in practice the JVM's own reference handler,
finalizer and recorder threads), whose idle waiting put `Object.wait` at the top of the reference's
method list under total time; Ferris IDEA's list starts with the program's own threads (IMP-0558).
Profiles come from the operating system's sampler and Python's standard profiler instead of a
bundled agent, so nothing needs to be installed or granted, and a result is a readable JSON file
in the project that agents read through MCP (IMP-0043). Python is profiled deterministically
(cProfile) rather than by sampling, which adds overhead to call-heavy code. The process list is read
once when the picker opens and does not reorder under the pointer (IMP-0387). Compared with the reference's window in OBS-0029
from the specification and MCP; no profile recorded there on Ferris IDEA's side, Ferris IDEA's window not yet.
(v5) Compared with the reference's Java profiler in OBS-0113: like the reference, frames outside the
project are set apart rather than hidden; Ferris IDEA also filters them on request (behaviour 12), for
agents too. The costs next to the lines are hidden as soon as the file's text differs from the one
profiled, so a cost never stands next to a line it was not measured on (behaviour 10); whether the
reference keeps them after an edit was not observed. The flame graph keeps callers above callees.
(v9) Like the reference's, the time choice also offers the memory allocations of the same
recording (behaviour 13); line costs in the gutter stay on CPU time under it, and agents read the
allocations through `profile_recording` (behaviour 20). A separate memory profile (SPEC-0250)
remains for heap snapshots.
(v8) Like the reference's, the event types are listed by category with each event's properties
and stack (behaviour 18); the time-ordered Events view stays on the events that explain time, other
types keep their first 200 events each, and values that may hold secrets are hidden, where the
reference shows environment variables, system properties and other processes' command lines in
full (IMP-0607).
(v7) Like the reference's, the timeline zooms and draws the CPU load above the threads (behaviour
14); it zooms with keys rather than the pointer, and agents read any part of it (behaviour 17).
(v6) The reference's timeline, events and choice of CPU or total time (OBS-0113 P2) are behaviours
13–15 for Java profiles. Total time is built from the JDK's own waiting events and the samples
rather than from a wall-clock sampler, so a wait shorter than the recorder's threshold counts as
running; the derivation is stated (behaviour 13) and the same numbers reach agents (behaviour 16).

## Gaps found side by side (OBS-0029, v4; planned, not built)
Open `.jfr` and `.hprof` files; thread dump; live CPU and memory charts. (Timeline per thread,
events and CPU versus total time: v6, behaviours 13–15.)
