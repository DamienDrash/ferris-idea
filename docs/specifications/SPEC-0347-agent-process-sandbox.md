# SPEC-0347: Sandbox for agent processes on the desktop

- **Version:** 3.15 · **Date:** 2026-12-27 (v3.15 2026-12-27: what the installed Linux packages showed: the
  refusal for missing user namespaces names the step that fits where Ferris IDEA is installed, behaviour 8d; the
  proxy's folder that a crash left goes at the next start, behaviour 10; the packaged AppArmor profile loads
  under AppArmor 3 too, behaviour 15; AK-25, AK-26. v3.14 2026-12-27: agents with hosts start on Linux: the
  proxy listens on a Unix socket alone, the forwarder of behaviour 10 as built, behaviour 10a with
  what holds against each way out, what a person can do where user namespaces are refused,
  behaviours 8c, 8d, 8f, 13, AK-5, AK-23, AK-24. Up to v3.13 every such agent, the Claude Agent
  included, was refused on Linux, although behaviour 10 described it;
  v3.13 2026-12-24: what stands for the sandbox on a self-hosted
  server, behaviour 1a; v3.12 2026-12-23: the system's time zone data is
  readable on macOS, behaviour 5; without it Claude Code ends at its first date, hand test 223;
  v3.11 2026-12-16: the owner's decision of 2026-12-16
  „Sandbox Erweiterung ist okay“ (relayed by the coordinator, his answer to whether one connect-only
  path for M13.1 is fine) — `connect_socket`, the agent host's one socket, which a sandboxed
  process may connect to and nothing else: no bind, no file right, outside every root, set by the
  host alone; behaviours 9d, 12d, AK-22; v3.10 2026-12-10: the owner's decision D-1 of
  2026-12-10, revised the same day — one Unix socket by its literal path below a write root, set
  only by the launch of the Claude Agent, every other socket still denied, and no keychain;
  behaviours 9c, 12c, AK-21; v3.9 2026-12-08: the owner's decision "Ja, nur neue" —
  a sandboxed process may create new pseudo-terminal pairs of its own and use them, never an
  existing terminal of the person; on macOS through the kernel's per-pair sandbox extension, on
  Linux through a private `devpts` instance in the new root; behaviours 6b, 8h, AK-20; hand test
  221; v3.8 2026-12-08: certificate trust evaluation for
  TLS when the policy has hosts, behaviour 6a; v3.7 2026-12-08: the owner's answer "a" to Q3 —
  `keychain`, an opt-in per agent with a warning, through which `/usr/bin/security` reaches the
  person's login keychain on macOS; refused on every other system; behaviour 9b, 12b, AK-17,
  AK-18, residual risk K1; v3.6 2026-12-08: a sandboxed agent still launches
  no program outside its sandbox; the agent host opens its sign-in page for it through stand-ins
  inside its write roots, behaviour 16, AK-16, SPEC-0348 v5.3 behaviour 44; the login keychain as
  question Q3; v3.5 2026-12-08: the owner's answers to Q2 — the
  macOS key as specified with its residual risks, and on Linux the same key with the same meaning:
  the launcher brings up loopback in the sandbox's own network namespace, so the listener is
  reachable from inside the sandbox only; behaviours 8b–8d, 9a, 12a, AK-12, AK-14, AK-15; v3.4
  2026-12-08: listening on loopback by the person's
  opt-in, behaviour 9a, with what Seatbelt can and cannot narrow and the residual risks; question
  Q2; v3.3 2026-12-07: the first process builds the new root as root of the namespaces and gives
  up root before Landlock, seccomp and the program; `--offered` probes the whole namespace path,
  behaviour 8g; v3.2 2026-12-07: the launcher's steps as built, behaviour
  8f; the test seam, behaviour 14a; v3.1 2026-12-07: behaviour 8d names seccomp as the layer of P6
  also beside the namespaces; v3 2026-12-06, v2 2026-12-04, v1 2026-11-18)
- **Changes in v3:** the owner's decision of 2026-12-04 on Linux (Q1 closed): the launcher combines
  user, mount, PID and network namespaces, Landlock at the best ABI the kernel offers, feature by
  feature, and a seccomp filter (behaviours 8, 8a–8e); network agents on Linux reach the same
  allowlist proxy as on macOS, through a Unix socket bound into the namespace (behaviour 10); the
  launch is refused only when a protection of behaviour 8a cannot be given by any layer, and
  always when neither user namespaces nor Landlock are available (behaviour 8d); the Linux packages
  ship the launcher and, where AppArmor restricts user namespaces, a profile for it alone
  (behaviour 15). No protection is weaker than the macOS sandbox's.
- **Changes in v2:** the agent host starts every hosted agent through this module (behaviour 14;
  SPEC-0348 v4 behaviours 38–42), so that follow-up leaves Out of scope.
- **Sources:** `GEN` (process sandboxes: deny by default, allowed file system roots, network
  egress through a filtering proxy that the sandbox alone may reach, fail closed when the sandbox
  cannot be applied; HTTP `CONNECT` tunnels; addresses that must not be reached through a name:
  loopback, private, link-local, cloud metadata); `STD` (RFC 9110 §9.3.6 `CONNECT`; RFC 1918, RFC
  4193, RFC 6598, RFC 3927 address ranges); `DOC`/`OSS` (Apple's Seatbelt profile language as used by
  `/usr/bin/sandbox-exec -p`; Linux Landlock, kernel documentation and the `landlock` crate
  0.4.7, MIT OR Apache-2.0: access rights per ABI version, `PathBeneath` rules, scopes,
  `restrict_self`; `unshare(2)` with `CLONE_NEWUSER | CLONE_NEWNS | CLONE_NEWPID | CLONE_NEWNET`,
`user_namespaces(7)`, `mount_namespaces(7)`, `pid_namespaces(7)`, `pivot_root(2)`; `seccomp(2)` with
`SECCOMP_SET_MODE_FILTER`, classic BPF on `seccomp_data`; Ubuntu's AppArmor restriction of
unprivileged user namespaces since 23.10, `kernel.apparmor_restrict_unprivileged_userns`, lifted
per program by a profile with the `userns` rule; Flatpak's own seccomp filter, which refuses new
user namespaces inside an app); own
  tests 2026-11-18 on macOS 27.0.1 (`sandbox-exec` with `(deny default)`: `/usr/bin/true` needs to
  read the directory `/`; `(remote tcp "localhost:PORT")` lets through exactly that loopback port);
  own tests 2026-12-08 on macOS 27 for behaviour 9a (Seatbelt accepts only `*` or `localhost` as
  the host of an address; `(local tcp "localhost:*")` for `network-bind` and `network-inbound` lets a
  process bind and listen on `127.0.0.1`, `::1`, `0.0.0.0` and the machine's interface address
  alike; `network-inbound` is checked at `listen`, not per accepted peer, and a rule on the remote
  address has no effect there; `(remote tcp "localhost:*")` lets `connect` reach the machine's own
  addresses and nothing beyond them; without `network-inbound` `listen` fails, without
  `network-outbound` the connection to the own listener fails); the owner's decision of 2026-12-08
  (an agent may open a port of its own on `127.0.0.1`, by opt-in in its own configuration); the
  owner's answers to Q2 of 2026-12-08 (macOS key accepted with R1–R3: "ja"; Linux: the same
  everywhere, the agent listens on loopback inside its sandbox); `DOC` (`rtnetlink(7)`:
  `RTM_NEWLINK` with `IFF_UP` brings an interface up, which needs `CAP_NET_ADMIN` over the network
  namespace; `network_namespaces(7)`: a new network namespace has only `lo`, down; Landlock ABI 4
  `LANDLOCK_ACCESS_NET_BIND_TCP` and `LANDLOCK_ACCESS_NET_CONNECT_TCP`, rules per port only);
  ADR-0023 rules 7 (safety rules of MCP tools), 9 and 11 (agent host); ADR-0008 (every feature has
  an MCP tool); CLAUDE.md rule 12 (security first); the owner's decision of 2026-12-08 on
  pseudo-terminals ("Ja, nur neue"; the same on every system); own tests 2026-12-08 on macOS
  27.0.1 for behaviour 6b (`script` needs `pseudo-tty` and reading, writing and `ioctl` on
  `/dev/ptmx`; the extension `com.apple.sandbox.pty` admits the created pair and not a terminal
  created by another process, which a plain rule on `/dev/ttys<n>` would admit; `tty` needs the
  listing of `/dev`; the system profiles in `/System/Library/Sandbox/Profiles` use the same
  extension for dynamically allocated terminals) and on Linux 6.8 for behaviour 8h (a `devpts`
  mount with `newinstance,ptmxmode=0666,mode=620` inside a user namespace succeeds and shows
  only its own terminals; `script`, `stty` and `tty` work in a pair created through it). No observation of the reference: the
  reference has no sandbox for agent processes.
