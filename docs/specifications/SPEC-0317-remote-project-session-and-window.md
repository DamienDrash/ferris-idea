# SPEC-0317: Remote project — session and window

- **Version:** 32 · **Date:** 2026-12-27 (v32: saving over a file that changed on the host asks, and the host
  overwrites only the text the question was about; see "Details fixed in v32", AK-59); 2026-12-26 (v31: a save somebody waits for, as Save All on closing and quitting,
  saves what the editor shows or says that it did not, also while the session is busy; see "Details fixed in
  v31", AK-58); 2026-12-26 (v30: the offer of kept copies waits for the tabs and holds the
  keyboard, and text a person chose not to save is not offered again; see "Details fixed in v30", AK-56 and
  AK-57); 2026-12-26 (v29: a `local://` window never says that its files are on a host,
  detail 35, AK-55); 2026-12-23 (v28: search and the list of files follow no link out of the project,
  and every file is read with a limit, behaviour 18b); 2026-12-22 (v27: the first window of a start is the in-process window
  too, and an opened project comes back with its tabs, terminals, `~` paths and authors; see "Details
  fixed in v27", AK-51 to AK-54); 2026-12-22 (v26: a file moved by another member takes its open
  document along, and a save asks the same question before and after the backend saw a file go; see
  "Details fixed in v26", AK-48 and AK-49; the origin of Python members in a `local://` window,
  AK-50); 2026-12-22 (v25: in a `local://` window typing, saving and
  opening a file of the folder start what they start in a local window, and Quick Definition, Go
  to Test, Go to Related, Header/Source and Test… work on its documents; see "Details fixed in
  v25", AK-44 to AK-47; v22 to v24: behaviour 18b); 2026-12-21 (v21: in a `local://` window a refactoring and an agent's
  named change are one undo group, and a moved file's tabs stay in their editor groups; see "Details
  fixed in v21", AK-35 to AK-37); 2026-12-21 (v20: a document keeps being saved after its file moved
  with a refactoring, and a save nothing takes is an error; see "Details fixed in v20", AK-33 and
  AK-34; v16 to v19: see their sections); 2026-12-16 (v15.6: the rest of step 3a — tabs, file types,
  Replace in Files and the checks that stay in a `local://` window, and the Safe Mode refusal on
  both paths; see "Details fixed in v15.6", AK-25 and AK-26); 2026-12-16 (v15.5: the language features of step 3a — usage
  highlighting through the backend's language servers, Safe Delete, Refactor This, run rows of the
  context menu, usage counts, parameter hints, declaration marks, code authors, the import hint and
  ESLint in a `local://` window, AK-24); 2026-12-16 (v15.4: the Git actions of step 3a — stash, fetch, pull,
  push, rebase, branches and the Git log's commit actions run on this machine's repository in a
  `local://` window, AK-23); 2026-12-16 (v15.3: the run area of step 3a — run
  configurations, Run, Debug, the run markers, Run Anything, Safe Mode and the terminal of a
  `local://` window work on this machine as in a local window, AK-22); 2026-12-16 (v15.2: the AI windows of step 3a — Memory,
  Knowledge, Session History, Change Sets and the Cockpit read this machine's records in a
  `local://` window, AK-21); 2026-12-16 (v15.1: the commit area of step 3a — changelists and
  the commit message history and the diff viewer's changes in a `local://` window, AK-20); 2026-12-16 (v15: step 3a of the switch — a `local://` window's root is
  the folder itself, and features are switched off where the files are on another machine, not
  in every remote-project window; see "Details fixed in v15"); 2026-12-16 (v14: step 2 of the switch — a setting, off by default, opens local projects through the in-process path; agents' edits of their open files go to the store and are one undo step of the window; see "Details fixed in v14"); 2026-12-16 (v13: one store for the documents of a local project — the SPEC-0220 registry backed by the document store of a backend in this process, and the plan for switching local projects over; ROADMAP M10.3, see "Details fixed in v13"); 2026-12-14 (v12: a folder on this computer opens through a backend in the window's own process, `local://`, as an opt-in; ROADMAP M10.3, see "Details fixed in v12"); 2026-12-04 (v11: behaviour 9, the headless session of the MCP server sends a heartbeat); 2026-12-03 (v10: behaviour 18a, names a Windows host would refuse or change); 2026-11-15 (v9: closing is final when it meets a round of the supervisor or a reconnection, see "Details fixed in v9"); 2026-11-13 (v8: Disconnect stays when it meets a round of the supervisor, see "Details fixed in v8"; v7: the time the host may take for the backend's checksum follows the build's size, a simulated break returns once the session is disconnected, found on a busy Linux host; v6: the tree's root row and the path actions name the host folder; see "Details fixed in v6". v5: when an editor meets its replica, numbered notifications that overtake each other, host paths in popups; see "Details fixed in v5". v1 written before the observation of the reference's
  remote development; the open points at the end are compared after it. v2: the headless part of
  steps 2 and 3 is built — protocol in its own crate, acknowledgements in the event stream, one
  edit in flight per document and client, attach and state options of `serve`, MCP without a
  window; see "Protocol details fixed in v2". v3: the window integration of step 3 — entry
  points, stand-in folder, editor reconciliation, supervisor and reconnection schedule, recovery
  writer, MCP on window projects; see "Window details fixed in v3". v4: the SSH channel requires a
  post-quantum key exchange, ADR-0025 v3, PO-STATUS question 29)
- **Sources:** GEN (remote development: the code and the backend stay on a host, the window stays
  local and keeps typing fast; editors keep unsaved text across network breaks; F-083 "Remote"), STD
  (OpenSSH client as in SPEC-0121; JSON-RPC 2.0; operational transformation for a single sequencing
  server, as in the Jupiter collaboration system; POSIX `rename`, `getpeereid`/`SO_PEERCRED`, Unix
  domain sockets; SHA-256), ADR-0025 (network security), ADR-0026 (session protocol), ADR-0008,
  ADR-0012, SPEC-0003, SPEC-0044, SPEC-0053, SPEC-0058, SPEC-0059, SPEC-0094, SPEC-0121, SPEC-0158,
  SPEC-0220, SPEC-0262
- **Feature matrix rows:** F-083
- **Roadmap:** M6.12 steps 2 and 3 (session protocol, window); M10.3 (`ferris-idea serve`, first part;
  v12 to v15: local projects through the in-process path)

## Purpose
Open a folder on an SSH host as a normal project: the project tree and the editor show the host's
files, the text is owned by Ferris IDEA's backend on the host, typing stays as fast as locally, and a
network break or a closed laptop lid does not lose a single unsaved character.

## Behaviour

### Opening a remote project
1. **Entry points:** "Remote Development…" on the welcome screen next to the other ways to open a
   project (SPEC-0094) and in File. The dialog lists the hosts of `~/.ssh/config` with user, host
   name and port as SPEC-0121 behaviour 1 resolves them, takes `[user@]host[:port]`, and lists the
   recent remote projects (host and folder, newest first). Recent remote projects are kept in the
   user's settings folder with the other recent projects, without credentials. [GEN, SPEC-0121]
2. **Folder on the host:** after a host is chosen, the dialog shows the host's home folder and lets
   the user go into folders or type a path (SPEC-0121 behaviour 5 rules); "Open" takes the folder
   shown. Browsing uses SPEC-0121's POSIX listing, because no backend runs yet. [GEN, SPEC-0121]
3. **Connecting** shows its steps with a cancel button: connect (10 s limit), check or bring the
   backend (step 4), start it, open the session. Each step's failure is said with what to do
   (SPEC-0121 behaviour 2 messages for host keys, login and reachability; ADR-0025 section 8). Cancel
   ends whatever was started on the host. [GEN, ADR-0025]
4. **Backend:** the backend is `ferris-idea serve --stdio` of the window's own version and build, found
   or uploaded as SPEC-0158 behaviour 2 says. After an upload, and before each start of an uploaded
   copy, the window compares the copy's SHA-256 with its own binary's (computed by the window, not
   taken from the host); a mismatch deletes the copy and refuses with "the backend on the host does
   not match this build". A host of another platform is refused as in SPEC-0158 (other platforms:
   M6.14). [GEN, STD]
   **(v7)** The host may take as long for the checksum as its size needs: the usual 30 s of a call
   and one second for each started 16 MiB of the build (a 2.5 GiB debug build needed 39 s on a
   busy host, so the open failed as timed out). The window computes its own build's checksum
   reading it in blocks, not all of it into memory at once. [GEN]
5. **Session:** the window sends `session.hello` (ADR-0026 section 4) with the project folder; the
   backend opens the folder as its workspace, answers with session id, resume token, rights and
   capabilities. A folder that does not exist or cannot be read is refused with `not_found` or
   `denied` and the dialog stays open. [ADR-0026]

### The project window
6. **Title and status bar:** the window's title shows the folder name and `— host` (the alias, or
   `user@host`); the status bar shows a connection widget with the host and a state: *Connected*
   (with the round-trip time of the last heartbeat), *Reconnecting* (with the attempt and the time
   left in the reattach period), *Disconnected*. Clicking it opens a menu: Reconnect, Disconnect,
   Show Connection Log, Backend Info (version, build, host platform, folder, session id — never the
   resume token). [GEN]
7. **Project tree:** the tree shows the host folder through `fs.list` and follows `fs.watch` events
   (ADR-0026 section 6): files created, changed, renamed or deleted on the host appear within 1 s of
   the event. Excluded folders follow the project settings as for local projects (SPEC-0059).
   Creating, renaming and deleting through the tree go through `fs.*` on the backend. [GEN]
8. **Editor:** opening a file opens a remote document (`doc.open`, ADR-0026 section 5). There is no
   local copy as the source of truth (unlike SPEC-0121 behaviour 4). Highlighting, search in the
   file, undo and redo work on the window's replica as for local files; local history is kept on
   the host. Files larger than the editor's limit for local files are refused in the same way.
   [GEN, ADR-0026]
9. **Typing is local:** every keystroke changes the window's text at once; the edit goes to the
   backend as an operation and waits in the pending queue for its acknowledgement. Edits of other
   clients and agents (`doc.changed`) are merged into the text without moving the caret except where
   text before it changed. The tab of a document with unacknowledged edits shows the usual unsaved
   marker; the connection widget's tooltip shows the number of pending edits. [GEN, ADR-0026]
10. **Saving** (⌘S, Save All, saving on frame deactivation if set) sends `doc.save`; the status bar
    says "Saved on host". A file changed on the host since it was loaded is not overwritten: the
    window offers compare, overwrite or reload as SPEC-0058 does for local files. A file changed on
    the host while unmodified in the window is reloaded silently, as locally. [GEN, SPEC-0058]
11. **Closing the project** asks about unsaved remote files as for local files (SPEC-0261), then
    sends `session.bye`; the backend ends when no client is left. Quitting Ferris IDEA does the same
    for every remote project window. [GEN]

### Network breaks and reconnection
12. **While disconnected** every editor stays editable; new edits join the pending queue. Saving
    says "Not saved — reconnecting to <host>; the file is saved when the connection is back" and
    keeps the file marked unsaved; a save requested while disconnected is carried out after the
    resume. Tree operations and other host functions are refused with the same reason. Nothing that
    needs the host fails silently. [GEN, ADR-0026 section 8]
13. **Recovery copy:** while a remote document has unsaved or unacknowledged edits, the window keeps
    a recovery copy (host, folder, path, base revision, base hash, pending edits, current text) in
    its own state folder (mode 0700, files 0600), written by SPEC-0262's write-then-rename method,
    and removes it when the edits are saved on the host or the person answers not to save them
    (v30 detail 37). After a crash of the window, opening the
    remote project again offers to restore each copy (behaviour 15 decides how). [GEN, SPEC-0262]
