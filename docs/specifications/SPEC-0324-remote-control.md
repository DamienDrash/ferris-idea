# SPEC-0324: Remote control of the local machine (first slice of M16)

- **Version:** 14 · **Date:** 2026-12-29 (v14: how long a device's agent goes on, on a host and in a
  window, behaviour 9b); 2026-12-22 (v13: tools that can rewrite Git history serve a device
  for everything else where the host refuses the rewriting itself, behaviour 9a, AK-31);
  2026-12-22 (v12: security fix — a device's agents are its own over
  every call and connection, known by the device's key; every device may stop an agent; behaviours
  9b, 9e, AK-29, AK-30; before v12 the record of who started an agent ended with each call, so every
  device with `agents` read, and with `run` steered, every agent); 2026-12-22 (v11: what a phone needs to conduct agents — `agent.changes`,
  `agent.answer` bound to the request as shown, and orders that run at most once; behaviours 9c, 9d,
  AK-26 to AK-28; before v11 no device could answer a permission request at all); 2026-12-16 (v10: the device right `ui`, asked for on its own —
  a device operates the window that serves its project through the UI driver, and every effect of
  an action still needs its own right; behaviours 8, 8b, 9a, AK-24, AK-25; before v10 no device
  had `ui`); 2026-12-16 (v9: a device's agent tasks — the agents it starts outlive
  the call, are its own, and their end is a notice; a run with failing tests names how many;
  behaviours 9b, 13, AK-22, AK-23; before v9 an agent a device started ended with the call that
  started it, and every device called as the same client); 2026-12-16 (v8: security fix — a device reaches the host's MCP tools
  only within its own grants, deny by default, and the audit line names the capability;
  behaviours 8, 9, 9a, 10, AK-20, AK-21; before v8 `agents` alone let a device run every tool with
  the host project's agent rights, edits and runs included); 2026-12-15 (v7: the relay attachment's status and `device key`,
  behaviour 7i, AK-19); 2026-12-14 (v6: `serve --relay`/`--relay-key` on the command line,
  its start line and refusals, behaviour 7g, AK-18); 2026-12-14 (v5: the optional self-hosted relay, behaviours 7a–7h,
  SEC-12, AK-13 to AK-17, ADR-0040); 2026-12-04 (v4: behaviour 2, one listener serves several projects with grants per workspace, SPEC-0364); 2026-11-12 (v3: a run's notice exists before the run is reported finished, behaviour 13, found by the server CI; v2: the end of a session is in the audit before the connection closes, behaviour 8, found by the server CI)
- **Sources:** [`REMOTE_AND_MOBILE.md`](../architecture/REMOTE_AND_MOBILE.md) section M16 and the
  Project Owner's order of 2026-11-09 to implement M16 and decide open points (`GEN`),
  [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md) §2, §4, §5, §7,
  [`ADR-0026`](../adr/0026-session-protocol-window-and-serve.md), SPEC-0317, SPEC-0318,
  SPEC-0321, SPEC-0323 (`GEN`). QR symbols: ISO/IEC 18004 (`STD`). Crate for the QR encoder:
  `qrcode` (MIT or Apache-2.0, `OSS`, chosen here as ADR-0025 §10 requires). No observation of the
  reference is needed: remote control of a running IDE from another device is Ferris IDEA's own scope.
- **Feature matrix rows:** M16 (no reference counterpart)
- **Reuses, does not replace:** the pairing, key store, channel and listener of `crates/pairing`
  (SPEC-0321 behaviours 13–23); the rights and audit of `Backend` (SPEC-0317, SPEC-0318).

## Purpose

A project on this machine, served by `ferris-idea serve --pair <folder>`, can be used from another
paired device without exposing it to the network: the device can read and edit the unsaved
buffers of the session, run, debug, use terminals and tests, use Git, drive agent tools and receive
notifications, within rights set per device, with a log and revocation that act at once.

This slice is headless: the accepting side is `ferris-idea serve`; the device side is the window
(`paired://`, SPEC-0321) or the command line `ferris-idea device`. The desktop window accepting
devices for its own local project, its "Pair a device" UI, the relay and mobile clients are not
part of it (see "Out of scope").

## Behaviour

### Listening and pairing

1. Nothing listens without `--pair`. `--pair` binds `127.0.0.1:47100` by default; a non-loopback
   `--listen` address is refused unless `--allow-network` is also given, and the start line says
   the listener is reachable from the network (SPEC-0321 behaviour 13, unchanged). [ADR-0025 §5]
2. **A device is bound to one project.** A session of a paired device needs a backend with a fixed
   folder. `ferris-idea serve --pair` without `<folder>` is refused before anything listens, and
   `session.hello` from a device on a backend without a fixed folder answers `denied`. A device
   can name no other folder. Serving several projects means several listeners (one port each).
   **v4:** one listener serves several folders as a workspace set, and a device opens only the
   workspaces it was granted (SPEC-0364 behaviours 1, 11–14).
   [ADR-0025 §4; deviation from SPEC-0321 behaviour 13, where the folder was optional, because
   a device would otherwise read any folder of the user.]
3. `--qr` opens the pairing window with a 256-bit secret instead of the short code, and shows a QR
   code plus a link `ferris-idea-pair://v1/<address>?k=<host key hex>&s=<secret>` that carries the
   address, the host's static public key and the secret. The device derives the pairing key from
   the secret exactly as from a short code (label `idecraft-pair-v2`), and **checks that the
   responder's static key equals `k`** before it shows any digits. `ferris-idea device pair <link>`
   takes the link. The link is written only to the console of `serve`, like the code. The window
   field and `remote_pair_start` take a short code only; a link there is future window work. [ADR-0025 §2]
4. Digits are confirmed on both sides as in SPEC-0321 behaviour 17. No MCP tool confirms digits,
   widens a right or switches remote access on; these are user actions. The confirmation prompt
   on a command line (`serve --pair` and `ferris-idea device pair`) reads a terminal only: with
   standard input not a terminal the pairing is declined and says so. [ADR-0025 §2, §4]

### Connection paths

5. **Local network:** `paired://<host>:<port>` against a listener with `--allow-network`, as in
   SPEC-0321. mDNS or any other discovery is not used. [ADR-0025 §5]
6. **SSH tunnel:** the host string `paired://<alias>[:<port>]@ssh` connects through the system
   `ssh` with `ssh -W 127.0.0.1:<port> <alias>`, built by `SshCommand` with all its rules (strict
   host keys, post-quantum key exchange). No local port is opened. The listener on the far side
   stays on its loopback address. The Noise channel runs end to end through the SSH pipe, with the
   same pins, so an SSH server sees only ciphertext. [ADR-0025 §1b, §7]
7. The channel carries over any byte pipe. Pins are stored per path string. Adding a path to a
   host already pinned (`ferris-idea device add-path` / MCP `remote_pair_add_path`) copies the pin; the
   next handshake proves the key, so no new digits are needed. [GEN]

### Relay (v5, optional, ADR-0040)

7a. **Off by default, self-hosted.** A relay is the program `ferris-idea-relay`, run by the user on
    a machine both sides can reach. Ferris IDEA ships no relay address and uses none until the user
    names one; the project runs no relay. The local network (behaviour 5) and SSH (behaviour 6)
    stay the standard paths. [ADR-0040 §1]
7b. **Starting the relay:** `ferris-idea-relay [--listen <addr>:<port>] [--allow-network]
    [--state <folder>]` binds `127.0.0.1:47200` by default; a non-loopback address needs
    `--allow-network`, as for `serve --pair`. Its static key lives in the key file of ADR-0025 §3a
    in the state folder (default `~/.local/state/ferris-idea-relay`, 0700; file 0600; a wider mode
    refuses the start with status 78, SEC-16). The start line names the address and the relay's
    public key as 64 hex digits, which the user gives to both endpoints. `ferris-idea-relay key`
    prints the key and ends. [ADR-0040 §2, ADR-0025 §3a, §5]
7c. **Allow list:** the file `allow` in the state folder (0600, regular file, owned by the user)
    holds one endpoint key per line as 64 hex digits, optionally followed by a space and a note;
    `#` starts a comment. Only listed keys complete a handshake with the relay. The list is read on
    every handshake and once a second; a key taken off it loses its waiting and joined connections
    within a second. A missing list admits nobody. [ADR-0040 §2]
7d. **The hop:** each endpoint connects to the relay over TCP and runs the hybrid `XKpsk3` handshake
    (ML-KEM-1024) with the prologue roles `endpoint>relay`, pinning the relay's key and proving its
    own static key; the name in message 3 is `host` or `device`, never a device or project name.
    A wrong relay key fails the handshake and is reported as a changed relay key. The hop is a
    channel as in SPEC-0321 behaviour 16 (heartbeat 15 s, closed after 45 s of silence). Control
    lines inside the hop: the host sends `wait`; a device sends `to <host key hex>`. The relay
    answers `go` when it joins a device with a waiting hop of that host, `none` when the host has
    no waiting hop (then it closes the device's hop), `busy` at a limit. After `go` the relay copies
    bytes between the two hops and nothing else. [ADR-0040 §2, §3]
7e. **End to end:** inside the joined hops host and device run the handshake and channel of SPEC-0321
    exactly as over TCP (pairing with `XXpsk3` while the host's pairing window is open, `XKpsk3`
    with the pins later). The relay holds no session key and never sees content; an altered,
    dropped or reordered inner message closes the session. [ADR-0040 §4, ADR-0025 §7, §8]
7f. **Path string** of a device: `paired://<relay-host>:<port>@relay?k=<relay key hex>&h=<host key
    hex>`. The pin stored for it must equal `h`; a path whose `h` differs from its pin is refused.
    Pairing through a relay needs the device's key on the relay's allow list and the host's key `h`
    (from the QR link or the host's start line); `device add-path` (behaviour 7) adds a relay path to
    a host already paired. The device's public key, for the operator's allow list, is shown by the
    device's command line and window settings (follow-up of the device side). [ADR-0040 §3, §7]
7g. **Host side:** `serve --pair <folder> --relay <relay-host>:<port> --relay-key <hex>` keeps two
    waiting hops at the relay and opens a new one for each that is joined; after a failure it waits
    1 s, doubling to 5 minutes. The loopback listener keeps running; nothing new listens and
    `--allow-network` is not implied. Joined sessions use the same pairing window, pins, rights,
    audit and revocation as any other connection, and count as one source for the rate limit of
    ADR-0025 §8. In `crates/pairing` this is `Running::attach_relay`. (v6) The start line names the
    relay's address and its key's fingerprint, never the key itself. Refused with status 2 before
    anything listens: `--relay` without `--relay-key` or the reverse, either without `--pair`, a key
    that is not 64 hex digits, an address without `<host>:<port>`. Without both options nothing
    changes; Ferris IDEA has no default relay. [ADR-0040 §7]
7h. **Limits of the relay:** its handshakes follow ADR-0025 §8 (10 s; 10 attempts per address and
    minute; back-off 1 s doubling to 5 minutes); at most 4 waiting hops per host key and 16 joined
    sessions per key. **What a relay learns:** the network addresses of both endpoints, their
    static public keys and so which device talks to which host, when and for how long, and the
    sizes and timing of the inner messages (no padding). It never learns content, file or project
    names, rights, the pairing code or any session key, and it cannot impersonate an endpoint.
    There is no discovery: the relay lists nothing to anyone. [ADR-0040 §5, §6, §8]
7i. **(v7) Status and the device's key.** A `serve --pair` attached to a relay keeps the file
    `relay-status.json` in its key store folder (owner-only, mode 0600, replaced atomically): the
    relay's address, its key's fingerprint, the number of waiting hops, the number of sessions joined
    since the start, the last failure as text or none, and the time of writing. It is rewritten on
    every change and at least every 5 s, and removed when the listener ends. It never holds a key, a
    pairing code or the name of a device. Agents read it through `remote_access_status` (SEC-9); a
    file not rewritten for 15 s is reported as stale (the process ended without removing it).
    `ferris-idea device key` prints the device's public key as 64 hex digits and its fingerprint, for
    the relay operator's allow list; the key pair is created on first use and the private key never
    leaves the key store. [ADR-0040 §7]

### Rights, log, revocation

8. Rights per device are the ADR-0025 §4 grants (`view`, `edit`, `run`, `debug`, `vcs-write`, `push`,
   `ports`, `agents`, since v10 `ui`); `view` is always among them. `serve --rights <fingerprint> <list>` replaces
   them at once. **A narrowing ends the device's sessions within a second** (terminals, runs and
   debug sessions end with them; the device reconnects with its new rights), so no open stream keeps a
   right that was taken. A widening applies to the running sessions and they receive
   `device.rights`. [ADR-0025 §4]
   **(v2)** The end and its reason (`rights-reduced`, `revoked`, …) are written to the audit before
   the session's connection is closed, so whoever sees the session end finds the reason recorded;
   before v2 the record followed the close and could be missing for a moment. [ADR-0025 §4, GEN]
8b. **(v10) `ui`: operating the window, asked for on its own.** The project owner's decision of 2026-12-16:
   „Ui soll enthalten sein jedoch gerne mit separaten Rechte abfragen" (`ui` is included, but
   asked for as a separate right). `ui` lets a device operate the desktop window that serves its
   project through the UI driver (ADR-0027, SPEC-0319). It is **asked for separately and implies
   nothing else**:
   - **Where.** The session family `ui` (`ui.snapshot`, `ui.find`, `ui.act`, `ui.expect`; the
     other methods of SPEC-0319 behaviour 31 stay unbound) is bound only by a backend in the
     process that owns the window — the window's own `local://` backend that accepts devices
     (SPEC-0376) — and needs `ui`. Every other backend (`serve`, a host) binds none of it and
     answers `ui.*` with `denied` (SPEC-0319 behaviour 31, ADR-0025 T5). Only a paired device
     uses the family; the window's own session is refused.
   - **The same gate as `mcp.call`.** Each request is checked like behaviour 9a against the
     driver tool's contract, whose right `ui` maps to the grant `ui`. The contract's change `ide`
     of `ui_act` is not checked there: it stands for the effects of the action, checked per action.
   - **Every effect needs its own right.** In the window each action's effects (SPEC-0319
     behaviour 36: `write`, `run`, `debug`, `vcs-write`, `remote`, `ports`, …) are checked against
     the device's own grants mapped back as in 9a (`edit` → `write`, `run` → `run` and
     `terminal-read`, `push` → `remote`, the others by name; `view` gives none). Those are the
     call's only rights: the host's agent grant file adds nothing, and nothing is asked in the
     window, so no click there widens what a device may do. `ssh`, `http`, `trust`, `quit`,
     `settings` and every other right without a device grant are never given. A missing right
     answers `not_granted` naming it, and the action does not reach the window.
   - **Never by default.** `ui` is never ticked at pairing, and widening a device to `ui` is a
     widening like any other: in the window's device list or with `--rights` on the host,
     confirmed there (SPEC-0376). The user's switch "Allow agents and scripts to operate the
     window" (SPEC-0319 behaviour 32) applies too: while it is off a device's `ui.*` answers
     `unavailable`.
   - **Recorded.** Every `ui.*` request of a device is in the audit log (behaviour 10), and each
     action and assertion in the UI driver's log under the device's client name.
   [ADR-0025 §4, ADR-0027; GEN]