- **Feature matrix rows:** none (ROADMAP M19.9, harness phase after 1.0).

## Purpose
An agent that Ferris IDEA starts (M19.5) runs code it wrote itself or read from untrusted content. It
should be able to work in the project, and nothing else: not read the user's keys, not change files
outside the folders it was given, not send data to hosts nobody allowed. Ferris IDEA starts such a
process inside an operating system sandbox built from a policy — the folders it may read, the
folders it may write, the hosts it may reach — and refuses to start it when the sandbox cannot be
applied. The policy can be shown and checked over MCP before any agent uses it.

## Behaviour

### Policy
1. A policy has three lists: `read` (folders or files the process may read), `write` (folders or
   files it may read and change, including create, delete and rename below them) and `hosts`
   (network destinations it may reach). Everything else is denied. There is no field, setting,
   environment variable or argument that switches the sandbox off or widens it beyond the policy;
   a process that is to run without the sandbox is not started by this module at all. [GEN]
1a. v3.13: **On a self-hosted server** an agent runs in a container of its own that the server starts (SPEC-0386 behaviours
   67 to 67k), and that container stands for this sandbox. It is no loosening and nothing on the desktop can choose it: the sandbox
   cannot be applied inside a workspace's container (measured there), and the agent is never started in one. Each protection of
   behaviour 8a holds, by the engine and not by the program: P1 and P2, the project read-only, one writable worktree, a home and
   temporary folder of its own and nothing else of the machine; P3, a network with its own gateway only, which lets
   through the hosts of the definition with the refusals of behaviour 9; P4 and P5, namespaces for processes and IPC of its own,
   with no other program and no socket in them; P6, no capability, `no_new_privs` and the engine's filter, with gVisor a
   kernel of its own. Where a part cannot be made or checked, the agent is not started. [SPEC-0386, CLAUDE.md rule 12]
