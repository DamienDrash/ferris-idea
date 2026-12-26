# SPEC-0326: Mobile core, iOS and Android clients (M17.2, M17.3)

- **Version:** 15.2 · **Date:** 2026-12-24 (v15.2: the views of behaviour 97 have **Fetch** and forget a
  token too, behaviour 89 names what the platform's check does not see, AK-93 to AK-95); 2026-12-24 (v15.1:
  the time limit of the Markdown preview counts processor
  time, behaviour 78 and AK-71); 2026-12-23 (v15: the M17.3 slice Git over HTTPS of behaviour 48 in the core:
  clone, status, commit, fetch, pull and push for projects on the phone, behaviours 87–97 and AK-81 to
  AK-92); 2026-12-22 (v14: what the hand test on an iPhone of 2026-12-22 found: a run is
  followed on after a break, the host's errors are no lost connection, what is covered is not read out, the
  caret stays above the keyboard, behaviours 82–86 and AK-76 to AK-80); 2026-12-22 (v13: the M17.3 slice Markdown preview of behaviour 48,
  behaviours 76–81 and AK-70 to AK-75); 2026-12-22 (v12.1: an agent another device started is listed without
  its words and waits for nobody here; the last message of a working agent is read each time;
  behaviour 70, AK-69); 2026-12-22 (v12: agents from the phone in the core, behaviours 70–75 and
  AK-64 to AK-68; the views of both apps follow); 2026-12-16 (v11: the M17.3 slice SQLite and a SQL console of
  behaviour 48, behaviours 66–69 and AK-60 to AK-63; v10 2026-12-16: part of the rest of M17.2, behaviours 62–65 and
  AK-57 to AK-59: the host's notices and the problems of the open file on the phone, in both apps;
  v9 2026-12-16: the Android app's screens for the local mode,
  behaviours 59–61 and AK-55 and AK-56, the same as the iOS app's of v8;
  v8 2026-12-16: the iOS app's screens for the local mode,
  behaviours 54–58 and AK-52 to AK-54: projects on the iPhone named and created through the core,
  files, the editor with find and replace and the local history, search and replace in files, Run
  only as the way to a paired computer, and the local self-test;
  v7 2026-12-14: the second slice of the local mode in the core,
  behaviours 49–53 and AK-47 to AK-51: finding files by name, find and replace in the editor,
  replace in chosen files, copying a file and deleting a folder with its files, all into the local
  history; the Project Owner's decision of 2026-12-14 that iOS runs no user code in v1,
  behaviour 48;
  v6 2026-12-14: the local mode "Ferris IDEA Lite" of M17.3, first
  slice in the core, behaviours 41–47 and AK-41 to AK-46: a project folder on the phone, files,
  editing with undo, search and a local history, offline; the plan and the rules for the later
  slices, behaviour 48;
  v5 2026-12-04: the third slice of M17.2, behaviours 29–40 and
  AK-30 to AK-40: a terminal on the host, test runs with their results, branches, fetch, pull and
  push, and debugging a run configuration with breakpoints, stepping and variables;
  v4 2026-11-24: the second slice of M17.2, behaviours 14–28 and
  AK-16 to AK-29: the host's folder instead of typing it, resuming after the app was suspended,
  editing with undo and conflict detection, search, runs, Git status and commit, a size limit
  while a stream arrives, QR pairing with the camera; v1 2026-11-09; v2: no retry after pairing, behaviour 6,
  because the host now confirms storing the device before the phone pins it, SPEC-0321 v4
  behaviour 17; v3: Android app with a Keystore vault, behaviours 10–13, AK-12 to AK-15;
  `RemoteProject.close` renamed to `disconnect`)
- **Sources:** [`ADR-0029`](../adr/0029-mobile-rust-core-native-ui.md), [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md),
  [`ADR-0026`](../adr/0026-session-protocol-window-and-serve.md), SPEC-0317, SPEC-0318, SPEC-0321,
  SPEC-0324 and the Project Owner's order of 2026-11-09 and decision of the same evening (Android
  only as an APK for now, remote mode only), and his order of 2026-11-24 to make the apps usable
  for real remote work (v4), and his plan of 2026-12-04 for M17.2 (terminal, tests, Git write,
  debugging; v5), and ROADMAP M17.3 (v6), and his decision of 2026-12-14 on running code on iOS (v7) (`GEN`). Apple App Review Guideline 2.5.2, re-read in
  the original on 2026-12-14 as ADR-0029 asks before M17.3 (`DOC`, facts only). The Debug Adapter Protocol specification (`DOC`, facts only). AVFoundation and CameraX documentation (`DOC`, facts only);
  ZXing core 3.5.3 (Apache-2.0, `OSS`) decodes QR codes on Android. Apple Keychain and Android Keystore documentation (`DOC`, facts only). No
  observation of the reference is needed: mobile apps are Ferris IDEA's own scope.
- **Feature matrix rows:** M17 (no reference counterpart)

## Purpose

