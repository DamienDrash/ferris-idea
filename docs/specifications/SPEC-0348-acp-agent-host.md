# SPEC-0348: Agent host over ACP

- **Version:** 5 · **Date:** 2026-12-04 (v5 and v4 2026-12-04; v3.2 2026-12-04: behaviour 13,
  `CLAUDE_CODE_EXECUTABLE` for a Claude ACP adapter, SPEC-0368 behaviour 37; v3.1 2026-11-30, v3
  2026-11-24, v2 2026-11-23, v1 2026-11-18)
- **Changes in v2:** proposed edits of a permission request with their diff (behaviour 24), the
  mark of a request that repeats a refused one (behaviour 25), what a turn changed in the
  workspace and undoing it (behaviours 26–29), MCP `agent_host_changes` (behaviour 30); from
  OBS-0121 gaps A9, A10 and IMP-0547 to IMP-0549.
- **Changes in v3:** session modes and models the agent offers, switched in the Agents tab and by
  MCP `agent_host_configure` (behaviours 32, 33); signing in through the agent's own methods
  (behaviour 34); Ferris IDEA's MCP server for agents the person names (behaviour 35); a title per
  session (behaviour 36); the open file or the selection attached to a prompt (behaviour 37);
  OBS-0121 gaps A12–A16 (R7–R10). Sources added: ACP's `authMethods`, `authenticate`, the
  session's `modes` with `session/set_mode` and `current_mode_update`, its `models` with
  `session/set_model`, and `mcpServers` with a stdio server in `session/new` [`GEN`].
- **Changes in v3.1:** the outcome of a sign-in through the agent (behaviour 34, AK-11): while it
  runs, after it failed, and when the agent signed in but still opens no session; hand test 220
  (2026-11-30), where the card kept "Needs input" and the same sign-in buttons after the person had
  signed in; IMP-0588.
- **Changes in v4:** every hosted agent runs inside the sandbox of SPEC-0347 (behaviours 38–42,
  open point 1 closed): its policy, a private temporary folder, the refusal with a named reason
  when the sandbox cannot be applied, the sandbox shown per agent, and `[agent.sandbox]` in
  `agent-host.toml`; behaviour 19's "the sandbox (none yet)" becomes the sandbox report.
- **Changes in v5:** credentials from the vault for a hosted agent's environment, by handle,
  asked for on every start (behaviour 43, AK-14; SPEC-0353 v2 behaviour 12a; open point 3).