14. **Reconnecting:** after a break the window reconnects by itself, after 1, 2, 4, 8, 16 and then
    every 30 s, as long as the backend's reattach period lasts (ADR-0025 section 8, default 10
    minutes); Reconnect in the widget's menu tries at once. Over SSH it runs `ferris-idea serve --attach
    <session id>` on the host, which bridges standard input and output to the backend's reattach
    socket, and sends `session.resume` with the token as the first message. The backend replays the
    missed notifications, the window resends its pending edits (applied once), and the documents,
    tree and widget show the current state again. A wrong token, another user on the socket or an
    expired session is refused (ADR-0025). [ADR-0025, ADR-0026]
15. **Backend gone:** if the session cannot be resumed (reattach period over, host restarted), the
    window starts a new backend and, for each document with unsaved state, compares the host file
    with the base hash: equal → it reopens the document and sends its edits; different → the
    window's text stays as an unsaved version and the user gets the compare choice of behaviour 10.
    The connection log records which documents went which way. No text is discarded without the
    user's choice. [GEN, ADR-0026]
16. **Sleep and wake:** a laptop that sleeps is a network break: after waking the window reconnects
    as in behaviour 14 without a message unless the reattach period passed. [GEN]

### Security (ADR-0025)
17. **Channel:** only the SSH channel of ADR-0025 section 1a in this spec, with SPEC-0121's options
    (batch mode, strict host keys, the user's keys and agent, no passwords through Ferris IDEA, a
    hybrid post-quantum key exchange only — `serve` and `--attach` on a host without one are
    refused with SPEC-0121's message, also on reconnection). The
    backend opens no TCP listener; its only socket is the reattach socket in a 0700 folder with the
    peer user check. The resume token is never on a command line,
    in the environment, in logs or in files; the token is sent only inside the channel. [ADR-0025]
18. **Paths stay in the project:** every path the backend receives or sends is relative to the
    project folder; the window refuses paths from the backend that leave it (`..`, absolute, links
    out of the folder) and writes nothing on the window's machine except its own state and recovery
    files. The backend refuses the same for paths from the window. [ADR-0025 T5]
18a. **(v10) Names Windows refuses or changes.** A process on Windows (a backend on a Windows host, or a
    window on Windows writing its replica) also refuses a relative path with a part that Windows would
    not store under that name: a `:` (it writes a hidden alternate data stream of another file), one
    of `<>"|?*` or a control character, a trailing dot or space (Windows drops them, so `src.` names
    `src`), or a reserved device name with or without an extension, in any case (`CON`, `PRN`, `AUX`,
    `NUL`, `CONIN$`, `CONOUT$`, `COM1`–`COM9`, `LPT1`–`LPT9` and the superscript forms `COM¹`–`COM³`,
    `LPT¹`–`LPT³`). The error names the rule. On other systems such names stay valid. [GEN, ADR-0036
    decision 3, docs/architecture/WINDOWS_PORT.md area 8]
18b. **(v22) The check and the use are one step.** Another program on the backend's machine can replace
    a file or folder with a link after behaviour 18's check. So `fs.list`, `fs.stat`, `fs.read`,
    `fs.write`, `fs.create`, `fs.rename` and `fs.delete` look the name up once, links that stay in
    the project included (relative, absolute or several in a row), and then open the folder found
    beneath the project folder without following any link; everything happens in that open folder. On
    Linux one kernel call does this (`openat2` with `RESOLVE_BENEATH`, `RESOLVE_NO_SYMLINKS` and
    `RESOLVE_NO_MAGICLINKS`); on macOS, other Unix systems and a Linux without that call each folder
    is opened from the one before it and a link is refused, which is as strict. A link swapped in
    between makes the call fail; asking again works. Where a system has no calls relative to an open
    folder (Windows), the checked path of behaviour 18 stays, and such a backend must not serve a
    project whose programs are not trusted.
    What changes: a pipe, socket or device is refused as `invalid` at once, instead of waiting for
    somebody to write to it or being replaced; a link that leads nowhere counts as existing for
    `fs.rename`; on macOS a folder on the way must be readable, not only passable; a folder with
    more than 512 folders within each other is not deleted.
    **(v23)** Opening and saving a document, the file changes of a room with their undo, the look at
    the disk after a change and the watch's listing work the same way, and so does the export of a
    self-hosted server (SPEC-0386 behaviour 30) in its data folder. When a room deletes a folder, its
    links and pipes go without a copy for undo: until v22 the contents of a link's target were kept,
    also from outside the project. A folder that is swapped while the watch lists it is looked at
    again at the next tick; an export during which a folder is swapped fails and says so.
    **(v24)** A save outside a room records its text in the local history (SPEC-0044) the same way:
    its folder is looked up once beneath the project folder and every file of it is opened there,
    and the history keeps the saved text, not what the file holds a moment later. A save that
    overwrites a text another program wrote records that text first, as the window's question
    before the overwrite already promised. A save whose entry cannot be written is still a save,
    but never silently: the answer to `doc.save` names it (`history_gap`), the window says "Not in
    the local history: …" in the status bar, and every session gets a notice of kind `history`
    (SPEC-0324 behaviour 13). An entry whose contents name is not a hash is not read. Saves of the
    host's own language servers and the desktop's local history still open by path. [GEN, rule 12]
    **(v28)** The project's list of files and its search work the same way, with the ignore files, Git's list of
    tracked files and the module files that decide what belongs to the project. A file is read with a limit that is
    checked while reading: 32 MiB for `fs.read` and a document, then `too-large`, also for a file that grows meanwhile.
    What a room keeps for undo is at most 256 MiB for a file. An ignore file that is a link does not count,
    as in Git. [rule 12]
19. **Rights:** the SSH session has the user's own rights on the host. Agent rights on the host
    stay those of the host project (SPEC-0053, SPEC-0158 behaviour 3). Opening, resuming, saving,
    tree changes and ending the session are written to `remote/audit.jsonl` in the user state
    folder on the host (time, peer `ssh:<user>@<window host>`, method, path, outcome; never
    content). [ADR-0025 section 4]

### Agents
20. **MCP:** new tools in the window's MCP server (SPEC-0221) and the stdio server where a window is
    not needed:
    - `remote_project_open` — host and folder; `dry_run` default true returns the plan (host as
      resolved, platform, backend found/upload needed, checksum, folder). A real open needs the
      user-granted rights `ssh` and `run` (SPEC-0053) and is logged; it opens a project window.
    - `remote_projects` — the open remote projects: host, folder, state (connected, reconnecting
      with time left, disconnected), round trip, backend version, number of pending edits,
      documents with unsaved state. Never the token.
    - `remote_project_reconnect` — tries to resume at once; the result says what happened
      (resumed, new backend with documents reconciled or left for the user, refused with reason).
    - `remote_project_close` — `dry_run` default true lists unsaved remote files and pending
      edits; a real close takes `unsaved` = `refuse` (default: nothing happens while files are
      unsaved), `save` (needs `write`) or `discard` (needs `quit`, as losing unsaved work does in
      SPEC-0261 v2).
    - `remote_documents` — the open documents of a remote project with revision, pending edits,
      modified flag and whether a recovery copy exists.
    The existing file and editor tools act on a remote project's documents through the session when
    they are called on that project's route (M6.12 step 6, a later spec); until then they answer
    with an error that names `remote_backend_call`. [ADR-0008, SPEC-0053]

## Acceptance criteria
- **AK-1** Unit (`crates/session`, in-process transport): frame encoding and the
  1 MiB cap, malformed frames close the connection; `session.hello` version choice and
  `unsupported_version`; JSON-RPC errors with stable codes; `$/cancel` and deadlines.
- **AK-2** Unit and property tests (`crates/session`; seeded random runs, no extra test crate) of
  the document operations: transformation of concurrent inserts
  and deletes (same offset, overlapping ranges, Unicode scalars beyond the BMP); random sequences
  from two clients and an agent converge to the same text and hash; a resent `(client, cseq)` is
  applied once; a hash mismatch leads to `doc.snapshot` without losing either text.
- **AK-3** Against a real `sshd` started as the user with keys made for the test (as SPEC-0121
  AK-2): open a folder as a remote project with upload and checksum check, list the tree, open,
  edit and save a file (mode kept, local history on the host), a host-side change while unmodified
  reloads, while modified is refused for compare; a host-side create appears through `fs.watch`.
- **AK-4** Reconnection against the same `sshd`: the SSH client process is killed during typing;
  edits made while disconnected are kept, the window resumes through `--attach`, the pending edits
  are applied once and the host file after saving equals the window's text; resumption after the
  ring buffer overflowed goes through `session.resync`; after the reattach period (shortened in the
  test) the new backend reconciles one unchanged and one changed file as behaviour 15 says; a
  recovery copy is written while edits are pending and removed after saving.
- **AK-5** Security tests of ADR-0025 section 9 for this spec's channel:
  - SEC-2 unknown and changed host key refused without prompt (`sshd` with a new host key);
  - SEC-4 a method called on a session without the right (paired rights are M16; here: agent tools
    without `ssh`/`run`) refused with `not_granted`;
  - SEC-5 plain JSON and an HTTP request sent to the reattach socket: closed without content;
  - SEC-7 the listening sockets of the backend and the window during a session: none on a network
    interface, only the reattach socket;
  - SEC-8 a replayed `doc.edit` (same `cseq`) applied once; a malformed or oversized frame closes
    the connection;
  - SEC-9 three wrong resume tokens end the waiting session; a stalled `session.hello` is closed
    after 10 s;
  - SEC-10 no token in the arguments or environment of `ssh`, `serve` and `--attach`, in the
    connection log, the audit log, the recovery copies or the recent-projects file; state folder
    0700, files 0600;
  - SEC-11 the reattach socket refuses a peer with another user id (peer check unit test) and its
    folder is 0700;
  - SEC-14 paths with `..`, absolute paths and links leaving the folder are refused in both
    directions.
  SEC-1, SEC-3, SEC-6, SEC-12, SEC-13 and (ADR-0025 v2) SEC-15 (hybrid post-quantum handshake)
  and SEC-16 (key file on hosts without a keychain) concern paired channels and relays and are not
  applicable here (SSH channel only); they become mandatory with M6.14's `--pair` and M16.
  SEC-17 (ADR-0025 v3, post-quantum key exchange on the SSH channel) is covered by SPEC-0121 AK-6:
  `serve` starts through the same `Remote` and its shared options, so a classical host is refused
  before anything runs (`crates/remote/tests/it/pq_kex.rs`).
- **AK-6** MCP (`crates/mcp/tests/it/protocol.rs`; the state of an open project through
  `ferris_idea_remote::RemoteProject::describe` against the test `sshd`): `remote_project_open` plan
  without rights and refused without `ssh`/`run`; `remote_projects` and `remote_documents` show state and pending
  edits but no token; `remote_project_close` dry run lists unsaved files.
- **AK-7** Window self-test (v3: with a backend in the self-test's process, so the window steps
  do not depend on the machine's `sshd`; the SSH path of the same handle is tested headless
  against the test `sshd` in AK-3/AK-4): Remote Development in the project popup with the recent
  remote projects, title and status widget, tree, edit and save, connection broken and resumed
  with the widget passing through *Reconnecting*, typing and a pending save during the break, no
  text lost, a host change and a host-side create, a crash of the window with the recovery copy
  offered and restored, closing by an agent.
- **AK-8** Typing latency in a remote document stays within the local budget of SPEC-0260 with
  50 ms and with 300 ms of added round-trip time (test transport with delay), because typing never
  waits for the backend (v3: `crates/remote/tests/it/live.rs`, the synchronous work of a keystroke
  in a debug build against the painted-frame budget 8 / 16 ms at p50 / p95, and below a third of
  the added round trip). **(v7)** The work is the typing thread's CPU time, so a busy machine that
  preempts the thread does not count against the budget (the Linux CI had a wall-time p95 of 17 ms
  with an equally fast keystroke); not waiting is shown by the median wall time staying below half
  the added round trip.
- **AK-9** Hand test and side-by-side comparison with the reference's remote development after the
  observation (open points below).
