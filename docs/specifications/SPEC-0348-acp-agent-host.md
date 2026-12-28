# SPEC-0348: Agent host over ACP

- **Version:** 10.8 · **Date:** 2026-12-27 (v10.8 2026-12-27: an agent with hosts starts on Linux
  where the sandbox has its namespaces layer, behaviour 40; v10.7 2026-12-24: a price an agent did not report is
  unknown, not 0, and holds the budgets it counts toward, behaviour 69, AK-36; v10.6 2026-12-24: on a self-hosted server a container of its own stands for
  the sandbox, behaviour 38a; v10.5 2026-12-23: a lock of the sums file is let go
  at once also while another thread starts a program, behaviour 68a, AK-34; v10.4 2026-12-22: who waits for the lock of the sums
  file is next in line, before the process that just changed them, behaviour 68a, AK-34; v10.3 2026-12-16: the lock of the sums file is the
  whole wait, also between threads of one process, behaviour 68, AK-34; v10.2 2026-12-15: the wait for the lock of the kept
  sums blocks instead of polling, so a process changing them back to back keeps no other out,
  behaviour 68a, AK-34; v10.1 2026-12-15: the running confined terminal's
  rows follow the height of its panel as its columns follow the view's width, behaviour 61b,
  AK-35, ROADMAP M11.3; v10 2026-12-15: a lock around each change of the kept
  sums, and use that cannot be counted yet is kept and counts as the cap, behaviour 68, AK-34;
  v9.9 2026-12-15: a running confined terminal takes
  the width of its view, set by the host from outside on the agent's own pseudo-terminal, and its
  screen is a terminal tab that `terminal_read` reads with the `terminal-read` right, behaviour
  61a, AK-33, ROADMAP M11.3; v9.8 2026-12-15: Settings › AI › Agents shows the
  budget across agents read only, behaviour 67, AK-32; v9.7 2026-12-15: the sums of the budget across agents
  are kept in the settings folder across a restart and a resume, and a missing or broken sums file
  counts as the cap, behaviour 66, AK-31, open point 9; v9.6 2026-12-15: a budget across agents, for all
  agents of the host and per conductor, kept and enforced by the host, every refusal logged,
  behaviours 62–65, AK-29, AK-30, open point 9, SPEC-0349 open point 2, ROADMAP M19.6/M19.7;
  v9.5 2026-12-15: the window names a terminal agent
  `Terminal agent, in a confined terminal` with its network, and the person starts it from +,
  SPEC-0357 v5.9 behaviour 35, behaviour 59, open point 9; v9.4 2026-12-15: a terminal agent runs in a confined
  terminal, a new pseudo-terminal created inside its sandbox, under the rule of the headless CLI
  (the project owner's decision of 2026-12-14, option b), behaviours 60–61, AK-28, open point 9, SPEC-0357
  behaviour 35, ROADMAP M11.3; v9.3 2026-12-15: the window shows each configured
  agent's record and limits in words, and the person runs a headless CLI from + with the prompt
  typed into its Run once dialog, behaviour 59, AK-27, open point 9, ROADMAP M11.3; v9.2 2026-12-15: `agent_host_start` starts a headless CLI
  with its one `prompt`, under the same rights, limits and conductor rules as every start,
  behaviour 58, AK-26, ROADMAP M11.3; v9.1 2026-12-15: open point 9 names the boundary for
  terminal agents, the project owner's decision of 2026-12-15, SPEC-0357 v5.6 behaviour 35; no behaviour
  changes; v9 2026-12-14, the project owner's decision of 2026-12-14: a
  headless CLI runs its one prompt without ACP in its own worktree, without Ferris IDEA's tools
  and vault values; its network is off unless the person lists exact host names, reached over
  HTTPS only through the allowlist proxy, and every connection is logged, behaviours 55–57,
  AK-25, ADR-0013 amendment to rule 4, open point 9 closed for the host; v8.1 2026-12-14: a resume keeps the limits and the
  spent use of the process it replaces and never widens them; a resumed agent with a budget whose
  earlier use this host does not know takes no prompt, behaviour 54, AK-24, open point 9; v8 2026-12-14: an adapter record per agent declares its
  features, and limits per agent deny features, restrict tool kinds and set a budget; nothing an
  agent does not declare is offered or allowed, behaviours 49–53, AK-22, AK-23, ROADMAP M11.3,
  ADR-0013 rule 4; v7 2026-12-09: an agent commits from its worktree into
  an object folder of its own, and Ferris IDEA takes the commits after each turn, checked,
  behaviour 48, AK-21, open point 8 closed with the owner's answer "c", SPEC-0340 v4; v6 2026-12-09: a hosted agent works in an agent
  worktree of its own by default, behaviour 47, AK-20, open point 8, SPEC-0340 v2.1; v5.9 2026-12-09: behaviour 43 made precise where
  it was first implemented — names the host sets itself, one approval per process, a resume is a
  new start and the watchdog's is refused, the refusal in the host itself, AK-14; v5.8 2026-12-09: a dead agent's saved session is
  loaded again through ACP `session/load` for the watchdog, behaviour 46, AK-19, open point 5,
  SPEC-0341 v4 behaviours 24–28; v5.7 2026-12-09: open point 2 closed, the project's
  shared rules and skills go to a hosted agent with its first prompt, behaviour 45, AK-18,
  SPEC-0346 v2 behaviour 19; v5.6 2026-12-09: open point 5 closed, the watchdog
  watches this host's agents in the beat, SPEC-0341 v3; v5.5 2026-12-09: open point 6 closed, the scheduler
  starts its runs through this host, SPEC-0342 v3; v5.4 2026-12-08: `keychain` in `[agent.sandbox]`,
  the owner's answer "a", with its warning, behaviours 41 and 42, AK-17, SPEC-0347 v3.7
  behaviour 9b; v5.3 2026-12-08: the agent's sign-in page, which it
  cannot open inside its sandbox, is handed to Ferris IDEA and opened by the person's click,
  behaviour 44, AK-16, SPEC-0347 v3.6 behaviour 16; v5.2 2026-12-08: on Linux an agent with
  `listen_loopback` starts and listens inside its sandbox, SPEC-0347 v3.5 behaviour 9a, behaviour
  42, AK-15; v5.1 2026-12-08: `listen_loopback` in
  `[agent.sandbox]`, behaviours 41 and 42, AK-15, SPEC-0347 v3.4 behaviour 9a; v5 and v4
  2026-12-04; v3.2 2026-12-04: behaviour 13,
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
- **Changes in v6:** ROADMAP M19.4 item 2 of SPEC-0340's plan (ADR-0014 rule 3, ADR-0023 rule
  6): every hosted agent starts in an agent worktree of its own (SPEC-0340 behaviours 27–33)
  unless the person writes `worktree = false` for it; its sandbox writes only its place in that
  worktree and reads the repository's Git folder; a resume goes back to the same worktree; Ferris
  IDEA's own Git runs in an agent worktree never trust what the agent can write there (behaviour
  47, AK-20). Committing from inside the sandbox stays open (open point 8).
- **Changes in v7:** the owner's decision of 2026-12-09 on open point 8 ("c: eigener
  Objektordner"; option a, a writable Git folder, rejected): an agent commits in its worktree
  into a Git folder and an object folder of its own; it writes nothing of the repository's Git
  folder; after each turn Ferris IDEA, outside the sandbox, takes the new objects into the
  repository with every object's name computed from its content and moves `agent/<name>` only
  then (behaviour 48, AK-21).