From a phone, pair with a machine running `ferris-idea serve --pair <folder>`, list the project's files
and read one, over the same encrypted channel and session protocol as the desktop window.
**v4:** and work on it: edit and save files, search, run a configuration and follow its output,
see the Git status and commit, and carry on where the app left off after the phone suspended it.
**v6:** without any host, work on a project folder on the phone itself (the local mode, "Ferris IDEA
Lite", M17.3): create, rename and delete files, edit with undo, save without losing another app's
change, search, and get back what a save or delete replaced from a local history; offline.
**v8:** the iPhone app shows the local mode: projects on the phone beside the paired computers.
**v5:** and do the rest of a remote working day: type in a terminal on the host, run tests and read
their results, switch, create and delete branches, fetch, pull and push, and debug a run
configuration: breakpoints, continue, step, pause, stop, the stack and its variables.

## Behaviour

### Core (`crates/mobile`)

1. The address is `host:port`, `host` (port 47100), `[ipv6]:port` or any of these after `paired://`.
   Anything else is refused and named. `…@ssh` is refused with the reason: a phone has no `ssh`.
   [ADR-0029 §5]
2. Pairing takes a code or an `ferris-idea-pair://` link. With a link, the host's key must equal the
   link's before any digits exist (SPEC-0324 behaviour 3). The six digits and the host's fingerprint
   are shown; only the user's confirmation, and then the host's, stores the pin. Declining stores
   nothing. [ADR-0025 §2]
3. An address already paired is refused until it is forgotten; a pin is never replaced in passing.
4. The device's key and the pins go only through `SecretVault`, which the app implements with the
   platform store. A stored key that cannot be read is an error and is not replaced. A vault failure
   stops the operation and names the status, never a value. [ADR-0029 §4, ADR-0025 §3a]
5. A later connection uses the pinned key. Another key is refused and reported as a changed key.
6. A pin is stored only after the host said it stored this device with its rights (SPEC-0321 v4
   behaviour 17), so a connection right after pairing is accepted and a refusal is reported at
   once, also right after pairing. (v1 retried for 30 seconds because the host answered before
   storing.) [GEN]
7. Opening needs the folder the host serves (SPEC-0324 behaviour 2). Listing uses `fs.list`, reading
   `fs.stat` and `fs.read`; paths are checked on both sides. Only regular files open, up to 8 MiB,
   checked before reading. A file that is not UTF-8 reports its size and no text. No method is added
   to the session protocol. Ending the session is `disconnect`, not `close`: in Kotlin `close` is
   `AutoCloseable`'s and frees the object, and the bindings would not compile.
8. The rights are the host's grant; the slice uses only `view`.

### iOS app (`mobile/ios`)

9. SwiftUI: pair, compare digits, open a project, browse folders, read a file. Blocking calls run off
   the main thread. The Keychain entry uses `kSecAttrAccessibleWhenUnlockedThisDeviceOnly` and is not
   synchronized. A debug build only has a self-test driven by `FERRIS_IDEA_SELFTEST_*`, which confirms
   digits by itself and prints them so `scripts/mobile-selftest.py` can compare them with the host's;
   a release build contains none of it.

### Android app (`mobile/android`)

10. Jetpack Compose, the same screens and steps as behaviour 9; a back gesture goes one step back
    (file, folder, project, pairing, which it declines). Core calls run on the IO dispatcher; a call
    that only reads state the session lock guards (the project's root) is read once off the main
    thread. Generated Kotlin bindings (UniFFI) and the arm64 core are compiled into the APK; only
    `arm64-v8a` is built. Minimum Android 9 (API 28).
11. **Vault:** one AES-256 key created in the Android Keystore, GCM only, randomized encryption,
    usable only while the device is unlocked, in StrongBox where the device has it, otherwise the
    Keystore's default. It never leaves the Keystore. Each value is stored as
    `format byte · 12-byte IV · ciphertext and tag` in the app's `noBackupFilesDir`, with the value's
    name as associated data, so a file moved to another name fails. Writes go to a temporary file
    and are renamed. A file whose key is gone or that fails to decrypt is an error and stays on disk
    (behaviour 4). Not chosen: user authentication per use, which a device without a screen lock
    cannot create and which would ask on every connection (the iOS reasoning in ADR-0029 §4).
    [ADR-0029 §4, ADR-0025 §3a]
12. **No backups:** `allowBackup` off, no full-backup content, and data-extraction rules that exclude
    every domain from cloud backup and device transfer. A release build sets `FLAG_SECURE`, so
    project files stay out of screenshots and the recent-apps preview; a debug build allows
    screenshots for the self-test. No cleartext traffic. Only the `INTERNET` permission.
13. **Builds:** `scripts/build-mobile.sh android-apk` builds a debug APK and an unsigned, minified
    release APK. A debug APK is signed with a throwaway key made per build in a private temp folder
    and deleted at exit, never with the shared `~/.android/debug.keystore`; the same key signs a
    copy of the release APK only so that an emulator can install it. No key enters the repository.
    The debug build's self-test reads its inputs from intent extras and logs `SELFTEST` lines;
    `scripts/mobile-selftest.py --android` reaches the host's loopback listener at `10.0.2.2`. The
    release source set has a stub without any self-test code.

### Second slice (v4)

Every operation below is an existing session method of the host (SPEC-0317, SPEC-0318) on the
paired channel of behaviour 5: encrypted and authenticated end to end with the pinned key, never a
second path (ADR-0025). The host checks the device's right on every request (SPEC-0324, M16.3);
the app greys out what the session's rights lack, but only the host's check counts.

| Operation | Methods | Right |
|---|---|---|
| Folder, list, read, search, Git status, run configurations | `session.hello`, `fs.*` reads, `doc.open`, `search.text`, `git.status`, `run.configs` | `view` |
| Edit, save | `doc.edit`, `doc.save` | `edit` |
| Start, follow and stop a run | `run.start`, `run.attach`, `run.list`, `run.stop` | `run` (`run.list`: `view`) |
| Commit | `git.commit` | `vcs-write` |

14. **The host's folder, not a typed one.** A paired device may leave `project` empty in
    `session.hello`; the host then opens the one folder it serves, and the answer's `root` names it.
    A window over SSH still names its folder, and a backend without a fixed folder still refuses a
    device (SPEC-0324 behaviour 2 is unchanged: a device reaches that one folder and no other).
    The core remembers the last root of each host next to its pin (not a secret), so the list of
    paired hosts shows it before connecting. The apps no longer ask for a folder. [GEN, ADR-0025 §4]
15. **Resuming after a suspension.** `RemoteProject.reconnect()` checks the connection with a ping
    (5 s). When it is gone, the core reads this device's key from the vault again (the project never
    keeps it), connects to the pinned key and sends `session.resume` with the session's token and
    the last sequence it saw. The host replays what was missed, edits in flight are sent again and
    applied once, and the answer is `resumed`. The token lives only in memory: an app the system
    ended opens a new session. When the host no longer has the session (its reattach time, 10
    minutes by default, has passed, or the host restarted), a new session is opened and each open
    editor is reconciled as in SPEC-0317 behaviour 15: a file unchanged on the host carries the
    phone's edits over; otherwise the phone's text stays as an unsaved local version, named in the
    answer `reopened`. A changed key is refused as in behaviour 5, and nothing is sent. The apps call
    `reconnect` when they return to the foreground and when a call reports a lost connection.
    [ADR-0026 §7, ADR-0025 §3]
16. **Editing.** `open_editor(path)` opens a document with `doc.open`, after `fs.stat` showed a
    regular file of at most 8 MiB; a file that is not UTF-8 is refused as not text. Without `edit`
    the editor is read-only. `set_text` sends the difference to the last text as one replacement
    (`doc.edit`); the apps call it when typing pauses for half a second, before saving and before
    leaving the editor. Changes of other clients of the same document arrive through the session and
    show after `refresh`. Closing the editor closes the document; the apps ask first when it has
    unsaved changes.
17. **Saving and conflicts.** `save(false)` saves through `doc.save` without overwriting: when the
    host's file changed since it was loaded, nothing is written and the answer is `conflict`. The
    user then chooses **Overwrite** (`save(true)`), **Reload** or **Cancel**. Reload closes and opens
    the document again, so the editor shows the host's file; when another client still has unsaved
    changes in it, those stay and the answer says so. Nothing is written by a reload. [GEN]
18. **Undo.** The core keeps the undo history of each editor: each `set_text` is one step, up to
    100 steps; `undo` and `redo` send the step back as an edit. A reload is a step too, so undo
    brings the phone's text back as an unsaved change. When another client changed the document
    since the last step, the history is cleared and undo says so instead of overwriting their
    change. [GEN]
19. **Search.** `search(query, regex, case_sensitive)` runs `search.text` on the host with at most
    500 matches; the answer lists the files with line, column and the line's text, and whether it
    was cut. A match opens the file in the editor. Unsaved text of open documents is searched, as
    on the desktop.
20. **Runs.** `run_configurations()` lists the host's configurations and whether the host trusts
    the project. `start_run(name)` starts one; the host refuses it for an untrusted project, and the
    app never trusts a project on the host (`run.trust` is not offered: trusting project code is a
    decision at the host). `RemoteRun.output(wait_ms)` returns what arrived on standard output and
    error since the last call and, once the run ended, its exit code (`run.list`). After a resume it
    attaches again from the offsets it has (`run.attach`), so nothing is shown twice or lost. `stop`
    ends it. The app keeps the last 1 MiB of output.
21. **Git.** `git_status()` returns the branch and each changed file with its staged and unstaged
    kind. `commit(message, paths)` commits the named files (all changes when none are named) with
    `git.commit`; hooks run only for a project the host trusts (SPEC-0318 behaviour 5). The answer
    is the new commit's short id. Push, pull and branches are not offered from the phone in this
    slice.
22. **A size limit while a stream arrives.** The core's connection buffers at most 8 MiB per stream
    and 16 MiB across all streams. A stream that passes either limit is ended on the phone at once:
    its bytes are dropped, it gets no more credit, so the host's sender stops after the credit it
    had (`ADR-0026` §9), and its reader gets `too_large`. A file that arrives larger than allowed is
    reported as too large, whatever the host announced. The desktop window is unchanged.
    [ADR-0025 SEC-14]
23. **No new MCP tool.** The apps add no function to the host; each operation is a session method
    whose desktop counterparts already have MCP tools (`search_in_files`, the run and Git tools).
    The apps themselves have no MCP server (ADR-0029). [ADR-0008]

### iOS app, second slice (v4)

24. The paired list shows each host's folder; opening needs no typing. A project has four tabs:
    **Files**, **Search**, **Run**, **Git**. The editor is a monospaced text view with **Save**,
    **Undo** and **Redo**; a conflict asks **Overwrite**, **Reload** or **Cancel**. When the scene
    becomes active again the app calls `reconnect` and says when it reopened instead of resumed.
25. **QR camera:** **Scan QR code** opens the camera (AVFoundation, QR only) with
    `NSCameraUsageDescription`; the camera runs only while the scanner is shown. Only a text that
    the core accepts as a pairing link (`pairing_link_from_scan`, `ferris-idea-pair://v1/…`) closes
    the scanner and starts pairing by link (behaviour 2, the key must match); anything else is
    ignored. Without camera permission the app says so and the code field stays.

### Android app, second slice (v4)

26. The same screens and steps as behaviours 24 and 25 in Compose; returning to the foreground
    (`ON_START`) calls `reconnect`. A back gesture leaves the editor only after asking about unsaved
    changes.
27. **QR camera:** CameraX preview and image analysis with ZXing core (QR only, on the device, no
    network, no Google Play services). The `CAMERA` permission is requested only when the scanner
    opens; it is the app's second permission besides `INTERNET`. The same link filter as behaviour
    25.
28. **Self-tests:** the debug self-tests of both apps (behaviours 9 and 13) go on after reading a
    file: they open without typing a folder, search, edit and save a file, check that a change
    made on the host meanwhile is reported as a conflict, and resume after the connection was
    dropped. `scripts/mobile-selftest.py` checks the saved file on the host.

### Third slice (v5)

As in the second slice, every operation is an existing session method of the host on the paired
channel, the host checks the device's right on every request, and no method is added to the session
protocol and no MCP tool to the host (behaviour 23). The app greys out what the rights lack.

| Operation | Methods | Right |
|---|---|---|
| Open, type in, resize and close a terminal; read it again after a resume | `term.open`, `term.attach`, `term.resize`, `term.close` | `run` |
| Run tests, also the test at a line | `run.start` (`name` or `context`), `run.attach`, `run.list`, `run.stop` | `run` |
| Branches | `git.branches` | `view` |
| Switch, create, delete a branch; fetch; pull | `git.checkout`, `git.delete_branch`, `git.fetch`, `git.pull` | `vcs-write` |
| Push | `git.push` | `push` |
| Debug a run configuration | `dap.plan`, `dap.start`, `dap.attach`, `dap.stop` | `debug` |

29. **Terminal.** `open_terminal(cols, rows)` opens a shell on the host in the project folder with
    `term.open` and `TERM=dumb`, so the shell sends few control sequences. `RemoteTerminal.read(wait_ms)`
    returns what arrived since the last call as text: CSI, OSC and other escape sequences are removed,
    `\r\n` is a line break, a carriage return alone and a backspace act on the current line; a
    character split across two reads is kept until it is complete. Once the shell ended, `read`
    says so with its exit code. `write(text)` types text; `key(k)` sends Enter, Tab, Escape, Ctrl-C,
    Ctrl-D, the arrows, Home and End as the bytes a terminal sends. `resize(cols, rows)` and
    `close_shell()` (not `close`, behaviour 7). The core keeps the last 1 MiB of the terminal's
    text, cut at a line start, and hands the app the whole text when it changed. Full-screen programs (an editor,
    `top`) are not usable in this slice: there is no screen emulation on the phone. [GEN]
30. **The terminal across a resume.** The terminal belongs to the session: a resumed session
    (behaviour 15) attaches again with `term.attach` from the last byte it read, so nothing is shown
    twice or lost, and what was typed while the connection was gone is sent once after the attach.
    When the host opened a new session, the terminal has ended with the old one and `read` says so.
    Ending the session or closing the terminal ends the shell on the host. [ADR-0026 §7]
31. **Tests.** `run_configurations()` also names the configurations of kind `test`. A test run is
    a run (behaviour 20); in addition the core keeps the host's test report of each run, which
    arrives as the `run.event` notification `tests` once the run ended, also when it was replayed
    after a resume. `RemoteRun.test_report()` returns it, if there is one: the counts (tests,
    passed, failed, errors, skipped) and the tests in report order, each with its suite path,
    name, status, duration and failure message, at most 2000 tests and 4 KiB of message each, and
    whether that cut the list.
    `start_run_at(path, line)` runs the test or run marker at a line of a file (`run.start` with
    `context`), as the gutter of the desktop does; a line without one is reported as such. [GEN]
32. **Branches.** `git_branches()` lists the local and the remote branches, which one is current
    (none while HEAD is detached) and the short id each points at. `checkout(name)` switches to a
    local branch, or creates a local one tracking a remote branch of that name;
    `create_branch(name)` creates a branch at HEAD and switches to it; `delete_branch(name)`
    deletes a local branch the way the host's Git does without force: an unmerged branch is
    refused with the host's message, and, as it starts a `git` process, only in a trusted project
    (behaviour 33). A dirty working tree that blocks a switch is the host's refusal, shown as it
    is. [GEN]
33. **Fetch, pull, push.** `fetch()` and `pull(rebase)` need `vcs-write`; `push()` needs `push`,
    pushes the current branch to its upstream and sets the upstream when there is none. The
    phone offers no force push, no tag push and no choice of remote. The host's own Git
    credentials are used on the host; the phone never sees, asks for or stores a credential. Each
    answer is the host's summary (what was fetched, pulled or pushed, or why not). Like every Git
    operation that starts a `git` process, these need a project the host trusts (SPEC-0318
    behaviour 39); the phone never trusts one (behaviour 20). [ADR-0025, SEC-1]
34. **Debugging.** `start_debug(name, breakpoints)` debugs a run configuration on the host: the core
    asks `dap.plan` for what the configuration means there, starts the adapter with `dap.start`
    (the host refuses an untrusted project), and speaks the Debug Adapter Protocol itself on the
    session stream it gets: `initialize`, `launch` with the plan's program, arguments, folder and
    environment, the breakpoints, `configurationDone`. This slice debugs Python (`debugpy`) and
    native programs (`lldb-dap`); for any other kind the answer names the kind and that it is
    debugged from the desktop for now. Breakpoints are `(path, line)` in the project; the core
    maps them to the host's absolute paths and back, and a frame outside the project shows its
    host path and does not open. [DOC, GEN]
35. **Debug control.** `RemoteDebug.state(wait_ms)` returns the session's state (running,
    stopped with the reason, the thread and its stack, or ended with the exit code) and the
    program's output since the last call. `resume()`, `step_over()`, `step_into()`, `step_out()`
    and `pause()` act on the stopped (or, for pause, running) thread; `stop()` ends the debuggee
    and the adapter (`disconnect`, then `dap.stop`). `set_breakpoints(path, lines)` replaces the
    breakpoints of one file and returns which the adapter verified. A request the adapter does
    not answer in 30 seconds fails and names the request. [DOC]
