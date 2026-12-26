# SPEC-0322: Remote debugging — debug adapters on the host, attach, containers and pods

- **Version:** 17 · **Date:** 2026-12-22 (v17: a launch names its configuration, so that debugpy is taken
  from the interpreter the program runs with, behaviour 5, AK-28; hand test of 2026-12-22); 2026-12-20 (v16: window tests of Attach to Process in a remote project
  for the JVM, Node.js, lldb and the container and pod targets, and of a break during an attach,
  AK-27; a Java attach waits for jdtls to import the project, behaviour 4; `remote_debug_start`
  through the agent tools, AK-13; M6.13); 2026-12-04 (v15: a Java source saved on the host during a remote Java
  session is built for hot swap and offered as Reload Changed Classes, as a local save is, behaviour 16,
  AK-26; window check of 2026-12-04, M6.13); 2026-12-04 (v14: the window's Attach to Process attaches its Go row
  for `host:port` on the host's loopback to a headless Delve server, as agents do, behaviour 17,
  AK-18; window check of 2026-12-04 09:42); 2026-12-04 (v13: Stop of a headless Delve attach leaves the program
  running and says what happened to the server, behaviour 10, AK-24; an agent's session on a
  project the server holds waits through a break and goes on, or ends with a reason, behaviour 19,
  AK-25; night window check of 2026-12-04); 2026-12-03 (v12: `debug_hot_swap` of an agent's remote Java
  session takes files on the host, behaviour 19, AK-23, finding 8 fixed); 2026-12-03 (v11: agents attach to a headless Delve server by
  its port, behaviour 19, AK-18); 2026-12-03 (v10: a bundled window never uploads its own program as
  the backend, finding 9 fixed in `ferris_idea_remote::bootstrap::select_build`); 2026-12-03 (v9: an adapter does not outlive a session without a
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
   **(v16) Attach.** Without `main_class` the backend opens up to 20 Java sources of the project
   (nearest first, no hidden folders or build output), waits up to 20 s until jdtls knows their
   project and builds it before it answers, as a local attach does (SPEC-0147 v2 behaviour 3a):
   java-debug finds a stop's source only in a project jdtls has imported. Before v16 the first
   stops of an attach to a JVM on the host came without a source, so the window marked no line
   (window test of 2026-12-20).
   `dap.host {session, action: "settings"|"sources"|"exception_types", value}` passes debug settings,
   changed files (hot swap, SPEC-0091 v12) and exception type filters to that jdtls. The same applies
   to a local Java session (SPEC-0097). [SPEC-0097, SPEC-0091, ADR-0025 §5 and §6, PO-STATUS question 35]
5. **Starting.** `dap.start {adapter, mode, name?, attach?, main_class?, prepare?}` answers `{session,
   stream, adapter}`. `mode` is `launch` (default) or `attach`. A launch runs project code and
   needs a trusted host project; an untrusted one gets the refusal of SPEC-0318 behaviour 5.
   Attaching needs no trust, like local attach (SPEC-0147), except for java-debug whose jdtls loads
   the project. `prepare` (Kotlin's build command, trusted only) runs first, in the host project,
   and its output comes back as `prepared`. All `dap.*` that change something are audited, under the
   `debug` right. **(v17)** `name` is the run configuration of a launch. For `debugpy` the host then
   plans it again and takes the adapter installed for the plan's interpreter, such as the project's
   `.venv`, before that of its own `python3`. The interpreter's path is never taken from the call, and it
   is asked for debugpy only after the trust question, since asking runs it. When neither has it, the
   answer names the interpreter and the command that installs it. [SPEC-0278, SPEC-0318, SPEC-0050]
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
    **(v13) Stop of a headless Delve attach.** A Delve server keeps the program as its client left
    it, breakpoints included, and ignores DAP's `suspendDebuggee`; with `--accept-multiclient` a
    `disconnect` without `terminateDebuggee` only closes the client (tried with Delve 1.27.2). So
    Stop first clears the session's line and function breakpoints, continues a paused program,
    then disconnects with `terminateDebuggee: false`. The console says what Delve reports: with
    `--accept-multiclient` "Detached; the program keeps running; the Delve server at
    `<address>` on the host stays up"; without it Delve ends a program it started (`dlv exec`,
    `dlv debug`) together with the server, which the console says as well, and detaches from one
    it attached to (`dlv attach`), the server ending. Before v13 the program stayed paused at the
    breakpoint under a server still holding that breakpoint, and the console said nothing (night
    window check of 2026-12-04). [ADR-0025 §6, SPEC-0147, OSS Delve `service/dap/server.go`
    `onDisconnectRequest`]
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
    **(v15) Hot swap.** A Java source saved in a remote document (⌘S, Save All; "Saved on host")
    while a Java session runs or is paused is built for hot swap as a local save is (SPEC-0091
    behaviour 37): once the host reports the save, so that the build on the host sees the saved
    text, the file goes to the jdtls on the host (behaviour 4), the console says "Code changed" and
    Reload Changed Classes reloads it through the remote session. A save the host refused or still
    holds back is not built. Before v15 a remote save skipped the hot swap: no "Code changed", no
    Reload Changed Classes (window check of 2026-12-04).
17. **Attach to Process** (⌥⇧F5) in a remote project lists the host's processes and accepts
    `host:port`, `docker:<container>:<port>` and `pod:[<namespace>/]<pod>:<port>`, each optionally
    followed by `=<folder in the target>` for the source mapping. These two prefixes are refused
    with a reason in a local project (out of scope below).
    **(v14) Go.** For `host:port` on the host's loopback the dialog offers Go ("dlv --headless")
    and attaches to that headless Delve server as behaviour 10 says, through the same start as an
    agent's attach (behaviour 19): the console says what Stop does to the server before the first
    stop, Stop detaches as behaviour 10, and a break is behaviour 18. For any other address the Go
    row is not offered; a Go process, container or pod, or an address outside the host's loopback
    reaching the window by another way, is refused in the status bar before the host is asked.
    Before v14 the window refused the Go row it offered with "Go programs on a host are debugged by
    starting them, not by attaching" (window check of 2026-12-04 09:42). [SPEC-0147]
18. **A break** shows "Reconnecting…" in the Debug console; the session continues after the
    reattach. Requests that time out meanwhile fail as locally; messages are neither lost nor
    repeated (behaviour 7). A session whose adapter ended during the break ends with a message.
    [SPEC-0317]

### Agents (ADR-0008)
19. `remote_debug_start {host, folder, name | doc+line, breakpoints?, wait_seconds?, dry_run?}` and
    `remote_debug_attach {host, folder, runtime, target…, breakpoints?, wait_seconds?, dry_run?}`
    start a session on an open remote project, with `dry_run` defaulting to true and the `debug`
    right required otherwise. The session then answers to the existing `debug_*` tools by its id. [ADR-0008]
    **(v12)** An agent's remote Java session passes settings, exception types and hot swap to the
    jdtls on the host, as the window does (behaviour 4). `debug_hot_swap` takes its `files` relative
    to the host project folder or as host paths below it; anything outside that folder is refused
    before the host is asked, and the host checks again. Workspace files stay for local sessions.
    **(v11)** `runtime: "go"` takes only `port`: a headless Delve server on the host's loopback
    (behaviour 10); a Go process id, container or pod is refused with that hint, as such programs
    are started with `remote_debug_start` (SPEC-0147 v3). Before v11 agents could not attach to Go
    at all.
    **(v13) Breaks.** An agent's session on a remote project the server holds itself follows that
    project's connection, as a window's session follows the window (behaviours 7 and 18): after a
    break it says "Reconnecting…" in its console and waits; once the project is connected again
    to the same backend (`remote_project_reconnect`, or the session resumed by itself) it
    reattaches and goes on, losing and repeating nothing. When it cannot come back — the project
    was closed, the host's backend is a new one that does not know the adapter, or 5 minutes
    passed (the adapter's hold of behaviour 8) — it ends with a reason, "the debug session ended:
    connection to the host lost (…)" or "…: the debug adapter ended on the host", in the console;
    the next `debug_*` call answers "debug session N ended: <reason>; start a new one" once and
    forgets the session, `debug_sessions` lists it with `ended` until then, and `debug_stop`
    answers with `ended`. Never a session that only answers with an I/O error. Before v13 such a
    session was bound to the connection it started on and answered every later call with "debug
    adapter I/O: broken pipe", although the project had resumed (night window check of
    2026-12-04, the rest of finding 7).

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
  outside the loopback is refused (`denied`) without a connection attempt. **(v14)** The same through the
  window's Attach to Process (the dialog's Go row for `127.0.0.1:<port>`): stop at a breakpoint in
  the stand-in path, the Stop note before it, Resume to the next stop, Stop detaches with the
  program running on; a Go process id, container, pod or outside address is refused in the window.