- **Changes in v8:** ROADMAP M11.3, ADR-0013 rule 4 (an agent adapter layer: per agent type how
  it is connected and what it can do): every configured agent gets an adapter record chosen by
  Ferris IDEA from its program, which declares its features; `[agent.adapter]` in
  `agent-host.toml` lets the person declare the report of use for a program Ferris IDEA does not
  know, deny features, restrict the kinds of tool calls and set a budget of reported use; the
  host refuses what is not effective; MCP `agent_host_adapters` shows records, limits and what
  each hosted agent spent (behaviours 49–53, AK-22, AK-23). Sources added: ACP's tool kinds
  (`read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `switch_mode`,
  `other`), its permission options `reject_once` and `reject_always`, and its requirement that
  every agent takes MCP servers over stdio in `session/new` [`GEN`].
- **Changes in v5:** credentials from the vault for a hosted agent's environment, by handle,
  asked for on every start (behaviour 43, AK-14; SPEC-0353 v2 behaviour 12a; open point 3).
- **Changes in v5.3:** the owner's decision of 2026-12-08 ("ja"): a hosted agent must be able to
  sign in; Ferris IDEA opens the agent's sign-in address on the agent's behalf, and the agent
  itself still may not launch programs (the rejected alternative: a key that lets the agent run
  `/usr/bin/open` itself). Behaviour 44, AK-16. Own observation of 2026-12-08 (an agent's
  program run outside the sandbox with a logging `open` first on its `PATH`): Antigravity
  (`agy acp`, 1.5.18) on `authenticate` with `oauth-personal` runs `open <address>` found on
  `PATH`, one argument, an `https://accounts.google.com/…` address whose `redirect_uri` is
  `http://localhost:<port>/auth/callback`; it does not read `BROWSER` on macOS and prints no
  address on its standard output or error.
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
    project file is read to configure an agent (its program, arguments, environment or sandbox).
    v5.7: the project's rules and skills are passed to it as data (behaviour 45). [ADR-0023 rule 7]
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
30. `agent_host_changes` takes `id`, `turn` (default the newest kept), `diff` (default false; with
    `per_file` each file carries its own diff instead of one for the turn, SPEC-0326 behaviour 74),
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
    - write roots: the workspace (resolved) — since v6 its place in its agent worktree instead
      (behaviour 47) —, the agent's private temporary folder (behaviour 39) and the paths of its
      `[agent.sandbox] write`;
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
38a. v10.6: **On a self-hosted server** the agent host in a workspace starts no process. It asks the server, which runs the
    agent in a container of its own (SPEC-0347 behaviour 1a, SPEC-0386 behaviours 67 to 67k) from a definition only the server's operator
    writes, and speaks ACP with it over the server. Behaviours 47 and 48 hold, always with a worktree; `[agent.sandbox]`, `env_from_vault`,
    `ide_tools`, headless and terminal agents do not exist there. Everything else of this specification holds unchanged. [SPEC-0386]
39. **Private temporary folder.** At the start the host creates a folder of the agent's own below
    the system's temporary folder, readable only by the user, names it in `TMPDIR` instead of
    Ferris IDEA's own, and removes it with everything in it when the agent's process ended. [GEN]
40. **Fail closed.** The start is refused, the reason named and nothing started, when the
    sandbox mechanism is not available on this machine (another operating system, `sandbox-exec`
    missing, a Linux kernel without Landlock ABI 9, the Linux launcher not beside the running
    program), when the policy has a problem (each problem with its entry), or when the sandbox's
    probe fails (SPEC-0347 behaviour 11). The dry run of `agent_host_start` answers the
    `sandbox`: `mechanism`, `ready` with its `reason`, the `policy` (resolved when valid), its
    `problems` and the private temporary folder. v10.8: On Linux an agent whose
    policy has hosts starts where the sandbox has its namespaces layer (SPEC-0347 v3.14 behaviours 10
    and 10a). Where the system refuses user namespaces it does not start; the refusal and the dry
    run's `reason` (then with `ready` false) say why and what a person can do (SPEC-0347 behaviour 8d).
    [GEN, SPEC-0347, CLAUDE.md rule 12]
41. **Shown per agent.** Every hosted agent carries its sandbox's summary (SPEC-0347 behaviour
    12): mechanism, read and write roots, hosts, the proxy's port and decisions so far;
    `agent_host_list` and the start's answer show it, a destination masked like other agent
    words (behaviour 17), and the start's output entry names the mechanism, the write roots and
    the hosts, and v5.1 `listens on loopback` after them when the agent may (behaviour 42).
    [GEN, SPEC-0347]
42. **Configuration.** `[agent.sandbox]` of an `[[agent]]` in `agent-host.toml` has `read`,
    `write` (absolute paths, at most 24 together) and `hosts` (at most 64 entries of SPEC-0347
    behaviour 3); any other key is a problem of the file (behaviour 11), so no key can switch the
    sandbox off. Whether a listed path exists and is allowed is checked at each start (behaviour
    40), so a missing path refuses that agent only. v5.1: `listen_loopback = true` lets the agent
    listen for TCP connections on loopback and connect to its own listener (SPEC-0347 behaviour
    9a, with its residual risks on macOS); it is false unless the person writes it, any other value
    is a problem of the file, and no tool call writes it (adding a detected program writes an
    `[[agent]]` without it, SPEC-0357 behaviour 12). The dry run's `policy` shows it. v5.2: on
    Linux the agent listens on the loopback of its sandbox's own network namespace, reachable from
    inside the sandbox only (SPEC-0347 v3.5 behaviour 9a); where the namespaces layer is missing
    the start is refused with SPEC-0347's reason naming the key. v5.4 (the owner's answer "a",
    2026-12-08): `keychain = true` lets the agent use the person's login keychain through
    `/usr/bin/security` (SPEC-0347 v3.7 behaviour 9b), with its residual risk K1: the agent can
    read every keychain item the keychain hands to `/usr/bin/security` without a prompt, not only
    its own. It is false unless the person writes it, any other value is a problem of the file,
    and no tool call writes it. The dry run's `policy` and the summary carry it. An agent with it
    is warned of wherever it is shown: the start entry says `may read your login keychain` after
    the network part (behaviour 41), and the window shows "<Agent> may read your login keychain"
    in its sign-in card and, in the warning style, in its status line (SPEC-0363 v1.4). On every
    system but macOS the start is refused, naming the key (SPEC-0347 behaviour 9b).
    [SPEC-0053, SPEC-0347]

### Opening the sign-in page for the agent (v5.3)
44. **The owner's decision of 2026-12-08:** an agent opens its sign-in page as a program does
    (`open <address>` on macOS, `xdg-open <address>` or `$BROWSER <address>` on Linux), which its
    sandbox forbids (SPEC-0347 behaviour 6: no program outside it starts, no system service).
    Ferris IDEA opens the page on the agent's behalf; the agent still launches nothing outside
    its sandbox (SPEC-0347 v3.6 behaviour 16).
    - **Stand-ins.** At the start the host writes two identical stand-ins, `open` and
      `xdg-open`, into `.ferris-idea-open/bin` of the agent's private temporary folder (behaviour
      39), puts that folder first on the agent's `PATH` and names the `xdg-open` stand-in in
      `BROWSER`. A stand-in launches nothing: it takes exactly one argument that does not start
      with `-` (otherwise it fails with one line on standard error), writes it as one file
      `req.*` into `.ferris-idea-open/requests` (written under another name and renamed, so the
      host never reads half a request) and ends with 0. Both folders are the person's only
      (`0700`). This uses only rights the sandbox already gives: the private temporary folder is
      a write root; no socket, no new rule. A program that runs `/usr/bin/open` by its absolute
      path is not caught and stays denied by the sandbox.
    - **Taking requests.** The host looks into the requests folder every 200 ms while the agent
      runs, at most 16 requests at a time, and removes every `req.*` it looks at. Only a regular
      file (no link, no folder) of at most 4 096 bytes of UTF-8 is read; anything else is refused.
    - **Checking the address.** Taken are only `https://` addresses with a domain name of at
      least two labels (not `localhost`, not an IP literal, no user part `user@`, port 1–65535
      when given) and `http://localhost`, `http://127.0.0.1` or `http://[::1]` with a port, the
      last only for an agent with `listen_loopback` (behaviour 42). Refused are every other
      scheme (`file:`, `javascript:`, custom schemes of programs), plain `http://` to any other
      host, an address with a space, a control character, a backslash or a character outside
      ASCII, and one longer than 4 096 bytes.
    - **Only for a sign-in, and not too often.** An address is kept only while a sign-in runs or
      the agent waits for one (behaviour 34) and its session is not open; at most 5 addresses a
      minute per agent are taken. The newest kept address replaces an earlier one; it is dropped
      when the session opens, the sign-in is cancelled or the process ends.
    - **Shown, never opened on its own.** Every request leaves one output entry ("the agent asks
      to open `<host>` for its sign-in; shown for you to open", or "refused to open an address
      for the agent: `<reason>`"). The snapshot carries the kept address as `open_request` (`url`,
      `host`, `time`; over MCP masked like other agent words, behaviour 17). The window's sign-in
      card shows it (SPEC-0363 v1.3 behaviour 31) with **Open in browser**, which carries the
      effect reserved for the person (`Effect::Trust`, behaviour 34), and **Copy link**. Ferris
      IDEA opens the address in the system browser only on that click; no MCP tool, UI driver,
      timer or default opens it.
    - **Linux.** The listener of an agent with `listen_loopback` is reachable from inside its
      sandbox only (SPEC-0347 behaviour 9a, L2), so a sign-in whose page returns to
      `http://localhost:<port>` on the agent cannot finish from the person's browser on Linux;
      the address is still shown, and Copy link lets the person finish it where the agent's
      own instructions say. Open point 7.
    [owner's decision 2026-12-08, own observation 2026-12-08, SPEC-0347 v3.6, CLAUDE.md rule 12]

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
    v5.9, as implemented:
    - **Names the host sets.** A name of `env_from_vault` that is one of `DEFAULT_ENV`, one of the
      agent's `env`, or `BROWSER` (behaviour 44) is a problem of the file: the host sets those
      itself and a vault value never replaces them.
    - **The question** says that the value goes into the environment of the hosted agent `<id>`,
      inside its sandbox, which reaches only the hosts of its `[agent.sandbox]` (or no host), and
      that the agent can read it there (SPEC-0353 v2 behaviour 12a). *Allow for This Session*
      counts once, as for every `process-env` use (SPEC-0353 behaviour 10); a denial holds for the
      MCP session. When one handle is denied or unanswered, nothing starts; handles already
      allowed for that start keep their audit record `used`.
    - **One approval, one process.** The values are handed to the one process started; the host
      keeps none after the start and the start's output entry names the variables only ("values
      from the vault: `<NAME>`, …"). A resume through `session/load` (behaviour 46) is a new
      start: the watchdog's resume, which nobody approves, is refused with the reason, and the
      saved session (`agent-sessions.json`, SPEC-0341 v4 behaviour 24) holds no handle, approval
      or value. A value holding NUL is refused and nothing starts.
    - **Refused in the host.** The host itself refuses to start a definition with `env_from_vault`
      unless the start carries a value for exactly each of its names, so every path that asks
      nobody (the Agents tab, a scheduled run, the watchdog) is refused in one place.

### Shared agent configuration (v5.7)
45. **Rules and skills with the first prompt.** A configured agent started from the Agents tab or
    by `agent_host_start` gets the project's shared agent configuration as SPEC-0346 v2 behaviour
    19 renders it: one text block ahead of the person's text in its first `session/prompt`, once
    per session. ACP offers no instructions field in `session/new`, and a text block is the
    content every agent takes; nothing is added to its sandbox, which already holds the workspace.
    Hooks are never passed or run (behaviour 16); a section with a secret-looking value is
    withheld (SPEC-0346 behaviour 11) and the text is masked once more (SPEC-0313 behaviour 6).
    Nothing is passed when the person lists the agent in `no_shared_config = ["<id>", …]` of
    `agent-host.toml` (an id that is no agent of the file is a problem of the file, behaviour 11;
    no tool call writes it), when the workspace is not trusted (SPEC-0278: passed rules steer the
    agent, as a written export does, SPEC-0346 behaviour 17), or when the project has no rules or
    skills. What is passed is shown: the start entry of the agent's output says it in one sentence
    (rules, skills, the files, sections withheld, hooks found and not run) or why nothing is, the
    first prompt's entry adds "passed the shared agent configuration ahead of this prompt (<n>
    characters)", and the dry run, the start's answer and `agent_host_list` carry
    `shared_config` (`passed`, `summary`, `rules`, `skills`, `withheld`, `hooks_not_run`,
    `sources`; never the text). Scheduled runs (SPEC-0342 v3) and Claude Agent (SPEC-0368), which
    reads its own `CLAUDE.md`, pass none yet. [GEN, SPEC-0346, ADR-0023 rule 7, ADR-0031]