36. **Variables.** `variables(frame)` returns the scopes of a stack frame with their variables;
    `children(reference)` the members of a structured value. Each value is the adapter's display
    text, cut to 1000 characters; the phone neither changes values nor evaluates expressions in
    this slice. [DOC, GEN]
37. **Debugging across a resume.** After a resumed session the core attaches again with
    `dap.attach` from the last byte it read and sends again the part of its own messages the host
    says the adapter has not got (`received`), so no request or event is lost or doubled. When
    the host opened a new session, the debug session has ended with the old one and `state` says
    so. [ADR-0026 §7, SPEC-0322 behaviour 7]
38. **Limits.** A terminal, a run and a debug session are streams of the connection, so the size
    limit of behaviour 22 holds for each. A DAP message over 8 MiB ends the debug session with
    `too_large`. [ADR-0025 SEC-14]

### iOS and Android apps, third slice (v5)

39. A project gets two more tabs, **Terminal** and **Debug**, beside **Files**, **Search**,
    **Run** and **Git**. Terminal: the text, an input line that sends on Return, and keys for Tab,
    Ctrl-C, Ctrl-D, Escape and the arrows. Run: test configurations are marked; a finished test
    run shows the counts and the failed tests first, each opening its message. Git: the branch list
    with **Switch**, **New branch**, **Delete** (asked first), and **Fetch**, **Pull**, **Push**,
    each disabled without its right. Debug: name a project file and the lines of its breakpoints,
    choose a configuration and start; while stopped the stack, the variables of the chosen
    frame (expandable) and **Continue**, **Step Over**, **Step Into**, **Step Out**; while running
    **Pause**; always **Stop**. Every call runs off the main thread; a lost connection calls
    `reconnect` as in behaviours 24 and 26.
40. **Self-tests:** the debug self-tests of both apps (behaviour 28) go on: they open a terminal,
    type a command and read its output, run a test configuration and read its counts, create and
    switch a branch, push it to a bare repository on the host, and debug a Python configuration
    to a breakpoint, read a variable, step over and continue to its end. `scripts/mobile-selftest.py`
    prepares the project (a test configuration, a Python file, a bare remote), trusts it on the
    host before the app connects, and checks on the host that the branch arrived in the remote.

### Local mode, first slice (v6)

The local mode ("Ferris IDEA Lite", M17.3) needs no host and no network: everything below runs in
the core on the phone's own storage and makes no connection. It does not depend on the remote
mode and the remote mode does not depend on it. The records are the remote mode's (`RemoteEntry`,
`RemoteFile`, `SearchResult`, `SaveOutcome`), so the apps show both with the same views.

41. **A project folder on the phone.** `open_local_project(root, state_dir)` opens `root`, a folder
    the app keeps in its own storage (on iOS below the app's Documents, on Android below its
    files folder), and keeps the project's local history in `state_dir`, another folder of the
    app. `state_dir` inside the project is refused, so the history never ends up in the project,
    its search or its Git. Every project path is relative to `root`: an absolute path, `..`, a
    backslash or NUL is refused, and so is a path any part of which is a symbolic link; a link
    is listed as a link and never followed, so nothing outside `root` is read or written. Only
    the user's own files are concerned, so there are no rights. [ADR-0025 SEC-1, GEN]
42. **Files.** `list(path)` lists a folder, folders first, then by name. `read_file(path)` reads a
    regular file up to 8 MiB, checked before reading; a file that is not UTF-8 reports its size
    and no text (behaviour 7). `create_file` and `create_folder` refuse an existing name.
    `rename(from, to)` refuses an existing target and takes the file's local history along.
    `delete(path)` deletes a file after its content went to the local history, or an empty
    folder; a folder with files is refused, the project folder itself too. A file is written to
    a new file beside it, synced and renamed over it, so a crash leaves the old or the new
    content, never a part. [GEN]
43. **Editing.** `open_editor(path)` opens a UTF-8 file. The editor keeps the text and an undo
    history with the limits of the remote editor (100 steps, 32 MiB): `set_text` is one step,
    `undo`, `redo`, `can_undo`, `can_redo`; `is_modified` compares with the file as loaded or last
    saved. `save(overwrite)` writes the text; when the file changed or vanished since it was loaded
    (another app, a file sync), the save is a `Conflict` and writes nothing unless `overwrite`.
    `reload()` shows the file as it is now, and the editor's text becomes an undo step, as in
    behaviour 17. [GEN]
44. **Local history.** Before a save replaces a file's content, and before a file is deleted, the
    old content is kept as a version of the file, unless the newest version already holds it.
    `local_history(path)` lists the versions newest first with time, size and reason (save or
    delete); `history_text(id)` returns one; `LocalEditor.restore(id)` shows a version of the
    editor's own file as an undo step, which a save then writes. The history keeps at most 50
    versions per file and 64 MiB per project, dropping the oldest first. It lives in
    `state_dir/history` (an index and one file per version, each written as in behaviour 42) and
    survives the app. A damaged index is reported with its file and left in place, as a damaged
    key is (behaviour 4); the project then does not open rather than lose the history. [GEN]