- **AK-19** A real lldb-dap on the host: breakpoint in the stand-in path, frame in the stand-in
  path, a local, Step Into and Step Out, a break while paused, Step Over, Resume, exit code, output.
- **AK-20** A real java-debug in jdtls on the host: breakpoint in the stand-in path, a local, a break
  while paused, Step Over, Resume to the end; the end carries no exit code (behaviour 8).
- **AK-21** (v8) A listener below a debug adapter on the host is a `debug` port (not offered, refused
  by `port.forward`); a listener below the backend alone keeps its kind.

- **AK-22** (v9) With the session's connection gone, an adapter ends after the hold although the
  session waits longer; an adapter on a backend the window left for a new one ends; a debugger
  stopped during a break stops its adapter as soon as the session is back.
- **AK-23** (v12) `debug_hot_swap` of a remote Java session names its files below the host
  project folder (relative or host path); a path outside it is refused.
- **AK-24** (v13) Stop of an agent's attach to a real headless Delve server (`--accept-multiclient`)
  paused at a breakpoint: the program keeps running afterwards, the server stays up without that
  breakpoint, and the console names the server's address and both facts; Delve's other answers
  (a program it ended, a server that ended) are told apart.
- **AK-25** (v13) An agent's debug link on a project held without a window goes on after a break
  once the project is back on the same backend; when the project is closed, or the backend is a
  new one, the session ends with the reason, the next `debug_*` call says so once and the session
  is gone afterwards.
