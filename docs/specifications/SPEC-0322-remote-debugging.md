# SPEC-0322: Remote debugging — debug adapters on the host, attach, containers and pods

- **Version:** 9 · **Date:** 2026-12-03 (v9: an adapter does not outlive a session without a
  connection by more than the window's wait, and a link that gives up stops its adapter,
  behaviour 8, AK-22); 2026-11-26 (v8: a program a debug adapter started is a debuggee, so its
  ports are debug ports whatever its command line says, behaviour 3a, AK-21; window check of
  2026-11-26); 2026-11-19 (v7: a headless Delve server is attached to directly and
  only on the host's loopback, behaviour 10; java-debug's exit code is not shown, behaviour 8; real
  Delve, lldb-dap and java-debug on a host with a break, AK-17–AK-20; v6: off Unix the socket adapters, Delve and java-debug are
  refused instead of listening on a loopback port, behaviours 2–4, SPEC-0321 v6 behaviour 8a; v5: where a stop is shown in a remote project, behaviour
  14; v4: Java debugging back, on private listeners only; v3:
  refused until then; v2: Delve on a private Unix socket; an adapter's port is refused by
  `port.forward`)
- **Sources:** GEN (debugging where the code runs; F-083 "Remote"), STD (DAP; JDWP; gdb remote
  protocol; `docker`/`podman inspect` JSON; `kubectl port-forward`), OSS (`vscode-js-debug`:
  `dapDebugServer.js [port|socket path] [host]`; Delve: `dlv dap --listen=unix:<path>`, tried with
  Delve 1.27.2; `debugpy`; `lldb-dap`; `microsoft/java-debug`: `JavaDebugServer` opens its port
  without a bind address, confirmed on 0.53.1), ADR-0008, ADR-0025 §5 and §6, ADR-0026 `dap` family, SPEC-0039, SPEC-0091,
  SPEC-0097, SPEC-0119, SPEC-0132, SPEC-0147, SPEC-0168, SPEC-0278, SPEC-0317, SPEC-0318
  (behaviour 28 is its foundation)
- **Feature matrix rows:** F-083
- **Roadmap:** M6.13

## Purpose
In a remote project, Debug works as for a local project although nothing of the program or the
debugger runs on this computer: the debug adapter starts on the host through the backend, its DAP
messages travel over the encrypted, authenticated session, and breakpoints, stepping, variables,
evaluation and hot swap behave as locally. The user can also attach to a JVM, debugpy, lldb-server
or Node.js inspector on the host, or in a container or Kubernetes pod the host can reach. No debug
port is opened on the window's machine, ever.

## Behaviour

### Adapters on the host
1. **Transports.** `dap.adapters {}` answers `{root, adapters: [{adapter, installed, transport}]}`,
   `root` being the host project folder and `transport` one of `stdio` (lldb-dap, debugpy,
   kotlin-debug-adapter), `socket` (js-debug, and dlv on a Unix host), `tcp` (dlv on a Windows
   host), `jdtls` (java-debug inside the host's jdtls). Whatever the transport, the window gets one session stream carrying DAP. [ADR-0026 §6]
2. **Socket adapters** listen on a Unix socket in a new folder of mode 0700 below the host's
   temporary folder; other host users cannot reach it, and no TCP port is opened. js-debug takes the
   path as its argument, Delve `--listen=unix:<path>`. When a path below the temporary folder would
   not fit a socket address (104 bytes on macOS), the folder is made in `/tmp`; it is created with
   mode 0700 and creating it fails on anything already there. It is removed with the session.
   (Windows hosts of M6.14 have no such socket. **(v6)** There js-debug is refused with "not
   supported on this platform yet" until a private channel exists (a named pipe with an
   owner-only access list); before v6 it took a free port on the host's loopback, which every
   local account can reach.)
   js-debug asks for one more connection per debugged process (SPEC-0168):
   `dap.connect {session}` opens a further stream to the same server. [OSS, ADR-0025 §6]
3. **TCP adapters** bind to `127.0.0.1:0` on the host and print the port; the backend connects to
   it on the host's loopback and relays. **(v6)** dlv off Unix is refused like js-debug: its
   `--only-same-user` check is not available on Windows, so a loopback port would be open to
   every local account.
   While an adapter's port is open, `port.forward` refuses it as a debug port, whatever its command
   line says and whether or not the port list has seen it; `dap.start` names it as `adapter_port`.
   [OSS, ADR-0025 §6]