45. **Search.** `search(query, case_sensitive)` finds the literal text in the project's saved
    UTF-8 files up to 8 MiB, with line, column and length in characters, in path order. Folders
    named `.git` and links are skipped; files not read (not text, too large, unreadable) are
    counted in `not_searched`. It stops at 1000 matches or 20,000 files read and then says it
    was cut. Regular expressions are not in this slice: the core takes no new dependency for
    them here. An open editor's unsaved text is not searched; the app saves first or searches
    the editor's text itself. [GEN]
46. **Offline and private.** The local mode sends nothing anywhere and asks for no permission. A
    project and its history stay in the app's storage; whether the platform backs them up is
    the platform's setting for app documents (iOS) or excluded as in behaviour 12 (Android).
    [ADR-0007, GEN]
47. **Errors.** A refused path and a failure of the phone's storage are `MobileError::Local` with
    the path and the reason; a folder, a too large or non-text file are the existing errors of
    behaviour 7. [GEN]
48. **Later slices of M17.3, and their rules.** Each is a slice of its own, with its new
    dependency landing before the code that uses it (AGENTS.md rule 14):
    - **Highlighting** with grammars compiled into the app; nothing is downloaded.
    - **Markdown preview**, rendered by the core into structured blocks the native views show,
      never as HTML with scripts; images from the network are not loaded, they show as links.
    - **SQLite and a SQL console** on database files inside the project only, the SQLite library
      compiled into the app.
    - **Git over HTTPS:** clone, fetch, pull, commit and push in the core. Only `https://` remotes
      with the platform's certificate checks; plain `http://`, `git://` and SSH are refused. The
      credential (a token) is asked once and stored only in the platform keychain through
      `SecretVault`, under the remote's host; never in a file, the repository's configuration,
      a log or an answer. [ADR-0025, SEC-1]
    - **Running code.** On Android, interpreters ship inside the app; none is downloaded at run
      time (ADR-0029). On iOS, only an interpreter compiled into the app, running only code the
      user wrote or opened in the project, with its source viewable and editable, and no
      packages downloaded. Guideline 2.5.2, re-read on 2026-12-14, still forbids executing code
      that changes the app's features and allows downloaded code only for apps that teach or let
      students test code; whether a general development tool running the user's own code fits
      remains App Review's decision. Running code on iOS is therefore built only after the
      Project Owner decides it, and never in a build submitted without that decision.
      [ADR-0029, DOC]
      **v7, the project owner's decision of 2026-12-14:** on iOS, v1 executes no user code: no interpreter is
      built into the app, and none is downloaded. The local mode on iOS offers the editor
      features only (files, editing, search and replace, local history, and the later
      highlighting, Markdown preview and Git); running code goes through the remote mode on a
      paired host (runs, tests and debugging of v4 and v5). The iOS app shows "Run" in a local
      project only as the way to a paired host, never as a local run. Android keeps bundled
      interpreters as planned, in a slice of its own. [ADR-0029 v2]

### Local mode, second slice (v7)

Everything below runs in the core on the phone's own storage, like behaviours 41 to 47, and makes
no connection. Every path goes through behaviour 41: relative, inside the project, no link.

49. **Find a file by name.** `find_files(query)` lists the project's files whose path holds the
    letters of `query` in order, ignoring case: first those whose name starts with `query`, then
    those whose name holds it, then those whose path holds it, then those whose name holds its
    letters in order, then the rest; within a group the shorter path first, then by path. At most
    100 are returned. Folders named `.git` and links are skipped; after 20,000 files it stops and
    says it was cut. An empty query finds nothing. Nothing is read from the files. [GEN]
50. **Find and replace in the editor.** `LocalEditor.find(query, case_sensitive)` returns the
    matches in the editor's text, as search does (behaviour 45: line, column and length in
    characters, at most 1000). `replace_all(query, replacement, case_sensitive)` replaces every
    match as one undo step and returns how many; nothing is saved. A query matches within a
    line; a query with a line break matches nothing. [GEN]
51. **Replace in chosen files.** `replace_in_files(paths, query, replacement, case_sensitive)`
    replaces every match in the saved files the user chose, usually from a search's result, at
    most 1000 files. First every file is checked: a file that is not a UTF-8 text file, is too
    large or would become too large (8 MiB) stops the replace before anything is written. Then
    each file with a match is written as in behaviour 42, its old content kept in the local
    history with the reason "replace". It returns the number of files changed and of
    replacements. An editor open on a changed file reports a conflict at its next save
    (behaviour 43). A failure of the phone's storage stops with its error; the files changed
    before it stay changed, their old content in the history. [GEN]
52. **Copy a file.** `copy_file(from, to)` copies a regular file up to 8 MiB to a new path in an
    existing folder; an existing target is refused, a folder or link as source too. A copy that
    fails is removed. [GEN]
53. **Delete a folder with its files.** `delete_folder(path)` deletes a folder and everything in
    it, each file's content kept in the local history first (reason "delete"), so it can be
    restored as in behaviour 44. Links inside are removed, never followed. Before anything is
    deleted, a file over 8 MiB, more than 20,000 entries or more than the history's 64 MiB in
    all refuse the whole delete, so no content is lost without a version. The project folder
    itself is refused. [GEN]

### Local mode in the iOS app (v8)

The iOS app shows the local mode of behaviours 41 to 53. Every call into the core runs off the main
thread, as in behaviour 9; nothing here makes a connection or asks for a permission (behaviour 46).

