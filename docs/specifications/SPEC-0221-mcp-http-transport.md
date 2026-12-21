# SPEC-0221: MCP over HTTP for the running window

- **Version:** 7 · **Date:** 2026-12-14 (v7: Ferris IDEA's own MCP clients speak `2026-07-28` —
  the SDK, the in-process call of the command line, the client of a running window and the remote
  backend send no `initialize`, name themselves in each request's `_meta`, discover the server
  first and fall back to a session only when it does not offer the revision; the SDK waits
  through task handles and cancels through the task; behaviours 25–29, AK-17 to AK-23; ROADMAP
  M11.1); 2026-12-09 (v6: `subscriptions/listen` for requests without a session — a stream of `notifications/tools/list_changed` per project, bound to the token that opened it, at most 8 per token and project, one hour long; behaviours 15, 21–24, AK-14 to AK-16; ROADMAP M11.1); 2026-12-09 (v5: the Tasks extension `io.modelcontextprotocol/tasks` for requests without a session — a long tool call answers with a task handle the client polls and cancels; tasks kept per project, bound to the token, bounded in number and lifetime; behaviours 16–20, AK-11 to AK-13; ROADMAP M11.1); 2026-12-09 (v4: clients of revision `2026-07-28` without `initialize` and without a session, over HTTP and stdio — `server/discover`, the client named in each request's `_meta`, the groups of a request, refused versions; behaviours 8, 13–15, AK-9, AK-10; ROADMAP M11.1); 2026-11-16 (v1 2026-11-03, behaviours 9 and 10 made precise before the implementation; v2 2026-11-04: a call that needs a missing right waits for the user's answer in the window, behaviours 7 and 11, SPEC-0053 v4; quitting, behaviour 12, SPEC-0261 v2; v3: off by default, only the user switches it on in Settings, an agent can only switch it off — security decision of the project owner of 2026-11-16, PO-STATUS question 46 (c), rule 12; behaviours 1 and 9, AK-4, AK-5, new AK-8)
- **Sources:** STD (Model Context Protocol, transport "Streamable HTTP", revision `2026-07-28` with the
  earlier session-based revisions still accepted; its security notes: validate `Origin`, bind to
  localhost, authenticate), STD (MCP Tasks extension `io.modelcontextprotocol/tasks`, revision
  `2026-07-28`, SEP-2663: server-decided task results, `tasks/get`, `tasks/update`, `tasks/cancel`,
  unguessable ids, authorization on every task request), STD (MCP revision `2026-07-28`,
  "Subscriptions": `subscriptions/listen` with the filter `toolsListChanged`, `promptsListChanged`,
  `resourcesListChanged`, `resourceSubscriptions`; `notifications/subscriptions/acknowledged` first,
  carrying the subset the server honours; `io.modelcontextprotocol/subscriptionId` on every message
  of the stream; the stream ends when the client closes it or sends `notifications/cancelled`, or
  with a result `resultType: "complete"` when the server ends it; no state across reconnections.
  Its changelog: servers SHOULD name themselves in each result's `_meta`), STD (RFC 6750 bearer tokens, RFC 6454 origins), GEN (local servers of desktop
  apps are reachable by every process and every user of the machine, and by web pages through DNS
  rebinding), OBS-0002 (the reference's built-in MCP server on a fixed port), OBS-0004 (MCP calls time out
  while a modal dialog waits), ADR-0008, SPEC-0006, SPEC-0053, SPEC-0220
- **Feature matrix rows:** F-084

## Purpose
MCP clients reach the Ferris IDEA window that is already running — its open files, unsaved buffers and
settings — instead of starting a separate headless process, without letting other local users, other
programs without the token, or web pages drive the IDE.