- **AK-14 (v12)** Given a folder on this computer, when it is opened with `local://`, then the
  project's tree lists the folder, an edit and a save reach the file on disk, the backend's audit
  folder is 0700 (Unix), the session's backend reports no reattach socket, and `describe` says `in
  process`; Disconnect then Reconnect resumes the same session without losing an unsaved edit;
  with Safe Mode on, `run.start` in an untrusted folder is refused with the Safe Mode message;
  `local://x`, a relative folder, a missing folder and a file are refused before anything starts.
  (details 1–5)
- **AK-15 (v13)** Parity (`crates/session/tests/it/registry_parity.rs`): one script runs on a file
  held by editor views (the local path, driven as the window drives it: `TextBuffer`,
  `OpenDocument`, `apply_edit`, SPEC-0058 behaviours 10 and 11) and on a file held by the store
  of a backend in this process (the window half of a session, `Backend::agent_change`, the
  window's buffer taking the agent's change as one undo step). After every step the registry
  entry (text, revision, modified), the file on disk and the step's answer are equal on both
  paths: typing; an agent's edit of the unsaved file (kept unsaved, disk untouched); the user's
  undo of it (exactly the typed text back); a stale agent edit (refused with "meanwhile", nothing
  changed); save (no new revision); an agent's edit of the saved file (saved); undo after it
  (modified again); an external change of the unmodified file (followed, unmodified) and of the
  modified one (text kept, the window told); the first save over it refused, the second
  overwriting; close (no entry). (details 1–6)
- **AK-16 (v13)** Unit (`documents::tests::a_store_holds_its_entry_alone`): a store's entry
  carries the store's revision, views' publishes leave it alone, and it stays until the store and
  every view let go. Integration (`an_agent_change_through_the_store_is_all_or_nothing`): an
  agent's change of two documents is refused as a whole when one changed since it was read, and
  applied and saved otherwise. (details 1, 3, 4)

- **AK-17 (v14)** Window (macOS, `crates/workbench/tests/it/local_in_process_window.rs`): the
  script of AK-15 runs in a real project window on both paths — a window of `WorkbenchView::new`
  and the window `open_project` opens with the setting on — through the window's own entry
  points (typing through the input handler, ⌘Z through the key dispatch, ⌘S, the agents'
  `edit_document_in`). After every step the registry entry (text, modified), the editor's text,
  the file on disk and whether the step was refused are equal on both paths: typing; an agent's
  edit of the unsaved file (kept unsaved, disk untouched); one ⌘Z (exactly the typed text back);
  a stale agent edit (refused with "meanwhile", nothing changed); save; an agent's edit of the
  saved file (saved); one ⌘Z (modified again); save; an external change of the unmodified file
  (followed, unmodified); closing the editor (no entry). (details 1–5 of v14)
- **AK-18 (v14)** Window (same file): with the setting off, `open_project` opens a local window
  (no remote project); with it on, a window whose remote project is `local://` and the folder,
  titled "<folder> — This Computer"; opening the folder again brings that window to the front;
  an agent's change of a file of the store and a file of another window is refused as a whole
  and changes nothing. MCP (`crates/mcp/tests/it/local_in_process.rs`): the tool
  `local_projects_in_process` reads the setting and turns it on and off. (details 1, 2, 4, 6)
  The setting and the tool are gone since v19 (detail 19, AK-32); of this criterion the windows'
  part about changes of several holders stays, the part with the setting off is AK-30's.

- **AK-19 (v15)** Window (macOS, `crates/workbench/tests/it/local_window_parity.rs`): one script
  runs on a local window and on the window `open_project` opens with the setting on, and ends the
  same on both: the window's root is the folder; Toggle Bookmark on the open file's first line
  gives the bookmark `a.txt:1`; New Scratch File lists the kinds, and a scratch file outside the
  project opens; the TODO window's first scan finds the project's one item; the Tickets window
  reads the project's one ticket. The in-process window says its files are not elsewhere.
  (details 1–3 of v15)
- **AK-20 (v15.1)** Window (same file, needs `git`): in a repository with a changed file, one
  script runs on both paths and ends the same: the Commit window lists the file in the active
  list Changes; New Changelist… "Cart" creates the list and says so; the commit message history
  kept in the project lists its message; the diff viewer's Accept Left Side changes the right
  file of the project. (detail 4 of v15)
- **AK-21 (v15.2)** Window (same file): one script runs on both paths and ends the same: Memory,
  Knowledge, Session History and Change Sets each read their records, and the Cockpit computes
  without the message that it is computed for projects on this machine only. (detail 5 of v15)
- **AK-22 (v15.3)** Window (same file): one script runs on both paths and ends the same: the
  folder's Safe Mode is this machine's; the project's configuration `hello` is selected and its
  run prints its line; a new terminal tab is named as in a local window, not after a host.
  (detail 6 of v15)
- **AK-23 (v15.4)** Window (same file, needs `git`): in a repository with a changed file, a new
  file and an upstream with a branch not fetched yet, one script runs on both paths and ends the
  same: Stash Changes from the stash popup takes the changed file out of the Commit window's list;
  Fetch brings the upstream's branch and the list stays; checking out the fetched branch switches
  to its local branch, whose `.gitignore` takes the new file out of the list. The Commit window
  shows each new status within the existing wait of the test. (detail 7 of v15)
- **AK-24 (v15.5)** Window (same file, needs `clangd`): in a C file, one script runs on both paths
  and ends the same: Highlight Usages in File on a call of `add` says that 3 usages are
  highlighted; Safe Delete of a function nobody calls deletes it from the open editor. (detail 8
  of v15)

## Protocol details fixed in v2 (deviations from ADR-0026, with reasons)
Building the protocol without a window fixed these points; ADR-0026 stays the rule otherwise.
1. **Crate:** the protocol, the backend and the client half live in `crates/session`
   (`ferris-idea-session`), not in `crates/remote`: the in-process transport and M10.3 use them without
   SSH. `crates/remote` adds only the SSH half (start, attach, checksum, `RemoteProject`). [GEN]
2. **Acknowledgements in the event stream:** besides the answer to `doc.edit`, the backend sends the
   author `doc.acked {doc, cseq, revision, hash}` as a numbered notification. A window that resumes
   after a break gets its own acknowledgements in order with the other clients' `doc.changed`, so
   replay never applies a change twice or out of order. `doc.changed` also carries the hash of the
   new revision, so a window checks every revision, not only its own. [STD: Jupiter, ADR-0026 §5]
3. **One edit in flight per document and client** (as in Jupiter-style editors): while an edit
   waits for its acknowledgement, later typing is composed into one buffered edit that is sent when
   the acknowledgement arrives. The pending queue is therefore at most two edits per document;
   typing still never waits. A resent edit keeps its `cseq`; a buffered edit gets the next one. [STD]
4. **Edit form:** `ops` are sorted, non-overlapping ranges of the base text (offsets never refer to
   a previous op of the same edit); anything else is `invalid`. The hash is the first 64 bits of
   SHA-256 over the UTF-8 text, written as 16 hexadecimal digits (JSON numbers lose bits above
   2^53). A `base` older than the backend's operation log (10 000 operations per document) is
   answered with `stale_revision`; the window then reads `doc.snapshot`. [GEN]
5. **Resume refusals:** an unknown or expired session is `not_found`, a wrong token `denied`; the
   third wrong token ends the waiting session. When the replay is impossible the answer has
   `resync: true` and the backend also sends `session.resync`; the window then reads each
   document's missed changes with the new request `doc.changes {doc, since}` (revision, ops,
   author, `cseq` from the operation log) and merges them as it would have live, counting its own
   edit among them as acknowledged; only when the log no longer reaches back does it take
   `doc.snapshot` and keep its own text as a local version. The backend also sends
   `doc.saved {doc, revision}` to the other clients of a saved document. [ADR-0025 §8]
6. **`serve` options:** `ferris-idea serve [<folder>] --stdio [--state-dir <dir>] [--run-dir <dir>]
   [--reattach-minutes <n>]` and `ferris-idea serve --attach <session id> [--run-dir <dir>]`. A folder
   on the command line restricts the session to that folder; `session.hello` still names it. The
   state folder (audit log) defaults to the settings folder of SPEC-0053, the run folder (reattach
   sockets) to `$XDG_RUNTIME_DIR/ferris-idea` or `~/.cache/ferris-idea/run`; both are created 0700 and
   refused when another user owns them or others may read them. After its standard input ends,
   the stdio backend keeps running for the reattach period and then exits. [ADR-0025 §5]
7. **Idle and queue limits:** a connection without any frame for 45 s is treated as a break (the
   session waits for reattachment). Queue-level coalescing (ADR-0026 §9) is left for the families
   that need it (diagnostics, progress); `fs.changed` is coalesced at its source over 100 ms per
   path. [ADR-0026 §9]
8. **Rights:** methods are grouped as `view` (`fs.list`, `fs.stat`, `fs.read`, `fs.watch`,
   `doc.open`, `doc.snapshot`, `doc.close`, `event.subscribe`) and `edit` (`doc.edit`, `doc.save`,
   `fs.write`, `fs.create`, `fs.rename`, `fs.delete`); an SSH session has both. A session without
   one is answered `not_granted` naming it, and the refusal is audited. [ADR-0025 §4]
9. **MCP without a window:** in the stdio MCP server a real `remote_project_open` keeps a headless
   session (documents, tree, reconnection) instead of opening a window; the window integration
   (step 3) opens a project window on it. The dry run does not connect: it names the host as
   resolved from the SSH configuration, this build's platform and SHA-256, where the backend is
   looked for and that it is uploaded when missing. **(v11)** Without a window there is no
   supervisor, so the headless session sends `session.ping` every 15 s itself, on the connection
   of the moment (also after a reconnect), until the project is closed: the backend counts 45 s
   without a frame as a break (protocol detail 7), which before ended a host call that took longer
   (`terminal_command` with its default timeout of 120 s) and every session left idle for 45 s
   (fifth M6.14 VM run, 2026-12-04). [ADR-0008, SPEC-0053]
10. **Families not yet bound:** `lsp`, `dap`, `term`, `run` and `port` are reserved names; until a
    spec binds them the backend answers "method not found" and leaves them out of its capability
    list. Further families register handlers with a right and a priority. [ADR-0026 §6]

## Window details fixed in v3 (with reasons)
Building the window integration fixed these points; behaviours 1–20 stay the rule otherwise.
1. **Entry points:** Ferris IDEA has no welcome screen yet (SPEC-0094, out of scope there), so
   "Remote Development…" is the second row of the project popup (after "Open…") and an item of
   File (`Remote.OpenProject`, also found by Search Everywhere); a welcome screen gets it when it
   comes. The dialog is the Remote Host tool window of SPEC-0121 in a Remote Development mode: the
   recent remote projects come before the hosts, and a folder shown has an "Open … as a remote
   project" row first. Escape while opening stops it; a session that was already started is
   ended (`session.bye`). [GEN]
2. **Recent remote projects:** `remote/recent-remote-projects.json` in the settings folder, host
   (as typed) and folder only, newest first, at most 25, written 0600 (SEC-10). [GEN, ADR-0025]
3. **Stand-in folder:** the window stands for the host folder with a folder of its own state,
   `remote/projects/<key>/<folder name>` (0700; key: hash of host and folder). It takes the
   window's own files (layout, recent files) and nothing of the project: editors of remote
   documents never read or write this machine's disk, are not in this machine's registry of open
   documents (the backend keeps its own, SPEC-0220), and saving goes to the host. The window is
   not a local project: it is not in the recent projects, not served by the local MCP workspace,
   and asks no trust question (nothing of it runs here). Language servers, inspections and run
   markers are left out until step 4 brings them from the host. [GEN, ADR-0025 T5]
