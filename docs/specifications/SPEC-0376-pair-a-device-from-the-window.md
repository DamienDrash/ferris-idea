# SPEC-0376: Pairing a device from the desktop window — accepting side for the local project, code or QR, digits and rights, the device list

- **Version:** 1.6 · **Date:** 2026-12-21 (v1.6: the window says when a stop could not free the
  address; behaviour 12a, AK-11); 2026-12-21 (v1.5: once a stop returns, the address refuses
  connections, also while other processes start; behaviour 12a, AK-10); 2026-12-21 (v1.4: the reason a window pairs nothing no longer
  names the setting *Open local projects in process*, which SPEC-0317 v19 removed; every local
  folder opens in process, behaviour 1, ROADMAP M10.3); 2026-12-16 (v1.3: a device's agent tools in the window —
  `mcp.*` and `capabilities.*` of the window's backend run in the window's MCP server as the
  device, within the person's agent rights and the device's grants, through the window's editors,
  hybrid mode included; behaviour 9a, AK-9, ROADMAP M16.4; before v1.3 the window's backend bound
  no agent tools although behaviour 9 named them); 2026-12-16 (v1.2: the right `ui` as its own checkbox in the
  pairing dialog and the device list, the project owner's decision of 2026-12-16 „Ui soll enthalten sein
  jedoch gerne mit separaten Rechte abfragen", SPEC-0324 v10 behaviour 8b; behaviours 7 and 11,
  AK-8; before v1.2 there was no `ui` right); 2026-12-16 (v1.1: behaviours 1 and 3 as built, the coordinator's
  decision (2026-12-16) — the item stays in the menu and the dialog gives the reason; the network
  offers the one address this machine reaches the network from; v1: the window accepts paired
  devices for its local project, ROADMAP M16.1, and gives a device of that project the window's own
  unsaved buffers, M16.4)
- **Sources:** [`REMOTE_AND_MOBILE.md`](../architecture/REMOTE_AND_MOBILE.md) section M16 items 1, 3
  and 4 (`GEN`: "a device is paired once, QR code or short code shown in the window … edit with the
  window's unsaved buffers"); [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md)
  §2, §4, §5, §9; [`ADR-0009`](../adr/0009-look-and-feel.md) (dialogs and lists of the window);
  [`ADR-0008`](../adr/0008-mcp-server.md); SPEC-0321 behaviours 13–23 (pairing and the channel),
  SPEC-0324 (rights, log, revocation, notices; behaviour 9a since v8), SPEC-0317 v14 (a local
  project through a backend in the window's process), SPEC-0319 (test ids of the UI driver). QR
  symbols: ISO/IEC 18004 (`STD`), crate `qrcode` (MIT or Apache-2.0, `OSS`, as SPEC-0324 chose it).
  No observation of the reference: the reference has no pairing of devices with the desktop
  application.
- **Feature matrix rows:** none (ROADMAP M16.1, M16.4; AI-native phase after GO-5 of 2026-11-24).
- **Amends:** SPEC-0324 "Out of scope" ("the desktop window accepting devices for its local
  project and its pairing UI") — this specification covers it; SPEC-0324 stays the contract of
  rights, log, revocation and notices, unchanged.

## Purpose

A project open in the desktop window can be used from a paired device (another computer, later a
phone) without a second program: the person chooses "Pair a device…", the window shows a short
code or a QR code, both sides confirm the same digits, the person ticks the rights, and the device
works on the same project with the same unsaved buffers as the window. Nothing listens before
that, and nothing but `127.0.0.1` unless the person switches the network on for this pairing.

## Behaviour

### Where it is offered
1. **Only for a project the window serves itself.** "Pair a device…" (menu *Tools → Remote Access*,
   and the command palette) is enabled for a local project opened through the backend in the
   window's own process (`local://`, SPEC-0317 v14; since SPEC-0317 v19 every local folder opens
   so). For any other window the dialog opens without *Start Pairing* and says why (**v1.1:** the
   menus are the same for every window, so the item is not disabled; v1 had a disabled item with a
   tooltip): "This window has no project of this computer to pair a device with; open the folder
   with File › Open" (**v1.4:** v1 named the setting *Open local projects in process*, which is
   gone) — or, for a remote project, "This project is served by another machine; pair with that
   machine". [ADR-0025 §4: a device reaches one project]
2. **One project per listener.** The window accepts devices for the project of the window the
   item was chosen in, through that project's backend; a device can name no other folder
   (SPEC-0324 behaviour 2). A second window that wants to accept devices uses its own listener.

### Starting and the address
3. **Nothing listens before the person asks.** The listener starts when the person starts a pairing
   in the dialog, never at start-up and never from an MCP tool. It binds `127.0.0.1` and a free port
   by default; the dialog shows the address. **Reachable from the network** is a separate checkbox,
   off by default; ticking it shows, before anything listens, "Devices on your network can reach
   this listener; only paired devices are let in" and binds the one address this machine reaches the
   network from (**v1.1**: found from the system's route to a documentation address, without sending
   a packet; v1 let the person pick among all non-loopback addresses, and offering one is the
   narrower option), never `0.0.0.0` or `::`; without such an address the dialog says so and nothing
   listens. Wildcard and IPv4-mapped addresses are refused as in SPEC-0321 behaviour 13. [ADR-0025
   §5]
4. **The same identity and device list as `ferris-idea serve`.** The window's accepting side
   uses the key store of `serve --pair` (the keychain entry `serve-key` and `paired-keys.toml` in
   `<user settings>/remote`, SPEC-0321 behaviour 20): one machine identity and one list of paired
   devices, so `serve --devices`, `--rights`, `--revoke`, `--device-log` and the MCP device tools
   (SPEC-0324 behaviour 16) see and change the devices paired in the window and the other way
   round. The log is the same `remote/audit.jsonl`. A port already taken by a running
   `serve --pair` is reported in the dialog ("port 47100 is in use, choose another"), never
   taken over.

### The pairing dialog
5. **Code or QR.** The dialog opens on the short code (SPEC-0321 behaviour 17: 10 characters of
   Crockford Base32, a pairing window of at most 5 minutes, closed by three failed handshakes) in
   large type with the address beneath it and a button *Copy*. *Show QR code* switches to the QR
   symbol of the link `ferris-idea-pair://v1/<address>?k=<host key hex>&s=<secret>` with a 256-bit
   secret (SPEC-0324 behaviour 3), drawn by the window from the symbol's modules (no image file, no
   network); the link itself is never shown as text, copied or logged. The remaining time counts
   down; at its end, or after the third failed handshake, the dialog says so and offers *Start
   again*.
