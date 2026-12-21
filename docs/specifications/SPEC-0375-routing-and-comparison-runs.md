# SPEC-0375: Routing suggestions and comparison runs of several agents

- **Version:** 2 · **Date:** 2026-12-16 (v2: comparison runs of several agents on one prompt
  within a budget, the MCP tool `agent_compare`, behaviours 10–15, AK-4–AK-6) · 2026-12-16 (v1:
  routing suggestions from the agent register, the MCP tool `agent_route`, behaviours 1–9,
  AK-1–AK-3)
- **Sources:** `GEN` (a ranking of the agents that worked in a project by what was measured of
  them, with the figures behind every place, that a person or a granted policy acts on);
  ROADMAP M15.2 and the M15 plan in `docs/architecture/FUTURE_MILESTONES.md` (suggestions are
  reproducible from recorded data, a human or the granted policy decides); ADR-0007 (no
  telemetry: only records already on this machine are read), ADR-0008 (an MCP tool per feature),
  ADR-0015 (AI-native phase), SPEC-0374 (the agent register whose figures this ranks), SPEC-0348
  (the agent host whose start, prompt and stop a comparison uses, behaviour 47 agent worktrees,
  behaviours 63–65 the budget across agents), SPEC-0349 (callers and their limits), SPEC-0340
  (agent worktrees and their branches). No
  observation of the reference: the reference suggests no agent.
- **Feature matrix rows:** none (ROADMAP M15.2, AI-native phase after GO-5 of 2026-11-24).

## Purpose
The agent register (SPEC-0374) shows what each agent has done in this project. A person who has
to choose an agent for the next task, or a policy that chooses for them, wants that turned into
an order: which agent has done best here by the measure they care about, by how much, and on how
many records. The suggestion only ranks and explains; it starts nothing and decides nothing.
Given the same records and the same `as_of`, it gives the same answer.

## Behaviour

### What is ranked
1. **Figures.** The suggestion is computed from the agent register of the same period
   (SPEC-0374 behaviours 1–6) and from nothing else: no estimate, no default for a missing
   figure, no figure from another workspace.
2. **Measures.** `prefer` chooses what comes first:
   - `success` (default): the success rate, highest first;
   - `speed`: the median time of a turn, shortest first;
   - `cost`: the cost per kept change set in one `currency` (priced and estimated by the agent
     together, not billed left out), lowest first. Costs are never converted or summed across
     currencies (SPEC-0351 v5 behaviour 29).
3. **Ties.** Equal values are ordered by the success rate (highest first), then the median turn
   (shortest first, an agent without one after those with one), then the agent's name.
4. **Enough records.** An agent is ranked only with at least `min_decided` decided change sets in
   the period (default 5, 1 to 1000), so that a rate of one lucky set does not come first. The
   success rate of an agent with fewer is not ranked, never filled in.
5. **Not ranked.** An agent of the register that cannot be ranked by the chosen measure is listed
   under `not_ranked` with its reason, one of: "only <n> decided change sets, fewer than
   <min_decided>", "no turn recorded" (`speed`), "no cost recorded in <currency>" (`cost`), "no
   change set kept" (`cost`).

### The answer
6. **Ranked.** Each ranked agent has its place (from 1), the measure's value, the success rate
   with kept and decided sets, the median turn in milliseconds (or `null`), its cost per kept set
   in the currency when `prefer` is `cost`, and `why`: one sentence of these figures with the
   source of each, e.g. "kept 8 of 10 decided change sets (80.00 %, change sets); median turn
   2400 ms (session history)".
7. **Suggestion.** `suggestion` is the agent in place 1 with a sentence that compares it with
   place 2 by the measure ("80.00 % kept against 60.00 % of codex"), or `null` with the reason
   "no agent has enough records" when nothing is ranked. `decides` always says that a person or
   the granted policy decides and that nothing was started.
8. **Reproducible.** The answer repeats `period` (with `as_of` as its end), `prefer`,
   `min_decided`, `currency` and the register's `sources`, so the same call with the same records
   gives the same answer.

### The tool
9. **MCP** (ADR-0008): `agent_route` with optional `prefer`, `currency` (needed and only allowed
   with `cost`, 1 to 16 characters), `min_decided`, `days` and `as_of` answers
   `{period, prefer, min_decided, currency, suggestion, decides, ranked, not_ranked, sources}`.
   Like `agent_register` it reads records the workspace already keeps, changes nothing and needs
   no right. Its text comes from records (untrusted source `Records`). A bad `prefer`, `days` or
   `min_decided`, or `currency` missing for `cost` or given for another measure, is refused.

### Comparison runs (v2)
10. **A comparison.** `agent_compare` gives one `prompt` (1 to 20000 characters) to each of
    `agents` (2 to 4 ids of `agent-host.toml`, each once), one after the other in the order given,
    so that one run's cost is known before the next starts. Each works in an agent worktree of its
    own (SPEC-0348 behaviour 47) made from the commit `HEAD` of the workspace names when the
    comparison begins (`base`), so the runs change neither the workspace nor each other. Refused
    before anything starts: an agent that is not configured or works in the workspace
    (`worktree = false`), a workspace outside a Git repository, a broken `agent-host.toml`.