### Loading a saved session (v5.8)
46. **`session/load`.** The host notes whether an agent advertises `agentCapabilities.loadSession`
    in its answer to `initialize`, and keeps the agent's session id for the watchdog only then.
    Resuming (SPEC-0341 v4 behaviour 25) starts the definition through the same path as a manual
    start (behaviours 4, 11–14, 38–40) under the hosted id it had: refused when an agent of that
    id still runs or the id is not of that definition; an ended agent of that id is replaced, its
    output with it. After `initialize` the host sends `session/load` with `sessionId`, `cwd` (the
    workspace) and `mcpServers` instead of `session/new`; an agent that no longer advertises
    `loadSession`, or that answers with an error, has failed with that reason. The history the
    agent replays as `session/update` notifications before its answer appears in the output as
    usual, but neither it nor the handshake counts as progress. Once the answer arrives the
    session is open (its modes and models taken from the answer as from `session/new`), the
    output says "resumed the saved session (session/load)" and the agent is `waiting_for_input`
    with "resumed its saved session; waits for your next prompt" until the person prompts it; the
    host sends nothing more. The project's shared configuration is not passed again (behaviour
    45). Each round the beat raises the host's numbering of hosted ids above every saved one
    (SPEC-0341 v4 behaviour 28). [GEN, ADR-0023 rule 16]

### Working in an agent worktree (v6)
47. **Its own worktree by default.** An `[[agent]]` has `worktree` (`true` unless the person
    writes `false`; any other value is a problem of the file, behaviour 11; no tool call writes
    it). With it, a start makes an agent worktree for the agent (SPEC-0340 behaviours 27–30)
    named after the hosted id (`_` becomes `-`, a long definition is cut so that `-<n>` stays):
    `.ferris-idea/worktrees/<name>` on the new branch `agent/<name>` at the workspace's `HEAD`,
    without running the repository's hooks. A number whose folder or branch is taken already (an
    earlier agent's, kept by SPEC-0340 behaviour 32) is skipped, so the hosted id and the worktree
    keep the same name. When the worktree cannot be made the start is refused with the reason and
    the hint `worktree = false`; a start that fails after the worktree was made removes it and its
    branch again. When the workspace is not in a Git repository there is no worktree: the agent
    works in the workspace and the output says why. [ADR-0014 rule 3, ADR-0023 rule 6]
    - **Where it works.** The agent's process starts in the workspace's place in its worktree
      (SPEC-0340 behaviour 27), `session/new` and `session/load` name that folder as `cwd`, a
      turn's changes are recorded and undone there (behaviours 26–28), and Ferris IDEA's MCP
      server of an agent with the IDE's tools (behaviour 35) serves that folder, with the grants
      the person gave it (none unless given; SPEC-0053). The start's output says "works in its
      agent worktree <folder> on the branch agent/<name>" (or "works in the workspace" and why);
      `agent_host_list` and the start's answer carry `cwd` and `worktree`; the dry run's
      `sandbox.work_in` says which of the three it will be.
    - **Its sandbox.** Write roots: its place in its worktree instead of the workspace, its
      private temporary folder and its `[agent.sandbox] write`. Read roots besides behaviour 38's:
      the repository's common Git folder (`git rev-parse --git-common-dir`), and the worktree's
      `.git` file when its place is a folder below the worktree's top. Nothing of the main working
      tree and nothing of the Git folder is writable: the agent cannot change the workspace, a
      branch, a ref, a hook, the configuration or an object of the repository. It reads Git's
      history and runs `git status`, `git diff` and `git log` in its worktree; Git's writes there
      (staging, committing) are refused by the sandbox (open point 8; v7: they go to its own Git
      folder, behaviour 48). Without a worktree the
      roots are behaviour 38's.
    - **Resuming.** The saved session (`agent-sessions.json`, SPEC-0341 v4 behaviour 24) names
      the worktree it worked in; a resume (behaviour 46) starts the agent in that worktree again
      whatever `worktree` says now, and in the workspace when the session worked there. A resume
      whose worktree is gone is refused with that reason. Values from the vault (behaviour 43)
      are unaffected: the worktree changes where the process starts, not what it is given.
    - **Ferris IDEA's own Git in an agent worktree.** The agent can rewrite everything in its
      worktree, its `.git` file included. Listing and removing agent worktrees (SPEC-0340
      behaviours 31, 32), which run outside the sandbox, never find the worktree's Git folder
      through that file: Git is pointed at the worktree's folder in the repository's Git folder
      (checked to point back at the worktree) and the common folder, with no file system monitor,
      no submodules and no hooks, and removing skips Git's own check, which would read the file.
      So nothing an agent writes in its worktree makes Ferris IDEA run a program. [CLAUDE.md
      rule 12, ADR-0023 rule 7]

### Committing from its worktree (v7)
48. **Its own Git folder and object folder.** The owner's decision of 2026-12-09 ("c"). Before an
    agent's process starts in its worktree, Ferris IDEA puts a Git folder of the agent's own in
    place of the worktree's `.git` file: `<worktree>/.git/` with `commondir` (the repository's
    common Git folder, read only), a detached `HEAD` at the commit of `agent/<name>`, a copy of
    the worktree's index, `refs/` (empty) and `objects/`, whose `info/alternates` names the
    repository's objects. A folder that is there already (a resume) is kept as it is; a `.git`
    that is neither Git's file nor a folder (a link) refuses the start. The process is given
    `GIT_OBJECT_DIRECTORY` (its own `objects/`) and `GIT_ALTERNATE_OBJECT_DIRECTORIES` (the
    repository's objects, read only), and through `GIT_CONFIG_COUNT` `core.hooksPath` set to
    nothing, `core.fsmonitor=false`, `gc.auto=0` and `maintenance.auto=false`; the same names
    from the agent's `env` are dropped, with `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR` and
    `GIT_INDEX_FILE`. So `git add` and `git commit` in its worktree write new objects, the
    index, `HEAD` and its log only into the agent's own Git folder, run no hook of the
    repository and pack nothing. [GEN, CLAUDE.md rule 12]
    - **What it may write.** The write roots stay those of behaviour 47; when its place is a
      folder below the worktree's top, `<worktree>/.git` becomes a write root instead of a read
      root. Nothing of the repository's Git folder is writable: no object, no ref (its own
      `agent/<name>` included), no hook, no configuration, no file of the worktree's folder in
      the Git folder (`gitdir`, `commondir`, `config.worktree`, `index`). The environment only
      tells Git where to write; the sandbox refuses the rest, so an agent that drops the
      variables gets Git's writes refused.
    - **Stricter than the decision's wording, on purpose.** The decision lets the agent write the
      ref files of its own branch. A ref update also creates `<ref>.lock` beside the ref and
      renames it; on Linux Landlock grants that only for the whole folder `refs/heads/agent/`,
      that is every agent's branch, and the branch would point at objects the repository lacks
      until they are taken. So the agent moves only its own `HEAD`, and Ferris IDEA moves
      `agent/<name>` to it after the checks below; the agent's commits land on its branch all
      the same. A `git switch agent/<name>` inside the sandbox makes the next commit fail.
    - **Taken after each turn.** When a turn ended (behaviour 27; also when the process ended in
      a turn) and before its worktree is removed, Ferris IDEA, outside the sandbox and without
      the agent's Git folder's settings: (1) reads the agent's `HEAD`, a regular file, not
      followed through a link; a full object name is the agent's commit, a symbolic `HEAD`
      takes nothing; the same commit as `agent/<name>` takes nothing; (2) lists the loose
      objects of the agent's object folder (regular files with object names in two-character
      folders; links, packs and everything else are skipped) and asks the repository which it
      lacks; (3) copies those, at most 20 000 objects and 512 MiB together, each checked to be
      the file it listed, into a fresh folder of its own; (4) packs them there with `git
      pack-objects` and adds the pack to the repository with `git unpack-objects --strict`,
      which computes each object's name from its content, checks each object's form (fsck) and
      that everything it names exists; (5) checks that the agent's commit is a commit and that
      everything it reaches is present (`git rev-list --objects --missing=error`); (6) moves
      `agent/<name>` with `git update-ref` from the value read in (1), so a branch moved
      meanwhile is not overwritten; (7) sets the worktree's index in the repository's Git folder
      to the commit (`git read-tree`), so listing (SPEC-0340 behaviour 31) counts no committed
      file as changed. Git runs on the repository's Git folder with no work tree, no hooks and
      no file system monitor. An object whose content does not match its name, a malformed or
      unreadable object, a missing one or a limit exceeded refuses the move: the branch stays,
      nothing but unreachable objects is added, and the output says why. The output entry
      `commits` says "agent/<name> moved to <commit> (<n> new objects checked and taken)" or
      "commits of agent/<name> not taken: <reason>". [GEN, CLAUDE.md rule 12]
    - **Removing.** Removing an agent worktree (SPEC-0340 behaviour 32) first takes its commits
      and is refused when they cannot be taken; then it puts Git's `.git` file, pointing at the
      worktree's folder in the repository's Git folder, back in place of the agent's Git folder
      (removed without following links), since Git removes no worktree without it.
    - **What the person sees.** Git run by the person in the worktree uses the agent's Git
      folder: a detached `HEAD` at the agent's last commit; `agent/<name>` and the listing are
      updated after each turn. Git prints that it could not create `packed-refs.lock` in the
      repository's Git folder after a commit (it tries to tidy references it does not have);
      the commit is made.