6. **Digits on both sides.** When a device has completed the handshake, the dialog shows the
   device's name, its fingerprint (16 hexadecimal characters) and the six digits of the short
   authentication string (SPEC-0321 behaviour 17), with *They match* and *They don't match*.
   Nothing is stored before *They match*. *They don't match* declines and closes the pairing
   window; the device is told it was declined (SPEC-0321 behaviour 17).
7. **Rights.** After *They match*, the dialog lists the device rights of SPEC-0324 behaviour 8
   (`view`, `edit`, `run`, `debug`, `vcs-write`, `push`, `ports`, `agents`, `ui`) as checkboxes, each with
   one line on what it allows; `view` is ticked and cannot be cleared, the others are cleared
   (SPEC-0321 behaviour 18). `agents` says that the device can then use the project's agent tools
   within its other rights (SPEC-0324 behaviours 9, 9a). *Pair* stores the device with the ticked
   rights durably before the device is told `stored` (SPEC-0321 behaviour 17, v4 order); *Cancel*
   stores nothing and the device is told `not-stored`. **(v1.2)** `ui` is its own checkbox, never
   ticked to start with, and its line says that the device can then operate this window (menus,
   buttons, typing) and that what an action changes needs its own right above (SPEC-0324 v10
   behaviour 8b). [ADR-0025 §4]
8. **One device at a time.** A pairing window pairs one device (SPEC-0321 behaviour 17):
   while digits or rights are shown, a second device's handshake is refused, and a used code
   pairs no second device.

### While devices are connected
9. **The window's own buffers.** A device's session is a session of the window's backend
   (SPEC-0317 v14): `doc.open` of a file open in the window answers the window's unsaved text,
   the device's `doc.edit` appears in the window's editor as an edit of another session of the one
   document store (SPEC-0317 v13, v14), and a save from
   either side saves the one buffer. Runs, terminals, debug sessions, Git and agent tools reach
   the same project with the device's rights (SPEC-0324 behaviour 12).
