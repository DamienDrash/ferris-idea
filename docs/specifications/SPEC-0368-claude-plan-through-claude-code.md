# SPEC-0368: Claude with the person's own plan through their installed Claude Code

- **Version:** 2.1 · **Date:** 2026-12-07 (v2.1: the process sandbox of SPEC-0347 wraps
  Claude Code, S9; open point 8) · 2026-12-04 (v2: OBS-0131, Claude Code 2.1.334 observed in print mode
  with `stream-json` and the Project Owner's own sign-in, closes open point 1 — environment with
  `USER` and without a `CLAUDE_CONFIG_DIR` of Ferris IDEA's own, `init` before every turn, sign-in
  checked through `init.apiKeySource` and the error fields, interrupt without a restart, model and
  mode changed live, the model actually used, the rate-limit event with its utilisation, thinking
  without text, the approval tool's shapes and Claude Code's own auto-allow, `--restricted` and the
  person's own Claude Code configuration under the trust question, hook events, the bridge's
  answer to `server/discover`, fields never read, the ACP adapter's name and bundled copy;
  behaviours 11, 13–15, 18–20, 22–24, 26–30, 33, 35, 37, 38; AK-22–AK-26) · 2026-12-04 (v1:
  the Project Owner's decisions of 2026-12-04 — the Anthropic API key as before, and the
  person's own Claude plan at their own choice, comparable to OpenClaw, Hermes Agent and Zed, with
  the chat and agent surface fully native in Ferris IDEA; no written confirmation from Anthropic
  will be sought; ROADMAP M19.16)
