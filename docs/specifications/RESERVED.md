# Reserved specification and ADR numbers

A specification or ADR number is reserved here before a branch uses it, so two branches never pick
the same "next free" number ([ADR-0035](../adr/0035-tool-registry-and-number-reservations.md)
decision 6).

- **Taking a number.** `scripts/spec-number.sh next` (or `next ADR`) prints the next free number:
  one above the highest used by a file or reserved here, on `origin/main` and in your tree. Add one
  row below on a fresh branch from `origin/main` and merge that pull request at once, before the
  branch that writes the specification; or the coordinator assigns the number and adds the row.
- **The check.** `scripts/spec-number.sh check` (run by `scripts/check-pr.sh`) fails when a branch
  adds a `SPEC-NNNN-*.md` or `docs/adr/NNNN-*.md` whose number another file on `origin/main`
  already uses, or that this file on `origin/main` reserves for another branch. A branch cell may
  name several branches, comma-separated (a branch stacked on another); an empty one reserves the
  number for whichever branch uses it first.
- **After the merge.** A row stays as the record; the number is then used by its file.
- Rows from before this file (open pull requests of 2026-11-18) were taken from those branches.

| Number | Topic | Branch | Date |
|---|---|---|---|
| SPEC-0338 | Check gates | m19-3-check-gates | 2026-11-17 |
| SPEC-0339 | Context packs | m19-2-context-packages | 2026-11-17 |
| SPEC-0340 | Change sets | m19-4-change-sets | 2026-11-17 |
| SPEC-0341 | Agent heartbeat | m19-12-agent-heartbeat | 2026-11-17 |
| SPEC-0343 | Memory layers | m19-14-memory | 2026-11-18 |
| SPEC-0344 | Session history | m19-10-session-history-v2 | 2026-11-18 |
| SPEC-0345 | Agent benchmark | m19-11-benchmark | 2026-11-18 |
| SPEC-0346 | Shared agent configuration | m19-8-agent-config | 2026-11-18 |
| SPEC-0347 | Agent process sandbox | m19-9-sandbox | 2026-11-18 |
| SPEC-0348 | ACP agent host | m19-5-agent-host, m19-6-agent-control | 2026-11-18 |
| SPEC-0349 | Agent control | m19-6-agent-control | 2026-11-18 |
| SPEC-0350 | Models and providers | m19-7-models | 2026-11-18 |
| SPEC-0351 | Project cockpit | m20-4-cockpit | 2026-11-18 |
| SPEC-0352 | Tickets | m20-1-tickets | 2026-11-18 |
| SPEC-0353 | Internal vault for agents | m19-15-vault | 2026-11-18 |
| SPEC-0354 | Linux packages | linux-packages | 2026-11-18 |
| SPEC-0355 | Welcome window | welcome-window | 2026-11-18 |
| ADR-0035 | Tool registry and number reservations | mcp-tool-registry | 2026-11-18 |
| ADR-0036 | Windows support | windows-prep | 2026-11-18 |
| SPEC-0356 | Taking over what the former name left behind | rebrand-step2-takeover | 2026-11-23 |
| SPEC-0358 | Claude Code link | claude-code-ide-link | 2026-11-23 |
| SPEC-0357 | Agents in the window | f082-agents-window | 2026-11-23 |
| SPEC-0359 | Task graph over work items | m12-2-task-graph-spec, m12-2-task-graph-core, m12-2-task-graph-mcp | 2026-11-24 |
| SPEC-0360 | Identities, roles, messages and decisions | m12-identity-spec, m12-identity-core, m12-identity-mcp, m12-messages-core, m12-messages-mcp | 2026-11-25 |
| ADR-0037 | Capability registry | m10-capability-spec, m10-capability-registry | 2026-11-25 |
| SPEC-0361 | Capability registry | m10-capability-spec, m10-capability-registry, m10-capability-cli | 2026-11-25 |
| SPEC-0362 | Lapsed 2026-12-04, never used: the project cockpit is SPEC-0351; the number stays unassigned | – | 2026-11-25 |
| ADR-0038 | Open-source licence: Apache-2.0 | relicense-apache-2-0 | 2026-11-25 |
| SPEC-0363 | AI Chat window: sessions, needs-you dock, queue and agent inbox | DamienDrash/ai-chat-redesign-29fb05, DamienDrash/ai-chat-r1-sessions, DamienDrash/ai-chat-r2-dock, DamienDrash/ai-chat-r3-queue, DamienDrash/ai-chat-r4-inbox | 2026-12-01 |
| ADR-0039 | Documentation website: generator, build and hosting | docs-site-platform, docs-site-components, docs-site-deploy | 2026-12-04 |
| SPEC-0364 | Several workspaces per process (M10.4) | | 2026-12-04 |
| SPEC-0365 | Worktree, runtime and test database per agent session (M12.4) | | 2026-12-04 |
| SPEC-0366 | Command line by domain and verb, and SDK (M11.4) | | 2026-12-04 |
| SPEC-0367 | Budgets, rate limits and kill switch (M12.6) | | 2026-12-04 |
| ADR-0040 | Optional self-hostable relay for remote access (M16.2) | | 2026-12-04 |
| SPEC-0368 | Claude with the person's own plan through their installed Claude Code (M19.16) | claude-plan-spec | 2026-12-04 |
| SPEC-0369 | Localised user interface: languages, message files, language setting, right-to-left | i18n-ui-spec, i18n-ui-crate, i18n-ui-slice1 | 2026-12-06 |
| ADR-0042 | Message format and library for the localised user interface (Fluent) | i18n-ui-spec | 2026-12-06 |