11. **Within a budget.** `budget_micros` is the comparison's budget in millionths of a US dollar.
    It needs a budget across agents (`[budget]` with `total_micros` or `per_conductor_micros`,
    SPEC-0348 behaviour 63), since use is counted only with one, and is refused when it is more
    than that budget has left: the total less what all agents spent, and the caller's own budget
    less what the caller's agents spent, whichever is less. Before each run the comparison adds
    what the runs so far spent; once that reaches `budget_micros`, the remaining agents are not
    started ("not started: the comparison's budget is spent"). An agent reports its cost when its
    turn ends, so the last run can pass the budget: `over_micros` says by how much. The host's
    own limits hold for every start and prompt as well, since each goes through
    `agent_host_start` and `agent_host_prompt` with the comparison's caller (SPEC-0349).
12. **One run.** The agent is started (a headless CLI with the prompt as its one prompt), the
    prompt is sent, and the run waits up to `wait_seconds` (default 120, 1 to 600) until its turn
    has ended and the host has recorded it. Then the agent is stopped through `agent_host_stop`;
    its worktree and branch stay for review. A run whose turn has not ended by then is stopped and
    marked "stopped: the wait was over". A start or prompt the host refuses is the run's outcome
    ("refused: <why>"), and the comparison goes on with the next agent.
13. **What a run answers.** The agent, its hosted id, `outcome` ("ended: <stop reason>",
    "stopped: …", "refused: …", "not started: …"), `turn_ms` from the prompt to the end of the
    turn (`null` without an end), `spent_micros` as the host counted it, `worktree` and `branch`
    (`agent/<name>`), and `changes` against `base`: tracked files with lines added and removed
    (committed or not, `null` lines for a binary file), untracked files by name, commits since
    `base`, at most 200 of each with the rest counted in `truncated`. Never a file's content.
14. **The answer.** `{dry_run, agents, base, budget_micros, left_micros, wait_seconds, decides,
    runs, spent_micros, over_micros}`; `decides` says that a person reviews each branch and that
    nothing was merged or integrated. The register (behaviour 1) counts the runs' sessions and
    change sets like any other.
15. **MCP** (ADR-0008): a dry run (the default) checks everything of behaviours 10 and 11 and
    answers the plan without starting anything; `dry_run: false` needs the `agents` right. The
    call is logged like every call, and each start, prompt and stop of its runs as the host logs
    them. Its text comes from agents (untrusted source `Agents`).

## Acceptance criteria
- **AK-1** Given register figures of four agents (one with 4 of 5 sets kept and a 2400 ms median
  turn, one with 3 of 5 and 900 ms, one with 1 of 1, one with 6 of 6 but no turn), then
  `success` ranks 6 of 6, then 4 of 5, then 3 of 5, the agent with 1 decided set is not ranked
  with "only 1 decided change sets, fewer than 5", and the suggestion compares place 1 with
  place 2; `speed` ranks 900 ms before 2400 ms and lists the agent without a turn with "no turn
  recorded". (behaviours 2–7)
- **AK-2** Given costs in USD and EUR, then `cost` with `USD` divides each agent's USD cost by its
  kept sets, ranks the cheaper one first and lists an agent with costs only in EUR as "no cost
  recorded in USD"; nothing is summed across currencies. (behaviours 2, 5, 6)
- **AK-3** Through MCP, with a session history and change sets beside a test workspace,
  `agent_route` answers the ranking and the register's sources, the same call twice gives the
  same answer, a workspace without records answers no suggestion with its reason, and a bad
  `prefer`, a missing `currency` for `cost` and a `min_decided` of 0 are refused.
  (behaviours 1, 8, 9)

- **AK-4 (v2)** Through MCP, in a Git repository with a budget across agents of 100000 and two
  fake agents in worktrees, a comparison of `write-and-pay` with `budget_micros` 20000 runs both:
  each run ended with `end_turn`, spent 4500, has its own branch `agent/<id>`, and lists
  `notes.txt` as untracked against `base`; the answer's `spent_micros` is 9000 and `over_micros`
  0; the workspace has no `notes.txt`. A dry run answers the plan and starts nothing.
  (behaviours 10–14)
- **AK-5 (v2)** With `budget_micros` 4000 the first run spends 4500, the second is "not started:
  the comparison's budget is spent", and `over_micros` is 500; a run of `hang` with
  `wait_seconds` 1 is "stopped: the wait was over" with `turn_ms` `null`. (behaviours 11–13)
- **AK-6 (v2)** Refused before any start: one agent, an agent named twice, an agent not
  configured, a `budget_micros` above what is left, no budget across agents, a workspace outside
  a Git repository; `dry_run: false` without the `agents` right. (behaviours 10, 11, 15)

## Out of scope
Running the agents of a comparison side by side (one after the other keeps the budget), checks
or tests run on each branch, merging a branch (SPEC-0365 integrates one when a person asks), task
kinds (the records name none yet), assigning an agent, figures of other workspaces.

## Known deviations from common tools
None compared: the reference suggests no agent.
