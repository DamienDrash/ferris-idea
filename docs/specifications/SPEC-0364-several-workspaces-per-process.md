# SPEC-0364: Several workspaces per process — one listener, isolated workspaces, rights per workspace

- **Version:** 2.1 · **Date:** 2026-12-23 (v2.1: the control socket also shows the published ports of a
  self-hosted server, behaviour 23a, AK-13); 2026-12-07 (v2: `--stdio` and `--wss` with several folders,
  workspaces added and removed while the process runs through an owner-only control socket,
  `workspace.changed` — behaviours 1, 16–25, AK-9–AK-13; ROADMAP M10.3); 2026-12-04 (v1: ROADMAP
  M10.4 and the M16.4 gap "several projects behind one listener")
- **Sources:** `GEN` (multi-tenant servers that keep one tenant's data unreachable from another:
  one isolated unit per tenant behind a router, the tenant chosen once per connection, refusals
  that do not tell a caller whether a resource it may not see exists, grants keyed by the
  resource and not by a display name, fail closed for records older than the grant model);
  ADR-0025 §4 (rights per device), §8 (limits); ADR-0026 (session protocol); SPEC-0317 behaviour
  18 (paths stay in the project), SPEC-0321 behaviours 13–19 (listener, devices, revocation),
  SPEC-0323 (project rooms), SPEC-0324 behaviours 2, 8, 10 (a device bound to one project, rights
  changes, audit), SPEC-0326 v4 behaviour 14 (a device may leave `project` empty). No observation
  of the reference: the reference has no headless backend that serves devices.
- **Feature matrix rows:** none (ROADMAP M10.4, M16.4; AI-native phase after GO-5 of 2026-11-24).
- **Amends:** SPEC-0324 behaviour 2 ("serving several projects means several listeners") — one
  listener now serves several projects, each device only those it was granted (behaviours 11–14);
  SPEC-0325 behaviour 1 ("a connection is bound to one project") — still true per connection, but
  one `--wss` endpoint may now serve several (behaviour 18, v2).

## Purpose
One `ferris-idea serve` process can serve several projects of the same user at once, so that a
paired phone or a second machine reaches all of them through one listener and one port, and
later an agent host can work across projects (M13.2). Each project stays a sealed workspace: a
session of one can neither read nor change nor learn about another, and a device has rights per
workspace, not per process.

## Behaviour

### The workspace set
1. A **workspace set** is the list of folders one process serves, given at its start
   (`ferris-idea serve --pair <folder> <folder>…`, also with `--wss` and `--stdio`, behaviours 17,
   18) and changed while it runs only by its owner (behaviours 19–22). Each folder is one **workspace**: a backend of
   its own with exactly that folder, its documents, sessions, file watcher, host method families
   (SPEC-0318) and project room (SPEC-0323). Workspaces share no document store, no session, no
   stream, no terminal, run or forward; they share the process, the key store, the listener and
   the audit file. [GEN, ADR-0025 §4]
2. **Workspace id.** A workspace's id is the base name of its canonical folder in lower case, with
   every character other than `a`–`z`, `0`–`9`, `-`, `_` and `.` replaced by `-`, cut to 40
   characters (`workspace` when nothing is left). A later folder whose id is taken gets `-2`, `-3`,
   … in command-line order. The id is a handle for routing and display only: it is not secret,
   it may change when the folder list changes, and no grant refers to it (behaviour 11). [GEN]
3. **Refused at the start**, before anything listens, with the folder named: a folder that is
   missing or not a folder; the same folder twice (compared canonically); a folder inside another
   folder of the set (`nested`: a session of the outer one would reach the inner one's files
   without its grant); more than 16 folders. [GEN, ADR-0025 §8]

### Opening a session
4. A session belongs to one workspace for its whole life. `session.hello` names it by
   `workspace` (an id) or by `project` (a path). With both, they must name the same workspace,
   otherwise the hello is refused with `invalid`. [ADR-0026]
5. With neither (or an empty `project`, SPEC-0326 v4 behaviour 14): when the device may open
   exactly one workspace of the set, that one opens (a set of one, as before); otherwise the hello
   is refused with `invalid` and the reason `workspace-ambiguous`, and the hint lists the ids this
   device may open. [GEN]