### Adapters: features and limits per agent (v8)
49. **Adapter record.** Ferris IDEA gives every agent of `agent-host.toml` an adapter record,
    chosen from its program's file name and its arguments when the file is read; never from the
    agent's answers or a tool call. The records: `gemini` (program `gemini`) and `antigravity`
    (`agy`), connection `native_acp`; `claude-code` (`claude-agent-acp`, `claude-code-acp`) and
    `codex` (`codex-acp`), connection `acp_adapter`; `claude-agent`, Ferris IDEA's own adapter
    (the agent `claude-plan` whose first argument is `claude-acp`, SPEC-0368), connection
    `built_in`; and `generic` for every other program, connection `acp`. A record declares
    features from a fixed list: `tool_calls`, `permission_requests`, `diffs` and `cancel` (how
    the host sees, asks about and stops what the agent does; every ACP record has them),
    `modes`, `models`, `sign_in`, `load_session` and `ide_tools` (an MCP server over stdio in
    `session/new`, which ACP asks of every agent; every ACP record has them, and the host still
    uses each only as far as the agent offers it, behaviours 32–35, 46), and `usage` (the report
    of SPEC-0344 behaviour 29): only `claude-agent` declares it. [GEN, ADR-0013 rule 4]
50. **The person's table.** An agent's table may have `[agent.adapter]` with `declares`, `deny`,
    `tool_kinds` and `budget_micros`; unknown keys are problems of the file, as everywhere in it.
    `declares` adds features to a `generic` record only, and only `usage`: the person vouches
    for a program Ferris IDEA does not know, as they do for its `command`; for a known program
    it is a problem, since its record is fixed. `deny` takes features away; `tool_calls`,
    `permission_requests`, `diffs` and `cancel` cannot be denied (a problem), because they are
    how the host keeps the agent in view. The **effective features** are the record's, plus
    `declares`, minus `deny`; `load_session` counts only when the agent also advertises it
    (behaviour 46). What is not effective is neither offered nor allowed: switching `modes` or
    `models` and signing in through the agent (`sign_in`) are refused with "its adapter does not
    allow `<feature>`"; without `load_session` the agent is not resumable and a resume is not
    started; an agent named in `ide_tools` without `ide_tools` is a problem of the file, and no
    MCP server is passed to it; without `usage` no budget can be set. Reports of use are still
    recorded as the agent's own estimate (SPEC-0344 behaviour 29); only `usage` lets the host
    count them against a budget. [GEN, CLAUDE.md rule 12]
51. **Tool kinds.** `tool_kinds` lists the ACP tool kinds the agent may use (`read`, `edit`,
    `delete`, `move`, `search`, `execute`, `think`, `fetch`, `switch_mode`, `other`; each at
    most once); without it every kind. A tool call without a kind counts as `other`. A
    permission request for a tool call of another kind is answered by the host itself, the one
    exception to behaviour 15 and only ever a refusal: with the request's first `reject_once`
    option, else the outcome `cancelled`, never `reject_always`; it is never pending and raises
    no notice, and the output entry `refused` says "request for a `<kind>` tool call refused:
    the agent's adapter allows <kinds>". A tool call of another kind that the agent reports
    (`tool_call`, before or without asking) ends the turn: the host sends `session/cancel` once
    per turn and the entry `refused` says why. The host cannot undo what the agent ran in its
    own process before the report; the sandbox (behaviours 38–42) stays the boundary for that.
    [GEN, CLAUDE.md rule 12]
52. **Budget.** `budget_micros` (1 to 10^12, millionths of a US dollar) caps the use an agent
    reports per process and its resumes (v8.1 behaviour 54). After each turn the host adds the
    `cost_micros` of the report's entries; once the sum reaches the budget, or after a turn
    whose cost is unknown (no report, an answer with an error, a stopped turn, an entry without
    `cost_micros` or in a currency other than `USD`: unknown use cannot be checked against a
    budget), every further prompt is refused with the reason, the watchdog's wake included,
    until the agent is stopped and started again. A turn already running is not cut off.
    [GEN, ADR-0023 rule 10]
53. **MCP `agent_host_adapters`.** Read only, needs no right: `config_file`, `problems`, and per
    configured agent `id`, `record` (`kind`, `connection`), the record's `features`,
    `declares`, `deny`, `effective`, `tool_kinds` (absent: every kind), `budget_micros`, and per
    hosted agent of it `id`, `spent_micros` and `blocked` (why a prompt is refused, else
    absent). [ADR-0008]
54. **Limits across a resume (v8.1).** A resume (behaviour 46) replaces an ended process under the
    same hosted id; it is a new process but not a new budget. When this host still keeps the ended
    agent of that id, the resumed agent gets the narrower of its limits and those the file gives
    now: the features both allow, the tool kinds both allow and the smaller budget (a budget set
    on either side counts); without `ide_tools` in them no MCP server is passed to it, whatever
    the start asked for. It starts with the use the ended one had spent and its refusal, and is
    refused at once when that use reaches the budget it keeps. When this host does not know the
    ended agent (Ferris IDEA started again since, or the ended agent is no longer among the
    finished ones it keeps), an agent whose file sets a budget is resumed but takes no prompt:
    "its use before this resume is not known to this host …, so its budget cannot be checked",
    the watchdog's wake included, until the person stops it and starts it again; its other limits
    are the file's, which the person wrote. The start's output entries say "kept from before the
    resume: <spent> of <budget> millionths of a US dollar spent" and, when it is refused,
    "further prompts are refused: <why>". A start that is not a resume begins at 0, as before.
    [GEN, ADR-0023 rule 10, CLAUDE.md rule 12]

### Headless CLIs (v9, the project owner's decision of 2026-12-14)
55. **A headless CLI.** An agent whose table has `[agent.adapter.headless]` is a headless CLI: a program
    that takes one prompt and ends, without ACP and without permission requests (`claude -p`,
    `codex exec` and the like). Its record has the connection `headless_cli`, its kind from the
    program as in behaviour 49 (`claude` is `claude-code`, `codex` is `codex`, `gemini` is
    `gemini`, any other `generic`), and the one feature `cancel`. It is started only with its
    prompt, which the host writes to its standard input and then closes; it is never sent ACP.
    Each line of its standard output becomes an output entry `message`, its standard error is
    kept as for every agent; it is `working` while its process runs, `done` when it ends with exit
    code 0, `failed` otherwise, and stopping it ends its process. It takes no further prompt, and
    modes, models, signing in, resuming and tool kinds are not offered (behaviour 50). Since it
    cannot be asked before it acts, it runs under stricter rules (ADR-0013 rule 4 with its
    amendment), each a problem of the file when broken: it works in an agent worktree of its own
    (`worktree = false` is a problem), it never gets Ferris IDEA's tools (`ide_tools` naming it is
    a problem) or values from the vault (`env_from_vault` is a problem, and a start that carries
    values is refused), the project's shared configuration is not sent to it, `[agent.sandbox]`
    `hosts` and `listen_loopback` are problems (its network is behaviour 56 only), and
    `[agent.adapter]` may only `deny` besides it. It runs in the sandbox like every agent (behaviours 38–40).
    [GEN, ADR-0013 rule 4, ADR-0023 rule 11]