4. **Editor and replica:** the editor keeps its own text; at each keystroke and every 50 ms the
   window meets it with the session's replica only if the session is free at once. The editor's
   change since they last agreed and the replica's (other clients, agents, the host) are
   transformed against each other, the replica's first (it was sequenced by the backend); the
   editor takes the replica's part as ranges without moving the caret off its text. While the
   session is busy (reconnecting, saving, opening), the editor's newest text goes to the recovery
   copy instead, so typing never waits for a lock or the network. After a new backend or a
   divergence the editor still shows the window's text; it is sent again as an edit and the next
   save asks first (behaviour 15). Taking a change from elsewhere is an undo step of the editor
   (known limit). [STD: Jupiter, GEN]
5. **Saving:** "Saved on host" on success. A conflict, or a host file that changed under the
   window's text, writes nothing and says so; saving again overwrites (the host keeps the old text
   in its local history). Compare and reload of SPEC-0058 come with a later version. While
   disconnected the save waits ("Not saved — reconnecting …"), the widget shows "save pending",
   and the save is carried out after the resume. [GEN, SPEC-0058]
6. **Supervisor:** a thread per remote project pumps the session, sends a heartbeat every 5 s
   (no answer within 10 s is a break), and after a break tries again after 1, 2, 4, 8, 16, then
   every 30 s, while the host keeps the session (10 minutes); after that the widget shows
   *Disconnected* and Reconnect starts a new backend. Disconnect in the widget's menu stops the
   attempts until Reconnect. The widget shows host and round trip, *Reconnecting (attempt n)* or
   *Disconnected*; its tooltip the time left and the pending edits. [GEN, ADR-0025 §8]
7. **Recovery copies** are written by a thread of their own, newest text per file (a durable write
   takes several milliseconds on macOS; typing never waits for it). After a crash, opening the
   project again asks once: restore (each file is opened and takes the copy's text as an unsaved
   edit; a host file changed since asks before saving), discard the copies, or decide later.
   [GEN, SPEC-0262]
8. **Closing:** closing the window asks about unsaved remote files (Save All, Don't Save,
   Cancel), then ends the session; quitting names them as `host:folder/file` with the local
   files. A window that goes without closing (a crash) still ends its session; the copies stay.
9. **Agents (behaviour 20):** a remote project open in a window is published for the window's MCP
   server: `remote_projects` lists it with `window: true` and its connection state,
   `remote_documents`, `remote_project_reconnect` and `remote_project_close` act on it (a close
   ends the session and the window closes itself); `remote_project_open` with a window opens a
   project window on it. [ADR-0008]

## Details fixed in v5 (with reasons)
Found by the window self-test (AK-7, about 4 of 20 runs: a host change did not reach the open
editor although the tree showed it) and the window check of 2026-11-07. [GEN]
10. **Popups show host paths:** the footers of Search Everywhere, Go to File and Recent Files show
    a remote project's file with its path on the host, never the stand-in folder.
11. **When an editor meets its replica (behaviour 9):** a meeting is due while the replica changed
    since the last meeting (a stamp that changes with every change of the replica's text not typed
    by the user, unique per process, so that documents of an old and a new backend cannot be
    confused by equal revision numbers), the unsaved state differs, or the editor changed. A
    session that is busy at that moment is **no meeting**: nothing is noted as met and the next
    frame tries again. Otherwise a folder listing that holds the session just then (a host change
    starts both) leaves the editor behind until the next change.
12. **12a. Numbered notifications can overtake each other** (`fs.changed` and other bulk
    notifications travel behind interactive ones). The window resumes and acknowledges from the
    end of the part without a gap, not from the highest number seen, and ignores a replay of what
    already arrived; otherwise a break loses the overtaken notification.

## Details fixed in v6 (with reasons)
Found by a window check of M6.13: the tree showed the stand-in folder beside the project name. [GEN]
11. **The stand-in folder is never shown.** The tree's root row shows the folder on the host. Copy
    Path gives the host path, Copy Relative Path the path below the host folder, and the list of
    files that could not be saved before a launch names them on the host. Reveal in Finder (or the
    file manager) says that the file is on the host and opens nothing, because the stand-in folder
    is the window's own state.

- **AK-10 (v7)** `project::tests::checksum_limit_and_streamed_hash` (the limit for 0, 1 byte and 2.5 GiB, the
  hash read in blocks equals the hash of the whole); against a test `sshd` with the debug build
  (`crates/app/tests/it/remote_project.rs::a_folder_on_an_ssh_host_opens_survives_breaks_and_stays_private`,
  20 runs on Linux): opening checks the uploaded copy, and right after the simulated break the
  session says it is disconnected (`RemoteProject::break_connection` returns once the session's
  reader has seen the end of `ssh`, at most 5 s).

## Details fixed in v8 (with reasons)

1. **Disconnect wins over a running round of the supervisor:** a round that had found the connection
   up, or an attempt that was still connecting, wrote *Connected* after the user's Disconnect had
   written *Disconnected*. The widget then said *Connected* while the connection was broken and no
   attempt followed (server CI on a busy machine, 2026-11-13, `live.rs` test of behaviour 6).
   Disconnect marks the hold before it breaks the connection and sets its state; the supervisor
   checks the hold again under the state's lock before it writes *Connected*, and an attempt that
   connects after a Disconnect leaves the state alone (its line in the log says so).

- **AK-11 (v8)** `crates/remote/tests/it/live.rs::the_reattach_period_ends_automatic_attempts_and_reconnect_starts_a_new_backend`:
  after Disconnect the state stays *Disconnected* until Reconnect; 20 of 20 runs with the test held to
  one core shared with two busy loops.

## Details fixed in v9 (with reasons)

2. **Closing is final:** a round of the supervisor that had found the connection up before a close
   wrote *Connected* after the close had written *Closed*; the project stayed in `remote_projects`
   as connected, with its unsaved document, and a later round could have reconnected it (server
   CI on a busy machine, 2026-11-15, `protocol::remote_projects_of_windows_are_seen_and_acted_on_by_agents`).
   Close now sets the supervisor's stop while it still holds the project's lock, so no
   reconnection starts after it; nothing replaces *Closed* any more — not the end of a round, not
   an attempt, not a Disconnect; and Reconnect (the widget's, `remote_project_reconnect`) of a
   closed project is refused. A closed project leaves `remote_projects` as soon as the close
   returns. The backend's line "connection lost; waiting 600 s for reattachment" in that run
   belongs to the Reconnect step before the close, which breaks the connection on purpose and
   resumes it.

- **AK-12 (v9)** `live::tests::a_closed_project_stays_closed_whatever_a_round_found_before` plays the
  race in order (fails without the fix): the round finds the connection up, the project is closed,
  the round ends — the state stays *Closed*, the project is unlisted, later rounds and Reconnect do
  not reconnect it; `live::tests::closing_during_running_rounds_ends_closed` closes while a
  supervisor runs round after round (20 times); the MCP test reads `remote_projects` once right
  after the close.
- **AK-13 (v10)** `paths::tests::names_windows_refuses_or_changes_are_refused_on_windows` checks the
  rules of behaviour 18a on every system: each kind of refused name (alternate data stream, forbidden
  character, trailing dot or space, device name with extension and in any case, superscript forms)
  is refused, look-alikes such as `console.rs`, `CONFIG` and `com10.txt` are accepted;
  `paths::tests::this_build_uses_its_own_systems_rules` shows that `check_relative` applies them on
  Windows only, and `paths::tests::paths_leaving_the_folder_are_refused` that Unix keeps such names.

## Details fixed in v12 (with reasons)

The in-process path of ADR-0026 §1 for a folder on this computer (ROADMAP M10.3), as an
**opt-in** beside the normal local project. A normal local project does not change. [ADR-0026 §1, §11]

1. **Host `local://`.** A host string `local://` (nothing after `://`) names this computer. Opening
   `<folder>` on it starts a backend inside the window's own process with exactly that folder
   (bound as `serve <folder>` binds it) and connects the project window to it over a pair of
   in-memory pipes. Every other part of the window is the remote project window of v3: the tree from
   `fs.list`/`fs.watch`, editors on `doc.*`, and the host functions of SPEC-0318 (language
   servers, search, Git, terminals, runs, ports). The same project opens from Remote Development…
   (host field `local://`) and from MCP `remote_project_open` with `host: "local://"`. Anything
   after `local://` is refused with its reason, so `local://x` is never read as a host.
   *Reason:* one code path for local and remote projects without a registry merge. The window and
   an agent meet in the backend's document store, and the opt-in stays reversible.
2. **The folder** must be an absolute path to an existing folder. It is compared and shown in its
   canonical form, so a link and its target open one window. A missing folder or a file is refused
   before anything starts.
3. **Nothing listens.** The backend has no reattach socket, no paired or `--wss` listener, and opens
   no network connection. The only channel is the window's pipes, so there is nothing to
   authenticate or encrypt (ADR-0025: nothing open, no plaintext on any network). The audit log goes to
   `local/` in the state folder of remote projects (`<settings>/remote/local`), created 0700; the
   recovery copies are those of v3. The audit names the peer `local:window`.
4. **Safe Mode** of the window process applies unchanged. Git hooks, run configurations, tests and
   debug adapters of an untrusted folder are refused with the Safe Mode message until the folder is
   trusted, through the trust banner (`run.trust`) or the trust list that local projects use. So one
   folder is trusted or not, whether it is opened in a local window or with `local://`.
5. **Title and connection.** The window's title is `<folder name> — This Computer`. Backend Info
   says `installed: in process`. A break can only come from Disconnect or Reconnect in the widget,
   and reconnecting always resumes on the same backend. Closing the window ends the session and the
   backend with it (behaviour 11 for unsaved files).
6. **MCP without a window.** `remote_project_open` with `local://` in an MCP server that has no
   window (`ferris-idea mcp`) is refused with "local:// opens in a window; this server has none".
   The server's own local tools already serve that folder.
Open after v12: **local projects switched over** to the in-process path (the normal local window
then uses the backend's document store, which needs the SPEC-0220 registry and the backend's store
to become one; its own step, ROADMAP M10.3). Also open: several local folders in one in-process
backend (a workspace set, SPEC-0364), and a `local://` entry in the Remote Development host list.

## Details fixed in v13 (with reasons)

Switching normal local projects to the in-process path of v12 (ROADMAP M10.3) changes how every
local project holds its documents: today the window's editors hold them and mirror them into the
registry of SPEC-0220; afterwards the document store of a backend in the window's process holds
them, and the window's editors are its replicas, as in a `local://` project. Before any window
changes, the registry and the store become one, and tests show that the five things a user and an
agent do to an open file behave the same on both paths. [ADR-0026 §1, SPEC-0220]

**Plan.** Four steps, each a pull request that lands alone; the default changes only in the last.
- **Step 1 (this version, details 1–6, AK-15, AK-16):** the registry backed by the store, in the
  editor and session crates. No window, setting or default changes.
- **Step 2:** a normal local project opens through the in-process path behind a setting that is
  off by default: its editors are replicas of the store, an agent's edit of an open file goes to
  the store (detail 3) and becomes one undo step of the window's editor (detail 5); macOS window
  tests repeat AK-15 in a real window on both paths.
- **Step 3:** the in-process path becomes the default and the old path goes; the Remote
  Development host list gets a `local://` entry (This Computer); several folders of one window
  share one in-process backend as a workspace set (SPEC-0364).
- Until step 3, `local://` (v12) stays the opt-in it is; its backend keeps mirroring into a
  registry of its own, so the window's agents do not see its documents before step 2 routes their
  edits to the store.

1. **One holder per entry.** An entry of the registry is held by editor views (SPEC-0220
   behaviour 2) or by a document store. While a store holds it, the entry shows exactly the
   store's text, **revision** and modified flag: the registry's revision is the store's, not a
   count of its own, so an agent's revision check (SPEC-0220 behaviour 8) is the store's.
   Editor views of a file the store holds count as views, but their publishes are ignored: the
   store is the only writer. The entry goes when the store and every view have let go.
   *Reason:* one source of truth; two writers would give one file two revisions.
2. **What the store mirrors.** Opening a document, every change of its text (any client's typing,
   an agent, a language server, the disk), a save, a move (the document keeps its revision under
   the new path) and the close by its last client.
3. **An agent's edit through the store** (SPEC-0220 behaviours 7 and 8). A `DocumentEdit` of a
   file the store holds is checked by the registry, with its messages ("no longer open in an
   editor", "changed in the editor meanwhile … read it again"), and applied by the store as one
   ordered edit of author `agent` whose ranges are those of the editor's `apply_edit` (the lines
   that differ, shrunk to the characters that differ), so carets in every window stay on their
   text. The document is then modified; when the edit says to save and the document had no
   unsaved changes, the store saves it. A save the store's disk check refuses (the file changed
   on disk) leaves the edit in place, unsaved, as the editor's save does (SPEC-0058 behaviour 10).