- **Sources:**
  - `DOC` Anthropic's public Claude Code documentation, read 2026-12-04 and restated in own words:
    *Agent SDK overview* (code.claude.com/docs/en/agent-sdk/overview: without prior approval a
    third-party product does not offer claude.ai login or its rate limits of its own; a product may
    call its agent "Claude Agent" or say "Powered by Claude", but must not be named or look like
    Claude Code); *Legal and compliance*, section "Authentication and credential use"
    (code.claude.com/docs/en/legal-and-compliance: subscription OAuth is for ordinary use of Claude
    Code and Anthropic's own applications; third parties do not offer claude.ai login, and do not
    collect, store or intermediate the credentials; a person signing in to the unmodified Claude
    Code program with their own subscription is allowed; a product that works with Claude Code
    leaves the program unmodified, removes no sign-in method and resells nothing); *Authentication*
    (the order in which Claude Code picks its credentials — cloud provider, `ANTHROPIC_AUTH_TOKEN`,
    `ANTHROPIC_API_KEY`, `apiKeyHelper`, `CLAUDE_CODE_OAUTH_TOKEN`, the stored sign-in — so a key in
    the environment displaces the plan; the sign-in lives in the macOS keychain, elsewhere in
    `~/.claude/.credentials.json`); *Headless* (`-p` with `stream-json` input and output; `--bare`
    never reads the sign-in and is announced as the future default of `-p`); Claude support article
    15036540 (use through `claude -p` and the Agent SDK counts against the plan's limits);
    Anthropic's consumer terms, section 3.
  - `GEN` Claude Code 2.1.334's own `claude --help`, `claude auth --help`, `claude auth login
    --help` and `claude auth status --help` on the project's Mac, 2026-12-04: the options named in
    behaviours 12 and 15 (`-p`, `--input-format`, `--output-format`, `--verbose`,
    `--include-partial-messages`, `--session-id`, `--resume`, `--permission-mode` with `manual`,
    `acceptEdits`, `plan`, `auto`, `dontAsk`, `bypassPermissions`, `--permission-prompts host|none`,
    `--permission-prompt-tool`, `--mcp-config`, `--strict-mcp-config`, `--setting-sources`,
    `--tools`, `--model`, `--effort`, `--restricted`, `--bare`); `claude auth status` answers JSON by
    default; the names of its fields (`loggedIn`, `authMethod` with the value `claude.ai` for a
    plan, `apiProvider` with `firstParty`, `subscriptionType`, and account fields such as the email
    address and the organisation). Only the field names and these three values were looked at; no
    credential was read and no program was looked into (`docs/legal/RESEARCH_BOUNDARIES.md`).
  - `GEN` Public documentation of OpenClaw (its `claude-cli` backend runs the installed program in
    print mode and leaves the sign-in to it), Hermes Agent's plugin "Claude Subscription DirectSDK"
    (drives the unmodified program over `stream-json`, strips inherited API keys, offers its own
    tools over MCP and answers approvals itself) and Zed with the ACP adapter `claude-agent-acp`
    (Apache-2.0, formerly `claude-code-acp`; it runs on the Agent SDK and can be pointed at an
    installed program with `CLAUDE_CODE_EXECUTABLE`). Practice only; no code taken over.
  - `OBS` OBS-0121 R6 and R14: the reference offers Claude with a plan only as Claude Code's own
    text interface in a terminal tab; its chat view needs API credit or an API key.
  - `OBS` **v2:** OBS-0131 R1–R13: Claude Code 2.1.334 in
    print mode with `stream-json`, started with an allowlisted environment and signed in by the
    Project Owner with his own plan (ten runs, 2026-12-04): the fields of `auth status`, `init`,
    `result` and `rate_limit_event`, the order of the events, the control requests `initialize`,
    `interrupt`, `set_model` and `set_permission_mode`, the approval tool's input and answer, the
    authentication errors, `--restricted` and `--setting-sources`, the MCP handshake, SIGINT and
    `--resume`, and the installed ACP adapter's program name and bundled Claude Code. Only output
    on standard output, `--help` and `auth status` field names were looked at.
  - Related: ADR-0008 (every feature has an MCP tool), ADR-0009 (look and feel), ADR-0017 (amended
    with this spec), ADR-0023, ADR-0031 (project files never grant agents anything), SPEC-0053
    (agent rights), SPEC-0138 and SPEC-0143 (chat and the Anthropic API template), SPEC-0160 (v3
    with this spec), SPEC-0221 (loopback and token rules), SPEC-0278 (project trust and safe mode),
    SPEC-0347 (process sandbox), SPEC-0348 (ACP agent host), SPEC-0350 (cost ledger), SPEC-0357 and
    SPEC-0363 (sessions in the AI Chat window), SPEC-0358 (Claude Code link), CLAUDE.md rule 12.
- **Feature matrix rows:** F-082.

## Purpose
A person who pays for a Claude plan (Pro, Max, Team, Enterprise) uses it in Ferris IDEA as easily as
an API key: one switch in the AI settings, and chats and agent sessions in the AI Chat window run
on their plan, drawn by Ferris IDEA itself — streamed text, tool calls, diffs, approvals, plans,
usage and limits — with Ferris IDEA's own tools and the project's context. The plan is used the one
way Anthropic allows: Ferris IDEA starts the person's own installed, unmodified Claude Code
(`claude`), in which the person signed in themselves. Ferris IDEA never sees, keeps or passes on the
plan's credentials. The Anthropic API key stays the default and works as before.

Terms: **Claude Code** is Anthropic's program `claude`; **plan** is the person's Claude
subscription; a **plan session** is a chat or agent session of the AI Chat window that runs on the
plan through Claude Code (behaviour 14).

## Behaviour

### Choosing how Claude is used
1. **One switch.** Settings › Tools › AI Assistant has the row **Claude** with a two-part switch:
   **API key** (the default) and **My Claude plan**. One click switches (`ai.claude_backend` =
   `api_key` | `plan`); the AI Chat window follows at once, without a restart. The same switch is
   in the model popup of a Claude chat in the AI Chat window ("Claude via: API key · My plan").
   Only the person switches: both controls carry `Effect::Trust` (SPEC-0319), and MCP can read
   the value but not set it (behaviour 36). [Project Owner 2026-12-04]
2. **API key** is SPEC-0143's Anthropic template with its key in the system keychain, unchanged:
   Claude Code is never started for an answer, and the key is never handed to Claude Code (not in
   its environment, not as an `apiKeyHelper`). [SPEC-0143]
3. **My Claude plan.** Under the switch, a status block (behaviours 8–11) and one sentence: "Runs
   Claude Code installed on this computer, signed in with your own Claude account. Use counts
   against your plan's limits, which Anthropic sets and may change. Ferris IDEA never sees your
   sign-in." The first switch to the plan shows this sentence once in a confirmation ("Use my
   Claude plan" / "Keep the API key"); the answer is remembered. [DOC]
4. **Taking over SPEC-0160 v2's setting.** At the first start with this version, a saved
   `ai.subscription = claude` together with `ai.claude_plan_mode = chat` (the person had chosen
   Claude with the plan behind the chat) becomes `plan`; everything else becomes `api_key`.
   `ai.claude_plan_mode` is read this once and no longer written. [SPEC-0160 v2]

### What runs on the plan
5. With **My Claude plan**: Claude chats of the AI Chat window, Explain Code and the other chat
   actions of SPEC-0138 run as plan sessions; the + menu of the AI Chat window (SPEC-0363
   behaviour 3) offers **Claude Agent (your plan)**, which opens a plan session with the start
   card of behaviour 18. With **API key** the + item is not shown. [SPEC-0363]
6. **Inline completion never uses the plan.** It runs on typing without the person asking for each
   request — not the ordinary individual use a plan is for — and a process start per keystroke
   pause would eat the plan's limits. With the plan chosen, inline completion through Claude needs
   the API key or another endpoint; otherwise it is off and the completion settings say why.
   [DOC]
7. **Claude Code (Terminal)** (SPEC-0357 behaviours 13–14, SPEC-0363 behaviour 57) stays offered
   whatever the switch says: it is Claude Code's own interface in a terminal, not a plan session.

### Finding, installing and signing in
8. **Finding Claude Code.** The program is the absolute path in `ai.claude_program` when set,
   else the first `claude` found in: the absolute entries of `PATH` that do not lie inside an open
   project's folder, then `~/.local/bin`, `~/.claude/local`, `/opt/homebrew/bin`, `/usr/local/bin`
   and the npm global folder (SPEC-0160 behaviour 2's folders). It must be a regular executable
   file once links are resolved, owned by the person or by root, not writable by group or others,
   and not inside a project folder — so a repository cannot plant its own `claude`. Otherwise the
   reason is `not_installed` or `unsafe_program` with the path (behaviour 33). The search runs when
   the settings page or the + menu opens, when the switch goes to the plan, before every start, on
   **Check again**, and every 3 s while an install terminal of behaviour 10 is open. [GEN, rule 12]
9. **Version.** `claude --version` runs with the environment of behaviour 13, in an empty
   temporary folder, for at most 5 s; the answer has the form `X.Y.Z (Claude Code)`. The lowest
   supported version is **2.1.334** (the version whose options this specification was written
   against); an older one is `version_too_old`, an unreadable answer `version_unreadable`. A newer
   minor or major version is used, and the status block says "newer than tested (2.1.334)". The
   result is kept per path, size and modification time. [GEN]
10. **Guided install.** When Claude Code is not found, the status block shows "Claude Code is not
    installed" and **Install Claude Code…**: a small sheet names Anthropic's install ways (the
    native installer, Homebrew, npm) with each command as Anthropic's setup page gives it, and a
    link to that page. **Open in terminal** opens a terminal tab of the project with the chosen
    command typed but **not** run: the person reads it and presses Return. Ferris IDEA downloads,
    bundles and runs nothing of Claude Code itself. While the tab is open the search of behaviour 8
    repeats, and the block turns to the version and the sign-in check as soon as the program
    appears. [DOC, rule 12]
11. **Sign-in state.** `claude auth status --json` runs as in behaviour 9 (at most 10 s). Ferris
    IDEA reads only the fields of an allowlist: `loggedIn`, `authMethod`, `apiProvider`,
    `subscriptionType`, and **v2:** `planTier`, `loginExpiresAt` and `storedClaudeAiLogin`. Every
    other field — `email`, `orgId`, `orgName`, `storedLoginOrganizationUuid`, `configDirectory`,
    `projectsDirectory` and whatever a later version adds — is skipped by the parser without being
    kept in memory, and is never shown, logged or stored. The block says:
    - "Signed in with your Claude plan (Max)" — `loggedIn` true, `authMethod` `claude.ai`,
      `apiProvider` `firstParty`; the plan's name from `subscriptionType`, else `planTier`,
      capitalised, omitted when both are absent;
    - "Signed in to the Anthropic Console — use is billed to that account, not to a plan" for
      another `authMethod` with `firstParty`;
    - "Claude Code uses <provider> — not your plan" for another `apiProvider`;
    - **v2:** "A plan sign-in is stored but Claude Code did not find it" when `loggedIn` is false
      and `storedClaudeAiLogin` true, with **Check again** and the reason `sign_in_not_used`
      (behaviour 33);
    - "Not signed in" otherwise, with **Sign in…**.
    **v2:** `loginExpiresAt` is used only for the line "Your Claude Code sign-in ends on <date>"
    when that date is less than 7 days away; it is not logged, kept past the check or answered
    over MCP. [OBS-0131 R1]
    The check runs at the times of behaviour 8 and after every failed turn. Ferris IDEA never opens
    `~/.claude/.credentials.json`, the keychain entry of Claude Code or any claude.ai cookie, and
    never asks for a token. [GEN, DOC, ADR-0017]
12. **Signing in.** **Sign in…** opens a terminal tab of the project and runs `claude auth login`
    there (the full path in quotes when the program is outside `PATH`): Anthropic's own flow, in
    Anthropic's program, with its own browser page. While the tab is open, the sign-in state is
    checked every 3 s (at most 10 minutes) and when the program in the tab ends; the block and every
    waiting session update by themselves, with no "refresh". **Sign out** runs `claude auth logout`
    the same way. Ferris IDEA has no "Sign in with Claude" button of its own, no OAuth client, opens
    no browser itself, and never offers `claude setup-token`. [DOC]

### Starting a plan session
13. **Environment.** Claude Code is started without a shell, with the argument list of behaviour 15,
    and an environment built from an allowlist only: `PATH` (without relative entries and project
    folders), `HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `LC_ALL`, `LC_CTYPE`, `LC_MESSAGES`, `TZ`,
    `TMPDIR`, `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` (and their lower-case forms),
    `SSL_CERT_FILE`, `SSL_CERT_DIR`, `NODE_EXTRA_CA_CERTS`, with Ferris IDEA's own values, and
    `TERM=dumb`. `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`,
    `ANTHROPIC_BASE_URL`, `CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX`,
    `CLAUDE_CODE_USE_FOUNDRY`, **v2:** `CLAUDE_CODE_SIMPLE` (it makes `-p` bare: no sign-in, no
    model call) and every credential-like name (SPEC-0348 behaviour 13) never reach it, so the
    person's sign-in is what Claude Code uses. The same environment is used for `--version` and
    `auth status` (behaviours 9, 11). [DOC, rule 12]
    - **v2:** `USER` and `LOGNAME` are required: without `USER`, Claude Code does not find the
      stored sign-in and reports not signed in. When Ferris IDEA's own environment lacks them, both
      are set to the account name of the process's user id (the password database, not a project
      file). [OBS-0131 R1]
    - **v2:** `CLAUDE_CONFIG_DIR` is never set to a value of Ferris IDEA's own — even the default
      folder selects another configuration and sign-in, and Claude Code creates a configuration
      file there. It is passed on unchanged only when Ferris IDEA itself was started with it (the
      person chose it for their Claude Code); the status block then names it. [OBS-0131 R1]
