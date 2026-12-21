# SPEC-0374: Agent register with measured runtimes, success rates and costs

- **Version:** 2 · **Date:** 2026-12-16 (v2: the register in the Cockpit window, behaviours
  10–12, AK-4) · 2026-12-16 (v1: the register computed from the session history and the change
  sets, the MCP tool `agent_register`, behaviours 1–9, AK-1–AK-3)
- **Sources:** `GEN` (an inventory of the agents that worked in a project with what was measured of
  each, every figure with where it came from, nothing estimated); ADR-0007 (no telemetry: the
  register reads only records already on this machine and sends nothing), ADR-0008 (an MCP tool per
  feature), ADR-0015 (AI-native phase), SPEC-0344 (session history: sessions, turns, tool calls,
  costs), SPEC-0340 (change sets with agent, model and events), SPEC-0351 v5 and v8 (costs and the
  success rate on the cockpit's `agents` tile, whose rules this register keeps per agent). No
  observation of the reference: the reference keeps no register of agents.
- **Feature matrix rows:** none (ROADMAP M15.1, AI-native phase after GO-5 of 2026-11-24).

## Purpose
Before a person gives work to an agent, or lets Ferris IDEA suggest one (M15.2), they need to
know how each agent has done in this project: how long it took, how often its work was kept and
what it cost. The cockpit shows these figures for all agents together; the register shows them
per agent and per model. Every figure is measured from a record on this machine, names that
record, and is `null` with a reason where nothing was recorded. Nothing is estimated, sampled or
sent anywhere.

## Behaviour

### What is counted
1. **Period.** The register covers a period ending at `as_of` (default now) of `days` days
   (default 30, 1 to 365). A session counts when its last line falls in the period; a change set
   counts when its last event falls in it (SPEC-0351 v8 behaviour 43).
2. **Agents.** An agent is named as its records name it: a hosted agent's session (client
   `hosted agent <id>`, SPEC-0344 v4) by its agent id from `agent-host.toml`, the hosted id
   without its `-<n>` number; another session by its MCP client's name without its version; a
   change set by the first word of its `agent` (SPEC-0340 behaviour 2). Names are cut to 80
   characters and secrets in them are masked like every text of a record. An agent with no record
   in the period is not listed.
3. **Runtime** (source: the session history folder of the workspace). Per agent: the sessions;
   for hosted agents the turns, the median and 90th percentile of a turn's time from prompt to
   answer (nearest rank), the turns that ended in `error`; for every session its tool calls,
   calls that ended with an error, refused calls and the summed time of its calls. Without a
   turn the turn figures are `null` with the reason "no turn recorded" (an MCP client that is not
   hosted reports no turns).
4. **Success** (source: the change-set folder). Per agent and per model of a set (`model`, or
   `unknown`): the sets kept, rejected, undone and open at `as_of`, and the rate kept ÷ decided in
   per cent with two decimals, by the rules of SPEC-0351 v8 behaviour 43. Without a decided set the
   rate is `null` with the reason "no change set was decided in the period".
5. **Cost** (source: the session history's `cost` events). Per agent and per model of an event:
   input and output tokens, and the cost per currency split into priced, estimated by the agent
   and not billed, never summed across currencies (SPEC-0351 v5 behaviour 29); steps without a
   price are counted, and turns whose cost the agent did not report (`cost_unknown`). Without a
   `cost` event the cost is `null` with the reason "no cost recorded".
6. **Sources.** The answer lists each record read — the session history folder and the
   change-set folder — with its path and the time of its newest record in the period, or
   `null` with the reason it could not be read ("no settings folder", "not recorded"). Every
   figure of an agent names the source it comes from.

### The tool
7. **MCP** (ADR-0008): `agent_register` with optional `days`, `as_of` and `agent` (one agent's
   row) answers `{period, sources, agents}`, the agents sorted by name. It reads and changes
   nothing else and needs no right: it shows records this workspace already keeps and that
   `session_history_list` and `change_sets` already show. Its text comes from records (untrusted
   source `Records`).
8. **Limits.** At most 2000 sessions and 2000 change sets of the period are read, newest first;
   more are counted in `truncated` with their source, never estimated.
9. **Privacy.** Nothing of a prompt, an answer or a file is read: only the lines' kinds, times,
   counts, models and costs.

### The view (v2)
10. **Agents in the Cockpit window.** The Cockpit window's toolbar has **Agents** beside
    Portfolio; it shows the register of the open project over the last 30 days instead of the
    tiles, computed in the background ("Computing…" until then), and the tiles again when pressed
    once more. Agents and Portfolio replace each other. One row per agent with the columns Agent,
    Sessions, Median turn, 90% turn (seconds with one place), Error turns, Tool calls, Success
    (`<rate> % of <decided>`) and Cost (`<currency> <amount>` per currency, two places, priced,
    estimated and not billed together, currencies never summed). A cell without a recorded value
    says **no data** in the dimmed colour; nothing is filled in. Without an agent: "No agent has a
    record in the period".
11. **The selected row.** Clicking a row selects it; below the table its empty values are listed
    with their reasons and sources (`Turns: no turn recorded (session history)`), then each model
    with its success rate and cost.
12. **Measured from.** Below that, each source with its path and the day (UTC) of its newest
    record in the period, or the reason there is none.

## Acceptance criteria
- **AK-1** Given a session history with two hosted sessions of one agent (turns of 100, 300 and
  500 ms, one ending in `error`, cost events of two models in two currencies) and one MCP client
  session with tool calls, then the register lists both agents by name, the hosted agent with 3
  turns, median 300 ms, 90th percentile 500 ms, 1 error turn, its cost per model and currency
  without summing currencies, and the MCP client with its calls and "no turn recorded".
  (behaviours 1–3, 5)
- **AK-2** Given change sets of two agents and two models (kept, rejected, undone, open, and one
  outside the period), then success is counted per agent and per model with the cockpit's rules
  and the one outside the period is not; an agent without a decided set has the rate `null` with
  its reason. (behaviours 1, 4)
- **AK-3** Through MCP, `agent_register` answers the period, the two sources with their paths and
  newest times, figures with their source names, `agent` narrows the answer to one agent, and a
  workspace without records answers no agents and each source with its reason; a bad `days` is
  refused. (behaviours 6–8)

- **AK-4 (v2)** Window (macOS, `crates/workbench/tests/it/cockpit.rs`): with a hosted session of
  three turns and an open change set of another agent recorded, Agents shows the rows `claude, 1,
  0.3 s, 0.5 s, 0, 0, no data, no data` and `codex` with **no data** in every measured column;
  selecting the second row lists "Runtime: no session recorded in the period (session history)";
  the sources name the session history and the change sets; Portfolio and Agents replace each
  other; pressing Agents again shows the tiles. Model (`register::tests`): the cells, the
  reasons, the models and the sources' lines. (behaviours 10–12)

## Out of scope
Choosing the period in the window (the MCP tool takes `days`), suggestions which agent to use and comparison runs
(M15.2, SPEC-0375), benchmark results (SPEC-0345 keeps none on disk), figures of other workspaces.

## Known deviations from common tools
None compared: the reference has no agent register.
