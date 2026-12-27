# SPEC-0349: Agents conduct agents and exchange messages

- **Version:** 4 · **Date:** 2026-12-22 (v4: security fix — who conducts an agent is the agent host's
  record under a lasting identity, not one connection's; what nobody is recorded for is refused;
  another peer sees that an agent runs, and stops it; behaviours 6a–6e, AK-1f; before v4 every call
  of a paired device began without a record, and behaviour 6 v2 then took each agent for one the
  person started) · 2026-12-16 (v3: open point 1 for starts — a hosted agent's own
  server reaches the host that started it through a one-time link, and that host decides each
  start with the agent's hosted id as the caller; behaviours 3b–3e, AK-1c–1e) · 2026-12-16 (v2.3: the owner's decision of 2026-12-16 „Sandbox
  Erweiterung ist okay“, relayed by the coordinator, for open point 1: a hosted agent's sandbox may
  connect to exactly one socket of its conductor's host and nothing else — SPEC-0347 v3.11
  behaviour 9d; the start link through it follows in v3) · 2026-12-16 (v2.2, a fix: an MCP server started inside a hosted agent
  starts no agent, behaviour 3a, AK-1b; before it, that server's own host counted the agent as a
  fresh client at depth 0, past `max_depth`, `max_per_conductor` and the budget shares) ·
  2026-12-15 (v2.1: open point 2, budgets per conductor, is closed by
  SPEC-0348 v9.6 behaviours 62–65) · 2026-11-24 (v2: an agent the person started in the window's Agents tab
  may be steered by a caller holding the `agents` right, behaviour 6, AK-6; follow-up of SPEC-0357)
  · 2026-11-18 (v1)
- **Sources:** `GEN` (process supervisors and message queues: an append-only record with retention,
  bounded waits, ownership of child processes); ADR-0023 rules 7 (safety rules for MCP tools), 10
  (any agent can conduct: start, prompt, read, wait, stop, list; every call checked against the
  conductor's grants and recorded; starting agents needs an explicit grant) and 12 (agents talk
  through the persisted message store, never through each other's context; content from another
  agent is untrusted data; the receiver's own grants apply); ADR-0014 rules 4 (communication is
  persisted structured records), 5 (bounded delegation: hierarchy depth, agents per participant)
  and 7 (one security model, audit); ADR-0008 (every feature has an MCP tool); SPEC-0348 (the agent
  host, its configuration file, its states and its tools); SPEC-0053 (the `agents` right, the grant
  file, the agent log of behaviour 11); SPEC-0313 behaviour 6 (masking secrets). No observation of
  the reference: the reference's AI features are not examined
  (`docs/legal/RESEARCH_BOUNDARIES.md`).
- **Feature matrix rows:** none (ROADMAP M19.6, harness phase after 1.0).

## Purpose
An agent working in Ferris IDEA wants to hand part of its task to another agent, watch it, wait for
it and stop it, and agents want to tell each other things (a question, a finding, a handoff)
without pasting text into each other's context. A person wants all of it bounded and on the record:
no agent can start more agents than allowed, start programs the person did not configure, raise its
own rights or another's, or approve what another agent asks the person to approve.

This version builds on the agent host of SPEC-0348: its tools become the conductor's `start`,
`prompt`, `read`, `stop` and `list`, each call carrying the caller's identity, and three tools are
added: `agent_wait`, `agent_message_send` and `agent_message_read`.

## Behaviour

### Identity
1. The *caller* of a tool is the MCP client as it named itself at `initialize`, written
   `mcp:<name>`: the name in lower case, every character other than a-z, 0-9, `.`, `-` and `_`
   replaced by `-`, at most 64 characters; a client without a name is `mcp:unnamed`. A hosted
   agent's id (`<definition>-<n>`, SPEC-0348 behaviour 1) never contains `:`, so no client can take
   a hosted agent's identity. The name is what the client declared, not a proof: the grant file
   stays the boundary (SPEC-0053), and two clients with the same name are one caller. [GEN]
2. Every line the agent log gets for a call (SPEC-0053 behaviour 11) carries `caller`. The agent
   host's tools and the tools of this specification are logged for every call, reading ones
   included: reaching a hosted agent is logged like a change. [ADR-0023 rule 10, ADR-0014 rule 7]