56. **Its network, off by default.** Without `hosts` in `[agent.adapter.headless]`, or with an empty list,
    the agent has no network at all: no hosts, no proxy, no proxy variables. With `hosts` it
    reaches exactly those hosts and nothing else: each entry is an exact host name of at least two
    labels of letters, digits and `-` (at most 253 characters, compared without case), at most 64
    entries, each once; a wildcard (`*`), a port, an address, a URL or a path is a problem of the
    file when it is read, so it never reaches a start. Only the person writes the list: it is read
    from `agent-host.toml` in the user's settings folder, and no tool call writes it. Each name is
    reached on port 443 only, through the allowlist proxy of SPEC-0347 behaviour 9, which serves
    only `CONNECT`: plain HTTP through the proxy is refused (`405`), another port or host (`403`),
    as is a name that resolves to a local or private address. The proxy does not look into the
    tunnel; HTTPS is held by the port. [GEN, SPEC-0347, CLAUDE.md rule 12]
57. **Every connection logged.** Every decision of its proxy, allowed or refused, becomes one line
    of the agent log `.ferris-idea/agent-log.jsonl` (`time`, `agent` with the hosted id,
    `action` `network`, `destination` as asked, `allowed`, `reason`) and an output entry
    `network`, within a second of the decision and at the latest when the process ended. When a
    line cannot be written, or the agent asked for more than 900 connections (the proxy keeps
    1000 decisions, so more could not all be logged), the host ends the process and the agent is
    `failed` with the reason. [GEN, ADR-0023 rule 7]
58. **Started over MCP.** `agent_host_start` starts a headless CLI with its one `prompt` (1 to
    20000 characters, no control characters but line breaks and tabs, as for
    `agent_host_prompt`); without it, or with a prompt that breaks this rule, the start is refused
    before any process runs, and a `prompt` for an ACP agent is refused too (an ACP agent gets its
    prompts through `agent_host_prompt`). The dry run needs no prompt and shows the record's
    connection `headless_cli` and the listed `hosts`; it offers no MCP server and sends no shared
    configuration. The real start needs the `agents` right and follows the same limits
    (`max_agents`, `control.max_per_conductor`, `control.max_depth`), conductor record, ticket link
    and log as every start; the caller becomes its conductor. No tool call adds hosts, Ferris
    IDEA's tools or values from the vault (behaviours 55–56). [GEN, ADR-0008, ADR-0013 rule 4]
59. **In the window.** Settings › Tools › AI Assistant › Agents (SPEC-0138 v9 behaviour 1) shows
    each configured agent's record and limits in words instead of "Configured.": `ACP agent` or
    `Headless CLI, runs one prompt`, or since v9.5 `Terminal agent, in a confined terminal`; for a
    headless CLI and a terminal agent its network (`no network`, or `HTTPS to` and the listed
    hosts); the features it denies (`without` and their names); the
    tool kinds when restricted (`tools:` and the kinds, or `no tool calls`); the budget in US
    dollars when set (`budget $0.005`). Nothing there changes the file; Edit Agent Configuration
    stays the only way. In the + menu (SPEC-0363 behaviour 3) a headless CLI's row says "Runs one
    prompt" and opens **Run <name> once**: its record and limits in words, "It works without
    asking, in its own worktree, without Ferris IDEA's tools.", a prompt field with the focus,
    Cancel and Run. The chat's composer is not used, since it is replaced while the chat is not
    set up (SPEC-0138 v9). Run is enabled only with text in the field and starts the agent with
    that text, trimmed, as its one prompt, under the rule of behaviour 58 (no Ferris IDEA tools,
    no vault values, no shared configuration), then closes the dialog and shows its session;
    Enter in the field sends nothing, Escape and Cancel close the dialog. Since a headless CLI
    cannot be asked before it acts, Run is reserved for the person (effect `trust`, reserved as a
    decision): the UI driver and an agent operating the window cannot press it (ADR-0013 rule 4,
    SPEC-0357 behaviour 35). While **Use AI features** is off the row says so and opens that
    setting, as every agent's row. [GEN, ADR-0008, ADR-0013
    rule 4, CLAUDE.md rule 12]
60. **A terminal agent in a confined terminal.** An agent whose table has `[agent.adapter.terminal]`
    is a terminal agent: an interactive program that the person works with in a terminal, not
    over ACP. It falls under the full rule of a headless CLI (behaviours 55–57, the project owner's decision of
    2026-12-14, option b; SPEC-0357 behaviour 35), checked when the file is read as there: its own
    agent worktree, no Ferris IDEA tools, no vault values, no shared configuration, `[agent.sandbox]`
    `hosts` and `listen_loopback` are problems, `[agent.adapter]` may only `deny` besides it, and
    `[agent.adapter.headless]` beside it is a problem too. Its network is `[agent.adapter.terminal]`
    `hosts` with the rules of behaviour 56: none by default; exact host names that only the person
    writes; HTTPS only, through the allowlist proxy; every decision logged as in behaviour 57. Its
    record has the connection `confined_terminal`, its kind from the program as in behaviour 49,
    and the one feature `cancel`. [GEN, ADR-0013 rule 4, CLAUDE.md rule 12]
61. **The confined terminal.** A terminal agent is started only through the host's terminal start
    with a size of 20 to 500 columns and 5 to 200 rows; the ACP start, the headless start and
    `agent_host_start` refuse it, so no tool call starts it (SPEC-0357 behaviour 35: only the person
    does). Inside its sandbox the host runs the system's `script` (`/usr/bin/script`), which
    creates a new pseudo-terminal pair of its own (SPEC-0347 behaviour 6b) and runs the agent's
    program on it, after setting the terminal's size; the person's terminals and `/dev/tty` stay
    closed to it. The host writes the person's keystrokes to it, at most 64 KiB per write, and
    keeps the newest 1 MiB of what the terminal shows, read from a position, as bytes: nothing of
    it is interpreted and no ACP is sent. Output entries hold only the host's lines, its standard
    error and its `network` decisions. It is `working` while its process runs, `done` when it ends
    with exit code 0, `failed` otherwise; stopping it closes its input and ends its process as for
    every agent. `script` takes no size from a pipe; a running terminal's size changes only as
    behaviour 61a says. [GEN, SPEC-0347 behaviour 6b]