4. **All or nothing** (SPEC-0220 behaviour 14). An agent's change of several documents is
   checked in full before any is applied; one refused document refuses the whole change and
   nothing changes. The files of the change that are not open are the caller's, as before.
5. **The window hears the agent.** Every client of a changed document receives `doc.changed`
   with author `agent`, and `doc.saved` when the store saved it. The window takes an agent's
   change as **one undo step** of its editor, as the local editor does (SPEC-0220 behaviour 7);
   the user's Undo is then an ordinary edit of the window that the store orders like typing.
   This differs from a room (SPEC-0323 v10 behaviour 67), where other people's edits are no undo
   steps: in a person's own project an agent works for that person.
6. **Unchanged rules, now shared.** Save (the first save over a file changed on disk is refused,
   the second overwrites, SPEC-0058 behaviour 10), an external change (a document without
   unsaved changes follows the disk as one new revision; one with unsaved changes keeps its text
   and the window is told, SPEC-0058 behaviour 11) and close are the store's rules of v2 and
   already those of the local editor; AK-15 holds both paths to them.

## Details fixed in v14 (with reasons)

Step 2 of the plan of v13. The window code is the `local://` window of v12; what changes is how a
local folder reaches it and how agents' edits reach its store. [ADR-0026 §1, SPEC-0220]

1. **The setting.** `system.local_projects_in_process` (Settings › Appearance & Behavior › System
   Settings, "Open local projects through the in-process backend (preview)"), **off by default**.
   With it on, `open_project` — Open, the recent projects, the command line, a second start — opens
   a local folder as the `local://` window of v12; a file opens its project that way and then
   itself. A window already open for the folder, of either kind, comes to the front instead.
   Changing the setting changes only windows opened afterwards. *Reason:* the switch stays
   reversible until step 3 proves it.
2. **One registry.** Every `local://` backend of a window mirrors into the registry of the window's
   process, the one the window's agents read (SPEC-0220), not into a registry of its own as v12/v13
   had it. *Reason:* agents see the open files of the window as they do in a local window; detail
   3 routes their edits.
3. **An agent's edit of a file the store holds** (`edit_document_in`, `edit_documents_in`) goes
   to the window whose `local://` backend holds it. First every editor of the change meets its
   replica, so what the user typed is in the store; then the backend applies the change all or
   nothing (v13 details 3 and 4) with the registry's messages; then the window waits until its
   session has the agent's revisions (an in-process pipe; refused with "the window did not get the
   agent's change in time" after 5 s, which leaves the change applied in the store and the editor
   following it on its next look).
4. **One change, one holder.** A change whose files are held by more than one holder — a store
   and editor views, or two stores — is refused as a whole before anything changes: "the change
   spans project windows of different kinds; apply it per window". *Reason:* all or nothing is
   kept by one holder only; two holders would need a commit across them.
5. **One undo step.** The window's editor takes the agent's part of the change (the ranges its
   replica got from `doc.changed`) as one undo step, through the same diff as a local agent edit
   (`apply_reformat`), with the replica already at the agent's text so the editor does not send it
   back. ⌘Z is then the window's own edit, which the store orders like typing. A named change keeps
   no undo group of the window yet (SPEC-0193 v5 behaviour 10): each editor's ⌘Z takes back its own
   part. The store's save (the edit said to save and the file was unmodified) clears the tab's mark
   through `doc.saved`.
6. **MCP** (ADR-0008): `local_projects_in_process` with no arguments answers the setting; with
   `enabled` it sets it and saves the settings file. Effect: settings.
Open after v14 (step 3): the default, the old path removed, `local://` in the host list, several
folders as one workspace set, undo groups of named changes in store windows. v15 begins step 3
with the features of files on this machine (step 3a).

## Details fixed in v15 (with reasons)

Step 3 of the plan of v13, first part (3a): before the in-process path can become the default,
a `local://` window must do what a local window does with files of this machine. [ADR-0026 §1]

1. **The root is the folder.** A `local://` window's project root is the canonical folder itself,
   not an empty stand-in folder in the remote-projects state folder; the window's files and the
   store's documents have the folder's paths. Its Safe Mode is the folder's, as in a local window
   (a stand-in held no code, so a remote window turns it off). The state folder stays 0700; the
   project folder keeps its own permissions. *Reason:* every feature that reads or writes files of
   the project (bookmarks, tickets, TODO, the project's settings) then finds them where a local
   window finds them, and the step to the default changes no path.
2. **Files here or elsewhere.** A feature that was switched off "in a remote project" is switched
   off only where the project's files are on another machine (`files_elsewhere`: a remote project
   whose host is not `local://`). In v15: bookmarks (SPEC-0331), New Scratch File (SPEC-0059 v9.6
   behaviour 28), the TODO window's scan (SPEC-0334 behaviour 23) and the Tickets window
   (SPEC-0352). The other places that tell a remote-project window apart follow in further parts
   of step 3a, each with a window test on both paths. *Reason:* the reason for switching them off
   was the files' place, not the window's kind.
3. **Documents of the store and files outside it.** A file below the folder opens as a document
   of the window's backend; a file outside it (a scratch file, a library source) opens from disk
   as in a local window. A remote project on another machine opens every file through its
   session, as before.

4. **The commit area (v15.1).** In a `local://` window the Commit window reads its status from
   the backend's repository, as in any remote-project window, and keeps the changelists
   (SPEC-0335) and the commit message history (its file in the project) on this machine, as in a
   local window: the changelists follow each status the backend answers. The diff viewer changes
   a file of the folder as in a local window (an open file through its editor, so through the
   store). A project on another machine has none of these yet (SPEC-0335 behaviour 18).

5. **The AI windows (v15.2).** Memory (SPEC-0343), Knowledge, Session History (SPEC-0344),
   Change Sets (SPEC-0340) and the Cockpit (SPEC-0351) read records this machine keeps for the
   project: the memory and knowledge beside the grant file, the session history, the change sets
   and the cockpit's sources. In a `local://` window they read them as in a local window; only a
   project whose files are on another machine gets the message that they are kept for projects
   here. *Reason:* the records and the folder are on this machine, so nothing stands in the way.

6. **Run, debug and terminal (v15.3).** In a `local://` window the run configurations are read
   from the folder, a start is checked as in a local window (Safe Mode, the instance rule, the
   reasons a configuration cannot start, Before Run tasks), and Run, Debug, Attach to Process, the
   run markers of the editor, Run Anything's typed commands and the terminal's shells run on this
   machine through the window's own machinery; the folder's trust is this machine's, and its Safe
   Mode banner offers Trust Project. The terminal's tabs are saved in the project as in a local
   window. A project on another machine keeps the host's configurations, runs, debugger and
   shells (SPEC-0318). *Reason:* a `local://` backend would start the same processes on the same
   machine, so the window's own path gives the same result with every feature of a local window.

7. **Git actions (v15.4).** In a `local://` window the Git actions run on the repository of this
   machine as in a local window: stash and the stash popup, Fetch, Update Project and Reset to
   the upstream, Push, interactive rebase, the branch popup and its actions, the Update Info
   popup, and the Git log's commit actions, checkout and fetch. Credentials for the network
   actions therefore come from the vault as in a local project (`SPEC-0353` v6 behaviour 12e),
   and a checkout with local changes in the way asks the smart checkout question; the branch
   widget reads the folder's branch. The Commit window shows the new status after each action
   through the window's look at the repository (SPEC-0063 v6 behaviour 18), so no extra refresh
   is needed. A project on another machine keeps running them on its host (SPEC-0318).
   Two checks stay on every remote-project window, `local://` included: Commit saves the open
   documents through the store first, because a `local://` window's documents live in the
   backend's store and an editor's own save would bypass it; and the unsaved files the Commit
   window marks are the store's modified documents, for the same reason.

8. **Language features (v15.5).** A `local://` window's documents are the backend's, and the
   backend's language servers are the language server pool of this process, started for the
   folder; so the window asks them in two ways, and both reach the same servers. What a remote
   project already asks of its host stays asked of the backend: diagnostics, semantic colours,
   inspections, completion, hover, parameter info and navigation (SPEC-0318 details 8 and 9;
   Rename and the server's code actions were too until v21, see detail 22); usage highlighting joins them through `lsp.highlights`
   (SPEC-0318 v11), for every remote project. The features that read files of the project
   ask the pool directly, as in a local window, because the files are here: usage counts,
   parameter hints, the declaration marks of scripts and Java, code authors, the import hint, the
   project's ESLint (not in Safe Mode), the run rows of the context menu, Refactor This with the
   refactorings of a project file, and Safe Delete. Their edits reach an open file through its
   editor, so through the store, and other files on disk, as in a local window.
   Two checks stay on every remote-project window, `local://` included: the window never sends the
   texts of its editors to the pool, because the backend already keeps the pool in step with its
   documents and a second writer of the same document would race it; and a place in a document
   of the folder opens as a document of the backend (detail 3).

## Details fixed in v15.6 — the rest of step 3a (with reasons)

This section completes step 3a for the remaining places that told a remote-project window apart.

9. **Tabs, file types, Replace in Files.** In a `local://` window, as in a local window:
   - the open tabs are saved to the project and restored, and a closed tab can be reopened;
   - the icons of closed tabs come from the files;
   - the status bar shows the file type, and Override File Type acts on the project's files;
   - Replace in Files changes an open file through its editor, so through the store, and the
     other files on disk;
   - Copy Path's rows list the source folders, Synchronize reads the file colours again, and
     Save As writes a file of this machine;
   - the Java index of unused declarations reads the folder, and the test markers of JavaScript
     look for its test runner.

   *Reason:* the files are on this machine.
10. **Checks that stay on every remote-project window, `local://` included.** Each has one reason:
    - New, Rename and Delete in the project tree go through the backend, because its open
      documents must follow the file they belong to.
    - Cut, Copy and Paste of files and Move (F6) stay unavailable, because the backend has no move
      or copy of files yet, and a move behind its back would leave an open document at the old
      path.
    - The undo of file operations keeps no history there, because those operations ran in the
      backend.
    - Safe Delete of files from the tree deletes through the backend, for the same reason as Delete.
    - Line separators, encoding, the byte order mark and read-only are properties of the file's
      bytes, which a document of the store does not carry, so changing them would bypass the store.
    - Force Refresh does not compare open files with the disk, because the store keeps their text.
    - Typing, Save and Save All go to the store, because the documents live there.

- **AK-25 (v15.6)** Window (`local_window_parity.rs`): one script runs on both paths and ends the
  same. The status bar shows Plain Text for `a.txt`. Replace in Files replaces 3 occurrences in 2
  files, in the open editor and in the closed file on disk. A closed tab is reopened. The saved tabs
  are written to the project and restored. (detail 9)
- **AK-26 (v15.6)** Window (`crates/workbench/tests/local_window_safe_mode.rs`, Safe Mode switched
  on for the process): on both paths an untrusted folder shows Safe Mode, Run of its configuration
  says that it cannot start because the project is not trusted, and nothing runs.

## Details fixed in v16 — file operations of step 3b (with reasons)

Step 3 of the plan of v13, second part (3b, the default switch), first area: the project tree's
file operations. Before the in-process path can become the default, a `local://` window must
change, move, copy and delete files of this machine as a local window does, with their history.
This revises the checks of v15.6 detail 10 for New, Rename, Delete, Safe Delete, Cut, Copy,
Paste, Move (F6) and the undo of file operations. [ADR-0026 §1, SPEC-0275]

11. **File operations run here.** In a `local://` window, New, Rename, Delete, Safe Delete from the
    tree, Cut, Copy, Copy… and Paste of files, and Move (F6) from the tree work on this machine's
    folder as in a local window: the same checks, names, questions and status lines, and each is a
    step of the file operations' history (SPEC-0275 v16 behaviours 37–43), so the tree's Undo and
    Redo and the MCP tool `file_operation_undo` take it back and make it again. The backend sees
    each change through its file watcher, as it sees a change made in a terminal, and the tree
    lists the changed folders again at once. A project on another machine keeps New, Rename and
    Delete on its host and still has no Cut, Copy, Paste, Move or history of file operations; Cut,
    Copy and Paste from the tree's context menu now say so there too (they acted on the window's
    empty stand-in folder before). *Reason:* the files are on this machine; the operations and
    their history are the local window's, so nothing behaves differently when the default
    changes.