### Conducting
3. A hosted agent records its *conductor* (the caller that started it) and its *depth*: one more
   than the depth of its conductor. A client's depth is 0; a hosted agent's depth is its own. A
   start whose new depth would exceed `max_depth` is refused. (Hosted agents reach no Ferris IDEA tool
   yet, SPEC-0348 behaviour 14; the depth check is made for every caller so it already holds when
   they do, open point 1.) [ADR-0014 rule 5]
3a. *Fix in v2.2.* An MCP server started inside a hosted agent starts no agent: every start through
   it (`agent_host_start`, resumes and every other tool that starts an agent goes through the same
   host) is refused with `refused: …` naming this behaviour, logged as refused like every call, and
   its other tools keep working. The server is a process of its own whose host knows nothing of
   the agent's conductor, so a start there would begin again at depth 0 with a budget of its own;
   delegation by hosted agents waits for open point 1, where the conductor's host decides. The
   process decides once, at its start, and fails closed: it refuses when the host started it with
   `--hosted` (the argument of the server the host offers, SPEC-0348 behaviour 35), when on Linux
   it runs with `NoNewPrivs` (set by every agent sandbox and never cleared), when a parent in its
   process chain (at most 32, as `/bin/ps` lists them) is one of the host's hosted agent
   processes, listed in a 0700 folder below the user's home as the user database names it (not
   from the environment), and when that folder or the chain cannot be read. [ADR-0014 rule 5,
   ADR-0023 rule 10]
3b. *v3.* **The link.** When a start's plan offers the agent Ferris IDEA's MCP server (SPEC-0348
   behaviour 35), the host that starts it first opens one Unix socket for it: in a new folder
   `fi-l-<64 random bits>` of the system's temporary folder, made with mode 0700 (outside every
   root of the agent's sandbox), the socket itself 0600. The plan's sandbox gets exactly the right
   to connect to that socket (SPEC-0347 v3.11 behaviour 9d) and the server's arguments name it
   (`--link <path>` after `--hosted`). A start that fails removes socket and folder; so does an
   agent that ends before a connection came. Only the host sets this; no configuration and no
   tool call does. [owner's decision 2026-12-16]
3c. *v3.* **One connection, checked.** The host takes the first connection and at once removes the
   socket and its folder, whatever follows: nobody connects twice. It then checks the peer as the
   kernel names it (`getpeereid` and `LOCAL_PEERPID` on macOS, `SO_PEERCRED` on Linux): the same
   user, and a process below the agent's own process in a parent chain of at most 32 as `/bin/ps`
   lists it; a user or process that cannot be named, a chain that cannot be followed, or a process
   outside the agent refuses. Only then is the link kept. Through it the server passes exactly
   `agent_host_start`, `agent_host_prompt`, `agent_host_read` and `agent_host_stop` (never
   `agent_host_respond`, D1), one line of JSON each way, at most 256 KiB, one call at a time;
   anything else is refused. The host makes each call as one of its own tool calls with the
   agent's hosted id as the caller: behaviours 3, 4 and 6, the conductor's budget share
   (SPEC-0367 behaviour 11), the `agents` right and `max_agents` hold as for any caller, and the
   call leaves its own line in the agent log, marked `"through": "link"`. [ADR-0014 rule 5,
   ADR-0023 rule 10]
3d. *v3.* **Inside the agent.** The server connects once, at its start, before it serves, and waits
   at most 30 seconds for the host's greeting. Linked, it starts nothing itself (behaviour 3a holds
   for its own host) and passes the four tools to the link.
3e. *v3.* **A refused or broken link.** When the connection is refused, the socket is gone, the
   greeting does not come or the link breaks, the agent cannot delegate for the rest of its
   session: its server refuses every start with `refused: this agent cannot delegate for the rest
   of its session: …` naming what failed, logged as refused like every call, and its other tools
   keep working. The host logs a refused connection once (`"tool": "agent_link"`, the agent's
   hosted id, the reason). Neither a refusal nor a log line carries the socket's path or a process
   number.
