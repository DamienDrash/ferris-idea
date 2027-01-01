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
| SPEC-0362 | Lapsed 2026-12-04, never used: the project cockpit is SPEC-0351; the number stays unassigned | – | 2026-11-25 |
| SPEC-0367 | Budgets, rate limits and kill switch (M12.6) | | 2026-12-04 |
| ADR-0040 | Optional self-hostable relay for remote access (M16.2) | | 2026-12-04 |
| SPEC-0371 | Workspaces from `devcontainer.json`: parsing, start plan, always fresh, hardened container (M18.4) | m18-4-devcontainer | 2026-12-14 |
| SPEC-0372 | Project knowledge graph: nodes and edges with provenance, versions, validity and reasoned trust (M14.1) | m14-1-knowledge | 2026-12-14 |
| SPEC-0373 | Tasks and dependencies across projects: references through the portfolio, cross-store graph and guard (M13.2) | | 2026-12-16 |
| SPEC-0374 | Agent register: measured runtimes, success rates and costs per agent and model (M15.1) | m15-1-agent-register | 2026-12-16 |
| SPEC-0375 | Routing suggestions and comparison runs of several agents (M15.2) | m15-2-routing-compare | 2026-12-16 |
| SPEC-0376 | Pairing a device from the desktop window: accepting side for the local project, code or QR, digits and rights, device list (M16.1) | m16-1-window-pairing | 2026-12-16 |
| SPEC-0378 | Mobile app tests: hand-test catalogue, repeatable simulator and emulator self-test runs with recorded results, internal distribution (M17.4) | m17-4-mobile-tests | 2026-12-16 |
| SPEC-0379 | Running code on Android in the local mode: CPython 3.15 in the app, isolated runner process, limits and Stop, licences (M17.3) | m17-3-android-python | 2026-12-16 |
| SPEC-0380 | Optional sync with external trackers over their official APIs: import, two-way sync with conflicts, tokens only in the keychain, GitHub Issues first (M20.5) | m20-5-tracker-sync | 2026-12-16 |
| SPEC-0381 | Merge queue for agent sessions' branches: test of the merged state, reviews by another identity, landing and rollback as change sets (M12.5) | m12-5-merge-queue | 2026-12-16 |
| SPEC-0383 | Web client: the desktop window as far as the rendering spike carries, browser shortcuts caught, joining project rooms (M18.3) | m18-3-web-client | 2026-12-16 |
| ADR-0044 | Identity and audit in the base product: OIDC sign-in, passkeys, room roles, tamper-evident audit log, encryption at rest with key rotation (M18.6) | m18-6-identity | 2026-12-16 |
| SPEC-0385 | Identity and audit: OIDC sign-in with PKCE, passkeys (WebAuthn), roles of the project room, hash-chained audit log, encryption at rest (M18.6) | m18-6-identity | 2026-12-16 |
| ADR-0045 | Operating model: single self-host binary and a slim provider control plane with the same protocol, export, budgets and AI switch per organisation (M18.7) | m18-7-operations | 2026-12-16 |
| SPEC-0386 | Operations: self-host binary and config with secure defaults, full export, compute budgets, AI policy per organisation, provider control plane (M18.7) | m18-7-operations | 2026-12-16 |
| SPEC-0382 | Mobile IDE for remote work: Ferris IDEA's look and layout on the phone, editor with highlighting and gutter, terminal, code intelligence, Git, agent cockpit (M17.2) | m17-2-mobile-ide-spec | 2026-12-16 |
| ADR-0043 | Push notifications to the mobile apps while closed: content-free wake-ups through a self-hostable relay, no push keys on the host (M17.2 P5) | m17-2-push-adr | 2026-12-16 |
| SPEC-0387 | Workspace network and previews: outgoing traffic denied with an allowlist, metadata addresses blocked, private authenticated ports, preview domain per workspace and port, forwarding proxy, secrets as files and short-lived OIDC credentials, plugin allowlist with quarantine (M18.5) | m18-5-network | 2026-12-21 |
| SPEC-0388 | Settings dialog rebuilt: page tree, search that lands on the control, filters such as "Lowers security", agent rights table per project (M25.2, M25.3) | m25-2-settings-spec | 2026-12-21 |
| SPEC-0389 | Git workspace: one view for branches, graph and changes, staging of single lines, undo of Git operations, repeatable flows with a preview, pipelines, pull requests (M28) | m28-1-git-workspace-spec | 2026-12-22 |
| ADR-0046 | Version 2.0: what it stands for, its conditions, beta and release candidate, compatibility and removals, upgrade (M29) | version-2-0-plan | 2026-12-22 |
| SPEC-0390 | Try it in the browser: a static page with a sample project, the desktop's own editor code compiled to WebAssembly, no server, nothing leaves the page (M31) | try-engine, try-page, try-in-browser | 2026-12-26 |
| ADR-0047 | A companion in the terminal and readable output of single commands (M33.5) | tui-decision | 2026-12-27 |
| SPEC-0393 | Agents outlive the window: who holds an agent's process, agents that run with no window and how they are seen and stopped, closing and quitting, waiting approvals, limits; paired computers with their last known state and its time (M26.3) | m26-agents-outlive-window, m26-3-agent-keeper, m26-3-last-known, m26-3-window | 2026-12-29 |
| SPEC-0391 | Skills over MCP: six fixed guides of our own offered through the extension `io.modelcontextprotocol/skills`, each naming the rights it needs and granting none (M33.1) | m33-1-mcp-skills-spec, m33-1-mcp-skills | 2026-12-29 |
| SPEC-0392 | Overview of all projects and tasks: data model (computer, project, task with agent and own working copy), what waits for the person across projects with the answer in the row, grouping by project, state, computer or agent (M26.1, M26.2) | m26-overview-spec, m26-overview-model | 2026-12-29 |
| SPEC-0394 | Preview beside the code: Markdown, JSON as tree and table, CSV, pictures and SVG without a web view; code, split and preview; limits, safe mode, an MCP tool that reads (M23.1) | m23-preview-spec, m23-preview-crate, m23-preview-json, m23-preview-csv, m23-preview-pictures, m23-preview-markdown, m23-preview-mcp, m23-preview-view, m23-1-spec, m23-1-dependency, m23-1-pane, m23-1-data, m23-1-button | 2026-12-30 |
| SPEC-0396 | Web preview: HTML, CSS and JavaScript of the project with an update at every change, the page of a running development server, screen sizes; how the picture gets from the helper to the window (M23.3) | m23-3-reserve, m23-3-spec, m23-3-dependency, m23-3-helper, m23-3-files, m23-3-hosts, m23-3-sizes | 2026-12-30 |
