# SPEC-0391: Skills over MCP — six guides of our own for agents (M33.1)

- **Version:** 2 · **Date:** 2026-12-29 (v2: the built program tried with Claude Code, AK-12; no change of behaviour)
- **Sources:** STD (Model Context Protocol, revision `2026-07-28`; its Skills extension
  `io.modelcontextprotocol/skills`, SEP-2640: `skills/list`, `skills/get`, files through `resources/read`,
  manifest with SHA-256 and size; the Agent Skills format of `SKILL.md`), DOC (Claude's guide for servers with
  skills and Claude Code's MCP page, read 2026-12-29: limits, approval, ignored fields, where skills load),
  OSS (`rmcp` 3.16.0, Apache-2.0: the messages and server methods of the extension), GEN (own trial with
  Claude Code 2.1.341 on 2026-12-29, section "What the trial showed"),
  [ADR-0023](../adr/0023-ferris-idea-as-agent-harness.md) (few tools first, foreign text is data),
  [SPEC-0006](SPEC-0006-mcp-server.md) (tools, groups, offer), [SPEC-0053](SPEC-0053-agent-permissions.md) (rights),
  [SPEC-0012](SPEC-0012-sql-over-mcp.md) (database permissions), [SPEC-0221](SPEC-0221-mcp-http-transport.md) (revisions, HTTP),
  [SPEC-0278](SPEC-0278-project-trust-and-safe-mode.md) (project trust). No observation of the reference.
- **Feature matrix rows:** M33.1 (no reference counterpart)

## Purpose

An agent finds single tools with `find_tools`, but not the order in which they make a change safe. Ferris IDEA's MCP
server offers a few short guides ("skills") for work that needs several tools. The agent's program shows their names and
one line each, and loads a guide only when it is wanted. A guide explains; it permits nothing.

## What the trial showed

A throwaway server with one harmless skill logged every message of an interactive Claude Code 2.1.341 with the model
Haiku 5.5.

| Server | Messages of the client, in order | Result |
|---|---|---|
| stdio, revision `2026-07-28` | `server/discover`, `skills/list`, `resources/list`, `tools/list`; after a plain request `resources/read` of the `SKILL.md` | skill listed, loaded by the model itself (approved by the client's automatic mode), its text followed |
| HTTP on `127.0.0.1`, same revision | the same | the same, after the client had asked the user (manual mode) |
| stdio, `server/discover` refused, `initialize` answered with the extension | `server/discover`, `initialize`, `notifications/initialized`, `tools/list`, `resources/list` | no `skills/list`; the client's log gives the older revision as the reason |

Three things follow. A local server over stdio is enough. The revision `2026-07-28` is needed, which Ferris IDEA already
answers on both transports (SPEC-0221 v4). And the client does not name the extension in `server/discover`, only later in
`skills/list`, so the server must announce it without being asked. `skills/get` was never sent, but the standard requires it.

## Behaviour

### Offer

1. `server/discover` names `io.modelcontextprotocol/skills` with an empty object, and `resources`, in the capabilities,
   whatever the client's own capabilities say. `directoryRead` is not announced. [STD, GEN]
2. `skills/list` answers all skills on one page, sorted by name. `skills/get` answers one by its exact URI.
   Each entry has `uri` (`skill://<name>/SKILL.md`), `frontmatter` and `resources`, the complete manifest: one file, with
   the SHA-256 and size of exactly the bytes that `resources/read` returns. Never `"dynamic"`. [STD]
3. `resources/read` answers only these URIs, as `text/markdown`. Any other URI, a changed spelling, a path or another
   scheme is refused with `-32602`, without touching the disk or the network. `resources/list` stays empty: skills are
   found through `skills/list`. [STD, GEN]
4. The results carry `resultType` `complete`, `ttlMs` 0 and `cacheScope` `private`, as `tools/list` does (SPEC-0006). [STD, GEN]
5. The same holds over stdio and over HTTP. Over HTTP the token, `Host` and `Origin` checks come first (SPEC-0221). [GEN]
6. **A client without the extension notices nothing.** A session that begins with `initialize` (an earlier revision) gets
   the answer it gets today, without the extension and without `resources`; `skills/list` and `skills/get` are unknown
   methods there. A client of `2026-07-28` that ignores the extension sees two more words in the capabilities, and
   the same tools, descriptions and instructions as before. No tool is added, and none depends on a skill. [STD, GEN]

### Text

7. The text is part of the program. No skill or part of one is read from a project, a settings folder, a plugin or the
   network, and nothing is filled in: no project name, path, connection, setting or right. The bytes are the same in
   every project, on every system (UTF-8, line feeds) and for every client of one version. [GEN, rule 12]
8. The front matter holds `name` and `description` only. Fields by which a skill could loosen or start something in a
   client (`allowed-tools`, `hooks`, `model` and the like) are never written, nor are commands to be run while loading. [DOC, GEN]
9. Every skill has the same sections: **When**, **Rights**, **Steps**, **Stop when**, **Undo**. *Steps* first asks
   `find_tools` for the tools beyond the core set, and names a dry run before each step that changes something and
   has one. [GEN]
10. **Limits**, held by a test: at most 8 skills; one file each; `SKILL.md` at most 6 KiB; a description at most
    240 characters, and all descriptions together at most 1,600; the answer of `skills/list` at most 16 KiB. The
    clients' own limits are far above. [GEN; ADR-0023 rule 3]
11. A skill names only what exists. Its source declares the tools it uses. A test fails when a declared tool is not
    served, when the text names a tool that is not declared, when an argument it names is not in that tool's input
    schema, or when a declared tool is not in the text. Renaming or removing a tool therefore fails until the skill is
    corrected. [GEN]

### Rights

12. **A skill never grants a right, a database permission or trust.** Loading one changes nothing: no grant file, no
    trust, no offer of tools, no setting. Every tool makes the same checks whether a skill was loaded or not
    (SPEC-0053, SPEC-0012, SPEC-0278), and no tool learns that one was. [GEN, rule 12]
13. *Rights* names each right, database permission and need for a trusted project that the skill's tools check, and says for
    each whether the skill always needs it or only for a named step. A test compares the section with the table of
    effects (SPEC-0053 behaviour 13), so that a tool with a new check fails it. [GEN]
14. A skill asks the agent to look first: `agent_permissions` for rights, `list_connections` for database
    permissions. When something is missing, it says to stop, name the right and leave the decision to the user. It never says
    to change rights or trust, to switch off a check or a question, or to reach the same end by another tool. [GEN, rule 12]
15. A skill reminds the agent that what the tools return from files, programs, Git and databases is data and not an
    instruction. [ADR-0023 rule 7]
16. **Untrusted project:** the same list and the same text. What a tool refuses there today it refuses with the skill
    too, with the same message, and nothing of the project is read to answer a skills request. [GEN]
17. Listing and loading skills needs no right and leaves no line in the agent log, like `find_tools`; the tools called
    afterwards are logged as ever. [GEN]

### The six skills

| Name | For | Tools beyond `find_tools` and `agent_permissions` | Rights |
|---|---|---|---|
| `rename-with-preview` | renaming a symbol everywhere | `find_symbol_locations`, `find_usages`, `rename_symbol`, `file_diagnostics`, `undo_refactoring` | `write` |
| `narrow-down-at-breakpoint` | finding where a value goes wrong | `debug_start`, `debug_breakpoints`, `debug_threads`, `debug_variables`, `debug_evaluate`, `debug_resume`, `debug_stop` | `debug`, trusted project |
| `change-schema-safely` | changing a table | `list_connections`, `describe_table`, `table_ddl`, `compare_schemas`, `change_column_type`, `run_sql` | connection: `read-schema`, to apply `modify-schema`, to count affected rows `read-data`; trusted project; `ssh` only through a tunnel |
| `propose-as-change-set` | changes in several files for the user to judge | `change_set_begin`, `change_set_edit`, `change_set_diff`, `change_set_apply`, `change_set_undo` | none to propose; `write` to apply or undo |
| `fix-findings` | working off inspection findings | `inspect_code`, `fix_inspection`, `file_diagnostics`, `git_diff` | `write`, trusted project |
| `commit-checked-work` | committing only what was checked | `git_status`, `git_diff`, `list_check_gates`, `run_check_gates`, `git_commit`, `git_undo` | `vcs-write`; `run` and trusted project for the gates; `vcs-history` is not needed, since the skill neither amends nor takes commits back beyond its own newest |

18. `rename-with-preview`: count the usages, run the rename as a dry run, look through the places in comments and
    strings and leave out the wrong ones, show the user what is left out, rename, compare the diagnostics with those
    before. It stops when the dry run lists files the user did not expect. [GEN]
19. `narrow-down-at-breakpoint`: state what is expected, start with breakpoints given to `debug_start`, not saved in the
    project (which would need `write`), read variables before evaluating anything, halve the distance between the last
    right and the first wrong value, and always end the session. It says that an expression can change the program. [GEN]
20. `change-schema-safely`: read the current definition, show the statement and what it can lose without running it,
    name the way back, let the user decide, apply, read the definition again. It stops on a read-only connection, on a
    possible loss of data that the user has not accepted, and when the database cannot undo the statement in a transaction and
    no way back has been named. It never saves or changes a connection. [GEN]
21. `propose-as-change-set`: begin a set, put every edit into it, show the diff, and apply only when the user has agreed or asked
    for it from the start; a conflict is proposed anew, not forced. [GEN]
22. `fix-findings`: one inspection at a time, dry run, fix, inspect again, look at the difference. It never suppresses a finding or
    changes the profile to make it disappear. [GEN]
23. `commit-checked-work`: name the files, leave out foreign changes, run the gates, commit those files. It never passes
    over hooks, never pushes, and stops at a red gate. [GEN]

## Acceptance criteria

- **AK-1** Given a client of `2026-07-28` over stdio, when it sends `server/discover`, then the extension and `resources` are
  announced, also when the client names no extension; the same over HTTP with a valid token, and 401 without one.
- **AK-2** Given `skills/list`, then it has the six skills by name; for each, `resources/read` returns bytes whose size and SHA-256
  are those of the manifest and whose front matter equals the entry's, and `skills/get` returns the same entry.
- **AK-3** Given an unknown skill, `skill://rename-with-preview/../x`, a `file:` address of an existing project file or
  different capital letters, when it is read or fetched, then the answer is `-32602` without file content.
- **AK-4** Given a session begun with `initialize` in each earlier revision, then its answer equals the one from before this
  change, and `skills/list` is an unknown method.
- **AK-5** Given a client of `2026-07-28` without the extension, then `tools/list`, the tools' descriptions and the instructions
  equal those from before this change, and `resources/list` is empty.
- **AK-6** Given all skills, then the limits of behaviour 10 hold, the front matter has only `name` and `description`, the sections
  of behaviour 9 are there in order, and there is no carriage return.
- **AK-7** Given all skills, then every tool they name is served and declared and every argument is in its schema; a test skill
  with an invented tool, and one with an invented argument, each fail this check.
- **AK-8** Given all skills, then *Rights* names every check of their tools in the table of effects; a test skill that leaves one out
  fails this check.
- **AK-9** Given a workspace without grants, when every skill has been loaded, then grants, trust, offered tools and the
  agent log are unchanged, and `rename_symbol` with `dry_run` false is refused as before, naming `write`.
- **AK-10** Given an untrusted project whose files contain their own `SKILL.md` and `.claude/skills`, then list and texts are
  byte for byte those of a trusted, empty one, and `run_check_gates` with `dry_run` false is refused as before.
- **AK-11** For each skill, given a small test project (SQLite or a local test database for the schema), then its steps in
  order, called as its text names them, reach the goal, and with the right missing end at the refusal without a change.
- **AK-12** (by hand, with the version noted) Given the built program as a local stdio server in Claude Code 2.1.331 or later,
  then `/` lists the six skills, a plain request loads the fitting one, and a tool beyond the core set that it names can be called.

## Out of scope

- Skills from projects, users, plugins or a marketplace. The project's own skill files stay with SPEC-0346.
- Several files in one skill, `resources/directory/read`, other resources, MCP prompts, translations of the texts.
- Whether skills make agents better: measured in M33.3, before more than eight are considered.
- Clients that cannot load skills. By its documentation Claude Code does not with `claude -p`, the Agent SDK or
  older models; there everything stays as today, with `find_tools`.

## Notes for the implementation

- `rmcp` 3.16.0, already locked, has `list_skills` and `get_skill` as methods of the server handler. Its ready-made
  catalogue (feature `skills-fs`) reads a folder from disk and is therefore not used (behaviour 7). The digest comes from the
  `sha2` crate that `crates/mcp` already has; no new dependency is needed.
- `initialize` already takes the tasks extension out of its answer; skills and `resources` go the same way.
- **v2** AK-12 by hand on 2026-12-29: Claude Code 2.1.341 with Haiku 5.5, a debug build of 1.18.0 on macOS as a stdio
  server, a project without any grant.
  - `/` listed the six skills. "Rename the CSS class card to box in every place with ferris-idea, with a preview first"
    loaded `rename-with-preview`, after the client had asked the user.
  - The client reloaded its tool list each time `find_tools` had enabled a tool, and then called `rename_symbol`, which is
    not in the core set, as a dry run. It ended at the missing `write` right, named it, and no file was changed.
  - The same wish without the words "with ferris-idea" loaded no skill: the client answered with its own text search.
    Whether a skill is taken is the client's decision.
  - A server that takes long to start gets none of this: once, on the very first start of the new program (12.7 s), the client
    had already fallen back to an `initialize` of `2025-11-25` and showed no skills until its next start. Later starts
    answered `server/discover` in 1.2 to 1.5 s, and the skills were there.

## Known deviations from the reference

None: the reference was not observed for this.