## Behaviour
1. When the window starts and the user has switched the setting on (behaviour 9), it serves MCP over Streamable HTTP on `127.0.0.1`
   only, on a port the system picks; it never listens on another interface. The endpoint of the first
   project is `http://127.0.0.1:<port>/mcp`; every open project also has
   `http://127.0.0.1:<port>/mcp/<id>`, where `<id>` is derived from the project path and stays the same
   across starts. Projects opened later are added while the server runs. [STD, improvement IMP-0100]
2. Each start creates a new random token of 32 bytes (64 hex digits). Every request must carry
   `Authorization: Bearer <token>`; a missing or wrong token is answered with 401 and
   `WWW-Authenticate: Bearer` before the request reaches MCP. The comparison takes the same time for every
   wrong token of that length. [STD, GEN, IMP-0100]
3. Against DNS rebinding the `Host` header must name `127.0.0.1`, `localhost` or `[::1]`, and an
   `Origin` header, when present, must be `http://127.0.0.1:<port>` or `http://localhost:<port>`; anything
   else is answered with 403 before the token is looked at. Requests without `Origin` (ordinary MCP
   clients) pass this check. [STD]
4. Discovery: the server writes `mcp-http/<pid>.json` in the user's settings folder (SPEC-0053
   behaviour 2), never into a project. The folder has mode 0700 and the file 0600, written to a new file
   and renamed into place. It holds the process id, the start time, the token, the main URL and every
   project with its root and URL. The file is removed when the server stops; files of processes that no
   longer run are removed at the next start. [GEN, IMP-0100]
5. The tools, their results and their rights are those of the stdio server (SPEC-0006): the same
   per-workspace grants of SPEC-0053 apply, dry runs stay the default and actions are logged as there.
   The grant file is read again for every MCP session or stateless request, so a grant the user adds
   while the window runs takes effect without a restart. [STD, SPEC-0053]
6. Tools see the running window's state: `read_file` and `open_documents` read the document registry
   (SPEC-0220), so an unsaved buffer is visible to a client. [GEN, A2]
7. The server runs on its own threads and never waits for the window; a tool call is answered while a
   dialog is open in the window. Exceptions: a call that needs a right the user has not granted waits for
   the user's answer to the question of behaviour 11 (at most 2 minutes), and `quit_ide` waits for the
   window to report and save its work (behaviour 12). [GEN, improvement IMP-0101]
8. Clients of revision `2026-07-28` are served without sessions; older clients get a session id as their
   revision requires. A request body larger than 4 MiB is refused. Simple calls are answered as JSON,
   calls that send progress first as an event stream. **v4:** the server supports the revisions
   `2024-11-05`, `2025-03-26`, `2025-06-18`, `2025-11-25` and `2026-07-28`; a client of `2025-11-25`
   or earlier negotiates in `initialize` as before and keeps its session. [STD]
9. Setting `mcp.http` (Settings → AI Assistant → "Serve MCP to local agents over HTTP") switches the
   server off and on while the window runs, without a restart. Switching it off stops the listener, ends
   open streams and removes the discovery file; switching it on starts a new server with a new port and
   token. **v3:** the setting is **off by default**: without a settings file, and with one that does not
   name it, the window opens no port and writes no discovery file. Only the user switches it on, in
   Settings. `set_ide_settings` with `mcp_http` can only switch it off (`false`), which windows read at
   their next start like the other settings of that tool (SPEC-0129); `mcp_http: true` while it is off is
   refused as invalid, names the Settings row and changes nothing, also as a dry run. [GEN, rule 12]
10. The server stops when the app quits; a failure to start (port refused, settings folder not
    writable) is reported on stderr and leaves the window working. [GEN]

11. A call over HTTP that needs a right the workspace does not grant (SPEC-0053) or a database
    permission the connection does not grant (SPEC-0012 v2) asks the user in the window as SPEC-0053
    v4 behaviours 7–9 describe, naming the client from its `initialize` request. [GEN, IMP-0007]