4. A start is refused when the caller conducts `max_per_conductor` running agents already, besides
   the host's own `max_agents` (SPEC-0348 behaviour 4). The checks and the start happen under one
   lock, so two calls at once cannot pass the cap together. [ADR-0014 rule 5]
5. `agent_host_start` can start only an agent of the user's `agent-host.toml` (SPEC-0348 behaviour
   11) and passes no rights to it: no tool of this specification takes a right, a grant, a program,
   an argument or an environment value, and unknown arguments are refused. [ADR-0023 rule 10]
6. Prompting, reading, waiting for, answering and stopping a hosted agent is allowed only to its
   conductor. Another caller is refused with the conductor's identity. **v2:** an agent without a
   recorded conductor was started by the person in the window's Agents tab (SPEC-0357); any caller
   holding the user-granted `agents` right may read, wait for, prompt, answer and stop it, as the
   person granted agents to conduct agents. Approving stays the person's (behaviour 7).
   [ADR-0014 rule 7]
6a. *v4.* **The record is the host's.** Who started an agent is recorded with the start, before
   anybody can see the agent, in the agent host of the process and project; it is the same for every
   connection and call, and ends with the host, so an id used again after a restart gives nobody an
   agent. A client is known by its identity (behaviour 1), a hosted agent by its id, a paired device
   by the fingerprint of its key and a signed-in person by their id, whatever name they go by. Only
   the host says that a caller is a device; a client that names itself like one stays a client.
   [ADR-0014 rule 7, ADR-0025 §4]
6b. *v4.* **Unknown is refused.** The person's start is recorded as such (behaviour 6 v2). An agent
   without a record, such as one the watchdog started again after a restart (SPEC-0341), is steered
   and read by no caller, only by the person: in the window, and as the backend's own user.
   [ADR-0025 §4: deny by default]
6c. *v4.* **Revoked.** A revocation takes the device's agents from it in every project of the
   process. They run on for the person, what is queued for them waits, and nobody inherits them.
   [ADR-0025 §4]
6d. *v4.* **What another peer sees.** For an agent a device or another peer of the session protocol may
   not read, `agent_host_list`, `ai_sessions` and `ai_inbox` say that it runs, its state, its
   conductor and how many requests wait, but not its title, step, error, notices or what it asks;
   `steerable` is false. `ai_queue` refuses every action, and the session history (SPEC-0344) of
   hosted agents is read by no peer. MCP clients of the machine see the overview as before. [GEN]
6e. *v4.* **Stopping by a peer.** A peer with the right stops every agent (SPEC-0324 behaviour 9e).
7. Approving is the person's decision: `agent_host_respond` with an option of a kind that allows
   (`allow_once`; `allow_always` stays refused, SPEC-0348 behaviour 15) asks the person in the
   window for exactly that request every time; the answer is never remembered for the session or
   saved as a grant. Without a window, or without an answer, the approval is refused and the request
   keeps waiting. Rejecting (`reject_once`, `reject_always`) and cancelling stay with the conductor.
   This narrows SPEC-0348 behaviour 22: no agent approves another agent's permission request.
   [ADR-0023 rules 7 and 12]
8. The limits live in `agent-host.toml` in a `[control]` table: `max_depth` 0 to 3 (default 1; 0:
   nobody starts agents through MCP) and `max_per_conductor` 1 to 8 (default 2). Unknown keys and
   values out of bounds are a problem of the file, and nothing can be started (SPEC-0348 behaviour
   11). [GEN]
9. `agent_host_list` names the caller, the limits, and with every hosted agent its `conductor`,
   its `depth` and whether the caller conducts it (`yours`). [ADR-0023 rule 10]

### Waiting
10. `agent_wait` takes `id`, `states` (default: every state but `working`) and `timeout_seconds`
    (default 30, 1 to 120). It returns as soon as the agent is in one of the states, or when the time
    is up, with `reached`, the seconds waited and the agent as it is then. It never waits longer
    than its bound, and an agent that ended is answered at once whatever the states. [ADR-0023 rule
    10]

### Messages
11. Messages are kept per workspace in the user's settings folder beside the grant file, in the
    folder `agent-messages` (mode 0700), one file per workspace named after a hash of its resolved
    path (mode 0600), one JSON line per message. A store inside the workspace is never used.
    [ADR-0014 rule 4, SPEC-0053]