54. **Projects on the iPhone.** The start screen lists, under **On this iPhone**, the local
    projects beside the paired computers, and creates a new one by name. The core names, creates
    and opens them, so a name never reaches outside the app's folders:
    `local_project_name_problem(name)` refuses an empty name, more than 100 characters, a leading
    dot, a leading or trailing space, `/`, `\`, `:` and control characters;
    `create_local_project(projects, name)` refuses an existing name; `local_projects(projects)`
    lists the folders whose names a project could have, by name ignoring case, without files and
    links; `open_named_local_project(projects, states, name)` opens `projects/name` with its local
    history in `states/name` (behaviour 41) and refuses a link or a file in its place. On iOS
    `projects` is `Documents/Projects` and `states` is `Library/Application Support/LocalHistory`,
    so the history is never in a project. [ADR-0025 SEC-1, GEN]
55. **A local project** has three tabs: **Files**, **Search** and **Run**. Files: the folder's
    entries, folders first (behaviour 42); **New file** and **New folder**; on each entry
    **Rename** and **Delete**, on a file also **Copy**; delete asks first and says that every
    deleted file stays in the local history, a folder going with its files (behaviour 53); a link
    is shown as a link and not opened. At the project's top, a search field finds a file by name
    (behaviour 49). **Close** goes back to the start screen. Run says that the iPhone app runs no
    code and leads to the paired computers (behaviour 48, v7 decision). [GEN]
56. **Search** finds the literal text with or without case (behaviour 45) and opens a match in the
    editor; **Replace all** replaces in the files found, after asking, and reports the files and
    replacements (behaviour 51). [GEN]
57. **The editor** is the remote editor's (behaviour 24): a monospaced text, **Undo**, **Redo**,
    **Save**; a file another app changed or removed is a conflict that asks **Overwrite**,
    **Reload** or **Cancel** (behaviour 43); leaving with unsaved changes asks **Save**, **Discard**
    or **Cancel**. **Find and replace** shows the matches and replaces all as one undo step,
    unsaved (behaviour 50). **Local history** lists the file's versions newest first with time,
    size and reason; choosing one shows it as an unsaved, undoable step (behaviour 44). A file that
    is not text shows its size. [GEN]
58. **Self-test.** The debug build's self-test, started with `FERRIS_IDEA_SELFTEST_LOCAL=<name>`
    and without a host, creates the project through the start screen's model, creates a folder and
    a file, saves, replaces all, restores a version from the local history, reports a change made
    by another app as a conflict and reloads it, searches, finds the file by name, copies, renames,
    replaces in a chosen file and deletes the folder into the history.
    `scripts/mobile-selftest.py --local <simulator>` checks its lines and the files in the app's
    container, then removes the throwaway project and its history. A release build contains none of
    it (behaviour 9). [GEN]

### Local mode in the Android app (v9)

59. **Projects on the phone.** The start screen lists, under **On this phone**, the local projects
    beside the paired computers and creates a new one by name, through the core functions of
    behaviour 54. `projects` is `files/Projects` and `states` is `files/LocalHistory` in the app's
    files folder, which the backup and transfer rules of behaviour 12 already exclude. [GEN]
60. **A local project** has the screens and steps of behaviours 55 to 57 in Compose: **Files**
    (new file and folder; **Rename**, **Copy** and **Delete** from each entry's menu, delete asked
    first; a link shown and not opened; finding a file by name at the project's top), **Search**
    (with **Replace all** in the files found, asked first) and **Run**, and the editor with
    **Undo**, **Redo**, **Save**, the conflict question, **Find and replace** and **Local
    history**. Run says that this version runs no code on the phone and leads to the paired
    computers; running code on Android stays a slice of its own (behaviour 48). A back gesture goes
    one step back: editor (asking about unsaved changes), tab, folder, then the start screen.
    Core calls run on the IO dispatcher. [GEN]
61. **Self-test.** The debug build's self-test with the intent extra `selftest_local=<name>` takes
    the steps of behaviour 58 without a host and logs `SELFTEST` lines;
    `scripts/mobile-selftest.py --local --android <serial>` checks them and the files in the app's
    files folder (`run-as`, debug builds only), then removes the throwaway project and its
    history. The release source set's stub has none of it (behaviour 13). [GEN]

### SQLite and a SQL console in the local mode (v11)

The slice of behaviour 48: database files inside the project only, the SQLite library compiled
into the app (the workspace's `rusqlite` with its bundled SQLite; nothing comes from the phone's
system or is downloaded).

66. **Database files.** `LocalProject.create_database(path)` creates an empty file, which SQLite
    makes a database on its first change; an existing file is refused.
    `open_database(path, writable)` opens a file under the rules of behaviour 41 (inside the
    project, no link, no `..`); a folder is `NotAFile`, and a file that is neither empty nor
    starts with SQLite's header is refused before SQLite reads it. The path is a file name,
    never a URI with options. The apps treat files ending in `.db`, `.sqlite` or `.sqlite3`
    (any case) as databases (`is_database_name`); a new database gets `.db` when its name has
    none of them. [GEN]
67. **Read-only until allowed; nothing outside the project.** A database opens read-only; a
    statement that would write is refused with "the database is open read-only; allow changes
    to write to it". With changes allowed, each statement takes effect as it runs, as in
    SQLite's own shell; there is no undo besides the person's own transaction. On every
    connection: no attached database (the limit is 0, so neither `ATTACH` nor `VACUUM INTO`
    writes or reads another file), SQLite's defensive mode (a damaged schema cannot be written
    by hand), schema-defined functions are not trusted, and extensions stay off as SQLite
    starts. [SEC-1, GEN]
68. **The console.** `LocalDatabase.run(sql)` runs the statements of the text one after the
    other. The first that fails stops the run with "statement N: " and SQLite's message; the
    statements before it stay, those after it never run. The result is the number of statements
    run, the rows the statements without results changed, and the columns and rows of the last
    statement that returned rows: at most 1000 rows (then marked as cut), each value at most
    1000 characters, `NULL` as no value, a blob as its size. A run is stopped after 30 seconds,
    and `cancel()` stops it from another thread, both with "stopped: …"; the connection stays
    usable. `tables()` lists the tables and views by name with their columns (name, declared
    type, `NOT NULL`, place in the primary key), without SQLite's own tables. [GEN]
69. **In the apps.** A database file opens a database screen instead of the editor: an "Allow
    changes" switch (off at first; switching reopens the file), the tables with their columns
    and "Select the first rows", the console with Run, and Cancel while it runs, and the result
    as a table that scrolls sideways with a line of counts. "New database" sits with New file
    and New folder. The local self-tests make `data.db`, find a write refused while read-only,
    create a table with changes allowed and read it back; `scripts/mobile-selftest.py --local`
    checks the file on the phone starts with SQLite's header. [GEN]

### Notices and problems from the host (v10)

62. **Notices.** `RemoteProject.notices(since)` returns what the host posted after the number
    `since` (`notice.list`, `view`): number, time, kind (`run`, `git`, `device` …), title and an
    optional detail, oldest first, at most 200, each text cut at 2000 characters. The app keeps the
    newest number it has seen and asks only for later ones. The host's `notice.posted`
    notifications stay dropped (behaviour 31's rule): the app asks when it shows them. [GEN]
63. **Problems of the open file.** `RemoteEditor.problems()` returns the problems of the document
    as the host holds it, so also of the phone's unsaved text: the host's own inspections
    (`lsp.inspect`) and, when the host runs a language server for the file, its diagnostics
    (`lsp.diagnostics`); both need only `view`. Each has a severity (error, warning, or weak for
    weak warnings, hints and information), message, line and column from 1, and source
    (`Ferris IDEA` or the server's tool). Inspections at the level `info`, which are a fix without
    a mark, are left out. They are ordered worst first, then by place, at most 500. A host
    without the language functions, or without a server for the file, is no failure: the reason
    is returned beside what the inspections found. A refused right or a lost connection is an
    error as everywhere. Whether a language server starts for project code stays the host's
    decision (its trust of the project). [GEN]
64. **In the apps.** Both apps show **Notices** at the top of a project's files (iOS a bell in the
    toolbar, Android a button), newest first, read again every five seconds while shown; and
    **Problems** in the editor, also when the file is read-only, with severity, message, line,
    column and source, and the reason when no language server answered. Every call runs off the
    main thread. [GEN]
65. **Self-tests.** The remote self-tests of both apps (behaviour 40) go on: they read the
    notices and find the host's "Push finished" of their push, and read the problems of
    `selftest_problems.py`, which `scripts/mobile-selftest.py` adds to the project with a bare
    `except:` on line 4. [GEN]

### Agents from the phone (v12)

Every action goes to the paired host, which checks the device's rights (SPEC-0324 behaviours 9a to
9d). `may_order` and `may_approve` only let the app grey out a button.

70. **Overview.** `RemoteProject.agents()` returns the hosted agents of the project with name, title,
    state, one sentence, the last message and the number of waiting requests, those that wait for
    the person first, and the agents that can be started (`kinds`). States: **working**; **waits
    for you** (a permission request, a question, a sign-in); **done, not looked at** (a turn ended
    and this phone has not opened the agent since, counted per open project; after the app starts
    again every ended turn counts as not looked at); **ready**; **failed**; **ended**. An app with
    several projects open asks each. A message is fetched again only when the agent's output
    moved, and **(v12.1)** each time while the agent works, because a message that is still written
    keeps its number. **(v12.1)** An agent this device may not read (another device started it,
    SPEC-0349 behaviour 6d) is listed with name and state and the host's sentence that it was
    started elsewhere, without a title or message; it is never "waits for you" or "not looked at"
    and has no waiting requests here. A host without the family `agent` answers that it is too old. [GEN]
71. **One agent.** `RemoteProject.agent(id, since)` returns the state, the transcript after `since`
    and every waiting request with title, kind, command, folder, proposed edits, whether it is
    complete, and its mark `seen`; it marks the agent as looked at. [GEN]
72. **Orders.** `start_agent(kind, task)`, `tell_agent(id, text)`, `answer_request(id, request, seen,
    approve)` and `stop_agent(id)`. An answer always carries the mark of the request the app showed.
    Starting an agent that speaks ACP and giving it the task are two orders: when only the first
    worked, the outcome says the agent runs without its task. [GEN]
73. **Not twice, and an unclear outcome is said.** Every order has its own key (SPEC-0324 behaviour
    9d). Without a connection nothing is sent and the error says so. When the connection ends or
    times out while an order is under way, the outcome is **unclear**; the core never sends it
    again by itself, `unclear_orders()` lists it, and a further order for the same agent is refused
    until `check_order(key)` asked the host: carried out, refused with the reason, still running,
    or it never arrived — then it will not run later either and may be given again. After a new
    session on the host (it was started again) the order's fate cannot be asked; the core says so
    and lets go of it. [GEN]
74. **Changes.** `agent_changes(id, turn)` returns the files of a turn (the newest without `turn`) with
    kind, added and removed lines and each file's own diff; a file whose diff is not there says
    so (binary, or past the host's size limit). [GEN]
75. **Untrusted text.** Titles, messages, commands, paths and diffs are the agent's words: the core
    removes control characters and the invisible marks that reorder or hide text, cuts at a
    length and says when it cut; the app shows them as plain text, never as Markdown or a link. A
    command or edit the core had to change or cut makes the request incomplete, so it cannot be
    approved on the phone. [SEC-4; GEN]

### Markdown preview in the local mode (v13)

The preview shows a Markdown file (`.md`, `.markdown`) of a local project as a document. It is read in
the core with the Markdown grammars of the crate the editor highlights with; the desktop has no
Markdown preview, only the documentation popup's reader for a language server's text (SPEC-0077),
which knows neither nested lists nor tables. No new dependency.

76. **The document.** `ferris-idea-languages` reads a text into blocks in reading order: headings,
    paragraphs, code, tables, rules and raw HTML, each with its line in the file, the number of lists
    and quotes around it, the marker of the list item it begins (`•`, `3.`) and whether a task is done.
    A text is handed out without its markers, with the ranges that are bold, italic, struck through,
    code, a link or an image. Escapes, character references, reference links and web addresses
    without brackets are resolved as in CommonMark and GitHub's tables, task lists and
    strikethrough. Front matter is a code block. [STD: CommonMark 0.31, GFM]
77. **Nothing runs, nothing is loaded.** Raw HTML is shown as its source text, never interpreted; only
    `<br>` breaks a line, and comments are left out. There is no web view. The preview makes no request
    to the network, not for an image and not to look at a link. [SEC-4; GEN]
78. **Limits.** A text over 1 MiB has no preview and says so. At most 5000 blocks and table rows and 64
    columns are shown, and the preview says that it was cut. Lists, quotes and styles nested more
    than 32 deep are shown as their source, a paragraph over 40,000 bytes with its markers. A text that takes more than 5 s of
    processor time to read has no preview and says so; waiting for a busy computer does not count, but after 60 s
    in all the reading ends the same way. Where the system does not tell a thread's processor time, the 5 s are
    the time that passes. Code is coloured up to 256 KiB per document, the rest is plain. Of one block at most
    20,000 characters of text, 1000 lines and 100 KB of code, 200 table rows and 4000 cells are shown, with a note
    that the editor has the rest. [GEN]
79. **Links.** `LocalProject.markdown(path, text)` resolves every address against the file's folder, or
    against the project for one that begins with `/`:
    - **a heading** (`#name`, GitHub's names of headings): the preview goes there;
    - **a file** of the project, with a heading in it: it opens in the app. The path goes through
      behaviour 41, so none leads out of the project or through a link of the file system;
    - **the web** (`http`, `https`) and **mail** (`mailto`): a tap shows the whole address and, for the
      web, the host on a line of its own, and opens it only after **Open**, in the system's browser or
      mail app. A host with letters outside ASCII is pointed out, since it can look like another;
    - **refused**, with the reason: any other scheme (`javascript:`, `file:`, `intent:`, `tel:`, an app's
      own), a user name before the host, white space, a backslash, control or invisible characters, over
      2000 bytes, a folder, a file that is not there, a path out of the project. A tap shows the reason and opens nothing. [SEC-4; GEN]
