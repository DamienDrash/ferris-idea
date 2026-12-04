# SPEC-0326: Mobile core, iOS and Android clients (M17.2)

- **Version:** 5 · **Date:** 2026-12-04 (v5: the third slice of M17.2, behaviours 29–40 and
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
  debugging; v5) (`GEN`). The Debug Adapter Protocol specification (`DOC`, facts only). AVFoundation and CameraX documentation (`DOC`, facts only);
  ZXing core 3.5.3 (Apache-2.0, `OSS`) decodes QR codes on Android. Apple Keychain and Android Keystore documentation (`DOC`, facts only). No
  observation of the reference is needed: mobile apps are Ferris IDEA's own scope.
- **Feature matrix rows:** M17 (no reference counterpart)

## Purpose

From a phone, pair with a machine running `ferris-idea serve --pair <folder>`, list the project's files
and read one, over the same encrypted channel and session protocol as the desktop window.
**v4:** and work on it: edit and save files, search, run a configuration and follow its output,
see the Git status and commit, and carry on where the app left off after the phone suspended it.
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

## Not in this slice

A Play Store or App Store build and its signing keys (the project owner's accounts, GO-4; M17.4), an
x86_64 or 32-bit Android build, agents from the phone (the rest of M17.2, after several projects
behind one listener), a terminal with screen emulation, debugging other kinds than Python and native
programs, attaching to a process, changing values and evaluating expressions while debugging,
force push, merge, rebase and stash from the phone, trusting a project from the phone, a local
mode without a host (M17.3, which this remote mode does not depend on), syntax colours in the phone's editor,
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
