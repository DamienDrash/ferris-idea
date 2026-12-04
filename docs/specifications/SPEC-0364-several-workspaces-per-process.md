# SPEC-0364: Several workspaces per process — one listener, isolated workspaces, rights per workspace

- **Version:** 1 · **Date:** 2026-12-04 (v1: ROADMAP M10.4 and the M16.4 gap "several projects
  behind one listener")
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
  listener now serves several projects, each device only those it was granted (behaviours 11–14).

## Purpose
One `ferris-idea serve` process can serve several projects of the same user at once, so that a
paired phone or a second machine reaches all of them through one listener and one port, and
later an agent host can work across projects (M13.2). Each project stays a sealed workspace: a
session of one can neither read nor change nor learn about another, and a device has rights per
workspace, not per process.

## Behaviour

### The workspace set
1. A **workspace set** is the list of folders one process serves, fixed at its start
   (`ferris-idea serve --pair <folder> <folder>…`). Each folder is one **workspace**: a backend of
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
    per listener as before. The set is fixed while the process runs; adding or removing a folder
    means restarting it.
17. `serve --stdio` (one session per SSH channel) and `serve --wss` keep one folder in this
    version.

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

## Out of scope
- Adding or removing workspaces while the process runs; `--wss` and `--stdio` with several folders.
- Several workspaces in the window process (the in-process path of M10.3) and MCP over HTTP, which
  already routes several projects of its own.
- Tasks across workspaces (M13.2): an agent that needs two workspaces opens two sessions with two
  grants.

## Known deviations from the reference
None: the reference has no headless backend that serves devices.
