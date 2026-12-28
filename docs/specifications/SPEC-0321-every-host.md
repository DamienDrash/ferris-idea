# SPEC-0321: Every host

- **Version:** 17 · **Date:** 2026-12-28 (v17: a locked keyring on Linux is asked to open where that needs nobody; a prompt is never run, behaviour 20, AK-42); 2026-12-26 (v16: on Windows private folders and files are made with an owner-only access control list instead of being refused, behaviour 8a; what a project of this computer needs on Windows, behaviour 8b; AK-40, AK-41, after the window run on Windows of 2026-12-26, where no project could be opened); 2026-12-23 (v15: every change of a device's rights is in the log once, with the rights before and after and who made it; behaviour 19, AK-39); 2026-12-23 (v14: every revocation is in the log once, with who made it, also of a device without a connection; the first call after it says what happened; behaviour 19, AK-37, AK-38); 2026-12-22 (v13: one change of the device list at a time across processes, and a revocation that needs no lock, behaviour 19, AK-34 to AK-36); 2026-12-22 (v12: the audit line of a revocation is written before the device's sessions end, and a log that hangs keeps no device connected, behaviour 19, AK-33); 2026-12-21 (v11, hardening: a device list that cannot be read ends every device session, behaviour 19, AK-31; the rate table of the pairing listener is bounded and forgets idle addresses, behaviour 21, AK-32); 2026-12-14 (v10: the pairing window is claimed only by a message 1 that can pair, behaviour 17, AK-30); 2026-12-03 (v9: the single-file path on Windows hosts, behaviour 7a; a backend without a reattach socket ends with its connection, behaviour 8; UTF-16 output of host programs, behaviour 11a; the host's MCP family on Windows, behaviour 2; AK-26 to AK-29, after the Windows VM run of 2026-12-03); 2026-12-03 (v8: the upload to a Windows host as Base64 lines through PowerShell's `$input`, behaviour 5b, after the Windows VM run of 2026-12-03); 2026-11-26 (v7: window check of the macOS part attempted, section "Window check of 2026-11-26 (v7)"); 2026-11-18 (v6: `--help` and `-h` for every command, behaviour 1a, AK-23; off Unix nothing runs with less protection than on Unix, behaviour 8a, AK-24); 2026-11-11 (v5: a used pairing code closes the pairing window however the confirmation ends, and each side still reads the other's `no` when its own answer can no longer be sent, behaviour 17, AK-13; v4, Project Owner's decisions of 2026-11-09 evening: the host confirms storing a paired device before the window pins it, behaviour 17, AK-21; the Secret Service on Linux, debug builds on Linux keep keys in files too, behaviour 20, AK-22; v3: debug builds on macOS keep keys in the file store; v2: a backend older than the window is refused when connecting, behaviour 5a)
- **Sources:** [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md) (`GEN`, `STD`: Noise rev. 34, FIPS 203),
  [`ADR-0026`](../adr/0026-session-protocol-window-and-serve.md) (`GEN`),
  [`REMOTE_AND_MOBILE.md`](../architecture/REMOTE_AND_MOBILE.md) section M6.14 (`GEN`),
  SPEC-0317, SPEC-0318. Docker CLI, `kubectl` and `wsl.exe` command lines: public documentation of
  those tools (`DOC`, facts only). No observation of the reference is needed: remote hosts beyond
  SSH are Ferris IDEA's own scope.
- **Feature matrix rows:** F-083

## Purpose

A folder on any machine the user can reach opens as a remote project: over SSH on Linux, macOS and
Windows; inside a Docker container or a Kubernetes pod; in a WSL distribution; or on a machine
without SSH, by starting `ferris-idea serve --pair` there and pairing it with the window.

## Behaviour

### Backend builds

1. There is a headless backend program `ferris-idea-serve` (crate `crates/serve`) without any windowing
   toolkit. `ferris-idea-serve serve …` and `ferris-idea-serve mcp <folder>` behave as `ferris-idea serve …`
   and `ferris-idea mcp <folder>`; `ferris-idea-serve --version` starts with `ferris-idea <version>`. [GEN]
1a. **(v6) Help.** `--help` or `-h` prints the usage to standard output and exits with 0: alone for
   the program (`ferris-idea`, `ferris-idea-serve`), after a command for that command (`ferris-idea serve
   --help`, `ferris-idea device -h`, `ferris-idea trust --help`, `ferris-idea-serve mcp --help`, …). For
   `serve`, whose arguments are options, it counts wherever it stands among them and nothing is
   started. The usage of `serve` names every option with a short explanation. A wrong argument
   still prints the error and the usage to standard error and exits with 2. Before v6 `ferris-idea
   serve --help` ended with "unknown option --help" (exit 2, found by the Linux package smoke
   test). [GEN]