12. **Open documents follow.** (Revised by v21 detail 24: the tabs stay in place.) A file that is open in a `local://` window and is moved or renamed
    on disk by the window — Rename, Paste of a cut file, Move, or an undo or redo of one of them —
    is closed at its old path and opened as a document of the backend at its new path, in the main
    group; tabs of it in other groups close. A file with unsaved changes is not moved (the
    operations already refuse it with "Save the open file first"), so no unsaved text is lost and
    the store never holds two documents of one file. A deleted file's tabs close, as in a local
    window. *Reason:* the store keeps a document by its path; closing it before the file moves and
    opening it after keeps one document per file without a move method in the backend.
    Deviation from the local window: there a moved file's tabs follow in every group (SPEC-0275
    behaviour 21); here only the main group's does, until the window can open a store document in
    another group directly.

- **AK-27 (v16)** Window (`crates/workbench/tests/it/local_window_file_operations.rs`): one script
  runs on both paths and ends the same. Rename of the open `a.txt` to `z.txt` moves the file and
  its tab; the tree's Undo and Redo take the rename back and make it again, and the tab follows
  each time. Cut and Paste of the open `z.txt` into `dir` moves it and its tab; Copy and Paste of
  `b.txt` into `dir` copies it; Delete of `b.txt` is kept in Local History and taken back from the
  tree; the tree then lists `dir`'s files. (details 11 and 12)

## Details fixed in v16.1 — This Computer in Remote Development (with reasons)

Step 3b of the plan of v13: the Remote Development host list gets a `local://` entry.

13. **This Computer.** Remote Development (project mode of the Remote Host window, SPEC-0317 v3
    behaviour 1) lists a row `This Computer  local://` after the recent remote projects and before
    the SSH hosts. Choosing it puts `local:// <home folder>/` into the field with the focus there;
    the user completes the folder and Return opens it as the `local://` window of v12 (the folder
    rules of v12 detail 2 apply; a window already open for it comes to the front). The plain Remote
    Host window (files of an SSH host) has no such row, because it browses hosts over SSH.
    *Reason:* until now `local://` had to be known and typed; the row makes the in-process path a
    host like the others, as the plan of v13 says.

- **AK-28 (v16.1)** Window (`crates/workbench/tests/it/remote_development_this_computer.rs`):
  Remote Development lists `This Computer  local://` with only recent projects before it; choosing
  it fills the field with `local://` and the home folder; a folder typed after the host opens as
  the `local://` window titled `<folder> — This Computer`, whose files are not elsewhere.
  (detail 13)

## Details fixed in v16.2 — file encodings and properties of step 3b (with reasons)

Step 3b of the plan of v13: files of every encoding, and the file property actions (SPEC-0336),
in a `local://` window. This revises v15.6 detail 10 for line separators, encoding, the byte
order mark and read-only.

14. **What the store holds, and what opens from disk.** The backend's document store holds UTF-8
    text only and writes a file without regard to its read-only attribute. So in a `local://`
    window a file of the folder opens as a document of the store only when it is writable UTF-8
    text without a byte order mark and no other encoding was chosen for it in this run; any other
    file of the folder — Latin-1, UTF-16, one with a byte order mark, a read-only file — opens
    from disk as in a local window, with its encoding and attribute, and an agent's edit of it goes
    to its editor as in a local window (SPEC-0220, v13 detail 1: an entry is held by editor views
    or by a store). A file keeps the way it was opened while it is open. The file property
    actions work as in a local window: Convert Line Separators changes an open document of the
    store through its editor, so through the store; an encoding change, adding or removing the
    byte order mark and Make Read-only first take an open document of the store out of it — its
    tabs close and it opens again from disk — and then act as in a local window; with unsaved
    changes they are refused ("save <file> first; its text is held by the backend"), so no text
    is lost. A project on another machine keeps refusing them (SPEC-0336 behaviour 4).
    *Reason:* a store document of a Latin-1 file would be refused or garbled, and a store save of
    a read-only file would overwrite it; opening those files from disk keeps the local window's
    behaviour without a second writer of one document.
15. **Force Refresh.** In a `local://` window Force Refresh (⌥⇧⌘R) compares every open file with
    the disk as in a local window and reads the HEAD texts of their change markers again: a file
    opened from disk is compared by its editor; a document of the store follows the disk through
    the backend's file watcher, and its markers' HEAD texts come from the backend. A project on
    another machine keeps its own line. *Reason:* the files are here, so the user's way to say
    "look again" must reach them.

- **AK-29 (v16.2)** Window (`crates/workbench/tests/it/local_window_file_properties.rs`): one script
  runs on both paths and ends the same. A Latin-1 file opens as `café` in Windows-1252, a file
  with a byte order mark opens without it showing, a read-only file opens read-only; Force Refresh
  compares the open files with the disk and the Latin-1 file shows another program's change;
  Convert to CRLF of an open file and ⌘S write CRLF; Add BOM writes the mark; Make Read-only makes
  the open file read-only and its editor takes no edits. (details 14 and 15)

## Details fixed in v17 — the in-process path is the only one (with reasons)

Step 3b of the plan of v13, the switch itself: after the parity of step 3a and of v16 to v16.2,
a local folder opens through the in-process path, always. This revises v14 detail 1.

16. **One path.** `open_project` — Open, the recent projects, the command line, a second start, a
    file that opens its project — opens a local folder as the `local://` window of v12, whatever
    the settings say; a file opens its project that way and then itself, and a window already open
    for the folder comes to the front. The window that keeps a local folder's files in its own
    editors, without a backend, is no longer opened by anything of the product; it stays only for
    tests that compare the two. Settings › System Settings no longer shows "Open local projects
    through the in-process backend"; the setting `system.local_projects_in_process` is no longer
    read, and a saved value of it changes nothing. *Reason:* a default that a saved settings file
    overrides would leave existing users on the old path; parity is shown (v15 to v16.2), so the
    switch is not reversible by a setting.
    Open: the setting itself and the MCP tool `local_projects_in_process` (v14 detail 6) go in a
    pull request of their own, together with the settings format; until then the tool reads and
    writes a value nothing reads.

17. **An open project of this computer.** The `local://` window that `open_project` opens is
    registered as the folder's project window, as the window without a backend was: the folder
    moves to the front of the recent projects, the Welcome window goes, MCP over HTTP serves the
    folder to agents (SPEC-0094), and `open_project` brings the window to the front. Closing the
    window — its close button, Save All or Don't Save of its question — notes the project closed:
    the folder moves to the front of the recent projects and agents no longer reach it. Trust
    stays as v15.6 fixed it: Safe Mode and the banner's Trust Project…. *Reason:* without this the
    switch would drop local folders from the recent projects and from agents.

- **AK-30 (v17)** Window (`crates/workbench/tests/it/local_in_process_window.rs`): with the default
  settings `open_project` opens a local folder as the `local://` window, `project — This
  Computer`; the script of AK-17 ends every step the same there as in the window without a
  backend; the folder again brings that window to the front; a file opens its project that way,
  and the folder is in the recent projects (`open_file_path.rs`). (details 16 and 17)

## Details fixed in v18 — local folders as one workspace set (with reasons)

The last part of step 3 of the plan of v13: the folders this process opens through the
in-process path share one workspace set (SPEC-0364). [ADR-0026 §1, SPEC-0364]

18. **One set.** The `local://` folders of this process's windows are the workspaces of one set
    of SPEC-0364: a folder that a window opens is added to it (behaviour 20, ids by behaviour 2),
    the window's session reaches its workspace through the set as the process owner (behaviour
    17), and when the window's project closes — or the window goes — the folder leaves the set
    (behaviour 21; the set goes with its last folder). Each folder keeps its own backend, document
    store, host functions and room (behaviour 1); nothing of one folder is reachable from the
    session of another (behaviour 9). The window lists the workspaces of the set as it does for
    a host's set (`workspace.list`, `workspace.changed`, behaviour 24), its own marked current.
    A folder that the set refuses — inside or around a folder already open, or a 17th — opens
    with a backend of its own, as before v18; so does one opened with host functions other than
    the process's (tests). The set is not changed by any session, device or MCP tool (behaviour
    23): only opening and closing windows change it. *Reason:* SPEC-0364's isolation and routing
    are the ones a host set has; sharing them prepares one listener for every local project.
    Open: paired devices of a window (SPEC-0376) still reach that window's folder through its
    own listener; one listener for the whole set is M16's next step.

- **AK-31 (v18)** Window (`crates/workbench/tests/it/local_workspace_set.rs`): two folders opened
  with `open_project` each list both workspaces, `alpha` and `beta`; after beta's project closes,
  alpha lists only itself. (detail 18)

## Details fixed in v19 — the setting and its MCP tool are gone (with reasons)

The rest of v17 detail 16: nothing has read `system.local_projects_in_process` since v17.

19. **No setting, no tool.** The setting `system.local_projects_in_process` and the MCP tool
    `local_projects_in_process` (v14 details 1 and 6) no longer exist, and the settings schema
    (`docs/formats/settings.schema.json`) no longer lists the key. A file that was written while the
    setting existed stays readable, whatever value the key has: the user's `settings.toml` loads
    with all its other values, and the next save writes it without the key; a settings bundle
    (`.idcsettings`, SPEC-0303) is read as if the key were not there. Any other unknown key of a
    bundle is still refused. *Reason:* a switch that switches nothing misleads people and agents;
    a bundle is checked key by key, so without this rule one exported from an earlier build would
    be refused as a whole.

- **AK-32 (v19)** Unit (`crates/core`): a `settings.toml` with the key set to `true`, `false` or a
  text loads with the other saved values unchanged, and saving it removes the key; a settings
  bundle with the key is read without it, and one with another unknown key is refused naming that
  key. (detail 19)

## Details fixed in v20 — no save goes nowhere (with reasons)

Until v19 the editor of a file that moved with a refactoring in a `local://` window kept its new
name without a document in the backend's store. Saving it wrote nothing and said nothing, and
closing the window did not ask about it.

20. **The document follows the file.** When a refactoring of the window moves or renames an open
    file of a `local://` folder — Move (F6), a type renamed with its file, and an undo or redo of
    either — the backend's document at the old name is closed and the file at its new name becomes
    the document of the same editor, which keeps its text and undo steps. Unsaved changes in the
    editor go to the new document and stay unsaved; without unsaved changes the editor takes the
    file's text. The views of the file in other editor groups follow too, on both kinds of windows.
    *Reason:* the store keeps a document by its path, so an editor under a new path without a new
    document saves nowhere.