12. The window serves `quit_ide` (SPEC-0261 v2): it reports the unsaved files and running programs of
    every project window and quits as the client chose. A server without a window (stdio) answers
    `quit_ide` with an error that names `ferris-idea quit`. [GEN, IMP-0002]

13. **(v4) Requests without a session** (revision `2026-07-28`, HTTP and stdio): a request carries
    its version, capabilities and client in `_meta` (`io.modelcontextprotocol/protocolVersion`,
    `…/clientCapabilities`, `…/clientInfo`) and over HTTP also in the headers `MCP-Protocol-Version`,
    `Mcp-Method` and, for `tools/call`, `Mcp-Name`; no `initialize` comes first and no
    `Mcp-Session-Id` is sent back. `server/discover` answers the supported versions, the
    capabilities, the instructions and `io.modelcontextprotocol/serverInfo` in `_meta`. A version
    the server does not support is refused with error `-32022` naming the supported versions; a
    header that contradicts the body is refused with `-32020`. The client of a call — in the
    window's question (behaviour 11), the action log and the session history — is the `clientInfo`
    of the request's `_meta`, for a session the one of its `initialize`. The token, `Host` and
    `Origin` checks of behaviours 2 and 3 apply before any of this, to every request. [STD]
14. **(v4) Tool groups of a request without a session:** the groups named in the request's client
    capabilities (`experimental["ferris-idea/tools"] = {"groups": [...]}`, SPEC-0006 behaviour 18)
    and, over HTTP, the URL's `?tools=` (taken into those capabilities when the request names no
    groups itself, as for `initialize`) widen `tools/list` for that request only; nothing carries
    over to the next request. An unknown group fails the request with an error naming the known
    ones. `find_tools` still finds and describes every tool; what it enables lasts only as long as
    the server instance of the request (the stdio connection; one request over HTTP). The server's
    instructions say so. [STD: list results do not vary per connection in `2026-07-28`; GEN]
15. **(v4)** A request without a session gets no `notifications/tools/list_changed` after
    `find_tools` on its own response: that revision delivers list changes only through
    `subscriptions/listen` (**v6:** behaviours 21–24). [STD]

16. **(v5) Tasks for requests without a session** (extension `io.modelcontextprotocol/tasks`,
    HTTP and stdio): `server/discover` names the extension in `capabilities.extensions`; the
    result of `initialize` does not, and a session of revision `2025-11-25` or earlier never gets
    a task and cannot reach `tasks/get`, `tasks/update` or `tasks/cancel` (they are refused as the
    revision requires: `-32601` or `-32021`). A `tools/call` without a session whose `_meta`
    declares the extension in its client capabilities starts as before; finished within 2 seconds
    it is answered directly, otherwise the answer is a task handle (`resultType: "task"`, status
    `working`, `ttlMs` 3 600 000, `pollIntervalMs` 1000) and the call goes on. A request that does
    not declare the extension waits for its result as before. Only `tools/call` makes tasks. [STD]
17. **(v5) Where tasks live and whom they belong to:** tasks are kept in memory only, per served
    project (one HTTP route; one stdio connection), never per request and never on disk. A task id
    is 32 bytes of the operating system's random generator (64 hex digits). A task belongs to the
    credential that started it: over HTTP the SHA-256 of the bearer token presented, over stdio the
    connection. `tasks/get`, `tasks/update` and `tasks/cancel` with an id that is unknown, expired,
    of another project or of another credential get the same error `-32602` "unknown task", so a
    caller cannot learn that another caller's task exists. The token, `Host` and `Origin` checks of
    behaviours 2 and 3 apply to every task request first. [STD, GEN, rule 12]
18. **(v5) Bounds:** a project keeps at most 32 tasks. A new task first drops the finished tasks
    of that project, oldest first; while 32 tasks still run, the new call gets no task and is
    answered directly when it ends. A task is forgotten one hour after its creation (`-32602`);
    one still running then is stopped as by `tasks/cancel` instead and reported `failed` (error
    "expired") for one more minute before it is forgotten. Stopping the HTTP server (behaviour 9) or closing the project stops its
    running tasks. [STD: servers may discard tasks after their TTL; GEN]