9a. **(v1.3) Agent tools.** The window's backend binds `mcp.*` and `capabilities.*` (SPEC-0318
    behaviour 29) for its paired devices; the window's own session does not use them (it has the
    window's MCP server) and is refused. A device's call is checked by the host first (SPEC-0324
    behaviours 9, 9a: `agents`, and the grants of the tool's contract), then runs in an MCP server
    of the window for the project, as the device's MCP client (SPEC-0324 v9 behaviour 9b), with the
    person's agent rights of the grant file (SPEC-0053) — never more than either allows. The server
    has the window, so a tool that writes a file open in the window changes its editor's unsaved
    buffer (SPEC-0220), as the window's own agents do. Hybrid mode (SPEC-0340 v6) applies as to
    any MCP client: while it is on, the device's writes are held for the person's review in the
    window, and the device cannot change the switch (`hybrid_mode_set` needs `settings`, a right no
    device is granted, and turning it off is asked of the person in the window). The notices of a device's agents are those of SPEC-0324 v9 behaviour 13.
    [ADR-0025 §4, SPEC-0324; GEN]
10. **Visible while active.** While the window accepts devices, its status bar shows a remote
    access item ("Remote access: 1 device connected" or "Remote access: waiting") that opens the
    device list; it is gone when the listener stops.
11. **The device list.** *Tools → Remote Access → Devices…* lists the paired devices (name,
    fingerprint, rights, last seen, connected or not; never a key). Per device: *Edit rights*
    (the checkboxes of behaviour 7, `ui` among them as its own checkbox; a narrowing ends the device's sessions within a second, a
    widening applies at once, SPEC-0324 behaviour 8), *Show log* (the newest lines of
    `remote/audit.jsonl` for that device, SPEC-0324 behaviour 10) and *Revoke* (asks once, then
    revokes as SPEC-0321 behaviour 19: key removed, fingerprint on the revocation list, sessions
    closed within a second). *Turn remote access off* stops the window's listener and
    closes every device session within a second (SPEC-0324 behaviour 11).
12. **Ends with the window.** Closing the project's window, switching the project, or quitting
    stops its listener and closes its device sessions within a second, with `window-closed` as
    the reason in the audit log. Remote access is not started again by reopening the project.
12a. **Nothing listens after a stop.** When a stop returns (closing the window, *Turn remote access
    off*, and the same for `serve --pair`), the address refuses connections and can be bound again.
    A process that is just starting holds a copy of every open socket until its `exec`, also of
    sockets marked close-on-exec, and a closed listener goes on listening through that copy. On
    Linux the stop therefore ends listening on the socket itself, which ends it for every copy. On
    macOS, which refuses that for a listening socket, the stop waits until the address refuses
    connections; if a copy is still there after two seconds, the console says that another program
    holds the address and that nobody is answered there. Windows hands no socket to a child. [GEN,
    ADR-0025]
    **Not closed on macOS:** a process started exactly between the creation of the socket and its
    close-on-exec mark would keep its copy for as long as it runs. This never happened in 65,000
    measured rounds. The address would then go on accepting connections that nobody answers, and
    the stop reports it but cannot end it; ending it needs a call without a safe wrapper, which the
    workspace does not allow. The report stands on the console of `serve --pair`. A window shows it
    as a failure in the status bar and keeps it under Notifications (v1.6): "Remote access is off,
    but the port could not be closed: another program still holds <address>. Nobody is answered
    there; it closes when that program ends." When the window itself has closed, another open
    window of Ferris IDEA says it.

### Command line and MCP (ADR-0008)
13. No MCP tool or command starts the window's listener, confirms digits, widens rights or ticks
    *Reachable from the network*: these are the person's actions (ADR-0025 §2, §4, as SPEC-0324
    behaviour 16). The MCP tools of SPEC-0324 behaviour 16 cover the rest: `remote_access_status`
    also names the window's listener (address, network or loopback, connected devices),
    `remote_access_off` stops it too, and `device_list`, `device_restrict`, `device_revoke` and
    `device_log` act on the shared device list (behaviour 4). This is the deviation from ADR-0008
    that SPEC-0324 already makes for the same reason.