61a. **Its size and its readers (v9.9).** The host changes the size of a running confined terminal
    from outside, within the limits of behaviour 61: it finds the agent's own pseudo-terminal as
    the controlling terminal of the nearest process `script` started (never the terminal the host
    itself runs in, never one outside the agent's process tree) and sets the size on it with the
    system's `stty` (`/bin/stty`), so the kernel tells the program (`SIGWINCH`). Nothing is written
    to the terminal, and no tool call changes the size. In the window the terminal takes the width
    of its view in the agent's session and keeps its rows; the size is set at most once per poll
    and only once the terminal showed something, and a failed attempt is not repeated. Its
    emulated screen is a terminal tab `Agent <id> (confined)` of the workspace (SPEC-0313
    behaviour 9): MCP `terminal_read` lists and reads it as any tab, with the `terminal-read`
    right, secrets masked and every read logged; it is not shared with the chat unless the person
    shares it. Typing into it stays the person's (option B): no tool writes to it, and Start in
    terminal and Continue are unchanged. [GEN, SPEC-0313 behaviour 9, CLAUDE.md rule 12]
61b. **Its rows (v10.1).** In the window the confined terminal's rows follow the height of the
    visible part of the agent's transcript as its columns follow the view's width (behaviour
    61a): set by the host from outside in the same way, at most once per poll, within the 5 to
    200 rows of behaviour 61; before the panel is laid out the rows stay as they are. No tool
    call changes the size. [GEN]

### A budget across agents (v9.6)
62. **The `[budget]` table.** `agent-host.toml` may cap the use of several agents together:
    `total_micros` the use all agents of this host report, and `per_conductor_micros` the use of
    the agents one MCP caller started (SPEC-0349 behaviour 3); each 1 to 10^12 millionths of a
    US dollar, absent: no cap; unknown keys are problems of the file. Only the person sets them:
    the file lies outside the workspace (behaviour 11) and no tool writes it, so an agent can
    neither raise nor lift its own budget. The host takes the table each time the file is read
    (every start, in the window and over MCP); a file with a problem leaves the table it had, so
    breaking the file never lifts a budget. [GEN, ADR-0023 rule 10, CLAUDE.md rule 12]
63. **The host keeps the sums.** After each turn of any agent the host adds the `cost_micros` in
    `USD` of its report (behaviour 52) to the total and, for an agent an MCP caller started, to
    that caller's sum, whether or not the agent has a budget of its own. The sums never go down
    while Ferris IDEA runs on the workspace: an ended or stopped agent's use stays counted, and a
    resume adds to the same sums. While a budget across agents is set, a start of an agent whose
    adapter does not report its use (the feature `usage`, behaviour 50) is refused, and an agent
    whose turn ended with unknown use takes no further prompt, as in behaviour 52, since unknown
    use cannot be checked against it. [GEN, ADR-0023 rule 10]
64. **Refusals.** Once the total reaches `total_micros`, every start and every prompt is refused,
    the watchdog's wake included; once a caller's sum reaches `per_conductor_micros`, its starts
    and the prompts of the agents it started are refused. A turn already running is not cut off.
    The reason names the budget and the sum. Every refusal of this section is a line of the agent
    log (`.ferris-idea/agent-log.jsonl`, SPEC-0053 behaviour 11): `time`, `agent` (the hosted id,
    or the configured id of a refused start), `action` `budget`, `refused` (`start` or
    `prompt`), `caller` for a caller's budget, and `reason`; a refused prompt is also an output
    entry of the agent. [GEN, ADR-0014 rule 7]
65. **MCP.** `agent_host_adapters` adds `budget`: `total_micros`, `per_conductor_micros` (absent
    when not set), `spent_micros` (the total) and `conductors`, each caller's `spent_micros`.
    Read only. [ADR-0008]
66. **The sums are kept (v9.7).** The host keeps the sums of behaviour 63 in `agent-budget.json`
    beside `agent-host.toml` (the same prefix), never in the workspace: per workspace its total,
    each caller's sum and which caller started which hosted agent (the newest 500), so they go on
    after Ferris IDEA starts again and a resumed agent still counts toward its caller. The file is
    owner-only (0600 on Unix), written by the host alone, whole into a new file that then replaces
    the old one, and read again before each check, so two Ferris IDEA processes on one workspace
    add to the same sums. No tool writes, resets or deletes it. The host makes the file with
    sums of 0 only when it reads `agent-host.toml` without a `[budget]` table, so no cap is in force
    then. While a cap is set, a missing file, one that cannot be read or parsed, and a sum that
    cannot be written all count as the cap reached: every start and prompt is refused with that
    reason and logged as in behaviour 64, and use that cannot be written is a `budget` line with
    `failed` `count`. The host never writes over a broken file. Only the person lifts that state,
    as every cap, in their own file: once `agent-host.toml` is read without a `[budget]` table the
    host makes a missing file again; a broken one the person removes. [GEN, ADR-0023 rule 10,
    CLAUDE.md rule 12]

67. **In the window (v9.8).** Settings › Tools › AI Assistant › Agents shows, below the configured
    agents, the budget across agents as the host keeps it, each time the page opens: `All agents`
    with the total spent and its cap (`$0.0045 of $0.01 spent`, or `$0.0045 spent, no cap`); one
    line per MCP caller that started an agent, named by the caller, with its sum and the cap per
    conductor; `Each conductor` with that cap while no caller started one; and `Last refusal`
    with the time, what was refused, the agent and the reason of the newest `budget` line of the
    agent log. The lines are left out while no budget is set, nothing was spent and nothing
    refused. Caller names and reasons are masked as agent text. Nothing there changes
    `agent-host.toml` or the sums; the person changes the caps with Edit Agent Configuration.
    [ADR-0023 rule 9, CLAUDE.md rule 12]
68. **One change at a time (v10).** Each change of the kept sums (read, add, write) holds an
    advisory lock on `agent-budget.json.lock` beside it, an owner-only file (0600 on Unix) that
    stays in place; the system frees the lock when its process ends, so a crashed process never
    blocks the others. A process waits at most 2 seconds for it. The lock belongs to the open
    file, so threads of one process take turns by it as processes do, and no other lock comes
    before it (v10.3): a change never waits for a change of another sums file, and its whole wait
    is the one for this lock. Use or a caller's start that
    cannot be written (no lock in time, a missing or broken file, a failed write) is never
    dropped: the host keeps it and adds it with the next change that succeeds; while it keeps
    any, it counts as the cap reached, so every start and prompt is refused and logged as in
    behaviour 64, and each failed change is a `budget` line with `failed` `count`. [GEN, ADR-0023
    rule 10, CLAUDE.md rule 12]
68a. **A fair wait (v10.2).** The wait for the lock blocks in the system instead of trying again
    at intervals: the waiting process is woken as soon as the lock is free, so a process that
    changes the sums back to back cannot keep another out past the wait. Past 2 seconds the
    change is refused and kept as in behaviour 68; a lock that comes free after that is let go at
    once. v10 tried again every 10 ms, which let a busy process keep the other out for the whole
    wait, so the other's use counted as the cap. [GEN, CLAUDE.md rule 12]

    **(v10.4)** Who waits is next in line. The system wakes a waiting process but does not hand it
    the lock, so a process that asked again at once still took it first, up to 50 times during one
    wait. A change therefore first takes the lock of a second owner-only file beside the sums
    (`agent-budget.json.next`), keeps it while it waits for the lock of behaviour 68 and lets it go
    once it has that one; a process that asks again stands behind it. The 2 seconds cover both. The
    sums are still guarded by the lock of behaviour 68 alone, so a version before v10.4 running
    beside this one cannot lose a change, it only does not queue. [GEN]

    **(v10.5)** Both locks are let go explicitly, not only by closing their files. Such a lock belongs
    to the open file, and a program that another thread is starting at that moment has a copy of it
    until it runs, so a closed file stayed locked for up to 10 ms. No change was lost and no order
    of two waiting changes was turned round, but every other one waited that much longer, and the
    second lock was held although nobody stood in line. The same holds for the other lists changed
    under such a pair of locks (SPEC-0321 behaviour 19, SPEC-0278). [GEN]
69. **A price that was not reported (v10.7).** Unknown is never 0: the Claude Agent leaves out
    `cost_micros` and `currency` of an entry for which Claude Code gave no price, and the history
    keeps such a turn without a price (SPEC-0344 behaviour 29). A turn that reported its use, but
    not all of it with a price in USD, is counted beside the sums, which do not contain it. When it
    ends while `total_micros` or `per_conductor_micros` is set, what was spent is no longer known,
    so the caps it counts toward count as reached: under `total_micros` every start and every
    prompt, under `per_conductor_micros` those of its caller's agents. The refusal names the number
    of such turns and is logged as in behaviour 64. Only the person lifts it, as in behaviour 66:
    once `agent-host.toml` is read without such a cap, these turns hold none any more; their
    count stays. `agent_host_adapters` adds `unpriced_turns` and, while they hold a cap,
    `unjudged_turns` to `budget`; Settings says beside the total how many turns had no price and
    that the budget counts as used up. A turn that reports no use at all stays with behaviour 63.
    [GEN, CLAUDE.md rule 12]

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
  (behaviour 43). v5.9: a name the host sets itself is a problem of the file; a start without the
  values, and a resume, is refused by the host and nothing starts
  (`agent_host::tests::an_agent_with_vault_values_starts_only_with_them`,
  `it::agent_host::a_hosted_agent_gets_vault_values_only_after_the_window_allows_them`).

- **AK-15** v5.1: `listen_loopback` is false unless written; `"yes"`, `1`, `"true"` and a list are
  problems of the file; the plan and the dry run's policy carry it; the start's output entry says
  `network: none; listens on loopback` on macOS and (v5.2) on Linux, where a start refused for a
  missing namespaces layer names the key
  (`agent_host::tests::listen_loopback_is_the_persons_opt_in_and_reported`) (behaviours 41, 42).

- **AK-16** v5.3: an address is taken only as `https://` with a domain name, or `http://` to
  loopback with a port for an agent with `listen_loopback`; `file:`, `javascript:`, custom schemes,
  a user part, a space, a backslash, non-ASCII, `https://localhost`, an IP literal, port 0 and an
  address over 4 096 bytes are refused; at most 5 a minute; the stand-in hands exactly one
  argument over and refuses flags and several arguments; a link or an oversized request is refused
  and removed (`agent_open_url::tests`). Given a fake agent whose sign-in runs `open` from its
  `PATH` inside the sandbox, the host keeps its `https://` address as `open_request`, refuses its
  `file:` address, drops the address when the session opens and refuses a request outside a
  sign-in (`agent_host::tests::a_sign_in_page_the_agent_opens_is_shown_for_the_person`)
  (behaviour 44).

- **AK-17** v5.4: `keychain` is false unless written; `"yes"`, `1`, `"true"` and a list are
  problems of the file; the plan and the dry run's policy carry it; on macOS the agent starts, its
  summary carries the key and the start entry says `network: none; may read your login
  keychain`; elsewhere the start is refused naming the key
  (`agent_host::tests::keychain_is_the_persons_opt_in_and_warned`); the window warns in the
  sign-in card and the status line (`ai_window::keychain_is_warned_in_the_card_and_the_status_line`)
  (behaviours 41, 42).

- **AK-18** v5.7: given a project with a rule, a skill, a section with a token and a hook, when
  the fake agent is started over MCP and prompted twice, then the first prompt carries the rule
  and the skill and no token, the second carries neither, no hook ran, the dry run, the start and
  `agent_host_list` answer `shared_config` without its text and the output names what was passed;
  with the agent in `no_shared_config` nothing is passed and the output says why
  (`agent_host::a_hosted_agent_gets_the_shared_rules_and_skills_once`); an id in
  `no_shared_config` that is no agent is a problem of the file
  (`agent_host::tests::config_bounds_and_credentials_are_refused`) (behaviours 16, 45).

- **AK-19** v5.8: given the fake agent with `loadSession` that crashed, when it is resumed, then
  the host sends `session/load` with the saved session id, replaces the ended agent of the same
  id, shows the replayed history, opens the session as `waiting_for_input` without sending a
  prompt and counts no progress for the handshake and the history; the agent of `loadSession`
  false fails the resume with its reason; an agent of that id that still runs refuses it
  (`agent_host::beat::tests`) (behaviour 46).

- **AK-20** v6: given a workspace that is a Git repository, when the fake agent is started, then
  it works in `.ferris-idea/worktrees/fake-1` on `agent/fake-1`, its session's `cwd` and its
  working folder are that folder, its sandbox writes it and not the workspace and reads the Git
  folder, a second agent gets another worktree, a resume goes back to the same worktree and one
  whose worktree is gone is refused; with `worktree = false` it works in the workspace; outside a
  repository it works in the workspace and says why
  (`agent_host::worktree_tests::an_agent_works_in_its_own_worktree_and_resumes_there`); on macOS
  in the Seatbelt sandbox it writes its worktree, reads Git's branch and status, and cannot write
  the main working tree, a hook or `refs/heads/main`, nor commit; `main` is unchanged
  (`agent_host::worktree_tests::an_agent_in_its_worktree_cannot_touch_the_repository`); a `.git`
  file the agent rewrote to a Git folder with a file system monitor runs nothing when the
  worktrees are listed or removed (`agent_worktree::tests::a_rewritten_git_file_in_the_worktree_runs_nothing`);
  names and `worktree = false` in the file (`agent_host::worktree_tests::worktree_names_follow_the_hosted_id`)
  (behaviour 47).

- **AK-21** v7: given a repository and an agent worktree with the agent's own Git folder, when
  Git commits there with the agent's environment while the repository's Git folder is read
  only, then the commit is made, its objects are in the agent's object folder and not in the
  repository, and no hook of the repository runs; after taking, `agent/<name>` points at it,
  the repository holds its objects, the listing counts no changed file and the branch is one
  commit ahead; taking again takes nothing
  (`agent_worktree::own_git::tests::a_commit_in_the_agents_own_git_folder_is_taken_after_checking`);
  a loose object whose content does not match its name and one that is not an object refuse
  the move and the branch stays; a symbolic `HEAD` takes nothing
  (`agent_worktree::own_git::tests::a_corrupt_object_is_refused_and_the_branch_stays`);
  removing takes the commits and puts Git's `.git` file back
  (`agent_worktree::own_git::tests::removing_takes_the_commits_and_restores_the_git_file`); on
  macOS in the Seatbelt sandbox the agent commits in its worktree, cannot write the main working
  tree, a hook, the configuration, the repository's objects, `refs/heads/main`, its own
  `refs/heads/agent/<name>` or another ref below `refs/heads/agent/`, and after the turn its
  commit is on `agent/<name>` and `main` is unchanged
  (`agent_host::worktree_tests::an_agent_in_its_worktree_cannot_touch_the_repository`)
  (behaviour 48).

- **AK-22** v8: given programs named `gemini`, `agy`, `claude-agent-acp`, `codex-acp`,
  `ferris-idea claude-acp` for `claude-plan`, and another, then the records are `gemini`,
  `antigravity`, `claude-code`, `codex`, `claude-agent` and `generic` with their connections,
  only `claude-agent` declares `usage`; `declares` for a known program, a feature other than
  `usage` in it, denying `cancel`, an unknown tool kind, a budget without `usage` and
  `ide_tools` for an agent that denies them are problems of the file
  (`agent_host::adapter::tests`); a hosted agent that denies `modes` and `load_session` has its
  mode switch refused and is not resumable
  (`agent_host::adapter::tests::denied_features_are_refused_by_the_host`) (behaviours 49, 50).
- **AK-23** v8: given the fake agent allowed only `read` tool calls, when it reports an `edit`
  tool call and asks for it, then the turn is cancelled, the request is answered with
  `reject_once` by the host, nothing is pending and the entry `refused` names the kind
  (`agent_host::adapter::tests::a_tool_call_of_another_kind_is_refused_and_ends_the_turn`);
  given a budget of 5000 and turns reporting 4500 each, the second prompt is sent and the third
  refused, and a report in another currency refuses the next prompt
  (`agent_host::adapter::tests::a_budget_refuses_prompts_once_reached_or_unknown`); MCP
  `agent_host_adapters` lists records, limits and the spent use
  (`crates/mcp/tests/it/agent_adapters.rs`) (behaviours 51–53).
- **AK-24** v8.1: given the fake agent with `loadSession`, a budget of 5000, the tool kinds `read`
  and `edit` and `ide_tools` denied, that spent 4500 and was stopped, when it is resumed from a
  file with a budget of 100000 and every tool kind, then it keeps the budget 5000, the kinds
  `edit, read`, no `ide_tools` and the spent 4500, and after one more turn of 4500 its next prompt
  is refused; resumed again it is still refused; resumed by another host it is refused as unknown
  (`agent_host::adapter::tests::a_resume_keeps_the_limits_and_the_use_before_it`,
  `agent_host::adapter::tests::meet_keeps_the_narrower_limits`) (behaviour 54).
- **AK-25** v9: given `[agent.adapter.headless]` with `hosts`, then a wildcard, a port, an address or a
  URL in `hosts`, `worktree = false`, `env_from_vault`, `ide_tools` naming it,
  `[agent.sandbox] hosts` and `adapter.tool_kinds` are problems of the file when it is read, and
  without `hosts` its plan has no hosts
  (`agent_host::headless::tests::the_file_checks_a_headless_agent`); a headless agent is not
  started without its prompt, is `done` after its prompt with its output as messages and takes no
  further prompt (`agent_host::headless::tests::a_headless_cli_runs_its_one_prompt`); on macOS,
  with `hosts = ["listed.example"]`, a `CONNECT` to another host and to `listed.example:80` is
  refused (`403`), plain HTTP to `listed.example` is refused (`405`), and each decision is a
  `network` line of the agent log and an output entry; with the setting off the agent has no
  proxy and reaches nothing
  (`agent_host::headless::tests::a_headless_cli_reaches_only_listed_hosts_over_https_and_logs_it`,
  `agent_host::headless::tests::connection_lines_name_every_decision`) (behaviours 55–57).
- **AK-26** v9.2: given a headless agent, `agent_host_start` as a dry run shows the connection
  `headless_cli` and its hosts without a prompt; started without `prompt`, with an empty one or
  with a control character it is refused and nothing runs; a `prompt` for an ACP agent is
  refused; with its prompt it runs, the caller is its conductor and it ends `done` with its
  output as messages (`it::agent_adapters::agent_host_start_runs_a_headless_cli_with_its_prompt`)
  (behaviour 58).
- **AK-27** v9.3: given an ACP agent that denies `modes`, restricts tool kinds and has a budget,
  and a headless CLI with one listed host, Settings › AI › Agents names each by its record and
  limits (`agents_view::agents_text::tests::records_and_limits_are_words`); in the window, the
  headless CLI's + row opens Run once, whose Run is reserved for the person and disabled with an
  empty field; with "hello there" typed, Run starts it, closes the dialog and shows its session
  with its output `prompt: hello there` and the state Done (`it::agents_window::a_headless_cli_runs_once_from_plus_with_its_prompt`)
  (behaviour 59).
- **AK-28** v9.4: given `[agent.adapter.terminal]`, then `worktree = false`, `ide_tools` naming it,
  `env_from_vault`, `[agent.sandbox] hosts`, `adapter.tool_kinds`, `[agent.adapter.headless]`
  beside it and a wildcard in `hosts` are problems of the file, its record is `confined_terminal`,
  the ACP and headless starts refuse it and a size outside the limits is refused
  (`agent_host::terminal::tests::the_file_checks_a_terminal_agent`); the command sets the size
  before it runs the program and keeps every argument as it is
  (`agent_host::terminal::tests::the_command_sets_the_size_first`); on macOS, a shell started as
  a terminal agent with `hosts = ["listed.example"]` and 120 × 40 runs on a new `/dev/ttys…` of
  its own with that size, gets the proxy, a `CONNECT` to another host is refused (`403`) and
  logged as a `network` entry, its typed input reaches it, and `exit` ends it `done`
  (`agent_host::terminal::tests::a_terminal_agent_runs_in_a_new_terminal_inside_the_sandbox`)
  (behaviours 60–61).
- **AK-29** v9.6: given `[budget]` with `total_micros` and `per_conductor_micros`, then a turn's
  reported USD use adds to the total and to its caller's sum, also for an agent without a budget
  of its own and after it ended; a caller at its cap is refused a start and its agents' prompts
  while another caller's agent still takes one; at the total cap every start and prompt is
  refused; an agent without `usage` is refused at the start and a turn with unknown use blocks the
  agent; each refusal is a `budget` line of the agent log with `refused`, `caller` and `reason`; a
  file with a problem keeps the budget, and bounds and unknown keys are problems
  (`agent_host::budget::tests`) (behaviours 62–64).
- **AK-30** v9.6: `agent_host_adapters` names the budget, the total and each caller's sum
  (`it::agent_adapters::agent_host_adapters_names_the_budget_across_agents`) (behaviour 65).
- **AK-31** v9.7: given the sums of a host in `agent-budget.json`, then a new host of the workspace
  goes on from them and a resumed agent's use counts toward its caller; the file is 0600 and lies
  in the settings folder; with a cap set, a missing and a broken file refuse every start and prompt
  and log it, a broken file is not written over, and the file is made again only after the
  person's file was read without `[budget]` (`agent_host::budget::tests::the_sums_are_kept_and_a_lost_file_is_the_cap`)
  (behaviour 66).
- **AK-32** v9.8: given `[budget]` with both caps and an agent an MCP caller started that reported
  4500 millionths and was then refused a prompt, Settings › AI › Agents shows `All agents`
  `$0.0045 of $0.01 spent`, the caller `$0.0045 of $0.004 spent` and the refusal with the agent
  and reason, and the file is unchanged
  (`it::agents_window::settings_agents_section_shows_the_budget_across_agents`); the newest
  `budget` line of the agent log is read, other and broken lines passed over
  (`agent_host::budget_refusal::tests::the_latest_budget_line_is_read`) (behaviour 67).
- **AK-33** v9.9: given a terminal agent started from + in the window, then its terminal takes the
  width of the view (fewer than the 120 columns of the start, its 40 rows kept) and the program,
  trapping `WINCH`, reports the new size; `terminal_read`'s registry lists `Agent <id> (confined)`,
  neither private nor shared, and reads its screen
  (`it::confined_terminal_window::the_confined_terminal_fits_its_view_and_is_read_as_a_tab`, macOS);
  the terminal is found below `script`, never the host's own
  (`agent_host::terminal_size::tests::the_terminal_is_that_of_the_processes_script_started`)
  (behaviour 61a).
- **AK-34** v10: given two hosts of one workspace adding use at once from many threads, then the
  kept total is the sum of all; while another holder keeps the lock, a change waits and then is
  kept, the next start is refused and logged with `failed` `count`, and once the lock is free the
  kept use is added and starts are allowed again; the lock file is 0600
  (`agent_host::budget::tests::changes_of_the_sums_take_turns_and_none_is_lost`); two processes
  of the test binary adding at the same moment keep the exact total
  (`agent_host::budget::tests::two_processes_add_at_once_and_none_is_lost`) (behaviour 68); v10.2:
  while a second process changes the sums back to back, it changes them at most 100 times while
  one of 30 changes of this process waits, counted, not timed
  (`agent_host::budget::tests::a_writer_changing_back_to_back_keeps_no_one_out`; with the v10
  polling up to 277 times) (behaviour 68a); v10.4: who waits while another holds the lock has it
  before that one, which asks again at once, 50 times out of 50
  (`agent_host::budget::tests::who_waits_goes_before_who_just_changed`) (behaviour 68a); v10.5: a
  copy of the open files keeps neither lock once it is let go
  (`file_lock::tests::a_copy_of_the_files_keeps_no_lock`) (behaviour 68a); v10.3: while one thread is in the middle of a change
  of one sums file, a change of another sums file in the same process goes through at once and
  one of the same file waits for its lock alone
  (`agent_host::budget::tests::a_change_waits_for_its_own_files_lock_alone`) (behaviour 68).
- **AK-35** v10.1: given the same terminal agent, then its rows fit the panel (5 to 200) and the
  program reports them; with a lower window the rows go down, the columns stay, and the program
  reports the new size
  (`it::confined_terminal_window::the_confined_terminal_fits_its_view_and_is_read_as_a_tab`, macOS)
  (behaviour 61b).
- **AK-36** v10.7: given a turn that reports tokens and no price, then its entry has no
  `cost_micros` and a reported 0 stays 0; the budget counts the turn as one without a price; under
  a cap that covers it starts and prompts are refused with that reason, also after a restart, and
  after the file was read without a budget they are allowed again; the settings line says both
  (behaviour 69).

## Out of scope
- The window's view: agents with their state in the sidebar, the task board and the status bar,
  and the approval dialog (ADR-0023 rule 9); the notices already reach the notifications.
- Terminal agents with state detection from hooks or screen manifests (ADR-0023 rule 11, M11.3).
- Slash commands; v3 adds `authenticate`, modes and models; v5.8 adds `session/load` for the
  watchdog (behaviour 46), not yet as the person's own choice in the Agents tab.
- Conducting other agents with grants and budgets (M19.6), models and costs per agent (M19.7).

## Open points (integration)
1. **Sandbox (SPEC-0347, M19.9).** Closed in v4 (behaviours 38–42). v10.8: Linux agents
   that need the network start (SPEC-0347 v3.14), and the Linux packages ship the launcher and its
   AppArmor profile (SPEC-0354 v4). Still open: a policy proposed per detected agent (its own settings
   folder and provider hosts), the launcher in the Flatpak and in the container image of `ferris-idea mcp`, and the grant file for the IDE's MCP server inside the sandbox, which cannot
   read the user's settings folder.
2. **Shared agent configuration (SPEC-0346, M19.8).** Closed in v5.7: the project's rules and
   skills go with the first prompt, unless switched off per agent or the workspace is not trusted
   (behaviour 45); hooks are never run (behaviour 16). Still open: scheduled runs, and Claude
   Agent (SPEC-0368).
3. **Credentials (M19.15).** Closed in v5 for starts over MCP (behaviour 43); the window's Agents
   tab does not ask for vault uses yet and refuses such an agent. Otherwise an agent keeps its key
   in its own program's store, inside the sandbox only when the person lists that store under
   `[agent.sandbox]`.
4. **Ferris IDEA's tools for hosted agents.** v3 passes Ferris IDEA's own MCP server to agents
   the person lists (behaviour 35), with the rights the person granted agents in the workspace;
   rights of their own per agent stay for M19.1 and M19.6.
5. **Watchdog (SPEC-0341, M19.12).** Closed in v5.6: the beat runs the watchdog's round over every
   agent of this host, scheduled runs included; it observes the state, the progress counter, the
   process (an agent that died by itself counts as gone) and 0 cents spent for an agent without
   hosts; it wakes through `cancel` and `prompt` with the person's wake text only, never
   answers a permission request or a question, and stops an escalated agent through `stop` when
   the person configured it (SPEC-0341 v3 behaviours 19–23). v5.8: a dead agent that advertised
   `loadSession` is resumed through `session/load` from its saved session, also after a restart,
   within the watchdog's limits (behaviour 46, SPEC-0341 v4 behaviours 24–28).
6. **Scheduler (SPEC-0342, M19.13).** Closed in v5.5: a scheduled run starts the agent its task
   names (or the first) through this host with the plan of a manual start, without Ferris IDEA's
   tools or vault values, prompts it with the task's text, never answers its permission requests
   (the run is shown as needing the person), records how the turn ended, and stops the agent;
   `schedule_list` answers this host as its `host` (SPEC-0342 v3 behaviours 21–26).

7. **Sign-in pages on Linux (v5.3).** A sign-in whose page returns to the agent's own loopback
   listener cannot finish from the person's browser on Linux, where that listener is inside the
   sandbox's network namespace (behaviour 44, SPEC-0347 behaviour 9a L2). The macOS login
   keychain is reachable by opt-in since v5.4 (behaviour 42); the Linux Secret Service is not
   (SPEC-0347 Q4).

8. **Commits from inside the sandbox (v6).** Closed in v7 with the owner's answer "c"
   (behaviour 48). Still open: objects the agent's Git keeps in packs (`git fetch` inside the
   sandbox, or a `git gc` it runs itself) are not taken, so a commit that needs them is refused;
   pushing the agent's branch stays the merge queue's (SPEC-0340 plan item 4). The text of v6: An agent in its worktree cannot stage or commit:
   both write Git objects into the repository's shared `objects` folder, and a commit moves
   `refs/heads/agent/<name>` and its log in the common Git folder. The narrowest write set that
   lets `git commit` work in a linked worktree is the worktree's own Git folder
   (`.git/worktrees/<name>/`), the files `refs/heads/agent/<name>` and its `.lock` and
   `logs/refs/heads/agent/<name>`, and the whole `.git/objects` folder. Refs, hooks and the
   configuration stay closed with it, but write access to `objects` (on macOS and on Linux
   alike) lets an agent delete or replace any object file of the repository, and Git does not
   check an object's hash when it reads one for a checkout, so an agent could change what the
   main branch's commits contain or destroy its history without touching a ref. That is weaker
   than v6, so it is not done; it waits for the owner's decision between: (a) that write set as
   it stands; (b) leaving commits to the person or to Ferris IDEA outside the sandbox (as v6
   does); (c) a private object folder per agent (`GIT_OBJECT_DIRECTORY` with the repository's
   objects as alternate) whose new objects Ferris IDEA copies into the repository after each
   turn, hash-checked by `git unpack-objects`, together with the ref files above; the branch
   points at objects the repository lacks until the copy.