6. A workspace that is not in the set, and one the device has no grant for, are refused alike
   with `denied` and the reason `workspace-not-served`, in the same words: a device learns nothing
   about folders it may not open. The answer is decided by comparing with the set only (the
   literal path, then its canonical form); nothing else of the disk is read for it. [GEN,
   ADR-0025 §4]
7. The answer of `session.hello` carries `workspace` (the id) besides `root` and `name`.
   `session.resume` reaches the workspace that holds the session; a session id is unknown to every
   other workspace (`not_found`), and the device check of SPEC-0321 behaviour 18 applies
   unchanged. [ADR-0026 §4]
8. `workspace.list` (right `view`) answers the workspaces this session's device may open, each
   with `id`, `name` (the folder's base name) and `current` (whether it is the session's own); it
   never lists one without a grant and gives no other workspace's path. A session that wants
   another workspace opens a new session for it. [GEN]

### Isolation
9. Every path in a request is relative to the session's workspace (SPEC-0317 behaviour 18,
   unchanged): an absolute path, `..`, or a link that leads into another workspace's folder is
   refused like any path that leaves the project (`invalid`), and the refusal does not say whether
   the target belongs to another workspace. A document id, stream, terminal, run, forward or
   notice of one workspace is unknown in another (`not_found`). [ADR-0025 T5, SEC-14]
10. **Rooms per workspace.** Each workspace binds its own project room (SPEC-0323): its members,
    links and history are that folder's only. Membership or a link of one workspace's room opens
    no other workspace. [SPEC-0323]

### Rights per workspace
11. A paired device's record (SPEC-0321 behaviour 17) gains an optional list of **workspace
    grants**, each a canonical folder and its rights. A device's session in workspace W has the
    rights in both the device's rights and W's grant; without a grant for W it is refused as
    behaviour 6 says. A grant is keyed by the canonical folder, so a renamed or moved folder needs
    a new grant. [ADR-0025 §4]
12. **Devices paired before grants existed** (no list): with a set of one workspace they keep
    their device rights there, as before; with several they open none until they are granted
    (fail closed), and the hint names `--grant-workspace`. A device whose list is empty opens
    nothing. [GEN, AGENTS.md rule 12]
13. **Pairing.** Pairing with a set of one workspace grants that one with the device's rights, as
    before. With several, the console asks which workspaces (ids, comma separated), or
    `--grant-workspaces <id,…>` answers it; a console that cannot ask (standard input is not a
    terminal) and no flag grants none, and the pairing line says so. Only ids of the set are
    accepted. [GEN]
14. **Changing grants.** `--grant-workspace <fingerprint> <folder> <rights>` adds or replaces a
    grant (`view` always included), `--revoke-workspace <fingerprint> <folder>` removes it, and
    `--devices` shows each device's grants. A running listener applies a change within a second:
    a session whose grant was removed ends with `workspace-grant-removed`, one whose rights
    narrowed ends with `rights-reduced`, one whose rights widened is told by `device.rights`
    (SPEC-0324 behaviour 8). [SPEC-0324 behaviour 8]

### Audit and limits
15. The audit lines of a set name the workspace (`workspace`: its id) for every request of a
    device, the session's start and end, and a refused hello with its reason. Refusals never log
    a token. [SPEC-0324 behaviour 10]
16. At most 16 workspaces per process; the limits per session and per address (ADR-0025 §8) apply
    per listener as before.

### `--stdio` and `--wss` with several folders (v2)
17. **`--stdio`** with several folders: the connection is the process owner's (the SSH user,
    SPEC-0317); its `session.hello` chooses one workspace of the set as behaviours 4–6 say, with
    every workspace open to it and all rights. A folder outside the set is refused with
    `workspace-not-served`. Without a folder `--stdio` is unchanged: the hello names any folder of
    the user (SPEC-0317 behaviour 4). One connection still carries one session; a second
    workspace needs a second channel. [ADR-0026]