19. **(v5) What a task reports:** `tasks/get` answers `working` while the call runs; `completed`
    with exactly the result a direct answer would have carried — vault values redacted
    (`SPEC-0353` behaviour 18), untrusted text marked (`SPEC-0006` behaviour 25), a tool result with
    `isError` included —; `failed` with the call's JSON-RPC error and its stable code; or
    `cancelled`. A task adds nothing to the result, no arguments and no status message with
    argument values. The call leaves its one line in the action log and its entry in the session
    history when it ends, as a direct call does (`SPEC-0053` v7 behaviour 11, `SPEC-0344`).
    `tasks/update` is acknowledged and its responses are ignored: no tool asks for input inside a
    task — a question for a right is asked in the window (behaviour 11) while the task stays
    `working`. [STD]
20. **(v5) Cancelling:** `tasks/cancel` stops the call as `notifications/cancelled` stops a direct
    one (`SPEC-0006` v57 behaviour 15): its future is dropped, the programs it started end with
    their process groups, a question it waits for is withdrawn; the task becomes `cancelled` and
    the action log line says `cancelled`. A finished task stays as it was; the request is
    acknowledged either way. The client of the request that received the handle may close its
    connection without stopping the task; a request cancelled before its call became a task stops
    the call as before. [STD, GEN]

21. **(v6) Listening without a session** (revision `2026-07-28`, HTTP and stdio): a
    `subscriptions/listen` request opens a stream of the served project. Of its filter the server
    honours `toolsListChanged` only; it serves no prompts and no resources, so
    `promptsListChanged`, `resourcesListChanged` and `resourceSubscriptions` are left out of the
    acknowledgment, which is the first message of the stream and carries
    `io.modelcontextprotocol/subscriptionId` (the id of the request), as every later message does.
    Over HTTP the stream is the event stream of the request's response. A session of revision
    `2025-11-25` or earlier cannot listen (`-32601`) and keeps its notifications as before. The
    token, `Host` and `Origin` checks of behaviours 2 and 3 apply first. [STD]
22. **(v6) What a stream delivers:** `notifications/tools/list_changed` whenever the tools the
    listener's project offers change: over stdio, when `find_tools` widens what the connection
    offers (behaviour 14), whichever request asked; the next `tools/list` shows the new tools. Over
    HTTP the list a request without a session sees does not change while the project is served
    (behaviour 14: groups count per request), so a stream there carries its acknowledgment and its
    end only, and a `find_tools` over HTTP notifies no listener. A notification carries nothing but
    its method and the subscription id: no tool names, arguments, paths or file contents. Progress
    and messages of a call stay on the call's own response (STD). Task status
    (`notifications/tasks`) is not delivered: the filter of the revision has no field for it;
    clients poll `tasks/get` (behaviour 19). [STD, rule 12]
23. **(v6) Whom a stream belongs to, and bounds:** streams are kept in memory per served project
    (one HTTP route; one stdio connection), never on disk and never across reconnections. A stream
    belongs to the credential that opened it — over HTTP the SHA-256 of the bearer token presented,
    over stdio the connection — and only reaches its own project. One credential holds at most 8
    open streams per project; a ninth `subscriptions/listen` is acknowledged by the protocol layer
    and then ends at once with error `-32600` "too many listen streams", naming the limit. A stream
    that ends for any reason frees its place at once. [GEN, rule 12]
24. **(v6) How a stream ends:** the client closes the event stream (HTTP) or sends
    `notifications/cancelled` for the request (stdio); or the server ends it with the result
    `resultType: "complete"` and the subscription id: one hour after it was opened (the client may
    listen again), when the project is no longer served (its window closed, behaviour 1) and when
    the server stops (behaviour 9). [STD, GEN]