14. **Transport: Claude Code's `stream-json`, ACP as the second way.** A plan session talks to
    Claude Code directly: `claude -p` with `stream-json` on standard input and output, one long-lived
    process per session. The person's ACP adapter (`claude-agent-acp`, **v2:** in versions up to
    0.16.2 named `claude-code-acp`) stays usable as a configured agent of the agent host (behaviour
    37). Both feed the same session model of SPEC-0363, so the window draws them alike. The choice,
    by what gives the more native result:

    | Point | `stream-json` (chosen) | ACP through the adapter |
    |---|---|---|
    | What has to be installed | Claude Code only | Claude Code, Node.js and the adapter |
    | Which program runs | always the person's `claude` | **v2:** the adapter's bundled copy (Claude Code 2.1.44 in adapter 0.16.2, far below 2.1.334) unless `CLAUDE_CODE_EXECUTABLE` is set |
    | Streamed text and thinking | partial messages; **v2:** thinking only as a token estimate | `agent_message_chunk`, `agent_thought_chunk` |
    | Tool calls | `tool_use` with name and full input | `tool_call` with kind, title and locations |
    | Diffs of edits | built by Ferris from the edit's input, shown before approval | the adapter's diff content |
    | Approvals | `--permission-prompt-tool` into Ferris IDEA's dock | `session/request_permission` |
    | Plan (to-do list) | the to-do tool's input (**v2:** open point 5), drawn by Ferris | `plan` updates |
    | Usage, cost estimate, limits, retries | `result.usage`, `result.modelUsage`, `total_cost_usd`, **v2:** `rate_limit_event` with utilisation; retry messages | not among ACP version 1's standard updates (adapter extensions at most) |
    | Stop, model and mode while running | **v2:** control requests `interrupt`, `set_model`, `set_permission_mode`, the process stays | `session/cancel`, `session/set_mode` |
    | Sign-in state, version | `claude auth status`, `claude --version`, **v2:** `init.apiKeySource` | not in ACP; same commands needed |

    `stream-json` gives everything ACP gives here, plus the usage and limit reports that behaviour
    29 shows natively, with one program fewer, no Node.js, and no doubt about which `claude` runs.
    The few things ACP hands over ready-made (tool kinds, diffs, plan entries) Ferris IDEA derives
    from the tool's name and input (behaviour 26). [GEN, DOC]
15. **Arguments**, in this order: `-p --input-format stream-json --output-format stream-json
    --verbose --include-partial-messages`, `--session-id <new UUID v4>` (or `--resume <id>` when
    a session is continued in a new process), `--permission-mode <manual|acceptEdits|plan>`,
    `--permission-prompts host --permission-prompt-tool mcp__ferris-idea__approve`, `--mcp-config
    <session file>` (plus the project's `.mcp.json` when its configuration is used, behaviour 23)
    `--strict-mcp-config`, **v2:** either `--restricted` (no Claude Code configuration allowed,
    behaviour 23) or `--setting-sources <user | user,project,local>` (the levels
    the person allowed), `--tools <list>` and `--disallowedTools <list>` (behaviour 19),
    `--model <model>` and `--effort <level>` when chosen. Never `--bare`,
    `--dangerously-skip-permissions`, the modes `auto`, `dontAsk` and `bypassPermissions`,
    `--allowedTools`, `--add-dir`, `--plugin-dir`, `--settings`, or a prompt on the command line
    (prompts go only to standard input). Model and effort take letters, digits, `.`, `-`, `_`, `[`,
    `]`, at most 64 characters. [GEN, DOC, OBS-0131 R3, R10]
16. **Folders.** The working folder is the project folder, so Claude Code reads the project's
    instructions as it would by itself. Each session has a private folder (mode 0700) for its MCP
    configuration (0600, behaviour 20); it is removed when the session's process ends. [GEN]
17. **Lifetime.** The process lives across turns. It ends on Close session, when the project window
    closes, when Ferris IDEA quits (the quit question names a working plan session, SPEC-0357
    behaviour 22), and after 30 minutes without a turn; the next prompt then starts it again with
    `--resume`. Ferris IDEA keeps per session only its id, title, mode, model and tool choice (as
    SPEC-0357 behaviour 25), so it can be continued after a restart; the conversation itself stays
    in Claude Code's own store. [GEN]
18. **Start card.** **Claude Agent (your plan)** shows, as the new session's content: **Mode**
    (Asks before changes (manual, the default), Edits without asking (acceptEdits, warning
    marker), Plans only (plan)), **Model** (empty: Claude Code's default; suggestions `opus`,
    `sonnet`, `haiku`; free text), **Effort** (empty or the levels the installed version accepts),
    **Tools** (behaviour 19) and **Start**. A chat started from the chat item needs no card: **v2:**
    it starts in Asks before changes mode with Ferris IDEA tools only, and its bridge offers only
    the tools whose effect is None (reading, searching, context), so a chat question reads and
    answers but changes nothing. v1 used Plans only mode here; in that mode Claude Code 2.1.334
    answered with a larger model than the one chosen (Sonnet for Haiku, about twenty times the
    estimate), which would spend the plan's limits on every chat question. Plans only on the card
    carries the line "Claude Code may use a larger model in this mode" (behaviour 30).
    [OBS-0121 R13, SPEC-0363 behaviour 57, OBS-0131 R8]

### Tools, approvals and IDE context
19. **Tools.** **Claude Code's tools and Ferris IDEA tools** (the default for agent sessions in a
    trusted project): Claude Code's built-in tools and Ferris IDEA's tools through the bridge.
    **Ferris IDEA tools only** (`--tools ""`; the default for chats and the only choice in safe
    mode): every file access, edit, search and run goes through Ferris IDEA's MCP tools with their
    rights, dry runs and safe mode. [GEN, rule 12]
    - **v2: An explicit list, never `default`.** `--tools` names the built-in tools by the rights
      the person granted agents (SPEC-0053): `Read`, `Glob`, `Grep` always; `Edit`, `Write`,
      `NotebookEdit` with the edit right; `Bash` with the run right; `WebFetch`, `WebSearch` with
      the network right; `ExitPlanMode` in Plans only mode (its approval card shows the plan;
      Allow once lets the session leave the mode); the to-do tool of open point 5.
      `--disallowedTools` names every other
      built-in tool Claude Code 2.1.334 listed in OBS-0131 — `Task`, `AskUserQuestion`,
      `CronDelete`, `CronList`, `DesignSync`, `EnterPlanMode`, `EnterWorktree`, `ExitPlanMode` (outside
      Plans only mode), `ExitWorktree`, `ListAgents`, `McpTaskCheck`, `PushNotification`, `ReportFindings`,
      `ScheduleWakeup`, `SendMessage`, `SendToProject`, `SendToProjectContext`, `Skill`, `TaskStop`,
      `ToolSearch` — and every one the person's rights leave out, so a tool the list does not name
      stays off even if a later version adds it to a default. Every `init` must list no built-in
      tool outside `--tools` (behaviour 27). [OBS-0131 R3, R10]
    - **v2:** `--restricted` is not a way to Ferris IDEA tools only: with `--tools default` it
      removes only `Bash` and `WebFetch` and keeps the file, search, agent and plan tools; only
      `--tools ""` removes every built-in tool. [OBS-0131 R10]
20. **The session bridge.** Ferris IDEA's tools reach a plan session through one MCP server named
    `ferris-idea` in the session's `--mcp-config`: the running Ferris IDEA binary, by absolute
    path, as a stdio server that connects to the project window over a Unix domain socket in the
    session folder and presents a 32-byte random token (64 hex digits) from the configuration file.
    The window refuses a connection without the token, with another token, from another user (peer
    credentials), and after the session ended. Off Unix it is loopback TCP with SPEC-0221's token
    and origin rules. The bridge is independent of the MCP HTTP setting (which stays off by
    default). It serves the workspace's tools with exactly the rights the person granted agents
    (SPEC-0053); a call needing a right not granted is asked in the session's request dock, as over
    HTTP (SPEC-0221 behaviour 7); safe mode, dry runs, edits through the open buffer (SPEC-0220) and
    the agent log apply, with client name `claude-plan:<session id>`. The bridge never offers a tool
    that starts, prompts or answers plan sessions or changes AI settings. [ADR-0008, SPEC-0053]
    - **v2: Handshake.** Claude Code 2.1.334 first sends `server/discover` (protocol 2026-07-28)
      and, on an error, the classic `initialize` with protocol 2025-11-25, then
      `notifications/initialized` and `tools/list`. Until Ferris IDEA's MCP server supports the
      newer protocol, the bridge answers `server/discover` at once with the JSON-RPC error
      "method not found" (-32601) — never with silence, which would hold the session's start —
      and answers `initialize` 2025-11-25. Client name and version from `initialize` go into the
      session log. [OBS-0131 R11]