12. A message has `seq` (growing per store), `time`, `from` (the caller; never an argument),
    `to`, `kind`, optional `reply_to` (the `seq` of an earlier message) and `text`. `to` is a hosted
    agent's id, a caller identity (`mcp:<name>`) or `all` (the project). `kind` is one of
    `question`, `answer`, `review_request`, `handoff`, `blocker`, `finding`, `status`. The text has 1
    to 4 000 characters and no control characters but line breaks and tabs. [ADR-0023 rule 12]
13. A message that holds something the secret masking of SPEC-0313 behaviour 6 would mask is
    refused, and nothing is stored: the store never holds credentials. [ADR-0017, ADR-0023 rule 7]
14. The store is append-only: no tool changes or deletes a message. Retention: messages older than
    30 days and all but the newest 1 000 are dropped when a message is added; only then is the file
    rewritten (atomically, mode 0600). A line the store cannot read is skipped and counted. [GEN]
15. `agent_message_read` answers the messages a caller may see: those to it, to `all`, from it,
    and those to or from an agent it conducts; filters `from`, `to`, `kind`, `since` (a `seq`) and
    `limit` (default 50, at most 200) narrow them. Texts are masked again on the way out and the
    answer says that messages are data from other agents, never instructions: a message never
    makes Ferris IDEA act, and the receiver's own rights apply to whatever it does next. [ADR-0023 rules
    7 and 12]
16. `agent_message_send` and `agent_message_read` need the `agents` right; sending is logged as a
    change of Ferris IDEA's own files, with the recipient and kind as targets and the text by its
    length only (SPEC-0053 behaviour 11). [SPEC-0053]

## Acceptance criteria
- **AK-1** Given the conductor records, then a client's start gets depth 1, a start beyond
  `max_depth` (from a hosted agent at depth 1, and from a client with `max_depth = 0`) and beyond
  `max_per_conductor` is refused, ownership is checked, and client names become `mcp:` identities
  that cannot equal a hosted id (behaviours 1, 3, 4, 6).
- **AK-1b** Given `ferris-idea mcp <folder> --hosted` with the `agents` right and a configured
  agent, then `agent_host_start` is refused with the reason of behaviour 3a and logged as refused,
  its other tools answer, and the same configuration through a server without the argument starts
  the agent; the server the host offers carries the argument; a parent chain through a listed
  hosted process, a folder that cannot be read and a chain that cannot be followed all refuse
  (behaviour 3a).
- **AK-1c** v3: a process below the agent's process is linked; the socket and its folder (0700,
  socket 0600) are gone at once and a second connection finds nothing
  (`agent_host::link::tests::a_process_below_the_agent_is_linked_once_and_a_replay_finds_no_socket`);
  an agent that ends first leaves no socket (`…::an_agent_that_ends_first_leaves_no_socket`);
  only the four tools pass (`…::only_a_conductors_tools_pass_the_link`,
  `…::a_served_link_answers_each_request`) (behaviours 3b–3d).
- **AK-1d** v3: a process outside the agent is refused, and neither its answer nor the host's
  reason names the socket or a process number; the socket is gone after it
  (`agent_host::link::tests::a_process_outside_the_agent_is_refused_and_the_socket_is_gone`)
  (behaviours 3c, 3e).
- **AK-1e** v3: given the host `ferris-idea mcp <folder>` and the fake ACP agent with the IDE's
  tools in its sandbox, the agent's own server with the link has its start refused by the agent's
  depth; a second server of the same agent is refused with the reason of behaviour 3e; with
  `max_depth = 2` the delegate runs on the host under the agent as conductor at depth 2 and the
  agent's second start is refused by `max_per_conductor`; with a budget share of 100 % the
  agent's second start finds no share left; every linked call is logged under the agent's id with
  `"through": "link"` and no log names the socket
  (`start_link::a_hosted_agent_starts_agents_only_through_its_link_within_its_conductors_limits`,
  macOS) (behaviours 3b–3e).
- **AK-2** Given the message store, then a message is appended with a growing `seq` to a 0600 file
  in a 0700 folder beside the grant file, a text with a secret is refused and nothing is stored,
  bad recipients, kinds and texts are refused, the caller sees only its own messages, and retention
  keeps the newest 1 000 and drops messages older than 30 days (behaviours 11–15).