2. Each root must be an absolute path that exists; it is resolved to its real path (symbolic links
   followed) and the rules are written for the real path. A root is refused when it is `/`, the
   user's home folder or a folder that contains the home folder, when its path or its real path has
   a control character, a `"` or a `\`, or when there are more than 32 roots in all. A root given in both lists
   counts as a write root once; a duplicate is kept once. [GEN]
3. A host entry is `name`, `name:port`, `*.domain` or `*.domain:port`, or an IPv4 or bracketed
   IPv6 literal with an optional port; the port defaults to 443 and must be 1–65535. Names are
   1–253 characters of letters, digits, `-` and `.`, compared without case; `*.` matches one or more
   labels in front of the domain (not the domain itself) and needs a domain of at least two labels;
   a bare `*`, a wildcard inside a label, a URL, a path and more than 64 entries are refused. [GEN]
4. Validation answers every problem it finds at once, each with the entry it is about, and gives a
   validated policy only when there is none. Only a validated policy can be launched. [GEN]

### Fixed rights beside the policy
5. Both platforms let the process read a fixed set of system locations that programs need to load
   and run, and nothing of the user's: on macOS `/usr`, `/bin`, `/sbin`, `/System`,
   `/Library/Apple`, `/private/etc`, `/private/var/select`, `/private/var/db/timezone` (v3.12: the
   system's time zone data, to which links below `/usr/share` lead), the directory `/` itself (its entries,
   not below it), and the devices `/dev/null`, `/dev/zero`, `/dev/random`, `/dev/urandom`; on Linux
   `/usr`, `/bin`, `/sbin`, `/lib`, `/lib32`, `/lib64`, `/etc` and the same devices (those that
   exist). `/dev/null` may also be written. File metadata (`stat`) may be read everywhere on macOS,
   since path resolution needs it; contents and directory listings may not. Programs outside these
   locations and the policy's roots cannot be started inside the sandbox. [GEN, own tests]

### macOS: Seatbelt
6. On macOS the process is started as `/usr/bin/sandbox-exec -p <profile> -- <program> <args>`. The
   profile starts with `(deny default)` and allows only: forking; executing and reading below the
   fixed locations and the roots; writing below the write roots and `/dev/null`; `ioctl` on the
   devices; signals within the same sandbox; reading `sysctl` values; looking up exactly the Mach
   services `com.apple.system.opendirectoryd.libinfo` (user and group names),
   `com.apple.system.notification_center` and `com.apple.logd`, and no other (so no name resolution
   through `mDNSResponder` and no other system service); and, when the policy has hosts, outgoing
   TCP to the allowlist proxy's loopback port (behaviour 9) and nowhere else. Unix sockets, incoming
   connections and every other network operation stay denied. Paths are written into the profile as
   quoted literals; the quote and the backslash cannot occur (behaviour 2). [DOC, own tests]
6a. v3.8: When the policy has hosts, the macOS profile also allows looking up exactly
   `com.apple.trustd` and `com.apple.trustd.agent`, the system's certificate trust evaluation.
   Without them a TLS client in the sandbox cannot verify a server certificate: the end-to-end TLS
   through the proxy (behaviour 9) fails with `x509: OSStatus -26276` (observed 2026-12-08 with
   Antigravity's token request after sign-in). The services evaluate trust and read the system's
   trust settings; they open no connection and reach no file of the person. A policy without hosts
   gets neither. [DOC, own tests]
6b. v3.9: **Pseudo-terminals of its own (the owner's decision of 2026-12-08).** Agents run
   shell commands in a pseudo-terminal; without one Antigravity (`agy acp`) failed every command
   with `failed to create PTY: operation not permitted` (hand test 221). Asked whether a
   sandboxed agent may open pseudo-terminals, new ones only and never the person's existing
   terminals, the owner answered "Ja, nur neue", and the same on Linux (behaviour 8h). Every
   macOS profile therefore allows: the `pseudo-tty` operation; reading, writing and `ioctl` on
   `/dev/ptmx`; reading, writing and `ioctl` on a `/dev/ttys<n>` only together with the sandbox
   extension `com.apple.sandbox.pty`, which the kernel gives the process for the pair it created
   through `/dev/ptmx` (inherited by its children) and for no other terminal; and listing the
   directory `/dev` (names only, no device's contents), which `ttyname` (`tty`) needs to find the
   new terminal's name. `/dev/tty`, the person's terminals and those of other processes stay
   closed. This is the smallest set found (own tests, macOS 27): without `pseudo-tty`, or without
   any one of reading, writing and `ioctl` on `/dev/ptmx`, `openpty` fails; without `ioctl` on
   the terminal `stty` fails. The rules are in every profile, not behind a key: a pair the
   process created connects only to itself and reaches nothing outside the sandbox, and an agent
   without a terminal cannot run commands at all. Terminal `ioctl`s on its own pair (including
   pushing input with `TIOCSTI`) reach only that pair. [owner's decision 2026-12-08, DOC, own
   tests]
7. Seatbelt applies to the program and everything it starts. When `sandbox-exec` cannot apply the
   profile it does not start the program. [DOC]

### Linux: namespaces, Landlock and seccomp (v3)
8. On Linux the process is started through Ferris IDEA's launcher `ferris-idea-sandbox-launch`
   (shipped beside the Ferris IDEA executable, behaviour 15) as
   `ferris-idea-sandbox-launch <policy as JSON> -- <program> <args>`. The launcher puts three
   layers around the program, each one as strong as the kernel allows, and executes the program
   only after all of them are in place (behaviour 8c); its children inherit every layer.
   [DOC (`unshare(2)`, `user_namespaces(7)`, Landlock, `seccomp(2)`), OSS (`landlock` crate)]
8a. The protections are those of the macOS sandbox (behaviours 5–7), and each must be given by at
    least one layer:
    - **P1 files written:** only below the write roots and `/dev/null`; no truncation, rename or
      link that changes a file elsewhere;
    - **P2 files read:** only the fixed locations (behaviour 5) and the roots;
    - **P3 network:** none, except the allowlist proxy of behaviour 9 when the policy has hosts;
    - **P4 signals and tracing:** only processes inside the sandbox;
    - **P5 local services:** no Unix socket of the system or the user outside the write roots (the
      session bus, an SSH or GPG agent, a container engine), no abstract Unix socket outside the
      sandbox;
    - **P6 privileges:** `no_new_privs`; no new namespace, mount, kernel keyring, BPF program,
      `io_uring`, `userfaultfd`, performance counter or kernel module from inside; no `TIOCSTI` or
      `TIOCLINUX` to push input into a terminal.
    [GEN, behaviours 5–7]
8b. The layers and what each gives:
    - **Namespaces** (when the kernel lets an unprivileged process create a user namespace): a new
      user namespace that maps only the person's own user and group id, and in it a new mount, PID
      and network namespace. The mount namespace gets a new root, an empty `tmpfs`, into which the
      fixed locations and read roots are bound read-only and the write roots read-write, each at
      its own path, all `nosuid` and `nodev`; `/dev` holds only the devices of behaviour 5 (v3.9: and
      the private pseudo-terminals of behaviour 8h), `/proc`
      is that of the new PID namespace; then `pivot_root` and the old root is detached, so nothing
      else of the file system exists inside (P1, P2). The PID namespace shows the program only its
      own processes; the launcher stays its first process, reaps the others, passes `SIGTERM`,
      `SIGINT` and `SIGHUP` on to the program, ends with the program's exit status, and with it
      every process left inside ends (P4). The network namespace has only loopback, so no
      connection leaves it and abstract Unix sockets outside it are out of reach (P3, P5); its
      loopback stays down unless the policy has hosts (behaviour 10) or `listen_loopback`
      (behaviour 9a, v3.5).
    - **Landlock** at the highest ABI the kernel offers, each right that ABI knows: from ABI 1
      execute, read, write, create and remove for all of the file system, minus the read rights
      below the read roots and fixed locations and all rights below the write roots, from ABI 2 renames across folders, from ABI 3 truncation, from ABI 4 TCP
      `bind` and `connect` (allowed to no port, except the proxy forwarder's of behaviour 10;
      v3.5: not restricted by Landlock with `listen_loopback`, behaviour 9a), from
      ABI 5 `ioctl` on devices, from ABI 6 the scopes for signals and abstract Unix sockets, from
      the ABI that adds it the right to connect to Unix sockets in the file system, granted only
      below the write roots. A right the kernel does not know is left out, never treated as an
      error; the summary names the ABI (behaviour 12).
    - **Seccomp**, always (kernel 3.5 and later): a filter that answers `EPERM` for the system calls
      of P6 (`ptrace`, `process_vm_readv` and `process_vm_writev`, `mount`, `umount2`,
      `pivot_root`, `chroot`, `unshare`, `setns`, `clone` with a namespace flag, `keyctl`,
      `add_key`, `request_key`, `bpf`, `perf_event_open`, `userfaultfd`, the `io_uring` calls,
      `kexec_load`, `kexec_file_load`, `init_module`, `finit_module`, `delete_module`, `reboot`,
      `swapon`, `swapoff`, `acct`, `open_by_handle_at`, `ioctl` with `TIOCSTI` or `TIOCLINUX`)
      and `ENOSYS` for `clone3` (whose flags it cannot read, so the C library falls back to
      `clone`); `socket` only for `AF_UNIX`, `AF_INET` and `AF_INET6` (`AF_NETLINK` with
      `NETLINK_ROUTE` too, which name lookups use) and, without the namespaces layer, not for
      `AF_INET` and `AF_INET6` at all and not for `AF_UNIX` unless Landlock gives P5
      (`socketpair` stays allowed); a system call of another architecture's numbering ends the
      process. [DOC, OSS, GEN]
8c. In this order, each step after the one before succeeded: the namespaces (when available) and
    the new root; v3.5: loopback brought up in the network namespace (when the policy has
    `listen_loopback`, behaviour 9a, or v3.14 hosts, behaviour 10); v3.14: with hosts the
    forwarder's listener (behaviour 10); `no_new_privs`;
    Landlock; seccomp; with hosts the forwarder; executing the program. Every failure ends the launcher with exit code 125
    and one line on standard error that starts with `ferris-idea-sandbox: refused:` and names the
    step; the program is never executed after a failed step. [GEN]
8d. Before the first step the launcher checks which layers the kernel offers and which of P1–P6
    they give together (namespaces: P1–P5, and seccomp P6 always; Landlock alone: P1 needs ABI
    3, P4 and the abstract part of P5 need ABI 6, the rest of P5 is given by seccomp's refusal of
    `AF_UNIX` sockets, P3 by seccomp's refusal of `AF_INET` and `AF_INET6`). It refuses, naming each missing protection
    and the layer that would give it, when:
    - neither a user namespace can be created nor Landlock is enabled;
    - a protection of P1–P6 is given by no available layer (for example Landlock below ABI 6
      without user namespaces leaves P4 to nobody);
    - the policy has hosts and the namespaces layer is not available: Landlock's TCP rule (ABI 4)
      knows ports, not addresses, so it could not hold a process to the proxy alone;
    - v3.5: the policy has `listen_loopback` and the namespaces layer is not available: without
      the network namespace no layer could hold the listener to the sandbox's own loopback
      (Landlock knows ports, not addresses; seccomp refuses inet sockets), so the refusal names
      `listen_loopback` and the missing namespaces layer.
    There is no setting that starts a program when this check refuses. [GEN, CLAUDE.md rule 12]
    v3.14: When user namespaces are the missing layer, the refusal also says why this system refuses
    them and what a person can do, from what the kernel reports:
    - `kernel.apparmor_restrict_unprivileged_userns` is 1 (Ubuntu since 23.10): AppArmor refuses
      them; an administrator can allow them for the launcher alone, and the message gives the
      profile for the launcher's path (behaviour 15) and the command that loads it. A path with
      other characters than letters, digits, `/`, `.`, `_`, `+` and `-` is not written into a
      profile; the message then says to install Ferris IDEA in a folder without them;
      v3.15: the profile is given only where it is the right step. Before that, in this order: when
      `/etc/apparmor.d/ferris-idea-sandbox-launch` already names the launcher's path (the Debian package
      installs it), the message says that AppArmor reads it at the next start of the computer and gives only
      the command that loads it now, never to write that file; when the launcher runs from an AppImage (its
      `AppRun` stands two folders above `bin/`), the message says that a profile cannot name it and points to
      the Debian package and the archive; when the launcher or a folder above it is not root's or anybody may
      write there, the message says to install Ferris IDEA where only an administrator can write and gives no
      profile, since one for such a path would allow user namespaces to whatever is put there;
    - `kernel.unprivileged_userns_clone` or `user.max_user_namespaces` is 0: they are switched off
      for the whole system; the message names the setting and leaves the choice to the administrator;
    - otherwise: the kernel, or the container Ferris IDEA runs in, does not allow them; the message
      says to start Ferris IDEA outside the container.
    Ferris IDEA changes none of these settings, loads no profile and never asks for a password. The
    message is part of the refusal wherever it is shown (the agent's start, its dry run, MCP
    `sandbox_policy`). [GEN, CLAUDE.md rule 12]
8e. The launcher keeps the workspace's rule `forbid(unsafe_code)`: the system calls are made
    through safe bindings, and the seccomp program is built and loaded by a library chosen in the
    implementation (licence checked, own pull request for the dependency, AGENTS.md rule 14).
    [CLAUDE.md rule 12]
8f. v3.2: The launcher's steps as built. Which mandatory protections hold is decided only by
    behaviour 8d; within a layer every right the kernel knows is applied (best effort per right,
    never per protection). First the launcher asks itself, in a process of its own, what the
    kernel offers (`--offered`: the user namespace is tried for real, the Landlock ABI is the
    highest a ruleset can be created for, seccomp is there when the kernel reports it) and checks
    the layers. With the namespaces layer it enters the new user, mount, PID and network
    namespaces and starts itself again as the PID namespace's first process (`--inner`), which
    builds the new root of behaviour 8b on an empty `tmpfs`, mounts `/proc` of the new PID
    namespace (readable through Landlock too, since it shows only the sandbox's processes),
    detaches the old root, makes the new root read-only, applies Landlock and seccomp and starts
    the program; `SIGTERM`, `SIGINT` and `SIGHUP` pass from the launcher through it to the program,
    and both end with the program's exit status (128 plus the signal when a signal ended it).
    Without the namespaces layer the launcher applies Landlock and seccomp to itself and executes
    the program. A working folder outside the roots becomes `/`. The probe of behaviour 11 prints
    the layers and the protections each gives, which the summary of behaviour 12 carries. v3.14:
    For a policy with hosts the launcher needs `--proxy <socket>` between the policy and what to run,
    the absolute path of the proxy's socket (behaviour 10); hosts without it, it without hosts, or a
    path that is no Unix socket are refused. [GEN]

8g. v3.3: Giving up root. An `execve` by a process whose user id is not 0 in its user namespace
    drops every capability, so a first process started with the person's own ids mapped could not
    build the new root. The launcher therefore maps the person's user and group id to 0 in the
    launch namespaces (only those ids, nothing else); the first process builds the new root with
    the capabilities this gives, then enters a user namespace below in which only the person's own
    ids exist, mapped to the person outside, and executes itself again as the same process. That
    `execve` drops every capability; the launcher refuses unless no effective, permitted,
    inheritable or ambient capability is left, then applies Landlock (or, at ABI 0 with the
    namespaces layer, `no_new_privs` alone) and seccomp and starts the program. The mount, PID and
    network namespaces belong to the namespace above, so nothing inside can change them. The
    program sees the person's own ids. `--offered` counts the namespaces layer only when a probe
    through the whole path (namespaces, new root, giving up root, Landlock, seccomp) succeeds,
    since where AppArmor restricts user namespaces `unshare` succeeds and the mounts fail; without
    it the launch goes on with Landlock and seccomp alone or is refused by behaviour 8d. [DOC
    (`user_namespaces(7)`, `capabilities(7)`), GEN]

8h. v3.9: **Pseudo-terminals of its own on Linux** (behaviour 6b, the same decision). With the
    namespaces layer the first process mounts a new `devpts` instance at `/dev/pts` of the new
    root (`newinstance,ptmxmode=0666,mode=620`, `nosuid`, `noexec`; no `gid=`, since the `tty`
    group is not mapped in the user namespace) and makes `/dev/ptmx` a link to `pts/ptmx`. Only
    the pairs created inside exist in that instance; the host's `/dev/pts`, with the person's
    terminals, and `/dev/tty` do not exist in the new root. Landlock allows reading, writing and
    (from ABI 5) device `ioctl`s below `/dev/pts` (no execute, create, remove or listing), only
    then and only when the instance is mounted. The seccomp filter lets the `ioctl`s of a new pair
    through (`TIOCGPTN`, `TIOCSPTLCK`, `TIOCGPTPEER`, `TIOCSCTTY`, the `termios` and window size
    requests); `TIOCSTI` and `TIOCLINUX` stay refused (P6). Where the kernel refuses the `devpts`
    mount the new root has no pseudo-terminal, as before v3.9: that takes a right away and gives
    none, so it is not a failure of behaviour 8c. Without the namespaces layer (Landlock and
    seccomp alone) `/dev/pts` is the host's and Landlock knows paths, not who created a terminal,
    so no rule could tell a new pair from the person's terminals; there the process gets no
    pseudo-terminal (deviation from behaviour 6b, as narrow as the layers allow). [owner's
    decision 2026-12-08, DOC (`pts(4)`, `mount(8)` devpts options, kernel documentation
    `filesystems/devpts`), own tests]

### Network allowlist
9. When the policy has hosts, Ferris IDEA starts an allowlist proxy for that process: an HTTP proxy on
   `127.0.0.1` with a port of its own, which accepts only `CONNECT host:port` (other methods: `405`),
   reads a request head of at most 8 KiB within 10 seconds, and opens the tunnel only when the
   destination matches a host entry (behaviour 3) — otherwise `403`. A destination given by name is
   resolved by the proxy; when any address it resolves to is loopback, unspecified, private (RFC
   1918, RFC 4193), shared (RFC 6598), link-local (RFC 3927, `fe80::/10`, including the metadata
   address `169.254.169.254`), multicast or broadcast, the tunnel is refused, so a name cannot point
   the process at the machine or the local network. An IP literal is reached only when that literal
   is itself an entry. At most 64 tunnels are open at once. The process gets `HTTPS_PROXY`,
   `HTTP_PROXY` and `ALL_PROXY` (and their lower-case forms) naming the proxy; whatever does not use
   them has no network. Each decision (destination, allowed or refused, reason) is kept for the
   process's summary (behaviour 12). The proxy lives as long as the sandboxed process. [GEN, STD]
10. On Linux (v3; v3.14 as built) the proxy of behaviour 9 listens on a Unix socket instead, and on
    no port of the machine, so no other user and no other program finds it on loopback. The socket
    lies in a folder of its own that only the person can open (`0700`, created new, never an existing
    one), outside every write root, and goes with the proxy. With hosts, the launcher binds the
    socket alone into the new root, read-only (as behaviour 9d does: it can be connected to, not
    replaced); brings up loopback in the sandbox's network namespace as in behaviour 9a; and, when
    the first process has given up root (behaviour 8g), listens on `127.0.0.1:3128` of that namespace.
    After Landlock and seccomp the same process starts the forwarder, threads that pass each
    connection on to the socket and nothing else, at most 128 at once. The program gets the proxy
    variables of behaviour 9 naming `127.0.0.1:3128` and so reaches exactly the hosts of the policy,
    with the same decisions and refusals. Landlock (ABI 4 and later) allows TCP `connect` to that
    port and `bind` to none, unless `listen_loopback` is set (behaviour 9a); from ABI 9 the socket
    alone gets the right to be connected to. Without hosts there is no socket, no forwarder and
    loopback stays down. [GEN, STD, DOC (`network_namespaces(7)`, `unix(7)`)]
    - **Where the list is enforced:** in the proxy, a part of Ferris IDEA outside the sandbox. The
      forwarder decides nothing: it is the sandbox's first process with the program's own rights and
      no capability. A program that took it over, or connects to the socket itself, reaches the same
      proxy and the same list.
    - **When it ends:** a proxy or forwarder that is gone leaves the program without network, never
      with another one.
    - v3.15: **After a crash** the folder stays, with the socket nobody answers any more. The next proxy on a
      socket removes such folders below the same temporary folder: only the person's own real folders of the
      proxy's name, older than a minute, whose socket is absent or refuses a connection; only the socket is
      deleted and then the folder if it is empty. A failure is ignored: it never stops the start.
10a. v3.14: **What holds against each way out**, on Linux; nothing of it relies on the program's
    good will:
    - **Another host:** the proxy answers `403`; the decision is in the summary.
    - **An address directly, IPv4 or IPv6, or a program that ignores the proxy variables:** the
      network namespace has only loopback and no route, so no packet leaves it (behaviour 8b).
    - **Name lookups:** there is no name server inside and no way to one outside; UDP stays on the
      sandbox's own loopback. The proxy resolves the name of an allowed host, and only that.
    - **Private, link-local, shared and loopback addresses:** through the proxy only when that very
      address is an entry; a listed name that leads to one is refused (behaviour 9). Cloud metadata
      addresses are never reached (SPEC-0387 behaviour 7). The machine's own loopback is not the
      sandbox's: `127.0.0.1` inside reaches the sandbox's processes only.
    - **Redirects:** the proxy follows none. The program asks for the new destination like for any
      other, and it is checked the same.
    - **Listening:** where Landlock is below ABI 4, a program with hosts may listen on the
      sandbox's own loopback, which nobody outside reaches (behaviour 9a, L1 and L2).
    - **Residual, the same on macOS:** **N1** the tunnel is encrypted end to end, so what goes to an
      allowed host is not looked at: the program can send that host whatever it may read, and a host
      behind a shared front (a content delivery network) can be asked for another site of that front.
      An entry is therefore trust in the host's operator. [GEN, CLAUDE.md rule 12]

9a. v3.4: **Listening on loopback (the owner's decision of 2026-12-08).** A policy may carry
    `listen_loopback`, a boolean that is false unless given; any other value is refused, like any
    unknown key. In the agent host only the person sets it, in their own settings file (SPEC-0348
    behaviour 42); no tool call, workspace file or agent can. It is meant for a program that starts
    a server of its own on loopback and talks to it, such as an agent that starts its language
    server on `127.0.0.1:0` and connects to it. With it the process may also listen for TCP
    connections and connect to TCP listeners on this machine (on Linux: inside its sandbox, v3.5);
    nothing else changes: no UDP beyond the sandbox (on Linux UDP stays inside it, L1), nothing
    outward beyond the machine, hosts only through the proxy (behaviour 9), the proxy's refusal of
    names that resolve to loopback unchanged. [GEN, own tests]
    - **macOS:** the profile gains exactly `(allow network-bind (local tcp "localhost:*"))`,
      `(allow network-inbound (local tcp "localhost:*"))` and
      `(allow network-outbound (remote tcp "localhost:*"))`. These are the narrowest rules Seatbelt
      can write: it names no address but `*` and `localhost`, and its `localhost` matches, for
      `bind` and `listen`, every address of the machine (`0.0.0.0` included) and, for `connect`,
      the machine's own addresses (loopback and its interface addresses), not other machines. The
      port of a listener bound to port 0 is not known when the profile is written, so the
      connection cannot be held to the process's own listener either.
    - **Linux (v3.5, the owner's answer to Q2):** the same key with the same meaning; the agent
      listens on loopback inside its sandbox. It needs the namespaces layer (behaviour 8d). The
      sandbox's first process, while it still holds the capabilities of the launch namespaces
      (behaviour 8g), brings up `lo` of the sandbox's own network namespace with one
      `RTM_NEWLINK` request (`IFF_UP`) over a `NETLINK_ROUTE` socket and refuses the launch when
      the kernel does not acknowledge it; nothing else of the network changes: no other interface,
      no route, no address beyond `lo`'s own `127.0.0.1` and `::1`. Landlock's TCP rights of
      behaviour 8b are not restricted with the key, since the port of a listener on port 0 is not
      known in advance and Landlock knows ports, not addresses; the network namespace holds every
      socket to that loopback. Seccomp is unchanged (inet sockets were already allowed with the
      namespaces layer). Without the key `lo` stays down and Landlock (ABI 4 and later) allows
      TCP `bind` and `connect` to no port (behaviour 8b; the launcher sets this right from v3.5
      on, which earlier versions specified but did not apply).
    - **What the Linux listener reaches and who reaches it:** the sandbox's loopback is its own:
      only processes inside the sandbox can connect to the listener, and the process reaches no
      listener of the machine (the person's databases, development servers, other programs) and
      nothing outward. None of R1–R3 below holds on Linux. Residual, by design: **L1** within the
      sandbox, TCP and UDP between its own processes on that loopback are not narrowed to one
      port (they reach only the sandbox's own processes, which share every other right anyway);
      **L2** the person's own programs (a browser, Ferris IDEA) cannot reach the listener either,
      so a server the agent starts for the person to open is not reachable from outside the
      sandbox on Linux, unlike on macOS. [GEN, DOC (`network_namespaces(7)`, `rtnetlink(7)`)]
    - **Residual risks on macOS** (stated with the key; accepted by the owner's answer to Q2,
      2026-12-08):
      **R1** the process can also bind `0.0.0.0` or an interface address, so a listener can be
      reachable from other machines on the network unless the system firewall refuses it;
      **R2** it can connect to every TCP port on this machine, so it reaches local services that
      listen there (databases, development servers, local APIs of other programs), which the
      allowlist proxy otherwise keeps from it; **R3** the loopback interface is shared with the
      host: every other local process, of this user or another, can connect to its listener.
      The decision named a port of its own on `127.0.0.1`; R1 and R2 go beyond it.
12a. v3.4: The summary of behaviour 12 carries `listen_loopback`, and the agent host's start entry
    says `listens on loopback` when it is set (SPEC-0348 behaviour 41); v3.5: on Linux too.
    [GEN]

9b. v3.7: **The login keychain (the owner's answer "a" to Q3, 2026-12-08).** Asked "a)
    `keychain = true` als Opt-in pro Agent mit Warnhinweis, oder c) kein Schlüsselbund?", the
    owner answered "a". Option b (brokering only named items to the agent) proved impossible:
    agents such as Antigravity reach the keychain through a library that runs
    `/usr/bin/security find-generic-password` by its absolute path, so a stand-in on `PATH`
    never runs, and they have no sign-in kept in a file. A policy may therefore carry
    `keychain`, a boolean that is false unless given; any other value is refused, like any
    unknown key. In the agent host only the person sets it, in their own settings file (SPEC-0348
    behaviour 42); no tool call, workspace file or agent can.
    - **Validation:** with the key the policy needs the home folder, and `<home>/Library/Keychains`
      must exist; it is resolved to its real path, which must not contain a control character, a
      `"` or a `\`. Otherwise the entry `keychain` is a problem (behaviour 4).
    - **macOS:** the profile gains exactly `(allow mach-lookup (global-name
      "com.apple.SecurityServer"))` and reading and writing, by regular expressions on that
      folder's real path (written literally, every character but letters, digits and `/` escaped),
      of the keychain files directly in it (names ending in `.keychain-db`, and the temporary
      files beside them whose names start with such a name) and of their lock files `.fl<hex>`.
      No subfolder (the data protection keychain), no other file of the folder, no other Mach
      service. `/usr/bin/security` runs already, being below `/usr` (behaviour 5). This is the
      smallest set found by trying, rule by rule, on a throwaway keychain (own tests 2026-12-08,
      macOS 27): without the security server nothing is found; reading an item needs the
      keychain file; adding one also needs its lock file and the temporary files beside it.
    - **Every other system:** there is no macOS login keychain, so validation refuses the key
      with a named reason and nothing starts; `SandboxCommand` refuses a validated one on any
      mechanism but Seatbelt as a second line. The Linux equivalent, the Secret Service over the
      session bus (`org.freedesktop.secrets`), would need the session bus inside the sandbox,
      which P5 forbids; it is open point Q4, not specified further.
    - **Residual risk K1** (stated with the key; accepted by the owner's answer "a"): with the key
      the agent can read every keychain item that the keychain hands to `/usr/bin/security`
      without a prompt, not only its own — every item whose access list trusts
      `/usr/bin/security` or every application, in every keychain file of that folder — and add,
      change or delete such items. Items that ask the person first still ask. The key does not
      widen files, network or programs beyond that.
9c. v3.10: **One Unix socket (the owner's decision D-1 of 2026-12-10).** A policy may carry
    `unix_socket`, the absolute path of one Unix socket. Validation resolves its folder, which
    must exist and lie below one of the resolved write roots (not be one); the name must be a
    plain file name; neither may contain a control character, a `"` or a `\`; and the resolved
    path must fit the 103 bytes of a socket address (`sun_path` with its closing NUL on macOS).
    Otherwise the entry is a problem (behaviour 4). The socket itself need not exist yet.
    - **macOS:** the profile gains exactly `(allow network-bind (local unix-socket (path-literal
      "<path>")))` and `(allow network-outbound (remote unix-socket (path-literal "<path>")))` for
      the resolved path; every other Unix socket stays denied by `(deny default)`, those of other
      processes included. Seatbelt matches the resolved path, so the socket named through a link
      (`/tmp`, `/var`) is the same one (own tests 2026-12-10, macOS 27). Creating the socket file
      is a write below its root already.
    - **Linux:** the write roots already decide which socket files the process can make and reach
      (behaviour 8); the key changes nothing there.
    - **Who sets it:** only the launch of the Claude Agent, for its bridge socket in its session
      folder (SPEC-0368 v2.3 behaviour 39). The agent host never reads it from or writes it to
      `agent-host.toml`, no tool call sets it, and the host refuses it for every other agent.
    - **No keychain:** the decision first allowed reading Claude Code's one keychain item; it was
      revised the same day, because Seatbelt cannot narrow the keychain to one item (the security
      server hands out every item it trusts the caller with, behaviour 9b K1). The sign-in comes
      from a token in the vault instead (SPEC-0368 behaviour 39); `unix_socket` adds no keychain
      rule.
9d. v3.11: **Connect only, to the host's one socket (the owner's decision of 2026-12-16,
    „Sandbox Erweiterung ist okay“, relayed by the coordinator).** A policy may carry
    `connect_socket`, the absolute path of one existing Unix socket of the agent host, through
    which a hosted agent asks its conductor's host to start an agent (SPEC-0349 v3). This widens
    the sandbox by exactly one connect path; it is separate from `unix_socket` (behaviour 9c) and
    never takes its place.
    - **Validation:** the whole path is resolved (so a link cannot later point elsewhere); it must
      exist and be a Unix socket, lie outside every resolved read and write root (so the process
      can neither make, replace nor remove it), contain no control character, `"` or `\`, and fit
      the 103 bytes of a socket address. Otherwise the entry is a problem (behaviour 4).
    - **macOS:** the profile gains exactly `(allow network-outbound (remote unix-socket
      (path-literal "<path>")))`: no `network-bind`, and no file right on the socket or its
      folder. Every other socket stays denied by `(deny default)`.
    - **Linux:** with the namespaces layer the socket alone is bound read-only into the new root
      at its path (a read-only mount does not stop `connect`; nothing else of its folder is
      there). From Landlock ABI 9 the socket alone gets `LANDLOCK_ACCESS_FS_RESOLVE_UNIX`. With
      neither, the seccomp filter allows no Unix socket (behaviour 8), so the socket stays closed
      and the agent cannot delegate; the launch itself is not refused for it.
    - **Who sets it:** only the agent host, when it starts an agent; never `agent-host.toml`, a
      configuration file of the person, a tool call (the `sandbox_*` tools build their policy
      without it) or the agent. [owner's decision 2026-12-16]
12b. v3.7: The summary of behaviour 12 carries `keychain`; the agent host says "may read your
    login keychain" in the start entry and shows a warning wherever the agent is shown (SPEC-0348
    v5.4 behaviour 42, SPEC-0363 v1.4). [GEN]
12c. v3.10: The summary of behaviour 12 carries `unix_socket` when set; the agent host's start
    entry says `its own Unix socket <path>` (SPEC-0348 behaviour 41). [GEN]
12d. v3.11: The summary carries `connect_socket` as whether only, never its path; the start entry
    says `may connect to the host's one socket`. The path, which names a one-time socket, goes
    into no summary, log or answer. [GEN]

### Launch
11. A launch takes a validated policy, the program, its arguments, its working folder and its
    environment. The environment is exactly what the caller gives plus the proxy variables
    (behaviour 9): nothing is inherited from Ferris IDEA. Before the program starts, Ferris IDEA starts
    the same sandbox around a probe (macOS: `/usr/bin/true`; Linux: the launcher's `--probe`, which
    does every step of behaviour 8c except executing a program and answers the layers it applied) and refuses the launch with the
    probe's reason when it fails. On every other operating system, and when the launcher or
    `sandbox-exec` is missing, the launch is refused. A refusal never falls back to starting the
    program without the sandbox. [GEN]
12. A sandboxed process has a summary that the agent host shows per agent (M19.5): the mechanism
    (`macos-seatbelt` or `linux-landlock`; the Linux name is kept for existing clients), the
    resolved read roots, write roots and hosts, the proxy port when there is one, the proxy's
    decisions, and on Linux (v3) `layers`: whether the namespaces applied, the Landlock ABI (0 when
    Landlock is not enabled), that seccomp applied, and which of P1–P6 each layer gives. [GEN]

### MCP
13. The MCP tool `sandbox_policy` shows and checks a policy without starting anything: arguments
    `read`, `write` and `hosts` (paths relative to the workspace root are taken below it); without
    any argument it shows the default policy of an agent in this workspace: the workspace root as the
    only write root, no read roots, no hosts. It answers `valid`, `problems` (entry and message), the
    resolved `policy`, the `mechanism` of this machine with `available` and `reason` (macOS:
    `sandbox-exec` is present; Linux (v3): the check of behaviour 8d, with the layers and the
    protections each gives, so a refusal names what is missing; other systems: not available), the fixed locations
    of behaviour 5, and on macOS the Seatbelt `profile` (with the proxy port left open, since it is
    chosen at launch). On Linux a policy with hosts is valid (v3.14: earlier versions answered `valid: false`); when the namespaces layer is missing, `available`
    is false for it with the reason of behaviour 8d. It needs no right and changes nothing. [ADR-0008, ADR-0023 rule 7]

### Agent host (v2)
14. The agent host of SPEC-0348 starts every hosted agent with `SandboxCommand` and nothing else:
    its policy is built from the workspace, the agent's program files, a private temporary folder
    and the person's `[agent.sandbox]` (SPEC-0348 v4 behaviours 38, 39, 42); a refusal of this
    module refuses the start with its reason (SPEC-0348 v4 behaviour 40); and the summary of
    behaviour 12 is shown per agent (SPEC-0348 v4 behaviour 41). [GEN]
14a. v3.2: Only for tests, the agent host compiled into its own crate's unit tests (`cfg(test)`,
    never into the product) may start an agent without the sandbox on a machine where the sandbox
    cannot be applied, so the logic around agents (queue, approvals, transcript) is tested on every
    machine; where the sandbox can be applied it is used as always. The product has no setting,
    environment variable or build feature that does this, and a test checks that a host without
    the seam refuses the start with the reason of behaviour 8d. A test that starts an agent through
    the product's MCP server cannot use the seam; on a machine without the sandbox it is
    quarantined with an issue and an expiry date until the machine can apply it.
    [CLAUDE.md rule 12]

### Linux packages (v3)
15. Every Linux package of SPEC-0354 (deb, rpm, AppImage, Flatpak, the archive) ships
    `ferris-idea-sandbox-launch` beside the `ferris-idea` executable, built from the same commit.
    Where AppArmor restricts unprivileged user namespaces (`kernel.apparmor_restrict_unprivileged_userns`,
    Ubuntu since 23.10), the deb and rpm packages install a profile that allows the `userns` rule to
    that launcher's installed path alone and is otherwise unconfined, as browsers do for their
    sandboxes; nothing else of the system changes, and no `sysctl` is set. v3.15: The packaged profile
    pins the policy ABI 3.0 and has no `userns` rule. That ABI knows no user namespace mediation, so for
    this one path nothing refuses them, on AppArmor 4 and 5 as with the rule; AppArmor 3 cannot read
    the rule or the ABI 4.0, and one profile it cannot read makes its whole service fail. The AppImage and the
    archive name this step in their installation notes. Inside Flatpak, whose own filter refuses new
    user namespaces, the launcher works with Landlock and seccomp alone (behaviour 8d) and network
    agents are refused there with that reason. [GEN, SPEC-0354]

### Programs outside the sandbox (v3.6)
16. A sandboxed process still starts no program outside the sandbox and reaches no system service
    that would start one for it (on macOS Launch Services, which `open` uses; behaviour 6). For a
    sign-in page the agent host offers a channel inside the policy instead (SPEC-0348 v5.3
    behaviour 44, the owner's decision of 2026-12-08): stand-ins of `open` and `xdg-open` first on
    the process's `PATH` and in `BROWSER`, in a write root, that only write the address into a
    folder of that write root; Ferris IDEA checks it and opens it on the person's click. The
    profile and the launcher gain no rule for it. Rejected: a key that lets the process run
    `/usr/bin/open` itself, which would hand every program the person has to anything inside the
    sandbox. [owner's decision 2026-12-08, CLAUDE.md rule 12]

## Acceptance criteria
- **AK-1** Validation refuses a relative root, a missing root, `/`, the home folder and a folder
  above it, a path with `"`, more than 32 roots, a bare `*`, `*.com`, a wildcard inside a label, a
  URL, port 0 and more than 64 hosts, each with its entry; it resolves symbolic links of roots,
  merges a root given twice, and accepts `api.example.com`, `*.example.com:8443`, `10.1.2.3:80` and
  `[2001:db8::1]` (`crates/sandbox/src/policy.rs` tests).
- **AK-2** The Seatbelt profile of a policy starts with `(deny default)`, allows writing only below
  the write roots and `/dev/null`, names exactly the three Mach services, and allows outgoing
  network only as `localhost:<proxy port>` when there are hosts and not at all without
  (`crates/sandbox/src/seatbelt.rs` tests).
- **AK-3** The allowlist proxy tunnels `CONNECT` to an allowed IP literal, answers `403` for a
  destination that is not allowed and for a listed name that resolves to loopback, and `405` for
  `GET`, and records each decision (`crates/sandbox/tests/it/proxy.rs`, `crates/sandbox/src/proxy.rs` tests for the address ranges).
- **AK-4** On macOS (tests compiled only there): inside the sandbox a write below the write root
  succeeds, a write to another folder and a read of a file outside the roots fail, a direct TCP
  connection to a listener on `127.0.0.1` fails, and through the proxy the allowed listener is
  reached and a non-allowed one is refused (`crates/sandbox/tests/it/macos.rs`).
- **AK-5** v3, on Linux (tests compiled only there): with user namespaces, inside the sandbox a
  write below the write root succeeds, a write elsewhere, a truncation of a file outside and a read
  outside the roots fail, `/proc` lists only the sandbox's processes, a signal to the parent fails,
  connecting to `127.0.0.1` outside and to a Unix socket outside the write roots fails, and `unshare`
  and `ptrace` answer `EPERM`; with hosts, the allowed listener is reached through the proxy and a
  non-allowed one is refused (v3.14: AK-23); ending the program ends every process it left inside
  (`crates/sandbox/tests/it/linux.rs`).
- **AK-9** v3: the check of behaviour 8d, given the layers as data, refuses without user
  namespaces and Landlock, refuses Landlock ABI 5 without namespaces naming P4, refuses hosts
  without namespaces, and accepts namespaces with Landlock 0, 4 and 9 and Landlock 6 alone without
  hosts, each answer naming the layers per protection (`crates/sandbox/src/linux.rs` tests).
- **AK-10** v3: the seccomp program answers `EPERM` for each system call of P6 and `ENOSYS` for
  `clone3`, allows `socketpair(AF_UNIX)`, and allows `socket(AF_INET)` only with the namespaces
  layer (`crates/sandbox/src/linux.rs` tests on the built program; on Linux a launched probe).
- **AK-11** v3: the deb and rpm packages contain the launcher beside the executable and the
  AppArmor profile for its path only; the package build fails without the launcher
  (`packaging/linux` checks).
- **AK-6** A launch on an unsupported system, with a missing launcher, or whose probe fails is
  refused and nothing is started (`crates/sandbox/src/lib.rs` tests).
- **AK-7** MCP `sandbox_policy` without arguments shows the workspace root as the write root and no
  hosts; with a bad entry it answers `valid: false` and the problem; on macOS it includes the
  profile (`crates/mcp/tests/it/sandbox.rs`).

- **AK-8** v2: the agent host starts a hosted agent only inside this module's sandbox and refuses
  the start with this module's reason (SPEC-0348 v4 AK-12, AK-13) (behaviour 14).
- **AK-12** v3.4: `listen_loopback` is false unless given and is carried into the validated
  policy and the launcher's form; `"yes"`, `1`, `null` and an unknown key are refused; the profile
  gains exactly the three TCP rules on `localhost` with it, with or without hosts, and none without
  it; v3.5: `SandboxCommand` no longer refuses it on Linux before the launcher's check
  (`crates/sandbox/src/policy.rs`, `seatbelt.rs` and `lib.rs` tests) (behaviour 9a).
- **AK-13** v3.4, on macOS: with `listen_loopback` the sandboxed process listens on `127.0.0.1:0`
  and `[::1]:0` and connects to its own listener; a connection to an address outside the machine
  and a UDP socket stay denied; without the key binding `127.0.0.1` fails; binding `0.0.0.0`
  succeeds (R1), so a macOS release that narrows it makes the test fail and the residual risk be
  revisited (`crates/sandbox/tests/it/macos.rs`) (behaviour 9a).
- **AK-14** v3.5: the check of behaviour 8d refuses `listen_loopback` without the namespaces layer
  naming the key, and accepts it with that layer at Landlock 0, 4 and 9; the launcher restricts
  Landlock's TCP rights (ABI 4 and later) only without the key; the request that brings up `lo` is
  one `RTM_NEWLINK` with `NLM_F_REQUEST | NLM_F_ACK`, the interface's index and `IFF_UP` in both
  flags and change mask, and only an acknowledgement with error 0 and the request's sequence number
  counts (`crates/sandbox/src/layers.rs` tests; `crates/sandbox/src/linux.rs` tests, Linux only)
  (behaviours 8c, 8d, 9a).
- **AK-15** v3.5, on Linux with the namespaces layer (tests compiled only on Linux; where the
  launcher's probe says the layer is missing, the launch must be refused naming
  `listen_loopback`): with `listen_loopback` the sandboxed process listens on `127.0.0.1:0`,
  connects to its own listener and passes a byte through, while a connection to a listener of the
  machine on `127.0.0.1` outside the sandbox fails; without the key binding or connecting on
  `127.0.0.1` fails (`crates/sandbox/tests/it/linux.rs`) (behaviour 9a).

- **AK-16** v3.6, on macOS (and on Linux where the sandbox can be applied): an agent inside the
  sandbox that runs `open <address>` from its `PATH` reaches the stand-in, and the host receives
  the address without any rule added to the profile
  (`agent_host::tests::a_sign_in_page_the_agent_opens_is_shown_for_the_person`) (behaviour 16).

- **AK-17** v3.7: `keychain` is false unless given; `"yes"`, `1`, `null` and an unknown key are
  refused; with it validation needs `<home>/Library/Keychains`, carries the resolved folder and
  the launcher's form carries the key; on macOS the profile gains exactly the security server and
  the two regular expressions on that folder, and none of them without the key; on every other
  system validation refuses the key and `SandboxCommand` refuses a validated policy with it on any
  mechanism but Seatbelt (`crates/sandbox/src/policy.rs`, `seatbelt.rs` and `lib.rs` tests)
  (behaviour 9b).
- **AK-18** v3.7, on macOS: with a throwaway keychain file in a throwaway home folder (never the
  person's own keychains; the search list is put back as it was), a sandboxed
  `/usr/bin/security find-generic-password` finds the test item and `add-generic-password` adds
  one with the key; without the key both fail (`crates/sandbox/tests/it/macos.rs`) (behaviour 9b).
- **AK-19** v3.8, on macOS: a profile for a policy with hosts allows looking up exactly
  `com.apple.trustd` and `com.apple.trustd.agent`; one without hosts allows neither (behaviour 6a).

- **AK-20** v3.9: every Seatbelt profile allows `pseudo-tty`, `/dev/ptmx` and a `/dev/ttys<n>`
  only with the extension `com.apple.sandbox.pty`, lists `/dev`, and never names `/dev/tty`
  (`seatbelt::tests::profile_allows_only_pseudo_terminals_of_its_own`); on macOS a sandboxed
  `script` creates a new pair and runs `stty` and `tty` in it, while a terminal created outside the
  sandbox and `/dev/tty` cannot be opened (`macos::seatbelt_allows_new_pseudo_terminals_and_no_existing_one`);
  on Linux the private instance is a new one with `ptmx` open to the sandbox and terminal rights
  only (`linux::tests::the_private_pseudo_terminals_are_a_new_instance_with_terminal_rights_only`),
  the seccomp filter lets a new pair's `ioctl`s through
  (`seccomp::tests::the_filter_refuses_p6_and_limits_sockets_to_the_layers`), and with the
  namespaces layer a sandboxed `script` works in a new pair while a terminal created outside and
  `/dev/tty` cannot be opened; with Landlock alone no pair can be created
  (`linux::new_pseudo_terminals_only_in_the_private_devpts`) (behaviours 6b, 8h).
- **AK-21** v3.10: validation takes a socket below a write root with its folder resolved and
  refuses a relative one, one outside every write root, one in a read root, one whose folder is
  missing and one too long (`policy::tests::the_unix_socket_lies_below_a_write_root`); the profile
  gains exactly the two rules for the literal path and nothing of the keychain
  (`seatbelt::tests::unix_socket_adds_only_its_one_path`); on macOS a sandboxed process binds,
  connects to and passes a byte through exactly that socket, also named through the `/tmp` link,
  while another socket in the same root, a socket another process listens on outside and a
  keychain file stay closed, and without the key the named socket is closed too
  (`macos::unix_socket_opens_exactly_one_socket_and_no_keychain`) (behaviour 9c).

- **AK-22** v3.11: validation takes the host's socket resolved whole when it exists, is a socket and
  lies outside every root, refuses a relative path, a missing socket, a plain file and a socket in
  a write or a read root, and keeps it through the launcher's JSON form
  (`policy::tests::the_host_socket_exists_and_lies_outside_every_root`); the profile gains exactly
  the one connect rule, no bind and no file right
  (`seatbelt::tests::connect_socket_adds_only_a_connect_to_its_one_path`); on macOS a sandboxed
  process connects to that socket, also named through the `/tmp` link, cannot remove or bind its
  path nor reach another socket listening in the same folder, the socket is still there
  afterwards, and without the key it is closed
  (`macos::connect_socket_reaches_only_the_host_socket_and_cannot_replace_it`); on Linux the same
  with the namespaces layer or Landlock ABI 9, and closed without both
  (`linux::connect_socket_reaches_only_the_host_socket_and_cannot_replace_it`) (behaviours 9d,
  12d).

- **AK-23** v3.14, on Linux: a made-up agent whose policy names its provider, a listener of the
  machine, gets the provider's answer through the proxy; refused by the proxy are the redirect the
  provider answers with, another listener, a listed name that resolves to loopback, a private, a
  metadata and an IPv6 address; refused by the namespace are direct connections to the provider, to
  another listener and to IPv4 and IPv6 addresses elsewhere, and a datagram to a name server's stand-in
  does not arrive; connecting to the proxy's socket directly gives the same refusal, and the socket
  cannot be removed; the summary counts exactly these decisions; the proxy's folder is `0700` and
  gone afterwards. Without the namespaces layer the launch is refused with the reason of behaviour 8d
  and nothing starts (`linux::a_network_agent_reaches_only_its_provider`,
  `proxy::the_proxy_on_a_socket_serves_only_its_folder`) (behaviours 10, 10a).
- **AK-24** v3.14: the refusal for missing user namespaces names the cause and the step for each of the three cases of
  behaviour 8d, writes a path into a profile only when it has none but the allowed characters
  (`layers::tests::the_refusal_says_why_and_what_a_person_can_do`); `SandboxCommand` gives the
  launcher `--proxy` with a socket exactly when the policy has hosts, and refuses a proxy folder in
  a write root (`crates/sandbox/src/lib.rs` tests); the launcher refuses hosts without `--proxy`, `--proxy` without hosts and a path that is no socket
  (`linux::the_launcher_needs_the_proxy_socket_exactly_with_hosts`) (behaviours 8d, 8f, 10).
- **AK-25** v3.15: the refusal gives the profile only for a launcher in root's folders without an installed
  profile; with one it gives the command that loads it, for an AppImage the other packages, and in a folder that is
  not root's the install step, each without a profile to write
  (`layers::tests::the_refusal_names_the_step_that_fits_the_place`) (behaviour 8d).
- **AK-26** v3.15: a start on a socket removes the folder a crash left and keeps the folder of a living proxy,
  a new one, one with other files in it and a link of that name
  (`proxy::tests::the_folder_a_crash_left_goes_at_the_next_start`) (behaviour 10).

## Out of scope
- Choosing a policy per agent in the window (the agent host's start in the sandbox and its summary
  are behaviour 14 since v2).
- Containers as a third mechanism, Windows, and the web IDE's sandbox (M18.5).
- Limits on CPU, memory and processes; secrets handed into the sandbox (M19.15).
- Plain-HTTP forwarding through the proxy (only `CONNECT`), and name resolution inside the sandbox.

## Known deviations from the reference
None: the reference has no sandbox for agent processes. Deviation from the intended design: on
macOS `listen_loopback` cannot be held to loopback and to the process's own port (behaviour 9a,
R1–R3; accepted by the owner, Q2). On Linux without the namespaces layer a sandboxed process gets
no pseudo-terminal, narrower than behaviour 6b (behaviour 8h), and a process with hosts is not
started (behaviour 8d). On Linux the listener is narrower than the decision's wording
(reachable from inside the sandbox only, L2).

## Open questions
- **Q4** (open, 2026-12-08): on Linux an agent's sign-in kept through the Secret Service
  (`org.freedesktop.secrets` on the session bus) cannot be reached inside the sandbox, which
  allows no Unix socket of the user outside the write roots (P5). A broker of the session bus
  limited to that service, or a per-agent collection, would be a design of its own; the key is
  refused on Linux until then (behaviour 9b).
- **Q3** (closed 2026-12-08 by the owner): agents that keep their sign-in in the macOS login
  keychain (Antigravity among them) could not read or store it inside the sandbox. Asked "a)
  `keychain = true` als Opt-in pro Agent mit Warnhinweis, oder c) kein Schlüsselbund?", after
  option b (brokering named items) proved impossible, the owner answered "a" (behaviour 9b).
- **Q2** (closed 2026-12-08 by the owner): the decision of 2026-12-08 allows a port of the
  agent's own on `127.0.0.1`, and Seatbelt cannot hold the key to that (R1, R2). Asked whether to
  accept this wider grant on macOS for agents the person gives `listen_loopback`, the owner
  answered "ja"; asked about Linux, the owner answered that it is the same everywhere: when the
  agent listens inside the sandbox on macOS, it does so on Linux too. So Linux gets the same opt-in
  key with the same meaning, the launcher brings up the loopback of the sandbox's own network
  namespace, and the key is not refused (behaviour 9a, v3.5).
- **Q1** (closed 2026-12-04 by the owner): Linux gets no weaker sandbox than macOS — user,
  mount, PID and network namespaces, Landlock at the best ABI, seccomp, the launcher in the
  packages, network agents through the same proxy (behaviours 8–10, 15); refused only when a
  protection has no layer, and always without both user namespaces and Landlock.