25. **(v7) Our own clients without a session:** Ferris IDEA's own MCP clients — the SDK
    `ferris-idea-sdk` (stdio to `ferris-idea mcp`, SPEC-0366), the in-process call of
    `ferris-idea call`, `ferris-idea <domain> <verb>` and the tool list of `ferris-idea serve`
    (`call.rs`), the client of a running window (`client.rs`: `ferris-idea quit`, `ferris-idea
    open` of a file, `ferris-idea drive`) and the remote backend (`ferris-idea mcp` on an SSH host) — send no
    `initialize` and keep no session. Each request carries `io.modelcontextprotocol/protocolVersion`
    `2026-07-28`, its client capabilities and its `clientInfo` (the name it gave in `initialize`
    before) in `_meta` (behaviour 13); over HTTP also `MCP-Protocol-Version`, `Mcp-Method` and, for
    `tools/call`, `Mcp-Name`, and never `Mcp-Session-Id`. Groups a client asked for in
    `initialize` before (the remote backend: `all`) go into the capabilities of each request
    (behaviour 14). [STD]
26. **(v7) Discovery and fallback:** a client of a program it was not built with (the SDK, the
    window client, the remote backend) sends `server/discover` first. When the answer lists
    `2026-07-28` it goes on without a session. When the answer is an error or lists only earlier
    revisions it sends `initialize` of the revision it spoke before (`2025-06-18`; the remote
    backend `2025-03-26`) on the same connection and keeps that session exactly as before. A
    connection that fails or a program that ends during discovery is an error as before; it is
    never retried with weaker settings. The SDK says which revision it speaks
    (`Client::protocol_version`, an addition to its public API that needs no new version line
    under SPEC-0366 behaviour 10). [STD]
27. **(v7) Tasks in the SDK:** the SDK declares the Tasks extension. A `tools/call` answered with
    a task handle stays one call for its caller: the SDK polls `tasks/get` with its `_meta` at the
    interval the handle suggests (bounded to 10 ms … 60 s) and answers what a direct answer would
    have carried — `completed` its result, `failed` its error with the stable code (SPEC-0366
    behaviour 12), `cancelled` `ErrorCode::Cancelled`, an error of `tasks/get` itself as the call's
    error. Cancelling the call, its timeout and dropping it send `tasks/cancel` for its task
    instead of `notifications/cancelled`, and polling stops. The other clients do not declare the
    extension and get their answers directly, within their own limits, as before (behaviour 16).
    [STD]