2. Targets: `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`,
   `aarch64-apple-darwin`, `x86_64-pc-windows-gnu`, `aarch64-pc-windows-gnullvm`. `scripts/build-backends.sh`
   builds them into `dist/backends/<target>/` and writes `dist/backends/SHA256SUMS`; the CI workflow
   has a job per target. The result table of the last run on real platforms is kept in
   the status file; a target that was only compiled is named as such. (v9) Every build,
   Windows included, has the feature `mcp` (the host's `mcp.*` family and `ferris-idea-serve mcp`),
   so search, terminals and runs through `mcp.call` work on a Windows host too; until v9 Windows
   builds left it out and answered `method not found: mcp.call` (Windows VM run of 2026-12-03). A
   backend built with `--no-default-features` does not advertise that family. Linux builds
   compile OpenSSL in, so they need no `libssl` on the host. [GEN]
3. Backends are looked up on the window's machine in this order: `FERRIS_IDEA_BACKENDS_DIR`, the folder
   `backends` beside the program, `../Resources/backends` of a macOS bundle. When the host has the
   window's platform, the running program itself is used if no dedicated build exists. [GEN]

### Bootstrap

4. Before the backend runs, a minimal bootstrap finds the host's system and processor: `uname -sm`
   through a POSIX shell, else PowerShell (`$env:PROCESSOR_ARCHITECTURE`). No other host tool is
   assumed to detect it. [GEN]
5. On a POSIX host the backend is installed below `~/.cache/ferris-idea/bin/` under a name that includes
   the version and the build (as SPEC-0317 does); on Windows as
   `%LOCALAPPDATA%\ferris-idea\bin\ferris-idea-serve-<version>-<sha12>.exe`, with `<sha12>` the first 12
   hex digits of the SHA-256 of the build. The SHA-256 is computed on the window's side and compared
   with what the host computes before the program is started (on Windows before it is moved into
   place). A mismatch deletes the copy and refuses; an existing installed file is checked the same way
   before each start. A build that cannot run on the host (`--version` fails, for example the glibc
   build on a musl system) is refused and named. [GEN]
5b. **(v8) Upload to a Windows host.** The build goes to the host's PowerShell on standard input as
   Base64 lines of 48 KiB of the build each, which the script reads through `$input` and writes to
   the `.part` file; progress records are switched off. A raw stream read with
   `[Console]::OpenStandardInput()` got nothing through Win32-OpenSSH 10.4 (the upload hung at 0
   bytes, Windows 11 Arm64 VM, 2026-12-03), because `powershell.exe` with redirected input reads
   it itself for `$input`, and progress came as CLIXML on standard output. The SHA-256 check of
   behaviour 5 is unchanged. [GEN]
5a. A build on the window's machine or a file on the host can be stale although its version number
   matches. The window therefore compares what a backend serves, not what it is called: the answer
   to `session.hello` carries the backend's `minor` (ADR-0026 §4), and a backend whose `minor` is
   lower than the window's, or that names none, is refused while connecting, with its build, both
   revisions and what to do (build the backends again or update Ferris IDEA on the host). The session
   it had opened ends at once, so nothing stays on the host. A newer backend is accepted: it serves
   a superset. This also holds for paired hosts and for a new backend after a reconnection. [GEN]
6. A platform without a build is refused and named with what to do ("no backend build for
   FreeBSD amd64 in …; install `ferris-idea-serve` there and start it with `--pair`, or build it with
   `scripts/build-backends.sh`"). Nothing is worked around. [GEN, ADR-0025 §8]
7. After the bootstrap no host tool is used for project work: `fs.*`, `doc.*`, search, Git, terminals
   and runs are the backend's (SPEC-0317, SPEC-0318), so the host's shell no longer matters. The
   old single-file path of SPEC-0121 (`Remote::read` and friends) works on POSIX and Windows
   hosts (behaviour 7a). [GEN]
7a. **(v9) Single files on Windows.** Listing a folder, reading, the checked write, creating,
   renaming, counting and deleting (SPEC-0121, SPEC-0253) ask the host's family once per host and
   process (`sh` first, then the PowerShell probe of behaviour 4) and on Windows run Windows
   PowerShell 5.1 instead of `sh`. Arguments reach the script only as Base64 of their UTF-8, so no
   typed character becomes PowerShell syntax; names and contents come back as Base64, so the
   console code page never changes a name; contents go in as Base64 lines through `$input` as in
   behaviour 5b. The stamp of a file is its SHA-256 and size (`Get-FileHash` on the host) instead
   of `cksum`; stamps stay opaque to callers. Paths are absolute on a drive (`C:\…` or `C:/…`);
   UNC paths, a drive's root, `.`/`..` at the end and names Windows refuses or changes (SPEC-0317
   behaviour 18a) are refused before anything runs. A write replaces the file with
   `File.Replace`, which keeps its permissions. Deleting refuses a drive's root and folders that
   hold the profile folder, compared without regard to case or separator, on the window and again
   on the host. [GEN]
8. On a Windows host the reattach socket does not exist (ADR-0025 §5 describes a Unix socket), so a
   broken SSH channel is recovered by starting a new backend and reconciling each document
   (SPEC-0317 behaviour for a lost backend). The window says so in the connection log. (v9) As
   nothing can resume its session, a backend without a reattach socket has no reattach period: it
   ends as soon as its connection breaks or the window disconnects or closes, so no backend
   process stays on the host (the Windows VM run of 2026-12-03 found them still running). [GEN]
8a. **(v6) Off Unix, fail closed.** Where Ferris IDEA protects a file, folder or listener with Unix
   means (mode 0600/0700, an owner check, a Unix socket in a private folder), a build for another
   system (Windows) has no equivalent yet. There the operation is refused with an error that says
   it is not supported on this platform yet; it never runs with less protection. This covers: the
   TLS key check of the WebSocket endpoint (SPEC-0325: a key whose readers cannot be checked is
   refused), Chrome's debug profile folder (SPEC-0133), the reattach folder, its log and every
   private file written through it (SPEC-0262; on Windows until v16), remote replicas and the
   stand-in folder of a remote window (SPEC-0317; the same), the recent remote projects list
   (SPEC-0317; the same), the private helper files of the SSH transport (`set_mode`), the MCP discovery file with its bearer token and its folder
   (SPEC-0221; a client off Unix trusts no discovery file but its own process's), and the debug
   adapters that would listen on a loopback port instead of a private Unix socket (SPEC-0322 v6).
   Unix builds behave exactly as before. A Windows mechanism (owner-only access control lists,
   named pipes) replaces a refusal only once it is at least as strong (the Windows port inventory,
   `docs/architecture/WINDOWS_PORT.md`, proposed with ADR-0036). [GEN, rule 12]
   **(v16) Private folders and files on Windows.** Everything written through the private folder and
   file functions of the session crate works there, with the access control list of ADR-0036
   decision 3.1: protected (nothing inherited), one entry, the current user.
   - *Folder:* missing folders are made with that list. An existing one is looked at and changed
     through one handle: a link, a junction and a file are refused, and so is a folder whose owner
     is neither the current user nor the owner Windows gives what this process creates (for an
     elevated administrator the group of administrators). An own folder with a wider list is
     narrowed and read again; if it is not owner-only then (a file system without lists), it is
     refused. A refused folder is not changed.
   - *File:* it has the list from its creation, the temporary file of a replacement too, which then
     takes the place of the old file by a rename. A file that is there already gets the list before
     it is opened.
   - *Lock:* the same exclusive lock on a private file, until it is closed.
   - The reattach socket still does not exist there (behaviour 8). A system with neither modes nor
     lists still refuses everything named here. [GEN, STD, ADR-0036, rule 12]
8b. **(v16) A project of this computer on Windows.** Opening a folder, its files, a terminal and
   quitting work as on the other systems (SPEC-0317 v17 detail 16), with these differences:
   - A terminal of the window starts the shell of SPEC-0318 behaviour 17a (the one of Settings, else
     PowerShell 7, Windows PowerShell, `cmd.exe`): there is neither `$SHELL` nor `/bin/sh`. It
     starts in the folder without the prefix `\\?\` where the path means the same (SPEC-0207
     behaviour 3b).
   - A shell gets the variables Ferris IDEA was started with, `PATH` included; variables only the
     registry has are added, none is replaced from there.
   - Titles, the project tree, the recent projects and copied paths show folders without that prefix.
     The name of a folder of a Windows path is its last part between `\` or `/`, and such a folder
     stays in the list of recent remote projects.
   - The stand-in folder of a remote window is named `project` where the folder's own name would
     lead out of its place on Windows (`C:`, a `\`) or Windows would not keep it. [GEN, ADR-0036]

### Transports

9. A host is named by one string, which the window, the recent list and MCP tools carry
   unchanged. [GEN]

   | Host string | Transport | Started command |
   |---|---|---|
   | `alias`, `user@host:port` | SSH (ADR-0025 §1a, unchanged) | system `ssh` through `SshCommand` |
   | `docker://<container>` | Docker `exec` | `docker exec -i <container> sh -c <line>` |
   | `podman://<container>` | Podman `exec` | same with `podman` |
   | `k8s://[<context>/]<namespace>/<pod>[/<container>]` | Kubernetes `exec` | `kubectl [--context C] exec -i -n N P [-c X] -- sh -c <line>` |
   | `wsl://<distribution>` | WSL, Windows windows only | `wsl.exe -d <D> --exec sh -c <line>` |
   | `paired://<host>[:<port>]` | paired channel | none (behaviours 13 onward) |

   In `k8s://a/b/c` the first part is a context only when it contains `:` (as cluster ARNs do);
   otherwise it reads as `<namespace>/<pod>/<container>`. A context without `:` needs all four parts.

10. Each part of such a string is checked against a strict character set (letters, digits, `.`, `_`,
    `-`, plus `:` in a paired address) before any command is built, and a part cannot start with
    `-`, so no part is read as an option by the engine program. [GEN]
11. The `docker`, `podman` and `kubectl` channels rely on the access the user already has to that
    engine or cluster; they are local command channels (container runtime socket or the
    cluster's TLS API). No port is opened on either side and no credential passes through
    Ferris IDEA. WSL is a local channel of Windows. On another system a `wsl://` host is refused and
    names the reason. [GEN, ADR-0025]
11a. **(v9)** What a host program prints on standard error (and `remote_exec` on standard output)
    is read as UTF-16LE when it starts with that byte order mark or looks like it (a NUL in at
    least half of the odd positions and in none of the even ones), else as UTF-8. `wsl.exe` prints
    its messages and the list of distributions in UTF-16LE even into a pipe, which read as UTF-8
    showed a NUL after every letter. [GEN]
12. Container and pod names that go away, a missing engine program and refused access are
    named with their cause and what to do, like SSH refusals. [GEN, ADR-0025 §8]

### Paired channel (`ferris-idea serve --pair`)

13. `ferris-idea serve --pair [<folder>] [--listen <addr>:<port>] [--allow-network]
    [--new-device] [--grant <rights>] [--key-file]` starts a listener. The default address is
    `127.0.0.1:47100`. A non-loopback address is refused unless `--allow-network` is also given,
    and then the start line says that the listener is reachable from the network. Without `--pair`
    nothing listens. [ADR-0025 §5]
14. The listener accepts only the Noise handshakes of ADR-0025 §1b, `Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s`
    while a pairing window is open and `Noise_XKpsk3_25519_ChaChaPoly_BLAKE2s` from pinned keys, each
    combined with ML-KEM-1024 as §1c says, with prologue `idecraft-session/1;pq=ML-KEM-1024;window>serve`.
    There is no negotiation and no field outside Noise. Message 1 has exactly 1616 bytes in both
    patterns; the responder tries `XKpsk3`, which decrypts only under its static key, and then
    `XXpsk3` only while a pairing window is open. Anything else closes the connection with no byte
    in reply. [ADR-0025 §1b, §1c, SEC-5, SEC-6, SEC-15]
15. Implementation of `ADR-0025` §1b lives in the one crate `crates/pairing` (`ferris-idea-pairing`),
    holding the Noise wrapper, the hybrid construction, the channel, the key store, the pairing
    flow and the listener. Its dependencies are `snow` 0.10 and `libcrux-ml-kem` pinned exactly,
    RustCrypto `ml-kem` as a dev-dependency only. [ADR-0025 §10]
16. **Channel:** session frames travel as a byte stream in Noise messages with a two-byte big-endian
    length prefix. A type byte inside each message distinguishes data, heartbeat and rekey. The sender
    rekeys its direction every 2^20 messages or 60 minutes, announcing it with a rekey message. A
    heartbeat is sent every 15 s; 45 s without traffic closes the connection. After 24 hours the
    connection is closed and the window reconnects with a fresh handshake and `session.resume`
    (the transparent replacement ADR-0025 §1b asks for). [ADR-0025 §1b, §8]
17. **Pairing:** the listener opens a pairing window (at most 5 minutes, one device) when no device
    is paired yet or when `--new-device` is given, and prints to its console a 10-character
    Crockford Base32 code, the address and its key fingerprint. The window asks the user for address
    and code. Both sides derive the pairing key `HKDF-SHA256(ikm = code, info = "idecraft-pair-v2")`.
    After the handshake each side shows six digits (`HKDF-SHA256(ikm = final handshake hash, info =
    "idecraft-sas-v1" ‖ both fingerprints ‖ device name)`); the user confirms on both sides. Only
    then does each store the other's static key. A rejection, a mismatch, three failed handshakes or
    the end of the 5 minutes closes the window; nothing is stored. The QR code of ADR-0025 §2 belongs
    to M16. [ADR-0025 §2, SEC-13]

    The order after both confirmations (v4): each side sends `ok` (or `no`); the host then asks
    its console user for the rights (behaviour 18), stores the device with them durably (the list
    file synced before it is renamed into place, the folder synced after) and only then sends
    `stored` (or `not-stored` when storing failed). The window pins the host only on `stored`, so
    a connection made right after pairing is accepted without any retry. Without `stored` the
    window pins nothing and says the host did not confirm it (an older host, or one that ended);
    the user pairs again. Heartbeats keep the channel open while the host's user picks the rights.
    Before v4 the host said `ok` before it had stored the device, and an immediate connection
    was refused like a changed key (the mobile core retried for 30 s, SPEC-0326 v1). [GEN]

    **(v5)** Once a handshake with the code has succeeded, the code is used: the pairing window
    closes however the confirmation then ends without storing — a rejection on either side, a
    connection that ends or cannot be written to, a channel that cannot be set up. Before v5 a
    failed write of the host's `ok` only counted as one of the three failures and left the window
    open for the same code. A side whose own `ok` can no longer be sent (the other side declined
    and closed first) still reads the other's answer: a `no` is reported as a rejection (the
    window: declined; the host's console: the window declined), anything else as a connection
    that ended. Found as a test that failed in about two of three runs on Linux (the rejection
    raced the close of the other side). [GEN, SEC-13]

    **(v10)** The window is claimed by a handshake only when its message 1 has arrived, has the
    length of a handshake and is not a paired device's `XKpsk3`. A connection that sends nothing or
    stalls before the end of message 1, and every connection of a paired device, leave the window
    free for the device that pairs. Before v10 each accepted connection claimed the window at once,
    so a silent connection kept a real pairing out for up to the 10-s handshake limit. A stall after
    a complete message 1 still holds the window until that limit, because only one pairing runs at
    a time (ADR-0025 §2). [GEN, ADR-0025 §8]
18. **Rights:** a paired device gets only `view` unless the console user adds rights at
    the prompt or with `--grant`; rights are per device and are stored with it. A session on the paired
    channel has its device's rights (`not_granted` otherwise). The device name and fingerprint are the
    audit peer. The session of one device cannot be resumed by another. [ADR-0025 §4, SEC-4]
19. **Revocation:** `ferris-idea serve --devices` lists the paired devices and `ferris-idea serve --revoke
    <fingerprint>` revokes one: its key is removed, the fingerprint joins the revocation list and a
    running listener closes its sessions within one second. A revoked key cannot handshake, even
    if an old device list is restored. [ADR-0025 §4, SEC-3]

    **(v11)** The check fails closed: when the running listener cannot read the device list
    (damaged, replaced by a symbolic link, wrong owner or mode), it closes every live device
    connection, ends their sessions and writes one console line and one audit line
    (`device.list_unreadable`) until the list can be read again; new connections stay refused
    meanwhile. Before v11 the check was skipped while the list could not be read, so a device revoked
    or switched off in that time kept its open sessions. [GEN, ADR-0025 §4, SEC-3]

    **(v12)** The record comes first: the audit line (`device.revoked`, `device.list_unreadable`)
    is written before the first connection is closed, so whoever sees a session end finds its reason
    in the log, and a server that stops in between has the record. The end does not depend on the
    log: when the line is not written within 0.25 seconds, the connections are closed all the same,
    within the one second, and the line follows. All connections of all devices concerned are closed
    before the first of their sessions is ended, which writes to the log as well. Before v12 the
    line was written after the close, so it could be missing for a moment, or for good when the
    server stopped then. The listener looks at the list every 0.1 seconds, with one read of it
    (before v12 every 0.25 seconds with three), so the record takes nothing of the second; devices
    revoked are cut off before changed rights are applied. [GEN, CLAUDE.md rule 12]

    **(v13)** The device list (and the window's list of paired hosts) is changed by several
    processes: windows, servers, the command line, MCP tools. The rules:

    - **One change at a time.** Every change reads the list afresh, changes it and writes it whole
      (a new owner-only file, synced, renamed into place) under one lock between processes, the
      advisory lock of `<list>.lock` with `<list>.next` for who comes next (SPEC-0348 behaviours 68
      and 68a), at most 2 seconds. No keychain is called under that lock. Reading takes no lock.
    - **What was taken away wins.** A change of some rights (a click in Devices…, `device_restrict`)
      is applied to the rights the device has at that moment, not to those shown before;
      `device_restrict` is refused when it names a right the device no longer has. Only `--rights`,
      a full list the person states, replaces them all. A device revoked while it pairs is not
      stored.
    - **A revocation needs no lock.** It is first appended to `paired-keys.revoked` beside the
      list, one fingerprint per line, and holds from then on for every reader, whatever the list
      says; then the list is changed. A process that hangs with the lock therefore keeps no
      revoked device connected, and a list written back by an older version brings none back.
      Switching remote access off works in the same way with the file `paired-keys.off`, which
      goes once the list says it or access is switched on again.
    - **It fails closed.** Without the lock every other change is refused with the reason and
      changes nothing. A list or record that is there but cannot be read counts as unreadable (v11),
      never as empty.
    - The key of a first start is made under a lock of its own (`<key>.lock`), so two processes
      starting at once have the same identity. The times in `last-seen.toml` only inform and are
      written without a lock. [GEN, CLAUDE.md rule 12]

    **(v14)** *Every revocation is in the log once.* Whoever revokes writes the line, not the
    listener, which knew only devices with a connection:

    - The line stands in the `audit.jsonl` beside the device list: `device.revoked`, the fingerprint
      as `path`, and as `peer` who revoked it: `window`, `command line` or `mcp:<client>`. The log of
      one device (`device_log`, `--device-log-of`) shows it, too.
    - It is written before the revocation counts, so before a session ends (v12). A log that hangs
      delays the revocation by 0.25 seconds at most. If the line cannot be written, the device is
      revoked all the same, and the person is told that the log does not say so. If the revocation
      itself fails, the line `device.revoke_failed` follows.
    - Looking for the line and writing it happen under a lock of the log, so two programs revoking the
      same device write one. A listener that cuts off a device whose line is missing (revoked by an
      older version) writes it with `unknown` as `peer`.
    - A server with a sealed log (SPEC-0385 behaviour 52) has the line there as well, also for a device
      without a connection, when its listener sees the revocation.

    **(v15)** *Every change of a device's rights is in the log once.* It is recorded like a
    revocation, by whoever makes it: the window's device list, `serve --rights` and the MCP tool
    `device_restrict`. Before v15 only a narrowing that ended a live session left a line.

    - The line stands in the same `audit.jsonl`: `device.rights`, the fingerprint as `path`, who made
      the change as `peer` (the names of v14), the time, and the rights as the lists `before` and
      `after`. The log of one device shows it, too. The same rights again, in any order, leave no line.
      The end of a session that a narrowing causes keeps its own line (`rights-reduced`).
    - It is written before the list is saved, under the lock of the list, so the lines stand in the
      order of the changes, also of several programs, and each `before` is the `after` of the last one.
    - **When the log cannot be written,** taking a right away happens all the same, after 0.25 seconds
      at most, and the person is told that the log does not say so. Giving a right does not happen:
      it is refused after 2 seconds at most. Of a change that does both, only the taking away happens,
      and the person is told. If a line was written and the change then did not happen as it says, the
      line `device.rights_failed` with the rights that hold follows. Only a program that ends between
      the two, or a log and a list that fail together, can leave a line without its change; no right
      is ever given without a line.
    - A server with a sealed log already records `serve --rights` there (SPEC-0385 behaviour 52) and gets
      no second line. A `--rights` that only takes rights away now also runs when that log cannot be
      written; before v15 it was refused.

    *The first call after it says what happened.* The host refuses a revoked key only after the last
    message of the handshake, when the caller already counts itself as connected. When the
    connection ends before the host has sent anything, the caller says that the host probably
    revoked this device or never paired it, that a host that is just closing looks the same, and what
    to do. The host sends no reason: it treats a revoked key and one it never knew alike, so no
    caller learns from it whether a key was ever paired. [GEN, CLAUDE.md rule 12]
20. **Keys** (ADR-0025 §3, §3a): in a debug build on macOS or Linux, however it is started, they
    stay in the file store, so development and the test suites (which start real backends and
    windows) never prompt for, read or write the login keychain or the Secret Service of the person
    running them; release builds are unaffected. On Linux this is chosen because a developer's
    desktop has a live Secret Service with their login keyring, and only a build-time rule holds
    for every test, also those that start other programs; the Secret Service code itself is tested
    against a private session bus (AK-22). Otherwise the private key and pinned peers are in the
    system keychain on macOS and Windows. On **Linux with a session bus** (v4) they are in the
    Secret Service of that bus (`oo7` over `zbus`, pure Rust, the release GPUI already uses):
    an encrypted Secret Service session only (no fallback to plain transfer), the `default`
    collection only, nothing is created by Ferris IDEA. *v17:* a locked collection is asked to
    open with the service's `Unlock`, at the start and before every later operation; a prompt the
    service answers with is dismissed, never run, and an operation on a collection that stays
    locked fails as locked, so no key is made, replaced or removed. An unreachable service, a missing
    default collection or one that stays locked refuses the start with what to do (unlock, log in, or
    `--key-file`), never a silent fallback to a file (ADR-0025 §3a). `--key-file` (the window:
    `FERRIS_IDEA_KEY_FILE=1`) stays the user's explicit choice of the file store on such a machine,
    and a key file that already exists is kept, so a host keeps its identity and paired devices do
    not see a changed key; the start line says which store holds the key and why. Linux without
    a session bus and other Unix systems use the file store of §3a with all the checks there:
    `serve` exits with status 78 before anything listens on any finding and repairs nothing; the
    folder and list beside a Secret Service key are created and checked the same way. Other Unix
    systems with a session bus refuse unless `--key-file` is given (no Secret Service support is
    built there). No key, code or token appears in logs, process arguments or environment. The
    code is printed only to the console. [ADR-0025 §3, §3a, SEC-10, SEC-16]
21. **Limits:** a handshake completes within 10 s; at most 10 handshake attempts per minute per source
    address; after a failure that address waits 1 s, doubling to 5 minutes. A plain JSON, HTTP or SSH
    banner gets no reply. [ADR-0025 §8, SEC-5, SEC-9]

    **(v11)** The listener keeps these counts for at most 4096 addresses; a relay is one source and
    always keeps its place. When a new address arrives at a full table, sources are forgotten whose
    minute has passed and whose last wait ended at least the longest wait (5 minutes) ago; a source
    still inside its minute or its wait is never forgotten, so no source can reset its own limit by
    filling the table. When nothing can be forgotten, the new address is refused (no reply) until
    something can, and the console says so at most once a minute; blocking a new address so takes
    4096 addresses active at once. Before v11 the table never forgot a source, so many source
    addresses (an IPv6 prefix) grew the memory without bound. [GEN, ADR-0025 §8, SEC-9]
22. A window connects to a paired host only with the key pinned at pairing; another key fails
    the handshake and is named as a changed host key with what to do. [ADR-0025 §1b, SEC-1]
23. A broken paired channel is resumed by a new handshake and `session.resume` on the same backend
    process; when the backend has been restarted the window starts a new session and reconciles
    the documents, as with SSH. [SPEC-0317]

### Window and agents

24. Remote Development accepts every host string of behaviour 9 in the host field. For a host other
    than SSH, which cannot be browsed before it runs a backend, the field takes `<host> <folder>`. The
    window title, connection widget and recent list show the host label. A first pairing is typed as
    `paired://host:port#CODE <folder>`: the code is used for the handshake and never stored or shown
    in a label. The window shows the six digits in a dialog and asks the user to confirm. [GEN]
25. MCP (ADR-0008): `remote_project_open` takes every host string and a Windows path as folder;
    `remote_hosts_paired` lists the paired hosts (name, address, fingerprint, never a key);
    `remote_pair_start` (right `ssh`) runs the pairing up to the digits and opens the confirmation in
    the window; `remote_pair_forget` (right `ssh`) removes a pin; `remote_host_probe` reports
    the platform and the backend that would be used without changing anything. **Confirming the
    digits is a user action only:** no MCP tool can confirm them, and without a window
    `remote_pair_start` is refused and says so. [ADR-0025 §2, §4]

## Security (ADR-0025 §9)

| Id | Covered by |
|---|---|
| SEC-1 | AK-5 |
| SEC-2 | not changed (SSH, SPEC-0317 AK-3) |
| SEC-3 | AK-9 |
| SEC-4 | AK-8 |
| SEC-5 | AK-6 |
| SEC-6 | AK-4 |
| SEC-7 | AK-10 |
| SEC-8 | AK-7 |
| SEC-9 | AK-11 |
| SEC-10 | AK-12 |
| SEC-11 | not changed (reattach socket; the paired channel has none) |
| SEC-12 | not applicable (no relay; M16) |
| SEC-13 | AK-13 |
| SEC-14 | AK-14 |
| SEC-15 | AK-3 |
| SEC-16 | AK-15 |
| SEC-17 | not changed for SSH paths; a Docker, Kubernetes or WSL channel starts no `ssh` (workspace scan stays green) |

## Acceptance criteria

- **AK-1** `ferris-idea-serve` depends on no windowing toolkit (`cargo tree`), and `--version` starts
  with `ferris-idea <version>`.
- **AK-2** Given a fake host program for each route, the started command lines are those of
  behaviour 9; a part with a forbidden character or a leading `-` is refused; the bootstrap
  reads `uname` and PowerShell answers correctly and picks the build of behaviour 3; a missing build
  is refused as in behaviour 6.
- **AK-3** (SEC-15) A missing, short, long or invalid encapsulation key, a missing ciphertext, plain
  `XK`, `IK`, `XX` handshakes and a prologue without `pq=ML-KEM-1024` all fail. Two runs with
  fixed Noise and KEM inputs that differ only in the KEM secret give different transport keys and
  different digits. A flipped ciphertext bit fails at message 2 or 3. Cross-check: `libcrux-ml-kem`
  against RustCrypto `ml-kem` both ways; a known-answer check for ML-KEM-1024.
- **AK-4** (SEC-6) Another pattern, cipher suite, prologue version, construction or role fails.
- **AK-5** (SEC-1) An unpaired key is refused by the listener; a window whose pin differs fails
  and names the changed key. No session message is processed.
- **AK-6** (SEC-5) Plain JSON, HTTP and an SSH banner get the connection closed with no byte back.
- **AK-7** (SEC-8) A replayed handshake and replayed, reordered or altered transport messages close
  the connection and apply no operation twice.
- **AK-8** (SEC-4) A device with only `view` gets `not_granted` for `fs.write`, `doc.edit`, `term.*`
  and `run.*`; nothing is done and it is logged.
- **AK-9** (SEC-3) A revoked device cannot handshake; a live session of it ends within 1 s.
- **AK-10** (SEC-7) `serve --pair` binds 127.0.0.1 by default, refuses a non-loopback address without
  `--allow-network`, and `serve --stdio` opens no TCP listener.
- **AK-11** (SEC-9) Over 10 attempts a minute are refused, failures back off, a stalled handshake
  closes after the limit, an expired pairing window refuses, three failed pairings close it.
- **AK-12** (SEC-10) A scan of logs, the store's files, decrypted frames and process arguments
  finds no key, code, pairing key or KEM secret.
- **AK-13** (SEC-13) A rejection or mismatch on either side stores no key on either side.
  **(v5)** Also when the side that declines closes before the other answers: the window reports
  the host's rejection as declined, and the window's rejection closes the host's pairing window so
  that the used code opens nothing (`listener::{ak13_a_host_that_declined_first_is_reported_as_declined,
  ak13_a_window_that_declined_first_closes_the_pairing_window}`, each order forced; after the fix
  45 runs of all listener tests with 1, 16 and the default number of threads, and 60 under the load
  of a parallel release build (load 9–11), without a failure; before it 31 of 45 runs failed).
- **AK-14** (SEC-14) Path escapes and oversized frames over the paired channel are refused or close the
  connection; nothing is written outside the project.
- **AK-15** (SEC-16) Every finding of the SEC-16 table exits with 78 before listening and repairs
  nothing; a new key is 0600 in a 0700 folder under umask 000.
- **AK-16** Open, edit and save a file, resume after a broken connection and reconnect after a backend
  restart over the paired channel, end to end in `cargo test`.
- **AK-17** Over a fake `docker` program that really execs the backend, a project opens and a file
  saves. Against the real engine and cluster (`containers.sh` of the reference environment) the same works
  in a Linux container and a pod.
- **AK-18** `remote_project_open` plans each host kind; `remote_hosts_paired` and
  `remote_pair_forget` work on the store; no MCP tool can confirm the digits.
- **AK-19** In a window: Remote Development opens `docker://` and `paired://` hosts, the pairing
  dialog shows the digits, and revocation is visible. Selftest steps exist; a human or agent run
  in a window is still required.
- **AK-20** A backend without `minor`, or with a lower one, is refused by `ClientSession::open` with
  its build and what to do, and the session is ended; the same or a higher `minor` is accepted. A
  change of the methods of a bound backend fails a test until `MINOR` is raised.
- **AK-21** (v4) A window that connects right after `confirm` returns, with no retry, is accepted
  with the rights the host's user picked, even when picking them took longer than the window's
  confirmation; `confirm` returns only after the host stored the device. A host that ends the
  pairing without `stored` leaves nothing pinned on the window. A real key change is still named
  as a changed key (AK-5).
- **AK-22** (v4) Against a real Secret Service (a `gnome-keyring-daemon` on a private
  `dbus-daemon` the test starts in a temporary folder; never the bus of the person running it;
  skipped where the programs are missing, required in CI): the key is created there once and
  reused, no key is in any file, a device's pin is stored and removed on revocation, a window's
  host pin is stored and forgotten, the folder is 0700. A keychain that cannot be read is an error
  and no new key replaces it; a debug build opens the file store with or without a session bus.

- **AK-23** (v6, behaviour 1a) Unit tests: `serve --help`, `serve -h` and `serve --pair --help`
  ask for the help and start nothing; the serve usage names every option the parser accepts; the
  usage of each `ferris-idea` command is found by its name and the full usage is the list of all of
  them. `ferris-idea serve --help` exits 0 with the usage on standard output (command-line test).
- **AK-24** (v6, behaviour 8a) Each refusal off Unix is a `cfg(not(unix))` branch that returns the
  error; `cargo check --target x86_64-pc-windows-gnu` passes for the crates without C code that it
  touches (`core`, `debugger`, `session` where reached), and the Unix test suites are unchanged.
- **AK-25** (v8, behaviour 5b) `bootstrap::tests::windows_scripts_check_the_hash_before_moving`:
  the upload script reads `$input`, never `OpenStandardInput`, starts with progress off and checks
  the hash before the move; `bootstrap::tests::upload_lines_decode_alone_and_join_to_the_build`:
  every line but the last is a whole 48 KiB chunk without padding. On a real Windows host: open
  until the next Windows VM run.
- **AK-26** (v9, behaviour 7a) `files_windows::tests`: arguments reach the script only as Base64
  (a name with `'`, `;`, `$(…)` and a backtick does not appear in the script text); drive paths are
  accepted and UNC, relative, POSIX, root, `.`/`..`, data-stream, trailing-dot and device names
  refused; the profile folder and what holds it are protected regardless of case and separator;
  contents go in as lines that decode alone; the stamp matches `Get-FileHash` (SHA-256 of
  `hello\n` and of nothing). On a real Windows host: open until the next Windows VM run.
- **AK-27** (v9, behaviour 8) `serve::tests::without_a_reattach_socket_a_broken_session_ends_at_once`:
  without a reattach socket the period is zero whatever `--reattach-minutes` says; with one the
  default and the option apply as before.
- **AK-29** (v9, behaviour 2) `scripts/build-backends.sh` builds both Windows targets with the
  feature `mcp`; `cargo build -p ferris-idea-serve --target aarch64-pc-windows-gnullvm` with the
  default features links. On a real Windows host `remote_backend_call` with `search_in_files`
  answers: open until the next Windows VM run.
- **AK-30** (v10, behaviour 17) A connection that sends nothing and one that stalls inside the length
  prefix of message 1 are open while a device pairs with the code: the pairing succeeds at once
  (`crates/pairing/tests/it/pairing_window.rs`).
- **AK-31** (v11, behaviour 19) A paired device is connected; the device list is replaced by a
  damaged file: the connection ends within one second, the console and the audit log say why, and a
  new connection of the device is refused.
- **AK-32** (v11, behaviour 21) 5000 sources one after the other leave at most 4096 in the table; a
  source blocked by its backoff and one inside its minute stay counted while the table is full; a
  new source at a full table of active sources is refused; after the minute and the longest wait the
  idle sources are forgotten and a new source is admitted.
- **AK-33** (v12, behaviour 19) A paired device is connected and revoked: when the audit log is asked
  for the line `device.revoked`, the session is still connected. With a log that hangs in that call
  the connection ends within one second all the same, and the line is written once the log goes on.
- **AK-34** (v13, behaviour 19) While another process changes the rights of the same devices without
  a pause, devices are revoked, lose a right or a workspace: none of it comes back, also in the list
  file. Six processes that start for the first time at once have one key.
- **AK-35** (v13, behaviour 19) Another process hangs with the lock: a revoked device is refused
  before `--revoke` returns and its session ends within one second; remote access can be switched
  off; new rights and a new device are refused and the list stays as it is. When the process is gone
  the next change writes the revocation and the switch into the list.
- **AK-37** (v14, behaviour 19) A device without a connection is revoked, with and without a running
  listener, and one with a connection, twice and by two programs at once: the log has one line each,
  with who revoked it. With the lock of the log held by a program that hangs, the session still ends
  within a second. A sealed log has the line of a device without a connection.
- **AK-38** (v14, behaviour 19) The first call of a revoked device and the first call of a device that
  was never paired fail with the same words, which name the revocation and what to do.
- **AK-39** (v15, behaviour 19) Rights are given and taken in the window, with `serve --rights` and with
  `device_restrict`: one line each with the device, the rights before and after, who and when; the
  same rights again leave none. Two processes change the same device at once: as many lines as
  changes, each starting from the rights the last one left. With a log that cannot be written and
  with one that hangs, a right is taken away and none is given, also when one change does both.
- **AK-40** (v16, behaviour 8a) On Unix and on Windows: a folder with wider rights is narrowed, a
  missing one and its parents are private; a written file, a replaced one, a log and a lock file
  are private, the replaced file has the new content and no temporary file stays; a second lock
  waits until the first is released; a file in place of the folder is refused. On Windows also: a
  junction and the Windows folder, which belongs to the system, are refused and unchanged.
- **AK-41** (v16, behaviour 8b) Unit tests on every system for the shell of a window's terminal, the
  names of Windows folders, the recent list and the name of the stand-in. Window check on Windows:
  a folder chosen in the Welcome window opens, a file is edited and saved, the terminal shows a
  shell in the project folder with the `PATH` of the start, and the project is there again after a
  restart.
- **AK-42** (v17, behaviour 20) Against a stand-in Secret Service on a private bus, for the remote key
  store and the identity key store: a locked collection that opens on `Unlock` gives the store; one
  that answers with a prompt, or refuses, refuses the start as locked and no prompt is run; one locked
  again while the store is open is asked again before each operation, and while it stays locked no key
  is created, replaced or removed.
- **AK-36** (v13, behaviour 19) An older list written back whole brings no revoked device back; a
  record of revocations that cannot be read gives no device access.
- **AK-28** (v9, behaviour 11a) `console::tests`: `wsl.exe`'s message in UTF-16LE, with and
  without a byte order mark and with letters outside ASCII, is decoded; UTF-8 and binary output
  with scattered NULs stay as they are.

## Window check of 2026-11-26 (v7)
Release bundle of `main` @ `558aa72a1` (1.4.0) on macOS 27.0.1, throwaway settings folder. None of
the macOS window points of AK-19 ran; what stopped each: [GEN]

- `docker://` and `k8s://`: deferred, VMs off to free the Mac. They also need a Linux build of the
  backend for the container's processor next to the window (`FERRIS_IDEA_BACKENDS_DIR`), which was
  not built for the same reason.
- `paired://` (pairing dialog with the digits, Digits Match and Cancel, the code kept out of the
  title, the recent list and the status line, reconnection, revocation, `remote_pair_start`,
  `remote_hosts_paired`, `remote_pair_forget`, `remote_host_probe` on real data): a release build on
  macOS always keeps the keys in the system keychain (`keychain_required`), on both the window's and
  the host's side; `--key-file` and `FERRIS_IDEA_KEY_FILE=1` do not change that on macOS, so a run
  writes entries into the login keychain of the person at the Mac, which a throwaway check must not
  do. `ferris-idea serve --pair --key-file` with a throwaway home folder refused to start with "the
  system keychain cannot be read". The pairing question is a native alert, outside the UI driver's
  tree, and needs clicks; the window could not be clicked at the time (the person at the Mac was
  working).
- **Finding (help text):** `ferris-idea serve --help` says `--key-file` keeps keys "in a file instead
  of the system keychain"; on macOS and Windows release builds the option has no effect. The help
  should say where it applies (behaviour 20).

## Out of scope

QR codes, relays and the desktop app accepting paired devices (M16), mobile (M17), native Windows
Docker containers (the route assumes a POSIX shell in the container), a Windows reattach
channel, remote debugging (M6.13).