3a. **(v8) Debuggees.** A program that a debug adapter started on the host is a debuggee: every port
   it listens on is a debug port, also when its command line names no debugger. js-debug starts
   `node ./main.js` and opens the Node.js inspector through `NODE_OPTIONS`, so the command line
   alone made its inspector port a "service" that the port banner offered and `port.forward`
   forwarded to the window's loopback (window check of 2026-11-26). The port list looks at the
   processes between the listener and the backend; one whose command line marks a debug adapter
   (`js-debug`, `dapDebugServer`, `lldb-dap`, `dlv`, `debugpy` and the other debug words) makes the
   port a debug port, which is neither offered nor forwarded. [ADR-0025 §6]
4. **java-debug** runs in a jdtls that the backend starts for the project (its own data folder, as
   SPEC-0097), with Ferris IDEA's small bundle beside it. java-debug's own listener is never started:
   the bundle serves the debug protocol on a Unix socket in a new folder of mode 0700, removed with
   the session; **(v6)** on a system without such sockets (Windows, M6.14) Java debugging is
   refused with "not supported on this platform yet" (before v6: the loopback address). It also
   replaces the wait for the launched program, which the platform opens on every interface, by a
   port on the loopback address that closes as soon as the program has connected. No listener exists
   on another interface, locally or on a host, also during hot swap. Only the java-debug version the
   bundle was built for (0.53) starts; another one is refused with a reason. `dap.start {adapter:
   "java-debug", main_class}` also answers `classpath: {modules, classes, project}` for the launch.
   `dap.host {session, action: "settings"|"sources"|"exception_types", value}` passes debug settings,
   changed files (hot swap, SPEC-0091 v12) and exception type filters to that jdtls. The same applies
   to a local Java session (SPEC-0097). [SPEC-0097, SPEC-0091, ADR-0025 §5 and §6, PO-STATUS question 35]