21. **IDE context.** Through the bridge the session has Ferris IDEA's context tools — the active
    editor's selection, open files, diagnostics, symbols, search, Git, run results
    (`editor_selection`, `open_documents`, `file_diagnostics`, `search_in_files`, …). The composer's
    chips (SPEC-0363) attach a file or selection to a prompt as text, secrets masked. [ADR-0008]
22. **Approvals.** Claude Code asks every approval through `mcp__ferris-idea__approve`, a tool of
    the bridge offered only to this session. Ferris IDEA shows the request as a card of the
    session's request dock (SPEC-0363): the tool's name, and for an edit (`Edit`, `MultiEdit`,
    `Write`, `NotebookEdit`) a diff of the file as it is on disk against the result of the edit, for
    a command (`Bash`) the command and its folder, for a fetch the address; a path outside the
    project in the warning style. **Allow once** answers allow with the unchanged input, **Don't
    allow** answers deny with the person's reason, if any. Ferris IDEA allows nothing by default,
    by timeout or for the rest of the session; Stop denies every waiting card. A request for one of
    the bridge's own tools (`mcp__ferris-idea__*`) is answered allow without a card, because the
    bridge applies the person's rights itself (behaviour 20); **v2:** Claude Code 2.1.334 does ask
    for MCP tools too, so this rule is needed, not a shortcut. After an allowed edit, Claude Code
    writes the file; an editor showing it follows the change on disk (as SPEC-0358 behaviour 18),
    and the turn's changes are listed with Undo (SPEC-0363 behaviour 46). [GEN, SPEC-0348 D1,
    OBS-0131 R9]
    - **v2: The shapes.** The request is a `tools/call` of `approve` with the arguments
      `tool_name`, `input` and `tool_use_id`; the answer is one text content holding
      `{"behavior":"allow","updatedInput":<input as received>}` or
      `{"behavior":"deny","message":<reason or "Not allowed in Ferris IDEA">}`. Arguments of
      another shape are answered deny and counted as `protocol_mismatch` in the session log.
      Before the `init` of the running turn passed behaviour 27's checks, every request is answered
      deny without a card. [OBS-0131 R9]
    - **v2: What Claude Code allows itself (correction of v1).** v1 said nothing is allowed
      without a card. Claude Code 2.1.334 allows some calls without asking the approval tool:
      read-only shell commands (`Bash echo hi` was allowed, `Bash touch b.txt` was asked), and
      calls matched by permission rules of a Claude Code configuration the person allowed
      (behaviour 23). Ferris IDEA cannot turn this off, so its own rules hold through what it
      passes: a tool the person's agent rights do not grant is not in `--tools` and is in
      `--disallowedTools` (behaviour 19), so `Bash` — read-only or not — is there only with the run
      right; without an allowed configuration no permission rule of the person's or the project's
      is loaded (`--restricted`, behaviour 23). Every tool row shows who allowed it, from
      `tool_result_meta[].permission_decision.source`: `user_temporary` "allowed by you",
      `config` "allowed by Claude Code without asking" (in the warning style, with the reason type
      when given), `user_reject` "not allowed"; another source is shown by its name. The approval
      tool itself is not listed in `init.tools`. [OBS-0131 R3, R9]

### The project's and the person's Claude Code configuration (trust)
23. **Asked before it runs.** Claude Code in print mode would run a project's hooks and MCP servers
    without its own trust question. So before the first start in a project, and again whenever
    these files change (SHA-256 of their contents), Ferris IDEA reads `.mcp.json`,
    `.claude/settings.json`, `.claude/settings.local.json` and the names in `.claude/agents/`,
    `.claude/commands/` and `.claude/skills/`, and lists what would run or redirect: MCP servers
    (command and arguments, or address), hooks (event and command), `env` entries (names only),
    `apiKeyHelper` and other helper commands, `statusLine` commands, plugins and marketplaces, and
    `permissions.allow` rules. **v2: The person's own level too.** `--setting-sources user` loads
    the person's Claude Code plugins, skills, commands and hooks even with `--tools ""` (in OBS-0131
    eleven plugins, 117 skills, 154 commands and a `SessionStart` hook that ran before `init`), and
    their permission rules allow calls without a card (behaviour 22). The same reading and listing
    therefore covers the person's level: `settings.json` in Claude Code's configuration folder
    (`~/.claude`, or the `CLAUDE_CONFIG_DIR` passed on by behaviour 13) with its enabled plugins
    by name (a plugin can bring its own hooks, servers and skills), and the names in its
    `agents/`, `commands/` and `skills/`. Ferris IDEA never opens `~/.claude.json`,
    `.credentials.json` or any other file of that folder (open point 3). [OBS-0131 R2, R3, R9]
    When both lists are empty, nothing is asked. Otherwise a native alert asks: "Claude Code would
    run this configuration in Ferris IDEA: <list, under the headings Yours and This project's>" —
    **Run without it** (the default for Return), **Use mine** (shown when the person's level has
    entries), **Use mine and the project's** (shown when the project's level has entries),
    **Cancel**. Each answer is remembered per level and hash in the person's settings folder,
    never in the project (ADR-0031); a changed hash asks again for that level. The arguments
    (behaviour 15):

    | Allowed | Arguments | Effect |
    |---|---|---|
    | nothing (the default) | `--restricted` | no settings file, no hook, no plugin of the person's or the project's; only Claude Code's built-in plugins; file tools confined to the working folders |
    | the person's level | `--setting-sources user` | their plugins, skills, hooks and rules |
    | both | `--setting-sources user,project,local` and the project's `.mcp.json` as a second `--mcp-config` | as v1's Use it |

    Claude Code's own user-level MCP servers are not loaded in any row (`--strict-mcp-config`;
    open point 3). The project's instruction files (`CLAUDE.md`) are text, not run, and are always
    read by Claude Code. [GEN, rule 12, ADR-0031]
24. **Safe mode.** In a project that is not trusted (SPEC-0278) a plan session runs with Ferris
    IDEA tools only (`--tools ""`), `--strict-mcp-config` and **v2:** `--restricted` whatever was
    allowed under behaviour 23 — neither the project's nor the person's configuration runs on an
    untrusted project; the bridge is in safe mode, so nothing of the project runs. The start card
    says so in one line. (v1 also passed `--setting-sources user`; with `--restricted` it is not
    passed, since that option ignores the user settings files anyway.) [SPEC-0278, OBS-0131 R3,
    R10]
25. Only the person answers the question of behaviour 23 (`Effect::Trust`); MCP shows its state
    (behaviour 36). [ADR-0031]