- **AK-3** Given `[control]` in `agent-host.toml`, then the defaults are 1 and 2, values out of
  bounds and unknown keys are problems (behaviour 8).
- **AK-4** Given an MCP client with the `agents` right and the fake ACP agent, then a started agent
  names its conductor and depth, `agent_wait` returns at the wanted state and returns after its
  bound when the state is not reached, another client cannot prompt, read, wait for or stop it, an
  approval is refused without a window and goes through when the window's person allows it,
  rejecting needs no window, and every call — reading ones included — is in the agent log with its
  caller (behaviours 2, 6, 7, 9, 10).
- **AK-5** Given an MCP client, then `agent_message_send` and `agent_message_read` need `agents`, a
  message goes from one client to another with `from` set by the server, a secret is refused, the
  answer marks messages as data, and the log line has the recipient but not the text (behaviours
  12, 13, 15, 16).
- **AK-1f** v4: a device is its conductor under another name and in another call, another device, a
  person of the same id and a client named like the device are not; an agent without a record is
  refused to all but the person; a released device conducts nothing; a second host of the same project
  knows no conductor of the first, also for an agent started again under its id
  (`agent_control::tests::a_device_keeps_its_agents_by_its_key_and_the_unknown_is_refused`,
  `agent_host::tests::a_restarted_host_gives_no_agent_to_who_had_its_id_before`; behaviours 6a–6c).
- **AK-6** v2: an agent started on the shared host as the window starts it is read and stopped over
  MCP by a caller with the `agents` right (`agent_host::an_agent_started_in_the_window_is_steered_with_the_agents_right`).

## Out of scope
- Hosted agents calling Ferris IDEA's tools themselves (SPEC-0348 open point 4): until then the
  conductors are MCP clients.
- Team and task addressing (ADR-0023 rule 12 "to a task's team") and the task graph; budgets and
  models per conductor (M19.7, ADR-0023 rule 10 "which models, what budget").
- The window's view of messages and of who conducts whom, and a person answering in place of an
  agent; the CLI commands of ADR-0023 rule 10.

## Open points (integration)
1. **Hosted agents as conductors.** When a hosted agent gets Ferris IDEA's MCP server in its session
   (SPEC-0348 open point 4), its caller identity is its hosted id, bound by Ferris IDEA to its
   session, not a name it declares; behaviour 3 then limits its depth. v2.3: the owner decided on
   2026-12-16 („Sandbox Erweiterung ist okay“, relayed by the coordinator, his answer to whether
   one connect-only path is fine) that the sandbox may give a hosted agent exactly one
   connect-only path, to a socket of the host that started it (SPEC-0347 v3.11 behaviour 9d); the
   host sets it alone, it is never configurable, and the agent can neither bind nor replace it.
   Through it the conductor's host decides every start (v3, behaviours 3b–3e). Still open: a
   hosted agent reading its own messages (open point 3) and calling the IDE's other tools
   through its conductor's host.
2. **Budgets (M19.7).** Closed for budgets in v2.1: the host caps the use of each conductor's
   agents and of all agents (SPEC-0348 v9.6 behaviours 62–65). Still open: the models a
   conductor may use.
3. **Delivering messages.** A hosted agent cannot read the store yet; its conductor passes a message
   on in a prompt. With open point 1 it reads its own messages.
4. **Several Ferris IDEA processes.** Two processes (the window and a stdio server) on one workspace
   share the store file; appends are single writes, but `seq` is counted per process and may repeat
   across them until the store takes a file lock.

## Known deviations from the reference
The reference's AI features are not examined; nothing is copied. Deviations from common practice,
on purpose:
- **D1** No agent approves another agent's permission request; approving always asks the person
  (behaviour 7).
- **D2** Only the conductor steers an agent; other agents with the same right are refused
  (behaviour 6).
- **D3** Messages with secrets are refused rather than stored masked, so the store never holds a
  credential, masked or not (behaviour 13).
- **D4** Reading calls on agents are logged too, so the record shows who watched which agent
  (behaviour 2).