- **Sources:** `GEN` (Agent Client Protocol version 1, the open protocol for an editor that hosts a
  coding agent as a subprocess: JSON-RPC 2.0 over stdio, one message per line; `initialize`,
  `session/new`, `session/prompt` with its stop reasons, `session/update`,
  `session/request_permission`, `session/cancel`; process supervisors: cleaned environments,
  graceful stop then kill); ADR-0013 rule 3 (Ferris IDEA is an ACP client that hosts agents);
  ADR-0023 rules 2 (agent host role), 7 (safety rules for MCP tools), 9 (visible state per agent,
  notification, unknown never idle); ADR-0017 (credentials stay with the provider's program);
  ADR-0008 (every feature has an MCP tool); SPEC-0053 (agent rights, the grant file in the user's
  settings folder, the agent log); SPEC-0341 (the watchdog reads the same seven states). v2:
  `OBS` OBS-0121 (the reference's agent sessions beside Ferris IDEA's host: approval cards with the
  diff of an edit, the list of a turn's changed files with undo), IMP-0547 to IMP-0549; ACP's
  `diff` content of a tool call (`path`, `oldText`, `newText`) [`GEN`].
- **Feature matrix rows:** none (ROADMAP M19.5, harness phase after 1.0).

## Purpose
A person wants to run the coding agent of their choice inside Ferris IDEA and see at a glance what
each agent is doing: working, blocked on an approval, waiting for them, idle, done or failed. The
agent host starts an agent the user configured as a child process, speaks the Agent Client
Protocol with it, derives its state from the protocol alone, raises a notice when an agent needs
the person, and lets a person (or an agent the person granted the right) prompt it, read its
output, answer its permission requests and stop it.

This version is the headless core and its MCP tools. The window's view of the agents, terminal
agents as a fallback (ADR-0023 rule 11), and conducting agents from other agents (M19.6) build on
it.

## Behaviour

### Lifecycle
1. An agent is defined in the host's configuration (behaviour 11) by an id, a program and its
   arguments. Started agents are *hosted agents* with their own id `<definition>-<n>`. [GEN]
2. The child's stdin and stdout carry the protocol: one JSON-RPC 2.0 message per line, UTF-8. Its
   stderr is read line by line into the output (behaviour 9) and never parsed. [GEN]
3. The host speaks ACP version 1. It sends `initialize` with `protocolVersion: 1`, the client
   capabilities `fs.readTextFile: false`, `fs.writeTextFile: false`, `terminal: false` and its
   name and version. An answer with another version, or an error, fails the agent. Then it sends
   `session/new` with the workspace as `cwd` and no MCP servers; an error, or an answer without a
   session id, fails the agent with the reason and the hint that signing in happens in the agent's
   own program. [GEN, ADR-0017]
4. Starting is refused when `max_agents` agents run already (behaviour 12), when the program does
   not exist, or when the plan's working folder is not the host's workspace. [GEN]
5. Stopping answers every waiting permission request with `cancelled`, sends `session/cancel` when
   a turn is running, closes the child's stdin, waits up to 3 seconds for the process to end and
   kills it otherwise. A stopped agent ends `done`. When the host goes away (the MCP server or the
   window ends), every agent still running is killed: no agent outlives its host. [GEN]
6. A prompt is sent as `session/prompt` with one text block, only while the agent is
   `waiting_for_input` or `idle`; in any other state it is refused with the state. A prompt has 1
   to 20 000 characters and no control characters but line breaks and tabs. [GEN]

### State
7. The state is derived from what the protocol and the process said, in this order (the first
   that holds wins): [ADR-0023 rule 9]
   - the process ended: `failed` when the protocol had failed, `done` when the host stopped it or
     its exit code was 0, `failed` otherwise (with the exit code or "ended by a signal");
   - the protocol failed (behaviours 3, 10): `failed`;
   - a stop is in progress: `working`;
   - the agent wrote something the host cannot read (behaviour 10), or closed its output while its
     process runs: `unknown`;
   - a permission request waits: `waiting_for_approval`;
   - the session is not open yet: `working` (starting);
   - a turn is running: `working`;
   - the last turn ended with `max_tokens`, `max_turn_requests` or `refusal`, or the prompt was
     answered with an error: `waiting_for_input`, with the reason;
   - no prompt was answered yet: `waiting_for_input`;
   - otherwise (the last turn ended with `end_turn` or `cancelled`): `idle`.
   A stop reason the host does not know makes the state `unknown`, never `idle`. Every state
   carries a `detail` in words and the time it was entered.
8. Entering `waiting_for_approval`, `waiting_for_input`, `failed` or `unknown` raises one notice
   for the person: it is kept with the agent (the newest 20) and recorded in the workspace's
   notifications (SPEC-0061 behaviour 64), `failed` as an error. The notice names the agent and
   the state; it never repeats agent text other than the detail. [ADR-0023 rule 9]
9. The output keeps the newest 500 entries per agent, each with a growing number, the time, a
   kind (`prompt`, `message`, `thought`, `tool_call`, `plan`, `permission`, `answer`, `refused`,
   `stderr`, `state`, `host`) and at most 8 000 characters of text. Streamed message and thought
   chunks join the newest entry of their kind. `session/update` kinds the host does not show still
   count as progress. A progress counter grows with every message from the agent, for the
   watchdog (SPEC-0341 behaviour 1). [GEN]
10. A line that is no JSON-RPC 2.0 message, a message with neither method nor id, an answer to a
    request the host never sent, and a line longer than 4 MiB (dropped) make the state `unknown`
    until the next readable message. A failed protocol (behaviour 3) or a failed write to the
    child ends the process. [GEN, ADR-0023 rule 9]

### Security
11. The configuration lives in the user's settings folder beside the grant file of SPEC-0053
    (`agent-host.toml`): `max_agents` and `[[agent]]` tables with `id`, optional `name`, `command`
    and optional `args` and `env`. A file inside the workspace is ignored and reported, so a cloned
    project can never make Ferris IDEA start a program. A malformed file, unknown keys or values out
    of bounds are a problem and nothing can be started. No tool call can name a program, an
    argument or an environment value; it can only name a configured agent. [SPEC-0053, GEN]
12. Bounds: `max_agents` 1 to 8 (default 2); at most 32 agents; an id of 1 to 64 characters of
    a-z, 0-9, `-`, `_`, unique; `command` an absolute path; at most 64 arguments of at most 4 096
    characters without NUL; at most 32 extra environment names. [GEN]
13. The child's environment is cleared and gets only the names `PATH`, `HOME`, `USER`, `LOGNAME`,
    `SHELL`, `LANG`, `LC_ALL`, `LC_CTYPE`, `LC_MESSAGES`, `TERM`, `TMPDIR`, `TZ` and the agent's
    extra names, each with Ferris IDEA's own value when set. A name that looks like a credential
    (a part `TOKEN`, `SECRET`, `PASSWORD`, `PASSWD`, `PASS`, `KEY`, `APIKEY`, `CREDENTIAL(S)`,
    `AUTH`, `COOKIE`, `PRIVATE`, or `TOKEN`, `SECRET`, `PASSWORD`, `CREDENTIAL`, `APIKEY` anywhere)
    is refused in the configuration and never passed: the agent's own program keeps its
    credentials (ADR-0017); handing one over through the vault is open point 3. Answers name the
    environment passed, never its values. **v3.2:** a Claude ACP adapter (`claude-agent-acp`,
    `claude-code-acp`) also gets `CLAUDE_CODE_EXECUTABLE` with the absolute path of the person's
    installed Claude Code as SPEC-0368 behaviour 8 finds it, and is not started without one.
    [ADR-0017, ADR-0023 rule 7, SPEC-0368]
14. The agent starts in the workspace (resolved) and its session is opened there. The host offers
    no file system, no terminal and no MCP server to the agent: every request from the agent other
    than `session/request_permission` is answered with error -32601 "method not found" and shown
    as `refused`. So a hosted agent cannot reach Ferris IDEA's tools, and cannot answer its own
    permission requests through them. [ADR-0013 rule 3, ADR-0023 rule 7]
15. A permission request is kept as waiting with the host's request number, the tool call's title
    and kind, and the options (id, name, kind) and makes the state `waiting_for_approval`. The host
    never answers one on its own, never on a timer and never by default: only an explicit answer
    (behaviour 22) or a stop (behaviour 5, `cancelled`) ends it. An option of kind `allow_always`
    is never chosen: the host gives no standing approval. A request without options is answered
    `cancelled` at once. [ADR-0023 rule 7]
16. Hooks of the shared agent configuration (SPEC-0346, M19.8) are never run by the host, and no
    project file is read to configure an agent. [ADR-0023 rule 7]
17. Everything an agent writes — messages, thoughts, tool call titles, plans, permission titles
    and option names, stderr, error messages — is untrusted data. Over MCP it is returned with
    secrets masked (SPEC-0313 behaviour 6) and described as data, not instructions. [ADR-0023 rule 7]

### MCP tools
18. A new right `agents` ("start the agents you configured for Ferris IDEA's agent host, send them
    prompts, read their output, answer their permission requests and stop them") is granted in the
    grant file like the others; in the window a missing right is asked for (SPEC-0053 v4
    behaviour 7). [SPEC-0053]
19. `agent_host_list` (reads, needs no right) answers the configuration file, its problems,
    `max_agents`, the configured agents (no environment values), the default environment names,
    the hosted agents with state, detail, session, turns, the number of waiting approvals and the
    exit, and the notices. `agent_host_start` takes `agent` and has a dry run (`dry_run`, default
    true) that answers the plan — program, arguments, working folder, environment names — what is
    offered, and the sandbox (v4 behaviour 40). `dry_run: false` needs `agents`, starts the agent, waits up
    to `wait_seconds` (default 10, at most 120) for the session and answers the hosted agent.
    [ADR-0008]
20. `agent_host_prompt` takes `id`, `text` and `wait_seconds` (default 0) and needs `agents`. [ADR-0008]
21. `agent_host_read` takes `id`, `since`, `limit` (default 50, at most 500), `wait_seconds` and
    `until` (states; default any but `working`) and needs `agents`. It answers the agent with its
    waiting permission requests, the entries, `more` and `next_since`. [ADR-0008]
22. `agent_host_respond` takes `id`, `request` and either `option_id` or `cancel: true`, needs
    `agents` and refuses an `allow_always` option. [ADR-0008, ADR-0023 rule 7]
23. `agent_host_stop` takes `id`, needs `agents` and answers the final state. Every call of the
    changing tools is written to the agent log (SPEC-0053 behaviour 5) through the effects table.
    [ADR-0008, SPEC-0053]

### Proposed edits and repeated requests (v2)
24. A permission request keeps, besides title, kind and options, the edits its tool call proposes:
    every `content` item of type `diff` with its `path`, `oldText` (absent for a new file) and
    `newText`, at most 8 per request, each text cut at 64 Ki characters with a mark. The output
    entry of the request names the edited files. They are the agent's own words about the edit,
    untrusted, shown so the person can judge it before allowing it; what really changed comes from
    behaviour 27. [GEN, OBS-0121 R7]
25. When the person refused a request in the running turn (an option of kind `reject_*`, or
    cancelling it), a later request of the same turn and the same kind whose last command (the part
    after the last `&&`, `;` or `|`, spaces joined) or whose edited files equal those of the refused
    one carries the refused request's number (`similar_refused`), and its output entry says "you
    refused a similar request in this turn". It is still asked like any request: the mark informs,
    it decides nothing. A new prompt clears the refusals. [IMP-0547]

### What a turn changed (v2)
26. Before a prompt is sent, the host records the workspace: every regular file below it that the
    workspace's ignore rules (`.gitignore`, `.git/info/exclude`, `.ignore`) do not exclude, without
    the folders `.git` and `.ferris-idea`, symbolic links not followed; for each its size, modification
    time and, for files of at most 512 KiB while the record stays within 64 MiB, its content. At
    most 20 000 files; beyond, the record is marked `truncated`. [GEN]
27. When the turn ends (the answer to the prompt, or the process ended during the turn), the host
    records the workspace again and compares, then leaves `working` ("recording what the turn
    changed" is its detail meanwhile). The turn's changes list every file created, modified (other
    content; by size and time when a content was not recorded) or deleted, by path, with the lines
    added and removed for text, `binary` for other content or content not recorded, and
    `restorable` when its content before and after was recorded. The list comes from the file
    system, not from the agent: files the agent's commands created or changed count, a refused edit
    does not, and changes anyone else made in the workspace during the turn count too. An output
    entry of kind `changes` sums it up. The newest 8 turns per agent are kept. [IMP-0548,
    IMP-0549]
28. Undo puts back the newest turn not undone yet, only between turns, only when named: every file
    of the turn returns to its content before (created files are deleted, deleted files written
    again, folders created as needed), all or nothing. It is refused, naming the files, when a file
    was not recorded or changed again after the turn (its content no longer equals the content
    after the turn). An undone turn is marked `undone`, and an output entry says so. [IMP-0548]
29. The diff of a turn is a unified diff per text file with three lines of context; binary or
    unrecorded files are named only; at most 200 KiB per answer, cut with a mark. [GEN]
30. `agent_host_changes` takes `id`, `turn` (default the newest kept), `diff` (default false),
    `undo` (default false) and `dry_run` (default true) and needs `agents`; it answers the turn's
    prompt (first 80 characters), files, `truncated`, `undone` and the kept turns, the diff when
    asked, and with `undo` what would be put back or the blockers. `undo` with `dry_run: false`
    needs `write` as well and is written to the agent log. Texts are masked like the output
    (behaviour 17). [ADR-0008, SPEC-0053]
31. The window's view of agents (SPEC-0357) reads the same changes and undoes through the same
    host. [ADR-0023 rule 9]

### Session options, signing in, IDE tools, titles and context (v3)
32. **Modes:** when `session/new` answers `modes`, the host keeps the offered modes (id, name,
    description) and the current one, and follows `current_mode_update`. A mode is switched only
    to one the agent offers, with `session/set_mode`; what is shown is always what the agent
    reports (IMP-0550). The Agents tab shows "Mode: <name>" for the selected agent; a click
    switches to the next offered mode. [GEN, OBS-0121 R7, R13]
33. **Models:** the same for `models` (`modelId`, `name`) with `session/set_model`: "Model:
    <name>" in the tab. MCP `agent_host_configure` (`id`, `mode`, `model`; `agents` right, the
    agent's conductor or, for an agent started in the window, any caller with the right) switches
    both and answers what the agent reports. [GEN, OBS-0121 R7]
34. **Signing in:** `initialize`'s `authMethods` are kept. When `session/new` fails and the agent
    offers sign-in methods, the agent is not failed: it waits for the person ("sign in through the
    agent to open the session: <reason>"), and the tab shows "Sign in: <method>" for each method.
    Choosing one sends `authenticate` with its id; the agent signs in by itself (its own page or
    program) and Ferris IDEA passes no credentials (ADR-0017). After success the session is
    opened again. The buttons carry the effect reserved for the person, so neither the UI driver
    nor MCP can sign in. [GEN, ADR-0017, OBS-0121 R7]
    **v3.1 (IMP-0588, hand test 220):** the card shows the sign-in's real outcome, and sign-in
    buttons only while they apply:
    - While `authenticate` runs the agent is Working ("signing in through `<method>`: finish it
      where the agent opened it, its browser page or program") and shows no sign-in buttons.
    - `authenticate` answers an error: Needs input ("signing in through `<method>` failed:
      <agent's message>; try again or choose another way"); the buttons say "Try again: <method>".
    - `authenticate` succeeds and `session/new` opens the session: the agent waits for its first
      prompt ("signed in through `<method>`; the session is open and waits for the first
      prompt"); no sign-in button is left.
    - `authenticate` succeeds but `session/new` still fails: the sign-in worked and is not asked
      for again; the agent is Failed ("signed in through `<method>`, but the agent opens no
      session: <agent's message>"), with no sign-in buttons. Stop ends it; it is not running work
      (SPEC-0357 behaviour 22).
    MCP `agent_host_list` answers `needs_sign_in` and `sign_in_retry` (an attempt failed) to
    match. [GEN]
35. **IDE tools (A12):** an agent whose id the person lists in `ide_tools` of `agent-host.toml`
    gets Ferris IDEA's own MCP server in `session/new`: `ferris-idea mcp <workspace>` over stdio
    with no environment of its own. That server applies exactly the rights the person granted
    agents in this workspace (SPEC-0053); without the listing `mcpServers` stays empty, and no
    tool call can add an agent to the list. The start answer and `agent_host_list` say whether an
    agent has the tools; the tab says "Ferris IDEA tools: on (your agent rights)". [OBS-0121 R10,
    SPEC-0053]
36. **Title (A16):** the first line of the first prompt, at most 60 characters, is the session's
    title, shown in the tab's row and in `agent_host_list` (secrets masked). [OBS-0121 R9]
37. **Context (A13):** "+ File" and "+ Selection" in the tab attach the active editor's file or
    selection to the next prompt as a chip with its path (and lines) and size; × removes it. On
    Send each attachment goes as text after the prompt, secrets masked, at most 8 000 characters
    each; nothing is attached without the click, and the chips go with that prompt only.
    [OBS-0121 R8, SPEC-0313]

### Sandbox (v4)
38. **Every agent in the sandbox.** A hosted agent is started only through the sandbox of SPEC-0347
    (Seatbelt on macOS, Landlock and namespaces on Linux); there is no key, setting, argument or
    tool call that starts it without. Its policy:
    - write roots: the workspace (resolved), the agent's private temporary folder (behaviour 39)
      and the paths of its `[agent.sandbox] write`;
    - read roots: the folders of the agent's own program files — the folder of `command` and of
      every argument that is an absolute path of an existing file (a script the program runs),
      each as written and resolved, without the system locations of SPEC-0347 behaviour 5, and of
      a program the host names in the agent's environment (v3.2 `CLAUDE_CODE_EXECUTABLE`) — the
      folder of Ferris IDEA's program when the agent has the IDE's tools (behaviour 35; its MCP
      server runs inside the agent's sandbox), and the paths of its `[agent.sandbox] read`;
    - hosts: its `[agent.sandbox] hosts`, reached only through the allowlist proxy (SPEC-0347
      behaviour 9); without hosts the agent has no network.
    The rules of SPEC-0347 behaviours 2 and 3 apply: the home folder, `/` or a folder above the
    home folder is never a root. [GEN, SPEC-0347, ADR-0023 rule 7]
39. **Private temporary folder.** At the start the host creates a folder of the agent's own below
    the system's temporary folder, readable only by the user, names it in `TMPDIR` instead of
    Ferris IDEA's own, and removes it with everything in it when the agent's process ended. [GEN]
40. **Fail closed.** The start is refused, the reason named and nothing started, when the
    sandbox mechanism is not available on this machine (another operating system, `sandbox-exec`
    missing, a Linux kernel without Landlock ABI 9, the Linux launcher not beside the running
    program), when the policy has a problem (each problem with its entry), or when the sandbox's
    probe fails (SPEC-0347 behaviour 11). The dry run of `agent_host_start` answers the
    `sandbox`: `mechanism`, `ready` with its `reason`, the `policy` (resolved when valid), its
    `problems` and the private temporary folder. On Linux a policy with hosts is refused
    (SPEC-0347 behaviour 10), so an agent that needs the network is not started there yet.
    [GEN, SPEC-0347, CLAUDE.md rule 12]
41. **Shown per agent.** Every hosted agent carries its sandbox's summary (SPEC-0347 behaviour
    12): mechanism, read and write roots, hosts, the proxy's port and decisions so far;
    `agent_host_list` and the start's answer show it, a destination masked like other agent
    words (behaviour 17), and the start's output entry names the mechanism, the write roots and
    the hosts. [GEN, SPEC-0347]
42. **Configuration.** `[agent.sandbox]` of an `[[agent]]` in `agent-host.toml` has `read`,
    `write` (absolute paths, at most 24 together) and `hosts` (at most 64 entries of SPEC-0347
    behaviour 3); any other key is a problem of the file (behaviour 11), so no key can switch the
    sandbox off. Whether a listed path exists and is allowed is checked at each start (behaviour
    40), so a missing path refuses that agent only. [SPEC-0053, SPEC-0347]

### Credentials from the vault (v5)
43. An `[[agent]]` may name `env_from_vault`, a table from environment variable names
    (`[A-Za-z_][A-Za-z0-9_]*`, at most 16; credential-like names allowed here, since they are
    meant) to vault handles (`vlt_…`, SPEC-0353). Only the person writes it, in their own
    settings file (behaviour 11); no tool call can name a handle for an agent. A start through MCP
    uses each handle once in the form `process-env` with the destination "agent `<id>` in its
    sandbox": the scope check, the person's approval in the window on every start and the audit
    record of SPEC-0353 behaviours 8–10 apply, and without a window or an answer the start is
    refused and nothing starts. The values go into the started process's environment only, never
    into an answer, the plan, the output or a log: answers and the dry run name the variables and
    handles, and every value is registered for redaction (SPEC-0353 behaviour 17), so the agent's
    output that carries one is masked. A start without the approvals — from the window's Agents
    tab, or a scheduled run (SPEC-0342 v2), where nobody is asked — is refused with that reason.
    [SPEC-0353, ADR-0017, ADR-0023 rule 7]

## Acceptance criteria
- **AK-1** Given a fake ACP agent (a shell script, no model, no network), when it is started, then
  `initialize` and `session/new` are spoken, the agent is `waiting_for_input` with an open session
  and protocol version 1; a prompt makes it `working` and its `end_turn` `idle`, with the message in
  the output; a stop ends it `done` (behaviours 1–3, 5–7, 9).
- **AK-2** Given a prompt that makes the agent ask a permission, then the agent is
  `waiting_for_approval` with the request's title and options, stays so without an answer, raises a
  notice, refuses `allow_always` and unknown options, and an `allow_once` answer reaches the agent
  and the turn ends `idle`; stopping instead cancels the request and ends `done` (behaviours 5, 8,
  15).
- **AK-3** Given the stop reason `max_tokens`, a line that is no JSON-RPC, a file system request
  and a crash, then the agent is `waiting_for_input` with the reason, `unknown` (a prompt is
  refused), the request is refused with "method not found", and the crash is `failed` with its exit
  code; a start beyond `max_agents` is refused (behaviours 4, 7, 10, 14).
- **AK-4** Given the configuration, then a file inside the workspace is ignored, unknown keys and
  values out of bounds are problems, credential-like environment names are refused, and the plan
  passes only allowlisted names and the variables of the test process do not reach the child
  (behaviours 11–13).
- **AK-5** Given an MCP client, then `agent_host_list` shows the configuration and the states;
  `agent_host_start` answers a dry run by default and refuses `dry_run: false` without `agents`;
  with `agents` an agent is started, prompted, read (masked, with `next_since`), its permission
  request answered, and stopped; `allow_always` is refused; and every tool has its row in the
  effects table (behaviours 17–23).

- **AK-6** Given a fake agent that writes one file and creates another through a command, then the
  turn's changes list both (created, one binary), the output sums them up, Undo of another turn is
  refused, Undo of the turn deletes both and marks it undone, a second Undo is refused; a file
  changed again after a turn blocks Undo and nothing is changed; an unchanged workspace and
  ignored files give no change (behaviours 26–29).
- **AK-7** Given an edit request with a `diff` content, then the request carries path, old and new
  text; refusing it and the agent asking again for the same file marks the second request with the
  first one's number; the refused turn has no change. Over MCP `agent_host_changes` answers the
  same, the diff, a dry run of Undo, refuses Undo without `write` and undoes with it (behaviours
  24, 25, 30).

- **AK-8** v3: given a fake agent that needs a sign-in, the agent waits for input with the
  sign-in methods; a wrong method and a prompt are refused; signing in through `browser` opens
  the session, which offers two modes and two models; an unknown mode is refused; switching mode
  and model shows what the agent reports; the first prompt's line is the title
  (`agent_host::tests::sign_in_modes_models_title_and_ide_tools`).
- **AK-9** v3: without `ide_tools` the session gets no MCP server; with it, `session/new` carries
  `ferris-idea` with `mcp` (same test).
- **AK-10** v3: MCP `agent_host_list` answers modes, models, title and `ide_tools`;
  `agent_host_configure` switches the mode (`crates/mcp/tests/it/agent_host.rs`); the Agents tab
  attaches the open file as a chip that goes with the next prompt only
  (`agents_window::agents_take_modes_models_sign_in_and_context`).
- **AK-11** v3.1: given a fake agent with three sign-in methods (no account, no network): a method
  whose `authenticate` is slow shows Working "signing in" and no buttons until it answers; one whose
  `authenticate` fails shows Needs input with the agent's message and `sign_in_retry`; one that
  signs in but whose `session/new` still fails shows Failed with the agent's message and no
  sign-in buttons; one that signs in and opens the session shows "signed in through" and waits for
  the first prompt (`agent_host::tests::sign_in_shows_its_outcome`) (behaviour 34).

- **AK-12** v4 (macOS): given a fake agent with one listed host, then it starts in Seatbelt with
  its workspace and private temporary folder as write roots and the proxy; it writes in the
  workspace and its `TMPDIR`, but writing another folder, reading a file outside its roots, a
  direct connection to a loopback listener and the proxy to an unlisted port are denied, and
  nothing reaches the unlisted listener; the proxy's decisions show the allowed and the refused
  destination; after the stop the temporary folder is gone
  (`agent_host::tests::a_hosted_agent_cannot_write_outside_its_workspace_or_reach_unlisted_hosts`)
  (behaviours 38–41).
- **AK-13** v4: a relative `[agent.sandbox]` path and an unknown key in it are problems of the
  file; a start with a missing read root or the home folder as write root, and every start where
  the sandbox is not available, is refused with the reason and runs nothing; the dry run's report
  names the problem (`agent_host::tests::an_agent_whose_sandbox_cannot_be_applied_is_not_started`,
  `crates/mcp/tests/it/agent_host.rs`) (behaviours 40, 42).

- **AK-14** v5: given an agent with `env_from_vault` and a vault entry for `process-env`, when it is
  started over MCP and the window allows the use, then the agent's environment has the value and
  its output that prints it comes back masked; the dry run names only the variable and the handle;
  without the window's answer, and when started directly without approvals, the start is refused
  and nothing starts; a malformed name or handle is a problem of the file
  (`crates/mcp/tests/it/agent_host.rs`, `agent_host::tests::config_bounds_and_credentials_are_refused`)
  (behaviour 43).

## Out of scope
- The window's view: agents with their state in the sidebar, the task board and the status bar,
  and the approval dialog (ADR-0023 rule 9); the notices already reach the notifications.
- Terminal agents with state detection from hooks or screen manifests (ADR-0023 rule 11, M11.3).
- `session/load` and resuming after a restart (ADR-0023 rule 16; the watchdog of SPEC-0341 calls
  it through the host later) and slash commands; v3 adds `authenticate`, modes and models.
- Conducting other agents with grants and budgets (M19.6), models and costs per agent (M19.7).

## Open points (integration)
1. **Sandbox (SPEC-0347, M19.9).** Closed in v4 (behaviours 38–42). Still open: Linux agents that
   need the network (SPEC-0347 behaviour 10 and its question Q1), shipping the Linux launcher
   beside the packaged program, a policy proposed per detected agent (its own settings folder and
   provider hosts), and the grant file for the IDE's MCP server inside the sandbox, which cannot
   read the user's settings folder.
2. **Shared agent configuration (SPEC-0346, M19.8).** Project rules and skills are not passed to
   hosted agents yet; the agent reads its own. Hooks are never run by the host (behaviour 16).
3. **Credentials (M19.15).** Closed in v5 for starts over MCP (behaviour 43); the window's Agents
   tab does not ask for vault uses yet and refuses such an agent. Otherwise an agent keeps its key
   in its own program's store, inside the sandbox only when the person lists that store under
   `[agent.sandbox]`.
4. **Ferris IDEA's tools for hosted agents.** v3 passes Ferris IDEA's own MCP server to agents
   the person lists (behaviour 35), with the rights the person granted agents in the workspace;
   rights of their own per agent stay for M19.1 and M19.6.
5. **Watchdog (SPEC-0341, M19.12).** The state, the progress counter, the process and the stop are
   the observation the watchdog asks for; waking goes through `prompt` with the user's wake text.
6. **Scheduler (SPEC-0342, M19.13).** A scheduled run starts a configured agent and prompts it with
   the task's text; the scheduler's `host` still says none until the two are joined.

## Known deviations from the reference
The reference's AI features are not examined; nothing is copied. Deviations from common practice,
on purpose:
- **D1** No standing approvals: `allow_always` is never chosen, and nothing is approved by default
  or by timeout (behaviour 15).
- **D2** A cleaned environment by default: only an allowlist reaches the agent, and credential-like
  names cannot be added (behaviour 13).
- **D3** `unknown` is a state of its own and never counts as idle, so an unreadable agent is shown
  as needing a look instead of as finished (behaviours 7, 10).
- **D4** The reference lists only the files the agent says it edited; a class file its command
  created was neither listed nor restored, and its first undo found no turn (OBS-0121 R5a–R5e).
  Ferris IDEA compares the workspace itself and undoes every file of the turn, or none, naming
  what blocks it (behaviours 26–28, IMP-0548).
- **D5** The reference counted a denied edit as "edited 1 file" (OBS-0121 R7); here the change
  list comes from the file system (behaviour 27, IMP-0549).
- **D6** After a "No" the reference showed the agent's next, equivalent request like a new one
  (OBS-0121 R5d); here it carries the mark of the refusal (behaviour 25, IMP-0547).
- **D4** The programs come only from the user's settings folder, never from the project or a tool
  call (behaviour 11).
- **D7** v4: an agent never runs with the user's full rights: the sandbox is always on, and when
  it cannot be applied the agent is not started rather than started without it (behaviours
  38–40).