### The stream, drawn natively
26. **Reading.** Ferris IDEA reads standard output line by line, each line one JSON object of at
    most 16 MiB (a longer line is `protocol_mismatch`). It uses:
    - `system` / `init`: session id, permission mode, tools, MCP servers with their status and
      `apiKeySource` (behaviour 27). **v2:** `init` comes again before every turn, not once per
      process; each one is checked and updates the mode shown. Its `model` is the model chosen,
      not necessarily the one used (behaviour 30); `plugins`, `skills`, `slash_commands` and
      `memory_paths` are not shown or kept;
    - **v2:** `system` / `status`: `requesting` marks the turn as waiting for Claude; a
      `permissionMode` in it updates the mode shown;
    - `stream_event`: the Messages API events; `text_delta` pieces as streamed text,
      `input_json_delta` pieces as the growing input of a tool row. **v2: Thinking has no text.**
      In 2.1.334 `thinking_delta` carries an empty text and the finished message an empty
      `thinking` block with a signature; the session shows a "Thinking…" line with the estimated
      tokens of `system` / `thinking_tokens` (`estimated_tokens`) while it lasts, and no thinking
      block. Should a later version send thinking text, it is shown collapsed (SPEC-0363);
    - `assistant`: one message per content block — text, and each `tool_use` as a tool call row
      with an icon by kind (read, edit, search, execute, fetch, think, other, derived from the
      tool's name), title and path; the to-do tool (open point 5) as the session's plan list.
      **v2:** `message.model` is the model actually used (behaviour 30). A message with `error`
      (behaviour 33) is not drawn as Claude's answer;
    - `user` with `tool_result`: the call's result, shortened, with Show more, and **v2:** who
      allowed the call (behaviour 22); the text `[Request interrupted by user]` is drawn as the
      stopped marker, not as the person's words;
    - `result`: the end of the turn — duration, number of turns, usage, **v2:** `modelUsage` and
      the cost estimate (behaviour 29). **v2:** The outcome comes from `subtype`, `is_error` and
      `terminal_reason` together:

      | `subtype` | `is_error` | `terminal_reason` | Shown as |
      |---|---|---|---|
      | `success` | false | `completed` | turn done |
      | `error_during_execution` | true | `aborted_streaming` | stopped (behaviour 28), not an error |
      | `success` | true | `api_error` | failed: the reason of behaviour 33, never "done" |
      | any other | true | any | failed: `program_exited` sentence with the `terminal_reason` |

      Fields that are not on Ferris IDEA's list for `result` — among them `credential_expires_at`
      — are skipped by the parser and never logged, stored or answered over MCP;
    - **v2:** `rate_limit_event`: behaviour 29;
    - retry messages: "Claude is retrying (attempt n, next in s s)". **v2:** None occurred in
      OBS-0131; their name stays open (open point 6), and until it is known no retry line is
      drawn;
    - **v2:** `system` / `hook_started` and `hook_response` (before `init`, only when a
      configuration with hooks was allowed, behaviour 23): counted in the session log by event
      name and outcome; their output and commands are not shown or logged, since a hook of the
      person's may print anything.
    Unknown types and fields are ignored and counted in the session log. Standard error lines are
    kept as the session's log (control codes removed, secrets masked, the last 200). Everything
    Claude Code writes is untrusted data: shown, never acted on, and marked over MCP (SPEC-0006
    behaviour 25). [GEN, DOC, OBS-0131 R2–R4, R12]
27. **Checks of every `init`** (**v2:** v1 checked only the first; `init` comes before every
    turn). The bridge `ferris-idea` must be listed as connected (`bridge_failed` otherwise); no
    built-in tool outside the `--tools` list of behaviour 19 may be listed, and with Ferris IDEA
    tools only none (`protocol_mismatch`; the approval tool is never in `init.tools`, so nothing is
    excepted); the permission mode must be the one asked for — **v2:** Claude Code 2.1.334
    reports `manual` as `default`, and the two count as equal — otherwise the reported mode is
    shown in the warning style, as SPEC-0357 behaviour 17, and the turn is stopped when it is a
    mode without questions; **v2:** `apiKeySource` must be `none` — the stored sign-in is used —
    else the turn is stopped with `sign_in_not_used`, naming the source Claude Code gives (for
    example `ANTHROPIC_API_KEY`), unless the person chose Continue for this session under
    `not_a_plan`. A failed check sends the interrupt request at once and ends the process before
    any tool runs; approvals asked before the check passed are denied (behaviour 22). [GEN, rule
    12, OBS-0131 R1, R3]
28. **Prompts.** Each prompt is one line `{"type":"user","message":{"role":"user","content":[…]}}`
    on standard input, chips as text after it; the queue of SPEC-0363 behaviours 49–52 applies.
    **v2:** Right after the start, before the first prompt, Ferris IDEA sends the control request
    `initialize`; its answer (no model call) is the first sign of life, and none within 10 s is
    `no_answer`. Control requests have the form
    `{"type":"control_request","request_id":<own id>,"request":{"subtype":…}}` and are answered by a
    `control_response` with the same id. [DOC, SPEC-0363 behaviour 56, OBS-0131 R6]
    - **v2: Stop.** **Stop** and Escape send the control request `interrupt`. Claude Code answers
      within milliseconds, sends the text streamed so far as an `assistant` message, the
      interrupted marker and a `result` as stopped (behaviour 26), and **the process stays**: the
      next prompt goes to the same process, without `--resume`, and the streamed part is part of
      the conversation. Only without a `result` within 5 s does the process get SIGINT, which ends
      it (2.1.334 finishes the turn as stopped and exits by itself within about 3 s), then SIGTERM
      after 5 s more, then SIGKILL; only then does the next prompt start a new process with
      `--resume`. SIGINT goes to Claude Code's own process id, not a process group Ferris IDEA did
      not create. [OBS-0131 R6, R12]
29. **Usage and limits, only as Claude Code reports them.** The status line and the session's
    details show: per turn the tokens of `result.usage` (input, output, cache); **v2:** per model
    the tokens and estimate of `result.modelUsage`; `total_cost_usd` as "API-price estimate from
    Claude Code — your plan is not billed per token"; and the limits from `rate_limit_event`.
    Ferris IDEA computes no remaining quota, asks Anthropic nothing and reads no usage page. The
    settings' status block shows the latest limit report and its time. The cost ledger (SPEC-0350)
    records plan turns with provider `claude-plan`, cost 0 and the estimate in a field of its own.
    [DOC]
    - **v2: The limit report.** Claude Code 2.1.334 sends `rate_limit_event` after every model
      answer, so several per turn; the latest per window counts. From `rate_limit_info` Ferris IDEA
      reads `status`, `rateLimitType`, `resetsAt` (Unix seconds), `utilization` (0–1),
      `surpassedThreshold`, `unifiedWindows` (the same fields per window) and `isUsingOverage`;
      the other overage fields are not shown. Display: `allowed` "within limits", `allowed_warning`
      "close to the limit", `rejected` "limit reached" (also `limit_reached`, behaviour 33), any
      other status by its name; the window from `rateLimitType` (`seven_day` "weekly",
      `five_hour` "5-hour", others by their name); the utilisation as Claude Code gives it ("73 %
      of the weekly limit used, resets Mon 14:00"), each window of `unifiedWindows` as a row in
      the details; `isUsingOverage` true as "using extra usage". Only `allowed_warning` and
      `seven_day` were observed; the other values are expected, not seen. [OBS-0131 R5]
30. **Model and mode.** **v2:** The session header shows the model **actually used** — from the
    latest `assistant.message.model`, and at a turn's end the keys of `result.modelUsage` — not
    `init.model`: in Plans only mode Claude Code 2.1.334 answered with Sonnet although Haiku was
    chosen and `init` reported Haiku. When the model used differs from the one chosen, the header
    shows both, the chosen one in the warning style ("Sonnet 5.5 · chosen: Haiku"). The mode
    shown comes from `init` and `system` / `status`. The model popup and the mode switch change
    them in the running process through the control requests `set_model` (answered with the
    resolved model name; it applies from the next turn) and `set_permission_mode` (answered with
    the mode, followed by a `status` with it); no restart. A refused request or an error answer
    keeps the old value and says so in the session. Only the modes of behaviour 15 can be chosen.
    [GEN, OBS-0131 R6, R8]
31. **Name and look.** The session kind is named **Claude Agent**, with the subtitle "your Claude
    plan · Claude Code <version>". The window uses Ferris IDEA's own look and icons (ADR-0009): no
    terminal-style surface, no Anthropic logo or mascot, no Claude Code colours. "Claude Code" is
    said only where it names the program the person installs and signs in to (settings, install
    and sign-in, errors) and for the Terminal item of behaviour 7. [DOC]
32. **Concurrent sessions.** At most `ai.claude_plan_max_sessions` plan sessions run at once
    (default 2, 1–4): a plan is meant for one person's use. Starting one more is refused with
    `session_limit`, naming the running ones with **Show**. [DOC]

### Failures, each with a named reason
33. Every failure is the session's error card (SPEC-0363) and the settings' status block with one
    sentence, one fix action, and its code over MCP. Nothing falls back silently to the API key or
    another provider; the card offers **Use the API key instead** when a key is stored.

    | Code | When | Sentence and fix |
    |---|---|---|
    | `not_installed` | no program found (behaviour 8) | "Claude Code is not installed." · Install Claude Code… |
    | `unsafe_program` | found program fails a check of behaviour 8 | "Claude Code at <path> is not used: <check>." · Choose program… |
    | `version_too_old` | below 2.1.334 | "Claude Code X is older than 2.1.334." · Update in terminal (`claude update`) |
    | `version_unreadable` | `--version` fails or has another form | "Claude Code's version could not be read." · Check again |
    | `not_signed_in` | `loggedIn` false | "Claude Code is not signed in." · Sign in… |
    | `not_a_plan` | Console or cloud provider (behaviour 11) | the sentence of behaviour 11 · Continue for this session / Sign in… |
    | `sign_in_not_used` | **v2:** `init.apiKeySource` is not `none` (behaviour 27); or an `assistant` message has `error` `authentication_failed` while `auth status` still says signed in (for example a version that makes `-p` bare: `api_error` `no_credential`; or a displacing key: `api_error_status` 401); or `auth status` says not signed in while `storedClaudeAiLogin` is true (behaviour 11) | "Claude Code did not use your sign-in for this run" plus the source when known ("… it used ANTHROPIC_API_KEY"). · Check again |
    | `signed_out` | **v2:** an `assistant` message has `error` `authentication_failed` and `auth status`, run at once, now says not signed in | "Claude Code's sign-in has ended." · Sign in… |
    | `limit_reached` | **v2:** a `rate_limit_event` with `status` `rejected`, or the turn ends with that error | "Your plan's <window> limit is reached until <time>." · Use the API key instead |
    | `session_limit` | behaviour 32 | "<n> plan sessions are running." · Show |
    | `bridge_failed` | behaviour 27 | "Ferris IDEA's tools did not connect to Claude Code." · Retry |
    | `protocol_mismatch` | a line that is not JSON, too long, a missing `init`, a forbidden tool, **v2:** approval arguments of another shape | "Claude Code <version> answered in a form Ferris IDEA does not know." · Show log |
    | `no_answer` | no message for 300 s while a turn runs; **v2:** no answer to `initialize` within 10 s | "Claude Code did not answer for 5 minutes." · Stop / Wait |
    | `program_exited` | the process ends during a turn | "Claude Code stopped (exit <code>)": the last five log lines · Retry |
    | `cancelled` | Stop; **v2:** a `result` `error_during_execution` / `aborted_streaming` | no card; the turn is marked stopped |

    **v2:** An authentication failure arrives without a model call as an `assistant` message
    whose `model` is `<synthetic>` with `error` `authentication_failed` and `is_api_error_message`
    true, followed by a `result` with `subtype` `success`, `is_error` true and `terminal_reason`
    `api_error`. Ferris IDEA runs `auth status` at once and maps the pair to `sign_in_not_used` or
    `signed_out` as above; any other `api_error` ends the turn as failed with Claude Code's
    sentence shown as untrusted text. [OBS-0131 R7]

### MCP (ADR-0008)
34. Each tool lives in its own module of `crates/mcp`, declares its router with
    `vis = "pub(crate)"` and its rows as `TOOL_EFFECTS` (ADR-0035):

    | Tool | Action | Right | Effect | Refused when |
    |---|---|---|---|---|
    | `claude_plan` | read | — | None | — |
    | `claude_plan_check` | find and check the program and sign-in | — | None | — |
    | `claude_plan_stop` | stop a plan session | `agents` | Run | unknown session |
35. **`claude_plan`** answers `backend` (`api_key` | `plan`), `program` (`path`, `found_by`,
    `version`, `supported`, `tested_version`, `reason`), `sign_in` (`checked_at`, `logged_in`,
    `method`, `provider`, `plan`), `max_sessions`, `project_config` (the kinds found by behaviour
    23, `used`, `changed_since_answer`), **v2:** `user_config` (the same for the person's level),
    `sessions` (per plan session: `id`, `title` masked, `status` as SPEC-0363, `mode` as reported, **v2:** `model_chosen` and `model_used` (behaviour
    30), `tools`, `project_config_used`, **v2:** `user_config_used`, `last_usage`, `last_limit`
    with `state`, `window`, `resets_at`, **v2:** `utilization`, `windows`, `using_overage`) and
    `last_error` (`code`, `sentence`). Never a credential, token, email address, organisation, or
    prompt text beyond the masked title; **v2:** never `credential_expires_at` or `loginExpiresAt`,
    never hook output or the person's plugin, skill and command names; a displacing credential
    source only by the name Claude Code gives in `apiKeySource`, never a value. [ADR-0008, OBS-0131 R1, R4]
36. **`claude_plan_check`** runs behaviours 8, 9 and 11 now and answers as `claude_plan`; it runs
    only `claude --version` and `claude auth status` and changes nothing. **`claude_plan_stop`**
    stops a plan session as Stop does. No MCP tool switches the backend, answers the trust question,
    starts or prompts a plan session, queues into one (`ai_queue` `add` refuses it) or answers its
    approvals: the plan is the person's own, used by the person (deviation D3). `ai_sessions`
    lists plan sessions with kind `claude_plan`. [ADR-0008, SPEC-0363 behaviour 73]

### The ACP adapter
37. **`claude-agent-acp` as a configured agent.** Find agents on this computer (SPEC-0363 behaviour
    3) also finds `claude-agent-acp` (and the older `claude-code-acp`, **v2:** the program's name
    up to adapter version 0.16.2). A Claude ACP adapter started by the agent host gets
    `CLAUDE_CODE_EXECUTABLE` set to the program of behaviour 8, so it runs the person's own
    installed Claude Code and its sign-in; without a program that passes behaviour 8 — including
    its version check of behaviour 9, applied to that program and not to the adapter — it is not
    started (`not_installed`, `version_too_old`). **v2:** This is required, not a convenience:
    adapter 0.16.2 brings its own copy of Claude Code 2.1.44 through the Agent SDK and would run
    it otherwise, far below the tested version and outside behaviour 8's checks. A Claude ACP
    adapter is never started with `CLAUDE_CODE_EXECUTABLE` unset or pointing elsewhere: the value
    of behaviour 8 replaces any value a configured agent entry gives. [OBS-0131 R13] The environment rules of behaviour 13 hold for
    it as well. Its row says "uses your Claude Code sign-in — your plan when you signed in with
    it". [GEN, SPEC-0348]

### Security
38. In one place, what holds for every plan session (CLAUDE.md rule 12):
    - **S1** Ferris IDEA never reads, copies, stores, logs or passes on Claude Code's credentials
      (keychain entry, `.credentials.json`, cookies, tokens), never offers `setup-token`, and has no
      sign-in of its own (behaviours 11, 12).
    - **S2** No key reaches Claude Code: the environment is an allowlist (behaviour 13); **v2:**
      `CLAUDE_CODE_SIMPLE` is blocked, `CLAUDE_CONFIG_DIR` is never set by Ferris IDEA, and every
      `init` must report `apiKeySource` `none` (behaviour 27).
    - **S3** Never `--bare`, never a mode without questions, never a prompt on the command line
      (behaviour 15).
    - **S4** Only the person's own, unmodified program, from a folder no project controls
      (behaviour 8); Ferris IDEA installs nothing itself (behaviour 10).
    - **S5** The bridge takes only its session's token, from the same user, while the session runs
      (behaviour 20); its tools carry the person's agent rights.
    - **S6** A project's hooks, MCP servers and helpers — **v2:** and the person's own Claude Code
      plugins, skills, hooks and permission rules — run only after the person allowed exactly
      those contents (behaviour 23); otherwise `--restricted`; safe mode runs nothing (behaviour
      24).
    - **S7** No standing or timed approvals (behaviour 22); agents cannot start, prompt or approve
      plan sessions (behaviour 36). **v2:** Calls Claude Code allows by itself are limited to the
      tools the person's agent rights put in `--tools`, and each is marked in the transcript
      (behaviours 19, 22).
    - **S8** Account details from `auth status` are dropped on reading (behaviour 11); **v2:** so
      are `credential_expires_at` of `result` and hook output (behaviour 26); prompts and
      answers are never written to logs.
    - **S9** When the process sandbox of SPEC-0347 exists, it wraps Claude Code; until then Claude
      Code runs with the person's rights, and the start card says so.
      **v2.1:** It exists, so a Claude Agent starts only inside it, like every hosted agent: it may
      change the workspace, its own session folder (created 0700 before the start) and Claude
      Code's own settings `~/.claude` and `~/.claude.json` (those that exist), and reach only
      `api.anthropic.com` through the allowlist proxy; no other part of the home folder, no
      telemetry hosts. When the sandbox cannot be applied, the start is refused with its reason
      (SPEC-0347); there is no start without it. See open point 8.

## Changes to other specifications
- **SPEC-0160 → v3** (applied with this spec): for Claude, behaviours 1, 2, 5 and 6 are replaced by
  behaviours 1–6 here; behaviour 7 (Claude Code in the Terminal) stays; Codex and Gemini CLI stay
  unchanged. AK-1's Claude part, AK-2's `claude_plan_mode`, AK-7, AK-8 and AK-10 are replaced by
  AK-1–AK-4 here.
- **SPEC-0357 → v5.1** (applied): behaviour 23's labels are replaced by behaviour 37 here.
- **SPEC-0348 → v3.2** (applied): behaviour 13 gains `CLAUDE_CODE_EXECUTABLE` for a Claude ACP
  adapter (behaviour 37 here).
- **SPEC-0363 → v1.1** (applied): behaviour 3's + menu gains "Claude Agent (your plan)", behaviour
  73's kinds gain `claude_plan`, behaviour 75's `ai_queue` `add` refuses a plan session.
- **ADR-0017**: amended 2026-12-04 (the plan through Claude Code as an agent with Ferris IDEA's
  tools).

## Acceptance criteria
All automatic tests use a stand-in `claude` (a test program that prints recorded `--version`,
`auth status` and `stream-json` answers and records its arguments, environment and input), found
through a folder the test names (debug builds only, as SPEC-0160 `use_test_programs`); no test
uses a real account.
- **AK-1** Given the API key setting, then no Claude Code process starts for a chat, an Explain
  Code or a completion, and the key never appears in a stand-in's environment or arguments; one
  click on My Claude plan switches and the next chat runs the stand-in (behaviours 1, 2, 5).
- **AK-2** The switch survives a restart; MCP reads it and cannot set it; a UI-driver click on it is
  refused as `Effect::Trust` (behaviour 1).
- **AK-3** Saved SPEC-0160 v2 settings are taken over as behaviour 4 says, in all four
  combinations of subscription and mode.
- **AK-4** With the plan chosen, inline completion starts no Claude Code and says why
  (behaviour 6).
- **AK-5** Finding: a `claude` in a project folder, in a relative `PATH` entry, world-writable, or
  a link into a project is not used and names its reason; the configured path wins; a fake program
  appearing while the install terminal is open is found within 3 s (behaviours 8, 10).
- **AK-6** Versions `2.1.333`, `2.1.334`, `2.2.0` and `garbage` give `version_too_old`, supported,
  supported with "newer than tested", `version_unreadable` (behaviour 9).
- **AK-7** `auth status` answers for plan, Console, cloud provider and signed-out give the four
  sentences; the email address and organisation of the stand-in's answer appear nowhere — not in
  the window's text, `claude_plan`, the session log or the agent log (behaviour 11, S8). **v2:**
  The stand-in's answer carries all fifteen fields of OBS-0131 R1: `orgId`, `orgName`,
  `storedLoginOrganizationUuid`, `configDirectory` and `projectsDirectory` appear nowhere either;
  `planTier` names the plan when `subscriptionType` is absent; `loggedIn` false with
  `storedClaudeAiLogin` true gives `sign_in_not_used`; a `loginExpiresAt` 3 days ahead shows the
  ending line and is absent from `claude_plan`.
- **AK-8** Sign in… types `claude auth login` into a new terminal tab; when the stand-in switches to
  signed in, the status block and a waiting session update without any action (behaviour 12).
- **AK-9** The stand-in receives exactly the arguments of behaviour 15 for: an agent session with
  both tool sets, a chat, a continued session, a trusted project with its configuration, a project
  in safe mode; never `--bare` or a mode without questions; the prompt only on standard input; the
  environment only the allowlist even when Ferris IDEA's own environment holds
  `ANTHROPIC_API_KEY`, `CLAUDE_CODE_OAUTH_TOKEN` and `ANTHROPIC_BASE_URL` (behaviours 13, 15, 24).
  **v2:** also `CLAUDE_CODE_SIMPLE`; `USER` and `LOGNAME` are present even when Ferris IDEA's own
  environment lacks them; `CLAUDE_CONFIG_DIR` is absent unless Ferris IDEA was started with it,
  then unchanged; without an allowed configuration the arguments hold `--restricted` and no
  `--setting-sources`; `--tools` is never `default` and follows the agent rights (no `Bash`
  without the run right), and `--disallowedTools` names the rest (behaviour 19).
- **AK-10** The bridge refuses no token, a wrong token, a token one character short and a
  connection after the session ended; with the token, its tools answer with the person's rights,
  a missing right becomes a dock card, and the agent log names `claude-plan:<id>` (behaviour 20).
- **AK-11** A recorded stream with text pieces, thinking, a `Read`, an `Edit`, a `Bash`, a call of
  the to-do tool (**v2:** open point 5, not `TodoWrite` by name), a rate-limit message and a
  `result` is drawn as streamed text, the thinking line (**v2:** not collapsed thinking text),
  three tool rows with their kinds, a plan list, the limit state with reset time and the turn's
  usage and estimate; unknown types are counted, not shown
  (behaviours 26, 29). **v2:** The recorded stream is OBS-0131's form: `init` before each of two
  turns, empty `thinking_delta` pieces with `thinking_tokens` estimates drawn as one "Thinking…"
  line with the estimate and no thinking block, `rate_limit_event` twice in a turn with
  `allowed_warning`, `seven_day` and `utilization` 0.73 drawn once as "close to the limit — 73 %
  of the weekly limit used" with the reset time, `modelUsage` of two models listed per model,
  hook events before `init` counted and not drawn, and no retry line.
- **AK-12** An approval for `Edit` shows the diff against the file on disk; Allow once answers
  allow with the unchanged input; Don't allow with a reason answers deny with it; Stop denies all
  waiting cards; a bridge tool is allowed without a card (behaviour 22). **v2:** The stand-in
  calls `approve` with `tool_name`, `input` and `tool_use_id` and receives exactly
  `{"behavior":"allow","updatedInput":…}` or `{"behavior":"deny","message":…}`; arguments of
  another shape are denied; a request before the turn's `init` passed its checks is denied
  without a card; tool results with `permission_decision.source` `config`, `user_temporary` and
  `user_reject` show "allowed by Claude Code without asking" (warning style), "allowed by you" and
  "not allowed".
- **AK-13** A project with a hook and an MCP server in its Claude Code configuration asks before the
  first start; Run without it gives **v2:** `--restricted`; Use mine and the project's is
  remembered and not asked again; a changed file asks again; an agent cannot answer (behaviours
  23, 25). **v2:** A person's configuration folder with an enabled plugin and a `SessionStart`
  hook is listed under Yours; Use mine gives `--setting-sources user`; a project in safe mode
  gets `--restricted` whatever was answered; `~/.claude.json` and `.credentials.json` are never
  opened (file access recorded by the test).
- **AK-14** `init` without the bridge connected, with a built-in tool under Ferris IDEA tools only,
  and with a mode without questions stops the session before a tool runs, with the named reason
  (behaviour 27). **v2:** The same holds for the `init` of a second turn in the same process; an
  `init` reporting `default` for a requested `manual` passes; one reporting `apiKeySource`
  `ANTHROPIC_API_KEY` stops the turn with `sign_in_not_used` naming that source.
- **AK-15** Each code of behaviour 33 is produced by a stand-in answer and shows its sentence and
  fix; nothing falls back to the endpoint (behaviour 33).
- **AK-16** A third plan session with the default limit is refused with `session_limit`
  (behaviour 32).
- **AK-17** Stop sends the interrupt request; a stand-in that ignores it gets SIGINT, then SIGTERM,
  then SIGKILL in the stated times; the next prompt uses `--resume` (behaviour 28). **v2:** A
  stand-in that answers the interrupt as OBS-0131 R6 records (answer, partial `assistant`,
  interrupted marker, `result` `error_during_execution` / `aborted_streaming`) is marked stopped
  without an error card, keeps running, and receives the next prompt in the same process with no
  new start and no `--resume`; `initialize` is the first line the stand-in reads.
- **AK-18** MCP: `claude_plan`, `claude_plan_check`, `claude_plan_stop` answer and refuse as
  behaviours 34–36 say; `ai_queue` `add` refuses a plan session; `ai_sessions` lists it as
  `claude_plan` (protocol tests).
- **AK-19** A Claude ACP adapter started by the agent host has `CLAUDE_CODE_EXECUTABLE` set to the
  found program, and is not started without one (behaviour 37). **v2:** Both program names
  `claude-agent-acp` and `claude-code-acp` are found; a configured entry's own
  `CLAUDE_CODE_EXECUTABLE` is replaced; a found `claude` of version 2.1.44 keeps the adapter from
  starting with `version_too_old`.
- **AK-20** No drawn text of a plan session names it "Claude Code" except the places of behaviour 31
  (window test over the semantic tree).
- **AK-21** Hand test with the real program and the Project Owner's own plan, signed in by him:
  switch, chat, an agent session that edits a file after approval, the usage and limit display, a
  project configuration question, Stop. The agent may run it (memory "agent runs hand tests"); the
  sign-in stays his. **v2:** It also confirms what OBS-0131 could not: `--restricted` with a
  `--tools` list naming `Bash` keeps `Bash` (open point 7), and a model change and a Stop during
  a running answer.
- **AK-22 (v2)** The header shows the model of `assistant.message.model`: a stand-in whose `init`
  and `set_model` answer say Haiku and whose answers say Sonnet shows "Sonnet … · chosen: Haiku"
  in the warning style, and `claude_plan` answers both; the model popup and the mode switch send
  `set_model` and `set_permission_mode` to the running stand-in, which is not restarted; an error
  answer keeps the old value (behaviour 30).
- **AK-23 (v2)** The bridge answers `server/discover` within 1 s with error -32601, then
  `initialize` with protocol 2025-11-25, `notifications/initialized` and `tools/list` as Claude
  Code 2.1.334 sends them (protocol test; behaviour 20).
- **AK-24 (v2)** A `result` with `credential_expires_at` and hook events with output leave no trace
  of either in the session log, the agent log, `claude_plan` or `ai_sessions`; the four outcome
  rows of behaviour 26 are drawn as done, stopped, failed with the reason, failed with the
  terminal reason (behaviour 26, S8).
- **AK-25 (v2)** The two recorded authentication failures of OBS-0131 R7 (bare: `no_credential`;
  displacing key: 401) with `auth status` signed in give `sign_in_not_used`; with `auth status`
  signed out `signed_out`; the `<synthetic>` message is not drawn as an answer and the turn is
  never shown as done (behaviour 33).
- **AK-26 (v2)** A chat from the chat item starts the stand-in with `--permission-mode manual` and
  `--tools ""`, and its bridge lists only tools of effect None (behaviour 18).

## Out of scope
Claude Code driven with an API key (the person can set that up in Claude Code itself; Ferris IDEA
hands it no key); bundling or installing Claude Code; any other way to the plan (OAuth of Ferris
IDEA's own, `setup-token`, direct API calls with plan credentials); Claude Code's user-level MCP
servers, slash commands and Remote Control in plan sessions; Codex and Gemini CLI (SPEC-0160).

## Known deviations from the reference
- **D1** The reference offers the Claude plan only as Claude Code's own text interface in a terminal
  and needs API credit or a key for its chat view (OBS-0121 R6, R14). Ferris IDEA runs the same
  program with the person's own sign-in behind its native chat and agent sessions, with approvals,
  diffs and limits drawn by Ferris IDEA (IMP-0608).
- **D2** A project's Claude Code configuration is asked for before Claude Code runs it in print
  mode, which has no trust question of its own (behaviour 23); untrusted projects run nothing.
  **v2:** The same holds for the person's own Claude Code plugins, skills, hooks and permission
  rules, which print mode would load and run without asking (OBS-0131 R3); and calls Claude Code
  allows by itself, or a larger model it picks in Plans only mode, are shown in the session
  instead of happening silently (behaviours 22, 30).
- **D3** Against ADR-0008's "everything over MCP": agents cannot start, prompt or approve plan
  sessions, because the plan is for the person's own use.

## Open points
1. **Observation before the implementation** — **closed in v2** by OBS-0131 (Claude Code 2.1.334,
   the Project Owner's own plan, signed in by him): the fields of `init`, `result`, `auth status`
   and `rate_limit_event`, the control requests, the approval tool's shapes, `--restricted` and
   `--tools ""` with the sign-in kept are now in behaviours 11, 13, 19, 22, 23, 26–30, 33 and 37.
   What it could not settle is open points 5–7.
2. **`--bare` as the default of `-p`.** When a Claude Code version makes print mode bare, it names
   a way to keep the sign-in; that switch then goes into behaviour 15 (v2), and the minimum version
   rises. Until then `sign_in_not_used` (behaviour 33) is what the person sees.
3. **User-level MCP servers** of Claude Code would need reading `~/.claude.json`, which also holds
   account details; they stay out until Claude Code offers a way to load only them.
4. **Anthropic's terms changed four times in 2026.** If use of the plan through Claude Code's print
   mode is billed differently or blocked, the status block names it from what Claude Code reports;
   the API key keeps working.
5. **v2: The to-do tool.** `TodoWrite` was not in the tool list of 2.1.334 under `--restricted`
   (OBS-0131 R10), and the list without it was not recorded. Before the plan list of behaviour 26
   is built, the hand test of AK-21 records which tool (if any) carries the session's to-do list
   in 2.1.334; until then no to-do tool is put in `--tools` and no plan list is drawn.
6. **v2: Retry messages.** No retry occurred in OBS-0131, so their type and fields are unknown;
   until a recorded one exists, they are counted as unknown and no retry line is drawn
   (behaviour 26).
7. **v2: `--restricted` with a named `Bash`.** Claude Code's help says `--restricted` keeps a
   code-running tool that `--tools` names; OBS-0131 ran `--restricted` only with `--tools default`
   and `""`. AK-21 confirms it; if `Bash` is removed anyway, a session with the run right but
   without an allowed configuration says "Shell commands need Claude Code's configuration; use
   Ferris IDEA's run tools" and `Bash` stays off — the run tools of the bridge remain.
8. **v2.1: Claude Code inside the macOS sandbox.** The Seatbelt profile of SPEC-0347 v3 allows
   neither the adapter's own Unix socket in its session folder nor the keychain, where Claude Code
   keeps the plan sign-in (checked 2026-12-07 with `sandbox-exec`: binding a socket in a writable
   root is refused, the sign-in item is not found). Until the Project Owner decides whether the
   profile may allow Unix sockets below the write roots and which keychain access, if any, a
   Claude Agent session on macOS ends with the sandbox's error; the API key path is unaffected.