9. **Adapters (v8).** Closed for headless CLIs in v9 (behaviours 55–57, the project owner's decision of
   2026-12-14). Terminal agents are run in a terminal tab, not by this host: Claude Code started
   by the person stays as it is, any other falls under the rule of behaviours 55–57 and is not
   offered before a confined terminal exists (the project owner's decision of 2026-12-15, SPEC-0357
   behaviour 35). A headless CLI starts through MCP `agent_host_start` since v9.2 (behaviour 58).
   The window shows records and limits and starts a headless CLI since v9.3 (behaviour 59).
   The confined terminal exists in the host since v9.4 (behaviours 60–61); since v9.5 the person
   starts it from + and its session shows it read-only (SPEC-0357 v5.9 behaviour 35); since
   v9.9 it takes the width of its view and `terminal_read` reads it as a tab (behaviour 61a).
   Since v10.1 its rows follow the panel's height (behaviour 61b). Still open: typing into it
   from the window. A budget across
   agents exists since v9.6 (behaviours 62–65), its sums are kept since v9.7 (behaviour 66); the
   window shows them since v9.8 (behaviour 67); since v10 each change holds a lock (behaviour 68);
   v8.1 keeps a budget across a resume within one host (behaviour 54), and the use spent before
   Ferris IDEA started again is not saved, so such a resume is refused instead; tool kinds for
   Ferris IDEA's own MCP tools, which the rights of SPEC-0053 and the profiles of SPEC-0360
   decide.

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