- **AK-26** (v15) In a remote project's window with java-debug in jdtls on the (in-process) host,
  paused at a breakpoint in the stand-in folder, ⌘S of a changed method saves it on the host, the
  console says "Code changed", Reload Changed Classes reloads the class through the remote session
  and the program runs the new code (`remote_java_hot_swap::a_java_source_saved_on_the_host_is_hot_swapped`,
  macOS window test; skipped without jdtls or java-debug).
- **AK-27** (v16) In a remote project's window on the (in-process) host, Attach to Process with the
  target typed into the dialog and the runtime's row picked stops at a breakpoint set in the
  stand-in folder, marks the line in the stand-in editor, shows a local, resumes to the next stop
  and detaches on Stop, for: a JVM's JDWP agent at `127.0.0.1:<port>` (java-debug in jdtls), a
  Node.js inspector at `127.0.0.1:<port>` (js-debug), a native process by its id (lldb-dap),
  `docker:<container>:5678=/app` (debugpy in a real container, its port published on the host's
  loopback; a break of the connection while paused says "Reconnecting…" and the session goes on),
  `docker:<container>:9229=/app` (a Node.js inspector in a real container) and
  `pod:<namespace>/<pod>:5678=/app` (the `kubectl port-forward --address 127.0.0.1` tunnel, whose
  process ends with the session); a container port published on every interface ends the start with
  the refusal (`crates/workbench/tests/it/remote_attach_window.rs`, macOS window tests; each skipped
  with its reason without its tool, no image is pulled). `kubectl` is a stand-in there that checks
  its arguments and relays to a container; a real cluster is hand test 231.
- **AK-28** (v17) A Python configuration is launched with the debugpy of its own interpreter; in an
  untrusted project the launch is refused and that interpreter is not run.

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
8. **`debug_hot_swap` does not take a remote session's file** (fixed in v12, behaviour 19): a project-relative path is resolved
   in the local workspace ("No such file or directory") and the host path is refused as outside the
   workspace. Hot swap of a remote Java session through the window was not reached.
9. **A bundled window cannot use this Mac as a host without a backend build beside it** (fixed in
   v10: the bootstrap no longer picks the program of an app bundle; it takes a `ferris-idea-serve`
   for the host's platform from the bundle's `Resources/backends/<target>/` or beside the program,
   and without one it says that there is no backend build, as for any other platform): the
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

## Window tests of 2026-12-20 (v16)
The last open point of the window checks, `docker:` and `pod:` targets, and attaching to a JVM,
Node.js and lldb on the host had no test that goes through the window. They are macOS window tests
now (AK-27): the window of a remote project on an in-process host, Attach to Process as a user
works it (the dialog lists the host's processes, the target is typed, the runtime's row pressed),
then the Debug tool window. Docker runs in this Mac's own VM (Colima); the containers' ports are
published on `127.0.0.1` only, nothing is downloaded (debugpy is the host's own package, copied
into the container). No Kubernetes cluster runs here, so `kubectl` is a stand-in program; the
backend's arguments, its wait for the forwarding line, the attach through the tunnel and the end of
the tunnel with the session are real. [GEN]

**Finding, fixed in this version (behaviour 4):** the first run of the JVM test stopped at the
breakpoint, but the frames had no source (`Loop.tick(int):4 ()`), so the stand-in editor marked
nothing: the jdtls on the host had not imported the folder's project when the stop came, and an
attach opened no file of it.

**Finding, not fixed here:** a refused container target ends the start with "Cannot debug: denied:
port 5678 of the container is published on every interface", but the window drops the hint of the
answer ("publish it with -p 127.0.0.1:5678:5678"); agents get it (`remote_project_tools`). The
window should show it (`crates/workbench/src/debug_remote.rs`, `start`).

