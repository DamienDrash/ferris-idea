# SPEC-0323: Project room on the server (first slice of M6.15)

- **Version:** 34 · **Date:** 2026-12-25 (v34: a removed person is told; behaviour 117, AK-93); 2026-12-25 (v33: a window takes no typing from a viewer and says why, and an
  edit refused for lack of rights is asked once; behaviour 116, AK-92); 2026-12-24 (v32: where a server runs no programs nothing is released, and Git's own
  files are out of everybody's reach; behaviour 104, AK-79); 2026-12-24 (v31: which runs and debug sessions of the owner go through the
  backend, what was shared ends with the sharing, a window that may only watch opens the Terminal tool
  window without a shell, and where undo by group ends; behaviours 111, 112, 114, 115, AK-86, AK-88 to
  AK-91);
  2026-12-23 (v30: what the window says while a project is shared: who can
  reach it before the start, somebody who waits while no dialog is open, and how letting in went;
  behaviours 107, 108, 111, 113);
  2026-12-23 (v29: a project of this computer is shared from its
  window, with one guest at a time let in by code, digits and the role the person at the machine
  gives, and nothing of it stays when it ends; behaviours 107 to 113, AK-83 to AK-89; a button
  shares a terminal and the window's Undo takes a rename back, behaviours 114 and 115, AK-90 and AK-91); 2026-12-23 (v28: the Share dialog and the room's strip in the Debug tool
  window work with the keyboard alone and with the mouse alone; behaviours 105 and 106, AK-81 and
  AK-82); 2026-12-23 (v27: an account's `admin` manages from every sign-in and runs
  only in the one it released with a passkey of its own; behaviours 102 and 104, AK-79 and AK-80); 2026-12-23 (v26: how `runner` belongs to one sign-in of a person signed in
  by account, and what ends it; behaviour 102, AK-75; a refactoring the host carries out is one change
  of its person, behaviour 4, AK-76; a real `git pull`, AK-77); 2026-12-22 (v25: a server's keeper holds the files of a room, sealed
  (SPEC-0385), and a room that cannot be read is refused instead of passing for none; behaviours
  26, 27 and 103, AK-73 and AK-74); 2026-12-22 (v24.1: the comments use the role the window knows from
  the room and keep it while the connection changes, behaviour 60, AK-34); 2026-12-21 (v24: no link hands out more than `editor`, links that
  exist already included; `runner` is given only to a person, and for people signed in by account
  only to one signed-in session; behaviours 78, 84, 101 and 102, AK-72); 2026-12-21 (v23: an admin gives and takes a person's role in the
  Share dialog, `runner` only after a sentence that says what it allows; a change is saved before
  it is final, works at once also against what the person was just typing, is audited with the old
  and the new role, and no link raises a role an admin chose; behaviours 97–100, AK-68 to AK-71);
  2026-12-21 (v22: the owner of a debug session chooses in the Debug
  tool window whether others in the room may watch or control it; behaviour 96, AK-67);
  2026-12-21 (v21: the Debug tool window lists the
  debug sessions others in the room share and opens them there, to watch or to control;
  behaviour 95, AK-65 and AK-66);
  2026-12-21 (v20: everybody follows a member's step: when the
  program of a shared debug session runs again for a member, the owner and the watchers are told
  so with the member's name, and the owner's window follows; behaviour 94, AK-64); 2026-12-21
  (v19: links to a paired host in the window: the Join
  dialog reads them, says whether this device is paired with the host before anything connects and
  joins over the paired channel, and the Share dialog of a project opened over that channel makes
  them; behaviours 91–93, AK-62 and AK-63); 2026-12-21 (v18: a removal is saved before it is final and refused
  when it cannot be saved; once the owner stops sharing a terminal nobody watches or types,
  whoever was joining or typing at that moment included; behaviours 16 and 71, AK-60 and AK-61);
  2026-12-21 (v17: joining over the paired channel and debugging
  together: a room link may name a paired host by the hash of its pairing key, a link never pairs
  or pins, the device is the person and its rights cap the link's role; the owner of a debug
  session shares it read-only or for control, members watch what the adapter sends, and members
  with the `debug` right step, pause, continue, inspect and evaluate through `dap.request`, every
  such call audited, breakpoints and the end of the session staying the owner's; behaviours
  83–90, AK-55 to AK-59); 2026-12-20 (v16: undo per person survives a restart of the
  backend: undo and redo entries name the step they reverse, and a backend that loads a room
  rebuilds every person's steps from the journal; behaviour 82, AK-54); 2026-12-20 (v15: links, roles, presence and guests made safer
  for a room that lives on the server: every link ends, 1 day by default and at most 30 days, a
  stored link without an end ends 30 days after it was made; no link hands out `admin`; a
  presence document is a path inside the project; an agent's name holds no control character;
  guests see no ports of the host; the honest statement names the web path; behaviours 17, 27,
  77–81, AK-49 to AK-53); 2026-12-16 (v14: the team memory file
  `.ferris-idea/memory/team.toml` (SPEC-0343 v7, ROADMAP M14.6) is shared like any project file,
  the rest of `.ferris-idea/` stays local; behaviour 76, AK-48); 2026-11-25 (v13: following someone into their run: the window
  tells of other members' runs in the status line, and a run started by the person followed opens
  read-only in the Run tool window; behaviour 75, AK-47); 2026-11-25 (v12: a measured latency budget for typing together:
  another person's keystroke reaches a window's replica within 100 ms at the 95th percentile,
  without the network; behaviour 74, AK-46); 2026-11-25 (v11: runs and terminals in the room: members see the
  runs of everyone in the room and watch their output read-only, a terminal is shared only by its
  owner and only read-only unless the owner allows typing, typing and stopping need the `runner`
  role, a watcher that stops reading never slows the owner, guests see none of it, and members hear
  of others' runs and shared terminals; the MCP tool `room_runs`; behaviours 68–73, AK-42 to
  AK-45); 2026-11-24 (v10: typing together in the window: another person's
  change sets appear in an open editor of the remote project window without a question and
  without a save, the window's typing reaches the room, a change made against an older text is
  moved past the window's newer typing so that the room and every window end with the same text,
  and the window's undo takes back only its own typing; behaviour 67, AK-41);
  2026-11-19 (v9, numbered after v7 of #1072 and v8 on main: the
  room's history in the window: a Room History dialog from File, Find Action and the Share dialog
  listing changes and editing phases newest first with author, time, files and a summary, the
  diff of a row, and Restore this version for editors and above with an inline confirmation, as
  one new change of all its files; the room gains `room.diff` and `room.restore` with `docs`;
  the MCP tool `room_diff` and `docs` for `room_restore`; behaviours 61–66, AK-36 to AK-40);
  2026-11-19 (v8, numbered after v6 of #1065 and v7 of #1072: comments
  in the editor window: a mark in the gutter on lines with comments, with the count when there
  are several, a thread popover with author, time, text and resolved state, Add Comment on the
  caret's line from the editor's menu and Find Action, replies, resolving and reopening, deleting
  one's own, marks that follow their lines, plain text only, the roles of the room; the room gains
  replies, reopening, `room.delete_comment` and the notification `room.comments_changed`; the MCP
  tool `room_comment`; behaviours 53–60, AK-31 to AK-35); 2026-11-19 (v7: joining by link from the window: a link that carries
  the host, its port, the project folder, the SHA-256 fingerprint of the host key, the room, the
  role and the end besides its secret; File › Join Project by Link… shows all of it before anything
  connects, checks the fingerprint against the user's own known hosts, refuses a different key as a
  possible attack, explains how to add an unknown key instead of accepting it, and opens the remote
  project window in the room; the MCP tool `room_join_link`; behaviours 44–52, AK-26 to AK-30);
  2026-11-19 (v6: the second part in the window: a Share dialog that
  starts the room, makes expiring links with a role and copies them only on a click, lists and
  revokes links, lists the people with their roles and lets an admin remove one, and a room widget
  in the status bar; `room_presence` also says what the widget shows; behaviours 37–43, AK-22 to
  AK-25); 2026-11-19 (v5: the first part in the window: the other
  participants as avatars in the main toolbar, their carets and selections in the editor with a
  fading name label, following a person, the window's own place sent to the room, and the MCP tools
  `room_presence` and `room_follow`, behaviours 30–36, AK-17 to AK-21); 2026-11-19 (v4: going away, coming back and returning after being
  shown as gone reach the others as notifications, behaviour 10, AK-6; presence has a fixed shape
  and size, behaviour 21, AK-16); 2026-11-12 (v3: the merged text is written back only over the file
  just read, behaviour 5, AK-4); 2026-11-10 (v2, Project Owner's decision of 2026-11-09 evening:
  guests see no participant ids and nothing else identifying, behaviour 21a, AK-15; "organisation"
  stays the server's SSH users and paired devices, behaviour 18)
- **Sources:** [`REMOTE_AND_MOBILE.md`](../architecture/REMOTE_AND_MOBILE.md) section M6.15 and the
  Project Owner's decisions of 2026-11-07 and 2026-11-09 (`GEN`), [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md),
  [`ADR-0026`](../adr/0026-session-protocol-window-and-serve.md), SPEC-0317, SPEC-0318, SPEC-0321 (`GEN`);
  v7 also SPEC-0121 and IMP-0044 (host keys stay with the system OpenSSH), SPEC-0053, SPEC-0282,
  [`ADR-0021`](../adr/0021-ferris-idea-file-formats.md); the `SHA256:` fingerprint form and the
  `known_hosts` format of OpenSSH (`ssh-keygen(1)`, `sshd(8)`), RFC 3986 for the link (`STD`);
  operational transformation and selective undo as in the published Jupiter and GOT work (`GEN`).
  The improvements over the reference come from public documentation and reports already recorded in
  `REMOTE_AND_MOBILE.md` (`DOC`, `GEN`).
- **Feature matrix rows:** F-089
- **Status of the comparison:** the roadmap asks for a side-by-side with the reference's Code With
  Me first. **It is still outstanding**: this slice was written without screen control and without
  touching the reference; nothing here comes from observing it. The main session does the
  comparison; what it finds becomes a new version of this spec. The window part of v5 follows the
  general arrangement of shared editing in IDEs (people as round avatars at the right of the main
  toolbar, carets in each person's colour, a follow mode; `GEN`, ADR-0009) in our own words and
  look; its sizes, colours and timings are our own choice until the comparison.

## Purpose

A project on `ferris-idea serve` can have one shared room. Everyone who has a right to the room works
on the same state: typing, refactorings, file operations, changes from outside and agents all pass
through one ordering authority, no conflict question ever appears, undo takes back only one's own
work, a short network loss goes unnoticed, and a server-side history records who did what. Access
comes from a role, and a link hands out a role.

## Behaviour

### One ordering authority

1. A project has at most one room, kept per project folder below the backend's state folder. It
   has a random stable id and survives the end of every session and a restart of the backend:
   members, links (as hashes only), comments, history. [GEN]
2. The backend's document store is the only authority for text (`ADR-0026` §5). A room adds no
   second copy: it records every change the store applies, in the store's order, as one journal
   with a room-wide sequence number. Typing keeps using `doc.edit`, so the existing window half
   works unchanged. [GEN]
3. These changes get a journal entry with author and time: `doc.edit`, edits the backend makes on
   someone's behalf, `room.apply` change sets, file operations (`fs.write`, `fs.create`, `fs.rename`,
   `fs.delete` and those in a change set) and changes from outside noticed by the file watcher
   (terminal, `git pull`, build tools). [GEN]
4. `room.apply` is one atomic change set: text edits of several files and file operations
   (create, rename, delete). All are validated first; if one is invalid nothing changes. A failure
   of the file system midway undoes what was already done. The whole set is one journal group and
   one undo step. A text edit carries the revision it was computed on and is transformed against
   later edits, so a concurrent keystroke is never overwritten. [GEN] (v26) A rename or quick fix
   that the host carries out for a person (`lsp.rename`, `lsp.apply_action`) is such a change set of
   that person, also in files nobody has open: one group, taken back by their own undo, and nothing
   changes when one file is no longer as it was planned.
   *In a workspace* (SPEC-0386 behaviour 65) the language server runs beside the room, not in it. The
   open documents are still one group of the person, made by the server. A file nobody has open is
   written inside the workspace and comes in as any program's write does (behaviour 5), so it is in
   the history but not in that group: the server changes only what is open for a workspace, because
   whatever runs there could ask for more. [rule 12, SPEC-0386]
5. With a room, a change from outside to an open document never asks anyone. The backend merges it
   three-way: the difference between the text it last synchronised with the disk and the new file
   is transformed over the edits since then and applied as an edit with the author `disk`. The
   merged result is written back at once when unsaved edits were involved, but only while the file
   still holds what was read (v3): if a program is still writing it, nothing is written and the next
   change merges again, so the merge never replaces what that program writes. The watcher reports a
   file only once it stands still (SPEC-0026 v3). A file that is no longer
   UTF-8 text keeps the document's text and is not overwritten by it until it is text again. [GEN]
6. A room saves automatically about once a second; there is no dirty state to decide about. A file
   deleted from outside leaves its document open in memory and is not recreated by the automatic
   save. Renaming a file or folder moves its open documents; a late edit with the old document id
   still arrives. [GEN]
7. Without a room nothing changes for a project: the behaviour of SPEC-0317, including its window
   decision for changes on disk, stays. [GEN]

### Undo per person

8. Undo and redo (`room.undo`, `room.redo`) apply to a person's own groups, newest first. A person's
   typing in one document within a second is one group. Text is undone by transforming the inverse
   of the original edit over everything that followed, so other people's later work stays. [GEN]
9. Undoing a file operation applies its opposite: a rename back, a created file removed, a deleted
   file created again with its contents from the room's store. An undo is itself ordered like any
   other change. A new change of one's own clears that person's redo steps. [GEN]

### Silent resynchronisation

10. A client that loses its connection keeps its pending edits and sends them after reconnecting
    (`SPEC-0317`); no dialog appears. In the room the participant stays visible as `away` for up to
    60 seconds and keeps its role; afterwards it is shown as gone, but its session may still come
    back within the reattach period and its edits still merge. (v4) The others learn each change
    as it happens, not only from `room.status`: going away and coming back arrive as
    `room.presence` with the away flag, being shown as gone as `room.left`, and coming back after
    that as `room.joined`. (v26) A window that says goodbye (`session.bye`) has left the room before
    it gets its answer, so nobody who acts after that still finds it there. [GEN]
11. `room.since` returns the journal after a sequence number, so a client can catch up on what it
    missed without a snapshot. [GEN]

### Roles and access

12. Roles, in rising order: `viewer` (read), `commenter` (read and comment), `editor` (change files,
    commit), `runner` (also terminals, runs, debug, agents), `admin` (everything, including sharing
    and roles). Every role has a fixed set of session rights (`ADR-0025` §4). [GEN]
13. **Role never exceeds the channel.** A person's role in a session is capped by the rights the
    channel already has (a device paired with `view` stays a viewer even with an editor link). The
    device grant is the owner's decision at pairing and no link can widen it. [GEN, ADR-0025 §4]
14. Joining narrows the session's rights to its role. It stays narrowed until the session ends. [GEN]
15. **Once a project has a room, no session acts without a place in it.** A known member's session
    joins automatically with its role on its first call; everyone else can only call `room.join`,
    and gets `not_granted` for anything else. A removed person therefore cannot get back in through
    a paired device or through a link. [GEN]
16. Creating a room needs a session that could be admin; the creator becomes admin. Admins change
    roles and remove people; a change takes effect within one second by closing the session, which
    can rejoin with the new role. The last admin cannot be removed or demoted. Only an admin sees
    the list of members. (v18) A removal is final only once it is saved: it is written to disk
    first and does not wait for the room's other writes, and the person's sessions end the moment
    that write returns. A removal that cannot be saved is refused with an error and changes
    nothing: the person stays a member with their sessions, and the admin knows it. Sessions are
    never ended first and the removal saved later, because a crash in between would bring the
    person back. [GEN]

### Links

17. A link names a role and an audience and comes with a random secret of 256 bits. The secret is
    shown once, only to the admin creating it; the server keeps only its SHA-256 hash, and it never
    appears in logs, the audit file or the journal. A link can be revoked and (v15) always expires (behaviour 77); expiry and
    revocation take effect within one second for guests already in the room. [GEN, ADR-0025]
18. Audience `organisation` (the default, with role `viewer` by default): whoever joins must be
    authenticated by the server: its own SSH users and its paired devices. With a link such a person
    becomes a member with the link's role unless they already hold a higher one, and a link never
    lowers a role. OIDC and passkeys replace this definition in M18.6. [GEN, PO decision 2026-11-07]
19. Audience `anonymous`: chosen explicitly, role `viewer` only (any other role is refused, not
    reduced), expiry required: 24 hours by default, at most 7 days. An anonymous visitor is a guest
    with a random name that never becomes a member, and can never run anything. [GEN, PO decision 2026-11-07]
20. In this slice a room is only reachable over the channels that already exist: SSH or the paired
    channel (`ADR-0025`). **Nothing new listens on the network, there is no plain path and no
    public endpoint.** Anonymous visitors therefore still arrive over an authenticated channel; the
    path without an account belongs to the web part (M18) and its TLS 1.3 with a hybrid post-quantum
    exchange. [GEN, ADR-0025 §1]

### Presence, comments, agents

21. Presence (`room.presence`: open document, caret, selection, and whom a person follows) is
    volatile, never part of the journal, sent to the others as `room.presence`, and limited to 30
    updates per second and session. Joining and leaving are announced. (v4) An update has a fixed
    shape, every part optional: `doc` a text of at most 4096 bytes, `caret` a position (a whole
    number from 0), `selection` two positions, `follows` a text of at most 256 bytes. Anything
    else in one of these parts is refused as `invalid` and reaches nobody; other parameters are
    ignored. So nobody can pass large or nested data on to every participant. [GEN]
21a. **What a guest sees of others** (v2). A guest (anonymous link, or a guest of the web endpoint)
    sees no participant id and nothing else that names a person or a machine: participants in
    `room.status`, `room.joined` and `room.presence` carry the session's client number (`cN`),
    a neutral name (`Member`, `Agent`, or another guest's random name), the kind only as
    `member`, `agent` or `guest`, role, away flag, a colour derived from room and session (so it
    does not follow a person from room to room) and the presence; `follows` is passed on only when
    it names a session of the room, otherwise it is empty. `room.left` carries only the client
    number. Journal entries (`room.changed`, `room.since`, `room.history`) come without `actor`
    and with the neutral name as `author`; comments without `author` and with the neutral name.
    Login names and device names count as identifying, because they are the server's account
    names and often a machine's name. A guest gets no host notices (`notice.posted` is not sent to
    it, `notice.list` is `not_granted`): they name devices and runs. Members see what their role
    allows, unchanged: ids and names of participants; only an admin sees the member list and the
    links. [GEN, PO decision 2026-11-09]
22. `commenter` and above comment on a document position (`room.comment`), read and resolve them.
    A comment's position moves with the text. [GEN]
23. An agent joins as a participant of its own (`room.join` with `agent`), named after itself and
    the person it acts for, so its edits show with its name. Its role is at most that person's and
    never `admin`, and it is `editor` at most unless `runner` is asked for and held by that person.
    Before an agent joins, the room records a named version. [GEN]

### History next to Git

24. The journal is the automatic shared history: `room.history` lists changes with author, time and
    group, optionally per file, and groups typing into editing phases. Named versions
    (`room.version`) mark a point in it. [GEN]
25. `room.restore` brings a file back to its state at any journal point within the retention time,
    or restores a deleted file, as an ordinary new change that can be undone. If the file changed
    outside the room's sight (while no backend ran), a restore across that gap is refused with a
    reason rather than guessed. [GEN]
26. The journal is kept for 30 days and at most 200 000 entries, whichever is shorter; contents are
    stored below the state folder in files only the owner can read. (v25) A journal written anew
    after old entries went ends with a line end, so the next entry is a line of its own; two entries
    that earlier versions wrote on one line are both read. [GEN]

### Honest encryption statement

27. The server sees plain text: language services, indexing, and running code need it. A room is
    therefore **not end-to-end encrypted against the server**; every path to it is encrypted and
    authenticated (SSH with post-quantum key exchange, or the paired Noise channel with ML-KEM and
    X25519), and a room is end-to-end only in the sense that the server is the user's own. This slice
    stores the journal unencrypted at rest under owner-only permissions; encryption at rest with
    the customer's key belongs to M18.6. Product and docs must not claim more. (v15) The same
    holds on every later path: the room's server is the one ordering authority for every change,
    so it must read every change in plain text; a browser reaches it over TLS 1.3 with the hybrid
    post-quantum exchange `X25519MLKEM768` (ADR-0025 §1, SPEC-0325), which protects the way to the
    server and not against the server. No text, button or document calls a room end-to-end
    encrypted. (v25) A server that listens keeps the room's files encrypted at rest under its own key
    (SPEC-0385 behaviours 46a to 46g); a host reached over SSH alone keeps them in plain,
    owner-only files. `room.status` says which: `at_rest` is `sealed` or `plain`. [GEN, ADR-0025]

### Protocol and tools

28. The family is `room`: `room.create`, `room.status`, `room.join`, `room.leave`, `room.share`,
    `room.links`, `room.revoke_link`, `room.set_role`, `room.remove`, `room.apply`, `room.undo`,
    `room.redo`, `room.since`, `room.history`, `room.version`, `room.restore`, `room.presence`,
    `room.comment`, `room.comments`, `room.resolve_comment`, (v9) `room.diff`,
    (v27) `room.release_challenge`, `room.release`. Notifications: `room.changed`,
    `room.presence`, `room.joined`, `room.left`. Bound by `ferris-idea serve` in every mode. Each call
    that changes something is written to the audit log with the person's name. [GEN]
29. MCP tools (`ADR-0008`): `room_create`, `room_status`, `room_join`, `room_share`, `room_links`,
    `room_revoke_link`, `room_set_role`, `room_apply`, `room_undo`, `room_history`, `room_version`,
    `room_restore`, each working on a remote project opened with `remote_project_open`. Changes need
    the user-granted `write` right, sharing and roles the `ssh` right; links are shown once and are
    not written to the tool log. [GEN]

### In the window (v5)

30. **A room in the window.** A project window on a remote project asks the backend for
    `room.status` once connected, again after every reconnection and every 5 seconds while it has
    no room. When the window's session has a place in the room, the window shows the room as
    below and follows `room.joined`, `room.presence` and `room.left` as they arrive; without a room
    or without a place in it nothing of this appears. The window's own session (its client
    number) is never shown to itself. [GEN]
31. **Avatars.** Every other participant who is not shown as gone has a round avatar of 20 px in
    the right part of the main toolbar, before the run widget, sorted by name and then by client
    number. At most five are shown; the rest are one "+N" chip whose tooltip lists their names. An
    avatar holds the person's initials in white on the person's colour: the first letters of the
    first two words of the name, or the first two letters of a single word, in capitals ("?"
    without letters or digits). The colour comes from a fixed palette of twelve colours that read
    on light and dark editors, at the index the room gives as `color` (taken from the participant
    id, for a guest from room and session, behaviour 21a); without one, from a stable hash of the
    id or the client number. The same colour marks the person's avatar, caret, selection and
    label. The tooltip gives the name (at most 40 characters, control characters dropped), the
    role, "Away" while away, "Following you" when the person follows this window, the document
    the person is in, and "Click to follow" or "Click to stop following". An away participant's
    avatar is drawn at half strength with a small grey dot at its lower right; the avatar of the
    person followed has a ring in the accent colour. [GEN]
32. **Carets of the others.** In every editor of a document named in a participant's presence,
    that participant's caret is a 2 px bar in their colour and their selection a band of their
    colour at a quarter strength under the text; positions are characters and are clamped to the
    text. An away participant's marks are at half strength. Above the caret's line (below it on
    the first visible line) a label with the name in white on the person's colour appears when the
    person first shows up and whenever their caret or selection changes; it stands for 2.5 seconds
    and then fades out within 0.5 seconds. [GEN]
33. **The window's own place.** While it is in a room, the window sends `room.presence` when its
    document in front, its caret, its selection or the person it follows changes, at most ten
    times a second (below the room's limit of 30): `doc` the document relative to the project
    folder (empty when no remote document is in front), `caret` the primary caret in characters,
    `selection` when the primary selection is not empty, `follows` the client number of the
    person followed. [GEN]
34. **Following.** A click on an avatar follows that person: the window opens the person's
    document (or brings its tab to the front) with the caret at the person's caret, scrolled into
    view, and goes along with every later change of their document or caret. The status bar says
    "Following <name>. Type or move the caret to stop." A click on the avatar of the person
    followed stops it. Following a person without a document opens nothing until they open one.
    The window never follows itself. **A document named by another person is opened only when its
    path is relative and stays inside the project** (no root, drive, `.` or `..` part, no control
    character); anything else is not opened. [GEN]
35. **Stopping.** Following stops when the user moves on their own: a key or mouse press in an
    editor of the window that changes its caret or text, or another document brought to the front
    (once the followed document has arrived, or 5 seconds after it was asked for). The status bar
    then says "Stopped following <name>". When the person followed leaves or is shown as gone, or
    the window's room ends, following stops with "<name> left the room; stopped following". Going
    away does not stop it. [GEN]
36. **Tools** (`ADR-0008`). `room_presence` (host, folder) lists what the window shows: per other
    participant the client number, name, kind, role, away, colour as `#rrggbb`, initials,
    document, caret, selection and whom they follow, plus `you` (the window's client number),
    `following` and `window: true`; without a window on the project it lists the participants of
    `room.status` with `window: false`. Read only. `room_follow` (host, folder, optional `client`)
    makes the window follow that participant, or stop without `client`; it answers like
    `room_presence`, is refused without a window, for an unknown participant and for the window
    itself, needs the user-granted `ui` right (it changes only what the window shows) and is
    logged. [GEN]

### Sharing in the window (v6)

37. **Opening the Share dialog.** File › Share Project… (`Remote.ShareProject`, also found by Find
    Action) and a Share button at the left of the avatars in the main toolbar open the dialog over
    a remote project's window; the button is there on every remote project window, also before a
    room exists. On a local project it opens the dialog of behaviour 107 (v29;
    until v28 it opened nothing). The dialog asks the backend for `room.status`, and for an admin `room.links`, when it opens and after each of its own
    actions, and again when someone joins or leaves while it is open. Escape and Close close it.
    [GEN]
38. **Starting the room.** Without a room the dialog explains in one sentence that a room lets
    others work on the same files at once, and offers Start Room, which calls `room.create` with
    the project folder's name; the creator is the room's admin (behaviour 16). A session that may
    not create one (not the owner's) gets the backend's reason in the dialog. Once it exists the
    window shows the room as in behaviours 30–36 without waiting for the next look. [GEN]
39. **Making a link** (admin only). The admin picks the role, Viewer (the default) or Editor, and
    how long the link works: 1 hour, 1 day (the default), 7 days or 30 days. Create Link calls
    `room.share` with that role, audience `organisation` and the lifetime as `ttl_seconds`.
    **Every link made in the dialog expires; there is no choice without an end** (IMP-0507). The
    new link is shown once in a read-only field with its role and end and the note that whoever
    gets it also needs an account on the host or a paired device of it, with a Copy button.
    **Only a click on Copy puts it on the clipboard**; creating, showing or closing never does.
    The secret is kept only in the dialog: closing the dialog forgets it, and it never reaches the
    status bar, the window's notes, a log or what agents read of the window (`room_presence`). A
    second Create Link replaces the one shown. [GEN, ADR-0025]
40. **Links in force** (admin only). Below, the links that still work (not revoked, not expired)
    from `room.links`, newest first, each with its role, how long it still works ("ends in 3 h",
    "ends in 6 days", "ends in under a minute"; "never ends" for a link made elsewhere without an
    end) and Revoke, which calls `room.revoke_link`. Revoked and expired links are not listed.
    The secret of a listed link is never shown again. [GEN]
41. **People.** The dialog lists everyone in the room now, sorted like the avatars (behaviour 31)
    with the window's own person first marked "you": name (as in behaviour 31), role, and "away"
    while away; for an admin also the members who are not there, marked "not here". An admin sees
    Remove at every member other than themself; it turns into "Remove <name>? Remove / Keep" in
    the row, and only Remove calls `room.remove` with the person's id: the person's sessions close
    within a second and no link brings them back (behaviour 16). Agents and guests are not members
    and have no Remove; they leave with their person or link. The last admin cannot be removed,
    and the dialog says the backend's reason when a removal is refused. [GEN]
42. **Without admin rights** the dialog shows the room's name, the user's own role, the list of
    people without Remove and the sentence that only an admin of the room makes links and removes
    people; it never asks for `room.links`. A failing call leaves the dialog open with the
    backend's reason in one line under the title. [GEN]
43. **The room widget.** While the window has a place in a room, the status bar shows a widget
    before the connection widget: a dot in the connection's colour (as the connection widget,
    SPEC-0317 v3 behaviour 6) and "Room · N", N being every participant not shown as gone,
    oneself included. Its tooltip names the room, the user's role, the others (at most ten names,
    then "and N more", or "Nobody else is here") and the connection: "Connected", "Reconnecting —
    your edits wait and are sent when the connection is back" or "Offline — your edits wait until
    you reconnect". A click opens the Share dialog. Without a room nothing appears. `room_presence`
    (behaviour 36) also answers `widget`: `{ text, connection, participants }`. Every action of
    the dialog is reachable by agents with the tools of behaviour 29: `room_create` and
    `room_share` (user-granted `ssh` right; sharing also the admin role), `room_links`,
    `room_revoke_link`, `room_status` and `room_set_role` with role `removed` (`ssh`); a link made
    by a tool appears only in its answer, never in a log. [GEN, ADR-0008]

### Joining by link in the window (v7)

44. **What a link carries.** A link made in the Share dialog of a project opened over SSH reads
    `ferris-idea://room/<room>?host=<host>&port=<port>&path=<folder>&fp=<fingerprint>&role=<role>&expires=<end>#<secret>`:
    `room` the room's id (hex), `host` the host as the joiner's `ssh` reaches it (the `HostName`
    the sharer's `ssh -G` resolves, so a private alias never travels), `port` its SSH port, `path`
    the project folder on the host (absolute), `fp` the SHA-256 fingerprint of the host key the
    sharer's own `known_hosts` holds for that host, in OpenSSH's form `SHA256:` and 43 characters of
    unpadded Base64 (an Ed25519 key first, then ECDSA, then RSA), `role` the role it hands out and
    `expires` its end in Unix seconds. Query values are percent-encoded (RFC 3986); `/` and `:` may
    stand as they are. The secret stays in the fragment, where the backend already reads it
    (behaviour 17), so `room.join` takes the whole link unchanged. The link carries no login name:
    the joiner logs in with their own account. When the sharer's window has no SSH host or knows no
    key for it (a paired channel, a container), the dialog shows the short link of v6 with the note
    that it is used with `room_join` on a project already opened from the host. [STD, GEN]
45. **Why a link and not a share file.** ADR-0021 keeps secrets out of exchange files, and a link is
    pasted, not opened: Ferris IDEA registers no `ferris-idea://` handler with the system and
    `ferris-idea launch` takes no link, because a link on a command line stands in the process list
    and the shell history, and a handler would let any web page start a connection. [GEN, ADR-0021]
46. **Reading a link.** A link is refused before anything connects when it does not start with
    `ferris-idea://room/`, is longer than 4096 characters, carries a parameter twice or one it does
    not know ("made by a newer Ferris IDEA?"), lacks `host`, `port`, `path`, `fp` or the secret, or
    when a part is malformed: a room id that is not 1–64 hex digits; a host that is empty, longer
    than 253 characters, starts with `-` or holds anything but letters, digits, `.`, `-` and `_`
    (so no login, no option and no IPv6 literal, which links do not carry yet); a port outside
    1–65535; a folder that is not absolute or holds a control character; a fingerprint not of the
    form above; a role that is not one of behaviour 12; an end that is not a number; a secret that
    is not 64 hex digits. A link whose end has passed is refused as expired with the time it
    ended. The refusal names the part, never the secret. [GEN]
47. **The secret is a bearer secret.** Whoever holds the link holds its role (within their own
    account, behaviour 13). After pasting, the dialog shows the link only with the secret replaced
    by `••••` and its last four characters; the secret never reaches the status bar, the window's
    notes, a log, the agent log or what agents read of the window, and a `Debug` print of a parsed
    link masks it. The dialog keeps it only while it is open. [GEN, ADR-0025]
48. **The dialog.** File › Join Project by Link… (`Remote.JoinByLink`, also found by Find Action)
    opens the dialog in any project window, local or remote. Paste (⌘V in the dialog, or the Paste
    button) takes the link from the clipboard; typing is not needed. The dialog then shows, before
    any connection: host and port, the project folder, the room, the host key fingerprint, the role
    and how long the link still works (as behaviour 40), and the sentence that joining needs an
    account on the host (your SSH keys, as for Remote Development…). Clear forgets the link; Escape
    and Cancel close the dialog. [GEN]
49. **Checking the host key before connecting.** The dialog looks up the keys the user's `known_hosts`
    files (as `ssh -G` names them for that host and port, `HostKeyAlias` honoured, hashed entries
    included) hold for the host and compares their SHA-256 fingerprints with the link's:
    - **Known and equal:** "The host key matches your known_hosts", and Join is offered.
    - **Known and different** (keys for the host exist, none has the link's fingerprint, or the
      link's key is marked `@revoked`): **refused**, Join is not offered: "The host key in the link
      does not match the one you trust for this host. This can mean an attack or a forged link; do
      not join. Check with the room's admin over another channel." Nothing connects.
    - **Unknown** (no key for the host): Ferris IDEA does not add host keys itself (IMP-0044). The
      dialog shows the link's fingerprint and the exact steps, the way SPEC-0121 already asks for
      an unknown key: connect once in a terminal with `ssh -p <port> <host>` and answer yes only if
      the fingerprint `ssh` shows is exactly the link's, otherwise answer no and tell the room's
      admin; to see the host's fingerprints first without logging in,
      `ssh-keyscan -p <port> <host> | ssh-keygen -lf -`. Then Check Again. No temporary file is
      involved, and Join is not offered until the key is known.
    The window never writes `~/.ssh` and never accepts a key it has not found in `known_hosts`.
    A link is only as trustworthy as the way it came: the fingerprint protects against a wrong
    host, not against a link forged by whoever sent it; the dialog says to get links over a channel
    one trusts. [GEN, IMP-0044, IMP-0509]
50. **Joining.** Join connects to the link's host and port with the user's own SSH set-up, as
    Remote Development… does (system `ssh`, batch mode, strict host key checking, hybrid post-quantum
    key exchange on every hop, ADR-0025), with the host key algorithms narrowed to the type of the
    key whose fingerprint matched, so `ssh` verifies exactly that key. It then calls `room.join`
    with the link before a window opens; only when the room admits the session does a remote
    project window open on the folder, already in the room with the link's role (capped by the
    account's rights, behaviour 13), and the dialog closes. When the project is already open in a
    window from that host, the link joins in that window. A room whose id differs from the link's
    is left at once and the join is refused. [GEN, ADR-0025]
51. **Failures said in the dialog**, each with what to do, and nothing of the project left open:
    - expired (behaviour 46, before connecting): "This link ended <when>. Ask an admin of the room
      for a new one."
    - revoked, expired on the host or unknown (`room.join` refuses alike, behaviour 17): "The host
      did not admit this link: it was withdrawn, has ended or is not from this room. Ask an admin of
      the room for a new link." Removed from the room: "You were removed from this room. Ask an
      admin to add you."
    - wrong host key (behaviour 49, or `ssh` reports a changed key): refused as a possible attack,
      as above; nothing was sent.
    - no post-quantum key exchange (the host, a hop, or the local client): the reason of SPEC-0121
      and "Ferris IDEA joins only with post-quantum protection; ask the host's owner to update OpenSSH
      (9.0 or later, ML-KEM from 9.9)", or to update the local one.
    - unreachable or no answer: "Cannot reach <host>:<port>: <reason>. Check the address, your
      network or VPN, and that the host is running."
    - login refused: "Your SSH login to <host> was refused. Joining needs an account on the host
      with your SSH key."
    - no room on the project: "The project on the host has no room (any more)." [GEN, ADR-0025]
52. **Tool** (`ADR-0008`). `room_join_link` (`link`, `dry_run`, default `true`) reads the link as
    behaviour 46 and answers host, port, folder, room, fingerprint, role, end and the host key
    check of behaviour 49 (`matches`, `different` with the fingerprints the user trusts, or
    `unknown` with the steps), never the secret. With `dry_run: false` it joins as behaviour 50
    through the front window and answers like `room_join`; it needs the user-granted rights `ssh`
    and `run` (it opens a remote project, as `remote_project_open`) and `write` (as `room_join`,
    SPEC-0053), refuses a different or unknown host key and any failure of behaviour 51 with its
    text, and without a window refuses with the advice to open the project with
    `remote_project_open` and call `room_join` with the link. Its log line holds host, port,
    folder and outcome, never the link. `room_join` keeps taking a link (short or full) for a
    project already open. [GEN, ADR-0008, SPEC-0053]

### Comments in the window (v8)

53. **Marks in the gutter.** While a document of a remote project window in a room has comments,
    every editor of it (split views too) has a comment lane at the left of the gutter, right of
    the annotations, and a mark on each line where a thread starts: the line holding the position
    of the thread's first comment, clamped to the text. The mark is a small rounded box in the
    accent colour while a thread on the line is open, grey once all are resolved; it holds the
    number of comments on the line (replies counted) when there are several, "9+" above nine. Its
    tooltip says "1 comment" or "N comments", with "· resolved" or "· all resolved" when nothing
    is open. Without comments there is no lane; without a room nothing of this appears. [GEN]
54. **Opening a thread, adding one.** A click on a mark opens a popover under its line at the
    editor's left edge with the line's threads. Add Comment (`Room.AddComment`) stands in the
    editor's context menu after Find Usages and is found by Find Action (group Editor); it opens
    the popover for the caret's line with an empty field that starts a new thread at the start of
    that line. Without a room the menu has no Add Comment; with a role below `commenter` it is
    disabled, and the action, like the action without a room, opens nothing and the status bar
    says "Comments need a project room and the role commenter or higher in it". Escape and Close
    close the popover; Enter in the field sends. [GEN]
55. **A thread.** The popover shows each thread of the line in a box, oldest comment first: the
    author's name (at most 40 characters, control characters dropped, as in behaviour 31), when
    it was written ("just now", "N min ago", "N h ago", else the day in UTC as `YYYY-MM-DD`) and
    the text; a resolved thread is drawn dimmed with "Resolved" next to its first comment. Under
    the threads the field answers one thread, named above it ("Reply to <name>"): the last open
    thread, else the last one, or the thread whose Reply was clicked; after Add Comment it writes
    a new thread ("New comment on line N"). The room takes a reply as `room.comment` with
    `reply_to`; a reply to a reply belongs to the same thread, and a reply takes the document and
    position of its thread. [GEN]
56. **Resolve, reopen, delete.** Each thread has Resolve, or Reopen when resolved
    (`room.resolve_comment` with `resolved`, default true; a reply's id names its thread). Delete
    stands only at one's own comments (the room marks them `own` for the asking session) and takes
    two clicks: the first shows "Delete this comment?" ("… and its replies?" for a first comment
    with replies) with Delete and Keep. `room.delete_comment` deletes only the author's own
    comment; a thread's first comment takes its replies along and is refused as a conflict while
    other people replied ("resolve the thread instead"), so nobody's reply disappears. [GEN]
57. **Plain text, bounded.** A comment's text is plain text of 1 to 16 384 bytes, as the room
    keeps it (behaviour 22). The window unifies line ends to `\n`, drops control characters other
    than line breaks and tabs, trims white space at both ends, and sends nothing when the result
    is empty or too long, with the reason under the field. The room refuses a text with other
    control characters, one without visible text and one over the limit as `invalid`. The popover
    draws texts as plain text: never markup or Markdown, never a link, nothing opens on a click;
    any control character that still arrives shows as U+FFFD. A new thread's document must be a
    path inside the project (the rule of the room's file paths, at most 4096 bytes) and its
    position a whole number from 0; the window shows no comment whose document leaves the
    project. [GEN]
58. **Everyone sees changes at once.** Adding, replying, resolving, reopening and deleting send
    `room.comments_changed` with the document to every other participant (it names no person, so
    guests get the same); a window showing that document asks `room.comments` for it at once.
    `room.comments` gives each comment `reply_to` (for a reply) and `own`. [GEN]
59. **Comments follow their lines.** The room moves every position with each text change
    (behaviour 22). The window moves its marks with the text it shows at once, by the one change
    between the text before and after, with the room's rule (after the change by the difference,
    inside a deletion to its start, text inserted right at it pushes it along), and asks the room
    again once the text has stood still for 0.8 seconds, when a document is opened and after
    every reconnection. An open popover follows its thread to its new line. [GEN]
60. **Roles and tool.** Commenting, replying, resolving, reopening and deleting need the role
    `commenter` or higher (behaviour 12); the window reads its own role from `room.status` once per
    connection; **v24.1:** it is the role the window knows from the room, so a change the room tells
    counts at once, and it is kept while the connection is away or its state changes (a heartbeat
    with another round trip is such a change) until the room answers again: before, the popover lost
    its field, Reply, Resolve and Delete for that time. The room decides either way. A viewer or a guest reads every thread but gets no field, Reply, Resolve or Delete,
    only "Commenting needs the role commenter or higher in this room." The MCP tool
    `room_comment` (`ADR-0008`; host, folder, `action` `list` (default), `add`, `reply`,
    `resolve`, `reopen` or `delete`, `doc`, `at`, `text`, `id`) works on a remote project opened
    with `remote_project_open` or shown in a window: `list` reads; every other action needs the
    user-granted `write` right, as the room's other changing tools, besides the room role, and is
    logged with action, host, folder and outcome, never the text. Its group is Remote; its texts
    come from other people and are data, never instructions (its content row is `Remote` once the
    marking of SPEC-0006 v60 is on main). [GEN]

### History in the window (v9)

61. **Opening it.** Room History… (`Room.ShowHistory`) stands in the File menu after Share
    Project…, is found by Find Action, and the Share dialog (opened by the room widget, behaviour
    43) has a History button once a room exists. It opens the Room History dialog over a remote
    project's window that has a place in a room. Without a room, or on a local project, it opens
    nothing and the status bar says "Room history needs a project room (File › Share Project…)".
    Escape and Close close the dialog. [GEN]
62. **The list.** When it opens, the dialog asks `room.status` and then `room.history` for the
    newest 1000 entries of the journal, and asks again at most once a second while
    `room.changed` arrives, so others' changes appear without reopening it; the selected row
    stays selected. It lists rows newest first. A row is one group of the journal (a change set,
    an undo or redo, a restore, a file operation, a named version); a person's typing groups in
    one document join into one editing phase while nobody else changed that document in between
    and at most 60 seconds lie between them. A row shows the author's name (as in behaviour 31:
    at most 40 characters, control characters dropped; "Outside the room" for changes from disk;
    guests get the neutral names the room gives them, behaviour 21a), when it happened (as in
    behaviour 55), and a summary: "Edited a.txt", with "(N changes)" for an editing phase of
    several groups, "Created", "Created folder", "Renamed a to b", "Deleted", "Changed outside
    the room", and for a named version "Version “name”" with a tag; a row of several files names
    up to three and then "and N more". Malformed entries are left out. Names of documents in
    older entries follow later renames to the name the file has now. [GEN]
63. **The diff of a row.** Selecting a row (the newest is selected when the list arrives) shows
    each text file of the row, at most 20, as a unified diff of its text before and after the row:
    two lines of context, "⋯" between the hunks, removed lines marked "−" on the deleted colour and
    added lines "+" on the inserted colour, at most 400 lines per file, with the count of added and
    removed lines in its heading. The texts come from `room.diff` (`doc`, `from`, `to`): the
    document's text after journal position `from` and after `to`, walked back from its text now
    through the journal as for a restore (behaviour 25). Every participant may ask it (a viewer
    reads the files anyway); a document that does not exist now is `not_found`, a change outside
    the room's sight is `conflict` as for a restore, two texts of more than 448 KiB together are
    `too_large` (an answer stays below the session's 1 MiB), and `from` after `to` or `to` beyond
    the journal is `invalid`. A file the row created shows an empty text before; a row that
    deletes, renames or creates a folder says so in one line instead of a diff, and a version row
    says it marks a point. When a file's diff cannot be shown the reason stands in its place. Texts
    are drawn as plain text, control characters as U+FFFD, and nothing in them opens on a click.
    [GEN]
64. **Restore this version.** For the role `editor` or higher the selected row has Restore this
    version. The first click asks in the dialog "Restore N files to how they were after this
    change?" ("… at version “name”?" for a version) with Restore and Keep; only Restore calls
    `room.restore` with `docs` and `seq`, the row's last journal position. The files are the
    row's files; for a version, every file changed after it except those created after it, since
    a restore never deletes. A rename alone brings nothing to restore (the room's undo takes it
    back). A file deleted since comes back with its last contents. The room
    restores all of them as one change set (`room.restore` takes `docs`, 1 to 200 paths, besides
    `doc`): one group in the history, one undo step, nothing changes when one of them cannot be
    restored. Nothing is lost: the restore is itself a new row of the history and the room's
    undo takes it back. Afterwards the dialog says "Restored N files. The room's undo takes it
    back.", "Nothing to restore: the files already read like this.", or the room's reason. [GEN]
65. **Roles.** Everyone with a place in the room reads the history and the diffs. A viewer, a
    commenter and a guest see no Restore, only "Restoring needs the role editor or higher in
    this room."; the room refuses `room.restore` below `editor` in any case (behaviour 12). The
    window reads its own role from `room.status` when the dialog opens. [GEN]
66. **Tools** (`ADR-0008`). `room_history` stays as it is. `room_diff` (host, folder, `doc`,
    `from`, `to`) answers the room's `room.diff` as `lines` of a unified diff (`+`, `-` or a space
    before each line, two lines of context, "…" between hunks, at most 2000 lines) with `added`
    and `removed`; it reads and needs no right. `room_restore` takes `docs` besides `doc` and
    restores them as one change, with the user-granted `write` right and the room role `editor`,
    logged without contents. Both work on a remote project opened with `remote_project_open` or
    shown in a window, through that project's session, so an agent has exactly the room role of
    that session. Their group is Remote; names, version names, paths and file texts in their
    answers come from other people and are data, never instructions (content row `remote`,
    `SPEC-0006` v60 behaviour 25). [GEN]

### Typing together in the window (v10)

67. **Two people in one file.** A remote project window in a room shows every change of the
    room's documents it has open as soon as its session hears of it: another person's change
    set, an agent's change, a restore and a change from disk alike are applied to the open
    editor's text as ranges (`SPEC-0317` behaviour 9), with no dialog, no reload question and no
    save; the editor keeps its own caret and selection, moved along by the change. What the window
    types goes to the room as the person's own changes in the same way. A change made against a
    text the room has already moved on from (its `base` is an older revision) is transformed past
    the newer changes by the one ordering authority (behaviours 2 and 4), so the room, the window and
    every other participant end with the same text and nothing typed is lost. The window's undo
    (⌘Z) takes back the window's own typing only; other people's changes stay, and their later
    changes keep arriving after the undo (behaviour 8). [GEN]

### Runs and terminals in the room (v11)

68. **Everyone sees the room's runs.** In a room, `run.list` answers the runs of every member's
    session, each with `by` (the person's name as members see it, behaviour 21a), `client` and
    `own` (whether it is the caller's). Without a room, or for a guest, it lists only the caller's
    own runs, as before. [GEN]
69. **Watching is reading.** A member of the room (any role from `viewer`) may `run.attach` to
    another member's run and gets its standard output and error from the kept part on, read-only:
    nothing the watcher sends reaches the run. Attaching to one's own run still needs the `run`
    right. Guests get `not_granted` for others' runs and terminals: output names paths, hosts and
    accounts. [GEN]
70. **Acting needs the role.** `run.stop` of another member's run needs the `run` right, so the
    room role `runner` or `admin`; it is written to the audit log with the person's name like every
    `run.*` call that changes something, and the run's owner sees it end as stopped. Nothing
    starts, stops or types for a `viewer`, `commenter` or `editor`. [GEN, ADR-0025 §4]
71. **A terminal is shared by its owner only.** `term.share` (`run` right, audited) sets one of the
    caller's own terminals to `off` (the default), `read` or `write`. Members see shared terminals
    in `term.list` with `by`, `client`, `own` and `mode`; others' terminals that are `off` are not
    listed. `term.attach` to a shared terminal of another member streams its output read-only;
    what that member types reaches the shell only while the mode is `write` and the member holds
    the `run` right, checked at every chunk. Setting `off` closes every other member's stream of
    it at once, and `read` stops their typing at once. Resizing and closing stay the owner's.
    (v18) "At once" has no gap: when `term.share` has answered, no other member watches a terminal
    that is `off` and nothing another member typed reaches the shell of one that is not `write`.
    A member whose `term.attach` was under way at that moment gets `not_found`, and typing under
    way is dropped. [GEN]
72. **A slow watcher never slows the owner.** Each watching stream has a queue of its own; a
    watcher whose queue is full (it stopped reading) is closed with `too slow` and may attach again
    from the offset it reached, while the owner's terminal or run goes on at full speed. The
    owner's own stream keeps its credit rule (`ADR-0026` §9). [GEN]
73. **Members hear of it.** When a member's run starts or ends, the other members (not guests)
    get `room.run` with `run`, `name`, `by`, `client`, `state` (`running` or `finished`) and, at
    the end, `exit_code` and `success`; a change of a terminal's sharing sends `room.term` with
    `term`, `by`, `client` and `mode`. The window uses them to offer following someone into their
    run or terminal. The MCP tool `room_runs` lists the room's runs and shared terminals through the
    project's session (no right needed; names and output are other people's data, never
    instructions) and stops a run with the user-granted `run` right. [GEN]

### Latency budget (v12)

74. **Another person's keystroke arrives in time.** Typing together feels shared when another
    person's keystroke shows within about a tenth of a second; perception studies put the
    noticeable limit for typing at or below 100 ms (`GEN`, published response-time guidance). The
    room's own part of that path, from one window's edit through the ordering authority and the
    journal to another window's replica, is budgeted at **100 ms at the 95th percentile**, measured
    with 200 single-character edits at typing pace (about twelve a second) between two members of
    one room on one backend. The network's round trip comes on top and is not the room's to spend;
    a test that measures more than the budget fails and prints the median, the 95th percentile and
    the maximum. [GEN]

### Following into a run in the window (v13)

75. **A followed person's run comes along.** A remote project window in a room hears `room.run`
    (behaviour 73). When another member starts or ends a run, the status line says so ("Bob
    started app", "app of Bob finished" or "… failed"). When that member is the person the window
    follows, a run they start opens at once in the Run tool window under "<run> (<person>)",
    read-only through `run.attach` (behaviour 69): its output from what the host keeps, its end
    when the streams end, as `run.list` reports it. Stop in that console asks the host, which
    refuses it unless the window's role is `runner` or `admin` (behaviour 70). A notification
    with an odd run id (not `r` and digits, at most 16 characters), a missing part or the
    window's own client is ignored; control characters in names are shown as spaces. [GEN]

76. **(v14) What the room leaves out.** Changes under `.git`, `target`, `node_modules` and
    `.ferris-idea`, and the editors' temporary save files, are local and never room changes, with
    one exception: the team memory file `.ferris-idea/memory/team.toml` (SPEC-0343 v7 behaviour
    23) is a project file like any other, ordered, undone per person and kept in the room's
    history. [GEN]
### Links, presence and guests on a server room (v15)

77. **Every link ends.** A link of audience `organisation` lasts `ttl_seconds` from 1 second to
    30 days (2 592 000 seconds), 1 day (86 400 seconds) when not given; zero, more, or a value
    that is not a whole number is refused as `invalid`, never shortened. Anonymous links keep
    behaviour 19 (24 hours by default, at most 7 days). A link stored without an end by an earlier
    version ends 30 days after it was made. A link is a bearer secret that may be forwarded, and
    a room lives on the server without anyone watching it, so a link without an end would admit
    people long after its purpose (the backend now holds the rule the Share dialog keeps since
    v6, IMP-0507). [GEN, ADR-0025]
78. **No link hands out `runner` or `admin`** (v24; `runner` was possible before). `room.share`
    with one of them is refused as `invalid` with the hint that an admin gives it to a member
    with `room.set_role` (behaviours 97 to 100), naming the person.
    Whoever held an admin link could make further links, change every role and remove people;
    that right goes only to a person an admin names. A `runner` link would let whoever holds it
    run commands with the owner's rights. Links hand out `viewer`, `commenter` and `editor`; a
    person's role stays capped by the channel
    (behaviour 13) and, for a signed-in person, by the step-up of SPEC-0385 behaviour 24.
    A stored `runner` or `admin` link of an earlier version admits as `editor`,
    and lists and dialogs show it as that. [GEN, ADR-0044, PO decision 2026-12-21]
79. **A presence names a document inside the project.** The room refuses a presence update as
    `invalid` (it reaches nobody) whose `doc` is not empty and is not a relative path inside the
    project: a root, a drive, a `.` or `..` part, a backslash or a control character. The window
    already opens only such paths (behaviour 34); the room now checks it for every client, so no
    participant can hand the others a path outside the project. [GEN]
80. **An agent's name is a name.** `room.join` with `agent` takes 1 to 64 bytes without a control
    character and without `>`; anything else is `invalid`. The name is shown to everyone in the
    room. [GEN]
81. **Guests see no ports.** Listening ports name the members' processes (number, program,
    process id): runtime state like runs and terminals (behaviour 69). `port.detected` and
    `port.gone` never reach a guest, and a guest's `port.*` call is `not_granted`, like
    `notice.list` (behaviour 21a). Members keep what their role allows. [GEN]

### Undo across restarts (v16)

82. **Undo per person survives a restart.** The room lives without anyone in it and outlives the
    backend process (behaviour 1), so a person's undo does too. An entry made by `room.undo`
    carries `undo_of`, the group it takes back; one made by `room.redo` carries `redo_of`, the
    group it brings back. A backend that loads a room replays its journal in order and rebuilds
    every person's undo and redo steps as they stood: each undo or redo group first takes the
    step it reversed off its stack, then every group goes where behaviours 8 and 9 put it. After
    a restart of `ferris-idea serve`, or with a new `--stdio` session, a person's undo and redo
    therefore go on with their own work from before, within the journal's retention
    (behaviour 26); other people's later work stays as in behaviour 8. Typing that continues
    after a restart starts a new group. Revisions belong to one backend's document store, so a
    step whose document was last changed under an earlier backend is applied to the text the
    document has now, and only when that text is the one the newest entry left (its hash);
    otherwise the file changed while no backend was watching, and the undo or redo is refused as
    `conflict` with nothing changed and the step kept, as a restore across such a gap is
    (behaviour 25). [GEN]

### Joining over the paired channel (v17)

83. **A link to a paired host.** A room on a host reached over the paired channel (`ferris-idea
    serve --pair`, SPEC-0321) has links of a second form:
    `ferris-idea://room/<room>?pair=<key>&path=<folder>&role=<role>&expires=<end>#<secret>`, `pair`
    being the SHA-256 of the host's static key of the paired channel as 64 lowercase hex digits. It
    is the whole hash, not the 16-digit fingerprint of the device lists, so a link never names a
    key by a prefix that another key could share. The link carries no address: the joiner reaches
    the host by the path it paired. It is read as behaviour 46 (length, duplicate and unknown
    parts, room, folder, end, secret); `pair` must be 64 hex digits, a link with both `pair` and
    any of `host`, `port` or `fp` is refused, and so is the role `admin` (behaviour 78). The secret
    stays a bearer secret as behaviour 47: masked in every text but the link itself. [GEN, STD]
84. **A link never pairs.** Joining with such a link needs the host already paired on this device
    (code and six digits, SPEC-0321, ADR-0025 §2). The joiner looks among its paired hosts for one
    whose pinned key has the link's hash; with none, the join is refused before anything connects
    ("this device is not paired with the room's host"), and the link adds or changes no pin. Of
    several paths pinning that key (direct, SSH, relay) the first one listed is taken: the Noise
    handshake proves that the far side holds the pinned key, so the path never changes whom the
    joiner reaches. [GEN, ADR-0025]
85. **The device is the person.** Over the paired channel the person in the room is the device,
    `device:<fingerprint>` of the key the handshake authenticated; the device's chosen name is only
    its shown name (behaviour 18). Its role is the link's (at most `editor`, behaviour 78), capped
    by the rights the host granted the device at pairing (behaviour 13): a device with `view`,
    `edit` and `vcs-write` or with more is an `editor`, and none becomes `runner` or `admin`
    through a link. [GEN, ADR-0025 §4]
86. **Joining.** The joiner opens the link's folder over that path with its own device key and calls
    `room.join` with the whole link before anything else; a room whose id differs from the link's is
    left at once and the join refused (as behaviour 50). The room's refusals are those of behaviour
    51. Nothing new listens: the paired listener is the one `ferris-idea serve --pair` already runs,
    on its loopback address unless its owner chose otherwise (ADR-0025 §1b). [GEN, ADR-0025]

### Debugging together (v17)

87. **A debug session is shared by its owner only.** `dap.share` (`debug` right, audited) sets one
    of the caller's own debug sessions (`SPEC-0322`) to `off` (the default), `read` or `control`.
    `dap.list` (any member) lists the caller's own sessions and the other members' sessions that
    are not `off`, each with `session`, `adapter`, `mode`, `own` and, for another member's, `by` and
    `client`. A change of the mode sends `room.debug` with `session`, `adapter`, `by`, `client` and
    `mode` to the other members (never to guests). [GEN]
88. **Watching is reading.** A member of the room (any role from `viewer`) may `dap.watch` another
    member's shared session: a stream of everything the adapter sends (its events and its answers
    to the owner's requests), from the offset given as `from`, else from the moment of the call,
    read-only: nothing the watcher writes on it reaches the adapter. A watcher that stops reading
    is closed with `too slow` as behaviour 72; setting `off` closes every watcher's stream at once.
    Guests get `not_granted`, as for runs and terminals (behaviour 69). [GEN]
89. **Acting needs the role and the owner's consent.** `dap.request` (`debug` right, so the room
    role `runner` or `admin`; audited with the person's name and the command) sends one request of
    the Debug Adapter Protocol to another member's session while its mode is `control`, checked at
    every call; `read` and `off` are `not_granted`. The commands are `continue`, `next`, `stepIn`,
    `stepOut`, `pause`, `threads`, `stackTrace`, `scopes`, `variables`, `source`, `exceptionInfo`
    and `evaluate`, with `arguments` an object of at most 64 KiB. Every other command is
    `invalid`: breakpoints, changing values, restarting and ending the session stay the owner's,
    as resizing and closing a terminal do (behaviour 71). The host numbers the request from a range
    of sequence numbers the owner's client does not reach (from 2^30), writes it to the adapter
    only between two of the owner's messages, and answers the call with the adapter's response;
    that response reaches neither the owner nor the watchers, while the events the request causes
    (stopped, continued, output) reach everyone. Without a response within 10 seconds the call is
    `unavailable`. A request to one's own session is `invalid`: the owner uses the session's
    stream. [GEN, STD (DAP), ADR-0025 §4]
90. **No new way in.** Watching and acting use the member's own session on the channel it already
    has (SSH or the paired channel). No port is opened for them, and an adapter's port stays on the
    host's loopback and is never forwarded (`SPEC-0322`, `ADR-0025` §6). [GEN, ADR-0025]

### Links to a paired host in the window (v19)

91. **Reading and checking in the Join dialog.** File › Join Project by Link… also takes a link of
    behaviour 83. Before anything connects it shows the hash of the host's pairing key, the project
    folder, the room, the role and how long the link still works, and the link with its secret
    masked (behaviour 47). In place of the host key check of behaviour 49 it looks among this
    device's paired hosts for the pinned key (behaviour 84):
    - **Paired:** "This device is paired with the room's host" with the path it uses, and Join is
      offered.
    - **Not paired:** Join is not offered and nothing connects. The dialog says that a link never
      pairs a device and gives the steps: ask the host's owner for a pairing code
      (`ferris-idea serve --pair`), pair in Remote Development… with
      `paired://<host>:<port>#<code>` and compare the six digits, then Check Again.
    Instead of the sentence about an SSH account the dialog says that one joins as this device and
    that the rights the host gave the device limit the link's role (behaviour 85). [GEN, ADR-0025]
92. **Joining from the dialog.** Join looks the pinned key up again, opens the link's folder over
    that path and calls `room.join` before a window opens; what follows is behaviour 50 (the window
    in the room, a project already open from that path joins in its window, another room is left
    and refused) and behaviour 51, where "Cannot reach" names the paired host and what to check
    there. An agent joins such a room by opening the project on the paired host and calling
    `room_join` with the link; `room_join_link` refuses the link and says so. [GEN, ADR-0008]
93. **Making one in the Share dialog.** In a project opened over the paired channel, Create Link
    makes a link of behaviour 83 from the key this device pinned for the path it is connected over.
    This replaces the short link that behaviour 44 shows there; without a pinned key the short link
    stays. [GEN]

### Everybody follows a member's step (v20)

94. **Who made it run.** The Debug Adapter Protocol lets an adapter resume the program for a
    request without an event of its own, so only the member who asked would learn of it. When the
    adapter answers a member's `continue`, `next`, `stepIn` or `stepOut` (behaviour 89) with
    success, the host sends the owner and every watcher a `continued` event in place of that
    answer, with the request's `threadId` and the member's name in `by`; also when the member no
    longer waits for the answer. A failed request and every other command send none.
    The owner's window takes such an event as the program running again, says in the console who
    resumed it, and then shows the next stop. A request the owner's window had on its way for the
    earlier stop may fail then; that never ends the session. Only a `continued` event with `by`
    counts for this, and only one that came after the stop shown. [GEN, STD (DAP)]

### Others' debug sessions in the window (v21)

95. **Others' sessions.** The Debug tool window lists the sessions other members share, from
    `dap.list` when the window learns the room's state and from `room.debug` after that, as
    "<adapter> of <person> · watch only" or "… · watch and control"; the status line says when one
    is shared or not any more. Open shows it in the same tool window through `dap.watch`, from the
    beginning of what the host kept: output, whether the program runs or why it stopped, and the
    call stack. A session of the window's own that still runs is never ended for it; the window
    asks to stop it first.
    - With **watch only** the call stack is the one the owner's window asked for, and variables
      are not shown.
    - With **control** the window asks for the stack and the variables itself, and Resume, the
      steps, Pause, choosing a frame or a thread, evaluating and watches go through `dap.request`
      (behaviour 89). The host decides each time; its refusal is shown in the console.
    - What stays the owner's (breakpoints, changing values, running to a line, restarting,
      ending) is refused in the window with whose session it is.
    Stop only ends watching. When the owner stops sharing or the session ends, the console says
    so. File paths of the host are shown as those of the window's project. Names from the host are
    shown without control characters, at most 80 characters. [GEN, ADR-0025 §4]

### Sharing one's debug session in the window (v22)

96. **The owner's choice.** While a debug session of a remote project window runs on the host and
    the window is in a room, the Debug tool window shows "Others in the room may" with Off (the
    default), Watch and Watch and control. A click calls `dap.share` (behaviour 87); the choice
    shown is the one the host took. A new session starts at Off. The choice is not offered for
    JavaScript sessions: their adapter runs the program in a second session that sharing the first
    would not show. [GEN]

### A role per person (v23)

97. **Choosing a person's role in the Share dialog.** At every other member who is in the room an
    admin sees Viewer, Editor and Runner with the role that counts now marked. Nobody else gets
    the choice; the host refuses `room.set_role` to anyone but an admin (`not_granted`), whatever
    a window shows. Viewer and Editor are set with the click. Runner first asks under the row: "<name>
    can then run any command on <host> with the project owner's rights: terminals, programs and
    the debugger." with Make Runner and Cancel; only Make Runner calls the host. Everybody in the room sees each person's role in the dialog's list
    (behaviour 41), guests included. Links stay at Viewer and Editor in the dialog (behaviour 39).
    [GEN, PO decision 2026-12-21]
98. **`runner` is given to a person who is here, within what their device may do.** `room.set_role`
    with `runner` or `admin` is refused as `invalid` for a member who is not in the room, and as
    `not_granted` when that person's channel holds fewer rights than the role needs, naming the
    missing rights; so a role never lies in wait for rights a device gets later. `runner` is never
    a default. It belongs to this person's identity (behaviour 18) in this room: a new room starts
    without it, and another device is another person. [GEN, ADR-0025 §4]
99. **A changed role counts at once.** The change is saved before it is final, like a removal
    (behaviour 16): one that cannot be saved is refused and changes nothing, so a restart never
    brings back a role that was taken. When the call returns, the person's sessions and those of
    their agents are out of the room and ended; what they had started (terminals, runs, debug
    sessions) ends with them. What such a person typed into another member's terminal, or a
    request to another member's debug session, that had passed its checks but was not handed over
    yet, is dropped: the role is checked and the bytes are handed over in one step that a change
    of role cannot come between. The window reconnects with the new role. A link never raises the
    role an admin set for a person; behaviour 18 holds for roles that came from a link. [GEN]
100. **Every change is an audit entry** with who changed it, the person it is about and "role
    <old> -> <new>", a removal as "role <old> -> removed"; a refused attempt is an entry with its
    reason's code. The MCP tool `room_set_role` calls the same method under the same rules, and
    refuses `runner` and `admin` with the sentence of behaviour 97 unless the call says
    `allow_commands: true`. [GEN, ADR-0008]

### Runner only for a person (v24)

101. **Links that exist already.** A `runner` or `admin` link an earlier version stored works until
    its end and admits as `editor`; `room.links`, the Share dialog and the Join dialog show it as
    Editor, also when the link's own text says Runner. A person who became a `runner` through such
    a link before keeps the role until an admin changes it: the member list and the dialog show
    it. [GEN, PO decision 2026-12-21]
102. **People signed in by account** (`person:` identities, SPEC-0385). The identity of such a person
    is the account and not the device, so behaviour 98's "another device is another person" does not
    hold for them. `runner` is therefore granted to one signed-in session and never to the
    account: it is not stored with the member, a second device or a new sign-in of the same
    account starts without it, and it ends with that session's sign-in. The step-up of SPEC-0385
    behaviour 24 applies on top. [GEN, PO decision 2026-12-21] **v26:**
    - The sign-in is the server's session of SPEC-0385 behaviour 19, known to the room by the hash the
      server keeps, never by the cookie. Windows and agents of one sign-in share it. A connection
      without a sign-in never gets `runner` for such a person.
    - `room.set_role` with `runner` needs exactly one sign-in of the person in the room. With several
      it is refused as `invalid` and says that the others are to be closed first: which device may
      run commands is never guessed. A new grant takes the place of the one before.
    - The room keeps the grant in memory only. `room.json` holds the role the account has elsewhere,
      which an `admin` made a `runner` loses for `editor`. `runner` found stored for an account, from
      an earlier version or a changed file, counts as `editor`. After a restart nobody has a grant.
    - Any other role an admin sets, and a removal, ends the grant for good; the role given back
      later comes without it. A link neither gives nor ends it.
    - When the sign-in ends (signed out, ended by the server, past a limit), its sessions leave the
      room and end within one second instead of waiting for a reattachment, and what they had
      started ends with them (behaviour 99). A session is resumed only by the sign-in that opened it,
      so its resume token is worth nothing to a later sign-in of the same account.
    - What a person may run while no session of theirs is connected (their previews, SPEC-0387)
      follows the same grant.
    - `admin` stays with the account, since a room always has an admin who can come back (behaviour
      16); each session needs the passkey sign-in for it (SPEC-0385 behaviour 24). **v27:** it is the
      right to manage; running needs behaviour 104. No account gives `runner` to itself, which would
      be the way around it: `room.set_role` refuses that as `not_granted` and names `room.release`.
103. **(v25) A room that cannot be read.** When `room.json` is damaged, encrypted without the key
    being there, or gone while a history is left, the project counts as one with a room: no
    session is let in (`unavailable`), since without the room its roles would limit nobody,
    `room.create` makes no new room, and no file changes. The server's log names the file and the
    reason; the session, which may be a guest's, learns only that the room cannot be opened. A
    room is created only once `room.json` is on the disk. A process whose plain room another
    server sealed meanwhile writes nothing any more and says so in its log. A write that fails is
    said there, once until another failure. [GEN, rule 12]

### An admin's commands belong to one sign-in (v27)

104. **Released with a passkey.** For a person signed in by account, `admin` is the role of the account
    for managing: members, roles, links, history, editing, and what else needs no right of the
    step-up. `run`, `debug`, `agents` and `ports` (SPEC-0385 behaviour 24) are withheld from every
    session of that person until they release the sign-in it belongs to, on that device, with a check
    of a passkey of their own. A device taken over with its sign-in open can then manage the room, as
    before, and start nothing on the host. No second person is needed: a server with one admin would
    lock itself out. Devices, SSH users and the owner credential are no accounts and stay as they
    are. [GEN, PO decision 2026-12-23, rule 12]
    - **Asking.** `room.release_challenge` answers the options of a WebAuthn check (32 random bytes,
      5 minutes, user verification required). They are bound to this sign-in and to this room.
      Only an admin's own session gets them, no agent and no session without a passkey sign-in; at
      most 10 a minute for one sign-in.
    - **Answering.** `room.release {answer}` checks the passkey as SPEC-0385 behaviours 15 and 16 do,
      its counter included, and that it belongs to the person who is signed in. The first
      answer with a registered passkey uses the challenge up, whether it passes or not. So an answer sent
      again, one that came too late, one for another sign-in, another room or the sign-in itself,
      and one of another person's passkey release nothing. The page learns only that the check
      failed; the server's audit log has the reason, a failure counts for the address
      (SPEC-0385 behaviour 25), and nothing is released without its audit record.
    - **What it gives.** The sign-in is the one of behaviour 102, and so is the grant: kept in memory
      only, one per person and room, for all windows of the sign-in. Sessions opened from then on
      have the rights back. The session that asked stays narrowed (behaviour 14) and the page opens a
      new one by itself. Releasing another device takes the place of the one before, whose sessions
      with commands end at once, with what they had started (behaviour 99).
    - **What ends it.** Every change of the person's role, also when the role is given back later; a
      removal; the end of the sign-in for any reason of SPEC-0385 behaviour 22, a removed passkey
      included; a restart. What runs for the person while no session is connected (their previews,
      SPEC-0387) follows the same grant.
    - **Agents.** An agent of an admin's session without the release is an `editor` at most.
    - **Shown.** `room.status` and `room.join` tell a member `commands` (this session has the right
      `run`) and `release` (this session could be released). The page shows an admin without
      commands the sentence "Commands are off on this device. You manage the room here; programs,
      terminals and debugging need your passkey." with the button "Allow Commands on This Device", in the
      People column, reached with the mouse and with Tab. When it fails the page says so beside it.
    - **No tool.** `room_status` shows both fields; there is no MCP tool for the release, because an
      agent must not be able to release anything: the check needs the person and their passkey.
    - **v32: Where nobody runs anything** (SPEC-0386 behaviour 10b), a release would start no program and still
      give the rights to, and with them Git's own files, which name programs that run as soon as somebody uses
      Git in that folder. So both functions are `unavailable` there, `release` is `false`, and those files
      (SPEC-0386 behaviour 63) are refused to every session, whatever its rights. [rule 12]
    - **What stays.** An admin can still make another person a `runner`. That is managing, it is
      audited with both roles, and it needs that person to be here.

### Keyboard and mouse (v28)

105. **The Share dialog: each alone is enough.** Every control of the dialog (Start Room, the roles and
    lifetimes, Create Link, Copy, Revoke, the role and Remove at a person, History, Close) can be
    pressed with the mouse and with keys, by the rules of SPEC-0376 behaviour 14a: Tab and Shift+Tab go
    through them as they are seen and around the end, a frame shows the focus, Space and Enter press,
    key repeat presses nothing. Before v28 only Escape worked. [GEN, SPEC-0376 behaviour 14a]
    - The dialog opens with the focus on Close, and the focus goes there when its control goes.
    - Remove opens on Keep and Runner on Cancel, which stand last and are drawn as the default; the
      refusing answer puts the focus back on the control that asked. For one second after a question
      opens or closes, Space and Enter do nothing.
    - Copy stays the only way to the clipboard, by click or by key (behaviour 39).
    - A person's row acts for exactly that person, also when two ids differ only in characters that a
      test id does not carry; when that is not clear, nothing happens.
106. **The room's strip in the Debug tool window** (behaviours 95 and 96). With the focus in the tool
    window Tab goes to Off, Watch, Watch and control and to Open at every shared session, Shift+Tab
    back, Space and Enter press. The strip never takes the focus by itself; when the focused control
    goes, the tool window keeps the focus. Escape leaves the tool window as before, and a click
    anywhere else leaves the strip. [GEN, SPEC-0376 behaviour 14a]

### Sharing a project of this computer (v29)

A project open in the desktop window can be shared without a server: the window's own backend
(`local://`, SPEC-0317 v14) gets a room, and guests come in over the paired channel of SPEC-0321. Until
v28 the Share dialog refused such a project (behaviour 37). [PO decision 2026-12-23]

107. **Sharing is a room and a listener that begin and end together.** The Share dialog of a local
    project says that nobody else is in it, what a guest can do (behaviour 110), that changes are saved
    by themselves while it is shared (behaviour 6), and offers *Share This Project…*. That opens the
    set-up of SPEC-0376 behaviour 3 under the title "Share This Project": *Reachable from the network*,
    off, with its warning, the QR choice, *Start Sharing* and *Cancel*. Before *Start Sharing* there is no
    room and nothing listens. The set-up says in one sentence who will be able to reach the project, this
    computer alone or the network at which address, and that only a guest the person lets in can open it
    (v30). *Start Sharing* makes the room, with the window's session as its admin under the name of
    the computer's account, and then the listener. When the listener cannot start, the room ends again
    and the dialog gives the reason. [GEN, ADR-0025 §5, SPEC-0376 behaviours 3, 12]
    - **Only a person starts it.** *Start Sharing*, ticking the network, the digits, the choice of a role
      and *Let In* have the effect `trust` (SPEC-0319 behaviour 56e, SPEC-0376 behaviour 14a). No MCP tool,
      command or request on the wire does any of them: `room.create` on a window's backend is
      `not_granted` for every session and names the Share dialog, before, during and after a sharing.
      This is the deviation from ADR-0008 that SPEC-0376 behaviour 13 makes for the same reason.
    - **One listener.** Remote access for the person's own devices (SPEC-0376) and sharing are never on
      together. *Share This Project…* says that remote access will be turned off and does it with
      *Start Sharing*; while the project is shared, *Pair a Device…* says so and starts nothing.
108. **A guest comes in by code, digits and role.** The dialog shows the short code or the QR symbol and the
    address (SPEC-0376 behaviour 5). The guest types it under File › Remote Development… as for any
    paired host and needs no path: the backend has one folder. Both sides compare the six digits
    (SPEC-0376 behaviour 6). After *They match* the person at the machine picks a role: **Viewer, which
    is ticked**, Editor or Runner, and *Let In*. Runner shows the sentence of behaviour 97 before it can be
    confirmed. *They don't match*, *Cancel* and closing the dialog let nobody in and store nothing.
    [ADR-0025 §2, §4; PO decision 2026-12-23]
    - The device gets exactly the rights of the role (behaviour 12) and with *Let In* a place in the room
      with that role. `ui`, `push` and `ports` are never among them.
    - A code lets one guest in. *Invite Someone…* in the Share dialog opens a new one, with a new code, on
      the same address while the others go on working.
    - **The code outlives the dialog (v30).** Closing the dialog that shows it goes back to the Share
      dialog and ends nothing. When somebody enters the code while no dialog is open, the status bar and
      the Share dialog say that somebody wants to come in, and *Compare Digits…* stands in the place of
      *Invite Someone…*. The digits never open by themselves over what the person is doing.
    - **After *Let In*** the dialog says that the guest can open the project only once the listener has
      the device on its list, and otherwise why not (v30).
    - No link is made for such a room: the dialog shows no links, because a link would not spare the
      pairing (behaviour 84).
109. **Paired for this sharing only.** The listener has a key pair and a list of guests of its own, made
    at *Start Sharing* and gone at the end. The key is kept in memory only. So a guest's key opens
    nothing later: no other project, no later sharing, no `serve --pair`. A device paired with this
    computer before cannot connect to the sharing either; it is let in by a code like anybody. The log
    of devices (`remote/audit.jsonl`) keeps who was let in, with which role, and when it ended.
    [ADR-0025 §4, rule 12]
110. **What the dialog says before anybody is in.** "A guest can read every file of this project,
    also ones Git ignores. An Editor can change and delete them. A Runner can run any command on
    this computer as you. What a guest has read stays with them." [GEN, behaviour 27]
111. **While it is shared** the window is in the room like any other member's: names and carets, following,
    comments, the history, each person's own undo (behaviours 8, 30 to 67).
    - The Share dialog lists who is here with their roles. A changed role changes the device's
      rights with it, in the same step and by behaviour 99; more rights than before have the effect
      `trust`. *Remove* also takes the device off the list of guests, so that it needs a new code.
      `room.set_role` from an agent never gives more than the rights the person gave (behaviour 98).
    - What the window changes without the backend (its own file operations and refactorings of files that
      are not open, SPEC-0317 v16 and v21) enters the room as a change from outside (behaviour 5). The
      window's own Undo takes it back.
    - **Runs, terminals and debugging** the person starts while it is shared run through the backend, so
      that behaviours 68 to 73, 94 to 96 and 114 hold for them: the members see the runs, and a
      terminal or a debug session only once it is shared. What ran before the sharing began stays the
      window's alone. The window goes on showing what it started after the sharing has ended.
      (v31) The window hands the backend the run configurations it has planned itself (`run.start` with
      `configs`); only the window in the backend's own process may, everybody else names a
      configuration and gets `not_granted` for this. Debugging in a browser, and attaching to what
      the backend refuses to attach to, stay the window's alone.
    - What a guest starts shows in the window's Run and Terminal tool windows, named after the guest,
      and can be ended there (SPEC-0376 behaviour 9b).
    - The status bar shows the room's widget and the remote access item, "Shared: 1 guest" or "Shared:
      nobody is here yet", or that somebody wants to come in (v30); both open the Share dialog.
112. **The end.** *Stop Sharing* in the Share dialog, *Turn Remote Access Off*, `serve --access-off`, the
    MCP tool `remote_access_off`, closing the window, switching its project and quitting each end the
    sharing at once and without a question. First the listener closes and every guest's
    session ends, with the runs, terminals and debug sessions it had started; only then the room ends,
    so there is no moment with a guest and without the room's rules. Within one second nobody else is in
    the project. Edits of guests that had arrived are saved. The room was never on the disk: members,
    history, comments and the kept contents of deleted files end with it, also when the
    process is killed, and no later start brings a sharing back. The project stays open in the window
    as before, where changes on disk are asked about again (behaviour 7). (v31) The person's own
    terminals and debug sessions go on and are shared with nobody, so the next sharing begins with
    `off` for each of them.
    [SPEC-0376 behaviours 12, 12a, SPEC-0324 behaviour 11]
    - The contents of files deleted through the room are kept in memory for Undo and the history, 64 MiB
      together. Past that a deletion through the room is refused with this reason and the file stays.
    - A project whose folder has a room of `ferris-idea serve` can be shared; the two rooms do not know
      each other, and the server's room is not read or changed.
113. **Each way alone is enough.** Sharing, inviting, a role, removing and stopping are done with the mouse
    alone and with the keyboard alone, by SPEC-0376 behaviour 14a and behaviour 105. The digits open
    on *They don't match*, the role step on *Cancel*, *Remove* on *Keep*; *Stop Sharing* asks nothing.
    Every step has a button that leaves it. The key that opened the set-up from the Share dialog presses
    nothing in it for one second (v30). [GEN]

**Threats of behaviours 107 to 113** (ADR-0025 §9)

| Threat | What stands against it | Test |
|---|---|---|
| An agent, a tool, the UI driver or a posted key shares the project | no tool, `room.create` refused, effect `trust` (107) | AK-83, AK-87 |
| A stranger on the network finds the address | loopback unless ticked; only the code or a guest's key gets past the handshake; 5 minutes, three attempts, the rate limit of SPEC-0321 behaviour 21 | AK-84 |
| Somebody sits between the two machines | six digits on both sides before anything is stored (108) | AK-84 |
| A guest comes back later, or reaches another project | key pair and list of guests end with the sharing (109) | AK-85 |
| A device paired earlier uses the sharing to get in | it is not on the list of guests (109) | AK-85 |
| A guest does more than was meant | role and device rights are the same set, checked by both; Viewer unless changed (108, 111) | AK-84, AK-86 |
| A guest acts in the moment the sharing ends | listener and sessions end before the room (112) | AK-86 |
| A sharing lives on after a crash | nothing of it is on the disk but the log; the key was in memory (109, 112) | AK-85 |
| A guest's name imitates somebody or carries markup | shown as text, at most 40 characters, with the fingerprint at the digits (SPEC-0376 behaviours 6, 9b) | AK-87 |
| A guest fills the memory | limits of the channel (SPEC-0321), of the journal (26) and of kept contents (112) | AK-83 |

**What stays.** A guest keeps what they have read. A Runner has the person's account while they are in,
which can leave something behind that outlives the sharing, such as a file outside the project; the
sentence of behaviour 97 says what the role is, and Viewer is the default. The project's owner sees every
guest's text, and the guest trusts the owner's computer with what they type (behaviour 27).

### A terminal shared with a button, and a rename taken back in the window (v29)

114. **The room's strip in the Terminal tool window.** In a room a strip above the shell in front offers
    "Others in the room may": Off (the default), Watch, Watch and type, for the person's own terminal
    (`term.share`, behaviour 71), and beneath it every terminal others share, with who shares it, what it
    allows and *Open*. The strip is there only while the window is in a room; a shell that
    runs in the window and not on the host says "This terminal is yours alone; a new one can be shared"
    instead of the choice. [GEN, ADR-0008: the host's methods are there since v11]
    - *Open* adds a tab "Terminal (<name>)", the name shown as SPEC-0376 behaviour 9b shows a device's. Its
      size stays the owner's. Closing it only stops watching and never ends the shell. When the owner
      stops sharing or the shell ends, the tab says so and keeps what it showed. (v31) *Open* for a
      terminal that has a tab already goes to that tab. What is typed while the terminal may only be
      watched, or while the connection is broken, is dropped and never sent later. A program that
      draws the whole screen can look shifted while the two windows have different sizes.
    - The list follows `room.term`; a terminal that is `off` disappears from it at once, and (v31) so does
      one whose shell ended or whose owner left.
    - (v31) A window whose role may not start a terminal opens the tool window with the strip alone when
      somebody shares one, and no shell is tried. Its last control is then *Back to Editor*.
    - **Keys.** The shell takes Tab, so *Share Terminal in Room…*, in the shell's context menu and in Find
      Action, moves the focus into the strip. There Tab, Shift+Tab, Space and Enter work as behaviour 106
      says; its last control is *Back to Terminal*, and Escape does the same.
115. **Undo takes a rename back.** After a rename or a quick fix that the host carried out for this window in
    a room (behaviour 4), Undo in the editor of any of its files takes back the whole change, and
    Redo brings it again, as for a refactoring in a local window (SPEC-0193): as long as the person has not
    typed in that editor since; what they typed later is taken back first. `room.undo` and `room.redo` take the
    change's `group` for this and then act on exactly that group of the person's own, or refuse
    (`conflict`) when it is not theirs, already taken back or gone from the journal. What others typed since
    stays (behaviour 8). The status bar says what was taken back or why not. Without a room nothing
    changes here. (v31) In a workspace of several folders (SPEC-0386) the host's answer names no group, so
    Undo there does not take a rename back as a whole. [GEN]
116. **Nobody types into nothing.** (v33) While the window's own role in the room is viewer or commenter,
    also because the role was capped by the rights of the connection (behaviour 13), every editor of a
    document of the room is read-only: it takes no typing and does not save, and what others type still
    arrives. The status bar and the editor say the role, that nothing typed is shared and, when the
    connection lacks a right an editor needs, which. Joining through a link of a higher role says so
    too. With a higher role the same editors take typing again without being reopened. An edit that
    the host refuses for lack of rights (typed before the role was known or taken away) is not asked
    again in that session: the text stays in the window and in its recovery copy, the status bar says
    that it is not shared, and Save refuses. A later session sends once what was typed here, merged
    with what others typed meanwhile. [GEN]
117. **Nobody stays in a room unawares.** (v34) A window whose person the room no longer admits (removed,
    or the access ended) says so in the status bar, its connection mark is not green but reads
    *Removed from the room*, and its editors of the room's documents are read-only with the same
    sentence (behaviour 116). *Remove* in the Share dialog asks on a line of its own under the person,
    whose name stays in view. A list of what others share says *watch only* to a role that runs no
    programs, whatever the owner allows others. A device whose name another member's device already
    carries is shown with the first four characters of its key's fingerprint; no other fact about its
    owner is added. [GEN]

## Acceptance criteria

- **AK-73** (v25) `crates/session/tests/it/room_files.rs`: with a `room.json` cut off, empty, encrypted or
  gone, no session opens the project, `room.create` is refused and no file changes; a process with a
  plain room writes nothing once the files are encrypted; a server's keeper gets every file of a
  room, deleted ones included, and none lies beside it. (behaviours 27, 103)
- **AK-74** (v25) `crates/session/tests/it/room_files.rs`: after old entries went, the next entry and the
  last kept one are both there after a restart, also from a journal that has them on one line.
  (behaviour 26)
- **AK-1** Given two clients and an agent editing concurrently, with disk changes and a change set in between, then all replicas and the server have the same text and hash, and the journal lists every change in one order.
- **AK-2** Given a change set with one invalid member, nothing changes; given a valid one over several files, it is one journal group and one undo step.
- **AK-3** Given an edit and a concurrent change set on the same file, neither is lost.
- **AK-4** Given unsaved edits and a change on disk in a room, both end up in the text, no `doc.disk_changed` is sent, and the file holds the merged text. (v3) Given a file truncated by a writer that has not written yet, the merge writes nothing over it, and the writer's text arrives once it is written.
- **AK-5** Given two people's edits in one file, undo by one takes back only that person's text; redo restores it; a rename, create and delete are undone too.
- **AK-6** Given a dropped connection with pending edits while others keep editing, after resuming every text matches and no dialog event arrived; `room.since` returns the missed entries; the participant reads as `away`. (v4) The others get `room.presence` when it goes away and comes back, `room.left` when it is shown as gone and `room.joined` when it returns after that, and its edits still merge.
- **AK-7** Given a viewer, `doc.edit`, `fs.write` and a method needing `run` are `not_granted`; a commenter can comment but not edit; a device with only `view` holding an editor link remains a viewer.
- **AK-8** Given a room, a session that is not a member gets `not_granted` for everything but `room.join`; a removed person cannot rejoin through a link; removal and a role change close the session within one second.
- **AK-9** Given links: the default is organisation and viewer; the secret is only stored as a hash and appears in no log; an anonymous link with another role or without a valid expiry is refused; a guest never gets `run` and is removed within a second of expiry or revocation; a revoked or expired link does not admit.
- **AK-10** Given an agent, its edits carry its own name, its role is capped as in behaviour 23, and a named version exists before it joined.
- **AK-11** Given a history, listing, named versions, restoring a file to an earlier point and restoring a deleted file work; a restart keeps members, links, comments and history; retention drops old entries.
- **AK-12** Given a room on the real `ferris-idea-serve --stdio` process, create, join, apply and history work over the real frames with the state folder only.
- **AK-13** The MCP tools of behaviour 29 work against a real session; without a remote project they refuse.
- **AK-14** Without a room, SPEC-0317 behaviour is unchanged: a change on disk for a modified document still sends `doc.disk_changed`.
- **AK-15** (v2) Given a guest, an owner and a member who joins, moves, follows and leaves: nothing the guest receives (status, `room.joined`, `room.presence`, `room.changed`, `room.left`, `room.history`, `room.since`, `room.comments`) contains a participant id, login or device name, including the guest's own channel identity; `follows` naming an id arrives empty, naming a session arrives; no `notice.posted` reaches the guest and `notice.list` is `not_granted`; the owner still sees ids, members and notices.
- **AK-16** (v4) Given presence updates, they reach the others and never the journal; more than 30 in one second are dropped; a `doc` or `follows` that is too long or not a text, a caret that is not a position and a selection that is not two positions are refused as `invalid` and reach nobody; a valid update arrives with exactly the four parts.
- **AK-17** (v5) Given a room's status and notifications, the window's model lists every other participant once and never its own session; initials, colours (the room's index, else a stable hash), order, the "+N" overflow after five, the away marker and the tooltip lines are as in behaviour 31; malformed notifications change nothing.
- **AK-18** (v5) Given participants' presences, an editor draws exactly the carets and selections of the people in its document, in their colours and clamped to the text; the label stands after a change, is half faded 2.75 seconds after it, gone after 3 seconds and comes back with the next change.
- **AK-19** (v5) Given a real remote project window with a room and a second participant, a click on that person's avatar opens their document with the caret at theirs, their next move takes the window along, and typing in the editor stops following with the status hint; their leaving stops it too; a document path leaving the project is never opened and the window cannot follow itself.
- **AK-20** (v5) Given the window's caret moving in a remote document, the other participant receives `room.presence` with the window's document, caret, selection and whom it follows, at most ten a second.
- **AK-21** (v5) Given a window on a remote project, `room_presence` returns what the window shows and `room_follow` starts and stops following through the window; an unknown participant, a missing window and a missing `ui` right are refused.
- **AK-31** (v8) Given a room with an owner, a commenter and a viewer: a thread, a reply and a reply to the reply form one thread at the first comment's place; the commenter is told `room.comments_changed`; an edit moves every comment of the thread; resolving through a reply resolves the thread and `resolved: false` reopens it; the viewer reads but every change is `not_granted`; only the author deletes, a first comment with others' replies is refused as a conflict, without them it takes its replies along; a path leaving the project, an empty or blank text, a control character, a text over 16 384 bytes, a malformed position or `reply_to` are `invalid`; replies survive a restart.
- **AK-32** (v8) Given the room's comments of a document, the window's model groups threads per line with replies oldest first, leaves out malformed entries, replies without their thread and paths leaving the project, counts per line with the open state, label ("9+") and tooltip as in behaviour 53; edits move the marks with the room's rule, also for deleted lines, counted in characters.
- **AK-33** (v8) Given roles, only commenter and above may comment; typed text is unified, cleaned and refused when empty or too long; shown text is plain with control characters replaced; times read as in behaviour 55; the editor's menu gets Add Comment after Find Usages only in a room, disabled without the role.
- **AK-34** (v8) Given a real remote project window in a room and a second participant on the same backend: the second's comment appears as a mark on its line; a click opens the popover with the thread; a reply typed in the window reaches the room as a reply of that thread and the mark counts two; Resolve turns the mark grey for both; Reopen opens it again; Add Comment from the editor's menu starts a new thread on the caret's line; lines inserted above move the marks before the room answers; an open popover follows its thread to the new line; an empty reply is not sent and says why; deleting one's own comment takes two clicks; a new comment of the other reaches the window without a reload; **v24.1:** while the connection is broken and made again the window may comment at every look.
- **AK-35** (v8) `room_comment` maps every action to the room's method and refuses an unknown action and missing `id` or `text`; against a real session `list` works without rights and `add` without the `write` right is refused.
- **AK-36** (v9) Given a room with an owner and a viewer, edits in two files, a rename and a deletion: `room.diff` gives the text before and after an entry, also for an entry made before the file was renamed when asked with the name it has now; a missing document is `not_found`, `from` after `to` and `to` beyond the journal are `invalid`; the viewer reads diffs and history but `room.restore` is `not_granted`; `room.restore` with `docs` restores two files as one group that one undo takes back, brings a deleted file back, and changes nothing when one path is not in the history.
- **AK-37** (v9) Given `room.history` answers, the history model forms rows per group and joins typing into editing phases only for one person in one document within 60 seconds with nobody else in between; rows are newest first with author ("Outside the room" for disk), time, files ("and N more") and summaries as in behaviour 62; malformed entries are left out; names follow later renames; a version restores every file changed after it except those created after it.
- **AK-38** (v9) Given texts before and after, the diff lines have two lines of context, "⋯" between hunks, at most 400 lines and the counts; a created file is empty before; only `editor`, `runner` and `admin` may restore; the confirmation and outcome texts are as in behaviour 64; shown text replaces control characters.
- **AK-39** (v9) Given a real remote project window in a room and a second person editing two files in one change set and then typing: Room History from the action lists the rows newest first with the person's name and files; selecting the change set shows both diffs; Restore, then Keep, changes nothing; Restore, then Restore, brings both files back as one group, and one undo through the window's session takes it back; a new change of the other person appears without reopening; Escape closes; on a local project the action says what it needs.
- **AK-40** (v9) `room_diff` answers the unified lines and counts of an entry without any right; `room_restore` with `docs` without the `write` right is refused, with it restores both files as one group.
- **AK-41** (v10) Given a real remote project window in a room with a.txt open and a second person on a session of their own: the person's change set appears in the editor without a question; the window's typed text reaches the room; a change of the person made against the revision before the window's last key ends as the same text in the room and in the window with both changes; repeated ⌘Z in the window removes only the window's typing in the room and the window, and the person's next change still appears.
- **AK-42** (v11) Given a room with an owner running a configuration and a viewer, an editor and a runner: `run.list` of each lists the run with `by`, `client` and `own`; the viewer's `run.attach` streams both outputs and its input reaches nothing; the viewer's and editor's `run.stop` is `not_granted`, the runner's stops it and the audit log names the runner; a guest's list is empty and its attach is `not_granted`; without a room only own runs are listed.
- **AK-43** (v11) Given the owner's terminal: it is not listed for others while `off`; `term.share` by someone else is refused; with `read` a viewer sees what the owner's shell prints and the viewer's and runner's typing reaches nothing; with `write` the runner's typing reaches the shell and the viewer's does not; `off` closes both watchers' streams; resize and close by others are refused.
- **AK-44** (v11) Given an output with a watcher that never reads, the producer pushes more than the watcher's queue without waiting, the watcher is closed with `too slow`, and a second watcher and the owner's stream get everything in order.
- **AK-45** (v11) Given a room, members hear `room.run` on start and end of another's run and `room.term` on a sharing change; guests hear neither. `room_runs` lists runs and shared terminals through the session and refuses `stop` without the user-granted `run` right.
- **AK-46** (v12) Given two members of one room on one backend, each with a replica of a.txt, 200 single-character edits of one at typing pace reach the other's replica with a 95th percentile of at most 100 ms, and both replicas end with the same text.
- **AK-47** (v13) Given a room's status and `room.run` notifications, the model's note names the person and the run, a run is to be watched only when its owner is followed and it started, and malformed notifications and the window's own runs give nothing; given a real remote project window following a second participant, the run that participant starts shows its output in the window's Run tool window, and a run started while nobody is followed shows only the note.
- **AK-48** (v14) `crates/session/src/room/mod.rs`: `the_team_memory_file_is_shared`: a change
  of `.ferris-idea/memory/team.toml` from outside is a room change; other paths under
  `.ferris-idea/` stay local (behaviour 76).

- **AK-49** (v15) `crates/session/src/room/access.rs`: `every_link_ends_and_none_hands_out_runner_or_admin`:
  an organisation link without `ttl_seconds` ends after 1 day, one of 30 days is accepted, zero
  and 30 days plus one second are refused, a role `admin` is refused, a stored link without an end
  stops admitting 30 days after it was made, and a stored `runner` or `admin` link admits as `editor` (v24).
- **AK-50** (v15) `crates/session/tests/it/room.rs`: `links_end_and_never_make_a_runner_or_an_admin`: over
  real sessions, `room.share` answers an end one day ahead without `ttl_seconds`, refuses
  `admin` and a lifetime above 30 days, and a person joining with the link is no admin.
- **AK-51** (v15) `crates/session/tests/it/room.rs`: `presence_names_only_paths_inside_the_project`:
  an absolute path, a `..` part, a backslash or a control character in `doc` is `invalid` and
  reaches nobody; a relative path arrives.
- **AK-52** (v15) `crates/session/tests/it/room.rs`: `agent_names_hold_no_control_characters`: an
  agent name with a control character, an empty one and one over 64 bytes are `invalid`.
- **AK-53** (v15) `crates/session/tests/it/room.rs`: `guests_see_no_ports`: a broadcast
  `port.detected` reaches the owner and a member but not a guest, and a guest's `port.list` is
  `not_granted`.
- **AK-54** (v16) `crates/session/tests/it/room.rs`: `undo_per_person_survives_a_restart`: the
  owner changes b.txt and then a.txt twice, another person changes a.txt in between, and the
  owner undoes the last change; after the backend ends, b.txt is rewritten from outside and a new
  backend loads the room: the owner's redo brings the last change back, two undos take back both
  of the owner's changes of a.txt, the next undo (of b.txt) is refused as `conflict` and changes
  nothing, the other person's undo takes back only theirs, and the journal names the undo and
  redo steps.

- **AK-55** (v17) `crates/remote/src/room_paired.rs`: `a_paired_link_reads_strictly_and_hides_its_secret`:
  a paired link reads into room, key hash, folder, role and end and back to the same text; a
  `pair` that is not 64 hex digits, a link with `pair` and `host`, a missing `pair` or folder, an
  unknown or doubled part and the role `admin` are refused naming the part and never the secret;
  an ended link is expired; `Debug` and the masked text hold no secret; a link composed from a
  short link and the host's key reads back the same.
- **AK-56** (v17) `crates/remote/tests/it/room_paired.rs`: `a_paired_device_joins_a_room_by_link`:
  over a real paired listener with the Noise handshake, a device granted `view`, `edit` and
  `vcs-write` joins with an `editor` link as `editor`, the owner sees it as `device:<fingerprint>`;
  a device with every right joins as `editor` too and becomes `runner` only when an admin sets
  it, one with `view` alone joins as `viewer` (v24); a window not paired with the host is refused before
  connecting and keeps no pin; a link naming another key is refused alike.
- **AK-57** (v17) `crates/host/src/dap/room.rs`: `a_members_request_waits_for_the_owners_message`
  and `a_members_answer_reaches_only_the_member`: the owner's bytes pass unchanged in any
  chunking; a member's request is written only between two of the owner's messages; the
  adapter's response to it is handed to the member and kept out of the shared output, while
  events and the owner's answers stay in it.
- **AK-58** (v17) `crates/host/tests/it/room_debug.rs`: `members_watch_a_shared_debug_session_and_only_runners_act`:
  with an owner, a viewer, a runner and a guest: the session is not listed for others while
  `off`; `dap.share` by another is refused; with `read` the viewer and the runner watch what the
  adapter sends and the runner's `dap.request` is `not_granted`; with `control` the runner's
  `threads` is answered, the answer is not on the owner's stream, the event it causes is, and the
  audit log names the runner and the command; the viewer's `dap.request` is `not_granted`;
  `setBreakpoints` and `disconnect` are `invalid`; the guest's list is empty and its watch
  `not_granted`; `off` closes the watchers' streams.
- **AK-59** (v17) `crates/host/tests/it/room_debug.rs`: `members_hear_when_a_debug_session_is_shared`:
  a change of the mode reaches the other members as `room.debug`, never the guest.
- **AK-60** (v18) `crates/host/src/term/unshare_tests.rs`:
  `unsharing_at_the_moment_a_member_joins_or_types_wins`: the owner sets `off` between the first
  check of a member's `term.attach` and its joining, and the member gets `not_found`; the owner
  sets `off` between the check of a typed chunk and the shell, and the shell never gets it
  (behaviour 71). The order is forced, not timed.
- **AK-62** (v19) `room_join_model`: a link to a paired host shows its parts with the secret masked;
  Join is offered only once a path to the pinned key is known and not while joining; without one
  the steps to pair are shown; a link that names both a paired and an SSH host is refused; the
  failure texts name the paired host (behaviours 91 and 92).
- **AK-63** (v19) `crates/workbench/tests/it/room_join_paired_window.rs`, over a real paired
  listener on loopback: the Share dialog of a project opened over the paired channel makes a link
  with the hash of the pinned key; a device that is not paired gets the steps and no connection; a
  paired one joins from the dialog and its window opens in the room with the link's role capped by
  the device's rights; the secret is in neither the status bar nor the window's parts (behaviours
  91 to 93).
- **AK-72** (v24) `room::access` and `crates/session/tests/it/room.rs`: `room.share` with `runner` or
  `admin` is `invalid` and names `room.set_role` and the tool `room_set_role`; stored `runner` and `admin` links admit as
  `editor` and are listed as `editor`; a device with every right joins as `editor` and is a
  `runner` after an admin says so. `room_join_model`: a link whose text says `runner` is shown as
  Editor. `room_debug_window`: a real window whose person is made a runner comes back into the room
  as runner by itself (behaviours 78, 99 and 101).
- **AK-75** (v26) `crates/session/tests/it/room.rs` and `crates/web/tests/wss.rs`: a person signed in by
  account is made `runner` in one sign-in; that one runs, a second sign-in of the account edits and
  does not, and cannot resume the first one's session with its token; with two sign-ins in the room
  the grant is refused; `room.json` never holds `runner` for an account, and one written there counts
  as `editor`; after a lowered role, a removal, the end of the sign-in and a restart nobody runs,
  also not the same sign-in again (behaviour 102).
- **AK-78** (v26) `crates/session/tests/it/room.rs`: with the room's own upkeep held up, a person is out
  of `room.status` as soon as their `session.bye` is answered (behaviour 10).
- **AK-79** (v27) `crates/session/tests/it/room.rs`: an account made `admin` shares links and changes
  roles in two sign-ins and runs in none; released in one it runs there and not in the other; the
  other released, the first one's session ends and starts again without; a refused check, a role taken
  and given back, a sign-out and a restart leave nobody running; an unreleased admin's agent is an
  editor; no account makes itself a runner; a device that is an admin runs as before (behaviour 104).
  **v32:** on a server that runs no programs both functions are refused, no release is offered, and neither the admin
  nor the owner changes Git's own files, while both change another file.
- **AK-80** (v27) `crates/identity/src/passkeys/tests.rs` and `crates/web/tests/wss.rs`: an answer sent a
  second time, one after 5 minutes, one of another sign-in, another room or of the sign-in ceremony, one
  of another person's passkey and one after the sign-in ended are refused; over the wire the right
  one releases exactly the sign-in that asked, and `crates/web/tests/passkey_page.rs`: the button asks
  the passkey, sends the answer and opens the new session (behaviour 104).
- **AK-81** (v28) `crates/workbench/tests/it/room_share_window.rs`: with keys alone a window starts a room,
  makes an editor link for an hour, copies it, refuses and then confirms a removal, revokes the link
  and closes the dialog; Enter pressed as soon as a question opens answers nothing; the same steps with
  clicks alone are AK-23 to AK-25. `room_share_model`: a row names one person (behaviour 105).
- **AK-82** (v28) `crates/workbench/tests/it/room_debug_window.rs`: with keys alone the owner lets others
  watch and stops it, and the other window opens the session; when it ends the focus stays in the
  tool window (behaviour 106).
- **AK-83** (v29) `crates/session/tests/it/window_room.rs`: a window's backend refuses `room.create` to every
  session before, during and after a sharing; a room begun by the window writes no file below the
  state folder; two people and a change on disk come to one order; a deletion past 64 MiB of kept
  contents is refused and the file stays; after the end the window's documents are saved, open and
  free of the room, and a second sharing starts with no member and no history of the first
  (behaviours 107, 112).
- **AK-84** (v29) `crates/remote/tests/it/share_local.rs`, over the real listener on loopback with the Noise
  handshake: nothing listens before the start; a guest let in without a choice is a viewer whose edit,
  run and terminal are refused; an editor edits and cannot run; declined digits and a cancelled role
  store nothing and let nobody in; a second code lets a second guest in while the first goes on
  working; a listener that cannot start leaves no room (behaviours 107, 108).
- **AK-85** (v29) the same file: after the end a guest's key is refused by a second sharing and by a
  listener on the computer's own device list, that list is unchanged, and a device from it is refused
  by the sharing; a sharing that is dropped without its end leaves nothing a later one takes up
  (behaviour 109).
- **AK-86** (v29) the same file: a role raised and lowered changes the device's rights and the place in the
  room together; a removed guest needs a new code; an agent's `room.set_role` gives no more than the
  person gave; the stop, the shared off switch and the window's end each end the guest's sessions and
  what they had started within one second, and a guest who writes without a break changes nothing
  after the end (behaviours 111, 112). (v31) A terminal shared for typing in one sharing is `off` and not
  in the guest's list in the next one, and still runs.
- **AK-87** (v29) `crates/workbench/tests/it/share_local_window.rs`: with clicks alone and once more with keys
  alone a person shares a project, lets a viewer in, makes them an editor, invites a second one, removes
  one and stops; Enter on the freshly opened digits and roles lets nobody in; a key and a click of the UI
  driver on *Start Sharing*, *They match* and *Let In* are refused; the words of behaviour 110 are
  shown before the start (behaviours 107, 108, 110, 113).
- **AK-88** (v29) `crates/workbench/tests/it/share_local_runs_window.rs`, with a second window as the guest: typing goes both ways, each one's undo
  takes back their own, and the owner's window shows the guest's run and ends it (behaviour 111).
- **AK-89** (v29) the same file: a run, a terminal and a debug session the owner starts while sharing are in
  the room by the rules of behaviours 68 to 73 and 94; a terminal from before is not (behaviour 111).
- **AK-90** (v29) `crates/workbench/tests/it/room_term_window.rs`: with clicks alone and with keys alone the owner
  shares a terminal for watching, then for typing, and stops; the other window lists it, opens it, sees the
  output, types only while it may, and closing its tab leaves the shell running; the shell's own
  Tab still completes (behaviour 114). (v31) What was typed before typing was allowed never arrives; an
  ended shell leaves the list; a viewer's window opens the shared terminal without a shell of its own,
  and what the viewer types runs nothing.
- **AK-91** (v29) `crates/session/tests/it/room.rs` and `crates/workbench/tests/it/room_undo_window.rs`:
  `room.undo` with a group acts on that one alone and refuses another person's and one taken back before;
  a rename over two files is taken back by Undo and brought again by Redo in the window, while another
  person's typing in both files stays (behaviour 115).
- **AK-92** (v33) `crates/session/tests/it/room.rs` and `crates/workbench/tests/it/room_viewer_window.rs`:
  a refused edit is asked once, the text stays and goes over with a higher role without undoing what
  others typed; in two windows a viewer cannot type, still sees the other's typing, and types after
  the role rose (behaviour 116).
- **AK-93** (v34) `crates/session/tests/it/room.rs` and `crates/workbench/tests/it/room_viewer_window.rs`:
  a second device of one name is told apart; in the window an editor's list says watch only, and a
  removed person's window says so and takes no typing (behaviour 117). The place of the Remove question
  is checked on screen only.
- **AK-76** (v26) `crates/host/src/lsp.rs`: a rename over an open and a closed file is one group of the
  person who asked for it; with one file changed since the plan nothing changes; that person's undo
  takes back all of it and keeps what somebody else typed since (behaviour 4).
- **AK-77** (v26) `crates/session/tests/it/room.rs`: a real `git pull` that changes, adds and deletes
  files while two people type in one of them: both see the same merged text, nobody is asked, and the
  history has every change of the pull in the one order (behaviours 3 and 5).
- **AK-68** (v23) `crates/session/tests/it/room.rs`: an editor's and a runner's `room.set_role` is
  `not_granted`; `runner` for an absent member is `invalid` and for a device without `run`
  `not_granted`; after a change to `runner` the person rejoins as runner and everybody's
  participant list says so; after a change back they rejoin as editor, also with a link that
  still works and after a restart of the backend; each change has its audit line with both
  roles; a change that cannot be saved is refused and the role stays (behaviours 97 to 100).
- **AK-69** (v23) `term::unshare_tests` and `dap::room`: the owner takes `runner` away between the
  check of a typed chunk and the shell, and between the check of a `dap.request` and the adapter;
  neither ever gets there. The order is forced, not timed. A terminal the person had opened ends
  (behaviour 99).
- **AK-70** (v23) `crates/workbench/tests/it/room_share_window.rs` and `room_share_model`: the choice
  shows only to an admin and only at other members who are here; Runner asks first, Cancel changes
  nothing, Make Runner makes the person a runner on the host; Editor takes it back; a refusal is
  shown in the dialog (behaviours 97 and 98).
- **AK-71** (v23) `room_set_role` without `allow_commands` refuses `runner` and `admin` with the
  sentence and calls nothing (behaviour 100).
- **AK-67** (v22) `crates/workbench/tests/it/room_debug_window.rs`: a new session shows Off and
  nobody else sees it; Watch, Watch and control and Off are clicked in the owner's window, which
  shows each choice once the host took it, and the other member's window follows (behaviour 96).
- **AK-65** (v21) `crates/workbench/tests/it/room_debug_window.rs`, two windows on one backend with
  the host's real `dap` family: a session shared for watching is listed and opens in the other
  window with output, stop and stack, and a step from there is refused and moves nothing; shared
  for control the step moves the program in both windows and the variables are shown; the owner's
  own commands are refused by name; Off ends watching and the owner's session goes on
  (behaviours 94 and 95).
- **AK-66** (v21) `room_debug`: the list follows `room.debug`, ignores malformed and own entries and
  shows names without control characters; the adapter's messages, from the middle of one and in
  any pieces, give output, stop, stack and running, also when the adapter tells of a step only by
  its answer (behaviour 95).
- **AK-64** (v20) Given a session shared for control: after a member's successful step the owner
  and the watchers read a `continued` event with the member's name in its place among the
  adapter's messages, none after a failed step or `pause`; the owner's client reports that person
  once, and not for an event that came before the stop it took last (behaviour 94).
- **AK-61** (v18) `crates/session/tests/it/room.rs`:
  `a_removal_is_saved_and_final_while_the_pump_is_busy`: with the room's other writes held up, a
  removal is on disk and ends the person's sessions within one second;
  `a_removal_that_cannot_be_saved_is_refused_and_changes_nothing`: the member, the session and the
  saved room stay as they were (behaviour 16).

- **AK-22** (v6) Given `room.status` and `room.links` answers, the Share model lists the people as in behaviour 41 (self first, sorted, away and "not here", Remove only for an admin at other members), lists only the links in force newest first with their remaining time, maps the role and lifetime choices to `room.share` parameters with an end always set, shows the non-admin text of behaviour 42 and ignores malformed answers.
- **AK-23** (v6) Given a real remote project window without a room, Start Room creates one and the window shows it; Create Link with Editor and 7 days sends role `editor`, audience `organisation` and 604 800 seconds and shows the link; the clipboard holds nothing of it until Copy is clicked and then holds exactly the link; the link appears in force and Revoke takes it out; the link never appears in the status bar or in `room_presence`; closing and opening the dialog shows no link.
- **AK-24** (v6) Given a second person in the room, the dialog lists them with their role; Remove, then Remove in the row, closes their session and takes them out of the list; Keep keeps them; the window's own row has no Remove; a session that is not admin sees no links and no Remove.
- **AK-25** (v6) Given a room, the status bar widget reads "Room · N" with N counting oneself, its tooltip lines are as in behaviour 43 for connected, reconnecting and offline, a click opens the Share dialog, and `room_presence` answers the widget; without a room there is no widget.

- **AK-26** (v7) Given links, the parser reads a full link into its parts; refuses each malformed part of behaviour 46 (scheme, length, duplicate or unknown parameter, missing part, room, host with `-`, `@`, `[` or a space, port, relative folder, fingerprint, role, end, secret) naming the part and never the secret; refuses an ended link as expired; a `Debug` print and the masked text hold no secret; a link composed from a short link and the sharer's host, port, folder and key reads back to the same parts.
- **AK-27** (v7) Given `known_hosts` texts with plain, bracketed `[host]:port`, hashed and `@revoked` entries, the lookup finds exactly the keys of the host and port, the fingerprint of a key equals OpenSSH's `SHA256:` form, and the check says matches (with the key's algorithm), different, revoked-as-different or unknown with the `ssh-keyscan` steps naming host, port and the link's fingerprint.
- **AK-28** (v7) Given the Join model, pasting shows host, port, folder, room, fingerprint, role and remaining time with the secret masked; Join is offered only after the check matched; every failure of behaviour 51 maps to its text; Clear forgets the link.
- **AK-29** (v7) Given a real project window, a backend with a room and an editor link, and a test `known_hosts` in a temporary folder: File › Join Project by Link… and Paste show the parts before connecting; with a different key it refuses and connects nothing; with an unknown key it shows the steps and connects nothing; with the matching key Join opens a remote project window that is in the room as an editor, the other participant sees the new person, the secret appears in no status, note or `room_presence`; an ended link and a revoked link are refused with their texts and leave no project open.
- **AK-30** (v7) `room_join_link` with a dry run answers the parts and the host key check without the secret and without connecting; a real join without the rights `ssh`, `run` or `write` is refused naming the right; a malformed link is refused.

## Out of scope (left for later slices)

Comments (after v8): comments on a selection range rather than a position, editing a comment's
text, mentions and notifications outside the window, a list of all threads of the project in a
tool window, multi-line input in the popover (Enter sends; line breaks arrive only through the
tool), and the side-by-side comparison of comments with the reference.


History in the window (after v9): comparing two chosen points, restoring part of a file, opening
a row in the full diff viewer, entries older than the newest 1000, filtering the list per file or
person, linking rows to Git commits, and the side-by-side comparison with the reference.

In the window (after v7): links to a paired host in `room_join_link` (behaviour 92), IPv6 literals
in links, an optional login name in the Join dialog (until then
`~/.ssh/config` decides it), anonymous
links from the dialog (they belong to the web part), changing a person's role in the dialog
(`room_set_role` does it), following the scroll position rather than the caret, and the side-by-side
comparison with the reference. The web client and the anonymous path over TLS 1.3 (M18). OIDC and passkeys (M18.6), so
"organisation" means the server's own users and paired devices for now. Encryption at rest (M18.6).
A long-running or on-demand-woken room service: a room survives on disk and is live in any running
`ferris-idea serve` (`--pair` runs until stopped; `--stdio` ends with its session). Runtime state per
person beyond v11, v17, v21 and v22 (JavaScript debug sessions of others, variables of a session shared
for watching only, following someone into their terminal tab in the window, forwarded ports of
others), chat, separate branch working states, restoring a range rather
than a whole file, commits crediting every author (`Co-authored-by`), latency over a real network and in the window (v12 budgets the room's
own part), audio and video.

## Known deviations from the reference

- A room belongs to the server and needs no present host or per-guest approval; the reference's
  session depends on a host being online (`REMOTE_AND_MOBILE.md`, IMP-0390).
- Identity is the authenticated channel, never an optional security code; no metadata travels
  unencrypted and no vendor relay is involved (IMP-0391).
- Changes from outside and refactorings are ordered like typing and never produce a conflict
  question (IMP-0392).
- A link carries the host key's SHA-256 fingerprint and is checked against the user's own
  `known_hosts` before anything connects; a different key is refused as a possible attack and an
  unknown one is never accepted by the IDE (IMP-0509, IMP-0044).
- A link made in the Share dialog always expires (at most 30 days); a shared link without an end
  stays usable long after it was forwarded (IMP-0507).