5. **Starting.** `dap.start {adapter, mode, attach?, main_class?, prepare?}` answers `{session,
   stream, adapter}`. `mode` is `launch` (default) or `attach`. A launch runs project code and
   needs a trusted host project; an untrusted one gets the refusal of SPEC-0318 behaviour 5.
   Attaching needs no trust, like local attach (SPEC-0147), except for java-debug whose jdtls loads
   the project. `prepare` (Kotlin's build command, trusted only) runs first, in the host project,
   and its output comes back as `prepared`. All `dap.*` that change something are audited, under the
   `debug` right. [SPEC-0278, SPEC-0318]
6. **Planning.** `dap.plan {name | context: {doc, line}}` answers what a run configuration or the
   run marker at a line stands for, resolved on the host with the host's `PATH`: `{name, kind,
   adapter, interpreter, program, args, cwd, env, prepare}`, the same plan as a local Debug
   (SPEC-0091). A configuration opening a page in a browser is refused with a reason. [SPEC-0091]
7. **Unchanged messages, exactly once.** The backend keeps the last 1 MiB of what each adapter
   connection sent. After a break the window calls `dap.attach {session, from}` with the bytes it
   has and gets `{stream, start, received}`; `received` counts the bytes the adapter got from the
   window, which resends only what follows. When `start` is later than `from` (more than the kept
   amount came during the break) the session ends with a message instead of guessing. [SPEC-0317]
8. **End.** `dap.stop {session}` ends the adapter, its socket folder, the forwards of the attach
   target and all connections of that adapter. So does the end of the session (the reattach
   period is over); `dap.exited {session, code}` reports it. **(v7)** The program's exit code is
   shown as the adapter reports it, except for java-debug: its `exited` event says 0 whenever the
   JVM ends, whatever the process returned (`System.exit(3)` included), so a Java session ends
   without a code ("Debugging stopped") instead of a wrong one; the same applies locally. [SPEC-0318,
   OSS `microsoft/java-debug` `ConfigurationDoneRequestHandler`]
   **(v9)** A session without a connection keeps its adapters for 5 minutes, the time the window's
   link waits for the session to come back (behaviour 18); then they end with what they started,
   although the session itself waits for its whole reattach period. Nobody could reach them any
   more: the window's link has given up, or the window came back on a new backend. A link that
   gives up, or whose debugger was stopped during the break (`debug_stop`), sends `dap.stop` as
   soon as it reaches the same backend again. Before v9 an agent's adapters and the paused program
   kept running on the first backend after the window had moved to a second one (window check of
   2026-11-26, finding 7). [ADR-0025 §8]
9. **Host processes.** `dap.processes {}` lists the attachable processes of the host account
   (name, command's program only, runtime, debug port) as the local dialog does. [SPEC-0147, SEC-10]

### Attaching
10. **Targets.** `dap.start {mode: "attach", attach}` takes `{kind: "pid", pid}`,
    `{kind: "address", host, port}`, `{kind: "docker", container, port}` or
    `{kind: "pod", pod, namespace?, context?, port}`; each answer has `address: {host, port}` (or
    `pid`) for the attach request, and `mappings: [[host_path, target_path]]` when known. The
    adapter runs on the host and connects from there, so JVM (java-debug), debugpy (a
    `debugpy --listen` program is talked to directly), lldb (`gdb-remote-port`) and Node.js
    inspector targets need no port on the window's machine. **(v7)** A headless Delve server
    (`dlv … --headless --listen=127.0.0.1:<port>`) speaks DAP itself: for `dlv` with an address the
    backend connects to it directly, as for `debugpy --listen` and as a local attach does
    (SPEC-0147 v3 behaviour 7), and starts no `dlv dap` of its own (that one does not take
    `mode: remote`; before v7 the attach failed with "no debugger found"). Its port is neither
    encrypted nor authenticated, so an address outside the host's loopback is refused with
    `denied` before anything connects; the console says what Stop does to the server.
    [ADR-0025 §6, SPEC-0147]
11. **Other addresses.** An address other than the host's loopback is the user's explicit entry
    only; the Debug console says that the traffic between the host and that address is not
    protected by Ferris IDEA. Agents may name only loopback addresses, as for forwards. [ADR-0025 §6]
12. **Containers.** For `docker` the backend reads `docker inspect` (or `podman inspect` when
    Docker is absent) on the host: a port published on the host's loopback is used, else the
    container's own address on the host's bridge network. A port published on all interfaces is
    not used, and the answer says how to publish it on `127.0.0.1` instead (we do not build on an
    open debug port). Bind mounts covering the host project give the `mappings`. Names outside
    `[A-Za-z0-9_.-]` are refused. [GEN, ADR-0025 §5]
13. **Pods.** For `pod` the backend starts `kubectl port-forward --address 127.0.0.1 pod/<name>
    :<port>` on the host (namespace and context when given), waits for its forwarding line and uses
    that loopback port; the tunnel to the API server is `kubectl`'s encrypted one. It ends with the
    debug session. A pod has no bind-mount information; the user gives the mapping. [STD, SPEC-0119]

### Source mapping
14. **Window and host.** Breakpoints and frames in the window use the project's stand-in folder
    (SPEC-0317); the DAP link rewrites `path` values between the stand-in folder and the host
    project folder in both directions, on the wire, so the debugger code stays the same. A frame
    outside the project keeps its host path and opens nothing here; the console and the call stack
    show it. No file of the project exists on this computer, so whether a source belongs to the
    project is decided by its path, never by looking at the local disk: a stop or a selected frame
    below the stand-in folder highlights the line and moves the caret there as locally, and such a
    frame is a project frame in the call stack, not a library frame. A file not open yet is opened
    through the session and gets the highlight and the caret when it has arrived; a later stop
    replaces that, in the same file without opening it a second time, and the end of the session
    drops it. [SPEC-0317]
15. **Host and target.** `mappings` become the adapter's own mapping in the attach request:
    debugpy `pathMappings`, js-debug `localRoot`/`remoteRoot`, lldb `sourceMap`; java-debug finds
    sources through jdtls by class and needs none. The user can name a target root in the dialog,
    which replaces the detected mapping. [STD]

### Window
16. **Debug** in a remote project (Debug button, ⌃⇧D, run markers' Debug item) calls `dap.plan`,
    then starts as behaviour 5 and opens the normal Debug tool window; Stop, Rerun, stepping,
    variables, evaluation, Set Value, watches and hot swap work as locally. The stand-in folder
    never leaves the window. [SPEC-0091]
17. **Attach to Process** (⌥⇧F5) in a remote project lists the host's processes and accepts
    `host:port`, `docker:<container>:<port>` and `pod:[<namespace>/]<pod>:<port>`, each optionally
    followed by `=<folder in the target>` for the source mapping. These two prefixes are refused
    with a reason in a local project (out of scope below). [SPEC-0147]
18. **A break** shows "Reconnecting…" in the Debug console; the session continues after the
    reattach. Requests that time out meanwhile fail as locally; messages are neither lost nor
    repeated (behaviour 7). A session whose adapter ended during the break ends with a message.
    [SPEC-0317]

### Agents (ADR-0008)
19. `remote_debug_start {host, folder, name | doc+line, breakpoints?, wait_seconds?, dry_run?}` and
    `remote_debug_attach {host, folder, runtime, target…, breakpoints?, wait_seconds?, dry_run?}`
    start a session on an open remote project, with `dry_run` defaulting to true and the `debug`
    right required otherwise. The session then answers to the existing `debug_*` tools by its id. [ADR-0008]

## Acceptance criteria
- **AK-1** `dap.adapters` names the transport of every adapter and the host root.
- **AK-2** A real debugpy on the host stops at a breakpoint set in the window's stand-in path;
  frames come back with stand-in paths; variables and stepping work over the session stream.
- **AK-3** A real js-debug and a real Delve each start on a Unix socket in a 0700 folder and no TCP
  port is opened by them; a breakpoint stops the Delve session; a program with a child process is
  debugged through `dap.connect`.
- **AK-4** A TCP adapter (`dlv`'s argument shape, fake program) is relayed; the backend's own
  listeners stay none, and the port is refused by `port.forward` while the adapter runs and no
  longer afterwards (SEC-7).
- **AK-5** An untrusted host project refuses `mode: launch` and `prepare`, not `mode: attach`.
- **AK-6** A break during a debug session and `dap.attach` lose and repeat no byte in either direction.
- **AK-7** More than the kept amount during a break ends the session with a message.
- **AK-8** Attaching to a `debugpy --listen` program on the host stops at a breakpoint.
- **AK-9** Docker targets: published loopback port used, wildcard refused with a hint, bridge
  address otherwise, bind mounts give mappings, bad names refused.
- **AK-10** Pod targets: `kubectl` arguments, forwarding line, tunnel ends with the session.
- **AK-11** `mappings` become each adapter's mapping argument.
- **AK-12** `dap.processes` hides arguments; `dap.plan` resolves on the host and refuses a browser configuration.
- **AK-13** MCP: `remote_debug_start` and `remote_debug_attach` plan by default, need the `debug` right, and hand a session to `debug_*`.
- **AK-14** Window: Debug and Attach to Process of a remote project (behaviours 16–18). Window check.
- **AK-15** A real java-debug in jdtls, on a host and locally, stops at a breakpoint; the adapter has
  no TCP port; while it runs, including the program's start and a hot swap, `lsof` shows no listener
  of its processes on anything but the loopback address.

- **AK-16** A stop in a remote project shows without any local file: marked at once in an open
  editor, after arrival in a new one, not at all outside the project; its frames are project frames.
  Window: the line is highlighted and the caret moves (self-test step).
- **AK-17** A real Delve on the host (`dlv dap`, launch as a Debug of `go run .` builds it): stop at a
  breakpoint set in the stand-in path, frame in the stand-in path, a local variable, a break of the
  session while paused, evaluation afterwards, Step Over, Resume, the program's exit code and output.
- **AK-18** `host:port` attach to a real headless Delve server on the host's loopback: no adapter
  port, stop at a breakpoint, a variable, a break while paused, Resume to the next stop; an address
  outside the loopback is refused (`denied`) without a connection attempt.
- **AK-19** A real lldb-dap on the host: breakpoint in the stand-in path, frame in the stand-in
  path, a local, Step Into and Step Out, a break while paused, Step Over, Resume, exit code, output.
- **AK-20** A real java-debug in jdtls on the host: breakpoint in the stand-in path, a local, a break
  while paused, Step Over, Resume to the end; the end carries no exit code (behaviour 8).
- **AK-21** (v8) A listener below a debug adapter on the host is a `debug` port (not offered, refused
  by `port.forward`); a listener below the backend alone keeps its kind.

- **AK-22** (v9) With the session's connection gone, an adapter ends after the hold although the
  session waits longer; an adapter on a backend the window left for a new one ends; a debugger
  stopped during a break stops its adapter as soon as the session is back.

## Out of scope
Containers and pods as attach targets of a local project (the same resolution would run locally;
it was ordered for remote work), Deployments and other workload kinds instead of a pod, debugging
in a page on the host's browser (no browser there), opening sources outside the project from a
frame, Windows hosts (M6.14), debug port forwarding to this computer (never, ADR-0025 §6).

## Known deviations from the reference
The comparison with the reference's remote debugging (F-083) has not been done. Deliberately not
offered regardless of it: a debug port reachable on this computer.

## Known deviations from ADR-0025 and the security-first rule
None for the network. java-debug 0.53.1 alone is not private: measured on 2026-11-09 with `lsof`, a
real session has the adapter's port and the wait for the program on every interface without
authentication, which is why its listeners are replaced (behaviour 4). What remains is on the
loopback address only: while a program starts (normally well under a second), another local account
could connect to the port the debugger waits on and pose as the program; it would reach the
debugger, not the program, and the handshake rejects anything that is not JDWP. On a Windows host
(v6) no adapter is started at all until it can listen privately.

## Window check of 2026-11-26 (v8)
Release bundle of `main` @ `558aa72a1` (1.4.0), macOS 27.0.1 on Apple silicon, throwaway settings
folder, own SSH host list and home folder for the window; the host was this Mac through a throwaway
`sshd` on 127.0.0.1 (key login only, own host key, post-quantum key exchange), with a throwaway home
and settings folder for the host side; Node 24 with js-debug 1.95.3, Delve, lldb-dap from Xcode,
JDK 25 with jdtls and java-debug 0.53.1, debugpy 1.8.21. The remote project was opened in a window
with `remote_project_open` over the window's MCP server. [GEN]

**Ran in the window (computer use, background clicks):**
1. **js-debug** (Run › Debug Current File on `main.js`): stop at the breakpoint set in the
   stand-in path, line highlighted and caret moved, `name = 'remote'`, frames as project frames,
   Step Over to `text = 'hello remote'`. The adapter listened only on a Unix socket in its own
   `/tmp/ferris-idea-dap-*` folder.
2. **Finding, fixed in this version (behaviour 3a, AK-21):** while the program was paused, the port
   banner offered "Port … is listening (node)" with Forward, and Forward forwarded the Node.js
   inspector of the debuggee to the window's 127.0.0.1. The inspector runs any code its client
   sends, so this broke "no debug port on the window's machine" (ADR-0025 §6). Cause: js-debug
   starts `node ./main.js` and opens the inspector through `NODE_OPTIONS`; the port's kind came
   from the listener's own command line only.

**Ran through the window's MCP server on the window's remote project (host side real, the
window's Debug tool window not involved):**
3. **lldb-dap** (`c`, AK-19 host part): stop in `twice` at the stand-in path, `v = 21`, Step Out
   with the return value 42, Step Over, Resume, exit code 3 and output `twice 42`.
4. **Delve** (`go`, AK-17 host part): `go run .` built under `dlv dap` on a Unix socket, no TCP
   listener, stop in `main.square` with `n = 7`, evaluation `n*3` = 21.
5. **java-debug** (`java`, AK-20 host part): stop in `App.value()`; no listener of jdtls or the
   program on anything but the loopback address (the program connects out to `127.0.0.1`).
6. **`host:port`** (AK-8): attach to `debugpy --listen 127.0.0.1:5679` on the host, stop, Resume to
   the next stop with the loop variable advanced, Stop detaches and the program keeps running.

**Findings, not fixed (causes not clear enough for a small change):**
7. **A break ends agent sessions on a window's project** (the adapters left behind: fixed in v9,
   behaviour 8): the SSH link was cut while the Delve
   session (MCP) was paused; the window's project came back by itself, but the agent's DAP stream
   answered "debug adapter I/O: broken pipe" from then on, and the debug console said the adapter had
   ended. The adapters (`dlv dap`, the paused program, `lldb-dap`) kept running on the host after
   `debug_stop`, below the first backend process, while the window went on with a second backend
   process. The window's own js-debug session kept showing its pause after the break (not operated
   further, see below).
8. **`debug_hot_swap` does not take a remote session's file:** a project-relative path is resolved
   in the local workspace ("No such file or directory") and the host path is refused as outside the
   workspace. Hot swap of a remote Java session through the window was not reached.
9. **A bundled window cannot use this Mac as a host without a backend build beside it:** the
   bootstrap picks the running program when the platforms match and uploads the bundle's main
   executable; outside the bundle its signature no longer matches (it is bound to the bundle's
   `Info.plist`) and macOS kills it at start ("load code signature error 4", exit 137), so the
   window says only "the backend closed the connection". With
   `FERRIS_IDEA_BACKENDS_DIR/aarch64-apple-darwin/ferris-idea-serve` the project opened at once. The
   bundle should carry `ferris-idea-serve` for its own platform, or the bootstrap should not pick a
   bundled executable.

**Not run:**
- The Debug tool window steps after the first stop (Resume, Stop, Rerun, the console), the Debug of
  `py`, `go`, `c` and `java` in the window, hot swap in the window, Attach to Process with
  `host:port`, a headless Delve server (AK-18), the warning for an address outside the loopback
  (behaviour 11) and "Reconnecting…" in the window's Debug console after a break: the person at the
  Mac was working, and every click of the window check was cancelled as their input from 20:15 on.
- `docker:` and `pod:` targets: deferred, VMs off to free the Mac.