### Test ids (SPEC-0319)
14. The dialog and the list carry test ids for the UI driver: `pair-dialog`, `pair-code`,
    `pair-qr`, `pair-network`, `pair-digits`, `pair-match`, `pair-mismatch`, `pair-right-<name>`,
    `pair-confirm`, `devices-list`, `device-row-<fingerprint>`, `device-revoke-<fingerprint>`,
    `remote-access-status`. The QR symbol's node has the role `image` and the name "Pairing QR
    code", never the link.

## Security (ADR-0025 §9)

| Id | Covered by |
|---|---|
| SEC-1, SEC-3, SEC-5–SEC-11, SEC-13–SEC-16 | SPEC-0321 and SPEC-0324, the same listener and channel; AK-1 to AK-4 below run them against the window's backend |
| SEC-4 | SPEC-0324 v8 AK-20, AK-21; AK-3 below: a device of the window gets exactly the ticked rights |
| SEC-7 (loopback only unless allowed) | AK-2 below |
| SEC-13 (digits mismatch or rejection) | AK-3 below: *They don't match* or *Cancel* stores no key on either side |
| SEC-10 (no secret in a file) | AK-5 below: the code and the QR link reach no file, log or clipboard but the code's own *Copy* |

## Acceptance criteria

- **AK-1** Given a local project opened in process, when a device pairs through the window's
  backend with the short code and opens the project, then `doc.open` of a file with unsaved
  changes in the window answers the unsaved text, an edit of the device is in the window's buffer,
  and a save from the device writes the one buffer. (behaviours 1, 9; headless test against the
  window's in-process backend)
- **AK-2** The listener binds `127.0.0.1` by default; a non-loopback address is used only with
  *Reachable from the network*, wildcard and IPv4-mapped addresses are refused before a key exists
  or anything listens; a port in use is reported, not taken. (behaviour 3)
- **AK-3** Digits are shown on both sides before anything is stored; *They don't match* stores
  nothing on either side; *Pair* stores the device with `view` and exactly the ticked rights, in
  the same list `serve --devices` reads. (behaviours 4, 6, 7)
- **AK-4** Revoking a device in the list and *Turn remote access off* close its sessions within a
  second; closing the window does the same with `window-closed` in the audit log. (behaviours 11,
  12)
- **AK-10 (v1.5)** 60 listeners stopped while three threads start processes without a break: after
  each stop the address refuses a connection and can be bound. On Linux a leftover copy of the
  socket accepts nobody and does not keep the address; on macOS a leftover copy is noticed.
  (behaviour 12a)
- **AK-11 (v1.6)** On macOS, with a copy of the listener's socket kept, *Turn remote access off*
  leaves the failure of behaviour 12a under Notifications instead of only "Remote access is off".
- **AK-5** The short code and the QR link are in no file, log line or audit line; the QR node of
  the accessibility tree names no link. (behaviours 5, 14)
- **AK-6** For a project not opened in process, and for a remote project, "Pair a device…" opens
  the dialog with the reason of behaviour 1 and no way to start a pairing (v1.1). (behaviour 1)
- **AK-8 (v1.2)** The pairing dialog and the device list show `ui` as its own unticked checkbox
  with its line; ticking it stores `ui` for the device and nothing else; a device paired with
  `view` and `ui` operates the window but cannot save (SPEC-0324 v10 AK-24).
  (`pair_device_model::tests::ui_is_asked_for_on_its_own`; SPEC-0324 AK-24; the device list's
  checkbox follows Right::ALL like the dialog's; behaviours 7, 11)
- **AK-9 (v1.3)** A device's tool call in the window's process runs as the device with the
  person's agent rights: with `write` in the grant file it creates a file; with hybrid mode on the
  write is held and the file is not on disk; without `write` it is refused; the window's own
  session gets `denied` for `mcp.call`. (`device_window::*` in `crates/mcp`, `device_mcp::*`;
  behaviour 9a)
- **AK-7** Window evidence: the dialog with code and QR, the digits on both sides with a second
  computer on the local network, the rights, the device list and revocation, seen in the window
  (a hand test of the person or the coordinator's agent run; ROADMAP M16.1, SPEC-0324 AK-10).

## Out of scope

- Accepting devices for a remote project (pair with the machine that serves it) and for several
  projects behind one window listener (SPEC-0364 is `serve`'s).
- The relay path for the window's listener (`serve --relay`, SPEC-0324 v6 behaviour 7g; a later
  version).
- Mobile clients (M17).

## Known deviations from the reference

None: the reference has no pairing of devices with the desktop application.