9. `agents` lets a device use the host project's MCP tools (`mcp.*`, `capabilities.*`) within the
   host project's agent rights (SPEC-0053, unchanged) **and within the device's own grants**
   (behaviour 9a); it never widens an agent's rights or the device's. [ADR-0025 §4]
9a. **(v8) A tool needs the device grants of its contract.** Before `mcp.call` or
   `capabilities.call` of a device runs anything, the host looks up the capability of the tool
   name or capability id in the registry (SPEC-0361) and maps what it declares to device grants:
   the rights `write` → `edit`, `run` and `terminal-read` → `run`, `debug` → `debug`, `vcs-write`
   → `vcs-write`, `remote` → `push`, `ports` → `ports`, `agents` → `agents`; the changes `files`
   and `ide` → `edit`, `processes` → `run`, `repository` → `vcs-write`, `remote` → `push`.
   `trusted-project` needs no grant (the tool checks the project's trust itself); (v10) `ui` →
   `ui` (behaviour 8b). Deny by default:
   any other right or change (`ssh`, `settings`, `vault`, `database-permission`, `http`,
   `trust`, `quit`, `user-confirmation`, `ticket-write`, `recent-projects`; changes of
   `settings`, `database`, `network`) and a tool whose contract the host does not know are refused
   for every device, whatever it was granted. A missing grant answers `not_granted` naming it,
   and nothing runs. The backend's own user (an SSH session, `serve --stdio`) is not limited by
   this. [ADR-0025 §4: deny by default; SEC-4]
   **v13:** The right `vcs-history` (SPEC-0053 v16) is granted to no device. A tool that names it
   beside other rights is refused to every device, except where the host runs the call so that
   whatever asks for `vcs-history` is refused at that point, also when the person gave agents this
   right. The window's process does so; `serve` on another machine does not, and refuses the tool
   as a whole. [rule 12]
9b. **(v9) A device's agent tasks.** A device's tool calls go to the host's MCP server as the MCP
   client named by the device (`device:<fingerprint>:<name>`), so an agent it starts
   (`agent_host_start`, SPEC-0357) has that device as its conductor: only that device prompts,
   reads, answers or waits for it (stopping it: behaviour 9e), and the agent log names the device as SPEC-0349
   behaviour 1 writes a client name (`mcp:device-<fingerprint>-<name>`; the 16-character
   fingerprint comes first, so two devices never share an identity). The backend's own
   user calls as before, and steers every agent. **(v12)** The agent host keeps who started an agent,
   under the fingerprint of the device's key: the same device has its agents again in the next call,
   after a reconnect and under another name; another device, and a client that only calls itself
   like the device, does not. The record ends with the host's process, and a revocation takes the
   device's agents from it at once: they run on, but no device has them (SPEC-0349 behaviours 6a to
   6d). The host keeps each project's agent host beyond the call,
   so an agent outlives the call that started it (an agent host stops its agents with its last
   holder, and each call's MCP server ends with the call). **(v14)** `ferris-idea serve` keeps it
   until the program ends, and ends its agents then (SPEC-0393 behaviour 14). A window that serves
   devices (SPEC-0376) keeps it until the project's window closes: the agents of its devices end with
   that window like all others there (SPEC-0393 AK-2). [ADR-0025 §4; GEN]
   What the person started in the window, every device with `agents` still reads and steers
   (SPEC-0349 behaviour 6). The right `ui` is not narrowed by this: such a device operates the
   person's window and sees what it shows.
9c. **(v11) A device sees an agent's changes and answers its permission requests.** Two methods of
   the family `agent`, for paired devices only (the window's own session is refused), each needing
   `agents`, checked on the host, run as the device's MCP client (behaviour 9b) and within the host
   project's agent rights:
   - `agent.changes {id, turn?}` answers what a turn changed with its diff, as `agent_host_changes`
     does. The host builds the call itself without `undo`, so it changes nothing and needs no
     `edit`.
   - `agent.answer {id, request, seen, approve}` answers a waiting permission request. `seen` is
     the mark of the request as it was shown: `agent_host_read` gives every waiting request a
     `seen` (SHA-256 over the agent's id and everything the request holds, unmasked, with the time
     it was asked). If the request that waits now has another mark, nothing is answered and the
     device is told to look again; so a request of a host started again under the same number is
     never approved by an old look.
   - **Approving** also needs `edit` and `run`, whatever kind the agent says the request is: the kind
     is the agent's own word, and with these two grants the device may already change files and run
     any command (`term.open`), so its approval gives the agent nothing the device could not do
     itself. **Refusing** needs `agents` only. The host picks the option: `allow_once` for
     approving, never `allow_always`; `reject_once`, else cancelling, for refusing.
   - A request the host does not hold in full (`complete: false`: a cut text, as many edits as are
     kept at most, a command to run without its text) can be refused from a device, not approved.
   - A session on the person's Claude plan stays the window's (SPEC-0368 behaviour 36).
   The device's person decides here instead of the window's (deviation from SPEC-0349 behaviour 7,
   which asks in the window what an MCP client sends): the host's owner gave this device `agents`,
   `edit` and `run`. `agent_host_respond` stays refused for every device. The agent's transcript
   and the audit log name the device. [ADR-0025 §4; SEC-4; GEN]
9d. **(v11) An order runs at most once.** `mcp.call` and `agent.answer` of a device take `once`, a key
   the device chooses (1 to 64 characters). The first request with a key runs; a later one with the
   same key by the same device runs nothing and gets the first one's outcome, or `conflict` while
   that is still running. `agent.order {once}` (right `agents`) tells the outcome of a key: `running`,
   `done`, `refused` with the reason, or `never_arrived` — and a key that never arrived is burned by
   the question: a request with it that arrives late is refused. The host keeps the last 256 keys of
   its process per project. [GEN]
9e. **(v12) Stopping is not bound to who started it.** Every device that may call `agent_host_stop`
   (`agents` and `run`, behaviour 9a) stops every hosted agent, whoever started it: ending an agent
   gives nothing and must not wait for the one device that is not at hand. For an agent it may not
   read, the answer holds the id, the state and whether it ended. The agent log names the device.
   [SEC-4; GEN]
10. **Every request of a device is logged** in `remote/audit.jsonl` (time, `device:<fingerprint>:
    <name>`, method, target, outcome; never content), including refused ones and handlers that
    run later. **(v8)** A line of `mcp.call` or `capabilities.call` also names the capability
    (`capability: <id>`), whether it ran or was refused. `session.ping`, `session.ack` and `$/cancel` are not logged, and `doc.edit` is
    logged at most once per 10 s per session and document. `serve --device-log` (all) and `serve --device-log-of <fingerprint>`
    and the MCP tool `device_log` show the newest lines. [ADR-0025 §4, §8]
11. `serve --access-off` closes remote access: a running listener stops accepting, closes every
    session of a device within a second and ends. Starting `--pair` again switches it on. Revocation
    stays as in SPEC-0321 behaviour 19. [ADR-0025 §4, §5]

### What a device can reach

12. Reachable with the rights above, through the session protocol of ADR-0026 and the families of
    SPEC-0318: the project (`fs.*`), buffers including unsaved edits of other sessions on this
    backend (`doc.*`), run and test (`run.*`), debug (`dap.*`), terminals (`term.*`), Git (`git.*`),
    agent tools (`mcp.*`), rooms (`room.*`). [ADR-0026 §6]
13. New methods: `device.whoami` (right `view`) answers the device name, fingerprint and rights;
    `notice.list {since?}` (right `view`) answers the newest notices with increasing `seq`. The
    host keeps a ring of 200. A notice is `{seq, time, kind, title, detail?}`, posted when a run
    ends, when `git.push` ends and when a device is paired or revoked, and it is pushed to every
    session as `notice.posted`. [GEN]
    **(v3)** A run's notice is posted before the run's `finished` event is sent, so a window that
    lists the notices on that event finds it; before v3 the event came first and the list could
    still be empty. [GEN]
    **(v9)** A run with a test report and failing tests posts `<name>: <n> of <total> tests
    failed` (failures and errors counted). After a device started an agent, the host waits for it
    as that device and posts `Agent <name> finished`, `Agent <name> failed`, or `Agent <name>
    ended` when it can no longer be waited for (stopped, its host gone); kind `agent`. [GEN]
14. The session capability list gains `notice` and `device`. Older clients ignore the additions. [ADR-0026 §6]

### Command line and MCP (ADR-0008)

15. `ferris-idea device pair <address> [--code <code>] | <link>`, `device hosts`, `device forget <address>`,
    `device add-path <address> <new path>` and `device call <address> <folder> <method> [<json>]`.
    `ferris-idea-serve` has the same commands. `device call` prints the result as JSON and exits non-zero
    with the error. [GEN]
16. MCP tools on the accepting machine, each logged and needing the user-granted `ssh` right:
    `device_list` (never a key), `device_log {fingerprint?, limit?}`, `device_restrict {fingerprint, rights}`
    (only a subset of the current rights, otherwise refused), `device_revoke {fingerprint}`,
    `remote_access_status`, `remote_access_off`; on the device side `remote_pair_add_path {address,
    path}`. There is deliberately no tool that opens the network, confirms digits or widens rights.
    [ADR-0008, ADR-0025 §2, §4]

## Security (ADR-0025 §9)

| Id | Covered by |
|---|---|
| SEC-1, SEC-3–SEC-11, SEC-13–SEC-16 | SPEC-0321, unchanged channel and listener; AK-2 to AK-7 below add device-specific cases |
| SEC-12 | (v5) AK-14: a recording relay never sees a marker sent through it; an altered byte ends the session |
| SEC-1, SEC-5, SEC-9, SEC-16 for the relay | (v5) AK-15, AK-16: a key off the allow list, a wrong relay key, plain text and a stalled hop are refused; the relay's key file follows ADR-0025 §3a |
| SEC-4 for the host's MCP tools | (v8) AK-20, AK-21: a device's tool call needs the grants of the tool's contract; unknown contracts and rights no device holds are refused |
| SEC-4 for the window's UI driver | (v10) AK-24, AK-25: `ui` alone reaches no effect; each action's effect needs the device's own right; only the window's process binds the family |

## Acceptance criteria

- **AK-1** Pair, open, edit, save and resume work over the listener bound to a non-loopback
  interface address of this machine, on `--allow-network`; refused without it.
- **AK-2** A device on a backend without a fixed folder gets `denied` at hello; `serve --pair` without
  a folder refuses to start before anything listens.
- **AK-3** A QR link pairs and digits match; a wrong `k` is refused before digits are shown and
  nothing is stored.
- **AK-4** The channel works over a child-process pipe; `ssh -W` is built by `SshCommand` for a
  `@ssh` host (argument test), and a session over a real OpenSSH server (`sshd`) pairs, opens a
  file and is resumed (ignored test, run with a local `sshd`).
- **AK-5** `serve --rights`: a widening applies to a live session without reconnecting and the session is
  told; a narrowing ends the live session within a second and the next session has the new rights.
- **AK-6** Every request of a device is in the log with its device, including a refused one and a
  handler run later; a `doc.edit` burst is coalesced; no file content is in the log.
- **AK-7** `--access-off` closes the sessions within a second, ends the listener and a later connection
  is refused.
- **AK-8** `device.whoami` and `notice.list` answer; a run ending posts a notice and `notice.posted`.
- **AK-9** `device_list`, `device_restrict`, `device_revoke`, `device_log`, `remote_access_status`,
  `remote_access_off` and `remote_pair_add_path` work on the store; `device_restrict` refuses a
  widening; no tool can confirm digits, widen rights or open the network.
- **AK-10** Off-screen window checks are not part of this slice. Window evidence is required before
  M16 can be ticked: the window device side on a real network, the "Pair a device" UI when it exists.

- **AK-11 (v2)** A narrowing ends the session and `rights-reduced` is in the audit as soon as the window
  sees the end (`crates/pairing/tests/it/paths.rs::ak5_widening_applies_live_and_narrowing_ends_the_session`,
  20 runs without a failure).

- **AK-12 (v3)** After `run.event` `finished`, `notice.list` holds the run's notice
  (`crates/host/tests/it/host.rs::runs_stream_their_output_report_tests_stop_and_survive_a_break`, 20 runs).

- **AK-13 (v5)** A host attached to a relay and a device both on its allow list pair through the
  relay (digits match on both sides), and a later session through the relay opens and edits a file
  of the project; the host's loopback listener keeps working beside it.
- **AK-14 (v5, SEC-12)** A test relay that records every byte it receives and every byte it
  decrypts from the hops never contains a marker the session sends; a relay that flips one bit of
  the inner stream ends the session.
- **AK-15 (v5)** A key not on the allow list, a device that pins a wrong relay key, plain JSON and HTTP
  to the relay, and a hop that sends nothing are refused (the last within the handshake limit);
  taking a key off the list closes its joined session within a second.
- **AK-16 (v5)** A device asking for a host without a waiting hop gets `none`; a fifth waiting hop of
  one host gets `busy`.
- **AK-17 (v5)** The relay binds loopback by default and refuses a non-loopback address without
  `--allow-network`; its start line names its key; a state folder or key file with a wider mode
  refuses the start with status 78.
- **AK-18 (v6)** The `serve` process started with `--pair --relay --relay-key` names the relay and
  its key's fingerprint (not the key) on its start line; a device on the relay's allow list pairs
  with it through the relay (the digits shown by the process match the device's) and opens a
  session that reads a file of the project. A wrong `--relay-key` is reported as a changed relay
  key and no device reaches the host through that relay; the options without `--pair`, one without
  the other, and a key that is not 64 hex digits are refused with status 2.
- **AK-19 (v7)** A `serve` process attached to a relay writes `relay-status.json` with mode 0600,
  two waiting hops, the relay key's fingerprint and not the key; after a pairing through the relay
  the joined count is at least one; with a wrong relay key the last failure names the closed
  connection; after `--access-off` ends the listener the file is gone. `device key` prints the
  public key of the device's key store and its fingerprint.

- **AK-20 (v8)** A device with `view` and `agents` reads through a tool but `create_file` answers
  `not_granted`; with `edit` too it creates; `debug_start` needs `debug`, `edit` and `run`; a tool
  needing `ssh` or changing settings, and one without a contract, are refused with every grant;
  nothing refused reaches the tool; the owner's session is not limited.
  (`device_mcp::a_device_reaches_tools_only_within_its_grants`; behaviour 9a)
- **AK-21 (v8)** `capabilities.call` is checked the same way, and every audit line of a device's
  `mcp.call` and `capabilities.call` names the capability, refused or run.
  (`device_mcp::capability_calls_are_checked_and_the_audit_names_the_capability`; behaviours 9a, 10)
- **AK-22 (v9)** A device's tool calls reach the bridge as the device and the owner's as before;
  after a device starts an agent, `notice.list` holds `Agent <name> finished` once it is done; the
  agent host of a project outlives the call that used it, and a call as a device is in the agent
  log under `mcp:device-<fingerprint>-<name>`.
  (`device_mcp::a_device_calls_as_itself_and_hears_when_its_agent_ends`,
  `serve` `agents_outlive_their_call_and_a_device_calls_as_itself`; behaviours 9b, 13)
- **AK-23 (v9)** A run with 2 failed and 1 erroring of 12 tests posts `unit: 3 of 12 tests
  failed`; without failures or a report the notice stays `finished`/`failed`.
  (`run::tests::a_failing_test_run_names_its_failures`; behaviour 13)

- **AK-24 (v10)** A device with `view` and `ui` opens a menu through the UI driver, but a click
  whose effect is `write` (saving) answers `not_granted` naming `write` and nothing reaches the
  window; with `edit` and `ui` it saves; without `ui` no request reaches the window whatever else
  the device holds; only the driver tools of the family are reachable, and nothing is asked in
  the window. (`ui_driver::v10_a_device_operates_the_window_only_within_its_grants`; behaviour 8b)
- **AK-25 (v10)** A backend outside the window's process answers a device's `ui.act` with
  `denied`; in the window's process a device without `ui` gets `not_granted` (`edit` does not
  stand in for it), one with `view` and `ui` reaches the window with exactly those grants, the
  window's own session is refused, and the calls are in the audit log; a device's grants give
  only their own agent rights, never `ssh`, `http`, `settings`, `trust`, `quit`, `vault` or
  `secret-read`. (`device_mcp::the_ui_family_is_bound_only_in_the_window_and_checked_like_mcp_call`,
  `device_mcp::a_device_grants_give_only_their_own_agent_rights`; behaviour 8b)
- **AK-26 (v11)** `agent.answer`: a device with `view` and `agents` refuses a request but its
  approval answers `not_granted` naming `edit` or `run`; with them it approves; the window's own
  session is refused; `agent.changes` works without `edit` and never passes `undo`.
  (`device_mcp::v11_a_device_answers_only_within_its_grants`; behaviour 9c)
- **AK-27 (v11)** With a real hosted agent: a wrong `seen` answers nothing and the request keeps
  waiting; the right one approves with `allow_once` and the transcript names the device; an
  incomplete request is not approved. (`agent_host::v11_a_device_answers_the_request_it_saw`,
  `agent_host::device::tests`; behaviour 9c)
- **AK-28 (v11)** Two calls with one key run once and answer the same; a key asked for before it
  arrived is refused afterwards; another device's same key is its own.
  (`device_mcp::v11_an_order_runs_at_most_once`; behaviour 9d)
- **AK-31 (v13)** Given a grant file with `vcs-write`, `remote` and `vcs-history` and a device with
  `vcs-write` and `push`, when it calls `git_commit_action`, `git_branch_action`, `git_rebase`,
  `git_pull` or `git_commit` through the window, then reverting, renaming, a merging pull and a
  commit work, and reset, undo, delete, rebase and a foreign amend are refused with no reference
  moved; a host that does not refuse the rewriting itself refuses the tool.

- **AK-29 (v12)** Two devices, every call with an MCP server of its own: the second neither prompts,
  reads, waits for, answers, configures nor queues for the first one's agent, nor sees its changes;
  the overview, the sessions and the inbox tell it that the agent runs and no word of it; the
  request still waits, and the first device answers it after it connected again under another name;
  a client named like the device is refused.
  (`device_window::v12_only_the_device_that_started_an_agent_steers_and_reads_it`,
  `device_window::v12_a_client_named_like_a_device_is_not_the_device`,
  `serve` `v12_an_agent_belongs_to_its_device_and_the_owner_steers_all`; behaviour 9b)
- **AK-30 (v12)** Another device stops the agent and learns id, state and end only; a revoked device
  loses its agents within a second, also without a connection, and no device inherits them.
  (`device_window::v12_every_device_stops_an_agent_and_a_revoked_one_loses_its_agents`, pairing
  `v12_a_revoked_device_loses_its_agents`; behaviours 9b, 9e)

## Out of scope

The desktop window accepting devices for its local project and its pairing UI (needs a
backend inside the window); several projects behind one listener (since v4, SPEC-0364); an agent task list of
its own beyond the agent host's tools through `mcp.*` (v9 behaviour 9b); mobile clients (M17). For the relay: the window's and the device
command line's `@relay` paths are wired in their own crates (the `serve` options are in place since
v6).