28. **(v7) In-process calls** serve the server of their own build over an in-memory pipe and send
    their one request without `server/discover` or fallback: that server always speaks the
    revision. The client name in `_meta` is the one of their `initialize` before
    (`ferris-idea-call`, `ferris-idea-serve`, the Change Sets window's), so the action log and the
    session history name the same caller. [GEN]
29. **(v7) Left on the session revision on purpose:** test clients whose subject is the session
    revision itself — the window self-test (AK-5), the soak run of the hardening crate, the
    container smoke test and the MCP bundle's conformance script — keep `initialize`; so do the
    window tests of hand tests 202–204, which check what a session keeps (a denial not asked
    again in the same session, SPEC-0053), through `Client::connect_session`. Without a session
    nothing is kept between requests: a call after a denial is asked again, never allowed
    silently. The MCP bundle launcher answers as a server and is no client. [GEN, rule 12]

## Open for ROADMAP M11.1 (later versions)
- `notifications/tasks` on a listen stream, once the revision's filter names tasks.
- `io.modelcontextprotocol/serverInfo` in the `_meta` of every result (a SHOULD of the revision);
  today only `server/discover` and the end of a listen stream carry it.
- Refusing a listen stream beyond the limit before its acknowledgment (behaviour 23): the
  acknowledgment is sent by the SDK before the server learns the credential.
- Tasks for clients with several credentials (one token per start today: the binding of
  behaviour 17 already keeps their tasks apart).
- Cancelling a request without a session when its client closes the connection (the session-based
  path of SPEC-0053 v12 behaviour 8) proven by a test.

## Acceptance criteria
- **AK-1** Protocol over HTTP: without `Authorization` and with a wrong token → 401, nothing reaches MCP;
  with `Host: evil.example` or `Origin: http://evil.example` → 403; `initialize`, `tools/list` and a tool
  call with the token behave as over stdio (same tool names, same `read_file` result).
- **AK-2** A buffer registered as unsaved is returned by `read_file` over HTTP.
- **AK-3** The discovery file has mode 0600 in a 0700 folder, names port, token and URLs, lies outside
  the project, and is removed on stop; a stale file of a dead process is removed at the next start.
- **AK-4** The listener is bound to 127.0.0.1 only; turning the setting off closes the port.
- **AK-5** Window self-test: switched on in Settings › AI Assistant, the running window's server answers
  `tools/call read_file` with the text of an unsaved editor, and turning `mcp.http` off closes the port.
- **AK-6** Hand test: a real MCP client (Claude Code) connects with the URL and token of the discovery file.
- **AK-7** Over HTTP, a server with a window that asks: the client's name from `initialize` reaches the
  question; "Allow Once" lets the call through (protocol test with a stand-in window).
- **AK-8** *(v3)* Off by default, on via Settings: the defaults and a settings file without the key give
  `mcp.http = false`, `http = true` in `[mcp]` gives on (unit test); a window self-test starts without a
  server, switching the Settings row on starts one at once; `set_ide_settings` refuses `mcp_http: true`
  as invalid, with and without dry run, and accepts `false` (protocol test).

- **AK-9** *(v4)* Over HTTP, without `initialize`: `server/discover` lists `2026-07-28`, `2025-11-25`
  and `2025-06-18` and names the server; no response carries `Mcp-Session-Id`; `tools/list` offers
  the core set, with `?tools=vcs` also `git_status`, with the request's own groups `database`
  `run_sql` but not `git_status`, and the next request again only the core set; an unknown group
  is an error naming the known ones; `read_file` answers; the window's question for `create_file`
  names the client of the request's `_meta` (`agent-2026 3`); version `2099-01-01` → `-32022`
  naming `2026-07-28`; without the token → 401 (protocol test).
- **AK-10** *(v4)* Over stdio, without `initialize`: `server/discover` lists `2026-07-28`; a
  `tools/list` with groups `vcs` lists `git_status`, the next one without groups does not
  (protocol test).

- **AK-11** *(v5)* Over HTTP without a session: `server/discover` names
  `io.modelcontextprotocol/tasks`, an `initialize` of `2025-06-18` does not; with the extension
  declared `read_file` is answered directly and a `run_command` of four seconds with a task handle
  whose id has 64 hex digits; `tasks/get` answers `working`, then `completed` with the program's
  output; the same id on another project's URL is `-32602`; without the extension declared,
  `tasks/get` is refused with `-32021`; `tasks/cancel` of a running `run_command` gives
  `cancelled`, the program never writes its last file and the action log says `cancelled`
  (protocol test).
- **AK-12** *(v5)* Over stdio without `initialize`: a long `run_command` with the extension
  declared answers with a task handle and `tasks/get` later gives `completed` (protocol test).
- **AK-13** *(v5)* Store: a task of one credential is `unknown task` for another; with the limit
  reached a finished task makes room and running ones refuse a new task; after its lifetime a
  running task is stopped and `failed`, then forgotten; ids are 64 hex digits and differ (unit
  tests).

- **AK-14** *(v6)* Over HTTP without a session: `subscriptions/listen` with `toolsListChanged`
  and `resourceSubscriptions` answers an event stream whose first message is
  `notifications/subscriptions/acknowledged` with the request's id as subscription id and only
  `toolsListChanged`; a ninth stream of the same token ends with `-32600`; after one of the eight
  is closed by its client, a new one is acknowledged; closing the project ends an open stream with
  `resultType: "complete"`; without the token → 401 (protocol test).
- **AK-15** *(v6)* Over stdio without `initialize`: a listen stream with `toolsListChanged` gets
  its acknowledgment, then after a `find_tools` that enables `git_status` exactly one
  `notifications/tools/list_changed` with its subscription id and no other field; a second
  `find_tools` of the same group sends none; `notifications/cancelled` for the listen request
  ends the stream; in a session of `2025-06-18` the method is `-32601` (protocol test).
- **AK-16** *(v6)* Store: at most 8 streams per credential, another credential is not counted
  against them, a closed stream frees its place; a stream ends at its lifetime and at shutdown;
  `tools/list_changed` reaches the listeners of a stdio connection and none of an HTTP route
  (unit tests).

- **AK-17** *(v7)* SDK against a stand-in server of `2026-07-28`: the first request is
  `server/discover`, no `initialize` or `notifications/initialized` follows, and every request
  carries `_meta` with `2026-07-28`, the client `ferris-idea-sdk` and the Tasks extension;
  `protocol_version()` is `2026-07-28` (unit test).
- **AK-18** *(v7)* SDK fallback: a stand-in answering `server/discover` with `-32601`, and one
  listing only `2025-11-25` and `2025-06-18`, each get `initialize` of `2025-06-18`, then
  `notifications/initialized`, and tool calls without `_meta`; `protocol_version()` is
  `2025-06-18` (unit test).
- **AK-19** *(v7)* SDK task round trip: a call answered with a handle is polled until
  `completed` and answers the result's text; a `failed` task answers its stable code
  (`not_found`); every poll carries `_meta`; a cancelled and a timed-out call each send one
  `tasks/cancel` with their task id, no `notifications/cancelled`, and polling stops (unit test).
- **AK-20** *(v7)* In-process call: a refused `create_file` of client `sessionless-test` leaves
  `"caller":"mcp:sessionless-test"` in the action log without any `initialize`; the tool list of
  `ferris-idea serve` still lists every tool (unit test).
- **AK-21** *(v7)* SDK against the built program (trusted project, `run` granted):
  `protocol_version()` is `2026-07-28`; a `run_command` of three seconds answers its output; one
  cancelled three seconds after it started (a task by then) never writes its last file
  (integration test).
- **AK-22** *(v7)* Window client over HTTP: against the window's server it discovers
  `2026-07-28`, sends `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name`, gets no
  `Mcp-Session-Id` and its calls answer as before; against a stand-in that refuses
  `server/discover` it keeps a session of `2025-06-18` (protocol test).
- **AK-23** *(v7)* Remote backend: against `ferris-idea mcp` it lists every tool without
  `initialize`, the groups `all` in each request's capabilities; against a stand-in without the
  revision it keeps a session of `2025-03-26` (test).

## Out of scope
A Unix-socket transport (the token covers the same threat on loopback; considered again for Linux
multi-user hosts), remote access, OAuth, server-to-client requests (sampling, elicitation), a stdio
bridge that reads the discovery file for clients that cannot send headers.

## Security decision (rule 12)
The project owner decided on 2026-11-16 (PO-STATUS question 46 (c)) that the server is off by default
and switched on in Settings. A listening port is attack surface even on loopback with a token: the
token file is readable by every process of the same user, and a client that holds it can call every
tool the workspace grants. A user who does not use an MCP client over HTTP gets no port at all. An
agent can close the port but not open it, as with the other security switches agents may only turn
towards the safer side (ADR-0025 section 1a, SPEC-0319 behaviour 32).

## Known deviations from the reference
- Random port and a per-start token with a 0600 discovery file instead of a fixed port without
  credential (IMP-0100, OBS-0002).
- Tool calls are answered while the window shows a modal dialog (IMP-0101, OBS-0004).