80. **Images.** An image that is a file of the project is shown as a block of its own with its
    description. `LocalProject.markdown_image(path)` hands out only PNG, JPEG, GIF and WebP, known by
    their first bytes, up to 10 MiB and 40 million pixels by their header; the app decodes it no larger
    than the screen, the first picture of an animated one only. Every other image, also SVG and
    those from the web, is a link with its description as text. [SEC-4; GEN]
81. **The view**, the same in both apps: the editor of a Markdown file has **Preview**, which shows the
    text as it is in the editor, unsaved changes too, in the place of the editor; **Edit** goes
    back. Colours, sizes and fonts are the apps' tokens (SPEC-0382 behaviours 1 to 3), code has the
    editor's colours. Tables and code scroll sideways by themselves. Headings are headings for the
    screen reader, a task says whether it is done, an image has its description. Tasks cannot be
    ticked in the preview. Only the blocks on screen are drawn. [GEN]

### Found on a real iPhone (v14)

82. **A run outlives a break of the connection.** The host ends a run with its session, which waits for
    the phone for the reattach period (10 minutes, ADR-0025 §8). `RemoteRun.output` therefore answers a broken
    connection with `lost` instead of an error, together with what had arrived. The app says that the run goes
    on and connects again, at first after a second, then less often; the output goes on at the byte where it
    was, without a gap or a repetition, and **Stop** is offered all the time. When the host no longer
    keeps the missing part (it keeps 1 MiB), the output says how much is missing. When the host has opened a new session,
    the run ended with the old one. Both apps. [GEN; SPEC-0318 behaviour 6]
83. **An answer is no lost connection.** An error the host answers with is shown as its words, whatever
    its code; "the connection to the host is lost" and **Reconnect** appear only when no answer can come.
    [GEN]
84. **A refused device.** The host says nothing to a device whose key it does not know, also not that it was
    revoked. The app concludes it: when a host that has proved its key ends the connection before its
    first answer, the app says that the access was probably withdrawn and what to do. A host that
    does not prove its key, as in the wait after a failed attempt, is reported as a withdrawn access or
    a changed key. [SEC-4; SPEC-0321]
85. **What is covered is not there** for the screen reader: a hidden tool window, an editor behind another tab and
    the editor under a tool window at full height are neither read out nor reached, and keep their
    state. [GEN]
86. **The caret is in sight** while typing: after every edit, and when the keyboard or the key bar appears or
    changes its height, its line is above them. [GEN]

### Git over HTTPS in the local mode (v15)

Everything runs in the core, for a project on the phone (behaviour 41). Only behaviours 92, 95 and 96
use the network; status and commit work offline.

87. **The repository.** `MobileCore.local_git(project, check)` opens the repository in the project's own
    `.git` folder. Only a plain one is accepted: a `.git` that is a link or a file, and a repository whose
    configuration or files lead elsewhere (`core.worktree`, `core.bare`, `commondir`, alternates), that is
    shallow or that uses an extension or an object format other than SHA-1, is refused with the reason. A project
    without `.git` says that it has no repository. The configuration of the system and of the user, its
    includes and Git's environment variables are not read. **Nothing in a repository starts a program:** the core starts
    no process and has no hooks, no content filters (LFS files stay the short pointer texts they are in Git), no signing, no credential
    helpers and no file monitor. The functions for files (behaviours 41 to 58) neither list nor touch a `.git`. Files are stored byte for byte; line ends are not changed. [STD; SEC-1; GEN]
88. **The address** of a remote is `https://host[:port]/path` and nothing else: any other scheme, the short form of
    SSH, a user name or password in it, a query, a fragment, white space, control characters, a backslash or
    letters outside ASCII are refused, before anything is connected. An address with a user name or password is not repeated in the
    message. The address in the repository's configuration (`remote.origin.url`) goes through the same
    check each time; `pushurl`, `insteadOf`, `http.*` and `credential.*` are not obeyed. [SEC-1; GEN]
89. **The connection.** TLS 1.3, or 1.2 when the server has nothing newer. The hybrid key exchange `X25519MLKEM768` is offered first
    and the classical ones after it, since not every Git host has it yet. The core checks that the certificate is for this host and that the
    server holds its key; the platform decides whether the chain is trusted, through `CertificateCheck`,
    which the app implements with the system's own check (Security framework, `X509TrustManager`). An answer
    other than "trusted", also a failure of the check, ends the connection before a request is
    sent. There is no switch and no question that lets a person go on. TLS 1.2 only with forward secrecy (ECDHE) and authenticated
    encryption (AES-GCM, ChaCha20-Poly1305); nothing older (v15.2). A certificate that was withdrawn is refused only as far as the system
    knows of it by itself: the app asks no revocation service. A redirect is followed only for the first
    request of an operation, only to the same host and port over `https`, at most three times; every other one
    is refused and names the host it leads to. No proxy is used. [ADR-0025; SEC-1; RFC 9110, 9112; GEN]
90. **Signing in.** A user name and a token belong to one host and port. The app asks for them when the core
    answers `GitSignIn`, and `MobileCore.save_git_credential` puts them into the platform's store through
    `SecretVault`; `has_git_credential` says whether there is one, `forget_git_credential` removes
    it, and no function returns it. They are read for one operation, wiped from the core's memory after it and sent only to that host and port,
    only after it asked for them (401) over the checked connection. They are never in the project, its configuration, an
    address, a log or a message; a text of the server that repeats the token is shown without it. When the host
    refuses them, the core says so and does not try again. [ADR-0025; SEC-1; RFC 7617]
91. **Limits.** 20 s to connect, 60 s without a byte, 30 minutes for an operation; 512 MiB received, 100 MiB sent;
    100 MiB for one object; 100,000 files and 1 GiB in a working folder; 16 MiB and 50,000 names in the server's list of branches.
    Beyond a limit the operation ends and names it. A `GitTransfer`, which the app makes for each operation, says what is going on and how many bytes arrived, and
    `cancel` ends it within a second while data flows, otherwise after a second of waiting. [SEC-1; GEN]
92. **Clone.** `MobileCore.clone_local_project(projects, name, address, check, transfer)` makes a new project
    (behaviour 54 for its name). All branches come as `origin/…`, and the tags; the branch the server names as its own is
    checked out. The work is done in a folder that is not listed as a project and gets its name at the
    end, so a clone that is cut off, refused or cancelled leaves nothing that looks like a project; its remains are
    removed at once or, when the app was ended, by the next clone. An empty repository gives an empty project. Submodules
    are not fetched and stay empty folders. [STD; GEN]
93. **Files from a repository.** Before the first file is written, every path of the new state is checked: a part that is empty,
    `.` or `..`, that is `.git` or that a file system could take for it (`.GIT`, `git~1`, `.git.`, with invisible characters), a backslash, a control character
    and a name that is not UTF-8 refuse the whole operation and name the path. A symbolic link of the repository becomes a small text
    file with its target, never a link, and is committed unchanged as the link it is. No folder on the way to a file may be
    a link. The permission to execute is kept in the repository and not set on the phone. [SEC-4; STD; GEN]
