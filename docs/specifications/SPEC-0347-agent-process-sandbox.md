# SPEC-0347: Sandbox for agent processes on the desktop

- **Version:** 3.2 · **Date:** 2026-12-07 (v3.2 2026-12-07: the launcher's steps as built, behaviour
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
  ADR-0023 rules 7 (safety rules of MCP tools), 9 and 11 (agent host); ADR-0008 (every feature has
  an MCP tool); CLAUDE.md rule 12 (security first). No observation of the reference: the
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
   `/Library/Apple`, `/private/etc`, `/private/var/select`, the directory `/` itself (its entries,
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
      its own path, all `nosuid` and `nodev`; `/dev` holds only the devices of behaviour 5, `/proc`
      is that of the new PID namespace; then `pivot_root` and the old root is detached, so nothing
      else of the file system exists inside (P1, P2). The PID namespace shows the program only its
      own processes; the launcher stays its first process, reaps the others, passes `SIGTERM`,
      `SIGINT` and `SIGHUP` on to the program, ends with the program's exit status, and with it
      every process left inside ends (P4). The network namespace has only loopback, so no
      connection leaves it and abstract Unix sockets outside it are out of reach (P3, P5).
    - **Landlock** at the highest ABI the kernel offers, each right that ABI knows: from ABI 1
      execute, read, write, create and remove for all of the file system, minus the read rights
      below the read roots and fixed locations and all rights below the write roots, from ABI 2 renames across folders, from ABI 3 truncation, from ABI 4 TCP
      `bind` and `connect` (allowed to no port, except the proxy forwarder's of behaviour 10), from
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
    the new root; the proxy forwarder of behaviour 10 (when the policy has hosts); `no_new_privs`;
    Landlock; seccomp; executing the program. Every failure ends the launcher with exit code 125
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
      knows ports, not addresses, so it could not hold a process to the proxy alone.
    There is no setting that starts a program when this check refuses. [GEN, CLAUDE.md rule 12]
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
    the layers and the protections each gives, which the summary of behaviour 12 carries. Until
    the forwarder of behaviour 10 is built, a policy with hosts is refused on Linux with that
    reason. [GEN]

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
10. On Linux (v3) the proxy of behaviour 9 also listens on a Unix socket in a folder of its own
    that only the person can open (`0700`). With hosts, the launcher binds that socket into the
    mount namespace, brings up loopback in the network namespace and, before `no_new_privs`,
    starts a forwarder inside the sandbox: it listens on `127.0.0.1:<port>` of the namespace and
    passes each connection on to the socket, nothing else. The program gets the proxy variables
    naming `127.0.0.1:<port>` as on macOS, and so reaches exactly the hosts of the policy, with the
    same decisions and refusals; connecting to the socket directly reaches the same proxy and
    nothing more. The forwarder lives in the sandbox's namespaces with the same seccomp filter; the
    program cannot trace it (P4, P6). Without hosts there is no socket, no forwarder and loopback
    stays down. [GEN, STD]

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
    chosen at launch). On Linux a policy with hosts is valid; when the namespaces layer is missing, `available`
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
    sandboxes; nothing else of the system changes, and no `sysctl` is set. The AppImage and the
    archive name this step in their installation notes. Inside Flatpak, whose own filter refuses new
    user namespaces, the launcher works with Landlock and seccomp alone (behaviour 8d) and network
    agents are refused there with that reason. [GEN, SPEC-0354]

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
  non-allowed one is refused; ending the program ends every process it left inside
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

## Out of scope
- Choosing a policy per agent in the window (the agent host's start in the sandbox and its summary
  are behaviour 14 since v2).
- Containers as a third mechanism, Windows, and the web IDE's sandbox (M18.5).
- Limits on CPU, memory and processes; secrets handed into the sandbox (M19.15).
- Plain-HTTP forwarding through the proxy (only `CONNECT`), and name resolution inside the sandbox.

## Known deviations from the reference
None: the reference has no sandbox for agent processes.

## Open questions
- None. **Q1** (closed 2026-12-04 by the owner): Linux gets no weaker sandbox than macOS — user,
  mount, PID and network namespaces, Landlock at the best ABI, seccomp, the launcher in the
  packages, network agents through the same proxy (behaviours 8–10, 15); refused only when a
  protection has no layer, and always without both user namespaces and Landlock.