18. **`--wss`** with several folders: the owner credential (SPEC-0325 behaviour 12) opens every
    workspace of the set with the rights of `--wss-rights`. An anonymous link (SPEC-0325
    behaviour 13) belongs to the project room of one workspace and opens only that one: a hello
    without a workspace opens it, a hello for any other is refused with `workspace-not-served` in
    the words of behaviour 6, and `workspace.list` of such a session lists only it. The checks of
    behaviour 3 apply before anything listens. [SPEC-0325, GEN]

### Changing the set while the process runs (v2)
19. **Control socket.** A process with `--pair` or `--wss` opens a control socket
    `serve-<port>.sock` (the port it listens on) in its run folder (`--run-dir`, SPEC-0317): the
    folder is the owner's only (0700, refused otherwise), the socket 0600, and a connection whose
    peer is another user id is closed without an answer and audited as `control_refused`. Only
    the commands of behaviours 20, 21 and 23a are understood, one JSON line each, answered by one JSON
    line; nothing of the session protocol is reachable through it. A host without Unix domain
    sockets has no control socket, and the commands say that the set changes by a restart there.
    `--stdio` opens none: its one connection has already chosen its workspace. [ADR-0025 §4,
    SPEC-0317 detail 6]
20. **Adding.** `ferris-idea serve --add-workspace <folder> [--listen <addr>:<port>]` adds the
    folder to the running process: the one control socket in the run folder, or the one of the
    port named by `--listen` when there are several (without it the command lists the ports and
    stops). The folder is checked as behaviour 3 says against the current set (missing, not a
    folder, already served, nested in either direction, a 17th); its id is chosen as behaviour 2
    says among the ids in use, and ids already in use never change. The command prints the id.
    The new workspace gets its own backend, host families and room (behaviour 1).
21. **Removing.** `ferris-idea serve --remove-workspace <id or folder> [--listen …]` removes a
    workspace: each of its sessions ends with the reason `workspace-removed`, and its terminals,
    runs and forwards end with them (SPEC-0318). The last workspace of a set is not removed
    (`a set keeps one workspace`). The grants of devices stay in the key store, keyed by the
    folder: adding the folder again opens it to them again.
22. **Grants after a change.** A change applies the rule of behaviours 11 and 12 to every live
    session within a second: a device with a grant for an added folder may open it at once; a
    device without a grant list loses its workspace when a set of one grows to two (its sessions
    end with `workspace-grant-removed`, fail closed) and opens the remaining one again when the
    set shrinks back to one. Sessions in other workspaces go on untouched. [AGENTS.md rule 12]
23. **Who may change the set.** Only the user who runs the process, through the control socket.
    No session — of a device, a browser owner, a guest or the `--stdio` owner — can add or
    remove a workspace, and no MCP tool does it: the change widens what a network listener
    serves, so it stays a step of the user at the console (AGENTS.md rule 12). [ADR-0025 §4]
23a. **(v2.1) Published ports.** The third command of the socket, `{"previews": true}`, changes nothing. It
    answers `on` (whether the server has previews, SPEC-0387 behaviour 41) and every published port with
    its project, host, visibility and publisher's name; no ticket and no person's id. The asking side
    checks that the process behind the socket belongs to the same user. [ADR-0008, rule 12]

### Events per workspace (v2)
24. Every workspace keeps its own event stream (ADR-0026 §4): documents, files, notices,
    terminals and runs of one workspace reach only its sessions, and a resumed session replays
    only its own workspace's events. A change of the set sends `workspace.changed` (no parameters;
    the session calls `workspace.list`) to the sessions whose `workspace.list` it changes: the
    owner's, the browser owner's, and devices' sessions with a grant for the added or removed
    folder. Guests never get it, and no session learns of a workspace it may not open. [GEN]
25. **Audit.** Adding and removing are written to the audit log with the workspace's id, the
    outcome (`added`, `removed`, or `refused` with the reason) and the peer `local:<user>`; a
    session ended by a removal is written with `workspace-removed`. [SPEC-0324 behaviour 10]

## Acceptance criteria
- **AK-1** Given a set with workspaces A and B and a session in B, when it asks for a file of A by
  absolute path, by `../A/…`, through a link in B that points into A, and for a document id open in
  A, then each is refused (`invalid` or `not_found`) and no answer names A. (behaviour 9)