94. **Status and commit.** `status()` names the branch, the changed files compared with the last commit and how many commits the
    branch is ahead of and behind `origin/<branch>` as of the last fetch. There is no staging area on the phone: every change is in
    `unstaged` (`added`, `modified`, `deleted`); files that `.gitignore` excludes are left out unless they are tracked, and so are links of the phone's file system and repositories inside the project. `commit(message, paths, name, email)`
    commits exactly the chosen paths, each through behaviour 41, on the current branch. An empty message, name or address, characters in them that would break the commit's
    format, a path without a change, a detached `HEAD` and a merge or rebase that another program began are refused. The rest of the
    changes stays. [STD; GEN]
95. **Fetch and pull.** `fetch` gets what is new of `origin`'s branches into `origin/…` and new tags; a tag that
    exists is not moved. Received objects are checked (checksum, names, every object a new branch needs is there) before a
    branch points at them, so a transfer that is cut off changes nothing. `pull` fetches and then moves the
    current branch forward to `origin/<branch>`, only when that is possible without a merge. When both sides have commits of their own it
    says how many and changes nothing: merging needs a view of the conflicts, which the phone does not have yet.
    A file that has changes of its own and would be replaced stops the pull before the first file is written, and the message names it.
    A pull that was cut off while writing files can be repeated. A branch that is gone on the server keeps its `origin/…`, unless its
    name is in the way of a new one. [STD; GEN]
96. **Push.** `push` sends the current branch to the branch of the same name on `origin`, never with force, no tags, no
    deletion. When `origin` has commits that are not here, it is refused and says to pull first. When the server refuses, its reason is shown as the server's words. When the connection
    breaks after the commits were sent, the core says that they may have arrived and that a fetch tells. [STD; GEN]
97. **In the apps.** A local project shows its branch, the changes with a box each, the message and **Commit**, **Fetch** (v15.2), **Pull** and **Push**, the bytes and **Cancel** while something runs;
    the list of projects has **Clone**. The token is typed into a protected field once per host, which no
    screenshot shows; **Forget the token of this host** removes it (v15.2). After a pull an open
    editor follows behaviour 43. The views come after the core, in slices of their own. [GEN]

## Not in this slice

A Play Store or App Store build and its signing keys (the project owner's accounts, GO-4; M17.4), an
x86_64 or 32-bit Android build, an agent's sign-in, mode and model, undoing its turn and a session on the
person's Claude plan from the phone, notices while the app is in the background (no push service), problems of
files not open in the editor and jumping to a problem's line, a terminal with screen emulation, debugging other kinds than Python and native
programs, attaching to a process, changing values and evaluating expressions while debugging,
force push, merge, rebase and stash from the phone, trusting a project from the phone; of the
local mode (M17.3) deleting or renaming a
local project from the app, restoring a deleted file other than by creating it again and choosing
a version from its local history, opening a project from the Files app, regular expressions in its search and every part of
behaviour 48 except the decision on iOS (v7), SQLite (v11), the Markdown preview (v13) and Git (v15), copying a folder;
of Git on the phone a merge, making a repository of a local project, switching and creating branches, other remotes than `origin`,
a proxy, client certificates, LFS files, submodules, signed commits; syntax colours in the phone's editor,
learning a host's address without typing it or scanning it (no network discovery, ADR-0025 §5),
keeping a session across an app the system ended (the resume token stays in memory).

## Acceptance criteria

- **AK-1** Pair by code, same digits on both sides, list, read a nested and a top-level file with `view` only.
- **AK-2** Key and pins are only in the vault; nothing passed to the interface carries a key.
- **AK-3** The key is reused; a damaged key is reported and left in place.
- **AK-4** Declining on either side stores nothing.
- **AK-5** A host with another key at a pinned address is refused as a changed key, at once and
  also right after pairing (v2).
- **AK-6** A link with another key is refused before any digits; a right link pairs.
- **AK-7** Paths outside the project, folders, oversized files are refused; a streamed and a binary file read correctly.
- **AK-8** A failing vault stops pairing and names its status.
- **AK-9** Double pairing is refused, forgetting works, an unpaired host is named.
- **AK-10** The debug app in an iOS simulator pairs with a real `ferris-idea-serve`, the digits match, the
  Keychain items report accessibility `aku`, and it lists and reads a file.
- **AK-11** A release build contains no self-test.
- **AK-12** The Kotlin bindings compile; the debug and the release APK build for `arm64-v8a`.
- **AK-13** The debug app in an Android emulator pairs with a real `ferris-idea-serve`, the digits match,
  and it lists and reads a file.
- **AK-14** After pairing, the Keystore key is AES-256-GCM, not exportable, the vault files hold no
  plaintext of their values, and the app does not allow backups.
- **AK-15** The release APK contains no self-test and starts in an emulator.
- **AK-16 (v4)** A paired device opens the host's folder without naming it; the answer's root is
  remembered and listed with the host; a window without a peer still has to name its folder.
- **AK-17 (v4)** After the connection was dropped, `reconnect` resumes the same session: an edit
  made while disconnected reaches the host once, and a live connection answers `alive`.
- **AK-18 (v4)** When the host no longer has the session, `reconnect` opens a new one, carries an
  edit of an unchanged file over and keeps the phone's text of a file changed on the host.
- **AK-19 (v4)** An edit is saved to the host file; a file changed on the host meanwhile is a
  conflict and nothing is written; overwrite writes; reload shows the host's text and writes nothing.
- **AK-20 (v4)** Undo and redo step through the phone's changes, a reload is undoable, and a change
  of another client clears the history instead of being overwritten.
- **AK-21 (v4)** Search finds matches with line and text, also in unsaved text, and says when it was cut.
- **AK-22 (v4)** A run with `run` delivers its output and exit code, also across a resume; stop ends it.
- **AK-23 (v4)** Git status lists changed files; a commit with `vcs-write` creates it and leaves the tree clean.
- **AK-24 (v4)** With `view` only, editing, saving, running and committing are refused by the host
  and change nothing; the editor reports itself read-only.
- **AK-25 (v4)** A stream that passes the limit while it arrives ends with `too_large`, gets no more
  credit, and the connection still answers.
- **AK-26 (v4)** Only `ferris-idea-pair://` links are taken from a scanned code.
- **AK-27 (v4)** The debug app in an iOS simulator runs the extended self-test against a real
  `ferris-idea-serve` (behaviour 28).
- **AK-28 (v4)** The debug app in an Android emulator runs the extended self-test against a real
  `ferris-idea-serve` (behaviour 28).
- **AK-29 (v4)** Both apps build with the QR scanner; the camera permission is asked only when the
  scanner opens.
- **AK-30 (v5)** A terminal opened from the phone runs a typed command in the project folder on
  the host and shows its output without escape sequences; Ctrl-C ends a running command; closing
  it ends the shell.
- **AK-31 (v5)** After the connection was dropped, the resumed terminal shows the rest of the
  output once and what was typed meanwhile reaches the shell once; after a new session it reports
  that it ended.
- **AK-32 (v5)** A test configuration run from the phone delivers its report: counts and each
  test with status and failure message, also when the run ended while the connection was gone;
  the test at a line runs by `context`.
- **AK-33 (v5)** Branches are listed with the current one; create, switch and delete work with
  `vcs-write`; an unmerged branch is not deleted.
- **AK-34 (v5)** Fetch and pull with `vcs-write` bring a remote's commit; push with `push` puts
  the branch into the remote and sets the upstream.
- **AK-35 (v5)** Without `push`, a push is refused by the host and the remote is unchanged;
  without `vcs-write`, switching, creating, deleting, fetching and pulling are refused; without
  `run`, a terminal is refused; without `debug`, debugging is refused.
- **AK-36 (v5)** A debug session started from the phone stops at a breakpoint of a project file,
  shows the stack with project paths and the frame's variables, steps over, continues to the end
  and reports the exit code; stop ends the debuggee.
- **AK-37 (v5)** A kind other than Python or native is refused with its name, and the host's
  refusal of an untrusted project is reported; nothing starts.
- **AK-38 (v5)** After the connection was dropped while stopped at a breakpoint, the resumed debug
  session still answers the stack and continues to the end.
- **AK-39 (v5)** The debug app in an iOS simulator runs the v5 self-test against a real
  `ferris-idea-serve` (behaviour 40).
- **AK-40 (v5)** The debug app in an Android emulator runs the v5 self-test against a real
  `ferris-idea-serve` (behaviour 40).
- **AK-41 (v6)** A local project lists folders first and reads a file and a binary file; an
  absolute path, `..`, a backslash and a path through a symbolic link are refused, a link is
  listed as a link, and a history folder inside the project is refused.
- **AK-42 (v6)** Creating refuses an existing name, renaming an existing target; a folder with
  files is not deleted; a deleted file's content is in the local history.
- **AK-43 (v6)** Undo and redo step through the edits; a save writes the file and leaves no
  temporary file; a file changed or deleted meanwhile is a conflict and nothing is written;
  reload is undoable; overwrite writes.
- **AK-44 (v6)** A save keeps the replaced content once, a restore shows it as an undoable,
  unsaved step and takes only the file's own versions; the history keeps 50 versions per file,
  survives reopening, follows a rename and is not in the project.
- **AK-45 (v6)** Search finds a text with and without case, counts columns in characters, skips
  `.git`, reports files not searched, and stops at 1000 matches saying it was cut.
- **AK-46 (v6)** A damaged history index is reported and left unchanged.
- **AK-47 (v7)** Finding files ranks a name start before a name part, a path part and scattered
  letters, ignores case, skips `.git` and links, and finds nothing for an empty query.
- **AK-48 (v7)** The editor finds with and without case and replaces all matches as one undoable,
  unsaved step; a query with a line break matches nothing.
- **AK-49 (v7)** Replacing in chosen files changes only those files, keeps each old content in the
  local history with the reason replace, and a binary file among them stops it before anything is
  written; an open editor on a changed file gets a conflict.
- **AK-50 (v7)** Copying a file refuses an existing target and a folder and leaves the source as
  it was.
- **AK-51 (v7)** Deleting a folder removes it with its files and links, keeps every file in the
  local history, refuses the project folder, and a too large file inside refuses the whole delete.
- **AK-52 (v8)** Project names are checked; projects are created, listed without files, links and
  hidden folders, and opened with the local history beside the project; an existing name, a link
  or a file in a project's place and a name with `..` or `/` are refused and create nothing
  outside the app's folder.
- **AK-53 (v8)** The debug app in an iOS simulator runs the local self-test (behaviour 58) without
  a host, and the files in its container are as the app left them, the history outside the
  project.
- **AK-54 (v8)** The iOS app builds with the local-mode screens; a release build contains no
  self-test.
- **AK-55 (v9)** The debug app in an Android emulator runs the local self-test (behaviour 61)
  without a host, and the files in its files folder are as the app left them, the history outside
  the project.
- **AK-56 (v9)** The debug and the release APK build with the local-mode screens; the release dex
  contains no self-test.
- **AK-57 (v10)** The phone reads the host's notices with kind, title, detail and time, and after a
  number only the later ones.
- **AK-58 (v10)** The problems of an open file come from the host's inspections with line, column
  and severity, worst first, with `view` only, follow the phone's unsaved text, and a host without
  the language functions answers no problems and the reason, the connection unharmed.
- **AK-59 (v10)** The debug apps in an iOS simulator and an Android emulator run the v10 self-test
  against a real `ferris-idea-serve` (behaviour 65).
- **AK-60 (v11)** A database made in the project lists its tables and views with their columns,
  runs several statements in one go with their counts, and shows at most 1000 rows, marked as
  cut; database files are known by their ending.
- **AK-61 (v11)** A database opens read-only unless changes are allowed; `ATTACH` and `VACUUM
  INTO` reach no file outside the project; a link, a path out of the project, a folder and a
  file that is not SQLite are refused.
- **AK-62 (v11)** A failing statement stops the run with its number and keeps the statements
  before it; a long statement is cancelled and the database stays usable.
- **AK-63 (v11)** The debug apps in an iOS simulator and an Android emulator run the v11 local
  self-test (behaviour 69).
- **AK-64 (v12)** The states of behaviour 70 come from the host's words; an ended turn is "not looked
  at" until the agent is opened. (`agents::ak64_…`; behaviours 70, 71)
- **AK-65 (v12)** Over a paired connection, an approval carries the mark that was shown; a request
  changed on the host is not approved and keeps waiting; a device without `run` is refused by the
  host. (`agents::ak65_…`; behaviour 72)
- **AK-66 (v12)** A connection cut while an order runs gives "unclear"; the next order for that agent
  is refused; after reconnecting the check says it was carried out, and the host ran it once.
  (`agents::ak66_…`; behaviour 73)
- **AK-67 (v12)** The changes come per file, also without `edit`. (`agents::ak67_…`; behaviour 74)
- **AK-69 (v12.1)** An agent started elsewhere that waits for an answer is listed as working, with no
  message and no requests, and is not read; the last message of a working agent is the newest text,
  that of a settled one is read once. (`agents::ak69_…`; behaviour 70)
- **AK-68 (v12)** Escape sequences and reordering marks never reach the app, and a command that held
  one cannot be approved. (`agents::ak68_…`; behaviour 75)
- **AK-70 (v13)** A text with front matter, headings, nested and task lists, quotes, tables, code, and
  every inline style gives the blocks, places, texts and styles of behaviour 76; every document of
  this repository is read. (`markdown_doc::tests`)
- **AK-71 (v13)** Raw HTML comes as source, comments not at all; the limits of behaviour 78 hold, and texts
  built to be slow end; time in which the reading thread does not run does not use up the 5 s (v15.1).
  (`markdown_doc::tests`, `markdown_text::tests`; behaviours 77, 78)
- **AK-72 (v13)** Addresses are resolved to a heading, a file of the project, the web, mail or refused with the
  reason; none reaches a file outside the project, also not through a link of the file system.
  (`crates/mobile/tests/markdown.rs`; behaviour 79)
- **AK-73 (v13)** Images of the project come as blocks, others as links; SVG, a wrong ending, too many
  bytes or pixels and a path out of the project are refused. (`crates/mobile/tests/markdown.rs`;
  behaviour 80)
- **AK-74 (v13)** The iOS app shows the preview of the unsaved text, a web link opens only after the question
  with the whole address, and a file link opens the file. (`MarkdownUITests`; behaviour 81)
- **AK-75 (v13)** The Android app does the same. (behaviour 81)
- **AK-76 (v14)** Output asked for during two breaks is `lost`, not an error; after each reconnection a
  counting program's lines are complete and each there once, and Stop ends it. (`work::ak76_…`,
  `RunFollowTests`, `RunFollowTest`; behaviour 82)