21. **A save nothing takes is an error.** Saving an editor whose text belongs to the backend while
    the backend has no document for it says in the status bar "Could not save <file>: …" and the
    tab stays modified. Saving in any editor group goes to the backend; a second view never writes
    such a file itself. Files the window holds without a document of the backend (scratch files,
    another encoding, v16.2 detail 14) save themselves; closing the window asks about their
    unsaved changes as well, and Save All writes them. *Reason:* unsaved text is lost at the next
    close when a save only looks as if it had worked.

- **AK-33 (v20)** Window (`crates/workbench/tests/it/local_window_file_operations.rs`, on both kinds
  of windows): an open file is moved with F6, typed into and saved: the bytes on disk at its new
  place are the editor's and nothing is written at the old one; the same after the move is undone,
  after Rename and its undo, after Cut and Paste of the file and of its folder, for a Java file
  whose package line changes with the move, and from a second editor group. (detail 20)
- **AK-34 (v20)** Window (same file): a save the backend cannot take says "Could not save", and the
  tab stays modified; a file moved by another program is saved where its tab says; closing the
  window asks about an unsaved Latin-1 file, and Save All writes it. (detail 21)

## Acceptance criteria added in v22

Version 21 with AK-35 to AK-37 is reserved for M10.3.

- **AK-38 (v22)** Unit (Unix): while a second thread keeps swapping a folder of the project with a
  link to a folder outside, 14,000 reads, writes, creations, renames, deletions and listings leave
  the outside folder as it was and never return anything of it. (behaviour 18b)
- **AK-39 (v22)** Unit (Unix): links inside the project work, relative, absolute and in a chain, also
  for creating below missing folders; links outside are refused; deleting a folder leaves what its
  links name; a named pipe is refused within 1 s. (behaviour 18b)

## Acceptance criteria added in v23

- **AK-40 (v23)** Unit (Unix): while a second thread keeps swapping a folder of the project with a
  link to a folder outside, opening, saving and re-reading documents, the file changes of a room with
  their undo and the watch's listing leave the outside folder as it was and never show or keep
  anything of it. (behaviour 18b)
- **AK-41 (v23)** Unit (Unix): deleting a folder with links and a pipe in a room neither waits nor
  keeps what the links name; the folder is gone and the link's target is not. (behaviour 18b)
- **AK-42 (v23)** Unit (Unix, `crates/operations/src/export/tests.rs`): a folder swapped for a link at
  40 moments of an export never brings a file from outside into the archive. (behaviour 18b)

## Acceptance criteria added in v24

- **AK-43 (v24)** Unit (Unix): while a second thread keeps swapping the folder the local history
  lies in with a link to a folder outside, 1,500 saves leave the outside folder as it was; each save
  either has its entry or names the gap, and both happen. An overwrite records the replaced text
  first; an entry naming `../../../secret` as its contents is not read. (behaviour 18b)

## Details fixed in v21 — one undo step and tabs in place (with reasons)

Three differences between a `local://` window and the local window it replaced, found while
closing ROADMAP M10.3. The first revises v15.5 detail 8, the third v16 detail 12.

22. **Refactorings are planned and applied by the window.** In a `local://` window Rename and the
    server's code actions, with their preview, are planned through the language server pool of this
    process on the editor's text and applied as in a local window: open files through their
    editors, so through the store, the others on disk, all as one undo group (SPEC-0193
    behaviours 1 to 6). So the review of occurrences in comments, strings and text files
    (SPEC-0148 behaviours 2 to 4) works there, and a Java type takes its file along (SPEC-0148 v2
    behaviour 6). A project on another machine keeps `lsp.rename` and `lsp.apply_action` on its
    host. After a file moved with a refactoring the window sends its text to no language server
    when the text belongs to the backend, which does it itself (v15.5 detail 8). *Reason:* applied
    by the backend, each open file got a step of its own and the files on disk none, so ⌘Z took a
    rename back in one file and left the others with the new name.
23. **An agent's named change is one undo group.** A change of files a store holds that has a name
    (SPEC-0220 v4 behaviour 15) is kept as an undo group of the window, as SPEC-0193 v5 behaviour
    10 says for the local window, with the files the change writes to disk. The window waits, at
    most one second in all, until each editor has taken its part. An editor that has not by then
    takes it with the window's next look; then no group is kept, and each file's Undo takes back
    its own part. *Reason:* as detail 22; a group that misses a file would undo the others alone.
24. **Tabs stay in place.** An open file of the store that the window moves or renames on disk —
    Rename, Paste of a cut file or folder, Move, or an undo or redo of one of them — keeps its
    tabs, in every editor group, with their views, places and undo steps (SPEC-0275 behaviour 21);
    the document follows as in detail 20, and a new file extension brings its language. Where a tab
    already goes by the new name (its file was deleted by another program before), that tab stays,
    with what was typed into it, and the moved file's tabs close. A file the window opened from
    disk (v16.2 detail 14) opens from disk at its new name. *Reason:* until v20 tabs in other
    groups closed, and Undo no longer reached what was typed before the move.

- **AK-35 (v21)** Window (`crates/workbench/tests/it/undo_redo.rs`, `clangd`, on both kinds of
  windows): a rename that changes an open file and a file on disk is one ⌘Z and one ⇧⌘Z, with the
  same texts, refusals and status lines; a code action is one step too. Same with `jdtls`
  (`crates/workbench/tests/it/local_window_file_operations.rs`): a renamed Java class takes its
  file along, the file is saved under its new name, and undo and redo take the name and the text
  back and forth. (detail 22)
- **AK-36 (v21)** Window (`undo_redo.rs`, on both kinds of windows): an agent's named change of two
  open files and one on disk is one ⌘Z and one ⇧⌘Z and is refused after typing in one of them.
  (detail 23)
- **AK-37 (v21)** Window (`local_window_file_operations.rs`, on both kinds of windows): a file
  shown in two editor groups is renamed, and the rename is undone and made again: each group keeps
  its tabs and its active tab, typing in one view shows in the other and is saved at the file's
  place, and in a `local://` window Undo still takes back what was typed before the rename.
  (detail 24)

## Details fixed in v25 — the services of a file of this machine (with reasons)

The rest of ROADMAP M10.3 after v21: four places that told a `local://` window apart by its
remote project, not by the place of its files (v15 detail 2). They follow detail 2 now: what reads
the project's files or runs its code is switched off only where the files are on another machine
(`files_elsewhere`); a project on another machine keeps what it had. Two checks stay on every
remote-project window: the window never sends the texts of its editors to the language server pool
for diagnostics (v15.5 detail 8), and a document of the folder is saved through the store.

25. **Typing.** Typing in an editor of a `local://` window goes to the backend as before (v3
    behaviour 9) and then starts what it starts in a local window: the preview tab becomes a normal
    tab (SPEC-0059 v9 behaviour 17), the place counts for Recent Locations (SPEC-0069 v2), Kotlin's
    declaration marks follow (SPEC-0320 v4 behaviour 20), the project's ESLint (not in Safe Mode)
    and the SQL inspections check the text after their delays (SPEC-0123 behaviour 2, SPEC-0192
    behaviour 7), the inline completion and the plugins' inspections are asked, and the TODO
    window's current file follows (SPEC-0334 behaviour 12). *Reason:* since v17 every project opens
    in such a window, so these were gone for every local project without a word.
26. **Saving.** A save of a document of the folder starts what a save in a local window starts —
    the build files are looked at, the source roots are read again after a JVM source, a host's
    file opened as a copy is sent back (SPEC-0121 v7 behaviour 4), ESLint, `.editorconfig` read again by every open editor
    (SPEC-0137 behaviour 2), the TODO scan and the reference index — once the backend has answered
    that the file is written, not when the editor asks for the save: the store writes in the
    background, and each of these reads the file on disk. A save the backend refuses starts none of
    them. The hot swap of a saved Java source follows the answer as before. *Reason:* as detail 25.
27. **Opening.** A file of the folder opened as a document of the backend gets what it gets in a
    local window: the plugins' file type and inspections, ESLint, the SQL inspections and the
    catalog of the file's connection, the reference index on the first Java or Kotlin file and the
    unused declarations against it (SPEC-0098 v12 behaviour 26), the project's own code style
    (SPEC-0150 v6 behaviour 8) and the look for a changed `.editorconfig` or scheme (SPEC-0137 v2
    behaviour 2b). Its diagnostics, change markers and run markers stay the backend's (v15.5
    detail 8). *Reason:* as detail 25.
28. **Navigation by file.** Quick Definition (SPEC-0081 v4 behaviour 6) and the actions that find a
    file by the active file's name — Go to Test, Go to Related, Header/Source and Test… (SPEC-0071
    v10 behaviour 15) — work on a document of a `local://` folder as in a local window. Quick
    Definition asks the language server pool of this process on the editor's text, as a refactoring
    does (detail 22). Where the files are on another machine they are refused with the reason, as
    before. *Reason:* they read the project's files, which are here.

- **AK-44 (v25)** Window (`crates/workbench/tests/it/local_window_services.rs`, on both kinds of
  windows): typing an unsafe `DELETE` into an open `.sql` file shows its warning without a save.
  (detail 25)
- **AK-45 (v25)** Window (same file, on both kinds): saving a changed `.editorconfig` changes the
  indentation of another open file once the save is written. (detail 26)
- **AK-46 (v25)** Window (same file, on both kinds): a `.sql` file with an unsafe `DELETE` shows its
  warning as it opens, and a Java file takes the indentation of the project's own code style.
  (detail 27)
- **AK-47 (v25)** Window (same file, on both kinds): Go to Test from a class opens its test; with
  `clangd`, Quick Definition shows the source of a function defined in another file. (detail 28)

## Details fixed in v26 — a moved file is saved where it is (with reasons)

Until v25 the outcome of a save depended on who was faster. The backend learns of a file that left
its place from its file watcher, some time after it happened. A save before that was refused as a
conflict; a save after it, from a window that had not heard yet, wrote the file at its old place
without a word. `fs.rename` of another client, which the backend carries out itself, went the same
way: the document stayed at the old name, and saving again put a second copy of the file there.

29. **A member's move takes the document along.** `fs.rename` moves the file and its open document,
    or the documents below a folder, in one step: no save and no edit comes between. The document
    keeps its text, revision, unsaved changes and clients, and each client gets `doc.renamed {doc,
    to}`, as in a project room (SPEC-0323). The old name stays valid for requests already on their
    way, so an edit or a save sent before the client heard of the move reaches the file at its new
    place. The client's recovery copy goes by the new name. The window's tabs follow in every editor
    group, with views, undo steps and unsaved changes (detail 24). A target name another open
    document still has (its file was deleted) is refused with `conflict`: its unsaved text would be
    lost. This holds for every window with a backend: `local://`, SSH and paired, with a project
    room and without. *Reason:* the backend made the move, so nothing has to be guessed; the text
    belongs to the file, not to its former name.