- **AK-2** Given a set of two, when hellos name a workspace by id, by path, by neither, by an
  unknown id, by a folder of the disk outside the set, by a workspace without grant, and by an id
  and a path that disagree, then they open or are refused as behaviours 4–6 say; the two
  `workspace-not-served` refusals have the same words; the answer carries `workspace`. A hello
  without either opens the only workspace the device may open, and is refused as ambiguous when
  it may open two. (behaviours 4–7)
- **AK-3** Given a session in A, when it is resumed, then it is resumed in A; when B is asked for
  it, then it is unknown. (behaviour 7)
- **AK-4** Given a device with a grant for B only, when it calls `workspace.list`, then only B is
  listed, as `current`; when it opens B, then its rights are those in both its device rights and
  the grant. (behaviours 8, 11)
- **AK-5** Given devices without a grant list, when the set has one workspace, then they open it
  with their device rights; when it has two, then they are refused with the hint
  `--grant-workspace`. (behaviour 12)
- **AK-6** Given a live session in B, when its grant is removed, narrowed and widened, then it ends
  with `workspace-grant-removed`, ends with `rights-reduced`, and is told `device.rights`, each
  within a second and in the audit with the workspace. (behaviours 14, 15)
- **AK-7** Given folder lists with a missing folder, a file, a duplicate, a nested folder and 17
  folders, when the set is built, then it is refused naming the folder; ids of two folders with
  the same base name are `x` and `x-2`. (behaviours 2, 3, 16)
- **AK-8** Given `ferris-idea serve --pair A B`, when a paired device opens A and B on the one
  port, then both work; `--grant-workspace`, `--revoke-workspace` and `--devices` change and show
  the grants. (behaviours 1, 13, 14)

- **AK-9** Given `serve --stdio` with folders A and B, when hellos name A, B by id or path, a
  folder outside the set, and neither, then A and B open with all rights, the outside folder is
  refused with `workspace-not-served`, and neither is refused with `workspace-ambiguous`; without
  folders a hello for any folder opens it as before. (behaviour 17)
- **AK-10** Given `serve --wss` with A and B, when the owner credential opens A and B, then both
  open with the `--wss-rights` rights; when a guest of A's anonymous link says hello without a
  workspace, for A, and for B, then it opens A, opens A, and is refused with the words of
  `workspace-not-served`; its `workspace.list` lists A only, and it is not told
  `workspace.changed` when B is removed while the owner's session is. (behaviours 18, 24)
- **AK-11** Given a running set of A with a device session in A, a device with a grant for B and
  one without a grant list, when B is added, then the answer names B's id, the granted device
  opens B without a restart, the session of the device without a list ends with
  `workspace-grant-removed` within a second, the granted device's session in A goes on and is told
  `workspace.changed`; adding a missing folder, a file, A again, a folder
  inside A, a folder that holds A and a 17th is refused naming the folder. (behaviours 20, 22, 24)
- **AK-12** Given a set of A and B with sessions in both, when B is removed, then B's sessions end
  with `workspace-removed`, A's go on and are told `workspace.changed`, and the audit names B;
  removing A then is refused as the last workspace; adding B again opens it to the device whose
  grant was kept. (behaviours 21, 22, 25)
- **AK-13** Given a control socket, then its folder is 0700 and it is 0600, a peer of another user
  id is refused, a line that is not a known command is answered with an error and changes
  nothing; with two sockets in the run folder the command without `--listen` names both ports and
  changes nothing; no session method adds or removes a workspace. (behaviours 19, 20, 23) (v2.1) A
  listener without previews answers `on: false` and none. (behaviour 23a)

## Out of scope
- Changing the set of a `--stdio` process while it runs (behaviour 19).
- Several workspaces in the window process (the in-process path of M10.3) and MCP over HTTP, which
  already routes several projects of its own.
- Tasks across workspaces (M13.2): an agent that needs two workspaces opens two sessions with two
  grants.

## Known deviations from the reference
None: the reference has no headless backend that serves devices.