- **AK-77 (v14)** A missing debug adapter is the host's answer with the interpreter's path, the connection counts
  as standing and no Reconnect is offered; a broken connection is still named. (`debug::ak77_…`,
  `ErrorTests`; behaviour 83)
- **AK-78 (v14)** A revoked device that connects again, or opens the host anew, is told that its access was
  probably withdrawn.
  (`paired::ak78_…`; behaviour 84)
- **AK-79 (v14)** On a simulator, a tool window that is hidden, and the editor under a tool window at full height, have no
  element in the accessibility tree; shown again, they have. (`CoveredUITests`; behaviour 85)
- **AK-80 (v14)** On a simulator, the caret at the end of a file longer than the screen is above the key bar after
  typing and after the keyboard was hidden and shown again. (`CaretUITests`; behaviour 86)
- **AK-81 (v15)** Addresses other than `https://host[:port]/path` are refused, also in the repository's configuration,
  and a password in one is not repeated. (`local_git`; behaviour 88)
- **AK-82 (v15)** Against a local HTTPS server: a chain the platform does not trust, a check that fails and a certificate for another
  host end the connection, and the server saw no request. (behaviour 89)
- **AK-83 (v15)** A redirect to another host, to another port or to `http` is refused and the other server gets nothing; one on the same host
  works. (behaviours 89, 90)
- **AK-84 (v15)** The token goes only to the host that asked, after it asked; it is in no file of the project, no message and
  no answer, also when the server repeats it. A refused token is not sent again. (behaviour 90)
- **AK-85 (v15)** Too much data, a silent server, a cancelled operation and an endless answer end with their reason. (behaviour 91)
- **AK-86 (v15)** A clone from a real Git server equals the original, `git fsck` and `git status` of a desktop Git are clean; a clone that is cut
  off at any point leaves no project and can be repeated. (behaviours 92, 95)
- **AK-87 (v15)** A repository with `..`, `.git` and its variants, or a file below a link, writes nothing at all; a link becomes a text file and is
  committed as a link again. (behaviour 93)
- **AK-88 (v15)** Status names added, modified and deleted files without the ignored ones; a commit holds exactly the chosen paths, and a desktop
  Git reads the same commit. (behaviour 94)
- **AK-89 (v15)** A fetch that is cut off at any point leaves every branch and the files as they were; an incomplete set of objects is
  refused. (behaviour 95)
- **AK-90 (v15)** A pull moves forward; with commits on both sides, or a changed file in the way, nothing changes and the reason names it. (behaviour 95)
- **AK-91 (v15)** A push arrives, is refused when the server is ahead, and shows the server's reason when it declines. (behaviour 96)
- **AK-92 (v15)** Hooks, filters, a file monitor, a credential helper, signing and `insteadOf` in a repository's configuration start nothing and lead
  nowhere; `core.worktree`, alternates and a `.git` that is a link are refused. (behaviours 87, 88)
- **AK-93 (v15.2)** On an iPhone simulator and an Android emulator that trust a test's authority, against a real Git server over TLS: the
  system's check passes its certificate and refuses one of an unknown authority, an expired one and one for another host; clone with a
  sign-in, commit, push, fetch and pull work; a wrong token, a declined push and commits on both sides are named. (behaviours 89 to 97)
- **AK-94 (v15.2)** The token is in the Keychain or the Keystore's vault and in no other file of the app, no message and no log; forgotten, the
  host asks again. (behaviours 90, 97)
- **AK-95 (v15.2)** What the app offers for TLS 1.2 has forward secrecy and authenticated encryption, and a server that
  has only TLS 1.2 is reached with it. (behaviour 89)