30. **A file that is gone is asked about, whoever notices first.** A move the backend did not make
    (a terminal, an agent's `move_file` or `rename_file`, which work on the disk) looks like a
    deleted and a new file; the tab keeps its name (AK-34). A save that finds the document's file
    gone writes nothing and asks, before the watcher told the backend as after it, and in the same
    words; saving again writes the file where the tab says, and the moved one is not touched. The
    question stands in the status bar until it is answered or a newer note replaces it, also past
    the 10 s of SPEC-0070 behaviour 4d: the next save overwrites, so what it will do stays in view.
    *Reason:* creating the file again at a place it was moved away from is the user's decision, and
    must not depend on timing.

31. **Completion as in a local window.** The completion list on a document of a `local://` folder
    asks the language server pool of this process on the editor's text, as Quick Definition does
    (detail 28), not `lsp.complete` of the backend. So the list names the class each Python member
    comes from (SPEC-0072 v10 behaviours 44 and 45), has the types, documentation and import edits a
    server gives only when asked for one item (SPEC-0072 v8 behaviour 28), and the entries of the
    plugins and of the configuration files. A project on another machine keeps `lsp.complete` and
    has no origins, as before. *Reason:* the answer of `lsp.complete` leaves out the server's own
    item, without which none of these can be asked for; the server is the same one.

- **AK-48 (v26)** Session (`crates/session/tests/it/session.rs`): one client has a document open with
  unsaved changes, another moves the file, then its folder; an edit and a save the first one sends
  before it hears of the move reach the file at its new place, without a conflict and with nothing
  written at the old one; a target name of an open document is refused. Window
  (`crates/workbench/tests/it/local_window_file_operations.rs`): the tab follows such a move, also
  when it is saved before the window looked. (detail 29)
- **AK-49 (v26)** Unit (`crates/session/src/docs.rs`): a save of a document whose file is gone is a
  `conflict` before and after the backend noticed. Window (same file as AK-48): in both orders the
  first save says "save again to overwrite it", which still stands after 10 s, writes nothing and
  leaves the tab modified; the second writes the file where the tab says. (detail 30)
- **AK-50 (v26)** Window (`crates/workbench/tests/it/local_window_services.rs`, on both kinds of
  windows, with pyright): after `item.` a method of the class shows its type and names the
  class, and one of a base class in another file names that one. (detail 31)

## Details fixed in v27 — the first window is the in-process window (with reasons)

v17 detail 16 said that nothing of the product opens a window without a backend. The first window
of a start was left out: `ferris-idea launch`, a double click and `ferris-idea ui <folder>` still
opened one, so pairing a device, device access and shared editing were missing in it until the
project was closed and opened again. This section makes detail 16 true for every start.

31. **The first window.** The first window of a start on a folder — given on the command line, by
    `launch` or `ui`, or the last project reopened — is the `local://` window of v17, with its title
    and its close button. What a start does beside it stays: the file named on the command line
    opens in its focused tab (SPEC-0094 v7 behaviour 19), an untrusted project is asked about at
    once (SPEC-0278 behaviour 1), the startup animation goes when the window has drawn
    (SPEC-0355 behaviour 23), and `FERRIS_IDEA_UI_BACKGROUND=1` starts it minimized (SPEC-0319
    behaviour 55). The one window without a backend that the program still opens is the
    self-test's (`ferris-idea ui --selftest`): the self-test's view is that window's root, around
    the workbench, and its steps check the editors' own files. *Reason:* what needs the store of
    the process has to work in the window people have, not only in the second one.
32. **A first project that does not open.** When the in-process window cannot be opened — the
    state folder cannot be made or is not private, the folder is gone — the Welcome window opens
    and says which folder did not open and why; the same line goes to the error output. No window
    of another kind opens instead. Without any window (no display) the start ends with the error,
    as before. *Reason:* a silent fallback is the defect this version repairs.
33. **Tabs and terminals come back.** The documents of remembered tabs arrive from the backend one
    after the other. The order, the pins, the groups, the active tab and the focused group of
    SPEC-0059 v9.1 behaviour 22e are put back once all of them have been answered; a file that
    does not open is left out, and one the user opened meanwhile stays, in front. Until then the
    remembered tabs are not written, so closing early keeps them. A window opened with a file of
    its own keeps that file alone, as a local window does. The saved terminal tabs of the project
    (SPEC-0205 behaviour 6) come back too. *Reason:* the tabs came back in the order of the
    answers, without pins and groups, and were saved so; the saved terminals were never started
    and were written over by the first new one.
34. **What a file shows.** Opening and saving a file of the folder asks for its usage counts,
    declaration marks and code authors and refreshes the Spring and Python models, and a new HEAD
    asks for the authors again, as in a local window; v15.5 detail 8 meant this, but only
    switching the setting asked. Paths of a `local://` project are shown with `~` for the home
    folder, beside the project's name and in the lists. The window draws again when it becomes
    active (SPEC-0108 v4 behaviour 12) and saves when it loses the focus if the setting asks for
    it (SPEC-0337 behaviour 2). *Reason:* people see today's first window as the measure.

Open after v27: a project opened with File › Open, from the recent projects or from the Welcome
window shows Safe Mode and its banner, but does not ask about trust at once as SPEC-0278 behaviour
1 says (detail 17 kept v15.6). Safe Mode protects it in the meantime.

- **AK-51 (v27)** Window (`crates/app/src/first_window_tests.rs`, in a process with a home and a
  settings folder of its own): the start-up work of `launch` on an untrusted folder with a file
  opens one window, asks about trust, is in the recent projects, shows the file in the active tab
  and `~/greeter` beside the name, and *Pair a Device…* reaches its set-up. (detail 31)
- **AK-52 (v27)** Window (same file): with a file in the place of the state folder no project window
  opens and the Welcome window names the folder. (detail 32)
- **AK-53 (v27)** Window (`crates/workbench/tests/it/local_window_restored.rs`, on both kinds of
  windows): three tabs with a pin, a second group and the active tab, two saved terminals and the
  authors of a function come back the same. (details 33 and 34)
- **AK-54 (v27)** Window (same file): a window closed before the backend has answered leaves the
  remembered tabs as they were. (detail 33)

## Details fixed in v29 — the files of a `local://` window are here

35. **What the window says about its files.** Open Containing Folder (Reveal in Finder) shows a file of a
    `local://` window in the file manager; only a project on another machine answers that the file is on the
    host. The question on closing with unsaved text says "1 file is unsaved" and names the file by its path,
    as the questions on quitting and before a run do; for a project on another machine it stays
    "1 remote file is unsaved" and `host:folder/file`. *Reason:* both asked whether the window has a
    backend, which every window has since v17, and not whether the files are elsewhere (v15 detail 2).

- **AK-55 (v29)** Window (`crates/workbench/tests/it/local_files_are_here.rs`): both texts in a `local://`
  window and in the window of a project on another machine. (detail 35)

## Details fixed in v30 — the offer of kept copies

36. **The offer holds the keyboard.** The offer of behaviour 13 opens once the window's remembered tabs and
    a file it was opened with are there or could not be opened. It has the keyboard focus from the
    start, so ↓, ↑, Enter and Escape answer it and nothing typed reaches the file behind it. When it
    closes, the editor has the focus. *Reason:* files come from the backend in the background since v17,
    `local://` windows included. Each file that arrived after the offer took the focus: the offer closed
    unread, or it stayed visible while Enter added a line to the file. This does not depend on the system.
37. **Not saving is final, for the files asked about.** When a person answers the question about
    unsaved changes with not saving them (Don't Save for tabs or for the window, Close Without Saving, Quit
    Without Saving), the copies of the files that question was about are removed, on this computer and
    for a project on a host alike. Nothing writes them again afterwards, not even an answer of the backend
    that was still on its way. Every other copy stays: of a file that changed after the question was
    asked, of a file nobody was asked about, and all of them after Cancel, a crash, a kill, a window that
    goes without an answer, or a close by an agent or a command line. If a copy cannot be removed in time,
    it stays and is offered: a needless offer is better than lost text.

- **AK-56 (v30)** Window (`crates/workbench/tests/it/restore_offer.rs`): a project with remembered tabs and a
  kept copy opens; Enter restores the text, ↓ and Enter discard the copy, neither changes the file
  behind the offer otherwise, and the next key goes to the editor. (detail 36)
- **AK-57 (v30)** Window (same file): Don't Save on a tab removes that file's copy, Cancel removes none, and
  another file's copy is offered at the next opening; the same for closing the window, Close Project and
  quitting, where a file changed while the question waited keeps its copy; a window that goes while the
  question is open keeps every copy. Session (`crates/remote/tests/it/live.rs`): a dropped copy is not
  written again by late answers. (detail 37)

## Details fixed in v31 — a save that ends something

38. **What the editor shows is what is saved.** Save All when a window, a project or the program closes, Save
    in the question of a tab, saving before a run, a build or a commit and saving when the window stops being
    the active one save the text their editors show at that moment.
    - Editor and session meet and the save is sent in one step nothing can come between. An edit the session
      refuses is not followed by a save.
    - While the session is busy with something else it is tried again, at most 2 seconds for all files
      together; the saving does not hold the window longer than that.
    - What was not saved stays unsaved: the tab keeps its mark, nothing closes or quits, and the file is
      named, for the window's close button in the status bar.
    - An editor is marked as saved, and its recovery copy goes, only when the text on the disk is the
      text it shows.
    *Reason:* the last keys typed while the session was busy were not in the text it saved; the editor was
    marked as saved all the same, the window closed, and those keys were gone without a word.

- **AK-58 (v31)** Window (`crates/workbench/tests/it/close_save_all.rs`), each for the close button of the
  window, Close Project and quitting: everything is on the disk when it ends, with one window and with two;
  the last key typed into a busy session is saved; with a session that stays busy nothing ends, the file is
  named, its text and recovery copy stay, and the next Save All saves; a file changed on the disk is not
  overwritten and keeps the window open. (detail 38)

## Out of scope
Language servers, search, index, Git, terminal, run configurations, build tools and database
connections on the host (M6.12 step 4, next spec; the protocol families exist in ADR-0026), port
forwarding (step 5), MCP tools acting on remote documents through the project route (step 6),
remote debugging (M6.13), hosts of another platform, Windows hosts, containers, WSL and paired
`--pair` channels (M6.14), several windows on one session, remote control (M16).

## Details fixed in v32 — saving over a file that changed on the host

39. **The question of SPEC-0026 behaviours 7 to 9 holds here too;** detail 30's "save again to overwrite it" is
    gone. The window reads the host's text for the question.
    - The host looks and writes in one step: `doc.save` with `overwrite` takes `over`, the hash of the
      text the question was about (empty: the file was gone), and is a `conflict` when the file holds
      anything else by then. Without `over` it overwrites as before, for older windows. `fs.read` answers
      with that `hash`. An older host does not know `over`: it overwrites also a text that came after the
      question, and keeps it in its local history as before.
    - *Load the Other Version* puts the host's text into the document as an edit and saves it, so that the
      document counts as saved.
    - A file that is gone has the answers *Write It Again* and *Cancel*. A file whose text is over 512 KiB or
      not UTF-8 has *Overwrite* and *Cancel*.
    - A text restored after a lost backend whose file differs asks in the same way, also when a tab
      or a project closes with Save.

- **AK-59 (v32)** Window (`crates/workbench/tests/it/save_asks.rs`): AK-7 to AK-10 of SPEC-0026 over a session,
  and a file that is gone. Session (`crates/session/src/docs.rs`): a save over the text the question was
  about writes, one over a later text is a conflict and writes nothing; an agent's saving edit is refused.

## Known deviations from the reference
Not compared yet. Decided independently of the reference and kept unless the comparison shows a
better behaviour: the backend is the window's own build checked by SHA-256 (no download from a
vendor server); host keys are only accepted outside the IDE (SPEC-0121); typing never waits for the
network; edits made during a break are kept and replayed.

## Open points — compare after the OBS on the reference's remote development
Nothing below is taken from the reference; each point is checked in the observation (M6.12 step 1)
and then confirmed, changed in a new version of this spec, or recorded as an improvement
(`IMP-nnnn`) when the reference is weaker.
1. Entry points and the steps of the connect dialog (host list, folder choice, recent projects,
   progress, cancel).
2. How the reference brings its backend to the host (download source, version matching, checksum),
   and how long the first and later connections take.
3. What the window shows about the connection (title, status bar, indicator, latency) and which
   actions it offers there.
4. Behaviour during a network break: are editors editable, what happens to unsaved text, to saves,
   to running programs and terminals; how long the host side waits; how reconnection is shown.
5. Behaviour after the host side was restarted, and after the window crashed during a break.
6. Typing latency over a slow connection (same delays as AK-8).
7. Closing the project: what happens to the backend and to running programs on the host.
8. Concurrent edits of the same file by an agent or a second client during a session.
9. Security behaviour visible to the user: host key handling, what listens on the host and on the
   local machine during a session (observed from outside with OS tools only, RESEARCH_BOUNDARIES
   section 3).
